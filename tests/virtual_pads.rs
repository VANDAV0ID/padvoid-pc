//! End-to-end tests through the real Windows driver stack, with virtual controllers.
//!
//! They need the ViGEmBus driver, so they only run when asked for:
//!
//! ```text
//! cargo test --test virtual_pads -- --ignored
//! ```
//!
//! Steam's desktop layout turns controller input into mouse clicks and key presses. These tests
//! therefore keep sticks and triggers inside its dead zone and press only the left bumper, which
//! Steam maps to a lone Ctrl key.
#![cfg(windows)]

use padvoid_pc::backend::{self, Backend};
use padvoid_pc::hub::{Device, Hub, refresh};
use padvoid_pc::model::*;
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};
use vigem_client::*;

const MS: Duration = Duration::from_millis(1);
const LEFT_BUMPER: u16 = 0x0100;

fn wait_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(x) = f() {
            return x;
        }
        assert!(start.elapsed() < Duration::from_secs(8), "timed out waiting for {what}");
        sleep(MS * 50);
    }
}

fn find(hub: &Hub, backend: &dyn Backend, what: &str, f: impl Fn(&DeviceInfo) -> bool) -> Arc<Device> {
    wait_for(what, || {
        refresh(hub, backend);
        hub.snapshot().devices.into_iter().find(|d| f(&d.info))
    })
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.005
}

#[test]
#[ignore = "needs ViGEmBus"]
fn xbox_360_controller() {
    let backend = backend::native();
    let hub = Hub::default();
    refresh(&hub, backend.as_ref());
    let before: Vec<InputApi> = hub.snapshot().devices.iter().map(|d| d.info.api.clone()).collect();
    let client = Client::connect().expect("ViGEmBus is installed");
    let mut pad = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
    pad.plugin().unwrap();
    pad.wait_ready().unwrap();

    let d = find(&hub, backend.as_ref(), "the virtual pad", |i| {
        i.link == Link::Virtual && i.instance_id.as_deref().is_some_and(|x| x.starts_with(r"USB\VID_045E&PID_028E"))
    });
    assert_eq!((d.info.vid, d.info.pid, d.info.family), (Some(0x045E), Some(0x028E), Family::Xbox360));
    let id = d.info.instance_id.clone().unwrap();
    // ViGEm's own `get_user_index` answers 0 even when another controller holds slot 0, so it is no
    // reference. The slot must have been free before, and the values below must arrive in it.
    assert!(!before.contains(&d.info.api), "{:?} was already taken", d.info.api);

    // Axes and scaling.
    let mut g = XGamepad { thumb_lx: 3277, thumb_ly: -1638, thumb_rx: -3277, thumb_ry: 1638, left_trigger: 10, ..Default::default() };
    pad.update(&g).unwrap();
    wait_for("the axes", || {
        let s = d.live().state.clone();
        (close(s.left.x, 0.1) && close(s.left.y, -0.05) && close(s.right.x, -0.1) && close(s.right.y, 0.05) && close(s.lt, 10.0 / 255.0))
            .then_some(())
    });

    // Five clicks, and none of them lost.
    sleep(MS * 100);
    let start = Instant::now();
    for _ in 0..5 {
        g.buttons.raw = LEFT_BUMPER;
        pad.update(&g).unwrap();
        sleep(MS * 15);
        g.buttons.raw = 0;
        pad.update(&g).unwrap();
        sleep(MS * 60);
    }
    assert!(start.elapsed() < Duration::from_millis(900));
    {
        let l = d.live();
        let c = &l.clicks[btn::L1 as usize];
        assert_eq!((c.total, c.peak_cps, c.cps(Instant::now())), (5, 5, 5));
        let hold = c.last_hold.unwrap();
        assert!(hold > MS * 12 && hold < MS * 30, "held for {hold:?}");
    }

    // The measured rate against the rate that was really sent.
    d.live().reset_stats();
    let start = Instant::now();
    let mut sent = 0;
    while start.elapsed() < MS * 1500 {
        g.thumb_lx = if sent % 2 == 0 { 1000 } else { 2000 };
        pad.update(&g).unwrap();
        sent += 1;
        sleep(MS * 3);
    }
    let actual = sent as f32 / start.elapsed().as_secs_f32();
    let r = d.live().rate.summary(Instant::now());
    println!("XInput: sent {actual:.1} Hz, measured {:.1} Hz", r.hz);
    assert!((r.hz - actual).abs() / actual < 0.01, "sent {actual} Hz, measured {} Hz", r.hz);

    // Vibration reaches the pad in the chosen strength: left motor first, then right motor.
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    pad.request_notification().unwrap().spawn_thread(move |_, n| log.lock().unwrap().push((n.large_motor, n.small_motor)));
    backend.rumble(&d, [1.0, 0.5]).unwrap();
    wait_for("the motors to stop", || (seen.lock().unwrap().last() == Some(&(0, 0))).then_some(()));
    // The driver repeats commands that have not changed.
    let mut seen: Vec<_> = seen.lock().unwrap().iter().copied().filter(|n| *n != (0, 0)).collect();
    seen.dedup();
    assert_eq!(seen, [(255, 0), (0, 128)]);

    // Without administrator rights the helper gets as far as Windows, which then says no.
    assert_eq!(backend::windows::run_helper("disable", &id), 51, "expected CR_ACCESS_DENIED");

    pad.unplug().unwrap();
    wait_for("the pad to disappear", || {
        refresh(&hub, backend.as_ref());
        hub.snapshot().devices.iter().all(|x| x.info.instance_id.as_deref() != Some(&id)).then_some(())
    });
    assert!(d.stopping());
}

#[test]
#[ignore = "needs ViGEmBus"]
fn dualshock_4_with_both_hid_decoders() {
    let backend = backend::native();
    let hub = Hub::default();
    let client = Client::connect().expect("ViGEmBus is installed");
    let mut pad = DualShock4Wired::new(client, TargetId::DUALSHOCK4_WIRED);
    pad.plugin().unwrap();
    pad.wait_ready().unwrap();

    let d = find(&hub, backend.as_ref(), "the virtual pad", |i| i.family == Family::DualShock4 && i.link == Link::Virtual);
    assert_eq!(d.info.api, InputApi::HidNative { protocol: Protocol::DualShock4 });
    assert!(d.info.instance_id.as_deref().unwrap().starts_with(r"HID\VID_054C&PID_05C4"));

    // The same device again, decoded from its report descriptor like an unknown controller.
    let generic = Device::new(DeviceInfo { api: InputApi::HidGeneric, ..d.info.clone() });
    backend.open(generic.clone()).unwrap();

    let mut r = DS4Report { thumb_lx: 0x8A, thumb_ly: 0x76, thumb_rx: 0x76, thumb_ry: 0x8A, trigger_l: 10, ..Default::default() };
    r.buttons = 0x0008 | LEFT_BUMPER;
    sleep(MS * 200);
    pad.update(&r).unwrap();
    sleep(MS * 60);
    let (a, b) = (d.live().state.clone(), generic.live().state.clone());
    r.buttons = 0x0008;
    pad.update(&r).unwrap();

    for s in [&a, &b] {
        assert!(close(s.left.x, axis_u8(0x8A)) && close(s.left.y, -axis_u8(0x76)), "{s:?}");
        assert!(close(s.right.x, axis_u8(0x76)) && close(s.right.y, -axis_u8(0x8A)), "{s:?}");
        assert!(close(s.lt, 10.0 / 255.0), "{s:?}");
    }
    assert_eq!(a.buttons, 1 << btn::L1);
    assert_eq!(b.buttons, 1 << (btn::NUMBERED + 4), "L1 is button 5 in the DualShock 4 descriptor");
    wait_for("the release", || (d.live().clicks[btn::L1 as usize].last_hold.is_some()).then_some(()));
    println!("DualShock 4: {:?}", d.live().rate.summary(Instant::now()));
    generic.live().error = Some("done".into());
    pad.unplug().unwrap();
}

#[test]
#[ignore = "reads the device tree of this PC"]
fn helper_refuses_everything_that_is_not_a_controller() {
    assert_eq!(backend::windows::run_helper("disable", r"HTREE\ROOT\0"), 1002);
    assert_eq!(backend::windows::run_helper("disable", r"USB\VID_FFFF&PID_FFFF\NOPE"), 1001);
}

#[test]
#[ignore = "downloads the public databases"]
fn online_lookup() {
    let o = padvoid_pc::lookup::look_up(0x054C, 0x0CE6, Family::DualSense);
    assert_eq!(o.problems, Vec::<String>::new());
    assert_eq!(o.vendor.as_deref(), Some("Sony Corp."));
    assert!(o.product.unwrap().contains("DualSense"));
    assert_eq!(o.sdl_type.as_deref(), Some("PS5Controller"));
    assert!(o.community_names.iter().any(|n| n == "PS5 Controller"));
    assert!(o.article.unwrap().url.starts_with("https://en.wikipedia.org/"));

    let o = padvoid_pc::lookup::look_up(0x31E3, 0x1400, Family::AnalogKeyboard);
    println!("Wooting: {:?} {:?} {:?}", o.vendor, o.product, o.community_names);
    let o = padvoid_pc::lookup::look_up(0x0738, 0x4726, Family::Xbox360);
    println!("Pico: {:?} {:?} {:?}", o.vendor, o.product, o.sdl_name);
}
