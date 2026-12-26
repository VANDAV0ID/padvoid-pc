//! Key and controller combinations that work while another program is in front.

use crate::actions::{Action, Commander};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, PoisonError};

/// A key with at least one modifier, or a function key on its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Keys {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// Key name as printed on the keyboard: "F6", "A", "Home".
    pub key: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Binding {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keys: Option<Keys>,
    /// Controller buttons to hold together. See [`crate::model::btn`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pad: Vec<u8>,
}

impl fmt::Display for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+"), (self.win, "Win+")] {
            if on {
                f.write_str(name)?;
            }
        }
        f.write_str(&self.key)
    }
}

impl From<Keys> for String {
    fn from(k: Keys) -> String {
        k.to_string()
    }
}

impl TryFrom<String> for Keys {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        s.parse()
    }
}

impl FromStr for Keys {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let mut k = Keys { ctrl: false, alt: false, shift: false, win: false, key: String::new() };
        for part in s.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" => k.ctrl = true,
                "alt" => k.alt = true,
                "shift" => k.shift = true,
                "win" => k.win = true,
                _ if k.key.is_empty() => k.key = part.to_owned(),
                _ => return Err(format!("{s} has more than one key")),
            }
        }
        k.check().map(|()| k)
    }
}

impl Keys {
    /// Refuses combinations that would block normal typing everywhere.
    pub fn check(&self) -> Result<(), String> {
        let code = self.virtual_key().ok_or("This key cannot be used for a hotkey.")?;
        let function_key = (0x70..=0x87).contains(&code);
        if !function_key && !self.ctrl && !self.alt && !self.win {
            return Err("Add Ctrl, Alt or Win, or use a function key.".into());
        }
        Ok(())
    }

    /// The Windows virtual key code.
    pub fn virtual_key(&self) -> Option<u32> {
        let k = self.key.to_ascii_uppercase();
        if let [c @ (b'A'..=b'Z' | b'0'..=b'9')] = k.as_bytes() {
            return Some(u32::from(*c));
        }
        if let Some(n) = k.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
            return (1..=24).contains(&n).then_some(0x6F + n);
        }
        Some(match k.as_str() {
            "SPACE" => 0x20,
            "PAGEUP" => 0x21,
            "PAGEDOWN" => 0x22,
            "END" => 0x23,
            "HOME" => 0x24,
            "LEFT" => 0x25,
            "UP" => 0x26,
            "RIGHT" => 0x27,
            "DOWN" => 0x28,
            "INSERT" => 0x2D,
            "DELETE" => 0x2E,
            _ => return None,
        })
    }
}

/// Registers the keyboard combinations with Windows and runs their actions, no matter which
/// program is in front. On Linux only controller combinations work so far.
#[derive(Default)]
pub struct Listener {
    /// While the user records a new combination, the old ones must not fire.
    pub paused: AtomicBool,
    problems: Mutex<BTreeMap<Action, String>>,
}

impl Listener {
    pub const SUPPORTED: bool = cfg!(windows);

    /// Why a combination does not work, if it does not.
    pub fn problem(&self, a: Action) -> Option<String> {
        self.problems.lock().unwrap_or_else(PoisonError::into_inner).get(&a).cloned()
    }

    #[cfg(not(windows))]
    pub fn spawn(_: Arc<Commander>) -> Arc<Self> {
        Arc::default()
    }

    #[cfg(windows)]
    pub fn spawn(c: Arc<Commander>) -> Arc<Self> {
        let me = Arc::new(Self::default());
        let shared = me.clone();
        std::thread::Builder::new().name("hotkeys".into()).spawn(move || shared.listen(&c)).expect("start hotkey thread");
        me
    }

    #[cfg(windows)]
    fn listen(&self, c: &Arc<Commander>) {
        use std::sync::atomic::Ordering;
        use windows_sys::Win32::Foundation::ERROR_HOTKEY_ALREADY_REGISTERED;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, WM_HOTKEY,
        };
        let mut active: Vec<(Action, Keys)> = Vec::new();
        let mut registered: Vec<i32> = Vec::new();
        loop {
            let paused = self.paused.load(Ordering::SeqCst);
            let want: Vec<(Action, Keys)> = c.settings.read(|s| {
                let on = s.hotkeys.enabled && !paused;
                s.hotkeys.bindings.iter().filter(|_| on).filter_map(|(a, b)| Some((*a, b.keys.clone()?))).collect()
            });
            if want != active {
                for id in registered.drain(..) {
                    // SAFETY: this thread registered the hotkey without a window.
                    unsafe { UnregisterHotKey(std::ptr::null_mut(), id) };
                }
                let mut problems = BTreeMap::new();
                for (i, (action, k)) in want.iter().enumerate() {
                    let Some(vk) = k.virtual_key() else { continue };
                    let mut mods = MOD_NOREPEAT;
                    for (on, m) in [(k.ctrl, MOD_CONTROL), (k.alt, MOD_ALT), (k.shift, MOD_SHIFT), (k.win, MOD_WIN)] {
                        mods |= if on { m } else { 0 };
                    }
                    // SAFETY: without a window, the hotkey arrives in this thread's message queue.
                    if unsafe { RegisterHotKey(std::ptr::null_mut(), i as i32, mods, vk) } != 0 {
                        registered.push(i as i32);
                    } else {
                        let e = std::io::Error::last_os_error();
                        let taken = e.raw_os_error() == Some(ERROR_HOTKEY_ALREADY_REGISTERED as i32);
                        let text = if taken { "Another program already uses this combination.".into() } else { e.to_string() };
                        problems.insert(*action, text);
                    }
                }
                if !paused {
                    *self.problems.lock().unwrap_or_else(PoisonError::into_inner) = problems;
                }
                active = want;
            }
            // SAFETY: waits for messages only, without any handles.
            unsafe { MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 100, QS_ALLINPUT) };
            let mut m = MSG::default();
            // SAFETY: `m` is valid for writing, and null means every message of this thread.
            while unsafe { PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
                if m.message == WM_HOTKEY
                    && let Some((action, _)) = active.get(m.wParam)
                {
                    c.run(*action, None);
                }
            }
        }
    }
}

/// Brings a window to the front, or minimises it if it already is there.
#[cfg(windows)]
pub fn toggle_window(hwnd: isize, always_show: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, IsIconic, SW_MINIMIZE, SW_RESTORE, SetForegroundWindow, ShowWindowAsync,
    };
    let h = hwnd as windows_sys::Win32::Foundation::HWND;
    // SAFETY: these calls check the handle themselves and fail for a closed window.
    unsafe {
        let minimized = IsIconic(h) != 0;
        if !always_show && !minimized && GetForegroundWindow() == h {
            ShowWindowAsync(h, SW_MINIMIZE);
            return;
        }
        if minimized {
            ShowWindowAsync(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
    }
}

/// Fires once when a combination has been held long enough, and again only after a release.
#[derive(Default)]
pub struct PadCombos {
    held: Vec<(Action, std::time::Instant, bool)>,
}

impl PadCombos {
    pub fn update(
        &mut self,
        now: std::time::Instant,
        buttons: u128,
        bindings: impl Iterator<Item = (Action, u128)>,
        hold: std::time::Duration,
    ) -> Vec<Action> {
        let mut fired = Vec::new();
        for (action, mask) in bindings {
            let slot = self.held.iter().position(|h| h.0 == action);
            if mask.count_ones() < 2 || buttons != mask {
                if let Some(i) = slot {
                    self.held.swap_remove(i);
                }
                continue;
            }
            match slot {
                None => self.held.push((action, now, false)),
                Some(i) => {
                    let h = &mut self.held[i];
                    if !h.2 && now.saturating_duration_since(h.1) >= hold {
                        h.2 = true;
                        fired.push(action);
                    }
                }
            }
        }
        fired
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn combinations_read_and_write_the_same_way() {
        for s in ["Ctrl+Shift+F6", "F13", "Ctrl+Alt+Shift+Win+A", "Win+Home"] {
            assert_eq!(s.parse::<Keys>().unwrap().to_string(), s);
        }
        assert_eq!("shift+ctrl+f6".parse::<Keys>().unwrap().virtual_key(), Some(0x75));
        assert_eq!("Ctrl+7".parse::<Keys>().unwrap().virtual_key(), Some(0x37));
    }

    #[test]
    fn keys_that_would_block_typing_are_refused() {
        for s in ["A", "Shift+A", "Space", "Ctrl", "Ctrl+A+B", "Ctrl+Banana", "Ctrl+F25", ""] {
            assert!(s.parse::<Keys>().is_err(), "{s}");
        }
    }

    #[test]
    fn a_held_combination_fires_once() {
        let mut p = PadCombos::default();
        let t = Instant::now();
        let hold = Duration::from_millis(800);
        let mut at = |ms: u64, buttons: u128| {
            p.update(t + Duration::from_millis(ms), buttons, [(Action::ResetReadings, 0b1100u128)].into_iter(), hold)
        };
        assert!(at(0, 0b1100).is_empty());
        assert!(at(700, 0b1100).is_empty());
        assert_eq!(at(800, 0b1100), [Action::ResetReadings]);
        assert!(at(2000, 0b1100).is_empty(), "only once");
        assert!(at(2100, 0).is_empty());
        assert!(at(2200, 0b1110).is_empty(), "an extra button is a different combination");
        assert!(at(2300, 0b1100).is_empty());
        assert_eq!(at(3200, 0b1100), [Action::ResetReadings]);
    }
}
