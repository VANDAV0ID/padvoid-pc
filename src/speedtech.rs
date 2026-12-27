//! Speedrunning tech: small copies of the movement rules of a few games, so that every trick can be
//! judged in the frames of the game itself.
//!
//! The rules come from the decompiled source code of the games. Where nothing is published, the
//! comments and the texts say so.

use crate::frames::Frame;
use crate::model::{Stick, btn};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

pub mod kart;
pub mod lego;
pub mod mario;
pub mod zelda;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Game {
    #[default]
    Mario64,
    Ocarina,
    Kart,
    Lego,
}

impl Game {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Mario64, "Super Mario 64"),
        (Self::Ocarina, "Ocarina of Time"),
        (Self::Kart, "Mario Kart"),
        (Self::Lego, "LEGO Star Wars"),
    ];

    /// How often the game looks at the controller and moves the character.
    pub fn hz(self) -> f64 {
        match self {
            Self::Mario64 => 30.0,
            Self::Ocarina => 20.0,
            Self::Kart | Self::Lego => 60.0,
        }
    }
}

/// Each trick of Super Mario 64 has a place of its own to practice it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Place {
    /// Stairs behind the runner with a door at the top, for backwards long jumps.
    #[default]
    Stairs,
    /// A long, flat floor for speedkicks.
    Kick,
    /// Two walls that face each other.
    Walls,
    /// A ledge that only a side flip reaches.
    Flip,
    /// A long, flat floor for everything else.
    Track,
}

impl Place {
    pub const ALL: [(Self, &'static str); 5] = [
        (Self::Stairs, "BLJ on stairs"),
        (Self::Kick, "Speedkick"),
        (Self::Walls, "First-frame wall kick"),
        (Self::Flip, "Side flip"),
        (Self::Track, "Free run"),
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum KartGame {
    #[default]
    Wii,
    World,
}

/// How a trick has gone so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub tries: u32,
    pub good: u32,
    pub perfect: u32,
    /// Successes in a row, now and at best.
    pub streak: u32,
    pub best: u32,
}

impl Record {
    pub fn add(&mut self, grade: Grade) {
        self.tries += 1;
        self.good += u32::from(grade != Grade::Miss);
        self.perfect += u32::from(grade == Grade::Perfect);
        self.streak = if grade == Grade::Miss { 0 } else { self.streak + 1 };
        self.best = self.best.max(self.streak);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub game: Game,
    pub place: Place,
    /// A thousand steps instead of sixty.
    pub long_stairs: bool,
    pub kart: KartGame,
    /// Karts in Mario Kart Wii get a second, stronger mini-turbo. Bikes do not.
    pub bike: bool,
    /// What full tilt of this controller is for a Nintendo 64 game.
    pub range: f32,
    /// From this tilt to the side on, Mario Kart World is assumed to charge fast.
    pub world: f32,
    /// A, B and Z in Super Mario 64.
    pub mario: [Vec<u8>; 3],
    /// Target, shield, item and sword in Ocarina of Time.
    pub zelda: [Vec<u8>; 4],
    pub drift: Vec<u8>,
    /// Jump and attack in The Complete Saga.
    pub bricks: [Vec<u8>; 2],
    pub best: BTreeMap<String, Record>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            game: Game::Mario64,
            place: Place::Stairs,
            long_stairs: false,
            kart: KartGame::Wii,
            bike: false,
            range: 80.0,
            world: 0.73,
            mario: [vec![btn::SOUTH], vec![btn::WEST], vec![btn::L2, btn::L1]],
            zelda: [vec![btn::L2, btn::L1], vec![btn::R1, btn::R2], vec![btn::NORTH, btn::EAST], vec![btn::WEST]],
            drift: vec![btn::R1, btn::R2],
            bricks: [vec![btn::SOUTH], vec![btn::WEST]],
            best: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// The buttons of the chosen game, in the order of the actions of its simulation.
    pub fn map(&self) -> Vec<Vec<u8>> {
        match self.game {
            Game::Mario64 => self.mario.to_vec(),
            Game::Ocarina => self.zelda.to_vec(),
            Game::Kart => vec![self.drift.clone()],
            Game::Lego => self.bricks.to_vec(),
        }
    }

    pub fn repair(&mut self) {
        let fix = |v: &mut f32, low: f32, high: f32, normal: f32| *v = if v.is_finite() { v.clamp(low, high) } else { normal };
        fix(&mut self.range, 60.0, 127.0, 80.0);
        fix(&mut self.world, 0.5, 0.95, 0.73);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grade {
    Perfect,
    Good,
    Miss,
}

/// One finished attempt at a trick.
#[derive(Clone, PartialEq, Debug)]
pub struct Try {
    pub trick: &'static str,
    pub grade: Grade,
    pub text: String,
}

/// The attempts so far, the latest first.
#[derive(Clone, Debug, Default)]
pub struct Log {
    pub tries: VecDeque<Try>,
    /// Attempts that are not in the records yet.
    fresh: Vec<(&'static str, Grade)>,
}

impl Log {
    pub fn add(&mut self, trick: &'static str, grade: Grade, text: impl Into<String>) {
        self.tries.push_front(Try { trick, grade, text: text.into() });
        self.tries.truncate(12);
        self.fresh.push((trick, grade));
    }

    pub fn take(&mut self) -> Vec<(&'static str, Grade)> {
        std::mem::take(&mut self.fresh)
    }
}

/// How a press in a window of frames counts. `n` is 1 for the first frame that works.
pub fn grade(n: i64) -> Grade {
    if n <= 1 { Grade::Perfect } else { Grade::Good }
}

pub fn frames(n: i64) -> String {
    if n == 1 { "1 frame".into() } else { format!("{n} frames") }
}

/// The stick, or the D-pad of a controller without one, as full tilt.
pub fn tilt(f: &Frame) -> Stick {
    if f.left.magnitude() > 0.05 || f.dir == 5 || f.dir == 0 {
        return f.left;
    }
    let (x, y) = (f32::from((f.dir - 1) % 3) - 1.0, f32::from((f.dir - 1) / 3) - 1.0);
    let l = x.hypot(y).max(1.0);
    Stick { x: x / l, y: y / l }
}

/// Keeps the last few entries of something that is written in every frame.
pub fn keep<T>(list: &mut VecDeque<T>, item: T, most: usize) {
    list.push_back(item);
    while list.len() > most {
        list.pop_front();
    }
}

/// Makes the frames of the simulated controllers, which play the tricks by themselves.
#[derive(Clone, Debug, Default)]
pub struct Hands {
    held: u32,
    n: i64,
}

impl Hands {
    pub fn frame(&mut self, held: u32, left: Stick) -> Frame {
        let f = Frame { n: self.n, held, down: held & !self.held, up: self.held & !held, dir: 5, left, right: Stick::default() };
        self.held = held;
        self.n += 1;
        f
    }

    /// True if the button was up in the last frame, so that it can be pressed.
    pub fn free(&self, act: u32) -> bool {
        self.held & act == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_count_streaks() {
        let mut r = Record::default();
        for g in [Grade::Good, Grade::Perfect, Grade::Miss, Grade::Good] {
            r.add(g);
        }
        assert_eq!(r, Record { tries: 4, good: 3, perfect: 1, streak: 1, best: 2 });
    }

    #[test]
    fn a_dpad_is_a_full_tilt() {
        let f = |dir| tilt(&Frame { dir, ..Default::default() });
        assert_eq!((f(6).x, f(6).y), (1.0, 0.0));
        assert!((f(7).magnitude() - 1.0).abs() < 1e-5 && f(7).x < 0.0 && f(7).y > 0.0);
        assert_eq!(f(5).magnitude(), 0.0);
    }
}
