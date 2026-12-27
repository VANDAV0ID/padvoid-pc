//! Shapes that several scenes share.

use super::*;

/// Between 0 and 1 and back again, slower at the ends.
pub fn there_and_back(u: f32) -> f32 {
    0.5 - (u * TAU).cos() * 0.5
}

pub fn dark(c: Color32, k: f32) -> Color32 {
    mix(c, Color32::BLACK, k)
}

pub fn light(c: Color32, k: f32) -> Color32 {
    mix(c, WHITE, k)
}

impl Art<'_> {
    pub fn star(&self, x: f32, y: f32, r: f32, turn: f32, c: Color32) {
        self.spikes(x, y, r, 5, 0.42, turn, c);
    }

    /// A star with `n` tips. `deep` tells how far the valleys are from the middle.
    #[allow(clippy::too_many_arguments)]
    pub fn spikes(&self, x: f32, y: f32, r: f32, n: u32, deep: f32, turn: f32, c: Color32) {
        let at = |i: f32, r: f32| {
            let (s, k) = (turn - PI / 2.0 + i / n as f32 * TAU).sin_cos();
            (x + k * r, y + s * r)
        };
        for i in 0..n {
            let i = i as f32;
            self.poly(&[(x, y), at(i - 0.5, r * deep), at(i, r), at(i + 0.5, r * deep)], c);
        }
        self.dot(x, y, r * deep * 0.8, c);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn arc(&self, x: f32, y: f32, r: f32, from: f32, to: f32, width: f32, c: Color32) {
        let n = ((to - from).abs() * 9.0).ceil().max(3.0) as usize;
        let v: Vec<(f32, f32)> = (0..=n).map(|i| lerp(from..=to, i as f32 / n as f32).sin_cos()).map(|(s, k)| (x + k * r, y + s * r)).collect();
        self.line(&v, width, c);
    }

    /// A moon that opens towards `turn`.
    pub fn crescent(&self, x: f32, y: f32, r: f32, turn: f32, c: Color32) {
        let b = self.sub(x, y, r, turn, false);
        // The inner edge is part of a smaller circle that is moved towards the opening.
        let (d, k) = (0.36f32, 0.80f32);
        let tip = (1.0 + d * d - k * k) / (2.0 * d);
        let (outer, inner) = (tip.acos(), ((tip - d) / k).acos());
        let mut v: Vec<(f32, f32)> = (0..=28).map(|i| lerp(outer..=TAU - outer, i as f32 / 28.0).sin_cos()).map(|(s, k)| (k, s)).collect();
        v.extend((1..24).map(|i| lerp(TAU - inner..=inner, i as f32 / 24.0).sin_cos()).map(|(s, c)| (d + c * k, s * k)));
        b.poly2(&v, c);
    }

    pub fn cloud(&self, x: f32, y: f32, w: f32, c: Color32) {
        // Its parts overlap, so a clear color has to be mixed before.
        let (bg, k) = (pal().bg, 1.0 - f32::from(c.a()) / 255.0);
        let over = |c: u8, b: u8| (f32::from(c) + f32::from(b) * k).min(255.0) as u8;
        let c = Color32::from_rgb(over(c.r(), bg.r()), over(c.g(), bg.g()), over(c.b(), bg.b()));
        self.rect(x - w * 0.5, y - w * 0.02, w, w * 0.18, w * 0.09, c);
        for (dx, dy, r) in [(-0.2, 0.0, 0.17), (0.04, -0.09, 0.22), (0.26, 0.02, 0.14)] {
            self.dot(x + dx * w, y + dy * w, r * w, c);
        }
    }

    /// Twinkling stars in a box.
    pub fn sky(&self, x: f32, y: f32, w: f32, h: f32, n: u32, t: f32) {
        for i in 0..n {
            let on = 0.45 + 0.40 * (t * (0.8 + noise(i, 71)) + i as f32 * 2.1).sin();
            self.dot(x + noise(i, 72) * w, y + noise(i, 73) * h, 0.5 + noise(i, 74) * 0.7, WHITE.gamma_multiply(on));
        }
    }

    /// Soft light around a point.
    pub fn glow(&self, x: f32, y: f32, r: f32, c: Color32) {
        for (k, a) in [(1.0, 0.05), (0.78, 0.07), (0.56, 0.10)] {
            self.dot(x, y, r * k, c.gamma_multiply(a));
        }
    }

    pub fn eye(&self, x: f32, y: f32, r: f32, look: (f32, f32)) {
        self.dot(x, y, r, WHITE);
        self.dot(x + look.0 * r, y + look.1 * r, r * 0.5, BLACK);
    }

    pub fn flame(&self, x: f32, y: f32, h: f32, t: f32) {
        for (k, c) in [(1.0, rgb(255, 120, 36)), (0.66, rgb(255, 184, 56)), (0.36, rgb(255, 240, 170))] {
            let lean = (t * 9.0 + x).sin() * h * 0.10 * k;
            let h = h * k * (1.0 + 0.10 * (t * 13.0 + x * 1.7).sin());
            self.dot(x, y - h * 0.26, h * 0.28, c);
            self.poly(&[(x - h * 0.27, y - h * 0.32), (x + lean, y - h), (x + h * 0.27, y - h * 0.32)], c);
        }
    }

    pub fn note(&self, x: f32, y: f32, size: f32, c: Color32) {
        self.oval(x - size * 0.22, y + size * 0.36, size * 0.26, size * 0.18, -0.4, c);
        self.line(&[(x, y + size * 0.32), (x, y - size * 0.5), (x + size * 0.32, y - size * 0.26)], size * 0.10, c);
    }

    pub fn palm(&self, x: f32, base: f32, h: f32, t: f32) {
        let sway = (t * 0.8 + x).sin() * h * 0.03;
        let trunk: Vec<(f32, f32)> = (0..=8).map(|i| i as f32 / 8.0).map(|k| (x + (k * k * 0.22) * h + sway * k, base - k * h)).collect();
        self.line(&trunk, h * 0.06, rgb(136, 96, 58));
        let (tx, ty) = trunk[8];
        for (i, g) in [-2.9f32, -2.4, -1.75, -1.1, -0.45, 0.05].into_iter().enumerate() {
            let c = [rgb(38, 132, 72), rgb(58, 160, 84)][i % 2];
            let leaf: Vec<(f32, f32)> = (0..=5)
                .map(|k| k as f32 / 5.0)
                .map(|k| (tx + g.cos() * h * 0.42 * k + sway * k, ty + g.sin() * h * 0.26 * k + k * k * h * 0.22))
                .collect();
            self.line(&leaf, h * 0.055, c);
        }
        self.dot(tx + h * 0.03, ty + h * 0.05, h * 0.045, rgb(110, 72, 42));
        self.dot(tx - h * 0.05, ty + h * 0.05, h * 0.045, rgb(126, 84, 50));
    }

    /// A roof over a wall with a door and windows, `w` wide.
    #[allow(clippy::too_many_arguments)]
    pub fn house(&self, x: f32, base: f32, w: f32, h: f32, wall: Color32, roof: Color32, lit: bool) {
        self.rect(x - w / 2.0, base - h, w, h, 0.0, wall);
        self.poly(&[(x - w * 0.60, base - h), (x + w * 0.60, base - h), (x, base - h - w * 0.55)], roof);
        self.rect(x - w * 0.12, base - h * 0.48, w * 0.24, h * 0.48, 0.0, dark(wall, 0.5));
        let glass = if lit { rgb(255, 214, 120) } else { dark(wall, 0.45) };
        for s in [-0.32, 0.32] {
            self.rect(x + (s - 0.09) * w, base - h * 0.78, w * 0.18, h * 0.28, 0.0, glass);
        }
    }

    /// A round tree on a stem.
    pub fn tree(&self, x: f32, base: f32, h: f32, c: Color32) {
        self.rect(x - h * 0.05, base - h * 0.5, h * 0.10, h * 0.5, 0.0, WOOD);
        for (dx, dy, r) in [(-0.17, 0.60, 0.22), (0.17, 0.60, 0.22), (0.0, 0.78, 0.25)] {
            self.dot(x + dx * h, base - dy * h, r * h, c);
        }
    }

    /// Jagged mountains between two points, with snow on top if wanted.
    pub fn peaks(&self, base: f32, tops: &[(f32, f32, f32)], c: Color32, snow: Option<Color32>) {
        for (x, half, h) in tops {
            self.poly(&[(x - half, base), (x + half, base), (*x, base - h)], c);
            if let Some(snow) = snow {
                let k = 0.30;
                self.poly(&[(x - half * k, base - h * (1.0 - k)), (x - half * k * 0.35, base - h * (1.0 - k * 1.25)), (x + half * k * 0.1, base - h * (1.0 - k * 0.95)), (x + half * k, base - h * (1.0 - k)), (*x, base - h)], snow);
            }
        }
    }

    /// One row of waves from `x` to `x + w`.
    #[allow(clippy::too_many_arguments)]
    pub fn waves(&self, x: f32, y: f32, w: f32, high: f32, shift: f32, width: f32, c: Color32) {
        let n = (w / 4.0) as usize;
        let v: Vec<(f32, f32)> = (0..=n).map(|i| x + i as f32 / n as f32 * w).map(|x| (x, y + (x * 0.16 + shift).sin() * high)).collect();
        self.line(&v, width, c);
    }

    /// Small colored pieces that fall and turn.
    #[allow(clippy::too_many_arguments)]
    pub fn confetti(&self, x: f32, y: f32, w: f32, h: f32, n: u32, t: f32, colors: &[Color32]) {
        for i in 0..n {
            let k = (t * (0.25 + 0.2 * noise(i, 81)) + noise(i, 82)).fract();
            let c = colors[i as usize % colors.len()].gamma_multiply((1.0 - k).min(0.25) * 4.0);
            self.turned(x + noise(i, 83) * w + (t * 2.0 + i as f32).sin() * 3.0, y + k * h, 1.8, t * 3.0 + i as f32, &[(-1.0, -0.5), (1.0, -0.5), (1.0, 0.5), (-1.0, 0.5)], c);
        }
    }

    pub fn crown(&self, x: f32, y: f32, w: f32, c: Color32) {
        let h = w * 0.62;
        for (dx, tall) in [(-0.5, 0.85), (0.0, 1.0), (0.5, 0.85)] {
            self.poly(&[(x + (dx * 0.62 - 0.19) * w, y), (x + (dx * 0.62 + 0.19) * w, y), (x + dx * w * 0.96, y - h * tall)], c);
            self.dot(x + dx * w * 0.96, y - h * tall, w * 0.055, c);
        }
        self.rect(x - w * 0.5, y - h * 0.30, w, h * 0.36, w * 0.04, c);
        for (dx, gem) in [(-0.3, FLAG_RED), (0.0, rgb(90, 160, 255)), (0.3, FLAG_RED)] {
            self.dot(x + dx * w, y - h * 0.12, w * 0.05, gem);
        }
    }
}
