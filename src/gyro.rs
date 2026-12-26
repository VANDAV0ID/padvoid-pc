//! Orientation and quality of a controller's gyroscope.
//!
//! Axes follow the DualSense: x points right, y up and z towards the player.

use crate::model::Motion;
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
}

#[derive(Clone, Debug)]
pub struct Gyro {
    pub q: Quat,
    /// Fastest turn seen, in degrees per second.
    pub peak: f32,
    pub still: Option<Stillness>,
    /// Subtract the drift that was measured at rest.
    pub correct_drift: bool,
    last: Option<Instant>,
    fresh: bool,
    window: Option<(Instant, u32, V3, V3)>,
}

impl Default for Gyro {
    fn default() -> Self {
        Self {
            q: [1.0, 0.0, 0.0, 0.0],
            peak: 0.0,
            still: None,
            correct_drift: true,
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
        let g = length(m.accel);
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
        let (start, n, sum, squares) = self.window.get_or_insert((at, 0, [0.0; 3], [0.0; 3]));
        *n += 1;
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
                self.still = Some(Stillness { drift, noise });
            }
            self.window = None;
        }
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
        assert!((s.drift[1] - 1.5).abs() < 1e-3 && s.noise < 0.01);
        g.recenter();
        run(&mut g, t, 10_000, [0.0, 1.5, 0.0], FLAT);
        assert!(rotate(g.q, [1.0, 0.0, 0.0])[0] > 0.999);
    }
}
