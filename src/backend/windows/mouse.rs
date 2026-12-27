//! Reads mice with Raw Input, under the same rules as keyboards: only while the page is open and
//! PadVoid is the program in front.

use super::keyboard::{describe, device_path, mine, list, register};
use super::node::wide;
use crate::model::Link;
use crate::mouse::{BACK, FORWARD, LEFT, MIDDLE, Mouse, MouseInfo, RIGHT, Reader};
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::UI::Input::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const USAGE: u16 = 2;

fn software() -> MouseInfo {
    MouseInfo { key: "software".into(), name: "Touch, pen or program".into(), link: Some(Link::Virtual), ..Default::default() }
}

struct Mice {
    reader: Arc<Reader>,
    known: HashMap<usize, Arc<Mouse>>,
}

impl Mice {
    fn mouse(&mut self, h: HANDLE) -> Arc<Mouse> {
        if let Some(m) = self.known.get(&(h as usize)) {
            return m.clone();
        }
        let info = if h.is_null() { software() } else { device_path(h).map_or_else(software, |p| describe(&p, "Mouse")) };
        let id = info.key.clone();
        let m = self.reader.mouse(&id, || info);
        self.known.insert(h as usize, m.clone());
        m
    }

    fn refresh(&mut self) {
        let present: Vec<String> = list(RIM_TYPEMOUSE).into_iter().map(|h| self.mouse(h).info.key.clone()).collect();
        self.reader.forget(|i| i.key == "software" || present.contains(&i.key));
    }

    fn input(&mut self, at: Instant, l: isize) {
        let mut raw = RAWINPUT::default();
        let mut len = size_of::<RAWINPUT>() as u32;
        // SAFETY: `raw` has room for `len` bytes, and `l` comes from a WM_INPUT message.
        let n = unsafe { GetRawInputData(l as HRAWINPUT, RID_INPUT, (&raw mut raw).cast(), &mut len, size_of::<RAWINPUTHEADER>() as u32) };
        if n == u32::MAX || raw.header.dwType != RIM_TYPEMOUSE || !mine(&self.reader.everywhere) {
            return;
        }
        // SAFETY: the type says that this is a mouse, and every bit pattern is valid for its numbers.
        let (m, b) = unsafe { (raw.data.mouse, raw.data.mouse.Anonymous.Anonymous) };
        let mouse = self.mouse(raw.header.hDevice);
        let mut live = mouse.live();
        // Tablets and remote desktops send places instead of movement.
        if m.usFlags & MOUSE_MOVE_ABSOLUTE == 0 {
            live.moved(at, m.lLastX, m.lLastY);
        }
        let flags = u32::from(b.usButtonFlags);
        for (button, down, up) in [
            (LEFT, RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP),
            (RIGHT, RI_MOUSE_RIGHT_BUTTON_DOWN, RI_MOUSE_RIGHT_BUTTON_UP),
            (MIDDLE, RI_MOUSE_MIDDLE_BUTTON_DOWN, RI_MOUSE_MIDDLE_BUTTON_UP),
            (BACK, RI_MOUSE_BUTTON_4_DOWN, RI_MOUSE_BUTTON_4_UP),
            (FORWARD, RI_MOUSE_BUTTON_5_DOWN, RI_MOUSE_BUTTON_5_UP),
        ] {
            if flags & down != 0 {
                live.button(at, button, true);
            }
            if flags & up != 0 {
                live.button(at, button, false);
            }
        }
        if flags & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0 {
            live.scrolled(at, i32::from(b.usButtonData as i16), flags & RI_MOUSE_HWHEEL != 0);
        }
    }
}

pub fn spawn(reader: Arc<Reader>) {
    let _ = std::thread::Builder::new().name("mice".into()).spawn(move || {
        super::raise_thread_priority();
        let class = wide("STATIC");
        // SAFETY: a window for messages only, of a class that always exists.
        let window = unsafe { CreateWindowExW(0, class.as_ptr(), null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), null_mut(), null()) };
        let mut mice = Mice { reader, known: HashMap::new() };
        let mut on = false;
        let mut looked: Option<Instant> = None;
        loop {
            let want = mice.reader.is_wanted();
            if want != on {
                on = want;
                if !register(window, USAGE, on) && on {
                    mice.reader.set_problem(Some(format!("Windows does not hand over the mouse: {}", std::io::Error::last_os_error())));
                }
                looked = None;
            }
            if on && looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                looked = Some(Instant::now());
                mice.refresh();
            }
            // SAFETY: waits for messages only, without any handles.
            unsafe { MsgWaitForMultipleObjects(0, null(), 0, if on { 50 } else { 200 }, QS_ALLINPUT) };
            let mut m = MSG::default();
            // SAFETY: `m` is valid for writing, and null means every message of this thread.
            while unsafe { PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) } != 0 {
                match m.message {
                    WM_INPUT => mice.input(Instant::now(), m.lParam),
                    WM_INPUT_DEVICE_CHANGE if m.wParam as u32 == GIDC_REMOVAL => {
                        if let Some(gone) = mice.known.remove(&(m.lParam as usize)) {
                            mice.reader.forget(|i| i.key != gone.info.key);
                            mice.known.retain(|_, k| k.info.key != gone.info.key);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Moves the pointer by one count and back again, a few times.
    #[test]
    #[ignore = "moves the pointer of this PC"]
    fn movement_arrives() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        let reader = Arc::new(Reader::default());
        reader.everywhere.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(reader.want(true, true));
        spawn(reader.clone());
        std::thread::sleep(Duration::from_millis(400));
        for i in 0..20 {
            let mi = MOUSEINPUT { dx: if i % 2 == 0 { 1 } else { -1 }, dwFlags: MOUSEEVENTF_MOVE, ..Default::default() };
            let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
            // SAFETY: one valid entry with its own size.
            assert_eq!(unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) }, 1);
            std::thread::sleep(Duration::from_millis(4));
        }
        std::thread::sleep(Duration::from_millis(100));
        let all = reader.mice();
        println!("{:?}", all.iter().map(|m| (&m.info.name, m.live().way)).collect::<Vec<_>>());
        let m = all.iter().find(|m| m.info.key == "software").expect("nothing arrived");
        assert!(m.live().way >= 20.0 && m.live().x.abs() <= 1);
    }

    #[test]
    #[ignore = "depends on the devices in this PC"]
    fn the_mice_of_this_pc() {
        for h in list(RIM_TYPEMOUSE) {
            let i = describe(&device_path(h).unwrap(), "Mouse");
            println!("{} {:04X?}:{:04X?} {:?} {:?} Hz\n    {}", i.name, i.vid, i.pid, i.link, i.rate(), i.key);
        }
    }
}
