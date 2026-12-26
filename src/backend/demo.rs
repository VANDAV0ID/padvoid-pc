//! Simulated controllers for trying the app without hardware (`padvoid-pc --demo`).
//! Also the smallest example of a working [`Backend`].

use super::{Backend, Scan};
use crate::gyro::rotate;
use crate::hub::Device;
use crate::model::*;
use crate::reaction::Target;
use crate::usb::{Endpoint, Hub, Speed, UsbPort};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

pub struct DemoBackend;

/// What the simulated players see on the page with the reaction test: nothing while it is closed,
/// and else the light, if it is on.
static LIGHT: Mutex<Option<Option<(Instant, Target)>>> = Mutex::new(None);

pub fn watch(light: Option<Option<(Instant, Target)>>) {
    *LIGHT.lock().unwrap_or_else(PoisonError::into_inner) = light;
}

/// Presses or flicks a little later than the light, like a real player.
fn react(now: Instant, light: Option<(Instant, Target)>) -> PadState {
    let mut s = PadState::default();
    let Some((lit, target)) = light else { return s };
    static FIRST: OnceLock<Instant> = OnceLock::new();
    let seed = lit.saturating_duration_since(*FIRST.get_or_init(|| lit)).as_millis() as f32;
    let delay = 218.0 + 46.0 * (seed * 0.37).sin();
    let since = now.saturating_duration_since(lit).as_secs_f32() * 1000.0 - delay;
    if (0.0..140.0).contains(&since) {
        match target {
            Target::Any => s.set(btn::SOUTH, true),
            Target::Button(b) => s.set(b, true),
            Target::Direction(a) => {
                let m = (since / 30.0).min(1.0);
                s.left = Stick { x: a.to_radians().cos() * m, y: a.to_radians().sin() * m };
            }
        }
    }
    s
}

fn device(name: &str, family: Family, api: InputApi, link: Link, ids: (u16, u16)) -> DeviceInfo {
    let mut buttons: Vec<u8> = (btn::SOUTH..=btn::RIGHT).collect();
    if family.is_playstation() {
        buttons.extend([btn::TOUCHPAD, btn::MIC]);
    }
    if family == Family::DualSenseEdge {
        buttons.extend([btn::FN_LEFT, btn::FN_RIGHT, btn::PADDLE_LEFT, btn::PADDLE_RIGHT]);
    }
    DeviceInfo {
        key: format!("demo:{name}"),
        name: name.into(),
        family,
        form: Some("Gamepad"),
        api,
        link,
        vid: Some(ids.0),
        pid: Some(ids.1),
        version: Some(0x0100),
        manufacturer: Some("Demo".into()),
        serial: Some("DEMO-0001".into()),
        instance_id: Some(format!("DEMO\\{name}")),
        path: "simulated".into(),
        driver: Some("demo".into()),
        bt_address: (link == Link::Bluetooth).then_some(0xA1B2_C3D4_E5F6),
        layout: Layout::FULL,
        buttons,
        disconnect: vec![if link == Link::Bluetooth { DisconnectMethod::BluetoothLink } else { DisconnectMethod::Disable }],
        can_rumble: !family.is_playstation(),
    }
}

pub fn demo_devices() -> Vec<DeviceInfo> {
    vec![
        device(
            "Demo DualSense Edge",
            Family::DualSenseEdge,
            InputApi::HidNative { protocol: Protocol::DualSense },
            Link::Bluetooth,
            (0x054C, 0x0DF2),
        ),
        device("Demo Xbox Controller", Family::XboxSeries, InputApi::XInput { slot: 0 }, Link::Usb, (0x045E, 0x0B12)),
        device("Demo Basic DualSense", Family::DualSense, InputApi::HidNative { protocol: Protocol::DualSense }, Link::Bluetooth, (0x054C, 0x0CE6)),
        device("Demo Box Controller", Family::BoxController, InputApi::XInput { slot: 1 }, Link::Usb, (0x0738, 0x4726)),
        DeviceInfo {
            buttons: vec![
                btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH, btn::R1, btn::L2, btn::R2, btn::START, btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT,
            ],
            ..device("Demo GameCube Controller", Family::GameCube, InputApi::GameCubeAdapter { port: 0 }, Link::Usb, (0x057E, 0x0337))
        },
    ]
}

/// Where a simulated thumb holds the stick: it rolls around the edge, flicks, moves slowly and
/// lets go, so that every measurement gets what it needs.
fn thumb(t: f32, side: f32) -> Stick {
    let t = t + side * 2.0;
    let phase = t % 24.0;
    // The right stick is slightly oval and stops short on one side.
    let reach = |a: f32| 1.0 - side * 0.045 * (1.0 + a.sin()) / 2.0;
    let polar = |a: f32, m: f32| Stick { x: a.cos() * m, y: a.sin() * m };
    let release = Stick { x: 0.021 * (t / 24.0).floor().sin(), y: 0.013 };
    let to = |s: Stick, k: f32| Stick { x: release.x + (s.x - release.x) * k, y: release.y + (s.y - release.y) * k };
    match phase {
        p if p < 9.0 => to(polar(p * 2.8, reach(p * 2.8)), (p * 6.0).min(1.0)),
        p if p < 14.0 => {
            // One flick per second: 30 ms out, a short hold and back.
            let q = (p - 9.0).fract();
            let a = (p - 9.0).floor() * 1.3;
            to(polar(a, reach(a)), (q / 0.030).min(1.0).min(((0.45 - q) / 0.06).clamp(0.0, 1.0)))
        }
        p if p < 21.0 => {
            let k = (p - 14.0) / 7.0;
            to(polar(0.7 + k, 1.0), 0.5 - 0.5 * (k * std::f32::consts::TAU).cos())
        }
        _ => release,
    }
}

/// Rounds to the steps of a real sensor.
fn steps(s: Stick, bits: i32) -> Stick {
    let half = (2f32.powi(bits) - 1.0) / 2.0;
    let f = |v: f32| (((v + 1.0) * half).round() / half - 1.0).clamp(-1.0, 1.0);
    Stick { x: f(s.x), y: f(s.y) }
}

/// A short Melee routine for the two Smash controllers: dash, wavedash, shield and tilts. Times are
/// in frames, and positions in GameCube units.
fn routine(t: f32, info: &DeviceInfo) -> PadState {
    let boxed = info.family == Family::BoxController;
    let frame = t * 59.94 % 150.0;
    // Each round is a little different, like real hands.
    let round = (t * 59.94 / 150.0).floor();
    let wobble = (round * 2.4).sin();
    let after = |start: f32, length: f32| (start..start + length).contains(&frame);
    let (x, y): (f32, f32) = match frame {
        f if f < 14.0 => (80.0, 0.0),
        f if f < 28.0 => (-80.0, 0.0),
        f if f < 40.0 => (0.0, 0.0),
        // A notch-less stick needs a little more to stay outside the deadzone.
        f if f < 60.0 => if boxed { (76.0, -23.0) } else { (82.0, -28.5) },
        f if f < 72.0 => (0.0, 0.0),
        f if f < 84.0 => (-56.0, -55.0),
        f if f < 96.0 => (0.0, 59.0),
        f if f < 108.0 => (-27.0, 0.0),
        f if f < 120.0 => (59.0, 25.0),
        _ => (0.0, 0.0),
    };
    let (x, y) = if boxed { (x, y) } else { (x * (1.0 + 0.2 * f32::from(f32::abs(x) > 79.0 && y == 0.0)), y + if y == 0.0 { 0.0 } else { wobble * 2.0 }) };
    // Firmware for box controllers sends 257 * units + 128, the adapter plain bytes.
    let unit = |v: f32| if boxed { axis_i16((257.0 * v.round() + 128.0) as i16) } else { v.round() / 100.0 };
    let mut s = PadState { left: Stick { x: unit(x), y: unit(y) }, right: Stick { x: unit(0.0), y: unit(0.0) }, ..Default::default() };
    if after(124.0, 8.0) {
        s.right.x = unit(80.0);
    }
    s.set(btn::NORTH, after(44.0, 2.4) || after(100.0, 2.0));
    let dodge = after(47.0 + wobble * 0.8, 6.0);
    s.rt = if dodge { 1.0 } else if after(74.0, 8.0) { 94.0 / 255.0 } else { 0.0 };
    s.set(btn::R2, dodge);
    s.set(btn::SOUTH, after(64.0, 3.0) || after(90.0, 3.0));
    s.set(btn::EAST, after(110.0, 3.0));
    s.set(btn::R1, after(136.0, 3.0));
    s.set(btn::START, after(146.0, 3.0));
    s
}

fn simulate(t: f32, info: &DeviceInfo) -> PadState {
    if matches!(info.family, Family::BoxController | Family::GameCube) {
        return routine(t, info);
    }
    let bits = if info.family.is_playstation() { 8 } else { 10 };
    let mut s = PadState {
        left: steps(thumb(t, 0.0), bits),
        right: steps(thumb(t, 1.0), bits),
        lt: ((t * 0.9).sin().max(0.0) * 255.0).round() / 255.0,
        rt: ((t * 0.6).cos().max(0.0) * 255.0).round() / 255.0,
        ..Default::default()
    };
    s.set(btn::L2, s.lt > 0.12);
    s.set(btn::R2, s.rt > 0.12);
    s.set(btn::SOUTH, (t * 7.0).fract() < 0.4);
    s.set(info.buttons[(t * 1.5) as usize % info.buttons.len()], true);
    if info.name.contains("Basic") {
        s.mode = ReportMode::Basic;
    } else if info.family.is_playstation() {
        s.battery = Some(Battery { percent: Some(75), level: None, state: ChargeState::Discharging });
        // Swings around one slanted axis. Gravity turns the other way in the controller's view.
        let axis = [0.8f32, 0.0, 0.6];
        let (angle, speed) = (0.55 * (t * 1.1).sin(), 0.55 * 1.1 * (t * 1.1).cos());
        let half = -angle / 2.0;
        let q = [half.cos(), axis[0] * half.sin(), axis[1] * half.sin(), axis[2] * half.sin()];
        s.motion = Some(Motion {
            gyro: axis.map(|a| a * speed.to_degrees()),
            accel: rotate(q, [0.0, 1.0, 0.0]),
        });
        s.touch = Some([Some((0.5 + 0.35 * t.cos(), 0.5 + 0.3 * (t * 1.4).sin())), None]);
    } else {
        s.battery = Some(Battery { percent: None, level: None, state: ChargeState::Wired });
    }
    s
}

impl Backend for DemoBackend {
    fn name(&self) -> &'static str {
        "Demo"
    }

    fn fingerprint(&self) -> u64 {
        0
    }

    fn scan(&self) -> Scan {
        Scan {
            devices: demo_devices(),
            offline: vec![OfflineDevice { name: "Demo offline controller".into(), address: 0x1122_3344_5566 }],
            disabled: vec![DisabledDevice { name: "Demo disabled controller".into(), instance_id: "DEMO\\2".into() }],
            adapters: vec![AdapterDevice { id: "demo".into(), name: "Demo GameCube adapter".into(), in_use: true }],
        }
    }

    fn open(&self, device: Arc<Device>) -> Result<(), String> {
        std::thread::spawn(move || {
            let start = Instant::now();
            while !device.stopping() {
                let now = Instant::now();
                let light = *LIGHT.lock().unwrap_or_else(PoisonError::into_inner);
                let s = match light {
                    Some(light) => react(now, light),
                    None => simulate(now.duration_since(start).as_secs_f32(), &device.info),
                };
                device.live().apply(now, 1, s, &[0x31, 0x10, 0x80, 0x7F, 0x81, 0x80]);
                std::thread::sleep(Duration::from_millis(4));
            }
        });
        Ok(())
    }

    fn set_motors(&self, _: &Device, _: [f32; 2]) -> Result<(), String> {
        Ok(())
    }

    fn usb_port(&self, info: &DeviceInfo) -> Option<UsbPort> {
        let hub = Hub { name: "Demo USB hub".into(), bus_powered: true };
        let hubs = if info.family == Family::XboxSeries { vec![hub] } else { Vec::new() };
        (info.link == Link::Usb).then(|| UsbPort {
            port: Some(3),
            neighbours: if hubs.is_empty() { Vec::new() } else { vec!["Demo webcam".into(), "Demo headset".into()] },
            hubs,
            host: Some("Demo USB 3.2 host controller".into()),
            speed: Some(Speed::Full),
            port_usb3: Some(true),
            type_c: Some(false),
            max_ma: Some(500),
            inputs: vec![Endpoint { address: 0x81, kind: 3, interval: 1 }],
            problem: None,
        })
    }

    fn disconnect(&self, device: &Device, _: DisconnectMethod) -> Result<String, String> {
        Err(format!("{} is simulated, so there is nothing to disconnect.", device.info.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::latency::FlickLog;
    use crate::metrics::Live;
    use crate::stick::Finding;

    #[test]
    fn the_routine_shows_the_smash_measurements() {
        for d in &demo_devices()[3..] {
            let mut l = Live::default();
            l.smash.scale = crate::smash::Scale::of(d, Default::default());
            let start = Instant::now();
            for ms in (0..40_000).step_by(1) {
                let at = start + Duration::from_millis(ms);
                l.apply(at, 1, simulate(ms as f32 / 1000.0, d), &[]);
                l.tick(at);
            }
            let s = &l.smash;
            assert!(s.dodges.len() >= 8 && s.dashes.len() >= 8, "{}: {} {}", d.name, s.dodges.len(), s.dashes.len());
            let frames: Vec<f32> = s.dodges.iter().map(|x| crate::smash::frames(x.after)).collect();
            assert!(frames.iter().all(|f| (2.0..4.1).contains(f)), "{frames:?}");
            assert!(s.dodges.iter().all(|x| (16.0..21.0).contains(&x.angle().unwrap())), "{:?}", s.dodges);
            assert!(l.inputs.per_minute(start + Duration::from_secs(40)).unwrap() > 200);
        }
    }

    /// Runs a whole simulated session through the real measurements.
    #[test]
    fn a_session_gives_plausible_figures() {
        let d = &demo_devices()[0];
        let mut l = Live::default();
        let mut flicks = [FlickLog::default(), FlickLog::default()];
        let start = Instant::now();
        for ms in (0..150_000).step_by(4) {
            let t = ms as f32 / 1000.0;
            let at = start + Duration::from_millis(ms);
            l.apply(at, 1, simulate(t, d), &[]);
            l.tick(at);
            for (log, s) in flicks.iter_mut().zip([&l.left, &l.right]) {
                log.update(s.flick);
            }
        }
        // Six rounds with five flicks each. The simulated thumb needs 30 ms.
        for log in &flicks {
            assert!(log.travel_ms.len() >= 25, "{}", log.travel_ms.len());
            assert!((28.0..40.0).contains(&log.fastest().unwrap()), "{:?}", log.fastest());
        }
        let hz = l.rate.summary(start + Duration::from_secs(150)).hz;
        assert!((hz - 250.0).abs() < 0.5, "{hz}");
        assert!(l.left.edge.circle_error().unwrap() < 0.01);
        assert!(l.right.edge.circle_error().unwrap() > 0.015);
        for (s, bits) in [(&l.left, 8.0), (&l.right, 8.0)] {
            let r = s.steps.resolution(2.0).unwrap();
            assert!((r.bits - bits).abs() < 0.15, "{r:?}");
            assert_eq!(s.low_resolution(), Finding::None);
            assert!(s.center_error().unwrap() < 0.04);
        }
        assert_eq!(l.left.incomplete_range(), Finding::None);
        assert!(matches!(l.right.incomplete_range(), Finding::Found { value, .. } if value > 0.94 && value < 0.97));
        // The simulated gyro and gravity agree, so the picture follows the real tilt.
        let tilt = l.gyro.q[0].clamp(-1.0, 1.0).acos().to_degrees() * 2.0;
        assert!(tilt < 40.0, "{tilt}");
        assert!((l.gyro.peak - 34.7).abs() < 1.0, "{}", l.gyro.peak);
    }
}
