//! XInput, including the unnamed exports that Steam, SDL and Chromium also rely on.

use super::node::{interface_instance, interfaces, wide};
use crate::hub::Device;
use crate::model::*;
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::core::GUID;

pub const SLOTS: u8 = 4;
const CAPS_WIRELESS: u16 = 0x0002;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Gamepad {
    buttons: u16,
    lt: u8,
    rt: u8,
    lx: i16,
    ly: i16,
    rx: i16,
    ry: i16,
}

/// The unnamed variant of `XInputGetState` can write four bytes more than the public struct.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct State {
    packet: u32,
    pad: Gamepad,
    reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Vibration {
    low: u16,
    high: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Capabilities {
    kind: u8,
    subtype: u8,
    flags: u16,
    pad: Gamepad,
    vibration: Vibration,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct CapabilitiesEx {
    base: Capabilities,
    vendor: u16,
    product: u16,
    version: u16,
    unknown1: u16,
    unknown2: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct BatteryInfo {
    kind: u8,
    level: u8,
}

type Raw = unsafe extern "system" fn() -> isize;
type GetState = unsafe extern "system" fn(u32, *mut State) -> u32;
type SetState = unsafe extern "system" fn(u32, *const Vibration) -> u32;
type GetCapabilities = unsafe extern "system" fn(u32, u32, *mut Capabilities) -> u32;
type GetCapabilitiesEx = unsafe extern "system" fn(u32, u32, u32, *mut CapabilitiesEx) -> u32;
type GetBattery = unsafe extern "system" fn(u32, u8, *mut BatteryInfo) -> u32;
type PowerOff = unsafe extern "system" fn(u32) -> u32;

struct Api {
    get_state: GetState,
    set_state: SetState,
    get_caps: GetCapabilities,
    get_caps_ex: Option<GetCapabilitiesEx>,
    battery: Option<GetBattery>,
    power_off: Option<PowerOff>,
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| {
        let name = wide("xinput1_4.dll");
        // SAFETY: loads only from System32. The function types match the exports, and ordinals
        // 100, 103 and 108 have been stable in this DLL since Windows 8.
        unsafe {
            let dll = LoadLibraryExW(name.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if dll.is_null() {
                return None;
            }
            let named = |n: &'static [u8]| GetProcAddress(dll, n.as_ptr());
            let ordinal = |n: usize| GetProcAddress(dll, n as *const u8);
            use std::mem::transmute;
            Some(Api {
                get_state: transmute::<Raw, GetState>(ordinal(100).or_else(|| named(b"XInputGetState\0"))?),
                set_state: transmute::<Raw, SetState>(named(b"XInputSetState\0")?),
                get_caps: transmute::<Raw, GetCapabilities>(named(b"XInputGetCapabilities\0")?),
                get_caps_ex: ordinal(108).map(|f| transmute::<Raw, GetCapabilitiesEx>(f)),
                battery: named(b"XInputGetBatteryInformation\0").map(|f| transmute::<Raw, GetBattery>(f)),
                power_off: ordinal(103).map(|f| transmute::<Raw, PowerOff>(f)),
            })
        }
    })
    .as_ref()
}

fn read(slot: u8) -> Option<State> {
    let mut s = State::default();
    // SAFETY: `s` is at least as large as either variant of the call writes.
    (unsafe { (api()?.get_state)(u32::from(slot), &mut s) } == ERROR_SUCCESS).then_some(s)
}

/// One bit per connected slot.
pub fn connected_slots() -> u8 {
    (0..SLOTS).filter(|s| read(*s).is_some()).fold(0, |m, s| m | 1 << s)
}

#[derive(Clone, Copy, Default, Debug)]
pub struct SlotInfo {
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub version: Option<u16>,
    subtype: u8,
    pub wireless: bool,
    pub motors: bool,
}

impl SlotInfo {
    pub fn form(&self) -> Option<&'static str> {
        Some(match self.subtype {
            0x01 => "Gamepad",
            0x02 => "Racing wheel",
            0x03 => "Arcade stick",
            0x04 => "Flight stick",
            0x05 => "Dance pad",
            0x06 | 0x07 => "Guitar",
            0x08 => "Drum kit",
            0x0B => "Bass guitar",
            0x13 => "Arcade pad",
            _ => return None,
        })
    }
}

pub fn slot_info(slot: u8) -> Option<SlotInfo> {
    let api = api()?;
    let mut base = Capabilities::default();
    // SAFETY: the structure matches XINPUT_CAPABILITIES.
    if unsafe { (api.get_caps)(u32::from(slot), 0, &mut base) } != ERROR_SUCCESS {
        return None;
    }
    let mut info = SlotInfo {
        subtype: base.subtype,
        wireless: base.flags & CAPS_WIRELESS != 0,
        motors: base.vibration.low != 0 || base.vibration.high != 0,
        ..Default::default()
    };
    if let Some(f) = api.get_caps_ex {
        let mut ex = CapabilitiesEx::default();
        // SAFETY: the structure matches SDL's definition. The first argument must be 1.
        if unsafe { f(1, u32::from(slot), 0, &mut ex) } == ERROR_SUCCESS && ex.vendor != 0 {
            info.vid = Some(ex.vendor);
            info.pid = Some(ex.product);
            info.version = Some(ex.version);
        }
    }
    Some(info)
}

fn battery(slot: u8) -> Option<Battery> {
    let mut b = BatteryInfo::default();
    // SAFETY: the structure matches XINPUT_BATTERY_INFORMATION. 0 selects the gamepad.
    if unsafe { (api()?.battery?)(u32::from(slot), 0, &mut b) } != ERROR_SUCCESS {
        return None;
    }
    let level = match b.level {
        0 => "Empty",
        1 => "Low",
        2 => "Medium",
        _ => "Full",
    };
    match b.kind {
        1 => Some(Battery { percent: None, level: None, state: ChargeState::Wired }),
        2 | 3 => Some(Battery { percent: None, level: Some(level), state: ChargeState::Discharging }),
        _ => None,
    }
}

pub fn power_off(slot: u8) -> Result<(), String> {
    let f = api().and_then(|a| a.power_off).ok_or("This version of XInput cannot switch controllers off.")?;
    // SAFETY: takes a plain slot number.
    match unsafe { f(u32::from(slot)) } {
        ERROR_SUCCESS => Ok(()),
        ERROR_DEVICE_NOT_CONNECTED => Err("The controller is not connected any more.".into()),
        e => Err(format!("XInput refused to switch the controller off (error {e}).")),
    }
}

pub fn rumble(slot: u8, low: u16, high: u16) -> bool {
    let v = Vibration { low, high };
    // SAFETY: the structure matches XINPUT_VIBRATION.
    api().is_some_and(|a| unsafe { (a.set_state)(u32::from(slot), &v) } == ERROR_SUCCESS)
}

/// Interface class of every driver that serves XInput.
pub const XUSB_INTERFACE: GUID = GUID::from_u128(0xEC87F1E3_C13B_4100_B5F7_8B84D54260CB);
const IOCTL_XUSB_GET_LED_STATE: u32 = 0x8000_E008;

/// Finds out which device node serves which slot.
///
/// XInput has no call for this, but it assigns slots by lighting the matching quarter of the
/// ring of light, and the driver reports that LED state.
pub fn slot_instances() -> HashMap<u8, String> {
    let mut map = HashMap::new();
    for path in interfaces(&XUSB_INTERFACE) {
        let Some(instance) = interface_instance(&path) else { continue };
        let w = wide(&path);
        // SAFETY: `w` is NUL-terminated and the handle is closed below.
        let h = unsafe {
            CreateFileW(
                w.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if h == INVALID_HANDLE_VALUE {
            continue;
        }
        // One wireless receiver serves up to four controllers.
        for index in 0..SLOTS {
            let request = [0x01u8, 0x01, index]; // version 1.1, controller index
            let mut reply = [0u8; 3];
            let mut n = 0;
            // SAFETY: both buffers outlive the call and their sizes are passed.
            let ok = unsafe {
                DeviceIoControl(
                    h,
                    IOCTL_XUSB_GET_LED_STATE,
                    request.as_ptr().cast(),
                    request.len() as u32,
                    reply.as_mut_ptr().cast(),
                    reply.len() as u32,
                    &mut n,
                    null_mut(),
                )
            };
            if ok != 0
                && n >= 3
                && let Some(slot) = slot_from_led(reply[2])
            {
                map.entry(slot).or_insert_with(|| instance.clone());
            }
        }
        // SAFETY: `h` is open.
        unsafe { CloseHandle(h) };
    }
    map
}

/// LED patterns 2 to 5 blink a quarter and then keep it on, 6 to 9 only keep it on.
fn slot_from_led(led: u8) -> Option<u8> {
    (2..=9).contains(&led).then(|| (led - 2) % 4)
}

fn decode(p: &Gamepad, battery: Option<Battery>) -> PadState {
    const MAP: [(u16, u8); 15] = [
        (0x0001, btn::UP),
        (0x0002, btn::DOWN),
        (0x0004, btn::LEFT),
        (0x0008, btn::RIGHT),
        (0x0010, btn::START),
        (0x0020, btn::SELECT),
        (0x0040, btn::L3),
        (0x0080, btn::R3),
        (0x0100, btn::L1),
        (0x0200, btn::R1),
        (0x0400, btn::GUIDE),
        (0x1000, btn::SOUTH),
        (0x2000, btn::EAST),
        (0x4000, btn::WEST),
        (0x8000, btn::NORTH),
    ];
    let mut s = PadState {
        left: Stick { x: axis_i16(p.lx), y: axis_i16(p.ly) },
        right: Stick { x: axis_i16(p.rx), y: axis_i16(p.ry) },
        lt: f32::from(p.lt) / 255.0,
        rt: f32::from(p.rt) / 255.0,
        battery,
        ..Default::default()
    };
    for (mask, b) in MAP {
        s.set(b, p.buttons & mask != 0);
    }
    // XInput has no trigger buttons. This is the threshold from Microsoft's header.
    s.set(btn::L2, p.lt > 30);
    s.set(btn::R2, p.rt > 30);
    s
}

fn raw_bytes(s: &State) -> [u8; 16] {
    let mut r = [0; 16];
    r[..4].copy_from_slice(&s.packet.to_le_bytes());
    r[4..6].copy_from_slice(&s.pad.buttons.to_le_bytes());
    r[6] = s.pad.lt;
    r[7] = s.pad.rt;
    for (i, v) in [s.pad.lx, s.pad.ly, s.pad.rx, s.pad.ry].into_iter().enumerate() {
        r[8 + i * 2..10 + i * 2].copy_from_slice(&v.to_le_bytes());
    }
    r
}

/// Wakes up about every 0.5 ms without raising the system-wide timer rate. At 1 ms, the timer's own
/// rounding would look like jitter on a 1000 Hz controller.
struct Ticker(HANDLE);

impl Ticker {
    fn new() -> Self {
        // SAFETY: no name and default security. The handle is closed on drop.
        Ticker(unsafe {
            CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS)
        })
    }

    fn wait(&self) {
        let due = -5_000i64; // 0.5 ms in 100 ns units, relative
        // SAFETY: the timer handle is valid when non-null, and `due` outlives the call.
        unsafe {
            if self.0.is_null() || SetWaitableTimer(self.0, &due, 0, None, null(), 0) == 0 {
                std::thread::sleep(std::time::Duration::from_millis(1));
            } else {
                WaitForSingleObject(self.0, 50);
            }
        }
    }
}

impl Drop for Ticker {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: owned handle.
            unsafe { CloseHandle(self.0) };
        }
    }
}

pub fn spawn_reader(device: Arc<Device>, slot: u8) -> Result<(), String> {
    std::thread::Builder::new()
        .name(format!("xinput-{slot}"))
        .spawn(move || {
            super::raise_thread_priority();
            let ticker = Ticker::new();
            let mut packet = None;
            let mut level = battery(slot);
            let mut level_at = Instant::now();
            while !device.stopping() {
                let Some(s) = read(slot) else {
                    device.mark_ended();
                    return;
                };
                let now = Instant::now();
                let refresh = now.duration_since(level_at).as_secs() >= 5;
                if refresh {
                    level = battery(slot);
                    level_at = now;
                }
                // The packet number counts every changed report, also those between two samples.
                match packet {
                    Some(p) if p == s.packet => {
                        if refresh {
                            device.live().state.battery = level;
                        }
                    }
                    previous => {
                        let count = previous.map_or(1, |p: u32| s.packet.wrapping_sub(p));
                        // A driver restart can reset the counter. That is not a million reports.
                        let count = if count > 1000 { 1 } else { count };
                        packet = Some(s.packet);
                        device.live().apply(now, count, decode(&s.pad, level), &raw_bytes(&s));
                    }
                }
                ticker.wait();
            }
        })
        .map(drop)
        .map_err(|e| format!("Could not start the XInput reader: {e}"))
}

pub const BUTTONS: [u8; 17] = [
    btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH, btn::L1, btn::R1, btn::L2, btn::R2, btn::SELECT,
    btn::START, btn::L3, btn::R3, btn::GUIDE, btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_sizes_match_the_headers() {
        assert_eq!(size_of::<Gamepad>(), 12);
        assert_eq!(size_of::<Capabilities>(), 20);
        assert_eq!(size_of::<CapabilitiesEx>(), 32);
        assert_eq!(size_of::<BatteryInfo>(), 2);
    }

    #[test]
    fn led_patterns_map_to_slots() {
        assert_eq!([0, 1, 2, 5, 6, 9, 10].map(slot_from_led), [None, None, Some(0), Some(3), Some(0), Some(3), None]);
    }

    #[test]
    fn decodes_sticks_triggers_and_buttons() {
        let s = decode(
            &Gamepad { buttons: 0x1401, lt: 255, rt: 30, lx: i16::MAX, ly: i16::MIN, rx: 0, ry: 0 },
            None,
        );
        assert_eq!((s.left.x, s.left.y, s.lt), (1.0, -1.0, 1.0));
        let on: Vec<u8> = (0..btn::COUNT).filter(|b| s.pressed(*b)).collect();
        assert_eq!(on, [btn::SOUTH, btn::L2, btn::GUIDE, btn::UP]);
    }
}
