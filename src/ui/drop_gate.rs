//! The picture beside the shield drop training: the gate with the zone that drops, the path of the
//! stick, and what went wrong in the last curve.

use super::words::{Label, RichText, tr};
use super::arena::Play;
use super::live_tab::Scene;
use super::theme::*;
use crate::frames::Frame;
use crate::model::Stick;
use crate::practice::SHIELD;
use crate::smash::{DEAD, FULL};
use eframe::egui::*;

/// One curve from the side to where the round ended.
#[derive(Clone, Debug, Default)]
struct Curve {
    path: Vec<Stick>,
    /// Frames from leaving the level to the end.
    frames: usize,
    won: bool,
    text: String,
}

#[derive(Default)]
pub struct DropGate {
    judged: usize,
    last: Option<Curve>,
    /// Tries and successes on the left and on the right.
    sides: [(u32, u32); 2],
    /// Ends of failed curves on each side that went too far, and too short.
    misses: [(u32, u32); 2],
}

/// Degrees below level where the stick sits on the edge at this height.
fn degrees(units: f32) -> f32 {
    (units / FULL).clamp(0.0, 1.0).asin().to_degrees()
}

/// The part of the frames that belongs to the last curve.
fn curve_of(frames: &[Frame]) -> &[Frame] {
    let Some(end) = frames.iter().rposition(|f| f.held & SHIELD != 0) else { return &[] };
    let start = frames[..=end].iter().rposition(|f| f.left.y > -DEAD).unwrap_or(0);
    &frames[start..=end]
}

/// The size of the gate, with room for the text below it.
const CIRCLE: f32 = 188.0;

impl DropGate {
    /// Call after every update of the match.
    pub fn follow(&mut self, play: &Play) {
        let rounds = &play.game.rounds;
        if rounds.len() < self.judged {
            *self = Self::default();
        }
        if rounds.len() == self.judged {
            return;
        }
        self.judged = rounds.len();
        let Some(r) = rounds.last() else { return };
        let frames: Vec<Frame> = play.frames().filter(|f| f.n <= r.span.1).copied().collect();
        let curve = curve_of(&frames);
        let Some(end) = curve.last().map(|f| f.left) else { return };
        let side = usize::from(end.x > 0.0);
        let won = r.outcome.won();
        self.sides[side].0 += 1;
        self.sides[side].1 += u32::from(won);
        if !won {
            self.misses[side].0 += u32::from(end.y <= -56.0);
            self.misses[side].1 += u32::from(end.y > -53.0 && end.y <= -DEAD);
        }
        self.last = Some(Curve { path: curve.iter().map(|f| f.left).collect(), frames: curve.len().saturating_sub(1), won, text: r.outcome.text() });
    }

    /// One calm sentence about the side that fails more often.
    fn hint(&self) -> Option<String> {
        let part = |s: (u32, u32)| s.1 as f32 / s.0.max(1) as f32;
        let (i, name) = if part(self.sides[0]) < part(self.sides[1]) { (0, "left") } else { (1, "right") };
        let (tries, wins) = self.sides[i];
        if tries < 4 || wins * 4 >= tries * 3 {
            return None;
        }
        Some(match self.misses[i] {
            (far, short) if far > short => format!("On the {name} you often curve too far. A notch at 43 degrees would stop the stick."),
            (far, short) if short > far => format!("On the {name} you often stop above the notch."),
            _ => format!("The {name} side fails more often."),
        })
    }

    /// `zone` is the range that drops, in units below the center.
    pub fn show(&self, ui: &mut Ui, x: &Scene, zone: [f32; 2], shield: bool, playing: bool) {
        let k = pal();
        let w = ui.available_width();
        let size = w.min(CIRCLE);
        let (all, response) = ui.allocate_exact_size(vec2(w, size), Sense::hover());
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, tr("The gate with the zone for shield drops")));
        let p = ui.painter();
        let c = all.center();
        let r = size * 0.5 - 6.0;
        let on = |deg: f32, side: f32, r: f32| c + vec2(side * deg.to_radians().cos(), deg.to_radians().sin()) * r;
        p.circle_filled(c, r, k.bg);
        let [high, low] = zone;
        let (from, to) = (degrees(high), degrees(low));
        for side in [-1.0f32, 1.0] {
            // The wedge that drops, from the middle to the gate.
            let mut wedge = vec![c];
            wedge.extend((0..=8).map(|i| on(lerp(from..=to, i as f32 / 8.0), side, r)));
            p.add(Shape::convex_polygon(wedge, k.accent.gamma_multiply(0.16), Stroke::NONE));
            let arc = |a: f32, b: f32, width: f32, color: Color32| {
                p.add(Shape::line((0..=14).map(|i| on(lerp(a..=b, i as f32 / 14.0), side, r)).collect(), Stroke::new(width, color)));
            };
            arc(0.0, from, 2.5, k.edge);
            arc(to, 90.0, 4.0, k.error.gamma_multiply(0.55));
            // A narrow zone still needs to be visible.
            arc(from.min(to - 1.6), to, 8.0, k.accent_hi);
            // The way that the stick takes.
            let way: Vec<Pos2> = (0..=10).map(|i| on(lerp(4.0..=from - 7.0, i as f32 / 10.0), side, r - 15.0)).collect();
            let (tip, back) = (way[10], way[9]);
            p.add(Shape::line(way, Stroke::new(1.8, k.muted)));
            let dir = (tip - back).normalized();
            p.add(Shape::convex_polygon(vec![tip + dir * 7.0, tip + dir.rot90() * 4.0, tip - dir.rot90() * 4.0], k.muted, Stroke::NONE));
        }
        p.add(Shape::line((0..=40).map(|i| on(-180.0 * i as f32 / 40.0, 1.0, r)).collect(), Stroke::new(1.5, k.line)));
        p.text(c + vec2(0.0, r * 0.80), Align2::CENTER_CENTER, tr("Spot dodge"), regular(11.0), k.muted);
        p.text(c - vec2(0.0, r * 0.30), Align2::CENTER_CENTER, tr("Drops in the bright zone"), regular(11.0), k.muted);
        let place = |s: Stick| c + vec2(s.x, -s.y) / FULL.max(s.magnitude()) * r;
        if let Some(l) = &self.last {
            let color = if l.won { k.accent_hi } else { k.error };
            p.add(Shape::line(l.path.iter().map(|s| place(*s)).collect(), Stroke::new(2.0, color)));
            for s in &l.path {
                p.circle_filled(place(*s), 3.0, color);
            }
        }
        let units = x.v.smash.scale.units(x.v.state.left);
        p.circle(place(units), 7.0, k.accent, Stroke::new(2.0, k.text));

        ui.spacing_mut().item_spacing.y = 3.0;
        let g = crate::smash::in_melee(units);
        let level = g.x.abs() >= 0.7 && g.y > -DEAD / FULL;
        let in_zone = -g.y * FULL >= high - 0.01 && -g.y * FULL < low;
        self.steps(ui, [level || in_zone, shield, in_zone], playing);
    }

    /// The three steps, and the last try in words.
    fn steps(&self, ui: &mut Ui, done: [bool; 3], playing: bool) {
        let k = pal();
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.spacing_mut().interact_size.y = 18.0;
        for (ok, text) in done.into_iter().zip(["1. Stick fully left or right", "2. Shield", "3. Curve down along the gate"]) {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 18.0), Sense::hover());
                ui.painter().circle(r.center(), 5.0, if ok { k.accent_hi } else { Color32::TRANSPARENT }, Stroke::new(1.5, if ok { k.accent_hi } else { k.rim }));
                ui.label(RichText::new(text).size(13.0).color(if ok { k.text } else { k.muted }));
            });
        }
        match &self.last {
            Some(l) => {
                let end = l.path.last().copied().unwrap_or_default();
                let a = (-end.y).atan2(end.x.abs()).to_degrees();
                ui.add(Label::new(RichText::new(&l.text).font(semibold(13.0)).color(if l.won { k.accent_hi } else { k.text })).wrap());
                muted(ui, &format!("{}: {a:.0}°, {:.4}, {} frames", if end.x < 0.0 { "Left" } else { "Right" }, end.y / FULL, l.frames));
                match self.hint() {
                    Some(h) => muted(ui, &h),
                    None => muted(ui, &format!("Left {} of {}, right {} of {}", self.sides[0].1, self.sides[0].0, self.sides[1].1, self.sides[1].0)),
                };
            }
            None if playing => {
                muted(ui, "Your curve appears here after each try.");
            }
            None => {
                muted(ui, "Try the movement here, then press Start.");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::practice::UCF_LOW;

    #[test]
    fn the_longest_result_fits_below_the_circle() {
        for (lang, _, name) in crate::lang::Lang::ALL {
            let ctx = Context::default();
            Letters::default().follow(&ctx, lang, false);
            let mut high = 0.0;
            for _ in 0..3 {
                let mut out = ctx.run_ui(RawInput::default(), |ui| {
                    let g = DropGate {
                        judged: 0,
                        sides: [(8, 8), (8, 2)],
                        misses: [(0, 0), (5, 1)],
                        last: Some(Curve { path: vec![Stick { x: 58.0, y: -55.0 }], frames: 12, won: false, text: "Spot dodge: start from left or right".into() }),
                    };
                    let area = Rect::from_min_size(Pos2::ZERO, vec2(290.0 - 36.0, 400.0));
                    let mut child = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::top_down(Align::Min)));
                    g.steps(&mut child, [true; 3], true);
                    high = child.min_rect().height();
                });
                out.textures_delta.clear();
            }
            // The card is 412 high, with 30 for its edges and 28 for the title.
            assert!(high > 100.0 && high <= 412.0 - 30.0 - 28.0 - CIRCLE - 3.0, "{name}: {high}");
        }
    }

    #[test]
    fn the_curve_starts_where_the_stick_was_level() {
        let at = |n: i64, x: f32, y: f32, held| Frame { n, held, left: Stick { x, y }, ..Default::default() };
        let frames = [at(1, 0.0, 0.0, 0), at(2, 80.0, 0.0, SHIELD), at(3, 80.0, 0.0, SHIELD), at(4, 72.0, -34.0, SHIELD), at(5, 58.0, -55.0, SHIELD), at(6, 0.0, 0.0, 0)];
        let c = curve_of(&frames);
        assert_eq!((c.first().unwrap().n, c.last().unwrap().n), (3, 5));
        assert!((degrees(53.0) - 41.5).abs() < 0.1 && (degrees(UCF_LOW) - 53.1).abs() < 0.1);
    }

    #[test]
    fn a_weak_side_is_named() {
        let g = DropGate { sides: [(8, 2), (8, 8)], misses: [(5, 1), (0, 0)], ..Default::default() };
        assert!(g.hint().unwrap().contains("left"));
        let g = DropGate { sides: [(8, 7), (8, 8)], ..Default::default() };
        assert_eq!(g.hint(), None);
    }
}
