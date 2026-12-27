//! Measurements for mice. All of them use the raw counts of the sensor, so the pointer speed and
//! acceleration of the system do not matter.

use crate::keys::KeyboardInfo;
use crate::metrics::{Press, RateMeter};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// What is known about a mouse is the same as for a keyboard.
pub type MouseInfo = KeyboardInfo;

pub const LEFT: usize = 0;
pub const RIGHT: usize = 1;
pub const MIDDLE: usize = 2;
pub const BACK: usize = 3;
pub const FORWARD: usize = 4;
pub const BUTTONS: [&str; 5] = ["Left", "Right", "Middle", "Back", "Forward"];

/// No finger lets go and presses again this fast. Worn switches do.
pub const BOUNCE: Duration = Duration::from_millis(25);
/// One step of a normal wheel.
pub const NOTCH: i32 = 120;
const CM_PER_INCH: f32 = 2.54;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dpi: u32,
    /// Index in [`GAMES`].
    pub game: usize,
    pub sens: f32,
    /// Length for the DPI test in centimetres.
    pub ruler: f32,
    /// Best results of the click test and the aim test.
    pub best_clicks: f32,
    pub best_aim_ms: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { dpi: 800, game: 0, sens: 1.0, ruler: 10.0, best_clicks: 0.0, best_aim_ms: 0.0 }
    }
}

/// Games and how many degrees they turn per count at sensitivity 1.
pub const GAMES: [(&str, f32); 6] =
    [("Counter-Strike 2", 0.022), ("Apex Legends", 0.022), ("Valorant", 0.07), ("Overwatch 2", 0.0066), ("Team Fortress 2", 0.022), ("Quake", 0.022)];

/// How far the mouse moves for a full turn, in centimetres.
pub fn cm_per_turn(dpi: f32, sens: f32, yaw: f32) -> f32 {
    360.0 / (sens * yaw).max(1e-6) / dpi.max(1.0) * CM_PER_INCH
}

/// The sensitivity with which another game needs the same way for a full turn.
pub fn convert(sens: f32, from: f32, to: f32) -> f32 {
    sens * from / to
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Button {
    pub count: u32,
    pub down: Option<Instant>,
    up: Option<Instant>,
    pub hold: Option<Duration>,
    pub shortest_gap: Option<Duration>,
    pub bounces: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Wheel {
    pub up: u32,
    pub down: u32,
    pub tilt: [u32; 2],
    /// Steps against the direction in the middle of a quick turn.
    pub wrong: u32,
    /// The wheel reports parts of a step.
    pub fine: bool,
    /// The last steps: time and direction.
    recent: VecDeque<(Instant, bool)>,
    /// Parts of a step that are not a whole one yet.
    rest: i32,
    /// Most steps within one second.
    pub peak: u32,
}

impl Wheel {
    /// When the wheel turned last, and whether that was up.
    pub fn last(&self) -> Option<(Instant, bool)> {
        self.recent.back().copied()
    }
}

/// One report with movement.
#[derive(Clone, Copy, Debug)]
pub struct Move {
    pub at: Instant,
    /// Sum of all counts up to here. Up is positive.
    pub x: i64,
    pub y: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snap {
    /// Percent of nearly straight strokes that are exactly straight.
    Likely(u32),
    None(u32),
}

pub struct MouseLive {
    pub buttons: [Button; 5],
    pub wheel: Wheel,
    pub rate: RateMeter,
    /// Reports of the last seconds.
    pub trail: VecDeque<Move>,
    /// Times between reports in milliseconds.
    pub gaps: VecDeque<f32>,
    pub x: i64,
    pub y: i64,
    /// Counts of all movement, without regard to the direction.
    pub way: f64,
    /// Fastest movement in counts per second.
    pub fastest: f32,
    /// Largest single step in counts.
    pub largest: f32,
    /// Start of the stroke that is looked at for angle snapping.
    stroke: Option<(i64, i64, f64)>,
    /// Angles of strokes to the nearest straight direction, in degrees.
    pub strokes: VecDeque<f32>,
    pub clicks: VecDeque<Instant>,
    last: Option<Press>,
    seq: u64,
}

impl Default for MouseLive {
    fn default() -> Self {
        Self {
            buttons: Default::default(),
            wheel: Wheel::default(),
            rate: RateMeter::over(2.0),
            trail: VecDeque::new(),
            gaps: VecDeque::new(),
            x: 0,
            y: 0,
            way: 0.0,
            fastest: 0.0,
            largest: 0.0,
            stroke: None,
            strokes: VecDeque::new(),
            clicks: VecDeque::new(),
            last: None,
            seq: 0,
        }
    }
}

const TRAIL: Duration = Duration::from_millis(2500);
const GAPS: usize = 4000;
const SECOND: Duration = Duration::from_secs(1);

impl MouseLive {
    /// Feeds the counts of one report. Down is positive, as in the report.
    pub fn moved(&mut self, at: Instant, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        if let Some(l) = self.rate.last() {
            let gap = at.saturating_duration_since(l).as_secs_f32() * 1000.0;
            if gap < 40.0 {
                self.gaps.push_back(gap);
                if self.gaps.len() > GAPS {
                    self.gaps.pop_front();
                }
            } else {
                // A new movement.
                self.stroke = None;
            }
        }
        self.rate.push(at, 1);
        self.x += i64::from(dx);
        self.y -= i64::from(dy);
        let size = (dx as f32).hypot(dy as f32);
        self.way += f64::from(size);
        self.largest = self.largest.max(size);
        self.trail.push_back(Move { at, x: self.x, y: self.y });
        while self.trail.front().is_some_and(|t| at.saturating_duration_since(t.at) > TRAIL) {
            self.trail.pop_front();
        }
        // Speed over at least 8 ms, because single reports are not evenly spaced.
        if let Some(s) = self.trail.iter().rev().find(|t| at.saturating_duration_since(t.at) >= Duration::from_millis(8)) {
            let time = at.saturating_duration_since(s.at).as_secs_f32();
            if time < 0.030 {
                self.fastest = self.fastest.max(((self.x - s.x) as f32).hypot((self.y - s.y) as f32) / time);
            }
        }
        let (sx, sy, way) = *self.stroke.get_or_insert((self.x, self.y, self.way));
        if self.way - way >= 60.0 {
            let (dx, dy) = ((self.x - sx).unsigned_abs() as f32, (self.y - sy).unsigned_abs() as f32);
            let off = dx.min(dy).atan2(dx.max(dy)).to_degrees();
            // Curves and circles are no strokes.
            if dx.hypot(dy) > 54.0 && off <= 8.0 {
                self.strokes.push_back(off);
                if self.strokes.len() > 200 {
                    self.strokes.pop_front();
                }
            }
            self.stroke = Some((self.x, self.y, self.way));
        }
    }

    pub fn button(&mut self, at: Instant, button: usize, down: bool) {
        let Some(b) = self.buttons.get_mut(button) else { return };
        if b.down.is_some() == down {
            return;
        }
        if down {
            b.down = Some(at);
            b.count += 1;
            if let Some(gap) = b.up.map(|u| at.saturating_duration_since(u)) {
                b.shortest_gap = Some(b.shortest_gap.map_or(gap, |g| g.min(gap)));
                b.bounces += u32::from(gap < BOUNCE);
            }
            self.clicks.push_back(at);
            while self.clicks.front().is_some_and(|c| at.saturating_duration_since(*c) > SECOND * 10) {
                self.clicks.pop_front();
            }
            self.seq += 1;
            self.last = Some(Press { seq: self.seq, button: button as u8, at });
        } else {
            b.hold = b.down.take().map(|d| at.saturating_duration_since(d));
            b.up = Some(at);
        }
    }

    /// `delta` is 120 for a whole step away from the hand.
    pub fn scrolled(&mut self, at: Instant, delta: i32, sideways: bool) {
        if delta == 0 {
            return;
        }
        if sideways {
            self.wheel.tilt[usize::from(delta > 0)] += 1;
            return;
        }
        let w = &mut self.wheel;
        w.fine |= delta % NOTCH != 0;
        w.rest += delta;
        while w.rest.abs() >= NOTCH {
            let up = w.rest > 0;
            w.rest -= NOTCH * w.rest.signum();
            if up {
                w.up += 1;
            } else {
                w.down += 1;
            }
            let quick = |a: &(Instant, bool), b: Instant| b.saturating_duration_since(a.0) < Duration::from_millis(120);
            if let [.., a, b] = w.recent.make_contiguous()
                && a.1 == up
                && b.1 != up
                && quick(a, b.0)
                && quick(b, at)
            {
                w.wrong += 1;
            }
            w.recent.push_back((at, up));
            while w.recent.front().is_some_and(|r| at.saturating_duration_since(r.0) > SECOND) {
                w.recent.pop_front();
            }
            w.peak = w.peak.max(w.recent.len() as u32);
        }
    }

    /// A copy for drawing, without the rate meter.
    pub fn picture(&self) -> Self {
        Self {
            buttons: self.buttons,
            wheel: self.wheel.clone(),
            trail: self.trail.clone(),
            gaps: self.gaps.clone(),
            strokes: self.strokes.clone(),
            clicks: self.clicks.clone(),
            x: self.x,
            y: self.y,
            way: self.way,
            fastest: self.fastest,
            largest: self.largest,
            last: self.last,
            seq: self.seq,
            ..Default::default()
        }
    }

    pub fn last_press(&self) -> Option<Press> {
        self.last
    }

    pub fn last_event(&self) -> Option<Instant> {
        self.rate.last().max(self.last.map(|l| l.at)).max(self.wheel.recent.back().map(|r| r.0))
    }

    pub fn per_second(&self, now: Instant) -> u32 {
        self.clicks.iter().rev().take_while(|c| now.saturating_duration_since(**c) < SECOND).count() as u32
    }

    /// Whether the mouse straightens lines. Needs many strokes that are nearly straight.
    pub fn snapping(&self) -> Option<Snap> {
        if self.strokes.len() < 40 {
            return None;
        }
        let exact = self.strokes.iter().filter(|s| **s < 0.4).count();
        let share = (exact * 100 / self.strokes.len()) as u32;
        // A hand draws about every tenth stroke exactly straight.
        Some(if share >= 65 { Snap::Likely(share) } else { Snap::None(share) })
    }

    pub fn reset(&mut self) {
        let mut buttons = [Button::default(); 5];
        for (new, old) in buttons.iter_mut().zip(self.buttons) {
            new.down = old.down;
        }
        *self = Self { buttons, seq: self.seq, ..Default::default() };
    }
}

/// The part of the times between reports in each of these classes, as a share of the expected time.
pub fn spread(gaps: &VecDeque<f32>, bins: usize) -> Option<(f32, Vec<f32>)> {
    if gaps.len() < 60 {
        return None;
    }
    let mut v: Vec<f32> = gaps.iter().copied().collect();
    v.sort_unstable_by(f32::total_cmp);
    let middle = v[v.len() / 2].max(0.01);
    let mut out = vec![0.0; bins];
    for g in &v {
        // The middle of the chart is the usual time, the right end twice as much and more.
        let i = (g / middle / 2.0 * bins as f32) as usize;
        out[i.min(bins - 1)] += 1.0 / v.len() as f32;
    }
    Some((middle, out))
}

/// Counts per inch from a movement of a known length.
pub fn dpi(counts: f32, cm: f32) -> f32 {
    counts / (cm / CM_PER_INCH).max(0.01)
}

pub struct Mouse {
    pub info: MouseInfo,
    live: Mutex<MouseLive>,
}

impl Mouse {
    pub fn live(&self) -> MutexGuard<'_, MouseLive> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Shared between the thread that reads mice and the page that shows them. As with keys, nothing
/// is read unless the page is open and PadVoid is in front, or the viewer for OBS is open.
#[derive(Default)]
pub struct Reader {
    wanted: AtomicBool,
    pub focused: AtomicBool,
    /// Read as well while another program is in front.
    pub everywhere: AtomicBool,
    started: AtomicBool,
    mice: Mutex<Vec<Arc<Mouse>>>,
    problem: Mutex<Option<String>>,
}

impl Reader {
    /// Turns reading on or off. Returns true if the thread has to be started first.
    pub fn want(&self, on: bool, focused: bool) -> bool {
        self.focused.store(focused, Ordering::Relaxed);
        self.wanted.store(on, Ordering::Relaxed);
        if !on || !focused {
            let now = Instant::now();
            for m in self.mice() {
                (0..BUTTONS.len()).for_each(|b| m.live().button(now, b, false));
            }
        }
        on && !self.started.swap(true, Ordering::SeqCst)
    }

    pub fn is_wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }

    pub fn mice(&self) -> Vec<Arc<Mouse>> {
        self.mice.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn mouse(&self, key: &str, describe: impl FnOnce() -> MouseInfo) -> Arc<Mouse> {
        if let Some(m) = self.mice().into_iter().find(|m| m.info.key == key) {
            return m;
        }
        let m = Arc::new(Mouse { info: describe(), live: Mutex::default() });
        self.mice.lock().unwrap_or_else(PoisonError::into_inner).push(m.clone());
        m
    }

    pub fn forget(&self, keep: impl Fn(&MouseInfo) -> bool) {
        self.mice.lock().unwrap_or_else(PoisonError::into_inner).retain(|m| keep(&m.info));
    }

    pub fn set_problem(&self, text: Option<String>) {
        *self.problem.lock().unwrap_or_else(PoisonError::into_inner) = text;
    }

    pub fn problem(&self) -> Option<String> {
        self.problem.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn reset(&self) {
        self.mice().iter().for_each(|m| m.live().reset());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t: Instant, ms: f32) -> Instant {
        t + Duration::from_secs_f32(ms / 1000.0)
    }

    #[test]
    fn rate_speed_and_dpi_come_from_the_counts() {
        let t = Instant::now();
        let mut l = MouseLive::default();
        // Three seconds with 1000 reports per second and 16 counts each.
        for i in 0..3000 {
            l.moved(at(t, i as f32), 16, 0);
        }
        let r = l.rate.summary(at(t, 3000.0));
        assert!((r.hz - 1000.0).abs() < 2.0, "{}", r.hz);
        assert!((l.fastest - 16000.0).abs() < 100.0, "{}", l.fastest);
        assert_eq!((l.x, l.y), (48000, 0));
        assert!((dpi(6299.0, 10.0) - 1600.0).abs() < 0.5);
        let (middle, bins) = spread(&l.gaps, 20).unwrap();
        assert!((middle - 1.0).abs() < 0.01 && bins[9] + bins[10] > 0.99, "{middle} {bins:?}");
        assert!(l.trail.len() <= 2501);
    }

    #[test]
    fn worn_switches_and_wheels_are_found() {
        let t = Instant::now();
        let mut l = MouseLive::default();
        for (ms, down) in [(0.0, true), (70.0, false), (78.0, true), (150.0, false), (240.0, true), (300.0, false)] {
            l.button(at(t, ms), LEFT, down);
        }
        assert_eq!((l.buttons[LEFT].count, l.buttons[LEFT].bounces), (3, 1));
        assert_eq!(l.per_second(at(t, 500.0)), 3);
        // Down four times with one step back in between, then a real change of direction.
        for (ms, d) in [(0.0, -120), (40.0, -120), (80.0, 120), (120.0, -120), (160.0, -120), (700.0, 120), (760.0, 120)] {
            l.scrolled(at(t, ms), d, false);
        }
        assert_eq!((l.wheel.up, l.wheel.down, l.wheel.wrong, l.wheel.fine), (3, 4, 1, false));
        (0..8).for_each(|i| l.scrolled(at(t, 2000.0 + i as f32), 15, false));
        assert_eq!((l.wheel.up, l.wheel.fine), (4, true));
    }

    #[test]
    fn straightened_lines_are_told_from_a_hand() {
        let t = Instant::now();
        let draw = |snap: bool| {
            let mut l = MouseLive::default();
            let mut ms = 0.0;
            for s in 0..90 {
                let slope = (s as f32 * 1.7).sin() * 0.09;
                let mut y = 0.0f32;
                for i in 0..12 {
                    ms += 1.0;
                    let next = slope * 6.0 * (i + 1) as f32;
                    let dy = next.round() - y;
                    y += dy;
                    l.moved(at(t, ms), 6, if snap { 0 } else { dy as i32 });
                }
                ms += 100.0;
            }
            l.snapping()
        };
        assert!(matches!(draw(true), Some(Snap::Likely(100))));
        assert!(matches!(draw(false), Some(Snap::None(n)) if n < 40), "{:?}", draw(false));
    }

    #[test]
    fn sensitivity_is_converted_between_games() {
        // 800 DPI with 1.0 in Counter-Strike is a well-known 51.95 cm.
        assert!((cm_per_turn(800.0, 1.0, 0.022) - 51.95).abs() < 0.02);
        let v = convert(1.0, 0.022, 0.07);
        assert!((v - 0.314).abs() < 0.001);
        assert!((cm_per_turn(800.0, v, 0.07) - 51.95).abs() < 0.02);
    }

    #[test]
    fn buttons_do_not_stay_down_when_the_page_is_left() {
        let r = Reader::default();
        let m = r.mouse("test", MouseInfo::default);
        assert!(r.want(true, true) && !r.want(true, true));
        m.live().button(Instant::now(), LEFT, true);
        r.want(false, true);
        assert!(m.live().buttons[LEFT].down.is_none());
    }
}
