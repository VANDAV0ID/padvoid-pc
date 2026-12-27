//! SInput, the open HID format of the HOJA firmware that runs on the GC Ultimate and others.
//!
//! Byte positions follow SDL's `SDL_hidapi_sinput.c`, the meaning of the GC Ultimate's buttons
//! follows its public firmware.

use crate::model::{Battery, ChargeState, Motion, PadState, Stick, axis_i16, btn};

const INPUT: u8 = 0x01;
const ANSWER: u8 = 0x02;
const COMMAND: u8 = 0x03;
const HAPTIC: u8 = 0x01;
const FEATURES: u8 = 0x02;

pub const BUTTONS: [u8; 19] = [
    btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH, btn::L1, btn::R1, btn::L2, btn::R2, btn::SELECT, btn::START, btn::L3, btn::R3, btn::GUIDE,
    btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT, btn::CAPTURE, btn::MIC,
];

/// Controllers that speak SInput, by vendor and product.
pub fn is_known(vid: u16, pid: u16) -> bool {
    vid == 0x2E8A && matches!(pid, 0x10C6 | 0x10DD | 0x10DF | 0x10E0 | 0x10E5)
}

/// Asks for [`Features`].
pub const ASK: [u8; 2] = [COMMAND, FEATURES];

/// What a controller says about itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Features {
    pub rumble: bool,
    pub accel: bool,
    pub gyro: bool,
    /// Full range in g and in degrees per second.
    accel_range: f32,
    gyro_range: f32,
    /// X sits right of A and B left of it, as on a GameCube controller.
    pub gamecube_face: bool,
}

impl Features {
    pub fn new(gamecube_face: bool) -> Self {
        Self { rumble: true, accel: true, gyro: true, accel_range: 8.0, gyro_range: 2000.0, gamecube_face }
    }

    /// Takes over the answer to [`ASK`]. Returns false for all other reports.
    pub fn read(&mut self, r: &[u8]) -> bool {
        if r.len() < 24 || r[0] != ANSWER || r[1] != FEATURES {
            return false;
        }
        let d = &r[2..];
        let range = |i: usize, usual: f32| match u16::from_le_bytes([d[i], d[i + 1]]) {
            0 => usual,
            v => f32::from(v),
        };
        *self = Self {
            rumble: d[2] & 0x01 != 0,
            accel: d[2] & 0x04 != 0,
            gyro: d[2] & 0x08 != 0,
            accel_range: range(8, 8.0),
            gyro_range: range(10, 2000.0),
            gamecube_face: match d[5] >> 5 {
                0 => self.gamecube_face,
                style => style == 2,
            },
        };
        true
    }
}

pub fn parse(r: &[u8], f: &Features) -> Option<PadState> {
    if r.len() < 35 || r[0] != INPUT {
        return None;
    }
    let v = |i: usize| i16::from_le_bytes([r[i], r[i + 1]]);
    let pull = |i: usize| (f32::from(v(i)) + 32768.0) / 65535.0;
    let mut s = PadState {
        left: Stick { x: axis_i16(v(7)), y: -axis_i16(v(9)) },
        right: Stick { x: axis_i16(v(11)), y: -axis_i16(v(13)) },
        lt: pull(15),
        rt: pull(17),
        ..Default::default()
    };
    // PadVoid names buttons after their letters, and SInput after their places.
    let (east, west) = if f.gamecube_face { (btn::WEST, btn::EAST) } else { (btn::EAST, btn::WEST) };
    let first = [east, btn::SOUTH, btn::NORTH, west, btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT];
    let second = [btn::L3, btn::R3, btn::L1, btn::R1, btn::L2, btn::R2, btn::PADDLE_LEFT, btn::PADDLE_RIGHT];
    let third = [btn::START, btn::SELECT, btn::GUIDE, btn::CAPTURE, btn::FN_LEFT, btn::FN_RIGHT, btn::TOUCHPAD, btn::TOUCHPAD];
    for (byte, list) in [(3, first), (4, second), (5, third)] {
        for (bit, b) in list.into_iter().enumerate() {
            s.set(b, r[byte] >> bit & 1 == 1);
        }
    }
    s.set(btn::MIC, r[6] & 1 == 1);
    if f.gyro || f.accel {
        // The sensor lies flat, so its axes are turned to those of a PlayStation controller.
        let turned = |at: usize, range: f32| {
            let n = |i: usize| f32::from(v(i)) * range / 32768.0;
            [-n(at), n(at + 4), -n(at + 2)]
        };
        s.motion = Some(Motion { accel: turned(23, f.accel_range), gyro: turned(29, f.gyro_range) });
    }
    let percent = Some(r[2].min(100));
    s.battery = match r[1] {
        1 => None,
        2 => Some(Battery { percent, level: None, state: ChargeState::Charging }),
        3 => Some(Battery { percent: Some(100), level: None, state: ChargeState::Full }),
        4 => Some(Battery { percent, level: None, state: ChargeState::Discharging }),
        _ => None,
    };
    Some(s)
}

/// The command for both motors, 0 to 255.
pub fn motors(strong: u8, weak: u8) -> Vec<u8> {
    // The second kind of haptics copies plain motors: strength and brake, left then right.
    vec![COMMAND, HAPTIC, 2, strong, 0, weak, 0]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> [u8; 64] {
        let mut r = [0u8; 64];
        r[0] = 1;
        for t in [15, 17] {
            r[t..t + 2].copy_from_slice(&i16::MIN.to_le_bytes());
        }
        r
    }

    #[test]
    fn a_report_is_decoded() {
        let f = Features::new(true);
        let mut r = report();
        assert_eq!((parse(&r, &f).unwrap().lt, parse(&r, &f).unwrap().buttons), (0.0, 0));
        r[1..7].copy_from_slice(&[4, 77, 0b0001_1001, 0b0010_1000, 0b0000_1001, 1]);
        for (at, v) in [(7, -32768i16), (9, 16384), (15, 0), (17, 32767), (31, -16384)] {
            r[at..at + 2].copy_from_slice(&v.to_le_bytes());
        }
        let s = parse(&r, &f).unwrap();
        // X (right of A), B (left of A), up, Z, R, Plus, Capture and Power.
        let expected = [btn::WEST, btn::EAST, btn::UP, btn::R1, btn::R2, btn::START, btn::CAPTURE, btn::MIC];
        assert_eq!(s.buttons, expected.iter().fold(0, |m, b| m | 1u128 << b));
        assert_eq!(s.left.x, -1.0);
        assert!((s.left.y + 0.5).abs() < 0.001, "up is positive in PadVoid");
        assert!((s.lt - 0.5).abs() < 0.001 && s.rt == 1.0);
        assert_eq!(s.motion.unwrap().gyro, [0.0, 0.0, 1000.0]);
        assert_eq!(s.battery.unwrap().percent, Some(77));
        let other = parse(&r, &Features::new(false)).unwrap();
        assert!(other.pressed(btn::EAST) && other.pressed(btn::WEST));
        assert!(parse(&r[..20], &f).is_none() && parse(&[2; 64], &f).is_none());
    }

    #[test]
    fn features_come_from_the_controller() {
        let mut f = Features::new(false);
        let mut r = [0u8; 64];
        assert!(!f.read(&r));
        r[..2].copy_from_slice(&[2, 2]);
        r[4] = 0x01 | 0x08;
        r[7] = 2 << 5;
        r[10..14].copy_from_slice(&[4, 0, 0xF6, 0x08]);
        assert!(f.read(&r));
        assert_eq!(f, Features { rumble: true, accel: false, gyro: true, accel_range: 4.0, gyro_range: 2294.0, gamecube_face: true });
        assert!(!f.read(&r[..10]));
    }
}
