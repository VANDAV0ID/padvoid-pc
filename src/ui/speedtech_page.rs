//! The Speedrunning Tech page: play the tricks of a few games, and see every one in frames.

use super::runner::Runner;
use super::smash_tab::{button_menu, sources};
use super::theme::*;
use super::words::{Label, RichText, tr};
use crate::frames::Clock;
use crate::layouts::Pad;
use crate::metrics::Live;
use crate::model::{DeviceInfo, Stick};
use crate::speedtech::kart::{self, Drift, Sparks};
use crate::speedtech::lego::{self, Leg, Saga};
use crate::speedtech::mario::{self, Mario};
use crate::speedtech::zelda::{self, Zelda, Zone};
use crate::speedtech::{Game, Grade, KartGame, Log, Place, Settings, tilt};
use eframe::egui::*;
use std::time::{Duration, Instant};

/// The controller that plays.
pub struct Player<'a> {
    pub info: &'a DeviceInfo,
    pub live: &'a Live,
    pub pad: &'a Pad,
}

/// What the simulations depend on. A change starts them again.
type Setup = (Game, Place, bool, KartGame, bool, String);

pub struct SpeedtechPage {
    mario: Mario,
    zelda: Zelda,
    drift: Drift,
    saga: Saga,
    setup: Option<Setup>,
    clock: Option<Clock>,
    runner: Runner,
    drawn: Instant,
    /// The horizontal position in the last picture.
    was: f32,
    /// The stick in the last frame of the game, and in the frames before it.
    stick: Stick,
    trail: std::collections::VecDeque<Stick>,
}

impl Default for SpeedtechPage {
    fn default() -> Self {
        Self {
            mario: Mario::default(),
            zelda: Zelda::default(),
            drift: Drift::default(),
            saga: Saga::default(),
            setup: None,
            clock: None,
            runner: Runner::default(),
            drawn: Instant::now(),
            was: 0.0,
            stick: Stick::default(),
            trail: Default::default(),
        }
    }
}

/// A game that can be opened from the command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Mario64(Place),
    Ocarina,
    Kart(KartGame),
    Lego,
}

impl Choice {
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "mario64" => Choice::Mario64(Place::Stairs),
            "speedkick" => Choice::Mario64(Place::Kick),
            "wall-kick" => Choice::Mario64(Place::Walls),
            "side-flip" => Choice::Mario64(Place::Flip),
            "free-run" => Choice::Mario64(Place::Track),
            "ocarina" => Choice::Ocarina,
            "kart" => Choice::Kart(KartGame::Wii),
            "kart-world" => Choice::Kart(KartGame::World),
            "lego" => Choice::Lego,
            _ => return None,
        })
    }

    pub fn apply(self, s: &mut Settings) {
        match self {
            Choice::Mario64(p) => (s.game, s.place) = (Game::Mario64, p),
            Choice::Ocarina => s.game = Game::Ocarina,
            Choice::Kart(k) => (s.game, s.kart) = (Game::Kart, k),
            Choice::Lego => s.game = Game::Lego,
        }
    }
}

/// Name and instructions of a trick.
type Trick = (&'static str, &'static str);

const STAIRS: [Trick; 1] =
    [("BLJ", "The backwards long jump. Run a little, then Z and A. Pull the stick back in the air, keep Z down and mash A. Every jump multiplies the speed by 1.5, and nothing limits it backwards.")];

const KICK: [Trick; 1] =
    [("Speedkick", "A kick from a full run, without the slide of a dive. Jump and keep A down. After the landing, get back to full speed, ease the stick to two thirds or less and press B.")];

const WALLS: [Trick; 1] =
    [("Wall kick", "Fly into the wall and press A on the very next frame. That keeps your speed. In the four frames after it, the kick still comes, but starts over at 24.")];

const FLIP: [Trick; 1] =
    [("Side flip", "Run, flick the stick to the other side and press A one frame later. It goes higher than a double jump and needs no landing before it.")];

const FREE: [Trick; 6] = [
    ("Long jump", "Z, then A at least one frame later. It multiplies the speed by 1.5, up to 48."),
    ("Slide kick", "Z, then B at least one frame later."),
    ("Dive and rollout", "B at full speed. Then A or B on the first frame on the floor, because the slide costs speed and raises dust."),
    ("Double jump", "A on one of the first three frames after landing. The first one keeps the most speed."),
    ("Triple jump", "The same after a double jump, with a speed above 20."),
    ("Side flip", "Flick the stick back in a run and press A one frame later."),
];

/// Which charge the games of the series give, as far as somebody has published it.
const SERIES: [[&str; 3]; 5] = [
    ["Mario Kart Wii", "5 or 2", "270, 570"],
    ["Mario Kart 7", "2 to 6, by the tilt", "220, 460"],
    ["Mario Kart 8", "5 or 2", "270, 570"],
    ["Mario Kart 8 Deluxe", "up to 5", "by vehicle"],
    ["Mario Kart World", "not published", "same for all"],
];

const WII_FACTS: [&str; 4] = [
    "Mario Kart Wii reads the stick in seven steps to each side. From the third step towards the inside on, a drift charges with 5 per frame, below that with 2. The blue mini-turbo needs more than 270, so 55 frames at best and 136 at worst. The orange one of karts needs another 300, so 115 frames in all. Bikes have only the blue one.",
    "That is why the soft drift pays off: step 3 charges as fast as full tilt, but turns with only 77% of its strength, so the line is wider. In a wide curve, you stay near the ideal line without letting go. In a tight one, full tilt is right, because it costs no charge.",
    "According to the Super Mario Wiki, the first blue and orange sparks already fly at 148 and 448, before the boost is ready at 270 and 570. How long it lasts depends on a hidden value of the vehicle, and the orange one lasts three times as long. All of this needs manual drift.",
    "PadVoid starts to count three frames after the button, the shortest time that the game allows. In the game, the charge begins when you land from the hop. More than five frames in the air stop the charge, and the brake cancels the boost.",
];

const WORLD_FACTS: [&str; 3] = [
    "Nobody has published the numbers of Mario Kart World. Known is that the limits are the same for all characters and vehicles, that there are three levels of sparks, and that the third one needs Smart Steering to be off. The automatic drift of earlier games is gone.",
    "Players found that the best angle is just beyond a diagonal, as in Mario Kart 8 Deluxe. So PadVoid judges only the tilt here. The line at 0.73 is an estimate, and you can move it. An untested theory puts it at 45 degrees, which is 0.71.",
    "For comparison, the tutorial of Mario Kart 8 Deluxe names boosts of about 0.6, 1.7 and 2.6 seconds for its three levels. They depend on the vehicle there.",
];

/// What each step towards the inside does in Mario Kart Wii.
fn step_table() -> Vec<Vec<String>> {
    let turn = |s: i32| (kart::turn(s as f32 / kart::LEVELS) * 100.0).round();
    [(-7, -1), (0, 2), (3, 3), (4, 6), (7, 7)]
        .into_iter()
        .map(|(a, b)| {
            let fast = a as f32 / kart::LEVELS > kart::LIMIT;
            let (blue, orange) = kart::charge(fast);
            let span = |x: String, y: String| if a == b { x } else { format!("{x} to {y}") };
            vec![span(a.to_string(), b.to_string()), kart::RATES[usize::from(fast)].to_string(), blue.to_string(), orange.to_string(), format!("{}%", span(turn(a).to_string(), turn(b).to_string()))]
        })
        .collect()
}

fn mario_tricks(place: Place) -> &'static [Trick] {
    match place {
        Place::Stairs => &STAIRS,
        Place::Kick => &KICK,
        Place::Walls => &WALLS,
        Place::Flip => &FLIP,
        Place::Track => &FREE,
    }
}

/// What the source code says about a trick.
fn mario_facts(place: Place) -> &'static [&'static str] {
    match place {
        Place::Stairs => &[
            "Something has to catch Mario at once after every jump, or the flight takes the speed away again: stairs, a rising elevator, a very steep slope or a low ceiling. The landing accepts A for five frames, but only while Z is down. A has to come up in between, so 15 presses per second are the most that count and 6 the least. Pausing in every second frame doubles the most to 30. The Shindou version sets the speed to 0 on landing, so it does not work there.",
            "These stairs are made up, with steps 30 high and 20 deep, so that a chain grows from every landing. On flatter ones, the first jumps stay in the air longer. Walls, corners and the camera are missing here.",
        ],
        Place::Kick => &[
            "B looks at two things. With a speed of 29 or more and the stick beyond 48 of 64, it is always a dive. Otherwise it is a punch, and a punch turns into a kick if A is already down. A has to stay down from an earlier jump, because a new press would only jump.",
            "The kick keeps the whole speed. What gets lost is lost before it: a stick at 48 asks for a speed of only 18, so you lose 1 in every frame until B comes.",
        ],
        Place::Walls => &[
            "Mario has to hit the wall with a speed above 16. The code means to accept A for two frames then, but a missing return runs both of them at once, so only one is left. After that, he bounces off, and A still works for four frames.",
            "Every wall kick goes up equally fast, with 62. So the first frame is about speed, not about height. If you let go of A early, the kick stays lower.",
        ],
        Place::Flip => &[
            "Mario turns around when he has a speed of 16 or more and the stick points more than 100 degrees away from where he looks. The turn begins in one frame and takes A from the next one on. A in the same frame as the stick is only a normal jump.",
            "The turn costs 4 speed per frame, but a side flip always starts with 8 forwards and 62 upwards, so waiting costs only time. It gets 512 units high, a jump from a full run 338. How long the end of the turn lasts is not in the source code. PadVoid assumes 10 frames.",
        ],
        Place::Track => &["The figure here moves by the rules of the game on a flat line. Slopes, corners and the camera are missing."],
    }
}

const ZELDA: [Trick; 3] = [
    ("ESS position", "Tilt the stick only a little and hold it. Link turns or keeps his speed without walking. Half a second counts as a success."),
    ("HESS double chu", "Hold target, press shield, and press the item exactly one frame later. One frame is 50 ms here."),
    ("Extended superslide", "In a superslide, tilt to the ESS position, let go of target and shield, and hold target again when Link starts to turn."),
];

const WII: [Trick; 2] = [
    ("Soft drift", "Hold the drift with as little tilt as still charges at full rate. That gives the widest line."),
    ("Mini-turbo", "Let go of the drift right after the sparks change. Every frame longer is a frame without the boost."),
];

const WORLD: [Trick; 1] = [("Soft drift", "Hold the stick just beyond the line. Less tilt charges slowly, more tilt only makes the turn tighter.")];

const SAGA: [Trick; 5] = [
    ("Buffered jump", "Press jump in the air and keep it down. The next jump then comes on the first frame after landing."),
    ("Chain jump", "Jump again within 12 frames after landing. The second jump is stronger."),
    ("Double jump", "Works until just after the highest point of the first jump."),
    ("Lunge", "Attack during a single jump."),
    ("Slam", "Attack during a double jump. The landing after it can last 45 frames, so only use it where that costs nothing."),
];

const FACTS: [(&str, &str); 4] = [
    ("Triple jump by switching", "Double jump as General Grievous, switch to a Jedi and switch back at once. Runners skip a fight with Darth Maul with it."),
    ("Fast Force", "This power brick from Through the Jundland Wastes allows triple jumps, but costs time to get."),
    ("Dark Side and Force Grapple Leap", "With these bricks, many minikits that need Free Play can be collected in the story."),
    ("Studs", "The multipliers multiply each other: 2, 4, 6, 8 and 10 together give 3840. With all of them, there is no need to break things for studs."),
];

impl SpeedtechPage {
    fn log(&mut self, s: &Settings) -> &mut Log {
        match s.game {
            Game::Mario64 => &mut self.mario.log,
            Game::Ocarina => &mut self.zelda.log,
            Game::Kart => &mut self.drift.log,
            Game::Lego => &mut self.saga.log,
        }
    }

    /// Hands everything that has happened since the last picture to the simulation.
    fn update(&mut self, s: &mut Settings, x: &Player, now: Instant) {
        let setup = (s.game, s.place, s.long_stairs, s.kart, s.bike, x.info.key.clone());
        if self.setup.as_ref() != Some(&setup) {
            self.mario = Mario::new(s.place, if s.long_stairs { mario::MANY_STEPS } else { mario::STEPS });
            self.zelda = Zelda::default();
            self.drift = Drift::new(s.kart, s.bike);
            self.saga = Saga::default();
            (self.setup, self.clock, self.was) = (Some(setup), None, 0.0);
        }
        // After a visit to another page, the time in between is of no interest.
        if now.saturating_duration_since(self.drawn) > Duration::from_millis(500) {
            self.clock = None;
        }
        let clock = self.clock.get_or_insert_with(|| Clock::new(now, s.game.hz(), false));
        let demo = x.info.key.starts_with("demo:");
        for f in clock.run(now, &x.live.samples, &s.map()) {
            let f = if demo {
                match s.game {
                    Game::Mario64 => self.mario.act_out(),
                    Game::Ocarina => self.zelda.act_out(s.range),
                    Game::Kart => self.drift.act_out(s.world),
                    Game::Lego => self.saga.act_out(),
                }
            } else {
                f
            };
            self.stick = tilt(&f);
            crate::speedtech::keep(&mut self.trail, self.stick, 40);
            match s.game {
                Game::Mario64 => self.mario.frame(&f, s.range),
                Game::Ocarina => self.zelda.frame(&f, s.range),
                Game::Kart => self.drift.frame(&f, s.world),
                Game::Lego => self.saga.frame(&f),
            }
        }
        for (trick, grade) in self.log(s).take() {
            s.best.entry(key(s.game, trick)).or_default().add(grade);
        }
    }

    /// Plays the demo for a while, so that a test sees all results.
    #[cfg(test)]
    pub fn rehearse(&mut self, s: &mut Settings, x: &Player) {
        self.update(s, x, Instant::now());
        for _ in 0..1500 {
            match s.game {
                Game::Mario64 => { let f = self.mario.act_out(); self.mario.frame(&f, s.range) }
                Game::Ocarina => { let f = self.zelda.act_out(s.range); self.zelda.frame(&f, s.range) }
                Game::Kart => { let f = self.drift.act_out(s.world); self.drift.frame(&f, s.world) }
                Game::Lego => { let f = self.saga.act_out(); self.saga.frame(&f) }
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, s: &mut Settings, x: Option<&Player>) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Speedrunning Tech").font(semibold(25.0)));
            if let Some(x) = x {
                ui.add_space(8.0);
                chip(ui, &x.info.name, false);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (game, name) in Game::ALL {
                if choice(ui, s.game == game, name, 118.0) {
                    s.game = game;
                }
            }
        });
        ui.add_space(2.0);
        if let Some(x) = x {
            self.update(s, x, Instant::now());
        }
        ScrollArea::vertical().id_salt(("speedtech", s.game as u8)).auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            if x.is_none() {
                section(ui, "No controller", |ui| {
                    muted(ui, "Connect a controller to play the tricks here. PadVoid then shows every attempt in frames of the game.");
                });
            }
            match s.game {
                Game::Mario64 => self.mario64(ui, s, x),
                Game::Ocarina => self.ocarina(ui, s, x),
                Game::Kart => self.karts(ui, s, x),
                Game::Lego => self.bricks(ui, s, x),
            }
            ui.add_space(18.0);
        });
        self.drawn = Instant::now();
    }

    // ---------------------------------------------------------------- Super Mario 64

    fn mario64(&mut self, ui: &mut Ui, s: &mut Settings, x: Option<&Player>) {
        let w = ui.available_width();
        let half = ((w - GAP) / 2.0).floor();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (place, name) in Place::ALL {
                if choice(ui, s.place == place, name, 104.0) {
                    s.place = place;
                }
            }
        });
        if let Some(x) = x {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                menus(ui, x, ["A", "B", "Z"].into_iter().zip(&mut s.mario));
                if s.place == Place::Stairs {
                    ui.add_space(6.0);
                    for (long, name) in [(false, "60 steps"), (true, "1000 steps")] {
                        if choice(ui, s.long_stairs == long, name, 84.0) {
                            s.long_stairs = long;
                        }
                    }
                }
            });
            self.scene(ui, vec2(w, 282.0));
            guide(ui, Mario::guide(s.place), self.mario.next());
            self.lanes(ui, vec2(w, 126.0));
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                if s.place == Place::Stairs {
                    card(ui, vec2(half, 284.0), "Every landing", |ui| self.landings(ui));
                } else {
                    card(ui, vec2(half, 284.0), "Your last attempt in frames", |ui| self.shot(ui));
                }
                card(ui, vec2(w - half - GAP, 284.0), "The stick in Super Mario 64", |ui| self.stick64(ui, s));
            });
        }
        tricks(ui, s, mario_tricks(s.place), x.map(|_| &self.mario.log));
        section(ui, "What is known", |ui| {
            for (i, text) in mario_facts(s.place).iter().enumerate() {
                if i > 0 {
                    ui.add_space(4.0);
                }
                muted(ui, text);
            }
        });
        sources(ui, &[("Decompiled source code", "https://github.com/n64decomp/sm64"), ("Speed Demos Archive", "https://kb.speeddemosarchive.com/Super_Mario_64")]);
    }

    /// The figure in its place, with the numbers of the moment on the left.
    fn scene(&mut self, ui: &mut Ui, size: Vec2) {
        let k = pal();
        let (r, all) = stage(ui, size);
        let m = &self.mario;
        let world = r.with_min_x(r.left() + 216.0);
        let p = all.with_clip_rect(world.shrink2(vec2(0.0, 1.5)).intersect(all.clip_rect()));
        // Units of the game to points. Mario is 160 units high.
        let unit = (r.height() - 44.0) / if m.place == Place::Flip { 680.0 } else { 520.0 };
        let h = 160.0 * unit * 1.15;
        let (door, top) = m.top();
        let stairs = m.place == Place::Stairs;
        let x = if stairs { m.x.max(door) } else { m.x };
        // The camera. It rises with the figure, so that high jumps stay in view.
        let up = if stairs { (m.y.min(top + 500.0) * unit - 84.0).max(0.0) } else { (m.y * unit + h * 1.30 - (r.height() - 34.0)).max(0.0) };
        let floor = r.bottom() - 34.0 + up;
        let origin = match m.place {
            Place::Walls => world.center().x - mario::SHAFT * unit / 2.0,
            Place::Flip => {
                // The ledge stands still, unless somebody runs very far away from it.
                let edge = if m.side < 0.0 { world.left() + world.width() * 0.30 } else { world.right() - world.width() * 0.30 };
                let far = (-x * m.side * unit - world.width() * 0.62).max(0.0);
                edge + far * m.side
            }
            Place::Stairs => world.left() + world.width() * 0.60 - x * unit,
            _ => world.center().x - x * unit,
        };
        let sx = |v: f32| origin + v * unit;
        let sy = |v: f32| floor - v * unit;
        let (stone, edge) = (mix(k.card, k.line, 0.35), Stroke::new(1.5, k.rim));
        let round = CornerRadius { se: k.radius, ..Default::default() };
        let block = |a: Pos2, b: Pos2| Rect::from_two_pos(a, b).intersect(world.shrink(1.0));
        if !stairs {
            for i in 1..40 {
                let y = sy(i as f32 * 200.0);
                if y < world.top() + 14.0 {
                    break;
                }
                if y < world.bottom() {
                    p.hline(world.x_range(), y, Stroke::new(1.0, mix(k.card, k.line, 0.45)));
                    let at = if m.place == Place::Walls { sx(mario::SHAFT) + h * 0.22 - 8.0 } else { world.right() - 12.0 };
                    p.text(pos2(at, y - 1.0), Align2::RIGHT_BOTTOM, (i * 200).to_string(), regular(11.0), k.muted);
                }
            }
        }
        if floor < world.bottom() {
            p.rect_filled(block(pos2(world.left(), floor), world.max), round, stone);
        }
        if matches!(m.place, Place::Kick | Place::Track) || stairs && x > -300.0 {
            let step = 200.0 * unit;
            let from = world.left() + (origin - world.left()).rem_euclid(step) - step;
            for i in 0..(world.width() / step) as i32 + 3 {
                let x = from + i as f32 * step;
                p.line_segment([pos2(x, floor), pos2(x - 14.0, r.bottom())], Stroke::new(1.0, k.line));
            }
        }
        p.hline(world.x_range(), floor, edge);
        match m.place {
            Place::Walls => {
                for (x, side) in [(sx(0.0) - h * 0.22, -1.0), (sx(mario::SHAFT) + h * 0.22, 1.0)] {
                    let round = if side < 0.0 { CornerRadius::ZERO } else { CornerRadius { ne: k.radius, se: k.radius, ..Default::default() } };
                    p.rect_filled(block(pos2(x, r.top()), pos2(if side < 0.0 { r.left() } else { r.right() }, r.bottom())), round, stone);
                    p.vline(x, r.top()..=floor.min(r.bottom()), edge);
                }
            }
            Place::Stairs => {
                let fill = mix(k.card, k.line, 0.50);
                // Only the steps in the picture.
                let first = ((origin - world.right()) / unit / mario::DEEP).floor().max(0.0) as u32;
                let last = (((origin - world.left()) / unit / mario::DEEP).ceil().max(0.0) as u32).min(m.steps);
                for i in first..last {
                    let (right, left) = (sx(-(i as f32) * mario::DEEP), sx(-(i as f32 + 1.0) * mario::DEEP));
                    let (low, high) = (sy(i as f32 * mario::HIGH), sy((i as f32 + 1.0) * mario::HIGH));
                    if high < world.bottom() {
                        p.rect_filled(block(pos2(right, high), pos2(left, world.bottom())), 0, fill);
                        p.line_segment([pos2(right, low), pos2(right, high)], Stroke::new(1.2, k.rim));
                        p.line_segment([pos2(right, high), pos2(left, high)], Stroke::new(1.2, k.rim));
                    }
                }
                // The hall at the top, with the door that has to be reached.
                let (hall, y) = (sx(-(m.steps as f32) * mario::DEEP), sy(top));
                if hall > world.left() {
                    p.rect_filled(block(pos2(hall, y), pos2(world.left(), world.bottom())), 0, fill);
                    p.line_segment([pos2(hall, y), pos2(world.left(), y)], Stroke::new(1.2, k.rim));
                    let (c, wide, high) = (sx(door), 62.0 * unit, 230.0 * unit);
                    let arch: Vec<Pos2> = (0..=16)
                        .map(|i| i as f32 / 16.0 * std::f32::consts::PI)
                        .map(|a| pos2(c + a.cos() * wide, y - high + wide - a.sin() * wide))
                        .chain([pos2(c - wide, y), pos2(c + wide, y)])
                        .collect();
                    p.add(Shape::convex_polygon(arch, if m.rests() { k.accent } else { k.accent_dim }, Stroke::new(2.0, if m.rests() { k.accent_hi } else { k.accent })));
                    p.circle_filled(pos2(c + wide * 0.55, y - high * 0.42), 2.5, k.text);
                }
                for i in (first..last).map(|i| i + 1).filter(|i| i % 10 == 0) {
                    let at = pos2(sx(-(i as f32 - 0.5) * mario::DEEP) - 8.0, sy(i as f32 * mario::HIGH) + 20.0);
                    p.text(at, Align2::CENTER_TOP, i.to_string(), semibold(12.0), k.muted);
                }
            }
            Place::Flip => {
                let (x, y) = (sx(0.0), sy(mario::LEDGE));
                let end = if m.side < 0.0 { world.left() } else { world.right() };
                p.rect_filled(block(pos2(x, y), pos2(end, world.bottom())), if m.side > 0.0 { round } else { CornerRadius::ZERO }, mix(k.card, k.line, 0.50));
                p.vline(x, y..=floor.min(r.bottom()), edge);
                p.hline(Rangef::new(x.min(end), x.max(end)), y, edge);
                let pole = x + m.side * 74.0;
                let color = if m.rests() { k.accent_hi } else { k.accent };
                p.vline(pole, y - 46.0..=y, Stroke::new(2.0, k.muted));
                p.add(Shape::convex_polygon(vec![pos2(pole, y - 46.0), pos2(pole + m.side * 24.0, y - 38.0), pos2(pole, y - 30.0)], color, Stroke::NONE));
            }
            _ => {}
        }
        // Faster than a run, the air shows it.
        let v = m.speed.abs();
        if v > 40.0 && m.place != Place::Walls && !m.rests() {
            let n = ((v / 40.0).ln() * 7.0).clamp(2.0, 26.0) as i32;
            for i in 0..n {
                let y = world.top() + 12.0 + ((i * 73 % 97) as f32 / 97.0) * (world.height() - 60.0);
                let x = world.left() + ((i * 131) as f32 + m.x.rem_euclid(1000.0) * 1.7).rem_euclid(world.width());
                p.hline(x..=x + 26.0 + v.min(400.0) * 0.10, y, Stroke::new(1.0, k.accent_hi.gamma_multiply(0.45)));
            }
        }
        let dt = Instant::now().saturating_duration_since(self.drawn).as_secs_f32().min(0.1);
        let way = (m.x - self.was).abs().min(200.0) / 160.0;
        self.was = m.x;
        if !(stairs && m.rests()) {
            let base = m.floor(m.x);
            let look = self.runner.mario(m.act, m.age as f32, m.rise, m.speed.abs(), way);
            self.runner.draw(&p, pos2(sx(x), sy(base)), h, m.facing, look, k.accent, dt, (m.y - base) * unit);
        }
        // The numbers of the moment.
        all.vline(world.left(), r.y_range().shrink(1.0), Stroke::new(1.0, k.line));
        let (left, room) = (r.left() + 18.0, 216.0 - 34.0);
        let mut y = r.top() + 13.0;
        let mut line = |label: &str, value: String, big: f32| {
            all.text(pos2(left, y), Align2::LEFT_TOP, tr(label), regular(12.5), k.muted);
            let g = all.layout_no_wrap(tr(&value), semibold(big), k.text);
            let g = if g.size().x > room { all.layout_no_wrap(tr(value), semibold(big * room / g.size().x), k.text) } else { g };
            all.galley(pos2(left, y + 15.0), g, k.text);
            y += big + 25.0;
        };
        line("Speed", if v < 10_000.0 { format!("{:.1}", m.speed) } else { format!("{:.0}", m.speed) }, 23.0);
        line("Now", m.act.name().to_owned(), 15.5);
        match (m.place, m.door) {
            (Place::Stairs, Some(d)) => line("Last time at the door", format!("{:.0}, {:.1} s", d.speed, d.frames as f32 / 30.0), 15.5),
            (Place::Stairs, None) => line("Jumps in a row", m.chain.count.to_string(), 15.5),
            (Place::Walls, _) => line("Highest climb", format!("{:.0}", m.high), 15.5),
            (Place::Flip, _) => line("Ledges reached", m.ledges.to_string(), 15.5),
            _ => {}
        }
        if let Some(t) = m.log.tries.front() {
            let color = [k.accent_hi, k.text, k.muted][t.grade as usize];
            let name = all.text(pos2(left, y + 3.0), Align2::LEFT_TOP, tr(t.trick), semibold(14.5), color);
            // Long sentences of other languages get smaller letters.
            let space = r.bottom() - 10.0 - name.bottom();
            let g = [12.5, 11.5, 10.5, 9.5].map(|size| all.layout(tr(&t.text), regular(size), k.muted, room));
            let fits = g.iter().position(|g| g.size().y <= space).unwrap_or(3);
            all.galley(pos2(left, name.bottom() + 2.0), g[fits].clone(), k.muted);
        }
    }

    /// The buttons of the last frames, with the frames in which a trick can go on.
    fn lanes(&mut self, ui: &mut Ui, size: Vec2) {
        let k = pal();
        let (r, p) = stage(ui, size);
        let m = &self.mario;
        let r = r.shrink2(vec2(14.0, 10.0));
        let n = 75;
        let area = Rect::from_min_max(pos2(r.left() + 40.0, r.top()), pos2(r.right(), r.bottom() - 18.0));
        let (w, h) = (area.width() / n as f32, area.height() / 4.0);
        let shift = n - m.cells.len();
        for (i, c) in m.cells.iter().enumerate() {
            let x = area.left() + (shift + i) as f32 * w;
            if c.open > 0 {
                let color = if c.open == 1 { k.accent } else { k.accent_dim };
                p.rect_filled(Rect::from_min_max(pos2(x, area.top()), pos2(x + w, area.bottom())), 0, color.gamma_multiply(if c.open == 1 { 0.55 } else { 0.5 }));
            }
            for (j, act) in [mario::A, mario::B, mario::Z].into_iter().enumerate() {
                if c.held & act != 0 {
                    let cell = Rect::from_min_size(pos2(x + 0.5, area.top() + j as f32 * h + 3.0), vec2(w - 1.0, h - 6.0));
                    p.rect_filled(cell, 2, if c.down & act != 0 { k.accent_hi } else { k.pressed });
                }
            }
            let y = area.bottom() - 2.0 - c.mag / mario::FULL * (h - 5.0);
            p.hline(x..=x + w, y, Stroke::new(2.0, if c.mag > mario::KICK { k.accent_hi } else { k.muted }));
        }
        for (j, name) in ["A", "B", "Z", "Stick"].into_iter().enumerate() {
            let y = area.top() + (j as f32 + 0.5) * h;
            p.text(pos2(r.left(), y), Align2::LEFT_CENTER, tr(name), regular(12.0), k.muted);
            p.hline(area.x_range(), area.top() + (j + 1) as f32 * h, Stroke::new(1.0, mix(k.bg, k.line, 0.7)));
        }
        let y = r.bottom() - 5.0;
        let mut x = area.left();
        for (color, text) in [(k.accent.gamma_multiply(0.55), "The first frame that works"), (k.accent_dim, "Later frames that work")] {
            p.rect_filled(Rect::from_center_size(pos2(x + 5.0, y), vec2(10.0, 10.0)), 2, color);
            let t = p.text(pos2(x + 15.0, y), Align2::LEFT_CENTER, tr(text), regular(11.5), k.muted);
            x = t.right() + 18.0;
        }
        p.text(pos2(area.right(), y), Align2::RIGHT_CENTER, tr("One cell is one frame of 33 ms"), regular(11.5), k.muted);
    }

    /// The frame in which A came, for the last landings of a BLJ.
    fn landings(&mut self, ui: &mut Ui) {
        let k = pal();
        let m = &self.mario;
        ui.spacing_mut().item_spacing.y = 4.0;
        let live = m.chain.count > 0;
        let c = if live { &m.chain } else { &m.last };
        row(ui, "Presses of A per second", m.per_second().to_string());
        row(ui, if live { "Jumps in a row" } else { "Last chain" }, c.count.to_string());
        row(ui, "Highest speed", format!("{:.0}", c.top.abs()));
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 88.0), Sense::hover());
        let p = ui.painter();
        p.rect(r, 6, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
        let area = r.shrink2(vec2(4.0, 5.0)).with_min_x(r.left() + 20.0);
        let (n, rows) = (24, mario::LONG_WINDOW as usize);
        let cell = vec2(area.width() / n as f32, area.height() / rows as f32);
        for row in 0..rows {
            let y = area.bottom() - (row as f32 + 0.5) * cell.y;
            p.text(pos2(r.left() + 11.0, y), Align2::CENTER_CENTER, (row + 1).to_string(), regular(10.5), k.muted);
        }
        for i in 0..n {
            let Some(frame) = (i + m.landings.len()).checked_sub(n).and_then(|i| m.landings.get(i)) else { continue };
            let x = area.left() + i as f32 * cell.x;
            for row in 0..rows {
                let at = Rect::from_min_size(pos2(x, area.bottom() - (row as f32 + 1.0) * cell.y), cell).shrink(1.5);
                let hit = usize::from(*frame) == row + 1;
                let (fill, line) = match (hit, *frame) {
                    (true, _) => (if row < 2 { k.accent_hi } else { k.accent }, Stroke::NONE),
                    (_, 0) => (Color32::TRANSPARENT, Stroke::new(1.0, mix(k.bg, k.muted, 0.45))),
                    _ => (mix(k.bg, k.line, 0.45), Stroke::NONE),
                };
                p.rect(at, 2, fill, line, StrokeKind::Inside);
            }
        }
        muted(ui, "One column for each landing. The bright cell is the frame in which A came, counted from the bottom. An empty column came too late.");
    }

    /// The frames around the one that decided the last attempt.
    fn shot(&mut self, ui: &mut Ui) {
        let k = pal();
        let m = &self.mario;
        ui.spacing_mut().item_spacing.y = 5.0;
        let Some(shot) = &m.shot else {
            muted(ui, "Your next attempt appears here, one cell for each frame.");
            return;
        };
        let kick = shot.first == 0;
        if !kick {
            row(ui, "First frames in a row", format!("{}, best {}", m.firsts, m.best_firsts));
        }
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if kick { 158.0 } else { 134.0 }), Sense::hover());
        let p = ui.painter();
        let area = Rect::from_min_max(pos2(r.left() + 40.0, r.top()), pos2(r.right(), r.bottom() - 17.0));
        p.rect(area, 4, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
        let names: &[(&str, u32)] = if kick { &[("A", mario::A), ("B", mario::B)] } else { &[("A", mario::A)] };
        let w = area.width() / shot.cells.len() as f32;
        let h = (area.height() * if kick { 0.24 } else { 0.32 }).floor();
        let stick = area.with_min_y(area.top() + h * names.len() as f32);
        for (i, c) in shot.cells.iter().enumerate() {
            let x = area.left() + i as f32 * w;
            let column = Rect::from_x_y_ranges(x..=x + w, area.y_range());
            if c.open > 0 && !kick {
                p.rect_filled(column.shrink2(vec2(0.0, 1.0)), 0, if c.open == 1 { k.accent.gamma_multiply(0.55) } else { k.accent_dim.gamma_multiply(0.55) });
            }
            for (j, (_, act)) in names.iter().enumerate().filter(|(_, n)| c.held & n.1 != 0) {
                let cell = Rect::from_min_size(pos2(x + 1.0, area.top() + j as f32 * h + 3.0), vec2(w - 2.0, h - 6.0));
                p.rect_filled(cell, 3, if c.down & act != 0 { k.accent_hi } else { k.pressed });
            }
            // For a kick, only the tilt counts. For the others, the side too.
            let inner = stick.shrink2(vec2(0.0, 4.0));
            let (from, to) = if kick { (inner.bottom(), inner.bottom() - c.mag / mario::FULL * inner.height()) } else { (inner.center().y, inner.center().y - c.x * inner.height() / 2.0) };
            let loose = kick && c.mag <= mario::KICK;
            p.rect_filled(Rect::from_two_pos(pos2(x + 1.0, from), pos2(x + w - 1.0, to)), 1, if loose { k.accent_hi } else { mix(k.bg, k.muted, 0.6) });
            let n = i as i32 - mario::BEFORE as i32;
            let n = if n >= 0 { n + shot.first } else { n };
            let zero = i as i64 == mario::BEFORE;
            p.text(pos2(x + w / 2.0, area.bottom() + 9.0), Align2::CENTER_CENTER, n.to_string(), if zero { semibold(12.0) } else { regular(10.5) }, if zero { k.accent_hi } else { k.muted });
            if zero {
                p.rect_stroke(column, 3, Stroke::new(1.6, k.accent_hi), StrokeKind::Inside);
            }
        }
        if kick {
            let y = stick.bottom() - 4.0 - mario::KICK / mario::FULL * (stick.height() - 8.0);
            p.hline(area.x_range(), y, Stroke::new(1.0, k.accent));
        } else {
            p.hline(area.x_range(), stick.center().y, Stroke::new(1.0, k.line));
        }
        for (j, (name, _)) in names.iter().enumerate() {
            p.text(pos2(r.left(), area.top() + (j as f32 + 0.5) * h), Align2::LEFT_CENTER, *name, regular(12.0), k.muted);
        }
        p.text(pos2(r.left(), stick.center().y), Align2::LEFT_CENTER, tr("Stick"), regular(12.0), k.muted);
        muted(ui, if kick { "0 is the frame with B. The stick has to be under the line by then." } else { "1 is the first frame that works. The stick goes up for right and down for left." });
    }

    fn stick64(&mut self, ui: &mut Ui, s: &mut Settings) {
        let range = s.range;
        let (_, mag) = mario::stick(self.stick, range);
        let zones = [(edge(mario::DEAD - 0.5, 0.0, 0.0), 0), (edge(mario::DEAD, mario::CUT, mario::KICK), 1), (edge(mario::DEAD, mario::CUT, mario::FULL), 2)];
        let text = match mag {
            0.0 => "Center",
            m if m <= mario::KICK => "B kicks",
            _ => "B dives",
        };
        let mut ui = zone_picture(ui, self.stick, range, &zones);
        big(&mut ui, &format!("{mag:.0} of 64"));
        ui.label(RichText::new(text).font(semibold(15.0)));
        ui.add_space(4.0);
        row(&mut ui, "Center", "under 8");
        row(&mut ui, "B kicks", "up to 48");
        row(&mut ui, "Full speed", "64");
        muted(&mut ui, "The speed follows the square of the tilt, so half tilt is only a quarter of it.");
        ui.add_space(2.0);
        full_tilt(&mut ui, s);
    }

    // ---------------------------------------------------------------- Ocarina of Time

    fn ocarina(&mut self, ui: &mut Ui, s: &mut Settings, x: Option<&Player>) {
        let w = ui.available_width();
        let half = ((w - GAP) / 2.0).floor();
        if let Some(x) = x {
            ui.horizontal(|ui| range(ui, s));
            menus(ui, x, ["Target (Z)", "Shield (R)", "Item (C)"].into_iter().zip(&mut s.zelda));
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                card(ui, vec2(half, 292.0), "ESS position", |ui| self.ess(ui, s.range));
                card(ui, vec2(w - half - GAP, 292.0), "The last four seconds", |ui| self.ess_curve(ui));
            });
        }
        tricks(ui, s, &ZELDA, x.map(|_| &self.zelda.log));
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(half, 244.0), "Speeds in units per frame", |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                zelda::SPEEDS.iter().for_each(|(n, v)| row(ui, n, *v));
            });
            card(ui, vec2(w - half - GAP, 244.0), "Windows at 20 frames per second", |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                zelda::WINDOWS.iter().for_each(|(n, v)| row(ui, n, *v));
                ui.add_space(6.0);
                muted(ui, "One frame is 50 ms. For the superslide, runners count on the seventh red flash of the bomb. For the other tricks, nobody has published frame numbers.");
            });
        });
        sources(ui, &[("Decompiled source code", "https://github.com/zeldaret/oot"), ("ZeldaSpeedRuns", "https://www.zeldaspeedruns.com/oot/tech/extended-superslide")]);
    }

    fn ess(&mut self, ui: &mut Ui, range: f32) {
        let z = &self.zelda;
        let raw = zelda::raw(self.stick, range);
        let zones = [(edge(zelda::DEAD + 0.5, 0.0, 0.0), 0), (edge(0.0, zelda::DEAD, zelda::SLOW), 3)];
        let mut ui = zone_picture(ui, self.stick, range, &zones);
        big(&mut ui, &format!("{raw:+.0}"));
        let k = pal();
        let (text, color) = (z.zone.name(), if z.zone == Zone::Ess { k.accent_hi } else { k.text });
        ui.label(RichText::new(text).font(semibold(15.0)).color(color));
        ui.add_space(4.0);
        row(&mut ui, "Held now", crate::speedtech::frames(z.held));
        row(&mut ui, "Longest", crate::speedtech::frames(z.longest));
        row(&mut ui, "The zone on one axis", "8 to 27");
        muted(&mut ui, "The marked ring is the ESS position. In it, Link turns but gets no speed from the stick.");
    }

    fn ess_curve(&mut self, ui: &mut Ui) {
        let k = pal();
        let r = ui.available_rect_before_wrap();
        ui.allocate_rect(r, Sense::hover());
        let area = Rect::from_min_max(r.min + vec2(0.0, 4.0), pos2(r.right(), r.bottom() - 20.0));
        let p = ui.painter();
        p.rect(area, 8, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
        let y = |v: f32| area.bottom() - 8.0 - v / 60.0 * (area.height() - 16.0);
        p.rect_filled(Rect::from_x_y_ranges(area.x_range().shrink(1.0), y(zelda::SLOW)..=y(0.5)), 0, k.accent_dim.gamma_multiply(0.7));
        p.hline(area.x_range(), y(zelda::SLOW), Stroke::new(1.0, k.accent));
        p.text(pos2(area.left() + 8.0, y(zelda::SLOW) - 3.0), Align2::LEFT_BOTTOM, tr("Link walks above this line"), regular(11.5), k.muted);
        let n = 80;
        let shift = n - self.zelda.trace.len();
        let points: Vec<Pos2> =
            self.zelda.trace.iter().enumerate().map(|(i, v)| pos2(area.left() + 4.0 + (shift + i) as f32 / (n - 1) as f32 * (area.width() - 8.0), y(*v))).collect();
        p.add(Shape::line(points, Stroke::new(2.0, k.accent_hi)));
        p.text(pos2(r.left(), r.bottom() - 6.0), Align2::LEFT_CENTER, tr("Tilt beyond the deadzone"), regular(11.5), k.muted);
        p.text(pos2(r.right(), r.bottom() - 6.0), Align2::RIGHT_CENTER, tr("now"), regular(11.5), k.muted);
    }

    // ---------------------------------------------------------------- Mario Kart

    fn karts(&mut self, ui: &mut Ui, s: &mut Settings, x: Option<&Player>) {
        let w = ui.available_width();
        let half = ((w - GAP) / 2.0).floor();
        let wii = s.kart == KartGame::Wii;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (game, name) in [(KartGame::Wii, "Mario Kart Wii"), (KartGame::World, "Mario Kart World")] {
                if choice(ui, s.kart == game, name, 124.0) {
                    s.kart = game;
                }
            }
            ui.add_space(12.0);
            if wii {
                for (bike, name) in [(false, "Kart"), (true, "Bike")] {
                    if choice(ui, s.bike == bike, name, 72.0) {
                        s.bike = bike;
                    }
                }
            } else {
                ui.label(RichText::new("Charges fast from").size(13.0).color(pal().muted));
                ui.spacing_mut().slider_width = 140.0;
                ui.add(Slider::new(&mut s.world, 0.5..=0.95).step_by(0.01).fixed_decimals(2))
                    .on_hover_text(tr("Nobody has published this value. Change it to what works for you in the game."));
            }
        });
        if let Some(x) = x {
            menus(ui, x, ["Drift"].into_iter().zip([&mut s.drift]));
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                self.road(ui, vec2(half, 306.0));
                card(ui, vec2(w - half - GAP, 306.0), "Your stick, as the game reads it", |ui| self.drift_stick(ui, s));
            });
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                card(ui, vec2(half, 252.0), if wii { "Charge" } else { "This drift" }, |ui| self.charge(ui, s));
                card(ui, vec2(w - half - GAP, 252.0), "The stick over the last five seconds", |ui| self.tilt_curve(ui, s));
            });
        }
        tricks(ui, s, if wii { &WII } else { &WORLD }, x.map(|_| &self.drift.log));
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let size = vec2(half, if wii { 264.0 } else { 222.0 });
            if wii {
                card(ui, size, "What each step of the stick does", |ui| {
                    table(ui, &["Step", "Charge per frame", "Blue sparks", "Orange sparks", "Turn"], &step_table(), 2);
                    muted(ui, "Steps count towards the inside of the drift. The sparks are frames at 60 per second, the turn is a share of the hardest one.");
                });
            } else {
                card(ui, size, "What the series does", |ui| {
                    table(ui, &["Game", "Charge per frame", "Mini-turbos at"], &SERIES.map(|r| r.map(str::to_owned).to_vec()), 4);
                });
            }
            card(ui, vec2(w - half - GAP, size.y), "Holding the soft drift", |ui| {
                let angles = |low: f32, high: f32| format!("{:.0}° to {:.0}°", low.asin().to_degrees(), high.min(1.0).asin().to_degrees());
                ui.spacing_mut().item_spacing.y = 4.0;
                if wii {
                    let (low, high) = ((kart::SOFT as f32 - 0.5) / kart::LEVELS, (kart::SOFT as f32 + 0.5) / kart::LEVELS);
                    row(ui, "Tilt to the side", format!("{low:.2} to {high:.2}"));
                    row(ui, "Angle from straight up, at the edge", angles(low, high));
                    row(ui, "Fastest blue sparks", format!("{:.2} s", kart::charge(true).0 as f32 / 60.0));
                    row(ui, "Fastest orange sparks", format!("{:.2} s", kart::charge(true).1 as f32 / 60.0));
                    muted(ui, "Only the tilt to the side counts, so you can also push the stick against the edge and hold that angle. The gate then keeps the hand steady.");
                } else {
                    row(ui, "Tilt to the side", format!("{:.2} to {:.2}", s.world, (s.world + kart::BAND).min(1.0)));
                    row(ui, "Angle from straight up, at the edge", angles(s.world, s.world + kart::BAND));
                    row(ui, "Is it measured?", "No, an estimate");
                    muted(ui, "Push the stick against the edge between up and the side and hold that angle. Move the line above until the picture fits what works for you in the game.");
                }
            });
        });
        section(ui, "What is known", |ui| {
            let facts: &[&str] = if wii { &WII_FACTS } else { &WORLD_FACTS };
            for (i, text) in facts.iter().enumerate() {
                if i > 0 {
                    ui.add_space(4.0);
                }
                muted(ui, text);
            }
        });
        sources(
            ui,
            &[("Kinoko", "https://github.com/vabold/Kinoko"), ("Decompiled source code", "https://github.com/snailspeed3/mkw"), ("Super Mario Wiki", "https://www.mariowiki.com/Mini-Turbo"), ("Mario Kart Wii TAS wiki", "https://wiki.mkwtas.com/wiki/Miniturbo")],
        );
    }

    /// The line of the drift from above.
    fn road(&mut self, ui: &mut Ui, size: Vec2) {
        let k = pal();
        let (r, p) = stage(ui, size);
        let d = &self.drift;
        // The same drift with three tilts, for comparison, always to the right.
        let scale = size.y / 250.0;
        let start = pos2(r.left() + r.width() * 0.24, r.bottom() - 34.0);
        let line = |turns: &mut dyn Iterator<Item = f32>| {
            let (mut at, mut angle) = (start, 0.0f32);
            let mut points = vec![at];
            for t in turns {
                angle += t * 1.05f32.to_radians();
                at += vec2(angle.sin(), -angle.cos()) * 2.35 * scale;
                points.push(at);
            }
            (points, angle)
        };
        let n = 115;
        // Names at the lines. A long one moves back into the picture.
        let label = |at: Pos2, align: Align2, name: &str, ink: Color32| {
            let g = p.layout_no_wrap(tr(name).to_string(), regular(11.5), ink);
            let place = align.anchor_size(at, g.size());
            p.galley(place.min - vec2((place.right() - r.right() + 8.0).max(0.0), 0.0), g, ink);
        };
        for (tilt, name) in [(1.0, "Full tilt"), (0.0, "Center")] {
            let (points, _) = line(&mut std::iter::repeat_n(kart::turn(tilt), n));
            let end = *points.last().unwrap_or(&start);
            p.add(Shape::dashed_line(&points, Stroke::new(1.5, k.rim), 6.0, 6.0));
            let below = tilt > 0.5;
            label(end + vec2(if below { 0.0 } else { 6.0 }, if below { 8.0 } else { -4.0 }), if below { Align2::CENTER_TOP } else { Align2::LEFT_BOTTOM }, name, k.muted);
        }
        let soft = if d.game == KartGame::Wii { kart::SOFT as f32 / kart::LEVELS } else { 0.78 };
        let (points, _) = line(&mut std::iter::repeat_n(kart::turn(soft), n));
        p.add(Shape::line(points.clone(), Stroke::new(13.0 * scale, k.accent_dim.gamma_multiply(0.55))));
        // Beside the kart when it stands at the end of this line.
        label(*points.last().unwrap_or(&start) + vec2(22.0 * scale, 0.0), Align2::LEFT_CENTER, "Soft", k.accent_hi);
        // The real one.
        let (points, angle) = line(&mut d.turns.iter().copied().take(190));
        let at = *points.last().unwrap_or(&start);
        p.add(Shape::line(points, Stroke::new(3.0, k.accent_hi)));
        let (f, side) = (vec2(angle.sin(), -angle.cos()), vec2(angle.cos(), angle.sin()));
        // The vehicle points into the turn.
        let inside = if d.side != 0.0 { 0.38f32 } else { 0.0 };
        let (f, side) = (f * inside.cos() + side * inside.sin(), side * inside.cos() - f * inside.sin());
        let s = 11.0 * scale;
        for (a, b) in [(0.75, 0.75), (0.75, -0.75), (-0.75, 0.85), (-0.75, -0.85)] {
            let c = at + f * a * s + side * b * s;
            p.add(Shape::convex_polygon(vec![c + f * 4.0 + side * 2.2, c + f * 4.0 - side * 2.2, c - f * 4.0 - side * 2.2, c - f * 4.0 + side * 2.2], k.ink, Stroke::NONE));
        }
        let body = [(1.35, 0.0), (0.9, 0.42), (-0.9, 0.55), (-1.1, 0.0), (-0.9, -0.55), (0.9, -0.42)].map(|(a, b)| at + f * a * s + side * b * s);
        p.add(Shape::convex_polygon(body.to_vec(), k.accent, Stroke::new(1.5, k.accent_hi)));
        p.circle_filled(at - f * 0.15 * s, s * 0.34, k.text);
        if d.sparks != Sparks::None {
            let color = spark(d.sparks);
            for i in 0..7 {
                let t = (d.length as f32 * 0.21 + i as f32 * 0.37).fract();
                let b = if i % 2 == 0 { 0.9 } else { -0.9 };
                p.circle_filled(at - f * s * (1.0 + t * 1.3) + side * s * (b + (i as f32 - 3.0) * 0.12 * t), 3.2 * (1.0 - t * 0.7), color);
            }
        }
        p.text(pos2(r.left() + 18.0, r.top() + 14.0), Align2::LEFT_TOP, tr("The line of your drift"), semibold(14.5), k.text);
        p.text(pos2(r.left() + 18.0, r.top() + 36.0), Align2::LEFT_TOP, tr("Seen from above, for a drift to the right"), regular(11.5), k.muted);
    }

    fn charge(&mut self, ui: &mut Ui, s: &Settings) {
        let k = pal();
        let d = &self.drift;
        ui.spacing_mut().item_spacing.y = 5.0;
        if d.game == KartGame::Wii {
            for (name, value, most, color) in [("Blue sparks", d.blue, kart::BLUE, spark(Sparks::Blue)), ("Orange sparks", d.orange, kart::ORANGE, spark(Sparks::Orange))] {
                if d.bike && most == kart::ORANGE {
                    continue;
                }
                row(ui, name, format!("{value} of {most}"));
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::hover());
                ui.painter().rect(r, 6, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
                let part = value as f32 / most as f32;
                if part > 0.02 {
                    ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * part, r.height())).shrink(2.0), 5, color);
                }
            }
        }
        let on = d.side != 0.0;
        if let Some(n) = d.left(s.world).filter(|_| on) {
            row(ui, "Until the next sparks", crate::speedtech::frames(n));
        } else if d.game == KartGame::Wii {
            row(ui, "Until the next sparks", if on { "Let go now".to_owned() } else { "-".to_owned() });
        }
        row(ui, "Length of the drift", crate::speedtech::frames(d.length));
        row(ui, "In the soft range", format!("{:.0}%", d.share() * 100.0));
        row(ui, "At full charge", format!("{:.0}%", d.share_fast() * 100.0));
        if d.game == KartGame::World {
            ui.add_space(4.0);
            muted(ui, "Share of the soft range in your last drifts");
            let r = ui.available_rect_before_wrap();
            let r = r.with_max_y(r.bottom().min(r.top() + 92.0)).shrink2(vec2(0.0, 2.0));
            ui.allocate_rect(r, Sense::hover());
            let p = ui.painter();
            p.rect(r, 6, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
            let w = r.width() / kart::PAST as f32;
            for (i, share) in d.past.iter().enumerate() {
                let x = r.left() + (kart::PAST - d.past.len() + i) as f32 * w;
                let bar = Rect::from_min_max(pos2(x + 3.0, r.bottom() - 3.0 - share * (r.height() - 6.0)), pos2(x + w - 3.0, r.bottom() - 3.0));
                p.rect_filled(bar, 3, if *share >= 0.9 { k.accent_hi } else { mix(k.bg, k.accent, 0.35 + 0.5 * share) });
            }
        }
    }

    /// The whole stick with the part that makes a soft drift, on the inside of the drift.
    fn drift_stick(&mut self, ui: &mut Ui, s: &Settings) {
        let k = pal();
        let d = &self.drift;
        let wii = d.game == KartGame::Wii;
        let r = ui.available_rect_before_wrap();
        let size = (r.height() / 2.0 - 15.0).min(r.width() * 0.29);
        let c = pos2(r.left() + size + 6.0, r.top() + size + 6.0);
        let p = ui.painter();
        // The part of the circle between two upright lines.
        let slice = |from: f32, to: f32, fill: Color32, line: Stroke| {
            let (from, to) = (from.clamp(-1.0, 1.0), to.clamp(-1.0, 1.0));
            let at = |x: f32, down: f32| c + vec2(x, (1.0 - x * x).max(0.0).sqrt() * down) * size;
            let n = 14;
            let along = |i: usize| from + (to - from) * i as f32 / n as f32;
            let mut points: Vec<Pos2> = (0..=n).map(|i| at(along(i), -1.0)).collect();
            points.extend((0..=n).rev().map(|i| at(along(i), 1.0)));
            points.dedup_by(|a, b| a.distance(*b) < 0.5);
            p.add(Shape::convex_polygon(points, fill, line));
        };
        p.circle(c, size, k.bg, Stroke::new(1.5, k.line));
        let (soft, end) = if wii { (2.5 / kart::LEVELS, 3.5 / kart::LEVELS) } else { (s.world, (s.world + kart::BAND).min(1.0)) };
        for side in [-1.0f32, 1.0] {
            // While a drift runs, only its inside matters.
            let strong = d.side == 0.0 || d.side == side;
            let dim = if strong { 1.0 } else { 0.30 };
            let span = |a: f32, b: f32| if side > 0.0 { (a, b) } else { (-b, -a) };
            let (a, b) = span(end, 1.0);
            slice(a, b, mix(k.bg, k.accent_dim, 0.45 * dim), Stroke::NONE);
            let (a, b) = span(soft, end);
            slice(a, b, mix(k.bg, k.accent, 0.50 * dim), Stroke::new(1.2, mix(k.line, k.accent, dim)));
        }
        if wii {
            // The borders between the steps, with their numbers below.
            for i in -7i32..7 {
                let x = (i as f32 + 0.5) / kart::LEVELS;
                let y = (1.0 - x * x).sqrt() * size;
                p.line_segment([c + vec2(x * size, -y), c + vec2(x * size, y)], Stroke::new(0.7, mix(k.bg, k.line, 0.9)));
            }
            let level = kart::level(self.stick.x);
            for i in -7i32..=7 {
                let (font, color) = if i == level { (semibold(12.0), k.accent_hi) } else { (regular(10.0), if i.abs() == kart::SOFT { k.text } else { k.muted }) };
                p.text(pos2(c.x + i as f32 / kart::LEVELS * size * 0.97, c.y + size + 12.0), Align2::CENTER_CENTER, i.abs().to_string(), font, color);
            }
        }
        p.circle_stroke(c, size, Stroke::new(1.5, k.rim));
        p.hline(c.x - size..=c.x + size, c.y, Stroke::new(0.8, k.line));
        let at = |s: &Stick| c + vec2(s.x, -s.y) / s.magnitude().max(1.0) * size;
        for (i, w) in self.trail.iter().zip(self.trail.iter().skip(1)).enumerate() {
            let fade = (i + 1) as f32 / self.trail.len() as f32;
            p.line_segment([at(w.0), at(w.1)], Stroke::new(2.5, k.accent_hi.gamma_multiply(fade * 0.55)));
        }
        p.line_segment([c, at(&self.stick)], Stroke::new(2.0, k.accent_hi));
        p.circle(at(&self.stick), 8.0, k.accent_hi, Stroke::new(2.0, k.bg));
        // What the game makes of it.
        let text = Rect::from_min_max(pos2(c.x + size + 20.0, r.top()), r.max);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)));
        ui.spacing_mut().item_spacing.y = 3.0;
        let tilt = d.tilt;
        let (fast, is_soft) = (if d.side == 0.0 { tilt.abs() } else { tilt } >= if wii { kart::LIMIT } else { s.world }, d.is_soft(s.world) || d.side == 0.0 && (soft..end).contains(&tilt.abs()));
        big(&mut ui, &if wii { format!("{} of 7", kart::level(self.stick.x).abs()) } else { format!("{:+.2}", self.stick.x) });
        let (name, color) = match (is_soft, fast) {
            (true, _) => ("Soft drift", k.accent_hi),
            (_, true) => ("Harder than needed", k.text),
            _ if tilt.abs() < 0.08 => ("Center", k.muted),
            _ => ("Charges slowly", k.text),
        };
        ui.label(RichText::new(name).font(semibold(15.0)).color(color));
        ui.add_space(4.0);
        let side = match d.side {
            1.0 => "Drift to the right",
            -1.0 => "Drift to the left",
            _ => "No drift",
        };
        row(&mut ui, "Now", side);
        if wii {
            row(&mut ui, "Charge per frame", if d.side == 0.0 { "-".to_owned() } else { kart::RATES[usize::from(fast)].to_string() });
            row(&mut ui, "Turn", if d.side == 0.0 { "-".to_owned() } else { format!("{:.0}%", kart::turn(tilt) * 100.0) });
        }
        let angle = self.stick.x.abs().atan2(self.stick.y.abs()).to_degrees();
        row(&mut ui, "Tilt", format!("{:.0}%", self.stick.magnitude().min(1.0) * 100.0));
        row(&mut ui, "Angle from up or down", if self.stick.magnitude() < 0.1 { "-".to_owned() } else { format!("{angle:.0}°") });
        muted(&mut ui, if wii { "The bright band is step 3, the least tilt that charges fast." } else { "The bright band is the assumed range of a soft drift." });
    }

    fn tilt_curve(&mut self, ui: &mut Ui, s: &Settings) {
        let k = pal();
        let r = ui.available_rect_before_wrap();
        ui.allocate_rect(r, Sense::hover());
        let p = ui.painter();
        // The names stand beside the plot, so that the line never runs through them.
        let names = [("Full tilt", k.muted), ("Soft", k.accent_hi), ("Center", k.muted)].map(|(t, c)| p.layout_no_wrap(tr(t).to_string(), regular(12.0), c));
        let side = names.iter().map(|g| g.size().x).fold(0.0, f32::max) + 10.0;
        let area = Rect::from_min_max(r.min + vec2(0.0, 4.0), pos2(r.right() - side, r.bottom() - 20.0));
        p.rect(area, 8, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
        let y = |v: f32| area.center().y - v * (area.height() / 2.0 - 6.0);
        let band = if s.kart == KartGame::Wii { [2.5 / kart::LEVELS, 3.5 / kart::LEVELS] } else { [s.world, (s.world + kart::BAND).min(1.0)] };
        p.rect_filled(Rect::from_x_y_ranges(area.x_range().shrink(1.0), y(band[1])..=y(band[0])), 0, k.accent_dim.gamma_multiply(0.8));
        p.hline(area.x_range(), y(0.0), Stroke::new(1.0, k.line));
        let mut free = r.top();
        for (g, at) in names.into_iter().zip([1.0, (band[0] + band[1]) / 2.0, 0.0]) {
            let top = (y(at) - g.size().y / 2.0).max(free);
            free = top + g.size().y - 1.0;
            p.galley(pos2(area.right() + 8.0, top), g, k.muted);
        }
        let trace = &self.drift.trace;
        let (n, shift) = (300, 300 - trace.len());
        let at = |i: usize| area.left() + 2.0 + (shift + i) as f32 / (n - 1) as f32 * (area.width() - 4.0);
        for (i, w) in trace.iter().zip(trace.iter().skip(1)).enumerate() {
            let b = w.1;
            let color = match (b.drifts, b.sparks) {
                (false, _) => mix(k.bg, k.muted, 0.6),
                (_, Sparks::None) if b.fast => k.accent_hi,
                (_, Sparks::None) => k.muted,
                (_, x) => spark(x),
            };
            p.line_segment([pos2(at(i), y(w.0.tilt)), pos2(at(i + 1), y(b.tilt))], Stroke::new(if b.drifts { 2.5 } else { 1.5 }, color));
        }
        p.text(pos2(r.left(), r.bottom() - 6.0), Align2::LEFT_CENTER, tr("Up is towards the inside of the drift"), regular(11.5), k.muted);
        p.text(pos2(area.right(), r.bottom() - 6.0), Align2::RIGHT_CENTER, tr("now"), regular(11.5), k.muted);
    }

    // ---------------------------------------------------------------- LEGO Star Wars

    fn bricks(&mut self, ui: &mut Ui, s: &mut Settings, x: Option<&Player>) {
        let w = ui.available_width();
        let half = ((w - GAP) / 2.0).floor();
        ui.label(RichText::new("The Complete Saga").font(semibold(16.0)));
        if let Some(x) = x {
            menus(ui, x, ["Jump", "Attack"].into_iter().zip(&mut s.bricks));
            self.saga_track(ui, vec2(w, 256.0));
        }
        tricks(ui, s, &SAGA, x.map(|_| &self.saga.log));
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for list in FACTS.chunks(2) {
                ui.vertical(|ui| {
                    ui.set_width(half);
                    for (name, text) in list {
                        section(ui, name, |ui| _ = muted(ui, text));
                    }
                });
            }
        });
        muted(ui, "The windows are from the code of the game, at 60 frames per second. The height of the jumps is that of a usual character and differs between them.");
        sources(ui, &[("Decompiled source code", "https://github.com/opensagadev/saga"), ("Speed Demos Archive", "https://kb.speeddemosarchive.com/LEGO_Star_Wars:_The_Complete_Saga")]);
    }

    fn saga_track(&mut self, ui: &mut Ui, size: Vec2) {
        let k = pal();
        let (r, p) = stage(ui, size);
        let s = &self.saga;
        let floor = r.bottom() - 30.0;
        let unit = (floor - r.top() - 78.0) / 1.15;
        ground(&p, r, floor);
        let step = 92.0;
        let from = (s.x * unit * 1.2).rem_euclid(step);
        for i in 0..(r.width() / step) as i32 + 2 {
            let x = r.left() + i as f32 * step - from + step;
            p.line_segment([pos2(x, floor), pos2(x - 12.0, r.bottom())], Stroke::new(1.0, k.line));
        }
        p.hline(r.x_range(), floor, Stroke::new(1.5, k.rim));
        let at = r.left() + r.width() * 0.62;
        let n = s.trace.len();
        let points: Vec<Pos2> = s.trace.iter().enumerate().step_by(2).map(|(i, v)| pos2(at - (n - i) as f32 * 0.02 * unit * 1.2, floor - v * unit)).filter(|p| p.x > r.left()).collect();
        p.add(Shape::line(points, Stroke::new(2.0, k.accent.gamma_multiply(0.45))));
        let dt = Instant::now().saturating_duration_since(self.drawn).as_secs_f32().min(0.1);
        let way = (s.x - self.was).abs().min(0.5) * 1.9;
        self.was = s.x;
        let last: Vec<f32> = s.trace.iter().rev().take(2).copied().collect();
        let rise = if last.len() == 2 { last[0] - last[1] } else { 0.0 };
        let look = self.runner.saga(s.act, s.age() as f32, rise, way);
        self.runner.draw(&p, pos2(at, floor), 74.0, 1.0, look, k.accent, dt, s.y * unit);
        p.text(pos2(r.left() + 18.0, r.top() + 14.0), Align2::LEFT_TOP, tr("Now"), regular(12.5), k.muted);
        p.text(pos2(r.left() + 18.0, r.top() + 30.0), Align2::LEFT_TOP, tr(s.act.name()), semibold(18.0), k.text);
        // The time in which the next press still counts.
        let (name, left, all) = match s.act {
            Leg::Jump => ("Double jump or lunge", lego::window(true) - s.age(), lego::window(true)),
            Leg::Double => ("Slam", lego::window(true) - s.age(), lego::window(true)),
            Leg::Ground => ("Chain jump", lego::CHAIN - s.age(), lego::CHAIN),
            Leg::SlamLand => ("Landing after a slam", lego::LAG - s.age(), lego::LAG),
            _ => ("", 0, 1),
        };
        if left > 0 && (s.act != Leg::Ground || s.has_landed()) {
            let y = r.top() + 62.0;
            p.text(pos2(r.left() + 18.0, y), Align2::LEFT_TOP, tr(name), regular(12.5), k.muted);
            let bar = Rect::from_min_size(pos2(r.left() + 18.0, y + 19.0), vec2(170.0, 8.0));
            p.rect_filled(bar, 4, k.bg);
            p.rect_filled(bar.with_max_x(bar.left() + bar.width() * left as f32 / all as f32), 4, k.accent);
            p.text(pos2(bar.right() + 10.0, bar.center().y), Align2::LEFT_CENTER, tr(crate::speedtech::frames(left)), semibold(13.0), k.text);
        }
        if let Some(t) = s.log.tries.front() {
            verdict(&p, pos2(r.right() - 18.0, r.top() + 14.0), r.width() * 0.45, t);
        }
    }
}

fn key(game: Game, trick: &str) -> String {
    format!("{game:?} {trick}")
}

fn spark(s: Sparks) -> Color32 {
    match s {
        Sparks::Orange => Color32::from_rgb(255, 150, 50),
        _ => Color32::from_rgb(70, 170, 255),
    }
}

/// A small table. One of the rows is the important one.
fn table(ui: &mut Ui, head: &[&str], rows: &[Vec<String>], strong: usize) {
    let k = pal();
    let height = 23.0;
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height * (rows.len() + 1) as f32 + 2.0), Sense::hover());
    let p = ui.painter();
    // Each column gets the room of its longest text, and everything shrinks if that is too much.
    let layout = |size: f32| -> Vec<Vec<std::sync::Arc<Galley>>> {
        let head = head.iter().map(|t| p.layout_no_wrap(tr(*t), regular(size * 0.93), k.muted)).collect();
        let body = rows.iter().enumerate().map(|(i, row)| {
            let (font, ink) = if i == strong { (semibold(size), k.accent_hi) } else { (regular(size), k.text) };
            row.iter().map(|t| p.layout_no_wrap(tr(t), font.clone(), ink)).collect()
        });
        std::iter::once(head).chain(body).collect()
    };
    let widths = |cells: &[Vec<std::sync::Arc<Galley>>]| -> Vec<f32> { (0..head.len()).map(|c| cells.iter().map(|r| r[c].size().x).fold(0.0, f32::max)).collect() };
    let gap = 14.0;
    let room = r.width() - 16.0 - gap * (head.len() as f32 - 1.0);
    let mut cells = layout(13.0);
    let mut wide = widths(&cells);
    let total: f32 = wide.iter().sum();
    if total > room {
        cells = layout((13.0 * room / total * 0.99).max(7.0));
        wide = widths(&cells);
    }
    let spare = ((room - wide.iter().sum::<f32>()) / (head.len() as f32 - 1.0)).max(0.0);
    for (i, row) in cells.iter().enumerate() {
        let y = r.top() + (i as f32 + 0.5) * height;
        if i == strong + 1 {
            p.rect_filled(Rect::from_x_y_ranges(r.x_range(), y - height / 2.0..=y + height / 2.0), 6, k.accent_dim.gamma_multiply(0.7));
        } else if i > 0 {
            p.hline(r.x_range().shrink(4.0), y - height / 2.0, Stroke::new(1.0, mix(k.card, k.line, 0.7)));
        }
        let mut x = r.left() + 8.0;
        for (g, w) in row.iter().zip(&wide) {
            p.galley(pos2(x, y - g.size().y / 2.0), g.clone(), k.text);
            x += w + gap + spare;
        }
    }
}

fn big(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(semibold(26.0)));
}

/// An empty rounded panel to paint in.
fn stage(ui: &mut Ui, size: Vec2) -> (Rect, Painter) {
    let k = pal();
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(r, k.radius, k.card, Stroke::new(1.0, k.line), StrokeKind::Inside);
    (r, ui.painter().with_clip_rect(r.shrink(1.5).intersect(ui.clip_rect())))
}

/// The floor of a stage, with its round corners at the bottom.
fn ground(p: &Painter, r: Rect, floor: f32) {
    if floor < r.bottom() {
        let k = pal();
        let round = CornerRadius { sw: k.radius, se: k.radius, ..Default::default() };
        p.rect_filled(Rect::from_min_max(pos2(r.left(), floor), r.max).shrink2(vec2(1.0, 0.0)), round, mix(k.card, k.line, 0.35));
    }
}

/// The last attempt in large letters, at the right edge.
fn verdict(p: &Painter, at: Pos2, width: f32, t: &crate::speedtech::Try) {
    let k = pal();
    let color = match t.grade {
        Grade::Perfect => k.accent_hi,
        Grade::Good => k.text,
        Grade::Miss => k.muted,
    };
    let name = p.text(at, Align2::RIGHT_TOP, tr(t.trick), semibold(17.0), color);
    let mut job = text::LayoutJob::simple(tr(&t.text), regular(13.0), k.muted, width);
    job.halign = Align::RIGHT;
    let g = p.layout_job(job);
    p.galley(pos2(at.x, name.bottom() + 3.0), g, k.muted);
}

fn range(ui: &mut Ui, s: &mut Settings) {
    ui.label(RichText::new("Full tilt counts as").size(13.0).color(pal().muted));
    full_tilt(ui, s);
}

fn full_tilt(ui: &mut Ui, s: &mut Settings) {
    ui.spacing_mut().slider_width = (ui.available_width() - 58.0).clamp(60.0, 120.0);
    ui.add(Slider::new(&mut s.range, 60.0..=127.0).step_by(1.0).fixed_decimals(0))
        .on_hover_text(tr("A controller of the Nintendo 64 reaches about 80 when it is new. Set it to the range that you use in your emulator or adapter."));
}

/// The steps of a drill in one row, with the one that comes next in color.
fn guide(ui: &mut Ui, steps: &[&str], next: usize) {
    if steps.is_empty() {
        return;
    }
    let k = pal();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let p = ui.painter();
    let (gap, pad) = (6.0, 9.0);
    let texts = |size: f32| -> Vec<_> {
        steps.iter().enumerate().map(|(i, t)| p.layout_no_wrap(format!("{}  {}", i + 1, tr(*t)), semibold(size), k.text)).collect()
    };
    let room = r.width() - gap * (steps.len() as f32 - 1.0) - 2.0 * pad * steps.len() as f32;
    let width = |list: &[std::sync::Arc<Galley>]| list.iter().map(|g| g.size().x).sum::<f32>();
    let mut list = texts(13.0);
    if width(&list) > room {
        list = texts((13.0 * room / width(&list) * 0.99).max(6.0));
    }
    let spare = ((room - width(&list)) / steps.len() as f32).max(0.0);
    let mut x = r.left();
    for (i, g) in list.into_iter().enumerate() {
        let at = Rect::from_min_size(pos2(x, r.top()), vec2(g.size().x + 2.0 * pad + spare, r.height()));
        let (fill, line, ink) = match i.cmp(&next) {
            std::cmp::Ordering::Less => (k.raised, k.accent_dim, k.accent_hi),
            std::cmp::Ordering::Equal => (k.accent_dim, k.accent, k.text),
            std::cmp::Ordering::Greater => (Color32::TRANSPARENT, k.line, k.muted),
        };
        p.rect(at, 9.min(k.radius), fill, Stroke::new(1.0, line), StrokeKind::Inside);
        p.galley_with_override_text_color(at.center() - g.size() / 2.0, g, ink);
        x = at.right() + gap;
    }
}

fn menus<'a>(ui: &mut Ui, x: &Player, list: impl Iterator<Item = (&'a str, &'a mut Vec<u8>)>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (name, buttons) in list {
            button_menu(ui, 180.0, name, buttons, x.info, x.pad);
        }
    });
}

/// How a game limits a stick: values under `dead` are nothing, `cut` is taken off each axis, and
/// what is left may reach `limit`. With a limit of 0, the deadzone itself.
fn edge(dead: f32, cut: f32, limit: f32) -> impl Fn(f32) -> f32 + 'static {
    move |angle: f32| {
        let (s, c) = angle.sin_cos();
        let (s, c) = (s.abs(), c.abs());
        if limit == 0.0 {
            return dead / s.max(c);
        }
        let inside = |r: f32| {
            let axis = |v: f32| if v < dead { 0.0 } else { (v - cut).max(0.0) };
            axis(r * s).hypot(axis(r * c)) <= limit
        };
        let (mut low, mut high) = (0.0f32, 200.0);
        for _ in 0..18 {
            let mid = (low + high) / 2.0;
            if inside(mid) { low = mid } else { high = mid }
        }
        low
    }
}

/// The stick with the zones of a game on the left, and room for text on the right.
fn zone_picture(ui: &mut Ui, s: Stick, range: f32, zones: &[(impl Fn(f32) -> f32, u8)]) -> Ui {
    let k = pal();
    let r = ui.available_rect_before_wrap();
    let size = (r.height() / 2.0 - 4.0).min(r.width() * 0.27);
    let c = pos2(r.left() + size + 4.0, r.center().y);
    let p = ui.painter();
    let unit = size / range;
    p.circle(c, size, k.bg, Stroke::new(1.5, k.line));
    // From the outside to the inside.
    for (edge, kind) in zones.iter().rev() {
        let points: Vec<Pos2> = (0..96)
            .map(|i| {
                let a = i as f32 / 96.0 * std::f32::consts::TAU;
                c + vec2(a.cos(), -a.sin()) * edge(a).min(range) * unit
            })
            .collect();
        let (fill, line) = match kind {
            0 => (k.bg, Stroke::new(1.0, k.line)),
            1 => (k.accent_dim.gamma_multiply(0.75), Stroke::new(1.5, k.accent)),
            3 => (k.accent_dim, Stroke::new(1.5, k.accent)),
            _ => (mix(k.bg, k.line, 0.35), Stroke::new(1.0, k.line)),
        };
        p.add(Shape::convex_polygon(points, fill, line));
    }
    let at = c + vec2(s.x, -s.y) * range * unit;
    p.line_segment([c, at], Stroke::new(1.5, k.accent_hi.gamma_multiply(0.7)));
    p.circle(at, 5.5, k.accent_hi, Stroke::new(1.5, k.bg));
    let text = Rect::from_min_max(pos2(c.x + size + 18.0, r.top()), r.max);
    let mut child = ui.new_child(UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)));
    child.spacing_mut().item_spacing.y = 3.0;
    child
}

/// The tricks of a game with the player's results, and the latest attempts next to them.
fn tricks(ui: &mut Ui, s: &Settings, list: &[Trick], log: Option<&Log>) {
    let k = pal();
    let w = ui.available_width();
    let left = if log.is_some() { ((w - GAP) * 0.60).floor() } else { w };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.vertical(|ui| {
            ui.set_width(left);
            section(ui, "How it works", |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for (i, (name, text)) in list.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(8.0);
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(*name).font(semibold(14.5)).color(k.accent_hi));
                        if let Some(b) = s.best.get(&key(s.game, name)).filter(|b| b.tries > 0) {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let t = format!("{} of {}, {} perfect, best streak {}", b.good, b.tries, b.perfect, b.best);
                                ui.add(Label::new(RichText::new(t).size(12.5).color(k.muted)).truncate());
                            });
                        }
                    });
                    muted(ui, text);
                }
            });
        });
        let Some(log) = log else { return };
        ui.vertical(|ui| {
            ui.set_width(w - GAP - left);
            section(ui, "Your last tries", |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                if log.tries.is_empty() {
                    muted(ui, "Just play. Every trick that PadVoid recognizes appears here by itself.");
                }
                for t in log.tries.iter().take(if list.len() > 5 { 9 } else { 5 }) {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 9.0;
                        let (r, _) = ui.allocate_exact_size(vec2(12.0, 18.0), Sense::hover());
                        let c = r.center();
                        match t.grade {
                            Grade::Perfect => _ = ui.painter().circle_filled(c, 5.5, k.accent_hi),
                            Grade::Good => _ = ui.painter().circle_filled(c, 4.5, k.accent),
                            Grade::Miss => _ = ui.painter().circle_stroke(c, 4.0, Stroke::new(1.5, k.muted)),
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(RichText::new(t.trick).font(semibold(13.5)));
                            ui.add(Label::new(RichText::new(&t.text).size(12.5).color(k.muted)).wrap());
                        });
                    });
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::Hub;
    use crate::model::{PadState, btn};

    /// What the hands do at a time in milliseconds: the tilt to the side, and the buttons.
    type Hands = dyn Fn(u64) -> (f32, u128);

    /// Plays with 250 reports per second and 60 pictures per second, like a real controller.
    fn play(mut s: Settings, length: u64, hands: &Hands) -> Settings {
        let hub = Hub::default();
        crate::hub::refresh(&hub, &crate::backend::demo::DemoBackend);
        let mut info = hub.snapshot().devices[0].info.clone();
        info.key = "real".into();
        let (mut live, pad, start) = (Live::default(), Pad::of(&info, None), Instant::now());
        let mut page = SpeedtechPage::default();
        for t in (0..length).step_by(4) {
            let at = start + Duration::from_millis(t);
            let (x, buttons) = hands(t);
            live.apply(at, 1, PadState { left: Stick { x, y: 0.0 }, buttons, ..Default::default() }, &[]);
            if t % 16 == 0 {
                page.update(&mut s, &Player { info: &info, live: &live, pad: &pad }, at);
                page.drawn = at;
            }
        }
        s
    }

    #[test]
    fn a_blj_from_real_reports_is_recognized() {
        let s = Settings { game: Game::Mario64, place: Place::Stairs, ..Default::default() };
        let (a, z) = (1u128 << btn::SOUTH, 1u128 << btn::L1);
        // Ten presses per second, each half of the time down.
        let s = play(s, 5000, &move |t| match t {
            0..300 => (1.0, 0),
            300..340 => (1.0, z),
            340..400 => (-1.0, z | a),
            400..3000 => (-1.0, if t % 100 < 50 { z | a } else { z }),
            _ => (0.0, 0),
        });
        let b = &s.best["Mario64 BLJ"];
        assert!(b.tries == 1 && b.good == 1, "{:?}", s.best);
    }

    #[test]
    fn drifts_from_real_reports_are_recognized() {
        // The sparks come after 55 frames, and the button goes up after 1.2 seconds.
        let s = play(Settings { game: Game::Kart, ..Default::default() }, 2000, &|t| (0.45, if (200..1400).contains(&t) { 1 << btn::R1 } else { 0 }));
        assert_eq!((s.best["Kart Soft drift"].perfect, s.best["Kart Mini-turbo"].good), (1, 1), "{:?}", s.best);
    }
}
