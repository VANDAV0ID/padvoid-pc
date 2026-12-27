//! Small technical drawings for the page about controller mods.

use super::words::{tr};
use super::theme::*;
use crate::mods::Picture;
use eframe::egui::epaint::EllipseShape;
use eframe::egui::*;
use std::f32::consts::{PI, TAU};

/// Draws in units from -10 to 10.
struct Pen<'a> {
    p: &'a Painter,
    o: Pos2,
    s: f32,
    /// Outlines, the part that changes and filled areas.
    line: Color32,
    hot: Color32,
    fill: Color32,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.s
    }

    fn pen(&self, c: Color32) -> Stroke {
        Stroke::new((self.s * 0.55).max(1.2), c)
    }

    fn path(&self, points: &[(f32, f32)], c: Color32) {
        self.p.add(Shape::line(points.iter().map(|&(x, y)| self.at(x, y)).collect(), self.pen(c)));
    }

    fn area(&self, points: &[(f32, f32)], c: Color32) {
        self.p.add(Shape::convex_polygon(points.iter().map(|&(x, y)| self.at(x, y)).collect(), c, Stroke::NONE));
    }

    fn dot(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_filled(self.at(x, y), r * self.s, c);
    }

    fn ring(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_stroke(self.at(x, y), r * self.s, self.pen(c));
    }

    /// Filled and with an outline.
    fn block(&self, x: f32, y: f32, w: f32, h: f32, r: f32, line: Color32) {
        let b = Rect::from_min_size(self.at(x, y), vec2(w, h) * self.s);
        self.p.rect(b, r * self.s, self.fill, self.pen(line), StrokeKind::Middle);
    }

    fn solid(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color32) {
        self.p.rect_filled(Rect::from_min_size(self.at(x, y), vec2(w, h) * self.s), r * self.s, c);
    }

    fn arc(&self, x: f32, y: f32, r: f32, from: f32, to: f32, c: Color32) {
        let v: Vec<(f32, f32)> = (0..=18).map(|i| from + (to - from) * i as f32 / 18.0).map(|g| (x + g.cos() * r, y + g.sin() * r)).collect();
        self.path(&v, c);
    }

    fn oval(&self, x: f32, y: f32, rx: f32, ry: f32, c: Color32) {
        self.p.add(EllipseShape::stroke(self.at(x, y), vec2(rx, ry) * self.s, self.pen(c)));
    }

    fn arrow(&self, from: (f32, f32), to: (f32, f32), c: Color32) {
        self.path(&[from, to], c);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let l = dx.hypot(dy).max(0.01);
        let (dx, dy) = (dx / l, dy / l);
        self.area(&[(to.0 + dx * 2.0, to.1 + dy * 2.0), (to.0 - dy * 1.8, to.1 + dx * 1.8), (to.0 + dy * 1.8, to.1 - dx * 1.8)], c);
    }

    /// A stick from the side, leaning by `lean`.
    fn stick(&self, lean: f32, cap: Color32) {
        self.path(&[(0.0, 4.0), (lean, -5.0)], self.line);
        self.solid(lean - 5.0, -7.6, 10.0, 3.0, 1.4, cap);
    }

    fn spring(&self, x: f32, top: f32, bottom: f32, w: f32, c: Color32) {
        let v: Vec<(f32, f32)> = (0..=8).map(|i| (x + if i % 2 == 0 { -w } else { w }, top + (bottom - top) * i as f32 / 8.0)).collect();
        self.path(&v, c);
    }

    /// A trigger from the side.
    fn trigger(&self, turn: f32, c: Color32) {
        let v: Vec<(f32, f32)> = [(-6.0, -6.0), (2.0, -7.0), (6.4, -2.0), (7.0, 5.0), (3.4, 5.6), (1.6, 0.6), (-6.0, -1.0)]
            .iter()
            .map(|&(x, y)| {
                let (s, k) = turn.sin_cos();
                let (x, y) = (x + 6.0, y + 4.0);
                (x * k - y * s - 6.0, x * s + y * k - 4.0)
            })
            .collect();
        let mut closed = v.clone();
        closed.push(v[0]);
        self.path(&closed, c);
        self.dot(-5.0, -3.6, 0.9, self.line);
    }

    /// The outline of a pad.
    fn pad(&self, c: Color32) {
        let half = [(0.0, -5.0), (4.4, -5.4), (7.4, -4.0), (9.4, 3.0), (8.6, 6.4), (6.0, 5.6), (3.6, 2.2), (0.0, 2.2)];
        let mut v: Vec<(f32, f32)> = half.to_vec();
        v.extend(half.iter().rev().map(|&(x, y)| (-x, y)));
        self.path(&v, c);
    }
}

pub fn draw(p: &Painter, r: Rect, picture: Picture) {
    let k = pal();
    p.rect_filled(r, k.control_radius, k.part);
    let a = Pen { p, o: r.center(), s: r.height().min(r.width()) / 26.0, line: k.muted, hot: k.accent_hi, fill: k.card };
    let (line, hot) = (a.line, a.hot);
    let soft = hot.gamma_multiply(0.45);
    match picture {
        Picture::Magnet => {
            a.stick(2.6, line);
            a.solid(-2.6, 3.0, 2.6, 2.6, 0.4, hot);
            a.solid(0.0, 3.0, 2.6, 2.6, 0.4, soft);
            a.block(-5.0, 8.0, 10.0, 2.4, 0.6, line);
            for w in [3.0, 5.6] {
                a.arc(0.0, 4.2, w, 0.4, PI - 0.4, hot);
            }
        }
        Picture::Field => {
            a.block(-7.0, -2.0, 14.0, 9.0, 1.0, line);
            for (i, x) in [-4.0, 0.0, 4.0].into_iter().enumerate() {
                a.solid(x - 1.4, 0.4, 2.8, 4.4, 0.4, if i == 1 { hot } else { soft });
            }
            for i in 0..3 {
                let r = 3.0 + i as f32 * 2.4;
                a.arc(0.0, -2.6, r, PI + 0.3, TAU - 0.3, if i == 0 { hot } else { soft });
            }
        }
        Picture::Center => {
            a.ring(0.0, 0.0, 8.0, line);
            for i in 0..4 {
                let (s, c) = (i as f32 * PI / 2.0).sin_cos();
                a.path(&[(c * 3.4, s * 3.4), (c * 9.6, s * 9.6)], soft);
            }
            a.dot(0.0, 0.0, 1.8, hot);
        }
        Picture::Notches | Picture::Plate => {
            let r = if picture == Picture::Plate { 6.0 } else { 8.4 };
            if picture == Picture::Plate {
                a.block(-9.6, -9.6, 19.2, 19.2, 3.0, line);
            }
            let v: Vec<(f32, f32)> = (0..=160)
                .map(|i| i as f32 / 160.0 * TAU)
                .map(|g| {
                    let to_notch = (g / (PI / 4.0) - 0.5).fract().abs();
                    let near = to_notch.min(1.0 - to_notch);
                    let r = r + (1.0 - near * 7.0).max(0.0) * 1.5;
                    (g.cos() * r, g.sin() * r)
                })
                .collect();
            a.path(&v, hot);
            let (s, c) = (PI / 8.0).sin_cos();
            a.path(&[(0.0, 0.0), (c * (r - 1.0), s * (r - 1.0))], soft);
            a.dot(c * (r - 1.0), s * (r - 1.0), 1.5, line);
        }
        Picture::Swing => {
            a.path(&[(-9.0, 0.0), (9.0, 0.0)], line);
            let curve = |size: f32| -> Vec<(f32, f32)> {
                (0..=48)
                    .map(|i| i as f32 / 48.0)
                    .map(|u| (-9.0 + u * 18.0, if u < 0.2 { -7.0 } else { -7.0 * (-(u - 0.2) * 7.0).exp() * ((u - 0.2) * 15.0).cos().max(-size) }))
                    .collect()
            };
            a.path(&curve(1.0).iter().map(|p| (p.0, if p.1 > 0.0 { p.1 * 3.0 } else { p.1 })).collect::<Vec<_>>(), soft);
            a.path(&(0..=48).map(|i| i as f32 / 48.0).map(|u| (-9.0 + u * 18.0, if u < 0.2 { -7.0 } else { -7.0 * (-(u - 0.2) * 8.0).exp() })).collect::<Vec<_>>(), hot);
        }
        Picture::Box => {
            a.path(&[(0.0, -2.0), (0.0, -9.0)], line);
            a.block(-6.4, -2.0, 12.8, 11.0, 1.2, hot);
            a.spring(0.0, 0.0, 7.0, 2.6, soft);
            for s in [-1.0, 1.0] {
                a.solid(s * 7.8 - 1.0, 1.0, 2.0, 5.0, 0.4, line);
            }
        }
        Picture::Cap => {
            a.path(&[(-9.0, 7.0), (9.0, 7.0)], line);
            for (x, h, c) in [(-5.0, 3.0, line), (4.0, 10.0, hot)] {
                a.path(&[(x, 7.0), (x, 7.0 - h)], c);
                a.solid(x - 3.8, 4.4 - h, 7.6, 2.8, 1.3, c);
            }
        }
        Picture::Ring => {
            a.stick(0.0, line);
            a.oval(0.0, 1.0, 8.0, 2.8, hot);
            a.oval(0.0, 2.6, 8.0, 2.8, soft);
        }
        Picture::Drop => {
            a.ring(0.0, 0.0, 8.4, line);
            a.arc(0.0, 0.0, 6.6, 0.4, 2.4, hot);
            a.arc(0.0, 0.0, 6.6, 3.6, 5.2, soft);
            a.area(&[(-2.6, 1.0), (0.0, -4.4), (2.6, 1.0)], hot);
            a.dot(0.0, 1.4, 2.7, hot);
        }
        Picture::Octagon => {
            let v: Vec<(f32, f32)> = (0..=8).map(|i| ((i as f32 + 0.5) * PI / 4.0).sin_cos()).map(|(s, c)| (c * 8.8, s * 8.8)).collect();
            a.path(&v, hot);
            a.ring(0.0, 0.0, 3.6, line);
            for i in 0..8 {
                let (s, c) = (i as f32 * PI / 4.0).sin_cos();
                a.dot(c * 6.0, s * 6.0, 0.6, soft);
            }
        }
        Picture::Gears => {
            for (x, y, r, c) in [(-3.6, 2.4, 4.6, hot), (4.4, -3.4, 3.6, line)] {
                a.ring(x, y, r, c);
                a.ring(x, y, r * 0.35, c);
                for i in 0..9 {
                    let (s, k) = (i as f32 / 9.0 * TAU + x).sin_cos();
                    a.path(&[(x + k * r, y + s * r), (x + k * (r + 1.6), y + s * (r + 1.6))], c);
                }
            }
        }
        Picture::Switch => {
            a.solid(-4.4, -8.6, 8.8, 3.6, 1.6, line);
            a.path(&[(0.0, -5.0), (0.0, -1.4)], line);
            a.block(-7.0, 1.0, 14.0, 6.6, 1.0, hot);
            a.solid(-1.8, -1.0, 3.6, 2.0, 0.4, hot);
            for x in [-4.6, 0.0, 4.6] {
                a.path(&[(x, 7.6), (x, 10.0)], line);
            }
        }
        Picture::Shoulder => {
            a.path(&[(-9.0, 6.0), (-6.4, -1.4), (0.0, -4.0), (6.4, -1.4), (9.0, 6.0)], line);
            a.solid(-5.6, -8.0, 11.2, 3.0, 1.4, hot);
            p.text(a.at(0.0, 2.6), Align2::CENTER_CENTER, tr("Z"), semibold(a.s * 7.0), hot);
        }
        Picture::Swap => {
            for (x, t, c) in [(-5.6, "Z", hot), (5.6, "Y", line)] {
                a.ring(x, 0.0, 3.8, c);
                p.text(a.at(x, 0.0), Align2::CENTER_CENTER, tr(t), semibold(a.s * 5.0), c);
            }
            a.arrow((-4.0, -6.4), (3.6, -6.4), soft);
            a.arrow((4.0, 6.4), (-3.6, 6.4), soft);
        }
        Picture::Low => {
            a.path(&[(-10.0, 0.0), (-7.0, 0.0), (-7.0, 5.0)], line);
            a.path(&[(0.0, 5.0), (0.0, 0.0), (2.0, 0.0), (2.0, 5.0)], line);
            a.path(&[(9.0, 5.0), (9.0, 0.0), (10.0, 0.0)], line);
            a.solid(-6.0, -3.4, 5.0, 8.0, 1.4, line);
            a.solid(3.0, 0.2, 5.0, 4.4, 1.4, hot);
            a.arrow((5.5, -7.6), (5.5, -3.6), soft);
        }
        Picture::Flex => {
            a.block(-3.0, 3.0, 6.0, 7.0, 0.4, soft);
            a.block(-8.0, -8.4, 16.0, 12.0, 4.0, line);
            for (x, y) in [(0.0, -5.6), (4.4, -2.4), (0.0, 0.8), (-4.4, -2.4)] {
                a.dot(x, y, 1.6, hot);
            }
        }
        Picture::Back => {
            a.pad(line);
            for s in [-1.0, 1.0] {
                a.area(&[(s * 2.4, -1.4), (s * 6.4, -3.0), (s * 7.4, 2.8), (s * 5.4, 3.4)], hot);
            }
        }
        Picture::Tape => {
            a.ring(0.0, 0.0, 8.6, line);
            for i in 0..4 {
                let (s, c) = (i as f32 * PI / 2.0).sin_cos();
                a.dot(c * 4.8, s * 4.8, 1.9, line);
                let (x, y) = (c * 6.4, s * 6.4);
                let (w, h) = if i % 2 == 0 { (2.0, 6.0) } else { (6.0, 2.0) };
                a.solid(x - w / 2.0, y - h / 2.0, w, h, 0.3, hot);
            }
        }
        Picture::Cross => {
            a.ring(0.0, 0.0, 8.8, soft);
            a.solid(-2.2, -7.0, 4.4, 14.0, 1.0, hot);
            a.solid(-7.0, -2.2, 14.0, 4.4, 1.0, hot);
            a.dot(0.0, 0.0, 1.4, a.fill);
        }
        Picture::Dome => {
            a.path(&[(-9.0, 7.0), (9.0, 7.0)], line);
            a.path(&[(-8.0, 6.0), (-5.4, 5.0), (-3.4, -2.0), (3.4, -2.0), (5.4, 5.0), (8.0, 6.0)], hot);
            a.solid(-1.8, 0.4, 3.6, 1.8, 0.4, soft);
            a.solid(-4.4, -7.4, 8.8, 3.4, 1.4, line);
        }
        Picture::Keys => {
            for (i, (x, y)) in [(-6.4, -1.6), (0.0, -4.4), (6.4, -1.6), (-3.2, 5.2), (3.2, 5.2)].into_iter().enumerate() {
                if i == 1 {
                    a.dot(x, y, 2.9, hot);
                } else {
                    a.ring(x, y, 2.7, line);
                }
            }
        }
        Picture::Plug => {
            a.trigger(0.0, line);
            a.solid(-3.0, 1.0, 3.6, 5.6, 0.8, hot);
            a.path(&[(-6.0, 7.6), (6.0, 7.6)], line);
        }
        Picture::Spring => {
            a.trigger(0.0, line);
            a.spring(-1.0, 0.6, 7.6, 2.4, hot);
            a.path(&[(-6.0, 8.4), (4.0, 8.4)], line);
        }
        Picture::Hair => {
            a.trigger(0.0, line);
            a.trigger(0.12, soft);
            a.block(-5.0, 4.6, 6.0, 3.6, 0.6, hot);
            a.solid(-3.0, 3.2, 2.0, 1.4, 0.2, hot);
        }
        Picture::Stop => {
            a.trigger(0.0, line);
            a.path(&[(-7.6, 3.0), (-1.0, 3.0)], hot);
            a.path(&[(-7.6, 3.0), (-7.6, 8.0)], hot);
            a.arc(-5.0, -3.6, 12.6, 0.62, 1.1, soft);
        }
        Picture::Extender => {
            a.trigger(0.0, line);
            a.path(&[(3.0, -8.6), (8.6, -3.0), (9.4, 6.4), (6.0, 8.0)], hot);
        }
        Picture::Shell => {
            a.pad(line);
            a.area(&[(0.4, -4.4), (4.2, -4.8), (6.8, -3.6), (6.2, 1.6), (0.4, 1.6)], hot);
            a.area(&[(6.2, 0.0), (7.8, -1.0), (8.8, 3.0), (8.2, 5.8), (6.4, 5.0), (4.4, 2.0)], hot);
        }
        Picture::Brush => {
            a.path(&[(8.4, -8.4), (1.6, -1.6)], line);
            a.area(&[(2.6, -3.0), (3.4, -0.6), (-1.0, 4.4), (-3.4, 2.0)], hot);
            a.path(&[(-9.0, 7.6), (-5.0, 5.6), (-1.0, 8.0), (4.0, 6.0), (9.0, 7.6)], hot);
        }
        Picture::Grip => {
            a.block(-5.6, -9.0, 11.2, 18.0, 5.0, line);
            for y in 0..6 {
                for x in 0..3 {
                    a.dot(-2.8 + x as f32 * 2.8, -5.6 + y as f32 * 2.4, 0.7, hot);
                }
            }
        }
        Picture::Light => {
            a.dot(0.0, 0.0, 3.0, hot);
            for i in 0..8 {
                let (s, c) = (i as f32 * PI / 4.0).sin_cos();
                a.path(&[(c * 5.0, s * 5.0), (c * 8.4, s * 8.4)], if i % 2 == 0 { hot } else { soft });
            }
        }
        Picture::Jack => {
            a.block(-9.0, -6.0, 9.6, 9.6, 4.8, hot);
            a.dot(-4.2, -1.2, 2.4, hot);
            a.path(&[(0.6, -1.2), (4.0, -1.2), (4.0, 6.0), (6.0, 6.0)], line);
            a.solid(6.0, 4.6, 3.4, 2.8, 0.6, line);
        }
        Picture::Board => {
            a.block(-9.0, -7.0, 18.0, 14.0, 2.0, hot);
            a.solid(-3.0, -2.6, 6.0, 5.2, 0.4, line);
            for i in 0..3 {
                let y = -1.8 + i as f32 * 1.8;
                a.path(&[(-3.0, y), (-6.4, y * 2.4)], soft);
                a.path(&[(3.0, y), (6.4, y * 2.4)], soft);
                a.dot(-6.6, y * 2.4, 0.8, hot);
                a.dot(6.6, y * 2.4, 0.8, hot);
            }
        }
        Picture::Radio => {
            a.pad(line);
            for i in 0..3 {
                a.arc(0.0, -4.4, 1.6 + i as f32 * 2.0, PI + 0.7, TAU - 0.7, if i == 0 { hot } else { soft });
            }
            a.dot(0.0, -4.6, 0.9, hot);
        }
        Picture::Port => {
            a.block(-8.6, -4.0, 17.2, 8.0, 4.0, hot);
            a.solid(-5.4, -0.9, 10.8, 1.8, 0.6, line);
        }
        Picture::Cable => {
            let v: Vec<(f32, f32)> = (0..=30).map(|i| i as f32 / 30.0).map(|u| (-8.0 + u * 13.0, (u * 9.0).sin() * 4.6)).collect();
            a.path(&v, hot);
            a.solid(5.0, 0.0, 4.4, 4.0, 0.6, line);
            a.solid(-9.6, -1.2, 2.4, 2.4, 0.5, line);
        }
        Picture::Battery => {
            a.block(-9.0, -5.0, 16.4, 10.0, 1.6, line);
            a.solid(7.8, -2.0, 1.8, 4.0, 0.4, line);
            for i in 0..4 {
                a.solid(-7.4 + i as f32 * 3.6, -3.4, 2.6, 6.8, 0.4, if i < 3 { hot } else { soft });
            }
        }
        Picture::Lever => {
            a.block(-9.0, 4.4, 18.0, 4.4, 1.0, line);
            a.path(&[(-4.6, 4.4), (-3.0, -4.0)], line);
            a.dot(-2.8, -5.6, 2.7, hot);
            for (x, y) in [(2.0, 2.6), (6.0, 2.6)] {
                a.solid(x - 1.4, y, 2.8, 1.6, 0.6, hot);
            }
        }
        Picture::Motor => {
            a.block(-7.6, -4.4, 9.0, 8.8, 1.0, line);
            a.path(&[(1.4, 0.0), (4.6, 0.0)], line);
            a.solid(4.6, -0.6, 3.6, 6.2, 1.0, line);
            a.path(&[(-9.0, -8.6), (9.0, 8.6)], hot);
            a.path(&[(-9.0, 8.6), (9.0, -8.6)], hot);
        }
        Picture::Weight => {
            a.area(&[(-5.0, -3.0), (5.0, -3.0), (8.0, 8.0), (-8.0, 8.0)], hot);
            a.ring(0.0, -5.6, 2.6, line);
        }
        Picture::Spray => {
            a.block(1.0, -3.0, 7.0, 12.0, 1.6, line);
            a.solid(2.6, -6.4, 3.8, 3.0, 0.8, line);
            a.solid(2.0, 1.0, 5.0, 3.4, 0.4, soft);
            for (x, y) in [(-1.4, -5.4), (-4.2, -7.4), (-4.6, -4.8), (-7.6, -8.6), (-8.0, -5.6), (-7.4, -2.8)] {
                a.dot(x, y, 0.9, hot);
            }
        }
        Picture::Sliders => {
            for (i, x) in [3.4, -4.2, 1.0].into_iter().enumerate() {
                let y = -6.0 + i as f32 * 6.0;
                a.path(&[(-8.6, y), (8.6, y)], line);
                a.path(&[(-8.6, y), (x, y)], hot);
                a.dot(x, y, 2.0, hot);
            }
        }
        Picture::Module => {
            a.block(-9.0, 1.0, 18.0, 8.0, 1.6, line);
            a.path(&[(-4.4, 1.0), (-4.4, 5.0), (4.4, 5.0), (4.4, 1.0)], soft);
            a.block(-4.0, -4.6, 8.0, 5.0, 0.8, hot);
            a.path(&[(0.0, -4.6), (0.0, -7.0)], hot);
            a.solid(-3.0, -9.0, 6.0, 2.2, 1.0, hot);
            a.arrow((7.0, -3.0), (7.0, -7.0), soft);
        }
        Picture::Ball => {
            a.block(-8.0, 6.0, 16.0, 3.0, 0.8, line);
            a.path(&[(0.0, 6.0), (0.0, -1.0)], line);
            a.dot(0.0, -4.0, 4.6, hot);
            a.arc(0.0, -4.0, 7.2, PI + 0.5, TAU - 0.5, soft);
        }
        Picture::Coil => {
            a.path(&[(-7.0, -8.6), (7.0, -8.6)], line);
            a.path(&[(-7.0, 8.6), (7.0, 8.6)], line);
            let v: Vec<(f32, f32)> = (0..=80).map(|i| i as f32 / 80.0).map(|u| ((u * TAU * 4.0).cos() * 5.4, -7.4 + u * 14.8 + (u * TAU * 4.0).sin() * 0.9)).collect();
            a.path(&v, hot);
        }
        Picture::Card => {
            a.block(-7.6, -7.6, 15.2, 15.2, 2.0, line);
            a.ring(0.0, 0.0, 5.6, line);
            a.area(&[(-4.0, -2.6), (3.0, -4.2), (4.0, 2.4), (-3.0, 4.0)], hot);
        }
        Picture::Pulse => {
            a.path(&[(-9.6, 0.0), (-5.0, 0.0), (-3.2, -3.0), (-1.4, 0.0), (0.0, 0.0), (1.4, -8.6), (3.4, 6.6), (4.8, 0.0), (9.6, 0.0)], hot);
        }
        Picture::Chip => {
            a.block(-7.0, -7.0, 14.0, 10.0, 1.2, line);
            a.arc(0.0, 1.0, 4.8, PI, TAU, hot);
            a.path(&[(0.0, 0.8), (2.6, -3.0)], hot);
            a.dot(0.0, 0.8, 1.2, hot);
            for x in [-4.0, 0.0, 4.0] {
                a.path(&[(x, 3.0), (x, 8.6)], line);
            }
        }
        Picture::Caps => {
            a.path(&[(-9.0, 8.0), (-6.6, -1.0), (0.6, -1.0), (3.0, 8.0), (-9.0, 8.0)], line);
            a.area(&[(0.4, 2.0), (2.4, -6.6), (7.6, -6.6), (9.6, 2.0)], hot);
            a.arrow((-3.0, -3.0), (-3.0, -7.0), soft);
        }
        Picture::Quiet => {
            a.area(&[(-9.0, -2.6), (-5.6, -2.6), (-1.0, -6.8), (-1.0, 6.8), (-5.6, 2.6), (-9.0, 2.6)], line);
            a.path(&[(3.0, -3.2), (9.0, 3.2)], hot);
            a.path(&[(3.0, 3.2), (9.0, -3.2)], hot);
        }
        Picture::Wrap => {
            a.dot(0.0, 0.0, 5.0, line);
            a.arc(0.0, 0.0, 6.8, 0.6, TAU - 0.1, hot);
            a.path(&[(6.8, -0.6), (9.6, -4.6)], hot);
            a.ring(0.0, 0.0, 9.2, soft);
        }
        Picture::Bumper => {
            a.pad(line);
            a.path(&[(-9.4, -4.4), (-7.4, -7.6), (-2.6, -8.6), (2.6, -8.6), (7.4, -7.6), (9.4, -4.4)], hot);
            a.path(&[(-7.0, -5.6), (-2.6, -6.8), (2.6, -6.8), (7.0, -5.6)], hot);
        }
        Picture::Holes => {
            a.ring(0.0, 0.0, 8.4, line);
            a.ring(0.0, 0.0, 5.4, line);
            for i in 0..8 {
                let (s, c) = (i as f32 * PI / 4.0).sin_cos();
                a.dot(c * 6.9, s * 6.9, 0.9, hot);
            }
            a.dot(0.0, 0.0, 2.4, soft);
        }
        Picture::Bald => {
            a.ring(-5.0, 0.0, 4.0, line);
            p.text(a.at(-5.0, 0.0), Align2::CENTER_CENTER, tr("A"), semibold(a.s * 5.4), line);
            a.arrow((-0.4, 0.0), (0.4, 0.0), soft);
            a.dot(6.0, 0.0, 4.0, hot);
        }
        Picture::Mold => {
            a.block(-9.0, 0.0, 18.0, 9.0, 1.6, line);
            for x in [-4.4, 4.4] {
                a.area(&(0..=12).map(|i| (i as f32 / 12.0 * PI).sin_cos()).map(|(s, c)| (x + c * 3.0, 0.4 + s * 5.0)).collect::<Vec<_>>(), hot);
            }
            a.area(&[(3.0, -5.0), (4.4, -8.6), (5.8, -5.0)], hot);
            a.dot(4.4, -4.6, 1.5, hot);
        }
        Picture::Keyswitch => {
            a.block(-6.6, -1.0, 13.2, 9.6, 1.2, line);
            a.area(&[(-5.0, -1.0), (-3.4, -4.4), (3.4, -4.4), (5.0, -1.0)], line);
            a.solid(-1.1, -9.0, 2.2, 5.6, 0.3, hot);
            a.solid(-2.8, -7.6, 5.6, 2.0, 0.3, hot);
        }
        Picture::Skin => {
            a.block(-7.0, -8.6, 14.0, 17.2, 2.0, line);
            a.area(&[(-7.0, -2.0), (0.4, 8.6), (-5.4, 8.6), (-7.0, 7.0)], soft);
            a.area(&[(-7.0, -2.0), (0.4, 8.6), (1.6, 0.2)], hot);
        }
        Picture::Art => {
            a.block(-9.0, -6.6, 18.0, 13.2, 1.4, line);
            a.area(&[(-8.0, 5.6), (-3.0, -1.4), (1.6, 5.6)], soft);
            a.area(&[(-2.0, 5.6), (3.2, -0.2), (8.0, 5.6)], hot);
            a.dot(5.4, -3.4, 1.5, hot);
        }
        Picture::Latch => {
            a.block(-3.6, -9.0, 7.2, 18.0, 1.0, line);
            a.path(&[(0.0, -9.0), (0.0, 9.0)], line);
            a.area(&[(3.6, -2.6), (7.8, -0.4), (7.8, 1.4), (3.6, 2.6)], hot);
            a.spring(-1.8, -2.0, 2.0, 1.0, soft);
        }
        Picture::Update => {
            a.arc(0.0, 0.0, 7.6, -0.4, PI + 0.6, line);
            a.arrow((0.0, -8.4), (0.0, 1.0), hot);
            a.path(&[(-4.0, 4.6), (4.0, 4.6)], hot);
        }
        Picture::Speed => {
            a.arc(0.0, 3.0, 8.4, PI - 0.3, TAU + 0.3, line);
            for i in 0..5 {
                let (s, c) = (PI + i as f32 * PI / 4.0).sin_cos();
                a.path(&[(c * 6.2, 3.0 + s * 6.2), (c * 7.6, 3.0 + s * 7.6)], soft);
            }
            a.path(&[(0.0, 3.0), (4.6, -1.2)], hot);
            a.dot(0.0, 3.0, 1.4, hot);
        }
        Picture::Screen => {
            a.block(-8.6, -6.0, 17.2, 11.0, 1.2, line);
            a.solid(-6.6, -4.2, 13.2, 7.4, 0.4, soft);
            for x in [-3.6, 0.0, 3.6] {
                a.dot(x, -0.6, 1.2, hot);
            }
            for x in [-3.0, -1.0, 1.0, 3.0] {
                a.path(&[(x, 5.0), (x, 8.6)], line);
            }
        }
        Picture::Aviator => {
            a.ring(-3.6, 0.0, 5.6, hot);
            for i in 0..5 {
                let (s, c) = (i as f32 / 5.0 * TAU - PI / 2.0).sin_cos();
                a.dot(-3.6 + c * 3.0, s * 3.0, 0.9, line);
            }
            a.path(&[(2.0, 0.0), (5.0, 0.0), (6.4, 3.6), (9.6, 3.6)], line);
        }
        Picture::Socket => {
            a.arc(0.0, 0.0, 7.4, PI, TAU, line);
            for s in [-1.0, 1.0] {
                a.solid(s * 7.4 - 1.8, -0.4, 3.6, 7.0, 1.4, hot);
            }
            a.ring(0.0, 4.4, 2.0, soft);
        }
        Picture::Phone => {
            a.block(-7.6, -9.4, 15.2, 8.6, 1.4, hot);
            a.path(&[(0.0, -0.8), (0.0, 1.8)], line);
            let q = Pen { p, o: a.at(0.0, 4.6), s: a.s * 0.72, line, hot, fill: a.fill };
            q.pad(line);
        }
        Picture::Hum => {
            a.block(-6.6, -4.4, 8.0, 8.8, 1.0, line);
            a.path(&[(1.4, 0.0), (3.6, 0.0)], line);
            a.solid(3.6, -0.6, 3.4, 6.0, 1.0, hot);
            for r in [1.0, 2.6] {
                a.arc(-7.4, 0.0, r + 0.8, PI - 0.9, PI + 0.9, soft);
                a.arc(7.4, 1.0, r + 0.8, -0.9, 0.9, soft);
            }
        }
    }
}
