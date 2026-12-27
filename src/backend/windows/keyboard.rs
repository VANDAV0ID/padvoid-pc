//! Reads keyboards with Raw Input, and the depth of analog keys with the Wooting Analog SDK if it
//! is installed.
//!
//! Windows only hands keys to this process while a page of PadVoid asks for them, and they are
//! dropped unless PadVoid is the program in front. Only the viewer for OBS reads them everywhere.

use super::node::{Node, from_wide, interface_instance, interfaces, wide};
use super::{hid, usbport};
use crate::keys::{Key, KeyboardInfo, Reader, wooting_report};
use crate::model::Link;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Devices::HumanInterfaceDevice::GUID_DEVINTERFACE_HID;
use windows_sys::Win32::Devices::Properties::*;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Input::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn in_front() -> bool {
    let mut owner = 0;
    // SAFETY: a null window gives thread 0 and leaves `owner` alone.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut owner) };
    // SAFETY: always succeeds.
    owner == unsafe { GetCurrentProcessId() }
}

/// Whether input at this moment may be read.
pub fn mine(everywhere: &AtomicBool) -> bool {
    everywhere.load(Ordering::Relaxed) || in_front()
}

/// `usage` is 6 for keyboards and 2 for mice. Windows then also says when one comes or goes.
pub fn register(window: *mut c_void, usage: u16, on: bool) -> bool {
    let device = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: if on { RIDEV_INPUTSINK | RIDEV_DEVNOTIFY } else { RIDEV_REMOVE },
        hwndTarget: if on { window } else { null_mut() },
    };
    // SAFETY: one valid entry with its own size.
    unsafe { RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) != 0 }
}

pub fn device_path(h: HANDLE) -> Option<String> {
    let mut len = 0u32;
    // SAFETY: without a buffer, the call only writes the length.
    unsafe { GetRawInputDeviceInfoW(h, RIDI_DEVICENAME, null_mut(), &mut len) };
    let mut buf = vec![0u16; len as usize + 1];
    // SAFETY: `buf` has room for `len` characters.
    let n = unsafe { GetRawInputDeviceInfoW(h, RIDI_DEVICENAME, buf.as_mut_ptr().cast(), &mut len) };
    (n != u32::MAX && n > 0).then(|| from_wide(&buf))
}

fn id_after(path: &str, tag: &str) -> Option<u16> {
    let i = path.to_ascii_uppercase().find(tag)? + tag.len();
    u16::from_str_radix(path.get(i..i + 4)?, 16).ok()
}

/// A keyboard is often several devices, one for normal keys and more for media keys. They share
/// the USB device, which is also what has a name.
pub fn describe(path: &str, what: &str) -> KeyboardInfo {
    let node = interface_instance(path).and_then(|i| Node::locate(&i));
    let line: Vec<Node> = node.into_iter().flat_map(|n| std::iter::once(n).chain(n.ancestors())).collect();
    let whole = line.iter().find(|n| {
        let id = n.id().to_ascii_uppercase();
        id.starts_with("USB\\") && !id.contains("&MI_")
    });
    let named = whole.or(line.first());
    let name = named.and_then(|n| n.text(&DEVPKEY_Device_BusReportedDeviceDesc).or_else(|| n.text(&DEVPKEY_Device_DeviceDesc)));
    KeyboardInfo {
        key: whole.map_or_else(|| path.to_owned(), |n| n.id()),
        name: name.unwrap_or_else(|| what.into()),
        vid: id_after(path, "VID_"),
        pid: id_after(path, "PID_"),
        link: Some(node.map_or(Link::Unknown, |n| super::link_of(n, false))),
        port: node.and_then(|n| usbport::of(&n.id())),
    }
}

fn software() -> KeyboardInfo {
    KeyboardInfo { key: "software".into(), name: "On-screen keyboard or program".into(), link: Some(Link::Virtual), ..Default::default() }
}

/// All devices of a kind that Windows knows. Keyboards come without those that only have media keys.
pub fn list(kind: u32) -> Vec<HANDLE> {
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut n = 0;
    // SAFETY: without a buffer, the call only writes the count.
    unsafe { GetRawInputDeviceList(null_mut(), &mut n, size) };
    let mut all = vec![RAWINPUTDEVICELIST { hDevice: null_mut(), dwType: 0 }; n as usize + 8];
    let mut n = all.len() as u32;
    // SAFETY: `all` has room for `n` entries.
    let got = unsafe { GetRawInputDeviceList(all.as_mut_ptr(), &mut n, size) };
    all.truncate(if got == u32::MAX { 0 } else { got as usize });
    all.into_iter().filter(|d| d.dwType == kind).map(|d| d.hDevice).collect()
}

/// The scan code of a raw key, or `None` for the parts of a longer code.
fn scan_code(k: &RAWKEYBOARD) -> Option<Key> {
    let flags = u32::from(k.Flags);
    // Pause sends two codes, and some keys pretend that Shift is held.
    if k.VKey == 0xFF || k.MakeCode == 0 || k.MakeCode == 0xFF {
        return None;
    }
    if flags & RI_KEY_E1 != 0 {
        return Some(0x45);
    }
    let code = k.MakeCode & 0x7F;
    let extended = flags & RI_KEY_E0 != 0;
    if extended && code == 0x2A {
        return None;
    }
    // Num Lock arrives as 0x45, which is also what Pause uses here.
    Some(if k.VKey == VK_NUMLOCK { 0x145 } else { code | if extended { 0x100 } else { 0 } })
}

struct Keys {
    reader: Arc<Reader>,
    /// The ID of each open device, so that it is only asked for once.
    known: HashMap<usize, String>,
}

impl Keys {
    fn keyboard(&mut self, h: HANDLE) -> Arc<crate::keys::Keyboard> {
        if let Some(id) = self.known.get(&(h as usize))
            && let Some(k) = self.reader.keyboards().into_iter().find(|k| k.info.key == *id)
        {
            return k;
        }
        let info = if h.is_null() { software() } else { device_path(h).map_or_else(software, |p| describe(&p, "Keyboard")) };
        self.known.insert(h as usize, info.key.clone());
        let id = info.key.clone();
        self.reader.keyboard(&id, || info)
    }

    /// Looks for keyboards that are new or gone.
    fn refresh(&mut self) {
        let present: Vec<String> = list(RIM_TYPEKEYBOARD).into_iter().map(|h| self.keyboard(h).info.key.clone()).collect();
        self.reader.forget(|i| i.key == "software" || present.contains(&i.key));
    }

    fn input(&mut self, at: Instant, l: isize) {
        let mut raw = RAWINPUT::default();
        let mut len = size_of::<RAWINPUT>() as u32;
        // SAFETY: `raw` has room for `len` bytes, and `l` comes from a WM_INPUT message.
        let n = unsafe { GetRawInputData(l as HRAWINPUT, RID_INPUT, (&raw mut raw).cast(), &mut len, size_of::<RAWINPUTHEADER>() as u32) };
        if n == u32::MAX || raw.header.dwType != RIM_TYPEKEYBOARD || !mine(&self.reader.everywhere) {
            return;
        }
        // SAFETY: the type says that this is a keyboard.
        let k = unsafe { raw.data.keyboard };
        let Some(key) = scan_code(&k) else { return };
        let keyboard = self.keyboard(raw.header.hDevice);
        self.reader.feed(&keyboard, at, key, u32::from(k.Flags) & RI_KEY_BREAK == 0);
    }
}

pub fn spawn(reader: Arc<Reader>) {
    let shared = reader.clone();
    let _ = std::thread::Builder::new().name("analog keys".into()).spawn(move || analog(&shared));
    let _ = std::thread::Builder::new().name("keyboards".into()).spawn(move || {
        super::raise_thread_priority();
        let class = wide("STATIC");
        // SAFETY: a window for messages only, of a class that always exists.
        let window = unsafe { CreateWindowExW(0, class.as_ptr(), null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), null_mut(), null()) };
        let mut keys = Keys { reader, known: HashMap::new() };
        let mut on = false;
        let mut looked: Option<Instant> = None;
        loop {
            let want = keys.reader.is_wanted();
            if want != on {
                on = want;
                if !register(window, 6, on) && on {
                    keys.reader.set_problem(Some(format!("Windows does not hand over the keys: {}", std::io::Error::last_os_error())));
                }
                looked = None;
            }
            if on && looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                looked = Some(Instant::now());
                keys.refresh();
            }
            // SAFETY: waits for messages only, without any handles.
            unsafe { MsgWaitForMultipleObjects(0, null(), 0, if on { 50 } else { 200 }, QS_ALLINPUT) };
            let mut m = MSG::default();
            // SAFETY: `m` is valid for writing, and null means every message of this thread.
            while unsafe { PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) } != 0 {
                match m.message {
                    WM_INPUT => keys.input(Instant::now(), m.lParam),
                    // The port may be another one when a keyboard comes back.
                    WM_INPUT_DEVICE_CHANGE if m.wParam as u32 == GIDC_REMOVAL => {
                        if let Some(id) = keys.known.remove(&(m.lParam as usize)) {
                            keys.reader.forget(|i| i.key != id);
                        }
                        looked = None;
                    }
                    WM_INPUT_DEVICE_CHANGE => looked = None,
                    _ => {}
                }
                // SAFETY: `m` was just filled. Windows cleans up the raw input here.
                unsafe { DispatchMessageW(&m) };
            }
        }
    });
}

/// The name of a key in the language of the user's keyboard.
pub fn key_name(key: Key) -> Option<String> {
    let scan = u32::from(key & 0xFF) | if key & 0x100 != 0 { 0xE000 } else { 0 };
    // SAFETY: plain values without pointers.
    let c = unsafe {
        let layout = GetKeyboardLayout(0);
        match MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, layout) {
            0 => 0,
            vk => MapVirtualKeyExW(vk, MAPVK_VK_TO_CHAR, layout),
        }
    };
    // The highest bit marks dead keys such as ´.
    let c = char::from_u32(c & 0x7FFF_FFFF)?;
    (!c.is_control() && !c.is_whitespace()).then(|| c.to_uppercase().collect())
}

type Function = unsafe extern "system" fn() -> isize;

/// The Wooting Analog SDK, which the user installs together with the software of the keyboard.
struct Analog {
    read: unsafe extern "C" fn(*mut u16, *mut f32, u32) -> i32,
}

impl Analog {
    /// Only the installed copy is loaded, by its full path.
    fn load() -> Option<Self> {
        let root = std::env::var("ProgramFiles").ok()?;
        let path = format!(r"{root}\wooting-analog-sdk\wooting_analog_sdk.dll");
        if !std::path::Path::new(&path).is_file() {
            return None;
        }
        // SAFETY: a full path to an existing file, and the flags keep other folders out.
        let lib = unsafe { LoadLibraryExW(wide(&path).as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS) };
        if lib.is_null() {
            return None;
        }
        // SAFETY: the name ends with a zero byte.
        let find = |name: &[u8]| -> Option<Function> { unsafe { GetProcAddress(lib, name.as_ptr()) } };
        let (start, mode, read) = (find(b"wooting_analog_initialise\0")?, find(b"wooting_analog_set_keycode_mode\0")?, find(b"wooting_analog_read_full_buffer\0")?);
        // SAFETY: these are the signatures of the SDK's C header.
        unsafe {
            let start: unsafe extern "C" fn() -> i32 = std::mem::transmute(start);
            let mode: unsafe extern "C" fn(i32) -> i32 = std::mem::transmute(mode);
            // The number of keyboards, or an error below zero. 1 selects scan codes.
            (start() > 0 && mode(1) >= 0).then(|| Self { read: std::mem::transmute::<Function, unsafe extern "C" fn(*mut u16, *mut f32, u32) -> i32>(read) })
        }
    }

    fn keys(&self) -> Option<Vec<(Key, f32)>> {
        let (mut codes, mut depths) = ([0u16; 64], [0f32; 64]);
        // SAFETY: both arrays have room for 64 entries.
        let n = unsafe { (self.read)(codes.as_mut_ptr(), depths.as_mut_ptr(), 64) };
        let n = usize::try_from(n).ok()?.min(64);
        Some(codes.iter().zip(depths).take(n).map(|(c, d)| (c & 0x7F | if c >> 8 == 0xE0 { 0x100 } else { 0 }, d)).collect())
    }
}

/// A Wooting keyboard that sends its depths by itself: path, newer format, older vendor ID.
fn direct() -> Option<(String, bool, bool)> {
    interfaces(&GUID_DEVINTERFACE_HID).into_iter().filter(|p| id_after(p, "VID_").is_some_and(|v| matches!(v, 0x31E3 | 0x03EB))).find_map(|p| {
        let (vid, page) = hid::vendor_and_page(&p)?;
        matches!(page, 0xFF53 | 0xFF54).then_some((p, page == 0xFF53, vid == 0x03EB))
    })
}

fn analog(reader: &Reader) {
    let mut sdk: Option<Analog> = None;
    let mut tried: Option<Instant> = None;
    loop {
        if !reader.is_wanted() {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }
        if sdk.is_none() && tried.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            if let Some((path, newer, legacy)) = direct() {
                reader.analog.store(true, Ordering::Relaxed);
                let _ = hid::listen(&path, || !reader.is_wanted(), |at, report| {
                    if mine(&reader.everywhere) {
                        reader.feed_depths(at, &wooting_report(newer, legacy, report));
                    }
                });
                reader.analog.store(false, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            tried = Some(Instant::now());
            sdk = Analog::load();
            reader.analog.store(sdk.is_some(), Ordering::Relaxed);
        }
        let Some(s) = &sdk else {
            std::thread::sleep(Duration::from_millis(250));
            continue;
        };
        match s.keys() {
            Some(k) if mine(&reader.everywhere) => reader.feed_depths(Instant::now(), &k),
            Some(_) => {}
            // The keyboard is gone.
            None => {
                sdk = None;
                reader.analog.store(false, Ordering::Relaxed);
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "depends on the devices in this PC"]
    fn the_keyboards_of_this_pc() {
        for h in list(RIM_TYPEKEYBOARD) {
            let path = device_path(h).unwrap();
            let i = describe(&path, "Keyboard");
            println!("{path}\n    {} {:04X?}:{:04X?} {:?} {:?} Hz\n    {}", i.name, i.vid, i.pid, i.link, i.rate(), i.key);
        }
        println!("names: {:?}", (0x02..0x36).filter_map(key_name).collect::<Vec<_>>());
        println!("direct: {:?}", direct());
        if let Some((path, newer, legacy)) = direct() {
            let start = Instant::now();
            let mut n = 0;
            hid::listen(&path, || start.elapsed() > Duration::from_secs(2), |_, r| {
                n += 1;
                if n <= 3 {
                    println!("{} bytes, {:?}", r.len(), wooting_report(newer, legacy, r));
                }
            })
            .unwrap();
            println!("{n} reports in 2 seconds");
        }
        match Analog::load() {
            Some(a) => println!("analog keys that are not at the top: {:?}", a.keys()),
            None => println!("no analog keyboard"),
        }
    }

    /// Presses F24, which no program uses, and expects it to arrive, but only for a reader that may
    /// read while another program is in front.
    #[test]
    #[ignore = "sends keys to this PC"]
    fn a_key_press_arrives() {
        let reader = Arc::new(Reader::default());
        reader.everywhere.store(true, Ordering::Relaxed);
        assert!(reader.want(true, true));
        spawn(reader.clone());
        std::thread::sleep(Duration::from_millis(400));
        for i in 0..6 {
            let key = KEYBDINPUT { wVk: VK_F24, wScan: 0x76, dwFlags: if i % 2 == 1 { KEYEVENTF_KEYUP } else { 0 }, ..Default::default() };
            let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: key } };
            // SAFETY: one valid entry with its own size.
            assert_eq!(unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) }, 1);
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(100));
        let all = reader.keyboards();
        println!("{:?}", all.iter().map(|k| (&k.info.name, k.info.link, k.info.rate())).collect::<Vec<_>>());
        let k = all.iter().find(|k| k.info.key == "software").expect("the key did not arrive");
        let s = k.live().stats[&0x76];
        assert_eq!((s.count, s.down), (3, None));
        println!("held for {:?}", s.hold);
        // Nothing may arrive for a page while another program is in front, or after the window is closed.
        for (wanted, everywhere) in [(true, false), (false, true)] {
            reader.everywhere.store(everywhere, Ordering::Relaxed);
            reader.want(wanted, true);
            std::thread::sleep(Duration::from_millis(400));
            let key = KEYBDINPUT { wVk: VK_F24, wScan: 0x76, ..Default::default() };
            for flags in [0, KEYEVENTF_KEYUP] {
                let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { dwFlags: flags, ..key } } };
                // SAFETY: as above.
                unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
            }
            std::thread::sleep(Duration::from_millis(100));
            assert_eq!(k.live().stats[&0x76].count, 3, "wanted {wanted}, everywhere {everywhere}");
        }
    }

    #[test]
    fn keys_get_their_place() {
        let key = |code: u16, flags: u32, vk: u16| scan_code(&RAWKEYBOARD { MakeCode: code, Flags: flags as u16, VKey: vk, ..Default::default() });
        assert_eq!(key(0x1E, 0, 0x41), Some(0x1E));
        assert_eq!(key(0x1E, RI_KEY_BREAK, 0x41), Some(0x1E));
        assert_eq!(key(0x4B, RI_KEY_E0, VK_LEFT), Some(0x14B), "arrow");
        assert_eq!(key(0x4B, 0, VK_LEFT), Some(0x4B), "number pad");
        assert_eq!(key(0x2A, RI_KEY_E0, 0xFF), None, "a Shift that nobody holds");
        assert_eq!(key(0x45, 0, VK_NUMLOCK), Some(0x145));
        assert_eq!(key(0x1D, RI_KEY_E1, VK_PAUSE), Some(0x45));
    }
}
