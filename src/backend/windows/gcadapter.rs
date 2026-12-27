//! GameCube adapters in "Wii U" mode (057E:0337).
//!
//! Windows does not see them as game controllers, so games such as Slippi and Dolphin read them
//! directly. Only one program can do that at a time, so PadVoid does it only when asked to.

use super::node::{Node, interface_instance, interfaces, wide};
use crate::hub::Device;
use crate::model::*;
use std::hash::{Hash, Hasher};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use windows_sys::Win32::Devices::Properties::DEVPKEY_Device_BusReportedDeviceDesc;
use windows_sys::Win32::Devices::Usb::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_MULTI_SZ, RRF_RT_REG_SZ, RegGetValueW};
use windows_sys::core::GUID;

const VID: u16 = 0x057E;
const PID: u16 = 0x0337;
const IN: u8 = 0x81;
const OUT: u8 = 0x02;
const REPORT: usize = 37;

/// An open adapter.
struct Link {
    file: HANDLE,
    usb: WINUSB_INTERFACE_HANDLE,
}

// SAFETY: WinUSB handles can be used from any thread.
unsafe impl Send for Link {}
unsafe impl Sync for Link {}

impl Drop for Link {
    fn drop(&mut self) {
        // SAFETY: both handles are owned and valid.
        unsafe {
            WinUsb_Free(self.usb);
            CloseHandle(self.file);
        }
    }
}

impl Link {
    fn open(path: &str) -> Result<Self, u32> {
        let w = wide(path);
        // SAFETY: `w` is NUL-terminated. Both handles are owned by the returned value or closed.
        unsafe {
            let file = CreateFileW(
                w.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            );
            if file == INVALID_HANDLE_VALUE {
                return Err(GetLastError());
            }
            let mut usb = null_mut();
            if WinUsb_Initialize(file, &mut usb) == 0 {
                let e = GetLastError();
                CloseHandle(file);
                return Err(e);
            }
            let ms = 100u32;
            for pipe in [IN, OUT] {
                WinUsb_SetPipePolicy(usb, pipe, PIPE_TRANSFER_TIMEOUT, 4, (&raw const ms).cast());
            }
            Ok(Self { file, usb })
        }
    }

    fn write(&self, data: &[u8]) -> bool {
        let mut n = 0;
        // SAFETY: `data` outlives the call, which waits for the end of the transfer.
        unsafe { WinUsb_WritePipe(self.usb, OUT, data.as_ptr(), data.len() as u32, &mut n, null()) != 0 }
    }

    /// `Ok(false)` means that nothing arrived in time.
    fn read(&self, buf: &mut [u8; REPORT]) -> Result<bool, u32> {
        let mut n = 0;
        // SAFETY: `buf` outlives the call, which waits for the end of the transfer.
        unsafe {
            if WinUsb_ReadPipe(self.usb, IN, buf.as_mut_ptr(), REPORT as u32, &mut n, null()) != 0 {
                return Ok(n as usize == REPORT);
            }
            match GetLastError() {
                ERROR_SEM_TIMEOUT => Ok(false),
                e => Err(e),
            }
        }
    }
}

#[derive(Default)]
struct Port {
    /// 0x10 with a cable, 0x20 for a WaveBird receiver, 0 for nothing.
    kind: u8,
    /// The adapter's second plug supplies the motors.
    power: bool,
    device: Option<Arc<Device>>,
    /// Bytes of the first report, taken as the resting position like the console does.
    origin: Option<[u8; 6]>,
    motor: bool,
}

struct Adapter {
    id: String,
    path: String,
    link: Link,
    stop: AtomicBool,
    ports: Mutex<[Port; 4]>,
}

static OPEN: Mutex<Vec<Arc<Adapter>>> = Mutex::new(Vec::new());
/// Adapters that wait for Slippi or Dolphin to be closed.
static WAITING: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_adapter(id: &str) -> bool {
    id.to_ascii_uppercase().starts_with("USB\\VID_057E&PID_0337\\")
}

fn present() -> Vec<String> {
    interfaces(&GUID_DEVINTERFACE_USB_DEVICE).iter().filter_map(|p| interface_instance(p)).filter(|id| is_adapter(id)).collect()
}

fn name_of(id: &str) -> String {
    match Node::locate(id).and_then(|n| n.text(&DEVPKEY_Device_BusReportedDeviceDesc)) {
        // The name that the HOJA firmware of the GC Ultimate gives itself in Slippi mode.
        Some(n) if n == "GameCube Adapter" => IN_SLIPPI_MODE.into(),
        Some(n) if !n.eq_ignore_ascii_case("WUP-028") => n,
        _ => "GameCube adapter".into(),
    }
}

const IN_SLIPPI_MODE: &str = "GC Ultimate (Slippi mode)";

/// Slippi's own emulator is called "Slippi Dolphin.exe". Its launcher does not touch adapters.
fn is_emulator(program: &str) -> bool {
    let p = program.to_ascii_lowercase();
    p.contains("dolphin") && p.ends_with(".exe")
}

fn emulator_runs() -> bool {
    let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    // SAFETY: the entry carries its size, and the snapshot is closed after use.
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if list == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut found = false;
        let mut more = Process32FirstW(list, &mut e) != 0;
        while more && !found {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            found = is_emulator(&String::from_utf16_lossy(&e.szExeFile[..n]));
            more = Process32NextW(list, &mut e) != 0;
        }
        CloseHandle(list);
        found
    }
}

/// Hands the adapters over to an emulator when it starts, and takes them back afterwards. Emulators
/// look for adapters about twice per second, so this is quick enough.
fn give_way() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(|| {
            let mut quiet = 0;
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let open: Vec<String> = lock(&OPEN).iter().map(|a| a.id.clone()).collect();
                if open.is_empty() && lock(&WAITING).is_empty() {
                    continue;
                }
                quiet = if emulator_runs() { 0 } else { quiet + 1 };
                if quiet == 0 {
                    for id in open {
                        close(&id);
                        lock(&WAITING).push(id);
                    }
                } else if quiet == 4 {
                    let waiting = std::mem::take(&mut *lock(&WAITING));
                    for id in waiting {
                        _ = open_and_read(&id);
                    }
                }
            }
        });
    });
}

/// Adapters that are plugged in, whether PadVoid reads them or not.
pub fn list() -> Vec<AdapterDevice> {
    let open = lock(&OPEN);
    present().into_iter().map(|id| AdapterDevice { name: name_of(&id), in_use: open.iter().any(|a| a.id == id), waiting: lock(&WAITING).contains(&id), id }).collect()
}

pub fn hash(h: &mut impl Hasher) {
    present().hash(h);
    lock(&WAITING).hash(h);
    for a in lock(&OPEN).iter() {
        a.id.hash(h);
        lock(&a.ports).iter().for_each(|p| (p.kind, p.power).hash(h));
    }
}

fn parse_guid(s: &str) -> Option<GUID> {
    let hex: String = s.chars().filter(char::is_ascii_hexdigit).collect();
    (hex.len() == 32).then(|| u128::from_str_radix(&hex, 16).ok()).flatten().map(GUID::from_u128)
}

/// Interface classes that the driver's setup file gave to this device.
fn own_classes(id: &str) -> Vec<GUID> {
    let key = wide(&format!("SYSTEM\\CurrentControlSet\\Enum\\{id}\\Device Parameters"));
    let mut found = Vec::new();
    for value in ["DeviceInterfaceGUIDs", "DeviceInterfaceGUID"] {
        let value = wide(value);
        let mut buf = [0u16; 256];
        let mut size = size_of_val(&buf) as u32;
        // SAFETY: `size` is the byte size of `buf`, and all pointers outlive the call.
        let r = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_MULTI_SZ | RRF_RT_REG_SZ,
                null_mut(),
                buf.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if r == ERROR_SUCCESS {
            found.extend(buf.split(|c| *c == 0).filter_map(|s| parse_guid(&String::from_utf16_lossy(s))));
        }
    }
    found
}

fn open_link(id: &str) -> Result<(String, Link), String> {
    let mut classes = own_classes(id);
    classes.push(GUID_DEVINTERFACE_USB_DEVICE);
    let mut error = ERROR_FILE_NOT_FOUND;
    for class in classes {
        for path in interfaces(&class) {
            if !interface_instance(&path).is_some_and(|i| i.eq_ignore_ascii_case(id)) {
                continue;
            }
            match Link::open(&path) {
                Ok(l) => return Ok((path, l)),
                Err(e) => error = e,
            }
        }
    }
    Err(match error {
        ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION | ERROR_BUSY => {
            "Another program uses the adapter. Close Slippi or Dolphin and try again.".into()
        }
        ERROR_FILE_NOT_FOUND => "The adapter is not plugged in any more.".into(),
        ERROR_INVALID_FUNCTION | ERROR_NOT_SUPPORTED => {
            "This adapter has no WinUSB driver. Dolphin's guide for GameCube adapters explains how to install it with Zadig.".into()
        }
        e => format!("The adapter could not be opened (error {e})."),
    })
}

pub fn start(id: &str) -> Result<String, String> {
    if !is_adapter(id) {
        return Err("This is not a GameCube adapter.".into());
    }
    if lock(&OPEN).iter().any(|a| a.id == id) {
        return Ok("PadVoid already reads this adapter.".into());
    }
    give_way();
    if emulator_runs() {
        let mut waiting = lock(&WAITING);
        if !waiting.iter().any(|w| w == id) {
            waiting.push(id.to_owned());
        }
        return Ok("Slippi or Dolphin is running. PadVoid reads the adapter as soon as you close it.".into());
    }
    open_and_read(id)
}

fn open_and_read(id: &str) -> Result<String, String> {
    let (path, link) = open_link(id)?;
    // This byte starts the reports.
    if !link.write(&[0x13]) {
        return Err("The adapter did not answer. Unplug it, plug it in again and retry.".into());
    }
    let a = Arc::new(Adapter { id: id.to_owned(), path, link, stop: AtomicBool::new(false), ports: Mutex::default() });
    lock(&OPEN).push(a.clone());
    std::thread::Builder::new()
        .name("gamecube-adapter".into())
        .spawn(move || {
            super::raise_thread_priority();
            run(&a);
            lock(&OPEN).retain(|x| !Arc::ptr_eq(x, &a));
            for p in lock(&a.ports).iter_mut() {
                if let Some(d) = p.device.take() {
                    d.mark_ended();
                }
            }
        })
        .map_err(|e| format!("Could not start the adapter reader: {e}"))?;
    // The first report shows what is plugged in, so the scan after this call finds it.
    std::thread::sleep(Duration::from_millis(150));
    Ok("PadVoid reads the adapter now. When Slippi or Dolphin starts, PadVoid lets go of it by itself.".into())
}

pub fn stop(id: &str) -> Result<String, String> {
    lock(&WAITING).retain(|w| w != id);
    close(id);
    Ok("The adapter is free for other programs again.".into())
}

fn close(id: &str) {
    let found = lock(&OPEN).iter().find(|a| a.id == id).cloned();
    if let Some(a) = found {
        a.stop.store(true, Ordering::Relaxed);
        // The reader checks at least every 100 ms.
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(1) && lock(&OPEN).iter().any(|x| Arc::ptr_eq(x, &a)) {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn run(a: &Adapter) {
    let mut buf = [0u8; REPORT];
    let mut errors = 0;
    while !a.stop.load(Ordering::Relaxed) {
        match a.link.read(&mut buf) {
            Ok(true) => errors = 0,
            Ok(false) => continue,
            Err(_) if errors < 5 => {
                errors += 1;
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            Err(_) => return,
        }
        let now = Instant::now();
        let mut ports = lock(&a.ports);
        for (port, r) in ports.iter_mut().zip(ports_of(&buf)) {
            let kind = r[0] & 0x30;
            if kind != port.kind || kind == 0 {
                port.origin = None;
            }
            (port.kind, port.power) = (kind, r[0] & 0x04 != 0);
            if port.device.as_ref().is_some_and(|d| d.stopping()) {
                port.device = None;
            }
            if kind == 0 {
                continue;
            }
            let origin = *port.origin.get_or_insert_with(|| origin(r));
            if let Some(d) = &port.device {
                d.live().apply(now, 1, parse(r, &origin), r);
            }
        }
    }
    a.link.write(&[0x11, 0, 0, 0, 0]);
}

/// The four blocks of a report, or none if it is a different one.
fn ports_of(b: &[u8; REPORT]) -> impl Iterator<Item = &[u8; 9]> {
    b[1..].as_chunks::<9>().0.iter().take(if b[0] == 0x21 { 4 } else { 0 })
}

/// A stick that is held while plugging in would give a wrong center, as on the console. PadVoid
/// only accepts likely ones.
fn origin(r: &[u8]) -> [u8; 6] {
    let mut o = [128, 128, 128, 128, 0, 0];
    for i in 0..6 {
        let v = r[3 + i];
        if (i < 4 && v.abs_diff(128) <= 24) || (i >= 4 && v <= 70) {
            o[i] = v;
        }
    }
    o
}

fn parse(r: &[u8], origin: &[u8; 6]) -> PadState {
    const FIRST: [u8; 8] = [btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH, btn::LEFT, btn::RIGHT, btn::DOWN, btn::UP];
    const SECOND: [u8; 4] = [btn::START, btn::R1, btn::R2, btn::L2];
    let units = |i: usize| (f32::from(r[3 + i]) - f32::from(origin[i])) / 100.0;
    // Melee takes 140 units as a full pull.
    let pull = |i: usize| (f32::from(r[3 + i].saturating_sub(origin[i])) / 140.0).min(1.0);
    let mut s = PadState {
        left: Stick { x: units(0), y: units(1) },
        right: Stick { x: units(2), y: units(3) },
        lt: pull(4),
        rt: pull(5),
        ..Default::default()
    };
    for (i, b) in FIRST.into_iter().enumerate() {
        s.set(b, r[1] >> i & 1 == 1);
    }
    for (i, b) in SECOND.into_iter().enumerate() {
        s.set(b, r[2] >> i & 1 == 1);
    }
    s
}

pub fn devices() -> Vec<DeviceInfo> {
    let mut v = Vec::new();
    for a in lock(&OPEN).iter() {
        for (i, p) in lock(&a.ports).iter().enumerate().filter(|(_, p)| p.kind != 0) {
            v.push(DeviceInfo {
                key: format!("gamecube:{}:{i}", a.id),
                name: match name_of(&a.id) {
                    n if n == IN_SLIPPI_MODE => n,
                    _ if p.kind & 0x20 != 0 => "WaveBird Controller".into(),
                    _ => "GameCube Controller".into(),
                },
                family: Family::GameCube,
                form: Some("Gamepad"),
                api: InputApi::GameCubeAdapter { port: i as u8 },
                link: crate::model::Link::Usb,
                vid: Some(VID),
                pid: Some(PID),
                version: None,
                manufacturer: Some("Nintendo".into()),
                serial: None,
                instance_id: Some(a.id.clone()),
                path: a.path.clone(),
                driver: Some("WINUSB".into()),
                bt_address: None,
                layout: Layout::FULL,
                buttons: vec![
                    btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH, btn::R1, btn::L2, btn::R2, btn::START, btn::UP, btn::DOWN, btn::LEFT,
                    btn::RIGHT,
                ],
                disconnect: Vec::new(),
                can_rumble: p.power && p.kind & 0x20 == 0,
            });
        }
    }
    v
}

fn port_of(info: &DeviceInfo) -> Option<(Arc<Adapter>, usize)> {
    let InputApi::GameCubeAdapter { port } = info.api else { return None };
    let open = lock(&OPEN);
    let a = open.iter().find(|a| Some(&a.id) == info.instance_id.as_ref())?;
    Some((a.clone(), usize::from(port)))
}

pub fn attach(device: Arc<Device>) -> Result<(), String> {
    let (a, i) = port_of(&device.info).ok_or("The adapter is not in use any more.")?;
    lock(&a.ports)[i].device = Some(device);
    Ok(())
}

/// These motors know only on and off.
pub fn motor(info: &DeviceInfo, on: bool) -> Result<(), String> {
    let (a, i) = port_of(info).ok_or("The adapter is not in use any more.")?;
    let command = {
        let mut ports = lock(&a.ports);
        ports[i].motor = on;
        [0x11, u8::from(ports[0].motor), u8::from(ports[1].motor), u8::from(ports[2].motor), u8::from(ports[3].motor)]
    };
    if a.link.write(&command) { Ok(()) } else { Err("The adapter did not accept the vibration command.".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_are_split_and_decoded() {
        let mut b = [0u8; REPORT];
        b[0] = 0x21;
        // Second port: a cable, A and d-pad up, Z and L, stick left and slightly up, L half pulled.
        b[10..19].copy_from_slice(&[0x14, 0x81, 0x0A, 28, 140, 128, 228, 100, 30]);
        let ports: Vec<&[u8; 9]> = ports_of(&b).collect();
        assert_eq!(ports.len(), 4);
        assert_eq!((ports[0][0], ports[1][0]), (0, 0x14));
        let s = parse(ports[1], &[128, 128, 128, 128, 30, 30]);
        for x in [btn::SOUTH, btn::UP, btn::R1, btn::L2] {
            assert!(s.pressed(x), "{x}");
        }
        assert_eq!(s.buttons.count_ones(), 4);
        assert_eq!((s.left.x, s.left.y, s.right.y), (-1.0, 0.12, 1.0));
        assert_eq!((s.lt, s.rt), (0.5, 0.0));
        b[0] = 0;
        assert_eq!(ports_of(&b).count(), 0);
    }

    #[test]
    fn a_held_stick_is_not_taken_as_the_center() {
        assert_eq!(origin(&[0x10, 0, 0, 131, 220, 120, 128, 33, 200]), [131, 128, 120, 128, 33, 0]);
    }

    #[test]
    fn emulators_are_recognized() {
        assert!(is_emulator("Slippi Dolphin.exe") && is_emulator("Dolphin.exe") && is_emulator("DOLPHIN.EXE"));
        assert!(!is_emulator("Slippi Launcher.exe") && !is_emulator("explorer.exe") && !is_emulator("dolphin.txt"));
        // Looks through the programs of this PC. The answer depends on the PC.
        _ = emulator_runs();
    }

    #[test]
    fn only_adapters_are_opened() {
        assert!(is_adapter(r"USB\VID_057E&PID_0337\15/07/2014"));
        assert!(!is_adapter(r"USB\VID_057E&PID_2009\1") && !is_adapter(r"HID\VID_057E&PID_0337\1"));
        assert!(start(r"USB\VID_046D&PID_C08B\1").is_err());
        assert!(parse_guid("{A5DCBF10-6530-11D2-901F-00C04FB951ED}").is_some() && parse_guid("{}").is_none());
    }
}
