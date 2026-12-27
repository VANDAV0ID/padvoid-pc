//! The ring test: a ring around the stick stops it early, and the way along the ring shows whether
//! partial tilt is even in all directions.
//!
//! The reported radius is a function of the direction. Its slow waves have a meaning: one wave per
//! round is a circle beside the center, two are a stretched circle, four are a square one. What is
//! left are dips and bumps at single places.

use crate::model::Stick;

/// Five degrees each.
pub const CELLS: usize = 72;
const WIDTH: f32 = 360.0 / CELLS as f32;

#[derive(Clone, Copy, Debug, Default)]
struct Cell {
    /// Sum and number of the reports in both turning directions.
    sum: [f32; 2],
    n: [u32; 2],
    low: f32,
    high: f32,
}

#[derive(Clone, Debug)]
pub struct RingTest {
    cells: [Cell; CELLS],
    last: Option<Stick>,
    /// Degrees turned, without regard to the direction.
    turned: f32,
}

impl Default for RingTest {
    fn default() -> Self {
        Self { cells: [Cell::default(); CELLS], last: None, turned: 0.0 }
    }
}

/// All values except `average` are shares of the average.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub average: f32,
    /// Where the middle of the ring lies.
    pub offset: Stick,
    /// How much further left and right read than up and down.
    pub stretch: f32,
    /// How much further the diagonals read than the straight directions.
    pub square: f32,
    /// The deepest dip and the highest bump that are left, with their direction.
    pub dip: (f32, f32),
    pub bump: (f32, f32),
    /// Mean difference from an even circle.
    pub uneven: f32,
    /// Difference between turning left and right.
    pub direction: Option<f32>,
    /// How much the rounds differ from each other.
    pub repeat: Option<f32>,
    /// Difference from the average for each cell.
    pub line: [f32; CELLS],
}

/// Something about a result that is out of the ordinary.
#[derive(Clone, Debug, PartialEq)]
pub struct Remark {
    pub title: String,
    pub text: &'static str,
}

impl RingTest {
    pub fn update(&mut self, s: Stick) {
        let m = s.magnitude();
        let before = self.last.replace(s);
        // On the way to the ring, the stick is somewhere in the middle.
        if m < 0.12 {
            self.last = None;
            return;
        }
        let Some(b) = before else { return };
        let turn = (s.angle() - b.angle() + 540.0).rem_euclid(360.0) - 180.0;
        // Only movement around the ring counts, not pressing against it.
        if turn.abs() < 0.05 || turn.abs() > 60.0 || (m - b.magnitude()).abs() > 0.12 {
            return;
        }
        self.turned += turn.abs();
        let side = usize::from(turn > 0.0);
        let steps = (turn.abs() / WIDTH).ceil().max(1.0) as usize;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let r = b.magnitude() + (m - b.magnitude()) * t;
            let c = &mut self.cells[((b.angle() + turn * t).rem_euclid(360.0) / WIDTH) as usize % CELLS];
            if c.n == [0, 0] {
                (c.low, c.high) = (r, r);
            }
            c.sum[side] += r;
            c.n[side] += 1;
            c.low = c.low.min(r);
            c.high = c.high.max(r);
        }
    }

    pub fn laps(&self) -> f32 {
        self.turned / 360.0
    }

    pub fn coverage(&self) -> f32 {
        self.cells.iter().filter(|c| c.n != [0, 0]).count() as f32 / CELLS as f32
    }

    pub fn report(&self) -> Option<Report> {
        if self.coverage() < 0.96 || self.laps() < 1.0 {
            return None;
        }
        let mean = |c: &Cell| (c.n != [0, 0]).then(|| (c.sum[0] + c.sum[1]) / (c.n[0] + c.n[1]) as f32);
        // A missing cell takes the value of the one before it.
        let first = self.cells.iter().find_map(mean)?;
        let mut before = first;
        let r: [f32; CELLS] = std::array::from_fn(|i| {
            before = mean(&self.cells[i]).unwrap_or(before);
            before
        });
        let average = r.iter().sum::<f32>() / CELLS as f32;
        let line: [f32; CELLS] = std::array::from_fn(|i| r[i] / average - 1.0);
        let angle = |i: usize| (i as f32 + 0.5) * WIDTH;
        let wave = |k: f32, f: fn(f32) -> f32| line.iter().enumerate().map(|(i, v)| v * f((angle(i) * k).to_radians())).sum::<f32>() * 2.0 / CELLS as f32;
        let offset = Stick { x: wave(1.0, f32::cos), y: wave(1.0, f32::sin) };
        let (two, two_b) = (wave(2.0, f32::cos), wave(2.0, f32::sin));
        let four = wave(4.0, f32::cos);
        let left: Vec<f32> = line
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let a = angle(i).to_radians();
                v - offset.x * a.cos() - offset.y * a.sin() - two * (2.0 * a).cos() - two_b * (2.0 * a).sin() - four * (4.0 * a).cos()
            })
            .collect();
        // Averaged over 15 degrees, because a single cell can be chance.
        let smooth = |i: usize| (left[(i + CELLS - 1) % CELLS] + left[i] + left[(i + 1) % CELLS]) / 3.0;
        let all: Vec<(f32, f32)> = (0..CELLS).map(|i| (angle(i), smooth(i))).collect();
        let dip = *all.iter().min_by(|a, b| a.1.total_cmp(&b.1))?;
        let bump = *all.iter().max_by(|a, b| a.1.total_cmp(&b.1))?;
        let both: Vec<f32> = self
            .cells
            .iter()
            .filter(|c| c.n[0] > 0 && c.n[1] > 0)
            .map(|c| c.sum[1] / c.n[1] as f32 - c.sum[0] / c.n[0] as f32)
            .collect();
        let direction = (both.len() >= CELLS * 3 / 4).then(|| (both.iter().sum::<f32>() / both.len() as f32 / average).abs());
        let repeat = (self.laps() >= 2.5).then(|| self.cells.iter().map(|c| c.high - c.low).sum::<f32>() / CELLS as f32 / average);
        Some(Report {
            average,
            offset,
            stretch: two * 2.0,
            square: -four * 2.0,
            dip,
            bump,
            uneven: line.iter().map(|v| v.abs()).sum::<f32>() / CELLS as f32,
            direction,
            repeat,
            line,
        })
    }
}

impl Report {
    /// What is out of the ordinary, the most important first. Empty if everything is fine.
    pub fn remarks(&self) -> Vec<Remark> {
        let mut out = Vec::new();
        let p = |v: f32| format!("{:.0}%", v.abs() * 100.0);
        let mut add = |on: bool, title: String, text| {
            if on {
                out.push(Remark { title, text });
            }
        };
        if self.average > 0.93 {
            add(true, "No ring noticed".into(), "The stick reached its normal edge. Put a ring around it that stops it at about half tilt, and roll along that ring.");
            return out;
        }
        if self.average < 0.2 {
            add(true, "The ring is very tight".into(), "So close to the center, small errors look large. A ring that allows about half tilt gives a better result.");
        }
        let (x, y) = (self.offset.x, self.offset.y);
        let way = if x.abs() > y.abs() { if x > 0.0 { "right" } else { "left" } } else if y > 0.0 { "up" } else { "down" };
        add(
            x.hypot(y) > 0.06,
            format!("The circle sits {} too far {way}", p(x.hypot(y))),
            "Turn the ring by half a turn and test again. If the result stays, the center of the stick is off and a calibration helps. If it moves along, the ring is not even.",
        );
        add(
            self.stretch.abs() > 0.06,
            format!("{} read {} further", if self.stretch > 0.0 { "Left and right" } else { "Up and down" }, p(self.stretch)),
            "The two axes have a different strength. Diagonal movement then bends towards the stronger one. A calibration of the edge usually evens this out.",
        );
        add(
            self.square > 0.06,
            format!("Diagonals read {} further", p(self.square)),
            "The controller stretches the circle towards a square. Games that expect a round stick then move faster on diagonals.",
        );
        add(
            self.square < -0.06,
            format!("Diagonals read {} shorter", p(self.square)),
            "Typical for a deadzone on each axis, or for a controller that pulls the stick towards the straight directions.",
        );
        add(
            self.dip.1 < -0.05,
            format!("A dip of {} near {:.0}°", p(self.dip.1), self.dip.0),
            "Test again. A dip that stays at the same place can be a worn track or dirt in a classic stick, or a magnet that sits at an angle.",
        );
        add(
            self.bump.1 > 0.05,
            format!("A bump of {} near {:.0}°", p(self.bump.1), self.bump.0),
            "Test again with light pressure. If it stays at the same place, the sensor reads too much there.",
        );
        add(
            self.direction.is_some_and(|d| d > 0.04),
            format!("Turning left and right differ by {}", p(self.direction.unwrap_or(0.0))),
            "The stick has some play in its mount, or the controller smooths the movement.",
        );
        add(
            self.repeat.is_some_and(|r| r > 0.12),
            format!("The rounds differ by {}", p(self.repeat.unwrap_or(0.0))),
            "The ring may slip, or the pressure changes. Hold the ring flat and roll slowly with the same light pressure.",
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test(turns: f32, r: impl Fn(f32) -> f32) -> RingTest {
        let mut t = RingTest::default();
        let n = (turns.abs() * 720.0) as usize;
        for i in 0..=n {
            let a = i as f32 * 0.5 * turns.signum();
            let m = r(a.rem_euclid(360.0));
            t.update(Stick { x: a.to_radians().cos() * m, y: a.to_radians().sin() * m });
        }
        t
    }

    fn titles(t: &RingTest) -> Vec<String> {
        t.report().unwrap().remarks().into_iter().map(|r| r.title).collect()
    }

    #[test]
    fn an_even_circle_has_no_remarks() {
        let t = test(1.5, |_| 0.55);
        let r = t.report().unwrap();
        assert!((r.average - 0.55).abs() < 1e-3 && r.uneven < 1e-3 && r.remarks().is_empty(), "{r:?}");
        assert!(test(0.6, |_| 0.55).report().is_none(), "not all the way around");
    }

    #[test]
    fn each_shape_gets_its_own_remark() {
        let cos = |a: f32| a.to_radians().cos();
        assert_eq!(titles(&test(1.2, |a| 0.5 - 0.05 * cos(a))), ["The circle sits 10% too far left"]);
        assert_eq!(titles(&test(1.2, |a| 0.5 + 0.025 * cos(2.0 * a))), ["Left and right read 10% further"]);
        assert_eq!(titles(&test(1.2, |a| 0.5 - 0.025 * cos(4.0 * a))), ["Diagonals read 10% further"]);
        assert_eq!(titles(&test(1.2, |a| 0.5 + 0.025 * cos(4.0 * a))), ["Diagonals read 10% shorter"]);
        let dip = titles(&test(1.2, |a| 0.5 - 0.09 * (-((a - 200.0) / 9.0).powi(2)).exp()));
        assert!(dip.iter().any(|t| t.starts_with("A dip of") && t.contains("near 20")), "{dip:?}");
        assert_eq!(titles(&test(1.2, |_| 1.0)), ["No ring noticed"]);
    }

    #[test]
    fn both_turning_directions_are_compared() {
        let mut t = test(1.2, |_| 0.55);
        for i in 0..=800 {
            let a = (-(i as f32) * 0.5).to_radians();
            t.update(Stick { x: a.cos() * 0.50, y: a.sin() * 0.50 });
        }
        let d = t.report().unwrap().direction.unwrap();
        assert!((0.08..0.11).contains(&d), "{d}");
        assert!(titles(&t).iter().any(|t| t.starts_with("Turning left and right")));
    }
}
