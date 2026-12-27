//! Controllers read as HID devices, with overlapped reads so every report gets its own timestamp.

use super::node::{Node, bluetooth_address, interface_instance, interfaces, wide};
use crate::hub::Device;
use crate::model::*;
use crate::{catalog, sinput, sony};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::time::Instant;
use windows_sys::Win32::Devices::HumanInterfaceDevice::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, ResetEvent, WaitForSingleObject};

const PAGE_DESKTOP: u16 = 0x01;
const PAGE_SIMULATION: u16 = 0x02;
const PAGE_BUTTON: u16 = 0x09;

struct Handle(HANDLE);

// SAFETY: a file handle can be used from any thread.
unsafe impl Send for Handle {}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: owned and valid.
        unsafe { CloseHandle(self.0) };
    }
}

fn open(path: &str, access: u32) -> Result<Handle, u32> {
    let w = wide(path);
    // SAFETY: `w` is NUL-terminated. The handle is owned by the returned value.
    unsafe {
        let h = CreateFileW(
            w.as_ptr(),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            null_mut(),
        );
        if h == INVALID_HANDLE_VALUE { Err(GetLastError()) } else { Ok(Handle(h)) }
    }
}

struct Preparsed(PHIDP_PREPARSED_DATA);

// SAFETY: the data is only read after creation.
unsafe impl Send for Preparsed {}

impl Drop for Preparsed {
    fn drop(&mut self) {
        // SAFETY: allocated by HidD_GetPreparsedData.
        unsafe { HidD_FreePreparsedData(self.0) };
    }
}

fn preparsed(h: &Handle) -> Option<(Preparsed, HIDP_CAPS)> {
    let mut p = 0 as PHIDP_PREPARSED_DATA;
    let mut caps = HIDP_CAPS::default();
    // SAFETY: the out pointers outlive the calls.
    unsafe {
        if !HidD_GetPreparsedData(h.0, &mut p) {
            return None;
        }
        let p = Preparsed(p);
        (HidP_GetCaps(p.0, &mut caps) == HIDP_STATUS_SUCCESS).then_some((p, caps))
    }
}

type StringCall = unsafe extern "system" fn(HANDLE, *mut core::ffi::c_void, u32) -> bool;

unsafe extern "system" fn product(h: HANDLE, b: *mut core::ffi::c_void, n: u32) -> bool {
    unsafe { HidD_GetProductString(h, b, n) }
}
unsafe extern "system" fn manufacturer(h: HANDLE, b: *mut core::ffi::c_void, n: u32) -> bool {
    unsafe { HidD_GetManufacturerString(h, b, n) }
}
unsafe extern "system" fn serial(h: HANDLE, b: *mut core::ffi::c_void, n: u32) -> bool {
    unsafe { HidD_GetSerialNumberString(h, b, n) }
}

fn string(h: &Handle, call: StringCall) -> Option<String> {
    let mut buf = [0u16; 126]; // the USB limit for a string descriptor
    // SAFETY: the byte length matches `buf`.
    let ok = unsafe { call(h.0, buf.as_mut_ptr().cast(), size_of_val(&buf) as u32) };
    ok.then(|| super::node::from_wide(&buf)).filter(|s| !s.is_empty())
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Axis {
    page: u16,
    usage: u16,
    collection: u16,
    min: i64,
    max: i64,
    bits: u16,
}

impl Axis {
    /// The value in 0..1, or `None` if it is outside the logical range.
    fn unit(&self, raw: u32) -> Option<f32> {
        let mut v = i64::from(raw);
        if self.min < 0 && self.bits < 32 && raw >> (self.bits - 1) & 1 == 1 {
            v -= 1 << self.bits;
        } else if self.min < 0 && self.bits == 32 {
            v = i64::from(raw as i32);
        }
        (self.max > self.min && v >= self.min && v <= self.max)
            .then(|| (v - self.min) as f32 / (self.max - self.min) as f32)
    }

    fn hat(&self, raw: u32) -> u8 {
        let steps = self.max - self.min + 1;
        let v = i64::from(raw) - self.min;
        if steps <= 0 || v < 0 || v >= steps { 8 } else { (v * 8 / steps) as u8 }
    }

    fn name(&self) -> &'static str {
        match (self.page, self.usage) {
            (PAGE_DESKTOP, 0x30) => "X",
            (PAGE_DESKTOP, 0x31) => "Y",
            (PAGE_DESKTOP, 0x32) => "Z",
            (PAGE_DESKTOP, 0x33) => "Rx",
            (PAGE_DESKTOP, 0x34) => "Ry",
            (PAGE_DESKTOP, 0x35) => "Rz",
            (PAGE_DESKTOP, 0x36) => "Slider",
            (PAGE_DESKTOP, 0x37) => "Dial",
            (PAGE_DESKTOP, 0x38) => "Wheel",
            (PAGE_SIMULATION, 0xBA) => "Rudder",
            (PAGE_SIMULATION, 0xBB) => "Throttle",
            (PAGE_SIMULATION, 0xC4) => "Accelerator",
            (PAGE_SIMULATION, 0xC5) => "Brake",
            (PAGE_SIMULATION, 0xC8) => "Steering",
            _ => "Axis",
        }
    }
}

/// What a generic device says about itself in its report descriptor.
#[derive(Default, Clone)]
struct Descriptor {
    axes: Vec<Axis>,
    hat: Option<Axis>,
    buttons: Vec<u8>,
}

/// Which axes act as sticks and triggers. HID has no fixed rule, so this follows convention:
/// X/Y is the left stick. The right stick is Rx/Ry if both exist, with Z/Rz as triggers,
/// and Z/Rz otherwise. With both pairs, [`resolve_swap`] checks this against the resting position.
#[derive(Default, Clone, Copy, PartialEq, Debug)]
struct Roles {
    left: Option<(usize, usize)>,
    right: Option<(usize, usize)>,
    triggers: Option<(usize, usize)>,
}

fn roles(axes: &[Axis]) -> Roles {
    let find = |u: u16| axes.iter().position(|a| a.page == PAGE_DESKTOP && a.usage == u);
    let pair = |a: u16, b: u16| find(a).zip(find(b));
    let simulation = |u: u16| axes.iter().position(|a| a.page == PAGE_SIMULATION && a.usage == u);
    let pedals = simulation(0xC5).zip(simulation(0xC4));
    let (z, r) = (pair(0x32, 0x35), pair(0x33, 0x34));
    let (right, triggers) = match (r, z) {
        (Some(r), z) if pedals.is_none() || z.is_none() => (Some(r), pedals.or(z)),
        (_, z) => (z, pedals),
    };
    Roles { left: pair(0x30, 0x31), right, triggers }
}

/// Xbox-style devices use Rx/Ry for the right stick and Z/Rz for the triggers. PlayStation-style
/// devices do the opposite. A released trigger rests at its minimum and a released stick in the
/// middle, which tells them apart. `None` means that the controls are in use, so try again later.
fn resolve_swap(units: &[Option<f32>], r: Roles) -> Option<bool> {
    let both = |p: (usize, usize), lo: f32, hi: f32| {
        [p.0, p.1].iter().all(|i| units[*i].is_some_and(|u| u >= lo && u <= hi))
    };
    let resting_trigger = |p| both(p, 0.0, 0.1);
    let resting_stick = |p| both(p, 0.35, 0.65);
    let (stick, triggers) = (r.right?, r.triggers?);
    if resting_trigger(stick) && resting_stick(triggers) {
        Some(true)
    } else if resting_trigger(triggers) && resting_stick(stick) {
        Some(false)
    } else {
        None
    }
}

fn describe(p: &Preparsed, caps: &HIDP_CAPS) -> Descriptor {
    let mut d = Descriptor::default();
    let mut n = caps.NumberInputValueCaps;
    let mut values = vec![HIDP_VALUE_CAPS::default(); n as usize];
    // SAFETY: `n` is the capacity of `values`. Union reads follow the IsRange flag.
    unsafe {
        if n > 0 && HidP_GetValueCaps(HidP_Input, values.as_mut_ptr(), &mut n, p.0) == HIDP_STATUS_SUCCESS {
            for v in &values[..n as usize] {
                let (first, last) = if v.IsRange {
                    (v.Anonymous.Range.UsageMin, v.Anonymous.Range.UsageMax)
                } else {
                    (v.Anonymous.NotRange.Usage, v.Anonymous.NotRange.Usage)
                };
                if !matches!(v.UsagePage, PAGE_DESKTOP | PAGE_SIMULATION) || v.BitSize == 0 || v.BitSize > 32 {
                    continue;
                }
                for usage in first..=last.min(first.saturating_add(32)) {
                    let min = i64::from(v.LogicalMin);
                    // Many descriptors write an unsigned maximum such as 0xFFFF, which reads as -1.
                    let max = if v.LogicalMax <= v.LogicalMin {
                        (1i64 << v.BitSize) - 1
                    } else {
                        i64::from(v.LogicalMax)
                    };
                    let a = Axis { page: v.UsagePage, usage, collection: v.LinkCollection, min, max, bits: v.BitSize };
                    if v.UsagePage == PAGE_DESKTOP && usage == 0x39 {
                        d.hat.get_or_insert(a);
                    } else if a.name() != "Axis" && !d.axes.iter().any(|x| x.page == a.page && x.usage == a.usage) {
                        d.axes.push(a);
                    }
                }
            }
        }
        let mut n = caps.NumberInputButtonCaps;
        let mut buttons = vec![HIDP_BUTTON_CAPS::default(); n as usize];
        if n > 0 && HidP_GetButtonCaps(HidP_Input, buttons.as_mut_ptr(), &mut n, p.0) == HIDP_STATUS_SUCCESS {
            for b in buttons[..n as usize].iter().filter(|b| b.UsagePage == PAGE_BUTTON) {
                let (first, last) = if b.IsRange {
                    (b.Anonymous.Range.UsageMin, b.Anonymous.Range.UsageMax)
                } else {
                    (b.Anonymous.NotRange.Usage, b.Anonymous.NotRange.Usage)
                };
                d.buttons.extend((first..=last).filter_map(numbered));
            }
        }
    }
    d.buttons.sort_unstable();
    d.buttons.dedup();
    d
}

/// HID button usages start at 1.
fn numbered(usage: u16) -> Option<u8> {
    let b = usage.checked_sub(1)?.checked_add(u16::from(btn::NUMBERED))?;
    u8::try_from(b).ok().filter(|b| *b < btn::COUNT)
}

struct GenericParser {
    data: Preparsed,
    d: Descriptor,
    roles: Roles,
    roles_known: bool,
    usages: Vec<u16>,
    last: PadState,
}

impl GenericParser {
    fn new(data: Preparsed, caps: &HIDP_CAPS) -> Self {
        let d = describe(&data, caps);
        // SAFETY: valid preparsed data.
        let n = unsafe { HidP_MaxUsageListLength(HidP_Input, PAGE_BUTTON, data.0) };
        let roles = roles(&d.axes);
        // Pedals have their own usages, so only the two generic axis pairs can be confused.
        let generic_pair = |p: (usize, usize)| d.axes[p.0].page == PAGE_DESKTOP;
        let roles_known = !(roles.right.is_some() && roles.triggers.is_some_and(generic_pair));
        Self { data, d, roles, roles_known, usages: vec![0; n as usize], last: PadState::default() }
    }

    fn value(&self, a: &Axis, r: &[u8]) -> Option<u32> {
        let mut v = 0;
        // SAFETY: the report slice and its length belong together.
        let ok = unsafe {
            HidP_GetUsageValue(HidP_Input, a.page, a.collection, a.usage, &mut v, self.data.0, r.as_ptr(), r.len() as u32)
        };
        (ok == HIDP_STATUS_SUCCESS).then_some(v)
    }

    fn parse(&mut self, r: &mut [u8]) -> Option<PadState> {
        let mut s = PadState::default();
        let units: Vec<Option<f32>> =
            self.d.axes.iter().map(|a| self.value(a, r).and_then(|v| a.unit(v))).collect();
        let mut n = self.usages.len() as u32;
        // SAFETY: `n` is the capacity of `usages`, and the report length matches.
        let buttons_ok = n > 0
            && unsafe {
                HidP_GetUsages(
                    HidP_Input, PAGE_BUTTON, 0, self.usages.as_mut_ptr(), &mut n, self.data.0, r.as_mut_ptr(), r.len() as u32,
                )
            } == HIDP_STATUS_SUCCESS;
        // A device can also send reports without controls, such as status reports.
        if !buttons_ok && units.iter().all(Option::is_none) {
            return None;
        }
        if buttons_ok {
            for b in self.usages[..n as usize].iter().filter_map(|u| numbered(*u)) {
                s.set(b, true);
            }
        }
        if !self.roles_known
            && let Some(swap) = resolve_swap(&units, self.roles)
        {
            if swap {
                std::mem::swap(&mut self.roles.right, &mut self.roles.triggers);
            }
            self.roles_known = true;
        }
        let stick = |p: Option<(usize, usize)>, old: Stick| match p.map(|(x, y)| (units[x], units[y])) {
            Some((Some(x), Some(y))) => Stick { x: x * 2.0 - 1.0, y: 1.0 - y * 2.0 },
            _ => old,
        };
        s.left = stick(self.roles.left, self.last.left);
        s.right = stick(self.roles.right, self.last.right);
        if let Some((l, r)) = self.roles.triggers {
            s.lt = units[l].unwrap_or(self.last.lt);
            s.rt = units[r].unwrap_or(self.last.rt);
        }
        if let Some(h) = &self.d.hat {
            s.set_hat(self.value(h, r).map_or(8, |v| h.hat(v)));
        }
        let used: Vec<usize> = [self.roles.left, self.roles.right, self.roles.triggers]
            .into_iter()
            .flatten()
            .flat_map(|(a, b)| [a, b])
            .collect();
        for (i, a) in self.d.axes.iter().enumerate().filter(|(i, _)| !used.contains(i)) {
            if let Some(u) = units[i] {
                s.extra_axes.push((a.name(), u * 2.0 - 1.0));
            }
        }
        self.last = s.clone();
        Some(s)
    }
}

fn protocol_for(vid: u16, pid: u16, family: Family) -> Option<Protocol> {
    match family {
        _ if sinput::is_known(vid, pid) => Some(Protocol::SInput),
        _ if vid != 0x054C => None,
        Family::DualSense | Family::DualSenseEdge => Some(Protocol::DualSense),
        Family::DualShock4 => Some(Protocol::DualShock4),
        _ => None,
    }
}

const SONY_BUTTONS: [u8; 18] = [
    btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH, btn::L1, btn::R1, btn::L2, btn::R2, btn::SELECT,
    btn::START, btn::L3, btn::R3, btn::GUIDE, btn::TOUCHPAD, btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT,
];

pub fn scan() -> Vec<DeviceInfo> {
    interfaces(&GUID_DEVINTERFACE_HID).iter().filter_map(|p| probe(p)).collect()
}

fn probe(path: &str) -> Option<DeviceInfo> {
    // XInput devices also show up here in a reduced form. The XInput reader covers them.
    if path.to_ascii_uppercase().contains("IG_") {
        return None;
    }
    let h = open(path, 0).ok()?;
    let (data, caps) = preparsed(&h)?;
    if caps.UsagePage != PAGE_DESKTOP || !matches!(caps.Usage, 0x04 | 0x05 | 0x08) {
        return None;
    }
    let mut attr = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
    // SAFETY: the structure carries its size.
    unsafe { HidD_GetAttributes(h.0, &mut attr) };
    let (vid, pid) = (attr.VendorID, attr.ProductID);
    let known = catalog::find(vid, pid);
    let family = known.map_or(Family::Generic, |k| k.family);
    let instance = interface_instance(path)?;
    let node = Node::locate(&instance)?;
    let link = super::link_of(node, false);
    let bt_address = std::iter::once(node).chain(node.ancestors()).find_map(|n| bluetooth_address(&n.id()));
    let product_name = string(&h, product);
    let protocol = protocol_for(vid, pid, family);
    let (layout, buttons) = if protocol.is_some() {
        let mut b = if protocol == Some(Protocol::SInput) { sinput::BUTTONS.to_vec() } else { SONY_BUTTONS.to_vec() };
        if protocol == Some(Protocol::DualSense) {
            b.push(btn::MIC);
        }
        if family == Family::DualSenseEdge {
            b.extend([btn::FN_LEFT, btn::FN_RIGHT, btn::PADDLE_LEFT, btn::PADDLE_RIGHT]);
        }
        (Layout::FULL, b)
    } else {
        let d = describe(&data, &caps);
        let r = roles(&d.axes);
        let mut b = d.buttons;
        if d.hat.is_some() {
            b.extend([btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT]);
        }
        let layout = Layout {
            left_stick: r.left.is_some(),
            right_stick: r.right.is_some(),
            triggers: r.triggers.is_some(),
        };
        (layout, b)
    };
    let mut disconnect = Vec::new();
    if link == Link::Bluetooth && bt_address.is_some() {
        disconnect.push(DisconnectMethod::BluetoothLink);
    }
    disconnect.push(DisconnectMethod::Disable);
    Some(DeviceInfo {
        key: format!("hid:{instance}"),
        name: known
            .map(|k| k.name.to_owned())
            .or_else(|| product_name.clone())
            .or_else(|| super::reported_name(node))
            .unwrap_or_else(|| format!("Controller {vid:04X}:{pid:04X}")),
        family,
        form: Some(match caps.Usage {
            0x04 => "Joystick",
            0x05 => "Gamepad",
            _ => "Multi-axis controller",
        }),
        api: protocol.map_or(InputApi::HidGeneric, |protocol| InputApi::HidNative { protocol }),
        link,
        vid: Some(vid),
        pid: Some(pid),
        version: Some(attr.VersionNumber),
        manufacturer: string(&h, manufacturer).or_else(|| catalog::vendor(vid).map(str::to_owned)),
        serial: string(&h, serial),
        driver: super::driver_of(node),
        instance_id: Some(instance),
        path: path.to_owned(),
        bt_address,
        layout,
        buttons,
        disconnect,
        can_rumble: protocol.is_some(),
    })
}

pub fn spawn_reader(device: Arc<Device>) -> Result<(), String> {
    let info = &device.info;
    let h = open(&info.path, GENERIC_READ).map_err(|e| match e {
        ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION => {
            "Another program holds this controller exclusively, or a tool such as HidHide hides it.".to_owned()
        }
        e => format!("Windows could not open this controller (error {e})."),
    })?;
    let (data, caps) = preparsed(&h).ok_or("The controller did not return its report description.")?;
    // The default queue of 32 reports is only 4 ms at 8000 Hz.
    // SAFETY: valid handle, and 512 is the documented maximum.
    unsafe { HidD_SetNumInputBuffers(h.0, 512) };
    let protocol = match info.api {
        InputApi::HidNative { protocol } => Some(protocol),
        _ => None,
    };
    let edge = info.family == Family::DualSenseEdge;
    let size = usize::from(caps.InputReportByteLength).max(1);
    let mut generic = GenericParser::new(data, &caps);
    let mut features = sinput::Features::new(info.family == Family::GcUltimate);
    std::thread::Builder::new()
        .name("hid-reader".into())
        .spawn(move || {
            super::raise_thread_priority();
            if protocol == Some(Protocol::SInput) {
                // Without an answer, the usual ranges of the sensors stay.
                _ = write(&device.info.path, &sinput::ASK);
            }
            let mut buf = vec![0u8; size];
            while !device.stopping() {
                let n = match read(&h, &mut buf, || device.stopping()) {
                    Read::Report(n) => n,
                    Read::Stopped => return,
                    Read::Gone => break,
                };
                let now = Instant::now();
                let r = &mut buf[..n];
                let state = match protocol {
                    Some(Protocol::SInput) if features.read(r) => None,
                    Some(Protocol::SInput) => sinput::parse(r, &features),
                    Some(p) => sony::parse(p, edge, r),
                    None => generic.parse(r),
                };
                if let Some(s) = state {
                    device.live().apply(now, 1, s, &buf[..n]);
                }
            }
            device.mark_ended();
        })
        .map(drop)
        .map_err(|e| format!("Could not start the HID reader: {e}"))
}

enum Read {
    Report(usize),
    Stopped,
    Gone,
}

/// Waits for one report. Checks for a stop request a few times per second.
fn read(h: &Handle, buf: &mut [u8], stop: impl Fn() -> bool) -> Read {
    thread_local! {
        // SAFETY: a manual-reset event without a name.
        static EVENT: Handle = Handle(unsafe { CreateEventW(null(), 1, 0, null()) });
    }
    EVENT.with(|event| {
        let mut ov = OVERLAPPED { hEvent: event.0, ..Default::default() };
        let mut n = 0;
        // SAFETY: `ov` and `buf` stay alive until the operation has finished, because every path
        // out of this block waits for completion with GetOverlappedResult.
        unsafe {
            ResetEvent(event.0);
            if ReadFile(h.0, buf.as_mut_ptr(), buf.len() as u32, null_mut(), &mut ov) == 0 {
                if GetLastError() != ERROR_IO_PENDING {
                    return Read::Gone;
                }
                while WaitForSingleObject(event.0, 200) == WAIT_TIMEOUT {
                    if stop() {
                        CancelIoEx(h.0, &ov);
                        GetOverlappedResult(h.0, &ov, &mut n, 1);
                        return Read::Stopped;
                    }
                }
            }
            if GetOverlappedResult(h.0, &ov, &mut n, 1) == 0 || n == 0 { Read::Gone } else { Read::Report(n as usize) }
        }
    })
}

/// Vendor and usage page of a device, without opening it for reading.
pub fn vendor_and_page(path: &str) -> Option<(u16, u16)> {
    let h = open(path, 0).ok()?;
    let mut a = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
    // SAFETY: `a` has the size that it names.
    let ok = unsafe { HidD_GetAttributes(h.0, &mut a) };
    ok.then_some((a.VendorID, preparsed(&h)?.1.UsagePage))
}

/// Hands every report of a device to `each`, without the report ID, until `stop` says so or the
/// device is gone.
pub fn listen(path: &str, stop: impl Fn() -> bool, mut each: impl FnMut(Instant, &[u8])) -> Result<(), String> {
    let h = open(path, GENERIC_READ).map_err(|e| format!("The device could not be opened (error {e})."))?;
    let mut buf = [0u8; 256];
    while let Read::Report(n) = read(&h, &mut buf, &stop) {
        each(Instant::now(), &buf[1..n.max(1)]);
    }
    Ok(())
}

/// Sends an output report.
pub fn write(path: &str, report: &[u8]) -> Result<(), String> {
    let failed = |e: u32| format!("The controller did not accept the command (error {e}).");
    let h = open(path, GENERIC_READ | GENERIC_WRITE).map_err(failed)?;
    // Windows wants exactly the length from the controller's description.
    let size = preparsed(&h).map_or(0, |(_, c)| usize::from(c.OutputReportByteLength));
    let mut buf = report.to_vec();
    buf.resize(report.len().max(size), 0);
    // SAFETY: a manual-reset event without a name. `ov` and `buf` stay alive until the operation
    // has finished, because GetOverlappedResult waits for it.
    unsafe {
        let event = Handle(CreateEventW(null(), 1, 0, null()));
        let mut ov = OVERLAPPED { hEvent: event.0, ..Default::default() };
        let mut n = 0;
        if WriteFile(h.0, buf.as_ptr(), buf.len() as u32, null_mut(), &mut ov) == 0 && GetLastError() != ERROR_IO_PENDING {
            return Err(failed(GetLastError()));
        }
        if WaitForSingleObject(event.0, 500) != WAIT_OBJECT_0 {
            CancelIoEx(h.0, &ov);
        }
        if GetOverlappedResult(h.0, &ov, &mut n, 1) == 0 { Err(failed(GetLastError())) } else { Ok(()) }
    }
}

/// Asks a PlayStation controller for its calibration data. Over Bluetooth, doing so makes the
/// controller switch from basic to full reports until it is reconnected.
pub fn request_calibration(path: &str, report_id: u8) -> bool {
    let Ok(h) = open(path, 0) else { return false };
    let Some((_, caps)) = preparsed(&h) else { return false };
    let mut buf = vec![0u8; usize::from(caps.FeatureReportByteLength).max(64)];
    buf[0] = report_id;
    // SAFETY: the length matches `buf`.
    unsafe { HidD_GetFeature(h.0, buf.as_mut_ptr().cast(), buf.len() as u32) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(page: u16, usage: u16) -> Axis {
        Axis { page, usage, collection: 0, min: 0, max: 255, bits: 8 }
    }

    #[test]
    fn stick_roles_follow_convention() {
        let d = |u: &[u16]| u.iter().map(|u| axis(PAGE_DESKTOP, *u)).collect::<Vec<_>>();
        let r = roles(&d(&[0x30, 0x31, 0x32, 0x35]));
        assert_eq!((r.left, r.right, r.triggers), (Some((0, 1)), Some((2, 3)), None));
        let r = roles(&d(&[0x30, 0x31, 0x32, 0x33, 0x34, 0x35]));
        assert_eq!((r.right, r.triggers), (Some((3, 4)), Some((2, 5))));
        let mut v = d(&[0x30, 0x31, 0x32, 0x35]);
        v.extend([axis(PAGE_SIMULATION, 0xC4), axis(PAGE_SIMULATION, 0xC5)]);
        let r = roles(&v);
        assert_eq!((r.right, r.triggers), (Some((2, 3)), Some((5, 4))));
    }

    #[test]
    fn resting_position_tells_sticks_from_triggers() {
        let r = Roles { left: Some((0, 1)), right: Some((2, 3)), triggers: Some((4, 5)) };
        let u = |v: [f32; 6]| v.map(Some);
        assert_eq!(resolve_swap(&u([0.5, 0.5, 0.0, 0.0, 0.5, 0.49]), r), Some(true), "PlayStation style");
        assert_eq!(resolve_swap(&u([0.5, 0.5, 0.5, 0.51, 0.0, 0.0]), r), Some(false), "Xbox style");
        assert_eq!(resolve_swap(&u([0.5, 0.5, 0.9, 0.5, 0.3, 0.0]), r), None, "in use");
    }

    #[test]
    fn axis_scaling_handles_signed_and_out_of_range_values() {
        let a = axis(PAGE_DESKTOP, 0x30);
        assert_eq!((a.unit(0), a.unit(255), a.unit(256)), (Some(0.0), Some(1.0), None));
        let s = Axis { min: -32768, max: 32767, bits: 16, ..a };
        assert_eq!((s.unit(0x8000), s.unit(0x7FFF)), (Some(0.0), Some(1.0)));
        let s = Axis { min: -127, max: 127, bits: 8, ..a };
        assert_eq!((s.unit(0x81), s.unit(0x7F), s.unit(0)), (Some(0.0), Some(1.0), Some(0.5)));
    }

    #[test]
    fn hats_with_four_or_eight_positions() {
        let h = |min, max| Axis { min, max, bits: 4, ..axis(PAGE_DESKTOP, 0x39) };
        assert_eq!([0, 2, 7, 8, 15].map(|v| h(0, 7).hat(v)), [0, 2, 7, 8, 8]);
        assert_eq!([1, 3, 8, 0].map(|v| h(1, 8).hat(v)), [0, 2, 7, 8]);
        assert_eq!([0, 1, 2, 3].map(|v| h(0, 3).hat(v)), [0, 2, 4, 6]);
    }

    #[test]
    fn button_usages_stay_in_range() {
        assert_eq!(numbered(1), Some(btn::NUMBERED));
        assert_eq!(numbered(0), None);
        assert_eq!(numbered(104), Some(127));
        assert_eq!(numbered(105), None);
        assert_eq!(numbered(u16::MAX), None);
    }
}
