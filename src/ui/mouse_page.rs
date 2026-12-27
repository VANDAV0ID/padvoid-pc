//! The page for mice: buttons and wheel, movement, small tests, sensitivity and a short guide.

use super::words::{Label, RichText, tr};
use super::parts::*;
use super::theme::*;
use crate::latency::DisplayDelay;
use crate::metrics::{Press, RateSummary};
use crate::model::Link;
use crate::mouse::{self, BUTTONS, GAMES, Mouse, MouseLive, Reader, Snap};
use eframe::egui::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MouseView {
    #[default]
    Buttons,
    Movement,
    Tests,
    Sensitivity,
    Port,
    Guide,
}

impl MouseView {
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Buttons, "Buttons & wheel"),
        (Self::Movement, "Movement"),
        (Self::Tests, "Click & aim"),
        (Self::Sensitivity, "DPI & sensitivity"),
        (Self::Port, "USB port"),
        (Self::Guide, "Guide"),
    ];
}

/// Clicks within five seconds, from the first one on.
#[derive(Default)]
struct ClickTest {
    start: Option<Instant>,
    clicks: u32,
    result: Option<f32>,
}

const CLICK_TIME: f32 = 5.0;
const TARGETS: usize = 20;
const TARGET_SIZE: f32 = 19.0;

/// Twenty targets, one after the other.
#[derive(Default)]
struct AimTest {
    /// Where the current target is, as a share of the field.
    at: Vec2,
    since: Option<Instant>,
    times: Vec<f32>,
    /// Distance from the middle of the target, as a share of its radius.
    off: Vec<f32>,
    misses: u32,
    running: bool,
    seed: u32,
}

impl AimTest {
    fn next(&mut self) {
        // Any simple sequence without a visible pattern will do.
        let mut roll = || {
            self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (self.seed >> 8) as f32 / (u32::MAX >> 8) as f32
        };
        let old = self.at;
        for _ in 0..8 {
            self.at = vec2(0.06 + 0.88 * roll(), 0.10 + 0.80 * roll());
            // A target next to the last one would be a gift.
            if (self.at - old).length() > 0.25 {
                break;
            }
        }
    }

    fn mean_ms(&self) -> Option<f32> {
        (!self.times.is_empty()).then(|| self.times.iter().sum::<f32>() / self.times.len() as f32)
    }
}

/// A few seconds without a hand on the mouse.
#[derive(Clone, Copy, Default)]
enum Rest {
    #[default]
    New,
    Running(Instant, Option<f64>),
    Done(f64),
}

#[derive(Default)]
pub struct MousePage {
    pub view: MouseView,
    chosen: Option<String>,
    display: DisplayDelay,
    opened: Option<Instant>,
    versus: Versus,
    clicks: ClickTest,
    aim: AimTest,
    rest: Rest,
    /// Counts at the start of the DPI test, while the button is held.
    ruler: Option<(i64, i64)>,
    measured: Option<(f32, f32)>,
}

pub struct Context<'a> {
    pub reader: &'a Reader,
    pub pad: Option<(&'a str, Option<Press>)>,
    pub notes: bool,
}

fn dash() -> String {
    "\u{2013}".into()
}

impl MousePage {
    pub fn new(view: MouseView) -> Self {
        Self { view, ..Default::default() }
    }

    pub fn leave(&mut self) {
        self.opened = None;
        self.aim.running = false;
        self.ruler = None;
    }

    /// The mouse to show: the one that was used last.
    fn pick(&mut self, reader: &Reader) -> Option<Arc<Mouse>> {
        let all = reader.mice();
        if let Some(l) = all.iter().filter_map(|m| Some((m.live().last_event()?, m))).max_by_key(|x| x.0) {
            self.chosen = Some(l.1.info.key.clone());
        }
        let real = |m: &&Arc<Mouse>| !matches!(m.info.link, Some(Link::Virtual) | None);
        all.iter().find(|m| Some(&m.info.key) == self.chosen.as_ref()).or_else(|| all.iter().filter(real).max_by_key(|m| m.info.rate())).or(all.first()).cloned()
    }

    /// Call after every drawn frame.
    pub fn frame_drawn(&mut self, reader: &Reader, now: Instant) {
        let opened = *self.opened.get_or_insert(now);
        if now.saturating_duration_since(opened) > Duration::from_secs(1) {
            let press = self.pick(reader).and_then(|m| m.live().last_press());
            self.display.frame_drawn(press, now);
        }
    }

    pub fn active(&self, reader: &Reader, now: Instant) -> bool {
        self.clicks.start.is_some()
            || self.aim.running
            || matches!(self.rest, Rest::Running(..))
            || reader.mice().iter().any(|m| m.live().last_event().is_some_and(|t| now.saturating_duration_since(t) < Duration::from_secs(3)))
    }

    pub fn show(&mut self, ui: &mut Ui, x: &Context, s: &mut mouse::Settings) {
        let now = Instant::now();
        let mouse = self.pick(x.reader);
        let info = mouse.as_ref().map(|m| &m.info);
        // Copies, so that the thread that reads the mouse never waits for the drawing.
        let (live, rate) = mouse.as_ref().map_or_else(Default::default, |m| {
            let l = m.live();
            (l.picture(), l.rate.summary(now))
        });
        let notes = if x.notes { crate::notes::mouse(info, &live, &rate) } else { Vec::new() };
        let n = x.reader.mice().len();
        let reset = head(ui, "Mouse", info, &notes, |ui| {
            if n > 1 {
                chip(ui, &format!("{n} mice found, move one to choose"), false);
            }
        });
        if reset {
            x.reader.reset();
            *self = Self { view: self.view, chosen: self.chosen.take(), opened: self.opened, ..Default::default() };
        }
        if let Some(p) = x.reader.problem() {
            ui.add(Label::new(RichText::new(p).color(pal().error)).wrap());
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (view, text) in MouseView::ALL {
                if choice(ui, self.view == view, text, 0.0) {
                    self.view = view;
                }
            }
        });
        ui.add_space(6.0);
        ScrollArea::vertical().id_salt(("mouse", self.view as u8)).auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            match self.view {
                MouseView::Buttons => buttons(ui, &live, now),
                MouseView::Movement => self.movement(ui, info, &live, &rate, s, now),
                MouseView::Tests => self.tests(ui, x, mouse.as_deref(), &live, s, now),
                MouseView::Sensitivity => self.sensitivity(ui, &live, s),
                MouseView::Port => port_view(ui, info, Some(rate.peak_hz.max(rate.hz)).filter(|h| *h > 0.0)),
                MouseView::Guide => guide(ui),
            }
            ui.add_space(18.0);
        });
    }

    fn movement(&mut self, ui: &mut Ui, info: Option<&mouse::MouseInfo>, l: &MouseLive, r: &RateSummary, s: &mouse::Settings, now: Instant) {
        let hz = |v: f32| if v > 0.0 { format!("{v:.0} Hz") } else { dash() };
        let dpi = s.dpi as f32;
        let speed = |counts: f32| format!("{:.1} m/s", counts / dpi * 0.0254);
        let tw = ((ui.available_width() - 5.0 * GAP) / 6.0).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let size = vec2(tw, 74.0);
            tile(ui, size, "Polling rate", &hz(r.hz), "Average while the mouse moves. Slow movement has less to report, so draw fast circles.");
            tile(ui, size, "Best second", &hz(r.peak_hz), "The highest rate over a whole second.");
            tile(ui, size, "Asks for", &rate_text(info.and_then(|i| i.rate())), "What the mouse asks the PC for over USB.");
            tile(ui, size, "Jitter", &if r.samples > 0 { format!("{:.2} ms", r.jitter_ms) } else { dash() }, "How much the time between two reports varies.");
            tile(ui, size, "Fastest", &if l.fastest > 0.0 { speed(l.fastest) } else { dash() }, &format!("Highest speed so far, {:.0} counts per second. In metres it is right if your DPI is set to {}.", l.fastest, s.dpi));
            tile(ui, size, "Largest step", &format!("{:.0}", l.largest), "Most counts in a single report.");
        });
        ui.add_space(GAP - 8.0);
        let w = ui.available_width();
        let left = ((w - GAP) * 0.56).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(left, 372.0), "Path of the last seconds", |ui| {
                path(ui, l, now);
                muted(ui, "Each dot is one report. Even gaps are good. Loops and corners that you did not draw point to a bad surface or a dirty sensor.");
            });
            card(ui, vec2(w - GAP - left, 372.0), "Time between reports", |ui| {
                gaps(ui, l);
            });
        });
        ui.add_space(GAP - 8.0);
        let half = ((w - GAP) / 2.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(half, 222.0), "Angle snapping", |ui| {
                big(ui, match l.snapping() {
                    Some(Snap::Likely(_)) => "Probably on".into(),
                    Some(Snap::None(_)) => "Not found".into(),
                    None => format!("{} of 40 strokes", l.strokes.len().min(40)),
                });
                if let Some(Snap::Likely(p) | Snap::None(p)) = l.snapping() {
                    ui.label(tr(format!("{p}% of the strokes were exactly straight")));
                }
                muted(ui, "Draw many lines by hand that are nearly level, but not quite. A mouse with angle snapping turns them into perfectly straight ones.");
            });
            card(ui, vec2(w - GAP - half, 222.0), "Movement at rest", |ui| {
                if let Rest::Running(start, from) = self.rest {
                    let t = now.saturating_duration_since(start).as_secs_f32();
                    if from.is_none() && t > 1.5 {
                        self.rest = Rest::Running(start, Some(l.way));
                    }
                    if t > 6.5 {
                        self.rest = Rest::Done(l.way - from.unwrap_or(l.way));
                    }
                }
                match self.rest {
                    Rest::New => big(ui, "Not tested"),
                    Rest::Running(t, None) => big(ui, if now.saturating_duration_since(t).as_secs_f32() < 1.5 { "Hands off" } else { "Watching" }),
                    Rest::Running(t, _) => big(ui, format!("{:.0} s", (6.5 - now.saturating_duration_since(t).as_secs_f32()).max(0.0).ceil())),
                    Rest::Done(n) if n < 1.0 => big(ui, "Perfectly still"),
                    Rest::Done(n) => big(ui, format!("{n:.0} counts")),
                }
                if !matches!(self.rest, Rest::Running(..)) && ui.button(tr("Start")).clicked() {
                    self.rest = Rest::Running(now, None);
                }
                muted(ui, "Let go of the mouse for 6 seconds. A good sensor on a good pad reports nothing. If it moves by itself, clean the sensor or try another surface.");
            });
        });
    }

    fn tests(&mut self, ui: &mut Ui, x: &Context, m: Option<&Mouse>, l: &MouseLive, s: &mut mouse::Settings, now: Instant) {
        let w = ui.available_width();
        card(ui, vec2(w, 420.0), "Aim", |ui| self.aim(ui, s, now));
        ui.add_space(GAP - 8.0);
        let half = ((w - GAP) / 2.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(half, 330.0), "Click speed", |ui| self.click_speed(ui, l, s, now));
            card(ui, vec2(w - GAP - half, 330.0), "Compare side by side", |ui| {
                let own = m.map_or("", |m| &m.info.key);
                let mut rivals: Vec<Rival> = x.pad.iter().map(|p| ("\u{0}pad".to_owned(), p.0.to_owned(), p.1)).collect();
                let others = x.reader.mice().into_iter().filter(|o| o.info.key != own && o.info.link != Some(Link::Virtual));
                rivals.extend(others.map(|o| (o.info.key.clone(), o.info.name.clone(), o.live().last_press())));
                self.versus.show(ui, m.map_or("The mouse", |m| &m.info.name), l.last_press(), &rivals);
            });
        });
        ui.add_space(GAP - 8.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(half, 262.0), "Camera test", |ui| {
                let on = l.last_press().is_some_and(|p| now.saturating_duration_since(p.at) < Duration::from_millis(120));
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 100.0), Sense::hover());
                let c = pal();
                ui.painter().rect(r, c.control_radius, if on { Color32::WHITE } else { Color32::BLACK }, Stroke::new(1.0, c.line), StrokeKind::Inside);
                muted(ui, "Film your finger and this box in slow motion. The box flashes with every click. At 240 fps, each frame in between is 4.2 ms.");
            });
            card(ui, vec2(w - GAP - half, 262.0), "PadVoid display delay", |ui| {
                match self.display.stats() {
                    Some(d) => {
                        big(ui, format!("{:.1} ms", d.mean));
                        ui.label(tr(format!("{:.1} to {:.1} ms over {} clicks", d.min, d.max, d.n)));
                    }
                    None => big(ui, "Click"),
                }
                muted(ui, "From the report reaching this app to the drawn frame. Excludes graphics card and monitor.");
            });
        });
    }

    fn click_speed(&mut self, ui: &mut Ui, l: &MouseLive, s: &mut mouse::Settings, now: Instant) {
        let k = pal();
        let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, tr("Click here as fast as you can")));
        let t = &mut self.clicks;
        let elapsed = t.start.map(|b| now.saturating_duration_since(b).as_secs_f32());
        if elapsed.is_some_and(|e| e >= CLICK_TIME) {
            let rate = t.clicks as f32 / CLICK_TIME;
            t.result = Some(rate);
            t.start = None;
            s.best_clicks = s.best_clicks.max(rate);
        }
        // After the end, late clicks do not start the next round at once.
        let paused = t.start.is_none() && t.result.is_some() && l.per_second(now) > 0 && t.clicks > 0;
        let hits = ui.input(|i| {
            i.events.iter().filter(|e| matches!(e, Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. } if r.contains(*pos))).count() as u32
        });
        if hits > 0 && response.contains_pointer() && !paused {
            if t.start.is_none() {
                (t.start, t.clicks, t.result) = (Some(now), 0, None);
            }
            t.clicks += hits;
        } else if hits == 0 && t.start.is_none() && !paused {
            t.clicks = 0;
        }
        let p = ui.painter();
        p.rect(r, k.control_radius, if t.start.is_some() { k.accent_dim } else { k.raised }, Stroke::new(1.0, if t.start.is_some() { k.accent } else { k.line }), StrokeKind::Inside);
        let (title, below) = match (elapsed.filter(|_| t.start.is_some()), t.result) {
            (Some(e), _) => (t.clicks.to_string(), format!("{:.1} s left", (CLICK_TIME - e).max(0.0))),
            (None, Some(v)) => (format!("{v:.1} per second"), "Click to try again".to_owned()),
            _ => ("Click here".to_owned(), "As fast as you can for 5 seconds".to_owned()),
        };
        p.text(r.center() - vec2(0.0, 12.0), Align2::CENTER_CENTER, tr(title), semibold(30.0), k.text);
        p.text(r.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, tr(below), regular(13.0), if t.start.is_some() { k.text } else { k.muted });
        if s.best_clicks > 0.0 {
            row(ui, "Your best", format!("{:.1} per second", s.best_clicks));
        }
        let held = |b: usize| l.buttons[b].hold.map_or_else(dash, |h| format!("{:.0} ms", ms(h)));
        row(ui, "Last click held for", held(mouse::LEFT));
        muted(ui, "6 to 8 clicks per second are normal. Far above 15, the mouse or a trick helps, and some game servers do not allow that.");
    }

    fn aim(&mut self, ui: &mut Ui, s: &mut mouse::Settings, now: Instant) {
        let k = pal();
        let t = &mut self.aim;
        let line = match (t.running, t.mean_ms()) {
            (true, _) => format!("Target {} of {TARGETS}, {} missed", (t.times.len() + 1).min(TARGETS), t.misses),
            (false, Some(m)) => {
                let off = t.off.iter().sum::<f32>() / t.off.len().max(1) as f32 * 100.0;
                format!("{m:.0} ms per target, {} missed, on average {off:.0}% off the middle", t.misses)
            }
            _ => "Click the target to begin. Then hit 20 more as fast and as exactly as you can.".into(),
        };
        ui.horizontal(|ui| {
            ui.label(tr(line));
            if s.best_aim_ms > 0.0 {
                ui.label(RichText::new(format!("Best: {:.0} ms", s.best_aim_ms)).size(13.0).color(k.muted));
            }
        });
        let (r, response) = ui.allocate_exact_size(ui.available_size() - vec2(0.0, 2.0), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, tr("Field with targets")));
        let place = |at: Vec2| r.min + vec2(TARGET_SIZE, TARGET_SIZE) + at * (r.size() - Vec2::splat(TARGET_SIZE * 2.0));
        let target = if t.running { place(t.at) } else { r.center() };
        let hit = ui.input(|i| i.events.iter().find_map(|e| match e {
            Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. } if r.contains(*pos) => Some(*pos),
            _ => None,
        }));
        if let Some(pos) = hit.filter(|_| response.contains_pointer()) {
            let off = pos.distance(target) / TARGET_SIZE;
            if !t.running {
                if off <= 1.0 {
                    let seed = (t.seed ^ now.elapsed().subsec_nanos()).wrapping_add(ui.input(|i| (i.time * 1000.0) as u32));
                    *t = AimTest { running: true, since: Some(now), seed, at: vec2(0.5, 0.5), ..Default::default() };
                    t.next();
                }
            } else if off <= 1.0 {
                t.times.push(t.since.map_or(0.0, |s| ms(now.saturating_duration_since(s))));
                t.off.push(off);
                t.since = Some(now);
                t.next();
                if t.times.len() == TARGETS {
                    t.running = false;
                    let m = t.mean_ms().unwrap_or(0.0);
                    // Wild clicking is no record.
                    if t.misses <= 3 && (s.best_aim_ms == 0.0 || m < s.best_aim_ms) {
                        s.best_aim_ms = m;
                    }
                }
            } else {
                t.misses += 1;
            }
        }
        let target = if t.running { place(t.at) } else { r.center() };
        let p = ui.painter().with_clip_rect(r);
        p.rect(r, k.control_radius, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
        p.circle(target, TARGET_SIZE, k.accent, Stroke::new(2.0, k.accent_hi));
        p.circle_filled(target, TARGET_SIZE * 0.55, k.bg);
        p.circle_filled(target, TARGET_SIZE * 0.25, k.accent_hi);
        if response.contains_pointer() {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
    }

    fn sensitivity(&mut self, ui: &mut Ui, l: &MouseLive, s: &mut mouse::Settings) {
        let k = pal();
        let w = ui.available_width();
        let half = ((w - GAP) / 2.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(half, 384.0), "Measure the real DPI", |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Distance"));
                    ui.add(DragValue::new(&mut s.ruler).range(2.0..=40.0).speed(0.1).fixed_decimals(1).suffix(" cm"));
                });
                ui.horizontal(|ui| {
                    ui.label(tr("DPI in your software"));
                    ui.add(DragValue::new(&mut s.dpi).range(50..=50_000).speed(10));
                });
                let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 118.0), Sense::click_and_drag());
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, tr("Hold here and move the mouse along a ruler")));
                let down = response.is_pointer_button_down_on();
                match (down, self.ruler) {
                    (true, None) => self.ruler = Some((l.x, l.y)),
                    (false, Some((x, y))) => {
                        let (dx, dy) = ((l.x - x) as f32, (l.y - y) as f32);
                        // A click without movement is no measurement.
                        if dx.hypot(dy) > 100.0 {
                            self.measured = Some((mouse::dpi(dx.hypot(dy), s.ruler), dx.abs().min(dy.abs()).atan2(dx.abs().max(dy.abs())).to_degrees()));
                        }
                        self.ruler = None;
                    }
                    _ => {}
                }
                let p = ui.painter();
                p.rect(r, k.control_radius, if down { k.accent_dim } else { k.raised }, Stroke::new(1.0, if down { k.accent } else { k.line }), StrokeKind::Inside);
                let counts = self.ruler.map(|(x, y)| ((l.x - x) as f32).hypot((l.y - y) as f32));
                p.text(r.center() - vec2(0.0, 10.0), Align2::CENTER_CENTER, tr(counts.map_or("Hold the left button here".into(), |c| format!("{c:.0} counts"))), semibold(20.0), k.text);
                p.text(r.center() + vec2(0.0, 16.0), Align2::CENTER_CENTER, tr(format!("Move exactly {:.1} cm along a ruler, then let go", s.ruler)), regular(12.5), if down { k.text } else { k.muted });
                match self.measured {
                    Some((dpi, slant)) => {
                        let off = (dpi / s.dpi as f32 - 1.0) * 100.0;
                        big(ui, format!("{dpi:.0} DPI"));
                        ui.label(tr(format!("{off:+.1}% from the {} in your settings", s.dpi)));
                        muted(ui, if slant > 5.0 {
                            "The movement was slanted. Hold the mouse straight along the ruler and repeat it."
                        } else if off.abs() > 8.0 {
                            "That is more than usual. Check the distance, the DPI step of the mouse and repeat it three times."
                        } else {
                            "A few percent are normal, because the sensor sits at a slightly different height in every mouse."
                        });
                    }
                    None => {
                        muted(ui, "Pointer speed and acceleration in Windows do not matter here. PadVoid counts what the sensor sends.");
                    }
                }
            });
            card(ui, vec2(w - GAP - half, 384.0), "Distance for a full turn", |ui| {
                let (name, yaw) = GAMES[s.game];
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - 190.0).max(120.0);
                    ComboBox::from_id_salt("game").width(width).selected_text(tr(name)).show_ui(ui, |ui| {
                        for (i, g) in GAMES.iter().enumerate() {
                            ui.selectable_value(&mut s.game, i, tr(g.0));
                        }
                    });
                    ui.label(tr("Sensitivity"));
                    ui.add(DragValue::new(&mut s.sens).range(0.001..=100.0).speed(0.01).max_decimals(3));
                });
                let cm = mouse::cm_per_turn(s.dpi as f32, s.sens, yaw);
                big(ui, format!("{cm:.1} cm"));
                ui.label(tr(format!("{:.1} inches, {:.0} eDPI", cm / 2.54, s.dpi as f32 * s.sens)));
                ui.add_space(4.0);
                ui.label(RichText::new("The same feeling in other games").font(semibold(14.0)));
                ui.spacing_mut().item_spacing.y = 4.0;
                for (i, (name, other)) in GAMES.iter().enumerate() {
                    if i != s.game {
                        row(ui, name, format!("{:.3}", mouse::convert(s.sens, yaw, *other)));
                    }
                }
            });
        });
        ui.add_space(GAP - 8.0);
        card(ui, vec2(w, 124.0), "Good to know", |ui| {
            muted(ui, "Many players use 25 to 60 cm for a full turn in tactical shooters and less in fast ones. The values above compare turning from the hip. \
                       Scopes and different fields of view have their own factors in each game.");
        });
    }
}

fn buttons(ui: &mut Ui, l: &MouseLive, now: Instant) {
    let w = ui.available_width();
    let left = 292.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(left, 420.0), "Buttons", |ui| picture(ui, l, now));
        ui.vertical(|ui| {
            let w = w - GAP - left;
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = GAP;
            let size = vec2(((w - GAP * 2.0) / 3.0).floor(), 74.0);
            let all: u32 = l.buttons.iter().map(|b| b.count).sum();
            let last = l.last_press().map(|p| (BUTTONS[usize::from(p.button)], l.buttons[usize::from(p.button)]));
            let time = |d: Option<Duration>| d.map_or_else(dash, |d| format!("{:.0} ms", ms(d)));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                tile(ui, size, "Clicks", &all.to_string(), "All buttons since the last reset.");
                tile(ui, size, "Per second", &l.per_second(now).to_string(), "Clicks within the last second.");
                tile(ui, size, "Last button", last.map_or("\u{2013}", |b| b.0), "The button that was pressed last.");
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                tile(ui, size, "Held for", &time(last.and_then(|b| b.1.hold)), "How long the last button was down.");
                tile(ui, size, "Fastest repeat", &time(last.and_then(|b| b.1.shortest_gap)), "Shortest time from a release to the next press of this button.");
                tile(ui, size, "Wheel, best second", &format!("{} steps", l.wheel.peak), "Most wheel steps within one second.");
            });
            let half = ((w - GAP) / 2.0).floor();
            let rest = 420.0 - (74.0 + GAP) * 2.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                card(ui, vec2(half, rest), "Double clicks", |ui| {
                    let worn: Vec<String> = l.buttons.iter().zip(BUTTONS).filter(|b| b.0.bounces > 0).map(|(b, n)| format!("{n} ({})", b.bounces)).collect();
                    big(ui, if worn.is_empty() { if all > 0 { "None found".into() } else { dash() } } else { worn.join(", ") });
                    muted(ui, "Click each button 20 times at a normal pace. A second click less than 25 ms after the first comes from a worn switch, not from a finger.");
                });
                card(ui, vec2(w - GAP - half, rest), "Wheel", |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    row(ui, "Up and down", format!("{} and {}", l.wheel.up, l.wheel.down));
                    row(ui, "Left and right", format!("{} and {}", l.wheel.tilt[0], l.wheel.tilt[1]));
                    row(ui, "Jumped back", l.wheel.wrong.to_string());
                    row(ui, "Kind", if l.wheel.fine { "Smooth" } else if l.wheel.up + l.wheel.down > 0 { "Steps" } else { "Not turned yet" });
                    muted(ui, "Turn it quickly in one direction. Steps against the direction are a sign of dust or wear.");
                });
            });
        });
    });
}

/// One side of a mouse from the top (0) to the bottom (1). `s` is -1 for the left side.
pub fn outline(c: Pos2, half: Vec2, from: f32, to: f32, s: f32) -> Vec<Pos2> {
    // Wide at the palm, slim at the waist.
    let side = |t: f32| half.x * (1.0 - 0.09 * (std::f32::consts::PI * (t * 1.25 - 0.05)).sin().max(0.0)) * (1.0 - (2.0 * t - 1.0).abs().powf(2.9)).max(0.0).powf(0.40);
    // Evenly spaced angles, because the ends turn the most.
    let angle = |t: f32| (1.0 - 2.0 * t).clamp(-1.0, 1.0).acos();
    (0..=48).map(|i| (1.0 - lerp(angle(from)..=angle(to), i as f32 / 48.0).cos()) / 2.0).map(|t| c + vec2(s * side(t), -half.y + 2.0 * half.y * t)).collect()
}

/// A mouse from above. Its parts light up like the keys of the keyboard page.
fn picture(ui: &mut Ui, l: &MouseLive, now: Instant) {
    let k = pal();
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), 344.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, tr("Picture of a mouse with its buttons")));
    let p = ui.painter();
    let c = area.center() + vec2(8.0, 0.0);
    let (hw, hh) = (92.0, 160.0);
    let edge = |from: f32, to: f32, s: f32| outline(c, vec2(hw, hh), from, to, s);
    let mut body = edge(0.0, 1.0, 1.0);
    body.extend(edge(0.0, 1.0, -1.0).into_iter().rev());
    p.add(Shape::convex_polygon(body.clone(), k.raised, Stroke::NONE));
    let colors = |b: usize| {
        let b = &l.buttons[b];
        let fill = if b.down.is_some() { k.button } else if b.count > 0 { mix(k.raised, k.accent, 0.22) } else { k.raised };
        let line = if b.bounces > 1 { k.error } else if b.down.is_some() { k.accent_hi } else if b.count > 0 { k.accent_dim } else { k.line };
        (fill, Stroke::new(if b.bounces > 1 { 2.0 } else { 1.2 }, line))
    };
    let split = 0.42;
    for (b, s) in [(mouse::LEFT, -1.0f32), (mouse::RIGHT, 1.0)] {
        let (fill, line) = colors(b);
        let mut shape = edge(0.004, split, s);
        shape.push(c + vec2(s * 3.0, -hh + 2.0 * hh * split));
        shape.push(c + vec2(s * 3.0, -hh * 0.995));
        p.add(Shape::convex_polygon(shape, fill, line));
        let count = l.buttons[b].count;
        if count > 0 {
            let color = if l.buttons[b].down.is_some() { k.on_button } else { k.text };
            p.text(c + vec2(s * 50.0, -hh * 0.52), Align2::CENTER_CENTER, tr(count.to_string()), semibold(17.0), color);
        }
    }
    body.push(body[0]);
    p.add(Shape::line(body, Stroke::new(1.6, k.rim)));
    // The wheel, whose ridges move with every step.
    let (fill, line) = colors(mouse::MIDDLE);
    let wheel = Rect::from_center_size(c - vec2(0.0, hh * 0.56), vec2(24.0, 62.0));
    p.rect(wheel.expand(4.0), 14, k.bg, Stroke::NONE, StrokeKind::Inside);
    p.rect(wheel, 11, fill, line, StrokeKind::Inside);
    let turned = (l.wheel.down as f32 - l.wheel.up as f32) * 3.4;
    for i in 0..7 {
        let y = (i as f32 * 9.0 + turned).rem_euclid(63.0) - 31.5;
        // Ridges near the edge of the wheel are seen from the side.
        let half = 8.0 * (1.0 - (y / 31.5).powi(2)).max(0.0).sqrt();
        if half > 2.5 {
            p.hline(wheel.center().x - half..=wheel.center().x + half, wheel.center().y + y, Stroke::new(1.6, line.color));
        }
    }
    for (b, y) in [(mouse::FORWARD, -0.10), (mouse::BACK, 0.15)] {
        let (fill, line) = colors(b);
        let r = Rect::from_center_size(c + vec2(-hw - 2.0, hh * y), vec2(13.0, 36.0));
        p.rect(r, 6, fill, line, StrokeKind::Inside);
        p.text(r.left_center() - vec2(6.0, 0.0), Align2::RIGHT_CENTER, tr(BUTTONS[b]), regular(11.0), k.muted);
    }
    // An arrow in the direction of the movement.
    if let (Some(a), Some(b)) = (l.trail.iter().rev().find(|t| now.saturating_duration_since(t.at) > Duration::from_millis(60)), l.trail.back())
        && now.saturating_duration_since(b.at) < Duration::from_millis(80)
    {
        let v = vec2((b.x - a.x) as f32, (a.y - b.y) as f32);
        if v.length() > 3.0 {
            let o = c + vec2(0.0, hh * 0.40);
            p.arrow(o, v.normalized() * (v.length() / 6.0).clamp(10.0, 44.0), Stroke::new(3.0, k.accent_hi));
        }
    }
    if l.buttons.iter().all(|b| b.count == 0) {
        p.text(c + vec2(0.0, hh * 0.36), Align2::CENTER_CENTER, tr("Press every button"), regular(12.5), k.muted);
    }
}

fn path(ui: &mut Ui, l: &MouseLive, now: Instant) {
    let k = pal();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 268.0), Sense::hover());
    let p = ui.painter().with_clip_rect(r);
    p.rect(r, 8, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
    if l.trail.len() < 2 {
        p.text(r.center(), Align2::CENTER_CENTER, tr("Move the mouse"), semibold(17.0), k.muted);
        return;
    }
    let (mut min, mut max) = (vec2(f32::MAX, f32::MAX), vec2(f32::MIN, f32::MIN));
    // Differences to the first point keep the precision of large counts.
    let zero = l.trail[0];
    let at = |t: &mouse::Move| vec2((t.x - zero.x) as f32, (zero.y - t.y) as f32);
    for t in &l.trail {
        (min, max) = (min.min(at(t)), max.max(at(t)));
    }
    let size = (max - min).max(vec2(60.0, 60.0));
    let scale = ((r.width() - 40.0) / size.x).min((r.height() - 40.0) / size.y).min(6.0);
    let middle = (min + max) / 2.0;
    let place = |t: &mouse::Move| r.center() + (at(t) - middle) * scale;
    // At 8000 reports per second, the dots would only cover each other.
    let every = (l.trail.len() / 1500).max(1);
    let points: Vec<Pos2> = l.trail.iter().step_by(every).map(place).collect();
    p.add(Shape::line(points.clone(), Stroke::new(1.2, k.accent_dim)));
    for (t, pos) in l.trail.iter().step_by(every).zip(&points) {
        let age = now.saturating_duration_since(t.at).as_secs_f32() / 2.5;
        p.circle_filled(*pos, 1.8, mix(k.accent_hi, k.accent_dim, age.min(1.0)));
    }
    if let Some(t) = l.trail.back() {
        p.circle(place(t), 5.0, k.accent, Stroke::new(1.5, k.accent_hi));
    }
}

fn gaps(ui: &mut Ui, l: &MouseLive) {
    let k = pal();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 214.0), Sense::hover());
    let r = Rect::from_min_max(r.min, r.max - vec2(0.0, 18.0));
    let p = ui.painter();
    p.rect(r, 8, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
    const BINS: usize = 24;
    let Some((middle, bins)) = mouse::spread(&l.gaps, BINS) else {
        p.text(r.center(), Align2::CENTER_CENTER, tr("Draw fast circles"), semibold(17.0), k.muted);
        return;
    };
    let most = bins.iter().fold(0.0f32, |a, b| a.max(*b));
    let step = (r.width() - 16.0) / BINS as f32;
    for (i, b) in bins.iter().enumerate() {
        let x = r.left() + 8.0 + i as f32 * step;
        // The square root keeps rare values visible.
        let h = (b / most).sqrt() * (r.height() - 18.0);
        if *b > 0.0 {
            let near = i.abs_diff(BINS / 2) <= 3;
            p.rect_filled(Rect::from_min_max(pos2(x + 1.0, r.bottom() - 2.0 - h.max(2.0)), pos2(x + step - 1.0, r.bottom() - 2.0)), 2, if near { k.accent } else { k.accent_dim });
        }
    }
    for (x, t, a) in [(r.left() + 8.0, "0".to_owned(), Align2::LEFT_TOP), (r.center().x, format!("{middle:.2} ms"), Align2::CENTER_TOP), (r.right() - 8.0, format!("{:.2} ms and more", middle * 2.0), Align2::RIGHT_TOP)] {
        p.text(pos2(x, r.bottom() + 3.0), a, tr(t), regular(11.0), k.muted);
    }
    let near: f32 = bins[BINS / 2 - 4..BINS / 2 + 4].iter().sum();
    row(ui, "Usual time", format!("{middle:.2} ms, {:.0} Hz", 1000.0 / middle));
    row(ui, "Close to it", format!("{:.0}% of the reports", near * 100.0));
    muted(ui, "One narrow peak is ideal. Values at twice the time are reports that were skipped.");
}

fn guide(ui: &mut Ui) {
    word_lists(
        ui,
        ("The sensor", &[
            ("DPI or CPI", "Counts per inch of movement. More is not better, it only means finer steps and a faster pointer."),
            ("Polling rate", "How often the mouse reports. 1000 Hz is once per ms. 4000 and 8000 Hz need more of the processor and of the battery."),
            ("Lift-off distance", "How high you can lift the mouse until it stops tracking. Low is better if you lift it often."),
            ("Angle snapping", "Straightens your lines. Good for drawing tables, bad for aiming."),
            ("Smoothing", "Averages several reports. It looks calm and adds delay."),
            ("Motion sync", "The sensor waits for the next report, so the gaps are even. It costs up to half a report of time."),
        ]),
        ("Buttons and wheel", &[
            ("Mechanical switch", "Two metal contacts. Wear shows as double clicks after years."),
            ("Optical switch", "Light instead of contacts, so nothing bounces."),
            ("Hall or inductive", "Measures how far the button goes. You can choose where it works, like on a Hall effect keyboard."),
            ("Debounce time", "How long the mouse ignores a switch after a click. Lower is faster and riskier with old switches."),
            ("Encoder", "The part that counts wheel steps. Dust makes it jump back."),
            ("Free wheel", "Turns without steps. Some mice switch between both."),
        ]),
    );
    word_lists(
        ui,
        ("If something is wrong", &[
            ("Double clicks", "Raise the debounce time, or have the switches replaced."),
            ("Pointer jumps", "Clean the sensor window with a dry cotton swab and use a pad without gloss."),
            ("Low polling rate", "Plug the receiver directly into the PC, close to the mouse, with the extension cable that came with it."),
            ("Uneven gaps", "Keep the receiver away from USB 3 drives and Wi-Fi antennas. They share the 2.4 GHz band."),
            ("Wheel jumps", "Blow compressed air into the wheel from both sides."),
        ]),
        ("Settings that help", &[
            ("Pointer precision", "Windows calls its acceleration \"Enhance pointer precision\". Turn it off for games that do not use raw input."),
            ("Raw input", "Turn it on in the game if there is a choice. Windows settings then do not matter."),
            ("DPI", "800 or 1600 with a lower sensitivity in the game is a common choice."),
            ("Feet", "Worn feet scratch. New ones cost little and glide much better."),
            ("Pad", "A soft one stops better, a hard one glides better."),
        ]),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mouse::MouseInfo;

    #[test]
    fn the_mouse_that_moves_is_shown() {
        let reader = Reader::default();
        for (name, link) in [("Software", Link::Virtual), ("Office", Link::Usb), ("Gaming", Link::Usb)] {
            reader.mouse(name, || MouseInfo { key: name.into(), name: name.into(), link: Some(link), ..Default::default() });
        }
        let mut page = MousePage::default();
        assert_ne!(page.pick(&reader).unwrap().info.name, "Software");
        reader.mice()[1].live().moved(Instant::now(), 5, 0);
        assert_eq!(page.pick(&reader).unwrap().info.name, "Office");
        reader.mice()[2].live().button(Instant::now() + Duration::from_millis(5), mouse::LEFT, true);
        assert_eq!(page.pick(&reader).unwrap().info.name, "Gaming");
    }

    #[test]
    fn targets_stay_in_the_field_and_move_far_enough() {
        let mut t = AimTest { seed: 7, at: vec2(0.5, 0.5), ..Default::default() };
        let mut near = 0;
        for _ in 0..500 {
            let old = t.at;
            t.next();
            assert!((0.0..=1.0).contains(&t.at.x) && (0.0..=1.0).contains(&t.at.y));
            near += u32::from((t.at - old).length() <= 0.25);
        }
        assert!(near < 5, "{near}");
    }
}
