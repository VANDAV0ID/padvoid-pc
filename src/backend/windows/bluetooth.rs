//! Paired controllers and link control for classic Bluetooth.

use super::node::from_wide;
use std::ptr::null_mut;
use windows_sys::Win32::Devices::Bluetooth::*;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_DEVICE_NOT_CONNECTED, GetLastError, HANDLE};
use windows_sys::Win32::System::IO::DeviceIoControl;

/// `CTL_CODE(FILE_DEVICE_BLUETOOTH, 3, METHOD_BUFFERED, FILE_ANY_ACCESS)` from bthioctl.h.
const IOCTL_BTH_DISCONNECT: u32 = 0x0041_000C;

pub struct Paired {
    pub name: String,
    pub address: u64,
    pub connected: bool,
}

/// Joysticks and gamepads in the Bluetooth class-of-device numbering.
fn is_controller_class(cod: u32) -> bool {
    let (major, minor) = (cod >> 8 & 0x1F, cod >> 2 & 0x0F);
    major == 5 && (minor == 1 || minor == 2)
}

/// Lists paired game controllers from the system's records. Starts no radio scan.
pub fn paired_controllers() -> Vec<Paired> {
    let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
        dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
        fReturnAuthenticated: 1,
        fReturnRemembered: 1,
        fReturnUnknown: 0,
        fReturnConnected: 1,
        fIssueInquiry: 0,
        cTimeoutMultiplier: 0,
        hRadio: null_mut(),
    };
    let mut info = BLUETOOTH_DEVICE_INFO {
        dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
        ..Default::default()
    };
    let mut out = Vec::new();
    // SAFETY: both structures carry their size and outlive the calls. The find handle is closed.
    unsafe {
        let find = BluetoothFindFirstDevice(&params, &mut info);
        if find.is_null() {
            return out;
        }
        loop {
            if is_controller_class(info.ulClassofDevice) {
                out.push(Paired {
                    name: from_wide(&info.szName),
                    address: info.Address.Anonymous.ullLong,
                    connected: info.fConnected != 0,
                });
            }
            if BluetoothFindNextDevice(find, &mut info) == 0 {
                break;
            }
        }
        BluetoothFindDeviceClose(find);
    }
    out
}

fn radios() -> Vec<HANDLE> {
    let params = BLUETOOTH_FIND_RADIO_PARAMS { dwSize: size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32 };
    let mut radio = null_mut();
    let mut out = Vec::new();
    // SAFETY: `params` carries its size. The caller closes the returned radio handles.
    unsafe {
        let find = BluetoothFindFirstRadio(&params, &mut radio);
        if find.is_null() {
            return out;
        }
        loop {
            out.push(radio);
            if BluetoothFindNextRadio(find, &mut radio) == 0 {
                break;
            }
        }
        BluetoothFindRadioClose(find);
    }
    out
}

/// Drops the link to one device. The pairing is kept.
pub fn disconnect(address: u64) -> Result<(), String> {
    let radios = radios();
    if radios.is_empty() {
        return Err("No Bluetooth radio was found.".into());
    }
    let mut error = ERROR_DEVICE_NOT_CONNECTED;
    let mut done = false;
    for radio in radios {
        let mut returned = 0;
        // SAFETY: the input is the 8-byte address, there is no output, and the handle is open.
        unsafe {
            if !done {
                done = DeviceIoControl(
                    radio,
                    IOCTL_BTH_DISCONNECT,
                    (&raw const address).cast(),
                    size_of::<u64>() as u32,
                    null_mut(),
                    0,
                    &mut returned,
                    null_mut(),
                ) != 0;
                if !done {
                    error = GetLastError();
                }
            }
            CloseHandle(radio);
        }
    }
    match (done, error) {
        (true, _) => Ok(()),
        (_, ERROR_DEVICE_NOT_CONNECTED) => Err("The controller is not connected any more.".into()),
        (_, e) => Err(format!("Windows refused to drop the Bluetooth link (error {e}).")),
    }
}

#[cfg(test)]
mod tests {
    use super::is_controller_class;

    #[test]
    fn class_of_device_filter() {
        assert!(is_controller_class(0x00_2508), "gamepad");
        assert!(is_controller_class(0x00_0504), "joystick");
        assert!(!is_controller_class(0x00_0540), "keyboard");
        assert!(!is_controller_class(0x24_0418), "headphones");
    }
}
