//! Controller picture, polling rate, triggers, sticks, buttons, gyroscope, vibration and test list.

use super::words::{Button, Label, RichText, tr};
use super::online::{self, Functions, Lab};
use super::pad_art;
use super::pad_view::{self, Skin, StickLook};
use super::theme::*;
use super::{Click, View, data_rate, resolution_text};
use crate::gate::{self, Dead, Gate, StickSetup, Surround};
use crate::layouts::{Pad, PadChoice};
use crate::model::{DeviceInfo, InputApi, Stick, btn};
use crate::settings::{Settings, Shape};
use crate::smash::Scale;
use crate::special::{self, Date, Theme};
use crate::stick::{StepMeter, StickTracker, axis_volts};
use crate::usb::UsbPort;
use eframe::egui::*;
use std::collections::VecDeque;

pub struct Scene<'a> {
    pub info: &'a DeviceInfo,
    pub v: &'a View,
    pub s: &'a Settings,
    pub lab: &'a Lab,
    pub functions: &'a Functions,
    pub pad: &'a Pad,
    /// What is known about the USB port, and how often the controller vanished lately.
    pub port: Option<&'a UsbPort>,
    pub drops: usize,
}

/// What the user asked for on this tab.
#[derive(Default)]
pub struct Wish {
    pub recenter: bool,
    /// A new layout or new buttons for this controller.
    pub choice: Option<PadChoice>,
    pub vibration: Option<[f32; 2]>,
    /// The motors run for as long as this is set in every frame.
    pub buzz: Option<[f32; 2]>,
}

/// Asks for one drawn button after the other.
pub struct Wizard {
    model: String,
    spots: Vec<(u8, &'static str)>,
    at: usize,
    /// Buttons that were down before. Only a new press counts.
    before: u128,
    found: PadChoice,
}

impl Scene<'_> {
    /// Gate and deadzone of the left (0) or right (1) stick.
    pub fn surround(&self, side: usize) -> Surround {
        if !self.s.parts.gates {
            return Surround::default();
        }
        let t = if side == 0 { &self.v.left } else { &self.v.right };
        let setup = self.s.pads.get(&self.info.model_key()).map_or(StickSetup::default(), |c| c.sticks[side]);
        let units = Scale::of(self.info, self.s.smash.scale);
        Surround::new(setup, self.pad.shape, self.info.family, side == 1, units, &t.edge, &t.hole)
    }
}

/// Height of [`setup`], with the space above it.
pub const SETUP: f32 = 84.0;

/// Menus for the gate and the deadzone of one stick.
pub fn setup(ui: &mut Ui, x: &Scene, side: usize) -> Option<PadChoice> {
    let now = x.s.pads.get(&x.info.model_key()).cloned().unwrap_or_default();
    let mut new = now.clone();
    let s = &mut new.sticks[side];
    let around = x.surround(side);
    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
    ui.horizontal(|ui| {
        cell(ui, 70.0, 34.0, RichText::new("Gate").size(13.0).color(pal().muted)).on_hover_text(
            tr("The opening that stops the stick. PadVoid picks it from the controller, or from the edge once you have rolled the stick around it."),
        );
        let auto = format!("Automatic ({})", around.gate.label());
        let shown = if s.gate == Gate::Auto { auto.as_str() } else { s.gate.label() };
        let width = ui.available_width().min(300.0);
        let menu = ComboBox::from_id_salt(("gate", side)).width(width).height(340.0).truncate().selected_text(tr(shown)).show_ui(ui, |ui| {
            ui.selectable_value(&mut s.gate, Gate::Auto, tr(Gate::Auto.label()));
            for g in Gate::ALL {
                ui.selectable_value(&mut s.gate, g, tr(g.label()));
            }
        });
        menu.response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, tr(format!("Gate: {}", s.gate.label()))));
    });
    ui.horizontal(|ui| {
        cell(ui, 70.0, 34.0, RichText::new("Deadzone").size(13.0).color(pal().muted)).on_hover_text(
            tr("The area in the middle that counts as no movement. A square one works on each axis alone, as in Melee. Automatic shows what the controller hides itself."),
        );
        let auto = format!("Automatic ({})", around.dead.label());
        let shown = if s.dead == Dead::Auto { auto.as_str() } else { s.dead.label() };
        let by_hand = matches!(s.dead, Dead::Round | Dead::Square);
        let width = (ui.available_width().min(300.0) - if by_hand { 74.0 } else { 0.0 }).max(60.0);
        let menu = ComboBox::from_id_salt(("dead", side)).width(width).truncate().selected_text(tr(shown)).show_ui(ui, |ui| {
            ui.selectable_value(&mut s.dead, Dead::Auto, tr(Dead::Auto.label()));
            for d in Dead::ALL {
                ui.selectable_value(&mut s.dead, d, tr(d.label()));
            }
        });
        menu.response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, tr(format!("Deadzone: {}", s.dead.label()))));
        if by_hand {
            let mut percent = s.size * 100.0;
            let size = DragValue::new(&mut percent).range(1.0..=60.0).speed(0.25).max_decimals(1).suffix("%");
            if ui.add_sized([66.0, 34.0], size).on_hover_text(tr("Size of the deadzone. Drag, or click to type.")).changed() {
                s.size = percent / 100.0;
            }
        }
    });
    (new != now).then_some(new)
}

impl Wizard {
    fn new(x: &Scene, now: PadChoice) -> Self {
        Self { model: x.info.model_key(), spots: x.pad.spots(), at: 0, before: u128::MAX, found: now }
    }

    /// The drawn button that is asked for, if this controller is being set up.
    pub fn wanted(&self, info: &DeviceInfo) -> Option<u8> {
        (self.model == info.model_key()).then(|| self.spots.get(self.at).map(|s| s.0)).flatten()
    }

    /// Takes the next press. Returns true after the last button.
    fn step(&mut self, buttons: u128) -> bool {
        let new = buttons & !self.before;
        self.before = buttons;
        if new != 0
            && let Some((spot, _)) = self.spots.get(self.at)
        {
            self.found.buttons.insert(*spot, new.trailing_zeros() as u8);
            self.at += 1;
        }
        self.at >= self.spots.len()
    }
}

pub fn show(ui: &mut Ui, x: &Scene, trails: &[VecDeque<Stick>; 2], wizard: &mut Option<Wizard>) -> Wish {
    let mut wish = Wish::default();
    let (info, v, parts) = (x.info, x.v, &x.s.parts);
    let w = ui.available_width();
    let has_picture = x.pad.shape != Shape::Axes;
    let triggers_on = parts.triggers && info.layout.triggers;
    let mut choice = None;
    let mut picture = |ui: &mut Ui, size: Vec2| {
        card(ui, size, if has_picture { "Controller" } else { "Axes" }, |ui| {
            let mut r = ui.available_rect_before_wrap();
            // Box controllers have two more buttons, which need a second line in a narrow window.
            let second = if x.pad.shape.is_box() && wizard.is_none() && r.width() < 640.0 { 42.0 } else { 0.0 };
            let menu = Rect::from_min_max(pos2(r.left(), r.bottom() - 34.0 - second), r.max);
            if parts.layout_menu {
                r.max.y -= 44.0 + second;
            }
            if has_picture {
                let skin = Skin::app(x.s.looks.real_button_colors);
                pad_art::controller(ui.painter(), r, &v.state, x.pad, &skin, None);
            } else {
                let mut inner = ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::top_down(Align::Min)));
                axes(&mut inner, info, v);
            }
            if parts.layout_menu {
                let direction = if second > 0.0 { Layout::top_down(Align::Min) } else { Layout::left_to_right(Align::Center) };
                let mut line = ui.new_child(UiBuilder::new().max_rect(menu).layout(direction));
                choice = layout_line(&mut line, x, wizard, second > 0.0);
            }
        });
    };
    let side = [parts.polling, triggers_on].iter().filter(|p| **p).count() as f32;
    if parts.controller {
        let height = if parts.layout_menu { 444.0 } else { 400.0 };
        let left = if side > 0.0 { ((w - GAP) * 0.57).floor() } else { w };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            picture(ui, vec2(left, height));
            if side > 0.0 {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = GAP;
                    let right = w - GAP - left;
                    let polling_height = if triggers_on { (height * 0.47).floor() } else { height };
                    if parts.polling {
                        card(ui, vec2(right, polling_height), "Polling rate", |ui| polling(ui, x));
                    }
                    if triggers_on {
                        let h = if parts.polling { height - polling_height - GAP } else { height };
                        card(ui, vec2(right, h), "Triggers", |ui| triggers(ui, x));
                    }
                });
            }
        });
        ui.add_space(GAP - 8.0);
    } else if side > 0.0 {
        let cw = ((w - GAP * (side - 1.0)) / side).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            if parts.polling {
                card(ui, vec2(cw, 200.0), "Polling rate", |ui| polling(ui, x));
            }
            if triggers_on {
                card(ui, vec2(cw, 200.0), "Triggers", |ui| triggers(ui, x));
            }
        });
        ui.add_space(GAP - 8.0);
    }

    wish.choice = choice;

    let l = info.layout;
    let sticks = [(l.left_stick, "Left stick", &v.left, &trails[0]), (l.right_stick, "Right stick", &v.right, &trails[1])];
    let count = sticks.iter().filter(|s| s.0).count();
    if parts.sticks && count > 0 {
        let cw = ((w - GAP * (count as f32 - 1.0)) / count as f32).floor();
        let circle = ((cw - 36.0) * 0.66).min(372.0) * x.s.looks.stick_size;
        // Both cards are as high as the longer list of readings needs.
        let lines = [0, 1].map(|side| {
            let around = x.surround(side);
            let on = [parts.voltage, parts.voltage, parts.bit_depth, parts.data_rate, !around.gate.notches().is_empty(), around.dead != Dead::Off];
            5 + on.iter().filter(|o| **o).count()
        });
        let text = 42.0 + 25.0 * lines[0].max(lines[1]) as f32;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (_, name, t, trail) in sticks.iter().filter(|s| s.0) {
                let side = usize::from(*name == "Right stick");
                let line = if parts.gates { SETUP } else { 0.0 };
                card(ui, vec2(cw, circle.max(text) + 58.0 + line), name, |ui| {
                    let all = ui.available_rect_before_wrap();
                    let mut upper = ui.new_child(UiBuilder::new().max_rect(all.with_max_y(all.bottom() - line)));
                    stick(&mut upper, x, t, trail, circle, side);
                    if parts.gates {
                        let lower = all.with_min_y(all.bottom() - line + 8.0);
                        let mut lower = ui.new_child(UiBuilder::new().max_rect(lower).layout(Layout::top_down(Align::Min)));
                        wish.choice = setup(&mut lower, x, side).or(wish.choice.take());
                    }
                });
            }
        });
        ui.add_space(GAP - 8.0);
    }

    if parts.buttons && !v.clicks.is_empty() {
        buttons(ui, w, x.pad, v);
        ui.add_space(GAP - 8.0);
    }

    if parts.gyro && v.state.motion.is_some() {
        wish.recenter = card(ui, vec2(w, 282.0), "Gyroscope", |ui| gyro(ui, x));
        ui.add_space(GAP - 8.0);
    }

    if parts.vibration && info.can_rumble {
        vibration(ui, w, x, &mut wish);
        ui.add_space(GAP - 8.0);
    }

    if let Some(theme) = x.s.special.humor(Date::today()) {
        odd_units(ui, w, v, theme);
        ui.add_space(GAP - 8.0);
    }

    let tests = online::test_count(&v.functions);
    if parts.functions && tests > 0 {
        let height = tests.div_ceil(4) as f32 * online::FUNCTION_ROW + 104.0;
        card(ui, vec2(w, height), "Functions to test on this controller", |ui| functions(ui, x, 4));
    }
    wish
}

/// The same measurements once more, in units that belong to the theme.
fn odd_units(ui: &mut Ui, w: f32, v: &View, theme: Theme) {
    let (title, units) = special::units(theme, special::Measured {
        hz: v.rate.hz,
        best_cps: v.clicks.iter().map(|c| c.peak).max().unwrap_or(0),
        presses: v.clicks.iter().map(|c| c.total).sum(),
        circle_error: v.left.edge.circle_error(),
        center_error: v.left.center_error(),
    });
    card(ui, vec2(w, 124.0), title, |ui| {
        ui.add_space(4.0);
        ui.columns(units.len(), |c| {
            for (ui, (name, value)) in c.iter_mut().zip(units) {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(name).size(13.0).color(pal().muted));
                // Columns are justified, which would stretch the lines.
                ui.vertical(|ui| ui.add(Label::new(RichText::new(value).font(semibold(14.5)).color(pal().accent_hi)).wrap()));
            }
        });
    });
}

/// The layout menu below the picture, or the questions for setting the buttons.
fn layout_line(ui: &mut Ui, x: &Scene, wizard: &mut Option<Wizard>, two_lines: bool) -> Option<PadChoice> {
    let now = x.s.pads.get(&x.info.model_key()).cloned().unwrap_or_default();
    ui.spacing_mut().item_spacing = Vec2::splat(8.0);
    if wizard.as_ref().is_some_and(|w| w.model != x.info.model_key()) {
        *wizard = None;
    }
    if let Some(w) = wizard {
        ui.ctx().request_repaint();
        let done = w.step(x.v.state.buttons);
        let (n, name) = w.spots.get(w.at).map_or((w.at, ""), |s| (w.at + 1, s.1));
        let text = format!("Press {name} on your controller ({n} of {})", w.spots.len());
        let mut end = done;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let cancel = ui.button(tr("Cancel")).clicked();
            end |= ui.button(tr("Finish")).clicked();
            if ui.button(tr("Skip")).on_hover_text(tr("Keeps the usual button")).clicked() {
                w.at += 1;
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(RichText::new(text).font(semibold(14.0)).color(pal().accent_hi)).truncate());
            });
            if cancel {
                w.spots.clear();
            }
        });
        let result = end.then(|| w.found.clone());
        if end || w.spots.is_empty() {
            *wizard = None;
        }
        return result;
    }
    let mut new = now.clone();
    let guess = crate::layouts::guess(x.info);
    let auto = format!("Automatic ({})", guess.label());
    let modes = |ui: &mut Ui, new: &mut PadChoice| {
        for (on, name, hint) in [
            (false, "Smash", "Mod X, Mod Y and the directions are worked out from the stick position."),
            (true, "Fighting games", "For the mode in which the box sends a d-pad and the buttons of a fightstick."),
        ] {
            let r = ui.scope(|ui| super::theme::choice(ui, now.fighting == on, name, 64.0));
            if r.response.on_hover_text(tr(hint)).hovered() && r.inner || r.inner {
                new.fighting = on;
            }
        }
    };
    let mut line = |ui: &mut Ui, new: &mut PadChoice| {
        muted(ui, "Layout").on_hover_text(tr("PadVoid cannot always tell which controller this is. Choose the picture that looks like yours."));
        // The menu gets what the button beside it leaves.
        let button = ui.painter().layout_no_wrap(tr("Set buttons"), semibold(13.5), Color32::WHITE).size().x;
        let menu = (ui.available_width() - button - ui.spacing().button_padding.x * 2.0 - 12.0).clamp(130.0, 230.0);
        if let Some(shape) = super::settings_page::layout_menu(ui, "layout", now.shape, &auto, menu) {
            // Buttons set for one picture mean something else on another.
            *new = PadChoice { shape, fighting: new.fighting, sticks: new.sticks, ..Default::default() };
        }
        if x.pad.shape.is_box() && !two_lines {
            modes(ui, new);
        }
        if x.pad.shape != Shape::Axes {
            if ui.button(tr("Set buttons")).on_hover_text(tr("Press each button once, if the picture lights up the wrong ones.")).clicked() {
                *wizard = Some(Wizard::new(x, PadChoice { buttons: Default::default(), ..now.clone() }));
            }
            if !now.buttons.is_empty() && ui.button(tr("Usual buttons")).clicked() {
                new.buttons.clear();
            }
        }
    };
    if two_lines {
        ui.horizontal(|ui| modes(ui, &mut new));
        ui.horizontal(|ui| line(ui, &mut new));
    } else {
        line(ui, &mut new);
    }
    (new != now).then_some(new)
}

fn vibration(ui: &mut Ui, w: f32, x: &Scene, wish: &mut Wish) {
    card(ui, vec2(w, 132.0), "Vibration", |ui| {
        let mut v = x.s.function.vibration;
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::hover());
        let side = 212.0;
        let left = Rect::from_min_max(r.min, pos2(r.right() - side, r.bottom()));
        let right = Rect::from_min_max(pos2(r.right() - side + 14.0, r.top()), r.max);
        let mut sliders = ui.new_child(UiBuilder::new().max_rect(left).layout(Layout::top_down(Align::Min)));
        let mut dragged = [false; 2];
        let only_on_and_off = matches!(x.info.api, InputApi::GameCubeAdapter { .. });
        if only_on_and_off {
            sliders.add_space(4.0);
            muted(&mut sliders, "The motor in a GameCube controller only knows on and off, so there is no strength to set.");
        }
        for (i, name) in ["Strong motor, left", "Weak motor, right"].into_iter().enumerate().filter(|_| !only_on_and_off) {
            sliders.horizontal(|ui| {
                cell(ui, 140.0, 30.0, RichText::new(name));
                ui.spacing_mut().slider_width = (ui.available_width() - 76.0).max(80.0);
                let mut percent = v[i] * 100.0;
                let s = ui.add(Slider::new(&mut percent, 0.0..=100.0).suffix("%").fixed_decimals(0));
                v[i] = percent / 100.0;
                dragged[i] = s.dragged();
            });
        }
        let mut buttons = ui.new_child(UiBuilder::new().max_rect(right).layout(Layout::top_down(Align::Min)));
        let hold = buttons.add_sized([right.width(), 34.0], primary("Hold to feel it").sense(Sense::click_and_drag()));
        if !only_on_and_off {
            muted(&mut buttons, "Moving a slider lets you feel that motor.");
        }
        if hold.is_pointer_button_down_on() {
            wish.buzz = Some(if only_on_and_off { [1.0; 2] } else { v });
        } else if dragged.contains(&true) {
            wish.buzz = Some([if dragged[0] { v[0] } else { 0.0 }, if dragged[1] { v[1] } else { 0.0 }]);
        }
        if wish.buzz.is_some() {
            ui.ctx().request_repaint();
        }
        if v != x.s.function.vibration {
            wish.vibration = Some(v);
        }
    });
}

fn functions(ui: &mut Ui, x: &Scene, columns: usize) {
    ui.add_space(4.0);
    online::function_list(ui, &x.v.functions, columns);
    ui.add_space(4.0);
    ui.spacing_mut().item_spacing.y = 2.0;
    let facts = online::facts(&x.v.functions);
    if !facts.is_empty() {
        ui.add(Label::new(RichText::new(&facts).size(12.5).color(pal().muted)).truncate()).on_hover_text(tr(&facts));
    }
    ui.add(Label::new(RichText::new(x.functions.note).size(12.5).color(pal().muted)).truncate());
}

const TILE: f32 = 76.0;

fn buttons(ui: &mut Ui, w: f32, pad: &Pad, v: &View) {
    let gap = 8.0;
    let per_row = ((w - 36.0 + gap) / (158.0 + gap)).floor().max(1.0) as usize;
    let rows = v.clicks.len().div_ceil(per_row);
    let height = 60.0 + rows as f32 * (TILE + gap);
    card(ui, vec2(w, height), "Buttons, clicks per second and per minute", |ui| {
        let tile = vec2((ui.available_width() - gap * (per_row as f32 - 1.0)) / per_row as f32, TILE);
        ui.spacing_mut().item_spacing = Vec2::splat(gap);
        for line in v.clicks.chunks(per_row) {
            ui.horizontal(|ui| {
                for c in line {
                    button_tile(ui, tile, pad, c);
                }
            });
        }
    });
}

/// Draws a stick and lets the mouse read the furthest tilt in any direction.
pub fn stick_circle(ui: &mut Ui, rect: Rect, t: &StickTracker, trail: &VecDeque<Stick>, x: &Scene, side: usize) {
    let s = x.s;
    let r = ui.interact(rect, ui.unique_id().with("circle"), Sense::hover());
    let pointed = r.hover_pos().map(|p| {
        let d = p - rect.center();
        Stick { x: d.x, y: -d.y }.angle()
    });
    let trail: Vec<Stick> = trail.iter().copied().collect();
    let look = StickLook { outline_width: s.looks.outline_width, glow: s.looks.glow };
    pad_view::stick(ui.painter(), rect, t, &trail, &look, pointed, &x.surround(side));
    if let Some(a) = pointed {
        let max = t.edge.at(a).map_or("not reached yet".into(), |m| format!("furthest tilt {:.1}%", m * 100.0));
        r.on_hover_text_at_pointer(format!("{a:.0}°: {max}"));
    }
}

/// The angle of a resting stick is noise.
pub fn angle_text(s: Stick) -> String {
    if s.magnitude() > 0.05 { format!("{:.1}°", s.angle()) } else { "Centered".into() }
}

fn stick(ui: &mut Ui, x: &Scene, t: &StickTracker, trail: &VecDeque<Stick>, size: f32, side: usize) {
    let r = ui.available_rect_before_wrap();
    let circle = Rect::from_min_size(r.min, Vec2::splat(size));
    stick_circle(ui, circle, t, trail, x, side);
    let text = Rect::from_min_max(pos2(circle.right() + 16.0, r.top()), r.max);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)));
    let ui = &mut ui;
    ui.spacing_mut().item_spacing.y = 4.0;
    ui.label(RichText::new(angle_text(t.now)).font(semibold(24.0)).color(pal().accent_hi))
        .on_hover_text(tr("0° is right, 90° is up, 180° is left and 270° is down."));
    ui.add_space(2.0);
    let parts = &x.s.parts;
    let percent = |v: Option<f32>| v.map_or("–".to_owned(), |v| format!("{:.1}%", v * 100.0));
    row(ui, "Tilt", format!("{:.1}%", t.now.magnitude() * 100.0));
    row(ui, "X", format!("{:+.3}", t.now.x));
    row(ui, "Y", format!("{:+.3}", t.now.y));
    signals(ui, x, t, side);
    if parts.voltage {
        let vref = x.s.function.voltage;
        let v = |a: f32| format!("{:.2} V", axis_volts(a, vref));
        row(ui, "Signal X", v(t.now.x));
        row(ui, "Signal Y", v(t.now.y));
    }
    row(ui, "Center error", percent(t.center_error()));
    match t.edge.circle_error() {
        Some(e) => row(ui, "Circle error", format!("{:.1}%", e * 100.0)),
        None => row(ui, "Edge rolled", format!("{:.0}%", t.edge.coverage() * 100.0)),
    }
    if parts.bit_depth {
        // The hint to move slowly only fits in a wide card.
        let waits = t.steps.progress() <= 0.0 && ui.available_width() < 150.0;
        row(ui, "Resolution", if waits { "0% done".into() } else { resolution_text(&t.steps, 2.0) });
    }
    if parts.data_rate {
        row(ui, "Data", data_rate(&t.steps, 2.0, 2.0, x.v.rate.hz));
    }
}

/// The notch that holds the stick, and whether it is in the deadzone.
fn signals(ui: &mut Ui, x: &Scene, t: &StickTracker, side: usize) {
    let around = x.surround(side);
    if !around.gate.notches().is_empty() {
        row(ui, "Notch", around.notch(t.now).map_or("–", gate::direction));
    }
    if around.dead != Dead::Off {
        row(ui, "Deadzone", match around.ignored(t.now) {
            [true, true] => "Inside",
            [true, false] => "X reads 0",
            [false, true] => "Y reads 0",
            [false, false] => "Outside",
        });
    }
}

fn triggers(ui: &mut Ui, x: &Scene) {
    let (v, parts) = (x.v, &x.s.parts);
    ui.spacing_mut().item_spacing.y = 4.0;
    let mut one = |b: u8, value: f32, i: usize| {
        let meter: &StepMeter = &v.triggers[i];
        row(ui, &x.pad.button_name(b), format!("{:.1}%", value * 100.0));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
        pad_view::bar(ui.painter(), r, value);
        let mut facts = vec![format!("furthest {:.0}%", v.trigger_max[i] * 100.0)];
        if parts.voltage {
            facts.push(format!("{:.2} V", x.s.function.voltage * value));
        }
        if parts.bit_depth {
            facts.push(resolution_text(meter, 1.0));
        }
        if parts.data_rate && meter.step().is_some() {
            facts.push(data_rate(meter, 1.0, 1.0, v.rate.hz));
        }
        ui.add(Label::new(RichText::new(facts.join("  \u{2022}  ")).size(12.5).color(pal().muted)).truncate());
        ui.add_space(3.0);
    };
    one(btn::L2, v.state.lt, 0);
    one(btn::R2, v.state.rt, 1);
}

fn gyro(ui: &mut Ui, x: &Scene) -> bool {
    let Some(m) = x.v.state.motion else { return false };
    let g = &x.v.gyro;
    let r = ui.available_rect_before_wrap();
    let picture = Rect::from_min_size(r.min, vec2(r.width() * 0.46, r.height() - 44.0));
    pad_view::tilted(ui.painter(), picture, g.q, x.pad.shape, &pad_view::Skin::app(false));
    let at = Rect::from_min_max(pos2(r.left(), r.bottom() - 34.0), pos2(picture.right(), r.bottom()));
    let clicked = ui.put(Rect::from_center_size(at.center(), vec2(120.0, 32.0)), Button::new("Recenter")).clicked();
    let text = Rect::from_min_max(pos2(picture.right() + 14.0, r.top()), r.max);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)));
    let ui = &mut ui;
    ui.spacing_mut().item_spacing.y = 4.0;
    for (name, value) in ["Pitch", "Yaw", "Roll"].into_iter().zip(m.gyro) {
        row(ui, name, format!("{value:+.1} °/s"));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
        // The square root keeps slow turns visible next to fast ones.
        pad_view::center_bar(ui.painter(), r, value.signum() * (value.abs() / 1000.0).sqrt());
    }
    row(ui, "Fastest", format!("{:.0} °/s", g.peak));
    match g.still {
        Some(s) => {
            let drift = s.drift.iter().map(|d| d * d).sum::<f32>().sqrt();
            row(ui, "Drift at rest", format!("{drift:.2} °/s"));
            row(ui, "Noise at rest", format!("{:.2} °/s", s.noise));
        }
        None => row(ui, "Drift", "Put it down for 2 s"),
    }
    let pull = m.accel.iter().map(|a| a * a).sum::<f32>().sqrt();
    row(ui, "Acceleration", format!("{pull:.2} g"));
    clicked
}

fn axes(ui: &mut Ui, info: &DeviceInfo, v: &View) {
    let mut list: Vec<(&str, f32)> = Vec::new();
    if info.layout.left_stick {
        list.extend([("Left X", v.state.left.x), ("Left Y", v.state.left.y)]);
    }
    if info.layout.right_stick {
        list.extend([("Right X", v.state.right.x), ("Right Y", v.state.right.y)]);
    }
    if info.layout.triggers {
        list.extend([("Left trigger", v.state.lt * 2.0 - 1.0), ("Right trigger", v.state.rt * 2.0 - 1.0)]);
    }
    list.extend(&v.state.extra_axes);
    if list.is_empty() {
        muted(ui, "This device has no axes, or has not sent a report yet.");
    }
    ScrollArea::vertical().id_salt("axes").auto_shrink(false).show(ui, |ui| {
        for (name, value) in list {
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 22.0;
                ui.add_sized([92.0, 20.0], Label::new(RichText::new(name).color(pal().muted)).halign(Align::Min));
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width() - 66.0, 12.0), Sense::hover());
                pad_view::center_bar(ui.painter(), r, value);
                ui.label(RichText::new(format!("{value:+.2}")).font(semibold(13.0)));
            });
        }
    });
}

fn button_tile(ui: &mut Ui, size: Vec2, pad: &Pad, c: &Click) {
    let k = pal();
    let (r, response) = ui.allocate_exact_size(size, Sense::hover());
    let name = pad.button_name(c.button);
    let p = ui.painter();
    let (fill, line) = if c.down { (k.pressed, k.accent_hi) } else { (k.raised, k.line) };
    p.rect(r, k.control_radius, fill, Stroke::new(1.0, line), StrokeKind::Inside);
    let quiet = if c.down { k.text } else { k.muted };
    p.text(r.left_top() + vec2(12.0, 9.0), Align2::LEFT_TOP, tr(&name), semibold(13.5), k.text);
    let speed = if c.cps > 0 && !c.down { k.accent_hi } else { quiet };
    p.text(r.right_top() + vec2(-12.0, 9.0), Align2::RIGHT_TOP, tr(format!("{}/s", c.cps)), semibold(13.5), speed);
    let small = |x: Align2, y: f32, text: String| {
        let at = if x == Align2::LEFT_TOP { r.left_top() + vec2(12.0, y) } else { r.right_top() + vec2(-12.0, y) };
        p.text(at, x, tr(text), regular(12.0), quiet);
    };
    small(Align2::LEFT_TOP, 33.0, if c.total == 1 { "1 press".into() } else { format!("{} presses", c.total) });
    small(Align2::LEFT_TOP, 52.0, c.cpm.map_or("– per minute".into(), |n| format!("{n} per minute")));
    if c.peak > 0 {
        small(Align2::RIGHT_TOP, 33.0, format!("best {}/s", c.peak));
    }
    if c.peak_cpm > 0 {
        small(Align2::RIGHT_TOP, 52.0, format!("best {}", c.peak_cpm));
    }
    if let Some(h) = c.hold {
        let what = if c.down { "Held for" } else { "Last held for" };
        response.on_hover_text(tr(format!("{what} {:.0} ms", h.as_secs_f32() * 1000.0)));
    }
}

fn polling(ui: &mut Ui, x: &Scene) {
    let s = &x.v.rate;
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.horizontal(|ui| {
        let has = s.hz > 0.0;
        let big = if has { format!("{:.0} Hz", s.hz) } else { "No data".into() };
        ui.label(RichText::new(big).font(semibold(36.0)).color(if s.idle && !has { pal().muted } else { pal().text }));
        let note = if has {
            format!("Average of {:.0} s of input", x.s.function.rate_window_s)
        } else {
            "Move a stick to measure".into()
        };
        ui.add(Label::new(RichText::new(note).size(13.0).color(pal().muted)).wrap());
    })
    .response
    .on_hover_text(tr(x.info.api.timing_note()));

    let ms = |x: f32| if s.samples == 0 { "–".into() } else { format!("{x:.2} ms") };
    let hz = |x: f32| if x > 0.0 { format!("{x:.0} Hz") } else { "–".into() };
    ui.columns(2, |c| {
        row(&mut c[0], "Since reset", hz(s.overall_hz));
        row(&mut c[0], "Best second", hz(s.peak_hz));
        row(&mut c[0], "Interval", ms(s.mean_ms));
        row(&mut c[1], "Jitter", ms(s.jitter_ms));
        row(&mut c[1], "Shortest", ms(s.min_ms));
        row(&mut c[1], "Longest", ms(s.max_ms));
    });
    // Only the card without triggers below it has room for this.
    if ui.available_height() > 90.0 {
        ui.add_space(8.0);
        muted(ui, x.info.api.timing_note());
    }
}
