//! Linux backend on top of evdev.
//!
//! Reading needs access to `/dev/input/event*`. Desktop sessions normally get that through udev's
//! `uaccess` rules for game controllers, otherwise join the `input` group.

use super::{Backend, Scan};
use crate::catalog;
use crate::hub::Device;
use crate::model::*;
use evdev::{AbsoluteAxisCode as Abs, BusType, EventSummary, KeyCode as Key};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

pub struct LinuxBackend;

const KEYS: [(Key, u8); 17] = [
    (Key::BTN_SOUTH, btn::SOUTH),
    (Key::BTN_EAST, btn::EAST),
    (Key::BTN_WEST, btn::WEST),
    (Key::BTN_NORTH, btn::NORTH),
    (Key::BTN_TL, btn::L1),
    (Key::BTN_TR, btn::R1),
    (Key::BTN_TL2, btn::L2),
    (Key::BTN_TR2, btn::R2),
    (Key::BTN_SELECT, btn::SELECT),
    (Key::BTN_START, btn::START),
    (Key::BTN_THUMBL, btn::L3),
    (Key::BTN_THUMBR, btn::R3),
    (Key::BTN_MODE, btn::GUIDE),
    (Key::BTN_DPAD_UP, btn::UP),
    (Key::BTN_DPAD_DOWN, btn::DOWN),
    (Key::BTN_DPAD_LEFT, btn::LEFT),
    (Key::BTN_DPAD_RIGHT, btn::RIGHT),
];

fn button(k: Key, gamepad: bool) -> Option<u8> {
    if gamepad && let Some((_, b)) = KEYS.iter().find(|(c, _)| *c == k) {
        return Some(*b);
    }
    // Joystick buttons start at BTN_JOYSTICK, extra paddles at BTN_TRIGGER_HAPPY.
    let n = match k.code() {
        c @ 0x120..=0x13F => c - 0x120,
        c @ 0x2C0..=0x2E7 => c - 0x2C0 + 32,
        _ => return None,
    };
    Some(btn::NUMBERED + n as u8).filter(|b| *b < btn::COUNT)
}

fn event_nodes() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir("/dev/input")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("event")))
        .collect();
    v.sort();
    v
}

fn parse_mac(s: &str) -> Option<u64> {
    let hex: String = s.split(':').collect();
    (s.len() == 17 && hex.len() == 12).then(|| u64::from_str_radix(&hex, 16).ok())?
}

fn probe(path: &Path) -> Option<DeviceInfo> {
    let dev = evdev::Device::open(path).ok()?;
    let keys = dev.supported_keys()?;
    let gamepad = keys.contains(Key::BTN_SOUTH);
    if !gamepad && !keys.contains(Key::BTN_TRIGGER) {
        return None;
    }
    let axes: Vec<Abs> = dev.supported_absolute_axes().map(|a| a.iter().collect()).unwrap_or_default();
    let has = |a: Abs| axes.contains(&a);
    let id = dev.input_id();
    let (vid, pid) = (id.vendor(), id.product());
    let known = catalog::find(vid, pid);
    let mut buttons: Vec<u8> = keys.iter().filter_map(|k| button(k, gamepad)).collect();
    if has(Abs::ABS_HAT0X) {
        buttons.extend([btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT]);
    }
    buttons.sort_unstable();
    buttons.dedup();
    let link = match id.bus_type() {
        BusType::BUS_USB => Link::Usb,
        BusType::BUS_BLUETOOTH => Link::Bluetooth,
        BusType::BUS_VIRTUAL => Link::Virtual,
        _ => Link::Unknown,
    };
    let bt_address = dev.unique_name().and_then(parse_mac).filter(|_| link == Link::Bluetooth);
    let sys = PathBuf::from("/sys/class/input").join(path.file_name()?).join("device/device/driver");
    let driver = std::fs::read_link(sys).ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned()));
    let right = has(Abs::ABS_RX) && has(Abs::ABS_RY);
    Some(DeviceInfo {
        key: format!("evdev:{}", path.display()),
        name: dev.name().or(known.map(|k| k.name)).unwrap_or("Game controller").to_owned(),
        family: known.map_or(Family::Generic, |k| k.family),
        form: Some(if gamepad { "Gamepad" } else { "Joystick" }),
        api: InputApi::Evdev,
        link,
        vid: Some(vid),
        pid: Some(pid),
        version: Some(id.version()),
        manufacturer: catalog::vendor(vid).map(str::to_owned),
        serial: dev.unique_name().filter(|s| !s.is_empty()).map(str::to_owned),
        instance_id: dev.physical_path().map(str::to_owned),
        path: path.display().to_string(),
        driver,
        bt_address,
        layout: Layout {
            left_stick: has(Abs::ABS_X) && has(Abs::ABS_Y),
            right_stick: right || (has(Abs::ABS_Z) && has(Abs::ABS_RZ)),
            triggers: right && has(Abs::ABS_Z) && has(Abs::ABS_RZ),
        },
        buttons,
        disconnect: bt_address.map(|_| DisconnectMethod::BluetoothLink).into_iter().collect(),
        can_rumble: false,
    })
}

/// Kernel event times use the wall clock, and the rest of the app uses `Instant`.
fn to_instant(t: SystemTime) -> Instant {
    let now = Instant::now();
    now.checked_sub(t.elapsed().unwrap_or(Duration::ZERO)).unwrap_or(now)
}

fn run(mut dev: evdev::Device, device: &Device) {
    let ranges: HashMap<u16, (f32, f32)> = dev
        .get_absinfo()
        .into_iter()
        .flatten()
        .map(|(c, i)| (c.0, (i.minimum() as f32, i.maximum() as f32)))
        .collect();
    let gamepad = device.info.buttons.contains(&btn::SOUTH);
    let z_is_trigger = device.info.layout.triggers;
    let mut s = PadState::default();
    let set = |s: &mut PadState, b: u8, on: bool| {
        s.buttons = s.buttons & !(1 << b) | u128::from(on) << b;
    };
    while !device.stopping() {
        // evdev reads block, so wait with a timeout first to notice a stop request.
        if !wait_readable(dev.as_raw_fd()) {
            continue;
        }
        let Ok(events) = dev.fetch_events() else {
            device.mark_ended();
            return;
        };
        for e in events {
            match e.destructure() {
                EventSummary::Key(_, k, v) => {
                    if let Some(b) = button(k, gamepad) {
                        set(&mut s, b, v != 0);
                    }
                }
                EventSummary::AbsoluteAxis(_, a, v) => {
                    let (min, max) = ranges.get(&a.0).copied().unwrap_or((-32768.0, 32767.0));
                    let unit = if max > min { ((v as f32 - min) / (max - min)).clamp(0.0, 1.0) } else { 0.5 };
                    let axis = unit * 2.0 - 1.0;
                    match a {
                        Abs::ABS_X => s.left.x = axis,
                        Abs::ABS_Y => s.left.y = -axis,
                        Abs::ABS_RX => s.right.x = axis,
                        Abs::ABS_RY => s.right.y = -axis,
                        Abs::ABS_Z if z_is_trigger => s.lt = unit,
                        Abs::ABS_RZ if z_is_trigger => s.rt = unit,
                        Abs::ABS_Z => s.right.x = axis,
                        Abs::ABS_RZ => s.right.y = -axis,
                        Abs::ABS_HAT0X => {
                            set(&mut s, btn::LEFT, v < 0);
                            set(&mut s, btn::RIGHT, v > 0);
                        }
                        Abs::ABS_HAT0Y => {
                            set(&mut s, btn::UP, v < 0);
                            set(&mut s, btn::DOWN, v > 0);
                        }
                        _ => {}
                    }
                }
                EventSummary::Synchronization(..) => {
                    device.live().apply(to_instant(e.timestamp()), 1, s.clone(), &[]);
                }
                _ => {}
            }
        }
    }
}

fn wait_readable(fd: i32) -> bool {
    #[repr(C)]
    struct PollFd {
        fd: i32,
        events: i16,
        revents: i16,
    }
    unsafe extern "C" {
        fn poll(fds: *mut PollFd, n: core::ffi::c_ulong, timeout_ms: i32) -> i32;
    }
    let mut p = PollFd { fd, events: 1, revents: 0 };
    // SAFETY: one valid pollfd with the layout from poll(2).
    unsafe { poll(&mut p, 1, 200) > 0 }
}

impl Backend for LinuxBackend {
    fn name(&self) -> &'static str {
        "Linux"
    }

    fn fingerprint(&self) -> u64 {
        let mut h = DefaultHasher::new();
        for p in event_nodes() {
            // Permissions can arrive slightly later than the node, so readability counts too.
            (std::fs::File::open(&p).is_ok(), p).hash(&mut h);
        }
        h.finish()
    }

    fn scan(&self) -> Scan {
        Scan { devices: event_nodes().iter().filter_map(|p| probe(p)).collect(), ..Default::default() }
    }

    fn open(&self, device: Arc<Device>) -> Result<(), String> {
        let dev = evdev::Device::open(&device.info.path)
            .map_err(|e| format!("Could not open {}: {e}", device.info.path))?;
        std::thread::Builder::new()
            .name("evdev-reader".into())
            .spawn(move || run(dev, &device))
            .map(drop)
            .map_err(|e| format!("Could not start the reader: {e}"))
    }

    fn usb_port(&self, info: &DeviceInfo) -> Option<crate::usb::UsbPort> {
        let node = Path::new(&info.path).file_name().filter(|_| info.link == Link::Usb)?;
        crate::usb::from_sysfs(&std::fs::canonicalize(Path::new("/sys/class/input").join(node)).ok()?)
    }

    fn disconnect(&self, device: &Device, method: DisconnectMethod) -> Result<String, String> {
        let (DisconnectMethod::BluetoothLink, Some(address)) = (method, device.info.bt_address) else {
            return Err("Unplug the cable to disconnect this controller.".into());
        };
        let out = Command::new("bluetoothctl")
            .args(["disconnect", &format_bt_address(address)])
            .output()
            .map_err(|e| format!("Could not start bluetoothctl: {e}"))?;
        if out.status.success() {
            Ok(format!("{} disconnected. It is still paired.", device.info.name))
        } else {
            Err(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        }
    }
}
