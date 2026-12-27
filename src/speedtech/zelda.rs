//! The stick and two button sequences of Ocarina of Time.
//!
//! The game runs at 20 frames per second. The zones follow its decompiled source code
//! (github.com/zeldaret/oot): the deadzone is taken off each axis, and a magnitude of up to 20 beyond
//! it gives a direction but no speed. Players call that range ESS.

use super::{Grade, Hands, Log, frames, keep, tilt};
use crate::frames::Frame;
use crate::model::Stick;
use std::collections::VecDeque;

pub const TARGET: u32 = 1;
pub const SHIELD: u32 = 2;
pub const ITEM: u32 = 4;
pub const SWORD: u32 = 8;

/// Up to here, an axis counts as nothing.
pub const DEAD: f32 = 7.0;
/// Up to this magnitude beyond the deadzone, Link turns but does not walk.
pub const SLOW: f32 = 20.0;
/// An attempt counts from this many frames in the zone on. That is half a second.
pub const HOLD: i64 = 10;
const TRACE: usize = 80;

/// The stick beyond the deadzone, in units of the console.
pub fn beyond(s: Stick, range: f32) -> f32 {
    let axis = |v: f32| ((v * range).round().abs() - DEAD).max(0.0);
    axis(s.x).hypot(axis(s.y)).min(60.0)
}

/// The largest value of the stick itself, for the number that players know.
pub fn raw(s: Stick, range: f32) -> f32 {
    let (x, y) = ((s.x * range).round(), (s.y * range).round());
    if x.abs() >= y.abs() { x } else { y }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Zone {
    #[default]
    Center,
    Ess,
    Walk,
}

impl Zone {
    pub fn of(beyond: f32) -> Self {
        match beyond {
            0.0 => Zone::Center,
            b if b <= SLOW => Zone::Ess,
            _ => Zone::Walk,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Zone::Center => "Center",
            Zone::Ess => "ESS position",
            Zone::Walk => "Link walks",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Slide {
    #[default]
    Off,
    /// Target and shield are down.
    Held,
    /// The stick is in the ESS zone.
    Tilted,
    /// Both buttons are up again.
    Free(i64),
}

#[derive(Clone, Debug, Default)]
pub struct Zelda {
    n: i64,
    pub zone: Zone,
    /// Frames in the zone without a break.
    pub held: i64,
    pub longest: i64,
    /// The lowest and highest value in this hold.
    span: (f32, f32),
    /// The stick beyond the deadzone, for the curve.
    pub trace: VecDeque<f32>,
    /// The attempt has already been judged.
    judged: bool,
    shield_at: Option<i64>,
    item_at: Option<i64>,
    slide: Slide,
    pub log: Log,
    hands: Hands,
    plan: i64,
}

impl Zelda {
    pub fn frame(&mut self, f: &Frame, range: f32) {
        self.n += 1;
        let s = tilt(f);
        let b = beyond(s, range);
        keep(&mut self.trace, b, TRACE);
        self.hold(b);
        self.double_chu(f);
        self.extended_slide(f);
    }

    fn hold(&mut self, b: f32) {
        let zone = Zone::of(b);
        let before = std::mem::replace(&mut self.zone, zone);
        match zone {
            Zone::Ess => {
                if before != Zone::Ess {
                    self.held = 0;
                    self.span = (b, b);
                }
                self.held += 1;
                self.longest = self.longest.max(self.held);
                self.span = (self.span.0.min(b), self.span.1.max(b));
            }
            Zone::Center => {
                if before == Zone::Ess && !self.judged {
                    let wide = self.span.1 - self.span.0;
                    let (g, t) = if self.held >= HOLD {
                        let g = if wide <= 8.0 { Grade::Perfect } else { Grade::Good };
                        (g, format!("Held for {}, {wide:.0} units of movement.", frames(self.held)))
                    } else {
                        (Grade::Miss, format!("Held for {} only.", frames(self.held)))
                    };
                    self.log.add("ESS position", g, t);
                }
                (self.held, self.judged) = (0, false);
            }
            Zone::Walk => {
                // A full tilt is a normal movement and no attempt.
                if before == Zone::Ess && !self.judged {
                    if self.held >= HOLD {
                        self.log.add("ESS position", Grade::Good, format!("Held for {}, then it slipped into walking.", frames(self.held)));
                    } else if self.held >= 2 {
                        self.log.add("ESS position", Grade::Miss, format!("{:.0} units too far, so Link walks.", b - SLOW));
                    }
                    self.judged = true;
                }
                if before == Zone::Center {
                    self.judged = true;
                }
                self.held = 0;
            }
        }
    }

    /// The item has to come exactly one frame after the shield.
    fn double_chu(&mut self, f: &Frame) {
        const NAME: &str = "HESS double chu";
        let aim = f.held & TARGET != 0;
        let (shield, item) = (f.down & SHIELD != 0 && aim, f.down & ITEM != 0 && aim);
        match (shield, item) {
            (true, true) => {
                self.log.add(NAME, Grade::Miss, "Shield and item came in the same frame.");
                (self.shield_at, self.item_at) = (None, None);
            }
            (true, false) => {
                if let Some(at) = self.item_at.take().filter(|at| self.n - at <= 6) {
                    self.log.add(NAME, Grade::Miss, format!("The item came {} before the shield.", frames(self.n - at)));
                } else {
                    self.shield_at = Some(self.n);
                }
            }
            (false, true) => {
                self.item_at = Some(self.n);
                if let Some(at) = self.shield_at.take().filter(|at| self.n - at <= 10) {
                    self.item_at = None;
                    match self.n - at {
                        1 => self.log.add(NAME, Grade::Perfect, "The item came 1 frame after the shield."),
                        g => self.log.add(NAME, Grade::Miss, format!("The item came {} late.", frames(g - 1))),
                    }
                }
            }
            _ => {}
        }
    }

    /// Only the order is known: ESS, let go of both, and target again.
    fn extended_slide(&mut self, f: &Frame) {
        const NAME: &str = "Extended superslide";
        let both = TARGET | SHIELD;
        let ess = self.zone == Zone::Ess;
        self.slide = match self.slide {
            Slide::Off if f.held & both == both => Slide::Held,
            Slide::Held if f.held & both != both => Slide::Off,
            Slide::Held if ess && self.held >= 2 => Slide::Tilted,
            Slide::Tilted if f.held & both == 0 => {
                if ess {
                    Slide::Free(self.n)
                } else {
                    self.log.add(NAME, Grade::Miss, "The stick was not in the ESS position when you let go.");
                    Slide::Off
                }
            }
            Slide::Free(at) if f.down & TARGET != 0 => {
                let text = format!("Right order. Target came {} after letting go.", frames(self.n - at));
                self.log.add(NAME, Grade::Perfect, text);
                Slide::Off
            }
            Slide::Free(_) if !ess => {
                self.log.add(NAME, Grade::Miss, "The stick left the ESS position.");
                Slide::Off
            }
            Slide::Free(at) if self.n - at > 60 => Slide::Off,
            s => s,
        };
    }

    pub fn act_out(&mut self, range: f32) -> Frame {
        let t = self.plan;
        self.plan = (t + 1) % 300;
        let at = |raw: f32| Stick { x: raw / range, y: 0.0 };
        let wobble = (t as f32 * 0.7).sin() * 1.5;
        let (mut held, mut s) = (0, at(0.0));
        match t {
            10..=49 => s = at(18.0 + wobble),
            60..=99 => s = at(-(20.0 + wobble)),
            110..=113 => s = at(24.0),
            114..=124 => s = at(40.0),
            140..=150 => held = TARGET,
            151 => held = TARGET | SHIELD,
            152..=156 => held = TARGET | SHIELD | ITEM,
            180..=195 => held = TARGET | SHIELD,
            196..=206 => (held, s) = (TARGET | SHIELD, at(17.0)),
            207..=218 => s = at(17.0 + wobble / 2.0),
            219..=250 => (held, s) = (TARGET, at(17.0 + wobble / 2.0)),
            _ => {}
        }
        self.hands.frame(held, s)
    }
}

/// Speeds in units per frame, from zeldaspeedruns.com.
pub const SPEEDS: [(&str, &str); 8] = [
    ("Superslide and HESS", "27"),
    ("Horse, spurred", "20"),
    ("ESS with a HESS or superslide", "14"),
    ("Rolls and backwalking, adult", "13.5"),
    ("Sidehops", "12.75"),
    ("Rolls and backwalking, child", "12.375"),
    ("Running, adult", "9"),
    ("Running, child", "8.25"),
];

/// Windows that players have measured, in frames of the game.
pub const WINDOWS: [(&str, &str); 4] = [
    ("Superslide grab, adult", "4 frames"),
    ("Superslide grab, child", "3 frames"),
    ("Quickdraw with the shield, adult", "1 frame"),
    ("HESS double chu, item after shield", "exactly 1 frame"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn play(z: &mut Zelda, h: &mut Hands, n: usize, held: u32, raw: f32) {
        for _ in 0..n {
            let f = h.frame(held, Stick { x: raw / 80.0, y: 0.0 });
            z.frame(&f, 80.0);
        }
    }

    #[test]
    fn the_zones_end_where_the_code_says() {
        let zone = |x: f32, y: f32| Zone::of(beyond(Stick { x: x / 80.0, y: y / 80.0 }, 80.0));
        assert_eq!([zone(7.0, 0.0), zone(8.0, 0.0), zone(27.0, 0.0), zone(28.0, 0.0)], [Zone::Center, Zone::Ess, Zone::Ess, Zone::Walk]);
        // The deadzone is taken off both axes.
        assert_eq!([zone(7.0, 27.0), zone(21.0, 21.0), zone(22.0, 22.0)], [Zone::Ess, Zone::Ess, Zone::Walk]);
    }

    #[test]
    fn holding_the_position_counts_and_going_too_far_does_not() {
        let (mut z, mut h) = (Zelda::default(), Hands::default());
        play(&mut z, &mut h, 5, 0, 0.0);
        play(&mut z, &mut h, 15, 0, 20.0);
        play(&mut z, &mut h, 3, 0, 0.0);
        play(&mut z, &mut h, 4, 0, 20.0);
        play(&mut z, &mut h, 4, 0, 35.0);
        play(&mut z, &mut h, 3, 0, 0.0);
        // Running is no attempt.
        play(&mut z, &mut h, 10, 0, 80.0);
        play(&mut z, &mut h, 3, 0, 0.0);
        let all: Vec<_> = z.log.take();
        assert_eq!(all, [("ESS position", Grade::Perfect), ("ESS position", Grade::Miss)]);
        assert_eq!(z.longest, 15);
    }

    #[test]
    fn the_item_has_exactly_one_frame() {
        for (wait, want) in [(1, Grade::Perfect), (2, Grade::Miss), (0, Grade::Miss)] {
            let (mut z, mut h) = (Zelda::default(), Hands::default());
            play(&mut z, &mut h, 5, TARGET, 0.0);
            play(&mut z, &mut h, wait, TARGET | SHIELD, 0.0);
            play(&mut z, &mut h, 1, TARGET | SHIELD | ITEM, 0.0);
            assert_eq!(z.log.take(), [("HESS double chu", want)], "{wait}");
        }
    }

    #[test]
    fn the_demo_shows_every_trick() {
        let mut z = Zelda::default();
        for _ in 0..600 {
            let f = z.act_out(80.0);
            z.frame(&f, 80.0);
        }
        let all = z.log.take();
        for name in ["ESS position", "HESS double chu", "Extended superslide"] {
            assert!(all.contains(&(name, Grade::Perfect)), "{name}: {all:?}");
        }
        assert!(all.contains(&("ESS position", Grade::Miss)));
    }
}
