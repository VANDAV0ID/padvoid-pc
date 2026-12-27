//! Drifts in Mario Kart Wii and Mario Kart World, at 60 frames per second.
//!
//! Mario Kart Wii follows the reimplementation of its physics (github.com/vabold/Kinoko). For
//! Mario Kart World nobody has published numbers, so only the tilt is judged there.

use super::{Grade, Hands, KartGame, Log, frames, keep, tilt};
use crate::frames::Frame;
use crate::model::Stick;
use std::collections::VecDeque;

pub const DRIFT: u32 = 1;

/// The game reads the stick in 15 levels, 7 to each side.
pub const LEVELS: f32 = 7.0;
/// More tilt towards the drift than this charges fast.
pub const LIMIT: f32 = 0.4;
/// The lowest level beyond the limit.
pub const SOFT: i32 = 3;
const SLOW: u32 = 2;
const FAST: u32 = 5;
/// The charge has to go beyond these for blue and orange sparks.
pub const BLUE: u32 = 270;
pub const ORANGE: u32 = 300;
/// The drift cannot begin earlier than this after the hop.
const HOP: i64 = 3;
/// From here on, a drift counts as an attempt.
const LEAST: i64 = 20;
/// In Mario Kart World, this much beyond the limit is still a soft drift.
pub const BAND: f32 = 0.12;
const TRACE: usize = 300;
pub const PAST: usize = 16;
/// Charge per frame below and beyond the limit.
pub const RATES: [u32; 2] = [SLOW, FAST];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sparks {
    #[default]
    None,
    Blue,
    Orange,
}

/// One frame for the curve.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Tilt towards the drift, or to the right while nobody drifts.
    pub tilt: f32,
    pub drifts: bool,
    pub fast: bool,
    pub sparks: Sparks,
}

#[derive(Clone, Debug, Default)]
pub struct Drift {
    pub game: KartGame,
    pub bike: bool,
    /// 1 to the right, -1 to the left, 0 while no drift runs.
    pub side: f32,
    hop: Option<i64>,
    pub length: i64,
    pub blue: u32,
    pub orange: u32,
    /// Frames since the best sparks of this vehicle.
    pub spare: i64,
    /// Frames at full rate, and in the soft range.
    pub fast: i64,
    pub soft: i64,
    /// Tilt towards the drift in this frame, as the game reads it.
    pub tilt: f32,
    pub sparks: Sparks,
    pub trace: VecDeque<Point>,
    /// How hard the vehicle turns in every frame of the last drift, for its line.
    pub turns: Vec<f32>,
    /// Share of the soft range in the last drifts.
    pub past: VecDeque<f32>,
    pub log: Log,
    hands: Hands,
    plan: i64,
}

/// The stick to the side as Mario Kart Wii reads it.
pub fn level(x: f32) -> i32 {
    (x * LEVELS).round().clamp(-LEVELS, LEVELS) as i32
}

/// How hard a drift turns, from 0.2 to 1, for a tilt towards the inside from -1 to 1.
pub fn turn(inside: f32) -> f32 {
    ((inside + 1.0) * 0.5 * 0.8 + 0.2).clamp(-1.0, 1.0)
}

/// Frames until the blue and the orange sparks at a constant tilt.
pub fn charge(fast: bool) -> (i64, i64) {
    let per = if fast { FAST } else { SLOW };
    let blue = i64::from(BLUE / per + 1);
    // The second charge begins in the same frame.
    (blue, blue - 1 + i64::from(ORANGE / per + 1))
}

impl Drift {
    pub fn new(game: KartGame, bike: bool) -> Self {
        Self { game, bike, ..Default::default() }
    }

    /// `limit` is the tilt from which Mario Kart World is assumed to charge fast.
    pub fn frame(&mut self, f: &Frame, limit: f32) {
        let x = tilt(f).x;
        let read = if self.game == KartGame::Wii { level(x) as f32 / LEVELS } else { x.clamp(-1.0, 1.0) };
        let down = f.held & DRIFT != 0;
        if f.down & DRIFT != 0 && self.side == 0.0 {
            self.hop = Some(0);
        }
        if let Some(t) = self.hop {
            // The side can still be chosen until the vehicle lands.
            if !down {
                self.hop = None;
            } else if t >= HOP && read.abs() > 0.1 {
                self.begin(read.signum());
            } else {
                self.hop = Some(t + 1);
            }
        }
        self.tilt = if self.side == 0.0 { read } else { read * self.side };
        if self.side != 0.0 {
            if down { self.charge(limit) } else { self.release() }
        }
        let fast = self.side != 0.0 && self.is_fast(limit);
        keep(&mut self.trace, Point { tilt: self.tilt, drifts: self.side != 0.0, fast, sparks: self.sparks }, TRACE);
    }

    fn begin(&mut self, side: f32) {
        (self.side, self.hop) = (side, None);
        (self.length, self.blue, self.orange, self.spare, self.fast, self.soft) = (0, 0, 0, 0, 0, 0);
        self.sparks = Sparks::None;
        self.turns.clear();
    }

    pub fn is_fast(&self, limit: f32) -> bool {
        match self.game {
            KartGame::Wii => self.tilt > LIMIT,
            KartGame::World => self.tilt >= limit,
        }
    }

    pub fn is_soft(&self, limit: f32) -> bool {
        match self.game {
            KartGame::Wii => level(self.tilt) == SOFT,
            KartGame::World => (limit..=limit + BAND).contains(&self.tilt),
        }
    }

    fn charge(&mut self, limit: f32) {
        self.length += 1;
        let fast = self.is_fast(limit);
        self.fast += i64::from(fast);
        self.soft += i64::from(self.is_soft(limit));
        if self.turns.len() < 2000 {
            self.turns.push(turn(self.tilt));
        }
        if self.game == KartGame::World {
            return;
        }
        let add = if fast { FAST } else { SLOW };
        if self.sparks == Sparks::Orange || self.sparks == Sparks::Blue && self.bike {
            self.spare += 1;
            return;
        }
        if self.sparks == Sparks::None {
            self.blue += add;
            if self.blue > BLUE {
                self.blue = BLUE;
                self.sparks = Sparks::Blue;
            }
        }
        if self.sparks == Sparks::Blue && !self.bike {
            self.orange += add;
            if self.orange > ORANGE {
                self.orange = ORANGE;
                self.sparks = Sparks::Orange;
            }
        }
    }

    /// Share of the drift in the soft range, from 0 to 1.
    pub fn share(&self) -> f32 {
        if self.length == 0 { 0.0 } else { self.soft as f32 / self.length as f32 }
    }

    pub fn share_fast(&self) -> f32 {
        if self.length == 0 { 0.0 } else { self.fast as f32 / self.length as f32 }
    }

    /// Frames until the next sparks if the stick stays where it is.
    pub fn left(&self, limit: f32) -> Option<i64> {
        let per = if self.is_fast(limit) { FAST } else { SLOW };
        match (self.game, self.sparks) {
            (KartGame::World, _) | (_, Sparks::Orange) => None,
            (_, Sparks::Blue) if self.bike => None,
            (_, Sparks::None) => Some(i64::from((BLUE - self.blue) / per + 1)),
            (_, Sparks::Blue) => Some(i64::from((ORANGE - self.orange) / per + 1)),
        }
    }

    fn release(&mut self) {
        self.side = 0.0;
        let (soft, fast) = (self.share() * 100.0, self.share_fast());
        let sparks = std::mem::take(&mut self.sparks);
        if self.length < LEAST {
            return;
        }
        let share = self.share();
        keep(&mut self.past, share, PAST);
        let soft_grade = if soft >= 90.0 { Grade::Perfect } else if fast >= 0.9 { Grade::Good } else { Grade::Miss };
        let text = match soft_grade {
            Grade::Perfect | Grade::Good => format!("{soft:.0}% soft, {:.0}% at full charge.", fast * 100.0),
            Grade::Miss => format!("Only {:.0}% at full charge.", fast * 100.0),
        };
        self.log.add("Soft drift", soft_grade, text);
        if self.game == KartGame::World {
            return;
        }
        let best = self.bike || sparks == Sparks::Orange;
        match sparks {
            Sparks::None => {
                let missing = i64::from((BLUE - self.blue) / FAST + 1);
                self.log.add("Mini-turbo", Grade::Miss, format!("Let go {} too early.", frames(missing)));
            }
            _ => {
                let what = if sparks == Sparks::Orange { "Orange" } else { "Blue" };
                let ideal = charge(true).0 + if sparks == Sparks::Orange { charge(true).1 - charge(true).0 } else { 0 };
                let late = self.length - ideal;
                let g = if best && late <= 6 { Grade::Perfect } else { Grade::Good };
                self.log.add("Mini-turbo", g, format!("{what} sparks, {} after the fastest way.", frames(late.max(0))));
            }
        }
    }

    pub fn act_out(&mut self, limit: f32) -> Frame {
        let t = self.plan;
        self.plan += 1;
        let (round, t) = (t / 190, t % 190);
        let soft = match self.game {
            KartGame::Wii => 0.44,
            KartGame::World => limit + 0.05,
        };
        let side = if round % 2 == 0 { 1.0 } else { -1.0 };
        let wobble = (t as f32 * 0.21).sin() * 0.03;
        let x = match (round % 3, t) {
            (_, 0..=5 | 145..) => 0.0,
            // Straight and hard, soft, and one that slips out of the range.
            (_, 6..=12) => 0.9,
            (1, _) => 0.95,
            (2, 60..=95) => soft - 0.2,
            _ => soft + wobble,
        };
        let length = if round % 4 == 3 { 72 } else { 126 };
        let held = if (6..6 + length).contains(&t) { DRIFT } else { 0 };
        self.hands.frame(held, Stick { x: x * side, y: 0.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drift(d: &mut Drift, h: &mut Hands, n: usize, held: u32, x: f32) {
        for _ in 0..n {
            let f = h.frame(held, Stick { x, y: 0.0 });
            d.frame(&f, 0.73);
        }
    }

    #[test]
    fn the_charge_takes_as_long_as_in_the_game() {
        assert_eq!((charge(true), charge(false)), ((55, 115), (136, 286)));
        for (x, fast) in [(0.43, true), (1.0, true), (0.3, false), (-1.0, false)] {
            let (mut d, mut h) = (Drift::new(KartGame::Wii, false), Hands::default());
            drift(&mut d, &mut h, 3, DRIFT, 1.0);
            while d.side == 0.0 {
                drift(&mut d, &mut h, 1, DRIFT, 1.0);
            }
            // Its first frame was at full tilt.
            let mut n = d.length;
            while d.sparks == Sparks::None {
                drift(&mut d, &mut h, 1, DRIFT, x);
                n += 1;
            }
            assert!((n - charge(fast).0).abs() <= 2, "{x}: {n}");
            while d.sparks == Sparks::Blue {
                drift(&mut d, &mut h, 1, DRIFT, x);
                n += 1;
            }
            assert!((n - charge(fast).1).abs() <= 2, "{x}: {n}");
        }
    }

    #[test]
    fn the_third_level_is_the_softest_that_charges_fast() {
        assert_eq!([level(0.35), level(0.36), level(0.43), level(0.5), level(1.0)], [2, 3, 3, 4, 7]);
        assert!(level(0.36) as f32 / LEVELS > LIMIT && level(0.35) as f32 / LEVELS < LIMIT);
        // Less tilt gives a wider line.
        assert!((turn(1.0) - 1.0).abs() < 1e-6 && (turn(3.0 / 7.0) - 0.7714).abs() < 1e-3 && (turn(0.0) - 0.6).abs() < 1e-6);
    }

    #[test]
    fn bikes_have_no_orange_sparks_and_the_left_side_works_too() {
        let (mut d, mut h) = (Drift::new(KartGame::Wii, true), Hands::default());
        drift(&mut d, &mut h, 200, DRIFT, -0.45);
        assert_eq!((d.side, d.sparks, d.orange), (-1.0, Sparks::Blue, 0));
        drift(&mut d, &mut h, 1, 0, 0.0);
        let all = d.log.take();
        assert_eq!(all, [("Soft drift", Grade::Perfect), ("Mini-turbo", Grade::Good)]);
    }

    #[test]
    fn letting_go_early_gives_nothing() {
        let (mut d, mut h) = (Drift::new(KartGame::Wii, false), Hands::default());
        drift(&mut d, &mut h, 50, DRIFT, 1.0);
        drift(&mut d, &mut h, 1, 0, 1.0);
        assert_eq!(d.log.take(), [("Soft drift", Grade::Good), ("Mini-turbo", Grade::Miss)]);
    }

    #[test]
    fn the_demo_shows_both_games() {
        for game in [KartGame::Wii, KartGame::World] {
            let mut d = Drift::new(game, false);
            for _ in 0..190 * 6 {
                let f = d.act_out(0.73);
                d.frame(&f, 0.73);
            }
            let all = d.log.take();
            assert!(all.iter().filter(|t| t.0 == "Soft drift" && t.1 == Grade::Perfect).count() >= 1, "{game:?} {all:?}");
        }
    }
}
