//! Looks at a controller or a keyboard once per frame, exactly as a game does.
//!
//! The practice games count whole frames of this clock. A movement that is right on the edge of a
//! window can therefore succeed once and fail the next time, as in the real games.

use crate::model::{Stick, btn};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// One change of a controller or a keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Increases by one with every sample.
    pub seq: u64,
    pub at: Instant,
    pub buttons: u128,
    pub left: Stick,
    pub right: Stick,
}

/// The latest samples. Readers look several times per second, so a short memory is enough.
#[derive(Clone, Debug, Default)]
pub struct Samples(pub VecDeque<Sample>);

const KEEP: usize = 8192;

impl Samples {
    pub fn push(&mut self, at: Instant, buttons: u128, left: Stick, right: Stick) {
        let last = self.0.back();
        if last.is_some_and(|l| l.buttons == buttons && l.left == left && l.right == right) {
            return;
        }
        let seq = last.map_or(1, |l| l.seq + 1);
        self.0.push_back(Sample { seq, at, buttons, left, right });
        while self.0.len() > KEEP || self.0.front().is_some_and(|s| self.0.len() > 1 && at.saturating_duration_since(s.at) > Duration::from_secs(5)) {
            self.0.pop_front();
        }
    }
}

/// Which buttons belong to which action of a game. The position in the list is the action.
pub type Map = [Vec<u8>];

/// Actions as a bit mask.
pub type Acts = u32;

fn acts(map: &Map, buttons: u128) -> Acts {
    map.iter().enumerate().filter(|(_, b)| b.iter().any(|b| buttons >> b & 1 == 1)).fold(0, |a, (i, _)| a | 1 << i)
}

/// What the game sees in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub n: i64,
    pub held: Acts,
    /// Pressed since the frame before.
    pub down: Acts,
    pub up: Acts,
    /// The direction as on a number pad, for a character that looks to the right. 5 is neutral.
    pub dir: u8,
    pub left: Stick,
    pub right: Stick,
}

/// Half tilt counts as a direction.
const TILT: f32 = 0.5;

pub fn direction(s: Stick, buttons: u128) -> u8 {
    let on = |b: u8| i32::from(buttons >> b & 1 == 1);
    // Opposite directions cancel each other out, as on every tournament controller.
    let mut x = on(btn::RIGHT) - on(btn::LEFT);
    let mut y = on(btn::UP) - on(btn::DOWN);
    if (x, y) == (0, 0) && s.magnitude() >= TILT {
        let part = (s.angle() / 45.0).round() as i32 & 7;
        (x, y) = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)][part as usize];
    }
    (5 + x + 3 * y) as u8
}

/// The frame clock of a game.
#[derive(Clone, Debug)]
pub struct Clock {
    start: Instant,
    hz: f64,
    next: i64,
    seen: Option<u64>,
    state: Sample,
    /// Pressed since the last frame, even if already released.
    tapped: u128,
    held: Acts,
    /// The character looks to the left, so left and right change places.
    pub mirror: bool,
    /// Inputs count this much earlier, to make up for a slow screen and controller.
    pub delay: Duration,
}

impl Clock {
    pub fn new(start: Instant, hz: f64, mirror: bool) -> Self {
        let state = Sample { seq: 0, at: start, buttons: 0, left: Stick::default(), right: Stick::default() };
        Self { start, hz, next: 0, seen: None, state, tapped: 0, held: 0, mirror, delay: Duration::ZERO }
    }

    pub fn time_of(&self, n: i64) -> Instant {
        self.start + Duration::from_secs_f64(n.max(0) as f64 / self.hz)
    }

    /// The current frame with its fraction, for smooth movements on the screen.
    pub fn position(&self, now: Instant) -> f64 {
        now.saturating_duration_since(self.start).as_secs_f64() * self.hz
    }

    /// The same clock from before, a part of a frame earlier or later.
    pub fn shifted(&self, start: Instant, part: f64) -> Self {
        Self::new(start + Duration::from_secs_f64(part / self.hz), self.hz, self.mirror)
    }

    /// All frames that have passed since the last call.
    pub fn run(&mut self, now: Instant, samples: &Samples, map: &Map) -> Vec<Frame> {
        let mut out = Vec::new();
        // Presses from before the start do not count, but what is held does.
        let first = self.seen.is_none();
        let fresh: Vec<&Sample> = match self.seen {
            Some(seen) => samples.0.iter().rev().take_while(|s| s.seq > seen).collect(),
            // Usually the latest one, but a clock can also start in the past.
            None => {
                let after = samples.0.iter().rev().take_while(|s| s.at > self.start).count();
                samples.0.iter().rev().take(after + 1).collect()
            }
        };
        let mut fresh = fresh.into_iter().rev().peekable();
        if first {
            self.seen = Some(0);
        }
        // After a long pause, the old frames are of no interest.
        let last = self.position(now.checked_sub(self.delay).unwrap_or(now)) as i64;
        self.next = self.next.max(last - 600);
        while self.next <= last {
            let t = self.time_of(self.next) + self.delay;
            let start = first && out.is_empty();
            while let Some(s) = fresh.next_if(|s| s.at <= t) {
                if !start {
                    self.tapped |= s.buttons & !self.state.buttons;
                }
                self.seen = Some(s.seq);
                self.state = *s;
            }
            let held = acts(map, self.state.buttons);
            if start {
                self.held = held;
            }
            let down = (held | acts(map, self.tapped)) & !self.held;
            let side = if self.mirror { -1.0 } else { 1.0 };
            let turn = |s: Stick| Stick { x: s.x * side, y: s.y };
            let mut dir = direction(self.state.left, self.state.buttons);
            if self.mirror {
                dir = [0, 3, 2, 1, 6, 5, 4, 9, 8, 7][usize::from(dir)];
            }
            out.push(Frame { n: self.next, held, down, up: self.held & !held, dir, left: turn(self.state.left), right: turn(self.state.right) });
            self.held = held;
            self.tapped = 0;
            self.next += 1;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Stick = Stick { x: 0.0, y: 0.0 };

    #[test]
    fn directions_follow_the_number_pad() {
        for (angle, want) in [(0.0f32, 6), (45.0, 9), (90.0, 8), (135.0, 7), (180.0, 4), (-135.0, 1), (-90.0, 2), (-45.0, 3), (20.0, 6), (30.0, 9)] {
            let s = Stick { x: angle.to_radians().cos(), y: angle.to_radians().sin() };
            assert_eq!(direction(s, 0), want, "{angle}");
        }
        assert_eq!(direction(Stick { x: 0.3, y: 0.0 }, 0), 5);
        assert_eq!(direction(A, 1 << btn::LEFT | 1 << btn::DOWN), 1);
        assert_eq!(direction(A, 1 << btn::LEFT | 1 << btn::RIGHT), 5, "both sides are neutral");
    }

    #[test]
    fn every_press_is_seen_once_and_short_taps_are_not_lost() {
        let t = Instant::now();
        let at = |ms: f64| t + Duration::from_secs_f64(ms / 1000.0);
        let map = vec![vec![btn::SOUTH], vec![btn::EAST, btn::R1]];
        let mut c = Clock::new(t, 60.0, false);
        let mut s = Samples::default();
        s.push(t, 1 << btn::SOUTH, A, A);
        let mut all = c.run(at(5.0), &s, &map);
        // A tap of 4 ms between two frames, and a button that stays down.
        s.push(at(20.0), 1 << btn::SOUTH | 1 << btn::R1, A, A);
        s.push(at(24.0), 1 << btn::SOUTH, A, A);
        s.push(at(70.0), 1 << btn::EAST, A, A);
        for i in 1..30 {
            all.extend(c.run(at(5.0 * f64::from(i)), &s, &map));
        }
        assert!(all.windows(2).all(|w| w[1].n == w[0].n + 1), "no frame is missing");
        assert_eq!(all[0].down, 0, "held from before the start");
        let downs: Vec<(i64, Acts)> = all.iter().filter(|f| f.down != 0).map(|f| (f.n, f.down)).collect();
        assert_eq!(downs, [(2, 2), (5, 2)]);
        assert_eq!(all.iter().find(|f| f.up & 1 != 0).unwrap().n, 5);
    }

    #[test]
    fn the_other_side_swaps_left_and_right() {
        let t = Instant::now();
        let mut c = Clock::new(t, 60.0, true);
        let mut s = Samples::default();
        s.push(t, 1 << btn::RIGHT | 1 << btn::DOWN, Stick { x: 0.4, y: 0.0 }, A);
        let f = c.run(t, &s, &[])[0];
        assert_eq!((f.dir, f.left.x), (1, -0.4));
    }
}
