//! How Mario moves in Super Mario 64, on a line instead of in space.
//!
//! Speeds are units per frame at 30 frames per second, as in the game. The rules and the numbers
//! follow the decompiled source code (github.com/n64decomp/sm64, US version).

use super::{Grade, Hands, Log, Place, frames, grade, keep, tilt};
use crate::frames::Frame;
use crate::model::Stick;
use std::collections::VecDeque;

pub const A: u32 = 1;
pub const B: u32 = 2;
pub const Z: u32 = 4;

/// Smaller values of an axis count as nothing.
pub const DEAD: f32 = 8.0;
/// What the game takes off each axis outside of the deadzone.
pub const CUT: f32 = 6.0;
/// Full tilt inside of the game.
pub const FULL: f32 = 64.0;
/// Up to here, B on the ground is a kick or a punch. Beyond, it is a dive.
pub const KICK: f32 = 48.0;
/// The dive from the ground and the speedkick need this speed.
pub const FAST: f32 = 29.0;
/// Frames in which a long jump can follow the landing of the one before.
pub const LONG_WINDOW: i64 = 5;
/// Between the two walls.
pub const SHAFT: f32 = 700.0;
/// The stairs for the BLJ. They are made up, steep enough that a chain grows from every landing.
pub const DEEP: f32 = 20.0;
pub const HIGH: f32 = 30.0;
/// How many there are, for a short and for a long climb.
pub const STEPS: u32 = 60;
pub const MANY_STEPS: u32 = 1000;
/// From the last step to the door.
pub const HALL: f32 = 260.0;
/// Height of the ledge for the side flip. A jump from a run ends 338 high, a side flip 512.
pub const LEDGE: f32 = 480.0;
/// A wall keeps Mario this far away.
const WALL: f32 = 50.0;
/// Turning around needs this speed.
pub const TURN: f32 = 16.0;
/// Frames in the last part of a turn. Its animation is not in the source code, so this is a guess.
const TURN_END: i32 = 10;
const COAST: i64 = 25;
/// Frames for the result before the next round begins, and in which nobody moves until then.
const REST: i64 = 36;
const BORED: i32 = 45;

/// The stick as the game sees it: the direction, and a magnitude from 0 to 64.
pub fn stick(s: Stick, range: f32) -> (Stick, f32) {
    let axis = |v: f32| {
        let raw = (v * range).round();
        if raw.abs() < DEAD { 0.0 } else { raw - CUT * raw.signum() }
    };
    let (x, y) = (axis(s.x), axis(s.y));
    let m = x.hypot(y);
    if m == 0.0 {
        return (Stick::default(), 0.0);
    }
    (Stick { x: x / m, y: y / m }, m.min(FULL))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Act {
    #[default]
    Idle,
    Walk,
    Turn,
    /// He already looks the other way, but the animation still runs.
    TurnEnd,
    Brake,
    Crouch,
    CrouchSlide,
    Jump,
    Double,
    Triple,
    SideFlip,
    Backflip,
    JumpLand,
    DoubleLand,
    OtherLand,
    LongJump,
    LongLand,
    SlideKick,
    KickSlide,
    Dive,
    DiveSlide,
    Rollout,
    Kick,
    Punch,
    HitWall,
    WallKick,
    Bonk,
    Ledge,
    Pound,
    PoundLand,
}

impl Act {
    pub fn name(self) -> &'static str {
        match self {
            Act::Idle => "Standing",
            Act::Walk => "Running",
            Act::Turn | Act::TurnEnd => "Turning around",
            Act::Brake => "Braking",
            Act::Crouch => "Crouching",
            Act::CrouchSlide => "Crouch slide",
            Act::Jump => "Jump",
            Act::Double => "Double jump",
            Act::Triple => "Triple jump",
            Act::SideFlip => "Side flip",
            Act::Backflip => "Backflip",
            Act::JumpLand | Act::DoubleLand | Act::OtherLand | Act::LongLand => "Landing",
            Act::LongJump => "Long jump",
            Act::SlideKick | Act::KickSlide => "Slide kick",
            Act::Dive => "Dive",
            Act::DiveSlide => "Dive slide",
            Act::Rollout => "Rollout",
            Act::Kick => "Kick",
            Act::Punch => "Punch",
            Act::HitWall | Act::Bonk => "Wall hit",
            Act::WallKick => "Wall kick",
            Act::Ledge => "Ledge grab",
            Act::Pound | Act::PoundLand => "Ground pound",
        }
    }

    pub fn in_air(self) -> bool {
        use Act::*;
        matches!(self, Jump | Double | Triple | SideFlip | Backflip | LongJump | SlideKick | Dive | Rollout | Kick | HitWall | WallKick | Bonk | Pound)
    }
}

/// What the player does in one frame.
struct In {
    /// Pressed in this frame.
    a: bool,
    b: bool,
    z: bool,
    hold_a: bool,
    hold_z: bool,
    /// 0 to 64.
    mag: f32,
    /// How much of the direction points to the right, from -1 to 1.
    x: f32,
}

/// One frame for the strip of inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    pub held: u32,
    pub down: u32,
    pub mag: f32,
    /// The part of the tilt that points to the right, from -1 to 1.
    pub x: f32,
    /// 1 in the first frame in which a trick can go on, 2 in the later ones.
    pub open: u8,
    pub air: bool,
}

/// Backwards long jumps in a row.
#[derive(Clone, Debug, Default)]
pub struct Chain {
    pub count: u32,
    pub top: f32,
    /// Frames between the presses.
    pub gaps: Vec<i64>,
    last: Option<i64>,
    /// Frame of the long jump that began it.
    began: i64,
}

/// The way through the door at the top of the stairs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    pub speed: f32,
    pub jumps: u32,
    /// Since the first long jump.
    pub frames: i64,
}

/// One attempt, from a little before the frame that decides to a little after it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub cells: Vec<Cell>,
    pub grade: Grade,
    /// Number of the frame that decides. The ones before it count from -1 downwards.
    pub first: i32,
}

/// Frames of a shot before and after the one that decides.
pub const BEFORE: i64 = 9;
pub const AFTER: i64 = 8;

#[derive(Clone, Debug)]
pub struct Mario {
    pub act: Act,
    before: Act,
    timer: i32,
    /// Frames since the action began.
    pub age: i32,
    pub speed: f32,
    pub rise: f32,
    pub x: f32,
    pub y: f32,
    /// 1 looks to the right.
    pub facing: f32,
    double: i32,
    wall: i32,
    bounced: bool,
    n: i64,
    z_at: i64,
    landed: i64,
    hit: i64,
    a_at: i64,
    /// Speed when the trick began, to show what is left of it.
    entry: f32,
    pub place: Place,
    /// How many steps the stairs have.
    pub steps: u32,
    /// The ledge stands on the right for 1 and on the left for -1.
    pub side: f32,
    /// Frames since the end of a round.
    done: i64,
    pub door: Option<Door>,
    /// Ledges reached with a side flip.
    pub ledges: u32,
    /// Wall kicks without touching the floor, now and at best, and the greatest height.
    pub climb: u32,
    pub best_climb: u32,
    pub high: f32,
    /// Wall kicks or side flips on the first frame in a row, now and at best.
    pub firsts: u32,
    pub best_firsts: u32,
    /// Frame in which the turn began, and the one of a turn that was too slow, with its speed.
    turned: i64,
    slow: (i64, f32),
    /// Frame of the last jump from the floor or a wall.
    left: i64,
    /// A jump that may have been meant as a side flip.
    jumped: i64,
    wait: Option<(i64, Grade, i32)>,
    pub shot: Option<Shot>,
    /// The landing frames in which A came, 0 for none.
    pub landings: VecDeque<u8>,
    pub log: Log,
    pub chain: Chain,
    /// Frames that he slides on after a chain.
    coast: i64,
    /// The last finished chain.
    pub last: Chain,
    pub cells: VecDeque<Cell>,
    /// Frames of the latest presses of A.
    pub presses: VecDeque<i64>,
    open: u8,
    hands: Hands,
    plan: usize,
}

impl Default for Mario {
    fn default() -> Self {
        Self::new(Place::Stairs, STEPS)
    }
}

fn approach(v: f32, step: f32) -> f32 {
    if v.abs() <= step { 0.0 } else { v - step * v.signum() }
}

enum Hit {
    None,
    Floor,
    Wall,
}

const CELLS: usize = 75;
const LANDINGS: usize = 24;
const LONG_AGO: i64 = -1000;

impl Mario {
    pub fn new(place: Place, steps: u32) -> Self {
        let mut m = Self {
            act: Act::Idle,
            before: Act::Idle,
            timer: 0,
            age: 0,
            speed: 0.0,
            rise: 0.0,
            x: 0.0,
            y: 0.0,
            facing: 1.0,
            double: 0,
            wall: 0,
            bounced: false,
            n: 0,
            z_at: LONG_AGO,
            landed: LONG_AGO,
            hit: LONG_AGO,
            a_at: LONG_AGO,
            entry: 0.0,
            place,
            steps,
            side: -1.0,
            done: 0,
            door: None,
            ledges: 0,
            climb: 0,
            best_climb: 0,
            high: 0.0,
            firsts: 0,
            best_firsts: 0,
            turned: LONG_AGO,
            slow: (LONG_AGO, 0.0),
            left: LONG_AGO,
            jumped: LONG_AGO,
            wait: None,
            shot: None,
            landings: VecDeque::new(),
            log: Log::default(),
            chain: Chain::default(),
            coast: 0,
            last: Chain::default(),
            cells: VecDeque::new(),
            presses: VecDeque::new(),
            open: 0,
            hands: Hands::default(),
            plan: 0,
        };
        m.restart();
        m
    }

    /// Where a round begins, and where Mario looks.
    fn start(&self) -> (f32, f32) {
        match self.place {
            Place::Stairs => (40.0, 1.0),
            Place::Flip => (-self.side * 70.0, -self.side),
            _ => (0.0, 1.0),
        }
    }

    /// Puts him back to the start. The results stay.
    pub fn restart(&mut self) {
        (self.x, self.facing) = self.start();
        (self.y, self.rise, self.speed) = (0.0, 0.0, 0.0);
        (self.done, self.coast) = (0, 0);
        self.chain = Chain::default();
        (self.jumped, self.slow, self.turned) = (LONG_AGO, (LONG_AGO, 0.0), LONG_AGO);
        self.set(Act::Idle);
    }

    /// True while the result of a round is shown.
    pub fn rests(&self) -> bool {
        self.done > 0
    }

    /// The place of the door at the top of the stairs, and its height.
    pub fn top(&self) -> (f32, f32) {
        (-(self.steps as f32) * DEEP - HALL, self.steps as f32 * HIGH)
    }

    /// Height of the floor at a place.
    pub fn floor(&self, x: f32) -> f32 {
        match self.place {
            Place::Stairs if x < 0.0 => (-x / DEEP).ceil().min(self.steps as f32) * HIGH,
            Place::Flip if x * self.side > 0.0 => LEDGE,
            _ => 0.0,
        }
    }

    /// The steps of a drill, for [`Self::next`].
    pub fn guide(place: Place) -> &'static [&'static str] {
        match place {
            Place::Stairs => &["Run away from the stairs", "Z", "A one frame later", "Pull the stick back", "Keep Z down and mash A", "Through the door"],
            Place::Kick => &["Run at full speed", "Jump and keep A down", "Land and keep running", "Ease the stick", "B"],
            Place::Walls => &["Run at the wall", "Jump", "Fly into the wall", "A on the next frame"],
            Place::Flip => &["Run away from the ledge", "Flick the stick back", "A on the next frame", "Land on the ledge"],
            Place::Track => &[],
        }
    }

    /// Which step of the instructions comes next. After the last one, all of them are done.
    pub fn next(&self) -> usize {
        let last = self.cells.back().copied().unwrap_or_default();
        let holds_a = last.held & A != 0;
        match (self.place, self.act) {
            (Place::Stairs, _) if self.rests() => 6,
            (Place::Stairs, Act::Walk) => usize::from(self.speed >= 12.0),
            (Place::Stairs, Act::CrouchSlide) => 2,
            (Place::Stairs, Act::LongJump) if self.chain.count == 0 && self.speed > -8.0 => 3,
            (Place::Stairs, Act::LongJump | Act::LongLand) if self.speed < 0.0 => 4 + usize::from(self.chain.count >= 4),
            (Place::Kick, Act::Walk) if holds_a && self.speed >= FAST => 3 + usize::from(last.mag <= KICK),
            (Place::Kick, Act::Walk | Act::JumpLand) if holds_a => 2,
            (Place::Kick, Act::Walk) => usize::from(self.speed >= FAST),
            (Place::Kick, Act::Jump) if holds_a => 2,
            (Place::Kick, Act::Kick) => 5,
            (Place::Walls, Act::Walk) => usize::from(self.speed > 17.0),
            (Place::Walls, Act::Jump | Act::WallKick) => 2,
            (Place::Walls, Act::HitWall) => 3,
            (Place::Flip, _) if self.rests() => 4,
            (Place::Flip, Act::Walk) => usize::from(self.speed >= TURN && self.facing == -self.side),
            (Place::Flip, Act::Turn | Act::TurnEnd) => 2,
            (Place::Flip, Act::SideFlip | Act::Ledge) => 3,
            _ => 0,
        }
    }

    pub fn frame(&mut self, f: &Frame, range: f32) {
        let (dir, mag) = stick(tilt(f), range);
        let down = |a: u32| f.down & a != 0;
        let i = In { a: down(A), b: down(B), z: down(Z), hold_a: f.held & A != 0, hold_z: f.held & Z != 0, mag, x: dir.x };
        self.n += 1;
        self.wall = (self.wall - 1).max(0);
        self.double = (self.double - 1).max(0);
        self.open = 0;
        self.age += 1;
        if i.z {
            self.z_at = self.n;
        }
        if i.a {
            keep(&mut self.presses, self.n, 40);
        }
        let act = self.act;
        if self.done > 0 {
            self.done += 1;
            if self.done > REST {
                // The next ledge stands on the other side, so that both directions get practice.
                self.side = -self.side;
                self.restart();
            }
        } else {
            // An action that ends in a frame hands the same frame over to the next one.
            for _ in 0..8 {
                if !self.step(&i) {
                    break;
                }
            }
            self.rounds();
            if self.climb > 0 {
                self.high = self.high.max(self.y);
            }
        }
        if i.a {
            self.a_at = self.n;
        }
        if self.chain.count > 0 && !(matches!(self.act, Act::LongJump | Act::LongLand) && self.speed < 0.0) {
            self.end_chain(&i, act);
        }
        // A chain that ended on the stairs begins again at the foot after a moment.
        if self.place == Place::Stairs && self.chain.count == 0 && self.coast > 0 {
            self.coast += 1;
            if self.coast > COAST {
                self.restart();
            }
        }
        keep(&mut self.cells, Cell { held: f.held, down: f.down, mag, x: dir.x * mag / FULL, open: self.open, air: self.act.in_air() }, CELLS);
        if let Some((zero, grade, first)) = self.wait.filter(|w| self.n >= w.0 + AFTER) {
            let cell = |at: i64| usize::try_from(self.cells.len() as i64 - 1 - (self.n - at)).ok().and_then(|i| self.cells.get(i)).copied();
            self.shot = Some(Shot { cells: (zero - BEFORE..=zero + AFTER).map(|n| cell(n).unwrap_or_default()).collect(), grade, first });
            self.wait = None;
        }
    }

    /// Ends a round at the door or on the ledge, and begins a new one for somebody who stands still.
    fn rounds(&mut self) {
        match self.place {
            Place::Stairs if self.x < self.top().0 => {
                let c = std::mem::take(&mut self.chain);
                let done = if c.count > 0 { &c } else { &self.last };
                if done.count < 2 || self.speed > -32.0 {
                    // He only walked there.
                    self.restart();
                    return;
                }
                let door = Door { speed: self.speed.abs(), jumps: done.count, frames: self.n - done.began };
                if c.count > 0 {
                    let grade = if c.gaps.iter().all(|g| *g == 2) { Grade::Perfect } else { Grade::Good };
                    self.log.add("BLJ", grade, format!("{} jumps in {:.1} s, speed {:.0} at the door.", door.jumps, door.frames as f32 / 30.0, door.speed));
                    self.last = c;
                }
                (self.door, self.done) = (Some(door), 1);
            }
            Place::Flip if self.y >= LEDGE && !self.act.in_air() => {
                self.x = self.side * self.x.abs().max(WALL);
                self.speed = 0.0;
                self.ledges += 1;
                self.done = 1;
                self.set(Act::Idle);
            }
            Place::Stairs | Place::Flip => {
                let far = (self.x - self.start().0).abs();
                if far > 1.0 && self.act == Act::Idle && self.age > BORED || self.x * -self.start().1 < -1800.0 {
                    self.restart();
                }
            }
            _ => {}
        }
    }

    /// Keeps the frames around the one that decides, as soon as they have all happened.
    fn picture(&mut self, zero: i64, grade: Grade, first: i32) {
        self.wait = Some((zero, grade, first));
        if first == 1 {
            self.firsts = if grade == Grade::Perfect { self.firsts + 1 } else { 0 };
            self.best_firsts = self.best_firsts.max(self.firsts);
        }
    }

    /// Presses of A in the last second.
    pub fn per_second(&self) -> usize {
        self.presses.iter().filter(|p| self.n - **p < 30).count()
    }

    fn end_chain(&mut self, i: &In, act: Act) {
        let c = std::mem::take(&mut self.chain);
        if c.count >= 2 {
            let why = if act == Act::LongLand && i.a && !i.hold_z {
                " Z was not held."
            } else if act == Act::LongLand {
                " Then A came too late."
            } else {
                ""
            };
            let ideal = c.gaps.iter().all(|g| *g == 2);
            let grade = match c.count {
                8.. if ideal => Grade::Perfect,
                4.. => Grade::Good,
                _ => Grade::Miss,
            };
            self.log.add("BLJ", grade, format!("{} in a row, speed {:.0}.{why}", c.count, c.top.abs()));
            self.coast = 1;
        }
        self.last = c;
    }

    fn set(&mut self, act: Act) -> bool {
        (self.before, self.act) = (self.act, act);
        (self.timer, self.age, self.bounced) = (0, 0, false);
        if matches!(act, Act::Jump | Act::Double | Act::Triple | Act::SideFlip | Act::WallKick) {
            self.left = self.n;
        }
        match act {
            Act::Jump => {
                self.rise = 42.0 + self.speed * 0.25;
                self.speed *= 0.8;
            }
            Act::Double => {
                self.rise = 52.0 + self.speed * 0.25;
                self.speed *= 0.8;
            }
            Act::Triple => {
                self.rise = 69.0;
                self.speed *= 0.8;
            }
            Act::SideFlip => {
                self.rise = 62.0;
                self.speed = 8.0;
            }
            Act::Backflip => {
                self.rise = 62.0;
                self.speed = -16.0;
            }
            Act::LongJump => {
                self.rise = 30.0;
                // Forwards there is a limit, backwards the game forgot it.
                self.speed = (self.speed * 1.5).min(48.0);
            }
            Act::SlideKick => {
                self.rise = 12.0;
                self.speed = self.speed.max(32.0);
            }
            Act::Dive => self.speed = (self.speed + 15.0).min(48.0),
            Act::Kick => self.rise = 20.0,
            Act::Rollout => self.rise = 30.0,
            Act::WallKick => {
                self.rise = 62.0;
                self.speed = self.speed.max(24.0);
                self.wall = 0;
                self.climb += 1;
                self.best_climb = self.best_climb.max(self.climb);
            }
            // The braking of the game ends in a stop, and slow runners only let go.
            Act::Brake => self.timer = i32::from(self.speed < 16.0),
            Act::JumpLand | Act::DoubleLand | Act::OtherLand | Act::LongLand | Act::DiveSlide | Act::KickSlide | Act::PoundLand => {
                self.landed = self.n;
                self.climb = 0;
            }
            _ => {}
        }
        true
    }

    fn walk_or_stop(&mut self, i: &In) -> bool {
        if i.mag > 0.0 {
            self.set(Act::Walk);
            if (0.0..8.0).contains(&self.speed) {
                self.speed = self.speed.max(wanted(i).min(8.0));
            }
        } else {
            self.speed = 0.0;
            self.set(Act::Idle);
        }
        true
    }

    /// The stick points away from where Mario looks.
    fn back(&self, i: &In) -> bool {
        i.mag > 0.0 && i.x * self.facing < -0.17
    }

    /// B on the ground.
    fn ground_b(&mut self, i: &In) -> bool {
        let kicks = i.hold_a || self.place == Place::Kick;
        if self.speed >= FAST && i.mag > KICK {
            if kicks {
                self.log.add("Speedkick", Grade::Miss, format!("A dive came out. The stick was at {:.0}, and only up to 48 kicks.", i.mag));
                self.picture(self.n, Grade::Miss, 0);
            }
            self.rise = 20.0;
            return self.set(Act::Dive);
        }
        if kicks && !i.hold_a && self.speed >= 20.0 {
            self.log.add("Speedkick", Grade::Miss, "A was not down, so a punch came out.");
            self.picture(self.n, Grade::Miss, 0);
        }
        self.entry = self.speed;
        self.set(Act::Punch)
    }

    /// The side flip goes where the stick points, or forwards without it.
    fn flip(&mut self, i: &In) -> bool {
        let n = self.n - self.turned;
        let text = if n <= 1 { "On the first frame of the turn.".into() } else { format!("{} after the first one that works.", frames(n - 1)) };
        self.log.add("Side flip", grade(n), text);
        self.picture(self.turned + 1, grade(n), 1);
        if i.mag > 0.0 && i.x != 0.0 {
            self.facing = i.x.signum();
        }
        self.set(Act::SideFlip)
    }

    /// Says why a side flip did not come out. `late` frames later, A would have worked.
    fn no_flip(&mut self, text: String, late: i64) {
        self.log.add("Side flip", Grade::Miss, text);
        self.picture(self.a_at.max(self.n) + late, Grade::Miss, 1);
        (self.jumped, self.slow) = (LONG_AGO, (LONG_AGO, 0.0));
    }

    /// Speeds up or slows down towards the speed that the stick asks for.
    fn walk(&mut self, i: &In) {
        let target = wanted(i).min(32.0);
        if self.speed <= 0.0 {
            self.speed += 1.1;
        } else if self.speed <= target {
            self.speed += 1.1 - self.speed / 43.0;
        } else {
            self.speed -= 1.0;
        }
    }

    fn glide(&mut self, i: &In) {
        let limit = if self.act == Act::LongJump { 48.0 } else { 32.0 };
        self.speed = approach(self.speed, 0.35);
        self.speed += 1.5 * wanted(i) / 32.0 * i.x * self.facing;
        if self.speed > limit {
            self.speed -= 1.0;
        }
        if self.speed < -16.0 {
            self.speed += 2.0;
        }
    }

    /// Moves through the air in four small steps, as the game does.
    fn fly(&mut self, i: &In) -> Hit {
        let mut hit = Hit::None;
        for _ in 0..4 {
            self.x += self.speed * self.facing / 4.0;
            if self.at_wall() {
                hit = Hit::Wall;
            }
            self.y += self.rise / 4.0;
            let floor = self.floor(self.x);
            if self.y <= floor {
                self.y = floor;
                hit = Hit::Floor;
                break;
            }
        }
        let short = !i.hold_a && self.rise > 20.0 && matches!(self.act, Act::Jump | Act::Double | Act::WallKick);
        if short {
            self.rise /= 4.0;
        } else {
            let pull = if matches!(self.act, Act::LongJump | Act::SlideKick) { 2.0 } else { 4.0 };
            self.rise = (self.rise - pull).max(-75.0);
        }
        hit
    }

    /// Stops at the walls and says whether Mario runs into one.
    fn at_wall(&mut self) -> bool {
        let into = self.speed * self.facing;
        match self.place {
            Place::Walls => {
                let hit = self.x <= 0.0 && into < 0.0 || self.x >= SHAFT && into > 0.0;
                self.x = self.x.clamp(0.0, SHAFT);
                hit
            }
            Place::Flip if self.y < LEDGE && self.x * self.side > -WALL => {
                self.x = -self.side * WALL;
                into * self.side > 0.0
            }
            _ => false,
        }
    }

    /// His hands reach the ledge while his feet are still below it.
    fn at_ledge(&self) -> bool {
        self.place == Place::Flip && self.rise <= 0.0 && (LEDGE - 150.0..LEDGE - 30.0).contains(&self.y)
    }

    /// The usual jump through the air.
    fn soar(&mut self, i: &In, land: Act) -> bool {
        self.glide(i);
        match self.fly(i) {
            Hit::None => {}
            Hit::Floor => _ = self.set(land),
            Hit::Wall if self.at_ledge() => {
                self.speed = 0.0;
                self.set(Act::Ledge);
            }
            Hit::Wall if self.speed > 16.0 => {
                self.hit = self.n;
                self.entry = self.speed;
                self.set(Act::HitWall);
            }
            Hit::Wall => self.speed = 0.0,
        }
        false
    }

    /// The first frames after a landing. Returns true if the action has changed.
    fn land(&mut self, i: &In, length: i32, next: Option<Act>) -> bool {
        self.double = 5;
        self.timer += 1;
        if self.timer >= length {
            return self.walk_or_stop(i);
        }
        let n = self.n - self.landed;
        if next.is_some() {
            self.open = if n <= 1 { 1 } else { 2 };
        }
        if let (true, Some(next)) = (i.a, next) {
            let next = if next == Act::Triple && self.speed <= 20.0 { Act::Jump } else { next };
            let name = match next {
                Act::Double => Some("Double jump"),
                Act::Triple => Some("Triple jump"),
                _ => None,
            };
            if let Some(name) = name {
                self.log.add(name, grade(n), after_landing(n));
            }
            return self.set(next);
        }
        if i.b && i.hold_a {
            let early = frames(i64::from(length - self.timer));
            self.log.add("Speedkick", Grade::Miss, format!("B came during the landing, {early} early."));
            self.picture(self.n, Grade::Miss, 0);
        }
        if i.mag > 0.0 {
            self.speed *= 0.98;
        } else if self.speed >= 16.0 {
            self.speed -= 4.0;
        }
        self.ground();
        false
    }

    fn ground(&mut self) {
        self.x += self.speed * self.facing;
        if self.at_wall() {
            self.speed = self.speed.min(6.0);
        }
        self.y = self.floor(self.x);
    }

    /// Sliding on a normal floor. Returns true once it is slow enough to stop.
    fn slide(&mut self, i: &In, stop: f32) -> bool {
        let mut along = i.x * self.facing;
        if along < 0.0 && self.speed >= 0.0 {
            along *= 0.5 + 0.5 * self.speed / 100.0;
        }
        self.speed *= wanted(i) / 32.0 * along * 0.02 + 0.92;
        self.ground();
        self.speed < stop
    }

    /// Does the current action. Returns true if another one takes over in the same frame.
    fn step(&mut self, i: &In) -> bool {
        match self.act {
            Act::Idle => {
                if i.a {
                    return self.set(Act::Jump);
                }
                if i.mag > 0.0 {
                    if i.x.abs() > 0.05 {
                        self.facing = i.x.signum();
                    }
                    return self.walk_or_stop(i);
                }
                if i.b {
                    self.entry = 0.0;
                    return self.set(Act::Punch);
                }
                if i.hold_z {
                    return self.set(Act::Crouch);
                }
                false
            }
            Act::Crouch => {
                if i.a {
                    return self.set(Act::Backflip);
                }
                if !i.hold_z {
                    return self.set(Act::Idle);
                }
                false
            }
            Act::Walk => {
                if i.a {
                    // The jump still sees Z in this frame and turns into a ground pound.
                    if i.z && self.speed > 10.0 {
                        self.log.add("Long jump", Grade::Miss, "A and Z in the same frame give a ground pound.");
                    }
                    if matches!(self.place, Place::Flip | Place::Track) {
                        if self.back(i) && self.speed >= TURN {
                            self.no_flip("A and the stick came in the same frame, so it was a normal jump.".into(), 1);
                        } else if self.n - self.slow.0 <= 8 {
                            self.no_flip(format!("Only {:.0} speed when you turned. It needs 16.", self.slow.1), 0);
                        } else if self.speed >= TURN {
                            self.jumped = self.n;
                        }
                    }
                    return self.set(Act::Jump);
                }
                if i.b {
                    return self.ground_b(i);
                }
                if i.mag == 0.0 {
                    return if self.speed > 0.0 { self.set(Act::Brake) } else { self.walk_or_stop(i) };
                }
                if self.back(i) && self.speed >= TURN {
                    self.turned = self.n;
                    return self.set(Act::Turn);
                }
                if i.z {
                    return self.set(Act::CrouchSlide);
                }
                if self.back(i) && self.speed > 4.0 && self.place == Place::Flip {
                    self.slow = (self.n, self.speed);
                }
                self.walk(i);
                if self.back(i) {
                    self.facing = -self.facing;
                }
                self.ground();
                false
            }
            Act::Turn => {
                self.open = if self.n - self.turned == 1 { 1 } else { 2 * u8::from(self.n > self.turned) };
                if i.a {
                    return self.flip(i);
                }
                if i.mag == 0.0 {
                    return self.set(Act::Brake);
                }
                if !self.back(i) {
                    return self.set(Act::Walk);
                }
                self.speed = approach(self.speed, 4.0);
                if self.speed == 0.0 {
                    self.facing = -self.facing;
                    self.speed = 8.0;
                    self.set(Act::TurnEnd);
                    return false;
                }
                self.ground();
                false
            }
            Act::TurnEnd => {
                self.open = 2;
                if i.a {
                    return self.flip(i);
                }
                self.timer += 1;
                if self.timer > TURN_END {
                    return self.set(Act::Walk);
                }
                self.walk(i);
                self.ground();
                false
            }
            Act::Brake => {
                if i.a {
                    return self.set(Act::Jump);
                }
                if i.mag > 0.0 {
                    return self.set(Act::Walk);
                }
                let lets_go = self.timer == 1;
                if lets_go && i.z {
                    return self.set(Act::CrouchSlide);
                }
                self.speed = approach(self.speed, if lets_go { 1.0 } else { 4.0 });
                if self.speed == 0.0 {
                    return self.set(Act::Idle);
                }
                if i.b {
                    return self.ground_b(i);
                }
                self.ground();
                false
            }
            Act::CrouchSlide => {
                let n = self.n - self.z_at;
                self.open = u8::from(n >= 1) + u8::from(n > 1);
                if self.timer < 30 {
                    self.timer += 1;
                    if i.a && self.speed > 10.0 {
                        self.log.add("Long jump", if n <= 2 { grade(n) } else { Grade::Good }, format!("A came {} after Z.", frames(n)));
                        self.chain.began = self.n;
                        return self.set(Act::LongJump);
                    }
                }
                if i.b {
                    if self.speed >= 10.0 {
                        self.log.add("Slide kick", grade(n), format!("B came {} after Z.", frames(n)));
                        return self.set(Act::SlideKick);
                    }
                    self.entry = self.speed;
                    return self.set(Act::Punch);
                }
                if i.a {
                    self.log.add("Long jump", Grade::Miss, format!("Too slow by then, {} after Z.", frames(n)));
                    return self.set(Act::Jump);
                }
                if self.slide(i, 4.0) {
                    self.speed = 0.0;
                    self.set(Act::Crouch);
                }
                false
            }
            Act::Jump | Act::Double | Act::WallKick | Act::Triple | Act::SideFlip | Act::Backflip => {
                if i.b {
                    let dive = self.speed > 28.0 || matches!(self.act, Act::Triple | Act::WallKick);
                    return self.set(if dive { Act::Dive } else { Act::Kick });
                }
                if i.z {
                    return self.set(Act::Pound);
                }
                let early = self.n + 1 - self.jumped;
                if self.act == Act::Jump && early <= 6 && self.back(i) {
                    self.no_flip(format!("A came {} before the stick could turn him around.", frames(early)), 1);
                }
                let land = match self.act {
                    Act::Jump | Act::WallKick => Act::JumpLand,
                    Act::Double => Act::DoubleLand,
                    _ => Act::OtherLand,
                };
                self.soar(i, land)
            }
            Act::LongJump => self.soar(i, Act::LongLand),
            Act::JumpLand => self.land(i, 4, Some(Act::Double)),
            Act::DoubleLand => self.land(i, 4, Some(Act::Triple)),
            Act::OtherLand => self.land(i, 4, None),
            Act::LongLand => {
                self.timer += 1;
                if i64::from(self.timer) > LONG_WINDOW {
                    if self.chain.count > 0 {
                        keep(&mut self.landings, 0, LANDINGS);
                    }
                    return self.walk_or_stop(i);
                }
                self.open = if self.speed < 0.0 { 2 } else { 0 };
                if i.a && i.hold_z {
                    let c = &mut self.chain;
                    if self.speed < 0.0 {
                        if let Some(last) = c.last {
                            c.gaps.push(self.n - last);
                        }
                        c.last = Some(self.n);
                        c.count += 1;
                        keep(&mut self.landings, self.timer as u8, LANDINGS);
                    }
                    self.set(Act::LongJump);
                    self.chain.top = self.chain.top.min(self.speed);
                    return true;
                }
                if i.mag > 0.0 {
                    self.speed *= 0.98;
                } else if self.speed >= 16.0 {
                    self.speed -= 4.0;
                }
                self.ground();
                false
            }
            Act::SlideKick => {
                self.glide(i);
                match self.fly(i) {
                    Hit::Floor if !self.bounced => {
                        self.rise = -self.rise / 2.0;
                        self.bounced = true;
                    }
                    Hit::Floor => _ = self.set(Act::KickSlide),
                    Hit::Wall => self.bonk(),
                    Hit::None => {}
                }
                false
            }
            Act::KickSlide => {
                if i.a {
                    return self.set(Act::Rollout);
                }
                if self.slide(i, 1.0) {
                    return self.walk_or_stop(i);
                }
                false
            }
            Act::Dive => {
                self.glide(i);
                match self.fly(i) {
                    Hit::Floor => _ = self.set(Act::DiveSlide),
                    Hit::Wall => self.bonk(),
                    Hit::None => {}
                }
                false
            }
            Act::DiveSlide => {
                let n = self.n - self.landed;
                self.open = if n <= 1 { 1 } else { 2 };
                if i.a || i.b {
                    self.log.add("Dive and rollout", grade(n), if n <= 1 { "On the first frame, without dust.".into() } else { after_landing(n) });
                    return self.set(Act::Rollout);
                }
                if self.slide(i, 8.0) {
                    self.log.add("Dive and rollout", Grade::Miss, "No A or B before the slide ended.");
                    return self.walk_or_stop(i);
                }
                false
            }
            Act::Rollout => {
                self.glide(i);
                match self.fly(i) {
                    Hit::Floor => _ = self.walk_or_stop(i),
                    Hit::Wall => self.speed = 0.0,
                    Hit::None => {}
                }
                false
            }
            Act::Kick => {
                self.glide(i);
                match self.fly(i) {
                    Hit::Floor => _ = self.set(Act::OtherLand),
                    Hit::Wall => self.speed = 0.0,
                    Hit::None => {}
                }
                false
            }
            Act::Punch => {
                // A that is already down turns the punch into a kick, which keeps the speed.
                if self.timer == 0 && i.hold_a && !i.a {
                    if self.entry >= 20.0 {
                        let good = if self.entry >= 31.0 { Grade::Perfect } else if self.entry >= FAST { Grade::Good } else { Grade::Miss };
                        let eased = 1 + self.cells.iter().rev().take_while(|c| c.mag <= KICK).count() as i64;
                        self.log.add("Speedkick", good, format!("Kick with {:.0} of 32 speed, {} after easing the stick.", self.entry, frames(eased - 1)));
                        self.picture(self.n, good, 0);
                    }
                    return self.set(Act::Kick);
                }
                self.timer += 1;
                self.speed = approach(self.speed, 1.0);
                self.ground();
                if self.timer > 7 {
                    return self.walk_or_stop(i);
                }
                false
            }
            Act::HitWall => {
                self.open = 1;
                if i.a {
                    self.facing = -self.facing;
                    self.log.add("Wall kick", Grade::Perfect, format!("First frame, speed {:.0} is kept.", self.entry));
                    self.picture(self.hit + 1, Grade::Perfect, 1);
                    return self.set(Act::WallKick);
                }
                self.wall = 5;
                self.rise = self.rise.min(0.0);
                self.speed = if self.speed >= 38.0 { -16.0 } else { -8.0 };
                if self.n - self.a_at <= 6 && self.a_at > self.left && self.a_at < self.hit + 1 {
                    let early = frames(self.hit + 1 - self.a_at);
                    self.log.add("Wall kick", Grade::Miss, format!("A came {early} early."));
                    self.picture(self.hit + 1, Grade::Miss, 1);
                }
                self.set(Act::Bonk);
                false
            }
            Act::Bonk => {
                let n = self.n - self.hit;
                if self.wall > 0 && self.before == Act::HitWall {
                    self.open = 2;
                    if i.a {
                        self.facing = -self.facing;
                        self.log.add("Wall kick", Grade::Good, format!("Frame {n} of 5. The speed starts over at 24."));
                        self.picture(self.hit + 1, Grade::Good, 1);
                        return self.set(Act::WallKick);
                    }
                } else if i.a && self.before == Act::HitWall && n <= 6 + LONG_WINDOW && self.wait.is_none() {
                    self.log.add("Wall kick", Grade::Miss, format!("A came {} too late.", frames(n - LONG_WINDOW)));
                    self.picture(self.hit + 1, Grade::Miss, 1);
                }
                if let Hit::Floor = self.fly(i) {
                    self.speed = 0.0;
                    self.set(Act::PoundLand);
                }
                false
            }
            Act::Ledge => {
                self.timer += 1;
                if self.timer > 12 {
                    (self.x, self.y) = (self.side * WALL, LEDGE);
                    self.set(Act::Idle);
                }
                false
            }
            Act::Pound => {
                self.speed = 0.0;
                if self.timer < 10 {
                    self.y += 20.0 - 2.0 * self.timer as f32;
                    self.timer += 1;
                    return false;
                }
                self.rise = -50.0;
                if let Hit::Floor = self.fly(i) {
                    self.set(Act::PoundLand);
                }
                false
            }
            Act::PoundLand => {
                self.timer += 1;
                if self.timer > 8 {
                    return self.walk_or_stop(i);
                }
                false
            }
        }
    }

    fn bonk(&mut self) {
        self.speed = -16.0;
        self.rise = self.rise.min(0.0);
        self.set(Act::Bonk);
    }

    /// The next frame of a player who shows the tricks, with a mistake now and then.
    pub fn act_out(&mut self) -> Frame {
        let side = |x: f32| Stick { x, y: 0.0 };
        let (late, free_a, free_b) = (self.plan % 7 == 5, self.hands.free(A), self.hands.free(B));
        let age = self.age;
        let fast = self.act == Act::Walk && self.speed >= 31.0;
        let (mut held, mut x) = (0, 1.0);
        match self.place {
            Place::Track => match self.plan % 4 {
                0 => match self.act {
                    Act::Walk if fast => held = Z,
                    Act::CrouchSlide if !late || age > 3 => held = Z | A,
                    Act::CrouchSlide => held = Z,
                    Act::LongLand => self.plan += usize::from(age == 0),
                    _ => {}
                },
                1 => match self.act {
                    Act::Walk if fast && free_b => held = B,
                    Act::DiveSlide if free_b && (!late || age > 2) => held = B,
                    Act::Rollout => self.plan += usize::from(age == 3),
                    _ => {}
                },
                2 => match self.act {
                    Act::Walk if fast => held = A,
                    Act::Jump | Act::Double | Act::Triple => {
                        // Let go early enough to press again on the landing.
                        held = if self.rise > -20.0 { A } else { 0 };
                        self.plan += usize::from(self.act == Act::Triple && age == 3);
                    }
                    Act::JumpLand | Act::DoubleLand if free_a && (!late || age > 1) => held = A,
                    _ => {}
                },
                _ => match self.act {
                    Act::Walk if fast && self.facing > 0.0 => x = -1.0,
                    Act::Turn | Act::TurnEnd if free_a => (held, x) = (A, -1.0),
                    Act::SideFlip => {
                        x = -1.0;
                        self.plan += usize::from(age == 3);
                    }
                    _ => {}
                },
            },
            Place::Kick => match self.act {
                Act::Walk if fast && free_a => held = A,
                Act::Jump | Act::JumpLand => held = A,
                Act::Walk if !free_a => {
                    held = A;
                    // With a mistake now and then: too much tilt, or a little too slow.
                    let eased = self.cells.iter().rev().take_while(|c| c.mag <= KICK).count();
                    let wait = [0, 1, 0, 2, 0, 1][self.plan % 6];
                    let dives = self.plan % 6 == 2;
                    if fast || eased > 0 {
                        x = if dives { 0.95 } else { 0.62 };
                        if dives || eased >= wait {
                            held = A | B;
                            self.plan += 1;
                        }
                    }
                }
                _ => {}
            },
            Place::Walls => {
                x = self.facing;
                let wait = [0, 0, 1, 0, 0, 3][self.plan % 6];
                match self.act {
                    Act::Walk if self.speed > 17.0 => held = A,
                    Act::Jump | Act::WallKick => held = if self.rise > 0.0 && age < 6 { A } else { 0 },
                    Act::HitWall if free_a && wait == 0 => held = A,
                    Act::Bonk if free_a && age + 1 >= wait && self.wall > 0 => held = A,
                    _ => {}
                }
                if held == A && matches!(self.act, Act::HitWall | Act::Bonk) {
                    x = -self.facing;
                    self.plan += 1;
                }
            }
            Place::Flip => {
                x = -self.side;
                let wait = [0, 0, 2, 0, 1][self.plan % 5];
                match self.act {
                    Act::Walk if self.facing == -self.side && self.speed >= 20.0 => {
                        x = self.side;
                        // Once in a while, both at the same time.
                        if self.plan % 5 == 3 {
                            held = A;
                            self.plan += 1;
                        }
                    }
                    Act::Turn | Act::TurnEnd => {
                        x = self.side;
                        if free_a && age >= wait {
                            held = A;
                            self.plan += 1;
                        }
                    }
                    Act::SideFlip => x = self.side,
                    _ => {}
                }
            }
            Place::Stairs => match self.act {
                _ if self.coast > 0 => x = 0.0,
                Act::Walk if self.speed > 13.0 => held = Z,
                Act::CrouchSlide => held = Z | A,
                Act::LongJump if self.chain.count == 0 => (held, x) = (Z, -1.0),
                Act::LongJump => (held, x) = (Z, -1.0),
                Act::LongLand => {
                    x = -1.0;
                    // Every fourth time, one press comes too late.
                    let sleeps = self.plan % 4 == 2 && self.chain.count == 5;
                    held = if free_a && !sleeps { Z | A } else { Z };
                }
                _ => {}
            },
        }
        if self.place == Place::Stairs {
            if self.act == Act::Idle && age < 20 {
                x = 0.0;
            }
            self.plan += usize::from(self.act == Act::Idle && age == 1);
        }
        self.hands.frame(held, side(x))
    }
}

fn after_landing(n: i64) -> String {
    if n <= 1 { "On the first frame after landing.".into() } else { format!("{} after landing.", frames(n)) }
}

/// The speed that the stick asks for: the square of the tilt, up to 32.
fn wanted(i: &In) -> f32 {
    (i.mag / FULL).powi(2) * 32.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: Stick = Stick { x: 1.0, y: 0.0 };

    struct Player(Mario, Hands);

    impl Player {
        fn new(place: Place) -> Self {
            Self(Mario::new(place, STEPS), Hands::default())
        }

        fn go(&mut self, n: usize, held: u32, x: f32) -> &Mario {
            for _ in 0..n {
                let f = self.1.frame(held, Stick { x, y: 0.0 });
                self.0.frame(&f, 80.0);
            }
            &self.0
        }

        fn last(&self) -> (&'static str, Grade) {
            self.0.log.tries.front().map(|t| (t.trick, t.grade)).unwrap()
        }
    }

    #[test]
    fn the_stick_has_the_deadzone_of_the_game() {
        assert_eq!(stick(Stick { x: 7.0 / 80.0, y: 0.0 }, 80.0).1, 0.0);
        assert_eq!(stick(Stick { x: 8.0 / 80.0, y: 0.0 }, 80.0).1, 2.0);
        assert_eq!(stick(Stick { x: 54.0 / 80.0, y: 0.0 }, 80.0).1, 48.0);
        assert_eq!(stick(Stick { x: 70.0 / 80.0, y: 0.0 }, 80.0).1, 64.0);
        assert_eq!(stick(RIGHT, 80.0).1, 64.0);
    }

    #[test]
    fn running_and_jumping_have_the_numbers_of_the_game() {
        let mut p = Player::new(Place::Track);
        assert!((p.go(90, 0, 1.0).speed - 32.0).abs() < 1.2, "{}", p.0.speed);
        let v = p.0.speed;
        p.go(1, A, 1.0);
        assert_eq!(p.0.act, Act::Jump);
        assert!(p.0.speed < v * 0.8 + 1.6);
        let mut n = 1;
        while p.0.act == Act::Jump {
            p.go(1, A, 1.0);
            n += 1;
        }
        assert_eq!(n, 26, "a full jump from a run");
    }

    #[test]
    fn a_long_jump_needs_z_first() {
        let mut p = Player::new(Place::Track);
        p.go(60, 0, 1.0);
        p.go(1, A | Z, 1.0);
        assert_eq!((p.0.act, p.last()), (Act::Pound, ("Long jump", Grade::Miss)));
        let mut p = Player::new(Place::Track);
        p.go(60, 0, 1.0);
        p.go(1, Z, 1.0);
        let v = p.0.speed;
        p.go(1, A | Z, 1.0);
        assert_eq!((p.0.act, p.last()), (Act::LongJump, ("Long jump", Grade::Perfect)));
        assert!(p.0.speed > v * 1.4 && p.0.speed <= 48.0);
    }

    #[test]
    fn a_rollout_on_the_first_frame_is_perfect() {
        for (wait, want) in [(0, Grade::Perfect), (3, Grade::Good)] {
            let mut p = Player::new(Place::Track);
            p.go(60, 0, 1.0);
            p.go(1, B, 1.0);
            assert_eq!(p.0.act, Act::Dive);
            while p.0.act == Act::Dive {
                p.go(1, 0, 1.0);
            }
            p.go(wait, 0, 1.0);
            p.go(1, B, 1.0);
            assert_eq!((p.0.act, p.last()), (Act::Rollout, ("Dive and rollout", want)));
        }
    }

    #[test]
    fn a_speedkick_needs_a_held_and_a_loose_stick() {
        for (x, want) in [(0.6, Act::Kick), (1.0, Act::Dive)] {
            let mut p = Player::new(Place::Track);
            p.go(90, 0, 1.0);
            p.go(1, A, 1.0);
            while !matches!(p.0.act, Act::Walk) {
                p.go(1, A, 1.0);
            }
            p.go(30, A, 1.0);
            p.go(1, A | B, x);
            assert_eq!(p.0.act, want);
            assert_eq!(p.last(), ("Speedkick", if want == Act::Kick { Grade::Perfect } else { Grade::Miss }));
            // The picture is complete a moment later, with B in its middle.
            p.go(AFTER as usize, 0, 0.0);
            let shot = p.0.shot.clone().unwrap();
            assert_eq!((shot.cells.len() as i64, shot.first, shot.cells[BEFORE as usize].down), (BEFORE + AFTER + 1, 0, B));
        }
        // B in the landing does nothing.
        let mut p = Player::new(Place::Track);
        p.go(90, 0, 1.0);
        p.go(26, A, 1.0);
        assert_eq!(p.0.act, Act::JumpLand);
        p.go(1, A | B, 0.6);
        assert_eq!(p.last(), ("Speedkick", Grade::Miss));
    }

    #[test]
    fn the_second_and_third_jump_follow_the_landing() {
        let mut p = Player::new(Place::Track);
        p.go(90, 0, 1.0);
        for (jump, land, name) in [(Act::Jump, Act::JumpLand, "Double jump"), (Act::Double, Act::DoubleLand, "Triple jump")] {
            if jump == Act::Jump {
                p.go(1, A, 1.0);
            }
            while p.0.act == jump {
                p.go(1, 0, 1.0);
            }
            assert_eq!(p.0.act, land);
            p.go(1, A, 1.0);
            assert_eq!(p.last(), (name, Grade::Perfect));
        }
        assert_eq!(p.0.act, Act::Triple);
    }

    #[test]
    fn a_wall_kick_has_one_perfect_frame_and_four_more() {
        for wait in 0..6 {
            let mut p = Player::new(Place::Walls);
            p.go(30, 0, 1.0);
            p.go(1, A, 1.0);
            while p.0.act == Act::Jump {
                p.go(1, 0, 1.0);
            }
            assert_eq!(p.0.act, Act::HitWall, "{wait}");
            p.go(wait, 0, 1.0);
            let tries = p.0.log.tries.len();
            p.go(1, A, 1.0);
            match wait {
                0 => assert_eq!(p.last(), ("Wall kick", Grade::Perfect)),
                1..=4 => assert_eq!(p.last(), ("Wall kick", Grade::Good)),
                _ => assert_eq!((p.last(), p.0.log.tries.len()), (("Wall kick", Grade::Miss), tries + 1), "too late"),
            }
            assert_eq!(p.0.act == Act::WallKick, wait < 5, "{wait}");
        }
    }

    /// Runs away from the stairs, jumps, and pulls back until he lands.
    fn onto_the_stairs(steps: u32) -> Player {
        let mut p = Player::new(Place::Stairs);
        p.0.steps = steps;
        p.go(8, 0, 1.0);
        p.go(1, Z, 1.0);
        p.go(1, Z | A, 1.0);
        assert_eq!(p.0.act, Act::LongJump);
        while p.0.act == Act::LongJump {
            p.go(1, Z, -1.0);
        }
        assert!(p.0.act == Act::LongLand && (-19.0..-12.0).contains(&p.0.speed), "{:?} {}", p.0.act, p.0.speed);
        p
    }

    #[test]
    fn stairs_let_the_speed_grow_backwards() {
        for (wait, chain) in [(0, true), (3, true), (5, false)] {
            let mut p = onto_the_stairs(1000);
            for _ in 0..12 {
                // A comes this many frames after the first one of the landing.
                p.go(wait, Z, -1.0);
                p.go(1, Z | A, -1.0);
                while p.0.act == Act::LongJump {
                    p.go(1, Z, -1.0);
                }
                if wait == 0 {
                    p.go(1, Z, -1.0);
                }
            }
            if chain {
                assert_eq!(p.0.chain.count, 12, "{wait}");
                assert!(p.0.chain.top < -500.0, "{wait} {}", p.0.chain.top);
                assert!(p.0.landings.iter().all(|l| *l == if wait == 0 { 2 } else { 4 } || *l == 1), "{:?}", p.0.landings);
                p.go(20, 0, 0.0);
                assert_eq!(p.last().0, "BLJ");
                assert_ne!(p.last().1, Grade::Miss);
            } else {
                assert!(p.0.chain.count < 2, "{wait}");
            }
        }
        // One jump in time and then nothing: the landing counts as missed.
        let mut p = onto_the_stairs(STEPS);
        p.go(1, Z | A, -1.0);
        p.go(40, Z, -1.0);
        assert_eq!((p.0.chain.count, p.0.landings.iter().copied().collect::<Vec<_>>()), (0, vec![1, 0]));
        // Without Z, the landing ignores A.
        let mut p = onto_the_stairs(STEPS);
        p.go(1, A, -1.0);
        assert_eq!(p.0.act, Act::LongLand);
    }

    #[test]
    fn the_door_ends_a_round_and_the_next_one_begins_at_the_foot() {
        let mut p = onto_the_stairs(STEPS);
        for _ in 0..400 {
            if p.0.rests() {
                break;
            }
            p.go(1, Z | A, -1.0);
            p.go(1, Z, -1.0);
        }
        let door = p.0.door.unwrap();
        assert!(door.speed > 100.0 && (5..15).contains(&door.jumps) && door.frames < 100, "{door:?}");
        assert_eq!((p.last().0, p.0.next()), ("BLJ", 6));
        p.go(REST as usize + 2, 0, 0.0);
        assert_eq!((p.0.act, p.0.x, p.0.y), (Act::Idle, 40.0, 0.0));
    }

    #[test]
    fn a_side_flip_needs_the_turn_first_and_reaches_the_ledge() {
        // Frames between the stick and A.
        for (wait, want) in [(0, Grade::Miss), (1, Grade::Perfect), (4, Grade::Good), (8, Grade::Good)] {
            let mut p = Player::new(Place::Flip);
            while p.0.speed < 24.0 {
                p.go(1, 0, 1.0);
            }
            if wait > 0 {
                p.go(1, 0, -1.0);
                assert_eq!(p.0.act, Act::Turn);
                p.go(wait - 1, 0, -1.0);
            }
            p.go(1, A, -1.0);
            assert_eq!(p.last(), ("Side flip", want), "{wait}");
            assert_eq!(p.0.act, if wait == 0 { Act::Jump } else { Act::SideFlip });
            let mut high = 0.0f32;
            for _ in 0..70 {
                high = high.max(p.go(1, 0, -1.0).y);
                if p.0.rests() {
                    break;
                }
            }
            assert_eq!(p.0.ledges, u32::from(wait > 0), "{wait}");
            assert!(if wait > 0 { high > 500.0 } else { high < 345.0 }, "{high}");
            assert_eq!(p.0.shot.as_ref().map(|s| (s.grade, s.first)), Some((want, 1)));
        }
        // Too slow, so he only walks the other way.
        let mut p = Player::new(Place::Flip);
        p.go(5, 0, 1.0);
        p.go(1, 0, -1.0);
        p.go(1, A, -1.0);
        assert_eq!((p.0.act, p.last()), (Act::Jump, ("Side flip", Grade::Miss)));
        // A before the stick.
        let mut p = Player::new(Place::Flip);
        p.go(25, 0, 1.0);
        p.go(1, A, 1.0);
        p.go(2, 0, 1.0);
        p.go(1, 0, -1.0);
        assert_eq!((p.0.act, p.last()), (Act::Jump, ("Side flip", Grade::Miss)));
    }

    #[test]
    fn a_turn_brakes_with_four_per_frame() {
        let mut p = Player::new(Place::Track);
        p.go(90, 0, 1.0);
        let v = p.0.speed;
        p.go(1, 0, -1.0);
        assert!((p.0.speed - (v - 4.0)).abs() < 1e-3 && p.0.facing == 1.0);
        p.go(8, 0, -1.0);
        assert_eq!((p.0.act, p.0.facing), (Act::TurnEnd, -1.0));
        p.go(TURN_END as usize + 1, 0, -1.0);
        assert_eq!(p.0.act, Act::Walk);
    }

    #[test]
    fn the_demo_shows_every_trick() {
        for (place, names) in [
            (Place::Track, &["Long jump", "Dive and rollout", "Double jump", "Triple jump", "Side flip"][..]),
            (Place::Kick, &["Speedkick"]),
            (Place::Walls, &["Wall kick"]),
            (Place::Flip, &["Side flip"]),
            (Place::Stairs, &["BLJ"]),
        ] {
            let mut m = Mario::new(place, STEPS);
            let mut good = std::collections::BTreeSet::new();
            for _ in 0..30 * 90 {
                let f = m.act_out();
                m.frame(&f, 80.0);
                good.extend(m.log.take().into_iter().filter(|t| t.1 != Grade::Miss).map(|t| t.0));
            }
            for n in names {
                assert!(good.contains(n), "{place:?} {n}: {good:?}");
            }
            match place {
                Place::Stairs => assert!(m.door.is_some()),
                Place::Flip => assert!(m.ledges > 5, "{}", m.ledges),
                Place::Walls => assert!(m.best_climb > 3 && m.high > 1000.0 && m.best_firsts > 1, "{} {}", m.best_climb, m.high),
                _ => {}
            }
        }
    }
}
