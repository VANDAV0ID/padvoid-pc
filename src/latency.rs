//! Input latency tests.
//!
//! Software cannot see the moment a finger moves a button, so nothing here claims to be the full
//! delay from press to PC. Each test says what it covers:
//!
//! * [`ReportWait`]: how long a press waits for the controller's next report.
//! * [`DisplayDelay`]: from the report reaching this app to the frame that shows it.
//! * [`Comparison`]: which of two controllers is faster when both are pressed together.
//! * [`Reaction`]: from a flash to the press, which includes the person.

use crate::metrics::{Press, RateSummary};
use crate::stick::Flick;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReportWait {
    pub average_ms: f32,
    pub worst_ms: f32,
}

impl ReportWait {
    /// A press lands at a random point between two reports. On average it waits for half the
    /// interval, weighted towards long intervals because more presses land in them.
    pub fn from_rate(r: &RateSummary) -> Option<Self> {
        (r.samples >= 50 && r.mean_ms > 0.0).then(|| Self {
            average_ms: (r.mean_ms * r.mean_ms + r.jitter_ms * r.jitter_ms) / (2.0 * r.mean_ms),
            worst_ms: r.max_ms,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub n: usize,
    pub mean: f32,
    pub min: f32,
    pub max: f32,
    pub deviation: f32,
}

impl Stats {
    /// Whether the average differs from zero by more than chance explains (two standard errors).
    pub fn is_clear(&self) -> bool {
        self.mean.abs() >= (2.0 * self.deviation / (self.n as f32).sqrt()).max(0.1)
    }
}

pub fn stats(v: impl IntoIterator<Item = f32>) -> Option<Stats> {
    let v: Vec<f32> = v.into_iter().collect();
    if v.is_empty() {
        return None;
    }
    let n = v.len() as f32;
    let mean = v.iter().sum::<f32>() / n;
    Some(Stats {
        n: v.len(),
        mean,
        min: v.iter().copied().fold(f32::INFINITY, f32::min),
        max: v.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        deviation: (v.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / n).sqrt(),
    })
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}

/// Something that happened on a controller. `seq` counts up with every new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub seq: u64,
    pub at: Instant,
}

impl From<Press> for Event {
    fn from(p: Press) -> Self {
        Self { seq: p.seq, at: p.at }
    }
}

/// Notices each event exactly once.
#[derive(Default)]
pub struct Watcher {
    seen: Option<u64>,
}

impl Watcher {
    pub fn new_event(&mut self, e: Option<Event>) -> Option<Event> {
        let seq = e.map_or(0, |e| e.seq);
        // Events from before the test started do not count. After a reset, `seq` starts over.
        let is_new = self.seen.is_some_and(|s| seq > s);
        self.seen = Some(seq);
        e.filter(|_| is_new)
    }
}

/// The middle value, which a few bad samples cannot move much.
pub fn median(v: &[f32]) -> Option<f32> {
    let mut v = v.to_vec();
    v.sort_by(f32::total_cmp);
    let n = v.len();
    (n > 0).then(|| (v[(n - 1) / 2] + v[n / 2]) / 2.0)
}

/// Quick movements of one stick from the center to the edge.
#[derive(Default)]
pub struct FlickLog {
    watcher: Watcher,
    pub travel_ms: Vec<f32>,
    pub reports: Vec<f32>,
}

impl FlickLog {
    pub fn update(&mut self, flick: Option<Flick>) {
        let new = self.watcher.new_event(flick.map(|f| Event { seq: f.seq, at: f.at }));
        if let (Some(_), Some(f)) = (new, flick)
            && f.travel < Duration::from_millis(150)
        {
            self.travel_ms.push(ms(f.travel));
            self.reports.push(f.reports as f32);
        }
    }

    /// The fastest movement says most about the controller, because the thumb adds the least.
    pub fn fastest(&self) -> Option<f32> {
        self.travel_ms.iter().copied().min_by(f32::total_cmp)
    }
}

#[derive(Default)]
pub struct DisplayDelay {
    watcher: Watcher,
    samples: VecDeque<f32>,
}

impl DisplayDelay {
    /// Call at the end of a frame that has drawn the newest press.
    pub fn frame_drawn(&mut self, press: Option<Press>, now: Instant) {
        if let Some(p) = self.watcher.new_event(press.map(Event::from)) {
            if self.samples.len() == 200 {
                self.samples.pop_front();
            }
            self.samples.push_back(ms(now.saturating_duration_since(p.at)));
        }
    }

    pub fn stats(&self) -> Option<Stats> {
        stats(self.samples.iter().copied())
    }
}

/// Events further apart than this were not meant to be simultaneous.
const PAIR_WINDOW: Duration = Duration::from_millis(80);

#[derive(Default)]
pub struct Comparison {
    a: Watcher,
    b: Watcher,
    pending: Option<(bool, Instant)>,
    /// Positive when B arrived after A.
    pub offsets: Vec<f32>,
}

impl Comparison {
    pub fn update(&mut self, a: Option<Event>, b: Option<Event>) {
        let mut new: Vec<(bool, Instant)> = Vec::with_capacity(2);
        new.extend(self.a.new_event(a).map(|p| (true, p.at)));
        new.extend(self.b.new_event(b).map(|p| (false, p.at)));
        new.sort_by_key(|p| p.1);
        for (from_a, at) in new {
            match self.pending.take() {
                Some((other, before)) if other != from_a && at.saturating_duration_since(before) <= PAIR_WINDOW => {
                    let gap = ms(at.saturating_duration_since(before));
                    self.offsets.push(if from_a { -gap } else { gap });
                }
                _ => self.pending = Some((from_a, at)),
            }
        }
    }

    pub fn stats(&self) -> Option<Stats> {
        stats(self.offsets.iter().copied())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Idle,
    /// Waiting for a random time so that the flash cannot be predicted.
    Armed { fire_at: Instant },
    /// The flash is on screen since `at`.
    Go { at: Instant },
    TooEarly,
}

pub struct Reaction {
    pub phase: Phase,
    pub results: Vec<f32>,
    watcher: Watcher,
}

impl Default for Reaction {
    fn default() -> Self {
        Self { phase: Phase::Idle, results: Vec::new(), watcher: Watcher::default() }
    }
}

impl Reaction {
    pub fn arm(&mut self, now: Instant) {
        self.phase = Phase::Armed { fire_at: now + random_delay() };
    }

    pub fn update(&mut self, press: Option<Press>, now: Instant) {
        let press = self.watcher.new_event(press.map(Event::from));
        match self.phase {
            Phase::Armed { .. } if press.is_some() => self.phase = Phase::TooEarly,
            Phase::Armed { fire_at } if now >= fire_at => self.phase = Phase::Go { at: now },
            Phase::Go { at } => {
                if let Some(p) = press {
                    self.phase = if p.at < at {
                        Phase::TooEarly
                    } else {
                        self.results.push(ms(p.at.duration_since(at)));
                        Phase::Idle
                    };
                }
            }
            _ => {}
        }
    }

    pub fn stats(&self) -> Option<Stats> {
        stats(self.results.iter().copied())
    }
}

/// 1.5 to 4 seconds. The standard library seeds its hasher randomly, which is random enough here.
fn random_delay() -> Duration {
    use std::hash::{BuildHasher, RandomState};
    Duration::from_millis(1500 + RandomState::new().hash_one(0u8) % 2500)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(seq: u64, at: Instant) -> Option<Press> {
        Some(Press { seq, button: 0, at })
    }

    fn event(seq: u64, at: Instant) -> Option<Event> {
        Some(Event { seq, at })
    }

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn small_differences_name_no_winner() {
        let clear = |v: &[f32]| stats(v.iter().copied()).unwrap().is_clear();
        assert!(!clear(&[1.5, -1.5, 1.4, -1.6]));
        assert!(!clear(&[0.0, 0.0, 0.0]));
        assert!(clear(&[4.0, 5.0, 4.5, 3.5]));
        assert!(clear(&[-4.0, -5.0, -4.5, -3.5]));
    }

    #[test]
    fn only_quick_flicks_count_and_the_median_ignores_outliers() {
        let t = Instant::now();
        let mut log = FlickLog::default();
        let flick = |seq, travel: u64| Some(Flick { seq, at: t + MS * (seq as u32 * 500), travel: MS * travel as u32, reports: 8 });
        log.update(None);
        for (i, travel) in [30, 24, 26, 900, 25, 140].into_iter().enumerate() {
            log.update(flick(i as u64 + 1, travel));
            log.update(flick(i as u64 + 1, travel));
        }
        assert_eq!(log.travel_ms.len(), 5);
        assert!((log.fastest().unwrap() - 24.0).abs() < 0.01);
        assert!((median(&log.travel_ms).unwrap() - 26.0).abs() < 0.01);
        assert_eq!((median(&[]), median(&[1.0, 3.0])), (None, Some(2.0)));
    }

    #[test]
    fn average_wait_is_half_the_interval() {
        let r = RateSummary { samples: 100, mean_ms: 4.0, max_ms: 5.0, ..Default::default() };
        assert_eq!(ReportWait::from_rate(&r), Some(ReportWait { average_ms: 2.0, worst_ms: 5.0 }));
        // Alternating 2 and 6 ms: presses land in the 6 ms gap three times as often.
        let r = RateSummary { jitter_ms: 2.0, ..r };
        assert_eq!(ReportWait::from_rate(&r).unwrap().average_ms, 2.5);
        assert_eq!(ReportWait::from_rate(&RateSummary::default()), None);
    }

    #[test]
    fn display_delay_counts_each_press_once_and_skips_old_ones() {
        let t = Instant::now();
        let mut d = DisplayDelay::default();
        d.frame_drawn(press(3, t), t + MS * 500);
        assert_eq!(d.stats(), None);
        d.frame_drawn(press(4, t + MS * 600), t + MS * 608);
        d.frame_drawn(press(4, t + MS * 600), t + MS * 616);
        let s = d.stats().unwrap();
        assert_eq!(s.n, 1);
        assert!((s.mean - 8.0).abs() < 0.01);
    }

    #[test]
    fn the_very_first_press_counts_once_watching_has_begun() {
        let t = Instant::now();
        let mut d = DisplayDelay::default();
        d.frame_drawn(None, t);
        d.frame_drawn(press(1, t), t + MS * 5);
        assert_eq!(d.stats().unwrap().n, 1);
    }

    #[test]
    fn comparison_pairs_presses_and_keeps_the_sign() {
        let t = Instant::now();
        let mut c = Comparison::default();
        c.update(None, None);
        c.update(event(1, t), None);
        c.update(event(1, t), event(1, t + MS * 6));
        c.update(event(2, t + MS * 1004), event(2, t + MS * 1000));
        assert_eq!(c.offsets.iter().map(|x| x.round()).collect::<Vec<_>>(), [6.0, -4.0]);
        // Too far apart, and two presses on the same controller.
        c.update(event(3, t + MS * 2000), event(2, t));
        c.update(event(3, t + MS * 2000), event(3, t + MS * 2500));
        c.update(event(3, t), event(4, t + MS * 2550));
        assert_eq!(c.offsets.len(), 2);
    }

    #[test]
    fn reaction_test_flow() {
        let t = Instant::now();
        let mut r = Reaction::default();
        r.update(None, t);
        r.arm(t);
        let Phase::Armed { fire_at } = r.phase else { panic!() };
        assert!(fire_at >= t + MS * 1500 && fire_at < t + MS * 4000);
        r.update(None, fire_at);
        assert_eq!(r.phase, Phase::Go { at: fire_at });
        r.update(press(1, fire_at + MS * 200), fire_at + MS * 210);
        assert_eq!(r.phase, Phase::Idle);
        assert!((r.results[0] - 200.0).abs() < 0.01);

        r.arm(t);
        r.update(press(2, t + MS), t + MS * 2);
        assert_eq!(r.phase, Phase::TooEarly);
        assert_eq!(r.results.len(), 1);
    }
}
