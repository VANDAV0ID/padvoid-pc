//! Measurements for keyboards. Keys are named by their place: the scan code of a PC keyboard, plus
//! 0x100 for the ones that came later, such as the arrow keys.

use crate::latency::{Stats, stats};
use crate::metrics::Press;
use crate::model::Link;
use crate::usb::UsbPort;
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub type Key = u16;

/// A key of the full layout: scan code, column, row and width in key units, and its usual name.
#[derive(Clone, Copy, Debug)]
pub struct Cap {
    pub key: Key,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub name: &'static str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Size {
    Full,
    #[default]
    Tkl,
    SeventyFive,
    SixtyFive,
    Sixty,
}

impl Size {
    pub const ALL: [(Size, &'static str); 5] =
        [(Size::Full, "100%"), (Size::Tkl, "80% (TKL)"), (Size::SeventyFive, "75%"), (Size::SixtyFive, "65%"), (Size::Sixty, "60%")];
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Nothing means that the size is guessed from the name.
    pub size: Option<Size>,
    pub iso: Option<bool>,
    /// How far a key goes down, in millimetres.
    pub travel: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { size: None, iso: None, travel: 4.0 }
    }
}

/// Places a row of keys next to each other. Names are for a US keyboard, the real ones come from
/// the operating system.
fn row(out: &mut Vec<Cap>, mut x: f32, y: f32, keys: &[(Key, f32, &'static str)]) {
    for (key, w, name) in keys {
        if *key != 0 {
            out.push(Cap { key: *key, x, y, w: *w, h: 1.0, name });
        }
        x += w;
    }
}

/// The keys that the viewer for OBS shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum KeySet {
    /// W, A, S, D and what the left hand reaches from there.
    #[default]
    Movement,
    LeftHalf,
    Arrows,
    Sixty,
    SeventyFive,
    Tkl,
    Full,
    /// Only keys that are down.
    Pressed,
}

impl KeySet {
    pub const ALL: [(Self, &'static str); 8] = [
        (Self::Movement, "WASD"),
        (Self::LeftHalf, "Left half"),
        (Self::Arrows, "Arrows"),
        (Self::Sixty, "60%"),
        (Self::SeventyFive, "75%"),
        (Self::Tkl, "80% (TKL)"),
        (Self::Full, "100%"),
        (Self::Pressed, "Only pressed"),
    ];

    pub fn caps(self, iso: bool) -> Vec<Cap> {
        let mut o = Vec::new();
        match self {
            Self::Movement => {
                // Straight columns, because the small block looks tidier without the usual shift.
                row(&mut o, 0.0, 0.0, &[(0x0F, 1.5, "Tab"), (0x10, 1.0, "Q"), (0x11, 1.0, "W"), (0x12, 1.0, "E"), (0x13, 1.0, "R")]);
                row(&mut o, 0.0, 1.0, &[(0x2A, 1.5, "Shift"), (0x1E, 1.0, "A"), (0x1F, 1.0, "S"), (0x20, 1.0, "D"), (0x21, 1.0, "F")]);
                row(&mut o, 0.0, 2.0, &[(0x1D, 1.5, "Ctrl"), (0x39, 4.0, "Space")]);
            }
            Self::Arrows => {
                row(&mut o, 0.0, 0.0, &[(0x2A, 1.5, "Shift"), (0x1E, 1.0, "A"), (0x1F, 1.0, "S"), (0x20, 1.0, "D"), (0, 1.4, ""), (0x148, 1.0, "Up")]);
                row(&mut o, 0.0, 1.0, &[(0x1D, 1.5, "Ctrl"), (0x2C, 1.0, "Z"), (0x2D, 1.0, "X"), (0x2E, 1.0, "C"), (0, 0.4, ""), (0x14B, 1.0, "Left"), (0x150, 1.0, "Down"), (0x14D, 1.0, "Right")]);
                row(&mut o, 0.0, 2.0, &[(0x01, 1.5, "Esc"), (0x39, 3.0, "Space"), (0, 0.4, ""), (0x1C, 3.0, "Enter")]);
            }
            Self::LeftHalf => {
                o = caps(Size::Sixty, iso).into_iter().filter(|c| c.x < 6.3 && c.key != 0x01).collect();
                o.push(Cap { key: 0x29, x: 0.0, y: 0.0, w: 1.0, h: 1.0, name: "`" });
                // The space bar ends with the block.
                o.iter_mut().filter(|c| c.key == 0x39).for_each(|c| c.w = 7.25 - c.x);
            }
            Self::Sixty => o = caps(Size::Sixty, iso),
            Self::SeventyFive => o = caps(Size::SeventyFive, iso),
            Self::Tkl => o = caps(Size::Tkl, iso),
            Self::Full => o = caps(Size::Full, iso),
            Self::Pressed => {}
        }
        o
    }
}

/// All keys of a size. `iso` has the tall Enter key and one more key beside the left Shift.
pub fn caps(size: Size, iso: bool) -> Vec<Cap> {
    let mut o = Vec::new();
    let small = matches!(size, Size::Sixty | Size::SixtyFive);
    let compact = size == Size::SeventyFive;
    // The top row is missing on small ones, which have Escape next to the numbers.
    let top = if small { 0.0 } else if compact { 1.1 } else { 1.35 };
    if !small {
        let gap = if compact { 0.0 } else { 0.5 };
        row(&mut o, 0.0, 0.0, &[(0x01, 1.0, "Esc")]);
        let first = if compact { 1.0 } else { 2.0 };
        row(&mut o, first, 0.0, &[(0x3B, 1.0, "F1"), (0x3C, 1.0, "F2"), (0x3D, 1.0, "F3"), (0x3E, 1.0, "F4")]);
        row(&mut o, first + 4.0 + gap, 0.0, &[(0x3F, 1.0, "F5"), (0x40, 1.0, "F6"), (0x41, 1.0, "F7"), (0x42, 1.0, "F8")]);
        row(&mut o, first + 8.0 + gap * 2.0, 0.0, &[(0x43, 1.0, "F9"), (0x44, 1.0, "F10"), (0x57, 1.0, "F11"), (0x58, 1.0, "F12")]);
    }
    let left = if small { (0x01, 1.0, "Esc") } else { (0x29, 1.0, "`") };
    row(&mut o, 0.0, top, &[
        left, (0x02, 1.0, "1"), (0x03, 1.0, "2"), (0x04, 1.0, "3"), (0x05, 1.0, "4"), (0x06, 1.0, "5"), (0x07, 1.0, "6"), (0x08, 1.0, "7"),
        (0x09, 1.0, "8"), (0x0A, 1.0, "9"), (0x0B, 1.0, "0"), (0x0C, 1.0, "-"), (0x0D, 1.0, "="), (0x0E, 2.0, "Backspace"),
    ]);
    row(&mut o, 0.0, top + 1.0, &[
        (0x0F, 1.5, "Tab"), (0x10, 1.0, "Q"), (0x11, 1.0, "W"), (0x12, 1.0, "E"), (0x13, 1.0, "R"), (0x14, 1.0, "T"), (0x15, 1.0, "Y"),
        (0x16, 1.0, "U"), (0x17, 1.0, "I"), (0x18, 1.0, "O"), (0x19, 1.0, "P"), (0x1A, 1.0, "["), (0x1B, 1.0, "]"),
    ]);
    row(&mut o, 0.0, top + 2.0, &[
        (0x3A, 1.75, "Caps"), (0x1E, 1.0, "A"), (0x1F, 1.0, "S"), (0x20, 1.0, "D"), (0x21, 1.0, "F"), (0x22, 1.0, "G"), (0x23, 1.0, "H"),
        (0x24, 1.0, "J"), (0x25, 1.0, "K"), (0x26, 1.0, "L"), (0x27, 1.0, ";"), (0x28, 1.0, "'"),
    ]);
    if iso {
        o.push(Cap { key: 0x2B, x: 12.75, y: top + 2.0, w: 1.0, h: 1.0, name: "#" });
        o.push(Cap { key: 0x1C, x: 13.75, y: top + 1.0, w: 1.25, h: 2.0, name: "Enter" });
    } else {
        o.push(Cap { key: 0x2B, x: 13.5, y: top + 1.0, w: 1.5, h: 1.0, name: "\\" });
        o.push(Cap { key: 0x1C, x: 12.75, y: top + 2.0, w: 2.25, h: 1.0, name: "Enter" });
    }
    let arrows = matches!(size, Size::SixtyFive | Size::SeventyFive);
    let shift = if arrows { (0x36, 1.75, "Shift") } else { (0x36, 2.75, "Shift") };
    let letters = [
        (0x2C, 1.0, "Z"), (0x2D, 1.0, "X"), (0x2E, 1.0, "C"), (0x2F, 1.0, "V"), (0x30, 1.0, "B"), (0x31, 1.0, "N"), (0x32, 1.0, "M"),
        (0x33, 1.0, ","), (0x34, 1.0, "."), (0x35, 1.0, "/"), shift,
    ];
    if iso {
        row(&mut o, 0.0, top + 3.0, &[(0x2A, 1.25, "Shift"), (0x56, 1.0, "<")]);
    } else {
        row(&mut o, 0.0, top + 3.0, &[(0x2A, 2.25, "Shift")]);
    }
    row(&mut o, 2.25, top + 3.0, &letters);
    let bottom = top + 4.0;
    row(&mut o, 0.0, bottom, &[(0x1D, 1.25, "Ctrl"), (0x15B, 1.25, "Win"), (0x38, 1.25, "Alt"), (0x39, 6.25, "Space")]);
    if arrows {
        row(&mut o, 10.0, bottom, &[(0x138, 1.0, "Alt"), (0, 1.0, ""), (0x11D, 1.0, "Ctrl")]);
        o.push(Cap { key: 0x148, x: 14.0, y: top + 3.0, w: 1.0, h: 1.0, name: "Up" });
        row(&mut o, 13.0, bottom, &[(0x14B, 1.0, "Left"), (0x150, 1.0, "Down"), (0x14D, 1.0, "Right")]);
        let side = [(0x153, "Del"), (0x149, "PgUp"), (0x151, "PgDn"), (0x14F, "End")];
        for (i, (key, name)) in side.into_iter().enumerate() {
            o.push(Cap { key, x: 15.0, y: top + i as f32, w: 1.0, h: 1.0, name });
        }
    } else {
        row(&mut o, 10.0, bottom, &[(0x138, 1.25, "Alt"), (0x15C, 1.25, "Win"), (0x15D, 1.25, "Menu"), (0x11D, 1.25, "Ctrl")]);
    }
    if matches!(size, Size::Full | Size::Tkl) {
        let x = 15.25;
        row(&mut o, x, 0.0, &[(0x137, 1.0, "PrtSc"), (0x46, 1.0, "ScrLk"), (0x45, 1.0, "Pause")]);
        row(&mut o, x, top, &[(0x152, 1.0, "Ins"), (0x147, 1.0, "Home"), (0x149, 1.0, "PgUp")]);
        row(&mut o, x, top + 1.0, &[(0x153, 1.0, "Del"), (0x14F, 1.0, "End"), (0x151, 1.0, "PgDn")]);
        row(&mut o, x + 1.0, top + 3.0, &[(0x148, 1.0, "Up")]);
        row(&mut o, x, bottom, &[(0x14B, 1.0, "Left"), (0x150, 1.0, "Down"), (0x14D, 1.0, "Right")]);
    }
    if size == Size::Full {
        let x = 18.5;
        row(&mut o, x, top, &[(0x145, 1.0, "Num"), (0x135, 1.0, "/"), (0x37, 1.0, "*"), (0x4A, 1.0, "-")]);
        row(&mut o, x, top + 1.0, &[(0x47, 1.0, "7"), (0x48, 1.0, "8"), (0x49, 1.0, "9")]);
        row(&mut o, x, top + 2.0, &[(0x4B, 1.0, "4"), (0x4C, 1.0, "5"), (0x4D, 1.0, "6")]);
        row(&mut o, x, top + 3.0, &[(0x4F, 1.0, "1"), (0x50, 1.0, "2"), (0x51, 1.0, "3")]);
        row(&mut o, x, bottom, &[(0x52, 2.0, "0"), (0x53, 1.0, ".")]);
        o.push(Cap { key: 0x4E, x: x + 3.0, y: top + 1.0, w: 1.0, h: 2.0, name: "+" });
        o.push(Cap { key: 0x11C, x: x + 3.0, y: top + 3.0, w: 1.0, h: 2.0, name: "Enter" });
    }
    o
}

/// The usual name of a key, for operating systems that do not say.
pub fn usual_name(key: Key) -> Option<&'static str> {
    caps(Size::Full, true).iter().find(|c| c.key == key).map(|c| c.name)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyEvent {
    pub seq: u64,
    pub at: Instant,
    pub key: Key,
    pub down: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct KeyStat {
    pub count: u32,
    pub down: Option<Instant>,
    pub up: Option<Instant>,
    pub hold: Option<Duration>,
    /// Shortest time from a release to the next press.
    pub shortest_gap: Option<Duration>,
    /// Presses that came too soon after a release for a finger.
    pub bounces: u32,
}

/// No finger lifts and presses a normal key again this fast. Worn contacts do.
pub const BOUNCE: Duration = Duration::from_millis(15);
/// A keyboard that cleans up opposite directions changes both keys in the same or the next report.
const TOGETHER: Duration = Duration::from_millis(4);

/// What a keyboard does when two opposite keys are held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Socd {
    /// Both keys arrive. The game decides.
    Both,
    /// The first key is let go when the second one is pressed, and comes back afterwards.
    LastWins,
    /// Like that, but the first key stays off.
    LastWinsForGood,
    /// Neither key arrives.
    Neutral,
}

impl Socd {
    pub fn text(self) -> &'static str {
        match self {
            Socd::Both => "Both keys count",
            Socd::LastWins => "Last key wins, the first one comes back",
            Socd::LastWinsForGood => "Last key wins",
            Socd::Neutral => "Both keys go off",
        }
    }
}

pub const PAIRS: [(Key, Key); 4] = [(0x1E, 0x20), (0x11, 0x1F), (0x14B, 0x14D), (0x148, 0x150)];

fn opposite(key: Key) -> Option<Key> {
    PAIRS.iter().find_map(|(a, b)| if *a == key { Some(*b) } else if *b == key { Some(*a) } else { None })
}

/// Live measurements of one keyboard.
#[derive(Clone, Debug, Default)]
pub struct KeyLive {
    pub stats: BTreeMap<Key, KeyStat>,
    pub held: Vec<Key>,
    /// Most keys that were down together.
    pub most: usize,
    pub events: VecDeque<KeyEvent>,
    /// Times of presses in the last minute.
    presses: VecDeque<Instant>,
    pub total: u64,
    pub since: Option<Instant>,
    /// Most presses within one second.
    pub peak: u32,
    /// Times between reports that came close together, in milliseconds.
    gaps: VecDeque<f32>,
    /// From letting go of one direction to pressing the other one. Negative is an overlap.
    pub strafes: VecDeque<f32>,
    pub socd: Option<((Key, Key), Socd)>,
    seq: u64,
}

const EVENTS: usize = 512;
const MINUTE: Duration = Duration::from_secs(60);

impl KeyLive {
    /// Feeds one change. Repeats of a held key are ignored.
    pub fn apply(&mut self, at: Instant, key: Key, down: bool) -> bool {
        let s = self.stats.entry(key).or_default();
        if s.down.is_some() == down {
            return false;
        }
        if let Some(last) = self.events.back() {
            let gap = at.saturating_duration_since(last.at).as_secs_f32() * 1000.0;
            // Shorter ones come from the same report.
            if (0.06..20.0).contains(&gap) {
                self.gaps.push_back(gap);
                if self.gaps.len() > 600 {
                    self.gaps.pop_front();
                }
            }
        }
        if down {
            s.down = Some(at);
            s.count += 1;
            if let Some(gap) = s.up.map(|u| at.saturating_duration_since(u)) {
                s.shortest_gap = Some(s.shortest_gap.map_or(gap, |g| g.min(gap)));
                s.bounces += u32::from(gap < BOUNCE);
            }
            self.held.push(key);
            self.most = self.most.max(self.held.len());
            self.total += 1;
            self.since = self.since.or(Some(at));
            self.presses.push_back(at);
            while self.presses.front().is_some_and(|p| at.saturating_duration_since(*p) > MINUTE) {
                self.presses.pop_front();
            }
            self.peak = self.peak.max(self.per_second(at));
        } else {
            s.hold = s.down.take().map(|d| at.saturating_duration_since(d));
            s.up = Some(at);
            self.held.retain(|k| *k != key);
        }
        self.seq += 1;
        self.events.push_back(KeyEvent { seq: self.seq, at, key, down });
        if self.events.len() > EVENTS {
            self.events.pop_front();
        }
        self.opposites(at, key, down);
        true
    }

    fn opposites(&mut self, at: Instant, key: Key, down: bool) {
        let Some(other) = opposite(key) else { return };
        let pair = if PAIRS.contains(&(key, other)) { (key, other) } else { (other, key) };
        let o = self.stats.get(&other).copied().unwrap_or_default();
        let near = |t: Option<Instant>| t.is_some_and(|t| at.saturating_duration_since(t) <= TOGETHER);
        if down {
            if o.down.is_some() {
                self.socd = Some((pair, Socd::Both));
                self.strafe(0.0);
            } else if let Some(up) = o.up {
                let gap = at.saturating_duration_since(up);
                if near(Some(up)) && o.hold.is_some_and(|h| h > Duration::from_millis(60)) {
                    // Too close for two fingers, so the keyboard did it. If the key comes back when
                    // this one is let go, it was held all the time.
                    let back = self.socd == Some((pair, Socd::LastWins));
                    self.socd = Some((pair, if back { Socd::LastWins } else { Socd::LastWinsForGood }));
                }
                if gap < Duration::from_millis(250) {
                    self.strafe(gap.as_secs_f32() * 1000.0);
                }
            }
            // This key is back in the moment in which the other one was let go.
            let back = self.stats.get(&key).and_then(|s| s.up).is_some_and(|u| o.down.is_none() && o.hold.is_some_and(|h| at.saturating_duration_since(u) >= h));
            if back && near(o.up) && matches!(self.socd, Some((p, Socd::LastWinsForGood | Socd::LastWins)) if p == pair) {
                self.socd = Some((pair, Socd::LastWins));
            }
        } else if let Some(d) = o.down {
            // An overlap ends. It was noted as 0 when it began.
            let overlap = at.saturating_duration_since(d).as_secs_f32() * 1000.0;
            if self.strafes.back() == Some(&0.0) && overlap < 250.0 {
                self.strafes.pop_back();
                self.strafe(-overlap);
            }
        } else if near(o.up) && o.hold.is_some_and(|h| h > Duration::from_millis(60)) {
            self.socd = Some((pair, Socd::Neutral));
        }
    }

    fn strafe(&mut self, ms: f32) {
        self.strafes.push_back(ms);
        if self.strafes.len() > 30 {
            self.strafes.pop_front();
        }
    }

    pub fn per_second(&self, now: Instant) -> u32 {
        self.presses.iter().rev().take_while(|p| now.saturating_duration_since(**p) < Duration::from_secs(1)).count() as u32
    }

    /// Presses per minute over the last 15 seconds, once there are enough.
    pub fn per_minute(&self, now: Instant) -> Option<u32> {
        let window = Duration::from_secs(15).min(now.saturating_duration_since(self.since?));
        let n = self.presses.iter().rev().take_while(|p| now.saturating_duration_since(**p) < window).count();
        (window > Duration::from_secs(4)).then(|| (n as f32 * 60.0 / window.as_secs_f32()).round() as u32)
    }

    /// The time between two reports, as far as the keys show it: many events are one report apart
    /// when several fingers move at once. Returns milliseconds.
    pub fn report_gap(&self) -> Option<f32> {
        let mut v: Vec<f32> = self.gaps.iter().copied().filter(|g| *g < 12.0).collect();
        if v.len() < 40 {
            return None;
        }
        v.sort_unstable_by(f32::total_cmp);
        // The shortest ones suffer from the timing of the PC, so a few are left out.
        Some(v[v.len() / 20])
    }

    pub fn gap_stats(&self) -> Option<Stats> {
        stats(self.gaps.iter().copied())
    }

    pub fn last_press(&self) -> Option<Press> {
        self.events.iter().rev().find(|e| e.down).map(|e| Press { seq: e.seq, button: 0, at: e.at })
    }

    pub fn reset(&mut self) {
        // Keys that are down stay down.
        let down: Vec<(Key, KeyStat)> =
            self.stats.iter().filter(|s| s.1.down.is_some()).map(|(k, s)| (*k, KeyStat { down: s.down, ..Default::default() })).collect();
        *self = Self { stats: down.into_iter().collect(), held: std::mem::take(&mut self.held), seq: self.seq, ..Default::default() };
    }
}

/// How deep one key is pressed, from 0 to 1, and what the keyboard does with it.
#[derive(Clone, Debug, Default)]
pub struct Depth {
    pub now: f32,
    /// Deepest point since the last release, and the highest since the last press.
    peak: f32,
    valley: f32,
    pub deepest: f32,
    /// Depth at which the key went down after a full release.
    pub actuation: Option<f32>,
    /// How far it came back up until it was released.
    pub release: Option<f32>,
    /// How far it went down again until the next press, without a full release in between.
    pub again: Option<f32>,
    pub trace: VecDeque<(Instant, f32)>,
    pressed: bool,
}

const TRACE: Duration = Duration::from_secs(3);
/// Below this, a key is at the top.
const TOP: f32 = 0.02;

impl Depth {
    pub fn feed(&mut self, at: Instant, depth: f32) {
        // Keys at the top send nothing, so the curve stays there until this moment.
        if let Some((last, d)) = self.trace.back().copied()
            && at.saturating_duration_since(last) > Duration::from_millis(30)
        {
            self.trace.push_back((at - Duration::from_millis(1), d));
        }
        if self.trace.back().is_none_or(|t| t.1 != depth || at.saturating_duration_since(t.0) > Duration::from_millis(16)) {
            self.trace.push_back((at, depth));
        }
        while self.trace.front().is_some_and(|t| at.saturating_duration_since(t.0) > TRACE) {
            self.trace.pop_front();
        }
        self.now = depth;
        self.deepest = self.deepest.max(depth);
        if self.pressed {
            self.peak = self.peak.max(depth);
        } else {
            self.valley = self.valley.min(depth);
        }
    }

    /// The depth at a moment, which can lie a little in the past.
    fn at(&self, at: Instant) -> f32 {
        self.trace.iter().rev().find(|t| t.0 <= at).map_or(self.now, |t| t.1)
    }

    /// The keyboard reported this key as pressed or released.
    pub fn event(&mut self, at: Instant, down: bool) {
        let d = self.at(at);
        if down {
            if self.valley <= TOP {
                self.actuation = Some(d);
            } else {
                self.again = Some((d - self.valley).max(0.0));
            }
            self.peak = d;
        } else {
            self.release = Some((self.peak - d).max(0.0));
            self.valley = d;
        }
        self.pressed = down;
    }

    /// The key was released although it was still far down, so rapid trigger is on.
    pub fn rapid(&self) -> Option<bool> {
        let (r, a) = (self.release?, self.actuation?);
        Some(self.again.is_some() || self.peak - r > a + 0.05)
    }
}

#[derive(Clone, Debug, Default)]
pub struct KeyboardInfo {
    pub key: String,
    pub name: String,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub link: Option<Link>,
    pub port: Option<UsbPort>,
}

impl KeyboardInfo {
    /// Reports per second that the keyboard asks for.
    pub fn rate(&self) -> Option<u32> {
        self.port.as_ref()?.highest_rate()
    }

    /// Wooting's own ID, or the one that its first keyboards borrowed.
    pub fn is_wooting(&self) -> bool {
        self.vid == Some(0x31E3) || self.vid == Some(0x03EB) && matches!(self.pid, Some(0xFF01 | 0xFF02))
    }
}

pub struct Keyboard {
    pub info: KeyboardInfo,
    live: Mutex<KeyLive>,
}

impl Keyboard {
    pub fn new(info: KeyboardInfo) -> Self {
        Self { info, live: Mutex::default() }
    }

    pub fn live(&self) -> MutexGuard<'_, KeyLive> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The scan codes of the HID usages 4 to 115, which start with the letters in alphabetical order.
const FROM_USAGE: [Key; 112] = [
    0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32, 0x31, 0x18, 0x19, 0x10, 0x13, 0x1F, 0x14, 0x16, 0x2F, 0x11,
    0x2D, 0x15, 0x2C, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x1C, 0x01, 0x0E, 0x0F, 0x39, 0x0C, 0x0D, 0x1A, 0x1B, 0x2B,
    0x2B, 0x27, 0x28, 0x29, 0x33, 0x34, 0x35, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44, 0x57, 0x58, 0x137, 0x46, 0x45,
    0x152, 0x147, 0x149, 0x153, 0x14F, 0x151, 0x14D, 0x14B, 0x150, 0x148, 0x145, 0x135, 0x37, 0x4A, 0x4E, 0x11C, 0x4F, 0x50, 0x51, 0x4B, 0x4C,
    0x4D, 0x47, 0x48, 0x49, 0x52, 0x53, 0x56, 0x15D, 0x15E, 0x59, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D, 0x6E, 0x76,
];

/// The place of a key from its HID usage.
pub fn from_usage(usage: u16) -> Option<Key> {
    match usage {
        4..=115 => Some(FROM_USAGE[usize::from(usage) - 4]),
        0xE0..=0xE7 => Some([0x1D, 0x2A, 0x38, 0x15B, 0x11D, 0x36, 0x138, 0x15C][usize::from(usage) - 0xE0]),
        _ => None,
    }
}

/// Reads a depth report of a Wooting keyboard, as in Wooting's open Analog SDK. The older kind has
/// two bytes for the key and one for the depth. The newer one also says whether the key counts as
/// pressed, and has ten bits for the depth.
pub fn wooting_report(newer: bool, legacy: bool, report: &[u8]) -> Vec<(Key, f32)> {
    let list: Vec<(u16, f32)> = if newer {
        let entry = |c: &[u8; 4]| (u16::from(c[2] >> 2 & 0x0F) << 8 | u16::from(c[1]), f32::from(u16::from(c[3]) << 2 | u16::from(c[2] >> 6)) / 1023.0);
        report.as_chunks::<4>().0.iter().map(entry).filter(|e| e.1 > 0.0).collect()
    } else {
        let full = if legacy { 255.0 / 1.2 } else { 255.0 };
        report.as_chunks::<3>().0.iter().map(|c| (u16::from(c[0]) << 8 | u16::from(c[1]), (f32::from(c[2]) / full).min(1.0))).take_while(|e| e.0 != 0).collect()
    };
    list.into_iter().filter_map(|(code, d)| Some((from_usage(code)?, d))).collect()
}

/// Shared between the thread that reads keys and the pages that show them.
///
/// Keys are only read while a page asks for them and PadVoid is in front. The viewer for OBS also
/// reads them in the background, for as long as its window is open. Nothing about them is saved.
#[derive(Default)]
pub struct Reader {
    wanted: AtomicBool,
    pub focused: AtomicBool,
    /// Read as well while another program is in front.
    pub everywhere: AtomicBool,
    started: AtomicBool,
    keyboards: Mutex<Vec<Arc<Keyboard>>>,
    depths: Mutex<BTreeMap<Key, Depth>>,
    /// Set as soon as a keyboard sends how deep its keys are.
    pub analog: AtomicBool,
    problem: Mutex<Option<String>>,
}

impl Reader {
    /// Turns reading on or off. Returns true if the thread has to be started first.
    pub fn want(&self, on: bool, focused: bool) -> bool {
        self.focused.store(focused, Ordering::Relaxed);
        self.wanted.store(on, Ordering::Relaxed);
        if !on || !focused {
            self.release_all();
        }
        on && !self.started.swap(true, Ordering::SeqCst)
    }

    pub fn is_wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }

    /// Without this, a key that is let go in another window would stay down for ever.
    fn release_all(&self) {
        let now = Instant::now();
        for k in self.keyboards() {
            let held = k.live().held.clone();
            for key in held {
                self.feed(&k, now, key, false);
            }
        }
    }

    pub fn keyboards(&self) -> Vec<Arc<Keyboard>> {
        self.keyboards.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// The keyboard behind an ID. Asks for its description the first time.
    pub fn keyboard(&self, key: &str, describe: impl FnOnce() -> KeyboardInfo) -> Arc<Keyboard> {
        if let Some(k) = self.keyboards().into_iter().find(|k| k.info.key == key) {
            return k;
        }
        let k = Arc::new(Keyboard::new(describe()));
        self.keyboards.lock().unwrap_or_else(PoisonError::into_inner).push(k.clone());
        k
    }

    pub fn forget(&self, keep: impl Fn(&KeyboardInfo) -> bool) {
        self.keyboards.lock().unwrap_or_else(PoisonError::into_inner).retain(|k| keep(&k.info));
    }

    pub fn feed(&self, keyboard: &Keyboard, at: Instant, key: Key, down: bool) {
        if !keyboard.live().apply(at, key, down) {
            return;
        }
        if let Some(d) = self.depths().get_mut(&key) {
            d.event(at, down);
        }
    }

    pub fn depths(&self) -> MutexGuard<'_, BTreeMap<Key, Depth>> {
        self.depths.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the depth of all keys that are not at the top.
    pub fn feed_depths(&self, at: Instant, all: &[(Key, f32)]) {
        let mut depths = self.depths();
        for (key, d) in all {
            depths.entry(*key).or_default().feed(at, *d);
        }
        for (key, d) in depths.iter_mut() {
            if d.now > 0.0 && !all.iter().any(|a| a.0 == *key) {
                d.feed(at, 0.0);
            }
        }
    }

    pub fn set_problem(&self, text: Option<String>) {
        *self.problem.lock().unwrap_or_else(PoisonError::into_inner) = text;
    }

    pub fn problem(&self) -> Option<String> {
        self.problem.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn reset(&self) {
        self.keyboards().iter().for_each(|k| k.live().reset());
        self.depths().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const A: Key = 0x1E;
    const D: Key = 0x20;

    fn play(l: &mut KeyLive, start: Instant, list: &[(f32, Key, bool)]) {
        for (ms, key, down) in list {
            l.apply(start + Duration::from_secs_f32(ms / 1000.0), *key, *down);
        }
    }

    #[test]
    fn the_blocks_of_the_viewer_have_no_overlap() {
        for (set, name) in KeySet::ALL {
            let caps = set.caps(true);
            assert_eq!(caps.is_empty(), set == KeySet::Pressed, "{name}");
            for (i, a) in caps.iter().enumerate() {
                for b in &caps[i + 1..] {
                    let apart = a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.y + a.h <= b.y + 0.01 || b.y + b.h <= a.y + 0.01;
                    assert!(apart && a.key != b.key, "{name}: {} and {}", a.name, b.name);
                }
            }
        }
        for key in [0x11, 0x1E, 0x1F, 0x20, 0x39, 0x2A] {
            assert!([KeySet::Movement, KeySet::LeftHalf].iter().all(|s| s.caps(false).iter().any(|c| c.key == key)));
        }
    }

    #[test]
    fn layouts_have_the_right_number_of_keys_and_no_overlap() {
        for (size, iso, count) in [(Size::Full, false, 104), (Size::Full, true, 105), (Size::Tkl, false, 87), (Size::Tkl, true, 88), (Size::Sixty, false, 61), (Size::Sixty, true, 62)] {
            assert_eq!(caps(size, iso).len(), count, "{size:?} {iso}");
        }
        for (size, _) in Size::ALL {
            for iso in [false, true] {
                let c = caps(size, iso);
                assert_eq!(c.iter().map(|c| c.key).collect::<HashSet<_>>().len(), c.len(), "{size:?}: a key exists twice");
                for (i, a) in c.iter().enumerate() {
                    for b in &c[i + 1..] {
                        let apart = a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.y + a.h <= b.y + 0.01 || b.y + b.h <= a.y + 0.01;
                        assert!(apart, "{size:?}: {} covers {}", a.name, b.name);
                    }
                }
            }
        }
    }

    #[test]
    fn presses_holds_and_rollover_are_counted() {
        let t = Instant::now();
        let mut l = KeyLive::default();
        play(&mut l, t, &[(0.0, A, true), (30.0, A, true), (60.0, A, true), (80.0, D, true), (90.0, 0x11, true), (100.0, A, false), (150.0, D, false), (160.0, 0x11, false)]);
        assert_eq!((l.total, l.most, l.held.len()), (3, 3, 0), "repeats of a held key do not count");
        assert_eq!(l.stats[&A].count, 1);
        assert!((l.stats[&A].hold.unwrap().as_secs_f32() - 0.1).abs() < 0.001);
        assert_eq!(l.per_second(t + Duration::from_millis(900)), 3);
        assert_eq!(l.per_second(t + Duration::from_millis(1200)), 0);
    }

    #[test]
    fn a_worn_contact_is_found_and_a_fast_finger_is_not() {
        let t = Instant::now();
        let mut l = KeyLive::default();
        play(&mut l, t, &[(0.0, A, true), (80.0, A, false), (84.0, A, true), (160.0, A, false), (300.0, D, true), (350.0, D, false), (395.0, D, true)]);
        assert_eq!((l.stats[&A].bounces, l.stats[&D].bounces), (1, 0));
        assert!((l.stats[&D].shortest_gap.unwrap().as_secs_f32() - 0.045).abs() < 0.001);
    }

    #[test]
    fn opposite_keys_show_what_the_keyboard_does() {
        let t = Instant::now();
        let run = |list: &[(f32, Key, bool)]| {
            let mut l = KeyLive::default();
            play(&mut l, t, list);
            l.socd.map(|s| s.1)
        };
        assert_eq!(run(&[(0.0, A, true), (200.0, D, true), (400.0, D, false), (600.0, A, false)]), Some(Socd::Both));
        // The keyboard lets go of A for the player, and presses it again afterwards.
        assert_eq!(run(&[(0.0, A, true), (200.0, A, false), (200.5, D, true), (400.0, D, false), (400.5, A, true), (600.0, A, false)]), Some(Socd::LastWins));
        assert_eq!(run(&[(0.0, A, true), (200.0, A, false), (200.5, D, true), (400.0, D, false)]), Some(Socd::LastWinsForGood));
        // A normal change of direction says nothing.
        assert_eq!(run(&[(0.0, A, true), (200.0, A, false), (230.0, D, true), (400.0, D, false)]), None);
    }

    #[test]
    fn changes_of_direction_are_timed() {
        let t = Instant::now();
        let mut l = KeyLive::default();
        play(&mut l, t, &[(0.0, A, true), (200.0, A, false), (230.0, D, true), (500.0, A, true), (540.0, D, false), (900.0, A, false)]);
        let s: Vec<i32> = l.strafes.iter().map(|v| v.round() as i32).collect();
        assert_eq!(s, [30, -40], "a gap and an overlap");
    }

    /// A keyboard with 1000 reports per second, with the small errors of a PC.
    #[test]
    fn the_time_between_reports_shows_through() {
        let t = Instant::now();
        let mut l = KeyLive::default();
        let mut ms = 0.0f32;
        for i in 0..400u32 {
            ms += [1.0, 2.0, 1.0, 5.0, 3.0, 60.0][i as usize % 6];
            let wobble = [0.04, -0.03, 0.0, 0.02][i as usize % 4];
            l.apply(t + Duration::from_secs_f32((ms + 1.0 + wobble) / 1000.0), 0x10 + (i / 2 % 8) as Key, i % 2 == 0);
        }
        let gap = l.report_gap().unwrap();
        assert!((gap - 1.0).abs() < 0.12, "{gap}");
    }

    #[test]
    fn depth_shows_actuation_and_rapid_trigger() {
        let t = Instant::now();
        let mut d = Depth::default();
        let at = |ms: u64| t + Duration::from_millis(ms);
        // Down to 60 %, a little up, down again and all the way up. The keyboard works at 30 %,
        // lets go after 10 % and presses again after 10 %.
        let mut ms = 0;
        let mut down = false;
        let (mut peak, mut valley) = (0.0f32, 0.0f32);
        for (from, to) in [(0.0f32, 0.6f32), (0.6, 0.4), (0.4, 0.7), (0.7, 0.0)] {
            for i in 0..=60 {
                let v = from + (to - from) * i as f32 / 60.0;
                ms += 1;
                d.feed(at(ms), v);
                (peak, valley) = (peak.max(v), valley.min(v));
                if !down && v >= 0.30 && v >= valley + 0.10 {
                    (down, peak) = (true, v);
                    d.event(at(ms), true);
                } else if down && v <= peak - 0.10 {
                    (down, valley) = (false, v);
                    d.event(at(ms), false);
                }
            }
        }
        assert!((d.actuation.unwrap() - 0.30).abs() < 0.02, "{d:?}");
        assert!((d.release.unwrap() - 0.10).abs() < 0.02 && (d.again.unwrap() - 0.10).abs() < 0.02, "{:?} {:?}", d.release, d.again);
        assert_eq!(d.rapid(), Some(true));
        let mut fixed = Depth::default();
        for (i, v) in [0.0, 0.3, 0.6, 1.0, 0.6, 0.3, 0.2, 0.0].into_iter().enumerate() {
            fixed.feed(at(1000 + i as u64), v);
            match i {
                1 => fixed.event(at(1000 + i as u64), true),
                6 => fixed.event(at(1000 + i as u64), false),
                _ => {}
            }
        }
        assert_eq!(fixed.rapid(), Some(false));
    }

    #[test]
    fn depth_reports_of_both_kinds_are_read() {
        // A halfway and W at the bottom.
        assert_eq!(wooting_report(false, false, &[0, 0x04, 51, 0, 0x1A, 255, 0, 0, 0, 0, 9, 9]), [(0x1E, 0.2), (0x11, 1.0)]);
        let new = wooting_report(true, false, &[1, 0x04, 0b1100_0001, 0x7F, 1, 0x1A, 0b1100_0001, 0xFF, 0, 0, 0, 0]);
        assert_eq!(new[1], (0x11, 1.0));
        assert!((new[0].1 - 0.4995).abs() < 0.001, "{new:?}");
        // The table agrees with the names of the keys.
        for (usage, name) in [(0x04, "A"), (0x1D, "Z"), (0x1E, "1"), (0x27, "0"), (0x28, "Enter"), (0x2C, "Space"), (0x39, "Caps"), (0x3A, "F1"), (0x45, "F12"), (0x4F, "Right"), (0x52, "Up"), (0x53, "Num"), (0x63, "."), (0x64, "<"), (0xE0, "Ctrl"), (0xE1, "Shift")] {
            assert_eq!(usual_name(from_usage(usage).unwrap()), Some(name), "{usage:#x}");
        }
    }

    #[test]
    fn keys_do_not_stay_down_when_the_page_is_left() {
        let r = Reader::default();
        let k = r.keyboard("test", KeyboardInfo::default);
        r.feed(&k, Instant::now(), A, true);
        assert!(r.want(true, true) && !r.want(true, true), "one thread is enough");
        assert!(k.live().held.contains(&A));
        r.want(false, true);
        assert!(k.live().held.is_empty());
    }
}
