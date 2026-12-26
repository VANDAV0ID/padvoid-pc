//! The application window.

mod decor;
mod device_tab;
mod latency_tab;
mod live_tab;
mod online;
mod pad_art;
mod pad_shapes;
mod pad_view;
#[cfg(test)]
mod picture;
mod reaction_page;
mod settings_page;
mod smash_tab;
mod sticks_tab;
mod theme;
pub mod viewer;

use crate::actions::{Action, Commander, spawn_motors, spawn_port_watch, spawn_service};
use crate::backend::Backend;
use crate::features::{self, Item, Profile};
use crate::gyro::Gyro;
use crate::hotkeys::Listener;
use crate::hub::{Device, Hub, NoticeKind, Snapshot, spawn_manager};
use crate::layouts::Pad;
use crate::metrics::{InputMeter, Press, RateSummary};
use crate::model::{ChargeState, DisconnectMethod, InputApi, Link, PadState, ReportMode, Stick, format_bt_address};
use crate::settings::{Looks, Settings, Shared};
use crate::smash::Tracker;
use crate::special::{self, Date, Theme as Special};
use crate::stick::{StepMeter, StickTracker};
use crate::usb::{self, Level};
use eframe::egui::*;
use live_tab::Scene;
use online::{Lab, OnlineData};
pub use settings_page::Section;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Live,
    Sticks,
    Smash,
    Latency,
    Device,
}

/// One consistent copy of a controller's live data, taken once per frame.
pub struct View {
    now: Instant,
    state: PadState,
    rate: RateSummary,
    left: StickTracker,
    right: StickTracker,
    triggers: [StepMeter; 2],
    trigger_max: [f32; 2],
    gyro: Gyro,
    clicks: Vec<Click>,
    functions: Vec<Item>,
    raw: Vec<u8>,
    press: Option<Press>,
    error: Option<String>,
    inputs: InputMeter,
    /// Only filled for the Smash tab, because it holds seconds of movement.
    smash: Tracker,
}

struct Click {
    button: u8,
    down: bool,
    total: u32,
    cps: u32,
    peak: u32,
    cpm: Option<u32>,
    peak_cpm: u32,
    hold: Option<Duration>,
}

impl View {
    fn take(d: &Device, rate: RateSummary, profiles: &[Profile], vibrated: bool, smash: bool) -> View {
        let mut l = d.live();
        let now = Instant::now();
        l.tick(now);
        View {
            now,
            rate,
            left: l.left.clone(),
            right: l.right.clone(),
            triggers: l.triggers.clone(),
            trigger_max: l.trigger_max,
            gyro: l.gyro.clone(),
            clicks: d
                .info
                .buttons
                .iter()
                .map(|&b| {
                    let c = &l.clicks[b as usize];
                    Click {
                        button: b,
                        down: l.state.pressed(b),
                        total: c.total,
                        cps: c.cps(now),
                        peak: c.peak_cps,
                        cpm: c.pace.per_minute(now),
                        peak_cpm: c.pace.peak,
                        hold: c.down_since.map(|t| now.saturating_duration_since(t)).or(c.last_hold),
                    }
                })
                .collect(),
            functions: features::checklist(&d.info, &l, features::profile_for(&d.info, profiles), vibrated),
            raw: l.raw.clone(),
            press: l.last_press,
            error: l.error.clone(),
            inputs: l.inputs.clone(),
            smash: if smash { l.smash.clone() } else { Tracker::default() },
            state: l.state.clone(),
        }
    }
}

/// "10.0 bit, 1,024 steps", or how much more movement the measurement needs.
fn resolution_text(m: &StepMeter, span: f32) -> String {
    match m.resolution(span) {
        Some(r) => format!("{:.1} bit", r.bits),
        None if m.progress() > 0.0 => format!("{:.0}% done", m.progress() * 100.0),
        None => "Move slowly".into(),
    }
}

/// Bits of position data per second over all axes of one control.
fn data_rate(m: &StepMeter, span: f32, axes: f32, hz: f32) -> String {
    match m.resolution(span) {
        Some(r) if hz > 0.0 => format!("{:.1} kbit/s", r.bits * axes * hz / 1000.0),
        _ => "\u{2013}".into(),
    }
}

/// Holds each shown polling rate still for a moment, because a number that changes with every
/// frame cannot be read.
#[derive(Default)]
struct Rates(HashMap<String, (Instant, RateSummary)>);

/// Less input than this gives no useful average.
const LEAST_MS: f32 = 500.0;

impl Rates {
    fn get(&mut self, d: &Device, now: Instant, every: Duration) -> RateSummary {
        let mut fresh = d.live().rate.summary(now);
        if fresh.mean_ms * (fresh.samples as f32) < LEAST_MS {
            fresh = RateSummary { idle: fresh.idle, total: fresh.total, ..Default::default() };
        }
        let shown = self.0.entry(d.info.key.clone()).or_insert_with(|| (now, fresh.clone()));
        let started_over = fresh.total < shown.1.total;
        if started_over || shown.1.hz == 0.0 || now.saturating_duration_since(shown.0) >= every {
            *shown = (now, fresh.clone());
        }
        RateSummary { idle: fresh.idle, total: fresh.total, ..shown.1.clone() }
    }
}

/// What the window shows first.
/// What the large area shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Controller,
    Reaction,
    Settings,
}

#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub tab: Tab,
    pub page: Page,
    pub section: Section,
}

pub struct App {
    cmd: Arc<Commander>,
    listener: Arc<Listener>,
    settings: Settings,
    /// Set while there are changes that are not on disk yet.
    unsaved: Option<Instant>,
    /// Looks behind the current palette. The colour cycle changes them all the time.
    applied: Option<Looks>,
    cycled: Instant,
    page: Page,
    settings_page: settings_page::SettingsPage,
    reaction: reaction_page::ReactionPage,
    tab: Tab,
    shown: Option<String>,
    resets: u64,
    rates: Rates,
    online: OnlineData,
    trails: [VecDeque<Stick>; 2],
    latency: latency_tab::LatencyTab,
    device: device_tab::DeviceTab,
    wizard: Option<live_tab::Wizard>,
    /// Height of the list on the left in the last frame. The scene uses the space below it.
    list_height: f32,
    /// Clicks on the scene. Each one brings the next remark.
    pokes: u32,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, backend: Arc<dyn Backend>, start: Start, demo: bool) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        #[cfg(windows)]
        theme::window_icons(cc);
        // The size belongs to the settings. Ctrl and plus would only change it until the next start.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let settings = Settings::load();
        let hub = Arc::new(Hub::default());
        spawn_manager(hub.clone(), backend.clone());
        let cmd = Commander::new(hub, backend, Shared::new(settings.clone()), demo);
        let (repaint, window) = (cc.egui_ctx.clone(), window_toggle(cc));
        cmd.connect_window(Box::new(move || repaint.request_repaint()), window);
        spawn_service(cmd.clone());
        spawn_motors(cmd.clone());
        spawn_port_watch(cmd.clone());
        Self {
            listener: Listener::spawn(cmd.clone()),
            cmd,
            unsaved: None,
            applied: None,
            cycled: Instant::now(),
            page: start.page,
            settings_page: settings_page::SettingsPage::new(start.section),
            reaction: Default::default(),
            settings,
            tab: start.tab,
            shown: None,
            resets: 0,
            rates: Rates::default(),
            online: OnlineData::default(),
            trails: Default::default(),
            latency: Default::default(),
            device: Default::default(),
            wizard: None,
            list_height: 0.0,
            pokes: 0,
        }
    }

    /// The special theme in use, and the time for its movements.
    fn special(&self, ctx: &Context) -> Option<(Special, f32)> {
        let s = &self.settings.special;
        let t = if s.moving { ctx.input(|i| i.time) as f32 } else { 1.0 };
        s.active(Date::today()).map(|theme| (theme, t))
    }

    fn apply_looks(&mut self, ctx: &Context, frame: &eframe::Frame, now: Instant) {
        let mut looks = self.settings.special.over(&self.settings.looks, Date::today());
        if looks.cycle {
            // The hue only needs a few steps per second to look smooth.
            ctx.request_repaint_after(Duration::from_millis(50));
            if self.applied.is_some() && self.cycled.elapsed() < Duration::from_millis(45) {
                looks.accent = self.applied.as_ref().map_or(looks.accent, |l| l.accent);
            } else {
                self.cycled = now;
                let [h, s, v] = to_hsv(looks.accent);
                let rounds = ctx.input(|i| i.time) / f64::from(looks.cycle_s);
                looks.accent = from_hsv([(h + rounds.fract() as f32).fract(), s.max(0.6), v.max(0.7)]);
            }
        }
        if self.applied.as_ref() == Some(&looks) {
            return;
        }
        theme::apply(ctx, &looks);
        #[cfg(windows)]
        if self.applied.as_ref().is_none_or(|a| a.main != looks.main) {
            theme::tint_title_bar(frame);
        }
        #[cfg(not(windows))]
        let _ = frame;
        self.applied = Some(looks);
    }

    fn settings_changed(&mut self, ctx: &Context, before: &Settings, now: Instant) {
        if self.settings == *before {
            return;
        }
        self.cmd.settings.set(self.settings.clone());
        self.unsaved = Some(now);
        if self.settings.function.on_top != before.function.on_top {
            set_on_top(ctx, self.settings.function.on_top);
        }
    }

    fn save(&mut self) {
        if self.unsaved.take().is_some()
            && let Err(e) = self.settings.save()
        {
            self.cmd.hub.notify(NoticeKind::Error, e);
        }
    }

    /// Opens a page, or goes back to the controller if it is open.
    fn turn_to(&mut self, page: Page) {
        self.page = if self.page == page { Page::Controller } else { page };
    }

    fn sidebar(&mut self, ui: &mut Ui, snap: &Snapshot, selected: Option<&str>) {
        let c = pal();
        let special = self.special(ui.ctx());
        let decor = special.filter(|_| self.settings.special.decorations);
        if let Some((theme, t)) = decor {
            let all = ui.max_rect().expand2(vec2(16.0, 18.0));
            decor::particles(&ui.painter().clone().with_clip_rect(all), all, theme, &self.settings.special, t);
        }
        let humor = self.settings.special.humor(special::Date::today());
        // Presses on the controller and clicks on the scene count as hits in the Smash themes.
        let hits = self.pokes * 9 + selected.and_then(|k| snap.devices.iter().find(|d| d.info.key == k)).map_or(0, |d| d.live().inputs.total);
        ui.add_space(2.0);
        let n = snap.devices.len();
        let count = match n {
            _ if !snap.ready => "Looking for controllers".to_owned(),
            1 => "1 controller connected".to_owned(),
            n => format!("{n} controllers connected"),
        };
        ui.horizontal(|ui| {
            logo(ui, 46.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("PadVoid").font(semibold(22.0)));
                ui.label(RichText::new(count).color(if n > 0 { c.accent_hi } else { c.muted }));
            });
        });
        if let Some((theme, t)) = decor.filter(|d| decor::has_border(d.0)) {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
            decor::border(ui.painter(), r, theme, hits, t);
        }
        if let Some(theme) = humor {
            let time = ui.input(|i| i.time);
            let fast = selected.and_then(|k| snap.devices.iter().find(|d| d.info.key == k)).and_then(|d| d.live().busiest(Instant::now()));
            let text = match fast {
                Some((_, n)) if n >= 8 => special::fast(theme),
                _ => special::remark(theme, time + f64::from(self.pokes) * 25.0),
            };
            ui.add(Label::new(RichText::new(text).size(13.0).italics().color(c.muted)).wrap());
        }
        ui.add_space(6.0);

        let wireless = self.cmd.wireless().len();
        let footer = if wireless > 1 { 138.0 } else { 94.0 };
        let every = Duration::from_secs_f32(self.settings.function.rate_refresh_s);
        let space = ui.available_height() - footer;
        if let Some((theme, t)) = decor {
            let below = space - self.list_height - 12.0;
            let w = ui.available_width();
            let h = (w / decor::SCENE.x * decor::SCENE.y).min(below);
            // Smaller than this, nothing could be recognized.
            if h > 96.0 {
                let bottom = ui.cursor().top() + space;
                let r = Rect::from_min_size(pos2(ui.cursor().left(), bottom - h), vec2(w, h));
                decor::scene(ui.painter(), r, theme, t, hits);
                let response = ui.interact(r, ui.unique_id().with("scene"), Sense::click());
                if humor.is_some() && response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    self.pokes += 1;
                }
            }
        }
        let list = ScrollArea::vertical().max_height(space).auto_shrink(false).show(ui, |ui| {
            for d in &snap.devices {
                let rate = self.rates.get(d, Instant::now(), every);
                if device_item(ui, d, &rate, selected == Some(&d.info.key)).clicked() {
                    self.cmd.select(Some(d.info.key.clone()));
                    // The reaction test works with every controller, so it stays open.
                    if self.page == Page::Settings {
                        self.page = Page::Controller;
                    }
                }
            }
            if self.settings.parts.offline && !snap.offline.is_empty() {
                ui.add_space(12.0);
                ui.label(RichText::new("Paired, not connected").font(semibold(13.0)).color(c.muted));
                for o in &snap.offline {
                    small_item(ui, &o.name, &format_bt_address(o.address), None);
                }
            }
            if !snap.disabled.is_empty() {
                ui.add_space(12.0);
                ui.label(RichText::new("Disabled").font(semibold(13.0)).color(c.muted));
                for x in &snap.disabled {
                    if small_item(ui, &x.name, "Off until you enable it", Some("Enable")) && !self.cmd.is_busy() {
                        let x = x.clone();
                        self.cmd.work(move |b| b.enable(&x));
                    }
                }
            }
            if !snap.adapters.is_empty() {
                ui.add_space(12.0);
                ui.label(RichText::new("GameCube adapters").font(semibold(13.0)).color(c.muted)).on_hover_text(
                    "Windows does not see these as controllers. PadVoid can read them, but only one program can do that at a time. \
                     Stop it before you start Slippi or Dolphin.",
                );
                for a in &snap.adapters {
                    let (detail, button) = if a.in_use { ("Read by PadVoid", "Stop") } else { ("Free for Slippi and Dolphin", "Read") };
                    if small_item(ui, &a.name, detail, Some(button)) && !self.cmd.is_busy() {
                        let (id, on) = (a.id.clone(), !a.in_use);
                        self.cmd.work(move |b| b.use_adapter(&id, on));
                    }
                }
            }
        });
        self.list_height = list.content_size.y;
        ui.add_space(8.0);
        if wireless > 1 {
            let b = Button::new(format!("Disconnect {wireless} wireless"));
            let busy = self.cmd.is_busy();
            if ui.add_enabled_ui(!busy, |ui| ui.add_sized([ui.available_width(), 34.0], b)).inner.clicked() {
                self.cmd.run(Action::DisconnectWireless, None);
            }
            ui.add_space(2.0);
        }
        ui.horizontal(|ui| {
            let w = ui.available_width();
            if choice(ui, self.page == Page::Reaction, "Reaction test", w) {
                self.turn_to(Page::Reaction);
            }
        });
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let half = (ui.available_width() - 8.0) / 2.0;
            ui.spacing_mut().item_spacing.x = 8.0;
            if choice(ui, self.cmd.viewer_open(), "Input viewer", half) {
                self.cmd.run(Action::ToggleViewer, None);
            }
            if choice(ui, self.page == Page::Settings, "Settings", half) {
                self.turn_to(Page::Settings);
            }
        });
    }

    fn header(&mut self, ui: &mut Ui, d: &Arc<Device>, v: &View) {
        let i = &d.info;
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let busy = self.cmd.is_busy();
                let button = match i.disconnect.first() {
                    Some(DisconnectMethod::Disable) => Button::new("Disable"),
                    Some(DisconnectMethod::PowerOff) => primary("Switch off"),
                    _ => primary("Disconnect"),
                };
                let mut run = None;
                if let (InputApi::GameCubeAdapter { .. }, Some(id)) = (&i.api, &i.instance_id) {
                    if ui.add_enabled(!busy, Button::new("Free the adapter")).clicked() {
                        let id = id.clone();
                        self.cmd.work(move |b| b.use_adapter(&id, false));
                    }
                } else if ui.add_enabled(!busy, button).clicked() {
                    run = Some(Action::Disconnect);
                }
                if i.can_rumble && ui.add_enabled(!busy, Button::new("Vibrate")).clicked() {
                    run = Some(Action::Vibrate);
                }
                if ui.button("Reset readings").clicked() {
                    run = Some(Action::ResetReadings);
                }
                if let Some(a) = run {
                    self.cmd.run(a, Some(d.clone()));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(RichText::new(&i.name).font(semibold(25.0))).truncate());
                });
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(7.0, 6.0);
            chip(ui, i.family.label(), true);
            chip(ui, &i.api.label(), true);
            chip(ui, i.link.label(), false);
            if let (Some(v), Some(p)) = (i.vid, i.pid) {
                chip(ui, &format!("ID {v:04X}:{p:04X}"), false);
            }
            if let Some(b) = v.state.battery {
                let t = b.label();
                chip(ui, &if b.state == ChargeState::Wired { t } else { format!("Battery {t}") }, false);
            }
            if self.settings.parts.usb_port
                && let Some(Some(port)) = self.cmd.usb_port(&i.key)
                && let Some(a) = usb::advice(&port, self.cmd.hub.times_lost(&i.key)).into_iter().find(|a| a.level == Level::Warning)
                && alert(ui, &a.title).on_hover_text(&a.text).clicked()
                && self.settings.parts.device_tab
            {
                self.tab = Tab::Device;
            }
        });
    }

    fn banners(&mut self, ui: &mut Ui, d: &Arc<Device>, v: &View) {
        if let Some(e) = &v.error {
            banner(ui, e, None);
        } else if v.state.mode == ReportMode::Basic && v.rate.total > 0 {
            let text = "Basic Bluetooth mode: battery, gyroscope, touch and extra buttons are not sent. Full reports \
                        add them, but some games may not read the controller until you reconnect it.";
            if banner(ui, text, Some("Turn on full reports")) && !self.cmd.is_busy() {
                let d = d.clone();
                self.cmd.work(move |b| b.enable_full_reports(&d));
            }
        }
    }

    fn tabs(&mut self, ui: &mut Ui) {
        let p = &self.settings.parts;
        let all = [
            (Tab::Live, "Live", true),
            (Tab::Sticks, "Sticks", p.sticks_tab),
            (Tab::Smash, "Smash", p.smash_tab),
            (Tab::Latency, "Latency", p.latency_tab),
            (Tab::Device, "Device", p.device_tab),
        ];
        if !all.iter().any(|t| t.0 == self.tab && t.2) {
            self.tab = Tab::Live;
        }
        if all.iter().filter(|t| t.2).count() < 2 {
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (tab, text, _) in all.into_iter().filter(|t| t.2) {
                if choice(ui, self.tab == tab, text, 92.0) {
                    self.tab = tab;
                }
            }
        });
    }

    fn controller_page(&mut self, ui: &mut Ui, d: &Arc<Device>, snap: &Snapshot) -> View {
        let every = Duration::from_secs_f32(self.settings.function.rate_refresh_s);
        let rate = self.rates.get(d, Instant::now(), every);
        let functions = self.online.functions(ui.ctx(), &self.settings.online);
        let lab = if self.settings.parts.lab || self.tab == Tab::Device {
            self.online.lab(ui.ctx(), &d.info, &self.settings.online)
        } else {
            Lab::Off
        };
        let v = View::take(d, rate, &functions.profiles, self.cmd.has_vibrated(&d.info.key), self.tab == Tab::Smash);
        let keep = usize::from(self.settings.looks.trail);
        for (trail, s) in self.trails.iter_mut().zip([v.state.left, v.state.right]) {
            trail.push_back(s);
            while trail.len() > keep {
                trail.pop_front();
            }
        }
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            self.header(ui, d, &v);
            ui.add_space(4.0);
            self.tabs(ui);
            ui.add_space(4.0);
            self.banners(ui, d, &v);
        });
        if self.tab != Tab::Latency {
            self.latency.leave();
        }
        ScrollArea::vertical().id_salt(self.tab as u8).auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            let key = d.info.model_key();
            let mut pad = Pad::of(&d.info, self.settings.pads.get(&key));
            pad.wanted = self.wizard.as_ref().and_then(|w| w.wanted(&d.info));
            let port = self.cmd.usb_port(&d.info.key).flatten();
            let scene = Scene {
                info: &d.info,
                v: &v,
                s: &self.settings,
                lab: &lab,
                functions: &functions,
                pad: &pad,
                port: port.as_ref(),
                drops: self.cmd.hub.times_lost(&d.info.key),
            };
            let mut chosen = None;
            match self.tab {
                Tab::Live => {
                    let wish = live_tab::show(ui, &scene, &self.trails, &mut self.wizard);
                    if wish.recenter {
                        self.cmd.run(Action::RecenterGyro, Some(d.clone()));
                    }
                    if let Some(strength) = wish.buzz {
                        self.cmd.buzz(d, strength);
                    }
                    if let Some(v) = wish.vibration {
                        self.settings.function.vibration = v;
                    }
                    chosen = wish.choice;
                }
                Tab::Smash => {
                    let mut smash = self.settings.smash.clone();
                    smash_tab::show(ui, &scene, &mut smash);
                    self.settings.smash = smash;
                }
                Tab::Sticks => {
                    let (switch_ring, choice) = sticks_tab::show(ui, &scene, &self.trails);
                    chosen = choice;
                    if switch_ring {
                        let mut live = d.live();
                        let l = &mut *live;
                        let on = !l.left.ring_mode;
                        for t in [&mut l.left, &mut l.right] {
                            t.ring_mode = on;
                            if on {
                                t.ring = Default::default();
                            }
                        }
                    }
                }
                Tab::Latency => self.latency.show(ui, &scene, d, snap),
                Tab::Device => {
                    if let Some(choice) = self.device.show(ui, &scene, &self.cmd.hub, &self.online) {
                        match choice {
                            Some(m) => self.settings.online.models.insert(key.clone(), m),
                            None => self.settings.online.models.remove(&key),
                        };
                    }
                }
            }
            match chosen {
                Some(c) if c.is_default() => {
                    self.settings.pads.remove(&key);
                }
                Some(c) => {
                    self.settings.pads.insert(key, c);
                }
                None => {}
            }
            ui.add_space(18.0);
        });
        v
    }

    fn confirm(&mut self, ctx: &Context) {
        let Some(d) = self.cmd.pending_confirmation() else { return };
        let c = pal();
        let frame =
            Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.line)).corner_radius(c.radius).inner_margin(Margin::same(22));
        let modal =
            Modal::new(Id::unique("confirm-disable")).backdrop_color(Color32::from_black_alpha(170)).frame(frame);
        let r = modal.show(ctx, |ui| {
            ui.set_width(430.0);
            ui.label(RichText::new(format!("Disable {}?", d.info.name)).font(semibold(18.0)));
            ui.add_space(4.0);
            ui.add(
                Label::new(
                    "A wired controller cannot be disconnected by software, but Windows can switch it off. \
                     It stays off until you enable it in the list on the left or restart the PC.",
                )
                .wrap(),
            );
            if d.info.link == Link::Receiver {
                ui.label("This also switches off other controllers on the same receiver.");
            }
            muted(ui, "Windows will ask for administrator permission.");
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let yes = ui.add(primary("Disable")).clicked();
                let no = ui.button("Cancel").clicked();
                (yes, no)
            })
            .inner
        });
        let (yes, no) = r.inner;
        if yes || no || r.should_close() {
            self.cmd.answer_confirmation(yes);
        }
    }

    fn toast(&self, ctx: &Context) {
        let Some(n) = self.cmd.hub.notice() else { return };
        let life = if n.kind == NoticeKind::Error { 12.0 } else { 6.0 };
        let left = life - n.at.elapsed().as_secs_f32();
        if left <= 0.0 {
            self.cmd.hub.dismiss_notice();
            return;
        }
        let c = pal();
        Area::new(Id::unique("toast")).anchor(Align2::RIGHT_BOTTOM, vec2(-22.0, -22.0)).order(Order::Foreground).show(
            ctx,
            |ui| {
                let error = n.kind == NoticeKind::Error;
                let r = Frame::new()
                    .fill(c.raised)
                    .stroke(Stroke::new(1.0, if error { c.error } else { c.accent }))
                    .corner_radius(c.control_radius)
                    .inner_margin(Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.set_max_width(400.0);
                        ui.add(Label::new(&n.text).wrap());
                    });
                if r.response.interact(Sense::click()).clicked() {
                    self.cmd.hub.dismiss_notice();
                }
            },
        );
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

fn set_on_top(ctx: &Context, on: bool) {
    let level = if on { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
}

/// Windows can do this without the window's help, which also works while it is minimised.
#[cfg(windows)]
fn window_toggle(cc: &eframe::CreationContext<'_>) -> Box<dyn Fn(bool) + Send + Sync> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let hwnd = match cc.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    };
    Box::new(move |always| crate::hotkeys::toggle_window(hwnd, always))
}

#[cfg(not(windows))]
fn window_toggle(cc: &eframe::CreationContext<'_>) -> Box<dyn Fn(bool) + Send + Sync> {
    let ctx = cc.egui_ctx.clone();
    Box::new(move |always| {
        let in_front = ctx.input(|i| i.viewport().focused == Some(true));
        if in_front && !always {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        ctx.request_repaint();
    })
}

fn banner(ui: &mut Ui, text: &str, button: Option<&str>) -> bool {
    Frame::new()
        .fill(pal().banner)
        .stroke(Stroke::new(1.0, pal().accent_dim))
        .corner_radius(pal().control_radius)
        .inner_margin(Margin::symmetric(16, 10))
        .show(ui, |ui| {
            // Without a fixed height, the centered layout would fill the rest of the window.
            let size = vec2(ui.available_width(), 40.0);
            ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
                let clicked = button.is_some_and(|b| ui.button(b).clicked());
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(RichText::new(text).size(13.0)).wrap());
                });
                clicked
            })
            .inner
        })
        .inner
}

pub(crate) fn elided(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = text::TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

fn device_item(ui: &mut Ui, d: &Device, rate: &RateSummary, selected: bool) -> Response {
    let c = pal();
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, &d.info.name));
    let hover = ui.ctx().animate_bool(r.id, r.hovered() || r.has_focus());
    let fill = if selected { c.selected } else { mix(c.card, c.raised, hover) };
    let line = if selected { c.accent } else { mix(c.line, c.accent_dim, hover) };
    let p = ui.painter();
    p.rect(rect, c.control_radius, fill, Stroke::new(1.0, line), StrokeKind::Inside);
    p.circle_filled(pos2(rect.left() + 18.0, rect.center().y), 4.5, if rate.idle { c.rim } else { c.accent });
    let hz = if rate.hz > 0.0 { format!("{:.0} Hz", rate.hz) } else { String::new() };
    let hz = elided(ui, &hz, semibold(12.5), if rate.idle { c.muted } else { c.accent_hi }, 80.0);
    let text_width = rect.width() - 34.0 - 14.0 - hz.size().x - 8.0;
    let name = elided(ui, &d.info.name, semibold(14.5), c.text, text_width);
    let how = match d.info.api {
        InputApi::XInput { slot } => format!("{}, XInput player {}", d.info.link.label(), slot + 1),
        InputApi::Evdev => format!("{}, evdev", d.info.link.label()),
        InputApi::GameCubeAdapter { port } => format!("Adapter port {}", port + 1),
        _ => format!("{}, HID", d.info.link.label()),
    };
    let how = elided(ui, &how, regular(12.5), c.muted, rect.width() - 48.0);
    p.galley(pos2(rect.right() - 14.0 - hz.size().x, rect.top() + 15.0), hz, c.text);
    p.galley(pos2(rect.left() + 34.0, rect.top() + 12.0), name, c.text);
    p.galley(pos2(rect.left() + 34.0, rect.top() + 34.0), how, c.muted);
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// A quiet two-line entry, optionally with a button. Returns true when the button is clicked.
fn small_item(ui: &mut Ui, name: &str, detail: &str, button: Option<&str>) -> bool {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let clicked = button.is_some_and(|b| ui.button(b).clicked());
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(Label::new(RichText::new(name).size(13.5)).truncate());
                ui.add(Label::new(RichText::new(detail).size(12.0).color(pal().muted)).truncate());
            });
            clicked
        })
        .inner
    })
    .inner
}

impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        pal().bg.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.save();
        self.cmd.close_viewer();
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let start = Instant::now();
        if self.applied.is_none() && self.settings.function.on_top {
            set_on_top(&ctx, true);
        }
        self.apply_looks(&ctx, frame, start);
        let before = self.settings.clone();
        let snap = self.cmd.hub.snapshot();
        let current = self.cmd.selected();
        let key = current.as_ref().map(|d| d.info.key.clone());
        let resets = self.cmd.resets();
        if key.is_some() && key != self.shown || resets != self.resets {
            if key.is_some() {
                self.cmd.select(key.clone());
            }
            self.shown.clone_from(&key);
            self.resets = resets;
            self.trails = Default::default();
            self.latency = Default::default();
            self.reaction.leave();
        }

        let c = pal();
        Panel::left("devices")
            .exact_size(292.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(c.sidebar).inner_margin(Margin::symmetric(16, 18)))
            .show(ui, |ui| self.sidebar(ui, &snap, key.as_deref()));

        let mut active = false;
        let mut drawn = None;
        let margin = Margin { left: 24, right: 14, top: 18, bottom: 0 };
        let special = self.special(&ctx);
        CentralPanel::default().frame(Frame::new().fill(c.bg).inner_margin(margin)).show(ui, |ui| {
            if let Some((theme, t)) = special.filter(|_| self.settings.special.decorations) {
                let all = Rect::from_min_max(ui.max_rect().min - vec2(24.0, 18.0), ui.max_rect().max + vec2(14.0, 0.0));
                let p = ui.painter().clone().with_clip_rect(all);
                decor::particles(&p, all, theme, &self.settings.special, t);
                if decor::garland(&p, all, theme, t) {
                    // Keeps the buttons below it free.
                    ui.add_space(8.0);
                }
            }
            if self.page != Page::Reaction {
                self.reaction.leave();
            }
            if self.page == Page::Settings {
                ui.label(RichText::new("Settings").font(semibold(25.0)));
                ui.add_space(4.0);
                self.latency.leave();
                self.settings_page.show(ui, &mut self.settings, &self.cmd, &self.listener);
                active = self.settings_page.section == Section::Viewer;
                return;
            }
            self.settings_page.leave(&self.listener);
            let Some(d) = &current else {
                empty_state(ui, &snap, self.settings.special.humor(special::Date::today()));
                return;
            };
            if self.page == Page::Reaction {
                self.latency.leave();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Reaction test").font(semibold(25.0)));
                    ui.add_space(8.0);
                    chip(ui, &d.info.name, false);
                });
                let pad = Pad::of(&d.info, self.settings.pads.get(&d.info.model_key()));
                self.reaction.show(ui, &mut self.settings.reaction, &d.info, &d.live(), &pad);
                active = self.reaction.running();
                return;
            }
            let v = self.controller_page(ui, d, &snap);
            active = !v.rate.idle || self.tab == Tab::Latency;
            drawn = Some(v.press);
        });
        self.confirm(&ctx);
        self.toast(&ctx);
        self.settings_changed(&ctx, &before, start);
        if self.unsaved.is_some_and(|t| t.elapsed() > Duration::from_millis(500)) {
            self.save();
        }
        if let Some(press) = drawn {
            self.latency.frame_drawn(press, Instant::now());
        }
        // Follow the display's refresh rate while something moves, and rest otherwise.
        if active {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
    }
}

fn empty_state(ui: &mut Ui, snap: &Snapshot, humor: Option<Special>) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.36);
        if !snap.ready {
            ui.add(Spinner::new().size(28.0).color(pal().accent));
            return;
        }
        ui.label(RichText::new("No controller connected").font(semibold(22.0)));
        muted(ui, "Plug one in, or press the home button on a controller you have already paired.");
        if let Some(theme) = humor {
            ui.label(RichText::new(special::empty(theme)).italics().color(pal().accent_hi));
        }
    });
}

/// The round logo.
fn logo(ui: &mut Ui, size: f32) {
    let id = Id::unique("logo");
    let texture = ui.data(|d| d.get_temp::<TextureHandle>(id)).unwrap_or_else(|| {
        let image = ColorImage::from_rgba_unmultiplied([256, 256], include_bytes!("../../assets/icon_256.rgba"));
        // Without smaller copies, the fine pattern would flicker at small sizes.
        let options = TextureOptions { mipmap_mode: Some(TextureFilter::Linear), ..TextureOptions::LINEAR };
        let t = ui.ctx().load_texture("logo", image, options);
        ui.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    ui.add(Image::new((texture.id(), Vec2::splat(size))).alt_text("PadVoid logo"));
}

/// The window's icon. On Windows, [`theme::window_icons`] sets sharper ones.
fn icon() -> IconData {
    if cfg!(windows) {
        return IconData::default();
    }
    IconData { rgba: include_bytes!("../../assets/icon_128.rgba").to_vec(), width: 128, height: 128 }
}

/// Opens the window and blocks until it is closed.
pub fn run(backend: Arc<dyn Backend>, start: Start, demo: bool) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("PadVoid")
            .with_app_id("padvoid")
            .with_inner_size([1440.0, 940.0])
            .with_min_inner_size([1120.0, 680.0])
            .with_icon(icon()),
        renderer: eframe::Renderer::Glow,
        centered: true,
        ..Default::default()
    };
    eframe::run_native("PadVoid", options, Box::new(move |cc| Ok(Box::new(App::new(cc, backend, start, demo)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::demo::demo_devices;

    #[test]
    fn the_shown_rate_waits_for_enough_input_and_then_holds_still() {
        let d = Device::new(demo_devices().remove(1));
        let mut rates = Rates::default();
        let t = Instant::now();
        let every = Duration::from_secs(1);
        let at = |ms: u64| t + Duration::from_millis(ms);
        let mut seen = Vec::new();
        for i in 0..3000u64 {
            // Swings between 500 and 1000 Hz every 100 ms.
            let now = at(i);
            if i / 100 % 2 == 0 || i % 2 == 0 {
                d.live().rate.push(now, 1);
            }
            let hz = rates.get(&d, now, every).hz;
            if seen.last() != Some(&hz) {
                seen.push(hz);
            }
        }
        assert_eq!(seen[0], 0.0, "nothing is shown before there is enough input");
        assert!(seen.len() <= 5, "at most one change per second: {seen:?}");
        assert!(seen[1..].iter().all(|h| (h - 750.0).abs() < 60.0), "{seen:?}");
        d.live().rate.reset();
        assert_eq!(rates.get(&d, at(3001), every).hz, 0.0, "a reset shows at once");
    }

    /// Draws every page without a window. egui stops with an error when code waits for its own
    /// lock, which would freeze the real window.
    #[test]
    fn every_page_draws_with_and_without_optional_parts() {
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        let hub = Arc::new(Hub::default());
        crate::hub::refresh(&hub, &crate::backend::demo::DemoBackend);
        let cmd = Commander::new(hub, Arc::new(crate::backend::demo::DemoBackend), Shared::default(), true);
        std::thread::sleep(Duration::from_millis(50));
        let snap = cmd.hub.snapshot();
        let mut settings = Settings::default();
        // Nothing may be downloaded in a test.
        settings.online.gamepadla = false;
        settings.online.gamepadcontroller = false;
        let online = OnlineData::default();
        let listener = Listener::default();
        let mut page = settings_page::SettingsPage::default();
        let mut latency = latency_tab::LatencyTab::default();
        let mut device = device_tab::DeviceTab::default();
        let mut reaction = reaction_page::ReactionPage::default();
        let trails: [VecDeque<Stick>; 2] = Default::default();
        for d in &snap.devices {
            crate::backend::demo::DemoBackend.open(d.clone()).unwrap();
        }
        std::thread::sleep(Duration::from_millis(400));
        let mut wizard = None;
        for round in 0..4 {
            if round == 2 {
                let mut all = serde_json::to_value(&settings.parts).unwrap();
                all.as_object_mut().unwrap().values_mut().for_each(|v| *v = false.into());
                settings.parts = serde_json::from_value(all).unwrap();
                settings.looks.body = Some([230, 230, 235]);
                settings.looks.main = [240, 240, 245];
                settings.viewer.controller = false;
                settings.viewer.big_sticks = true;
                settings.viewer.stick_paths = true;
            }
            for d in &snap.devices {
                let mut input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 940.0))), ..Default::default() };
                // Move the mouse over different places so that hover texts are drawn too.
                input.events.push(Event::PointerMoved(pos2(300.0 + round as f32 * 260.0, 330.0)));
                let mut out = ctx.run_ui(input, |ui| {
                    theme::apply(ui.ctx(), &settings.looks);
                    let functions = online.functions(ui.ctx(), &settings.online);
                    let lab = online.lab(ui.ctx(), &d.info, &settings.online);
                    let rate = d.live().rate.summary(Instant::now());
                    let v = View::take(d, rate, &functions.profiles, false, true);
                    let port = crate::backend::demo::DemoBackend.usb_port(&d.info);
                    let pad = Pad::of(&d.info, None);
                    let mut smash = settings.smash.clone();
                    let scene = Scene { info: &d.info, v: &v, s: &settings, lab: &lab, functions: &functions, pad: &pad, port: port.as_ref(), drops: round };
                    ui.push_id("live", |ui| live_tab::show(ui, &scene, &trails, &mut wizard));
                    ui.push_id("smash", |ui| smash_tab::show(ui, &scene, &mut smash));
                    ui.push_id("sticks", |ui| sticks_tab::show(ui, &scene, &trails));
                    ui.push_id("latency", |ui| latency.show(ui, &scene, d, &snap));
                    ui.push_id("device", |ui| device.show(ui, &scene, &cmd.hub, &online));
                    ui.push_id("reaction", |ui| reaction.show(ui, &mut settings.reaction.clone(), &d.info, &d.live(), &pad));
                    reaction.leave();
                    for (section, name) in Section::ALL {
                        page.section = section;
                        ui.push_id(name, |ui| page.show(ui, &mut settings, &cmd, &listener));
                    }
                });
                assert!(!out.shapes.is_empty());
                out.textures_delta.clear();
            }
        }
        for d in &snap.devices {
            d.live().reset_stats();
        }
    }

    /// The mouse wheel must reach the end of every settings page, whatever lies under the mouse.
    #[test]
    fn every_settings_page_scrolls() {
        let hub = Arc::new(Hub::default());
        crate::hub::refresh(&hub, &crate::backend::demo::DemoBackend);
        let cmd = Commander::new(hub, Arc::new(crate::backend::demo::DemoBackend), Shared::default(), true);
        let listener = Listener::default();
        let mut settings = Settings::default();
        settings.online.gamepadla = false;
        settings.online.gamepadcontroller = false;
        fn first_text(s: &[epaint::ClippedShape]) -> Vec<(String, f32)> {
            fn walk(s: &Shape, out: &mut Vec<(String, f32)>) {
                match s {
                    Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                    Shape::Text(t) => out.push((t.galley.text().to_owned(), t.pos.y)),
                    _ => {}
                }
            }
            let mut out = Vec::new();
            s.iter().for_each(|s| walk(&s.shape, &mut out));
            out
        }
        for (section, name) in Section::ALL {
            let ctx = Context::default();
            theme::install_fonts(&ctx);
            let mut page = settings_page::SettingsPage::default();
            page.section = section;
            let mut time = 0.0;
            let mut frame = |events: Vec<Event>| {
                time += 0.033;
                let screen = Rect::from_min_size(Pos2::ZERO, vec2(980.0, 260.0));
                let input = RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    CentralPanel::default().show(ui, |ui| page.show(ui, &mut settings, &cmd, &listener));
                });
                out.textures_delta.clear();
                first_text(&out.shapes)
            };
            frame(vec![]);
            let before = frame(vec![Event::PointerMoved(pos2(300.0, 180.0))]);
            for _ in 0..4 {
                frame(vec![Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, -1.0), phase: TouchPhase::Move, source: MouseWheelSource::Unknown, modifiers: Modifiers::NONE }]);
            }
            for _ in 0..20 {
                frame(vec![]);
            }
            let after = frame(vec![]);
            let moved = before.iter().any(|b| after.iter().any(|a| a.0 == b.0 && a.1 < b.1 - 20.0));
            assert!(moved, "{name} did not scroll");
        }
    }

    /// A click on the list must select, whether it takes several frames or fits into one.
    #[test]
    fn a_click_on_the_second_controller_is_noticed() {
        let hub = Arc::new(Hub::default());
        crate::hub::refresh(&hub, &crate::backend::demo::DemoBackend);
        let devices = hub.snapshot().devices;
        let button = |pos: Pos2, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for one_frame in [false, true] {
            let ctx = Context::default();
            theme::install_fonts(&ctx);
            let (mut time, mut clicked, mut rects) = (0.0, vec![0; devices.len()], vec![Rect::NOTHING; devices.len()]);
            let mut frame = |events: Vec<Event>| {
                time += 0.033;
                let screen = Rect::from_min_size(Pos2::ZERO, vec2(300.0, 600.0));
                let input = RawInput { screen_rect: Some(screen), time: Some(time), events, ..Default::default() };
                let mut out = ctx.run_ui(input, |ui| {
                    for (i, d) in devices.iter().enumerate() {
                        let r = device_item(ui, d, &RateSummary::default(), i == 0);
                        rects[i] = r.rect;
                        clicked[i] += u32::from(r.clicked());
                    }
                });
                out.textures_delta.clear();
                rects[1].center()
            };
            frame(vec![]);
            let at = frame(vec![]);
            let steps = [Event::PointerMoved(at), button(at, true), button(at, false)];
            if one_frame {
                frame(steps.into());
            } else {
                for e in steps {
                    frame(vec![e]);
                }
            }
            frame(vec![]);
            let want: Vec<u32> = (0..devices.len()).map(|i| u32::from(i == 1)).collect();
            assert_eq!(clicked, want, "in one frame: {one_frame}");
        }
    }
}
