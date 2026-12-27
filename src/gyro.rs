//! Orientation and quality of a controller's gyroscope.
//!
//! Axes follow the DualSense: x points right, y up and z towards the player.

use crate::model::Motion;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

type V3 = [f32; 3];
/// w, x, y, z.
type Quat = [f32; 4];

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn length(a: V3) -> f32 {
    a.iter().map(|x| x * x).sum::<f32>().sqrt()
}

fn normalize(q: Quat) -> Quat {
    let n = q.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    q.map(|x| x / n)
}

/// Turns a vector from the controller's frame into the room's frame.
pub fn rotate(q: Quat, v: V3) -> V3 {
    let u = [q[1], q[2], q[3]];
    let t = cross(u, v).map(|x| 2.0 * x);
    let c = cross(u, t);
    [0, 1, 2].map(|i| v[i] + q[0] * t[i] + c[i])
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stillness {
    /// Average reading while nothing moves, in degrees per second. A perfect gyro reads 0.
    pub drift: V3,
    pub noise: f32,
    /// What the accelerometer reads while nothing moves. Gravity should give exactly 1.
    pub pull: f32,
}

/// One moment for the curves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub at: Instant,
    /// Degrees per second, with the drift taken out.
    pub speed: V3,
}

/// How long the curves reach back.
pub const TRAIL: Duration = Duration::from_secs(5);
/// More points than that cannot be told apart in a picture.
const POINTS: Duration = Duration::from_millis(4);

#[derive(Clone, Debug)]
pub struct Gyro {
    pub q: Quat,
    /// Fastest turn seen, in degrees per second.
    pub peak: f32,
    pub still: Option<Stillness>,
    /// Subtract the drift that was measured at rest.
    pub correct_drift: bool,
    pub trail: VecDeque<Sample>,
    /// Degrees turned around the vertical since the last zero. Left is positive.
    pub around: f32,
    /// Degrees that the front went up since the last zero.
    pub raised: f32,
    /// Strongest acceleration, in multiples of gravity.
    pub shake: f32,
    last: Option<Instant>,
    fresh: bool,
    window: Option<(Instant, u32, V3, V3, f32)>,
}

impl Default for Gyro {
    fn default() -> Self {
        Self {
            q: [1.0, 0.0, 0.0, 0.0],
            peak: 0.0,
            still: None,
            correct_drift: true,
            trail: VecDeque::new(),
            around: 0.0,
            raised: 0.0,
            shake: 0.0,
            last: None,
            fresh: true,
            window: None,
        }
    }
}

impl Gyro {
    pub fn recenter(&mut self) {
        self.q = [1.0, 0.0, 0.0, 0.0];
        self.fresh = true;
    }

    /// Counts turns from here on.
    pub fn zero(&mut self) {
        (self.around, self.raised) = (0.0, 0.0);
    }

    /// Pitch, yaw and roll in degrees: front up, turned left and right side up are positive.
    pub fn angles(&self) -> V3 {
        let front = rotate(self.q, [0.0, 0.0, -1.0]);
        let (right, up) = (rotate(self.q, [1.0, 0.0, 0.0]), rotate(self.q, [0.0, 1.0, 0.0]));
        [front[1].clamp(-1.0, 1.0).asin(), (-front[0]).atan2(-front[2]), right[1].atan2(up[1])].map(f32::to_degrees)
    }

    /// Forgets the measurements but keeps the user's choice.
    pub fn reset(&mut self) {
        *self = Self { correct_drift: self.correct_drift, ..Default::default() };
    }

    pub fn update(&mut self, at: Instant, m: &Motion) {
        self.peak = self.peak.max(length(m.gyro));
        self.measure_still(at, m);
        let dt = self.last.replace(at).map_or(0.0, |l| at.saturating_duration_since(l).as_secs_f32());
        // After a pause the movement in between is unknown.
        let dt = if dt > 0.1 { 0.0 } else { dt };
        let drift = self.still.filter(|_| self.correct_drift).map_or([0.0; 3], |s| s.drift);
        let mut rate = [0, 1, 2].map(|i| (m.gyro[i] - drift[i]).to_radians());
        let speed = rate.map(f32::to_degrees);
        self.around += rotate(self.q, speed)[1] * dt;
        self.raised += speed[0] * dt;
        if self.trail.back().is_none_or(|s| at.saturating_duration_since(s.at) >= POINTS) {
            self.trail.push_back(Sample { at, speed });
            while self.trail.front().is_some_and(|s| at.saturating_duration_since(s.at) > TRAIL) {
                self.trail.pop_front();
            }
        }
        let g = length(m.accel);
        self.shake = self.shake.max(g);
        // Gravity shows which way is down, unless the controller is being shaken.
        if (0.85..1.15).contains(&g) {
            let up = m.accel.map(|x| x / g);
            let back = [self.q[0], -self.q[1], -self.q[2], -self.q[3]];
            let expected = rotate(back, [0.0, 1.0, 0.0]);
            let error = cross(up, expected);
            if std::mem::take(&mut self.fresh) {
                let c = up.iter().zip(expected).map(|(a, b)| a * b).sum::<f32>();
                let fix = if c > -0.99 { normalize([1.0 + c, error[0], error[1], error[2]]) } else { [0.0, 1.0, 0.0, 0.0] };
                self.turn(fix);
            }
            for i in 0..3 {
                rate[i] += error[i];
            }
        }
        self.turn([1.0, rate[0] * dt / 2.0, rate[1] * dt / 2.0, rate[2] * dt / 2.0]);
    }

    fn turn(&mut self, r: Quat) {
        let q = self.q;
        self.q = normalize([
            q[0] * r[0] - q[1] * r[1] - q[2] * r[2] - q[3] * r[3],
            q[0] * r[1] + q[1] * r[0] + q[2] * r[3] - q[3] * r[2],
            q[0] * r[2] - q[1] * r[3] + q[2] * r[0] + q[3] * r[1],
            q[0] * r[3] + q[1] * r[2] - q[2] * r[1] + q[3] * r[0],
        ]);
    }

    fn measure_still(&mut self, at: Instant, m: &Motion) {
        if length(m.gyro) > 8.0 {
            self.window = None;
            return;
        }
        let (start, n, sum, squares, pull) = self.window.get_or_insert((at, 0, [0.0; 3], [0.0; 3], 0.0));
        *n += 1;
        *pull += length(m.accel);
        for i in 0..3 {
            sum[i] += m.gyro[i];
            squares[i] += m.gyro[i] * m.gyro[i];
        }
        if at.saturating_duration_since(*start) >= Duration::from_secs(2) && *n >= 50 {
            let c = *n as f32;
            let drift = sum.map(|x| x / c);
            let spread = [0, 1, 2].map(|i| (squares[i] / c - drift[i] * drift[i]).max(0.0));
            let noise = (spread.iter().sum::<f32>() / 3.0).sqrt();
            // A slow, steady turn by hand is far noisier than a controller on a table.
            if noise < 0.6 {
                self.still = Some(Stillness { drift, noise, pull: *pull / c });
            }
            self.window = None;
        }
    }
}

/// The result of turning the controller around on a table: how many full turns that was, and by how
/// many percent the gyro reads too much. `None` if it was not close to a full turn.
pub fn full_turns(degrees: f32) -> Option<(u32, f32)> {
    let turns = (degrees.abs() / 360.0).round();
    let error = degrees.abs() / (turns * 360.0) - 1.0;
    (turns >= 1.0 && (error * turns).abs() < 0.12).then_some((turns as u32, error * 100.0))
}

/// Dots to aim at by turning the controller.
#[derive(Clone, Debug, Default)]
pub struct Aim {
    /// Where the pointer is, in degrees from the middle. Right and up are positive.
    pub at: [f32; 2],
    pub target: [f32; 2],
    /// How long the pointer has been on the dot, from 0 to 1.
    pub held: f32,
    /// Seconds for each dot so far.
    pub times: Vec<f32>,
    /// Way of the pointer for each dot, compared with the straight line.
    pub detours: Vec<f32>,
    running: bool,
    before: Option<[f32; 2]>,
    since: Option<Instant>,
    last: Option<Instant>,
    way: f32,
    straight: f32,
}

impl Aim {
    pub const DOTS: usize = 10;
    /// Radius of a dot in degrees.
    pub const SIZE: f32 = 1.7;
    /// The pointer has to stay on the dot for this long, in seconds.
    const HOLD: f32 = 0.25;

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn start(&mut self, now: Instant, wide: f32) {
        *self = Self { running: true, since: Some(now), ..Default::default() };
        self.next(wide);
    }

    pub fn stop(&mut self) {
        self.running = false;
    }

    fn next(&mut self, wide: f32) {
        // Always the same dots, so that two rounds can be compared.
        const PLACES: [(f32, f32); Aim::DOTS] =
            [(0.7, 0.5), (-0.6, 0.6), (-0.8, -0.5), (0.5, -0.7), (0.0, 0.7), (0.85, -0.1), (-0.85, 0.1), (0.2, -0.75), (-0.3, 0.2), (0.6, 0.75)];
        let (x, y) = PLACES[self.times.len() % Self::DOTS];
        self.target = [x * wide / 2.0, y * wide * Self::RATIO / 2.0];
        self.straight = (self.target[0] - self.at[0]).hypot(self.target[1] - self.at[1]) - Self::SIZE;
        (self.way, self.held) = (0.0, 0.0);
    }

    /// Height of the field as a share of its width.
    pub const RATIO: f32 = 0.42;

    /// Takes the turned angles of the gyro. `wide` is the width of the field in degrees.
    pub fn update(&mut self, now: Instant, around: f32, raised: f32, wide: f32) {
        let turned = [-around, raised];
        let before = self.before.replace(turned).unwrap_or(turned);
        let dt = self.last.replace(now).map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32());
        let step = [turned[0] - before[0], turned[1] - before[1]];
        let edge = [wide / 2.0, wide * Self::RATIO / 2.0];
        for i in 0..2 {
            // A jump comes from setting the angles to zero.
            if step[i].abs() < 90.0 {
                self.at[i] = (self.at[i] + step[i]).clamp(-edge[i], edge[i]);
            }
        }
        if !self.running {
            return;
        }
        self.way += step[0].hypot(step[1]);
        if (self.at[0] - self.target[0]).hypot(self.at[1] - self.target[1]) > Self::SIZE {
            self.held = 0.0;
            return;
        }
        self.held += dt / Self::HOLD;
        if self.held >= 1.0 {
            let since = self.since.replace(now).unwrap_or(now);
            self.times.push(now.saturating_duration_since(since).as_secs_f32());
            self.detours.push((self.way / self.straight.max(1.0)).max(1.0));
            self.running = self.times.len() < Self::DOTS;
            if self.running {
                self.next(wide);
            }
        }
    }

    pub fn center(&mut self) {
        self.at = [0.0; 2];
    }

    pub fn average(&self) -> Option<f32> {
        (!self.times.is_empty()).then(|| self.times.iter().sum::<f32>() / self.times.len() as f32)
    }

    /// How much longer the way was than needed, in percent.
    pub fn detour(&self) -> Option<f32> {
        (!self.detours.is_empty()).then(|| (self.detours.iter().sum::<f32>() / self.detours.len() as f32 - 1.0) * 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAT: V3 = [0.0, 1.0, 0.0];

    fn run(g: &mut Gyro, start: Instant, ms: u32, gyro: V3, accel: V3) -> Instant {
        for i in 1..=ms / 4 {
            g.update(start + Duration::from_millis(4) * i, &Motion { gyro, accel });
        }
        start + Duration::from_millis(u64::from(ms))
    }

    #[test]
    fn a_quarter_turn_is_a_quarter_turn() {
        let mut g = Gyro::default();
        let t = run(&mut g, Instant::now(), 4, [0.0; 3], FLAT);
        run(&mut g, t, 1000, [0.0, 90.0, 0.0], FLAT);
        // Turning left moves the right-hand side away from the player.
        let right = rotate(g.q, [1.0, 0.0, 0.0]);
        assert!(right[2] < -0.99 && right[0].abs() < 0.05, "{right:?}");
        assert_eq!(g.peak, 90.0);
    }

    #[test]
    fn angles_and_full_turns_have_the_right_sign() {
        let mut g = Gyro::default();
        let t = run(&mut g, Instant::now(), 4, [0.0; 3], FLAT);
        let t = run(&mut g, t, 1000, [0.0, 90.0, 0.0], FLAT);
        let [pitch, yaw, roll] = g.angles();
        assert!((yaw - 90.0).abs() < 1.0 && pitch.abs() < 1.0 && roll.abs() < 1.0, "{pitch} {yaw} {roll}");
        assert!((g.around - 90.0).abs() < 1.0, "{}", g.around);
        run(&mut g, t, 3000, [0.0, 90.0, 0.0], FLAT);
        let (turns, error) = full_turns(g.around).unwrap();
        assert!(turns == 1 && error.abs() < 0.5, "{turns} {error}");
        assert!(g.trail.len() > 900 && g.shake == 1.0);
        assert_eq!((full_turns(200.0), full_turns(-352.8).map(|t| (t.0, t.1.round()))), (None, Some((1, -2.0))));
        // Front up.
        let mut g = Gyro::default();
        let s = 0.5f32.sqrt();
        g.update(Instant::now(), &Motion { gyro: [0.0; 3], accel: [0.0, s, -s] });
        assert!((g.angles()[0] - 45.0).abs() < 1.0 || (g.angles()[0] + 45.0).abs() < 1.0, "{:?}", g.angles());
    }

    #[test]
    fn a_straight_way_to_every_dot_has_no_detour() {
        let (start, wide) = (Instant::now(), 40.0);
        let mut a = Aim::default();
        a.update(start, 0.0, 0.0, wide);
        a.start(start, wide);
        a.update(start, 0.0, 0.0, wide);
        let (mut turned, mut ms) = ([0.0f32; 2], 0u64);
        while a.running() && ms < 60_000 {
            ms += 4;
            let (dx, dy) = (a.target[0] - a.at[0], a.target[1] - a.at[1]);
            let l = dx.hypot(dy).max(0.01);
            let step = l.min(0.3);
            turned = [turned[0] - dx / l * step, turned[1] + dy / l * step];
            a.update(start + Duration::from_millis(ms), turned[0], turned[1], wide);
        }
        assert_eq!(a.times.len(), Aim::DOTS);
        assert!(a.detour().unwrap() < 15.0 && a.average().unwrap() < 1.0, "{:?} {:?}", a.detour(), a.average());
        // Setting the angles to zero must not move the pointer.
        let at = a.at;
        a.update(start + Duration::from_secs(99), turned[0] + 500.0, turned[1], wide);
        assert_eq!(a.at, at);
    }

    #[test]
    fn gravity_sets_the_tilt_at_once_and_corrects_it_later() {
        let mut g = Gyro::default();
        let tilted = [0.5f32.sqrt(), 0.5f32.sqrt(), 0.0];
        g.update(Instant::now(), &Motion { gyro: [0.0; 3], accel: tilted });
        let up = rotate(g.q, tilted);
        assert!(up[1] > 0.999, "{up:?}");
        run(&mut g, Instant::now(), 8000, [0.0; 3], FLAT);
        assert!(rotate(g.q, FLAT)[1] > 0.999);
    }

    #[test]
    fn drift_is_measured_at_rest_and_removed() {
        let mut g = Gyro::default();
        let t = run(&mut g, Instant::now(), 2200, [0.0, 1.5, 0.0], FLAT);
        let s = g.still.unwrap();
        assert!((s.drift[1] - 1.5).abs() < 1e-3 && s.noise < 0.01 && (s.pull - 1.0).abs() < 1e-3);
        g.recenter();
        run(&mut g, t, 10_000, [0.0, 1.5, 0.0], FLAT);
        assert!(rotate(g.q, [1.0, 0.0, 0.0])[0] > 0.999);
    }
}
