//! Snapback: after a stick is let go, its spring throws it past the center and back a few times.
//! If the swing is large, a game sees a short tilt to the other side.

use crate::model::Stick;
use crate::smash::{DEAD, FULL};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// From here on, Melee sees a tilt. Smaller swings do nothing there.
pub const MELEE: f32 = DEAD / FULL;
/// Swings below this are hidden by the deadzone of nearly every game.
pub const SMALL: f32 = 0.12;
/// How far out the stick has to be before it is let go.
const HELD: f32 = 0.7;
/// How long a release is watched.
pub const WATCH_MS: f32 = 150.0;
/// A thumb that leads the stick back takes longer than this from the edge to near the center.
const FALL_MS: f32 = 45.0;
const KEEP: usize = 48;

/// One release of the stick, seen along the line from where it was held to the center.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub seq: u64,
    /// Where the stick was held, in degrees.
    pub angle: f32,
    /// Milliseconds since the stick was last held, and the position. 1 is full tilt on the side
    /// where it was held, negative values are on the other side.
    pub points: Vec<(f32, f32)>,
    /// The largest tilt to the other side.
    pub overshoot: f32,
    pub overshoot_ms: f32,
    /// When the stick was still for good.
    pub settle_ms: f32,
    /// How often it crossed the center.
    pub swings: u32,
    /// Milliseconds between two reports while the stick moved.
    pub gap_ms: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Clean,
    /// Only games with a very small deadzone notice.
    Small,
    /// Melee sees it, and other games with a normal deadzone too.
    Strong,
}

pub fn level(overshoot: f32) -> Level {
    match overshoot {
        o if o < SMALL => Level::Clean,
        o if o < MELEE => Level::Small,
        _ => Level::Strong,
    }
}

#[derive(Clone, Debug, Default)]
pub struct Snapback {
    held: Option<(Instant, Stick)>,
    watch: Vec<(Instant, Stick)>,
    pub list: VecDeque<Release>,
    seq: u64,
}

/// One of eight directions.
pub fn sector(angle: f32) -> usize {
    (angle.rem_euclid(360.0) / 45.0).round() as usize % 8
}

impl Snapback {
    pub fn update(&mut self, at: Instant, s: Stick) {
        let m = s.magnitude();
        if let Some(&(start, from)) = self.watch.first() {
            let same_side = from.x * s.x + from.y * s.y > 0.0;
            if m >= HELD && same_side {
                // The stick was not let go after all.
                self.watch.clear();
                self.held = Some((at, s));
                return;
            }
            self.watch.push((at, s));
            if at.saturating_duration_since(start) >= Duration::from_secs_f32(WATCH_MS / 1000.0) {
                self.finish();
            }
        } else if m >= HELD {
            self.held = Some((at, s));
        } else if let Some(held) = self.held.take() {
            self.watch = vec![held, (at, s)];
        }
    }

    /// A stick at rest may send nothing, so the end needs a clock.
    pub fn tick(&mut self, now: Instant) {
        if self.watch.first().is_some_and(|w| now.saturating_duration_since(w.0) >= Duration::from_secs_f32(WATCH_MS / 1000.0)) {
            self.finish();
        }
    }

    fn finish(&mut self) {
        let watch = std::mem::take(&mut self.watch);
        let (start, from) = watch[0];
        let size = from.magnitude();
        let points: Vec<(f32, f32)> = watch
            .iter()
            .map(|(t, s)| (t.saturating_duration_since(start).as_secs_f32() * 1000.0, (s.x * from.x + s.y * from.y) / size))
            .filter(|p| p.0 <= WATCH_MS + 20.0)
            .collect();
        let last = watch.last().map_or(from, |w| w.1);
        let fell = points.iter().find(|p| p.1 < 0.25).map(|p| p.0);
        // A stick that was led back or pushed somewhere else says nothing about its spring.
        if last.magnitude() >= 0.25 || !fell.is_some_and(|ms| ms <= FALL_MS) {
            if last.magnitude() >= HELD {
                self.held = watch.last().copied();
            }
            return;
        }
        let rest = points.last().map_or(0.0, |p| p.1);
        let (overshoot_ms, overshoot) = points.iter().fold((0.0, 0.0f32), |a, p| if -p.1 > a.1 { (p.0, -p.1) } else { a });
        let settle_ms = points.iter().rev().find(|p| (p.1 - rest).abs() > 0.05).map_or(0.0, |p| p.0);
        let mut swings = 0;
        let mut side = 1.0;
        for p in &points {
            let off = p.1 - rest;
            if off.abs() > 0.03 && off.signum() != side {
                side = off.signum();
                swings += 1;
            }
        }
        let moving = points.iter().filter(|p| p.0 <= settle_ms.max(1.0)).count().max(1);
        self.seq += 1;
        if self.list.len() == KEEP {
            self.list.pop_front();
        }
        let gap_ms = settle_ms / moving as f32;
        self.list.push_back(Release { seq: self.seq, angle: from.angle(), points, overshoot, overshoot_ms, settle_ms, swings, gap_ms });
    }

    /// The usual overshoot of the last releases from one direction.
    pub fn usual(&self, sector_of: usize) -> Option<f32> {
        let mut v: Vec<f32> = self.list.iter().rev().filter(|r| sector(r.angle) == sector_of).take(7).map(|r| r.overshoot).collect();
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied()
    }

    /// The direction with the largest usual overshoot, from at least two releases.
    pub fn worst(&self) -> Option<(usize, f32)> {
        (0..8).filter(|s| self.list.iter().filter(|r| sector(r.angle) == *s).count() >= 2).filter_map(|s| Some((s, self.usual(s)?))).max_by(|a, b| a.1.total_cmp(&b.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A spring with friction, reported every `gap` ms.
    fn swing(size: f32, angle: f32, gap: f32) -> Vec<(f32, Stick)> {
        let a = angle.to_radians();
        let mut v: Vec<(f32, Stick)> = (0..10).map(|i| (i as f32 * gap, 1.0)).chain((1..160).map(|i| {
            let t = i as f32 * gap;
            let r = if t < 8.0 { 1.0 - t / 8.0 } else { -size * (-(t - 8.0) / 14.0).exp() * ((t - 8.0) * std::f32::consts::PI / 8.0).sin() };
            (10.0 * gap + t, r)
        }))
        .map(|(t, r)| (t, Stick { x: r * a.cos(), y: r * a.sin() }))
        .collect();
        v.dedup_by(|a, b| a.1 == b.1);
        v
    }

    fn play(list: &[(f32, Stick)]) -> Snapback {
        let mut s = Snapback::default();
        let t0 = Instant::now();
        for (ms, p) in list {
            s.update(t0 + Duration::from_secs_f32(ms / 1000.0), *p);
        }
        s.tick(t0 + Duration::from_secs(5));
        s
    }

    #[test]
    fn a_release_shows_how_far_the_stick_swings() {
        for (angle, at) in [(0.0, 0), (180.0, 4), (90.0, 2), (227.0, 5)] {
            let s = play(&swing(0.6, angle, 1.0));
            assert_eq!(s.list.len(), 1);
            let r = &s.list[0];
            assert_eq!(sector(r.angle), at);
            assert!((0.38..0.50).contains(&r.overshoot), "{r:?}");
            assert!((8.0..16.0).contains(&r.overshoot_ms) && r.swings >= 2 && r.settle_ms > 20.0, "{r:?}");
            assert_eq!(level(r.overshoot), Level::Strong);
        }
        assert_eq!(level(play(&swing(0.05, 0.0, 1.0)).list[0].overshoot), Level::Clean);
        assert_eq!(play(&swing(0.6, 0.0, 1.0)).worst(), None, "one release is not enough");
    }

    #[test]
    fn hands_are_not_springs() {
        let at = |x: f32| Stick { x, y: 0.0 };
        // Led back within 100 ms.
        let slow: Vec<_> = (0..=100).map(|i| (i as f32, at(1.0 - i as f32 / 100.0))).collect();
        assert!(play(&slow).list.is_empty());
        // Pushed to the other side and held there.
        let dash: Vec<_> = (0..=200).map(|i| (i as f32, at(1.0 - (i as f32 / 10.0).min(2.0)))).collect();
        assert!(play(&dash).list.is_empty());
        // Let go a little and pushed again.
        let nudge = [(0.0, at(1.0)), (5.0, at(0.5)), (10.0, at(1.0)), (400.0, at(1.0))];
        assert!(play(&nudge).list.is_empty());
    }
}
