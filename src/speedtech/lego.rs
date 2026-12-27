//! The jumps of LEGO Star Wars: The Complete Saga.
//!
//! They follow a decompilation of the game (github.com/opensagadev/saga). The speeds and the gravity
//! are values from character files.

use super::{Grade, Hands, Log, frames, keep};
use crate::frames::Frame;
use crate::model::Stick;
use std::collections::VecDeque;

pub const JUMP: u32 = 1;
pub const HIT: u32 = 2;

const HZ: f32 = 60.0;
/// Units per second squared, of the usual character.
const GRAVITY: f32 = -6.0;
/// The game asks for this vertical speed at least, so the last chance is just after the top.
const LOWEST: f32 = -1.25;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Leg {
    #[default]
    Ground,
    Jump,
    Double,
    Lunge,
    Slam,
    /// After a slam, nothing works for a while.
    SlamLand,
}

impl Leg {
    pub fn name(self) -> &'static str {
        match self {
            Leg::Ground => "On the ground",
            Leg::Jump => "Jump",
            Leg::Double => "Double jump",
            Leg::Lunge => "Lunge",
            Leg::Slam => "Slam",
            Leg::SlamLand => "Landing after a slam",
        }
    }
}

const HEIGHTS: usize = 420;

const FIRST: f32 = 2.3;
const SECOND: f32 = 3.0;
const SLAM: f32 = 3.0;
const SLAM_GRAVITY: f32 = -15.0;
/// A landing counts after 0.1 s in the air, a second jump follows within 0.2 s, and a slam holds the
/// character for 0.75 s if the character has no animation for it.
const AIR: i64 = 6;
pub const CHAIN: i64 = 12;
pub const LAG: i64 = 45;

#[derive(Clone, Debug, Default)]
pub struct Saga {
    pub act: Leg,
    n: i64,
    since: i64,
    pub x: f32,
    pub y: f32,
    speed: f32,
    /// The second, stronger jump of a chain comes next.
    chain: bool,
    landed: Option<i64>,
    /// Jump was pressed in the air and is still down.
    waiting: bool,
    pub trace: VecDeque<f32>,
    pub log: Log,
    hands: Hands,
    plan: usize,
}

/// Frames after a jump in which the second press still works.
pub fn window(first: bool) -> i64 {
    ((if first { FIRST } else { SECOND } - LOWEST) / -GRAVITY * HZ) as i64
}

impl Saga {
    /// Frames since the action began.
    pub fn age(&self) -> i64 {
        self.n - self.since
    }

    /// False before the first jump.
    pub fn has_landed(&self) -> bool {
        self.landed.is_some()
    }

    pub fn frame(&mut self, f: &Frame) {
        self.n += 1;
        let (jump, hit) = (f.down & JUMP != 0, f.down & HIT != 0);
        if f.up & JUMP != 0 && self.waiting {
            self.waiting = false;
        }
        let age = self.n - self.since;
        match self.act {
            Leg::Ground => {
                let since = self.landed.map(|l| self.n - l);
                if self.waiting {
                    self.waiting = false;
                    self.log.add("Buffered jump", Grade::Perfect, "Held through the landing, so it came on the first frame.");
                    self.jump(true);
                } else if jump {
                    let quick = since.is_some_and(|s| s <= CHAIN);
                    if let Some(s) = since.filter(|s| *s <= CHAIN + 18) {
                        let g = if s > CHAIN { Grade::Miss } else if s <= 3 { Grade::Perfect } else { Grade::Good };
                        let text = if s > CHAIN { format!("{} too late.", frames(s - CHAIN)) } else { format!("{} after landing.", frames(s)) };
                        self.log.add("Chain jump", g, text);
                    }
                    self.jump(quick);
                }
            }
            Leg::Jump | Leg::Double => {
                let works = self.speed > LOWEST;
                if hit && works {
                    let (name, act) = if self.act == Leg::Jump { ("Lunge", Leg::Lunge) } else { ("Slam", Leg::Slam) };
                    let g = if self.act == Leg::Jump || age <= 6 { Grade::Perfect } else { Grade::Good };
                    self.log.add(name, g, format!("{} after the jump.", frames(age)));
                    if act == Leg::Slam {
                        self.speed = SLAM;
                    }
                    self.go(act);
                } else if hit {
                    let name = if self.act == Leg::Jump { "Lunge" } else { "Slam" };
                    let late = ((LOWEST - self.speed) / -GRAVITY * HZ) as i64 + 1;
                    self.log.add(name, Grade::Miss, format!("{} too late.", frames(late)));
                } else if jump && works && self.act == Leg::Jump {
                    self.log.add("Double jump", Grade::Good, format!("{} after the jump.", frames(age)));
                    self.speed = FIRST;
                    self.chain = false;
                    self.go(Leg::Double);
                } else if jump {
                    self.waiting = true;
                }
                self.fall(GRAVITY, age);
            }
            Leg::Lunge => {
                self.waiting |= jump;
                self.x += 0.02;
                self.fall(GRAVITY, age);
            }
            Leg::Slam => self.fall(SLAM_GRAVITY, age),
            Leg::SlamLand => {
                if age >= LAG {
                    self.go(Leg::Ground);
                }
            }
        }
        self.x += if self.act == Leg::SlamLand { 0.0 } else { 0.02 };
        keep(&mut self.trace, self.y, HEIGHTS);
    }

    fn go(&mut self, act: Leg) {
        (self.act, self.since) = (act, self.n);
    }

    fn jump(&mut self, quick: bool) {
        // The jump after a quick landing is the strong one, and the one after that a normal one.
        self.chain = quick && !self.chain;
        self.speed = if self.chain { SECOND } else { FIRST };
        self.landed = None;
        self.go(Leg::Jump);
    }

    fn fall(&mut self, gravity: f32, age: i64) {
        self.speed += gravity / HZ;
        self.y += self.speed / HZ;
        if self.y <= 0.0 && age >= AIR {
            (self.y, self.speed) = (0.0, 0.0);
            let slam = self.act == Leg::Slam;
            self.landed = (!slam).then_some(self.n);
            self.go(if slam { Leg::SlamLand } else { Leg::Ground });
        }
        self.y = self.y.max(0.0);
    }

    pub fn act_out(&mut self) -> Frame {
        let age = self.n + 1 - self.since;
        let (jump, hit) = (self.hands.free(JUMP), self.hands.free(HIT));
        let mut held = 0;
        match (self.plan % 5, self.act) {
            // Two chain jumps.
            (0 | 1, Leg::Ground) if age >= if self.plan.is_multiple_of(5) { 40 } else { 2 } && jump => {
                held = JUMP;
                self.plan += 1;
            }
            // Pressed in the air and held until the landing.
            (2, Leg::Jump) if age > 47 => held = JUMP,
            (2, Leg::Ground) => {
                held = JUMP;
                self.plan += 1;
            }
            (3, Leg::Jump) if age > 14 && jump => held = JUMP,
            (3, Leg::Double) if age > 4 && hit => held = HIT,
            (3, Leg::SlamLand) => self.plan += usize::from(age == 3),
            (3, Leg::Ground) if age > 20 && jump => held = JUMP,
            (4, Leg::Ground) if age > 20 && jump => held = JUMP,
            (4, Leg::Jump) if age > 12 && hit => {
                held = HIT;
                self.plan += 1;
            }
            _ => {}
        }
        self.hands.frame(held, Stick::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saga(script: &[(i64, u32)], frames: i64) -> Saga {
        let (mut s, mut h) = (Saga::default(), Hands::default());
        let mut held = 0;
        for i in 0..frames {
            held = script.iter().rev().find(|e| e.0 <= i).map_or(held, |e| e.1);
            s.frame(&h.frame(held, Stick::default()));
        }
        s
    }

    #[test]
    fn jumps_chain_buffer_and_slam() {
        // A jump lasts 46 frames.
        let land = (0..).find(|n| saga(&[(0, JUMP), (1, 0)], *n).landed.is_some()).unwrap();
        assert!((44..=48).contains(&land), "{land}");
        let mut s = saga(&[(0, JUMP), (1, 0), (land + 3, JUMP)], land + 6);
        assert_eq!(s.log.take(), [("Chain jump", Grade::Good)]);
        let mut s = saga(&[(0, JUMP), (1, 0), (land + CHAIN + 4, JUMP)], land + CHAIN + 8);
        assert_eq!(s.log.take(), [("Chain jump", Grade::Miss)]);
        let mut s = saga(&[(0, JUMP), (1, 0), (land - 4, JUMP)], land + 6);
        assert_eq!((s.log.take(), s.act), (vec![("Buffered jump", Grade::Perfect)], Leg::Jump));
        // Let go before the landing, so nothing happens.
        let mut s = saga(&[(0, JUMP), (1, 0), (land - 4, JUMP), (land - 2, 0)], land + 6);
        assert_eq!((s.log.take(), s.act), (vec![], Leg::Ground));
        let mut s = saga(&[(0, JUMP), (1, 0), (15, JUMP), (16, 0), (20, HIT)], 30);
        assert_eq!((s.log.take(), s.act), (vec![("Double jump", Grade::Good), ("Slam", Grade::Perfect)], Leg::Slam));
        let mut s = saga(&[(0, JUMP), (1, 0), (window(true) + 5, HIT)], window(true) + 7);
        assert_eq!(s.log.take(), [("Lunge", Grade::Miss)]);
    }

    #[test]
    fn the_demo_shows_every_trick() {
        let mut s = Saga::default();
        for _ in 0..60 * 30 {
            let f = s.act_out();
            s.frame(&f);
        }
        let all = s.log.take();
        for name in ["Chain jump", "Buffered jump", "Double jump", "Slam", "Lunge"] {
            assert!(all.iter().any(|t| t.0 == name && t.1 != Grade::Miss), "{name}: {all:?}");
        }
    }
}
