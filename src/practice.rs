//! Practice for the Super Smash Bros. games, and their frame data. Melee and Project+ are here,
//! the others in [`games`].
//!
//! All steps here see the stick in units of the game: 80 is full tilt, and the deadzone is cut.

use crate::drill::{Cue, Drill, Kind, Memory, Outcome, Step, Tone, Verdict, What, judge, step};
use crate::frames::{Acts, Clock, Frame, Samples};
use crate::model::Stick;
use crate::smash::{CHARACTERS, DASH, DEAD, FULL, Game, Scale, TAP, in_game};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub mod games;

pub const JUMP: Acts = 1;
pub const GRAB: Acts = 2;
pub const ATTACK: Acts = 4;
pub const SPECIAL: Acts = 8;
pub const SHIELD: Acts = 16;

/// All of the games run at 59.94 frames per second.
pub const HZ: f64 = 60_000.0 / 1001.0;

/// Project+: name, jump squat, and what the game's files say about grabs and dash attacks.
pub struct Plus {
    pub name: &'static str,
    pub squat: u8,
    pub grab: &'static str,
    pub dash_grab: &'static str,
    pub dash_attack: &'static str,
    pub dash_attack_ends: &'static str,
}

pub fn plus() -> &'static [Plus] {
    static ALL: OnceLock<Vec<Plus>> = OnceLock::new();
    ALL.get_or_init(|| {
        let lines = include_str!("../assets/data/pplus.tsv").lines().filter(|l| !l.starts_with('#'));
        lines
            .map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                let or = |a: &'static str, b: &'static str| if a.is_empty() { b } else { a };
                Plus { name: c[0], squat: c[1].parse().unwrap_or(4), grab: c[2], dash_grab: c[4], dash_attack: c[6], dash_attack_ends: or(c[7], c[8]) }
            })
            .collect()
    })
}

/// One line of Melee's frame data. Empty text means that there is no such number.
pub struct Move {
    pub character: &'static str,
    pub group: &'static str,
    pub name: &'static str,
    /// First and last active frame, total frames, the first frame to act again, landing lag, the
    /// same with an L-cancel, and the frames before and after which a landing cancels the move.
    pub numbers: [&'static str; 8],
}

pub fn melee() -> &'static [Move] {
    static ALL: OnceLock<Vec<Move>> = OnceLock::new();
    ALL.get_or_init(|| {
        let lines = include_str!("../assets/data/melee.tsv").lines().filter(|l| !l.starts_with('#'));
        lines
            .map(|l| {
                let mut c = l.split('\t');
                let mut next = || c.next().unwrap_or("");
                Move { character: next(), group: next(), name: next(), numbers: std::array::from_fn(|_| next()) }
            })
            .collect()
    })
}

pub fn squat(game: Game, character: &str) -> u8 {
    match game {
        Game::Melee => CHARACTERS.iter().find(|c| c.0 == character).map_or(3, |c| c.1),
        Game::ProjectPlus => plus().iter().find(|c| c.name == character).map_or(4, |c| c.squat),
        _ => games::fighter(game, character).map_or(3, |f| f.squat),
    }
}

/// All characters of a game with their jump squats.
pub fn cast(game: Game) -> Vec<(&'static str, u8)> {
    match game {
        Game::Melee => CHARACTERS.to_vec(),
        Game::ProjectPlus => plus().iter().map(|c| (c.name, c.squat)).collect(),
        _ => games::fighters(game).map(|f| (f.name, f.squat)).collect(),
    }
}

/// Frames from a shine to the first jump, and to every later one.
struct Shine {
    name: &'static str,
    first: i64,
    later: i64,
}

fn shine(game: Game, character: &str) -> Option<Shine> {
    let all: &[Shine] = match game {
        Game::Melee => &[Shine { name: "Fox", first: 3, later: 5 }, Shine { name: "Falco", first: 3, later: 6 }],
        Game::ProjectPlus => &[
            Shine { name: "Fox", first: 3, later: 5 },
            Shine { name: "Falco", first: 3, later: 6 },
            Shine { name: "Wolf", first: 3, later: 3 },
            Shine { name: "Lucas", first: 8, later: 8 },
            Shine { name: "Ness", first: 9, later: 9 },
        ],
        _ => &[],
    };
    all.iter().find(|s| s.name == character).map(|s| Shine { ..*s })
}

/// Characters with a down special that a jump cancels on the ground.
pub fn shiners(game: Game) -> &'static [&'static str] {
    match game {
        Game::Melee => &["Fox", "Falco"],
        Game::ProjectPlus => &["Fox", "Falco", "Wolf", "Lucas", "Ness"],
        _ => &[],
    }
}

/// Half tilt, for flicks after a special.
const FLICK: f32 = 40.0;
/// Down specials start here.
const LOW: f32 = 44.0;
/// Clear tilt of the C-stick.
const C: f32 = 50.0;

const OK: Verdict = Some(Ok(()));

fn no(text: &'static str) -> Verdict {
    Some(Err(text))
}

fn dash(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    if f.left.x.abs() >= DASH && (b.left.x.abs() < DASH || b.left.x * f.left.x < 0.0) {
        m.facing = f.left.x.signum();
        return OK;
    }
    (f.down != 0).then_some(Err("Dash first"))
}

fn jumps(f: &Frame, b: &Frame) -> bool {
    f.down & JUMP != 0 || f.left.y >= TAP && b.left.y < TAP
}

fn jump(f: &Frame, b: &Frame, _: &mut Memory) -> Verdict {
    match jumps(f, b) {
        true if f.down & GRAB != 0 => no("Same frame, so a dash grab comes out"),
        true => OK,
        false => (f.down & !JUMP != 0).then_some(Err("Wrong button")),
    }
}

/// A jump from the ground. The character looks to the side of the stick, or to the right.
fn jump_side(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    m.facing = if f.left.x.abs() >= DEAD { f.left.x.signum() } else { 1.0 };
    jump(f, b, m)
}

fn turn_back(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    if f.left.x * m.facing <= -DASH && b.left.x * m.facing > -DASH {
        m.facing = -m.facing;
        return OK;
    }
    jumps(f, b).then_some(Err("Jumped before the turn"))
}

fn back_air(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    let c = f.right.x * m.facing;
    if c <= -C && b.right.x * m.facing > -C {
        return OK;
    }
    if c >= C && b.right.x * m.facing < C {
        return no("That is a forward air");
    }
    match f.down {
        d if d & ATTACK != 0 && f.left.x * m.facing <= -DEAD => OK,
        d if d & ATTACK != 0 => no("The stick was not back"),
        0 => None,
        _ => no("Wrong button"),
    }
}

/// A special with the stick not pointing back.
fn special_first(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    if f.down & SPECIAL == 0 {
        return (f.down & !JUMP != 0).then_some(Err("Wrong button"));
    }
    if f.left.x * m.facing <= -DEAD { no("Stick was back first, so this is a Turnaround-B") } else { OK }
}

fn special_after(f: &Frame, _: &Frame, _: &mut Memory) -> Verdict {
    if f.down & SPECIAL == 0 {
        return (f.down & !JUMP != 0).then_some(Err("Wrong button"));
    }
    if f.left.x.abs() >= FLICK && f.left.x.abs() > f.left.y.abs() { no("Stick still sideways, so this is a side special") } else { OK }
}

/// The stick goes to the other side than the character looks.
fn flick(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    if f.left.x * m.facing <= -FLICK && b.left.x * m.facing > -FLICK {
        m.facing = -m.facing;
        return OK;
    }
    (f.down & !JUMP != 0).then_some(Err("Pressed a button before the flick"))
}

fn down_special(f: &Frame, _: &Frame, _: &mut Memory) -> Verdict {
    match f.down {
        d if d & SPECIAL != 0 => {
            if f.left.y <= -LOW && f.left.y.abs() >= f.left.x.abs() { OK } else { no("The stick was not down") }
        }
        0 => None,
        _ => no("Wrong button"),
    }
}

fn wavedash(f: &Frame, _: &Frame, _: &mut Memory) -> Verdict {
    match f.down {
        d if d & SHIELD != 0 => {
            if f.left.y <= -DEAD && f.left.x.abs() >= DEAD { OK } else { no("The stick was not down and to the side") }
        }
        0 => None,
        _ => no("Wrong button"),
    }
}

fn dash_attack(f: &Frame, b: &Frame, _: &mut Memory) -> Verdict {
    if f.right.y <= -C && b.right.y > -C {
        return OK;
    }
    match f.down {
        d if d & ATTACK != 0 => OK,
        0 => None,
        _ => no("Wrong button"),
    }
}

fn up_smash(f: &Frame, b: &Frame, _: &mut Memory) -> Verdict {
    if f.right.y >= C && b.right.y < C {
        return OK;
    }
    match f.down {
        d if d & (ATTACK | GRAB) != 0 && f.left.y >= TAP => OK,
        d if d & GRAB != 0 => no("Stick was not up, so this is a boost grab"),
        d if d & ATTACK != 0 => no("The stick was not up"),
        0 => None,
        _ => no("Wrong button"),
    }
}

/// How the stick has moved while the character shields on a platform.
#[derive(Clone, Copy, Debug, Default)]
pub struct Platform {
    /// The frame that was added last. Two steps can look at the same one.
    seen: Option<i64>,
    /// Frames since each axis left the center.
    out: [i64; 2],
    /// The height of the stick in this frame and in the one before.
    low: [f32; 2],
    /// What went wrong before the curve began.
    slip: Option<&'static str>,
}

/// Frames in which a flick still counts as one.
pub const FRESH: i64 = 4;
/// Down to here, UCF lets a stick that was held to the side drop through.
pub const UCF_LOW: f32 = 64.0;

impl Platform {
    fn see(&mut self, f: &Frame) {
        self.see_from(f, 1.0);
    }

    /// Counts the frames of each axis from this many units on.
    fn see_from(&mut self, f: &Frame, limit: f32) {
        if self.seen.replace(f.n) == Some(f.n) {
            return;
        }
        for (out, v) in self.out.iter_mut().zip([f.left.x, f.left.y]) {
            *out = if v.abs() < limit { 0 } else { *out + 1 };
        }
        self.low = [f.left.y, self.low[0]];
    }

    /// The shield is up and the stick is held left or right. Out of a dash, the stick is there
    /// already. In the shield it has to go there slowly.
    fn side(&mut self, f: &Frame) -> Verdict {
        self.see(f);
        let s = f.left;
        if f.held & SHIELD == 0 {
            return None;
        }
        let [side, down] = self.out;
        let fresh = |frames: i64| (1..=FRESH).contains(&frames);
        if s.y <= -56.0 && fresh(down) {
            self.slip = Some("Spot dodge: start from left or right");
        } else if s.x.abs() >= 56.0 && fresh(side) {
            self.slip = Some("Roll: hold the side before you shield");
        } else if s.x.abs() < 56.0 || s.y <= -DEAD {
            return None;
        }
        OK
    }

    /// The rules of Melee, in the order in which the game asks. With UCF, the rules of version
    /// 0.84 come on top: a stick that was held to the side already drops through the platform
    /// where Melee would dodge, and the range along the edge starts a little higher.
    fn curve(&mut self, f: &Frame, ucf: bool) -> Verdict {
        self.see(f);
        if let Some(t) = self.slip {
            return no(t);
        }
        let s = f.left;
        let [side, down] = self.out;
        if s.y >= TAP {
            return no("The stick went up, so this is a jump");
        }
        if f.down & (JUMP | GRAB) != 0 {
            return no("Wrong button");
        }
        let fresh = |frames: i64| (1..=FRESH).contains(&frames);
        let rim = (s.x.abs() + 1.0).powi(2) + (s.y.abs() + 1.0).powi(2) > FULL * FULL;
        if f.right.y <= -DEAD {
            return no("Spot dodge from the C-stick");
        }
        if s.y <= -56.0 && fresh(down) {
            return match (ucf && side > FRESH, rim) {
                (false, _) => no("Spot dodge: past the notch"),
                (true, _) if s.y <= -UCF_LOW => no("Spot dodge: curved too far"),
                (true, false) => no("Spot dodge: the stick left the gate"),
                (true, true) => OK,
            };
        }
        if s.x.abs() >= 56.0 && fresh(side) {
            return no("Roll: the stick changed sides");
        }
        if s.y <= -53.0 && fresh(down) {
            return OK;
        }
        // Held for a second frame after a quick movement.
        if ucf && rim && side > FRESH && s.y <= -49.0 && self.low[1] <= -49.0 && s.y < self.low[1] && down <= FRESH + 1 {
            return OK;
        }
        if f.held & SHIELD == 0 {
            return no("You let go of the shield");
        }
        if s.y <= -53.0 {
            return no("Curved too slowly, the shield only tilts");
        }
        (down > 20).then_some(Err("Stopped too early, curve further down"))
    }
}

impl Platform {
    /// Smash 64 knows no spot dodge. The stick has 3 frames from 20 to 53 units.
    fn drop_64(&mut self, f: &Frame) -> Verdict {
        self.see_from(f, crate::smash::FLICK_64);
        let (s, [side, down]) = (f.left, self.out);
        let fresh = |frames: i64| (1..=3).contains(&frames);
        if f.held & SHIELD == 0 {
            return no("You let go of the shield");
        }
        if f.down & !SHIELD != 0 {
            return no("Wrong button");
        }
        if s.x.abs() >= crate::smash::DASH_64 && fresh(side) {
            return no("Roll: hold the side before you shield");
        }
        if s.y >= TAP {
            return no("The stick went up, so this is a jump");
        }
        match s.y <= -TAP {
            true if fresh(down) => OK,
            true => no("Too slow, the shield only tilts"),
            false => (down > 20).then_some(Err("Stopped too early, further down")),
        }
    }

    /// Brawl and Smash 4: down to 0.6875 within 6 frames, but not past 0.7 in the first 4.
    fn curve_brawl(&mut self, f: &Frame) -> Verdict {
        self.see(f);
        if let Some(t) = self.slip {
            return no(t);
        }
        let (s, [side, down]) = (f.left, self.out);
        if s.y >= TAP {
            return no("The stick went up, so this is a jump");
        }
        if f.down & (JUMP | GRAB) != 0 {
            return no("Wrong button");
        }
        if f.right.y <= -DEAD {
            return no("Spot dodge from the C-stick");
        }
        if s.y <= -56.0 && (1..=FRESH).contains(&down) {
            return no("Spot dodge: curve a little slower");
        }
        if s.x.abs() >= 56.0 && (1..=FRESH).contains(&side) {
            return no("Roll: the stick changed sides");
        }
        if s.y <= -55.0 && down <= 6 {
            return OK;
        }
        if f.held & SHIELD == 0 {
            return no("You let go of the shield");
        }
        if s.y <= -55.0 {
            return no("Curved too slowly, the shield only tilts");
        }
        (down > 20).then_some(Err("Stopped too early, curve further down"))
    }
}

fn at_side(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    m.platform.side(f)
}

fn curve_ucf(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    m.platform.curve(f, true)
}

fn curve_plain(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    m.platform.curve(f, false)
}

const fn check(say: &'static str, c: fn(&Frame, &Frame, &mut Memory) -> Verdict) -> Step {
    step(say, What::Check(c))
}

/// Everything there is to practice with this character.
pub fn drills(game: Game, character: &str, ucf: bool, shines: u8) -> Vec<Drill> {
    if !matches!(game, Game::Melee | Game::ProjectPlus) {
        return games::drills(game, character);
    }
    let n = i64::from(squat(game, character));
    let mut out = Vec::new();
    let mut add = |id, name, about: String, steps: Vec<Step>| {
        out.push(Drill { id, name, about: about.into(), kind: Kind::Sequence(steps.into()) });
    };
    let any = |s: Step, min, max| s.within(min, max).ideal(max);

    add(
        "jc-grab",
        "JC Grab",
        format!(
            "Dash, jump, and grab before {character} leaves the ground. The jump squat takes {n} frames, so the grab has to come 1 to {} \
             frames after the jump. In the same frame it becomes a dash grab, later it becomes an aerial.",
            n - 1
        ),
        vec![check("Dash", dash), any(check("Jump", jump), 1, 90), step("Grab", What::Press(GRAB)).within(1, n - 1)],
    );
    if let Some(s) = shine(game, character) {
        let mut steps = vec![check("Shine", down_special)];
        for i in 1..shines.max(2) {
            let min = if i == 1 { s.first } else { s.later };
            steps.push(check("Jump", jump).within(min, min + 9).ideal(min + 1));
            steps.push(check("Shine", down_special).within(n, n));
        }
        let what = if matches!(character, "Lucas" | "Ness") { "PSI Magnet" } else { "shine" };
        let note = match (game, character) {
            (Game::ProjectPlus, "Wolf" | "Lucas" | "Ness") => {
                " The first possible frame for the jump comes from the game's scripts. Landing between two of them can cost a few more frames."
            }
            _ => "",
        };
        add(
            "multishine",
            "Multishine",
            format!(
                "Down special, jump out of it, and down special again in the first frame in the air. The first jump works {} frames after the \
                 {what}, later ones {} frames after it. The next {what} has to come exactly {n} frames after the jump.{note}",
                s.first, s.later
            ),
            steps,
        );
        if !matches!(character, "Lucas" | "Ness") {
            add(
                "waveshine",
                "Waveshine",
                format!(
                    "Shine, jump out of it, and air dodge down and to the side as soon as {character} leaves the ground, {n} frames after the jump."
                ),
                vec![
                    check("Shine", down_special),
                    check("Jump", jump).within(s.first, s.first + 9).ideal(s.first + 1),
                    check("Air dodge", wavedash).within(n, n + 3).ideal(n),
                ],
            );
        }
    }
    add(
        "shield-drop",
        "Shield Drop",
        match (game, ucf) {
            (Game::Melee, true) => "You stand on a platform. Hold the stick fully left or right, shield, and curve the stick down along the gate \
                 until it rests in the lower notch. From level to the notch you have 4 frames. This follows UCF 0.84: everything between 0.6625 \
                 and 0.8 below the center drops, as long as the stick stays on the gate. Already in the shield? Then move to the side slowly, \
                 because a flick is a roll.",
            (Game::Melee, false) => "You stand on a platform. Hold the stick fully left or right, shield, and curve the stick down along the \
                 gate. Without UCF it has to stop between 0.6625 and 0.6875 below the center, which is why players file a notch there. From \
                 0.7 on, a spot dodge comes out. From level to the notch you have 4 frames.",
            _ => "You stand on a platform. Hold the stick fully left or right, shield, and curve the stick down along the \
                 gate until it rests in the lower notch. From level to the notch you have 4 frames. Project+ has the shield drop of UCF built \
                 in, so everything between 0.6625 and 0.8 below the center drops, as long as the stick stays on the gate.",
        }
        .into(),
        vec![
            check("Shield, stick left or right", at_side),
            any(check("Curve down the gate", if ucf || game == Game::ProjectPlus { curve_ucf } else { curve_plain }), 1, 240),
        ],
    );
    if game == Game::ProjectPlus {
        out.push(rar(character, n, 14, String::new()));
        out.extend(reversals(false));
        let cannot = match character {
            "Kirby" | "Donkey Kong" | "Diddy Kong" | "Sheik" => format!(" Players report that it does not work with {character}."),
            _ => String::new(),
        };
        let steps = vec![check("Dash", dash), any(check("Dash attack", dash_attack), 1, 90), check("Up smash", up_smash).within(1, 2).ideal(2)];
        out.push(Drill {
            id: "dacus",
            name: "DACUS",
            about: format!(
                "Dash attack canceled into an up smash: dash, C-stick down or attack, then stick up with attack or Z at once. You slide far \
                 while the up smash charges. The window is 2 frames.{cannot}"
            )
            .into(),
            kind: Kind::Sequence(steps.into()),
        });
    }
    out
}

/// A reverse aerial rush. The turn works from the frame `turn` of the dash on.
fn rar(character: &str, n: i64, turn: i64, note: String) -> Drill {
    let note = if note.is_empty() { note } else { format!("{note} ") };
    let about = format!(
        "Reverse aerial rush: run, smash the stick back, and jump while your character turns around. You keep the speed of the run and can hit \
         with a back air. {character} leaves the ground {n} frames after the jump. The sooner the jump after the turn, the more speed is left. \
         {note}The windows are training values from PadVoid."
    );
    let steps = vec![
        check("Run", dash),
        check("Stick back", turn_back).within(turn, 90).ideal(90),
        check("Jump", jump).within(1, 12).ideal(3),
        check("Back air", back_air).within(n, n + 14).ideal(n + 3),
    ];
    Drill { id: "rar", name: "RAR", about: about.into(), kind: Kind::Sequence(steps.into()) }
}

/// Specials that change the direction of the character or of the flight. `guess` says that nobody
/// has published how long the flick may take in this game.
fn reversals(guess: bool) -> Vec<Drill> {
    let any = |s: Step, min, max| s.within(min, max).ideal(max);
    let note = if guess { " Only Ultimate's window is published. This drill uses its 4 frames as a training value." } else { "" };
    let jump_first = any(check("Jump", jump_side), 1, 120);
    let late = |s: Step| any(s, 1, 60);
    let reverse = |lead: Step| vec![lead, late(check("Special", special_first)), check("Stick back", flick).within(1, 4)];
    let around = |lead: Step| vec![lead, late(check("Stick back", flick)), check("Special", special_after).within(1, 8).ideal(4)];
    let bounce = |lead: Step| {
        let mut s = around(lead);
        s.push(check("Stick forward", flick).within(1, 4));
        s
    };
    let cue = |show, steps: Vec<Step>| Cue { show, tone: Tone::Go, steps: steps.into() };
    let one = |id, name, about: String, steps: Vec<Step>| Drill { id, name, about: about.into(), kind: Kind::Sequence(steps.into()) };
    vec![
        one(
            "b-reverse",
            "B-Reverse",
            format!(
                "Jump, press special, and flick the stick back within 4 frames. Your character turns around and flies the other way. If the stick \
                 is back before the button, it is a Turnaround-B instead.{note}"
            ),
            reverse(check("Jump", jump_side)),
        ),
        one(
            "turnaround-b",
            "Turnaround-B",
            "Jump, tap the stick back, and press special just after it. Your character turns around but keeps flying the same way. Let the \
             stick go before the button, or a side special comes out. The window is a training value from PadVoid."
                .into(),
            around(check("Jump", jump_side)),
        ),
        one(
            "wavebounce",
            "Wavebounce",
            "Tap back, special, and flick forward within 4 frames, in one half circle. Your character looks the same way as before, but flies \
             back."
                .into(),
            bounce(check("Jump", jump_side)),
        ),
        Drill {
            id: "b-tech",
            name: "B-Tech",
            about: "All three at random: the screen names B-Reverse, Turnaround-B or Wavebounce, and you jump and do it. Special first and then \
                    back is a B-Reverse, back first and then special is a Turnaround-B, and both together are a Wavebounce."
                .into(),
            kind: Kind::React {
                lead: Vec::new().into(),
                delay: 0,
                cues: vec![cue("B-Reverse", reverse(jump_first)), cue("Turnaround-B", around(jump_first)), cue("Wavebounce", bounce(jump_first))].into(),
            },
        },
    ]
}

/// The frame with sticks in units of the game.
pub fn in_units(game: Game, scale: Scale, mut f: Frame) -> Frame {
    let units = |s: Stick| in_game(game, scale.units(s));
    (f.left, f.right) = (units(f.left), units(f.right));
    f
}

/// The game can look at any moment within a frame. This plays the same movement once more for many
/// such moments and counts what comes out, the most frequent result first.
pub fn chances(
    steps: &[Step],
    clock: &Clock,
    samples: &Samples,
    map: &[Vec<u8>],
    span: (i64, i64),
    now: Instant,
    turn: impl Fn(Frame) -> Frame,
) -> Vec<(Outcome, f32)> {
    const PARTS: usize = 24;
    let mut out: Vec<(Outcome, usize)> = Vec::new();
    let Some(from) = clock.time_of(span.0).checked_sub(Duration::from_millis(400)) else { return Vec::new() };
    for i in 0..PARTS {
        let mut c = clock.shifted(from, i as f64 / PARTS as f64);
        let frames: Vec<Frame> = c.run(now, samples, map).into_iter().map(&turn).collect();
        let o = judge(steps, &frames).unwrap_or(Outcome::Missed);
        let o = if o == Outcome::Perfect { Outcome::Good } else { o };
        match out.iter_mut().find(|x| x.0 == o) {
            Some(x) => x.1 += 1,
            None => out.push((o, 1)),
        }
    }
    out.sort_by_key(|x| std::cmp::Reverse(x.1));
    out.into_iter().map(|(o, n)| (o, n as f32 / PARTS as f32)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drill::Match;
    use crate::model::btn;

    const MAP: [&[u8]; 5] = [&[btn::NORTH], &[btn::R1], &[btn::SOUTH], &[btn::EAST], &[btn::R2]];

    fn map() -> Vec<Vec<u8>> {
        MAP.iter().map(|b| b.to_vec()).collect()
    }

    /// One moment of a script: frame, pressed actions, stick and C-stick in units.
    type Moment = (f64, Acts, (f32, f32), (f32, f32));

    fn samples(start: Instant, script: &[Moment]) -> Samples {
        let mut s = Samples::default();
        for (frame, acts, l, r) in script {
            let buttons = MAP.iter().enumerate().filter(|(i, _)| acts >> i & 1 == 1).fold(0u128, |a, (_, b)| a | 1 << b[0]);
            let stick = |(x, y): (f32, f32)| Stick { x: x / 80.0, y: y / 80.0 };
            s.push(start + Duration::from_secs_f64(frame / HZ), buttons, stick(*l), stick(*r));
        }
        s
    }

    fn run(drill: &Drill, script: &[Moment]) -> Outcome {
        run_in(Game::Melee, drill, script)
    }

    fn run_in(game: Game, drill: &Drill, script: &[Moment]) -> Outcome {
        let start = Instant::now();
        // Half a frame later, so that every moment falls into the middle between two looks.
        let list: Vec<Moment> = script.iter().map(|m| (m.0 + 59.5, m.1, m.2, m.3)).collect();
        let s = samples(start, &list);
        let mut c = Clock::new(start, HZ, false);
        let mut m = Match::new(drill.clone(), 3);
        for f in c.run(start + Duration::from_secs(6), &s, &map()) {
            m.frame(&in_units(game, Scale::Full, f));
        }
        m.rounds.first().unwrap_or_else(|| panic!("{}: nothing happened", drill.name)).outcome
    }

    fn find(game: Game, character: &str, id: &str) -> Drill {
        drills(game, character, true, 3).into_iter().find(|d| d.id == id).unwrap_or_else(|| panic!("{character} has no {id}"))
    }

    const O: (f32, f32) = (0.0, 0.0);

    #[test]
    fn jc_grab_needs_the_jump_squat() {
        let fox = find(Game::Melee, "Fox", "jc-grab");
        let try_at = |gap: f64| run(&fox, &[(0.0, 0, (80.0, 0.0), O), (8.0, JUMP, (80.0, 0.0), O), (8.0 + gap, JUMP | GRAB, (80.0, 0.0), O), (40.0, 0, O, O)]);
        assert_eq!(try_at(1.0), Outcome::Perfect);
        assert_eq!(try_at(2.0), Outcome::Good);
        assert_eq!(try_at(3.0), Outcome::Late(1));
        let same = run(&fox, &[(0.0, 0, (80.0, 0.0), O), (8.0, JUMP | GRAB, (80.0, 0.0), O), (40.0, 0, O, O)]);
        assert!(matches!(same, Outcome::Wrong(t) if t.contains("dash grab")), "{same:?}");
        // Bowser has seven frames.
        let bowser = find(Game::Melee, "Bowser", "jc-grab");
        assert_eq!(run(&bowser, &[(0.0, 0, (-80.0, 0.0), O), (8.0, JUMP, (-80.0, 0.0), O), (15.0, GRAB, (-80.0, 0.0), O), (40.0, 0, O, O)]), Outcome::Good);
    }

    /// The frames that Melee players know: Fox shines in 1, 7 and 15, and Falco in 1, 9 and 20.
    #[test]
    fn multishine_follows_the_known_frames() {
        let down = (0.0, -80.0);
        let play = |d: &Drill, at: [f64; 5]| {
            let mut list = Vec::new();
            for (i, t) in at.into_iter().enumerate() {
                let what = if i % 2 == 0 { SPECIAL } else { JUMP };
                list.extend([(t, what, down, O), (t + 1.0, 0, down, O)]);
            }
            list.push((60.0, 0, O, O));
            run(d, &list)
        };
        let (fox, falco) = (find(Game::Melee, "Fox", "multishine"), find(Game::Melee, "Falco", "multishine"));
        assert_eq!(play(&fox, [1.0, 4.0, 7.0, 12.0, 15.0]), Outcome::Perfect);
        assert_eq!(play(&falco, [1.0, 4.0, 9.0, 15.0, 20.0]), Outcome::Perfect);
        assert_eq!(play(&fox, [1.0, 3.0, 7.0, 12.0, 15.0]), Outcome::Early(1));
        assert_eq!(play(&fox, [1.0, 4.0, 8.0, 12.0, 15.0]), Outcome::Late(1));
        assert_eq!(play(&fox, [1.0, 4.0, 7.0, 12.0, 14.0]), Outcome::Early(1));
        for c in shiners(Game::ProjectPlus) {
            assert!(drills(Game::ProjectPlus, c, true, 3).iter().any(|d| d.id == "multishine"), "{c}");
        }
        assert!(!drills(Game::ProjectPlus, "Mario", true, 3).iter().any(|d| d.id == "multishine"));
    }

    #[test]
    fn shield_drops_curve_from_the_side_to_the_notch() {
        let ucf = find(Game::Melee, "Marth", "shield-drop");
        let plain = drills(Game::Melee, "Marth", false, 3).into_iter().find(|d| d.id == "shield-drop").unwrap();
        for sign in [1.0, -1.0] {
            let side = (sign * 80.0, 0.0);
            let at = |degrees: f32| (sign * 80.0 * degrees.to_radians().cos(), -80.0 * degrees.to_radians().sin());
            // The stick is at the side, the shield comes up, and two frames later it is in the notch.
            let curve = |to: f32| [(0.0, 0, side, O), (12.0, SHIELD, side, O), (30.0, SHIELD, at(25.0), O), (31.0, SHIELD, at(to), O), (90.0, 0, O, O)];
            // 0.6750: works in both. 0.7625: only with UCF. 0.8500: a spot dodge in both.
            assert_eq!(run(&ucf, &curve(42.8)), Outcome::Perfect);
            assert_eq!(run(&plain, &curve(42.8)), Outcome::Perfect);
            assert_eq!(run(&ucf, &curve(50.0)), Outcome::Perfect);
            assert_eq!(run(&plain, &curve(50.0)), Outcome::Wrong("Spot dodge: past the notch"));
            assert_eq!(run(&ucf, &curve(60.0)), Outcome::Wrong("Spot dodge: curved too far"));
            // Shield first and a slow tilt to the side is fine too.
            let mut slow = vec![(0.0, SHIELD, O, O)];
            slow.extend((1..=8).map(|i| (5.0 + 2.0 * f64::from(i), SHIELD, (sign * 10.0 * i as f32, 0.0), O)));
            slow.extend([(30.0, SHIELD, at(20.0), O), (32.0, SHIELD, at(43.0), O), (60.0, 0, O, O)]);
            assert_eq!(run(&ucf, &slow), Outcome::Perfect);
            // A curve that takes too long only tilts the shield.
            let lazy: Vec<Moment> = [(0.0, 0, side, O), (12.0, SHIELD, side, O)].into_iter().chain((0..9).map(|i| (30.0 + f64::from(i), SHIELD, at(18.0 + 3.0 * i as f32), O))).collect();
            assert_eq!(run(&ucf, &lazy), Outcome::Wrong("Curved too slowly, the shield only tilts"));
            let stop = [(0.0, 0, side, O), (12.0, SHIELD, side, O), (30.0, SHIELD, at(25.0), O), (90.0, 0, O, O)];
            assert_eq!(run(&ucf, &stop), Outcome::Wrong("Stopped too early, curve further down"));
            // To the side with a flick while the shield is up is a roll.
            assert_eq!(run(&ucf, &[(0.0, SHIELD, O, O), (10.0, SHIELD, side, O), (60.0, 0, O, O)]), Outcome::Wrong("Roll: hold the side before you shield"));
            // Through the middle instead of along the gate.
            let inside = [(0.0, 0, side, O), (12.0, SHIELD, side, O), (30.0, SHIELD, (sign * 30.0, -58.0), O), (90.0, 0, O, O)];
            assert_eq!(run(&ucf, &inside), Outcome::Wrong("Spot dodge: the stick left the gate"));
        }
        let straight = [(0.0, SHIELD, O, O), (10.0, SHIELD, (0.0, -80.0), O), (60.0, 0, O, O)];
        assert_eq!(run(&ucf, &straight), Outcome::Wrong("Spot dodge: start from left or right"));
    }

    #[test]
    fn specials_of_project_plus_are_told_apart() {
        let (r, l) = ((60.0, 0.0), (-60.0, 0.0));
        let reverse = [(0.0, JUMP, r, O), (10.0, SPECIAL, O, O), (13.0, SPECIAL, l, O), (40.0, 0, O, O)];
        let around = [(0.0, JUMP, r, O), (10.0, 0, l, O), (12.0, 0, O, O), (13.0, SPECIAL, O, O), (40.0, 0, O, O)];
        let bounce = [(0.0, JUMP, r, O), (10.0, 0, l, O), (12.0, SPECIAL, O, O), (14.0, SPECIAL, r, O), (40.0, 0, O, O)];
        let d = |id| find(Game::ProjectPlus, "Mario", id);
        assert!(run(&d("b-reverse"), &reverse).won());
        assert!(run(&d("turnaround-b"), &around).won());
        assert!(run(&d("wavebounce"), &bounce).won());
        assert!(!run(&d("b-reverse"), &around).won());
        assert!(!run(&d("turnaround-b"), &reverse).won());
        let slow = [(0.0, JUMP, r, O), (10.0, SPECIAL, O, O), (16.0, SPECIAL, l, O), (40.0, 0, O, O)];
        assert_eq!(run(&d("b-reverse"), &slow), Outcome::Late(2));
        assert_eq!(d("b-tech").name, "B-Tech");
    }

    #[test]
    fn rar_and_dacus() {
        let (r, l) = ((80.0, 0.0), (-80.0, 0.0));
        let rar = find(Game::ProjectPlus, "Fox", "rar");
        assert_eq!(run(&rar, &[(0.0, 0, r, O), (20.0, 0, l, O), (22.0, JUMP, l, O), (26.0, JUMP, O, r), (50.0, 0, O, O)]), Outcome::Perfect);
        let forward = run(&rar, &[(0.0, 0, r, O), (20.0, 0, l, O), (22.0, JUMP, l, O), (26.0, JUMP, O, l), (50.0, 0, O, O)]);
        assert_eq!(forward, Outcome::Wrong("That is a forward air"));
        let dacus = find(Game::ProjectPlus, "Snake", "dacus");
        let try_at = |gap: f64| run(&dacus, &[(0.0, 0, r, O), (10.0, 0, r, (0.0, -80.0)), (10.0 + gap, GRAB, (0.0, 80.0), O), (50.0, 0, O, O)]);
        assert_eq!(try_at(1.0), Outcome::Perfect);
        assert_eq!(try_at(2.0), Outcome::Perfect);
        assert_eq!(try_at(4.0), Outcome::Late(2));
        assert!(!drills(Game::Melee, "Fox", true, 3).iter().any(|d| matches!(d.id, "dacus" | "rar" | "b-reverse")), "only in Project+");
    }

    #[test]
    fn smash_64_pivots_and_drops() {
        let (r, l) = ((80.0, 0.0), (-80.0, 0.0));
        let pivot = |who: &str, frames: f64| {
            let d = find(Game::Smash64, who, "pivot");
            run_in(Game::Smash64, &d, &[(0.0, 0, r, O), (6.0, 0, l, O), (6.0 + frames, 0, O, O), (40.0, 0, O, O)])
        };
        assert!(pivot("Pikachu", 5.0).won() && pivot("Pikachu", 1.0).won());
        assert_eq!(pivot("Pikachu", 6.0), Outcome::Late(1));
        assert_eq!(pivot("Samus", 5.0), Outcome::Late(2));
        let drop = find(Game::Smash64, "Kirby", "shield-drop");
        let go = |script: &[Moment]| run_in(Game::Smash64, &drop, script);
        // Straight down works, because there is no spot dodge.
        assert_eq!(go(&[(0.0, SHIELD, O, O), (10.0, SHIELD, (0.0, -80.0), O), (60.0, 0, O, O)]), Outcome::Perfect);
        assert_eq!(go(&[(0.0, SHIELD, O, O), (10.0, SHIELD, r, O), (60.0, 0, O, O)]), Outcome::Wrong("Roll: hold the side before you shield"));
        let slow: Vec<Moment> = std::iter::once((0.0, SHIELD, O, O)).chain((1..=8).map(|i| (10.0 + f64::from(i), SHIELD, (0.0, -10.0 * i as f32), O))).collect();
        assert_eq!(go(&slow), Outcome::Wrong("Too slow, the shield only tilts"));
        // Nothing of the later games.
        for (name, _) in cast(Game::Smash64) {
            assert!(!drills(Game::Smash64, name, true, 3).iter().any(|d| matches!(d.id, "jc-grab" | "wavedash" | "rar" | "dacus")), "{name}");
        }
    }

    #[test]
    fn brawl_and_smash_4_have_their_own_windows() {
        let (r, l) = ((80.0, 0.0), (-80.0, 0.0));
        // Snake has frames 3 to 4 and a jump squat of 5.
        let dacus = find(Game::Brawl, "Snake", "dacus");
        let try_at = |gap: f64| run_in(Game::Brawl, &dacus, &[(0.0, 0, r, O), (10.0, 0, r, (0.0, -80.0)), (10.0 + gap, GRAB, (0.0, 80.0), O), (50.0, 0, O, O)]);
        let last = f64::from(squat(Game::Brawl, "Snake")) - 2.0;
        assert_eq!(try_at(1.0), Outcome::Early(1));
        assert!(try_at(last).won());
        assert_eq!(try_at(last + 1.0), Outcome::Late(1));
        // Down along the gate in 7 frames drops, in 2 frames it is a spot dodge.
        let drop = find(Game::Brawl, "Mario", "shield-drop");
        let at = |degrees: f32| (80.0 * degrees.to_radians().cos(), -80.0 * degrees.to_radians().sin());
        let curve = |frames: i32, to: f32| {
            // Slowly first and then the rest, as a hand that knows the 4 frames does it.
            let mut s = vec![(0.0, 0, r, O), (12.0, SHIELD, r, O)];
            s.extend((1..frames).map(|i| (30.0 + f64::from(i), SHIELD, at((to - 10.0) * i as f32 / (frames - 1) as f32), O)));
            s.push((30.0 + f64::from(frames), SHIELD, at(to), O));
            s.push((80.0, 0, O, O));
            run_in(Game::Brawl, &drop, &s)
        };
        // The first two of these frames are still inside the deadzone.
        assert_eq!(curve(7, 50.0), Outcome::Perfect);
        assert_eq!(curve(2, 50.0), Outcome::Wrong("Spot dodge: curve a little slower"));
        assert_eq!(curve(14, 50.0), Outcome::Wrong("Curved too slowly, the shield only tilts"));
        // A perfect pivot is one frame back, and then nothing.
        let pivot = find(Game::Smash4, "Fox", "perfect-pivot");
        let back = |frames: f64| run_in(Game::Smash4, &pivot, &[(0.0, 0, r, O), (4.0, 0, l, O), (4.0 + frames, 0, O, O), (40.0, 0, O, O)]);
        assert!(back(1.0).won());
        assert_eq!(back(2.0), Outcome::Late(1));
        let fox = find(Game::Smash4, "Mario", "fox-trot");
        let trot = |gap: f64| {
            let mut s = Vec::new();
            for i in 0..3 {
                s.extend([(gap * f64::from(i), 0, r, O), (gap * f64::from(i) + 5.0, 0, O, O)]);
            }
            s.push((90.0, 0, O, O));
            run_in(Game::Smash4, &fox, &s)
        };
        assert!(trot(16.0).won(), "{:?}", trot(16.0));
        assert_eq!(trot(14.0), Outcome::Early(1));
        assert!(drills(Game::Smash4, "Yoshi", true, 3).iter().all(|d| d.id != "shield-drop"));
    }

    #[test]
    fn ultimate_parries_on_release_and_kazuya_has_his_fist() {
        let r = (80.0, 0.0);
        let hop = find(Game::Ultimate, "Mario", "short-hop-attack");
        let same = |gap: f64| run_in(Game::Ultimate, &hop, &[(0.0, JUMP, O, O), (gap, JUMP | ATTACK, O, O), (30.0, 0, O, O)]);
        assert!(run_in(Game::Ultimate, &hop, &[(0.0, JUMP | ATTACK, O, O), (30.0, 0, O, O)]).won());
        assert!(!same(1.0).won());
        let fist = find(Game::Ultimate, "Kazuya", "ewgf");
        let (down, corner) = ((0.0, -80.0), (57.0, -57.0));
        let with = |attack: f64| {
            let mut s: Vec<Moment> = vec![(0.0, 0, r, O), (3.0, 0, O, O), (4.0, 0, down, O), (6.0, 0, corner, O), (30.0, 0, O, O)];
            let at = s.iter().rposition(|m| m.0 <= attack).unwrap();
            let stick = s[at].2;
            s.retain(|m| m.0 != attack);
            s.push((attack, ATTACK, stick, O));
            s.iter_mut().filter(|m| m.0 > attack && m.0 < 30.0).for_each(|m| m.1 = ATTACK);
            s.sort_by(|a, b| a.0.total_cmp(&b.0));
            run_in(Game::Ultimate, &fist, &s)
        };
        assert!(with(6.0).won(), "{:?}", with(6.0));
        assert!(with(5.0).won() && with(7.0).won());
        assert_eq!(with(8.0), Outcome::Wrong("Attack too late, a normal Wind God Fist"));
        assert!(cast(Game::Ultimate).iter().all(|(n, _)| drills(Game::Ultimate, n, true, 3).iter().any(|d| d.id == "ewgf") == (*n == "Kazuya")));
        // The parry comes from letting go.
        let parry = find(Game::Ultimate, "Mario", "parry");
        let Kind::React { cues, .. } = &parry.kind else { panic!() };
        assert!(cues.iter().all(|c| matches!(c.steps[0].what, What::Release(SHIELD)) && c.steps[0].max - c.steps[0].min == 4));
    }

    /// 2.5 frames between jump and grab are two or three frames for the game.
    #[test]
    fn chances_show_how_safe_a_timing_was() {
        let start = Instant::now();
        let r = (80.0, 0.0);
        let s = samples(start, &[(0.0, 0, O, O), (30.0, 0, r, O), (40.0, JUMP, r, O), (42.5, GRAB, r, O), (60.0, 0, O, O)]);
        let d = find(Game::Melee, "Fox", "jc-grab");
        let Kind::Sequence(steps) = &d.kind else { panic!() };
        let c = Clock::new(start, HZ, false);
        let all = chances(steps, &c, &s, &map(), (30, 43), start + Duration::from_secs(3), |f| in_units(Game::Melee, Scale::Full, f));
        assert_eq!(all.len(), 2, "{all:?}");
        assert!(all.iter().all(|c| (0.4..0.6).contains(&c.1)), "{all:?}");
        assert!(all.iter().any(|c| c.0 == Outcome::Good) && all.iter().any(|c| c.0 == Outcome::Late(1)), "{all:?}");
    }

    #[test]
    fn tables_are_complete() {
        assert_eq!(plus().len(), 42);
        assert!(plus().iter().all(|c| (3..=5).contains(&c.squat)));
        assert_eq!(squat(Game::ProjectPlus, "Fox"), 3);
        for (name, _) in CHARACTERS {
            let moves: Vec<&Move> = melee().iter().filter(|m| m.character == name).collect();
            for want in ["Jab 1", "Neutral Air", "Grab", "Dash grab", "Spot dodge", "Up Smash", "Dash attack"] {
                assert!(moves.iter().any(|m| m.name == want), "{name}: {want}");
            }
            assert!(moves.iter().all(|m| m.numbers.iter().all(|n| n.is_empty() || n.parse::<u32>().is_ok())), "{name}");
        }
        for (game, count) in [(Game::Melee, 26), (Game::ProjectPlus, 42), (Game::Smash64, 12), (Game::Brawl, 39), (Game::Smash4, 58), (Game::Ultimate, 89)] {
            let all = cast(game);
            assert_eq!(all.len(), count, "{game:?}");
            for (name, squat) in all {
                assert!((2..=9).contains(&squat), "{game:?} {name}: {squat}");
                let list = drills(game, name, true, 3);
                assert!(list.len() >= 2, "{game:?} {name}");
                let mut ids: Vec<_> = list.iter().map(|d| d.id).collect();
                ids.sort_unstable();
                ids.dedup();
                assert_eq!(ids.len(), list.len(), "{game:?} {name}: an id twice");
                // Every window must have room for the ideal frame.
                let sane = |steps: &[Step]| steps.iter().all(|s| s.min <= s.ideal && s.ideal <= s.max);
                for d in &list {
                    let fine = match &d.kind {
                        // The first step has no window, because nothing comes before it.
                        Kind::Sequence(steps) => sane(&steps[1..]),
                        Kind::React { lead, cues, .. } => sane(&lead[lead.len().min(1)..]) && cues.iter().all(|c| sane(&c.steps)),
                    };
                    assert!(fine, "{game:?} {name} {}", d.name);
                }
            }
        }
        let fair = melee().iter().find(|m| m.character == "Marth" && m.name == "Forward Air").unwrap();
        assert_eq!(fair.numbers, ["4", "7", "33", "30", "15", "7", "1", "26"]);
    }
}
