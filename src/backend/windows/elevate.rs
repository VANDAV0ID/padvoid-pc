//! Disabling a device needs administrator rights, but the app itself does not.
//!
//! The app starts a second copy of itself through the Windows permission prompt. That copy
//! changes one device and exits. It repeats every safety check, because it is the process with
//! the rights to do damage.

use super::node::{Node, wide};
use std::ptr::null;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{CR_ACCESS_DENIED, CR_SUCCESS};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

pub const HELPER_FLAG: &str = "--device-helper";
const NOT_FOUND: u32 = 1001;
const NOT_A_CONTROLLER: u32 = 1002;
const HAS_KEYBOARD: u32 = 1003;

/// The elevated side. Returns the process exit code.
pub fn run_helper(action: &str, instance_id: &str) -> u32 {
    let Some(node) = Node::locate(instance_id) else { return NOT_FOUND };
    match (action, check(node)) {
        (_, Err(code)) => code,
        ("disable", Ok(())) => node.disable(),
        ("enable", Ok(())) => node.enable(),
        _ => NOT_FOUND,
    }
}

fn check(node: Node) -> Result<(), u32> {
    if !node.is_controller() {
        Err(NOT_A_CONTROLLER)
    } else if node.carries_keyboard_or_mouse() {
        Err(HAS_KEYBOARD)
    } else {
        Ok(())
    }
}

fn explain(code: u32) -> String {
    match code {
        NOT_FOUND => "The device is not there any more.".into(),
        NOT_A_CONTROLLER => "This device node is shared with something other than a controller, so it was left alone.".into(),
        HAS_KEYBOARD => "Disabling this would also disable a keyboard or a mouse, so it was left alone.".into(),
        CR_ACCESS_DENIED => "Windows denied the change.".into(),
        c => format!("Windows could not change the device (code {c})."),
    }
}

pub fn set_enabled(instance_id: &str, enabled: bool) -> Result<(), String> {
    let node = Node::locate(instance_id).ok_or_else(|| explain(NOT_FOUND))?;
    check(node).map_err(explain)?;
    // Instance IDs never contain quotes. This keeps it impossible to smuggle in an argument.
    if instance_id.contains('"') {
        return Err(explain(NOT_FOUND));
    }
    let exe = std::env::current_exe().map_err(|e| format!("Could not find the program file: {e}"))?;
    let exe = wide(&exe.to_string_lossy());
    let verb = wide("runas");
    let action = if enabled { "enable" } else { "disable" };
    let args = wide(&format!("{HELPER_FLAG} {action} \"{instance_id}\""));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: verb.as_ptr(),
        lpFile: exe.as_ptr(),
        lpParameters: args.as_ptr(),
        lpDirectory: null(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    // SAFETY: the structure carries its size, all strings outlive the call, and the returned
    // process handle is closed.
    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            return Err(match GetLastError() {
                ERROR_CANCELLED => "Canceled in the Windows permission prompt. Nothing changed.".into(),
                e => format!("Could not start the administrator helper (error {e})."),
            });
        }
        let mut code = u32::MAX;
        let finished = WaitForSingleObject(info.hProcess, 30_000) == WAIT_OBJECT_0;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        match (finished, code) {
            (false, _) => Err("Windows is taking unusually long to change the device.".into()),
            (true, CR_SUCCESS) => Ok(()),
            (true, c) => Err(explain(c)),
        }
    }
}
