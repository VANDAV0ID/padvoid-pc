//! Turns a stream of timestamped reports into polling rate, click speed and stick figures.

use crate::frames::Samples;
use crate::gyro::Gyro;
use crate::model::{PadState, Stick, btn};
use crate::smash::Tracker;
use crate::stick::{StepMeter, StickTracker};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const CLICK_WINDOW: Duration = Duration::from_secs(1);
/// Longer silences mean the controller stopped sending, so they are not intervals.
const IDLE_GAP: Duration = Duration::from_millis(100);
/// Many controllers send only changes, so a short silence is normal use.
const IDLE_AFTER: Duration = Duration::from_millis(1500);
const BUCKET_MS: f64 = 100.0;

#[derive(Clone, Debug, Default)]
pub struct RateSummary {
    /// Average over the chosen window of active time.
    pub hz: f32,
    /// Average since the last reset.
    pub overall_hz: f32,
    pub peak_hz: f32,
    pub mean_ms: f32,
    pub min_ms: f32,
    pub max_ms: f32,
    /// Standard deviation of the interval between reports.
    pub jitter_ms: f32,
    pub idle: bool,
    pub total: u64,
    pub samples: u64,
}

/// About a tenth of a second of reports.
#[derive(Clone, Copy, Debug)]
struct Bucket {
    time_ms: f64,
    count: u64,
    /// Sum of squared intervals, for the standard deviation.
    squares: f64,
    min: f32,
    max: f32,
}

impl Bucket {
    const EMPTY: Bucket = Bucket { time_ms: 0.0, count: 0, squares: 0.0, min: f32::MAX, max: 0.0 };

    fn join(self, o: Bucket) -> Bucket {
        Bucket {
            time_ms: self.time_ms + o.time_ms,
            count: self.count + o.count,
            squares: self.squares + o.squares,
            min: self.min.min(o.min),
            max: self.max.max(o.max),
        }
    }

    fn hz(self) -> f32 {
        if self.time_ms > 0.0 { (self.count as f64 * 1000.0 / self.time_ms) as f32 } else { 0.0 }
    }
}

/// Measures the report rate over active time only, so a pause does not disturb the average.
pub struct RateMeter {
    /// How many seconds of active time the average covers.
    pub window_s: f32,
    done: VecDeque<Bucket>,
    current: Bucket,
    overall: Bucket,
    last: Option<Instant>,
    /// The next report only starts the clock. The time since a report before the reset is a pause.
    restarted: bool,
    peak_hz: f32,
    total: u64,
}

impl Default for RateMeter {
    fn default() -> Self {
        Self {
            window_s: 5.0,
            done: VecDeque::new(),
            current: Bucket::EMPTY,
            overall: Bucket::EMPTY,
            last: None,
            restarted: false,
            peak_hz: 0.0,
            total: 0,
        }
    }
}

impl RateMeter {
    /// Averages over so many seconds of active time.
    pub fn over(window_s: f32) -> Self {
        Self { window_s, ..Default::default() }
    }

    /// Records `count` reports that arrived since the previous call.
    pub fn push(&mut self, at: Instant, count: u32) {
        if count == 0 {
            return;
        }
        self.total += u64::from(count);
        let restarted = std::mem::take(&mut self.restarted);
        let Some(last) = self.last.replace(at).filter(|_| !restarted) else { return };
        let gap = at.saturating_duration_since(last);
        if gap > IDLE_GAP {
            return;
        }
        let gap = gap.as_secs_f64() * 1000.0;
        // One entry per report, so the average interval agrees with the rate.
        let each = gap / f64::from(count);
        let sample = Bucket {
            time_ms: gap,
            count: u64::from(count),
            squares: each * each * f64::from(count),
            min: each as f32,
            max: each as f32,
        };
        self.overall = self.overall.join(sample);
        self.current = self.current.join(sample);
        if self.current.time_ms < BUCKET_MS {
            return;
        }
        self.done.push_back(std::mem::replace(&mut self.current, Bucket::EMPTY));
        let limit = f64::from(self.window_s.clamp(0.5, 60.0)) * 1000.0;
        let mut time: f64 = self.done.iter().map(|b| b.time_ms).sum();
        while self.done.len() > 1 && time - self.done[0].time_ms >= limit {
            time -= self.done[0].time_ms;
            self.done.pop_front();
        }
        // The best second needs a full second, because a short burst is not a sustained rate.
        let mut second = Bucket::EMPTY;
        for b in self.done.iter().rev() {
            second = second.join(*b);
            if second.time_ms >= 1000.0 {
                self.peak_hz = self.peak_hz.max(second.hz());
                break;
            }
        }
    }

    pub fn last(&self) -> Option<Instant> {
        self.last
    }

    pub fn summary(&self, now: Instant) -> RateSummary {
        let all = self.done.iter().fold(self.current, |a, b| a.join(*b));
        let mut s = RateSummary {
            hz: all.hz(),
            overall_hz: self.overall.hz(),
            peak_hz: self.peak_hz,
            idle: self.last.is_none_or(|l| now.saturating_duration_since(l) > IDLE_AFTER),
            total: self.total,
            samples: all.count,
            ..Default::default()
        };
        if all.count > 0 {
            let mean = all.time_ms / all.count as f64;
            s.mean_ms = mean as f32;
            s.min_ms = all.min;
            s.max_ms = all.max;
            s.jitter_ms = (all.squares / all.count as f64 - mean * mean).max(0.0).sqrt() as f32;
        }
        s
    }

    pub fn reset(&mut self) {
        *self = RateMeter { last: self.last, restarted: true, window_s: self.window_s, ..Default::default() };
    }
}

#[derive(Clone, Debug, Default)]
pub struct ClickStat {
    pub total: u32,
    pub peak_cps: u32,
    pub down_since: Option<Instant>,
    pub last_hold: Option<Duration>,
    /// Presses that came so soon after the button was let go that no finger did them.
    pub bounces: u32,
    pub up_at: Option<Instant>,
    pub pace: Pace,
    pub(crate) recent: VecDeque<Instant>,
}

impl ClickStat {
    fn press(&mut self, at: Instant) {
        self.total += 1;
        self.pace.add(at, 1);
        self.bounces += u32::from(self.up_at.is_some_and(|t| at.saturating_duration_since(t) < crate::notes::BOUNCE));
        self.down_since = Some(at);
        self.recent.push_back(at);
        while self.recent.front().is_some_and(|t| at.saturating_duration_since(*t) >= CLICK_WINDOW) {
            self.recent.pop_front();
        }
        self.peak_cps = self.peak_cps.max(self.recent.len() as u32);
    }

    /// Presses during the last second.
    pub fn cps(&self, now: Instant) -> u32 {
        self.recent.iter().filter(|t| now.saturating_duration_since(**t) < CLICK_WINDOW).count() as u32
    }
}

const MINUTE: Duration = Duration::from_secs(60);
/// A stick direction counts from here, as in Melee.
const ZONE: f32 = 0.2875;

/// Events per minute.
#[derive(Clone, Debug, Default)]
pub struct Pace {
    pub peak: u32,
    recent: VecDeque<Instant>,
    first: Option<Instant>,
}

impl Pace {
    fn add(&mut self, at: Instant, n: u32) {
        self.first.get_or_insert(at);
        self.recent.extend((0..n).map(|_| at));
        while self.recent.front().is_some_and(|t| at.saturating_duration_since(*t) >= MINUTE) {
            self.recent.pop_front();
        }
        // The best value needs some time, because a short burst is not a pace.
        if self.first.is_some_and(|f| at.saturating_duration_since(f) >= Duration::from_secs(20)) {
            self.peak = self.peak.max(self.per_minute(at).unwrap_or(0));
        }
    }

    /// Events during the last minute. In the first minute, it is worked out from the time so far.
    pub fn per_minute(&self, now: Instant) -> Option<u32> {
        let time = now.saturating_duration_since(self.first?).min(MINUTE);
        if time < Duration::from_secs(3) {
            return None;
        }
        let n = self.recent.iter().filter(|t| now.saturating_duration_since(**t) < MINUTE).count();
        Some((n as f32 * 60.0 / time.as_secs_f32()).round() as u32)
    }
}

/// Counts inputs the way Slippi does: every press, and every time a stick enters another zone.
#[derive(Clone, Debug, Default)]
pub struct InputMeter {
    pub total: u32,
    pub pace: Pace,
    zones: [[i8; 2]; 2],
    pulled: [bool; 2],
}

impl InputMeter {
    fn update(&mut self, at: Instant, down: u128, s: &PadState) {
        // Analog triggers also have a button, which must not count twice.
        let mut new = (down & !(1 << btn::L2 | 1 << btn::R2)).count_ones();
        for (i, (v, b)) in [(s.lt, btn::L2), (s.rt, btn::R2)].into_iter().enumerate() {
            let on = s.pressed(b) || v > if self.pulled[i] { 0.25 } else { 0.3 };
            new += u32::from(on && !self.pulled[i]);
            self.pulled[i] = on;
        }
        for (old, stick) in self.zones.iter_mut().zip([s.left, s.right]) {
            // A stick that rests on the border would otherwise count all the time.
            let side = |v: f32, was: i8| {
                let edge = if was != 0 && f32::from(was) * v > 0.0 { ZONE - 0.05 } else { ZONE };
                if v.abs() < edge { 0 } else { v.signum() as i8 }
            };
            let zone = [side(stick.x, old[0]), side(stick.y, old[1])];
            new += u32::from(zone != *old && zone != [0, 0]);
            *old = zone;
        }
        if new == 0 {
            return;
        }
        self.total += new;
        self.pace.add(at, new);
    }

    pub fn per_minute(&self, now: Instant) -> Option<u32> {
        self.pace.per_minute(now)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    /// Increases with every press, so a reader can tell new presses from old ones.
    pub seq: u64,
    pub button: u8,
    pub at: Instant,
}

/// Live data for one controller. Written by its reader thread, read by the UI.
pub struct Live {
    pub state: PadState,
    pub rate: RateMeter,
    pub clicks: Vec<ClickStat>,
    pub left: StickTracker,
    pub right: StickTracker,
    /// Step size of the left and right trigger.
    pub triggers: [StepMeter; 2],
    /// Furthest pull of each trigger.
    pub trigger_max: [f32; 2],
    pub gyro: Gyro,
    pub inputs: InputMeter,
    pub smash: Tracker,
    /// Every change of the last seconds, for the practice games.
    pub samples: Samples,
    /// A finger has been on the touchpad.
    pub touched: bool,
    pub raw: Vec<u8>,
    pub last_press: Option<Press>,
    pub error: Option<String>,
    got_first: bool,
}

impl Default for Live {
    fn default() -> Self {
        Self {
            state: PadState::default(),
            rate: RateMeter::default(),
            clicks: vec![ClickStat::default(); btn::COUNT as usize],
            left: StickTracker::default(),
            right: StickTracker::default(),
            triggers: Default::default(),
            trigger_max: [0.0; 2],
            gyro: Gyro::default(),
            inputs: InputMeter::default(),
            smash: Tracker::default(),
            samples: Samples::default(),
            touched: false,
            raw: Vec::new(),
            last_press: None,
            error: None,
            got_first: false,
        }
    }
}

impl Live {
    pub fn apply(&mut self, at: Instant, reports: u32, state: PadState, raw: &[u8]) {
        // Buttons already held in the first report were not pressed just now.
        let before = if self.got_first { self.state.buttons } else { state.buttons };
        self.got_first = true;
        let mut changed = before ^ state.buttons;
        while changed != 0 {
            let b = changed.trailing_zeros() as u8;
            changed &= changed - 1;
            let stat = &mut self.clicks[b as usize];
            if state.pressed(b) {
                stat.press(at);
                let seq = self.last_press.map_or(1, |p| p.seq + 1);
                self.last_press = Some(Press { seq, button: b, at });
            } else if let Some(down) = stat.down_since.take() {
                stat.last_hold = Some(at.saturating_duration_since(down));
                stat.up_at = Some(at);
            }
        }
        self.inputs.update(at, state.buttons & !before, &state);
        self.smash.update(at, before, &state);
        // A light pull of an analog trigger already counts in most games.
        let pulled = u128::from(state.lt > 0.3) << btn::L2 | u128::from(state.rt > 0.3) << btn::R2;
        self.samples.push(at, state.buttons | pulled, state.left, state.right);
        self.left.update(at, state.left);
        self.right.update(at, state.right);
        for (i, v) in [state.lt, state.rt].into_iter().enumerate() {
            self.triggers[i].update(at, Stick { x: v, y: 0.0 });
            self.trigger_max[i] = self.trigger_max[i].max(v);
        }
        if let Some(m) = &state.motion {
            self.gyro.update(at, m);
        }
        self.touched |= state.touch.is_some_and(|t| t.iter().any(Option::is_some));
        self.rate.push(at, reports);
        self.raw.clear();
        self.raw.extend_from_slice(raw);
        self.state = state;
    }

    pub fn tick(&mut self, now: Instant) {
        self.left.tick(now);
        self.right.tick(now);
        self.smash.tick(now);
    }

    /// The button with the most presses during the last second.
    pub fn busiest(&self, now: Instant) -> Option<(u8, u32)> {
        let last = |b: u8| self.clicks[b as usize].recent.back().copied();
        (0..btn::COUNT)
            .map(|b| (b, self.clicks[b as usize].cps(now)))
            .filter(|c| c.1 > 0)
            .max_by_key(|c| (c.1, last(c.0)))
    }

    pub fn reset_stats(&mut self) {
        self.rate.reset();
        self.clicks = vec![ClickStat::default(); btn::COUNT as usize];
        self.left.reset();
        self.right.reset();
        self.triggers = Default::default();
        self.trigger_max = [0.0; 2];
        self.touched = false;
        self.gyro.reset();
        self.inputs = InputMeter::default();
        self.smash.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(meter: &mut RateMeter, start: Instant, every: Duration, n: u32, count: u32) -> Instant {
        let mut t = start;
        for _ in 0..n {
            t += every;
            meter.push(t, count);
        }
        t
    }

    #[test]
    fn time_before_a_reset_is_not_an_interval() {
        let (mut m, t) = (RateMeter::default(), Instant::now());
        m.push(t, 1);
        m.reset();
        for i in 0..=100 {
            m.push(t + Duration::from_millis(60 + i * 4), 1);
        }
        let s = m.summary(t + Duration::from_millis(460));
        assert!((s.hz - 250.0).abs() < 0.1 && (s.max_ms - 4.0).abs() < 0.01, "{s:?}");
    }

    #[test]
    fn steady_rates_are_exact() {
        for hz in [125u32, 250, 500, 1000, 8000] {
            let mut m = RateMeter::default();
            let end = feed(&mut m, Instant::now(), Duration::from_secs(1) / hz, hz * 2, 1);
            let s = m.summary(end);
            assert!((s.hz - hz as f32).abs() < hz as f32 * 0.002, "{hz}: {}", s.hz);
            assert!((s.peak_hz - hz as f32).abs() < hz as f32 * 0.01, "{hz}: {}", s.peak_hz);
            assert!(s.jitter_ms < 0.001);
            assert!(!s.idle);
        }
    }

    #[test]
    fn packet_counts_cover_reports_missed_between_samples() {
        // Sampling at 500 Hz while the counter advances by two is a 1000 Hz controller.
        let mut m = RateMeter::default();
        let end = feed(&mut m, Instant::now(), Duration::from_millis(2), 1000, 2);
        assert!((m.summary(end).hz - 1000.0).abs() < 2.0);
        assert!((m.summary(end).mean_ms - 1.0).abs() < 0.01);
    }

    #[test]
    fn average_interval_matches_the_rate_when_some_samples_hold_two_reports() {
        let mut m = RateMeter::default();
        let mut t = Instant::now();
        for i in 0..1000 {
            // A 1000 Hz controller sampled every 1.5 ms delivers one or two reports at a time.
            t += Duration::from_micros(1500);
            m.push(t, 1 + i % 2);
        }
        let s = m.summary(t);
        assert!((s.hz - 1000.0).abs() < 2.0);
        assert!((s.mean_ms - 1.0).abs() < 0.01, "{}", s.mean_ms);
    }

    #[test]
    fn pauses_do_not_lower_the_rate() {
        let mut m = RateMeter::default();
        let t = feed(&mut m, Instant::now(), Duration::from_millis(1), 1000, 1);
        let t = feed(&mut m, t + Duration::from_secs(3), Duration::from_millis(1), 1000, 1);
        assert!((m.summary(t).hz - 1000.0).abs() < 2.0);
        assert!(m.summary(t).max_ms < 1.1);
        let later = m.summary(t + Duration::from_secs(2));
        assert!(later.idle);
        assert!((later.hz - 1000.0).abs() < 2.0, "keeps the last reading while idle");
    }

    #[test]
    fn jitter_reflects_uneven_spacing() {
        let mut m = RateMeter::default();
        let mut t = Instant::now();
        for i in 0..500 {
            t += Duration::from_millis(if i % 2 == 0 { 2 } else { 6 });
            m.push(t, 1);
        }
        let s = m.summary(t);
        assert!((s.mean_ms - 4.0).abs() < 0.05);
        assert!((s.jitter_ms - 2.0).abs() < 0.05);
        assert!((s.max_ms - 6.0).abs() < 0.01 && (s.min_ms - 2.0).abs() < 0.01);
    }

    fn pressed(b: u8) -> PadState {
        PadState { buttons: 1 << b, ..Default::default() }
    }

    #[test]
    fn clicks_per_second_and_hold_time() {
        let mut l = Live::default();
        let t0 = Instant::now();
        l.apply(t0, 1, PadState::default(), &[]);
        for i in 0..10u32 {
            let t = t0 + Duration::from_millis(80) * (i + 1);
            l.apply(t, 1, pressed(btn::SOUTH), &[]);
            l.apply(t + Duration::from_millis(30), 1, PadState::default(), &[]);
        }
        let end = t0 + Duration::from_millis(840);
        let c = &l.clicks[btn::SOUTH as usize];
        assert_eq!((c.total, c.cps(end), c.peak_cps), (10, 10, 10));
        assert_eq!(c.last_hold, Some(Duration::from_millis(30)));
        assert_eq!(c.cps(end + Duration::from_secs(2)), 0);
        assert_eq!(l.last_press.unwrap().seq, 10);
    }

    #[test]
    fn inputs_per_minute_count_presses_and_stick_zones() {
        let mut l = Live::default();
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        l.apply(t0, 1, PadState::default(), &[]);
        assert_eq!(l.inputs.per_minute(at(0)), None);
        // Ten rounds of one second with a press, a trigger pull and two stick directions.
        for i in 0..10 {
            let t = 1000 * i;
            l.apply(at(t + 1), 1, pressed(btn::EAST), &[]);
            let pull = PadState { lt: 0.8, ..pressed(btn::L2) };
            l.apply(at(t + 200), 1, pull, &[]);
            for (ms, x) in [(300, 0.1), (400, 0.3), (410, 0.28), (420, 0.29), (500, 0.9), (600, 0.0), (700, -0.9), (800, 0.0)] {
                l.apply(at(t + ms), 1, PadState { left: Stick { x, y: 0.0 }, ..Default::default() }, &[]);
            }
        }
        assert_eq!(l.inputs.total, 40);
        let ipm = l.inputs.per_minute(at(10_001)).unwrap();
        assert!((239..=241).contains(&ipm), "{ipm}");
        assert_eq!(l.inputs.per_minute(at(80_000)), Some(0));
        l.reset_stats();
        assert_eq!(l.inputs.per_minute(at(80_000)), None);
    }

    #[test]
    fn the_busiest_button_leads() {
        let mut l = Live::default();
        let t0 = Instant::now();
        l.apply(t0, 1, PadState::default(), &[]);
        for (ms, b) in [(10, btn::EAST), (100, btn::SOUTH), (200, btn::SOUTH), (300, btn::EAST), (350, btn::NORTH)] {
            l.apply(t0 + Duration::from_millis(ms), 1, pressed(b), &[]);
            l.apply(t0 + Duration::from_millis(ms + 5), 1, PadState::default(), &[]);
        }
        let at = |ms| t0 + Duration::from_millis(ms);
        assert_eq!(l.busiest(at(400)), Some((btn::EAST, 2)), "the later one wins a tie");
        assert_eq!(l.busiest(at(1050)), Some((btn::SOUTH, 2)));
        assert_eq!(l.busiest(at(2000)), None);
    }

    #[test]
    fn buttons_held_at_connect_are_not_clicks() {
        let mut l = Live::default();
        l.apply(Instant::now(), 1, pressed(btn::START), &[]);
        assert_eq!(l.clicks[btn::START as usize].total, 0);
    }

    #[test]
    fn stick_angles_follow_the_documented_convention() {
        for (x, y, a) in [(1.0, 0.0, 0.0), (0.0, 1.0, 90.0), (-1.0, 0.0, 180.0), (0.0, -1.0, 270.0), (1.0, 1.0, 45.0)] {
            assert!((Stick { x, y }.angle() - a).abs() < 0.001);
        }
    }

    #[test]
    fn the_average_hides_short_swings_but_follows_a_real_change() {
        let mut m = RateMeter::default();
        let mut t = Instant::now();
        let mut shown = Vec::new();
        for i in 0..8000u32 {
            // 1000 Hz on average, but every tenth of a second swings between 800 and 1333 Hz.
            t += Duration::from_micros(if i / 100 % 2 == 0 { 1250 } else { 750 });
            m.push(t, 1);
            if i > 6000 && i % 250 == 0 {
                shown.push(m.summary(t).hz);
            }
        }
        assert!(shown.iter().all(|h| (h - 1000.0).abs() < 15.0), "{shown:?}");
        let t = feed(&mut m, t, Duration::from_millis(4), 1400, 1);
        assert!((m.summary(t).hz - 250.0).abs() < 1.0, "{}", m.summary(t).hz);
        assert!(m.summary(t).overall_hz > 400.0);
    }

    #[test]
    fn a_reset_clears_everything_that_was_measured() {
        let mut l = Live::default();
        let t = Instant::now();
        let s = |x: f32| PadState { left: Stick { x, y: 0.0 }, lt: x, ..pressed(btn::EAST) };
        l.apply(t, 1, PadState::default(), &[]);
        l.apply(t + Duration::from_millis(4), 1, s(1.0), &[]);
        assert!(l.trigger_max[0] == 1.0 && l.left.edge.at(0.0).is_some());
        l.reset_stats();
        assert!(l.trigger_max[0] == 0.0 && l.left.edge.at(0.0).is_none());
        assert_eq!(l.clicks[btn::EAST as usize].total, 0);
        assert_eq!(l.left.now.x, 1.0, "the current position is not a statistic");
    }
}
