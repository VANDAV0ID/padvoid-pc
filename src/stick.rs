//! Everything measured on one analog stick or trigger: outer edge, centring, step size, snapping
//! and how fast it reaches the edge.
//!
//! The figures follow the common meaning of circle error, asymmetry, center error and
//! resolution, so they can be compared with published stick tests.

use crate::gate::Hole;
use crate::model::Stick;
use crate::ring::RingTest;
use crate::snapback::Snapback;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Two degrees per bin.
pub const BINS: usize = 180;
const DEG: f32 = 360.0 / BINS as f32;
/// An 8-bit axis has no exact middle: it rests at +-0.004.
const CENTER: f32 = 0.006;

fn distance(a: Stick, b: Stick) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The voltage a stick's sensor would put out at this position, if it is fed with `supply` volts
/// and uses the full range. No controller sends real voltages to the PC.
pub fn axis_volts(position: f32, supply: f32) -> f32 {
    supply * (position.clamp(-1.0, 1.0) + 1.0) / 2.0
}

/// The furthest tilt seen in every direction. Kept until the readings are reset.
#[derive(Clone, Debug)]
pub struct Outline(pub [f32; BINS]);

impl Default for Outline {
    fn default() -> Self {
        Self([0.0; BINS])
    }
}

fn bin(angle: f32) -> usize {
    (angle / DEG) as usize % BINS
}

impl Outline {
    fn put(&mut self, angle: f32, m: f32) {
        let b = &mut self.0[bin(angle)];
        *b = b.max(m);
    }

    /// Adds a movement. Fast rolls skip bins between two reports, so those are filled in.
    pub fn add(&mut self, before: Stick, now: Stick) {
        let (m0, m1) = (before.magnitude(), now.magnitude());
        if m1 < 0.3 {
            return;
        }
        self.put(now.angle(), m1);
        let turn = (now.angle() - before.angle() + 540.0).rem_euclid(360.0) - 180.0;
        if m0 > 0.5 && m1 > 0.5 && turn.abs() > DEG && turn.abs() < 30.0 {
            let steps = (turn.abs() / DEG).ceil() as usize;
            for i in 1..steps {
                let t = i as f32 / steps as f32;
                self.put((before.angle() + turn * t).rem_euclid(360.0), m0 + (m1 - m0) * t);
            }
        }
    }

    pub fn coverage(&self) -> f32 {
        self.0.iter().filter(|r| **r > 0.0).count() as f32 / BINS as f32
    }

    pub fn complete(&self) -> bool {
        self.coverage() >= 0.95
    }

    /// The furthest tilt near this direction.
    pub fn at(&self, angle: f32) -> Option<f32> {
        Some(self.0[bin(angle.rem_euclid(360.0))]).filter(|r| *r > 0.0)
    }

    /// The furthest tilt within 10 degrees of a direction. Hardly any stick or firmware hits a
    /// direction exactly.
    pub fn reach(&self, angle: f32) -> Option<f32> {
        (-5..=5).filter_map(|d| self.at(angle + d as f32 * 2.0)).max_by(f32::total_cmp)
    }

    fn seen(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        self.0.iter().enumerate().filter(|(_, r)| **r > 0.0).map(|(i, r)| ((i as f32 + 0.5) * DEG, *r))
    }

    /// Direction and tilt of the shortest reach.
    pub fn lowest(&self) -> Option<(f32, f32)> {
        self.seen().min_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub fn highest(&self) -> Option<(f32, f32)> {
        self.seen().max_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub fn average(&self) -> Option<f32> {
        let n = self.seen().count();
        (n > 0).then(|| self.seen().map(|(_, r)| r).sum::<f32>() / n as f32)
    }

    /// Mean distance from a perfect circle.
    pub fn circle_error(&self) -> Option<f32> {
        self.complete()
            .then(|| self.seen().map(|(_, r)| (r - 1.0).abs()).sum::<f32>() / self.seen().count() as f32)
    }

    /// Mean difference between opposite directions, relative to their average.
    pub fn asymmetry(&self) -> Option<f32> {
        if !self.complete() {
            return None;
        }
        let pairs: Vec<f32> = (0..BINS / 2)
            .map(|i| (self.0[i], self.0[i + BINS / 2]))
            .filter(|(a, b)| *a > 0.0 && *b > 0.0)
            .map(|(a, b)| (a - b).abs() / ((a + b) / 2.0))
            .collect();
        (!pairs.is_empty()).then(|| pairs.iter().sum::<f32>() / pairs.len() as f32)
    }
}

/// Finds the smallest step a control can report from slow movement.
///
/// While a control moves slowly, most changes are exactly one step. Fast movement skips steps and
/// would make the control look coarser than it is, so it is left out.
#[derive(Clone, Debug, Default)]
pub struct StepMeter {
    last: Option<Stick>,
    period: Option<(Instant, Stick)>,
    pending: Vec<f32>,
    steps: VecDeque<f32>,
}

const STEPS_NEEDED: usize = 150;

impl StepMeter {
    pub fn update(&mut self, at: Instant, s: Stick) {
        let (start, from) = *self.period.get_or_insert((at, s));
        let elapsed = at.saturating_duration_since(start);
        if elapsed >= Duration::from_millis(50) {
            let speed = distance(s, from) / elapsed.as_secs_f32();
            if speed < 0.3 {
                self.steps.extend(self.pending.drain(..));
                while self.steps.len() > 1024 {
                    self.steps.pop_front();
                }
            }
            self.pending.clear();
            self.period = Some((at, s));
        }
        if let Some(last) = self.last.replace(s) {
            let d = distance(s, last);
            if d > 1e-6 && d < 0.06 && self.pending.len() < 4096 {
                self.pending.push(d);
            }
        }
    }

    /// 0 to 1, for telling the user how much more slow movement is needed.
    pub fn progress(&self) -> f32 {
        (self.steps.len() as f32 / STEPS_NEEDED as f32).min(1.0)
    }

    pub fn step(&self) -> Option<f32> {
        if self.steps.len() < STEPS_NEEDED {
            return None;
        }
        let mut v: Vec<f32> = self.steps.iter().copied().collect();
        v.sort_by(f32::total_cmp);
        Some(v[v.len() / 5])
    }

    /// Number of positions over a travel of `span`: 2 for a stick axis, 1 for a trigger.
    pub fn resolution(&self, span: f32) -> Option<Resolution> {
        let steps = (span / self.step()?).round() + 1.0;
        Some(Resolution { steps: steps as u32, bits: steps.log2() })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resolution {
    pub steps: u32,
    pub bits: f32,
}

/// Result of an automatic check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Finding {
    /// Not enough movement yet.
    Waiting,
    None,
    Found { value: f32, angle: Option<f32> },
}

/// Watches one of the four straight directions for snapping.
#[derive(Clone, Copy, Debug, Default)]
struct SnapMeter {
    near: u32,
    on_axis: u32,
    /// Smallest angle next to the axis that was reported, in degrees.
    closest: Option<f32>,
}

/// One quick movement between center and edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flick {
    pub seq: u64,
    /// Arrival of the first report at 99% of the reachable tilt.
    pub at: Instant,
    /// From leaving the center to `at`.
    pub travel: Duration,
    pub reports: u32,
}

#[derive(Clone, Debug)]
pub struct StickTracker {
    pub now: Stick,
    pub edge: Outline,
    /// Rolled with a ring around the stick that limits its travel. See [`Self::ring_mode`].
    pub ring: Outline,
    /// While on, movement goes to `ring` instead of `edge`.
    pub ring_mode: bool,
    pub ring_test: RingTest,
    pub snapback: Snapback,
    /// Offset from the center after the latest release.
    pub rest: Option<Stick>,
    pub steps: StepMeter,
    /// The deadzone that the controller applies itself.
    pub hole: Hole,
    pub flick: Option<Flick>,
    /// Crossing half tilt outwards. Used to compare two controllers.
    pub crossing: Option<(u64, Instant)>,
    pub back: Option<Duration>,
    rests: VecDeque<Stick>,
    settled_at: Stick,
    settled_since: Option<Instant>,
    been_away: bool,
    snaps: [SnapMeter; 4],
    small_values: u32,
    center_exits: u32,
    smallest_exit: f32,
    last_at: Option<Instant>,
    leaving: Option<(Instant, u32)>,
    outside: Option<Instant>,
    below_half: bool,
}

impl Default for StickTracker {
    fn default() -> Self {
        Self {
            now: Stick::default(),
            edge: Outline::default(),
            ring: Outline::default(),
            ring_mode: false,
            ring_test: RingTest::default(),
            snapback: Snapback::default(),
            rest: None,
            steps: StepMeter::default(),
            hole: Hole::default(),
            flick: None,
            crossing: None,
            back: None,
            rests: VecDeque::new(),
            settled_at: Stick::default(),
            settled_since: None,
            been_away: true,
            snaps: Default::default(),
            small_values: 0,
            center_exits: 0,
            smallest_exit: f32::MAX,
            last_at: None,
            leaving: None,
            outside: None,
            below_half: false,
        }
    }
}

impl StickTracker {
    pub fn update(&mut self, at: Instant, s: Stick) {
        let before = std::mem::replace(&mut self.now, s);
        self.flicks(at, before, s);
        if self.last_at.is_some() {
            if self.ring_mode {
                self.ring.add(before, s);
                self.ring_test.update(s);
            } else {
                self.edge.add(before, s);
                self.snapback.update(at, s);
            }
            self.center(at, before, s);
        }
        self.steps.update(at, s);
        self.hole.update(s);
        self.snapping(s);
        let m = s.magnitude();
        self.been_away |= m > 0.3;
        if distance(s, self.settled_at) > 0.02 || self.settled_since.is_none() {
            self.settled_at = s;
            self.settled_since = Some(at);
        }
        self.last_at = Some(at);
    }

    fn snapping(&mut self, s: Stick) {
        if s.magnitude() < 0.5 {
            return;
        }
        let nearest = (s.angle() / 90.0).round();
        let off = (s.angle() - nearest * 90.0).abs();
        if off > 8.0 {
            return;
        }
        let minor = s.x.abs().min(s.y.abs());
        let meter = &mut self.snaps[nearest as usize % 4];
        meter.near = meter.near.saturating_add(1);
        if minor < CENTER {
            meter.on_axis = meter.on_axis.saturating_add(1);
        } else {
            meter.closest = Some(meter.closest.map_or(off, |c| c.min(off)));
        }
    }

    fn center(&mut self, at: Instant, before: Stick, s: Stick) {
        let (m0, m1) = (before.magnitude(), s.magnitude());
        if (CENTER * 1.5..0.04).contains(&m1) {
            self.small_values = self.small_values.saturating_add(1);
        }
        // A quick flick also jumps over small values, so only short, slow exits count.
        let quick = m1 > 0.25;
        let gap = self.last_at.map(|l| at.saturating_duration_since(l));
        if m0 < CENTER * 1.5 && m1 >= CENTER * 1.5 && !quick && gap.is_some() {
            self.center_exits += 1;
            self.smallest_exit = self.smallest_exit.min(m1);
        }
    }

    fn flicks(&mut self, at: Instant, before: Stick, s: Stick) {
        let (m0, m1) = (before.magnitude(), s.magnitude());
        if m1 < 0.3 {
            self.below_half = true;
        } else if m1 >= 0.5 && std::mem::take(&mut self.below_half) {
            self.crossing = Some((self.crossing.map_or(1, |c| c.0 + 1), at));
        }
        // Some sticks never report 100%. Once the edge is known, it is the target.
        let edge = if self.edge.complete() { self.edge.at(s.angle()).unwrap_or(1.0) } else { 1.0 };
        let target = 0.99 * edge.clamp(0.7, 1.0);
        if m1 < 0.10 {
            self.leaving = None;
            if let Some(t) = self.outside.take() {
                // A stick that is led back by hand says nothing about its spring.
                let back = at.saturating_duration_since(t);
                self.back = Some(back).filter(|b| *b < Duration::from_millis(200)).or(self.back);
            }
        } else if m0 < 0.10 {
            // The movement started somewhere between the two reports.
            self.leaving = Some((self.last_at.unwrap_or(at), 0));
        }
        if m1 < 0.9 * target && m0 >= 0.9 * target {
            self.outside = Some(at);
        } else if m1 >= 0.9 * target {
            self.outside = None;
        }
        if let Some((start, reports)) = &mut self.leaving {
            *reports += 1;
            if m1 >= target {
                let seq = self.flick.map_or(1, |f| f.seq + 1);
                self.flick =
                    Some(Flick { seq, at, travel: at.saturating_duration_since(*start), reports: *reports });
                self.leaving = None;
            }
        }
    }

    /// Notices a released stick. A stick at rest may send nothing, so this needs a clock.
    pub fn tick(&mut self, now: Instant) {
        self.snapback.tick(now);
        let still = self
            .settled_since
            .is_some_and(|t| now.saturating_duration_since(t) > Duration::from_millis(400));
        if still && self.now.magnitude() < 0.3 {
            self.rest = Some(self.now);
            if std::mem::take(&mut self.been_away) {
                if self.rests.len() == 12 {
                    self.rests.pop_front();
                }
                self.rests.push_back(self.now);
            }
        }
    }

    /// Largest offset after a release.
    pub fn center_error(&self) -> Option<f32> {
        self.rests.iter().chain(self.rest.iter()).map(|r| r.magnitude()).max_by(f32::total_cmp)
    }

    pub fn releases(&self) -> usize {
        self.rests.len()
    }

    /// The controller reports a straight direction although the stick points slightly beside it.
    pub fn cardinal_snapping(&self) -> Finding {
        let mut worst: Option<(f32, f32)> = None;
        for (i, m) in self.snaps.iter().enumerate() {
            let width = m.closest.unwrap_or(8.0);
            if m.near >= 60 && m.on_axis >= 15 && width > 1.5 && worst.is_none_or(|w| width > w.0) {
                worst = Some((width, i as f32 * 90.0));
            }
        }
        match worst {
            Some((value, angle)) => Finding::Found { value, angle: Some(angle) },
            None if self.snaps.iter().all(|m| m.near >= 60) => Finding::None,
            None => Finding::Waiting,
        }
    }

    /// Springs never return to exactly the same spot. If every release reads as the same exact
    /// center, the controller is hiding small offsets.
    pub fn inner_deadzone(&self) -> Finding {
        if self.rests.len() < 5 {
            return Finding::Waiting;
        }
        let first = self.rests[0];
        if first.magnitude() < CENTER && self.rests.iter().all(|r| distance(*r, first) < 1e-4) {
            Finding::Found { value: 0.0, angle: None }
        } else {
            Finding::None
        }
    }

    /// The reported position jumps over small tilts.
    pub fn center_skip(&self) -> Finding {
        if self.small_values >= 10 {
            Finding::None
        } else if self.center_exits >= 6 && self.smallest_exit > 0.03 {
            Finding::Found { value: self.smallest_exit, angle: None }
        } else {
            Finding::Waiting
        }
    }

    pub fn low_resolution(&self) -> Finding {
        match self.steps.resolution(2.0) {
            None => Finding::Waiting,
            Some(r) if r.bits < 7.9 => Finding::Found { value: r.bits, angle: None },
            Some(_) => Finding::None,
        }
    }

    pub fn incomplete_range(&self) -> Finding {
        match self.edge.lowest() {
            Some((angle, r)) if self.edge.complete() => {
                if r < 0.97 { Finding::Found { value: r, angle: Some(angle) } } else { Finding::None }
            }
            _ => Finding::Waiting,
        }
    }

    pub fn reset(&mut self) {
        *self = Self { now: self.now, ring_mode: self.ring_mode, ..Default::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_centered_stick_sits_at_half_the_supply() {
        assert_eq!([-1.0, 0.0, 1.0].map(|x| axis_volts(x, 3.3)), [0.0, 1.65, 3.3]);
    }

    const MS: Duration = Duration::from_millis(1);

    fn polar(deg: f32, r: f32) -> Stick {
        let a = deg.to_radians();
        Stick { x: a.cos() * r, y: a.sin() * r }
    }

    fn quantize(s: Stick, steps: f32) -> Stick {
        let q = |v: f32| ((v + 1.0) / 2.0 * (steps - 1.0)).round() / (steps - 1.0) * 2.0 - 1.0;
        Stick { x: q(s.x), y: q(s.y) }
    }

    fn roll(t: &mut StickTracker, start: Instant, turns: f32, step: f32, f: impl Fn(f32) -> Stick) -> Instant {
        let mut at = start;
        for i in 0..(turns * 360.0 / step) as usize {
            at += MS;
            t.update(at, f((i as f32 * step).rem_euclid(360.0)));
        }
        at
    }

    #[test]
    fn a_round_stick_has_no_circle_error_even_when_rolled_fast() {
        let mut t = StickTracker::default();
        roll(&mut t, Instant::now(), 2.0, 9.0, |a| polar(a, 1.0));
        assert!(t.edge.complete());
        assert!(t.edge.circle_error().unwrap() < 1e-3);
        assert!(t.edge.asymmetry().unwrap() < 1e-3);
        assert_eq!(t.incomplete_range(), Finding::None);
    }

    #[test]
    fn outline_reports_the_weak_direction_and_asymmetry() {
        let mut t = StickTracker::default();
        // 10% short on the whole left side.
        roll(&mut t, Instant::now(), 2.0, 0.5, |a| polar(a, if (90.0..270.0).contains(&a) { 0.9 } else { 1.0 }));
        let (angle, low) = t.edge.lowest().unwrap();
        assert!((90.0..270.0).contains(&angle) && (low - 0.9).abs() < 1e-3);
        assert!((t.edge.highest().unwrap().1 - 1.0).abs() < 1e-3);
        assert!((t.edge.average().unwrap() - 0.95).abs() < 2e-3);
        assert!((t.edge.circle_error().unwrap() - 0.05).abs() < 2e-3);
        assert!((t.edge.asymmetry().unwrap() - 0.1 / 0.95).abs() < 3e-3);
        assert!(matches!(t.incomplete_range(), Finding::Found { value, .. } if (value - 0.9).abs() < 1e-3));
        assert_eq!(t.edge.at(0.0).map(|r| r.round()), Some(1.0));
        // Box controllers send a little more than zero for the other axis.
        let mut o = Outline::default();
        o.add(Stick::default(), Stick { x: -0.624, y: 0.004 });
        assert!(o.reach(180.0).is_some() && o.reach(0.0).is_none() && o.reach(90.0).is_none());
    }

    #[test]
    fn a_partly_rolled_edge_gives_no_verdict() {
        let mut t = StickTracker::default();
        roll(&mut t, Instant::now(), 0.5, 1.0, |a| polar(a, 1.0));
        assert_eq!(t.edge.circle_error(), None);
        assert_eq!(t.incomplete_range(), Finding::Waiting);
    }

    #[test]
    fn step_size_is_found_from_slow_movement() {
        for bits in [8u32, 10, 12] {
            let steps = 2f32.powi(bits as i32);
            let mut m = StepMeter::default();
            let start = Instant::now();
            for i in 0..8000u32 {
                let x = -0.6 + 1.2 * i as f32 / 8000.0;
                m.update(start + MS * i, quantize(Stick { x, y: 0.1 }, steps));
            }
            let r = m.resolution(2.0).unwrap();
            assert!((r.bits - bits as f32).abs() < 0.05, "{bits}: {r:?}");
        }
    }

    #[test]
    fn fast_movement_does_not_count_for_the_step_size() {
        let mut m = StepMeter::default();
        let start = Instant::now();
        for i in 0..4000u32 {
            m.update(start + MS * i, quantize(polar(i as f32, 1.0), 4096.0));
        }
        assert_eq!(m.step(), None);
    }

    #[test]
    fn snapping_is_told_apart_from_normal_sticks() {
        let mut good = StickTracker::default();
        roll(&mut good, Instant::now(), 6.0, 0.25, |a| quantize(polar(a, 1.0), 256.0));
        assert_eq!(good.cardinal_snapping(), Finding::None);
        let mut bad = StickTracker::default();
        roll(&mut bad, Instant::now(), 6.0, 0.25, |a| {
            let near = (a / 90.0).round() * 90.0;
            polar(if (a - near).abs() < 4.0 { near } else { a }, 1.0)
        });
        match bad.cardinal_snapping() {
            Finding::Found { value, .. } => assert!((value - 4.0).abs() < 0.6, "{value}"),
            f => panic!("{f:?}"),
        }
    }

    #[test]
    fn identical_centers_after_every_release_mean_a_deadzone() {
        let run = |rest: &dyn Fn(u32) -> Stick| {
            let mut t = StickTracker::default();
            let mut at = Instant::now();
            for i in 0..6 {
                t.update(at, polar(60.0 * i as f32, 0.8));
                at += MS * 10;
                t.update(at, rest(i));
                at += MS * 500;
                t.tick(at);
            }
            t
        };
        let dead = run(&|_| Stick::default());
        assert!(matches!(dead.inner_deadzone(), Finding::Found { .. }));
        let real = run(&|i| polar(60.0 * i as f32, 0.02));
        assert_eq!(real.inner_deadzone(), Finding::None);
        assert!((real.center_error().unwrap() - 0.02).abs() < 1e-4);
    }

    #[test]
    fn center_skip_needs_repeated_jumps() {
        let run = |first: f32| {
            let mut t = StickTracker::default();
            let mut at = Instant::now();
            for _ in 0..12 {
                for m in [0.0, first, first + 0.01, first + 0.02, 0.2, first, 0.0] {
                    at += MS * 4;
                    t.update(at, Stick { x: m, y: 0.0 });
                }
            }
            t.center_skip()
        };
        assert!(matches!(run(0.08), Finding::Found { value, .. } if (value - 0.08).abs() < 1e-4));
        assert_eq!(run(0.012), Finding::None);
    }

    #[test]
    fn flicks_are_timed_from_center_to_edge() {
        let mut t = StickTracker::default();
        let start = Instant::now();
        for (i, x) in [0.0, 0.0, 0.2, 0.6, 0.95, 1.0, 1.0].into_iter().enumerate() {
            t.update(start + MS * 4 * i as u32, Stick { x, y: 0.0 });
        }
        let f = t.flick.unwrap();
        assert_eq!((f.seq, f.travel, f.reports), (1, MS * 16, 4));
        assert_eq!(t.crossing.unwrap(), (1, start + MS * 12));
        for (i, x) in [0.7, 0.3, 0.05].into_iter().enumerate() {
            t.update(start + MS * (28 + 4 * i as u32), Stick { x, y: 0.0 });
        }
        assert_eq!(t.back, Some(MS * 8));
        assert_eq!(t.flick.unwrap().seq, 1);
    }

    #[test]
    fn ring_mode_keeps_the_outer_edge() {
        let mut t = StickTracker::default();
        let at = roll(&mut t, Instant::now(), 1.0, 1.0, |a| polar(a, 1.0));
        t.ring_mode = true;
        roll(&mut t, at, 1.0, 1.0, |a| polar(a, if a < 180.0 { 0.8 } else { 0.76 }));
        assert!((t.edge.average().unwrap() - 1.0).abs() < 1e-3);
        assert!((t.ring.asymmetry().unwrap() - 0.04 / 0.78).abs() < 6e-3);
    }
}
