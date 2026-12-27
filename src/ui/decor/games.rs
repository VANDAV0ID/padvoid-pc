//! Scenes for the themes of single games. Everything is drawn here from simple shapes, as a bow to
//! the games and without any of their pictures.

use super::shapes::there_and_back;
use super::*;

const AMBER: Color32 = rgb(236, 158, 62);
const MOON: Color32 = rgb(150, 226, 206);
const YELLOW: Color32 = rgb(255, 207, 0);
const RED: Color32 = rgb(214, 32, 28);
const STUDS: [Color32; 4] = [rgb(200, 206, 218), rgb(255, 200, 40), rgb(58, 132, 255), rgb(186, 82, 240)];

impl Art<'_> {
    /// Points around `x`, `y`, turned and scaled.
    pub fn turned(&self, x: f32, y: f32, size: f32, turn: f32, points: &[(f32, f32)], c: Color32) {
        let (sin, cos) = turn.sin_cos();
        let v: Vec<(f32, f32)> = points.iter().map(|(a, b)| (x + (a * cos - b * sin) * size, y + (a * sin + b * cos) * size)).collect();
        self.poly(&v, c);
    }

    /// An open racing car that stands with its wheels on `x`, `y`.
    pub fn car(&self, x: f32, y: f32, size: f32, turn: f32, c: Color32, fade: f32) {
        let ink = |c: Color32| c.gamma_multiply(fade);
        let part = |points: &[(f32, f32)], c: Color32| self.turned(x, y, size, turn, points, ink(c));
        let (sin, cos) = turn.sin_cos();
        let to = |a: f32, b: f32| (x + (a * cos - b * sin) * size, y + (a * sin + b * cos) * size);
        let dark = mix(c, BLACK, 0.45);
        part(&[(-0.52, -0.38), (-0.36, -0.38), (-0.36, -0.33), (-0.52, -0.33)], dark);
        part(&[(-0.45, -0.34), (-0.40, -0.34), (-0.36, -0.16), (-0.42, -0.16)], dark);
        part(&[(-0.46, -0.22), (-0.12, -0.27), (0.18, -0.20), (0.56, -0.10), (0.56, -0.06), (-0.46, -0.07)], c);
        part(&[(-0.20, -0.26), (-0.10, -0.36), (0.02, -0.34), (0.12, -0.21)], rgb(40, 60, 84));
        part(&[(-0.44, -0.13), (0.40, -0.12), (0.40, -0.09), (-0.44, -0.09)], WHITE);
        for a in [-0.31, 0.35] {
            let w = to(a, -0.11);
            self.dot(w.0, w.1, size * 0.125, ink(rgb(26, 28, 34)));
            self.dot(w.0, w.1, size * 0.055, ink(rgb(170, 178, 192)));
        }
    }

    /// The upper half of an oval that stands on the ground.
    pub fn hill(&self, x: f32, half: f32, h: f32, c: Color32) {
        let v: Vec<(f32, f32)> = (0..=40).map(|i| (i as f32 / 40.0 * PI).sin_cos()).map(|(s, k)| (x - k * half, 150.0 - s * h)).collect();
        self.poly(&v, c);
    }

    /// A round coin with a raised middle, turning around its own axis.
    pub fn stud(&self, x: f32, y: f32, r: f32, phase: f32, c: Color32) {
        let flat = phase.cos().abs().max(0.18);
        self.oval(x, y, r * flat, r, 0.0, mix(c, BLACK, 0.30));
        self.oval(x - r * 0.08 * flat, y - r * 0.06, r * 0.86 * flat, r * 0.86, 0.0, c);
        self.oval(x, y, r * 0.48 * flat, r * 0.48, 0.0, mix(c, WHITE, 0.45));
    }

    /// A building brick with `n` studs, seen from the front.
    pub fn brick(&self, x: f32, base: f32, n: u32, c: Color32) {
        let w = n as f32 * 10.0;
        for i in 0..n {
            self.rect(x + 2.0 + i as f32 * 10.0, base - 14.6, 6.0, 4.0, 1.0, mix(c, WHITE, 0.12));
        }
        self.rect(x, base - 12.0, w, 12.0, 0.8, mix(c, BLACK, 0.30));
        self.rect(x, base - 12.0, w - 0.8, 10.8, 0.8, c);
        self.rect(x + 1.0, base - 11.2, w - 3.0, 1.4, 0.6, mix(c, WHITE, 0.30));
    }

    /// A crow in flight, seen from the side.
    pub fn crow(&self, x: f32, y: f32, size: f32, flap: f32, right: bool, c: Color32) {
        let s = if right { size } else { -size };
        self.oval(x, y, size * 0.30, size * 0.15, 0.0, c);
        self.dot(x + s * 0.30, y - size * 0.10, size * 0.13, c);
        self.poly(&[(x + s * 0.40, y - size * 0.15), (x + s * 0.62, y - size * 0.06), (x + s * 0.40, y - size * 0.03)], rgb(255, 170, 60));
        self.poly(&[(x - s * 0.24, y - size * 0.06), (x - s * 0.58, y - size * 0.04), (x - s * 0.54, y + size * 0.12), (x - s * 0.22, y + size * 0.08)], c);
        self.poly(&[(x + s * 0.12, y), (x - s * 0.16, y), (x - s * 0.30, y - flap * size * 0.50), (x - s * 0.06, y - flap * size * 0.42)], mix(c, WHITE, 0.12));
        self.dot(x + s * 0.33, y - size * 0.12, size * 0.035, rgb(255, 230, 120));
    }

    /// The skull of a bird, worth a lot to the right merchant.
    pub fn skull(&self, x: f32, y: f32, size: f32, fade: f32) {
        let bone = rgb(236, 230, 206).gamma_multiply(fade);
        self.dot(x - size * 0.12, y, size * 0.32, bone);
        self.poly(&[(x + size * 0.06, y - size * 0.24), (x + size * 0.58, y + size * 0.16), (x + size * 0.02, y + size * 0.26)], bone);
        self.dot(x - size * 0.04, y - size * 0.04, size * 0.11, BLACK.gamma_multiply(fade));
    }
}


/// A city in amber fog, a train above the streets and somebody on a ledge who does not like crime.
pub fn batman(a: &Art, t: f32, hits: u32) {
    for (r, k) in [(74.0, 0.05), (58.0, 0.07), (44.0, 0.10)] {
        a.dot(186.0, 72.0, r, AMBER.gamma_multiply(k));
    }
    a.dot(186.0, 66.0, 30.0, rgb(255, 206, 128));
    a.dot(178.0, 58.0, 5.0, rgb(236, 180, 100));
    a.dot(194.0, 74.0, 7.0, rgb(236, 180, 100));
    // Far towers with a few lit windows.
    let far = rgb(74, 48, 28);
    for (i, (x, w, h)) in [(44.0, 20.0, 84.0), (66.0, 16.0, 104.0), (84.0, 24.0, 72.0), (110.0, 18.0, 112.0), (130.0, 22.0, 78.0), (154.0, 16.0, 94.0), (204.0, 18.0, 88.0)].into_iter().enumerate() {
        a.rect(x, 150.0 - h, w, h, 0.0, far);
        a.poly(&[(x, 150.5 - h), (x + w / 2.0, 150.0 - h - w * 0.75), (x + w, 150.5 - h)], far);
        for j in 0..9u32 {
            let lit = noise(i as u32 * 11 + j, 5);
            if lit > 0.45 {
                let on = 0.6 + 0.4 * (t * 0.8 + lit * 40.0).sin();
                a.rect(x + 3.0 + (j % 3) as f32 * (w - 8.0) / 2.0, 158.0 - h + (j / 3) as f32 * 14.0, 2.2, 4.0, 0.4, rgb(255, 196, 96).gamma_multiply(0.45 + 0.4 * on));
            }
        }
    }
    // The light that calls for help.
    let beam = rgb(255, 220, 150);
    let sway = (t * 0.35).sin() * 5.0;
    a.poly(&[(74.0, 142.0), (46.0 + sway, 34.0), (92.0 + sway, 34.0), (80.0, 142.0)], beam.gamma_multiply(0.16));
    a.oval(69.0 + sway, 30.0, 25.0, 15.0, 0.0, beam.gamma_multiply(0.85));
    a.bat(69.0 + sway, 30.0, 32.0, -0.15, rgb(38, 24, 14));
    // The train goes from tower to tower.
    let steel = rgb(48, 34, 24);
    a.rect(20.0, 112.0, 220.0, 3.4, 0.0, steel);
    for x in [78.0, 118.0, 158.0] {
        a.rect(x, 114.0, 5.0, 36.0, 0.0, steel);
    }
    let x = lerp(4.0..=198.0, there_and_back(t * 0.055));
    for i in 0..3 {
        let c = x + i as f32 * 17.0;
        a.rect(c, 102.0, 16.0, 10.0, 2.0, rgb(150, 142, 132));
        a.rect(c + 2.0, 104.0, 12.0, 3.6, 1.0, rgb(255, 224, 150));
    }
    let near = rgb(32, 22, 16);
    a.ground(rgb(46, 32, 22));
    for (x, h) in [(6.0, 92.0), (208.0, 58.0)] {
        a.rect(x, 150.0 - h, 48.0, h, 0.0, near);
        for i in 0..4 {
            a.rect(x + 1.0 + i as f32 * 12.0, 145.0 - h, 8.0, 7.0, 0.0, near);
        }
    }
    for i in 0..6 {
        a.rect(12.0 + (i % 3) as f32 * 13.0, 72.0 + (i / 3) as f32 * 22.0, 4.0, 8.0, 1.6, rgb(255, 188, 84).gamma_multiply(0.35 + 0.3 * noise(i, 8)));
    }
    // The ledge with its stone beast.
    let stone = rgb(66, 54, 46);
    a.poly(&[(150.0, 116.0), (256.0, 116.0), (256.0, 124.0), (164.0, 124.0)], stone);
    a.poly(&[(170.0, 124.0), (256.0, 124.0), (256.0, 148.0), (198.0, 148.0)], mix(stone, BLACK, 0.35));
    a.oval(158.0, 113.0, 9.0, 6.0, 0.25, stone);
    a.dot(150.0, 109.0, 5.0, stone);
    a.poly(&[(150.0, 106.0), (156.0, 98.0), (155.0, 107.0)], stone);
    a.dot(148.6, 108.4, 1.0, AMBER);
    // The cape opens with every second press.
    let wide = if hits % 2 == 1 { 1.0 } else { 0.35 + 0.10 * (t * 1.3).sin() };
    let (x, y) = (192.0, 70.0);
    let suit = rgb(16, 15, 19);
    let wing = |s: f32| {
        let flow = (t * 2.3 + s).sin() * 2.0;
        let reach = 15.0 + 27.0 * wide;
        a.poly(&[(x, y + 6.0), (x + s * reach * 0.62, y + 10.0 - 8.0 * wide), (x + s * reach, y + 24.0 - 14.0 * wide + flow), (x + s * reach * 0.86, 113.0 + flow * 0.5), (x, 116.0)], suit);
    };
    wing(-1.0);
    wing(1.0);
    a.rect(x - 7.0, y + 6.0, 14.0, 40.0, 4.0, rgb(26, 25, 31));
    a.dot(x, y, 7.6, suit);
    for s in [-1.0, 1.0] {
        a.poly(&[(x + s * 7.2, y - 1.0), (x + s * 5.6, y - 15.0), (x + s * 2.0, y - 5.0)], suit);
        a.poly(&[(x + s * 1.4, y + 0.6), (x + s * 5.0, y - 1.0), (x + s * 4.6, y + 1.4)], WHITE);
    }
    a.rect(x - 3.6, y + 3.4, 7.2, 4.0, 1.6, rgb(206, 162, 128));
    a.rect(x - 7.0, y + 27.0, 14.0, 3.0, 0.8, rgb(150, 112, 46));
    for i in 0..5 {
        let k = t * (0.34 + i as f32 * 0.06) + i as f32 * 1.7;
        a.bat(128.0 + k.cos() * 96.0, 32.0 + i as f32 * 9.0 + (k * 2.3).sin() * 9.0, 15.0 - i as f32, (t * 10.0 + i as f32).sin(), rgb(30, 20, 14));
    }
}

/// A pumpkin with a shovel, a crow with opinions and a mill in the fog.
pub fn pumpkin_jack(a: &Art, t: f32, hits: u32) {
    for (r, k) in [(48.0, 0.06), (38.0, 0.10)] {
        a.dot(66.0, 46.0, r, MOON.gamma_multiply(k));
    }
    a.dot(66.0, 46.0, 28.0, MOON);
    for (x, y, r) in [(56.0, 38.0, 5.0), (76.0, 52.0, 7.0), (72.0, 32.0, 3.0)] {
        a.dot(x, y, r, mix(MOON, rgb(40, 120, 110), 0.30));
    }
    let hill = rgb(28, 62, 66);
    a.hill(62.0, 58.0, 28.0, hill);
    a.hill(200.0, 58.0, 40.0, mix(hill, BLACK, 0.18));
    // The mill.
    let wood = rgb(82, 56, 66);
    a.poly(&[(196.0, 126.0), (201.0, 70.0), (221.0, 70.0), (226.0, 126.0)], wood);
    a.poly(&[(196.0, 71.0), (212.0, 52.0), (226.0, 71.0)], rgb(56, 38, 58));
    a.rect(206.0, 84.0, 9.0, 11.0, 3.0, rgb(255, 188, 84));
    a.rect(206.0, 108.0, 10.0, 18.0, 4.0, rgb(38, 26, 40));
    for i in 0..4 {
        let g = t * 0.5 + i as f32 * PI / 2.0;
        a.turned(211.0, 68.0, 1.0, g, &[(-1.0, 0.0), (1.0, 0.0), (1.0, -34.0), (-1.0, -34.0)], rgb(120, 92, 92));
        a.turned(211.0, 68.0, 1.0, g, &[(1.0, -10.0), (8.0, -10.0), (8.0, -33.0), (1.0, -33.0)], rgb(178, 150, 138));
    }
    a.dot(211.0, 68.0, 3.0, rgb(56, 38, 58));
    // A tree that has seen better years.
    let bark = rgb(48, 38, 52);
    a.line(&[(28.0, 150.0), (32.0, 118.0), (26.0, 92.0), (34.0, 70.0)], 6.0, bark);
    a.line(&[(30.0, 104.0), (14.0, 88.0), (12.0, 74.0)], 3.0, bark);
    a.line(&[(28.0, 92.0), (46.0, 78.0), (58.0, 80.0)], 3.0, bark);
    a.line(&[(33.0, 74.0), (44.0, 58.0)], 2.4, bark);
    a.ground(rgb(56, 104, 88));
    for i in 0..9u32 {
        let x = 20.0 + i as f32 * 27.0;
        a.poly(&[(x, 150.0), (x + 2.0, 141.0 - noise(i, 4) * 4.0), (x + 4.0, 150.0)], rgb(84, 146, 110));
    }
    // A lantern on the branch.
    let swing = (t * 1.6).sin() * 2.0;
    let glow = 0.6 + 0.4 * (t * 5.0).sin() * (t * 2.3).cos();
    a.line(&[(57.0, 80.0), (57.0 + swing, 90.0)], 1.0, BLACK);
    a.dot(57.0 + swing, 96.0, 12.0, rgb(255, 170, 60).gamma_multiply(0.15 + 0.10 * glow));
    a.rect(53.0 + swing, 90.0, 8.0, 11.0, 2.0, rgb(255, 196, 90));
    a.line(&[(53.0 + swing, 90.0), (61.0 + swing, 90.0)], 1.8, BLACK);
    // The hero of the wrong side.
    let hop = (t * 2.4).sin().abs() * 7.0;
    let (x, y) = (126.0, 150.0 - hop);
    let coat = rgb(88, 48, 122);
    let kick = (t * 2.4).cos() * 4.0;
    for s in [-1.0, 1.0] {
        a.line(&[(x + s * 5.0, y - 26.0), (x + s * 7.0 + kick * s, y - 12.0), (x + s * 7.0, y - 2.0)], 3.4, rgb(44, 34, 40));
        a.oval(x + s * 7.0 + 2.0, y - 1.6, 5.0, 2.4, 0.0, rgb(92, 62, 40));
    }
    a.poly(&[(x - 9.0, y - 50.0), (x + 9.0, y - 50.0), (x + 13.0, y - 22.0), (x - 13.0, y - 22.0)], coat);
    a.line(&[(x, y - 48.0), (x, y - 24.0)], 1.2, rgb(255, 200, 80));
    // The shovel swings when a button is pressed.
    let turn = if hits % 2 == 1 { 1.25 } else { 0.42 + (t * 1.2).sin() * 0.08 };
    let (sin, cos) = (turn - PI / 2.0).sin_cos();
    let hand = (x + 20.0, y - 36.0);
    let far = |r: f32| (hand.0 + cos * r, hand.1 + sin * r);
    a.line(&[far(-16.0), far(26.0)], 2.6, rgb(146, 104, 66));
    a.turned(far(26.0).0, far(26.0).1, 1.0, turn, &[(-6.0, 0.0), (6.0, 0.0), (6.0, -9.0), (0.0, -16.0), (-6.0, -9.0)], rgb(184, 192, 204));
    a.line(&[(x + 8.0, y - 46.0), (x + 15.0, y - 40.0), hand], 3.2, coat);
    a.line(&[(x - 8.0, y - 46.0), (x - 16.0, y - 38.0), (x - 14.0, y - 30.0)], 3.2, coat);
    a.dot(hand.0, hand.1, 2.6, rgb(120, 92, 60));
    a.dot(x - 14.0, y - 29.0, 2.6, rgb(120, 92, 60));
    let wave = (t * 3.6).sin() * 3.0;
    a.line(&[(x - 4.0, y - 51.0), (x - 18.0, y - 54.0 + wave), (x - 30.0, y - 50.0 - wave)], 4.0, rgb(214, 64, 48));
    a.rect(x - 9.0, y - 54.0, 18.0, 6.0, 3.0, rgb(214, 64, 48));
    a.pumpkin(x, y - 50.0, 38.0, glow.max(0.0));
    // The crow goes around him and comments on everything.
    let k = t * 0.9;
    a.crow(x + k.cos() * 44.0, 66.0 + (k * 2.0).sin() * 8.0, 20.0, (t * 9.0).sin(), k.sin() < 0.0, rgb(36, 32, 48));
    for (i, x) in [166.0, 88.0].into_iter().enumerate() {
        a.skull(x, 134.0 + (t * 2.0 + i as f32 * 2.0).sin() * 2.4, 10.0, 1.0);
    }
    for i in 0..5 {
        let u = (t * 0.12 + i as f32 * 0.2).fract();
        a.dot(30.0 + i as f32 * 48.0 + (t + i as f32).sin() * 6.0, 146.0 - u * 60.0, 2.4, rgb(130, 255, 170).gamma_multiply((1.0 - u) * 0.5));
    }
}

/// Bricks that build themselves, and somebody who is proud of them.
pub fn bricks(a: &Art, t: f32, hits: u32) {
    let green = rgb(44, 148, 70);
    for i in 0..23 {
        a.rect(16.0 + i as f32 * 10.0, 144.4, 6.0, 4.0, 1.0, mix(green, WHITE, 0.12));
    }
    a.rect(14.0, 147.0, 232.0, 9.0, 1.0, green);
    a.rect(14.0, 154.0, 232.0, 3.0, 1.0, mix(green, BLACK, 0.35));
    // A round tree out of three parts.
    a.rect(33.0, 126.0, 8.0, 20.0, 1.0, rgb(116, 74, 44));
    for (y, w) in [(120.0, 38.0), (104.0, 29.0), (89.0, 19.0)] {
        a.poly(&[(37.0 - w / 2.0, y + 12.0), (37.0 - w * 0.22, y - 7.0), (37.0 + w * 0.22, y - 7.0), (37.0 + w / 2.0, y + 12.0)], rgb(38, 128, 66));
    }
    // The tower grows, stands for a moment and falls apart.
    let wall: [(f32, f32, u32, Color32); 12] = [
        (150.0, 0.0, 4, RED), (190.0, 0.0, 4, rgb(20, 104, 196)),
        (150.0, 1.0, 2, YELLOW), (210.0, 1.0, 2, RED),
        (150.0, 2.0, 2, rgb(20, 104, 196)), (210.0, 2.0, 2, YELLOW),
        (150.0, 3.0, 3, RED), (180.0, 3.0, 5, YELLOW),
        (160.0, 4.0, 4, WHITE), (200.0, 4.0, 2, rgb(20, 104, 196)),
        (170.0, 5.0, 4, RED), (180.0, 6.0, 2, YELLOW),
    ];
    let k = (t * 0.11 + 0.65).fract();
    for (i, (x, row, n, c)) in wall.into_iter().enumerate() {
        let start = i as f32 * 0.055;
        let base = 147.0 - row * 12.0;
        if k < start {
            continue;
        }
        let drop = (1.0 - (k - start) / 0.05).clamp(0.0, 1.0);
        let gone = ((k - 0.90) / 0.10).clamp(0.0, 1.0);
        let away = (noise(i as u32, 71) - 0.5) * 60.0 * gone;
        let y = (base - drop * drop * 50.0 - (gone * PI).sin() * 14.0 * noise(i as u32, 72)).max(20.0);
        a.brick((x + away).clamp(110.0, 220.0), y, n, c.gamma_multiply(1.0 - gone));
    }
    // A figure with a very round haircut.
    let cheer = hits % 2 == 1 || k > 0.70 && k < 0.90;
    let hop = if cheer { (t * 8.0).sin().abs() * 5.0 } else { 0.0 };
    let (x, y) = (96.0, 146.0 - hop);
    let (skin, shirt, legs) = (rgb(255, 214, 40), rgb(20, 104, 196), rgb(150, 28, 28));
    let step = (t * 3.0).sin() * 1.4;
    a.rect(x - 13.0, y - 22.0, 12.4, 22.0, 1.0, legs);
    a.rect(x + 0.6, y - 22.0, 12.4, 22.0, 1.0, legs);
    a.rect(x - 14.0, y - 26.0, 28.0, 6.0, 1.0, mix(legs, BLACK, 0.25));
    a.poly(&[(x - 10.5, y - 54.0), (x + 10.5, y - 54.0), (x + 14.5, y - 25.0), (x - 14.5, y - 25.0)], shirt);
    a.plus(x, y - 40.0, 10.0, 0.0, YELLOW);
    for s in [-1.0, 1.0] {
        let hand = if cheer { (x + s * 23.0, y - 66.0) } else { (x + s * 20.0, y - 32.0 + step * s) };
        a.line(&[(x + s * 11.0, y - 50.0), (x + s * 18.0, if cheer { y - 56.0 } else { y - 42.0 }), hand], 6.4, shirt);
        a.dot(hand.0, hand.1, 4.2, skin);
        a.dot(hand.0, hand.1 + if cheer { -2.4 } else { 2.4 }, 1.9, pal().bg);
    }
    a.rect(x - 6.0, y - 57.0, 12.0, 4.0, 0.0, mix(skin, BLACK, 0.18));
    a.rect(x - 11.0, y - 77.0, 22.0, 21.0, 5.5, skin);
    a.rect(x - 5.5, y - 82.0, 11.0, 6.0, 1.5, skin);
    for s in [-1.0, 1.0] {
        a.dot(x + s * 4.4, y - 68.0, 1.7, BLACK);
    }
    a.line(&[(x - 4.6, y - 63.0), (x - 2.0, y - 60.8), (x + 2.0, y - 60.8), (x + 4.6, y - 63.0)], 1.3, BLACK);
    // Studs jump out of everything.
    for i in 0..6u32 {
        let u = (t * 0.45 + i as f32 / 6.0).fract();
        let x = 128.0 + (noise(i, 81) - 0.5) * 34.0 + u * 12.0 * if i % 2 == 0 { 1.0 } else { -1.0 };
        a.stud(x, 140.0 - (u * PI).sin() * (26.0 + 30.0 * noise(i, 82)), 5.0, t * 4.0 + i as f32, STUDS[i as usize % 4]);
    }
}

/// One thing behind the cards. Returns false for a theme without its own.
#[allow(clippy::too_many_arguments)]
pub fn particle(a: &Art, theme: Theme, i: u32, x: f32, falling: f32, rising: f32, turn: f32, size: f32, faint: f32, t: f32) -> bool {
    match theme {
        Theme::BatmanBegins => match i % 5 {
            0 => a.bat(x, rising, 13.0 + size * 10.0, (t * 9.0 + turn).sin(), mix(pal().bg, AMBER, 0.45)),
            // Embers from the lower city.
            _ => a.dot(x, rising, 0.9 + size * 1.5, AMBER.gamma_multiply(faint)),
        },
        Theme::PumpkinJack => match i % 9 {
            0 => a.skull(x, falling, 11.0 + size * 5.0, faint + 0.15),
            1 => a.crow(x, falling, 15.0, (t * 8.0 + turn).sin(), i.is_multiple_of(2), mix(pal().bg, MOON, 0.35)),
            2..5 => leaf(a, x, falling, 10.0 + size * 5.0, turn, rgb(255, 138, 28).gamma_multiply(faint + 0.1)),
            _ => a.dot(x, rising, 1.4 + size * 1.8, rgb(130, 255, 170).gamma_multiply(faint)),
        },
        Theme::LegoGame => match i % 5 {
            0 => {
                let c = [RED, YELLOW, rgb(20, 104, 196), rgb(44, 148, 70)][i as usize / 5 % 4].gamma_multiply(faint + 0.1);
                a.turned(x, falling, 9.0 + size * 5.0, turn, &[(-1.0, -0.5), (1.0, -0.5), (1.0, 0.5), (-1.0, 0.5)], c);
                for s in [-0.5, 0.5] {
                    a.turned(x, falling, 9.0 + size * 5.0, turn, &[(s - 0.3, -0.75), (s + 0.3, -0.75), (s + 0.3, -0.5), (s - 0.3, -0.5)], c);
                }
            }
            _ => a.stud(x, falling, 3.0 + size * 3.0, t * 2.4 + turn, STUDS[i as usize % 4].gamma_multiply(faint + 0.15)),
        },
        _ => return false,
    }
    true
}

/// What hangs on the string along the top. Returns false for a theme without its own.
pub fn ornament(a: &Art, theme: Theme, i: u32, x: f32, y: f32, swing: f32, t: f32) -> bool {
    let n = i as usize;
    match theme {
        // They hang upside down, as they should.
        Theme::BatmanBegins => {
            let c = mix(pal().bg, AMBER, 0.55);
            a.line(&[(x, y), (x, y + 2.0)], 1.0, c);
            a.oval(x + swing * 8.0, y + 7.0, 3.6, 5.4, swing, c);
            a.dot(x + swing * 12.0, y + 12.6, 2.2, c);
            for s in [-1.0, 1.0] {
                a.poly(&[(x + swing * 12.0 + s * 2.0, y + 13.0), (x + swing * 12.0 + s * 2.2, y + 16.4), (x + swing * 12.0 + s * 0.4, y + 14.4)], c);
            }
        }
        Theme::PumpkinJack if i.is_multiple_of(2) => a.pumpkin(x + swing * 10.0, y + 13.0, 14.0, 0.5 + 0.5 * (t * 2.0 + i as f32).sin()),
        Theme::PumpkinJack => a.skull(x + swing * 10.0, y + 7.0, 10.0, 1.0),
        Theme::LegoGame => {
            let c = [RED, YELLOW, rgb(20, 104, 196), rgb(44, 148, 70)][n % 4];
            for s in [-1.0, 1.0] {
                a.rect(x + s * 4.4 - 2.6, y, 5.2, 3.0, 0.8, mix(c, WHITE, 0.15));
            }
            a.rect(x - 9.0, y + 2.4, 18.0, 9.6, 0.8, mix(c, BLACK, 0.25));
            a.rect(x - 9.0, y + 2.4, 17.2, 8.6, 0.8, c);
        }
        _ => return false,
    }
    true
}

/// The strip below the logo. Returns false for a theme without its own.
pub fn strip(a: &Art, w: f32, theme: Theme, hits: u32, t: f32) -> bool {
    let write = |x: f32, y: f32, align: Align2, size: f32, text: &str, c: Color32| {
        a.p.text(a.at(x, y), align, text, semibold(size * a.scale), c);
    };
    let bar = |x: f32, y: f32, w: f32, part: f32, back: Color32, c: Color32| {
        a.rect(x, y, w, 7.0, 3.5, back);
        if part > 0.02 {
            a.rect(x, y, w * part.min(1.0), 7.0, 3.5, c);
        }
    };
    match theme {
        Theme::BatmanBegins => {
            // The more presses, the more they are afraid.
            let fear = hits % 200;
            a.bat(13.0, 13.0, 26.0, (t * 3.0).sin() * 0.5, AMBER);
            let text = ["Calm", "Nervous", "Scared", "Terrified", "Running"][(fear / 40) as usize];
            write(32.0, 7.0, Align2::LEFT_CENTER, 11.0, &format!("Fear in the city: {text}"), rgb(244, 214, 170));
            bar(32.0, 15.0, w - 32.0, fear as f32 / 199.0, rgb(52, 38, 26), AMBER);
        }
        Theme::PumpkinJack => {
            a.pumpkin(13.0, 23.0, 25.0, 0.5 + 0.5 * (t * 4.0).sin());
            let found = hits / 12 % 21;
            write(32.0, 7.0, Align2::LEFT_CENTER, 11.0, &format!("Crow skulls: {found} of 20"), rgb(200, 240, 226));
            for i in 0..10 {
                a.skull(36.0 + i as f32 * (w - 42.0) / 9.0, 18.5, 9.0, if found >= (i + 1) * 2 { 1.0 } else { 0.22 });
            }
        }
        Theme::LegoGame => {
            // Every press is worth ten studs.
            let studs = hits * 10;
            a.stud(11.0, 13.0, 9.5, t * 1.8, STUDS[1]);
            write(26.0, 7.0, Align2::LEFT_CENTER, 11.5, &format!("{studs} studs"), WHITE);
            let hero = hits % 500;
            write(w, 7.0, Align2::RIGHT_CENTER, 10.5, if hero > 400 { "Nearly a legend" } else { "Hero meter" }, YELLOW);
            bar(26.0, 15.0, w - 26.0, hero as f32 / 499.0, rgb(20, 40, 74), YELLOW);
        }
        _ => return false,
    }
    true
}
