//! DualSense and DualShock 4 input reports.
//!
//! Field offsets follow the Linux kernel driver `hid-playstation.c`. The short Bluetooth
//! report of the DualSense follows SDL's `SDL_hidapi_ps5.c`.

use crate::model::{Battery, ChargeState, Motion, PadState, Protocol, ReportMode, Stick, axis_u8, btn};

/// Nominal sensor scales. Per-unit factory calibration is not applied.
const GYRO_PER_DPS: f32 = 16.4;
const ACCEL_PER_G: f32 = 8192.0;

pub fn parse(protocol: Protocol, edge: bool, r: &[u8]) -> Option<PadState> {
    match (protocol, r.first()?) {
        // Windows pads Bluetooth reports to 78 bytes, so only 64 bytes means USB.
        (Protocol::DualSense, 0x01) if r.len() == 64 => dualsense_full(&r[1..], edge),
        (Protocol::DualSense, 0x01) => basic(r.get(1..10)?),
        (Protocol::DualSense, 0x31) if r.len() >= 78 && crc_ok(&r[..78]) => dualsense_full(&r[2..], edge),
        (Protocol::DualShock4, 0x01) if r.len() == 64 => dualshock4_full(&r[1..], &r[33..]),
        (Protocol::DualShock4, 0x01) => basic(r.get(1..10)?),
        (Protocol::DualShock4, 0x11) if r.len() >= 78 && crc_ok(&r[..78]) => {
            dualshock4_full(&r[3..], &r[35..])
        }
        _ => None,
    }
}

fn sticks(s: &mut PadState, d: &[u8]) {
    s.left = Stick { x: axis_u8(d[0]), y: -axis_u8(d[1]) };
    s.right = Stick { x: axis_u8(d[2]), y: -axis_u8(d[3]) };
}

/// The first two button bytes have the same layout in every report.
fn common_buttons(s: &mut PadState, b0: u8, b1: u8) {
    s.set_hat(b0 & 0x0F);
    for (mask, b) in [(0x10, btn::WEST), (0x20, btn::SOUTH), (0x40, btn::EAST), (0x80, btn::NORTH)] {
        s.set(b, b0 & mask != 0);
    }
    for (bit, b) in [btn::L1, btn::R1, btn::L2, btn::R2, btn::SELECT, btn::START, btn::L3, btn::R3]
        .into_iter()
        .enumerate()
    {
        s.set(b, b1 >> bit & 1 == 1);
    }
}

fn dualsense_full(d: &[u8], edge: bool) -> Option<PadState> {
    if d.len() < 63 {
        return None;
    }
    let mut s = PadState::default();
    sticks(&mut s, d);
    s.lt = f32::from(d[4]) / 255.0;
    s.rt = f32::from(d[5]) / 255.0;
    common_buttons(&mut s, d[7], d[8]);
    s.set(btn::GUIDE, d[9] & 0x01 != 0);
    s.set(btn::TOUCHPAD, d[9] & 0x02 != 0);
    s.set(btn::MIC, d[9] & 0x04 != 0);
    if edge {
        s.set(btn::FN_LEFT, d[9] & 0x10 != 0);
        s.set(btn::FN_RIGHT, d[9] & 0x20 != 0);
        s.set(btn::PADDLE_LEFT, d[9] & 0x40 != 0);
        s.set(btn::PADDLE_RIGHT, d[9] & 0x80 != 0);
    }
    s.motion = Some(motion(&d[15..27]));
    s.touch = Some([touch(&d[32..36], 1080.0), touch(&d[36..40], 1080.0)]);
    let level = (d[52] & 0x0F).saturating_mul(10).saturating_add(5).min(100);
    s.battery = Some(match d[52] >> 4 {
        0x0 => Battery { percent: Some(level), level: None, state: ChargeState::Discharging },
        0x1 => Battery { percent: Some(level), level: None, state: ChargeState::Charging },
        0x2 => Battery { percent: Some(100), level: None, state: ChargeState::Full },
        _ => Battery { percent: None, level: None, state: ChargeState::Unknown },
    });
    Some(s)
}

/// Short report, shared by the DualShock 4 and the DualSense.
fn basic(d: &[u8]) -> Option<PadState> {
    let mut s = PadState { mode: ReportMode::Basic, ..Default::default() };
    sticks(&mut s, d);
    common_buttons(&mut s, d[4], d[5]);
    s.set(btn::GUIDE, d[6] & 1 != 0);
    s.set(btn::TOUCHPAD, d[6] & 2 != 0);
    s.lt = f32::from(d[7]) / 255.0;
    s.rt = f32::from(d[8]) / 255.0;
    Some(s)
}

fn dualshock4_full(d: &[u8], touch_block: &[u8]) -> Option<PadState> {
    if d.len() < 32 || touch_block.len() < 10 {
        return None;
    }
    let mut s = basic(d)?;
    s.mode = ReportMode::Normal;
    s.motion = Some(motion(&d[12..24]));
    // touch_block: report count, then a timestamp byte and two points per report.
    s.touch = Some(if touch_block[0] > 0 {
        [touch(&touch_block[2..6], 942.0), touch(&touch_block[6..10], 942.0)]
    } else {
        [None, None]
    });
    let level = d[29] & 0x0F;
    let percent = (level * 10 + 5).min(100);
    let cable = d[29] & 0x10 != 0;
    s.battery = Some(match (cable, level) {
        (false, _) => Battery { percent: Some(percent), level: None, state: ChargeState::Discharging },
        (true, 0..=10) => Battery { percent: Some(percent), level: None, state: ChargeState::Charging },
        (true, 11) => Battery { percent: Some(100), level: None, state: ChargeState::Full },
        _ => Battery { percent: None, level: None, state: ChargeState::Unknown },
    });
    Some(s)
}

fn motion(d: &[u8]) -> Motion {
    let v = |i: usize| f32::from(i16::from_le_bytes([d[i * 2], d[i * 2 + 1]]));
    Motion {
        gyro: [v(0) / GYRO_PER_DPS, v(1) / GYRO_PER_DPS, v(2) / GYRO_PER_DPS],
        accel: [v(3) / ACCEL_PER_G, v(4) / ACCEL_PER_G, v(5) / ACCEL_PER_G],
    }
}

fn touch(p: &[u8], height: f32) -> Option<(f32, f32)> {
    if p[0] & 0x80 != 0 {
        return None;
    }
    let x = u16::from(p[2] & 0x0F) << 8 | u16::from(p[1]);
    let y = u16::from(p[3]) << 4 | u16::from(p[2] >> 4);
    Some(((f32::from(x) / 1919.0).min(1.0), (f32::from(y) / (height - 1.0)).min(1.0)))
}

/// Bluetooth reports end with a CRC-32 seeded with the HID input header byte 0xA1.
fn crc_ok(r: &[u8]) -> bool {
    let (data, tail) = r.split_at(r.len() - 4);
    crc32(0xA1, data).to_le_bytes() == tail
}

/// The output report that sets both motors. `strong` is the left one.
///
/// The flags allow only the motors to change, so the light bar and the triggers stay as they are.
pub fn motors(protocol: Protocol, bluetooth: bool, strong: u8, weak: u8) -> Vec<u8> {
    let mut r;
    match (protocol, bluetooth) {
        (Protocol::SInput, _) => return crate::sinput::motors(strong, weak),
        (Protocol::DualSense, false) => {
            r = vec![0u8; 48];
            r[..5].copy_from_slice(&[0x02, 0x03, 0, weak, strong]);
        }
        (Protocol::DualSense, true) => {
            r = vec![0u8; 78];
            r[..7].copy_from_slice(&[0x31, 0, 0x10, 0x03, 0, weak, strong]);
        }
        (Protocol::DualShock4, false) => {
            r = vec![0u8; 32];
            r[..6].copy_from_slice(&[0x05, 0x01, 0, 0, weak, strong]);
        }
        (Protocol::DualShock4, true) => {
            r = vec![0u8; 78];
            r[..8].copy_from_slice(&[0x11, 0xC0, 0, 0x01, 0, 0, weak, strong]);
        }
    }
    if bluetooth {
        let end = r.len() - 4;
        let c = crc32(0xA2, &r[..end]);
        r[end..].copy_from_slice(&c.to_le_bytes());
    }
    r
}

fn crc32(seed: u8, data: &[u8]) -> u32 {
    let mut c = u32::MAX;
    for b in std::iter::once(&seed).chain(data) {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = c >> 1 ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
    }
    !c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seal(r: &mut [u8]) {
        let n = r.len() - 4;
        let c = crc32(0xA1, &r[..n]);
        r[n..].copy_from_slice(&c.to_le_bytes());
    }

    #[test]
    fn motor_reports_have_the_right_shape() {
        for (p, bt, len, id, strong_at) in [
            (Protocol::DualSense, false, 48, 0x02, 4),
            (Protocol::DualSense, true, 78, 0x31, 6),
            (Protocol::DualShock4, false, 32, 0x05, 5),
            (Protocol::DualShock4, true, 78, 0x11, 7),
        ] {
            let r = motors(p, bt, 200, 90);
            assert_eq!((r.len(), r[0], r[strong_at], r[strong_at - 1]), (len, id, 200, 90));
            if bt {
                assert_eq!(crc32(0xA2, &r[..74]).to_le_bytes(), r[74..]);
            }
        }
    }

    /// Fills the shared DualSense struct starting at `o`.
    fn dualsense(r: &mut [u8], o: usize) {
        r[o..o + 6].copy_from_slice(&[255, 0, 0, 255, 128, 255]);
        r[o + 7] = 0x20 | 0x01; // cross, d-pad up-right
        r[o + 8] = 0x01 | 0x20; // L1, options
        r[o + 9] = 0x01 | 0x40; // PS, left paddle
        r[o + 21..o + 23].copy_from_slice(&8192i16.to_le_bytes());
        r[o + 32..o + 36].copy_from_slice(&[0x05, 0x7F, 0x77, 0x43]); // x 0x77F, y 0x437
        r[o + 36] = 0x80;
        r[o + 52] = 0x17;
    }

    #[test]
    fn crc_matches_the_standard_check_value() {
        // CRC-32 of "123456789" is 0xCBF43926.
        assert_eq!(crc32(b'1', b"23456789"), 0xCBF4_3926);
    }

    #[test]
    fn dualsense_usb_and_bluetooth_decode_the_same() {
        let mut usb = [0u8; 64];
        usb[0] = 0x01;
        dualsense(&mut usb, 1);
        let mut bt = [0u8; 78];
        bt[0] = 0x31;
        dualsense(&mut bt, 2);
        seal(&mut bt);
        let a = parse(Protocol::DualSense, true, &usb).unwrap();
        let b = parse(Protocol::DualSense, true, &bt).unwrap();
        assert_eq!(a, b);
        assert_eq!((a.left.x, a.left.y), (1.0, 1.0));
        assert_eq!((a.right.x, a.right.y), (-1.0, -1.0));
        assert_eq!(a.rt, 1.0);
        for x in [btn::SOUTH, btn::UP, btn::RIGHT, btn::L1, btn::START, btn::GUIDE, btn::PADDLE_LEFT] {
            assert!(a.pressed(x), "button {x}");
        }
        assert_eq!(a.buttons.count_ones(), 7);
        assert_eq!(a.battery.unwrap().label(), "75%, charging");
        assert!((a.motion.unwrap().accel[0] - 1.0).abs() < 1e-6);
        let t = a.touch.unwrap();
        assert_eq!(t[0], Some((1.0, 1.0)));
        assert_eq!(t[1], None);
    }

    #[test]
    fn paddles_are_ignored_on_a_regular_dualsense() {
        let mut usb = [0u8; 64];
        usb[0] = 0x01;
        dualsense(&mut usb, 1);
        assert!(!parse(Protocol::DualSense, false, &usb).unwrap().pressed(btn::PADDLE_LEFT));
    }

    #[test]
    fn corrupt_bluetooth_reports_are_dropped() {
        let mut bt = [0u8; 78];
        bt[0] = 0x31;
        dualsense(&mut bt, 2);
        seal(&mut bt);
        bt[10] ^= 1;
        assert!(parse(Protocol::DualSense, false, &bt).is_none());
    }

    #[test]
    fn basic_bluetooth_reports_work_padded_or_not() {
        let mut r = vec![0x01, 0, 255, 127, 128, 0x88, 0x80, 0x03, 0, 255];
        let a = parse(Protocol::DualSense, true, &r).unwrap();
        r.resize(78, 0);
        assert_eq!(parse(Protocol::DualSense, true, &r).unwrap(), a);
        assert_eq!(a.mode, ReportMode::Basic);
        assert_eq!((a.left.x, a.left.y), (-1.0, -1.0));
        for x in [btn::NORTH, btn::R3, btn::GUIDE, btn::TOUCHPAD] {
            assert!(a.pressed(x));
        }
        assert!(!a.pressed(btn::UP), "hat 8 is centred");
        assert_eq!((a.lt, a.rt), (0.0, 1.0));
        assert!(a.battery.is_none());
    }

    #[test]
    fn dualshock4_usb_and_bluetooth_decode_the_same() {
        let body = |r: &mut [u8], o: usize| {
            r[o..o + 9].copy_from_slice(&[0, 128, 255, 127, 0x46, 0x0C, 0x02, 255, 0]);
            r[o + 29] = 0x1B;
            r[o + 32] = 1;
            r[o + 34..o + 38].copy_from_slice(&[0x01, 0, 0, 0]);
            r[o + 38] = 0x80;
        };
        let mut usb = [0u8; 64];
        usb[0] = 0x01;
        body(&mut usb, 1);
        let mut bt = [0u8; 78];
        bt[0] = 0x11;
        body(&mut bt, 3);
        seal(&mut bt);
        let a = parse(Protocol::DualShock4, false, &usb).unwrap();
        assert_eq!(a, parse(Protocol::DualShock4, false, &bt).unwrap());
        for x in [btn::EAST, btn::LEFT, btn::L2, btn::R2, btn::TOUCHPAD] {
            assert!(a.pressed(x), "button {x}");
        }
        assert_eq!(a.buttons.count_ones(), 5);
        assert_eq!((a.lt, a.rt), (1.0, 0.0));
        assert_eq!(a.battery.unwrap().state, ChargeState::Full);
        assert_eq!(a.touch.unwrap(), [Some((0.0, 0.0)), None]);
    }

    #[test]
    fn truncated_reports_never_panic() {
        for p in [Protocol::DualSense, Protocol::DualShock4] {
            for id in [0x01u8, 0x11, 0x31] {
                for n in 0..80 {
                    let mut r = vec![0xFF; n];
                    if n > 0 {
                        r[0] = id;
                    }
                    let _ = parse(p, true, &r);
                }
            }
        }
    }
}
