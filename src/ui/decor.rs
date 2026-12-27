//! Decorations for the special themes: a small scene, things that fall behind the cards, and a
//! garland along the top. All of it is drawn with simple shapes, so it stays sharp at any size.

mod countries;
mod flags;
mod games;
mod icons;
mod memes;
mod movies;
mod play;
mod shapes;

use super::theme::{color, mix, pal, rgb, semibold};
use crate::settings::Special;
use crate::special::{KNOCKOUT, Theme};
use eframe::egui::*;
use std::f32::consts::{PI, TAU};

/// Size of the space that every scene is drawn in.
pub const SCENE: Vec2 = vec2(260.0, 170.0);

const WHITE: Color32 = rgb(246, 249, 252);
const BLACK: Color32 = rgb(18, 18, 22);
const GOLD: Color32 = rgb(255, 208, 92);
const FLAG_RED: Color32 = rgb(200, 16, 46);
const FLAG_BLUE: Color32 = rgb(0, 32, 91);
const WOOD: Color32 = rgb(112, 74, 46);
const SPRUCE: Color32 = rgb(34, 98, 66);
/// Brunost.
const CHEESE: Color32 = rgb(176, 108, 54);
const LIGHTS: [Color32; 5] =
    [rgb(255, 92, 84), rgb(255, 214, 92), rgb(98, 214, 122), rgb(98, 172, 255), rgb(226, 132, 255)];

/// A number from 0 to 1 that is always the same for the same input.
fn noise(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ salt.wrapping_mul(0x85EB_CA6B);
    x = (x ^ x >> 15).wrapping_mul(0x2C1B_3C6D);
    x = (x ^ x >> 12).wrapping_mul(0x297A_2D39);
    (x ^ x >> 15) as f32 / u32::MAX as f32
}

/// Draws in its own coordinates, which can be scaled, turned and mirrored.
struct Art<'a> {
    p: &'a Painter,
    origin: Pos2,
    /// Where one step to the right and one step down go.
    axes: [Vec2; 2],
    scale: f32,
    /// Below 1, colors move towards the background.
    fade: f32,
}

impl<'a> Art<'a> {
    fn new(p: &'a Painter, origin: Pos2, scale: f32) -> Self {
        Self { p, origin, axes: [vec2(scale, 0.0), vec2(0.0, scale)], scale, fade: 1.0 }
    }

    /// The same picture with its zero at `x`, `y`, drawn larger, turned or mirrored.
    fn sub(&self, x: f32, y: f32, scale: f32, turn: f32, mirrored: bool) -> Self {
        let (sin, cos) = (turn.sin() * scale, turn.cos() * scale);
        let to = |x: f32, y: f32| self.axes[0] * x + self.axes[1] * y;
        let right = to(cos, sin);
        let axes = [if mirrored { -right } else { right }, to(-sin, cos)];
        Self { p: self.p, origin: self.at(x, y), axes, scale: self.scale * scale, fade: self.fade }
    }
}

impl Art<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + self.axes[0] * x + self.axes[1] * y
    }

    fn tint(&self, c: Color32) -> Color32 {
        if self.fade < 1.0 { mix(pal().bg, c, self.fade) } else { c }
    }

    fn dot(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_filled(self.at(x, y), r * self.scale, self.tint(c));
    }

    fn poly(&self, points: &[(f32, f32)], c: Color32) {
        let v = points.iter().map(|(x, y)| self.at(*x, *y)).collect();
        self.p.add(Shape::convex_polygon(v, self.tint(c), Stroke::NONE));
    }

    fn line(&self, points: &[(f32, f32)], width: f32, c: Color32) {
        let c = self.tint(c);
        let v: Vec<Pos2> = points.iter().map(|(x, y)| self.at(*x, *y)).collect();
        let w = width * self.scale;
        if w > 1.5 {
            for end in [v[0], v[v.len() - 1]] {
                self.p.circle_filled(end, w / 2.0, c);
            }
        }
        self.p.add(Shape::line(v, Stroke::new(w, c)));
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, round: f32, c: Color32) {
        if self.axes[0].y == 0.0 {
            let r = Rect::from_two_pos(self.at(x, y), self.at(x + w, y + h));
            self.p.rect_filled(r, round * self.scale, self.tint(c));
            return;
        }
        let r = round.min(w / 2.0).min(h / 2.0);
        let corners = [(x + w - r, y + h - r), (x + r, y + h - r), (x + r, y + r), (x + w - r, y + r)];
        let steps = if r > 0.0 { 4 } else { 0 };
        let mut v: Vec<(f32, f32)> = corners
            .iter()
            .enumerate()
            .flat_map(|(i, (cx, cy))| {
                (0..=steps).map(move |k| {
                    let (sin, cos) = ((i as f32 + k as f32 / steps.max(1) as f32) * PI / 2.0).sin_cos();
                    (cx + cos * r, cy + sin * r)
                })
            })
            .collect();
        // Two corners meet when a side is fully round, and equal points make spikes.
        let same = |a: &(f32, f32), b: &(f32, f32)| (a.0 - b.0).abs() + (a.1 - b.1).abs() < 0.01;
        v.dedup_by(|a, b| same(a, b));
        if v.len() > 3 && same(&v[0], &v[v.len() - 1]) {
            v.pop();
        }
        self.poly(&v, c);
    }

    fn oval(&self, x: f32, y: f32, rx: f32, ry: f32, turn: f32, c: Color32) {
        let (sin, cos) = turn.sin_cos();
        // Flat ovals bend most at their ends, so large ones need many corners.
        let n = ((rx.max(ry) * self.scale).sqrt() * 9.0).clamp(20.0, 220.0) as usize;
        let v = (0..n)
            .map(|i| {
                let (s, k) = (i as f32 / n as f32 * TAU).sin_cos();
                let (a, b) = (k * rx, s * ry);
                self.at(x + a * cos - b * sin, y + a * sin + b * cos)
            })
            .collect();
        self.p.add(Shape::convex_polygon(v, self.tint(c), Stroke::NONE));
    }

    fn ground(&self, top: Color32) {
        self.oval(130.0, 153.0, 122.0, 15.0, 0.0, mix(top, Color32::BLACK, 0.35));
        self.oval(130.0, 149.0, 122.0, 14.0, 0.0, top);
    }

    fn heart(&self, x: f32, y: f32, size: f32, turn: f32, c: Color32) {
        let (sin, cos) = turn.sin_cos();
        let to = |a: f32, b: f32| (x + (a * cos - b * sin) * size, y + (a * sin + b * cos) * size);
        // Two circles, and straight sides from the tip that touch them.
        let (mx, my, r) = (0.25f32, -0.14f32, 0.27f32);
        let (dx, dy) = (mx, my - 0.5);
        let away = dx.hypot(dy);
        let side = dy.atan2(dx) + (r / away).asin();
        let reach = (away * away - r * r).sqrt();
        let touch = (side.cos() * reach, 0.5 + side.sin() * reach);
        self.poly(&[to(0.0, 0.5), to(touch.0, touch.1), to(mx, my), to(-mx, my), to(-touch.0, touch.1)], c);
        for s in [-1.0, 1.0] {
            let m = to(s * mx, my);
            self.dot(m.0, m.1, r * size, c);
        }
    }

    fn clover(&self, x: f32, y: f32, size: f32, turn: f32, leaves: u32, c: Color32) {
        let stem = turn + PI / 2.0 + PI / leaves as f32;
        self.line(&[(x, y), (x + stem.cos() * size * 0.75, y + stem.sin() * size * 0.75)], size * 0.09, c);
        for i in 0..leaves {
            let a = turn + PI / 2.0 + i as f32 / leaves as f32 * TAU;
            self.heart(x - a.cos() * size * 0.3, y - a.sin() * size * 0.3, size * 0.56, a - PI / 2.0, c);
        }
    }

    fn egg(&self, x: f32, y: f32, size: f32, turn: f32, c: Color32, stripe: Color32) {
        let (sin, cos) = turn.sin_cos();
        let to = |a: f32, b: f32| (x + (a * cos - b * sin) * size, y + (a * sin + b * cos) * size);
        let width = |b: f32| (1.0 - (b / 0.5).powi(2)).max(0.0).sqrt() * (0.36 + 0.09 * b);
        let v: Vec<(f32, f32)> = (0..32)
            .map(|i| {
                let (s, k) = (i as f32 / 32.0 * TAU).sin_cos();
                let b = s * 0.5;
                to(k * (0.36 + 0.09 * b), b)
            })
            .collect();
        self.poly(&v, c);
        for b in [-0.14, 0.12] {
            let w = width(b) * 0.97;
            let v: Vec<(f32, f32)> = (0..=8)
                .map(|i| to(lerp(-w..=w, i as f32 / 8.0), b + if i % 2 == 0 { 0.035 } else { -0.035 }))
                .collect();
            self.line(&v, size * 0.07, stripe);
        }
    }

    fn spruce(&self, x: f32, base: f32, h: f32, c: Color32, snow: bool) {
        self.rect(x - h * 0.05, base - h * 0.16, h * 0.10, h * 0.18, 0.0, WOOD);
        for (low, tip, half) in [(0.12, 0.62, 0.34), (0.38, 0.82, 0.26), (0.62, 1.0, 0.18)] {
            let (low, tip) = (base - h * low, base - h * tip);
            self.poly(&[(x - h * half, low), (x + h * half, low), (x, tip)], c);
            if snow {
                let k = 0.34;
                self.poly(&[(x - h * half * k, lerp(tip..=low, k)), (x + h * half * k, lerp(tip..=low, k)), (x, tip)], WHITE);
            }
        }
    }

    fn gamepad(&self, x: f32, y: f32, w: f32, turn: f32, c: Color32) {
        let (sin, cos) = turn.sin_cos();
        let to = |a: f32, b: f32| (x + (a * cos - b * sin) * w, y + (a * sin + b * cos) * w);
        for s in [-1.0, 1.0] {
            let m = to(s * 0.33, 0.12);
            self.oval(m.0, m.1, w * 0.15, w * 0.26, turn - s * 0.35, c);
        }
        self.poly(&[to(-0.36, -0.13), to(0.36, -0.13), to(0.36, 0.15), to(-0.36, 0.15)], c);
        for (a, b, tint) in [(-0.22, 0.0, WHITE), (0.18, 0.02, LIGHTS[2]), (0.28, -0.04, LIGHTS[0]), (0.0, 0.08, WHITE)] {
            let m = to(a, b);
            self.dot(m.0, m.1, w * 0.05, tint);
        }
    }

    /// Norway's flag in its official proportions of 22 by 16.
    fn flag(&self, x: f32, y: f32, w: f32, wave: f32, t: f32) {
        let u = w / 22.0;
        for i in 0..22 {
            let dy = (i as f32 * 0.33 - t * 3.0).sin() * wave * i as f32 / 22.0;
            let part = |from: f32, to: f32, c| {
                // The overlap hides the seams between the strips.
                self.rect(x + i as f32 * u, y + dy + from * u, u * 1.12, (to - from) * u, 0.0, c);
            };
            part(0.0, 16.0, if (6..10).contains(&i) { WHITE } else { FLAG_RED });
            part(6.0, 10.0, WHITE);
            if (7..9).contains(&i) {
                part(0.0, 16.0, FLAG_BLUE);
            }
            part(7.0, 9.0, FLAG_BLUE);
        }
    }

    /// A round waffle made of five hearts, as from a Norwegian waffle iron.
    fn waffle(&self, x: f32, y: f32, size: f32, turn: f32) {
        let (light, dark) = (rgb(236, 184, 98), rgb(196, 138, 62));
        for i in 0..5 {
            let a = turn + i as f32 / 5.0 * TAU;
            let m = (x + a.cos() * size * 0.27, y + a.sin() * size * 0.27);
            self.heart(m.0, m.1, size * 0.54, a + PI / 2.0, dark);
            self.heart(m.0, m.1, size * 0.45, a + PI / 2.0, light);
        }
    }

    fn brunost(&self, x: f32, y: f32, w: f32) {
        let h = w * 0.5;
        let (top, side) = (mix(CHEESE, WHITE, 0.22), mix(CHEESE, Color32::BLACK, 0.22));
        self.poly(&[(x, y), (x + w * 0.22, y - w * 0.2), (x + w * 1.22, y - w * 0.2), (x + w, y)], top);
        self.poly(&[(x + w, y), (x + w * 1.22, y - w * 0.2), (x + w * 1.22, y + h - w * 0.2), (x + w, y + h)], side);
        self.rect(x, y, w, h, 0.0, CHEESE);
    }

    fn moose(&self, x: f32, base: f32, size: f32, right: bool, t: f32, walking: bool) {
        let d = if right { 1.0 } else { -1.0 };
        let s = size / 60.0;
        let to = |a: f32, b: f32| (x + a * d * s, base - b * s);
        let (fur, dark, horn) = (rgb(116, 78, 52), rgb(84, 56, 38), rgb(222, 190, 142));
        for (i, a) in [-15.0, -10.0, 11.0, 16.0].into_iter().enumerate() {
            let swing = if walking { (t * 5.0 + i as f32 * PI * 0.5).sin() * 4.0 } else { 0.0 };
            self.line(&[to(a, 24.0), to(a + swing * 0.4, 12.0), to(a + swing, 1.5)], 3.6 * s, if i % 2 == 0 { dark } else { fur });
        }
        let m = to(0.0, 30.0);
        self.oval(m.0, m.1, 22.0 * s, 12.0 * s, -0.10 * d, fur);
        let m = to(13.0, 36.0);
        self.oval(m.0, m.1, 11.0 * s, 10.0 * s, 0.0, fur);
        self.line(&[to(16.0, 38.0), to(24.0, 48.0)], 9.0 * s, fur);
        self.line(&[to(25.0, 48.0), to(37.0, 41.0)], 8.0 * s, fur);
        self.line(&[to(35.0, 41.5), to(39.0, 39.5)], 8.5 * s, dark);
        self.line(&[to(27.0, 43.0), to(25.5, 35.0)], 2.6 * s, dark);
        self.line(&[to(-21.0, 33.0), to(-24.0, 29.0)], 2.6 * s, dark);
        for (dx, lean) in [(-3.0, -0.35), (4.0, 0.15)] {
            let base_of = to(23.0 + dx * 0.5, 51.0);
            let blade = to(20.0 + dx * 2.6, 60.0);
            self.line(&[base_of, blade], 2.4 * s, horn);
            self.oval(blade.0, blade.1, 9.0 * s, 4.6 * s, (lean - 0.35) * d, horn);
            for i in 0..4 {
                let a = 13.0 + dx * 2.6 + i as f32 * 4.6;
                self.line(&[to(a, 61.0 + i as f32 * 0.6), to(a - 0.8, 68.0 + (i % 2) as f32 * 1.5)], 1.9 * s, horn);
            }
        }
        // Sunglasses, because this moose knows that it is cool.
        self.line(&[to(22.0, 51.0), to(33.0, 48.0)], 1.4 * s, BLACK);
        for a in [26.0, 32.0] {
            let m = to(a, 48.6 - (a - 26.0) * 0.2);
            self.oval(m.0, m.1, 3.0 * s, 2.3 * s, 0.2 * d, BLACK);
        }
    }

    fn burst(&self, x: f32, y: f32, r: f32, phase: f32, c: Color32) {
        let fade = (1.0 - phase).powf(0.7);
        let out = 1.0 - (1.0 - phase).powi(3);
        for i in 0..14 {
            let (s, k) = (i as f32 / 14.0 * TAU).sin_cos();
            let drop = phase * phase * r * 0.35;
            let tip = (x + k * r * out, y + s * r * out + drop);
            self.line(&[(x + k * r * out * 0.55, y + s * r * out * 0.55 + drop * 0.6), tip], 1.3, c.gamma_multiply(fade * 0.7));
            self.dot(tip.0, tip.1, 1.8, c.gamma_multiply(fade));
        }
    }

    fn bat(&self, x: f32, y: f32, w: f32, flap: f32, c: Color32) {
        for s in [-1.0, 1.0] {
            let up = flap * w * 0.22;
            self.poly(&[(x, y - w * 0.04), (x + s * w * 0.26, y - w * 0.12 - up), (x + s * w * 0.24, y + w * 0.08), (x, y + w * 0.10)], c);
            self.poly(
                &[(x + s * w * 0.24, y - w * 0.12 - up), (x + s * w * 0.52, y - up * 0.4), (x + s * w * 0.40, y + w * 0.05), (x + s * w * 0.22, y + w * 0.08)],
                c,
            );
        }
        self.oval(x, y, w * 0.08, w * 0.13, 0.0, c);
        for s in [-1.0, 1.0] {
            self.poly(&[(x + s * w * 0.07, y - w * 0.08), (x + s * w * 0.01, y - w * 0.11), (x + s * w * 0.06, y - w * 0.20)], c);
        }
    }

    fn pumpkin(&self, x: f32, base: f32, w: f32, glow: f32) {
        let (skin, dark) = (rgb(238, 124, 32), rgb(196, 88, 18));
        let h = w * 0.76;
        let y = base - h / 2.0;
        self.line(&[(x, y - h * 0.4), (x + w * 0.04, y - h * 0.66)], w * 0.09, rgb(84, 120, 52));
        for (dx, c) in [(-0.27, dark), (0.27, dark), (-0.14, skin), (0.14, skin), (0.0, mix(skin, WHITE, 0.10))] {
            self.oval(x + dx * w, y, w * 0.24, h * 0.5, 0.0, c);
        }
        let light = mix(rgb(255, 196, 64), rgb(255, 244, 168), glow);
        for s in [-1.0, 1.0] {
            self.poly(&[(x + s * w * 0.28, y - h * 0.02), (x + s * w * 0.08, y - h * 0.02), (x + s * w * 0.17, y - h * 0.24)], light);
        }
        self.poly(&[(x - w * 0.30, y + h * 0.12), (x + w * 0.30, y + h * 0.12), (x + w * 0.16, y + h * 0.32), (x - w * 0.16, y + h * 0.32)], light);
        self.rect(x - w * 0.12, y + h * 0.11, w * 0.09, h * 0.09, 0.0, skin);
        self.rect(x + w * 0.05, y + h * 0.24, w * 0.09, h * 0.09, 0.0, skin);
    }

    fn gift(&self, x: f32, base: f32, w: f32, c: Color32, ribbon: Color32) {
        let h = w * 0.8;
        self.rect(x, base - h, w, h, 1.5, c);
        self.rect(x + w * 0.42, base - h, w * 0.16, h, 0.0, ribbon);
        self.rect(x - w * 0.04, base - h - w * 0.10, w * 1.08, w * 0.22, 1.0, mix(c, WHITE, 0.15));
        self.rect(x + w * 0.42, base - h - w * 0.10, w * 0.16, w * 0.22, 0.0, ribbon);
        for s in [-1.0, 1.0] {
            self.oval(x + w * (0.5 + s * 0.15), base - h - w * 0.18, w * 0.15, w * 0.08, s * 0.5, ribbon);
        }
    }

    fn flower(&self, x: f32, base: f32, h: f32, size: f32, sway: f32, c: Color32) {
        let top = (x + sway, base - h);
        let green = rgb(96, 168, 84);
        self.line(&[(x, base), (x + sway * 0.3, base - h * 0.5), top], 2.0, green);
        self.oval(x + 4.5 + sway * 0.2, base - h * 0.36, 6.0, 2.3, -0.6, green);
        for i in 0..6 {
            let (s, k) = (i as f32 / 6.0 * TAU + 0.3).sin_cos();
            self.dot(top.0 + k * size * 0.62, top.1 + s * size * 0.62, size * 0.44, c);
        }
        self.dot(top.0, top.1, size * 0.42, GOLD);
    }
}

/// Parts of the Smash themes.
impl Art<'_> {
    fn text(&self, x: f32, y: f32, size: f32, text: &str, c: Color32) {
        self.p.text(self.at(x, y), Align2::CENTER_CENTER, text, semibold(size * self.scale), self.tint(c));
    }

    fn hexagon(&self, x: f32, y: f32, r: f32, turn: f32, width: f32, c: Color32) {
        let v = (0..6).map(|i| turn + i as f32 / 6.0 * TAU).map(|a| self.at(x + a.cos() * r, y + a.sin() * r)).collect();
        self.p.add(Shape::closed_line(v, Stroke::new(width * self.scale, self.tint(c))));
    }

    fn plus(&self, x: f32, y: f32, size: f32, turn: f32, c: Color32) {
        let (sin, cos) = turn.sin_cos();
        for (a, b) in [(0.5, 0.17), (0.17, 0.5)] {
            let v = [(-a, -b), (a, -b), (a, b), (-a, b)].map(|(u, v)| (x + (u * cos - v * sin) * size, y + (u * sin + v * cos) * size));
            self.poly(&v, c);
        }
    }

    fn mango(&self, x: f32, y: f32, size: f32, turn: f32, fade: f32) {
        let c = |c: Color32| c.gamma_multiply(fade);
        let (sin, cos) = turn.sin_cos();
        let to = |u: f32, v: f32| (x + (u * cos - v * sin) * size, y + (u * sin + v * cos) * size);
        self.oval(x, y, size * 0.52, size * 0.40, turn, c(rgb(255, 176, 48)));
        let blush = to(0.16, 0.06);
        self.oval(blush.0, blush.1, size * 0.30, size * 0.27, turn, c(rgb(244, 110, 62)));
        let (a, b) = (to(-0.46, -0.16), to(-0.62, -0.30));
        self.line(&[a, b], size * 0.07, c(WOOD));
        let leaf = to(-0.44, -0.42);
        self.oval(leaf.0, leaf.1, size * 0.20, size * 0.08, turn - 0.3, c(rgb(88, 170, 82)));
    }

    /// A banana peel, lying on the floor.
    fn peel(&self, x: f32, y: f32, size: f32, turn: f32, fade: f32) {
        let c = |c: Color32| c.gamma_multiply(fade);
        let (sin, cos) = turn.sin_cos();
        let to = |u: f32, v: f32| (x + (u * cos - v * sin) * size, y + (u * sin + v * cos) * size);
        for (u, v) in [(-0.55, 0.22), (0.55, 0.22), (0.12, 0.34)] {
            let points: Vec<(f32, f32)> = (0..=6)
                .map(|i| i as f32 / 6.0)
                .map(|k| to(u * k, -0.30 + (v + 0.30) * k * k))
                .collect();
            self.line(&points, size * 0.20, c(rgb(255, 214, 66)));
        }
        let (a, b) = (to(0.0, -0.32), to(0.02, -0.52));
        self.line(&[a, b], size * 0.13, c(rgb(150, 110, 44)));
    }

    fn memory_card(&self, x: f32, y: f32, size: f32, turn: f32, c: Color32) {
        let (sin, cos) = turn.sin_cos();
        let to = |u: f32, v: f32| (x + (u * cos - v * sin) * size, y + (u * sin + v * cos) * size);
        let body = [(-0.38, -0.50), (0.18, -0.50), (0.38, -0.30), (0.38, 0.50), (-0.38, 0.50)].map(|(u, v)| to(u, v));
        self.poly(&body, c);
        for i in 0..4 {
            let u = -0.28 + i as f32 * 0.13;
            self.line(&[to(u, -0.42), to(u, -0.28)], size * 0.07, mix(GOLD, c, 0.15));
        }
    }

    /// A small fighter with ears (or a beak), as on the TV of the Melee theme.
    fn fighter(&self, x: f32, y: f32, r: f32, right: bool, ears: bool, c: Color32) {
        let d = if right { 1.0 } else { -1.0 };
        if ears {
            for s in [-0.62, 0.30] {
                self.poly(&[(x + (s - 0.22) * r, y - 0.62 * r), (x + (s + 0.34) * r, y - 0.72 * r), (x + (s + 0.02) * r, y - 1.75 * r)], c);
            }
        } else {
            self.poly(&[(x + d * 0.7 * r, y - 0.4 * r), (x + d * 0.7 * r, y + 0.4 * r), (x + d * 1.8 * r, y + 0.1 * r)], GOLD);
        }
        self.dot(x, y, r, c);
        self.dot(x + d * 0.38 * r, y - 0.15 * r, r * 0.24, BLACK);
        self.line(&[(x - 0.4 * r, y + r), (x - 0.5 * r, y + 1.5 * r)], r * 0.4, c);
        self.line(&[(x + 0.4 * r, y + r), (x + 0.5 * r, y + 1.5 * r)], r * 0.4, c);
    }
}

/// White, then yellow, then red, as damage goes up.
fn damage_color(percent: u32) -> Color32 {
    let k = percent as f32 / KNOCKOUT as f32;
    if k < 0.5 { mix(WHITE, rgb(255, 214, 80), k * 2.0) } else { mix(rgb(255, 214, 80), rgb(236, 40, 40), (k * 2.0 - 1.0).min(1.0)) }
}

/// Draws the scene of a theme into `rect`, as large as fits, standing on its lower edge. In the
/// themes of games, `hits` counts presses on the controller and clicks on the scene.
pub fn scene(p: &Painter, rect: Rect, theme: Theme, t: f32, hits: u32) {
    let scale = (rect.width() / SCENE.x).min(rect.height() / SCENE.y);
    let size = SCENE * scale;
    let origin = pos2(rect.center().x - size.x / 2.0, rect.bottom() - size.y);
    let a = &Art::new(p, origin, scale);
    match theme {
        Theme::Winter => winter(a, t),
        Theme::Spring => spring(a, t),
        Theme::Summer => summer(a, t),
        Theme::Autumn => autumn(a, t),
        Theme::NewYear => new_year(a, t),
        Theme::Valentine => valentine(a, t),
        Theme::StPatrick => st_patrick(a),
        Theme::Easter => easter(a, t),
        Theme::Norway => norway(a, t),
        Theme::Midsummer => midsummer(a, t),
        Theme::Halloween => halloween(a, t),
        Theme::Christmas => christmas(a, t),
        Theme::Melee => melee(a, t, hits),
        Theme::ProjectPlus => project_plus(a, t, hits),
        Theme::BatmanBegins => games::batman(a, t, hits),
        Theme::PumpkinJack => games::pumpkin_jack(a, t, hits),
        Theme::LegoGame => games::bricks(a, t, hits),
        _ => {
            _ = memes::scene(a, theme, t, hits) || play::scene(a, theme, t, hits) || movies::scene(a, theme, t, hits) || countries::scene(a, theme, t, hits);
        }
    }
}

/// A CRT in a living room at 4 am.
fn melee(a: &Art, t: f32, hits: u32) {
    a.ground(rgb(62, 50, 112));
    let sign = rgb(255, 206, 72);
    a.line(&[(214.0, 88.0), (214.0, 146.0)], 3.0, WOOD);
    a.rect(184.0, 58.0, 62.0, 32.0, 4.0, mix(sign, BLACK, 0.35));
    a.rect(184.0, 56.0, 62.0, 32.0, 4.0, sign);
    a.text(215.0, 65.0, 10.0, "NO", BLACK);
    a.text(215.0, 78.0, 12.5, "JOHNS", BLACK);
    // The TV on its little cupboard.
    a.rect(36.0, 116.0, 136.0, 32.0, 3.0, rgb(84, 56, 40));
    a.rect(42.0, 121.0, 60.0, 21.0, 2.0, rgb(62, 42, 32));
    a.rect(106.0, 121.0, 60.0, 21.0, 2.0, rgb(62, 42, 32));
    a.line(&[(98.0, 22.0), (76.0, 3.0)], 1.8, rgb(150, 154, 170));
    a.line(&[(110.0, 22.0), (136.0, 1.0)], 1.8, rgb(150, 154, 170));
    a.rect(44.0, 20.0, 120.0, 98.0, 8.0, rgb(58, 58, 68));
    a.rect(50.0, 25.0, 108.0, 79.0, 7.0, rgb(26, 26, 32));
    a.rect(54.0, 29.0, 100.0, 71.0, 5.0, rgb(18, 14, 52));
    for i in 0..4 {
        a.line(&[(58.0 + i as f32 * 5.0, 108.0), (58.0 + i as f32 * 5.0, 112.0)], 1.4, rgb(30, 30, 36));
    }
    a.dot(150.0, 110.5, 2.0, rgb(255, 70, 60));
    for i in 0..14 {
        let blink = 0.35 + 0.35 * (t * 2.0 + i as f32 * 1.7).sin();
        a.dot(58.0 + noise(i, 61) * 92.0, 32.0 + noise(i, 62) * 34.0, 0.7, WHITE.gamma_multiply(blink));
    }
    // A floating stage with three platforms.
    a.poly(&[(72.0, 80.0), (136.0, 80.0), (120.0, 90.0), (88.0, 90.0)], rgb(104, 92, 190));
    a.rect(71.0, 78.0, 66.0, 3.0, 1.0, rgb(168, 158, 240));
    for (x, y) in [(76.0, 64.0), (114.0, 64.0), (95.0, 51.0)] {
        a.rect(x, y, 18.0, 2.0, 1.0, rgb(168, 158, 240));
    }
    let damage = hits % KNOCKOUT;
    let out = damage + 12 > KNOCKOUT;
    // The fast one dash dances. Of course it does.
    let k = (t * 1.7).fract();
    let (x, right) = if k < 0.5 { (92.0 + k * 40.0, true) } else { (112.0 - (k - 0.5) * 40.0, false) };
    a.fighter(x, 71.5, 4.4, right, true, rgb(255, 150, 52));
    let shine = (t * 0.55).fract();
    if shine < 0.16 {
        a.hexagon(x, 71.0, 9.0 + shine * 14.0, t * 4.0, 1.6, rgb(96, 226, 255));
    }
    if out {
        let u = (t * 0.9).fract();
        a.fighter(126.0 + u * 18.0, 60.0 - u * 22.0, 4.2, u * 6.0 % 2.0 < 1.0, false, rgb(84, 130, 236));
        a.text(104.0, 44.0, 15.0, "GAME!", rgb(255, 224, 96));
    } else {
        let shake = if hits.is_multiple_of(3) { 0.0 } else { (t * 24.0).sin() * 0.6 };
        a.fighter(127.0 + shake, 71.5, 4.4, false, false, rgb(84, 130, 236));
    }
    a.text(78.0, 95.0, 8.0, "999%", rgb(236, 40, 40));
    a.text(130.0, 95.0, 8.0, &format!("{damage}%"), damage_color(damage));
    for i in 0..14 {
        a.line(&[(55.0, 32.0 + i as f32 * 5.0), (153.0, 32.0 + i as f32 * 5.0)], 0.5, BLACK.gamma_multiply(0.35));
    }
    // A mango with sunglasses, and the controller with its long cable.
    a.mango(200.0, 141.0, 27.0, 0.12, 1.0);
    let nod = (t * 2.2).sin() * 0.6;
    a.line(&[(191.0, 137.0 + nod), (211.0, 138.0 + nod)], 1.6, BLACK);
    a.oval(196.0, 139.0 + nod, 4.0, 3.0, 0.0, BLACK);
    a.oval(206.0, 139.6 + nod, 4.0, 3.0, 0.0, BLACK);
    a.line(&[(198.0, 146.0), (203.0, 147.2), (207.0, 145.8)], 1.0, BLACK);
    let cable: Vec<(f32, f32)> = (0..=24).map(|i| i as f32 / 24.0).map(|u| (150.0 - u * 58.0, 118.0 + u * 30.0 + (u * 9.0).sin() * 4.0 * (1.0 - u))).collect();
    a.line(&cable, 1.4, rgb(24, 24, 30));
    a.gamepad(88.0, 148.0, 34.0, -0.08, rgb(106, 90, 205));
    // Something to stay awake.
    a.rect(20.0, 132.0, 10.0, 17.0, 2.0, rgb(70, 200, 120));
    a.rect(20.0, 137.0, 10.0, 6.0, 0.0, BLACK);
    a.rect(21.0, 130.6, 8.0, 2.0, 0.6, rgb(196, 202, 214));
}

/// No tripping, a memory card on the way to the console, and a box that is only a box.
fn project_plus(a: &Art, t: f32, hits: u32) {
    for (x, y, size, c) in [(70.0, 34.0, 26.0, rgb(190, 118, 255)), (176.0, 26.0, 18.0, rgb(98, 172, 255)), (226.0, 56.0, 14.0, rgb(190, 118, 255))] {
        a.plus(x, y + (t * 0.9 + x).sin() * 3.0, size, (t * 0.4 + x).sin() * 0.25, c.gamma_multiply(0.75));
    }
    a.ground(rgb(74, 62, 122));
    // A white console, standing up, with its light on.
    a.rect(26.0, 140.0, 32.0, 7.0, 1.5, rgb(120, 126, 142));
    a.rect(31.0, 70.0, 22.0, 73.0, 2.5, rgb(206, 212, 224));
    a.rect(31.0, 70.0, 19.0, 73.0, 2.5, WHITE);
    let glow = 0.55 + 0.45 * (t * 2.0).sin();
    a.rect(43.0, 82.0, 3.0, 42.0, 1.0, mix(rgb(120, 140, 170), rgb(80, 200, 255), glow));
    a.dot(37.0, 78.0, 1.6, rgb(110, 230, 130));
    a.rect(35.0, 128.0, 6.0, 9.0, 0.6, rgb(160, 168, 184));
    // The sign that everybody was waiting for.
    a.line(&[(118.0, 82.0), (118.0, 148.0)], 2.6, rgb(150, 154, 170));
    a.dot(118.0, 68.0, 20.0, rgb(224, 48, 56));
    a.dot(118.0, 68.0, 16.0, WHITE);
    a.peel(118.0, 70.0, 22.0, 0.0, 1.0);
    a.line(&[(105.5, 56.5), (130.5, 79.5)], 3.6, rgb(224, 48, 56));
    // The card walks to the console and back.
    let k = (t * 0.09).fract();
    let (u, right) = if k < 0.5 { (k * 2.0, true) } else { (2.0 - k * 2.0, false) };
    let x = lerp(80.0..=152.0, u);
    let step = (t * 7.0).sin();
    let blue = rgb(64, 118, 232);
    for (s, d) in [(-1.0, step), (1.0, -step)] {
        a.line(&[(x + s * 5.0, 140.0), (x + s * 5.0 + d * 4.0, 149.0)], 2.6, BLACK);
    }
    let y = 126.0 - step.abs() * 1.6;
    a.memory_card(x, y, 34.0, step * 0.05, blue);
    let look = if right { 1.6 } else { -1.6 };
    for s in [-1.0, 1.0] {
        a.dot(x + s * 5.0 + look, y - 1.0, 3.0, WHITE);
        a.dot(x + s * 5.0 + look * 1.6, y - 1.0, 1.5, BLACK);
    }
    a.line(&[(x + look - 4.0, y + 6.0), (x + look, y + 8.0), (x + look + 4.0, y + 6.0)], 1.3, WHITE);
    a.text(x, y + 13.0, 5.0, "2 GB", WHITE);
    // Just a box.
    let alert = hits % 2 == 1 || (t * 0.13).fract() < 0.10;
    let lift = if alert { 9.0 } else { 0.0 };
    let (bx, by) = (182.0, 114.0 - lift);
    let card = rgb(190, 142, 90);
    if alert {
        a.rect(bx + 3.0, 128.0, 46.0, 20.0, 1.0, rgb(24, 20, 30));
        for s in [-1.0, 1.0] {
            a.dot(bx + 26.0 + s * 7.0, 144.0, 3.0, WHITE);
            a.dot(bx + 26.0 + s * 7.0 - 1.0, 144.0, 1.5, BLACK);
        }
        a.rect(bx + 23.5, by - 27.0, 5.0, 15.0, 2.0, rgb(255, 66, 58));
        a.dot(bx + 26.0, by - 7.0, 2.8, rgb(255, 66, 58));
    }
    a.rect(bx, by, 52.0, 34.0, 1.5, card);
    a.rect(bx, by, 52.0, 5.0, 1.0, mix(card, WHITE, 0.18));
    a.rect(bx + 22.0, by, 8.0, 34.0, 0.0, mix(card, WHITE, 0.32));
    a.rect(bx + 8.0, by + 16.0, 10.0, 3.0, 1.0, mix(card, BLACK, 0.55));
    a.text(bx + 42.0, by + 24.0, 5.5, "NOT", mix(card, BLACK, 0.6));
    a.text(bx + 42.0, by + 29.5, 5.5, "SUS", mix(card, BLACK, 0.6));
}

fn winter(a: &Art, t: f32) {
    a.ground(rgb(228, 239, 248));
    a.spruce(42.0, 146.0, 88.0, SPRUCE, true);
    a.spruce(78.0, 150.0, 62.0, rgb(44, 116, 80), true);
    a.spruce(222.0, 146.0, 74.0, SPRUCE, true);
    let (snow, shade) = (WHITE, rgb(206, 221, 236));
    let arm = (t * 1.6).sin() * 4.0;
    a.line(&[(136.0, 106.0), (118.0, 98.0 + arm * 0.4), (110.0, 88.0 + arm)], 2.6, WOOD);
    a.line(&[(168.0, 106.0), (184.0, 112.0)], 2.6, WOOD);
    for (y, r) in [(128.0, 22.0), (100.0, 16.0), (77.0, 12.0)] {
        a.dot(153.0, y + 1.0, r + 0.8, shade);
        a.dot(152.0, y, r, snow);
    }
    a.line(&[(141.0, 87.0), (152.0, 90.0), (163.0, 87.0)], 5.0, rgb(214, 60, 66));
    a.line(&[(160.0, 88.0), (165.0, 104.0)], 5.0, rgb(214, 60, 66));
    for (x, y) in [(147.5, 74.0), (156.0, 74.0), (152.0, 99.0), (152.0, 107.0)] {
        a.dot(x, y, 1.7, BLACK);
    }
    a.poly(&[(152.0, 76.5), (152.0, 81.0), (138.0, 80.0)], rgb(255, 140, 50));
    a.rect(140.0, 64.0, 24.0, 3.6, 1.5, rgb(62, 66, 84));
    a.rect(144.0, 49.0, 16.0, 16.0, 1.5, rgb(62, 66, 84));
    a.rect(144.0, 60.0, 16.0, 3.0, 0.0, rgb(214, 60, 66));
    a.gamepad(194.0, 112.0, 24.0, 0.15, rgb(58, 110, 190));
}

fn spring(a: &Art, t: f32) {
    a.ground(rgb(92, 158, 82));
    for i in 0..26 {
        let x = 22.0 + noise(i, 1) * 216.0;
        let y = 142.0 + noise(i, 2) * 12.0;
        a.line(&[(x, y), (x + (noise(i, 3) - 0.5) * 5.0, y - 7.0)], 1.4, rgb(120, 186, 98));
    }
    let sway = |i: f32| (t * 1.1 + i).sin() * 3.5;
    let list = [
        (40.0, 62.0, 12.0, rgb(255, 142, 188)),
        (72.0, 84.0, 14.0, rgb(255, 236, 150)),
        (104.0, 54.0, 11.0, rgb(196, 150, 255)),
        (138.0, 92.0, 15.0, rgb(255, 158, 200)),
        (172.0, 60.0, 12.0, WHITE),
        (206.0, 78.0, 13.0, rgb(255, 128, 120)),
        (228.0, 44.0, 10.0, rgb(158, 190, 255)),
    ];
    for (i, (x, h, size, c)) in list.into_iter().enumerate() {
        a.flower(x, 148.0 + (i % 2) as f32 * 4.0, h, size, sway(i as f32 * 0.8), c);
    }
    for (i, c) in [rgb(255, 196, 90), rgb(130, 196, 255)].into_iter().enumerate() {
        let k = t * 0.45 + i as f32 * 2.6;
        let (x, y) = (128.0 + k.cos() * 76.0, 38.0 + (k * 2.0).sin() * 16.0 + i as f32 * 12.0);
        let open = 0.35 + 0.65 * (t * 11.0 + i as f32).sin().abs();
        for s in [-1.0, 1.0] {
            a.oval(x + s * 4.6 * open, y - 3.0, 5.2 * open, 4.8, s * 0.5, c);
            a.oval(x + s * 3.6 * open, y + 3.4, 3.8 * open, 3.6, -s * 0.4, mix(c, WHITE, 0.25));
        }
        a.line(&[(x, y - 5.0), (x, y + 5.0)], 1.6, BLACK);
    }
}

fn summer(a: &Art, t: f32) {
    let sun = (196.0, 46.0);
    for i in 0..12 {
        let (s, k) = (i as f32 / 12.0 * TAU + t * 0.15).sin_cos();
        a.line(&[(sun.0 + k * 27.0, sun.1 + s * 27.0), (sun.0 + k * 35.0, sun.1 + s * 35.0)], 3.0, rgb(255, 210, 92));
    }
    a.dot(sun.0, sun.1, 22.0, rgb(255, 196, 62));
    a.oval(130.0, 138.0, 124.0, 14.0, 0.0, rgb(38, 150, 190));
    for i in 0..3 {
        let x = 160.0 + i as f32 * 24.0 + (t * 0.9 + i as f32).sin() * 4.0;
        a.line(&[(x, 134.0 + i as f32 * 2.0), (x + 12.0, 134.0 + i as f32 * 2.0)], 1.6, rgb(178, 230, 240));
    }
    a.oval(112.0, 152.0, 104.0, 14.0, 0.0, mix(rgb(240, 212, 150), Color32::BLACK, 0.3));
    a.oval(112.0, 149.0, 104.0, 13.0, 0.0, rgb(240, 212, 150));
    let trunk: Vec<(f32, f32)> = (0..=8)
        .map(|i| {
            let u = i as f32 / 8.0;
            (58.0 + 26.0 * u * u, 146.0 - 92.0 * u)
        })
        .collect();
    a.line(&trunk, 7.0, rgb(150, 104, 62));
    let top = (84.0, 54.0);
    let sway = (t * 0.9).sin() * 0.06;
    for (i, angle) in [-2.9, -2.35, -1.7, -1.0, -0.35, 0.3, 3.5].into_iter().enumerate() {
        let g = angle + sway;
        let green = if i % 2 == 0 { rgb(52, 158, 92) } else { rgb(70, 184, 108) };
        a.oval(top.0 + g.cos() * 21.0, top.1 + g.sin() * 14.0 + 3.0, 23.0, 5.5, g.sin().atan2(g.cos() * 1.4), green);
    }
    a.dot(80.0, 60.0, 4.0, WOOD);
    a.dot(88.0, 61.0, 4.0, WOOD);
    let (bx, by) = (168.0, 134.0 - (t * 2.4).sin().abs() * 14.0);
    a.dot(bx, by, 13.0, WHITE);
    for i in 0..3 {
        let from = t * 1.2 + i as f32 * TAU / 3.0;
        let mut v = vec![(bx, by)];
        v.extend((0..=6).map(|j| {
            let g = from + j as f32 / 6.0 * PI / 3.0;
            (bx + g.cos() * 13.0, by + g.sin() * 13.0)
        }));
        a.poly(&v, [rgb(255, 92, 84), rgb(255, 208, 72), rgb(64, 156, 240)][i]);
    }
    a.gamepad(118.0, 146.0, 26.0, -0.1, rgb(38, 52, 92));
}

fn leaf(a: &Art, x: f32, y: f32, size: f32, turn: f32, c: Color32) {
    let (sin, cos) = turn.sin_cos();
    let to = |u: f32, v: f32| (x + (u * cos - v * sin) * size, y + (u * sin + v * cos) * size);
    let shape: Vec<(f32, f32)> = (0..=8)
        .map(|i| (i as f32 / 8.0, 1.0))
        .chain((1..8).rev().map(|i| (i as f32 / 8.0, -1.0)))
        .map(|(u, side)| to(u - 0.5, side * 0.28 * (u * PI).sin()))
        .collect();
    a.poly(&shape, c);
    a.line(&[to(-0.66, 0.0), to(0.36, 0.0)], size * 0.06, mix(c, Color32::BLACK, 0.35));
}

const LEAVES: [Color32; 4] = [rgb(240, 128, 44), rgb(214, 72, 40), rgb(248, 186, 64), rgb(168, 84, 40)];

fn autumn(a: &Art, t: f32) {
    a.ground(rgb(126, 92, 50));
    a.line(&[(86.0, 148.0), (88.0, 112.0), (84.0, 78.0)], 12.0, WOOD);
    a.line(&[(88.0, 108.0), (112.0, 84.0)], 6.0, WOOD);
    a.line(&[(86.0, 100.0), (62.0, 80.0)], 6.0, WOOD);
    for i in 0..34 {
        let (r, g) = (noise(i, 5).sqrt() * 44.0, noise(i, 6) * TAU);
        let c = LEAVES[i as usize % 4];
        a.dot(86.0 + g.cos() * r * 1.15, 56.0 + g.sin() * r * 0.8 + (t * 0.8 + i as f32).sin() * 0.8, 9.0 + noise(i, 7) * 6.0, c);
    }
    for i in 0..22 {
        let x = 34.0 + noise(i, 8) * 92.0;
        leaf(a, x, 145.0 + noise(i, 9) * 9.0, 11.0, noise(i, 10) * TAU, LEAVES[(i as usize + 1) % 4]);
    }
    for (x, s) in [(152.0, 1.0f32), (168.0, 0.66)] {
        a.rect(x - 5.0 * s, 148.0 - 20.0 * s, 10.0 * s, 20.0 * s, 4.0 * s, rgb(244, 232, 212));
        a.oval(x, 148.0 - 22.0 * s, 16.0 * s, 10.0 * s, 0.0, rgb(206, 48, 44));
        for (dx, dy) in [(-8.0, -21.0), (0.0, -27.0), (7.0, -20.0)] {
            a.dot(x + dx * s, 148.0 + dy * s, 2.1 * s, WHITE);
        }
    }
    // A hedgehog under its spikes.
    let (x, y) = (206.0 + (t * 0.5).sin() * 5.0, 138.0);
    for i in 0..15 {
        let g = PI + i as f32 / 14.0 * PI * 0.92;
        a.line(&[(x + g.cos() * 14.0, y + 5.0 + g.sin() * 14.0), (x + g.cos() * 23.0, y + 5.0 + g.sin() * 21.0)], 2.2, rgb(94, 66, 46));
    }
    a.oval(x, y + 2.0, 18.0, 13.0, 0.0, rgb(120, 86, 58));
    a.oval(x + 15.0, y + 7.0, 10.0, 6.5, 0.25, rgb(214, 178, 134));
    a.dot(x + 25.0, y + 9.0, 2.2, BLACK);
    a.dot(x + 15.0, y + 4.0, 1.7, BLACK);
    a.gamepad(236.0, 145.0, 18.0, 0.2, rgb(52, 60, 84));
}

fn new_year(a: &Art, t: f32) {
    for (i, (x, y, r)) in [(66.0, 44.0, 34.0), (186.0, 38.0, 38.0), (126.0, 62.0, 28.0), (222.0, 74.0, 22.0)].into_iter().enumerate() {
        let phase = (t * 0.42 + i as f32 * 0.29).fract();
        a.burst(x, y, r, phase.max(0.12), [GOLD, LIGHTS[3], LIGHTS[0], LIGHTS[4]][i]);
    }
    a.ground(rgb(48, 52, 82));
    let mut x = 16.0;
    for i in 0..13u32 {
        let (w, h) = (14.0 + noise(i, 1) * 10.0, 26.0 + noise(i, 2) * 44.0);
        a.rect(x, 150.0 - h, w, h, 1.0, mix(rgb(30, 33, 58), rgb(62, 68, 108), noise(i, 3)));
        let rows = ((h - 6.0) / 8.0) as u32;
        for row in 0..rows {
            for column in 0..((w - 3.0) / 6.0) as u32 {
                if noise(i * 97 + row * 13 + column, 4) > 0.42 {
                    a.rect(x + 3.0 + column as f32 * 6.0, 150.0 - h + 5.0 + row as f32 * 8.0, 3.0, 4.0, 0.5, rgb(255, 222, 140));
                }
            }
        }
        x += w + 1.5;
        if x > 232.0 {
            break;
        }
    }
    let tilt = (t * 1.2).sin() * 0.05;
    for (gx, side) in [(118.0, 1.0f32), (146.0, -1.0)] {
        let g = side * (0.16 + tilt);
        let to = |u: f32, v: f32| (gx + u * g.cos() - v * g.sin(), 150.0 + u * g.sin() + v * g.cos());
        a.line(&[to(-7.0, 0.0), to(7.0, 0.0)], 2.2, WHITE);
        a.line(&[to(0.0, 0.0), to(0.0, -20.0)], 1.8, WHITE);
        a.poly(&[to(-6.0, -52.0), to(6.0, -52.0), to(3.0, -20.0), to(-3.0, -20.0)], rgb(214, 224, 240));
        a.poly(&[to(-5.0, -44.0), to(5.0, -44.0), to(2.6, -21.0), to(-2.6, -21.0)], GOLD);
        for i in 0..3 {
            let up = (t * 0.7 + i as f32 * 0.33).fract();
            let m = to((i as f32 - 1.0) * 1.8, -24.0 - up * 18.0);
            a.dot(m.0, m.1, 0.9, WHITE);
        }
    }
}

fn valentine(a: &Art, t: f32) {
    a.ground(rgb(150, 44, 82));
    let beat = 1.0 + 0.05 * (t * 4.2).sin().max(0.0);
    a.line(&[(60.0, 112.0), (92.0, 98.0)], 3.0, GOLD);
    a.heart(130.0, 82.0, 96.0 * beat, 0.0, rgb(226, 44, 92));
    a.heart(114.0, 64.0, 20.0 * beat, -0.5, rgb(255, 150, 178));
    a.line(&[(166.0, 66.0), (200.0, 51.0)], 3.0, GOLD);
    a.poly(&[(212.0, 46.0), (196.0, 45.0), (201.0, 58.0)], GOLD);
    for i in 0..3 {
        let (x, y) = (58.0 + i as f32 * 5.0, 113.0 - i as f32 * 2.2);
        a.line(&[(x, y), (x - 7.0, y - 4.0)], 2.2, GOLD);
        a.line(&[(x, y), (x - 4.0, y + 7.0)], 2.2, GOLD);
    }
    for (i, (x, y, s)) in [(44.0, 58.0, 18.0), (206.0, 96.0, 22.0), (222.0, 30.0, 14.0), (72.0, 26.0, 12.0)].into_iter().enumerate() {
        a.heart(x, y + (t * 1.3 + i as f32 * 1.7).sin() * 4.0, s, (t + i as f32).sin() * 0.2, rgb(255, 122, 160));
    }
    a.gift(28.0, 150.0, 30.0, rgb(250, 214, 226), rgb(226, 44, 92));
    a.gamepad(204.0, 142.0, 34.0, -0.08, rgb(250, 214, 226));
}

fn st_patrick(a: &Art) {
    for (i, c) in [rgb(232, 72, 72), rgb(244, 150, 58), rgb(250, 218, 84), rgb(92, 194, 102), rgb(76, 146, 232), rgb(150, 100, 214)]
        .into_iter()
        .enumerate()
    {
        let r = 96.0 - i as f32 * 6.0;
        let v: Vec<(f32, f32)> = (0..=36)
            .map(|j| {
                let g = PI + j as f32 / 36.0 * PI;
                (104.0 + g.cos() * r, 134.0 + g.sin() * r * 1.16)
            })
            .collect();
        a.line(&v, 6.4, c);
    }
    a.ground(rgb(46, 132, 70));
    for i in 0..16 {
        let (x, y) = (184.0 + (noise(i, 1) - 0.5) * 40.0, 110.0 - noise(i, 2) * 9.0);
        a.dot(x, y, 5.4, rgb(196, 144, 32));
        a.dot(x, y, 4.4, GOLD);
    }
    a.oval(184.0, 130.0, 29.0, 23.0, 0.0, rgb(34, 36, 44));
    a.rect(153.0, 109.0, 62.0, 8.0, 4.0, rgb(58, 62, 74));
    a.oval(172.0, 126.0, 4.0, 9.0, 0.3, rgb(80, 86, 100));
    a.clover(36.0, 136.0, 34.0, -0.1, 3, rgb(66, 206, 104));
    a.clover(74.0, 144.0, 24.0, 0.2, 3, rgb(48, 174, 84));
    a.clover(232.0, 140.0, 28.0, 0.1, 4, rgb(88, 224, 124));
    a.rect(92.0, 140.0, 48.0, 5.0, 2.5, rgb(24, 98, 50));
    a.rect(100.0, 114.0, 32.0, 28.0, 2.0, rgb(32, 124, 64));
    a.rect(100.0, 131.0, 32.0, 7.0, 0.0, BLACK);
    a.rect(111.0, 130.0, 10.0, 9.0, 1.0, GOLD);
    a.rect(113.5, 132.5, 5.0, 4.0, 0.0, BLACK);
}

fn easter(a: &Art, t: f32) {
    a.ground(rgb(116, 184, 104));
    let fur = rgb(244, 238, 232);
    for s in [-1.0, 1.0] {
        let g = s * (0.14 + 0.05 * (t * 1.4 + s).sin());
        a.oval(66.0 + s * 9.0, 66.0, 7.0, 25.0, g, fur);
        a.oval(66.0 + s * 9.0, 68.0, 3.4, 18.0, g, rgb(250, 182, 200));
    }
    a.oval(66.0, 132.0, 25.0, 20.0, 0.0, fur);
    a.dot(66.0, 102.0, 21.0, fur);
    for s in [-1.0, 1.0] {
        a.dot(66.0 + s * 7.5, 99.0, 2.4, BLACK);
        a.oval(66.0 + s * 12.0, 148.0, 9.0, 5.0, 0.0, WHITE);
        a.line(&[(66.0 + s * 6.0, 108.0), (66.0 + s * 19.0, 106.0)], 0.9, rgb(170, 160, 160));
    }
    a.heart(66.0, 107.0, 7.0, 0.0, rgb(250, 140, 166));
    a.egg(112.0, 132.0, 38.0, -0.16, rgb(255, 216, 82), rgb(240, 120, 150));
    a.egg(142.0, 136.0, 32.0, 0.12, rgb(150, 198, 255), WHITE);
    a.egg(240.0, 140.0, 24.0, 0.2, rgb(206, 170, 250), GOLD);
    // The chick hops now and then.
    let hop = ((t * 0.9).fract() * PI * 3.0).sin().max(0.0) * if (t * 0.9).fract() < 0.67 { 9.0 } else { 0.0 };
    let (x, y) = (194.0, 128.0 - hop);
    for s in [-1.0, 1.0] {
        a.line(&[(x + s * 6.0, y + 16.0), (x + s * 6.0, y + 24.0)], 2.0, rgb(244, 150, 40));
    }
    a.dot(x, y, 19.0, rgb(255, 222, 92));
    a.dot(x + 8.0, y - 20.0, 13.0, rgb(255, 228, 112));
    a.poly(&[(x + 20.0, y - 23.0), (x + 20.0, y - 16.0), (x + 28.0, y - 19.0)], rgb(244, 150, 40));
    a.dot(x + 12.0, y - 23.0, 2.0, BLACK);
    a.oval(x - 5.0, y + 1.0, 10.0, 6.5, 0.3 + hop * 0.04, rgb(240, 196, 60));
    for i in 0..22 {
        let x = 20.0 + noise(i, 1) * 220.0;
        a.line(&[(x, 156.0), (x + (noise(i, 2) - 0.5) * 6.0, 147.0)], 1.5, rgb(88, 156, 78));
    }
}

fn norway(a: &Art, t: f32) {
    // Mountains with snow, and a troll that thinks nobody sees it.
    let peek = ((t * 0.35).sin() * 0.5 + 0.5) * 13.0;
    let (tx, ty) = (150.0, 68.0 - peek);
    let skin = rgb(126, 146, 98);
    for i in 0..9 {
        let g = PI + i as f32 / 8.0 * PI;
        a.line(&[(tx, ty), (tx + g.cos() * 20.0, ty + g.sin() * 19.0)], 3.4, rgb(66, 52, 40));
    }
    a.dot(tx, ty, 13.0, skin);
    for s in [-1.0, 1.0] {
        a.oval(tx + s * 14.0, ty - 1.0, 6.0, 3.4, s * -0.4, skin);
        a.dot(tx + s * 5.0, ty - 4.0, 2.7, WHITE);
        a.dot(tx + s * 5.0 + (t * 0.8).sin() * 1.1, ty - 4.0, 1.4, BLACK);
    }
    a.oval(tx + 2.0, ty + 4.0, 4.6, 7.4, -0.25, mix(skin, rgb(220, 130, 110), 0.35));
    for (x, top, half, tone) in [(190.0, 40.0, 62.0, 0.0), (52.0, 48.0, 58.0, 0.08), (122.0, 70.0, 56.0, 0.18)] {
        let rock = mix(rgb(74, 88, 122), rgb(112, 130, 168), tone * 3.0);
        a.poly(&[(x - half, 146.0), (x + half, 146.0), (x, top)], rock);
        let k = 0.30;
        let (w, y) = (half * k, lerp(top..=146.0, k));
        a.poly(&[(x - w, y), (x - w * 0.3, y - 5.0), (x, top)], WHITE);
        a.poly(&[(x - w * 0.45, y - 6.0), (x, y + 3.0), (x + w * 0.4, y - 5.0), (x, top)], WHITE);
        a.poly(&[(x + w * 0.2, y - 6.0), (x + w, y), (x, top)], WHITE);
    }
    a.ground(rgb(74, 134, 78));
    // A cabin with a grass roof.
    a.rect(28.0, 114.0, 48.0, 32.0, 0.0, rgb(168, 38, 40));
    for i in 0..5 {
        a.line(&[(28.0, 120.0 + i as f32 * 6.0), (76.0, 120.0 + i as f32 * 6.0)], 0.8, rgb(134, 26, 30));
    }
    a.rect(34.0, 121.0, 14.0, 12.0, 0.0, WHITE);
    a.rect(35.5, 122.5, 11.0, 9.0, 0.0, rgb(255, 218, 128));
    a.line(&[(41.0, 122.0), (41.0, 132.0)], 1.0, WHITE);
    a.rect(56.0, 122.0, 12.0, 24.0, 0.0, WHITE);
    a.rect(57.5, 123.5, 9.0, 22.5, 0.0, rgb(40, 62, 96));
    a.rect(62.0, 88.0, 7.0, 16.0, 0.0, rgb(110, 110, 118));
    for i in 0..3 {
        let up = (t * 0.25 + i as f32 / 3.0).fract();
        a.dot(66.0 + up * 12.0 + (t + i as f32).sin() * 2.0, 86.0 - up * 26.0, 2.5 + up * 4.5, WHITE.gamma_multiply(0.4 * (1.0 - up)));
    }
    a.poly(&[(22.0, 116.0), (82.0, 116.0), (52.0, 93.0)], rgb(98, 160, 78));
    for i in 0..9 {
        let u = i as f32 / 8.0;
        let (x, y) = (lerp(25.0..=79.0, u), 114.0 - (1.0 - (u * 2.0 - 1.0).abs()) * 20.0);
        a.line(&[(x, y), (x + (t * 1.3 + i as f32).sin(), y - 5.0)], 1.5, rgb(134, 196, 100));
    }
    a.line(&[(98.0, 150.0), (98.0, 84.0)], 2.2, WHITE);
    a.dot(98.0, 82.0, 2.4, GOLD);
    a.flag(99.0, 86.0, 36.0, 3.0, t);
    // The moose goes for a walk. Out on a trip, never grumpy.
    let k = (t * 0.045).fract();
    let (u, right) = if k < 0.5 { (k * 2.0, true) } else { (2.0 - k * 2.0, false) };
    a.moose(lerp(122.0..=196.0, u), 153.0, 54.0, right, t, true);
    a.brunost(212.0, 140.0, 24.0);
    a.waffle(16.0, 150.0, 26.0, 0.3);
}

fn midsummer(a: &Art, t: f32) {
    let glow = rgb(255, 156, 60);
    a.dot(196.0, 110.0, 34.0, glow.gamma_multiply(0.18));
    a.dot(196.0, 110.0, 25.0, rgb(255, 178, 84));
    a.oval(130.0, 134.0, 124.0, 17.0, 0.0, rgb(44, 72, 116));
    for i in 0..4 {
        let y = 123.0 + i as f32 * 4.5;
        let w = 21.0 - i as f32 * 3.0;
        let x = 196.0 + (t * 1.2 + i as f32 * 1.3).sin() * 2.5;
        a.line(&[(x - w, y), (x + w, y)], 1.8, glow.gamma_multiply(0.75));
    }
    a.oval(104.0, 153.0, 96.0, 13.0, 0.0, rgb(52, 68, 46));
    a.oval(104.0, 150.0, 96.0, 12.0, 0.0, rgb(86, 112, 72));
    for i in 0..9u32 {
        let k = i as f32;
        let flicker = (t * (5.0 + noise(i, 1) * 3.0) + k * 1.7).sin();
        let h = 34.0 + noise(i, 2) * 30.0 - (k - 4.0).abs() * 6.0 + flicker * 5.0;
        let (x, w) = (66.0 + (k - 4.0) * 7.0, 11.0);
        let c = [rgb(232, 84, 32), rgb(250, 138, 40), rgb(255, 204, 86)][i as usize % 3];
        a.poly(&[(x - w * 0.7, 140.0), (x - w * 0.55, 140.0 - h * 0.42), (x + flicker * 2.5, 140.0 - h), (x + w * 0.55, 140.0 - h * 0.42), (x + w * 0.7, 140.0)], c);
    }
    a.oval(66.0, 130.0, 12.0, 13.0, 0.0, rgb(255, 238, 168));
    for (x0, x1) in [(38.0, 92.0), (94.0, 40.0), (50.0, 82.0)] {
        a.line(&[(x0, 149.0), (x1, 137.0)], 6.0, WOOD);
    }
    for i in 0..10 {
        let up = (t * (0.25 + noise(i, 4) * 0.2) + noise(i, 5)).fract();
        let x = 66.0 + (noise(i, 6) - 0.5) * 40.0 + (t * 2.0 + i as f32).sin() * 5.0;
        a.dot(x, 100.0 - up * 88.0, 1.5, rgb(255, 196, 96).gamma_multiply(1.0 - up));
    }
    a.line(&[(150.0, 148.0), (112.0, 124.0)], 1.8, WOOD);
    a.rect(105.0, 118.0, 10.0, 8.0, 3.0, WHITE);
    a.gamepad(158.0, 146.0, 26.0, 0.1, rgb(54, 70, 110));
}

fn halloween(a: &Art, t: f32) {
    a.dot(190.0, 46.0, 36.0, rgb(250, 232, 180).gamma_multiply(0.10));
    a.dot(190.0, 46.0, 28.0, rgb(250, 232, 180));
    for (x, y, r) in [(180.0, 38.0, 5.0), (198.0, 54.0, 6.5), (200.0, 34.0, 3.4)] {
        a.dot(x, y, r, rgb(226, 204, 148));
    }
    for i in 0..3 {
        let k = t * (0.30 + i as f32 * 0.07) + i as f32 * 2.1;
        let x = 130.0 + k.cos() * 112.0;
        let y = 26.0 + i as f32 * 20.0 + (t * 1.4 + i as f32 * 2.0).sin() * 7.0;
        a.bat(x, y, 26.0 - i as f32 * 4.0, (t * 9.0 + i as f32).sin(), rgb(42, 24, 56));
    }
    a.ground(rgb(62, 48, 74));
    for (x, h) in [(150.0, 34.0), (236.0, 28.0)] {
        a.rect(x - 11.0, 148.0 - h, 22.0, h, 0.0, rgb(116, 116, 128));
        a.dot(x, 148.0 - h, 11.0, rgb(116, 116, 128));
        a.line(&[(x, 146.0 - h), (x, 158.0 - h)], 2.0, rgb(80, 80, 92));
        a.line(&[(x - 4.0, 150.0 - h), (x + 4.0, 150.0 - h)], 2.0, rgb(80, 80, 92));
    }
    let (x, y) = (112.0, 84.0 + (t * 1.1).sin() * 7.0);
    let ghost = rgb(236, 238, 250);
    a.rect(x - 18.0, y, 36.0, 32.0, 0.0, ghost);
    a.dot(x, y, 18.0, ghost);
    for i in 0..4 {
        a.dot(x - 13.5 + i as f32 * 9.0, y + 32.0 + (t * 3.0 + i as f32 * 1.6).sin() * 2.0, 4.6, ghost);
    }
    for s in [-1.0, 1.0] {
        a.oval(x + s * 6.0, y - 1.0, 2.8, 4.4, 0.0, BLACK);
        a.oval(x + s * 15.0, y + 18.0, 6.0, 4.4, s * 0.5, WHITE);
    }
    a.oval(x, y + 9.0, 3.4, 4.6, 0.0, BLACK);
    a.gamepad(x, y + 21.0, 28.0, 0.0, rgb(84, 52, 116));
    let flicker = 0.5 + 0.5 * (t * 7.0).sin() * (t * 3.1).cos();
    a.pumpkin(52.0, 152.0, 58.0, flicker);
    a.pumpkin(198.0, 153.0, 40.0, 1.0 - flicker);
}

fn christmas(a: &Art, t: f32) {
    a.ground(rgb(230, 239, 246));
    a.spruce(126.0, 148.0, 128.0, SPRUCE, false);
    for i in 0..15u32 {
        // Lights lie on three slack strings.
        let (row, u) = (i / 5, (i % 5) as f32 / 4.0);
        let (y, half) = [(122.0, 34.0), (88.0, 25.0), (57.0, 16.0)][row as usize];
        let x = 126.0 + (u - 0.5) * 2.0 * half * 0.86;
        let on = 0.5 + 0.5 * (t * 2.6 + i as f32 * 1.9).sin();
        let c = LIGHTS[i as usize % 5];
        let y = y + (u * PI).sin() * 7.0;
        a.dot(x, y, 5.6, c.gamma_multiply(0.30 * on));
        a.dot(x, y, 2.8, mix(mix(c, Color32::BLACK, 0.35), c, on));
    }
    let star: Vec<(f32, f32)> = (0..5)
        .map(|i| {
            let g = -PI / 2.0 + i as f32 * TAU / 5.0;
            (g.cos(), g.sin())
        })
        .collect();
    a.dot(126.0, 20.0, 15.0, GOLD.gamma_multiply(0.12 + 0.08 * (t * 2.0).sin()));
    for (c, s) in star {
        // Each ray of the star is one narrow triangle.
        a.poly(&[(126.0 + c * 11.0, 20.0 + s * 11.0), (126.0 - s * 4.4, 20.0 + c * 4.4), (126.0 + s * 4.4, 20.0 - c * 4.4)], GOLD);
    }
    a.gift(56.0, 152.0, 32.0, rgb(204, 48, 52), GOLD);
    a.gift(158.0, 153.0, 26.0, rgb(58, 128, 206), WHITE);
    a.gift(82.0, 155.0, 20.0, rgb(82, 164, 92), WHITE);
    // A nisse with a controller of its own.
    let x = 214.0;
    a.oval(x, 138.0, 16.0, 16.0, 0.0, rgb(96, 104, 122));
    a.dot(x, 116.0, 11.0, rgb(244, 206, 180));
    a.oval(x, 130.0, 11.0, 17.0, 0.0, WHITE);
    let tip = (t * 1.2).sin() * 4.0;
    a.poly(&[(x - 14.0, 112.0), (x + 14.0, 112.0), (x + 9.0 + tip * 0.3, 92.0), (x + 10.0 + tip, 72.0)], rgb(204, 34, 40));
    a.rect(x - 15.0, 109.0, 30.0, 6.0, 3.0, WHITE);
    a.dot(x + 10.0 + tip, 72.0, 4.6, WHITE);
    a.dot(x, 120.0, 3.6, rgb(236, 150, 130));
    a.gamepad(x, 141.0, 26.0, 0.0, rgb(40, 50, 80));
}

/// Things that fall, rise or fly behind the cards.
pub fn particles(p: &Painter, area: Rect, theme: Theme, s: &Special, t: f32) {
    let p = &p.with_clip_rect(area.intersect(p.clip_rect()));
    let count = (area.area() / 11_000.0 * s.amount) as u32;
    for i in 0..count {
        let (n1, n2, n3, n4) = (noise(i, 11), noise(i, 12), noise(i, 13), noise(i, 14));
        let height = area.height() + 60.0;
        let speed = 18.0 + n3 * 30.0;
        let down = ((n2 * height + t * speed) % height) - 30.0;
        let sway = (t * (0.5 + n4) + n1 * 20.0).sin() * (8.0 + 16.0 * n3);
        let x = area.left() + n1 * area.width() + sway;
        let (falling, rising) = (area.top() + down, area.bottom() - down);
        let turn = n4 * TAU + t * (n3 - 0.5) * 2.2;
        let a = Art::new(p, Pos2::ZERO, 1.0);
        let faint = 0.30 + 0.30 * n4;
        if games::particle(&a, theme, i, x, falling, rising, turn, n3, faint, t) {
            continue;
        }
        match theme {
            Theme::Winter | Theme::Christmas => a.dot(x, falling, 1.0 + n3 * 2.3, WHITE.gamma_multiply(faint)),
            Theme::Spring => {
                let c = [rgb(255, 170, 205), rgb(255, 214, 230), rgb(255, 142, 188)][i as usize % 3];
                a.oval(x, falling, 5.0, 2.8, turn, c.gamma_multiply(faint));
            }
            Theme::Summer => {
                let r = 2.0 + n3 * 6.0;
                p.circle_stroke(pos2(x, rising), r, Stroke::new(1.2, rgb(150, 224, 240).gamma_multiply(faint)));
                a.dot(x - r * 0.35, rising - r * 0.35, r * 0.18, WHITE.gamma_multiply(faint));
            }
            Theme::Autumn => leaf(&a, x, falling, 11.0 + n3 * 5.0, turn, LEAVES[i as usize % 4].gamma_multiply(faint + 0.15)),
            Theme::NewYear => {
                let (sin, cos) = turn.sin_cos();
                let flat = (t * 3.0 + n1 * 9.0).cos();
                let to = |u: f32, v: f32| (x + u * cos - v * flat * sin, falling + u * sin + v * flat * cos);
                let c = [GOLD, rgb(206, 214, 232), LIGHTS[0], LIGHTS[3]][i as usize % 4].gamma_multiply(faint + 0.1);
                a.poly(&[to(-4.0, -2.2), to(4.0, -2.2), to(4.0, 2.2), to(-4.0, 2.2)], c);
            }
            Theme::Valentine => a.heart(x, rising, 9.0 + n3 * 9.0, (turn).sin() * 0.4, rgb(255, 110, 152).gamma_multiply(faint)),
            Theme::StPatrick => {
                let leaves = if i % 9 == 0 { 4 } else { 3 };
                a.clover(x, falling, 12.0 + n3 * 8.0, turn, leaves, rgb(74, 206, 110).gamma_multiply(faint));
            }
            Theme::Easter => {
                let c = [rgb(255, 216, 82), rgb(150, 198, 255), rgb(255, 170, 200), rgb(190, 230, 160)][i as usize % 4];
                a.egg(x, falling, 11.0 + n3 * 6.0, turn, c.gamma_multiply(faint), WHITE.gamma_multiply(faint));
            }
            Theme::Norway => match i % 9 {
                0 => a.waffle(x, falling, 17.0, turn),
                1 => a.flag(x, falling, 17.0, 1.2, t + n1 * 9.0),
                2 => a.brunost(x, falling, 12.0),
                // The rest is the weather in Bergen.
                _ => {
                    let y = area.top() + (n2 * height + t * (260.0 + n3 * 160.0)) % height - 30.0;
                    let x = area.left() + n1 * area.width();
                    a.line(&[(x, y), (x - 2.0, y + 11.0)], 1.1, rgb(150, 180, 225).gamma_multiply(faint));
                }
            },
            Theme::Midsummer => {
                let blink = 0.5 + 0.5 * (t * 3.0 + n1 * 30.0).sin();
                a.dot(x, rising, 1.2 + n3 * 1.6, rgb(255, 184, 88).gamma_multiply(faint + 0.4 * blink));
            }
            Theme::Halloween => {
                if i % 3 != 0 {
                    continue;
                }
                let across = (n1 * area.width() + t * (24.0 + n3 * 40.0)) % (area.width() + 60.0) - 30.0;
                let y = area.top() + n2 * area.height() + (t * 1.3 + n4 * 9.0).sin() * 12.0;
                let c = mix(pal().bg, rgb(150, 96, 196), 0.45);
                a.bat(area.left() + across, y, 16.0 + n4 * 12.0, (t * 9.0 + n1 * 20.0).sin(), c);
            }
            Theme::Melee => match i % 7 {
                0 => a.mango(x, falling, 15.0 + n3 * 5.0, turn, faint + 0.2),
                1 => a.fighter(x, falling, 4.0, n4 > 0.5, i % 2 == 0, [rgb(255, 150, 52), rgb(84, 130, 236)][i as usize % 2].gamma_multiply(faint + 0.2)),
                _ => a.hexagon(x, falling, 3.0 + n3 * 6.0, turn, 1.3, [rgb(96, 226, 255), rgb(255, 158, 44), rgb(150, 132, 255)][i as usize % 3].gamma_multiply(faint)),
            },
            Theme::ProjectPlus => match i % 8 {
                0 => a.memory_card(x, falling, 14.0, turn, rgb(64, 118, 232).gamma_multiply(faint + 0.2)),
                // Only decoration. Nobody trips.
                1 => a.peel(x, falling, 14.0, turn, faint + 0.1),
                _ => a.plus(x, rising, 6.0 + n3 * 8.0, turn * 0.4, [rgb(190, 118, 255), rgb(98, 172, 255), WHITE][i as usize % 3].gamma_multiply(faint)),
            },
            _ => icons::particle(&a, theme, i, x, if icons::rises(theme) { rising } else { falling }, turn, n3, faint, t),
        }
    }
}

/// A string along the top edge. The seasons have none, which the answer tells.
pub fn garland(p: &Painter, top: Rect, theme: Theme, t: f32) -> bool {
    let wire = match theme {
        Theme::Christmas => rgb(40, 108, 64),
        Theme::Midsummer => rgb(92, 150, 78),
        Theme::Winter | Theme::Spring | Theme::Summer | Theme::Autumn => return false,
        _ => pal().rim,
    };
    let a = Art::new(p, top.min, 1.0);
    let bows = (top.width() / 130.0).round().max(1.0);
    let bow = top.width() / bows;
    let hang = |x: f32| {
        let u = (x / bow).fract();
        1.0 + 4.0 * u * (1.0 - u) * 6.0
    };
    let steps = (bows * 10.0) as usize;
    let string: Vec<(f32, f32)> = (0..=steps).map(|i| i as f32 / steps as f32 * top.width()).map(|x| (x, hang(x))).collect();
    a.line(&string, 1.4, wire);
    let every = bow / 5.0;
    let count = (top.width() / every) as u32;
    for i in 0..count {
        let x = (i as f32 + 0.5) * every;
        let y = hang(x);
        let swing = (t * 1.1 + i as f32 * 0.7).sin() * 0.08;
        let pennant = |c: Color32| a.poly(&[(x - 7.0, y), (x + 7.0, y), (x + swing * 14.0, y + 12.0)], c);
        match theme {
            Theme::Christmas | Theme::Halloween => {
                let c = if theme == Theme::Christmas { LIGHTS[i as usize % 5] } else { [rgb(255, 124, 24), rgb(170, 96, 226)][i as usize % 2] };
                let on = 0.5 + 0.5 * (t * 2.2 + i as f32 * 2.1).sin();
                a.dot(x, y + 6.0, 8.0, c.gamma_multiply(0.20 * on));
                a.rect(x - 1.8, y - 0.5, 3.6, 3.4, 0.5, wire);
                a.oval(x, y + 6.4, 3.0, 4.4, 0.0, mix(mix(c, Color32::BLACK, 0.4), c, on));
            }
            Theme::Norway if i % 2 == 0 => a.flag(x - 9.0, y, 18.0, 1.0, t + i as f32),
            Theme::Norway => pennant([FLAG_RED, WHITE, mix(FLAG_BLUE, WHITE, 0.25)][i as usize / 2 % 3]),
            Theme::NewYear => pennant([GOLD, rgb(206, 214, 232)][i as usize % 2]),
            Theme::StPatrick => pennant([rgb(52, 178, 88), WHITE, rgb(255, 156, 66)][i as usize % 3]),
            Theme::Valentine => a.heart(x, y + 6.0, 12.0, swing * 2.0, [rgb(255, 92, 138), rgb(255, 176, 198)][i as usize % 2]),
            Theme::Easter => {
                let c = [rgb(255, 216, 82), rgb(150, 198, 255), rgb(255, 170, 200), rgb(190, 230, 160)][i as usize % 4];
                a.egg(x, y + 6.5, 13.0, swing, c, WHITE);
            }
            Theme::Midsummer => {
                for s in [-1.0, 1.0] {
                    a.oval(x + s * 9.0, y + 1.5, 5.5, 2.4, s * 0.4, wire);
                }
                let c = [WHITE, rgb(130, 170, 255), rgb(255, 150, 180)][i as usize % 3];
                for j in 0..5 {
                    let (s, k) = (j as f32 / 5.0 * TAU + swing).sin_cos();
                    a.dot(x + k * 3.4, y + 4.0 + s * 3.4, 2.5, c);
                }
                a.dot(x, y + 4.0, 2.0, GOLD);
            }
            // The buttons of a GameCube controller.
            Theme::Melee => {
                let (c, r) = [(rgb(52, 190, 170), 6.0), (rgb(224, 70, 78), 4.6), (rgb(190, 194, 206), 4.4), (rgb(255, 206, 60), 5.0), (rgb(128, 96, 220), 4.4)][i as usize % 5];
                a.dot(x + swing * 10.0, y + 7.0, r + 1.0, mix(c, BLACK, 0.55));
                a.dot(x + swing * 10.0, y + 6.6, r, c);
                if let Some(name) = [Some("A"), Some("B"), None, Some("C"), Some("Z")][i as usize % 5] {
                    a.text(x + swing * 10.0, y + 6.4, r * 1.5, name, mix(c, BLACK, 0.75));
                }
            }
            Theme::ProjectPlus => a.plus(x, y + 7.0, 13.0, swing * 3.0, [rgb(190, 118, 255), WHITE, rgb(98, 172, 255)][i as usize % 3]),
            _ if games::ornament(&a, theme, i, x, y, swing, t) => {}
            _ => icons::ornament(&a, theme, i, x, y, swing, t),
        }
    }
    true
}

/// The eight-petal rose of Norwegian sweaters, seen from its middle stitch.
fn rose(x: i32, y: i32) -> bool {
    let (long, short) = (x.abs().max(y.abs()), x.abs().min(y.abs()));
    (1..=4).contains(&short) && (1..=3).contains(&(long - short))
}

/// A knitted border with roses and "lice".
fn knitted(p: &Painter, r: Rect) {
    const PERIOD: i32 = 21;
    let row_height = r.height() / 17.0;
    // Only whole roses, so the stitches are a little wider or narrower than they are high.
    let roses = (r.width() / (PERIOD as f32 * row_height)).round().max(1.0) as i32;
    let columns = roses * PERIOD;
    let size = vec2(r.width() / columns as f32, row_height);
    p.rect_filled(r, 3, mix(FLAG_BLUE, Color32::BLACK, 0.35));
    for c in 0..columns {
        for row in 0..17i32 {
            let (x, y) = (c % PERIOD - PERIOD / 2, row - 8);
            let louse = x.abs() == 10 && matches!(y.abs(), 0 | 4);
            let edge = y.abs() == 8 && x % 2 == 0;
            if rose(x, y) || louse || edge {
                let at = r.min + size * vec2(c as f32, row as f32);
                p.rect_filled(Rect::from_min_size(at, size * 0.94), 0, if louse { rgb(240, 92, 100) } else { WHITE });
            }
        }
    }
}

/// Themes with a strip below the logo.
pub fn has_border(theme: Theme) -> bool {
    !theme.is_quiet()
}

/// The strip below the logo: a knitted border, four stocks with the damage, a loading bar, or what
/// else a game shows all the time.
pub fn border(p: &Painter, r: Rect, theme: Theme, hits: u32, t: f32) {
    let a = Art::new(p, r.min, r.height() / 26.0);
    let w = r.width() / a.scale;
    match theme {
        Theme::Melee => {
            let left = 4 - hits / KNOCKOUT % 4;
            for i in 0..4 {
                let c = if i < left { rgb(84, 130, 236) } else { rgb(84, 130, 236).gamma_multiply(0.18) };
                a.fighter(13.0 + i as f32 * 24.0, 11.5, 6.4, true, false, c);
            }
            let damage = hits % KNOCKOUT;
            p.text(r.right_center(), Align2::RIGHT_CENTER, format!("{damage}%"), semibold(22.0 * a.scale), damage_color(damage));
        }
        Theme::ProjectPlus => {
            // It always stops for a moment just before the end.
            let k = (t * 0.07).fract();
            let done = if k < 0.7 { k / 0.7 * 0.99 } else if k < 0.93 { 0.99 } else { 1.0 };
            a.memory_card(9.0, 13.0, 22.0, (t * 3.0).sin() * 0.06, rgb(64, 118, 232));
            a.rect(24.0, 16.0, w - 24.0, 6.0, 3.0, rgb(38, 28, 58));
            a.rect(24.0, 16.0, (w - 24.0) * done, 6.0, 3.0, rgb(190, 118, 255));
            let text = if done < 0.985 { "Loading from SD card" } else if done < 1.0 { "Still loading" } else { "Loaded. No tripping found." };
            p.text(a.at(24.0, 6.0), Align2::LEFT_CENTER, format!("{text}  {:.0}%", done * 100.0), semibold(11.0 * a.scale), rgb(214, 196, 240));
        }
        Theme::Norway => knitted(p, r),
        _ if games::strip(&a, w, theme, hits, t) => {}
        _ => icons::strip(&a, w, theme, hits, t),
    }
}

/// A button that shows the theme's own scene and colors.
pub fn tile(ui: &mut Ui, size: Vec2, theme: Theme, on: bool, t: f32) -> bool {
    let c = theme.colors();
    let (r, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, theme.label()));
    let k = pal();
    let accent = color(c.accent);
    let active = on || response.hovered() || response.has_focus();
    let p = ui.painter();
    let round = k.control_radius;
    p.rect(r, round, color(c.main), Stroke::new(if on { 2.5 } else { 1.0 }, if active { accent } else { k.rim }), StrokeKind::Inside);
    let picture = Rect::from_min_max(r.min + vec2(10.0, 8.0), r.max - vec2(10.0, 32.0));
    if ui.is_rect_visible(r) {
        // Only the one under the mouse and the chosen one move.
        scene(p, picture, theme, if active { t } else { 1.0 }, 42);
    }
    p.circle_filled(pos2(r.left() + 18.0, r.bottom() - 17.0), 5.5, accent);
    p.text(pos2(r.left() + 31.0, r.bottom() - 17.0), Align2::LEFT_CENTER, theme.label(), semibold(13.5), WHITE);
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    match theme.fans() {
        Some(fans) => response.on_hover_text(format!("For fans of {fans}")).clicked(),
        None => response.clicked(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rose_is_the_same_from_all_sides() {
        let mut stitches = 0;
        for x in -8..=8 {
            for y in -8..=8 {
                stitches += i32::from(rose(x, y));
                assert_eq!(rose(x, y), rose(y, x));
                assert_eq!(rose(x, y), rose(-x, y));
                assert!(!rose(x, 0) && !rose(x, x));
            }
        }
        assert_eq!(stitches, 8 * 12);
    }

    /// Every theme has things behind the cards. Themes with humor also have a strip below the logo.
    #[test]
    fn every_theme_has_its_decorations() {
        let ctx = Context::default();
        super::super::theme::install_fonts(&ctx);
        for theme in Theme::GROUPS.iter().flat_map(|g| g.1.iter().copied()) {
            for step in 0..20u32 {
                let t = step as f32 * 3.3;
                let count = |draw: &dyn Fn(&Painter)| {
                    let mut out = ctx.run_ui(RawInput::default(), |ui| draw(&ui.ctx().debug_painter().with_clip_rect(Rect::EVERYTHING)));
                    out.textures_delta.clear();
                    out.shapes.len()
                };
                let empty = count(&|_| {});
                let area = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0));
                assert!(count(&|p| particles(p, area, theme, &Special::default(), t)) > empty + 10, "{}", theme.label());
                let hung = count(&|p| _ = garland(p, area, theme, t));
                assert_eq!(hung > empty + 10, !Theme::SEASONS.contains(&theme), "{}", theme.label());
                if has_border(theme) {
                    assert!(count(&|p| border(p, Rect::from_min_size(Pos2::ZERO, vec2(260.0, 26.0)), theme, step * 23, t)) > empty + 2);
                }
            }
        }
    }

    /// Every scene must stay inside its picture, because the list of controllers is above it.
    #[test]
    fn scenes_stay_inside_their_frame() {
        let ctx = Context::default();
        super::super::theme::install_fonts(&ctx);
        let frame = Rect::from_min_size(pos2(400.0, 400.0), SCENE);
        let mut found = std::collections::BTreeMap::new();
        for theme in Theme::GROUPS.iter().flat_map(|g| g.1.iter().copied()) {
            for step in 0..40 {
                let mut out = ctx.run_ui(RawInput::default(), |ui| {
                    let p = ui.ctx().debug_painter().with_clip_rect(Rect::EVERYTHING);
                    scene(&p, frame, theme, step as f32 * 1.37, step * 9);
                });
                assert!(out.shapes.len() > 10);
                for s in &out.shapes {
                    let b = s.shape.visual_bounding_rect();
                    if b.is_positive() && !frame.expand(16.0).contains_rect(b) {
                        let b = b.translate(-frame.min.to_vec2());
                        found.entry(theme.label()).or_insert_with(|| format!("{} draws at {b:?}, step {step}", theme.label()));
                    }
                }
                out.textures_delta.clear();
            }
        }
        assert!(found.is_empty(), "{:#?}", found.values());
    }

    #[test]
    #[ignore = "writes pictures to look at"]
    fn pictures_of_all_scenes() {
        let only = std::env::var("PADVOID_ONLY").unwrap_or_default();
        let time: f32 = std::env::var("PADVOID_TIME").ok().and_then(|t| t.parse().ok()).unwrap_or(3.3);
        let hits: u32 = std::env::var("PADVOID_HITS").ok().and_then(|t| t.parse().ok()).unwrap_or(42);
        let themes: Vec<Theme> = Theme::GROUPS.iter().flat_map(|g| g.1.iter().copied()).filter(|t| only.is_empty() || only.split(',').any(|o| format!("{t:?}") == o)).collect();
        std::thread::scope(|scope| {
            for part in themes.chunks(themes.len().div_ceil(8).max(1)) {
                scope.spawn(move || {
                    for theme in part {
                        let size = [560, 470];
                        let rgb = super::super::picture::render(size, 1.0, 2, |ui| {
                            let p = ui.painter();
                            p.rect_filled(ui.max_rect(), 0, color(theme.colors().main));
                            garland(p, Rect::from_min_size(Pos2::ZERO, vec2(560.0, 30.0)), *theme, time);
                            particles(p, Rect::from_min_size(pos2(0.0, 30.0), vec2(560.0, 40.0)), *theme, &Special { amount: 1.0, ..Default::default() }, time);
                            if has_border(*theme) {
                                border(p, Rect::from_min_size(pos2(20.0, 72.0), vec2(260.0, 26.0)), *theme, hits, time);
                            }
                            scene(p, Rect::from_min_size(pos2(4.0, 105.0), vec2(552.0, 361.0)), *theme, time, hits);
                        });
                        super::super::picture::save(&format!("{theme:?}"), size, &rgb);
                    }
                });
            }
        });
    }
}
