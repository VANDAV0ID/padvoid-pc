//! The figure on the Speedrunning Tech page. It uses the limbs of the figures in the arena.

use super::arena::{JOINTS, Pose, fighter};
use crate::speedtech::lego::Leg;
use crate::speedtech::mario::Act;
use eframe::egui::*;
use std::f32::consts::{PI, TAU};

// Head, neck, hip, front elbow and hand, back elbow and hand, front knee and foot, back knee and foot.
const STAND: Pose = [(0.03, 0.92), (0.0, 0.78), (-0.02, 0.47), (0.10, 0.62), (0.16, 0.48), (-0.10, 0.62), (-0.12, 0.47), (0.06, 0.25), (0.07, 0.0), (-0.07, 0.25), (-0.10, 0.0)];
const UP: Pose = [(0.08, 0.93), (0.05, 0.79), (0.0, 0.50), (0.20, 0.90), (0.23, 1.12), (-0.12, 0.64), (-0.16, 0.50), (0.17, 0.38), (0.10, 0.18), (-0.06, 0.25), (-0.18, 0.08)];
const FALL: Pose = [(0.05, 0.92), (0.03, 0.78), (0.0, 0.49), (0.18, 0.84), (0.30, 0.94), (-0.16, 0.84), (-0.27, 0.94), (0.13, 0.29), (0.10, 0.06), (-0.08, 0.27), (-0.17, 0.08)];
const LONG: Pose = [(0.27, 0.74), (0.17, 0.65), (-0.12, 0.48), (0.36, 0.72), (0.53, 0.76), (0.30, 0.60), (0.46, 0.62), (0.05, 0.32), (-0.14, 0.22), (-0.32, 0.36), (-0.50, 0.34)];
const DIVE: Pose = [(0.42, 0.40), (0.28, 0.36), (-0.04, 0.34), (0.44, 0.33), (0.62, 0.36), (0.42, 0.26), (0.60, 0.27), (-0.24, 0.31), (-0.44, 0.33), (-0.24, 0.24), (-0.43, 0.22)];
const FLAT: Pose = [(0.40, 0.16), (0.26, 0.11), (-0.06, 0.09), (0.42, 0.08), (0.60, 0.07), (0.40, 0.05), (0.57, 0.04), (-0.26, 0.08), (-0.46, 0.10), (-0.26, 0.05), (-0.44, 0.04)];
const SIT: Pose = [(-0.22, 0.52), (-0.18, 0.39), (-0.08, 0.11), (-0.04, 0.30), (0.08, 0.36), (-0.30, 0.24), (-0.34, 0.06), (0.14, 0.24), (0.38, 0.10), (0.12, 0.14), (0.34, 0.03)];
const SQUAT: Pose = [(0.07, 0.58), (0.03, 0.46), (-0.09, 0.22), (0.16, 0.38), (0.22, 0.22), (0.08, 0.34), (0.12, 0.18), (0.14, 0.30), (0.09, 0.0), (0.0, 0.24), (-0.14, 0.0)];
const KICK: Pose = [(-0.16, 0.86), (-0.12, 0.73), (0.0, 0.49), (0.02, 0.62), (0.10, 0.74), (-0.24, 0.62), (-0.20, 0.48), (0.26, 0.56), (0.50, 0.62), (0.05, 0.28), (-0.06, 0.12)];
const PUNCH: Pose = [(0.14, 0.88), (0.08, 0.76), (0.0, 0.46), (0.29, 0.75), (0.50, 0.77), (0.0, 0.62), (0.08, 0.70), (0.18, 0.25), (0.20, 0.0), (-0.15, 0.24), (-0.27, 0.0)];
const WALL: Pose = [(0.10, 0.86), (0.06, 0.73), (-0.10, 0.48), (0.22, 0.86), (0.30, 1.00), (0.20, 0.66), (0.30, 0.74), (0.14, 0.46), (0.30, 0.40), (0.06, 0.30), (0.28, 0.18)];
const HURT: Pose = [(-0.20, 0.84), (-0.13, 0.73), (0.02, 0.46), (0.02, 0.84), (0.17, 0.92), (-0.26, 0.62), (-0.32, 0.50), (0.18, 0.32), (0.30, 0.20), (0.02, 0.24), (0.14, 0.08)];
const BALL: Pose = [(0.16, 0.56), (0.10, 0.62), (-0.14, 0.40), (0.20, 0.44), (0.17, 0.28), (0.16, 0.40), (0.12, 0.26), (0.14, 0.40), (0.02, 0.20), (0.10, 0.36), (-0.02, 0.18)];
const SLAM: Pose = [(0.18, 0.80), (0.10, 0.68), (-0.04, 0.44), (0.28, 0.58), (0.36, 0.36), (0.20, 0.54), (0.32, 0.34), (0.10, 0.36), (-0.02, 0.20), (-0.14, 0.32), (-0.30, 0.30)];

/// Swings arms and legs. A full turn of `t` is two steps.
fn run(t: f32, lean: f32) -> Pose {
    let hip = (-0.02, 0.46);
    let neck = (0.02 + 0.13 * lean, 0.76 - 0.02 * lean);
    let leg = |t: f32| {
        let a = t.sin() * (0.35 + 0.40 * lean);
        // The knee bends while the leg comes forward.
        let bend = (t.cos().max(0.0) * 1.3 + 0.15) * (0.4 + 0.6 * lean);
        let knee = (hip.0 + a.sin() * 0.23, hip.1 - a.cos() * 0.23);
        (knee, (knee.0 + (a - bend).sin() * 0.23, (knee.1 - (a - bend).cos() * 0.23).max(0.0)))
    };
    let arm = |t: f32| {
        let a = t.sin() * (0.30 + 0.55 * lean);
        let elbow = (neck.0 + a.sin() * 0.17, neck.1 - 0.02 - a.cos() * 0.17);
        (elbow, (elbow.0 + (a + 1.1).sin() * 0.16, elbow.1 - (a + 1.1).cos() * 0.16))
    };
    let ((kf, ff), (kb, fb)) = (leg(t), leg(t + PI));
    let ((ef, hf), (eb, hb)) = (arm(t + PI), arm(t));
    [(neck.0 + 0.05, neck.1 + 0.14), neck, hip, ef, hf, eb, hb, kf, ff, kb, fb]
}

/// Turns a pose around its middle. Forward is positive.
fn spin(pose: Pose, turns: f32) -> Pose {
    let (s, c) = (turns * TAU).sin_cos();
    pose.map(|(x, y)| {
        let y = y - 0.42;
        (x * c + y * s, 0.42 + y * c - x * s)
    })
}

/// A figure that moves softly from one pose to the next.
#[derive(Clone, Debug)]
pub struct Runner {
    now: Pose,
    phase: f32,
}

impl Default for Runner {
    fn default() -> Self {
        Self { now: STAND, phase: 0.0 }
    }
}

pub struct Look {
    pose: Pose,
    /// Spinning poses follow exactly, the others softly.
    exact: bool,
}

fn soft(pose: Pose) -> Look {
    Look { pose, exact: false }
}

impl Runner {
    /// The pose for an action of Mario 64. `way` is the distance since the last picture, as a share
    /// of the figure's height.
    pub fn mario(&mut self, act: Act, age: f32, rise: f32, speed: f32, way: f32) -> Look {
        self.phase = (self.phase + way * 2.6).rem_euclid(TAU);
        match act {
            Act::Walk => Look { pose: run(self.phase, (speed / 32.0).clamp(0.2, 1.0)), exact: true },
            Act::Idle => soft(STAND),
            Act::Turn | Act::Brake => soft(HURT),
            Act::TurnEnd => Look { pose: run(self.phase, 0.3), exact: false },
            Act::Crouch | Act::CrouchSlide | Act::JumpLand | Act::DoubleLand | Act::OtherLand | Act::LongLand | Act::PoundLand => soft(SQUAT),
            Act::Jump | Act::WallKick | Act::Double => soft(if rise > 0.0 { UP } else { FALL }),
            Act::Triple | Act::SideFlip if age < 24.0 => Look { pose: spin(BALL, age / 12.0), exact: true },
            Act::Backflip if age < 24.0 => Look { pose: spin(BALL, -age / 16.0), exact: true },
            Act::Triple | Act::SideFlip | Act::Backflip => soft(FALL),
            Act::LongJump => soft(LONG),
            Act::SlideKick | Act::KickSlide => soft(SIT),
            Act::Dive => soft(DIVE),
            Act::DiveSlide => soft(FLAT),
            Act::Rollout => Look { pose: spin(BALL, age / 10.0), exact: true },
            Act::Kick => soft(KICK),
            Act::Punch => soft(PUNCH),
            Act::HitWall | Act::Ledge => soft(WALL),
            Act::Bonk => soft(HURT),
            Act::Pound => soft(BALL),
        }
    }

    pub fn saga(&mut self, act: Leg, age: f32, rise: f32, way: f32) -> Look {
        self.phase = (self.phase + way * 2.6).rem_euclid(TAU);
        match act {
            Leg::Ground => Look { pose: run(self.phase, 0.7), exact: true },
            Leg::Jump => soft(if rise > 0.0 { UP } else { FALL }),
            Leg::Double if age < 22.0 => Look { pose: spin(BALL, age / 22.0), exact: true },
            Leg::Double => soft(FALL),
            Leg::Lunge => soft(LONG),
            Leg::Slam => soft(SLAM),
            Leg::SlamLand => soft(SQUAT),
        }
    }

    /// Draws the figure with its feet `lift` above `base`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, p: &Painter, base: Pos2, h: f32, facing: f32, look: Look, color: Color32, dt: f32, lift: f32) {
        let speed = if look.exact { 1.0 } else { 1.0 - (-dt * 30.0).exp() };
        for i in 0..JOINTS {
            self.now[i].0 += (look.pose[i].0 - self.now[i].0) * speed;
            self.now[i].1 += (look.pose[i].1 - self.now[i].1) * speed;
        }
        fighter(p, base, h, facing, &self.now, color, 0.0, lift);
    }
}
