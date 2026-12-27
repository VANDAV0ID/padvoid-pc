//! Measurements for the Super Smash Bros. games.
//!
//! The games read the stick in whole units: 0 is the center, and 80 units are full tilt. The
//! thresholds of Melee are documented, and those of Smash 64 come from its decompiled code. No
//! exact ones are published for the other games, so PadVoid shows units there and leaves the
//! verdict to the player.

use crate::model::{DeviceInfo, Family, InputApi, PadState, Stick, btn};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Units of Melee's 1.0.
pub const FULL: f32 = 80.0;
/// The first value outside Melee's deadzone, 0.2875 on either axis.
pub const DEAD: f32 = 23.0;
/// 0.6625: tap jump upwards, fast fall and the start of the shield drop range downwards.
pub const TAP: f32 = 53.0;
/// 0.7000: lower than this is a spot dodge instead of a shield drop.
pub const SPOT_DODGE: f32 = 56.0;
/// 0.8000: dash and smash turn.
pub const DASH: f32 = 64.0;
/// All games run at 59.94 frames per second.
pub const FRAME_MS: f32 = 1000.0 / 59.94;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Game {
    Smash64,
    #[default]
    Melee,
    Brawl,
    ProjectPlus,
    Smash4,
    Ultimate,
}

/// Where a stick starts to do something, in units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zones {
    pub dead: f32,
    pub dash: f32,
    /// Tap jump upwards and fast fall downwards.
    pub tap: f32,
}

impl Game {
    /// In the order in which they came out.
    pub const ALL: [(Self, &'static str); 6] = [
        (Self::Smash64, "Smash 64"),
        (Self::Melee, "Melee"),
        (Self::Brawl, "Brawl"),
        (Self::ProjectPlus, "Project+"),
        (Self::Smash4, "Smash 4"),
        (Self::Ultimate, "Ultimate"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|g| g.0 == self).map_or("", |g| g.1)
    }

    /// Degrees below the horizontal for the longest wavedash, in the games that have one.
    pub fn best_angle(self) -> Option<f32> {
        match self {
            Game::Melee => Some(17.1),
            Game::ProjectPlus => Some(16.6),
            _ => None,
        }
    }

    /// The published thresholds, or `None` if there are none.
    pub fn zones(self) -> Option<Zones> {
        match self {
            Game::Melee => Some(Zones { dead: DEAD, dash: DASH, tap: TAP }),
            Game::Smash64 => Some(Zones { dead: DEAD_64, dash: DASH_64, tap: TAP }),
            _ => None,
        }
    }

    /// The units at which a dash and a snapback are measured. Without published values, Melee's.
    fn measured(self) -> Zones {
        match self {
            // The clock for a dash starts at 20 units.
            Game::Smash64 => Zones { dead: FLICK_64, dash: DASH_64, tap: TAP },
            _ => Zones { dead: DEAD, dash: DASH, tap: TAP },
        }
    }

    /// Frames in which the jump button may be released for a short hop.
    pub fn short_hop(self, squat: u8) -> u8 {
        match self {
            // Always three, no matter who jumps.
            Game::Smash64 => 3,
            Game::Melee | Game::ProjectPlus => squat - 1,
            // Up to the last frame on the ground.
            Game::Brawl | Game::Smash4 | Game::Ultimate => squat,
        }
    }

    /// Frames in which the stick may be between center and dash without spoiling the dash.
    pub fn spare(self) -> f32 {
        if self == Game::Smash64 { 1.0 } else { 0.0 }
    }
}

/// Smash 64: from here on, the character walks.
pub const DEAD_64: f32 = 8.0;
/// Smash 64: from here on, the game counts the frames of a flick.
pub const FLICK_64: f32 = 20.0;
/// Smash 64: dash, smash attack to the side and roll.
pub const DASH_64: f32 = 56.0;

/// Frames on the ground between the jump input and leaving the ground.
pub const CHARACTERS: [(&str, u8); 26] = [
    ("Bowser", 8), ("Captain Falcon", 4), ("Donkey Kong", 5), ("Dr. Mario", 4), ("Falco", 5), ("Fox", 3), ("Ganondorf", 6),
    ("Ice Climbers", 3), ("Jigglypuff", 5), ("Kirby", 3), ("Link", 6), ("Luigi", 4), ("Mario", 4), ("Marth", 4), ("Mewtwo", 5),
    ("Mr. Game & Watch", 4), ("Ness", 4), ("Peach", 5), ("Pichu", 3), ("Pikachu", 3), ("Roy", 5), ("Samus", 3), ("Sheik", 3),
    ("Yoshi", 5), ("Young Link", 4), ("Zelda", 6),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaleChoice {
    #[default]
    Auto,
    /// The controller sends GameCube units.
    GameCube,
    /// Full tilt is 1.0, as after a calibration in an emulator.
    Full,
}

/// How a reported stick position becomes GameCube units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scale {
    /// Full tilt becomes 80 units.
    #[default]
    Full,
    /// Bytes read directly from a GameCube adapter, divided by 100.
    Adapter,
    /// Bytes as an 8-bit axis of a normal game controller.
    Byte,
    /// Bytes stretched to 16 bits by box controller firmware in its Xbox mode.
    Box,
}

impl Scale {
    pub fn of(i: &DeviceInfo, choice: ScaleChoice) -> Self {
        let natural = match (&i.api, i.family) {
            (InputApi::GameCubeAdapter { .. }, _) => Scale::Adapter,
            (InputApi::XInput { .. }, Family::BoxController) => Scale::Box,
            (_, Family::GameCube | Family::BoxController) => Scale::Byte,
            _ => Scale::Full,
        };
        match choice {
            ScaleChoice::Auto => natural,
            ScaleChoice::Full => Scale::Full,
            ScaleChoice::GameCube if natural == Scale::Full => match i.api {
                InputApi::XInput { .. } => Scale::Box,
                _ => Scale::Byte,
            },
            ScaleChoice::GameCube => natural,
        }
    }

    fn axis(self, v: f32) -> f32 {
        match self {
            Scale::Full => v * FULL,
            Scale::Adapter => (v * 100.0).round(),
            Scale::Byte => (v * 127.5 - 0.5).round(),
            // The firmware sends 257 * units + 128.
            Scale::Box => {
                let raw = if v < 0.0 { v * 32768.0 } else { v * 32767.0 };
                ((raw - 128.0) / 257.0).round()
            }
        }
    }

    /// The reported position for a number of units.
    pub fn position(self, units: f32) -> f32 {
        match self {
            Scale::Full => units / FULL,
            Scale::Adapter => units / 100.0,
            Scale::Byte => (units + 0.5) / 127.5,
            Scale::Box => {
                let raw = units * 257.0 + 128.0;
                raw / if raw < 0.0 { 32768.0 } else { 32767.0 }
            }
        }
    }

    pub fn units(self, s: Stick) -> Stick {
        Stick { x: self.axis(s.x), y: self.axis(s.y) }
    }
}

/// What Melee makes of a stick position: limited to a circle, cut to whole units, without the
/// deadzone on each axis, and with 1.0 as full tilt.
pub fn in_melee(units: Stick) -> Stick {
    let m = units.magnitude();
    let k = if m > FULL { FULL / m } else { 1.0 };
    // A tiny bit more than nothing keeps rounding errors from costing a whole unit.
    let f = |v: f32| (v * k + v.signum() * 1e-3).trunc();
    let cut = |v: f32| if v.abs() < DEAD { 0.0 } else { v / FULL };
    Stick { x: cut(f(units.x)), y: cut(f(units.y)) }
}

/// What Smash 64 makes of a stick position: whole units, cut at 80 on each axis.
pub fn in_64(units: Stick) -> Stick {
    let f = |v: f32| (v + v.signum() * 1e-3).trunc().clamp(-FULL, FULL);
    Stick { x: f(units.x), y: f(units.y) }
}

/// The position in units as the game sees it. Without published values, as in Melee.
pub fn in_game(game: Game, units: Stick) -> Stick {
    if game == Game::Smash64 {
        return in_64(units);
    }
    let g = in_melee(units);
    Stick { x: g.x * FULL, y: g.y * FULL }
}

/// The same as [`meaning`] for Smash 64, which has no spot dodge.
pub fn meaning_64(units: Stick) -> &'static str {
    let s = in_64(units);
    if s.x.abs() >= DASH_64 {
        "Dash"
    } else if s.y >= TAP {
        "Tap jump"
    } else if s.y <= -TAP {
        "Fast fall, shield drop"
    } else if s.x.abs() >= DEAD_64 {
        "Walk"
    } else if s.y.abs() >= FLICK_64 {
        "Tilt"
    } else {
        "Deadzone"
    }
}

/// What a grounded character does with this position, for the text below the map.
pub fn meaning(game: Stick) -> &'static str {
    let (x, y) = (game.x.abs() * FULL, game.y * FULL);
    let at_least = |v: f32, limit: f32| v >= limit - 0.01;
    if x < 1.0 && y.abs() < 1.0 {
        "Deadzone"
    } else if at_least(x, DASH) {
        "Dash"
    } else if at_least(y, TAP) {
        "Tap jump"
    } else if at_least(-y, SPOT_DODGE) {
        "Fast fall, spot dodge"
    } else if at_least(-y, TAP) {
        "Fast fall, shield drop"
    } else if x >= 1.0 {
        "Walk"
    } else {
        "Tilt"
    }
}

pub fn frames(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0 / FRAME_MS
}

/// The game looks at the controller once per frame, so a distance between two presses can come out
/// one frame shorter or longer. This is the chance that it comes out as exactly `n`.
pub fn chance_of(distance: f32, n: f32) -> f32 {
    (1.0 - (distance - n).abs()).max(0.0)
}

/// The chance that a jump button held this long gives a short hop, for the number of frames in
/// which the game accepts the release.
pub fn short_hop_chance(held: f32, window: u8) -> f32 {
    (f32::from(window) + 1.0 - held).clamp(0.0, 1.0)
}

/// The chance that the game sees the stick between center and dash in no more frames than `spare`.
pub fn dash_chance(crossing: Duration, spare: f32) -> f32 {
    (1.0 + spare - frames(crossing)).clamp(0.0, 1.0)
}

/// A dash, or the flick of the stick for one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flick {
    pub at: Instant,
    pub right: bool,
    /// How long the stick stayed on this side. `None` while it is still there.
    pub held: Option<Duration>,
    /// The time since the flick before, if it was not long ago.
    pub after: Option<Duration>,
    /// To the other side than the flick before.
    pub back: bool,
}

/// An air dodge shortly after a jump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dodge {
    pub at: Instant,
    /// From the jump to the dodge.
    pub after: Duration,
    /// Position in Melee's 1.0 scale, or in units / 100 for the other games.
    pub stick: Stick,
}

impl Dodge {
    /// Degrees below the horizontal. Negative means upwards. `None` without a direction.
    pub fn angle(&self) -> Option<f32> {
        (self.stick.magnitude() > 0.01).then(|| (-self.stick.y).atan2(self.stick.x.abs()).to_degrees())
    }
}

/// One held button for the timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub button: u8,
    pub from: Instant,
    pub to: Option<Instant>,
}

const KEEP: usize = 10;
const SPANS: usize = 80;
/// A dodge later than this has nothing to do with the jump.
const TOGETHER: Duration = Duration::from_millis(400);
/// Two flicks further apart than this are two separate dashes.
const RHYTHM: Duration = Duration::from_millis(700);
/// A stick that swings past the center is back within this time.
const SWING: Duration = Duration::from_millis(100);
const TRACE: Duration = Duration::from_millis(2500);

/// A quick release and how far the stick swung to the other side.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Release {
    at: Instant,
    sign: f32,
    far: f32,
    now: f32,
}

#[derive(Clone, Debug, Default)]
struct Axis {
    /// Side and time of leaving the deadzone.
    out: Option<(f32, Instant)>,
    dashed: bool,
    /// Last time at full tilt, and its side.
    full: Option<(f32, Instant)>,
    release: Option<Release>,
}

/// Follows one controller with the timing of its reports, which is finer than the drawn frames.
#[derive(Clone, Debug)]
pub struct Tracker {
    pub scale: Scale,
    pub game: Game,
    /// Buttons for jumping and air dodging as bit masks.
    pub jump: u128,
    pub dodge: u128,
    pub dodges: VecDeque<Dodge>,
    pub hold: Option<Duration>,
    /// How long the stick was between deadzone and dash.
    pub dashes: VecDeque<Duration>,
    pub flicks: VecDeque<Flick>,
    /// Units past the center after a release, sideways and up or down.
    pub swings: [VecDeque<f32>; 2],
    pub spans: VecDeque<Span>,
    pub trace: VecDeque<(Instant, Stick)>,
    pub last_input: Option<Instant>,
    jumped: Option<Instant>,
    axes: [Axis; 2],
}

impl Default for Tracker {
    fn default() -> Self {
        Self {
            scale: Scale::Full,
            game: Game::Melee,
            jump: 1 << btn::WEST | 1 << btn::NORTH,
            dodge: 1 << btn::L2 | 1 << btn::R2,
            dodges: VecDeque::new(),
            hold: None,
            dashes: VecDeque::new(),
            flicks: VecDeque::new(),
            swings: Default::default(),
            spans: VecDeque::new(),
            trace: VecDeque::new(),
            last_input: None,
            jumped: None,
            axes: Default::default(),
        }
    }
}

fn push<T>(q: &mut VecDeque<T>, v: T, keep: usize) {
    q.push_back(v);
    while q.len() > keep {
        q.pop_front();
    }
}

impl Tracker {
    /// `before` holds the buttons of the previous report.
    pub fn update(&mut self, at: Instant, before: u128, s: &PadState) {
        let units = self.scale.units(s.left);
        let mut changed = before ^ s.buttons;
        while changed != 0 {
            let b = changed.trailing_zeros() as u8;
            changed &= changed - 1;
            self.last_input = Some(at);
            if s.pressed(b) {
                push(&mut self.spans, Span { button: b, from: at, to: None }, SPANS);
            } else if let Some(x) = self.spans.iter_mut().rev().find(|x| x.button == b && x.to.is_none()) {
                x.to = Some(at);
            }
        }
        let down = s.buttons & !before;
        if down & self.jump != 0 {
            self.jumped = Some(at);
        }
        if before & self.jump != 0 && s.buttons & self.jump == 0 {
            let first = self.spans.iter().rev().find(|x| self.jump >> x.button & 1 == 1);
            self.hold = first.map(|x| at.saturating_duration_since(x.from));
        }
        if down & self.dodge != 0
            && let Some(j) = self.jumped.take()
        {
            let after = at.saturating_duration_since(j);
            if after < TOGETHER {
                let stick = match self.game {
                    Game::Melee => in_melee(units),
                    _ => Stick { x: units.x / 100.0, y: units.y / 100.0 },
                };
                push(&mut self.dodges, Dodge { at, after, stick }, KEEP);
            }
        }
        self.dash(at, units.x);
        self.swing(at, 0, units.x);
        self.swing(at, 1, units.y);

        if self.trace.back().is_none_or(|t| at.saturating_duration_since(t.0) >= Duration::from_millis(1)) {
            if self.trace.back().is_none_or(|t| (t.1.x - units.x).abs().max((t.1.y - units.y).abs()) > 6.0) {
                self.last_input = Some(at);
            }
            self.trace.push_back((at, units));
            while self.trace.front().is_some_and(|t| at.saturating_duration_since(t.0) > TRACE) {
                self.trace.pop_front();
            }
        }
    }

    fn dash(&mut self, at: Instant, x: f32) {
        let z = self.game.measured();
        let a = &mut self.axes[0];
        if let Some(f) = self.flicks.back_mut().filter(|f| f.held.is_none() && x * if f.right { 1.0 } else { -1.0 } < z.dead) {
            f.held = Some(at.saturating_duration_since(f.at));
        }
        if x.abs() < z.dead {
            (a.out, a.dashed) = (None, false);
            return;
        }
        if a.out.is_none_or(|o| o.0 != x.signum()) {
            (a.out, a.dashed) = (Some((x.signum(), at)), false);
        }
        if x.abs() >= z.dash && !a.dashed {
            a.dashed = true;
            let last = self.flicks.back().filter(|f| at.saturating_duration_since(f.at) < RHYTHM);
            let flick = Flick {
                at,
                right: x > 0.0,
                held: None,
                after: last.map(|f| at.saturating_duration_since(f.at)),
                back: last.is_some_and(|f| f.right != (x > 0.0)),
            };
            push(&mut self.flicks, flick, KEEP);
            // A slow push is a walk that ends in a run, not an attempt to dash.
            let took = a.out.map_or(Duration::ZERO, |o| at.saturating_duration_since(o.1));
            if took < Duration::from_millis(120) {
                push(&mut self.dashes, took, KEEP);
            }
        }
    }

    fn swing(&mut self, at: Instant, i: usize, v: f32) {
        let z = self.game.measured();
        let a = &mut self.axes[i];
        if let Some(r) = &mut a.release {
            let over = (-r.sign * v).max(0.0);
            // Going all the way to the other side is on purpose.
            if over >= z.dash {
                a.release = None;
            } else if at.saturating_duration_since(r.at) > SWING {
                if r.now < z.dead {
                    push(&mut self.swings[i], r.far, KEEP);
                }
                a.release = None;
            } else {
                (r.far, r.now) = (r.far.max(over), over);
            }
        }
        if v.abs() >= z.dash {
            a.full = Some((v.signum(), at));
        } else if let Some((sign, since)) = a.full
            && v * sign < z.dead
        {
            a.full = None;
            if at.saturating_duration_since(since) < Duration::from_millis(60) {
                let over = (-sign * v).max(0.0);
                a.release = Some(Release { at, sign, far: over, now: over });
            }
        }
    }

    /// Controllers that send only changes are silent after a release.
    pub fn tick(&mut self, now: Instant) {
        let z = self.game.measured();
        for i in 0..2 {
            if self.axes[i].release.is_some_and(|r| now.saturating_duration_since(r.at) > SWING)
                && let Some(r) = self.axes[i].release.take()
                && r.now < z.dead
            {
                push(&mut self.swings[i], r.far, KEEP);
            }
        }
    }

    pub fn reset(&mut self) {
        *self = Self { scale: self.scale, game: self.game, jump: self.jump, dodge: self.dodge, ..Default::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::axis_i16;

    fn state(buttons: &[u8], x: f32, y: f32) -> PadState {
        let mut s = PadState { left: Stick { x: x / FULL, y: y / FULL }, ..Default::default() };
        buttons.iter().for_each(|b| s.set(*b, true));
        s
    }

    /// Feeds one state per entry at the given millisecond.
    fn run(t: &mut Tracker, start: Instant, list: &[(f32, PadState)]) {
        let mut before = 0;
        for (ms, s) in list {
            t.update(start + Duration::from_secs_f32(ms / 1000.0), before, s);
            before = s.buttons;
        }
        t.tick(start + Duration::from_secs(5));
    }

    #[test]
    fn units_of_all_sources_are_exact() {
        for u in -127i32..=127 {
            let want = u as f32;
            let boxed = axis_i16((257 * u + 128) as i16);
            let byte = crate::model::axis_u8((u + 128) as u8);
            assert_eq!(Scale::Box.units(Stick { x: boxed, y: 0.0 }).x, want);
            assert_eq!(Scale::Byte.units(Stick { x: byte, y: 0.0 }).x, want);
            assert_eq!(Scale::Adapter.units(Stick { x: want / 100.0, y: 0.0 }).x, want);
        }
        assert_eq!(Scale::Full.units(Stick { x: 1.0, y: -1.0 }), Stick { x: 80.0, y: -80.0 });
    }

    #[test]
    fn melee_values_match_the_documented_ones() {
        let at = |x: f32, y: f32| in_melee(Stick { x, y });
        assert_eq!(at(22.0, 0.0).x, 0.0);
        assert_eq!(at(23.0, 0.0).x, 0.2875);
        assert_eq!(at(80.0, 0.0).x, 1.0);
        // A GameCube stick reaches about 100 units, which the game cuts to 1.0.
        assert_eq!(at(100.0, 0.0).x, 1.0);
        assert_eq!(at(-56.0, -55.0), Stick { x: -0.7, y: -0.6875 });
        let corner = at(80.0, 80.0);
        assert_eq!(corner, Stick { x: 0.7, y: 0.7 });
    }

    #[test]
    fn zones_have_the_right_names() {
        for (x, y, name) in [
            (0.0, 0.0, "Deadzone"),
            (23.0, 0.0, "Walk"),
            (-64.0, 0.0, "Dash"),
            (63.0, 0.0, "Walk"),
            (0.0, 52.0, "Tilt"),
            (0.0, 53.0, "Tap jump"),
            (0.0, -53.0, "Fast fall, shield drop"),
            (-56.0, -55.0, "Fast fall, shield drop"),
            (0.0, -56.0, "Fast fall, spot dodge"),
        ] {
            assert_eq!(meaning(in_melee(Stick { x, y })), name, "{x} {y}");
        }
    }

    #[test]
    fn a_wavedash_is_timed_and_its_angle_read() {
        let (mut t, start) = (Tracker::default(), Instant::now());
        let ms = 3.0 * FRAME_MS;
        run(&mut t, start, &[
            (0.0, state(&[], 0.0, 0.0)),
            (10.0, state(&[btn::NORTH], 76.0, -23.0)),
            (10.0 + ms, state(&[btn::NORTH, btn::R2], 76.0, -23.0)),
            (80.0, state(&[], 0.0, 0.0)),
        ]);
        let d = t.dodges[0];
        assert!((frames(d.after) - 3.0).abs() < 0.01);
        assert!(chance_of(frames(d.after), 3.0) > 0.98);
        // The lowest position outside the deadzone gives the longest wavedash.
        assert!((d.angle().unwrap() - 16.8).abs() < 0.5, "{:?}", d.angle());
        assert!((frames(t.hold.unwrap()) - 70.0 / FRAME_MS).abs() < 0.01);
        // A dodge long after the jump is something else.
        run(&mut t, start + Duration::from_secs(1), &[
            (0.0, state(&[btn::NORTH], 0.0, 0.0)),
            (900.0, state(&[btn::R2], 0.0, 0.0)),
        ]);
        assert_eq!(t.dodges.len(), 1);
    }

    #[test]
    fn short_hops_depend_on_the_jump_squat() {
        // Fox in Melee must be seen without the button in the third frame.
        let fox = Game::Melee.short_hop(3);
        assert_eq!(short_hop_chance(1.9, fox), 1.0);
        assert!((short_hop_chance(2.4, fox) - 0.6).abs() < 1e-6);
        assert_eq!(short_hop_chance(3.1, fox), 0.0);
        assert_eq!(short_hop_chance(6.9, Game::Melee.short_hop(8)), 1.0);
        // Bowser has seven frames in Melee and eight in Brawl. In Smash 64 everybody has three.
        assert_eq!([Game::Melee, Game::Brawl, Game::Smash64].map(|g| g.short_hop(8)), [7, 8, 3]);
        assert_eq!(Game::Ultimate.short_hop(3), 3);
    }

    #[test]
    fn dashes_need_a_quick_way_through_the_tilt_zone() {
        let (mut t, start) = (Tracker::default(), Instant::now());
        run(&mut t, start, &[
            (0.0, state(&[], 0.0, 0.0)),
            (1.0, state(&[], -30.0, 0.0)),
            (3.0, state(&[], -50.0, 0.0)),
            (6.0, state(&[], -70.0, 0.0)),
            (40.0, state(&[], -80.0, 0.0)),
            // Straight to the other side.
            (41.0, state(&[], 80.0, 0.0)),
            (100.0, state(&[], 0.0, 0.0)),
            // A slow walk.
            (200.0, state(&[], 40.0, 0.0)),
            (600.0, state(&[], 80.0, 0.0)),
        ]);
        assert_eq!(t.dashes.len(), 2);
        assert!((t.dashes[0].as_secs_f32() - 0.005).abs() < 1e-4 && t.dashes[1].is_zero());
        assert!((dash_chance(t.dashes[0], 0.0) - 0.70).abs() < 0.01);
        assert_eq!(dash_chance(t.dashes[0], Game::Smash64.spare()), 1.0);
    }

    /// A perfect pivot: dash, back for one frame, and nothing.
    #[test]
    fn flicks_know_their_length_and_their_distance() {
        let (mut t, start) = (Tracker { game: Game::Smash4, ..Default::default() }, Instant::now());
        run(&mut t, start, &[
            (0.0, state(&[], 0.0, 0.0)),
            (10.0, state(&[], 80.0, 0.0)),
            (10.0 + 4.0 * FRAME_MS, state(&[], -80.0, 0.0)),
            (10.0 + 5.0 * FRAME_MS, state(&[], 0.0, 0.0)),
            (2000.0, state(&[], -80.0, 0.0)),
        ]);
        let f: Vec<Flick> = t.flicks.iter().copied().collect();
        assert_eq!(f.len(), 3);
        assert!(f[0].after.is_none() && f[0].right && !f[0].back);
        assert!((frames(f[0].held.unwrap()) - 4.0).abs() < 0.01);
        assert!(f[1].back && (frames(f[1].after.unwrap()) - 4.0).abs() < 0.01 && (frames(f[1].held.unwrap()) - 1.0).abs() < 0.01);
        assert!(f[2].after.is_none() && f[2].held.is_none(), "a new dash, and still held");
    }

    #[test]
    fn smash_64_has_its_own_zones() {
        for (x, y, name) in [
            (7.0, 0.0, "Deadzone"),
            (8.0, 0.0, "Walk"),
            (55.0, 0.0, "Walk"),
            (-56.0, 0.0, "Dash"),
            (0.0, 53.0, "Tap jump"),
            (0.0, -80.0, "Fast fall, shield drop"),
            (0.0, 30.0, "Tilt"),
        ] {
            assert_eq!(meaning_64(Stick { x, y }), name, "{x} {y}");
        }
        assert_eq!(in_game(Game::Smash64, Stick { x: 90.0, y: 70.4 }), Stick { x: 80.0, y: 70.0 });
        assert_eq!(in_game(Game::Brawl, Stick { x: 100.0, y: 0.0 }), Stick { x: 80.0, y: 0.0 });
        assert!(Game::ALL.iter().all(|g| g.0.name() == g.1 && g.0.best_angle().is_some() == matches!(g.0, Game::Melee | Game::ProjectPlus)));
    }

    #[test]
    fn snapback_is_told_from_a_dash_dance() {
        let (mut t, start) = (Tracker::default(), Instant::now());
        run(&mut t, start, &[
            (0.0, state(&[], 80.0, 0.0)),
            (3.0, state(&[], 40.0, 0.0)),
            (5.0, state(&[], -10.0, 0.0)),
            (8.0, state(&[], -31.0, 0.0)),
            (14.0, state(&[], 4.0, 0.0)),
            (20.0, state(&[], 0.0, 0.0)),
        ]);
        assert_eq!(t.swings[0], [31.0]);
        run(&mut t, start + Duration::from_secs(6), &[
            (0.0, state(&[], 80.0, 0.0)),
            (5.0, state(&[], -40.0, 0.0)),
            (9.0, state(&[], -80.0, 0.0)),
            (90.0, state(&[], -80.0, 0.0)),
        ]);
        assert_eq!(t.swings[0].len(), 1, "a dash to the other side is no snapback");
        assert!(t.swings[1].is_empty());
    }

    #[test]
    fn a_reset_keeps_the_setup() {
        let mut t = Tracker { jump: 4, game: Game::ProjectPlus, scale: Scale::Box, hold: Some(SWING), ..Default::default() };
        t.reset();
        assert_eq!((t.jump, t.game, t.scale, t.hold), (4, Game::ProjectPlus, Scale::Box, None));
        assert!(CHARACTERS.is_sorted_by_key(|c| c.0));
    }
}
