//! The engine behind the practice games: one round after another, judged in whole frames.
//!
//! A drill is a list of steps with the frames in which each has to happen. Everything here works
//! on [`Frame`]s only, so it does not know controllers, keyboards or the screen.

use crate::frames::{Acts, Frame};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// What a check of the player's stick says about one frame.
pub type Verdict = Option<Result<(), &'static str>>;

/// Memory of one attempt that some checks need.
#[derive(Clone, Copy, Debug, Default)]
pub struct Memory {
    /// Which way the character moves: 1 is right, -1 is left, 0 is not known yet.
    pub facing: f32,
    pub platform: crate::practice::Platform,
    /// When the attack button came, and when the stick reached the corner, for inputs that need
    /// both at nearly the same time.
    pub attack: Option<i64>,
    pub corner: Option<i64>,
}

#[derive(Clone, Copy, Debug)]
pub enum What {
    /// All of these are down, and at least one was pressed just now.
    Press(Acts),
    /// Any one of these.
    OneOf(Acts),
    /// Like [`What::Press`], with the stick in one of these directions in the same frame.
    With(&'static [u8], Acts),
    /// The stick is in one of these directions with all of these held, no matter since when.
    Hold(&'static [u8], Acts),
    Release(Acts),
    /// The stick arrives in one of these directions.
    Dir(&'static [u8]),
    /// Anything that needs more than directions.
    Check(fn(&Frame, &Frame, &mut Memory) -> Verdict),
}

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub say: &'static str,
    pub what: What,
    /// Frames since the step before.
    pub min: i64,
    pub max: i64,
    /// Up to here it is perfect.
    pub ideal: i64,
    /// Actions that may also be pressed.
    pub free: Acts,
    /// The frames count from this many steps before the previous one.
    pub since: usize,
}

/// A step that has a lot of time.
pub const fn step(say: &'static str, what: What) -> Step {
    Step { say, what, min: 0, max: 30, ideal: 10, free: 0, since: 0 }
}

impl Step {
    pub const fn within(mut self, min: i64, max: i64) -> Self {
        (self.min, self.max) = (min, max);
        self.ideal = min + (max - min + 1) / 3;
        self
    }

    pub const fn ideal(mut self, ideal: i64) -> Self {
        self.ideal = ideal;
        self
    }

    pub const fn free(mut self, free: Acts) -> Self {
        self.free = free;
        self
    }

    /// Counts from an earlier step: 1 is the one before the previous.
    pub const fn since(mut self, since: usize) -> Self {
        self.since = since;
        self
    }

    /// The actions that this step asks for.
    fn wants(&self) -> Acts {
        match self.what {
            What::Press(a) | What::With(_, a) | What::OneOf(a) | What::Hold(_, a) => a,
            _ => 0,
        }
    }

    /// `later` holds the actions of the next step, which are not wrong, only early.
    fn fits(&self, f: &Frame, before: &Frame, m: &mut Memory, later: Acts) -> Verdict {
        let extra = f.down & !self.wants() & !self.free & !later != 0;
        let done = match self.what {
            What::Press(a) | What::With(_, a) => f.held & a == a && f.down & a != 0,
            What::OneOf(a) => f.down & a != 0,
            What::Release(a) => f.up & a != 0,
            What::Dir(d) => d.contains(&f.dir) && !d.contains(&before.dir),
            What::Hold(d, a) => d.contains(&f.dir) && f.held & a == a,
            What::Check(c) => return c(f, before, m),
        };
        match (done, extra, self.what) {
            (_, true, _) => Some(Err("Wrong button")),
            (true, _, What::With(d, _)) if !d.contains(&f.dir) => Some(Err("Wrong direction")),
            (true, ..) => Some(Ok(())),
            _ => None,
        }
    }
}

pub type Steps = Cow<'static, [Step]>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// An attack comes in. It lands in the last frame of the first step.
    Danger,
    /// The player's character falls and lands in the last frame of the first step.
    Land,
    /// A chance for the player.
    Go,
    /// Do nothing.
    Stop,
}

/// Something that appears, and what the player has to do about it.
#[derive(Clone, Debug)]
pub struct Cue {
    pub show: &'static str,
    pub tone: Tone,
    /// Empty if the player has to keep still.
    pub steps: Steps,
}

#[derive(Clone, Debug)]
pub enum Kind {
    /// The player does all steps in a row, whenever they like.
    Sequence(Steps),
    /// One of the cues appears. With a lead, it appears `delay` frames after the lead, otherwise
    /// at a random moment.
    React { lead: Steps, delay: i64, cues: Cow<'static, [Cue]> },
}

#[derive(Clone, Debug)]
pub struct Drill {
    /// Never changes, because the records are kept under this name.
    pub id: &'static str,
    pub name: &'static str,
    pub about: Cow<'static, str>,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Perfect,
    Good,
    /// Frames before the window.
    Early(i64),
    /// Frames after the window.
    Late(i64),
    Wrong(&'static str),
    /// Nothing came at all.
    Missed,
}

impl Outcome {
    pub fn won(self) -> bool {
        matches!(self, Outcome::Perfect | Outcome::Good)
    }

    pub fn text(self) -> String {
        let n = |n: i64| if n == 1 { "1 frame".to_owned() } else { format!("{n} frames") };
        match self {
            Outcome::Perfect => "Perfect".into(),
            Outcome::Good => "Good".into(),
            Outcome::Early(f) => format!("{} early", n(f)),
            Outcome::Late(f) => format!("{} late", n(f)),
            Outcome::Wrong(t) => t.into(),
            Outcome::Missed => "Missed".into(),
        }
    }
}

/// How one step went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub gap: i64,
    pub min: i64,
    pub max: i64,
    pub ok: bool,
}

/// Follows the player through a list of steps.
#[derive(Clone, Debug, Default)]
struct Walk {
    /// The frame that the next step counts from. `None` before the first step of a sequence.
    from: Option<i64>,
    /// The frame of the first finished step.
    first: Option<i64>,
    /// The frame of every finished step.
    times: Vec<i64>,
    marks: Vec<Mark>,
    /// When the buttons of the next step came before their turn.
    hasty: Option<i64>,
    memory: Memory,
}

/// Extra frames until a missing step counts as given up. They let the player see how late it was.
const GRACE: i64 = 24;

impl Walk {
    fn at(from: i64) -> Self {
        Self { from: Some(from), ..Default::default() }
    }

    fn feed(&mut self, steps: &[Step], f: &Frame, before: &Frame) -> Option<Outcome> {
        // Buttons that finished a step in this frame say nothing about the next one.
        let mut rest = *f;
        while let Some(s) = steps.get(self.marks.len()) {
            let base = s.since.checked_sub(1).and_then(|i| self.times.iter().rev().nth(i + 1).copied()).or(self.from);
            let gap = base.map_or(s.min, |from| f.n - from);
            let max = s.max.max(s.min);
            let later = steps.get(self.marks.len() + 1).map_or(0, Step::wants);
            let mut done = s.fits(&rest, before, &mut self.memory, later);
            // A motion after a string may start from the direction that is still held. A dash needs
            // the same direction twice, so it has to be fresh.
            if let (None, true, What::Dir(d), Some(What::Dir(next))) =
                (done, self.marks.is_empty() && self.from.is_some() && gap >= s.min, s.what, steps.get(1).map(|s| s.what))
                && d != next
                && d.contains(&f.dir)
            {
                done = Some(Ok(()));
            }
            if done.is_none() && f.down & later != 0 {
                self.hasty = Some(f.n);
            }
            match done {
                Some(Ok(())) => {
                    let ok = (s.min..=max).contains(&gap);
                    self.marks.push(Mark { gap, min: s.min, max, ok });
                    if !ok {
                        return Some(if gap < s.min { Outcome::Early(s.min - gap) } else { Outcome::Late(gap - max) });
                    }
                    self.from = Some(f.n);
                    self.times.push(f.n);
                    rest.down &= !s.wants();
                    self.first = self.first.or(Some(f.n));
                    if self.marks.len() == steps.len() {
                        let perfect = self.marks.iter().zip(steps).all(|(m, s)| m.gap <= s.ideal);
                        return Some(if perfect { Outcome::Perfect } else { Outcome::Good });
                    }
                    let next = &steps[self.marks.len()];
                    // Buttons for this very frame that are already down can no longer be pressed.
                    if let Some(at) = self.hasty.take().filter(|_| next.max == 0 && f.held & next.wants() == next.wants() && f.down & next.wants() == 0) {
                        return Some(Outcome::Early(f.n - at));
                    }
                    if next.min > 0 && next.since == 0 {
                        // Two different buttons in the same frame are too early for the second one.
                        let both = next.wants() & !s.wants();
                        if both != 0 && f.down & both == both {
                            self.marks.push(Mark { gap: 0, min: next.min, max: next.max, ok: false });
                            return Some(Outcome::Early(next.min));
                        }
                        return None;
                    }
                }
                Some(Err(text)) => return self.from.map(|_| Outcome::Wrong(text)),
                None => return (self.from.is_some() && gap > max + GRACE).then_some(Outcome::Missed),
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// Before the first round, or until the next cue.
    Wait { until: i64 },
    /// The player does the steps. `cue` is the one on the screen, `from` the frame that counts.
    Act { cue: usize, from: i64 },
    Pause { until: i64 },
    Over { won: bool },
}

/// One finished round.
#[derive(Clone, Debug)]
pub struct Round {
    pub outcome: Outcome,
    pub marks: Vec<Mark>,
    pub cue: usize,
    /// The frames from the first finished step to the end.
    pub span: (i64, i64),
}

/// What comes out if the game sees these frames and the player does nothing else.
pub fn judge(steps: &[Step], frames: &[Frame]) -> Option<Outcome> {
    let mut walk = Walk::default();
    let mut before = Frame { dir: 5, ..Default::default() };
    for f in frames {
        if let Some(o) = walk.feed(steps, f, &before) {
            return Some(o);
        }
        before = *f;
    }
    None
}

/// The best results of one drill.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Best {
    pub score: u32,
    pub streak: u32,
    pub rank: String,
    pub wins: u32,
    pub plays: u32,
}

/// Health at the start of a match.
pub const HEALTH: i32 = 100;
const HIT: i32 = 14;
const PERFECT: i32 = 16;
const GOOD: i32 = 10;

/// A match against the drill: every success hurts the opponent, every mistake hurts the player.
#[derive(Clone, Debug)]
pub struct Match {
    pub drill: Drill,
    pub phase: Phase,
    pub you: i32,
    pub foe: i32,
    pub streak: u32,
    pub best_streak: u32,
    pub score: u32,
    pub rounds: Vec<Round>,
    /// A lead of a drill with cues has been done.
    led: bool,
    walk: Walk,
    before: Frame,
    seed: u64,
}

impl Match {
    pub fn new(drill: Drill, seed: u64) -> Self {
        Self {
            drill,
            // A moment to get the hands ready.
            phase: Phase::Wait { until: 45 },
            you: HEALTH,
            foe: HEALTH,
            streak: 0,
            best_streak: 0,
            score: 0,
            rounds: Vec::new(),
            led: false,
            walk: Walk::default(),
            before: Frame { dir: 5, ..Default::default() },
            seed: seed | 1,
        }
    }

    fn random(&mut self, below: u64) -> i64 {
        // xorshift64
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % below.max(1)) as i64
    }

    pub fn over(&self) -> bool {
        matches!(self.phase, Phase::Over { .. })
    }

    /// Steps that the player is doing now, and how each done one went.
    pub fn progress(&self) -> (&[Step], &[Mark]) {
        let cue = match self.phase {
            Phase::Act { cue, .. } => cue,
            _ => self.rounds.last().map_or(0, |r| r.cue),
        };
        let marks = match self.phase {
            Phase::Act { .. } => &self.walk.marks,
            _ => self.rounds.last().map_or(&self.walk.marks, |r| &r.marks),
        };
        (self.steps(cue), marks)
    }

    /// Any frame in which the cue is not shown yet.
    pub fn leading(&self) -> bool {
        !self.led && matches!(&self.drill.kind, Kind::React { lead, .. } if !lead.is_empty())
    }

    fn steps(&self, cue: usize) -> &[Step] {
        match &self.drill.kind {
            Kind::Sequence(s) => s,
            Kind::React { lead, .. } if self.leading() && !lead.is_empty() => lead,
            Kind::React { cues, .. } => &cues[cue.min(cues.len() - 1)].steps,
        }
    }

    pub fn accuracy(&self) -> Option<f32> {
        let n = self.rounds.len();
        (n > 0).then(|| self.rounds.iter().filter(|r| r.outcome.won()).count() as f32 / n as f32)
    }

    pub fn rank(&self) -> &'static str {
        let perfect = self.rounds.iter().filter(|r| r.outcome == Outcome::Perfect).count() as f32 / self.rounds.len().max(1) as f32;
        match self.accuracy().unwrap_or(0.0) {
            a if a >= 0.95 && perfect >= 0.5 => "S",
            a if a >= 0.85 => "A",
            a if a >= 0.70 => "B",
            a if a >= 0.50 => "C",
            _ => "D",
        }
    }

    /// Puts a finished match into the record. Returns true for a new best score.
    pub fn record(&self, best: &mut Best) -> bool {
        best.plays += 1;
        best.wins += u32::from(self.phase == Phase::Over { won: true });
        best.streak = best.streak.max(self.best_streak);
        let new = self.score > best.score;
        if new {
            best.score = self.score;
            best.rank = self.rank().to_owned();
        }
        new
    }

    fn begin(&mut self, n: i64) {
        self.led = false;
        match &self.drill.kind {
            Kind::Sequence(_) => {
                self.walk = Walk::default();
                self.phase = Phase::Act { cue: 0, from: n };
            }
            Kind::React { lead, .. } if !lead.is_empty() => {
                self.walk = Walk::default();
                self.phase = Phase::Act { cue: 0, from: n };
            }
            Kind::React { cues, .. } => {
                let count = cues.len() as u64;
                let cue = self.random(count) as usize;
                self.cue(cue, n);
            }
        }
    }

    fn cue(&mut self, cue: usize, n: i64) {
        self.led = true;
        self.walk = Walk::at(n);
        self.phase = Phase::Act { cue, from: n };
    }

    fn finish(&mut self, cue: usize, outcome: Outcome, n: i64) {
        if outcome.won() {
            self.streak += 1;
            self.best_streak = self.best_streak.max(self.streak);
            let perfect = outcome == Outcome::Perfect;
            self.foe -= if perfect { PERFECT } else { GOOD };
            self.score += if perfect { 150 } else { 100 } + 10 * (self.streak - 1).min(10);
        } else {
            self.streak = 0;
            self.you -= HIT;
        }
        let span = (self.walk.first.unwrap_or(n), n);
        self.rounds.push(Round { outcome, marks: std::mem::take(&mut self.walk.marks), cue, span });
        self.phase = if self.foe <= 0 || self.you <= 0 {
            Phase::Over { won: self.foe <= 0 }
        } else {
            Phase::Pause { until: n + if outcome.won() { 34 } else { 58 } }
        };
    }

    pub fn frame(&mut self, f: &Frame) {
        let before = std::mem::replace(&mut self.before, *f);
        match self.phase {
            Phase::Over { .. } => {}
            Phase::Pause { until } => {
                // The next round starts with a neutral stick and free buttons.
                if f.n >= until && f.held == 0 && f.dir == 5 {
                    let react = matches!(&self.drill.kind, Kind::React { lead, .. } if lead.is_empty());
                    let wait = if react { 40 + self.random(100) } else { 0 };
                    self.phase = Phase::Wait { until: f.n + wait };
                }
            }
            Phase::Wait { until } => {
                // Holding a direction or a button in advance does not help.
                if f.n >= until && f.held == 0 && f.dir == 5 {
                    self.begin(f.n);
                }
            }
            Phase::Act { cue, from } => {
                let steps = self.steps(cue).to_vec();
                // Nothing to do is also an answer.
                if steps.is_empty() {
                    if f.down != 0 {
                        self.finish(cue, Outcome::Wrong("Should have waited"), f.n);
                    } else if f.n >= from + 40 {
                        self.finish(cue, Outcome::Perfect, f.n);
                    }
                    return;
                }
                let Some(outcome) = self.walk.feed(&steps, f, &before) else { return };
                if self.leading() && outcome.won() {
                    let Kind::React { delay, cues, .. } = &self.drill.kind else { return };
                    let (at, count) = (f.n + delay, cues.len() as u64);
                    let cue = self.random(count) as usize;
                    self.cue(cue, at);
                } else {
                    self.finish(cue, outcome, f.n);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Acts = 1;
    const B: Acts = 2;

    fn drill(kind: Kind) -> Drill {
        Drill { id: "t", name: "Test", about: "".into(), kind }
    }

    /// Plays a list of frames, given as direction and held actions. Each entry lasts some frames.
    fn play(m: &mut Match, script: &[(i64, u8, Acts)]) {
        for (frames, dir, held) in script {
            for _ in 0..*frames {
                let before = m.before;
                let f = Frame { n: before.n + 1, dir: *dir, held: *held, down: held & !before.held, up: before.held & !held, ..Default::default() };
                m.frame(&f);
            }
        }
    }

    fn last(m: &Match) -> Outcome {
        m.rounds.last().expect("a finished round").outcome
    }

    #[test]
    fn a_sequence_is_judged_in_frames() {
        let steps = vec![step("Forward", What::Dir(&[6])), step("A", What::Press(A)).within(2, 4)];
        let run = |gap: i64| {
            let mut m = Match::new(drill(Kind::Sequence(steps.clone().into())), 1);
            play(&mut m, &[(50, 5, 0), (gap, 6, 0), (1, 6, A), (40, 5, 0)]);
            last(&m)
        };
        assert_eq!(run(1), Outcome::Early(1));
        assert_eq!(run(2), Outcome::Perfect);
        assert_eq!(run(4), Outcome::Good);
        assert_eq!(run(7), Outcome::Late(3));
        assert_eq!(run(40), Outcome::Missed);
    }

    /// A new dash counts from the last dash, not from the moment in which the stick let go.
    #[test]
    fn a_step_can_count_from_an_earlier_one() {
        let steps = vec![step("Forward", What::Dir(&[6])), step("Neutral", What::Dir(&[5])).within(1, 10), step("Again", What::Dir(&[6])).within(15, 18).since(1)];
        let run = |loose: i64| {
            let mut m = Match::new(drill(Kind::Sequence(steps.clone().into())), 1);
            play(&mut m, &[(50, 5, 0), (6, 6, 0), (loose, 5, 0), (3, 6, 0), (40, 5, 0)]);
            last(&m)
        };
        assert!(run(9).won());
        assert_eq!(run(7), Outcome::Early(2));
        assert_eq!(run(14), Outcome::Late(2));
    }

    #[test]
    fn a_wrong_button_and_a_wrong_direction_are_named() {
        let steps = vec![step("Down", What::Dir(&[2])), step("Down and A", What::With(&[2, 3], A)).within(1, 10)];
        let mut m = Match::new(drill(Kind::Sequence(steps.into())), 1);
        play(&mut m, &[(50, 5, 0), (3, 2, 0), (1, 2, B), (70, 5, 0)]);
        assert_eq!(last(&m), Outcome::Wrong("Wrong button"));
        play(&mut m, &[(3, 2, 0), (1, 6, A), (70, 5, 0)]);
        assert_eq!(last(&m), Outcome::Wrong("Wrong direction"));
        play(&mut m, &[(6, 2, 0), (1, 3, A)]);
        assert_eq!(last(&m), Outcome::Good);
        assert_eq!((m.you, m.foe, m.streak), (HEALTH - 2 * HIT, HEALTH - GOOD, 1));
    }

    #[test]
    fn steps_can_share_a_frame() {
        let steps = vec![step("Forward", What::Dir(&[6])), step("A", What::Press(A)).within(0, 3)];
        let mut m = Match::new(drill(Kind::Sequence(steps.into())), 1);
        play(&mut m, &[(50, 5, 0), (1, 6, A)]);
        assert_eq!(last(&m), Outcome::Perfect);
    }

    #[test]
    fn both_buttons_at_once_are_early_and_a_third_one_is_wrong() {
        let steps = vec![step("A", What::Press(A)), step("B", What::Press(B)).within(1, 3)];
        let mut m = Match::new(drill(Kind::Sequence(steps.into())), 1);
        play(&mut m, &[(50, 5, 0), (1, 5, A | B), (70, 5, 0)]);
        assert_eq!(last(&m), Outcome::Early(1));
        play(&mut m, &[(1, 5, A), (1, 5, A | B | 4), (70, 5, 0)]);
        assert_eq!(last(&m), Outcome::Wrong("Wrong button"));
        play(&mut m, &[(1, 5, A), (1, 5, A | B)]);
        assert_eq!(last(&m), Outcome::Perfect);
    }

    #[test]
    fn cues_need_the_right_answer_and_patience() {
        let cues = vec![
            Cue { show: "Low", tone: Tone::Danger, steps: vec![step("Low block", What::With(&[1, 2], A)).within(1, 20)].into() },
            Cue { show: "Nothing", tone: Tone::Stop, steps: Vec::new().into() },
        ];
        let mut m = Match::new(drill(Kind::React { lead: Vec::new().into(), delay: 0, cues: cues.into() }), 9);
        let mut seen = [0; 2];
        for _ in 0..4000 {
            if m.over() {
                break;
            }
            match m.phase {
                Phase::Act { cue: 0, .. } => {
                    seen[0] += 1;
                    play(&mut m, &[(12, 5, 0), (3, 1, A), (1, 5, 0)]);
                }
                Phase::Act { cue, .. } => {
                    seen[cue] += 1;
                    play(&mut m, &[(45, 5, 0)]);
                }
                _ => play(&mut m, &[(1, 5, 0)]),
            }
        }
        assert_eq!(m.phase, Phase::Over { won: true }, "{:?}", m.rounds);
        assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}");
        assert_eq!(m.you, HEALTH);
        let mut best = Best::default();
        assert!(m.record(&mut best));
        assert_eq!((best.wins, best.plays, best.streak), (1, 1, m.rounds.len() as u32));
    }

    #[test]
    fn a_lead_comes_before_its_cue() {
        let lead = vec![step("A", What::Press(A))];
        let cues = vec![Cue { show: "Hit", tone: Tone::Go, steps: vec![step("B", What::Press(B)).within(1, 15)].into() }];
        let mut m = Match::new(drill(Kind::React { lead: lead.into(), delay: 10, cues: cues.into() }), 3);
        play(&mut m, &[(60, 5, 0)]);
        assert!(m.leading() && m.rounds.is_empty());
        play(&mut m, &[(2, 5, A), (14, 5, 0), (1, 5, B)]);
        assert!(last(&m).won(), "{:?}", m.rounds);
        // Before the hit it does not count.
        play(&mut m, &[(80, 5, 0), (2, 5, A), (3, 5, 0), (1, 5, B)]);
        assert!(matches!(last(&m), Outcome::Early(_)), "{:?}", last(&m));
    }

    #[test]
    fn a_motion_may_start_from_a_held_direction() {
        let lead = vec![step("Low", What::With(&[1, 2], A))];
        let motion = vec![step("Down", What::Dir(&[2])), step("Forward", What::Dir(&[6])).within(1, 14), step("B", What::Press(B)).within(0, 14)];
        let cues = vec![Cue { show: "Hit", tone: Tone::Go, steps: motion.into() }];
        let mut m = Match::new(drill(Kind::React { lead: lead.into(), delay: 7, cues: cues.into() }), 3);
        play(&mut m, &[(60, 5, 0), (2, 2, A), (14, 2, 0), (2, 6, 0), (1, 6, B)]);
        assert!(last(&m).won(), "{:?}", m.rounds);
        // Forward, forward is a dash, and one held forward is not.
        let dash = vec![step("Forward", What::Dir(&[6])), step("Forward", What::Dir(&[6])).within(1, 14)];
        let mut m = Match::new(drill(Kind::React {
            lead: vec![step("Forward A", What::With(&[6], A))].into(),
            delay: 7,
            cues: vec![Cue { show: "Hit", tone: Tone::Go, steps: dash.into() }].into(),
        }), 3);
        play(&mut m, &[(60, 5, 0), (2, 6, A), (14, 6, 0), (1, 5, 0), (2, 6, 0), (60, 5, 0)]);
        assert_eq!(last(&m), Outcome::Missed);
    }

    #[test]
    fn a_match_can_be_lost() {
        let mut m = Match::new(drill(Kind::Sequence(vec![step("Down", What::Dir(&[2])), step("A", What::Press(A)).within(1, 3)].into())), 1);
        for _ in 0..12 {
            play(&mut m, &[(70, 5, 0), (2, 2, 0), (1, 2, B)]);
        }
        assert_eq!(m.phase, Phase::Over { won: false });
        assert_eq!(m.rank(), "D");
        assert_eq!(m.rounds.len(), 8, "eight mistakes end a match");
    }
}
