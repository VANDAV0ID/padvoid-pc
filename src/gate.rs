//! What surrounds a stick: the gate that stops it, the notches in that gate, and the deadzone in
//! the middle, where a controller or a game ignores it.

use crate::layouts::Shape;
use crate::model::{Family, Stick};
use crate::smash::{DEAD, FULL, Scale};
use crate::stick::{BINS, Outline};
use serde::{Deserialize, Serialize};

/// The opening in the shell, or the area in which the controller reports positions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Gate {
    #[default]
    Auto,
    Circle,
    /// A round opening with eight small notches, as on replacement rings.
    Notched,
    GameCube,
    N64,
    Square,
    /// Between a circle and a square, as many round sticks report it.
    Rounded,
    Diamond,
}

impl Gate {
    pub const ALL: [Gate; 7] = [Gate::Circle, Gate::Notched, Gate::GameCube, Gate::N64, Gate::Square, Gate::Rounded, Gate::Diamond];

    pub fn label(self) -> &'static str {
        match self {
            Gate::Auto => "Automatic",
            Gate::Circle => "Circle",
            Gate::Notched => "Circle, 8 notches",
            Gate::GameCube => "GameCube, 8 notches",
            Gate::N64 => "Nintendo 64, 8 notches",
            Gate::Square => "Square, 4 corners",
            Gate::Rounded => "Rounded square",
            Gate::Diamond => "Diamond, 4-way",
        }
    }

    /// Corners in degrees and their distance from the center, when "right" is at 1.0.
    fn corners(self) -> Vec<(f32, f32)> {
        let eight = |diagonal: f32| (0..8).map(|i| (i as f32 * 45.0, if i % 2 == 0 { 1.0 } else { diagonal })).collect();
        match self {
            Gate::GameCube => eight(1.0),
            // Nintendo's manual gives 61 to 63 units straight and 45 to 47 on each axis diagonally.
            Gate::N64 => eight(46.0 / 62.0 * std::f32::consts::SQRT_2),
            Gate::Square => (0..4).map(|i| (45.0 + i as f32 * 90.0, std::f32::consts::SQRT_2)).collect(),
            Gate::Diamond => (0..4).map(|i| (i as f32 * 90.0, 1.0)).collect(),
            Gate::Auto | Gate::Circle | Gate::Notched | Gate::Rounded => Vec::new(),
        }
    }

    /// How far the stick gets in a direction.
    pub fn reach(self, angle: f32) -> f32 {
        let a = angle.rem_euclid(360.0);
        if self == Gate::Rounded {
            let (s, c) = a.to_radians().sin_cos();
            return (c.powi(4) + s.powi(4)).powf(-0.25);
        }
        let corners = self.corners();
        let n = corners.len();
        for i in 0..n {
            let ((a0, r0), (a1, r1)) = (corners[i], corners[(i + 1) % n]);
            let (from, to) = ((a - a0).rem_euclid(360.0), (a1 - a0).rem_euclid(360.0));
            if from <= to {
                // Where the ray meets the straight line between two corners.
                let (f, t) = (from.to_radians(), to.to_radians());
                return r0 * r1 * t.sin() / (r0 * f.sin() + r1 * (t - f).sin());
            }
        }
        1.0
    }

    /// The outline as directions and distances.
    pub fn path(self) -> Vec<(f32, f32)> {
        let corners = self.corners();
        if corners.is_empty() { (0..120).map(|i| i as f32 * 3.0).map(|a| (a, self.reach(a))).collect() } else { corners }
    }

    /// The longest reach.
    pub fn longest(self) -> f32 {
        match self {
            Gate::Rounded => self.reach(45.0),
            _ => self.corners().iter().map(|c| c.1).fold(1.0, f32::max),
        }
    }

    /// Directions in which the stick comes to rest in a corner.
    pub fn notches(self) -> Vec<f32> {
        match self {
            Gate::Notched => (0..8).map(|i| i as f32 * 45.0).collect(),
            _ => self.corners().iter().map(|c| c.0).collect(),
        }
    }

    /// The shape that fits a traced edge best, whatever its size. A circle, unless another shape is
    /// clearly better.
    fn traced(edge: &Outline) -> Gate {
        let misfit = |g: Gate| {
            let ratios: Vec<f32> =
                (0..BINS).filter(|i| edge.0[*i] > 0.0).map(|i| edge.0[i] / g.reach((i as f32 + 0.5) * 360.0 / BINS as f32)).collect();
            let mean = ratios.iter().sum::<f32>() / ratios.len().max(1) as f32;
            (ratios.iter().map(|r| (r / mean - 1.0).powi(2)).sum::<f32>() / ratios.len().max(1) as f32).sqrt()
        };
        let circle = misfit(Gate::Circle);
        [Gate::GameCube, Gate::Square, Gate::Rounded, Gate::Diamond]
            .into_iter()
            .map(|g| (g, misfit(g)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|(_, m)| *m < circle * 0.62)
            .map_or(Gate::Circle, |b| b.0)
    }

    /// The gate of a controller, from the edge once it has been rolled, and from its type before.
    pub fn detect(shape: Shape, family: Family, right: bool, edge: &Outline) -> Gate {
        let known = match shape.model() {
            Shape::N64 => Gate::N64,
            Shape::GameCube | Shape::GcUltimate => Gate::GameCube,
            // One half of it is a real GameCube controller.
            Shape::Cubstraption if !right => Gate::GameCube,
            _ if matches!(family, Family::GameCube | Family::GcUltimate) && !shape.is_box() => Gate::GameCube,
            _ => Gate::Circle,
        };
        if known != Gate::Circle || shape.is_box() || !edge.complete() {
            return known;
        }
        Gate::traced(edge)
    }
}

/// The area in the middle that counts as no movement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dead {
    #[default]
    Auto,
    Off,
    Round,
    /// Each axis on its own. Small tilts beside a straight direction are straightened as well.
    Square,
}

impl Dead {
    pub const ALL: [Dead; 3] = [Dead::Off, Dead::Round, Dead::Square];

    pub fn label(self) -> &'static str {
        match self {
            Dead::Auto => "Automatic",
            Dead::Off => "None",
            Dead::Round => "Round",
            Dead::Square => "Square",
        }
    }
}

/// The user's choice for one stick.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StickSetup {
    pub gate: Gate,
    pub dead: Dead,
    /// Size of the deadzone when it is set by hand.
    pub size: f32,
}

impl Default for StickSetup {
    fn default() -> Self {
        // Microsoft's recommendation for the left stick is 7849 of 32767.
        Self { gate: Gate::Auto, dead: Dead::Auto, size: 0.24 }
    }
}

/// Finds the deadzone that a controller applies itself: positions it never reports.
#[derive(Clone, Copy, Debug)]
pub struct Hole {
    last: Stick,
    seen: u32,
    axis: f32,
    tilt: f32,
}

impl Default for Hole {
    fn default() -> Self {
        Self { last: Stick::default(), seen: 0, axis: f32::MAX, tilt: f32::MAX }
    }
}

impl Hole {
    /// An 8-bit axis rests beside its middle.
    const ZERO: f32 = 0.006;
    const NEEDED: u32 = 80;

    pub fn update(&mut self, s: Stick) {
        let m = s.magnitude();
        if s == self.last || m > 0.6 {
            return;
        }
        self.last = s;
        for v in [s.x.abs(), s.y.abs()] {
            if v > Self::ZERO {
                self.axis = self.axis.min(v);
            }
        }
        if m > Self::ZERO * 1.5 {
            self.tilt = self.tilt.min(m);
            self.seen = self.seen.saturating_add(1);
        }
    }

    pub fn found(&self) -> Option<(Dead, f32)> {
        if self.seen < Self::NEEDED {
            None
        } else if self.axis > 0.04 {
            Some((Dead::Square, self.axis))
        } else if self.tilt > 0.05 {
            Some((Dead::Round, self.tilt))
        } else {
            Some((Dead::Off, 0.0))
        }
    }
}

/// Everything that is drawn around one stick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surround {
    pub gate: Gate,
    /// What "right" at the edge reads as. GameCube controllers do not use the whole range.
    pub scale: f32,
    pub dead: Dead,
    pub size: f32,
}

impl Default for Surround {
    fn default() -> Self {
        Self { gate: Gate::Circle, scale: 1.0, dead: Dead::Off, size: 0.0 }
    }
}

/// How near a direction has to be to count as "in the notch".
const NOTCH_WIDTH: f32 = 5.0;

impl Surround {
    pub fn new(setup: StickSetup, shape: Shape, family: Family, right: bool, units: Scale, edge: &Outline, hole: &Hole) -> Self {
        let gate = if setup.gate == Gate::Auto { Gate::detect(shape, family, right, edge) } else { setup.gate };
        // A GameCube stick reaches about 100 units, and a box controller sends 80.
        let nominal = match units {
            Scale::Full => 1.0,
            s => s.position(if shape.is_box() { FULL } else { 100.0 }),
        };
        let scale = if edge.complete() {
            let ratios = (0..BINS).filter(|i| edge.0[*i] > 0.0).map(|i| edge.0[i] / gate.reach((i as f32 + 0.5) * 360.0 / BINS as f32));
            let mut ratios: Vec<f32> = ratios.collect();
            ratios.sort_by(f32::total_cmp);
            ratios[ratios.len() / 2]
        } else {
            nominal
        };
        let (dead, size) = match setup.dead {
            // Melee's own deadzone matters more there than what the controller does.
            Dead::Auto if shape.has_gamecube_names() || matches!(family, Family::GameCube | Family::GcUltimate) => (Dead::Square, units.position(DEAD)),
            Dead::Auto => hole.found().unwrap_or((Dead::Off, 0.0)),
            d => (d, setup.size),
        };
        Self { gate, scale, dead, size }
    }

    /// The notch the stick is in.
    pub fn notch(&self, s: Stick) -> Option<f32> {
        let (a, m) = (s.angle(), s.magnitude());
        let apart = |n: f32| ((a - n + 540.0).rem_euclid(360.0) - 180.0).abs();
        self.gate.notches().into_iter().find(|n| apart(*n) <= NOTCH_WIDTH && m >= self.gate.reach(*n) * self.scale * 0.94)
    }

    /// Which axes the deadzone sets to zero.
    pub fn ignored(&self, s: Stick) -> [bool; 2] {
        match self.dead {
            Dead::Auto | Dead::Off => [false; 2],
            Dead::Round => [s.magnitude() < self.size; 2],
            Dead::Square => [s.x.abs() < self.size, s.y.abs() < self.size],
        }
    }

    /// How far the traced corners lie beside the usual directions: the worst one, as its direction
    /// and the difference in degrees. Nothing if the edge has no corners.
    pub fn worst_notch(&self, edge: &Outline) -> Option<(f32, f32)> {
        if !edge.complete() || self.gate == Gate::Notched || Gate::traced(edge) == Gate::Circle {
            return None;
        }
        let off = |n: f32| {
            // The corner is where both straight sides meet, so it has the longest reach. Several bins
            // of nearly the same length are averaged.
            let near: Vec<(f32, f32)> = (-7..=7).map(|d| d as f32 * 2.0).filter_map(|d| edge.at(n + d).map(|r| (d, r))).collect();
            let top = near.iter().map(|p| p.1).fold(0.0, f32::max);
            let best: Vec<f32> = near.iter().filter(|p| p.1 >= top * 0.994).map(|p| p.0).collect();
            // A bin holds two degrees, so its middle is one degree further.
            best.iter().sum::<f32>() / best.len().max(1) as f32 + 1.0
        };
        self.gate.notches().into_iter().map(|n| (n, off(n))).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
    }
}

/// The name of one of the eight main directions.
pub fn direction(angle: f32) -> &'static str {
    ["Right", "Up right", "Up", "Up left", "Left", "Down left", "Down", "Down right"][(angle / 45.0).round() as usize % 8]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_1_SQRT_2, SQRT_2};

    fn at(angle: f32, m: f32) -> Stick {
        let (y, x) = angle.to_radians().sin_cos();
        Stick { x: x * m, y: y * m }
    }

    /// An edge with this shape, size and unevenness.
    fn edge(g: Gate, scale: f32, noise: f32) -> Outline {
        let mut o = Outline::default();
        for (i, v) in o.0.iter_mut().enumerate() {
            let wobble = ((i * 7919 % 100) as f32 / 50.0 - 1.0) * noise;
            *v = g.reach((i as f32 + 0.5) * 2.0) * scale * (1.0 + wobble);
        }
        o
    }

    #[test]
    fn gates_reach_as_far_as_their_corners() {
        assert_eq!(Gate::Circle.reach(33.0), 1.0);
        assert!((Gate::Square.reach(0.0) - 1.0).abs() < 1e-5 && (Gate::Square.reach(45.0) - SQRT_2).abs() < 1e-3);
        assert!((Gate::Square.reach(359.0) - 1.0).abs() < 1e-3 && (Gate::Square.reach(225.0) - SQRT_2).abs() < 1e-3);
        assert!((Gate::GameCube.reach(22.5) - 0.9239).abs() < 1e-3 && (Gate::GameCube.reach(315.0) - 1.0).abs() < 1e-5);
        assert!((Gate::Diamond.reach(45.0) - FRAC_1_SQRT_2).abs() < 1e-3);
        assert!(Gate::N64.reach(45.0) > 1.04 && Gate::N64.reach(90.0) < 1.001);
        for g in Gate::ALL {
            let far = (0..720).map(|i| g.reach(i as f32 / 2.0)).fold(0.0, f32::max);
            assert!((far - g.longest()).abs() < 1e-3, "{g:?}: {far}");
        }
    }

    #[test]
    fn the_traced_edge_shows_the_gate() {
        for g in [Gate::Circle, Gate::GameCube, Gate::Square, Gate::Rounded, Gate::Diamond] {
            for (scale, noise) in [(1.0, 0.0), (0.78, 0.01), (1.04, 0.015)] {
                assert_eq!(Gate::detect(Shape::Xbox, Family::Generic, false, &edge(g, scale, noise)), g, "scale {scale}, noise {noise}");
            }
        }
        assert_eq!(Gate::detect(Shape::Xbox, Family::Generic, false, &edge(Gate::Circle, 1.0, 0.06)), Gate::Circle);
        assert_eq!(Gate::detect(Shape::Xbox, Family::Generic, false, &Outline::default()), Gate::Circle, "a circle is the default");
        assert_eq!(Gate::detect(Shape::N64, Family::Generic, false, &Outline::default()), Gate::N64);
        assert_eq!(Gate::detect(Shape::Xbox, Family::GameCube, false, &Outline::default()), Gate::GameCube);
        assert_eq!(Gate::detect(Shape::Cubstraption, Family::Generic, true, &Outline::default()), Gate::Circle);
    }

    #[test]
    fn notches_light_up_only_at_the_edge() {
        let s = Surround { gate: Gate::GameCube, scale: 0.8, ..Default::default() };
        assert_eq!(s.notch(at(46.0, 0.80)), Some(45.0));
        assert_eq!(s.notch(at(358.0, 0.79)), Some(0.0));
        assert_eq!(s.notch(at(45.0, 0.60)), None);
        assert_eq!(s.notch(at(22.0, 0.80)), None);
        assert_eq!(Surround::default().notch(at(45.0, 1.0)), None, "a circle has no notches");
    }

    #[test]
    fn a_square_deadzone_works_on_each_axis() {
        let s = Surround { dead: Dead::Square, size: 0.25, ..Default::default() };
        assert_eq!(s.ignored(Stick { x: 0.2, y: 0.9 }), [true, false]);
        assert_eq!(s.ignored(Stick { x: 0.2, y: 0.2 }), [true, true]);
        let r = Surround { dead: Dead::Round, size: 0.25, ..Default::default() };
        assert_eq!(r.ignored(Stick { x: 0.2, y: 0.2 }), [false, false]);
        assert_eq!(r.ignored(Stick { x: 0.1, y: 0.2 }), [true, true]);
    }

    #[test]
    fn the_controllers_own_deadzone_is_found() {
        let feed = |cut: fn(Stick) -> Stick| {
            let mut h = Hole::default();
            for i in 0..3000 {
                let a = i as f32 * 0.7;
                h.update(cut(at(a, (i % 100) as f32 / 100.0)));
            }
            h.found()
        };
        assert_eq!(feed(|s| s), Some((Dead::Off, 0.0)));
        let (d, size) = feed(|s| if s.magnitude() < 0.12 { Stick::default() } else { s }).unwrap();
        assert!(d == Dead::Round && (0.11..0.14).contains(&size), "{d:?} {size}");
        let (d, size) = feed(|s| {
            let cut = |v: f32| if v.abs() < 0.2 { 0.0 } else { v };
            Stick { x: cut(s.x), y: cut(s.y) }
        })
        .unwrap();
        assert!(d == Dead::Square && (0.19..0.22).contains(&size), "{d:?} {size}");
        assert_eq!(Hole::default().found(), None);
    }

    #[test]
    fn melee_units_give_the_size_on_every_way_to_connect() {
        let o = Outline::default();
        let s = |units| Surround::new(StickSetup::default(), Shape::GameCube, Family::GameCube, false, units, &o, &Hole::default());
        assert!((s(Scale::Adapter).scale - 1.0).abs() < 0.01 && (s(Scale::Adapter).size - 0.23).abs() < 0.01);
        assert!((s(Scale::Byte).scale - 0.788).abs() < 0.01 && (s(Scale::Byte).size - 0.184).abs() < 0.01);
        assert!((s(Scale::Full).size - 0.2875).abs() < 0.001 && s(Scale::Full).gate == Gate::GameCube);
        for units in [Scale::Full, Scale::Adapter, Scale::Byte, Scale::Box] {
            for v in [23.0, -56.0, 80.0] {
                assert_eq!(units.units(Stick { x: units.position(v), y: 0.0 }).x.round(), v, "{units:?}");
            }
        }
    }

    #[test]
    fn a_crooked_notch_is_measured() {
        let s = Surround { gate: Gate::GameCube, ..Default::default() };
        let (_, off) = s.worst_notch(&edge(Gate::GameCube, 1.0, 0.0)).unwrap();
        assert!(off.abs() <= 1.01, "{off}");
        // The corner at 45 degrees sits at 51 instead.
        let mut o = Outline::default();
        let corners = [(0.0, 51.0), (51.0, 90.0)];
        for (i, v) in o.0.iter_mut().enumerate() {
            let a = (i as f32 + 0.5) * 2.0;
            *v = Gate::GameCube.reach(a);
            for (from, to) in corners {
                if (from..to).contains(&a) {
                    let (f, t) = ((a - from).to_radians(), (to - from).to_radians());
                    *v = t.sin() / (f.sin() + (t - f).sin());
                }
            }
        }
        let (at, off) = s.worst_notch(&o).unwrap();
        assert!(at == 45.0 && (4.5..7.5).contains(&off), "{at} {off}");
        assert_eq!(s.worst_notch(&edge(Gate::Circle, 1.0, 0.01)), None, "a round edge has no corners");
    }
}
