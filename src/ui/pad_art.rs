//! Drawings of all controllers. The outlines are in [`super::pad_shapes`].
//!
//! Positions are in halves of the controller's width, measured from its middle, y down.

mod compact;

use super::words::{tr};
use super::pad_shapes::{self as shapes, P, Sheet, plate, seam, sheet, zone};
use super::pad_view::{Skin, outline, rounded};
use super::theme::{mix, semibold};
use crate::layouts::{BoxArt, Key, Pad, box_art, gamecube_button, spot};
use crate::model::{Family, PadState, Stick, btn};
use crate::settings::Shape as Form;
use crate::stick::Outline;
use eframe::egui::*;
use std::f32::consts::{FRAC_PI_4, TAU};
use std::rc::Rc;

const RED: Color32 = Color32::from_rgb(222, 58, 62);
const GREEN: Color32 = Color32::from_rgb(20, 176, 142);
const YELLOW: Color32 = Color32::from_rgb(246, 200, 48);
const PURPLE: Color32 = Color32::from_rgb(122, 92, 200);
const BLUE: Color32 = Color32::from_rgb(62, 118, 226);
const GREY: Color32 = Color32::from_rgb(168, 174, 186);

/// Bottom, right, left and top button.
const XBOX_COLORS: [Color32; 4] =
    [Color32::from_rgb(108, 194, 74), Color32::from_rgb(238, 82, 70), Color32::from_rgb(70, 152, 240), Color32::from_rgb(245, 190, 50)];
const SONY_COLORS: [Color32; 4] =
    [Color32::from_rgb(124, 178, 232), Color32::from_rgb(243, 112, 108), Color32::from_rgb(218, 148, 194), Color32::from_rgb(72, 209, 178)];
const SNES_COLORS: [Color32; 4] = [YELLOW, RED, GREEN, BLUE];

const FACE: [(u8, f32, f32); 4] = [(btn::SOUTH, 0.0, 1.0), (btn::EAST, 1.0, 0.0), (btn::WEST, -1.0, 0.0), (btn::NORTH, 0.0, -1.0)];
const ARMS: [(u8, f32, f32); 4] = [(btn::UP, 0.0, -1.0), (btn::DOWN, 0.0, 1.0), (btn::LEFT, -1.0, 0.0), (btn::RIGHT, 1.0, 0.0)];
const XBOX_LETTERS: [Sign; 4] = [Sign::Text("A"), Sign::Text("B"), Sign::Text("X"), Sign::Text("Y")];
const NINTENDO_LETTERS: [Sign; 4] = [Sign::Text("B"), Sign::Text("A"), Sign::Text("Y"), Sign::Text("X")];
const SONY_SIGNS: [Sign; 4] = [Sign::Cross, Sign::Circle, Sign::Square, Sign::Triangle];

/// Where the main parts of a controller with two sticks are. The turning picture for the gyroscope
/// uses them too.
pub struct Twin {
    pub body: &'static [P],
    pub sticks: [(f32, f32); 2],
    /// Radius of the hole and of the cap.
    pub well: f32,
    pub cap: f32,
    pub dpad: (f32, f32),
    pub face: (f32, f32),
    /// From the middle of the four buttons to each of them.
    pub gap: (f32, f32),
    pub button: f32,
    pub touchpad: Option<&'static [(f32, f32)]>,
}

const DUALSENSE_PAD: &[(f32, f32)] = &[(-0.385, -0.685), (0.385, -0.685), (0.345, -0.430), (0.270, -0.335), (-0.270, -0.335), (-0.345, -0.430)];
const DUALSHOCK_PAD: &[(f32, f32)] = &[(-0.340, -0.645), (0.340, -0.645), (0.340, -0.320), (-0.340, -0.320)];

const XBOX: Twin = Twin {
    body: shapes::XBOX, sticks: [(-0.505, -0.420), (0.260, -0.160)], well: 0.148, cap: 0.110, dpad: (-0.262, -0.145),
    face: (0.500, -0.415), gap: (0.128, 0.125), button: 0.069, touchpad: None,
};
const XBOX_360: Twin = Twin {
    body: shapes::XBOX_360, sticks: [(-0.523, -0.356), (0.253, -0.125)], well: 0.141, cap: 0.106, dpad: (-0.277, -0.115),
    face: (0.528, -0.392), gap: (0.146, 0.118), button: 0.060, touchpad: None,
};
const ELITE: Twin = Twin {
    body: shapes::ELITE, sticks: [(-0.560, -0.300), (0.300, 0.070)], well: 0.158, cap: 0.122, dpad: (-0.295, 0.080),
    face: (0.560, -0.285), gap: (0.140, 0.138), button: 0.074, touchpad: None,
};
const DUALSENSE: Twin = Twin {
    body: shapes::DUALSENSE, sticks: [(-0.320, -0.150), (0.320, -0.150)], well: 0.142, cap: 0.115, dpad: (-0.610, -0.400),
    face: (0.632, -0.400), gap: (0.142, 0.135), button: 0.065, touchpad: Some(DUALSENSE_PAD),
};
const DUALSHOCK_4: Twin = Twin {
    body: shapes::DUALSHOCK_4, sticks: [(-0.325, -0.125), (0.325, -0.125)], well: 0.165, cap: 0.112, dpad: (-0.615, -0.400),
    face: (0.630, -0.395), gap: (0.145, 0.145), button: 0.062, touchpad: Some(DUALSHOCK_PAD),
};
const DUALSHOCK_3: Twin = Twin {
    body: shapes::DUALSHOCK_3, sticks: [(-0.308, 0.110), (0.308, 0.110)], well: 0.185, cap: 0.140, dpad: (-0.610, -0.260),
    face: (0.593, -0.265), gap: (0.158, 0.142), button: 0.068, touchpad: None,
};
const SWITCH_PRO: Twin = Twin {
    body: shapes::SWITCH_PRO, sticks: [(-0.595, -0.320), (0.320, -0.020)], well: 0.165, cap: 0.128, dpad: (-0.320, -0.020),
    face: (0.585, -0.320), gap: (0.170, 0.143), button: 0.075, touchpad: None,
};
const STEAM_DECK: Twin = Twin {
    body: shapes::STEAM_DECK, sticks: [(-0.690, -0.235), (0.690, -0.235)], well: 0.085, cap: 0.064, dpad: (-0.868, -0.235),
    face: (0.872, -0.235), gap: (0.056, 0.056), button: 0.031, touchpad: None,
};
const STEAM_2: Twin = Twin {
    body: shapes::STEAM_2, sticks: [(-0.285, -0.400), (0.285, -0.400)], well: 0.130, cap: 0.102, dpad: (-0.597, -0.425),
    face: (0.592, -0.430), gap: (0.110, 0.105), button: 0.056, touchpad: None,
};
const F310: Twin = Twin {
    body: shapes::F310, sticks: [(-0.310, 0.159), (0.310, 0.159)], well: 0.200, cap: 0.150, dpad: (-0.598, -0.185),
    face: (0.614, -0.206), gap: (0.156, 0.154), button: 0.074, touchpad: None,
};
const ULTIMATE_2C: Twin = Twin {
    body: shapes::ULTIMATE_2C, sticks: [(-0.625, -0.183), (0.312, 0.160)], well: 0.160, cap: 0.125, dpad: (-0.312, 0.160),
    face: (0.606, -0.196), gap: (0.152, 0.148), button: 0.073, touchpad: None,
};
const VADER_5: Twin = Twin {
    body: shapes::VADER_5, sticks: [(-0.525, -0.385), (0.255, -0.090)], well: 0.152, cap: 0.112, dpad: (-0.270, -0.115),
    face: (0.511, -0.382), gap: (0.132, 0.121), button: 0.066, touchpad: None,
};
const SN30_PRO: Twin = Twin {
    body: shapes::SN30_PRO, sticks: [(-0.288, 0.180), (0.288, 0.180)], well: 0.165, cap: 0.125, dpad: (-0.585, -0.085),
    face: (0.590, -0.083), gap: (0.187, 0.147), button: 0.075, touchpad: None,
};

/// Main parts for the turning picture. Controllers with a gyroscope and other shapes get the Xbox body.
pub fn twin(shape: Form) -> &'static Twin {
    match shape {
        Form::Xbox360 => &XBOX_360,
        Form::XboxElite2 => &ELITE,
        Form::DualSense | Form::DualSenseEdge => &DUALSENSE,
        Form::DualShock4 => &DUALSHOCK_4,
        Form::DualShock3 => &DUALSHOCK_3,
        Form::SwitchPro => &SWITCH_PRO,
        Form::SteamDeck => &STEAM_DECK,
        Form::SteamController2 => &STEAM_2,
        Form::LogitechF310 => &F310,
        Form::Ultimate2C => &ULTIMATE_2C,
        Form::Vader5Pro => &VADER_5,
        Form::Sn30Pro => &SN30_PRO,
        _ => &XBOX,
    }
}

/// How far shoulder buttons and triggers stand above the body.
const BUMPER: f32 = 0.034;
const TRIGGER: f32 = 0.112;

/// The space a drawing needs, including triggers and back buttons.
pub fn extent(shape: Form) -> Rect {
    let r = |x: f32, top: f32, bottom: f32| Rect::from_min_max(pos2(-x, top), pos2(x, bottom));
    let of = |body: &'static [P], above: f32, below: f32| {
        let b = sheet(body, true, 1.0).bounds;
        r(1.015, b.top() - above, b.bottom() + below)
    };
    if let Some([half, top, bottom]) = compact::space(shape) {
        return r(half, top, bottom);
    }
    match shape {
        Form::GameCube | Form::GcUltimate => of(shapes::GAMECUBE, 0.045, 0.015),
        Form::N64 => of(shapes::N64, 0.015, 0.015),
        Form::Snes => of(shapes::SNES, 0.045, 0.015),
        Form::MegaDrive => of(shapes::MEGA_DRIVE, 0.045, 0.015),
        Form::SteamController => of(shapes::STEAM, 0.10, 0.015),
        Form::SteamDeck => of(shapes::STEAM_DECK, 0.09, 0.015),
        Form::Nes => r(1.015, -0.445, 0.445),
        Form::JoyCons => r(1.03, -1.09, 1.015),
        Form::Wheel => r(1.03, -0.80, 0.80),
        Form::FlightStick => r(1.10, -1.06, 0.96),
        Form::Fightstick => r(1.015, -0.60, 0.60),
        Form::Leverless => r(1.015, -0.475, 0.475),
        Form::Frame1 | Form::Plateau => box_art(shape).map_or(r(1.0, -0.5, 0.5), |a| r(1.015, -a.half_height - 0.01, a.half_height + 0.01)),
        Form::Cubstraption => r(1.015, -0.53, 0.505),
        _ => of(twin(shape).body, TRIGGER - 0.02, 0.015),
    }
}

/// What a button has on it.
#[derive(Clone, Copy)]
enum Sign<'a> {
    None,
    Text(&'a str),
    /// A triangle that points in this direction.
    Arrow(f32, f32),
    Cross,
    Circle,
    Square,
    Triangle,
    /// Three lines.
    Menu,
    /// Two windows.
    View,
    Home,
    Plus,
    Minus,
}

pub struct Canvas<'a> {
    pub p: &'a Painter,
    pub skin: &'a Skin,
    pub center: Pos2,
    pub scale: f32,
    /// Top and bottom of the body, between which its color changes.
    pub span: [f32; 2],
}

impl Canvas<'_> {
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.center + vec2(x, y) * self.scale
    }

    fn all(&self, points: &[Pos2]) -> Vec<Pos2> {
        points.iter().map(|p| self.at(p.x, p.y)).collect()
    }

    fn stroke(&self, on: bool) -> Stroke {
        let s = self.skin;
        Stroke::new(s.width * 0.72, if on { s.on_line } else { s.part_line })
    }

    fn own(&self, c: Color32) -> Option<Color32> {
        self.skin.real_colors.then(|| self.skin.keep(c))
    }

    /// The color of the body, darker below 0 and lighter above it. `None` if only lines are drawn.
    fn tone(&self, t: f32) -> Option<[Color32; 2]> {
        let k = self.skin;
        k.body.map(|b| b.map(|c| if t < 0.0 { mix(c, k.part, -t) } else { mix(c, k.line, t) }))
    }

    /// One color of the body, for parts too small for a gradient.
    fn flat_tone(&self, t: f32) -> Color32 {
        self.tone(t).map_or(self.skin.part, |c| mix(c[0], c[1], 0.5))
    }

    fn strips(&self, s: &Sheet, map: impl Fn(Pos2) -> Pos2, colors: [Color32; 2]) {
        let mut mesh = epaint::Mesh::default();
        let [top, bottom] = self.span;
        let shade = |y: f32| mix(colors[0], colors[1], ((y - top) / (bottom - top).max(1e-3)).clamp(0.0, 1.0));
        for q in &s.strips {
            let n = mesh.vertices.len() as u32;
            for p in q {
                mesh.colored_vertex(map(*p), shade(p.y));
            }
            mesh.add_triangle(n, n + 1, n + 2);
            mesh.add_triangle(n, n + 2, n + 3);
        }
        self.p.add(Shape::mesh(mesh));
    }

    fn edges(&self, s: &Sheet, map: impl Fn(Pos2) -> Pos2, stroke: Stroke) {
        for l in &s.lines {
            let v: Vec<Pos2> = l.iter().map(|p| map(*p)).collect();
            self.p.add(if s.closed { Shape::closed_line(v, stroke) } else { Shape::line(v, stroke) });
        }
    }

    fn body(&self, s: &Sheet) {
        let map = |p: Pos2| self.at(p.x, p.y);
        if let Some(c) = self.skin.body {
            self.strips(s, map, c);
        }
        self.edges(s, map, Stroke::new(self.skin.width, self.skin.line));
    }

    /// A part of the body in another shade, such as rubber grips.
    fn area(&self, body: &Rc<Sheet>, region: &'static [P], half: bool, side: f32, tone: f32) {
        let z = zone(body, region, half, side);
        let map = |p: Pos2| self.at(p.x, p.y);
        if let Some(c) = self.tone(tone) {
            self.strips(&z, map, c);
        }
        self.edges(&z, map, self.gap());
        // The part may end at the edge of the body, whose line has to stay bright.
        self.edges(body, map, Stroke::new(self.skin.width, self.skin.line));
    }

    fn gap(&self) -> Stroke {
        let k = self.skin;
        Stroke::new(k.width * 0.62, k.body.map_or(k.line, |b| mix(mix(b[0], b[1], 0.5), k.line, 0.42)))
    }

    /// A gap between two parts of the shell, on both sides.
    fn seams(&self, points: &[P]) {
        for side in [-1.0, 1.0] {
            self.p.add(Shape::line(self.all(&seam(points, side)), self.gap()));
        }
    }

    /// Color of a shoulder button, from released to fully pulled.
    fn pulled(&self, value: f32, own: Option<Color32>) -> (Color32, Stroke) {
        let k = self.skin;
        let idle = self.flat_tone(-0.30);
        let color = match own {
            Some(c) => mix(mix(idle, c, 0.6), Color32::WHITE, value * 0.45),
            None => mix(idle, k.on, value),
        };
        (color, Stroke::new(k.width * 0.8, if value > 0.004 { k.on_line } else { k.line }))
    }

    /// A shoulder button that is a part of the front.
    fn piece(&self, body: &Rc<Sheet>, region: &'static [P], side: f32, value: f32, own: Option<Color32>) {
        let z = zone(body, region, false, side);
        let map = |p: Pos2| self.at(p.x, p.y);
        let (fill, line) = self.pulled(value.clamp(0.0, 1.0), own);
        if self.skin.body.is_some() || value > 0.004 {
            self.strips(&z, map, [fill; 2]);
        }
        self.edges(&z, map, line);
        self.edges(body, map, Stroke::new(self.skin.width, self.skin.line));
    }

    /// A shoulder button or trigger that looks out from behind the upper edge of the body, between
    /// two heights. A trigger fills up as it is pulled.
    fn lobe(&self, body: &Sheet, side: f32, range: [f32; 2], heights: [f32; 2], value: f32, own: Option<Color32>) {
        let n = 44;
        let [low, high] = heights;
        let points: Vec<(f32, f32, f32)> = (0..=n)
            .map(|i| {
                // Closer together at both round ends.
                let t = (1.0 - (i as f32 / n as f32 * std::f32::consts::PI).cos()) / 2.0;
                let x = side * lerp(range[0]..=range[1], t);
                let round = (1.0 - (2.0 * t - 1.0).abs().powf(3.2)).max(0.0).powf(1.0 / 2.4);
                (x, body.top_at(x), high * round)
            })
            .collect();
        let k = self.skin;
        let strip = |level: f32, color: Color32| {
            let mut mesh = epaint::Mesh::default();
            for (i, (x, y, lift)) in points.iter().enumerate() {
                mesh.colored_vertex(self.at(*x, y - lift.min(level)), color);
                mesh.colored_vertex(self.at(*x, y + 0.03), color);
                if i > 0 {
                    let n = i as u32 * 2;
                    mesh.add_triangle(n - 2, n - 1, n);
                    mesh.add_triangle(n - 1, n, n + 1);
                }
            }
            self.p.add(Shape::mesh(mesh));
        };
        let value = value.clamp(0.0, 1.0);
        let (full, line) = self.pulled(1.0, own);
        let (idle, idle_line) = self.pulled(0.0, own);
        if k.body.is_some() {
            strip(high, idle);
        }
        if value > 0.004 {
            strip(lerp(low..=high, value), full);
        }
        let edge = points.iter().map(|(x, y, lift)| self.at(*x, y - lift)).collect();
        self.p.add(Shape::line(edge, if value > 0.004 { line } else { idle_line }));
    }

    /// Shoulder buttons and triggers of most controllers, drawn before the body.
    fn shoulders(&self, body: &Sheet, s: &PadState, bumper: [f32; 2], trigger: [f32; 2]) {
        for (side, value, b2, b1) in [(-1.0, s.lt, btn::L2, btn::L1), (1.0, s.rt, btn::R2, btn::R1)] {
            let value = if value > 0.0 { value } else { f32::from(s.pressed(b2)) };
            self.lobe(body, side, trigger, [BUMPER, TRIGGER], value, None);
            self.lobe(body, side, bumper, [0.0, BUMPER], f32::from(s.pressed(b1)), None);
        }
    }

    /// Triggers behind shoulder buttons that belong to the front.
    fn triggers(&self, body: &Sheet, s: &PadState, range: [f32; 2], height: f32) {
        for (side, value, b2) in [(-1.0, s.lt, btn::L2), (1.0, s.rt, btn::R2)] {
            let value = if value > 0.0 { value } else { f32::from(s.pressed(b2)) };
            self.lobe(body, side, range, [0.0, height], value, None);
        }
    }

    /// Fill, line and ink of a button with an optional color of its own.
    fn button_colors(&self, on: bool, own: Option<Color32>) -> (Color32, Stroke, Color32) {
        let k = self.skin;
        match (on, own) {
            (true, Some(c)) => (mix(c, Color32::WHITE, 0.30), Stroke::new(k.width, Color32::WHITE), Color32::BLACK),
            (true, None) => (k.on, self.stroke(true), k.on_ink),
            (false, Some(c)) => (mix(k.part, c, 0.42), self.stroke(false), mix(c, Color32::WHITE, 0.55)),
            (false, None) => (k.part, self.stroke(false), k.ink),
        }
    }

    fn sign(&self, c: Pos2, r: f32, sign: Sign, ink: Color32) {
        let line = Stroke::new((r * 0.13).clamp(1.0, 5.0), ink);
        let e = r * 0.42;
        match sign {
            Sign::None => {}
            Sign::Text(t) => {
                let size = r * match t.chars().count() {
                    0 => return,
                    1 => 1.10,
                    2 => 0.80,
                    _ => 0.60,
                };
                self.p.text(c, Align2::CENTER_CENTER, tr(t), semibold(size.max(1.0)), ink);
            }
            Sign::Arrow(x, y) => {
                let at = |along: f32, across: f32| c + vec2(x * along - y * across, y * along + x * across) * r;
                self.p.add(Shape::convex_polygon(vec![at(0.46, 0.0), at(-0.28, 0.44), at(-0.28, -0.44)], ink, Stroke::NONE));
            }
            Sign::Cross => {
                self.p.line_segment([c + vec2(-e, -e), c + vec2(e, e)], line);
                self.p.line_segment([c + vec2(-e, e), c + vec2(e, -e)], line);
            }
            Sign::Circle => {
                self.p.circle_stroke(c, e * 1.15, line);
            }
            Sign::Square => {
                self.p.rect_stroke(Rect::from_center_size(c, Vec2::splat(e * 2.0)), 0, line, StrokeKind::Middle);
            }
            Sign::Triangle => {
                let t = [vec2(0.0, -e * 1.2), vec2(e * 1.15, e * 0.8), vec2(-e * 1.15, e * 0.8)].map(|v| c + v);
                self.p.add(Shape::closed_line(t.to_vec(), line));
            }
            Sign::Menu => {
                for y in [-0.8, 0.0, 0.8] {
                    self.p.line_segment([c + vec2(-e, y * e * 0.9), c + vec2(e, y * e * 0.9)], line);
                }
            }
            Sign::View => {
                for d in [-0.28, 0.28] {
                    self.p.rect_stroke(Rect::from_center_size(c + Vec2::splat(d * e), Vec2::splat(e * 1.25)), 0, line, StrokeKind::Middle);
                }
            }
            Sign::Home => {
                let t = [(-1.1, 0.0), (0.0, -1.0), (1.1, 0.0)].map(|(x, y)| c + vec2(x, y) * e);
                self.p.add(Shape::line(t.to_vec(), line));
                let t = [(-0.75, -0.1), (-0.75, 0.9), (0.75, 0.9), (0.75, -0.1)].map(|(x, y)| c + vec2(x, y) * e);
                self.p.add(Shape::line(t.to_vec(), line));
            }
            Sign::Plus | Sign::Minus => {
                let line = Stroke::new(line.width * 1.3, ink);
                self.p.line_segment([c - vec2(e, 0.0), c + vec2(e, 0.0)], line);
                if matches!(sign, Sign::Plus) {
                    self.p.line_segment([c - vec2(0.0, e), c + vec2(0.0, e)], line);
                }
            }
        }
    }

    /// The recess around a button.
    fn socket(&self, x: f32, y: f32, r: f32, tone: f32) {
        if let Some(c) = self.tone(tone) {
            self.p.circle_filled(self.at(x, y), r * self.scale, mix(c[0], c[1], 0.5));
        }
    }

    fn round(&self, x: f32, y: f32, r: f32, on: bool, own: Option<Color32>, sign: Sign) {
        let (fill, line, ink) = self.button_colors(on, own);
        let c = self.at(x, y);
        self.socket(x, y, r * 1.14, -0.45);
        self.p.circle(c, r * self.scale, fill, line);
        self.sign(c, r * self.scale, sign, ink);
    }

    fn pill(&self, x: f32, y: f32, w: f32, h: f32, on: bool, sign: Sign) {
        let r = Rect::from_center_size(self.at(x, y), vec2(w, h) * self.scale);
        let (fill, line, ink) = self.button_colors(on, None);
        self.p.rect(r, (h.min(w) * 0.5 * self.scale) as u8, fill, line, StrokeKind::Inside);
        self.sign(r.center(), h.max(w) * 0.5 * self.scale, sign, ink);
    }

    /// A pill turned by `angle` degrees.
    #[allow(clippy::too_many_arguments)]
    fn slanted(&self, x: f32, y: f32, w: f32, h: f32, angle: f32, on: bool, own: Option<Color32>) {
        let (sin, cos) = angle.to_radians().sin_cos();
        let (a, b) = (vec2(cos, sin), vec2(-sin, cos));
        let (long, r) = ((w - h) / 2.0, h / 2.0);
        let points = (0..32)
            .map(|i| {
                let t = (i as f32 + 0.5) / 32.0 * TAU;
                let side = if t.cos() >= 0.0 { long } else { -long };
                let v = a * (side + r * t.cos()) + b * (r * t.sin());
                self.at(x + v.x, y + v.y)
            })
            .collect();
        let (fill, line, _) = self.button_colors(on, own);
        self.p.add(Shape::convex_polygon(points, fill, line));
    }

    /// A bent button around another one, from one angle to another in degrees. 0 is right, 90 is up.
    #[allow(clippy::too_many_arguments)]
    fn bent(&self, x: f32, y: f32, r: f32, angles: [f32; 2], width: f32, on: bool, own: Option<Color32>, text: &str) {
        let (fill, line, ink) = self.button_colors(on, own);
        let at = |a: f32| self.at(x + r * a.to_radians().cos(), y - r * a.to_radians().sin());
        let points: Vec<Pos2> = (0..=14).map(|i| at(lerp(angles[0]..=angles[1], i as f32 / 14.0))).collect();
        let w = width * self.scale;
        for (w, c) in [(w * 1.16, self.flat_tone(-0.45)), (w + line.width * 2.0, line.color), (w, fill)] {
            self.p.add(Shape::line(points.clone(), Stroke::new(w, c)));
            for end in [points[0], points[points.len() - 1]] {
                self.p.circle_filled(end, w / 2.0, c);
            }
        }
        self.sign(at((angles[0] + angles[1]) / 2.0), w * 0.55, Sign::Text(text), ink);
    }

    /// A thumb stick in a round hole.
    fn stick(&self, (x, y): (f32, f32), well: f32, cap: f32, s: Stick, down: bool, path: Option<&Outline>) {
        let (c, k, u) = (self.at(x, y), self.skin, self.scale);
        self.socket(x, y, well * 1.16, -0.35);
        self.p.circle(c, well * u, k.part, self.stroke(false));
        let at = c + vec2(s.x, -s.y) * cap * u * 0.44;
        self.cap(at, cap * u, k.cap, down, s.magnitude() > 0.1);
        if let Some(o) = path {
            outline(self.p, c, well * u, o, Stroke::new(k.width, k.on));
        }
    }

    /// The part of a stick that the thumb touches: a rough rim around a hollow.
    fn cap(&self, at: Pos2, r: f32, color: Color32, down: bool, moved: bool) {
        let k = self.skin;
        let fill = if down { k.on } else { color };
        let line = if moved || down { k.on_line } else { k.part_line };
        self.p.circle(at, r, fill, Stroke::new(k.width * 0.9, line));
        if r > 14.0 {
            let tick = Stroke::new((r * 0.035).max(0.8), mix(fill, k.part, 0.55));
            for i in 0..40 {
                let d = Vec2::angled(i as f32 / 40.0 * TAU);
                self.p.line_segment([at + d * r * 0.83, at + d * r * 0.95], tick);
            }
        }
        let hollow = mix(fill, k.part, if down { 0.15 } else { 0.38 });
        self.p.circle(at, r * 0.74, hollow, Stroke::new(k.width * 0.6, if down { k.on_line } else { k.part_line }));
    }

    /// A stick in an eight-sided gate.
    #[allow(clippy::too_many_arguments)]
    fn gated(&self, x: f32, y: f32, gate: f32, cap: f32, s: Stick, own: Option<Color32>, sign: Sign, path: Option<&Outline>) {
        let (k, u) = (self.skin, self.scale);
        let hole = (0..8)
            .map(|i| f32::from(i as u8) * FRAC_PI_4)
            .map(|a| self.at(x + gate * a.cos(), y + gate * a.sin()))
            .collect();
        self.p.add(Shape::convex_polygon(hole, k.part, self.stroke(false)));
        let c = self.at(x, y);
        let at = c + vec2(s.x, -s.y) * (gate - cap * 0.62) * 0.55 * u;
        let r = cap * u;
        let active = s.magnitude() > 0.1;
        let fill = own.map_or(k.cap, |c| mix(k.part, c, 0.75));
        self.p.circle(at, r, fill, Stroke::new(k.width * 0.9, if active { k.on_line } else { k.part_line }));
        let ring = Stroke::new(k.width * 0.55, mix(fill, k.part, 0.55));
        match sign {
            // The large sticks have rings, the C-stick has its letter.
            Sign::None => [0.76, 0.52, 0.28].iter().for_each(|q| {
                self.p.circle_stroke(at, r * q, ring);
            }),
            _ => {
                self.p.circle_stroke(at, r * 0.78, ring);
                self.sign(at, r * 0.85, sign, if own.is_some() { mix(fill, Color32::BLACK, 0.55) } else { k.ink });
            }
        }
        if let Some(o) = path {
            outline(self.p, c, gate * u, o, Stroke::new(k.width, k.on));
        }
    }

    /// Four buttons in a diamond.
    fn face(&self, t: &Twin, s: &PadState, signs: [Sign; 4], colors: [Color32; 4]) {
        for (i, (b, dx, dy)) in FACE.into_iter().enumerate() {
            self.round(t.face.0 + dx * t.gap.0, t.face.1 + dy * t.gap.1, t.button, s.pressed(b), self.own(colors[i]), signs[i]);
        }
    }

    /// A cross in one piece. `long` is the length of an arm, `w` half of its width.
    fn cross(&self, (x, y): (f32, f32), long: f32, w: f32, s: &PadState, marks: bool) {
        let (k, u) = (self.skin, self.scale);
        let r = (w * 0.34 * u) as u8;
        for size in [vec2(long, w), vec2(w, long)] {
            self.p.rect_filled(Rect::from_center_size(self.at(x, y), size * 2.0 * u), r, k.cap);
        }
        for (b, dx, dy) in ARMS {
            if s.pressed(b) {
                let c = self.at(x + dx * (long + w) / 2.0, y + dy * (long + w) / 2.0);
                let size = if dx == 0.0 { vec2(w * 2.0, long - w) } else { vec2(long - w, w * 2.0) };
                let ends = CornerRadius {
                    nw: if dx < 0.0 || dy < 0.0 { r } else { 0 },
                    ne: if dx > 0.0 || dy < 0.0 { r } else { 0 },
                    sw: if dx < 0.0 || dy > 0.0 { r } else { 0 },
                    se: if dx > 0.0 || dy > 0.0 { r } else { 0 },
                };
                self.p.rect_filled(Rect::from_center_size(c, size * u), ends, k.on);
            }
        }
        // The outline goes around all four arms, with round outer corners.
        let q = w * 0.34;
        let mut edge = Vec::new();
        for (dx, dy) in [(0.0f32, -1.0f32), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
            let turn = |along: f32, across: f32| self.at(x + dx * along - dy * across, y + dy * along + dx * across);
            edge.extend([turn(w, -w), turn(long - q, -w), turn(long - q * 0.3, -w + q * 0.3), turn(long, -w + q)]);
            edge.extend([turn(long, w - q), turn(long - q * 0.3, w - q * 0.3), turn(long - q, w)]);
        }
        self.p.add(Shape::closed_line(edge, self.stroke(false)));
        self.p.circle(self.at(x, y), w * 0.52 * u, mix(k.cap, k.part, 0.35), Stroke::NONE);
        if marks {
            for (b, dx, dy) in ARMS {
                let ink = if s.pressed(b) { k.on_ink } else { mix(k.cap, k.part, 0.6) };
                self.sign(self.at(x + dx * long * 0.70, y + dy * long * 0.70), w * 0.85 * u, Sign::Arrow(dx, dy), ink);
            }
        }
    }

    /// Four separate buttons that point to the middle, as on PlayStation controllers.
    fn split_dpad(&self, (x, y): (f32, f32), reach: f32, w: f32, s: &PadState) {
        for (b, dx, dy) in ARMS {
            let on = s.pressed(b);
            let tip = reach * 0.22;
            let corners = [(tip, 0.0), (tip + w * 0.95, -w), (reach, -w), (reach, w), (tip + w * 0.95, w)];
            let corners = corners.map(|(along, across)| (x + dx * along - dy * across, y + dy * along + dx * across));
            let (fill, line, ink) = self.button_colors(on, None);
            self.p.add(Shape::convex_polygon(self.all(&rounded(&corners, w * 0.30)), fill, line));
            let ink = if on { ink } else { mix(ink, fill, 0.55) };
            self.sign(self.at(x + dx * reach * 0.76, y + dy * reach * 0.76), w * 0.62 * self.scale, Sign::Arrow(dx, dy), ink);
        }
    }

    /// The touchpad with the fingers on it.
    fn touchpad(&self, corners: &[(f32, f32)], r: f32, s: &PadState) {
        let (fill, line, _) = self.button_colors(s.pressed(btn::TOUCHPAD), None);
        self.p.add(Shape::convex_polygon(self.all(&rounded(corners, r)), fill, line));
        let area = Rect::from_points(&corners.iter().map(|c| pos2(c.0, c.1)).collect::<Vec<_>>()).shrink(0.04);
        for (x, y) in s.touch.iter().flatten().flatten() {
            // Some touchpads get narrower towards the player.
            let narrow = if corners.len() > 4 { 1.0 - 0.28 * y } else { 1.0 };
            let at = self.at(area.center().x + (x - 0.5) * area.width() * narrow, lerp(area.y_range(), *y));
            self.p.circle_filled(at, 0.022 * self.scale, self.skin.on_line);
        }
    }

    /// A flat pad without a click of its own.
    fn trackpad(&self, corners: &[(f32, f32)], on: bool) {
        let (fill, line, _) = self.button_colors(on, None);
        self.p.add(Shape::convex_polygon(self.all(&rounded(corners, 0.035)), fill, line));
    }

    /// Small dots or slots, such as the holes of a speaker.
    fn dots(&self, points: impl IntoIterator<Item = (f32, f32)>, r: f32) {
        let c = if self.skin.body.is_some() { self.flat_tone(-0.75) } else { self.skin.part_line };
        for (x, y) in points {
            self.p.circle_filled(self.at(x, y), (r * self.scale).max(0.6), c);
        }
    }

    /// A flat case with rounded corners.
    fn case(&self, x: [f32; 2], y: [f32; 2], corner: f32, tone: f32) {
        let half = vec2(x[1] - x[0], y[1] - y[0]) / 2.0;
        let edge = plate(pos2(x[0] + half.x, y[0] + half.y), half, corner);
        let fill = if self.skin.body.is_some() { self.flat_tone(tone) } else { Color32::TRANSPARENT };
        self.p.add(Shape::convex_polygon(self.all(&edge), fill, Stroke::new(self.skin.width, self.skin.line)));
    }

    fn screw(&self, x: f32, y: f32) {
        let (c, r) = (self.at(x, y), 0.016 * self.scale);
        self.p.circle(c, r, self.flat_tone(-0.6), self.gap());
        self.p.line_segment([c - vec2(r, r) * 0.5, c + vec2(r, r) * 0.5], self.gap());
    }

    fn guide(&self, x: f32, y: f32, r: f32, on: bool) {
        self.round(x, y, r, on, None, Sign::None);
        let (_, _, ink) = self.button_colors(on, None);
        self.p.circle_stroke(self.at(x, y), r * 0.62 * self.scale, Stroke::new((r * 0.12 * self.scale).max(1.0), ink));
    }
}

// Parts of the bodies. A region may reach beyond the body, because only the part on it is drawn.
const XBOX_BUMPER: &[P] = &[(318, -684), (450, -664), (560, -619), (645, -572), (760, -640), (620, -850), (318, -850)];
const XBOX_FRONT: &[P] = &[(0, -498), (70, -503), (120, -530), (165, -575), (225, -620), (318, -668), (318, -850), (0, -850)];
const XBOX_SEAM: &[P] = &[(0, 115), (380, 115), (460, 140), (520, 210), (600, 320), (700, 470), (790, 600), (815, 658)];
const ELITE_BUMPER: &[P] = &[(300, -630), (420, -642), (550, -610), (650, -550), (712, -500), (800, -620), (620, -850), (300, -850)];
const ELITE_FRONT: &[P] = &[(0, -400), (75, -405), (130, -440), (175, -500), (225, -560), (300, -612), (300, -850), (0, -850)];
const ELITE_GRIP: &[P] = &[(878, -240), (850, -110), (770, 60), (680, 185), (570, 310), (440, 432), (440, 1000), (1200, 1000), (1200, -240)];
const X360_SEAM: &[P] = &[(0, 126), (200, 140), (360, 185), (520, 290), (660, 430), (780, 580), (838, 686)];
const DUALSENSE_MIDDLE: &[P] = &[
    (0, -900), (405, -900), (408, -655), (385, -450), (400, -360), (470, -250), (560, -130), (650, 50), (730, 250), (800, 500), (850, 640),
    (850, 900), (0, 900),
];
const DUALSHOCK_4_GRIP: &[P] = &[(600, 440), (720, 400), (860, 360), (1010, 335), (1200, 335), (1200, 900), (500, 900), (500, 440)];
const DUALSHOCK_3_L1: &[P] = &[(396, -480), (490, -528), (580, -538), (680, -524), (756, -492), (900, -520), (760, -800), (350, -800)];
const SWITCH_GRIP: &[P] = &[(925, -250), (800, -50), (660, 150), (560, 280), (515, 306), (440, 420), (500, 900), (1200, 900), (1200, -250)];
const DECK_GRIP: &[P] = &[(1100, -170), (885, -160), (880, 20), (820, 160), (720, 260), (640, 300), (640, 500), (1100, 500)];
const VADER_BUMPER: &[P] = &[(345, -655), (500, -632), (600, -588), (685, -520), (800, -600), (600, -850), (330, -850)];
const VADER_TRIM: &[P] = &[(0, 224), (380, 224), (450, 233), (512, 263), (579, 331), (661, 445), (741, 574), (782, 632)];
const SN30_BUMPER: &[P] = &[(362, -398), (580, -404), (700, -378), (805, -330), (900, -400), (700, -600), (355, -600)];
const SN30_RIM: &[P] = &[(0, -350), (400, -355), (600, -365), (760, -310), (880, -190), (930, -40), (920, 90), (850, 220), (740, 320), (600, 365), (430, 350), (0, 275)];
const GAMECUBE_L: &[P] = &[(495, -660), (560, -648), (640, -612), (740, -566), (822, -522), (950, -600), (700, -850), (495, -850)];
const GAMECUBE_POD: &[P] = &[(560, -610), (470, -565), (385, -500), (318, -425), (270, -330), (247, -235), (243, -150), (222, -88)];
const GAMECUBE_GRIP: &[P] = &[(958, -255), (935, -110), (875, -10), (785, 62), (690, 112), (622, 185)];
const GAMECUBE_LOW: &[P] = &[(207, -50), (330, -62), (430, -40), (520, 30), (570, 120), (580, 215)];
const N64_L: &[P] = &[(405, -745), (560, -722), (690, -696), (800, -646), (840, -610), (930, -720), (800, -850), (405, -850)];
const N64_GRIP: &[P] = &[(952, -260), (905, -125), (800, -42), (700, -10), (590, 58)];
const SNES_L: &[P] = &[(346, -352), (500, -356), (640, -340), (782, -300), (900, -330), (760, -500), (346, -500)];
const MEGA_MODE: &[P] = &[(560, -470), (640, -440), (720, -402), (780, -360), (900, -420), (700, -600), (540, -600)];
const JOY_L: &[P] = &[(-345, -950), (-480, -952), (-600, -948), (-710, -925), (-810, -880), (-900, -805), (-960, -715), (-1100, -800), (-800, -1100), (-345, -1100)];

impl Canvas<'_> {
    fn xbox(&self, s: &PadState, family: Family, paths: [Option<&Outline>; 2]) {
        let t = &XBOX;
        let body = sheet(t.body, true, 1.0);
        self.triggers(&body, s, [0.345, 0.615], 0.085);
        self.body(&body);
        self.area(&body, XBOX_FRONT, true, 1.0, -0.38);
        for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
            self.piece(&body, XBOX_BUMPER, side, f32::from(s.pressed(b)), None);
        }
        self.seams(XBOX_SEAM);
        self.guide(0.0, -0.590, 0.066, s.pressed(btn::GUIDE));
        self.round(-0.143, -0.430, 0.045, s.pressed(btn::SELECT), None, Sign::View);
        self.round(0.143, -0.430, 0.045, s.pressed(btn::START), None, Sign::Menu);
        if family != Family::XboxOne {
            self.pill(0.0, -0.335, 0.110, 0.060, false, Sign::None);
        }
        self.socket(t.dpad.0, t.dpad.1, 0.166, -0.55);
        self.cross(t.dpad, 0.132, 0.045, s, false);
        self.twin_sticks(t, s, paths);
        self.face(t, s, XBOX_LETTERS, XBOX_COLORS);
    }

    fn twin_sticks(&self, t: &Twin, s: &PadState, paths: [Option<&Outline>; 2]) {
        self.stick(t.sticks[0], t.well, t.cap, s.left, s.pressed(btn::L3), paths[0]);
        self.stick(t.sticks[1], t.well, t.cap, s.right, s.pressed(btn::R3), paths[1]);
    }

    fn xbox_360(&self, s: &PadState, paths: [Option<&Outline>; 2]) {
        let t = &XBOX_360;
        let body = sheet(t.body, true, 1.0);
        self.shoulders(&body, s, [0.285, 0.715], [0.360, 0.655]);
        self.body(&body);
        self.seams(X360_SEAM);
        self.socket(0.0, -0.372, 0.128, -0.30);
        self.guide(0.0, -0.372, 0.092, s.pressed(btn::GUIDE));
        self.slanted(-0.185, -0.372, 0.092, 0.062, 0.0, s.pressed(btn::SELECT), None);
        self.slanted(0.185, -0.372, 0.092, 0.062, 0.0, s.pressed(btn::START), None);
        for (x, b, d) in [(-0.185, btn::SELECT, -1.0), (0.185, btn::START, 1.0)] {
            let (_, _, ink) = self.button_colors(s.pressed(b), None);
            self.sign(self.at(x, -0.372), 0.034 * self.scale, Sign::Arrow(d, 0.0), ink);
        }
        self.socket(t.dpad.0, t.dpad.1, 0.198, -0.25);
        self.socket(t.dpad.0, t.dpad.1, 0.160, -0.60);
        self.cross(t.dpad, 0.148, 0.050, s, false);
        self.twin_sticks(t, s, paths);
        self.face(t, s, XBOX_LETTERS, XBOX_COLORS);
    }

    fn elite(&self, s: &PadState, extra: impl Fn(u8) -> bool, paths: [Option<&Outline>; 2]) {
        let t = &ELITE;
        let body = sheet(t.body, true, 1.0);
        self.triggers(&body, s, [0.340, 0.655], 0.090);
        // The paddles are on the back and look out below the body.
        for (b, x, y, turn) in [(spot::M3, -0.330, 0.500, 24.0), (spot::M1, 0.330, 0.500, -24.0), (spot::M4, -0.140, 0.500, 8.0), (spot::M2, 0.140, 0.500, -8.0)] {
            self.slanted(x, y, 0.190, 0.070, 90.0 + turn, extra(b), None);
        }
        self.body(&body);
        for side in [-1.0, 1.0] {
            self.area(&body, ELITE_GRIP, false, side, -0.45);
        }
        self.area(&body, ELITE_FRONT, true, 1.0, -0.38);
        for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
            self.piece(&body, ELITE_BUMPER, side, f32::from(s.pressed(b)), None);
        }
        self.guide(0.0, -0.500, 0.074, s.pressed(btn::GUIDE));
        self.round(-0.165, -0.290, 0.048, s.pressed(btn::SELECT), None, Sign::View);
        self.round(0.165, -0.290, 0.048, s.pressed(btn::START), None, Sign::Menu);
        self.pill(0.0, -0.170, 0.110, 0.050, false, Sign::None);
        self.dots([-0.045, 0.0, 0.045].map(|x| (x, -0.115)), 0.007);
        self.socket(t.dpad.0, t.dpad.1, 0.186, -0.60);
        self.cross(t.dpad, 0.150, 0.050, s, false);
        self.twin_sticks(t, s, paths);
        self.face(t, s, XBOX_LETTERS, XBOX_COLORS);
    }

    fn dualsense(&self, s: &PadState, edge: bool, paths: [Option<&Outline>; 2]) {
        let t = &DUALSENSE;
        let body = sheet(t.body, true, 1.0);
        self.shoulders(&body, s, [0.415, 0.752], [0.448, 0.728]);
        if edge {
            for (x, b, turn) in [(-0.365, btn::PADDLE_LEFT, -12.0), (0.365, btn::PADDLE_RIGHT, 12.0)] {
                self.slanted(x, 0.190, 0.200, 0.075, turn, s.pressed(b), None);
            }
        }
        self.body(&body);
        // The black middle between the two light sides.
        self.area(&body, DUALSENSE_MIDDLE, true, 1.0, -0.55);
        self.touchpad(DUALSENSE_PAD, 0.045, s);
        self.pill(-0.462, -0.590, 0.048, 0.095, s.pressed(btn::SELECT), Sign::None);
        self.pill(0.462, -0.590, 0.048, 0.095, s.pressed(btn::START), Sign::None);
        self.socket(t.dpad.0, t.dpad.1, 0.195, -0.16);
        self.split_dpad(t.dpad, 0.150, 0.049, s);
        self.socket(t.face.0, t.face.1, 0.225, -0.16);
        self.twin_sticks(t, s, paths);
        self.face(t, s, SONY_SIGNS, SONY_COLORS);
        self.dots((0..14).map(|i| (-0.0975 + (i % 7) as f32 * 0.0325, if i < 7 { -0.285 } else { -0.255 })), 0.007);
        self.guide(0.0, -0.140, 0.046, s.pressed(btn::GUIDE));
        self.pill(0.0, -0.040, 0.095, 0.034, s.pressed(btn::MIC), Sign::None);
        if edge {
            self.pill(-0.320, 0.062, 0.120, 0.044, s.pressed(btn::FN_LEFT), Sign::None);
            self.pill(0.320, 0.062, 0.120, 0.044, s.pressed(btn::FN_RIGHT), Sign::None);
        }
    }

    fn dualshock_4(&self, s: &PadState, paths: [Option<&Outline>; 2]) {
        let t = &DUALSHOCK_4;
        let body = sheet(t.body, true, 1.0);
        self.shoulders(&body, s, [0.480, 0.738], [0.500, 0.722]);
        self.body(&body);
        for side in [-1.0, 1.0] {
            self.area(&body, DUALSHOCK_4_GRIP, false, side, -0.22);
        }
        self.touchpad(DUALSHOCK_PAD, 0.030, s);
        self.pill(-0.408, -0.555, 0.055, 0.105, s.pressed(btn::SELECT), Sign::None);
        self.pill(0.408, -0.555, 0.055, 0.105, s.pressed(btn::START), Sign::None);
        self.socket(t.dpad.0, t.dpad.1, 0.228, -0.18);
        self.split_dpad(t.dpad, 0.165, 0.053, s);
        self.socket(t.face.0, t.face.1, 0.232, -0.18);
        self.twin_sticks(t, s, paths);
        self.face(t, s, SONY_SIGNS, SONY_COLORS);
        self.dots((0..15).map(|i| (-0.064 + (i % 5) as f32 * 0.032, -0.272 + (i / 5) as f32 * 0.030)), 0.007);
        self.guide(0.0, -0.110, 0.048, s.pressed(btn::GUIDE));
    }

    fn dualshock_3(&self, s: &PadState, paths: [Option<&Outline>; 2]) {
        let t = &DUALSHOCK_3;
        let body = sheet(t.body, true, 1.0);
        self.triggers(&body, s, [0.420, 0.740], 0.075);
        self.body(&body);
        self.socket(t.dpad.0, t.dpad.1, 0.262, -0.14);
        self.socket(t.face.0, t.face.1, 0.262, -0.14);
        for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
            self.piece(&body, DUALSHOCK_3_L1, side, f32::from(s.pressed(b)), None);
        }
        self.split_dpad(t.dpad, 0.180, 0.060, s);
        self.pill(-0.180, -0.245, 0.090, 0.055, s.pressed(btn::SELECT), Sign::None);
        let (fill, line, _) = self.button_colors(s.pressed(btn::START), None);
        let start = rounded(&[(0.140, -0.285), (0.225, -0.245), (0.140, -0.205)], 0.016);
        self.p.add(Shape::convex_polygon(self.all(&start), fill, line));
        self.guide(0.0, -0.090, 0.050, s.pressed(btn::GUIDE));
        self.twin_sticks(t, s, paths);
        self.face(t, s, SONY_SIGNS, SONY_COLORS);
    }

    fn switch_pro(&self, s: &PadState, paths: [Option<&Outline>; 2]) {
        let t = &SWITCH_PRO;
        let body = sheet(t.body, true, 1.0);
        self.shoulders(&body, s, [0.340, 0.765], [0.420, 0.715]);
        self.body(&body);
        for side in [-1.0, 1.0] {
            self.area(&body, SWITCH_GRIP, false, side, -0.42);
        }
        self.round(-0.265, -0.478, 0.047, s.pressed(btn::SELECT), None, Sign::Minus);
        self.round(0.265, -0.478, 0.047, s.pressed(btn::START), None, Sign::Plus);
        self.capture(-0.150, -0.320, 0.084);
        self.round(0.150, -0.320, 0.050, s.pressed(btn::GUIDE), None, Sign::Home);
        self.cross(t.dpad, 0.165, 0.055, s, true);
        self.twin_sticks(t, s, paths);
        self.face(t, s, NINTENDO_LETTERS, [GREY; 4]);
        for i in 0..4 {
            self.dots([(-0.036 + i as f32 * 0.024, 0.225)], 0.006);
        }
    }

    /// Nintendo's square button for screenshots. No system tells programs about it.
    fn capture(&self, x: f32, y: f32, size: f32) {
        let r = Rect::from_center_size(self.at(x, y), Vec2::splat(size * self.scale));
        self.p.rect(r, (size * 0.16 * self.scale) as u8, self.skin.part, self.stroke(false), StrokeKind::Inside);
        self.p.circle_stroke(r.center(), size * 0.26 * self.scale, self.stroke(false));
    }

    fn steam_deck(&self, s: &PadState, extra: impl Fn(u8) -> bool, paths: [Option<&Outline>; 2]) {
        let t = &STEAM_DECK;
        let body = sheet(t.body, true, 1.0);
        for (side, value, b2, b1) in [(-1.0, s.lt, btn::L2, btn::L1), (1.0, s.rt, btn::R2, btn::R1)] {
            self.lobe(&body, side, [0.760, 0.945], [0.026, 0.080], value.max(f32::from(s.pressed(b2))), None);
            self.lobe(&body, side, [0.690, 0.970], [0.0, 0.026], f32::from(s.pressed(b1)), None);
        }
        self.body(&body);
        for side in [-1.0, 1.0] {
            self.area(&body, DECK_GRIP, false, side, -0.20);
        }
        self.case([-0.575, 0.575], [-0.375, 0.345], 0.030, -0.75);
        let k = self.skin;
        let screen = Rect::from_min_max(self.at(-0.540, -0.340), self.at(0.540, 0.310));
        self.p.rect(screen, 2, k.part, self.stroke(false), StrokeKind::Inside);
        self.cross(t.dpad, 0.076, 0.026, s, false);
        self.twin_sticks(t, s, paths);
        self.face(t, s, XBOX_LETTERS, XBOX_COLORS);
        self.pill(-0.780, -0.355, 0.046, 0.024, s.pressed(btn::SELECT), Sign::None);
        self.pill(0.780, -0.355, 0.046, 0.024, s.pressed(btn::START), Sign::None);
        for (side, b) in [(-1.0, btn::TOUCHPAD), (1.0, spot::RM)] {
            let x = side * 0.690;
            let pad = [(x - 0.098, -0.115), (x + 0.098, -0.115), (x + 0.098, 0.085), (x - 0.098, 0.085)];
            self.trackpad(&pad, if b == btn::TOUCHPAD { s.pressed(b) } else { extra(b) });
        }
        self.pill(-0.690, 0.135, 0.105, 0.036, s.pressed(btn::GUIDE), Sign::None);
        self.pill(0.690, 0.135, 0.105, 0.036, extra(spot::LM), Sign::None);
        self.dots((0..10).map(|i| (if i < 5 { -0.730 } else { 0.650 } + (i % 5) as f32 * 0.020, 0.215)), 0.006);
        // The four back buttons.
        for (b, x, y, name) in [(spot::M1, -0.930, 0.075, "L4"), (spot::M3, -0.905, 0.200, "L5"), (spot::M2, 0.930, 0.075, "R4"), (spot::M4, 0.905, 0.200, "R5")] {
            self.round(x, y, 0.040, extra(b), None, Sign::Text(name));
        }
    }

    fn steam_controller(&self, s: &PadState, paths: [Option<&Outline>; 2]) {
        let body = sheet(shapes::STEAM, true, 1.0);
        self.shoulders(&body, s, [0.360, 0.700], [0.410, 0.665]);
        self.body(&body);
        self.seams(&[(0, 60), (150, 70), (280, 110), (420, 210), (600, 420), (760, 560), (850, 612)]);
        for (x, stick, down) in [(-0.470, Stick::default(), s.pressed(btn::TOUCHPAD)), (0.470, s.right, s.pressed(btn::R3))] {
            let k = self.skin;
            self.socket(x, -0.330, 0.206, -0.50);
            let (fill, line, ink) = self.button_colors(down, None);
            self.p.circle(self.at(x, -0.330), 0.190 * self.scale, fill, line);
            self.p.circle_stroke(self.at(x, -0.330), 0.110 * self.scale, self.gap());
            if x < 0.0 {
                // The left pad has a cross on it, which works as the d-pad.
                for (b, dx, dy) in ARMS {
                    let at = self.at(x + dx * 0.122, -0.330 + dy * 0.122);
                    if s.pressed(b) {
                        self.p.circle_filled(at, 0.056 * self.scale, k.on);
                    }
                    self.sign(at, 0.050 * self.scale, Sign::Arrow(dx, dy), if s.pressed(b) { k.on_ink } else { mix(ink, fill, 0.45) });
                }
            } else if stick.magnitude() > 0.05 {
                let at = self.at(x + stick.x * 0.165, -0.330 - stick.y * 0.165);
                self.p.circle(at, 0.026 * self.scale, k.on, Stroke::new(k.width, k.on_line));
                if let Some(o) = paths[1] {
                    outline(self.p, self.at(x, -0.330), 0.190 * self.scale, o, Stroke::new(k.width, k.on));
                }
            }
        }
        self.guide(0.0, -0.400, 0.066, s.pressed(btn::GUIDE));
        self.pill(-0.146, -0.385, 0.092, 0.050, s.pressed(btn::SELECT), Sign::None);
        self.pill(0.146, -0.385, 0.092, 0.050, s.pressed(btn::START), Sign::None);
        self.stick((-0.212, -0.120), 0.140, 0.104, s.left, s.pressed(btn::L3), paths[0]);
        for (i, (b, dx, dy)) in FACE.into_iter().enumerate() {
            self.round(0.235 + dx * 0.105, -0.120 + dy * 0.095, 0.052, s.pressed(b), self.own(XBOX_COLORS[i]), XBOX_LETTERS[i]);
        }
        // The two grip buttons are on the back.
        self.slanted(-0.800, 0.290, 0.240, 0.070, 66.0, s.pressed(btn::PADDLE_LEFT), None);
        self.slanted(0.800, 0.290, 0.240, 0.070, -66.0, s.pressed(btn::PADDLE_RIGHT), None);
    }

    fn steam_controller_2(&self, s: &PadState, extra: impl Fn(u8) -> bool, paths: [Option<&Outline>; 2]) {
        let t = &STEAM_2;
        let body = sheet(t.body, true, 1.0);
        self.shoulders(&body, s, [0.430, 0.745], [0.470, 0.710]);
        self.body(&body);
        self.guide(0.0, -0.505, 0.060, s.pressed(btn::GUIDE));
        self.pill(-0.140, -0.575, 0.090, 0.044, s.pressed(btn::SELECT), Sign::None);
        self.pill(0.140, -0.575, 0.090, 0.044, s.pressed(btn::START), Sign::None);
        self.cross(t.dpad, 0.124, 0.043, s, false);
        self.twin_sticks(t, s, paths);
        self.face(t, s, XBOX_LETTERS, XBOX_COLORS);
        for (side, on) in [(-1.0, s.pressed(btn::TOUCHPAD)), (1.0, extra(spot::RM))] {
            let pad = [(0.120, -0.215), (0.470, -0.240), (0.560, 0.090), (0.190, 0.130)].map(|(x, y)| (x * side, y));
            self.trackpad(&pad, on);
        }
        self.pill(0.0, -0.050, 0.140, 0.055, extra(spot::LM), Sign::None);
        for (b, x, y, name) in [(spot::M1, -0.800, 0.180, "L4"), (spot::M3, -0.840, 0.320, "L5"), (spot::M2, 0.800, 0.180, "R4"), (spot::M4, 0.840, 0.320, "R5")] {
            self.round(x, y, 0.048, extra(b), None, Sign::Text(name));
        }
    }

    fn joy_cons(&self, s: &PadState, paths: [Option<&Outline>; 2]) {
        let blue = self.own(Color32::from_rgb(32, 190, 220));
        let red = self.own(Color32::from_rgb(244, 84, 72));
        for (side, value, b2, b1, own) in [(-1.0, s.lt, btn::L2, btn::L1, blue), (1.0, s.rt, btn::R2, btn::R1, red)] {
            // The rail, which slides into the console.
            let rail = plate(pos2(side * 0.3185, -0.045), vec2(0.028, 0.835), 0.012);
            self.p.add(Shape::convex_polygon(self.all(&rail), self.flat_tone(-0.7), self.gap()));
            let body = sheet(shapes::JOY_CON, false, -side);
            self.lobe(&body, side, [0.420, 0.900], [0.0, 0.075], value.max(f32::from(s.pressed(b2))), None);
            match (own, self.skin.body) {
                (Some(c), Some(_)) => {
                    let map = |p: Pos2| self.at(p.x, p.y);
                    self.strips(&body, map, [mix(c, Color32::WHITE, 0.06), mix(c, Color32::BLACK, 0.22)]);
                    self.edges(&body, map, Stroke::new(self.skin.width, self.skin.line));
                }
                _ => self.body(&body),
            }
            self.piece(&body, JOY_L, -side, f32::from(s.pressed(b1)), None);
        }
        self.stick((-0.655, -0.500), 0.165, 0.122, s.left, s.pressed(btn::L3), paths[0]);
        self.stick((0.655, 0.055), 0.165, 0.122, s.right, s.pressed(btn::R3), paths[1]);
        self.pill(-0.450, -0.805, 0.105, 0.032, s.pressed(btn::SELECT), Sign::None);
        let (fill, line, _) = self.button_colors(s.pressed(btn::START), None);
        let (x, y, a, b) = (0.450, -0.805, 0.052, 0.016);
        let plus: Vec<Pos2> = [(-b, -a), (b, -a), (b, -b), (a, -b), (a, b), (b, b), (b, a), (-b, a), (-b, b), (-a, b), (-a, -b), (-b, -b)]
            .map(|(dx, dy)| self.at(x + dx, y + dy))
            .to_vec();
        for size in [vec2(a, b), vec2(b, a)] {
            self.p.rect_filled(Rect::from_center_size(self.at(x, y), size * 2.0 * self.scale), 0, fill);
        }
        self.p.add(Shape::closed_line(plus, line));
        for (b, dx, dy) in ARMS {
            self.round(-0.655 + dx * 0.158, 0.055 + dy * 0.150, 0.073, s.pressed(b), None, Sign::Arrow(dx, dy));
        }
        for (i, (b, dx, dy)) in FACE.into_iter().enumerate() {
            self.round(0.655 + dx * 0.158, -0.497 + dy * 0.150, 0.073, s.pressed(b), None, NINTENDO_LETTERS[i]);
        }
        self.capture(-0.545, 0.435, 0.110);
        self.round(0.545, 0.435, 0.060, s.pressed(btn::GUIDE), None, Sign::Home);
    }

    fn f310(&self, s: &PadState, paths: [Option<&Outline>; 2]) {
        let t = &F310;
        let body = sheet(t.body, true, 1.0);
        self.shoulders(&body, s, [0.440, 0.775], [0.480, 0.740]);
        self.body(&body);
        self.socket(t.dpad.0, t.dpad.1, 0.290, -0.18);
        self.socket(t.face.0, t.face.1, 0.290, -0.18);
        self.socket(t.dpad.0, t.dpad.1, 0.185, -0.55);
        self.cross(t.dpad, 0.165, 0.055, s, false);
        self.guide(0.0, -0.290, 0.070, s.pressed(btn::GUIDE));
        self.pill(-0.216, -0.310, 0.115, 0.066, s.pressed(btn::SELECT), Sign::None);
        self.pill(0.216, -0.310, 0.115, 0.066, s.pressed(btn::START), Sign::None);
        self.pill(-0.160, -0.145, 0.095, 0.052, false, Sign::None);
        self.pill(0.160, -0.145, 0.095, 0.052, false, Sign::None);
        self.twin_sticks(t, s, paths);
        self.face(t, s, XBOX_LETTERS, XBOX_COLORS);
    }

    fn ultimate_2c(&self, s: &PadState, extra: impl Fn(u8) -> bool, paths: [Option<&Outline>; 2]) {
        let t = &ULTIMATE_2C;
        let body = sheet(t.body, true, 1.0);
        self.shoulders(&body, s, [0.405, 0.800], [0.440, 0.740]);
        self.lobe(&body, -1.0, [0.270, 0.375], [0.0, 0.040], f32::from(extra(spot::LM)), None);
        self.lobe(&body, 1.0, [0.270, 0.375], [0.0, 0.040], f32::from(extra(spot::RM)), None);
        self.body(&body);
        self.round(-0.277, -0.355, 0.045, s.pressed(btn::SELECT), None, Sign::Minus);
        self.round(0.277, -0.355, 0.045, s.pressed(btn::START), None, Sign::Plus);
        self.round(0.0, -0.361, 0.054, s.pressed(btn::GUIDE), None, Sign::Home);
        self.round(-0.148, -0.207, 0.042, false, None, Sign::None);
        self.round(0.148, -0.207, 0.042, false, None, Sign::None);
        self.socket(t.dpad.0, t.dpad.1, 0.215, -0.35);
        self.cross(t.dpad, 0.180, 0.062, s, false);
        self.twin_sticks(t, s, paths);
        self.face(t, s, XBOX_LETTERS, XBOX_COLORS);
    }

    fn vader(&self, s: &PadState, extra: impl Fn(u8) -> bool, paths: [Option<&Outline>; 2]) {
        let t = &VADER_5;
        let body = sheet(t.body, true, 1.0);
        self.triggers(&body, s, [0.350, 0.640], 0.090);
        for (side, b) in [(-1.0, spot::LM), (1.0, spot::RM)] {
            self.lobe(&body, side, [0.225, 0.325], [0.0, 0.042], f32::from(extra(b)), None);
        }
        // M3 and M4 look out below the body, M1 and M2 are on the grips.
        for (b, x, turn) in [(spot::M3, -0.470, 32.0), (spot::M4, 0.470, -32.0)] {
            self.slanted(x, 0.345, 0.190, 0.075, 90.0 + turn, extra(b), None);
        }
        self.body(&body);
        for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
            self.piece(&body, VADER_BUMPER, side, f32::from(s.pressed(b)), None);
        }
        let gold = self.own(Color32::from_rgb(214, 170, 92)).unwrap_or(self.skin.on);
        for side in [-1.0, 1.0] {
            self.p.add(Shape::line(self.all(&seam(VADER_TRIM, side)), Stroke::new(self.skin.width * 1.3, gold)));
        }
        // The wedge between the sticks.
        let wedge = rounded(&[(-0.345, -0.655), (0.345, -0.655), (0.0, -0.355)], 0.030);
        let fill = if self.skin.body.is_some() { self.flat_tone(-0.55) } else { Color32::TRANSPARENT };
        self.p.add(Shape::convex_polygon(self.all(&wedge), fill, self.gap()));
        let logo = rounded(&[(-0.080, -0.600), (0.080, -0.600), (0.0, -0.485)], 0.020);
        let (fill, line, _) = self.button_colors(s.pressed(btn::GUIDE), None);
        self.p.add(Shape::convex_polygon(self.all(&logo), fill, line));
        self.slanted(-0.165, -0.425, 0.140, 0.055, 42.0, s.pressed(btn::SELECT), None);
        self.slanted(0.165, -0.425, 0.140, 0.055, -42.0, s.pressed(btn::START), None);
        // The d-pad sits on a plate with cut corners.
        let (x, y) = t.dpad;
        let dish = rounded(&[(x, y - 0.200), (x + 0.200, y), (x, y + 0.200), (x - 0.200, y)], 0.090);
        self.p.add(Shape::convex_polygon(self.all(&dish), self.flat_tone(-0.60), self.stroke(false)));
        self.cross(t.dpad, 0.148, 0.054, s, false);
        for (x, y) in t.sticks {
            self.p.circle_stroke(self.at(x, y), 0.170 * self.scale, Stroke::new(0.026 * self.scale, mix(self.skin.part, gold, 0.65)));
        }
        self.twin_sticks(t, s, paths);
        self.face(t, s, XBOX_LETTERS, XBOX_COLORS);
        self.round(0.600, -0.060, 0.058, extra(spot::C), None, Sign::Text("C"));
        self.round(0.725, -0.155, 0.058, extra(spot::Z), None, Sign::Text("Z"));
        for (b, x, name) in [(spot::M1, -0.850, "M1"), (spot::M2, 0.850, "M2")] {
            self.round(x, 0.330, 0.052, extra(b), None, Sign::Text(name));
        }
    }

    fn sn30_pro(&self, s: &PadState, paths: [Option<&Outline>; 2]) {
        let t = &SN30_PRO;
        let body = sheet(t.body, true, 1.0);
        self.triggers(&body, s, [0.400, 0.790], 0.080);
        self.body(&body);
        for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
            self.piece(&body, SN30_BUMPER, side, f32::from(s.pressed(b)), None);
        }
        self.area(&body, SN30_RIM, true, 1.0, 0.08);
        self.cross(t.dpad, 0.170, 0.057, s, false);
        for (b, dx, dy) in FACE {
            let _ = b;
            self.socket(t.face.0 + dx * t.gap.0, t.face.1 + dy * t.gap.1, 0.100, -0.30);
        }
        self.face(t, s, NINTENDO_LETTERS, SNES_COLORS);
        let capsule = Rect::from_center_size(self.at(0.0, -0.092), vec2(0.440, 0.145) * self.scale);
        let round = (0.0725 * self.scale) as u8;
        self.p.rect(capsule, round, self.flat_tone(-0.35), self.gap(), StrokeKind::Inside);
        self.pill(-0.100, -0.092, 0.160, 0.056, s.pressed(btn::SELECT), Sign::None);
        self.pill(0.100, -0.092, 0.160, 0.056, s.pressed(btn::START), Sign::None);
        self.round(-0.587, 0.250, 0.048, false, None, Sign::None);
        self.round(0.587, 0.250, 0.048, s.pressed(btn::GUIDE), None, Sign::Home);
        self.twin_sticks(t, s, paths);
    }

    fn gamecube(&self, s: &PadState, pad: &Pad, paths: [Option<&Outline>; 2]) {
        let body = sheet(shapes::GAMECUBE, true, 1.0);
        let (l, r) = (s.lt.max(f32::from(s.pressed(btn::L2))), s.rt.max(f32::from(s.pressed(btn::R2))));
        for (side, value) in [(-1.0, l), (1.0, r)] {
            self.lobe(&body, side, [0.500, 0.835], [0.0, 0.052], value, None);
        }
        self.body(&body);
        let ultimate = pad.shape == Form::GcUltimate;
        self.piece(&body, GAMECUBE_L, -1.0, if ultimate { f32::from(s.pressed(btn::L1)) } else { l }, self.own(PURPLE).filter(|_| ultimate));
        // On the right side, Z lies in front of the trigger.
        self.piece(&body, GAMECUBE_L, 1.0, f32::from(s.pressed(btn::R1)), self.own(PURPLE));
        self.seams(GAMECUBE_POD);
        self.seams(GAMECUBE_GRIP);
        self.seams(GAMECUBE_LOW);
        self.socket(-0.615, -0.265, 0.232, -0.42);
        self.gated(-0.615, -0.265, 0.170, 0.122, pad.tilt(s.left), None, Sign::None, paths[0]);
        self.socket(0.325, 0.190, 0.202, -0.42);
        self.gated(0.325, 0.190, 0.158, 0.092, pad.tilt(s.right), self.own(YELLOW), Sign::Text("C"), paths[1]);
        self.socket(-0.330, 0.190, 0.182, -0.42);
        self.cross((-0.330, 0.190), 0.132, 0.045, s, true);
        let down = |c: char| s.pressed(gamecube_button(c, pad.family));
        self.socket(0.605, -0.250, 0.292, -0.16);
        self.round(0.605, -0.250, 0.118, down('A'), self.own(GREEN), Sign::Text("A"));
        self.round(0.375, -0.137, 0.072, down('B'), self.own(RED), Sign::Text("B"));
        self.bent(0.605, -0.250, 0.212, [-12.0, 34.0], 0.092, down('X'), self.own(GREY), "X");
        self.bent(0.605, -0.250, 0.212, [82.0, 128.0], 0.092, down('Y'), self.own(GREY), "Y");
        self.round(0.0, -0.240, 0.044, s.pressed(btn::START), self.own(GREY), Sign::None);
        if self.scale > 90.0 {
            let ink = mix(self.skin.ink, self.flat_tone(0.0), 0.45);
            self.p.text(self.at(0.0, -0.325), Align2::CENTER_CENTER, tr("START/PAUSE"), semibold(0.030 * self.scale), ink);
        }
        if ultimate {
            for (x, y, b, sign) in [(-0.112, -0.240, btn::SELECT, Sign::Minus), (0.0, -0.152, btn::GUIDE, Sign::Home), (0.112, -0.240, btn::CAPTURE, Sign::Square)] {
                self.round(x, y, 0.029, s.pressed(b), None, sign);
            }
            for (x, y, r, b) in [(-0.615, -0.265, 0.176, btn::L3), (0.325, 0.190, 0.164, btn::R3)] {
                if s.pressed(b) {
                    self.p.circle_stroke(self.at(x, y), r * self.scale, Stroke::new(self.skin.width * 2.0, self.skin.on_line));
                }
            }
        }
    }

    fn n64(&self, raw: &PadState, s: &PadState, pad: &Pad, paths: [Option<&Outline>; 2]) {
        let body = sheet(shapes::N64, true, 1.0);
        self.body(&body);
        for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
            self.piece(&body, N64_L, side, f32::from(s.pressed(b)), None);
        }
        self.seams(N64_GRIP);
        self.seams(&[(285, 150), (220, 40), (180, -60), (175, -200), (205, -420), (240, -620), (262, -890)]);
        self.socket(-0.615, -0.330, 0.212, -0.28);
        self.cross((-0.615, -0.330), 0.165, 0.060, s, true);
        self.round(0.0, -0.300, 0.068, s.pressed(btn::START), self.own(RED), Sign::None);
        self.socket(0.0, 0.110, 0.200, -0.42);
        self.gated(0.0, 0.110, 0.150, 0.096, pad.tilt(s.left), None, Sign::None, paths[0]);
        let down = |c: char| s.pressed(gamecube_button(c, pad.family));
        self.round(0.530, -0.140, 0.078, down('A'), self.own(BLUE), Sign::Text("A"));
        self.round(0.385, -0.282, 0.078, down('B'), self.own(GREEN), Sign::Text("B"));
        self.socket(0.680, -0.405, 0.200, -0.14);
        for (b, dx, dy) in [(spot::C_UP, 0.0, -1.0), (spot::C_DOWN, 0.0, 1.0), (spot::C_LEFT, -1.0, 0.0), (spot::C_RIGHT, 1.0, 0.0)] {
            self.round(0.680 + dx * 0.118, -0.405 + dy * 0.114, 0.057, pad.c_button(raw, b), self.own(YELLOW), Sign::Arrow(dx, dy));
        }
        // The Z trigger is on the back of the middle grip.
        self.round(0.0, 0.620, 0.080, s.pressed(btn::L2) || s.lt > 0.3, None, Sign::Text("Z"));
    }

    fn snes(&self, s: &PadState) {
        let body = sheet(shapes::SNES, true, 1.0);
        for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
            self.lobe(&body, side, [0.352, 0.800], [0.0, 0.036], f32::from(s.pressed(b)), None);
        }
        self.body(&body);
        for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
            self.piece(&body, SNES_L, side, f32::from(s.pressed(b)), None);
        }
        self.socket(-0.575, 0.068, 0.238, -0.14);
        self.cross((-0.575, 0.068), 0.165, 0.057, s, true);
        self.socket(0.575, 0.068, 0.375, -0.26);
        // Two slanted plates hold the four buttons in pairs.
        for (x, y) in [(0.478, -0.006), (0.670, 0.142)] {
            let color = self.flat_tone(0.10);
            let (sin, cos) = (-37.8f32).to_radians().sin_cos();
            let end = |k: f32| self.at(x + cos * k, y + sin * k);
            let (a, b) = (end(-0.121), end(0.121));
            self.p.line_segment([a, b], Stroke::new(0.205 * self.scale, color));
            for e in [a, b] {
                self.p.circle_filled(e, 0.1025 * self.scale, color);
            }
        }
        for (i, (b, dx, dy)) in FACE.into_iter().enumerate() {
            self.round(0.575 + dx * 0.192, 0.068 + dy * 0.148, 0.074, s.pressed(b), self.own(SNES_COLORS[i]), NINTENDO_LETTERS[i]);
        }
        for (x, b) in [(-0.187, btn::SELECT), (0.030, btn::START)] {
            self.slanted(x, 0.130, 0.180, 0.060, -38.0, s.pressed(b), None);
        }
    }

    fn nes(&self, s: &PadState) {
        self.case([-0.995, 0.995], [-0.432, 0.432], 0.032, 0.0);
        let k = self.skin;
        let y = |y: f32| y - 0.068;
        let panel = Rect::from_min_max(self.at(-0.937, y(-0.220)), self.at(0.937, y(0.437)));
        self.p.rect(panel, (0.022 * self.scale) as u8, k.part, self.stroke(false), StrokeKind::Inside);
        for (top, bottom) in [(-0.220, -0.125), (-0.095, -0.005), (0.030, 0.120), (0.390, 0.437)] {
            let bar = Rect::from_min_max(self.at(-0.355, y(top)), self.at(0.205, y(bottom)));
            self.p.rect_filled(bar, (0.012 * self.scale) as u8, mix(k.cap, k.part, 0.25));
        }
        let plate = Rect::from_min_max(self.at(-0.355, y(0.145)), self.at(0.205, y(0.355)));
        self.p.rect(plate, (0.024 * self.scale) as u8, k.cap, self.stroke(false), StrokeKind::Inside);
        for (x, b) in [(-0.205, btn::SELECT), (0.055, btn::START)] {
            self.pill(x, y(0.250), 0.165, 0.065, s.pressed(b), Sign::None);
        }
        for size in [vec2(0.195, 0.088), vec2(0.088, 0.195)] {
            let frame = Rect::from_center_size(self.at(-0.655, y(0.130)), size * 2.0 * self.scale);
            self.p.rect_filled(frame, (0.02 * self.scale) as u8, mix(k.cap, k.part_line, 0.4));
        }
        self.cross((-0.655, y(0.130)), 0.165, 0.057, s, true);
        for (x, b, name) in [(0.405, btn::SOUTH, "B"), (0.665, btn::EAST, "A")] {
            let frame = Rect::from_center_size(self.at(x, y(0.250)), Vec2::splat(0.225) * self.scale);
            self.p.rect(frame, (0.02 * self.scale) as u8, k.cap, self.stroke(false), StrokeKind::Inside);
            self.round(x, y(0.250), 0.090, s.pressed(b), self.own(RED), Sign::Text(name));
        }
    }

    fn mega_drive(&self, s: &PadState) {
        let body = sheet(shapes::MEGA_DRIVE, true, 1.0);
        self.lobe(&body, 1.0, [0.545, 0.790], [0.0, 0.036], f32::from(s.pressed(btn::SELECT)), None);
        self.body(&body);
        self.piece(&body, MEGA_MODE, 1.0, f32::from(s.pressed(btn::SELECT)), None);
        // Two oval recesses.
        for (x, y, rx, ry) in [(-0.555, 0.020, 0.300, 0.290), (0.505, -0.005, 0.385, 0.290)] {
            let oval = (0..64).map(|i| i as f32 / 64.0 * TAU).map(|a| self.at(x + rx * a.cos(), y + ry * a.sin())).collect();
            self.p.add(Shape::convex_polygon(oval, self.flat_tone(-0.30), self.gap()));
        }
        self.socket(-0.555, 0.020, 0.205, -0.60);
        self.cross((-0.555, 0.020), 0.170, 0.062, s, false);
        self.pill(-0.040, -0.180, 0.150, 0.058, s.pressed(btn::START), Sign::None);
        for (b, x, y, r, name) in [
            (btn::L1, 0.300, -0.120, 0.058, "X"), (btn::NORTH, 0.488, -0.165, 0.058, "Y"), (btn::R1, 0.672, -0.180, 0.058, "Z"),
            (btn::WEST, 0.300, 0.085, 0.078, "A"), (btn::SOUTH, 0.505, 0.020, 0.078, "B"), (btn::EAST, 0.705, -0.015, 0.078, "C"),
        ] {
            self.round(x, y, r, s.pressed(b), None, Sign::Text(name));
        }
    }

    /// A racing wheel with the button layout of the Logitech G29, and three pedals.
    fn wheel(&self, raw: &PadState, s: &PadState, triggers: bool) {
        let (cx, cy, k) = (-0.265, 0.0, self.skin);
        // 900 degrees from lock to lock, as these wheels are set by default.
        let turn = (raw.left.x * 450.0).to_radians();
        let (sin, cos) = turn.sin_cos();
        let to = |x: f32, y: f32| (cx + x * cos - y * sin, cy + x * sin + y * cos);
        let at = |x: f32, y: f32| {
            let (x, y) = to(x, y);
            self.at(x, y)
        };
        // Paddles behind the wheel.
        for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
            let (fill, line) = self.pulled(f32::from(s.pressed(b)), None);
            let v = [(0.200, -0.330), (0.430, -0.300), (0.455, -0.110), (0.260, -0.070)].map(|(x, y)| at(x * side, y));
            self.p.add(Shape::convex_polygon(v.to_vec(), fill, line));
        }
        let c = self.at(cx, cy);
        let (outer, inner) = (0.700 * self.scale, 0.515 * self.scale);
        // Three spokes.
        let spoke = self.flat_tone(-0.25);
        for v in [
            [(-0.560, -0.060), (-0.150, -0.150), (-0.150, 0.090), (-0.555, 0.075)],
            [(0.560, -0.060), (0.150, -0.150), (0.150, 0.090), (0.555, 0.075)],
            [(-0.150, 0.080), (0.150, 0.080), (0.120, 0.560), (-0.120, 0.560)],
        ] {
            let fill = if k.body.is_some() { spoke } else { Color32::TRANSPARENT };
            self.p.add(Shape::convex_polygon(v.map(|(x, y)| at(x, y)).to_vec(), fill, self.gap()));
        }
        if k.body.is_some() {
            let rim = (0..96).map(|i| c + Vec2::angled(i as f32 / 96.0 * TAU) * (outer + inner) / 2.0).collect();
            self.p.add(Shape::closed_line(rim, Stroke::new(outer - inner, self.flat_tone(-0.05))));
        }
        // Leather seams and the mark at the top, which show how far the wheel is turned.
        for a in [35.0f32, 145.0, 215.0, 325.0] {
            let d = Vec2::angled(a.to_radians() + turn);
            self.p.line_segment([c + d * inner, c + d * outer], self.gap());
        }
        let mark: Vec<Pos2> = (0..=8)
            .map(|i| Vec2::angled((-94.0f32 + i as f32).to_radians() + turn))
            .map(|d| c + d * (outer + inner) / 2.0)
            .collect();
        self.p.add(Shape::line(mark, Stroke::new((outer - inner) * 0.96, k.on)));
        for r in [outer, inner] {
            self.p.circle_stroke(c, r, Stroke::new(k.width, k.line));
        }
        self.p.circle(c, 0.185 * self.scale, if k.body.is_some() { self.flat_tone(-0.45) } else { k.part }, self.gap());
        self.p.circle_stroke(c, 0.110 * self.scale, self.gap());
        let button = |x: f32, y: f32, r: f32, b: u8, sign: Sign, own: Option<Color32>| {
            let (x, y) = to(x, y);
            self.round(x, y, r, s.pressed(b), own, sign);
        };
        let (dx, dy) = (-0.310, -0.055);
        for (b, x, y) in ARMS {
            let (px, py) = to(dx + x * 0.056, dy + y * 0.056);
            let (fill, line, ink) = self.button_colors(s.pressed(b), None);
            self.p.circle(self.at(px, py), 0.027 * self.scale, fill, line);
            let _ = ink;
        }
        for (i, (b, x, y)) in FACE.into_iter().enumerate() {
            button(0.310 + x * 0.066, -0.055 + y * 0.066, 0.036, b, SONY_SIGNS[i], self.own(SONY_COLORS[i]));
        }
        for (b, x, y, name) in [(btn::L2, -0.225, 0.045, "L2"), (btn::R2, 0.225, 0.045, "R2"), (btn::L3, -0.390, 0.035, "L3"), (btn::R3, 0.390, 0.035, "R3")] {
            button(x, y, 0.033, b, Sign::Text(name), None);
        }
        for (b, y) in [(btn::SELECT, 0.245), (btn::START, 0.325), (btn::GUIDE, 0.405)] {
            button(0.0, y, 0.030, b, Sign::None, None);
        }
        for (i, (value, name)) in pedals(raw, triggers).into_iter().enumerate() {
            let x = 0.640 + i as f32 * 0.155;
            let full = Rect::from_min_max(self.at(x - 0.055, -0.120), self.at(x + 0.055, 0.420));
            let round = (0.020 * self.scale) as u8;
            let idle = if k.body.is_some() { self.flat_tone(-0.30) } else { k.part };
            self.p.rect(full, round, idle, self.stroke(false), StrokeKind::Inside);
            let level = full.with_min_y(lerp(full.bottom()..=full.top(), value.clamp(0.0, 1.0)));
            if value > 0.01 {
                self.p.rect_filled(level, round, k.on);
            }
            for r in 0..4 {
                self.dots([-0.024, 0.0, 0.024].map(|d| (x + d, 0.0 + r as f32 * 0.085)), 0.006);
            }
            self.p.text(self.at(x, 0.480), Align2::CENTER_CENTER, tr(name), semibold(0.056 * self.scale), k.ink);
        }
    }

    /// A joystick with the button layout of the Logitech Extreme 3D Pro.
    fn flight_stick(&self, raw: &PadState, s: &PadState) {
        let k = self.skin;
        let map = |p: Pos2| self.at(p.x, p.y);
        let base = Canvas { span: [0.0, 1.0], ..Canvas { p: self.p, skin: k, center: self.center, scale: self.scale, span: self.span } };
        base.body(&sheet(shapes::FLIGHT_BASE, true, 1.0));
        let tone = |t: f32| if k.body.is_some() { self.flat_tone(t) } else { Color32::TRANSPARENT };
        self.p.circle(self.at(0.0, 0.260), 0.300 * self.scale, tone(-0.45), self.gap());
        // Six numbered buttons in two rows on the left.
        for (n, x, y) in [(7, -0.660, 0.270), (8, -0.500, 0.330), (9, -0.740, 0.420), (10, -0.580, 0.480), (11, -0.800, 0.575), (12, -0.640, 0.630)] {
            const NAMES: [&str; 6] = ["7", "8", "9", "10", "11", "12"];
            self.round(x, y, 0.062, s.pressed(btn::NUMBERED + n - 1), None, Sign::Text(NAMES[usize::from(n) - 7]));
        }
        // Throttle at the front, and how far the handle is twisted.
        let extra = |name: &str| raw.extra_axes.iter().find(|a| a.0 == name).map(|a| a.1);
        let slot = Rect::from_min_max(self.at(-0.300, 0.740), self.at(0.300, 0.800));
        self.p.rect(slot, (0.030 * self.scale) as u8, k.part, self.stroke(false), StrokeKind::Inside);
        // It rests at its largest value when it is pulled towards minus.
        let throttle = -extra("Slider").or(extra("Throttle")).unwrap_or(0.0);
        self.p.circle(self.at(throttle * 0.265, 0.770), 0.050 * self.scale, k.cap, self.stroke(false));
        let twist = extra("Z rotation").or(extra("Rz")).unwrap_or(if raw.extra_axes.is_empty() { raw.right.x } else { 0.0 }).clamp(-1.0, 1.0);
        let arc: Vec<Pos2> = (0..=16)
            .map(|i| (90.0 - twist * 60.0 * i as f32 / 16.0).to_radians())
            .map(|a| self.at(0.0, 0.260) + Vec2::angled(a) * 0.330 * self.scale)
            .collect();
        if twist.abs() > 0.03 {
            self.p.add(Shape::line(arc, Stroke::new(k.width * 2.0, k.on)));
        }
        // The upper end of the handle moves the most.
        let tilt = raw.left;
        let lean = |p: Pos2| {
            let far = ((0.205 - p.y) / 1.19).clamp(0.0, 1.0);
            self.at(p.x + tilt.x * 0.200 * far, p.y - tilt.y * 0.075 * far)
        };
        let handle = sheet(shapes::FLIGHT_HANDLE, false, 1.0);
        self.p.circle_stroke(map(pos2(0.0, 0.260)), 0.235 * self.scale, self.gap());
        if let Some(c) = self.tone(0.12) {
            self.strips(&handle, lean, c);
        }
        self.edges(&handle, lean, Stroke::new(k.width, k.line));
        let on_handle = |x: f32, y: f32| {
            let p = (lean(pos2(x, y)) - self.center) / self.scale;
            (p.x, p.y)
        };
        let number = |n: u8, x: f32, y: f32, r: f32, name: &'static str| {
            let (x, y) = on_handle(x, y);
            self.round(x, y, r, s.pressed(btn::NUMBERED + n - 1), None, Sign::Text(name));
        };
        // The hat, with four buttons around it.
        number(5, -0.170, -0.845, 0.052, "5");
        number(6, 0.160, -0.860, 0.052, "6");
        number(3, -0.160, -0.690, 0.052, "3");
        number(4, 0.150, -0.700, 0.052, "4");
        let (x, y) = on_handle(-0.005, -0.790);
        self.socket(x, y, 0.080, -0.60);
        let hat = [btn::RIGHT, btn::LEFT, btn::DOWN, btn::UP].map(|b| f32::from(s.pressed(b)));
        let (hx, hy) = (hat[0] - hat[1], hat[2] - hat[3]);
        let moved = hx != 0.0 || hy != 0.0;
        self.round(x + hx * 0.026, y + hy * 0.026, 0.056, moved, None, Sign::None);
        number(1, 0.215, -0.560, 0.060, "1");
        number(2, -0.215, -0.440, 0.058, "2");
    }

    fn fightstick(&self, s: &PadState, lever: Stick) {
        self.case([-0.995, 0.995], [-0.580, 0.580], 0.060, 0.0);
        // The panel with the controls is a separate plate.
        self.case([-0.945, 0.945], [-0.430, 0.530], 0.030, -0.22);
        for (x, y) in [(-0.915, -0.400), (0.915, -0.400), (-0.915, 0.500), (0.915, 0.500)] {
            self.screw(x, y);
        }
        let k = self.skin;
        let (x, y) = (-0.560, 0.030);
        // Dust cover, shaft and ball top.
        self.p.circle(self.at(x + lever.x * 0.020, y - lever.y * 0.020), 0.130 * self.scale, k.part, self.stroke(false));
        let top = self.at(x + lever.x * 0.105, y - lever.y * 0.105);
        self.p.line_segment([self.at(x, y), top], Stroke::new(0.045 * self.scale, mix(k.part_line, k.cap, 0.3)));
        let held = lever.magnitude() > 0.3;
        let own = self.own(RED).map(|c| if held { mix(c, Color32::WHITE, 0.3) } else { c });
        let ball = own.unwrap_or(if held { k.on } else { k.cap });
        let r = 0.112 * self.scale;
        self.p.circle(top, r, ball, Stroke::new(k.width, if held { k.on_line } else { k.part_line }));
        self.p.circle_filled(top - vec2(r, r) * 0.32, r * 0.24, mix(ball, Color32::WHITE, 0.35));
        let row = [(0.030, -0.100), (0.245, -0.195), (0.465, -0.195), (0.685, -0.150)];
        for (i, (x, y)) in row.into_iter().enumerate() {
            let (up, low) = (FIGHTING[i], FIGHTING[i + 4]);
            self.arcade(x, y, 0.094, s.pressed(up.0), up.1);
            let pulled = low.0 == btn::R2 && s.rt > 0.3 || low.0 == btn::L2 && s.lt > 0.3;
            self.arcade(x - 0.040, y + 0.232, 0.094, s.pressed(low.0) || pulled, low.1);
        }
        for (x, b) in [(0.560, btn::SELECT), (0.690, btn::START), (0.820, btn::GUIDE)] {
            self.round(x, -0.505, 0.032, s.pressed(b), None, Sign::None);
        }
    }

    /// A button as on arcade machines: a wide rim around the part that moves.
    fn arcade(&self, x: f32, y: f32, r: f32, on: bool, name: &str) {
        self.socket(x, y, r * 1.10, -0.65);
        self.p.circle(self.at(x, y), r * self.scale, self.flat_tone(-0.12), self.gap());
        let (fill, line, ink) = self.button_colors(on, None);
        self.p.circle(self.at(x, y), r * 0.80 * self.scale, fill, line);
        self.sign(self.at(x, y), r * 0.86 * self.scale, Sign::Text(name), ink);
    }

    fn leverless(&self, s: &PadState, held: impl Fn(u8) -> bool) {
        self.case([-0.995, 0.995], [-0.460, 0.460], 0.055, 0.0);
        self.case([-0.965, 0.965], [-0.430, 0.430], 0.040, -0.30);
        for (x, y) in [(-0.915, -0.385), (0.915, -0.385), (-0.915, 0.385), (0.915, 0.385)] {
            self.screw(x, y);
        }
        // Measured on the Snack Box Micro.
        let at = |x: f32, y: f32| ((x - 513.0) / 513.0, (y - 182.0) * 1.25 / 513.0);
        for (b, x, y, dx, dy) in [(btn::LEFT, 235.0, 80.0, -1.0, 0.0), (btn::DOWN, 350.0, 80.0, 0.0, 1.0), (btn::RIGHT, 443.0, 118.0, 1.0, 0.0), (btn::UP, 497.0, 268.0, 0.0, -1.0)] {
            let (x, y) = at(x, y);
            let r = if b == btn::UP { 0.112 } else { 0.086 };
            self.arcade(x, y, r, held(b), "");
            let (_, _, ink) = self.button_colors(held(b), None);
            self.sign(self.at(x, y), r * 0.80 * self.scale, Sign::Arrow(dx, dy), ink);
        }
        let places = [(540.0, 88.0), (645.0, 50.0), (741.0, 52.0), (855.0, 75.0), (540.0, 165.0), (645.0, 125.0), (758.0, 125.0), (872.0, 152.0)];
        for ((b, name), (x, y)) in FIGHTING.into_iter().zip(places) {
            let (x, y) = at(x, y);
            let pulled = b == btn::R2 && s.rt > 0.3 || b == btn::L2 && s.lt > 0.3;
            self.arcade(x, y, 0.086, s.pressed(b) || pulled, name);
        }
        // The small buttons sit in a module at the upper edge.
        self.case([-0.700, 0.060], [-0.445, -0.350], 0.030, -0.05);
        for (x, b) in [(-0.560, btn::START), (-0.470, btn::SELECT), (-0.410, btn::GUIDE), (-0.350, btn::L3), (-0.265, btn::R3)] {
            self.round(x, -0.397, 0.020, s.pressed(b), None, Sign::None);
        }
    }

    fn box_buttons(&self, art: &BoxArt, keys: u32, pad: &Pad) {
        for c in art.caps {
            let (own, sign) = match c.key {
                Key::L => (GREY, Sign::Text("L")),
                Key::R => (GREY, Sign::Text("R")),
                Key::X => (GREY, Sign::Text("X")),
                Key::Y => (GREY, Sign::Text("Y")),
                Key::Z => (PURPLE, Sign::Text("Z")),
                Key::A => (GREEN, Sign::Text("A")),
                Key::B => (RED, Sign::Text("B")),
                Key::Start => (GREY, Sign::Text("ST")),
                Key::ModX => (GREY, Sign::Text("MX")),
                Key::ModY => (GREY, Sign::Text("MY")),
                Key::LightShield => (GREY, Sign::Text("LS")),
                Key::MidShield => (GREY, Sign::Text("MS")),
                Key::Left => (GREY, Sign::Arrow(-1.0, 0.0)),
                Key::Right => (GREY, Sign::Arrow(1.0, 0.0)),
                Key::Up => (GREY, Sign::Arrow(0.0, -1.0)),
                Key::Down => (GREY, Sign::Arrow(0.0, 1.0)),
                Key::CLeft => (YELLOW, Sign::Arrow(-1.0, 0.0)),
                Key::CRight => (YELLOW, Sign::Arrow(1.0, 0.0)),
                Key::CUp => (YELLOW, Sign::Arrow(0.0, -1.0)),
                Key::CDown => (YELLOW, Sign::Arrow(0.0, 1.0)),
                Key::Extra => (GREY, Sign::None),
            };
            let sign = if pad.fighting { fighting_sign(c.key) } else { sign };
            let (on, r) = (keys >> c.key as u32 & 1 == 1, art.radius);
            self.socket(c.x, c.y, r * 1.10, -0.70);
            self.p.circle(self.at(c.x, c.y), r * self.scale, self.flat_tone(-0.15), self.gap());
            let (fill, line, ink) = self.button_colors(on, self.own(own));
            self.p.circle(self.at(c.x, c.y), r * 0.82 * self.scale, fill, line);
            self.sign(self.at(c.x, c.y), r * 0.88 * self.scale, sign, ink);
        }
    }

    /// Half a box controller next to a real GameCube controller, which is strapped to a board.
    fn cubstraption(&self, raw: &PadState, s: &PadState, pad: &Pad, path: Option<&Outline>) {
        let board = plate(pos2(-0.460, 0.110), vec2(0.360, 0.385), 0.050);
        let fill = if self.skin.body.is_some() { self.flat_tone(-0.55) } else { Color32::TRANSPARENT };
        self.p.add(Shape::convex_polygon(self.all(&board), fill, self.gap()));
        for row in 0..4 {
            self.dots((0..7).map(|i| (-0.755 + i as f32 * 0.0745, 0.265 + row as f32 * 0.058)), 0.011);
        }
        self.case([-0.100, 0.990], [-0.470, 0.470], 0.065, 0.0);
        for (x, y) in [(-0.040, -0.415), (0.243, -0.425), (0.810, -0.430), (0.030, 0.425), (0.845, 0.420)] {
            self.screw(x, y);
        }
        if let Some(art) = box_art(pad.shape) {
            self.box_buttons(art, pad.keys(raw), pad);
        }
        // Only the left part of the mounted controller is in use.
        let k = 0.462;
        let left = Canvas { p: self.p, skin: self.skin, center: self.at(-0.535, -0.140), scale: self.scale * k, span: [-0.75, 0.75] };
        let mut half = s.clone();
        let right = [btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH, btn::R1, btn::R2];
        half.buttons &= !right.iter().fold(0u128, |m, b| m | 1 << b);
        (half.rt, half.right) = (0.0, Stick::default());
        left.gamecube(&half, &pad.with_family(Family::GameCube), [path, None]);
    }
}

/// How far the pedals of a wheel are pressed, with their names. XInput wheels send them as
/// triggers. For others, only the names of the axes are certain. Their pedals rest at the largest
/// value.
fn pedals(raw: &PadState, triggers: bool) -> Vec<(f32, &'static str)> {
    if triggers {
        return vec![(raw.lt, "Brake"), (raw.rt, "Gas")];
    }
    if raw.left == Stick::default() && raw.right == Stick::default() {
        return vec![(0.0, "Y"), (0.0, "Z"), (0.0, "Rz")];
    }
    vec![((1.0 + raw.left.y) / 2.0, "Y"), ((1.0 - raw.right.x) / 2.0, "Z"), ((1.0 + raw.right.y) / 2.0, "Rz")]
}

/// Upper row, then lower row, as on nearly all fightsticks.
const FIGHTING: [(u8, &str); 8] = [
    (btn::WEST, "X"), (btn::NORTH, "Y"), (btn::R1, "RB"), (btn::L1, "LB"), (btn::SOUTH, "A"), (btn::EAST, "B"), (btn::R2, "RT"), (btn::L2, "LT"),
];

fn fighting_sign(k: Key) -> Sign<'static> {
    match k {
        Key::Left => Sign::Arrow(-1.0, 0.0),
        Key::Right => Sign::Arrow(1.0, 0.0),
        Key::Down => Sign::Arrow(0.0, 1.0),
        Key::ModX => Sign::Arrow(0.0, -1.0),
        Key::B => Sign::Text("A"),
        Key::X => Sign::Text("B"),
        Key::Z => Sign::Text("RT"),
        Key::Up => Sign::Text("LT"),
        Key::R => Sign::Text("X"),
        Key::Y => Sign::Text("Y"),
        Key::LightShield => Sign::Text("RB"),
        Key::MidShield => Sign::Text("LB"),
        Key::Start => Sign::Text("ST"),
        Key::CLeft => Sign::Text("SE"),
        Key::CDown => Sign::Text("HO"),
        Key::ModY => Sign::Text("L3"),
        Key::A => Sign::Text("R3"),
        _ => Sign::None,
    }
}

/// Draws a controller as large as it fits into `rect`. `raw` is what it reported.
pub fn controller(p: &Painter, rect: Rect, raw: &PadState, pad: &Pad, skin: &Skin, paths: Option<[&Outline; 2]>) {
    let space = extent(pad.shape);
    let scale = (rect.width() / space.width()).min(rect.height() / space.height());
    let c = &Canvas { p, skin, center: rect.center() - space.center().to_vec2() * scale, scale, span: [space.top(), space.bottom()] };
    let paths = [paths.map(|p| p[0]), paths.map(|p| p[1])];
    let mut s = pad.named(raw);
    let extra = |b: u8| pad.pressed(raw, b);
    if c.compact(raw, &s, pad, paths) {
        return;
    }
    match pad.shape {
        Form::Xbox360 => c.xbox_360(&s, paths),
        Form::XboxElite2 => c.elite(&s, extra, paths),
        Form::DualSense => c.dualsense(&s, false, paths),
        Form::DualSenseEdge => c.dualsense(&s, true, paths),
        Form::DualShock4 => c.dualshock_4(&s, paths),
        Form::DualShock3 => c.dualshock_3(&s, paths),
        Form::SwitchPro => c.switch_pro(&s, paths),
        Form::SteamDeck => c.steam_deck(&s, extra, paths),
        Form::SteamController => c.steam_controller(&s, paths),
        Form::SteamController2 => c.steam_controller_2(&s, extra, paths),
        Form::JoyCons => c.joy_cons(&s, paths),
        Form::LogitechF310 => c.f310(&s, paths),
        Form::Ultimate2C => c.ultimate_2c(&s, extra, paths),
        Form::Vader5Pro => c.vader(&s, extra, paths),
        Form::Sn30Pro => c.sn30_pro(&s, paths),
        Form::GameCube | Form::GcUltimate => c.gamecube(&s, pad, paths),
        Form::N64 => c.n64(raw, &s, pad, paths),
        Form::Snes | Form::Nes | Form::MegaDrive => {
            for b in [btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT] {
                s.set(b, pad.direction(raw, b));
            }
            match pad.shape {
                Form::Nes => c.nes(&s),
                Form::Snes => c.snes(&s),
                _ => c.mega_drive(&s),
            }
        }
        Form::Wheel => c.wheel(raw, &s, pad.has_triggers),
        Form::FlightStick => c.flight_stick(raw, &s),
        Form::Fightstick => {
            let on = |b: u8| f32::from(pad.direction(raw, b));
            let lever = Stick { x: on(btn::RIGHT) - on(btn::LEFT), y: on(btn::UP) - on(btn::DOWN) };
            let m = lever.magnitude().max(1.0);
            c.fightstick(&s, Stick { x: lever.x / m, y: lever.y / m });
        }
        Form::Leverless => c.leverless(&s, |b| pad.direction(raw, b)),
        Form::Cubstraption => c.cubstraption(raw, &s, pad, paths[0]),
        Form::Frame1 | Form::Plateau => {
            if let Some(art) = box_art(pad.shape) {
                let h = art.half_height - 0.012;
                c.case([-0.99, 0.99], [-h, h], 0.050, 0.0);
                c.box_buttons(art, pad.keys(raw), pad);
            }
        }
        _ => c.xbox(&s, pad.family, paths),
    }
}

/// Numbers and names in solid boxes, which survive a chroma key.
pub fn value_boxes(p: &Painter, area: Rect, values: &[(String, String)], k: &Skin) {
    if values.is_empty() {
        return;
    }
    let n = values.len() as f32;
    let gap = area.width() * 0.015;
    let w = ((area.width() - gap * (n - 1.0)) / n).min(area.height() * 4.4);
    let total = w * n + gap * (n - 1.0);
    let fill = k.body.map_or(k.part, |b| mix(b[0], b[1], 0.7));
    for (i, (name, value)) in values.iter().enumerate() {
        let r = Rect::from_min_size(
            pos2(area.center().x - total / 2.0 + i as f32 * (w + gap), area.top()),
            vec2(w, area.height()),
        );
        p.rect(r, (r.height() * 0.24) as u8, fill, Stroke::new(k.width * 0.8, k.line), StrokeKind::Inside);
        let ink = if super::theme::contrast(Color32::WHITE, fill) >= super::theme::contrast(Color32::BLACK, fill) { Color32::WHITE } else { Color32::BLACK };
        // The text gets smaller when it does not fit.
        let fit = |text: &str, size: f32, c: Color32| {
            let g = p.layout_no_wrap(tr(text), semibold(size), c);
            let room = w * 0.90;
            if g.size().x > room { p.layout_no_wrap(tr(text), semibold(size * room / g.size().x), c) } else { g }
        };
        let (name, value) = (fit(name, r.height() * 0.24, mix(ink, fill, 0.30)), fit(value, r.height() * 0.42, ink));
        let y = |t: f32, g: &Galley| pos2(r.center().x - g.size().x / 2.0, lerp(r.top()..=r.bottom(), t) - g.size().y / 2.0);
        p.galley(y(0.26, &name), name, ink);
        p.galley(y(0.65, &value), value, ink);
    }
}

/// The same boxes as large as the area allows, in as many rows as fit best.
pub fn value_grid(p: &Painter, area: Rect, values: &[(String, String)], k: &Skin) {
    let n = values.len();
    let gap = area.width().min(area.height()) * 0.04;
    let height = |columns: usize| {
        let rows = n.div_ceil(columns) as f32;
        let w = (area.width() - gap * (columns as f32 - 1.0)) / columns as f32;
        ((area.height() - gap * (rows - 1.0)) / rows).min(w * 0.40)
    };
    let Some(columns) = (1..=n).max_by(|a, b| height(*a).total_cmp(&height(*b))) else { return };
    let (h, rows) = (height(columns), n.div_ceil(columns) as f32);
    let top = area.center().y - (h * rows + gap * (rows - 1.0)) / 2.0;
    for (i, line) in values.chunks(columns).enumerate() {
        // All boxes get the same width, also in a last row that is not full.
        let w = (h * 4.4).min((area.width() - gap * (columns as f32 - 1.0)) / columns as f32);
        let w = w * line.len() as f32 + gap * (line.len() as f32 - 1.0);
        let y = top + i as f32 * (h + gap);
        value_boxes(p, Rect::from_center_size(pos2(area.center().x, y + h / 2.0), vec2(w, h)), line, k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Motion;

    /// Everything that is drawn for one controller state.
    fn shapes_of(pad: &Pad, s: &PadState) -> Vec<Shape> {
        let ctx = Context::default();
        super::super::theme::install_fonts(&ctx);
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let mut out = ctx.run_ui(RawInput { screen_rect: Some(rect), ..Default::default() }, |ui| {
            controller(ui.painter(), rect, s, pad, &Skin::app(false), None);
        });
        out.textures_delta.clear();
        out.shapes.into_iter().map(|s| s.shape).collect()
    }

    #[test]
    fn drawings_fit_their_frame() {
        for shape in Form::ALL {
            let e = extent(shape);
            let (w, h) = if shape.is_compact() { (0.8, 0.25) } else { (1.99, 0.8) };
            assert!((w..2.25).contains(&e.width()) && (h..2.2).contains(&e.height()), "{shape:?} {e:?}");
            let pad = Pad::sample(shape, Family::XboxSeries);
            let mut s = PadState { lt: 1.0, rt: 1.0, ..Default::default() };
            s.buttons = (1 << btn::COUNT.min(40)) - 1;
            (s.left, s.right) = (Stick { x: -0.7, y: 0.7 }, Stick { x: 0.7, y: -0.7 });
            let frame = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)).expand(6.0);
            for drawn in shapes_of(&pad, &s) {
                let b = drawn.visual_bounding_rect();
                assert!(!b.is_positive() || frame.contains_rect(b), "{shape:?} leaves its frame: {b:?}");
            }
        }
    }

    /// Every button that can be set by hand must change the picture.
    #[test]
    fn every_button_lights_up() {
        for shape in Form::ALL {
            let pad = Pad::sample(shape, Family::XboxSeries);
            let calm = shapes_of(&pad, &PadState::default());
            for (spot, name) in pad.spots() {
                let mut lit = pad.clone();
                lit.wanted = Some(spot);
                assert!(shapes_of(&lit, &PadState::default()) != calm, "{shape:?}: {name}");
            }
        }
    }

    #[test]
    fn sticks_and_triggers_move() {
        for shape in Form::ALL {
            let pad = Pad::sample(shape, Family::XboxSeries);
            let calm = shapes_of(&pad, &PadState::default());
            let s = PadState { left: Stick { x: 1.0, y: 0.0 }, motion: Some(Motion { gyro: [0.0; 3], accel: [0.0; 3] }), ..Default::default() };
            assert!(shapes_of(&pad, &s) != calm, "{shape:?}: left stick");
        }
    }

    #[test]
    #[ignore = "writes pictures to look at"]
    fn pictures_of_all_layouts() {
        let only = std::env::var("PADVOID_ONLY").unwrap_or_default();
        let shapes: Vec<Form> = Form::ALL.into_iter().filter(|s| only.is_empty() || only.split(',').any(|o| format!("{s:?}") == o)).collect();
        std::thread::scope(|scope| {
            for part in shapes.chunks(shapes.len().div_ceil(8).max(1)) {
                scope.spawn(move || {
                    for shape in part {
                        let mut s = PadState { rt: 0.55, ..Default::default() };
                        (s.left, s.right) = (Stick { x: -0.5, y: 0.4 }, Stick { x: 0.0, y: 0.0 });
                        s.set(btn::SOUTH, true);
                        s.set(btn::L1, true);
                        s.set(btn::UP, true);
                        if *shape == Form::Wheel {
                            s.left.x = -0.04;
                        }
                        let real = std::env::var_os("PADVOID_REAL").is_some();
                        let family = match std::env::var("PADVOID_FAMILY").as_deref() {
                            Ok("sony") => Family::DualSense,
                            Ok("switch") => Family::SwitchPro,
                            Ok("cube") => Family::GameCube,
                            _ => Family::XboxSeries,
                        };
                        let size = [900, 700];
                        let rgb = super::super::picture::render(size, 1.0, 2, |ui| {
                            let r = ui.max_rect();
                            ui.painter().rect_filled(r, 0, super::super::theme::pal().card);
                            controller(ui.painter(), r.shrink(20.0), &s, &Pad::sample(*shape, family), &Skin::app(real), None);
                        });
                        super::super::picture::save(&format!("{shape:?}"), size, &rgb);
                    }
                });
            }
        });
    }
}
