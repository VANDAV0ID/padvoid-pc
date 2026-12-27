//! The page with the reaction time test. It has its own button above the input viewer and the
//! settings.

use super::words::{Button, tr};
use super::theme::*;
use crate::backend::demo;
use crate::layouts::Pad;
use crate::metrics::Live;
use crate::model::{DeviceInfo, btn};
use crate::reaction::{Event, Kind, Move, Outcome, Phase, ROUNDS, Records, Target, Test, average, easy_buttons};
use crate::smash::FRAME_MS;
use eframe::egui::*;
use std::time::Instant;

#[derive(Default)]
pub struct ReactionPage {
    test: Test,
    /// The latest press and stick movements that were already handled.
    seen: Option<[u64; 3]>,
    /// The last run had the best average so far.
    record: bool,
}

impl ReactionPage {
    /// True while the picture has to follow the screen as fast as it can.
    pub fn running(&self) -> bool {
        self.test.running()
    }

    /// Stops a run when the page is left or another controller is chosen.
    pub fn leave(&mut self) {
        *self = Self::default();
        demo::watch(None);
    }

    /// What happened on the controller since the last frame.
    fn events(&mut self, l: &Live) -> Vec<Event> {
        let press = l.last_press.map(|p| (p.seq, Event { at: p.at, what: Move::Button(p.button) }));
        let stick = |t: &crate::stick::StickTracker| t.crossing.map(|(n, at)| (n, Event { at, what: Move::Stick(t.now.angle()) }));
        let all = [press, stick(&l.left), stick(&l.right)];
        let now = all.map(|e| e.map_or(0, |e| e.0));
        let before = self.seen.replace(now).unwrap_or(now);
        all.into_iter().zip(before).filter_map(|(e, b)| e.filter(|e| e.0 != b).map(|e| e.1)).collect()
    }

    pub fn show(&mut self, ui: &mut Ui, records: &mut Records, info: &DeviceInfo, live: &Live, pad: &Pad) {
        let now = Instant::now();
        let buttons = easy_buttons(&info.buttons);
        let events = self.events(live);
        let has_start = info.buttons.contains(&btn::START);
        let mut start = !self.test.running() && events.iter().any(|e| e.what == Move::Button(btn::START));
        if self.test.frame(now, &events, &buttons) {
            self.record = records.add(self.test.kind, &self.test.times);
        }
        let lit = match self.test.phase {
            Phase::Lit { shown } => shown.map(|s| (s, self.test.target)),
            _ => None,
        };
        demo::watch(Some(lit));

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let busy = self.test.running();
            ui.add_enabled_ui(!busy, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for kind in Kind::ALL {
                        if choice(ui, records.kind == kind, kind.label(), 116.0) && records.kind != kind {
                            records.kind = kind;
                            self.test = Test::default();
                        }
                    }
                    ui.add_space(14.0);
                    for (i, n) in ROUNDS.into_iter().enumerate() {
                        if choice(ui, records.rounds == i, &format!("{n} rounds"), 88.0) {
                            records.rounds = i;
                        }
                    }
                });
            });
            ui.add_space(14.0);
            if busy {
                if ui.add_sized([120.0, 34.0], Button::new("Stop")).clicked() {
                    self.test = Test::default();
                }
            } else if ui.add_sized([120.0, 34.0], primary("Start")).clicked() {
                start = true;
            }
        });
        if start {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64);
            self.test.start(now, records.kind, records.count(), seed, &buttons);
            self.record = false;
        }
        ui.add_space(12.0);

        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let w = ui.available_width() - 10.0;
            let kind = if self.test.phase == Phase::Ready { records.kind } else { self.test.kind };
            self.light(ui, vec2(w, 330.0), kind, pad, has_start);
            ui.add_space(GAP - 8.0);
            let left = ((w - GAP) * 0.62).floor();
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                card(ui, vec2(left, 290.0), "This run", |ui| {
                    let rounds = if self.test.phase == Phase::Ready { records.count() } else { self.test.rounds };
                    chart(ui, &self.test.times, rounds, "Every round becomes a bar.");
                });
                card(ui, vec2(w - GAP - left, 290.0), "Figures", |ui| self.figures(ui, records, kind));
            });
            ui.add_space(GAP - 8.0);
            card(ui, vec2(w, 210.0), &format!("Your last runs: {}", kind.label().to_lowercase()), |ui| {
                chart(ui, &records.history[kind as usize], 30, "The averages of finished runs are kept here.");
            });
            ui.add_space(8.0);
            muted(
                ui,
                "The clock runs from the moment PadVoid has drawn the light until the controller's report arrives. The delays of your screen \
                 and your controller are part of the result, so compare results from the same screen.",
            );
            ui.add_space(18.0);
        });
    }

    /// The large area that lights up.
    fn light(&self, ui: &mut Ui, size: Vec2, kind: Kind, pad: &Pad, has_start: bool) {
        let k = pal();
        let (r, response) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter();
        let on = matches!(self.test.phase, Phase::Lit { .. });
        let (fill, line) = if on { (k.accent, k.accent_hi) } else { (k.card, k.line) };
        p.rect(r, k.radius, fill, Stroke::new(if on { 3.0 } else { 1.0 }, line), StrokeKind::Inside);
        let c = r.center() - vec2(0.0, 14.0);
        let big = |text: &str, color: Color32| {
            p.text(c, Align2::CENTER_CENTER, tr(text), semibold(66.0), color);
        };
        let below = |text: &str| {
            p.text(c + vec2(0.0, 58.0), Align2::CENTER_CENTER, tr(text), regular(16.0), if on { k.on_button } else { k.muted });
        };
        let ms = |v: f32| format!("{v:.0} ms");
        let frames = |v: f32| format!("{:.1} frames at 59.94 Hz", v / FRAME_MS);
        let said = match self.test.phase {
            Phase::Ready => {
                p.text(c, Align2::CENTER_CENTER, tr(kind.label()), semibold(40.0), k.text);
                below(kind.hint());
                let how = if has_start { format!("Click Start, or press {} on the controller.", pad.button_name(btn::START)) } else { "Click Start.".into() };
                p.text(c + vec2(0.0, 86.0), Align2::CENTER_CENTER, tr(&how), regular(14.0), k.accent_hi);
                how
            }
            Phase::Waiting { .. } => {
                big("Wait", k.muted);
                below("The light comes on at a random moment.");
                "Wait".into()
            }
            Phase::Lit { .. } => match self.test.target {
                Target::Any => {
                    big("PRESS", k.on_button);
                    "Press".into()
                }
                Target::Button(b) => {
                    let name = pad.button_name(b);
                    p.circle(c, 92.0, mix(k.accent, Color32::BLACK, 0.45), Stroke::new(4.0, k.on_button));
                    let size = if name.chars().count() > 3 { 34.0 } else { 74.0 };
                    p.text(c, Align2::CENTER_CENTER, tr(&name), semibold(size), Color32::WHITE);
                    name
                }
                Target::Direction(a) => {
                    arrow(p, c, 104.0, a, k.on_button);
                    crate::gate::direction(a).to_owned()
                }
            },
            Phase::Pause { last, .. } => {
                let text = match last {
                    Outcome::Time(v) => {
                        below(&frames(v));
                        ms(v)
                    }
                    Outcome::Early => {
                        below("That was before the light, or faster than anybody can react. This round starts again.");
                        "Too early".into()
                    }
                    Outcome::Wrong => {
                        below("This round starts again.");
                        if self.test.kind == Kind::Stick { "Wrong way".into() } else { "Wrong button".into() }
                    }
                    Outcome::Late => {
                        below("Nothing arrived for three seconds. This round starts again.");
                        "Too late".into()
                    }
                };
                big(&text, if matches!(last, Outcome::Time(_)) { k.accent_hi } else { k.error });
                text
            }
            Phase::Done => {
                let v = average(&self.test.times).unwrap_or(0.0);
                big(&ms(v), k.accent_hi);
                p.text(c - vec2(0.0, 60.0), Align2::CENTER_CENTER, tr(if self.record { "New best average" } else { "Your average" }), semibold(18.0), k.text);
                below(&frames(v));
                format!("Average {}", ms(v))
            }
        };
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, tr(&said)));
        if self.test.phase != Phase::Ready {
            let n = self.test.rounds;
            let gap = 18.0;
            for i in 0..n {
                let at = pos2(r.center().x + (i as f32 - (n as f32 - 1.0) / 2.0) * gap, r.bottom() - 26.0);
                let done = i < self.test.times.len();
                let ink = if on { k.on_button } else { k.accent };
                p.circle(at, 5.0, if done { ink } else { Color32::TRANSPARENT }, Stroke::new(1.5, if on { k.on_button } else { k.rim }));
            }
        }
    }

    fn figures(&self, ui: &mut Ui, records: &Records, kind: Kind) {
        ui.spacing_mut().item_spacing.y = 5.0;
        let t = &self.test;
        let ms = |v: Option<f32>| v.map_or("–".to_owned(), |v| format!("{v:.0} ms"));
        let mean = average(&t.times);
        row(ui, "Average", ms(mean));
        row(ui, "In frames", mean.map_or("–".into(), |v| format!("{:.1}", v / FRAME_MS)));
        row(ui, "Fastest", ms(t.fastest()));
        row(ui, "Slowest", ms(t.slowest()));
        row(ui, "Spread", t.spread().map_or("–".into(), |v| format!("± {v:.0} ms")));
        row(ui, "Too early", t.early.to_string());
        if kind != Kind::Button {
            row(ui, if kind == Kind::Stick { "Wrong way" } else { "Wrong button" }, t.wrong.to_string());
        }
        let best = records.best[kind as usize];
        row(ui, "Best average", ms(best.map(|b| b[0])));
        row(ui, "Best round", ms(best.map(|b| b[1])));
    }
}

fn arrow(p: &Painter, c: Pos2, r: f32, angle: f32, color: Color32) {
    let d = Vec2::angled(-angle.to_radians());
    let side = d.rot90();
    let at = |along: f32, across: f32| c + d * along * r + side * across * r;
    p.add(Shape::convex_polygon(vec![at(-0.85, -0.20), at(0.10, -0.20), at(0.10, 0.20), at(-0.85, 0.20)], color, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![at(0.05, -0.58), at(0.90, 0.0), at(0.05, 0.58)], color, Stroke::NONE));
}

/// Bars for times, with their average as a line. There is room for `places` bars.
fn chart(ui: &mut Ui, times: &[f32], places: usize, empty: &str) {
    let k = pal();
    let r = ui.available_rect_before_wrap().shrink2(vec2(0.0, 4.0));
    let (_, response) = ui.allocate_exact_size(r.size(), Sense::hover());
    let p = ui.painter();
    let floor = r.bottom() - 2.0;
    p.hline(r.x_range(), floor, Stroke::new(1.0, k.line));
    let Some(mean) = average(times) else {
        p.text(r.center(), Align2::CENTER_CENTER, tr(empty), regular(14.0), k.muted);
        return;
    };
    let top = times.iter().copied().fold(0.0, f32::max) * 1.05;
    let height = |v: f32| (floor - r.top() - 6.0) * v / top;
    let step = (r.width() - 78.0) / places.max(1) as f32;
    let best = times.iter().copied().fold(f32::MAX, f32::min);
    for (i, v) in times.iter().enumerate() {
        let x = r.left() + (i as f32 + 0.5) * step;
        let bar = Rect::from_min_max(pos2(x - (step * 0.34).min(34.0), floor - height(*v)), pos2(x + (step * 0.34).min(34.0), floor));
        let color = if *v == best { k.accent_hi } else { k.accent };
        p.rect_filled(bar, CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, color);
        if step > 30.0 {
            // At the foot of the bar, where the line of the average never gets in the way.
            let ink = if contrast(color, Color32::BLACK) > contrast(color, Color32::WHITE) { Color32::BLACK } else { Color32::WHITE };
            p.text(bar.center_bottom() - vec2(0.0, 8.0), Align2::CENTER_BOTTOM, tr(format!("{v:.0}")), semibold(14.0), ink);
        }
    }
    let y = floor - height(mean);
    let right = r.right() - 72.0;
    p.add(Shape::dashed_line(&[pos2(r.left(), y), pos2(right, y)], Stroke::new(1.5, k.text), 6.0, 5.0));
    p.text(pos2(right + 8.0, y), Align2::LEFT_CENTER, tr(format!("Ø {mean:.0} ms")), semibold(12.5), k.text);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, tr(format!("{} times, average {mean:.0} ms", times.len()))));
}
