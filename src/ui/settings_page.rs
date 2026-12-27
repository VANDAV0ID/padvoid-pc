//! Everything that can be changed, in ten sections. Changes apply at once.

use super::words::{Button, Label, RichText, tr};
use super::decor;
use super::pad_art;
use super::pad_view::Skin;
use super::theme::*;
use super::{key_viewer, viewer};
use crate::actions::{Action, Commander, Viewer};
use crate::keys::KeySet;
use crate::hotkeys::{Keys, Listener};
use crate::lang::Lang;
use crate::layouts::Pad;
use crate::model::{Family, PadState, btn};
use crate::settings::{self, DEFAULT_ACCENT, DEFAULT_MAIN, Rgb, Settings, Shape as BodyShape};
use crate::special::{Date, Theme};
use crate::stick::Outline;
use crate::update::{self, State, Updater};
use eframe::egui::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Section {
    #[default]
    Looks,
    Special,
    Parts,
    Function,
    Hotkeys,
    Viewer,
    KeyViewer,
    Online,
    Language,
    Feedback,
    About,
}

impl Section {
    pub const ALL: [(Section, &str); 11] = [
        (Section::Looks, "Looks"),
        (Section::Special, "Special themes"),
        (Section::Parts, "Parts"),
        (Section::Function, "Function"),
        (Section::Hotkeys, "Hotkeys"),
        (Section::Viewer, "Input viewer"),
        (Section::KeyViewer, "KBM viewer"),
        (Section::Online, "Online data"),
        (Section::Language, "Language"),
        (Section::Feedback, "Feedback"),
        (Section::About, "About"),
    ];
}

const DISCORD: &str = "vtpb";
const FEEDBACK: &str = "Any issues and/or ideas areas are greatly appreciated. If you have feedback of any sorts contact me (VANDAV0ID, VTninja) on \
                        Discord: vtpb";

#[derive(Default)]
pub struct SettingsPage {
    pub section: Section,
    /// The open group of special themes.
    pub group: usize,
    recording: Option<Recording>,
    problem: Option<(Action, String)>,
    confirm_reset: bool,
}

struct Recording {
    action: Action,
    /// `None` while a keyboard combination is recorded, else the controller buttons seen so far.
    pad: Option<Vec<u8>>,
}

const PRESETS: [(&str, Rgb, Rgb); 8] = [
    ("Void", DEFAULT_MAIN, DEFAULT_ACCENT),
    ("Ember", [12, 5, 4], [255, 92, 48]),
    ("Toxic", [4, 9, 6], [64, 224, 122]),
    ("Nebula", [9, 5, 15], [170, 96, 255]),
    ("Gold", [10, 8, 4], [255, 190, 60]),
    ("Rose", [13, 5, 9], [255, 84, 148]),
    ("Mono", [8, 8, 8], [225, 225, 225]),
    ("Daylight", [236, 240, 247], [30, 98, 224]),
];

impl SettingsPage {
    pub fn new(section: Section) -> Self {
        Self { section, ..Default::default() }
    }

    /// Stops recording, so that hotkeys work again after leaving the page.
    pub fn leave(&mut self, l: &Listener) {
        self.recording = None;
        self.confirm_reset = false;
        l.paused.store(false, Ordering::SeqCst);
    }

    pub fn show(&mut self, ui: &mut Ui, s: &mut Settings, cmd: &Arc<Commander>, l: &Listener, u: &mut Updater) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (section, name) in Section::ALL {
                if choice(ui, self.section == section, name, 72.0) {
                    self.leave(l);
                    self.section = section;
                }
            }
        });
        ui.add_space(4.0);
        ScrollArea::vertical().id_salt(("settings", self.section as u8)).auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            match self.section {
                Section::Looks => looks(ui, s),
                Section::Special => special(ui, s, &mut self.group),
                Section::Parts => parts(ui, s),
                Section::Function => function(ui, s),
                Section::Hotkeys => self.hotkeys(ui, s, cmd, l),
                Section::Viewer => viewer_section(ui, s, cmd),
                Section::KeyViewer => key_viewer_section(ui, s, cmd),
                Section::Online => online(ui, s),
                Section::Language => language(ui, s),
                Section::Feedback => self.feedback(ui),
                Section::About => self.about(ui, s, u),
            }
            ui.add_space(18.0);
        });
    }

    fn hotkeys(&mut self, ui: &mut Ui, s: &mut Settings, cmd: &Arc<Commander>, l: &Listener) {
        self.record(ui, s, cmd);
        l.paused.store(self.recording.as_ref().is_some_and(|r| r.pad.is_none()), Ordering::SeqCst);
        section(ui, "Global hotkeys", |ui| {
            switch(
                ui,
                &mut s.hotkeys.enabled,
                "Use hotkeys",
                "They work while a game or any other program is in front, and while PadVoid is minimized.",
            );
            if !Listener::SUPPORTED {
                muted(ui, "On this system only controller combinations work.");
            }
        });
        ui.add_space(GAP - 8.0);
        let k = pal();
        section(ui, "Combinations", |ui| {
            let w = ui.available_width();
            let button = 206.0;
            let label = w - 2.0 * (button + 34.0 + 20.0) - 10.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 20.0;
                for (text, width) in [("Action", label), ("Keyboard", button + 44.0), ("Controller, hold together", button + 44.0)] {
                    cell(ui, width, 20.0, RichText::new(text).size(12.5).color(k.muted));
                }
            });
            for a in Action::ALL {
                let b = s.hotkeys.bindings.get(&a).cloned().unwrap_or_default();
                ui.horizontal(|ui| {
                    cell(ui, label, 34.0, RichText::new(a.label()));
                    for pad in [false, true] {
                        let recording = self.recording.as_ref().filter(|r| r.action == a && r.pad.is_some() == pad);
                        let (text, set) = match (recording, pad) {
                            (Some(Recording { pad: Some(p), .. }), _) if !p.is_empty() => (pad_text(p, cmd), false),
                            (Some(_), true) => ("Hold two or more buttons".into(), false),
                            (Some(_), false) => ("Press the keys".into(), false),
                            (None, true) => (pad_text(&b.pad, cmd), !b.pad.is_empty()),
                            (None, false) => (b.keys.as_ref().map_or("None".into(), Keys::to_string), b.keys.is_some()),
                        };
                        let on = recording.is_some();
                        let color = if on { k.accent_hi } else if set { k.text } else { k.muted };
                        let b = Button::new(RichText::new(text).color(color)).truncate().stroke(Stroke::new(1.0, if on { k.accent } else { k.line }));
                        if ui.add_enabled(pad || Listener::SUPPORTED, b.min_size(vec2(button, 34.0))).clicked() {
                            self.problem = None;
                            self.recording = (!on).then(|| Recording { action: a, pad: pad.then(Vec::new) });
                        }
                        let clear = ui.add_enabled(set, Button::new("×").min_size(vec2(34.0, 34.0)));
                        clear.widget_info(|| WidgetInfo::labeled(Role::Button, set, tr(format!("Clear {}", a.label()))));
                        if clear.clicked() {
                            let e = s.hotkeys.bindings.entry(a).or_default();
                            if pad { e.pad.clear() } else { e.keys = None }
                        }
                    }
                });
                let own = self.problem.as_ref().filter(|p| p.0 == a).map(|p| p.1.clone());
                if let Some(p) = own.or_else(|| l.problem(a).filter(|_| b.keys.is_some() && s.hotkeys.enabled)) {
                    ui.label(RichText::new(p).size(12.5).color(k.error));
                }
            }
            ui.add_space(4.0);
            muted(ui, "Esc cancels. Keyboard combinations need Ctrl, Alt or Win, or a function key. The game still receives controller combinations.");
        });
        ui.add_space(GAP - 8.0);
        section(ui, "Controller combinations", |ui| {
            slider(ui, "Hold for", &mut s.hotkeys.hold_s, 0.2..=3.0, " s", 1);
            if ui.button(tr("Restore default hotkeys")).clicked() {
                s.hotkeys = settings::Hotkeys::default();
            }
        });
    }

    fn record(&mut self, ui: &Ui, s: &mut Settings, cmd: &Arc<Commander>) {
        let Some(r) = &mut self.recording else { return };
        ui.ctx().request_repaint();
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.recording = None;
            return;
        }
        let action = r.action;
        match &mut r.pad {
            Some(seen) => {
                let held = cmd.hub.snapshot().devices.iter().fold(0u128, |m, d| m | d.live().state.buttons);
                let down: Vec<u8> = (0..btn::COUNT).filter(|b| held >> b & 1 == 1).collect();
                if down.len() >= seen.len() && !down.is_empty() {
                    *seen = down;
                } else if down.is_empty() && !seen.is_empty() {
                    if seen.len() >= 2 {
                        s.hotkeys.bindings.entry(action).or_default().pad = std::mem::take(seen);
                    } else {
                        self.problem = Some((action, "Hold at least two buttons together.".into()));
                    }
                    self.recording = None;
                }
            }
            None => {
                let pressed = ui.input(|i| {
                    i.events.iter().find_map(|e| match e {
                        Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
                        _ => None,
                    })
                });
                let Some((key, m)) = pressed else { return };
                // egui does not report the Windows key, so it cannot be recorded here.
                let keys = Keys { ctrl: m.ctrl, alt: m.alt, shift: m.shift, win: false, key: key_name(key) };
                match keys.check() {
                    Ok(()) => {
                        for (other, b) in &mut s.hotkeys.bindings {
                            if *other != action && b.keys.as_ref() == Some(&keys) {
                                b.keys = None;
                            }
                        }
                        s.hotkeys.bindings.entry(action).or_default().keys = Some(keys);
                    }
                    Err(e) => self.problem = Some((action, e)),
                }
                self.recording = None;
            }
        }
    }

    fn feedback(&mut self, ui: &mut Ui) {
        section(ui, "Feedback", |ui| {
            ui.add_space(4.0);
            ui.add(Label::new(RichText::new(FEEDBACK).size(18.0)).wrap());
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                super::logo(ui, 64.0);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new(DISCORD).font(semibold(24.0)).color(pal().accent_hi));
                    muted(ui, "Discord");
                });
                ui.add_space(18.0);
                let id = ui.scope_id().with("copied");
                let now = ui.input(|i| i.time);
                let copied = ui.data(|d| d.get_temp::<f64>(id)).is_some_and(|t| now - t < 2.0);
                if ui.add_sized([170.0, 36.0], primary(if copied { "Copied" } else { "Copy Discord name" })).clicked() {
                    ui.ctx().copy_text(DISCORD.to_owned());
                    ui.data_mut(|d| d.insert_temp(id, now));
                }
            });
            ui.add_space(6.0);
        });
        ui.add_space(GAP - 8.0);
        section(ui, "Good to include", |ui| {
            muted(ui, "The name of your controller and how it is connected, your version of PadVoid, what you did and what happened. A screenshot helps too.");
            row(ui, "Version", env!("CARGO_PKG_VERSION"));
            row(ui, "System", format!("{} {}", std::env::consts::OS, std::env::consts::ARCH));
        });
    }

    fn about(&mut self, ui: &mut Ui, s: &mut Settings, u: &mut Updater) {
        section(ui, "PadVoid", |ui| {
            ui.horizontal(|ui| {
                super::logo(ui, 112.0);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.add_space(12.0);
                    ui.label(RichText::new("PadVoid").font(semibold(30.0)));
                    ui.label(RichText::new("Made by VANDAV0ID and Claude").font(semibold(17.0)).color(pal().accent_hi));
                    muted(ui, "Idea, wishes, feedback and logo: VANDAV0ID. Program code: Claude, the AI made by Anthropic.");
                });
            });
            ui.add_space(8.0);
            row(ui, "Version", env!("CARGO_PKG_VERSION"));
            row(ui, "Discord", format!("{DISCORD} (VANDAV0ID, VTninja)"));
            let path = |p: Option<std::path::PathBuf>| p.map_or("-".to_owned(), |p| p.display().to_string());
            row(ui, "Settings file", path(Settings::path()));
            row(ui, "Downloaded data", path(crate::paths::cache()));
        });
        ui.add_space(GAP - 8.0);
        section(ui, "Updates", |ui| updates(ui, s, u));
        ui.add_space(GAP - 8.0);
        section(ui, "Reset", |ui| {
            if self.confirm_reset {
                ui.label(tr("This puts back all colors, hotkeys and other settings."));
                ui.horizontal(|ui| {
                    if ui.add(primary("Reset all settings")).clicked() {
                        *s = Settings::default();
                        self.confirm_reset = false;
                    }
                    if ui.button(tr("Cancel")).clicked() {
                        self.confirm_reset = false;
                    }
                });
            } else if ui.button(tr("Reset all settings")).clicked() {
                self.confirm_reset = true;
            }
        });
    }
}

fn pad_text(b: &[u8], cmd: &Commander) -> String {
    let family = cmd.selected().map_or(Family::XInputCompatible, |d| d.info.family);
    if b.is_empty() { "None".into() } else { b.iter().map(|b| family.button_label(*b)).collect::<Vec<_>>().join(" + ") }
}

/// egui's names, except for keys that [`Keys::virtual_key`] knows under another one.
fn key_name(k: Key) -> String {
    match k {
        Key::ArrowLeft => "Left",
        Key::ArrowRight => "Right",
        Key::ArrowUp => "Up",
        Key::ArrowDown => "Down",
        _ => k.name(),
    }
    .to_owned()
}

fn slider(ui: &mut Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, unit: &str, decimals: usize) {
    ui.horizontal(|ui| {
        cell(ui, 150.0, 30.0, RichText::new(label));
        ui.spacing_mut().slider_width = (ui.available_width() - 90.0).clamp(80.0, 420.0);
        ui.add(Slider::new(v, range).suffix(unit).fixed_decimals(decimals));
    });
}

/// A button that opens a colour picker. The frame keeps dark colours visible.
fn swatch(ui: &mut Ui, c: &mut Rgb) {
    let r = ui.color_edit_button_srgb(c);
    ui.painter().rect_stroke(r.rect, pal().control_radius, Stroke::new(1.0, pal().rim), StrokeKind::Inside);
}

fn text_on(c: Color32) -> Color32 {
    if contrast(Color32::WHITE, c) >= contrast(Color32::BLACK, c) { Color32::WHITE } else { Color32::BLACK }
}

/// A slider whose track shows the colours it leads to.
fn color_slider(ui: &mut Ui, label: &str, v: &mut f32, top: f32, at: impl Fn(f32) -> Color32) -> bool {
    let k = pal();
    let mut changed = false;
    // `horizontal` would be as tall as a button.
    let size = vec2(ui.available_width(), 26.0);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().interact_size.y = 26.0;
        ui.spacing_mut().button_padding = vec2(6.0, 3.0);
        ui.spacing_mut().item_spacing.x = 8.0;
        cell(ui, 76.0, 26.0, RichText::new(label).size(13.0).color(k.muted));
        let (rect, mut r) = ui.allocate_exact_size(vec2(size.x - 76.0 - 56.0 - 2.0 * 8.0, 26.0), Sense::click_and_drag());
        let track = rect.shrink2(vec2(9.0, 7.0));
        if let Some(p) = r.interact_pointer_pos() {
            *v = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            r.mark_changed();
        }
        if r.has_focus() {
            let step = ui.input(|i| f32::from(i8::from(i.key_pressed(Key::ArrowRight)) - i8::from(i.key_pressed(Key::ArrowLeft))));
            if step != 0.0 {
                *v = (*v + step / top).clamp(0.0, 1.0);
                r.mark_changed();
            }
            ui.memory_mut(|m| m.set_focus_lock_filter(r.id, EventFilter { horizontal_arrows: true, ..Default::default() }));
        }
        r.widget_info(|| WidgetInfo::slider(true, f64::from(*v * top), label));
        let p = ui.painter();
        // The rounded ends are plain circles, because a mesh has sharp corners.
        p.circle_filled(track.left_center(), 6.0, at(0.0));
        p.circle_filled(track.right_center(), 6.0, at(1.0));
        let mut mesh = epaint::Mesh::default();
        for i in 0..=48 {
            let t = i as f32 / 48.0;
            let x = lerp(track.x_range().min..=track.x_range().max, t);
            mesh.colored_vertex(pos2(x, track.top()), at(t));
            mesh.colored_vertex(pos2(x, track.bottom()), at(t));
            if i > 0 {
                let n = i * 2;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        p.add(Shape::mesh(mesh));
        let knob = pos2(lerp(track.left()..=track.right(), *v), track.center().y);
        let ring = if r.hovered() || r.has_focus() { k.accent_hi } else { Color32::WHITE };
        p.circle(knob, 9.0, at(*v), Stroke::new(2.5, ring));
        p.circle_stroke(knob, 10.5, Stroke::new(1.0, Color32::from_black_alpha(140)));
        let mut n = *v * top;
        changed = r.changed();
        if ui.add_sized([52.0, 26.0], DragValue::new(&mut n).range(0.0..=top).fixed_decimals(0)).changed() {
            *v = n / top;
            changed = true;
        }
    });
    changed
}

/// Hue, saturation and brightness as well as red, green, blue and a hex code for one colour.
fn color_editor(ui: &mut Ui, id: &str, c: &mut Rgb, default: Rgb) {
    let key = ui.unique_id().with(id);
    // Grey has no hue, so the sliders remember theirs as long as the colour matches.
    let mut hsv = ui
        .data(|d| d.get_temp::<(Rgb, [f32; 3])>(key))
        .filter(|m| m.0 == *c)
        .map_or_else(|| to_hsv(*c), |m| m.1);
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(96.0, 38.0), Sense::hover());
        ui.painter().rect(r, pal().control_radius, color(*c), Stroke::new(1.0, pal().rim), StrokeKind::Inside);
        let field = key.with("hex");
        let own = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
        let mut text = ui.data(|d| d.get_temp::<String>(field)).unwrap_or_else(|| own.clone());
        let r = ui.add(TextEdit::singleline(&mut text).desired_width(86.0).font(TextStyle::Monospace).align(Align2::LEFT_CENTER));
        r.widget_info(|| WidgetInfo::text_edit(true, "", &text, "Hex color"));
        if r.changed()
            && let Some(x) = parse_hex(&text)
        {
            *c = x;
            hsv = to_hsv(x);
        }
        // Keep half-typed text only while the field is in use.
        // egui's lock is not reentrant, so the focus must be known before the data is opened.
        let editing = r.has_focus();
        ui.data_mut(|d| {
            if editing {
                d.insert_temp(field, text);
            } else {
                d.remove::<String>(field);
            }
        });
        if ui.add_enabled(*c != default, Button::new("Default")).clicked() {
            *c = default;
            hsv = to_hsv(default);
        }
    });
    ui.spacing_mut().item_spacing.y = 4.0;
    let [h, sat, v] = hsv;
    let of = |h: f32, s: f32, v: f32| color(from_hsv([h, s, v]));
    let mut moved = color_slider(ui, "Hue", &mut hsv[0], 360.0, |t| of(t, 1.0, 1.0));
    // A dark colour would show no difference between grey and full colour.
    moved |= color_slider(ui, "Saturation", &mut hsv[1], 100.0, |t| of(h, t, v.max(0.5)));
    moved |= color_slider(ui, "Brightness", &mut hsv[2], 100.0, |t| of(h, sat, t));
    if moved {
        *c = from_hsv(hsv);
    }
    ui.add_space(4.0);
    for (i, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
        let mut v = f32::from(c[i]) / 255.0;
        let base = *c;
        let with = |t: f32| {
            let mut x = base;
            x[i] = (t * 255.0).round() as u8;
            color(x)
        };
        if color_slider(ui, name, &mut v, 255.0, with) {
            c[i] = (v * 255.0).round() as u8;
            hsv = to_hsv(*c);
        }
    }
    ui.data_mut(|d| d.insert_temp(key, (*c, hsv)));
}

fn parse_hex(s: &str) -> Option<Rgb> {
    let h = s.trim().trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).ok().filter(|_| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// A picture of a controller with something pressed, so that every colour is visible.
fn sample() -> PadState {
    let mut p = PadState { lt: 0.7, ..Default::default() };
    p.left.x = -0.6;
    p.left.y = 0.5;
    for b in [btn::SOUTH, btn::R1, btn::UP] {
        p.set(b, true);
    }
    p
}

/// `group` is the open one of `Theme::GROUPS`.
fn special(ui: &mut Ui, s: &mut Settings, group: &mut usize) {
    let sp = &mut s.special;
    let today = Date::today();
    let active = sp.active(today);
    let t = ui.input(|i| i.time) as f32;
    section(ui, "Your choice", |ui| {
        ui.horizontal(|ui| {
            if choice(ui, active.is_none(), "My own colors", 130.0) {
                (sp.theme, sp.calendar) = (None, false);
            }
            if choice(ui, sp.calendar, "Follow the calendar", 160.0) {
                sp.calendar = !sp.calendar;
            }
            if sp.calendar
                && let Some(a) = active
            {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("Today: {}", a.label())).color(pal().muted));
            }
        });
        muted(ui, "Special themes cover your own colors without changing them. The input viewer for OBS keeps its colors.");
    });
    ui.add_space(GAP - 8.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (i, (name, list)) in Theme::GROUPS.iter().enumerate() {
            // A dot marks the group of the theme that is on.
            let here = active.is_some_and(|t| list.contains(&t));
            if choice(ui, *group == i, &format!("{name}{}", if here { " •" } else { "" }), 92.0) {
                *group = i;
            }
        }
    });
    let (name, list) = Theme::GROUPS[(*group).min(Theme::GROUPS.len() - 1)];
    let mut pick = None;
    section(ui, name, |ui| {
        let gap = 12.0;
        let columns = ((ui.available_width() + gap) / (196.0 + gap)).floor().clamp(1.0, 4.0);
        let w = ((ui.available_width() - gap * (columns - 1.0)) / columns).floor();
        ui.spacing_mut().item_spacing = Vec2::splat(gap);
        for line in list.chunks(columns as usize) {
            ui.horizontal(|ui| {
                for theme in line {
                    if decor::tile(ui, vec2(w, (w * 0.62).min(190.0) + 30.0), *theme, active == Some(*theme), t) {
                        pick = Some(*theme);
                    }
                }
            });
        }
        let note = match name {
            "Games" | "Movies" | "Memes" => "All scenes, names and texts here are PadVoid's own. Hold the mouse over a theme to see whose fans it is for.",
            "Countries" => "Made with love for every country in the list. Also for Sweden, but do not tell anybody.",
            _ => "",
        };
        if !note.is_empty() {
            muted(ui, note);
        }
    });
    if pick.is_some() {
        (sp.theme, sp.calendar) = (pick, false);
    }
    if !matches!(name, "Seasons" | "Holidays") {
        ui.add_space(GAP - 8.0);
        section(ui, "Humor", |ui| {
            switch(
                ui,
                &mut sp.smash_jokes,
                "Remarks and odd units",
                "A line below the logo and your measurements in strange units on the Live tab. Presses on your controller move something in every scene, and so do clicks on it.",
            );
            if name == "Countries" {
                switch(ui, &mut sp.jokes, "Norwegian humor", "The same for the theme Norge, in Norwegian. Click the moose for the next remark.");
            }
        });
    }
    ui.add_space(GAP - 8.0);
    section(ui, "Decorations", |ui| {
        switch(ui, &mut sp.decorations, "Show decorations", "A scene in the list on the left, a garland, and things that fall behind the cards.");
        if sp.decorations {
            switch(ui, &mut sp.moving, "Let them move", "");
            let mut amount = sp.amount * 100.0;
            slider(ui, "Amount", &mut amount, 0.0..=100.0, "%", 0);
            sp.amount = amount / 100.0;
        }
    });
}

fn looks(ui: &mut Ui, s: &mut Settings) {
    if let Some(t) = s.special.active(Date::today()) {
        section(ui, "A special theme is on", |ui| {
            ui.horizontal(|ui| {
                ui.label(tr(format!("{} covers the colors below.", t.label())));
                if ui.button(tr("Use my own colors")).clicked() {
                    (s.special.theme, s.special.calendar) = (None, false);
                }
            });
        });
        ui.add_space(GAP - 8.0);
    }
    let l = &mut s.looks;
    section(ui, "Color themes", |ui| {
        ui.horizontal_wrapped(|ui| {
            for (name, main, accent) in PRESETS {
                let on = l.main == main && l.accent == accent;
                let (r, response) = ui.allocate_exact_size(vec2(112.0, 58.0), Sense::click());
                response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, tr(name)));
                let line = if on || response.hovered() { color(accent) } else { pal().rim };
                let p = ui.painter();
                p.rect(r, pal().control_radius, color(main), Stroke::new(if on { 2.0 } else { 1.0 }, line), StrokeKind::Inside);
                p.circle_filled(r.left_center() + vec2(20.0, 0.0), 7.0, color(accent));
                p.text(r.left_center() + vec2(36.0, 0.0), Align2::LEFT_CENTER, tr(name), semibold(13.5), text_on(color(main)));
                if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    (l.main, l.accent) = (main, accent);
                }
            }
        });
    });
    ui.add_space(GAP - 8.0);
    let half = ((ui.available_width() - GAP) / 2.0).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(half, 304.0), "Main color", |ui| color_editor(ui, "main", &mut l.main, DEFAULT_MAIN));
        card(ui, vec2(half, 304.0), "Accent color", |ui| color_editor(ui, "accent", &mut l.accent, DEFAULT_ACCENT));
    });
    if contrast(color(l.main), color(l.accent)) < 1.6 {
        ui.label(RichText::new("The two colors are very similar, so buttons and sticks are hard to see.").color(pal().error));
    }
    ui.add_space(GAP - 8.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(half, 470.0), "Drawn controller", |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 190.0), Sense::hover());
            let skin = Skin::app(l.real_button_colors);
            pad_art::controller(ui.painter(), r, &sample(), &Pad::sample(BodyShape::Xbox, Family::XboxSeries), &skin, None);
            switch(ui, &mut l.real_button_colors, "Original button colors", "");
            let mut own = l.body.is_some();
            if switch(ui, &mut own, "Own controller color", "") {
                l.body = own.then_some([214, 219, 228]);
            }
            if let Some(b) = &mut l.body {
                ui.add_space(4.0);
                let mut v = b.map(|x| f32::from(x) / 255.0);
                ui.spacing_mut().item_spacing.y = 4.0;
                for (i, name) in ["Red", "Green", "Blue"].into_iter().enumerate() {
                    let base = *b;
                    let with = |t: f32| {
                        let mut x = base;
                        x[i] = (t * 255.0).round() as u8;
                        color(x)
                    };
                    if color_slider(ui, name, &mut v[i], 255.0, with) {
                        b[i] = (v[i] * 255.0).round() as u8;
                    }
                }
            }
        });
        card(ui, vec2(half, 470.0), "Shape and effects", |ui| {
            let mut radius = f32::from(l.radius);
            slider(ui, "Corner radius", &mut radius, 0.0..=28.0, " px", 0);
            l.radius = radius as u8;
            // Changing the size while dragging would move the slider away from the mouse.
            let id = ui.unique_id().with("scale");
            let mut scale = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(l.scale * 100.0);
            ui.horizontal(|ui| {
                cell(ui, 150.0, 30.0, RichText::new("Size of everything"));
                ui.spacing_mut().slider_width = (ui.available_width() - 90.0).clamp(80.0, 420.0);
                let r = ui.add(Slider::new(&mut scale, 70.0..=160.0).suffix("%").step_by(5.0).fixed_decimals(0));
                if r.dragged() || r.has_focus() && r.changed() {
                    ui.data_mut(|d| d.insert_temp(id, scale));
                } else if (scale / 100.0 - l.scale).abs() > 1e-3 {
                    l.scale = scale / 100.0;
                    ui.data_mut(|d| d.remove::<f32>(id));
                }
            });
            let mut stick = l.stick_size * 100.0;
            slider(ui, "Stick circle size", &mut stick, 60.0..=100.0, "%", 0);
            l.stick_size = stick / 100.0;
            slider(ui, "Stick outline", &mut l.outline_width, 1.0..=6.0, " px", 1);
            let mut trail = f32::from(l.trail);
            slider(ui, "Stick trail", &mut trail, 0.0..=200.0, "", 0);
            l.trail = trail as u16;
            switch(ui, &mut l.glow, "Glow around stick lines", "");
            switch(ui, &mut l.cycle, "RGB color cycle", "The accent color moves slowly through all hues.");
            if l.cycle {
                slider(ui, "One round takes", &mut l.cycle_s, 4.0..=120.0, " s", 0);
            }
            ui.add_space(4.0);
            if ui.button(tr("Restore default looks")).clicked() {
                *l = settings::Looks::default();
            }
        });
    });
}

fn parts(ui: &mut Ui, s: &mut Settings) {
    let p = &mut s.parts;
    let half = ((ui.available_width() - GAP) / 2.0).floor();
    let group = |ui: &mut Ui, size: Vec2, title: &str, items: &mut [(&mut bool, &str, &str)]| {
        card(ui, size, title, |ui| {
            ui.add_space(2.0);
            for (on, name, hint) in items {
                switch(ui, on, name, hint);
            }
        });
    };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        group(ui, vec2(half, if half < 420.0 { 466.0 } else { 444.0 }), "Live tab", &mut [
            (&mut p.controller, "Controller picture", ""),
            (&mut p.layout_menu, "Layout menu below the picture", ""),
            (&mut p.polling, "Polling rate", ""),
            (&mut p.triggers, "Triggers", ""),
            (&mut p.sticks, "Sticks", ""),
            (&mut p.gates, "Stick gate, notches and deadzone", ""),
            (&mut p.buttons, "Buttons and clicks", ""),
            (&mut p.gyro, "Gyroscope", "Shown for controllers that send motion data."),
            (&mut p.vibration, "Vibration", "Shown for controllers whose motors PadVoid can reach."),
            (&mut p.functions, "Functions to test", ""),
        ]);
        group(ui, vec2(half, if half < 420.0 { 512.0 } else { 490.0 }), "Sticks and gyro", &mut [
            (&mut p.sticks_tab, "Sticks tab", "The full analysis with large circles."),
            (&mut p.stick_details, "Figures below the circles", ""),
            (&mut p.directions, "Furthest tilt by direction", ""),
            (&mut p.checks, "Checks", "Snapping, deadzone, center skip, resolution and range."),
            (&mut p.snapback, "Snapback viewer", ""),
            (&mut p.gyro_tab, "Gyro tab", "Angles, curves and tests for controllers that send motion data."),
        ]);
    });
    ui.add_space(GAP - 8.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        group(ui, vec2(half, 392.0), "Readings", &mut [
            (&mut p.voltage, "Signal voltages", "Calculated from the position, see Function."),
            (&mut p.bit_depth, "Resolution in bits", ""),
            (&mut p.data_rate, "Data rate", ""),
            (&mut p.lab, "Lab values from Gamepadla", ""),
        ]);
        group(ui, vec2(half, 392.0), "Other tabs and lists", &mut [
            (&mut p.smash_tab, "Smash page", "Its button on the left. Tools for Super Smash Bros. Melee and Project+."),
            (&mut p.latency_tab, "Latency tab", ""),
            (&mut p.device_tab, "Device tab", ""),
            (&mut p.usb_port, "USB port and its warnings", ""),
            (&mut p.notes, "Remarks about odd results", "A small chip at the top that counts them."),
            (&mut p.raw_report, "Last raw report", ""),
            (&mut p.offline, "Paired controllers that are off", ""),
        ]);
    });
}

/// What is known about newer versions, and what may happen by itself.
fn updates(ui: &mut Ui, s: &mut Settings, u: &mut Updater) {
    let state = u.state();
    let own = env!("CARGO_PKG_VERSION");
    let (text, more) = match &state {
        State::Idle => ("No check yet".to_owned(), String::new()),
        State::Looking => ("Looking for a new version".to_owned(), String::new()),
        State::Current if u.updated() => (format!("PadVoid was updated to {own}"), String::new()),
        State::Current => ("PadVoid is up to date".to_owned(), String::new()),
        State::Found(r) => (format!("PadVoid {} is available", r.version), String::new()),
        State::Loading(r, done) => (format!("Downloading PadVoid {}: {:.0}%", r.version, done * 100.0), String::new()),
        State::Ready(r) => (
            format!("PadVoid {} is ready", r.version),
            tr("It was downloaded and checked, and starts the next time you open PadVoid.").to_string(),
        ),
        State::Failed(_, why) => {
            let why = tr(why.as_str());
            let mut letters = why.chars();
            let first = letters.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            ("The update did not work this time".to_owned(), format!("{first}{}.", letters.as_str().trim_end_matches('.')))
        }
    };
    // One group, so that the switches below keep their place in the count when the text changes.
    ui.vertical(|ui| {
        ui.label(RichText::new(text).font(semibold(16.0)).color(if matches!(state, State::Ready(_) | State::Found(_)) { pal().accent_hi } else { pal().text }));
        if !more.is_empty() {
            muted(ui, &more);
        }
        if let State::Loading(_, done) = state {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(420.0), 10.0), Sense::hover());
            super::pad_view::bar(ui.painter(), r, done);
        }
    });
    let there = matches!(&state, State::Found(r) | State::Failed(Some(r), _) if update::can_install() && r.file.is_some());
    ui.horizontal(|ui| {
        let ready = matches!(state, State::Ready(_));
        if ready && ui.add(primary("Restart and update")).clicked() {
            u.restart();
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        if there && ui.add(primary("Update now")).clicked() {
            u.get();
        }
        let busy = matches!(state, State::Looking | State::Loading(..));
        if !ready && ui.add_enabled(!busy, Button::new("Check now")).clicked() {
            u.check_now(s.online.install);
        }
        let page = match &state {
            State::Found(r) | State::Loading(r, _) | State::Ready(r) | State::Failed(Some(r), _) => r.page.as_str(),
            _ => update::PAGE,
        };
        ui.hyperlink_to(tr("What is new"), page);
    });
    ui.add_space(4.0);
    switch(ui, &mut s.online.updates, "Look for new versions", "PadVoid asks GitHub when it starts, at most every six hours.");
    if s.online.updates && update::can_install() {
        let changed = switch(
            ui,
            &mut s.online.install,
            "Install them automatically",
            "PadVoid downloads a new version, checks it and uses it from the next start on. Your settings stay as they are.",
        );
        if changed && s.online.install && there {
            u.get();
        }
    } else if s.online.updates {
        muted(ui, "On this system, PadVoid only tells you about a new version.");
    }
}

fn function(ui: &mut Ui, s: &mut Settings) {
    let f = &mut s.function;
    section(ui, "Polling rate", |ui| {
        slider(ui, "Average over", &mut f.rate_window_s, 1.0..=30.0, " s", 0);
        slider(ui, "Update number every", &mut f.rate_refresh_s, 0.2..=5.0, " s", 1);
        muted(ui, "A longer average is calmer. A shorter one reacts sooner when the rate really changes. Pauses are left out.");
    });
    ui.add_space(GAP - 8.0);
    section(ui, "Signal voltages", |ui| {
        ui.horizontal(|ui| {
            for v in [1.8f32, 3.3, 5.0] {
                if choice(ui, (f.voltage - v).abs() < 0.01, &format!("{v} V"), 70.0) {
                    f.voltage = v;
                }
            }
        });
        slider(ui, "Supply voltage", &mut f.voltage, 1.0..=5.5, " V", 2);
        muted(
            ui,
            "Controllers send positions, never real voltages. PadVoid shows what a sensor with this supply voltage would \
             put out at the same position. 3.3 V is an assumption. Use a multimeter to measure the real supply.",
        );
    });
    ui.add_space(GAP - 8.0);
    section(ui, "Gyroscope", |ui| {
        switch(ui, &mut f.correct_gyro_drift, "Correct drift", "Removes the drift measured while the controller lies still, so the picture does not turn by itself.");
    });
    ui.add_space(GAP - 8.0);
    section(ui, "Window", |ui| {
        switch(ui, &mut f.on_top, "Keep PadVoid above other windows", "");
    });
}

fn viewer_section(ui: &mut Ui, s: &mut Settings, cmd: &Arc<Commander>) {
    let shown = s.clone();
    let v = &mut s.viewer;
    let half = ((ui.available_width() - GAP) / 2.0).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(half, 470.0), "Window for OBS", |ui| {
            muted(ui, "A separate window that shows only your controller on a plain background. In OBS, add a Window Capture of \"PadVoid Viewer\" and give it a Chroma Key filter.");
            ui.add_space(4.0);
            let open = cmd.viewer_open(Viewer::Controller);
            if ui.add(primary(if open { "Close input viewer" } else { "Open input viewer" })).clicked() {
                cmd.run(Action::ToggleViewer, None);
            }
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ui.available_height() - 4.0), Sense::hover());
            let (pad, state, paths, turned, values) = match cmd.selected() {
                Some(d) => {
                    let l = d.live();
                    let pad = viewer::pad_for(&d.info, &shown);
                    let values = viewer::values(&l, &d.info, &pad, v, std::time::Instant::now());
                    (pad, l.state.clone(), [l.left.edge.clone(), l.right.edge.clone()], l.state.motion.map(|_| l.gyro.q), values)
                }
                None => {
                    let shape = if v.shape == BodyShape::Auto { BodyShape::Xbox } else { v.shape };
                    let mut values = Vec::new();
                    if v.stick_values {
                        values.extend([("Left stick", "-0.60  +0.50"), ("Right stick", "+0.00  +0.00")]);
                    }
                    if v.clicks {
                        values.push(("Clicks per second", "A  7"));
                    }
                    if v.inputs_per_minute {
                        values.push(("Inputs per minute", "284"));
                    }
                    let values = values.into_iter().map(|(a, b)| (a.to_owned(), b.to_owned())).collect();
                    (Pad::sample(shape, Family::XboxSeries), sample(), [Outline::default(), Outline::default()], Some([0.96, 0.22, 0.15, 0.08]), values)
                }
            };
            let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            viewer::draw(&p, r, v, &state, &pad, [&paths[0], &paths[1]], turned, &values);
        });
        card(ui, vec2(half, 470.0), "Colors", |ui| {
            backgrounds(ui, &mut v.background);
            for (name, c) in [("Controller", &mut v.body), ("Lines and symbols", &mut v.line), ("Buttons and wells", &mut v.parts), ("Pressed", &mut v.accent)] {
                ui.horizontal(|ui| {
                    cell(ui, 150.0, 30.0, RichText::new(name));
                    swatch(ui, c);
                });
            }
            switch(ui, &mut v.real_button_colors, "Original button colors", "Always on in compact layouts. Colors that OBS would remove become paler.");
            let close = [v.body, v.line, v.parts, v.accent].iter().any(|c| near(*c, v.background));
            if close {
                ui.label(RichText::new("A color is close to the background, so OBS may remove it too.").size(13.0).color(pal().error));
            }
            slider(ui, "Line width", &mut v.outline_width, 1.0..=8.0, " px", 1);
            if ui.button(tr("Restore default viewer")).clicked() {
                *v = settings::Viewer::default();
            }
        });
    });
    ui.add_space(GAP - 8.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(half, 556.0), "What it shows", |ui| {
            switch(ui, &mut v.controller, "Controller picture", "Off leaves only the values, which then fill the window.");
            switch(ui, &mut v.big_sticks, "Large sticks", "");
            switch(ui, &mut v.gyro, "Turning controller", "For controllers that send motion data.");
            switch(ui, &mut v.stick_values, "Stick values", "Position of both sticks from -1 to +1.");
            switch(ui, &mut v.clicks, "Clicks per second", "Follows the button that is clicked the most.");
            switch(ui, &mut v.inputs_per_minute, "Inputs per minute", "Counts presses, trigger pulls and stick directions of the last minute.");
            switch(ui, &mut v.stick_paths, "Traced outer edge of the sticks", "");
            switch(ui, &mut v.filled, "Filled body", "Off shows only the outline.");
            switch(ui, &mut v.dark_compact, "Dark buttons in compact layouts", "Easier to see on a bright game. Off lets the game show through.");
            if !(v.controller || v.big_sticks || v.gyro || v.stick_values || v.clicks || v.inputs_per_minute) {
                muted(ui, "Everything is off, so the window stays empty.");
            }
        });
        card(ui, vec2(half, 556.0), "Layout and window", |ui| {
            ui.horizontal(|ui| {
                cell(ui, 70.0, 34.0, RichText::new("Layout"));
                if let Some(shape) = layout_menu(ui, "viewer-layout", v.shape, "Same as on the Live tab", 230.0) {
                    v.shape = shape;
                }
            });
            muted(ui, "Choose a layout here only if the viewer should differ from the Live tab.");
            switch(ui, &mut v.border, "Title bar", "Without it, drag the picture to move the window and use the mouse wheel to resize it. Esc closes it.");
            switch(ui, &mut v.on_top, "Keep above other windows", "");
        });
    });
}

/// Three backgrounds that OBS can remove, and a free choice.
fn backgrounds(ui: &mut Ui, c: &mut Rgb) {
    ui.label(RichText::new("Background").size(13.0).color(pal().muted));
    ui.horizontal(|ui| {
        for (name, key) in [("Green", [0, 255, 0]), ("Blue", [0, 0, 255]), ("Magenta", [255, 0, 255])] {
            if choice(ui, *c == key, name, 74.0) {
                *c = key;
            }
        }
        swatch(ui, c);
    });
}

fn key_viewer_section(ui: &mut Ui, s: &mut Settings, cmd: &Arc<Commander>) {
    let iso = s.keyboard.iso.unwrap_or_else(|| cmd.backend.key_name(0x2B).is_some_and(|n| n != "\\"));
    let v = &mut s.key_viewer;
    let half = ((ui.available_width() - GAP) / 2.0).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(half, 470.0), "Keyboard and mouse for OBS", |ui| {
            muted(ui, "A window of its own, next to the one for controllers. In OBS, add a Window Capture of \"PadVoid KBM Viewer\" and give it a Chroma Key filter.");
            ui.add_space(4.0);
            let open = cmd.viewer_open(Viewer::Keys);
            if ui.add(primary(if open { "Close KBM viewer" } else { "Open KBM viewer" })).clicked() {
                cmd.run(Action::ToggleKeyViewer, None);
            }
            let note = "It also reads keys while a game is in front, but only as long as it is open. Everything you type is visible in it, so close it before you enter a password.";
            let below = ui.painter().layout(tr(note), regular(13.0), Color32::WHITE, ui.available_width()).size().y;
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), ui.available_height() - below - 14.0), Sense::hover());
            let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            let mut names = key_viewer::Names::default();
            names.fill(cmd.backend.as_ref(), v.set.caps(iso).iter().map(|c| c.key).chain([0x2A, 0x11]));
            key_viewer::draw(&p, r, v, iso, &key_viewer::State::sample(v), &names);
            muted(ui, note);
        });
        card(ui, vec2(half, 470.0), "What it shows", |ui| {
            switch(ui, &mut v.keyboard, "Keyboard", "");
            ui.add_enabled_ui(v.keyboard, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for (set, name) in KeySet::ALL {
                        if choice(ui, v.set == set, name, 0.0) {
                            v.set = set;
                        }
                    }
                });
            });
            ui.add_space(4.0);
            switch(ui, &mut v.mouse, "Mouse", "");
            ui.add_enabled_ui(v.mouse, |ui| {
                switch(ui, &mut v.movement, "Movement of the mouse", "A ring in the mouse shows direction and speed.");
                switch(ui, &mut v.mouse_left, "Mouse to the left of the keys", "");
            });
            switch(ui, &mut v.per_second, "Keys per second", "");
            switch(ui, &mut v.per_minute, "Keys per minute", "");
            switch(ui, &mut v.clicks, "Clicks per second", "");
            switch(ui, &mut v.speed, "Mouse speed", "Uses the DPI that is set on the Mouse page.");
            if !(v.keyboard || v.mouse || v.per_second || v.per_minute || v.clicks || v.speed) {
                muted(ui, "Everything is off, so the window stays empty.");
            }
        });
    });
    ui.add_space(GAP - 8.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(half, 412.0), "Colors", |ui| {
            backgrounds(ui, &mut v.background);
            for (name, c) in [("Keys and buttons", &mut v.keys), ("Mouse", &mut v.body), ("Lines", &mut v.line), ("Letters", &mut v.letters), ("Pressed", &mut v.accent)] {
                ui.horizontal(|ui| {
                    cell(ui, 150.0, 30.0, RichText::new(name));
                    swatch(ui, c);
                });
            }
            if [v.keys, v.body, v.line, v.letters, v.accent].iter().any(|c| near(*c, v.background)) {
                ui.label(RichText::new("A color is close to the background, so OBS may remove it too.").size(13.0).color(pal().error));
            }
            slider(ui, "Line width", &mut v.outline_width, 1.0..=6.0, " px", 1);
            if ui.button(tr("Restore default viewer")).clicked() {
                *v = settings::KeyViewer::default();
            }
        });
        card(ui, vec2(half, 412.0), "Keys, mouse and window", |ui| {
            switch(ui, &mut v.depth, "Depth of the keys", "For keyboards with magnetic keys that report it.");
            slider(ui, "Sensitivity of the ring", &mut v.movement_scale, 0.2..=5.0, " x", 1);
            switch(ui, &mut v.border, "Title bar", "Without it, drag the picture to move the window and use the mouse wheel to resize it. Esc closes it.");
            switch(ui, &mut v.on_top, "Keep above other windows", "");
            muted(ui, "Games that run as administrator hide their input from normal programs. PadVoid then has to run as administrator too.");
        });
    });
}

/// A menu with all layouts. `auto` describes what happens without a choice.
pub fn layout_menu(ui: &mut Ui, id: &str, now: BodyShape, auto: &str, width: f32) -> Option<BodyShape> {
    let mut picked = None;
    let shown = if now == BodyShape::Auto { auto } else { now.label() };
    let menu = ComboBox::from_id_salt(id).width(width).truncate().height(520.0).selected_text(tr(shown));
    let r = ui.scope(|ui| {
        // The menu itself only knows a smallest width.
        ui.set_max_width(width);
        menu.show_ui(ui, |ui| {
        if ui.selectable_label(now == BodyShape::Auto, tr(auto)).clicked() {
            picked = Some(BodyShape::Auto);
        }
        for shape in BodyShape::ALL {
            if shape == BodyShape::OutlinePad {
                ui.separator();
            }
            if ui.selectable_label(now == shape, tr(shape.label())).clicked() {
                picked = Some(shape);
            }
        }
        if id == "layout" && ui.selectable_label(now == BodyShape::Axes, tr(BodyShape::Axes.label())).clicked() {
            picked = Some(BodyShape::Axes);
        }
        })
    }).inner;
    r.response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, tr(format!("Layout: {shown}"))));
    picked
}

/// Chroma key filters remove everything within a certain distance from the key colour.
fn near(a: Rgb, b: Rgb) -> bool {
    let ([ah, asat, av], [bh, bsat, bv]) = (to_hsv(a), to_hsv(b));
    let hue = (ah - bh).abs().min(1.0 - (ah - bh).abs());
    if bsat < 0.2 { (av - bv).abs() < 0.2 && asat < 0.2 } else { hue < 0.12 && asat > 0.35 && av > 0.35 }
}

fn language(ui: &mut Ui, s: &mut Settings) {
    let c = pal();
    section(ui, "Language", |ui| {
        muted(ui, "English is the default. Choose another language here, and everything changes at once.");
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            for (lang, name, english) in Lang::ALL {
                let on = s.language == lang;
                let (r, response) = ui.allocate_exact_size(vec2(178.0, 62.0), if lang.readable() { Sense::click() } else { Sense::hover() });
                response.widget_info(|| WidgetInfo::selected(Role::Button, lang.readable(), on, english));
                let (fill, line) = match () {
                    () if on => (c.accent_dim, c.accent),
                    () if response.hovered() && lang.readable() => (c.hover, c.line),
                    () => (c.raised, c.line),
                };
                ui.painter().rect(r, c.radius, fill, Stroke::new(1.0, line), StrokeKind::Inside);
                let ink = if lang.readable() { c.text } else { c.muted };
                ui.painter().text(r.left_center() + vec2(14.0, -10.0), Align2::LEFT_CENTER, name, semibold(15.0), ink);
                ui.painter().text(r.left_center() + vec2(14.0, 12.0), Align2::LEFT_CENTER, english, regular(12.0), c.muted);
                if response.clicked() {
                    s.language = lang;
                }
                if !lang.readable() {
                    response.on_hover_text(tr("This computer has no font with these letters. On Linux, the Noto CJK and Noto Devanagari fonts have them."));
                }
            }
        });
        ui.add_space(4.0);
        muted(ui, "Longer explanations, game terms and jokes can stay in English.");
    });
}

fn online(ui: &mut Ui, s: &mut Settings) {
    section(ui, "gamepadla.com", |ui| {
        switch(
            ui,
            &mut s.online.gamepadla,
            "Show lab data for your controller",
            "Latency, stick tests and specifications that no program can measure on your PC. PadVoid opens the page of your model at most once a week.",
        );
        ui.hyperlink_to(tr("Open gamepadla.com"), "https://gamepadla.com/");
    });
    ui.add_space(GAP - 8.0);
    section(ui, "gamepadcontroller.com", |ui| {
        switch(
            ui,
            &mut s.online.gamepadcontroller,
            "Read the controller function list",
            "Decides which functions the test list shows for each controller. PadVoid reads the list at most once a month. When this is off, it uses a built-in list.",
        );
        ui.hyperlink_to(tr("Open gamepadcontroller.com"), crate::features::SITE);
    });
    ui.add_space(GAP - 8.0);
    section(ui, "What is sent", |ui| {
        muted(ui, "Both sites see your internet address, like for any visit, and the name PadVoid. Your controller's serial number and ID are never sent. The address of a Gamepadla page contains the model name.");
        ui.add_space(4.0);
        muted(ui, "GitHub sees the same two things when PadVoid looks for a new version. You can turn that off under About.");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_codes() {
        assert_eq!(parse_hex("#2F7DFF"), Some(DEFAULT_ACCENT));
        assert_eq!(parse_hex(" 2f7dff "), Some(DEFAULT_ACCENT));
        for bad in ["", "#FFF", "#GGGGGG", "+2F7DF", "#2F7DFFF"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }

    #[test]
    fn every_key_name_is_understood() {
        for k in [Key::A, Key::Num7, Key::F6, Key::ArrowUp, Key::Home, Key::PageDown, Key::Space, Key::Insert] {
            let keys = Keys { ctrl: true, alt: false, shift: true, win: false, key: key_name(k) };
            assert!(keys.check().is_ok(), "{}", keys.key);
            assert_eq!(keys.to_string().parse::<Keys>().unwrap(), keys);
        }
    }

    #[test]
    fn default_viewer_colors_survive_the_key() {
        let v = settings::Viewer::default();
        for bg in [[0, 255, 0], [255, 0, 255]] {
            assert!([v.body, v.line, v.parts, v.accent].iter().all(|c| !near(*c, bg)));
        }
        assert!(near([108, 194, 74], [0, 255, 0]));
    }
}
