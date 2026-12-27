//! Practice and character data for Smash 64, Brawl, Smash 4 and Ultimate.
//!
//! The windows of Smash 64 come from its decompiled code, the others from SmashWiki. Where nobody
//! has published a number, the text of the drill says so.

use super::*;
use crate::smash::{DASH_64, FLICK_64};

/// Numbers of one character. Empty text means that there is no such number.
pub struct Fighter {
    game: &'static str,
    pub name: &'static str,
    pub squat: u8,
    /// Frames of the first dash, and of a dash after a turn.
    pub dash: &'static str,
    pub turned: &'static str,
    pub run: &'static str,
    pub full_hop: &'static str,
    pub short_hop: &'static str,
    /// The last frame of the dash attack that an up smash cancels.
    pub dacus: &'static str,
}

/// The characters of a game that has its numbers in the common table.
pub fn fighters(game: Game) -> impl Iterator<Item = &'static Fighter> {
    static ALL: OnceLock<Vec<Fighter>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let lines = include_str!("../../assets/data/smash.tsv").lines().filter(|l| !l.starts_with('#'));
        lines
            .map(|l| {
                let mut c = l.split('\t');
                let mut next = || c.next().unwrap_or("");
                let (game, name, squat) = (next(), next(), next().parse().unwrap_or(4));
                Fighter { game, name, squat, dash: next(), turned: next(), run: next(), full_hop: next(), short_hop: next(), dacus: next() }
            })
            .collect()
    });
    let key = match game {
        Game::Smash64 => "64",
        Game::Brawl => "brawl",
        Game::Smash4 => "4",
        Game::Ultimate => "ultimate",
        Game::Melee | Game::ProjectPlus => "",
    };
    all.iter().filter(move |f| f.game == key)
}

pub fn fighter(game: Game, name: &str) -> Option<&'static Fighter> {
    fighters(game).find(|f| f.name == name)
}

/// Smash 64: how long the stick may stay back in a pivot.
pub fn pivot_frames(character: &str) -> i64 {
    if matches!(character, "Samus" | "Captain Falcon") { 3 } else { 5 }
}

/// What makes each game its own, including what no controller test can judge.
pub fn lore(game: Game) -> &'static [(&'static str, &'static str)] {
    match game {
        Game::Smash64 => &[
            ("Z-cancel", "Every landing lag becomes 4 frames. From Melee on, an L-cancel only halves it."),
            ("Pivot", "The stick may stay back for up to 5 frames. Later games give you one."),
            ("Taunt cancel", "Slide off a ledge or a platform during a taunt, and the taunt ends."),
            ("No air dodge", "So there is no wavedash, and no spot dodge either."),
        ],
        Game::Brawl => &[
            ("DACUS", "A dash attack that becomes an up smash and slides far. Later games removed it."),
            ("Glide toss", "Throw an item in the first 5 frames of a roll and slide along."),
            ("Hitstun cancel", "After a hard hit, an air dodge works from frame 13 and an aerial from frame 26."),
            ("Gliding", "Pit, Meta Knight and Charizard can glide after a jump. Only Brawl has it."),
            ("Tripping", "Every dash has a small chance to end on the ground."),
        ],
        Game::Smash4 => &[
            ("Perfect pivot", "Back for one frame during a dash, then nothing. You slide while you stand."),
            ("Fox-trot", "A new dash can cancel the old one on frame 16."),
            ("Ledge trump", "Grab a ledge that somebody holds, and they fall off."),
            ("Rage", "From 35% on, your own damage makes your hits push further."),
        ],
        Game::Ultimate => &[
            ("Parry", "A perfect shield comes from letting go of the button, not from pressing it."),
            ("Short hop attack", "Jump and attack together give a short hop with an aerial, for 0.85 of the damage."),
            ("Jump squat", "3 frames for everybody. Only Kazuya has 7."),
            ("Directional air dodge", "It is back, but starts slowly, so a wavedash gains little."),
            ("Dash back", "From frame 15 on, a dash turns around without a skid."),
        ],
        Game::Melee | Game::ProjectPlus => &[],
    }
}

fn wrong(f: &Frame, allowed: Acts) -> Verdict {
    (f.down & !allowed != 0).then_some(Err("Wrong button"))
}

/// The stick reaches a dash to either side, for a game with its limit at `D` units.
fn dash_at<const D: i32>(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    let d = D as f32;
    if f.left.x.abs() >= d && (b.left.x.abs() < d || b.left.x * f.left.x < 0.0) {
        m.facing = f.left.x.signum();
        return OK;
    }
    (f.down != 0).then_some(Err("Dash first"))
}

fn back_at<const D: i32>(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    let d = D as f32;
    if f.left.x * m.facing <= -d && b.left.x * m.facing > -d {
        m.facing = -m.facing;
        return OK;
    }
    wrong(f, 0)
}

const D64: i32 = DASH_64 as i32;

fn loose(f: &Frame, _: &Frame, _: &mut Memory) -> Verdict {
    if f.left.x.abs() < DEAD {
        return OK;
    }
    wrong(f, 0)
}

/// A second dash to the same side.
fn dash_again(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    if f.left.x * m.facing >= DASH && b.left.x * m.facing < DASH {
        return OK;
    }
    if f.left.x * m.facing <= -DASH {
        return no("That was the other direction");
    }
    wrong(f, 0)
}

fn aerial(f: &Frame, b: &Frame, _: &mut Memory) -> Verdict {
    if f.down & ATTACK != 0 || f.right.magnitude() >= C && b.right.magnitude() < C {
        return OK;
    }
    wrong(f, JUMP)
}

fn any_jump(f: &Frame, b: &Frame, _: &mut Memory) -> Verdict {
    if jumps(f, b) { OK } else { wrong(f, 0) }
}

fn shield_64(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    m.platform.see_from(f, FLICK_64);
    (f.held & SHIELD != 0).then_some(Ok(()))
}

fn drop_64(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    m.platform.drop_64(f)
}

fn curve_brawl(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    m.platform.curve_brawl(f)
}

/// A flick to the side while the shield is up.
fn roll(f: &Frame, b: &Frame, _: &mut Memory) -> Verdict {
    if f.held & SHIELD == 0 {
        return no("You let go of the shield");
    }
    if f.left.x.abs() >= 56.0 && b.left.x.abs() < 56.0 {
        return OK;
    }
    if f.left.y <= -56.0 {
        return no("That is a spot dodge");
    }
    (f.down & !SHIELD != 0).then_some(Err("Thrown before the roll"))
}

fn throw(f: &Frame, b: &Frame, _: &mut Memory) -> Verdict {
    if f.down & (ATTACK | GRAB) != 0 || f.right.magnitude() >= C && b.right.magnitude() < C {
        return OK;
    }
    wrong(f, SHIELD)
}

fn fast_fall(f: &Frame, b: &Frame, _: &mut Memory) -> Verdict {
    // The C-stick does both at once.
    if f.left.y <= -TAP && b.left.y > -TAP || f.right.y <= -C {
        return OK;
    }
    None
}

fn diagonal_back(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    if f.left.x * m.facing <= -30.0 {
        return if f.left.y.abs() >= 30.0 { OK } else { no("Straight back turns you around, go diagonally") };
    }
    wrong(f, 0)
}

fn slingshot_jump(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    if f.left.x * m.facing >= DASH {
        return no("The stick went forward again");
    }
    any_jump(f, b, m)
}

fn c_side(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    if f.right.x.abs() >= C && b.right.x.abs() < C {
        m.facing = f.right.x.signum();
        return OK;
    }
    wrong(f, 0)
}

fn away(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    if f.left.x * m.facing <= -FLICK { OK } else { wrong(f, JUMP) }
}

fn forward(f: &Frame, b: &Frame, m: &mut Memory) -> Verdict {
    let on = |f: &Frame| f.left.x.abs() >= FLICK && f.left.y.abs() < FLICK;
    if on(f) && !on(b) {
        m.facing = f.left.x.signum();
        return OK;
    }
    wrong(f, 0)
}

fn down(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    if f.down & ATTACK != 0 {
        m.attack = Some(f.n);
    }
    if f.left.y <= -FLICK && f.left.x.abs() < FLICK {
        return OK;
    }
    if f.left.y <= -FLICK && f.left.x * m.facing >= FLICK {
        return no("Straight down was missing");
    }
    wrong(f, ATTACK)
}

/// The corner and the attack have to come at most one frame apart.
fn electric(f: &Frame, _: &Frame, m: &mut Memory) -> Verdict {
    if f.down & ATTACK != 0 {
        m.attack = Some(f.n);
    }
    let corner = f.left.y <= -30.0 && f.left.x * m.facing >= 30.0;
    if corner && m.corner.is_none() {
        m.corner = Some(f.n);
    }
    match (m.attack, m.corner) {
        (Some(a), Some(c)) if (a - c).abs() <= 1 => OK,
        (Some(a), Some(c)) if a > c => no("Attack too late, a normal Wind God Fist"),
        (Some(_), Some(_)) => no("Attack too early"),
        (Some(a), None) if f.n > a => no("Attack too early"),
        _ => wrong(f, ATTACK),
    }
}

fn sequence(id: &'static str, name: &'static str, about: impl Into<std::borrow::Cow<'static, str>>, steps: Vec<Step>) -> Drill {
    Drill { id, name, about: about.into(), kind: Kind::Sequence(steps.into()) }
}

const fn long(s: Step, min: i64, max: i64) -> Step {
    s.within(min, max).ideal(max)
}

/// Attacks that hit after a known number of frames. `steps` gets that number.
fn attacks(lead: Vec<Step>, delay: i64, steps: impl Fn(i64) -> Vec<Step>) -> Kind {
    let cue = |(show, hit)| Cue { show, tone: Tone::Danger, steps: steps(hit).into() };
    Kind::React { lead: lead.into(), delay, cues: [("Quick shot", 26), ("Shot", 38), ("Slow shot", 54)].map(cue).to_vec().into() }
}

pub fn drills(game: Game, character: &str) -> Vec<Drill> {
    match game {
        Game::Smash64 => smash_64(character),
        Game::Brawl => brawl(character),
        Game::Smash4 => smash_4(character),
        Game::Ultimate => ultimate(character),
        Game::Melee | Game::ProjectPlus => Vec::new(),
    }
}

fn smash_64(character: &str) -> Vec<Drill> {
    let n = i64::from(squat(Game::Smash64, character));
    let mut out = vec![Drill {
        id: "z-cancel",
        name: "Z-Cancel",
        about: "Short hop, attack, and press the shield button (Z) in the last 11 frames before you land. The landing then takes 4 frames instead \
                of 20 to 30. Only the shield button works. Your figure falls on the screen, and the bar runs out in the moment of landing. How \
                long a real fall takes depends on the character, so this drill always uses the same one."
            .into(),
        kind: Kind::React {
            lead: vec![check("Jump", any_jump), long(check("Aerial", aerial), 1, 60)].into(),
            delay: 14,
            cues: vec![Cue { show: "Landing", tone: Tone::Land, steps: vec![step("Z", What::Press(SHIELD)).within(0, 10).ideal(10)].into() }].into(),
        },
    }];
    let hold = pivot_frames(character);
    out.push(sequence(
        "pivot",
        "Pivot",
        format!(
            "Dash, flick the stick back, and let it go at once. Your character stands still and looks the other way, and every attack is ready. \
             With {character} the stick may stay back for {hold} frames, after that a dash comes out. Later games only give you one frame. The \
             time from the dash to the flick is up to you."
        ),
        vec![check("Dash", dash_at::<D64>), long(check("Stick back", back_at::<D64>), 1, 20), check("Let go", loose).within(1, hold).ideal(hold)],
    ));
    out.push(sequence(
        "short-hop",
        "Short Hop",
        "Tap a jump button and let it go within 3 frames. In Smash 64, this window is the same for every character, no matter how long the jump \
         squat is. Jumping with the stick is different: there, the height follows how far you push.",
        vec![step("Jump", What::Press(JUMP)), step("Let go", What::Release(JUMP)).within(1, 3).ideal(3)],
    ));
    if matches!(character, "Yoshi" | "Ness") {
        out.push(sequence(
            "djc",
            "Double Jump Cancel",
            format!(
                "Jump, jump again as soon as {character} leaves the ground after {n} frames, and attack at once. The attack stops the slow start of \
                 the second jump, so you land again right away. Add a Z-cancel in the real game. The windows are training values from PadVoid."
            ),
            vec![check("Jump", any_jump), check("Second jump", any_jump).within(n, n + 12).ideal(n + 3), check("Aerial", aerial).within(1, 6).ideal(3)],
        ));
    }
    out.push(sequence(
        "shield-drop",
        "Shield Drop",
        "You stand on a platform. Shield, and bring the stick down to 53 of 80 units within 3 frames. Smash 64 has no spot dodge, so straight down \
         works just as well as a curve along the gate from the left or right. Only a flick to the side is a roll. The drop even gives you one \
         invincible frame.",
        vec![check("Shield", shield_64), long(check("Stick down", drop_64), 1, 240)],
    ));
    out
}

fn power_shield() -> Drill {
    Drill {
        id: "power-shield",
        name: "Perfect Shield",
        about: "Press the shield so that the attack arrives in its first 3 frames. Then the shield takes no damage, and you can act as soon as it \
                drops. Press too early, and it is a normal shield. Something flies at you, and the ring shows where it hits."
            .into(),
        kind: attacks(Vec::new(), 0, |hit| vec![step("Shield", What::Press(SHIELD)).within(hit - 2, hit).ideal(hit)]),
    }
}

fn shield_drop() -> Drill {
    sequence(
        "shield-drop",
        "Shield Drop",
        "You stand on a platform. Hold the stick fully left or right, shield, and curve the stick down along the gate. It has to reach 0.6875 below \
         the center within 6 frames, but must not pass 0.7 in the first 4, or a spot dodge comes out. So curve a little slower than in Melee, in 5 \
         or 6 frames, or stop exactly in the narrow zone.",
        vec![check("Shield, stick left or right", at_side), long(check("Curve down the gate", curve_brawl), 1, 240)],
    )
}

fn brawl(character: &str) -> Vec<Drill> {
    let n = i64::from(squat(Game::Brawl, character));
    let last = n - 1;
    let dash = fighter(Game::Brawl, character).and_then(|f| f.dash.parse().ok()).unwrap_or(12);
    let mut out = Vec::new();
    let frames = if last == 3 { "only in frame 3".to_owned() } else { format!("in frames 3 to {last}") };
    out.push(sequence(
        "dacus",
        "DACUS",
        format!(
            "Dash attack canceled into an up smash: dash, C-stick down or attack, then stick up with attack or Z. With {character} the up smash \
             works {frames} of the dash attack. The window ends one frame before the jump squat would."
        ),
        vec![check("Dash", super::dash), long(check("Dash attack", dash_attack), 1, 90), check("Up smash", up_smash).within(2, last - 1).ideal(last - 1)],
    ));
    if character != "Yoshi" {
        out.push(sequence(
            "glide-toss",
            "Glide Toss",
            "With an item in your hand: shield, roll, and throw within 5 frames. The throw ends the roll, but you keep sliding. The later you \
             throw within the window, the further you slide. How far depends on the character.",
            vec![step("Shield", What::Press(SHIELD)), long(check("Roll", roll), 1, 90), check("Throw", throw).within(1, 5).ideal(5)],
        ));
    }
    out.push(sequence(
        "boost-grab",
        "Boost Grab",
        "Dash, dash attack, and grab at once. The grab keeps the speed of the dash attack. Brawl gives you 2 frames, after the first frame of the \
         attack. Snake gains the most from it.",
        vec![check("Dash", super::dash), long(check("Dash attack", dash_attack), 1, 90), step("Grab", What::Press(GRAB)).within(1, 2).ideal(2)],
    ));
    let cue = |show, steps: Vec<Step>| Cue { show, tone: Tone::Danger, steps: steps.into() };
    out.push(Drill {
        id: "momentum",
        name: "Momentum Cancel",
        about: "A hard hit sends you flying. In Brawl, an aerial ends the hitstun from frame 26 on. Launched up, attack and fast fall, which the \
                C-stick does in one move with a down aerial. Launched to the side, attack and then jump. Start in frame 26, not before: PadVoid \
                does not count the 10 frames in which Brawl remembers a button. The later steps are training values."
            .into(),
        kind: Kind::React {
            lead: Vec::new().into(),
            delay: 0,
            cues: vec![
                cue("Launched up", vec![check("Aerial", aerial).within(26, 40).ideal(31), check("Fast fall", fast_fall).within(0, 10).ideal(5)]),
                cue("Launched to the side", vec![check("Aerial", aerial).within(26, 40).ideal(31), check("Jump", any_jump).within(8, 60).ideal(30)]),
            ]
            .into(),
        },
    });
    out.push(power_shield());
    out.push(rar(
        character,
        n,
        dash,
        format!("In Brawl, you must be running first, so wait for the {dash} frames of the first dash."),
    ));
    out.extend(reversals(true));
    out.push(shield_drop());
    out
}

fn smash_4(character: &str) -> Vec<Drill> {
    let n = i64::from(squat(Game::Smash4, character));
    let dash: i64 = fighter(Game::Smash4, character).and_then(|f| f.dash.parse().ok()).unwrap_or(12);
    let last = (dash - 1).min(14);
    let let_go = || long(check("Let go", loose), 1, last);
    let again = || check("Dash again", dash_again).within(15, 20).ideal(16).since(1);
    let run = if dash >= 16 {
        format!("The first dash of {character} takes {dash} frames, which makes this easier.")
    } else {
        format!("The first dash of {character} takes {dash} frames, so let go of the stick before it ends, or a run begins.")
    };
    let mut out = vec![
        sequence(
            "perfect-pivot",
            "Perfect Pivot",
            "Dash, then flick the stick back for exactly one frame, and let it go. You turn around, stand, and keep sliding, so every attack is \
             ready while you move. The flick has to come in the first frames of the dash, where a dash dance is possible.",
            vec![check("Dash", super::dash), check("Stick back", back_at::<64>).within(1, 5).ideal(5), check("Let go", loose).within(1, 1)],
        ),
        sequence(
            "fox-trot",
            "Fox-Trot",
            format!("Dash, let go, and dash again. A new dash can start on frame 16 of the old one, if you are not running yet. {run} Three dashes make one round."),
            vec![check("Dash", super::dash), let_go(), again(), let_go(), again()],
        ),
        sequence(
            "extended-dash-dance",
            "Extended Dash Dance",
            format!(
                "Dash, let go, dash again on frame 16, and flick back at once. The new dash opens the window for turning around once more, so you \
                 change direction without the slow turn. {run}"
            ),
            vec![check("Dash", super::dash), let_go(), again(), check("Stick back", back_at::<64>).within(1, 5).ideal(5)],
        ),
        power_shield(),
        sequence(
            "ditcit",
            "DITCIT",
            format!(
                "Dash item throw canceled into an item throw: with an item in your hand, dash, throw, and throw again with an up smash input, C-stick \
                 up or stick up with attack. You slide far with the throw. With {character} the window is {} frames, one less than the jump squat.",
                n - 1
            ),
            vec![check("Dash", super::dash), long(check("Dash throw", throw), 1, 90), check("Up smash throw", up_smash).within(1, n - 1).ideal(n - 1)],
        ),
        rar(character, n, 5, "In Smash 4, it works at any time after the first 5 frames of the dash.".into()),
    ];
    out.extend(reversals(true));
    // Yoshi's shield does not let him.
    if character != "Yoshi" {
        out.push(shield_drop());
    }
    out
}

fn ultimate(character: &str) -> Vec<Drill> {
    let n = i64::from(squat(Game::Ultimate, character));
    let mut out = Vec::new();
    if character == "Kazuya" {
        out.push(sequence(
            "ewgf",
            "Electric Wind God Fist",
            "Forward, down, and down-forward together with attack. If the attack comes in the same frame as the corner, or one frame before or \
             after it, the fist is electric. Everything has to happen within 12 frames. Tap the button, because holding it gives another move.",
            vec![check("Forward", forward), check("Down", down).within(1, 9).ideal(5), check("Corner and attack", electric).within(2, 11).ideal(11).since(1)],
        ));
    }
    out.push(Drill {
        id: "parry",
        name: "Parry",
        about: "Hold the shield and let it go right before the attack hits. The perfect shield lives in the first 5 frames after you release the \
                button. The shield has to be up for at least 3 frames before that. Too early, and you are hit. Too late, and it is a normal block."
            .into(),
        kind: attacks(vec![step("Shield", What::Press(SHIELD))], 24, |hit| {
            vec![step("Let go", What::Release(SHIELD)).within(hit - 4, hit).ideal(hit)]
        }),
    });
    let jump_word = format!("{n} frames");
    out.push(sequence(
        "short-hop",
        "Short Hop",
        format!(
            "Tap jump and let it go before {character} leaves the ground, within {jump_word}. That is short, so the game also gives you a short hop \
             if you press two jump buttons at the same time."
        ),
        vec![step("Jump", What::Press(JUMP)), step("Let go", What::Release(JUMP)).within(1, n).ideal(n)],
    ));
    out.push(sequence(
        "short-hop-attack",
        "Short Hop Attack",
        "Jump and attack in the same frame. The game turns that into a short hop with an aerial, which hits for 0.85 of the damage. For full damage, \
         do both separately. PadVoid only accepts the very same frame, so your fingers learn to land together.",
        vec![step("Jump and attack", What::OneOf(JUMP | ATTACK)), step("", What::Hold(&[1, 2, 3, 4, 5, 6, 7, 8, 9], JUMP | ATTACK)).within(0, 0)],
    ));
    out.push(sequence(
        "attack-cancel",
        "Attack Cancel",
        "C-stick to the side for a tilt, jump within 2 frames, and hold the stick the other way. The tilt never comes out, but you get a back aerial \
         from a stand. The C-stick has to be set to tilt attacks. After a jab, there is only 1 frame.",
        vec![check("C-stick to the side", c_side), check("Jump", any_jump).within(1, 2).ideal(2), check("Stick to the other side", away).within(0, 3).ideal(3)],
    ));
    out.push(sequence(
        "slingshot",
        "Slingshot",
        "Dash, flick the stick diagonally back, up or down, let it go, and jump. You fly forward at full speed and look back, ready for a back \
         aerial. If you keep holding the diagonal, you drift back instead. Nobody has published a window, so these are training values from PadVoid.",
        vec![
            check("Dash", super::dash),
            check("Stick diagonally back", diagonal_back).within(1, 14).ideal(14),
            check("Let go", loose).within(1, 6).ideal(3),
            check("Jump", slingshot_jump).within(0, 6).ideal(3),
        ],
    ));
    out.push(sequence(
        "boost-grab",
        "Boost Grab",
        "Dash, dash attack, and grab at once. The grab keeps the speed of the dash attack. Ultimate gives you 3 frames, after the first frame of \
         the attack.",
        vec![check("Dash", super::dash), long(check("Dash attack", dash_attack), 1, 90), step("Grab", What::Press(GRAB)).within(1, 3).ideal(3)],
    ));
    out.push(rar(character, n, 1, "In Ultimate, it works during nearly the whole first dash.".into()));
    out.extend(reversals(false));
    out
}
