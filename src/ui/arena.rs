//! Draws and runs a match against a drill. The practice for Smash uses it.

use super::words::{tr};
use super::theme::*;
use crate::backend::demo;
use crate::drill::{Drill, HEALTH, Kind, Match, Outcome, Phase, Step, Tone, What};
use crate::frames::{Acts, Clock, Frame, Samples};
use crate::model::{PadState, Stick, btn};
use crate::practice::{self, chances};
use eframe::egui::*;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How the page names actions: the short name, and the button on this controller.
pub struct Names {
    pub acts: Vec<[String; 2]>,
}

pub const JOINTS: usize = 11;
pub type Pose = [(f32, f32); JOINTS];

// Head, neck, hip, front elbow and hand, back elbow and hand, front knee and foot, back knee and foot.
const IDLE: Pose = [(0.05, 0.90), (0.01, 0.77), (-0.03, 0.47), (0.15, 0.60), (0.26, 0.74), (0.02, 0.58), (0.15, 0.70), (0.11, 0.26), (0.13, 0.0), (-0.13, 0.26), (-0.21, 0.0)];
const PUNCH: Pose = [(0.14, 0.88), (0.08, 0.76), (0.0, 0.46), (0.29, 0.75), (0.52, 0.77), (0.0, 0.62), (0.08, 0.74), (0.18, 0.25), (0.20, 0.0), (-0.15, 0.24), (-0.27, 0.0)];
const KICK: Pose = [(-0.13, 0.88), (-0.10, 0.76), (0.0, 0.50), (0.05, 0.62), (0.12, 0.74), (-0.22, 0.62), (-0.14, 0.52), (0.27, 0.60), (0.55, 0.70), (-0.02, 0.26), (-0.06, 0.0)];
const RISE: Pose = [(0.09, 0.93), (0.05, 0.80), (0.0, 0.50), (0.20, 0.92), (0.24, 1.13), (-0.10, 0.62), (-0.05, 0.50), (0.14, 0.30), (0.10, 0.03), (-0.06, 0.28), (-0.14, 0.0)];
const GUARD: Pose = [(-0.02, 0.88), (-0.03, 0.76), (-0.05, 0.46), (0.15, 0.66), (0.13, 0.88), (0.10, 0.62), (0.08, 0.82), (0.09, 0.25), (0.12, 0.0), (-0.16, 0.24), (-0.25, 0.0)];
const CROUCH: Pose = [(0.03, 0.62), (-0.01, 0.50), (-0.09, 0.24), (0.16, 0.44), (0.16, 0.62), (0.11, 0.40), (0.10, 0.56), (0.17, 0.30), (0.14, 0.0), (-0.02, 0.22), (-0.22, 0.0)];
const HURT: Pose = [(-0.20, 0.84), (-0.13, 0.74), (0.02, 0.46), (-0.02, 0.86), (0.13, 0.94), (-0.24, 0.62), (-0.30, 0.50), (0.12, 0.27), (0.19, 0.0), (-0.09, 0.24), (-0.14, 0.0)];
const DOWN: Pose = [(-0.46, 0.07), (-0.34, 0.09), (-0.02, 0.08), (-0.24, 0.05), (-0.12, 0.04), (-0.36, 0.05), (-0.46, 0.04), (0.18, 0.13), (0.38, 0.04), (0.17, 0.06), (0.36, 0.02)];
const CHEER: Pose = [(0.0, 0.93), (0.0, 0.80), (0.0, 0.48), (0.19, 0.84), (0.23, 1.02), (-0.19, 0.84), (-0.23, 1.02), (0.10, 0.25), (0.11, 0.0), (-0.10, 0.25), (-0.11, 0.0)];
const HOP: Pose = [(0.08, 1.12), (0.05, 1.00), (0.0, 0.74), (0.20, 0.86), (0.32, 0.94), (0.0, 0.84), (0.14, 0.90), (0.20, 0.60), (0.08, 0.38), (0.0, 0.52), (-0.18, 0.44)];

/// Frames that the strip at the bottom shows.
const STRIP: usize = 75;

pub struct Play {
    clock: Clock,
    pub game: Match,
    strip: VecDeque<Frame>,
    /// What the same movement gives if the game looks a little earlier or later.
    safe: Vec<(Outcome, f32)>,
    judged: usize,
    fighters: [Pose; 2],
    /// How high the player's figure is in the air, from 0 to 1.
    lift: f32,
    drawn: Instant,
    pub record: bool,
    booked: bool,
    /// The round that the demo has played.
    acted: Option<(usize, bool)>,
}

fn pose_for(what: What) -> Pose {
    match what {
        What::Dir(d) | What::Hold(d, _) if d.contains(&2) || d.contains(&1) => CROUCH,
        What::Dir(d) if d.contains(&8) || d.contains(&9) => HOP,
        What::With(d, _) if d.contains(&2) || d.contains(&3) => RISE,
        What::Hold(..) => GUARD,
        What::Press(_) | What::OneOf(_) => PUNCH,
        What::With(..) => KICK,
        _ => IDLE,
    }
}

impl Play {
    pub fn new(drill: Drill, hz: f64) -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64);
        let now = Instant::now();
        Self {
            clock: Clock::new(now, hz, false),
            game: Match::new(drill, seed),
            strip: VecDeque::new(),
            safe: Vec::new(),
            judged: 0,
            fighters: [IDLE; 2],
            lift: 0.0,
            drawn: now,
            record: false,
            booked: false,
            acted: None,
        }
    }

    pub fn done(&self) -> bool {
        self.game.over()
    }

    /// True once, as soon as the result can be saved.
    pub fn book(&mut self) -> bool {
        self.done() && !std::mem::replace(&mut self.booked, true)
    }

    /// The latest frames, the oldest first.
    pub fn frames(&self) -> impl Iterator<Item = &Frame> {
        self.strip.iter()
    }

    pub fn update(&mut self, now: Instant, samples: &Samples, map: &[Vec<u8>], turn: impl Fn(Frame) -> Frame) {
        for f in self.clock.run(now, samples, map) {
            let f = turn(f);
            self.strip.push_back(f);
            while self.strip.len() > STRIP {
                self.strip.pop_front();
            }
            self.game.frame(&f);
        }
        if self.game.rounds.len() != self.judged {
            self.judged = self.game.rounds.len();
            if let (Kind::Sequence(steps), Some(r)) = (&self.game.drill.kind, self.game.rounds.last()) {
                self.safe = chances(steps, &self.clock, samples, map, r.span, now, &turn);
            }
        }
    }

    /// Lets the simulated controllers of the demo play along, with a mistake now and then.
    pub fn act_out(&mut self, map: &[Vec<u8>], position: impl Fn(f32, f32) -> Stick) {
        if let Some(script) = self.script(map, position) {
            demo::perform(script);
        }
    }

    /// What the simulated player does next, if that has changed.
    fn script(&mut self, map: &[Vec<u8>], position: impl Fn(f32, f32) -> Stick) -> Option<Vec<(Instant, PadState)>> {
        let m = &self.game;
        let Phase::Act { from, .. } = m.phase else {
            // Hands off until the next round.
            let rest = PadState { left: position(0.0, 0.0), right: position(0.0, 0.0), ..Default::default() };
            return (!matches!(m.phase, Phase::Pause { .. })).then(|| if self.done() { Vec::new() } else { vec![(self.clock.time_of(0), rest)] });
        };
        let id = (m.rounds.len(), m.leading());
        if self.acted == Some(id) {
            return None;
        }
        let (steps, marks) = m.progress();
        if !marks.is_empty() {
            return None;
        }
        let sloppy = id.0 % 5 == 3;
        // A shield that the drill wants to see released stays up from the lead on.
        let let_go = |s: &[Step]| matches!(s.first(), Some(s) if matches!(s.what, What::Release(_)));
        let keep = m.leading() && matches!(&m.drill.kind, Kind::React { cues, .. } if cues.iter().any(|c| let_go(&c.steps)));
        let (mut n, mut side) = (from as f64 + 0.5, 1.0f32);
        let mut times: Vec<f64> = Vec::new();
        let hand = if id.0.is_multiple_of(2) { 1.0f32 } else { -1.0 };
        let mut first = PadState { left: position(0.0, 0.0), right: position(0.0, 0.0), ..Default::default() };
        if let_go(steps) {
            map.iter().enumerate().filter(|(i, _)| practice::SHIELD >> i & 1 == 1).filter_map(|(_, b)| b.first()).for_each(|b| first.set(*b, true));
            (first.lt, first.rt) = (f32::from(u8::from(first.pressed(btn::L2))), f32::from(u8::from(first.pressed(btn::R2))));
        }
        // From now on, because the round may only start in a moment.
        let mut script = vec![(self.clock.time_of(0), first)];
        let mut dir = 5u8;
        for (i, s) in steps.iter().enumerate() {
            let free = if s.max >= 30 && s.min < 14 { 14.0 } else { 0.0 };
            if let Some(base) = s.since.checked_sub(1).and_then(|back| times.iter().rev().nth(back + 1)) {
                n = *base;
            }
            // Too late by two frames. Steps without a real limit go wrong in their movement instead.
            let late = if sloppy && i + 1 == steps.len() && s.max < 100 { (s.max - s.min) as f64 + 2.0 } else { 0.0 };
            n += (s.min as f64 + free + late).max(match i {
                0 => 1.0,
                // The stick needs a frame for every direction.
                _ if matches!(s.what, What::Dir(_)) && matches!(steps[i - 1].what, What::Dir(_)) => 1.0,
                // In the same frame it would take the place of the step before.
                _ if matches!(s.what, What::Check(_)) && s.max > 0 => 1.0,
                _ => 0.0,
            });
            times.push(n);
            // The same direction twice needs a neutral stick in between.
            if matches!(s.what, What::Dir(d) if d.contains(&dir)) && i > 0 {
                script.push((self.clock.time_of(n as i64) + Duration::from_millis(4), PadState { left: position(0.0, 0.0), right: position(0.0, 0.0), ..Default::default() }));
                n += 2.0;
            }
            let mut state = PadState::default();
            let mut press = |a: Acts| map.iter().enumerate().filter(|(i, _)| a >> i & 1 == 1).filter_map(|(_, b)| b.first()).for_each(|b| state.set(*b, true));
            let (mut stick, mut c) = ((0.0, 0.0), (0.0, 0.0));
            match s.what {
                What::Press(a) => press(a),
                What::OneOf(a) => press(1 << a.trailing_zeros()),
                What::With(d, a) | What::Hold(d, a) => {
                    press(a);
                    dir = d[0];
                }
                What::Dir(d) => dir = d[0],
                What::Release(_) => {}
                What::Check(_) => match s.say {
                    "Dash" | "Run" => stick = (80.0, 0.0),
                    "Dash again" => stick = (side * 80.0, 0.0),
                    "Jump" | "Second jump" => press(practice::JUMP),
                    "Shield" => press(practice::SHIELD),
                    "Stick down" => {
                        press(practice::SHIELD);
                        stick = (0.0, -80.0);
                    }
                    "Roll" => {
                        press(practice::SHIELD);
                        stick = (80.0, 0.0);
                    }
                    "Aerial" | "Throw" | "Dash throw" => press(practice::ATTACK),
                    "Fast fall" => stick = (0.0, -80.0),
                    "Stick diagonally back" => {
                        side = -side;
                        stick = (side * 60.0, 52.0);
                    }
                    "C-stick to the side" => c = (80.0, 0.0),
                    "Stick to the other side" => stick = (-80.0, 0.0),
                    "Forward" => stick = (80.0, 0.0),
                    "Down" => stick = (0.0, -80.0),
                    "Corner and attack" => {
                        press(practice::ATTACK);
                        stick = (56.0, -56.0);
                    }
                    "Shine" => {
                        press(practice::SPECIAL);
                        stick = (0.0, -80.0);
                    }
                    "Air dodge" => {
                        press(practice::SHIELD);
                        stick = (76.0, -24.0);
                    }
                    "Stick back" | "Stick forward" => {
                        side = -side;
                        stick = (side * 80.0, 0.0);
                    }
                    "Back air" => c = (-side * 80.0, 0.0),
                    "Special" => press(practice::SPECIAL),
                    "Dash attack" => c = (0.0, -80.0),
                    "Up smash" | "Up smash throw" => {
                        press(practice::GRAB);
                        stick = (0.0, 80.0);
                    }
                    "Shield, stick left or right" => {
                        press(practice::SHIELD);
                        stick = (hand * 80.0, 0.0);
                        // Out to the side long before the shield.
                        script.push((self.clock.time_of(n as i64 - 12), PadState { left: position(stick.0, 0.0), ..Default::default() }));
                    }
                    "Curve down the gate" => {
                        press(practice::SHIELD);
                        // 44 degrees fit all games. Brawl only leaves the range from 43.5 to 44.4.
                        let to = if sloppy { 62.0f32 } else { 44.0 };
                        let at = |degrees: f32| (hand * 80.0 * degrees.to_radians().cos(), -80.0 * degrees.to_radians().sin());
                        for i in 0..16 {
                            let (x, y) = at(to * i as f32 / 16.0);
                            let mut on_the_way = state.clone();
                            on_the_way.left = position(x, y);
                            let early = Duration::from_micros(3000 * (16 - i));
                            script.push((self.clock.time_of(n as i64) + Duration::from_millis(8) - early, on_the_way));
                        }
                        stick = at(to);
                    }
                    _ => {}
                },
            }
            if !matches!(s.what, What::Check(_)) && dir != 5 {
                let x = (i32::from((dir - 1) % 3) - 1) as f32;
                stick = (x * 80.0, (i32::from((dir - 1) / 3) - 1) as f32 * 80.0);
            }
            (state.left, state.right) = (position(stick.0, stick.1), position(c.0, c.1));
            state.lt = f32::from(u8::from(state.pressed(btn::L2)));
            state.rt = f32::from(u8::from(state.pressed(btn::R2)));
            let at = self.clock.time_of(n as i64) + Duration::from_millis(8);
            script.push((at, state.clone()));
            // Two presses of the same button need a release between them.
            let buttons = state.buttons;
            state.buttons = 0;
            (state.lt, state.rt) = (0.0, 0.0);
            let until = steps.get(i + 1).map_or(4, |s| if matches!(s.what, What::Dir(_)) { 1 } else { s.min.clamp(1, 3) });
            // The shield stays up until the curve is done.
            let hold = keep || steps.get(i + 1).is_some_and(|s| matches!(s.say, "Curve down the gate" | "Stick down" | "Roll" | "Hold the shield"));
            if buttons != 0 && until >= 1 && !hold {
                script.push((at + Duration::from_secs_f64(until as f64 * 0.6 / 60.0), state));
            }
        }
        if !keep {
            script.push((self.clock.time_of(n as i64 + 12), PadState { left: position(0.0, 0.0), right: position(0.0, 0.0), ..Default::default() }));
        }
        self.acted = Some(id);
        Some(script)
    }

    pub fn show(&mut self, ui: &mut Ui, size: Vec2, names: &Names) {
        let k = pal();
        let (r, response) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.rect(r, k.radius, k.card, Stroke::new(1.0, k.line), StrokeKind::Inside);
        let now = Instant::now();
        let m = &self.game;
        let frame = self.clock.position(now);
        let floor = r.bottom() - 156.0;
        let h = (floor - r.top() - 124.0).clamp(90.0, 210.0);

        self.bars(&p, r, 1.0);
        // The floor in perspective.
        for i in 0..9 {
            let x = (i as f32 - 4.0) / 4.0;
            p.line_segment([pos2(r.center().x + x * r.width() * 0.30, floor - 8.0), pos2(r.center().x + x * r.width() * 0.52, floor + 14.0)], Stroke::new(1.0, k.grid));
        }
        p.hline(r.x_range().shrink(18.0), floor, Stroke::new(1.5, k.rim));

        let (you, foe) = self.poses(m);
        let dt = now.saturating_duration_since(self.drawn).as_secs_f32().min(0.1);
        self.drawn = now;
        let speed = 1.0 - (-dt * 26.0).exp();
        for (now, to) in self.fighters.iter_mut().zip([you, foe]) {
            for (a, b) in now.iter_mut().zip(to) {
                a.0 += (b.0 - a.0) * speed;
                a.1 += (b.1 - a.1) * speed;
            }
        }
        let t = ui.input(|i| i.time) as f32;
        let gap = (r.width() * 0.19).min(h * 1.15);
        let spots = [pos2(r.center().x - gap, floor), pos2(r.center().x + gap, floor)];
        match self.height(&self.game, frame) {
            // Up smoothly, but down exactly in time.
            Some(up) if up < self.lift || !self.game.leading() => self.lift = up,
            Some(up) => self.lift += (up - self.lift) * (1.0 - (-dt * 9.0).exp()),
            None => self.lift *= (-dt * 14.0).exp(),
        }
        fighter(&p, spots[0], h, 1.0, &self.fighters[0], k.accent, t, self.lift * h * 0.55);
        fighter(&p, spots[1], h, -1.0, &self.fighters[1], mix(k.muted, k.card, 0.35), t + 1.7, 0.0);
        self.shot(&p, spots, h, frame);

        let m = &self.game;
        let said = self.message(&p, r, m, frame);
        steps_row(&p, Rect::from_min_max(pos2(r.left() + 18.0, floor + 22.0), pos2(r.right() - 18.0, floor + 96.0)), m, names);
        self.strip(&p, Rect::from_min_max(pos2(r.left() + 18.0, r.bottom() - 48.0), pos2(r.right() - 18.0, r.bottom() - 12.0)), names);
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, tr(&said)));
    }

    /// The height in drills that end with a landing.
    fn height(&self, m: &Match, frame: f64) -> Option<f32> {
        let Kind::React { cues, .. } = &m.drill.kind else { return None };
        let Phase::Act { cue, from } = m.phase else { return None };
        if m.leading() {
            return (cues[0].tone == Tone::Land && !m.progress().1.is_empty()).then_some(1.0);
        }
        let c = cues.get(cue).filter(|c| c.tone == Tone::Land)?;
        let all = c.steps.first()?.max.max(1) as f32;
        let t = ((frame - from as f64) as f32 / all).clamp(0.0, 1.0);
        Some(1.0 - t * t)
    }

    /// Something that flies towards the player and arrives in the frame in which the attack hits.
    fn shot(&self, p: &Painter, spots: [Pos2; 2], h: f32, frame: f64) {
        let m = &self.game;
        let (Kind::React { cues, .. }, Phase::Act { cue, from }, false) = (&m.drill.kind, m.phase, m.leading()) else { return };
        let Some(s) = cues.get(cue).filter(|c| c.tone == Tone::Danger).and_then(|c| c.steps.first()).filter(|s| s.min > 0) else { return };
        let t = (frame - from as f64) as f32 / s.max.max(1) as f32;
        if !(0.0..=1.0).contains(&t) {
            return;
        }
        let k = pal();
        let (a, b) = (spots[1] + vec2(-h * 0.36, -h * 0.70), spots[0] + vec2(h * 0.26, -h * 0.70));
        let c = a + (b - a) * t;
        let size = h * 0.075;
        for i in 1..=5 {
            let back = i as f32 * 0.035;
            if t > back {
                p.circle_filled(a + (b - a) * (t - back), size * (1.0 - i as f32 * 0.15), k.error.gamma_multiply(0.30 - i as f32 * 0.045));
            }
        }
        p.circle(c, size, mix(k.error, k.text, 0.35), Stroke::new(2.0, k.error));
        // Where it hits.
        p.circle_stroke(b, size * (1.0 + 1.6 * (1.0 - t)), Stroke::new(1.5, k.accent_hi.gamma_multiply(0.35 + 0.65 * t)));
    }

    fn poses(&self, m: &Match) -> (Pose, Pose) {
        let last = m.rounds.last().map(|r| r.outcome);
        match m.phase {
            Phase::Over { won: true } => (CHEER, DOWN),
            Phase::Over { won: false } => (DOWN, CHEER),
            Phase::Pause { .. } => match last {
                Some(o) if o.won() => (m.progress().0.last().map_or(PUNCH, |s| pose_for(s.what)), HURT),
                _ => (HURT, PUNCH),
            },
            Phase::Wait { .. } => (IDLE, IDLE),
            Phase::Act { cue, .. } => {
                let (steps, marks) = m.progress();
                let you = marks.len().checked_sub(1).and_then(|i| steps.get(i)).map_or(IDLE, |s| pose_for(s.what));
                let foe = match &m.drill.kind {
                    Kind::React { cues, .. } if !m.leading() => match cues[cue].tone {
                        Tone::Danger => KICK,
                        Tone::Go => HURT,
                        Tone::Stop | Tone::Land => GUARD,
                    },
                    _ => IDLE,
                };
                (you, foe)
            }
        }
    }

    fn bars(&self, p: &Painter, r: Rect, own: f32) {
        let k = pal();
        let m = &self.game;
        let top = r.top() + 18.0;
        let w = r.width() * 0.5 - 96.0;
        for (side, health, name, you) in [(-own, m.you, "You", true), (own, m.foe, m.drill.name, false)] {
            let inner = r.center().x + side * 78.0;
            let bar = Rect::from_two_pos(pos2(inner, top), pos2(inner + side * w, top + 16.0));
            p.rect(bar, 6, k.bg, Stroke::new(1.0, k.rim), StrokeKind::Inside);
            let full = bar.shrink(3.0);
            let len = full.width() * health.max(0) as f32 / HEALTH as f32;
            // Both bars run out towards the outside, as in the games.
            let fill = if side < 0.0 { Rect::from_min_max(pos2(full.right() - len, full.top()), full.max) } else { Rect::from_min_size(full.min, vec2(len, full.height())) };
            let color = if health * 4 <= HEALTH { k.error } else if you { k.accent } else { k.accent_hi };
            if len > 0.5 {
                p.rect_filled(fill, 4, color);
            }
            let (at, align) = if side < 0.0 { (bar.left_bottom(), Align2::LEFT_TOP) } else { (bar.right_bottom(), Align2::RIGHT_TOP) };
            p.text(at + vec2(0.0, 4.0), align, tr(name), semibold(13.5), k.text);
        }
        p.text(pos2(r.center().x, top - 6.0), Align2::CENTER_TOP, tr(m.score.to_string()), semibold(25.0), k.text);
        let below = if m.streak > 1 { format!("{} in a row", m.streak) } else { "points".into() };
        p.text(pos2(r.center().x, top + 24.0), Align2::CENTER_TOP, tr(below), regular(12.5), if m.streak > 1 { k.accent_hi } else { k.muted });
    }

    /// The large text in the middle and the strike that comes in. Returns what a screen reader says.
    #[allow(clippy::too_many_arguments)]
    fn message(&self, p: &Painter, r: Rect, m: &Match, frame: f64) -> String {
        let k = pal();
        // The winner raises the arms, so the result stands a little higher.
        let c = pos2(r.center().x, r.top() + if m.over() { 79.0 } else { 88.0 });
        let big = |text: &str, color: Color32| {
            // Fits between the edges, whatever it says.
            let size = (r.width() * 0.94 / text.chars().count().max(1) as f32 * 1.75).clamp(17.0, 36.0);
            p.text(c, Align2::CENTER_CENTER, tr(text), semibold(size), color);
        };
        let below = |text: &str| {
            p.text(c + vec2(0.0, 27.0), Align2::CENTER_CENTER, tr(text), regular(14.0), k.muted);
        };
        match m.phase {
            Phase::Over { won } => {
                let text = if won { "You win" } else { "You lose" };
                big(text, if won { k.accent_hi } else { k.error });
                let g = &self.game;
                below(&format!(
                    "Rank {}, {:.0}% hit, best streak {}{}",
                    g.rank(),
                    g.accuracy().unwrap_or(0.0) * 100.0,
                    g.best_streak,
                    if self.record { ", new best score" } else { "" }
                ));
                text.into()
            }
            Phase::Wait { .. } => {
                let text = if m.rounds.is_empty() { "Get ready" } else { "" };
                big(text, k.muted);
                text.into()
            }
            Phase::Pause { .. } => {
                let o = m.rounds.last().map_or(Outcome::Missed, |r| r.outcome);
                big(&o.text(), if o.won() { k.accent_hi } else { k.error });
                o.text()
            }
            Phase::Act { cue, from } => match &m.drill.kind {
                Kind::Sequence(_) => {
                    big("Your turn", k.text);
                    "Your turn".into()
                }
                Kind::React { cues, .. } if !m.leading() => {
                    let x = &cues[cue];
                    let ink = match x.tone {
                        Tone::Danger => k.error,
                        Tone::Go | Tone::Land => k.accent_hi,
                        Tone::Stop => k.muted,
                    };
                    big(x.show, ink);
                    if let Some(s) = x.steps.first().filter(|_| m.progress().1.is_empty()) {
                        // The time that is left.
                        let all = s.max.max(1) as f32;
                        let left = 1.0 - ((frame - from as f64) as f32 / all).clamp(0.0, 1.0);
                        let bar = Rect::from_center_size(c + vec2(0.0, 28.0), vec2(220.0 * left, 5.0));
                        p.rect_filled(bar, 2, ink);
                    }
                    x.show.into()
                }
                Kind::React { .. } => {
                    big("Start", k.text);
                    "Start".into()
                }
            },
        }
    }

    /// The last frames as cells with the inputs in them.
    fn strip(&self, p: &Painter, r: Rect, names: &Names) {
        let k = pal();
        p.rect(r, 6, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
        let w = r.width() / STRIP as f32;
        let offset = STRIP - self.strip.len();
        // The names come last, so that no cell covers them.
        let mut labels = Vec::new();
        let mut free = 0.0;
        for (i, f) in self.strip.iter().enumerate() {
            let x = r.left() + (offset + i) as f32 * w;
            let cell = Rect::from_min_max(pos2(x + 0.5, r.top() + 2.0), pos2(x + w - 0.5, r.bottom() - 2.0));
            if f.dir != 5 {
                p.rect_filled(Rect::from_min_max(pos2(cell.left(), cell.bottom() - 7.0), cell.max), 1, k.accent_dim);
            }
            if f.held != 0 {
                p.rect_filled(Rect::from_min_max(cell.min, pos2(cell.right(), cell.top() + 8.0)), 1, k.pressed);
            }
            if f.down != 0 {
                p.rect_filled(cell, 1, k.accent);
                let text = short(names, f.down);
                if x > free {
                    let t = p.layout_no_wrap(tr(text), semibold(11.0), k.text);
                    free = x + w + t.size().x + 6.0;
                    labels.push((pos2(x + w + 2.0, r.center().y - t.size().y / 2.0), t));
                }
            }
            let last = i.checked_sub(1).map_or(5, |i| self.strip[i].dir);
            if f.dir != last && f.dir != 5 {
                arrow(p, pos2(cell.center().x, cell.bottom() - 4.0), 4.5, f.dir, k.accent_hi);
            }
        }
        for (at, t) in labels {
            p.rect_filled(Rect::from_min_size(at, t.size()).expand2(vec2(1.5, 0.0)).intersect(r.shrink(2.0)), 2, k.bg);
            p.galley(at, t, k.text);
        }
    }

    /// How sure the last attempt was, for the box next to the arena.
    pub fn safety(&self) -> &[(Outcome, f32)] {
        &self.safe
    }
}

fn short(names: &Names, a: Acts) -> String {
    let list: Vec<&str> = names.acts.iter().enumerate().filter(|(i, _)| a >> i & 1 == 1).map(|(_, n)| n[0].as_str()).collect();
    list.join("+")
}

/// An arrow for a direction as on a number pad, or a dot for neutral.
pub fn arrow(p: &Painter, c: Pos2, r: f32, dir: u8, color: Color32) {
    if dir == 5 || dir == 0 {
        p.circle_stroke(c, r * 0.45, Stroke::new((r * 0.22).max(1.0), color));
        return;
    }
    let (x, y) = (i32::from((dir - 1) % 3) - 1, i32::from((dir - 1) / 3) - 1);
    let d = vec2(x as f32, -y as f32).normalized();
    let side = d.rot90();
    let at = |a: f32, b: f32| c + d * a * r + side * b * r;
    p.add(Shape::convex_polygon(vec![at(-0.9, -0.22), at(0.15, -0.22), at(0.15, 0.22), at(-0.9, 0.22)], color, Stroke::NONE));
    p.add(Shape::convex_polygon(vec![at(0.1, -0.68), at(1.0, 0.0), at(0.1, 0.68)], color, Stroke::NONE));
}

/// The direction to draw for a set of accepted ones.
fn main_direction(d: &[u8]) -> Option<u8> {
    match d {
        [] => None,
        // Any crouching or any standing direction.
        [1, 2, ..] | [2, 1, ..] => Some(2),
        // Standing, no matter how.
        _ if d.len() > 4 || d.len() > 1 && d[0] == 5 => None,
        _ => d.first().copied(),
    }
}

/// The steps of the current round as a row of keys. Done ones show their frames.
fn steps_row(p: &Painter, r: Rect, m: &Match, names: &Names) {
    let (steps, marks) = m.progress();
    keys(p, r, steps, names, marks.len(), |i| marks.get(i).map(|m| (m.gap, m.ok)), matches!(m.phase, Phase::Act { .. }));
}

/// Draws steps as keys, centered in `r`.
pub fn keys(p: &Painter, r: Rect, steps: &[Step], names: &Names, done: usize, mark: impl Fn(usize) -> Option<(i64, bool)>, live: bool) {
    let k = pal();
    if steps.is_empty() {
        if live {
            p.text(r.center(), Align2::CENTER_CENTER, tr("Do nothing"), semibold(18.0), k.muted);
        }
        return;
    }
    let n = steps.len() as f32;
    let gap = 7.0;
    let wide = steps.iter().any(|s| matches!(s.what, What::Check(_)));
    let w = ((r.width() - gap * (n - 1.0)) / n).min(if wide { 132.0 } else { 76.0 });
    let left = r.center().x - (w * n + gap * (n - 1.0)) / 2.0;
    for (i, s) in steps.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(left + i as f32 * (w + gap), r.top()), vec2(w, 48.0));
        let result = mark(i);
        let (fill, line, ink) = match result {
            Some((_, true)) => (k.accent_dim, k.accent, k.text),
            Some((_, false)) => (mix(k.card, k.error, 0.18), k.error, k.text),
            None if live && i == done => (k.raised, k.accent_hi, k.text),
            None => (k.raised, k.line, k.muted),
        };
        p.rect(cell, k.control_radius.min(9), fill, Stroke::new(if live && i == done { 2.0 } else { 1.0 }, line), StrokeKind::Inside);
        let text = |at: Pos2, t: &str, size: f32, color: Color32| {
            let mut font = semibold(size);
            let width = p.layout_no_wrap(tr(t), font.clone(), color).size().x;
            let k = ((w - 16.0) / width).min(1.0);
            // A long text gets two lines before it gets too small to read.
            if k < 0.8 && tr(t).contains(' ') {
                font.size = (size * k * 1.7).min(13.0);
                let mut job = text::LayoutJob::simple(tr(t).to_string(), font, color, w - 12.0);
                job.halign = Align::Center;
                let g = p.layout_job(job);
                p.galley(at - vec2(0.0, g.size().y / 2.0), g, color);
            } else {
                font.size *= k;
                p.text(at, Align2::CENTER_CENTER, tr(t), font, color);
            }
        };
        let c = cell.center();
        let button = |acts: Acts, any: bool| {
            let list = |j: usize| -> String {
                let all: Vec<&str> = names.acts.iter().enumerate().filter(|(i, _)| acts >> i & 1 == 1).map(|(_, n)| n[j].as_str()).collect();
                all.join(if any { " / " } else { "+" })
            };
            (list(0), list(1))
        };
        let (dir, label) = match s.what {
            What::Press(a) => (None, button(a, false)),
            What::OneOf(_) if !s.say.is_empty() => (None, (s.say.to_owned(), String::new())),
            What::OneOf(a) => (None, button(a, true)),
            What::With(d, a) | What::Hold(d, a) => (main_direction(d), button(a, false)),
            What::Release(a) => (None, (format!("Let go {}", button(a, false).0), String::new())),
            What::Dir(d) => (d.first().copied(), Default::default()),
            What::Check(_) => (None, (s.say.to_owned(), String::new())),
        };
        match (dir, label.0.is_empty()) {
            (Some(d), true) => arrow(p, c, 12.0, d, ink),
            (Some(d), false) => {
                arrow(p, c - vec2(0.0, 11.0), 9.0, d, ink);
                text(c + vec2(0.0, 11.0), &label.0, 14.0, ink);
            }
            (None, _) if label.1.is_empty() || label.1 == label.0 => text(c, &label.0, 15.0, ink),
            (None, _) => {
                text(c - vec2(0.0, 8.0), &label.0, 16.0, ink);
                text(c + vec2(0.0, 12.0), &label.1, 11.5, k.muted);
            }
        }
        // The window, and the real distance once it is done.
        let window = |s: &Step| if s.min == s.max { format!("{} f", s.min) } else { format!("{} to {} f", s.min, s.max) };
        let below = cell.center_bottom() + vec2(0.0, 13.0);
        match result {
            Some((gap, ok)) if i > 0 || s.min != 0 => text(below, &format!("{gap} f"), 13.0, if ok { k.accent_hi } else { k.error }),
            _ if i > 0 && s.max < 60 => text(below, &window(s), 11.5, k.muted),
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn fighter(p: &Painter, base: Pos2, h: f32, facing: f32, pose: &Pose, color: Color32, t: f32, lift: f32) {
    // Breathing moves everything above the feet a little.
    let breath = (t * 2.6).sin() * 0.008;
    let at = |i: usize| {
        let (x, y) = pose[i];
        base - vec2(0.0, lift) + vec2(x * facing, -(y + breath * y)) * h
    };
    let [head, neck, hip, ef, hf, eb, hb, kf, ff, kb, fb] = std::array::from_fn(at);
    let limb = |a: Pos2, b: Pos2, w: f32, c: Color32| {
        p.line_segment([a, b], Stroke::new(w * h, c));
        for q in [a, b] {
            p.circle_filled(q, w * h / 2.0, c);
        }
    };
    let far = mix(color, pal().card, 0.35);
    p.add(Shape::ellipse_filled(base + vec2(0.0, 3.0), vec2(h * 0.30, h * 0.030), pal().bg.gamma_multiply(0.7)));
    limb(neck, eb, 0.062, far);
    limb(eb, hb, 0.056, far);
    limb(hip, kb, 0.085, far);
    limb(kb, fb, 0.070, far);
    limb(neck, hip, 0.150, color);
    limb(hip, kf, 0.092, color);
    limb(kf, ff, 0.074, color);
    limb(fb, fb + vec2(facing * h * 0.06, 0.0), 0.045, far);
    limb(ff, ff + vec2(facing * h * 0.07, 0.0), 0.048, color);
    limb(neck, ef, 0.068, color);
    limb(ef, hf, 0.060, color);
    p.circle_filled(head, h * 0.068, color);
}

/// The best results of a drill in one line.
pub fn best_line(b: Option<&crate::drill::Best>) -> String {
    match b {
        Some(b) if b.plays > 0 => {
            let rank = if b.rank.is_empty() { String::new() } else { format!(", rank {}", b.rank) };
            format!("Best {}{rank}, streak {}, won {} of {}", b.score, b.streak, b.wins, b.plays)
        }
        _ => "Not played yet".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Smash;
    use crate::smash::Game;

    #[test]
    fn the_demo_wins_every_drill() {
        let scale = crate::smash::Scale::Full;
        let mut lost = Vec::new();
        for (game, character) in [
            (Game::Smash64, "Ness"), (Game::Melee, "Fox"), (Game::Brawl, "Fox"), (Game::ProjectPlus, "Fox"), (Game::ProjectPlus, "Ness"), (Game::Smash4, "Fox"), (Game::Ultimate, "Kazuya"),
        ] {
            let s = Smash { game, ..Default::default() };
            let map = s.map();
            let drills = practice::drills(game, character, true, 3);
            // Some drills choose their cues at random, so each one gets several orders.
            for (drill, seed) in drills.iter().flat_map(|d| (1..=6).map(move |seed| (d.clone(), seed * 7919))) {
                let name = format!("{game:?} {character} {}, seed {seed}", drill.name);
                let (mut play, start) = (Play::new(drill.clone(), practice::HZ), Instant::now());
                play.game = Match::new(drill, seed);
                let (mut samples, mut script) = (Samples::default(), Vec::<(Instant, PadState)>::new());
                // 250 reports and about 60 pictures per second, for at most a minute.
                for t in (0..60_000u64).step_by(4) {
                    let at = start + Duration::from_millis(t);
                    let now = script.iter().rev().find(|m| m.0 <= at).map_or(PadState::default(), |m| m.1.clone());
                    samples.push(at, now.buttons, now.left, now.right);
                    if t % 16 == 0 {
                        play.update(at, &samples, &map, |f| practice::in_units(game, scale, f));
                        script = play.script(&map, |a, b| Stick { x: scale.position(a), y: scale.position(b) }).unwrap_or(script);
                    }
                    if play.done() {
                        break;
                    }
                }
                if play.game.phase != (Phase::Over { won: true }) {
                    lost.push(format!("{name}: {:?}", play.game.rounds.iter().map(|r| r.outcome).collect::<Vec<_>>()));
                }
            }
        }
        assert!(lost.is_empty(), "{}", lost.join("\n"));
    }
}
