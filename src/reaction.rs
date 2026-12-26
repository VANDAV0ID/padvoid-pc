//! A reaction time test for buttons and sticks.
//!
//! The clock starts when the light has been drawn on the screen and stops with the time stamp of
//! the controller's report, so the speed of the window does not matter. The delay of the screen
//! itself cannot be seen from here and is part of every result.

use crate::model::btn;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Any button counts.
    #[default]
    Button,
    /// A certain button lights up.
    Choice,
    /// A stick has to move in a certain direction.
    Stick,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Button, Kind::Choice, Kind::Stick];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Button => "Any button",
            Kind::Choice => "Right button",
            Kind::Stick => "Stick",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Kind::Button => "Press any button as soon as the light comes on.",
            Kind::Choice => "Press the button that is shown as soon as it appears. A wrong one does not count.",
            Kind::Stick => "Flick a stick in the direction of the arrow. The clock stops when it passes half tilt.",
        }
    }
}

/// Rounds in one run.
pub const ROUNDS: [usize; 3] = [5, 10, 20];
/// Nobody reacts faster than this, so it was a guess. Sprinters have the same limit.
const GUESS_MS: f32 = 100.0;
const TOO_LATE: Duration = Duration::from_secs(3);
const HISTORY: usize = 30;

/// Earlier results. Kept in the settings file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    pub kind: Kind,
    /// Which of [`ROUNDS`].
    pub rounds: usize,
    /// Averages of the latest runs, one list for each kind.
    pub history: [Vec<f32>; 3],
    /// The best average and the best single round.
    pub best: [Option<[f32; 2]>; 3],
}

impl Records {
    pub fn count(&self) -> usize {
        ROUNDS[self.rounds.min(ROUNDS.len() - 1)]
    }

    /// Returns true for a new best average.
    pub fn add(&mut self, kind: Kind, times: &[f32]) -> bool {
        let Some(average) = average(times) else { return false };
        let fastest = times.iter().copied().fold(f32::MAX, f32::min);
        let i = kind as usize;
        self.history[i].push(average);
        let extra = self.history[i].len().saturating_sub(HISTORY);
        self.history[i].drain(..extra);
        let before = self.best[i];
        self.best[i] = Some(before.map_or([average, fastest], |b| [b[0].min(average), b[1].min(fastest)]));
        before.is_none_or(|b| average < b[0])
    }
}

pub fn average(times: &[f32]) -> Option<f32> {
    (!times.is_empty()).then(|| times.iter().sum::<f32>() / times.len() as f32)
}

/// Something the player did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Button(u8),
    /// A stick passed half tilt in this direction, in degrees.
    Stick(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub at: Instant,
    pub what: Move,
}

/// What the light asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Any,
    Button(u8),
    /// 0 is right, 90 is up.
    Direction(f32),
}

impl Target {
    fn met(self, m: Move) -> bool {
        match (self, m) {
            (Target::Any, Move::Button(_)) => true,
            (Target::Button(a), Move::Button(b)) => a == b,
            (Target::Direction(a), Move::Stick(b)) => ((b - a + 540.0).rem_euclid(360.0) - 180.0).abs() <= 45.0,
            _ => false,
        }
    }
}

/// How a round ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Time(f32),
    Early,
    Wrong,
    Late,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Phase {
    #[default]
    Ready,
    Waiting {
        go: Instant,
    },
    /// The light is on. `shown` is when the picture with the light was finished.
    Lit {
        shown: Option<Instant>,
    },
    Pause {
        until: Instant,
        last: Outcome,
    },
    Done,
}

#[derive(Clone, Debug)]
pub struct Test {
    pub kind: Kind,
    pub rounds: usize,
    pub phase: Phase,
    pub target: Target,
    pub times: Vec<f32>,
    pub early: u32,
    pub wrong: u32,
    random: u64,
}

impl Default for Test {
    fn default() -> Self {
        Self { kind: Kind::Button, rounds: ROUNDS[0], phase: Phase::Ready, target: Target::Any, times: Vec::new(), early: 0, wrong: 0, random: 1 }
    }
}

impl Test {
    pub fn start(&mut self, now: Instant, kind: Kind, rounds: usize, seed: u64, buttons: &[u8]) {
        *self = Self { kind, rounds, random: seed | 1, ..Default::default() };
        // Time to take the hand off the mouse.
        self.next_round(now + Duration::from_millis(900), buttons);
    }

    pub fn running(&self) -> bool {
        !matches!(self.phase, Phase::Ready | Phase::Done)
    }

    /// A number from 0 to 1.
    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        (self.random >> 40) as f32 / (1u64 << 24) as f32
    }

    fn next_round(&mut self, now: Instant, buttons: &[u8]) {
        let r = self.random();
        self.target = match self.kind {
            Kind::Button => Target::Any,
            Kind::Choice if buttons.is_empty() => Target::Any,
            Kind::Choice => Target::Button(buttons[(r * buttons.len() as f32) as usize % buttons.len()]),
            Kind::Stick => Target::Direction((r * 4.0).floor() % 4.0 * 90.0),
        };
        // Nobody may learn the rhythm.
        let wait = 1.2 + 2.6 * self.random();
        self.phase = Phase::Waiting { go: now + Duration::from_secs_f32(wait) };
    }

    /// Call this once at the start of every frame. Returns true when the last round has ended.
    pub fn frame(&mut self, now: Instant, events: &[Event], buttons: &[u8]) -> bool {
        let ours = |e: &&Event| matches!(e.what, Move::Stick(_)) == (self.kind == Kind::Stick);
        let first = events.iter().filter(ours).min_by_key(|e| e.at).copied();
        match self.phase {
            Phase::Ready | Phase::Done => {}
            Phase::Waiting { go } => {
                if first.is_some() {
                    self.end(now, Outcome::Early);
                } else if now >= go {
                    self.phase = Phase::Lit { shown: None };
                }
            }
            Phase::Lit { shown } => {
                // The frame with the light is complete once the next one begins.
                let shown = shown.unwrap_or(now);
                self.phase = Phase::Lit { shown: Some(shown) };
                if let Some(e) = first {
                    let ms = e.at.saturating_duration_since(shown).as_secs_f32() * 1000.0;
                    self.end(now, match () {
                        () if ms < GUESS_MS => Outcome::Early,
                        () if self.target.met(e.what) => Outcome::Time(ms),
                        () => Outcome::Wrong,
                    });
                } else if now.saturating_duration_since(shown) > TOO_LATE {
                    self.end(now, Outcome::Late);
                }
            }
            Phase::Pause { until, .. } => {
                if now >= until {
                    if self.times.len() >= self.rounds {
                        self.phase = Phase::Done;
                        return true;
                    }
                    self.next_round(now, buttons);
                }
            }
        }
        false
    }

    fn end(&mut self, now: Instant, last: Outcome) {
        match last {
            Outcome::Time(ms) => self.times.push(ms),
            Outcome::Early => self.early += 1,
            Outcome::Wrong => self.wrong += 1,
            Outcome::Late => {}
        }
        self.phase = Phase::Pause { until: now + Duration::from_millis(1100), last };
    }

    pub fn fastest(&self) -> Option<f32> {
        self.times.iter().copied().min_by(f32::total_cmp)
    }

    pub fn slowest(&self) -> Option<f32> {
        self.times.iter().copied().max_by(f32::total_cmp)
    }

    /// Standard deviation: how even the reactions are.
    pub fn spread(&self) -> Option<f32> {
        let m = average(&self.times).filter(|_| self.times.len() > 1)?;
        Some((self.times.iter().map(|t| (t - m).powi(2)).sum::<f32>() / self.times.len() as f32).sqrt())
    }
}

/// Buttons that are easy to find without looking.
pub fn easy_buttons(all: &[u8]) -> Vec<u8> {
    const EASY: [u8; 10] =
        [btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH, btn::L1, btn::R1, btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT];
    let known: Vec<u8> = EASY.into_iter().filter(|b| all.contains(b)).collect();
    if known.len() >= 2 { known } else { all.iter().copied().take(8).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(7);

    /// Runs frames until the light is on, and returns when that was.
    fn wait_for_light(t: &mut Test, now: &mut Instant) -> Instant {
        for _ in 0..2000 {
            *now += FRAME;
            t.frame(*now, &[], &[btn::SOUTH, btn::EAST]);
            if let Phase::Lit { shown: Some(s) } = t.phase {
                return s;
            }
        }
        panic!("the light never came on");
    }

    fn started(kind: Kind) -> (Test, Instant) {
        let (mut t, now) = (Test::default(), Instant::now());
        t.start(now, kind, 5, 12345, &[btn::SOUTH, btn::EAST]);
        (t, now)
    }

    #[test]
    fn five_rounds_give_five_times() {
        let (mut t, mut now) = started(Kind::Button);
        let mut done = 0;
        for round in 0..5 {
            let lit = wait_for_light(&mut t, &mut now);
            // The report came between two frames. Only its own time counts.
            let at = lit + Duration::from_millis(200 + round * 10);
            now = at + Duration::from_millis(5);
            t.frame(now, &[Event { at, what: Move::Button(btn::R1) }], &[]);
            let Phase::Pause { until, last: Outcome::Time(ms) } = t.phase else { panic!("{:?}", t.phase) };
            assert!((ms - (200 + round * 10) as f32).abs() < 0.01);
            now = until;
            done += u32::from(t.frame(now, &[], &[]));
        }
        assert_eq!((done, t.phase, t.times.len()), (1, Phase::Done, 5));
        assert!((average(&t.times).unwrap() - 220.0).abs() < 0.01 && (t.fastest().unwrap() - 200.0).abs() < 0.01);
        assert!((t.spread().unwrap() - 14.14).abs() < 0.01);
    }

    #[test]
    fn early_and_wrong_presses_do_not_count() {
        let (mut t, mut now) = started(Kind::Choice);
        now += FRAME;
        t.frame(now, &[Event { at: now, what: Move::Button(btn::SOUTH) }], &[btn::SOUTH, btn::EAST]);
        assert!(matches!(t.phase, Phase::Pause { last: Outcome::Early, .. }));
        let lit = wait_for_light(&mut t, &mut now);
        let Target::Button(wanted) = t.target else { panic!() };
        let other = if wanted == btn::SOUTH { btn::EAST } else { btn::SOUTH };
        let at = lit + Duration::from_millis(300);
        t.frame(at, &[Event { at, what: Move::Button(other) }], &[]);
        assert_eq!((t.early, t.wrong, t.times.len()), (1, 1, 0));
        now = at;
        let lit = wait_for_light(&mut t, &mut now);
        // A sprinter's limit: this one was a guess.
        let at = lit + Duration::from_millis(60);
        t.frame(at, &[Event { at, what: Move::Button(btn::SOUTH) }], &[]);
        assert_eq!((t.early, t.times.len()), (2, 0));
    }

    #[test]
    fn sticks_have_to_go_the_right_way() {
        let (mut t, mut now) = started(Kind::Stick);
        let lit = wait_for_light(&mut t, &mut now);
        let Target::Direction(d) = t.target else { panic!() };
        let at = lit + Duration::from_millis(250);
        // A button does nothing here.
        t.frame(at, &[Event { at, what: Move::Button(btn::SOUTH) }], &[]);
        assert!(matches!(t.phase, Phase::Lit { .. }));
        t.frame(at, &[Event { at, what: Move::Stick(d + 30.0) }], &[]);
        assert_eq!(t.times.len(), 1);
        assert!(Target::Direction(0.0).met(Move::Stick(330.0)) && !Target::Direction(0.0).met(Move::Stick(180.0)));
    }

    #[test]
    fn waiting_times_and_targets_vary() {
        let mut t = Test { kind: Kind::Stick, random: 99, ..Default::default() };
        let now = Instant::now();
        let mut waits = Vec::new();
        let mut ways = std::collections::HashSet::new();
        for _ in 0..200 {
            t.next_round(now, &[]);
            let Phase::Waiting { go } = t.phase else { panic!() };
            waits.push((go - now).as_secs_f32());
            let Target::Direction(d) = t.target else { panic!() };
            ways.insert(d as i32);
        }
        assert!(waits.iter().all(|w| (1.2..=3.8).contains(w)));
        assert!(waits.iter().any(|w| *w < 1.6) && waits.iter().any(|w| *w > 3.4));
        assert_eq!(ways.len(), 4);
    }

    #[test]
    fn records_keep_the_best_runs() {
        let mut r = Records::default();
        assert!(r.add(Kind::Stick, &[200.0, 300.0]));
        assert!(!r.add(Kind::Stick, &[260.0, 260.0]));
        assert!(r.add(Kind::Stick, &[220.0, 240.0]));
        assert_eq!(r.best[2], Some([230.0, 200.0]));
        assert_eq!(r.history[2], [250.0, 260.0, 230.0]);
        for _ in 0..50 {
            r.add(Kind::Button, &[250.0]);
        }
        assert_eq!((r.history[0].len(), r.count()), (30, 5));
        assert!(!r.add(Kind::Button, &[]));
        assert_eq!(easy_buttons(&[btn::START, btn::EAST, btn::SOUTH]), [btn::SOUTH, btn::EAST]);
    }
}
