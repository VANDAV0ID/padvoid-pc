//! The Gyro tab of a controller: its position in space, the speed of turning, how good the sensor
//! is, and two tests.

use super::Scene;
use super::pad_view::{self, Skin};
use super::theme::*;
use super::words::{Button, Label, RichText, tr};
use crate::gyro::{Aim, Gyro, TRAIL, full_turns};
use crate::model::{Family, InputApi, Motion, ReportMode};
use eframe::egui::*;
use std::time::Instant;

#[derive(Default)]
pub struct GyroTab {
    aim: Aim,
    /// The full turn test runs.
    turning: bool,
    /// Degrees of the last test.
    turned: Option<f32>,
}

/// What the user wants to happen to the controller's gyro.
#[derive(Default)]
pub struct Wish {
    pub recenter: bool,
    pub zero: bool,
}

const AXES: [&str; 3] = ["Pitch", "Yaw", "Roll"];

impl GyroTab {
    pub fn show(&mut self, ui: &mut Ui, x: &Scene, wide: &mut f32) -> Wish {
        let mut wish = Wish::default();
        let Some(m) = x.v.state.motion else {
            missing(ui, x);
            return wish;
        };
        let g = &x.v.gyro;
        self.aim.update(x.v.now, g.around, g.raised, *wide);
        let w = ui.available_width();
        let left = (w * 0.44).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(left, 366.0), "Position", |ui| wish.recenter = position(ui, x, g));
            card(ui, vec2(w - left - GAP, 366.0), "Speed of turning", |ui| curves(ui, g, x.v.now));
        });
        let third = ((w - 2.0 * GAP) / 3.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(third, 262.0), "Quality", |ui| quality(ui, x, g));
            card(ui, vec2(third, 262.0), "Spirit level", |ui| level(ui, &m, g));
            card(ui, vec2(third, 262.0), "Full turn test", |ui| wish.zero = self.full_turn(ui, g));
        });
        card(ui, vec2(w, 400.0), "Aiming with the gyro", |ui| self.aiming(ui, x.v.now, wide));
        wish
    }

    fn full_turn(&mut self, ui: &mut Ui, g: &Gyro) -> bool {
        let k = pal();
        let mut zero = false;
        muted(ui, "Lay the controller flat against a book, press Start, turn it once around on the table until it touches the book again, and press Done.");
        ui.add_space(2.0);
        let shown = if self.turning { Some(g.around) } else { self.turned };
        ui.label(RichText::new(shown.map_or("-".to_owned(), |a| format!("{:.1}°", a.abs()))).font(semibold(26.0)).color(if self.turning { k.accent_hi } else { k.text }));
        if !self.turning
            && let Some(a) = self.turned
        {
            let text = match full_turns(a) {
                Some((_, e)) if e.abs() < 1.0 => "Very accurate.".to_owned(),
                Some((_, e)) if e > 0.0 => format!("It reads {e:.1} % too much."),
                Some((_, e)) => format!("It reads {:.1} % too little.", -e),
                None => "That was not a full turn.".to_owned(),
            };
            ui.add(Label::new(RichText::new(text).size(13.5)).wrap());
        }
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.horizontal(|ui| {
            let b = if self.turning { primary("Done") } else { Button::new("Start") };
            if ui.add(b.min_size(vec2(110.0, 32.0))).clicked() {
                if self.turning {
                    self.turned = Some(g.around);
                } else {
                    zero = true;
                }
                self.turning = !self.turning;
            }
            });
        });
        zero
    }

    fn aiming(&mut self, ui: &mut Ui, now: Instant, wide: &mut f32) {
        let k = pal();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let running = self.aim.running();
            let b = if running { Button::new("Stop") } else { primary("Start") };
            if ui.add(b.min_size(vec2(96.0, 32.0))).clicked() {
                if running { self.aim.stop() } else { self.aim.start(now, *wide) }
            }
            if ui.add(Button::new("Center the pointer").min_size(vec2(110.0, 32.0))).clicked() {
                self.aim.center();
            }
            ui.add_enabled_ui(!running, |ui| {
                ui.label(RichText::new("Width of the field").size(13.0).color(k.muted));
                ui.spacing_mut().slider_width = 130.0;
                ui.add(Slider::new(wide, 20.0..=90.0).step_by(5.0).fixed_decimals(0).suffix("°"));
            });
        });
        let below = 34.0;
        let room = ui.available_rect_before_wrap();
        let size = vec2(room.width(), room.height() - below);
        let (r, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter();
        p.rect(r, 10, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
        let inner = r.shrink(10.0);
        // The field keeps its shape, so that both directions feel the same.
        let unit = (inner.width() / *wide).min(inner.height() / (*wide * Aim::RATIO));
        let field = Rect::from_center_size(r.center(), vec2(*wide, *wide * Aim::RATIO) * unit);
        let place = |a: [f32; 2]| field.center() + vec2(a[0], -a[1]) * unit;
        for d in (0..).map(|i| i as f32 * 5.0).take_while(|d| *d <= *wide / 2.0 + 0.01) {
            for s in [-1.0, 1.0] {
                p.vline(field.center().x + s * d * unit, field.y_range(), Stroke::new(1.0, mix(k.bg, k.line, 0.6)));
                if d <= *wide * Aim::RATIO / 2.0 {
                    p.hline(field.x_range(), field.center().y + s * d * unit, Stroke::new(1.0, mix(k.bg, k.line, 0.6)));
                }
            }
        }
        if self.aim.running() {
            let (c, size) = (place(self.aim.target), Aim::SIZE * unit);
            p.circle(c, size, mix(k.bg, k.accent, 0.25), Stroke::new(2.0, k.accent));
            p.circle_filled(c, size * self.aim.held.min(1.0), k.accent);
        }
        let at = place(self.aim.at);
        p.circle_stroke(at, 9.0, Stroke::new(2.0, k.accent_hi));
        p.circle_filled(at, 2.5, k.accent_hi);
        let (n, average, detour) = (self.aim.times.len(), self.aim.average(), self.aim.detour());
        let text = match (average, detour) {
            (Some(a), Some(d)) => format!("{n} of {}  \u{2022}  {a:.2} s per dot  \u{2022}  {d:.0} % longer than the straight way", Aim::DOTS),
            _ if self.aim.running() => "Turn the controller until the pointer rests on the dot.".to_owned(),
            _ => "Ten dots, always in the same places. Turning left and right moves the pointer, no matter how you hold the controller.".to_owned(),
        };
        ui.add_space(6.0);
        ui.add(Label::new(RichText::new(text).size(13.5).color(if average.is_some() { k.text } else { k.muted })).truncate());
    }
}

/// Says why nothing arrives, as far as that is known.
fn missing(ui: &mut Ui, x: &Scene) {
    let i = x.info;
    let xbox = matches!(i.family, Family::Xbox360 | Family::XboxOne | Family::XboxSeries | Family::XboxElite | Family::XboxAdaptive);
    let text = if x.v.state.mode == ReportMode::Basic {
        "In the basic Bluetooth mode, the controller does not send its motion. The button above turns on full reports."
    } else if matches!(i.api, InputApi::XInput { .. }) && !xbox {
        "This controller is connected as an Xbox controller, and that way of input has no place for motion. If it can also work as a Switch or PlayStation controller, change the mode and look here again."
    } else if xbox {
        "Xbox controllers have no gyroscope. A controller of another brand that works as an Xbox controller cannot send motion this way either."
    } else if x.v.rate.total == 0 {
        "Nothing has arrived from this controller yet. Press a button to wake it up."
    } else {
        "This controller does not send motion data. Many have no gyroscope, and others only send it in another mode."
    };
    section(ui, "No motion data", |ui| {
        muted(ui, text);
        ui.add_space(4.0);
        muted(ui, "Controllers with a gyroscope that PadVoid can read: DualShock 4, DualSense, DualSense Edge, Switch controllers and those with SInput, such as the GC Ultimate.");
    });
}

fn position(ui: &mut Ui, x: &Scene, g: &Gyro) -> bool {
    let k = pal();
    let r = ui.available_rect_before_wrap();
    let below = 74.0;
    pad_view::tilted(ui.painter(), r.with_max_y(r.bottom() - below), g.q, x.pad.shape, &Skin::app(false));
    let third = r.width() / 3.0;
    let hints = ["Front up is positive.", "Turned to the left is positive.", "Right side up is positive."];
    for (i, ((name, a), hint)) in AXES.into_iter().zip(g.angles()).zip(hints).enumerate() {
        let c = pos2(r.left() + third * (i as f32 + 0.5), r.bottom() - below + 12.0);
        let p = ui.painter();
        p.text(c, Align2::CENTER_CENTER, format!("{a:+.0}°"), semibold(19.0), k.text);
        p.text(c + vec2(0.0, 18.0), Align2::CENTER_CENTER, tr(name), regular(12.0), k.muted);
        ui.interact(Rect::from_center_size(c + vec2(0.0, 8.0), vec2(third, 34.0)), ui.unique_id().with(name), Sense::hover()).on_hover_text(tr(hint));
    }
    let b = Rect::from_center_size(pos2(r.center().x, r.bottom() - 14.0), vec2(120.0, 30.0));
    ui.put(b, Button::new("Recenter")).clicked()
}

/// One lane for each axis, all with the same scale.
fn curves(ui: &mut Ui, g: &Gyro, now: Instant) {
    let k = pal();
    let most = g.trail.iter().flat_map(|s| s.speed).fold(0.0f32, |a, v| a.max(v.abs()));
    let top = [50.0, 100.0, 250.0, 500.0, 1000.0, 2000.0].into_iter().find(|t| most <= *t).unwrap_or(4000.0);
    let r = ui.available_rect_before_wrap();
    ui.allocate_rect(r, Sense::hover());
    let (gap, foot) = (8.0, 18.0);
    let h = (r.height() - foot - 2.0 * gap) / 3.0;
    let label = 116.0;
    for (i, name) in AXES.into_iter().enumerate() {
        let lane = Rect::from_min_size(pos2(r.left() + label, r.top() + i as f32 * (h + gap)), vec2(r.width() - label, h));
        let p = ui.painter();
        p.rect(lane, 8, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
        p.hline(lane.x_range(), lane.center().y, Stroke::new(1.0, mix(k.bg, k.line, 0.8)));
        let v = g.trail.back().map_or(0.0, |s| s.speed[i]);
        p.text(pos2(r.left(), lane.center().y - 11.0), Align2::LEFT_CENTER, tr(name), regular(13.0), k.muted);
        p.text(pos2(r.left(), lane.center().y + 8.0), Align2::LEFT_CENTER, format!("{v:+.0} °/s"), semibold(17.0), k.text);
        let clip = p.with_clip_rect(lane.shrink(1.0).intersect(ui.clip_rect()));
        let points: Vec<Pos2> = g
            .trail
            .iter()
            .map(|s| {
                let age = now.saturating_duration_since(s.at).as_secs_f32() / TRAIL.as_secs_f32();
                pos2(lane.right() - age * lane.width(), lane.center().y - s.speed[i] / top * (h / 2.0 - 3.0))
            })
            .collect();
        clip.add(Shape::line(points, Stroke::new(1.6, k.accent)));
    }
    let p = ui.painter();
    let y = r.bottom() - 6.0;
    p.text(pos2(r.left() + label, y), Align2::LEFT_CENTER, tr("5 seconds ago"), regular(11.5), k.muted);
    p.text(pos2(r.right(), y), Align2::RIGHT_CENTER, tr("now"), regular(11.5), k.muted);
    p.text(pos2(r.left() + label + (r.width() - label) / 2.0, y), Align2::CENTER_CENTER, format!("±{top:.0} °/s"), regular(11.5), k.muted);
}

fn quality(ui: &mut Ui, x: &Scene, g: &Gyro) {
    ui.spacing_mut().item_spacing.y = 4.0;
    row(ui, "Reports per second", if x.v.rate.idle { "-".to_owned() } else { format!("{:.0}", x.v.rate.hz) });
    row(ui, "Fastest turn", format!("{:.0} °/s", g.peak));
    row(ui, "Strongest shake", format!("{:.1} g", g.shake));
    match g.still {
        Some(s) => {
            let drift = s.drift.iter().map(|d| d * d).sum::<f32>().sqrt();
            row(ui, "Drift at rest", format!("{drift:.2} °/s"));
            row(ui, "Noise at rest", format!("{:.2} °/s", s.noise));
            row(ui, "Gravity at rest", format!("{:.3} g", s.pull));
            let good = drift < 1.0 && s.noise < 0.3 && (s.pull - 1.0).abs() < 0.03;
            _ = muted(ui, if good { "That is a good sensor." } else { "Usable. The console or Steam can calibrate it again." });
        }
        None => _ = muted(ui, "Put the controller down for 2 seconds, and drift, noise and gravity appear here."),
    }
}

/// A round level: the bubble is in the middle when the controller lies flat.
fn level(ui: &mut Ui, m: &Motion, g: &Gyro) {
    let k = pal();
    let r = ui.available_rect_before_wrap();
    let size = (r.height().min(r.width() * 0.5) / 2.0 - 4.0).max(20.0);
    let c = pos2(r.left() + size + 4.0, r.center().y);
    let p = ui.painter();
    p.circle(c, size, k.bg, Stroke::new(1.5, k.line));
    for part in [0.33, 0.66] {
        p.circle_stroke(c, size * part, Stroke::new(1.0, mix(k.bg, k.line, 0.8)));
    }
    p.hline(c.x - size..=c.x + size, c.y, Stroke::new(1.0, mix(k.bg, k.line, 0.8)));
    p.vline(c.x, c.y - size..=c.y + size, Stroke::new(1.0, mix(k.bg, k.line, 0.8)));
    // The steady picture and not the raw sensor, which shakes with every move of the hand.
    let [pitch, _, roll] = g.angles();
    // A bubble rises to the higher side.
    let to = vec2(roll, -pitch) / 30.0;
    let to = if to.length() > 1.0 { to.normalized() } else { to };
    let flat = pitch.hypot(roll) < 1.0;
    p.circle(c + to * size * 0.84, size * 0.14, if flat { k.accent } else { mix(k.bg, k.accent, 0.55) }, Stroke::new(1.5, k.accent_hi));
    let text = Rect::from_min_max(pos2(c.x + size + 14.0, r.top()), r.max);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)));
    ui.spacing_mut().item_spacing.y = 4.0;
    for (name, v) in ["Side", "Up", "Front"].into_iter().zip(m.accel) {
        row(&mut ui, name, format!("{v:+.2} g"));
    }
    row(&mut ui, "Tilt", format!("{:.1}°", pitch.hypot(roll)));
    muted(&mut ui, if flat { "It lies flat." } else { "The outer ring is a tilt of 30 degrees." });
}
