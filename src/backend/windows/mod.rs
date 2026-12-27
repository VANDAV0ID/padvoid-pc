//! Windows backend: XInput for Xbox-style controllers, HID for everything else.

mod bluetooth;
mod elevate;
mod gcadapter;
mod hid;
mod keyboard;
mod mouse;
mod node;
mod usbport;
mod xinput;

use super::{Backend, Scan};
use crate::catalog;
use crate::hub::Device;
use crate::layouts::is_box_firmware;
use crate::keys::{Key, Reader};
use crate::model::*;
use crate::usb::UsbPort;
use node::Node;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Devices::HumanInterfaceDevice::GUID_DEVINTERFACE_HID;
use windows_sys::Win32::Devices::Properties::*;
use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};

pub use elevate::run_helper;

#[derive(Default)]
pub struct WindowsBackend;

fn raise_thread_priority() {
    // SAFETY: the pseudo handle always refers to the calling thread.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
}

fn link_of(node: Node, wireless: bool) -> Link {
    for n in std::iter::once(node).chain(node.ancestors()) {
        let id = n.id().to_ascii_uppercase();
        if id.starts_with("BTHLE") {
            return Link::BluetoothLe;
        } else if id.starts_with("BTHENUM\\") {
            return Link::Bluetooth;
        } else if id.starts_with("ROOT\\") || id.starts_with("SWD\\") {
            return Link::Virtual;
        } else if id.starts_with("PCI\\") || id.starts_with("ACPI") {
            // Real hardware. Further up, Windows hangs the whole PC under a ROOT node.
            break;
        }
    }
    match wireless {
        true => Link::Receiver,
        false if node.id().is_empty() => Link::Unknown,
        false => Link::Usb,
    }
}

/// The product name stored in the device, from the nearest node that has one.
fn reported_name(node: Node) -> Option<String> {
    std::iter::once(node)
        .chain(node.ancestors())
        .take(4)
        .filter_map(|n| n.text(&DEVPKEY_Device_BusReportedDeviceDesc))
        .find(|s| !s.eq_ignore_ascii_case("controller") && !s.eq_ignore_ascii_case("gamepad"))
}

fn driver_of(node: Node) -> Option<String> {
    std::iter::once(node).chain(node.ancestors()).take(3).find_map(Node::service)
}

fn xinput_device(slot: u8, instances: &HashMap<u8, String>) -> Option<DeviceInfo> {
    let caps = xinput::slot_info(slot)?;
    let instance = instances.get(&slot).cloned();
    let node = instance.as_deref().and_then(Node::locate);
    let link = node.map_or(if caps.wireless { Link::Receiver } else { Link::Unknown }, |n| link_of(n, caps.wireless));
    // The GIP driver reports a stand-in product ID, so prefer the one in the device tree.
    let ids = node.and_then(|n| std::iter::once(n).chain(n.ancestors()).find_map(|n| usb_ids(&n.id())));
    let (vid, pid) = match (ids, caps.vid, caps.pid) {
        (Some((v, p)), ..) => (Some(v), Some(p)),
        (None, v, p) => (v, p),
    };
    let known = vid.zip(pid).and_then(|(v, p)| catalog::find(v, p));
    let own_name = node.and_then(reported_name);
    let family = match (&own_name, known) {
        // The firmware of many box controllers borrows the ID of an old Mad Catz controller.
        (Some(n), _) if is_box_firmware(vid, pid, n) => Family::BoxController,
        (_, k) => k.map_or(Family::XInputCompatible, |k| k.family),
    };
    let bt_address =
        node.and_then(|n| std::iter::once(n).chain(n.ancestors()).find_map(|n| node::bluetooth_address(&n.id())));
    let mut disconnect = Vec::new();
    if link == Link::Bluetooth && bt_address.is_some() {
        disconnect.push(DisconnectMethod::BluetoothLink);
    } else if caps.wireless {
        disconnect.push(DisconnectMethod::PowerOff);
    }
    if node.is_some() {
        disconnect.push(DisconnectMethod::Disable);
    }
    let name = match (own_name, known) {
        // Clones often reuse Microsoft's or Mad Catz's IDs, so the device's own name comes first.
        (Some(n), _) => n,
        (None, Some(k)) => k.name.to_owned(),
        (None, None) => family.label().to_owned(),
    };
    Some(DeviceInfo {
        key: format!("xinput:{slot}:{}", instance.as_deref().unwrap_or("?")),
        name,
        family,
        form: caps.form(),
        api: InputApi::XInput { slot },
        link,
        vid,
        pid,
        version: caps.version,
        manufacturer: vid.filter(|_| family != Family::BoxController).and_then(catalog::vendor).map(str::to_owned),
        serial: node.and_then(|n| n.parent()).and_then(|p| usb_serial(&p.id())),
        path: format!("XInput slot {slot}"),
        driver: node.and_then(driver_of),
        instance_id: instance,
        bt_address,
        layout: Layout::FULL,
        buttons: xinput::BUTTONS.to_vec(),
        disconnect,
        // The Wooting driver interface claims motors that a keyboard does not have.
        can_rumble: caps.motors && family != Family::AnalogKeyboard,
    })
}

/// Reads `VID_xxxx&PID_xxxx` (USB) or `VID&0002xxxx_PID&xxxx` (Bluetooth) from an instance ID.
fn usb_ids(id: &str) -> Option<(u16, u16)> {
    let id = id.to_ascii_uppercase();
    let hex = |s: Option<&str>| s.and_then(|s| u16::from_str_radix(s, 16).ok());
    let after = |tag: &str, skip: usize| {
        let i = id.find(tag)? + tag.len() + skip;
        id.get(i..i + 4)
    };
    hex(after("VID_", 0))
        .zip(hex(after("PID_", 0)))
        .or_else(|| hex(after("VID&", 4)).zip(hex(after("PID&", 0))))
}

/// The last part of a USB device ID is the serial number, unless Windows made it up. Those
/// contain an ampersand.
fn usb_serial(id: &str) -> Option<String> {
    let mut parts = id.split('\\');
    (parts.next()? == "USB").then_some(())?;
    parts.nth(1).filter(|s| !s.contains('&')).map(str::to_owned)
}

impl Backend for WindowsBackend {
    fn name(&self) -> &'static str {
        "Windows"
    }

    fn fingerprint(&self) -> u64 {
        let mut h = DefaultHasher::new();
        node::interfaces(&GUID_DEVINTERFACE_HID).hash(&mut h);
        node::interfaces(&xinput::XUSB_INTERFACE).hash(&mut h);
        xinput::connected_slots().hash(&mut h);
        gcadapter::hash(&mut h);
        for p in bluetooth::paired_controllers() {
            (p.address, p.connected).hash(&mut h);
        }
        h.finish()
    }

    fn scan(&self) -> Scan {
        let instances = xinput::slot_instances();
        let mut devices: Vec<DeviceInfo> =
            (0..xinput::SLOTS).filter_map(|s| xinput_device(s, &instances)).collect();
        devices.extend(hid::scan());
        devices.extend(gcadapter::devices());
        let offline = bluetooth::paired_controllers()
            .into_iter()
            .filter(|p| !p.connected)
            .map(|p| OfflineDevice { name: p.name, address: p.address })
            .collect();
        let disabled = node::all_present()
            .into_iter()
            .filter(|n| n.is_disabled() && n.is_controller())
            .map(|n| DisabledDevice {
                name: reported_name(n)
                    .or_else(|| n.text(&DEVPKEY_Device_FriendlyName))
                    .or_else(|| n.text(&DEVPKEY_Device_DeviceDesc))
                    .unwrap_or_else(|| "Game controller".into()),
                instance_id: n.id(),
            })
            .collect();
        Scan { devices, offline, disabled, adapters: gcadapter::list() }
    }

    fn watch(&self, changed: Box<dyn Fn() + Send + Sync>) {
        node::watch(changed);
    }

    fn open(&self, device: Arc<Device>) -> Result<(), String> {
        match device.info.api {
            InputApi::XInput { slot } => xinput::spawn_reader(device, slot),
            InputApi::GameCubeAdapter { .. } => gcadapter::attach(device),
            _ => hid::spawn_reader(device),
        }
    }

    fn disconnect(&self, device: &Device, method: DisconnectMethod) -> Result<String, String> {
        let info = &device.info;
        match method {
            DisconnectMethod::BluetoothLink => {
                let address = info.bt_address.ok_or("The Bluetooth address of this controller is unknown.")?;
                bluetooth::disconnect(address)?;
                Ok(format!("{} disconnected. It is still paired, so press its home button to reconnect.", info.name))
            }
            DisconnectMethod::PowerOff => {
                let InputApi::XInput { slot } = info.api else {
                    return Err("Only XInput controllers can be switched off this way.".into());
                };
                xinput::power_off(slot)?;
                // Success only means that the request was sent, and some receivers ignore it.
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(3) {
                    std::thread::sleep(Duration::from_millis(100));
                    if xinput::connected_slots() >> slot & 1 == 0 {
                        return Ok(format!("{} switched off.", info.name));
                    }
                }
                Err(format!("{} ignored the power-off request. Use Disable instead.", info.name))
            }
            DisconnectMethod::Disable => {
                let id = info.instance_id.as_deref().ok_or("The device node of this controller is unknown.")?;
                elevate::set_enabled(id, false)?;
                Ok(format!("{} disabled until you enable it again or restart Windows.", info.name))
            }
        }
    }

    fn enable(&self, device: &DisabledDevice) -> Result<String, String> {
        elevate::set_enabled(&device.instance_id, true)?;
        Ok(format!("{} enabled.", device.name))
    }

    fn set_motors(&self, device: &Device, strength: [f32; 2]) -> Result<(), String> {
        let [strong, weak] = strength.map(|s| s.clamp(0.0, 1.0));
        match device.info.api {
            InputApi::XInput { slot } => {
                let f = |s: f32| (s * 65535.0).round() as u16;
                xinput::rumble(slot, f(strong), f(weak)).then_some(()).ok_or("The controller did not accept the vibration command.".into())
            }
            InputApi::HidNative { protocol } => {
                if device.live().state.mode == ReportMode::Basic {
                    return Err("Vibration needs full reports. Turn them on first, or connect the controller with a cable.".into());
                }
                let f = |s: f32| (s * 255.0).round() as u8;
                let wireless = device.info.link == Link::Bluetooth;
                hid::write(&device.info.path, &crate::sony::motors(protocol, wireless, f(strong), f(weak)))
            }
            InputApi::GameCubeAdapter { .. } => gcadapter::motor(&device.info, strong.max(weak) > 0.0),
            _ => Err("PadVoid cannot reach the motors of this controller.".into()),
        }
    }

    fn read_keyboards(&self, reader: Arc<Reader>) {
        keyboard::spawn(reader);
    }

    fn read_mice(&self, reader: Arc<crate::mouse::Reader>) {
        mouse::spawn(reader);
    }

    fn key_name(&self, key: Key) -> Option<String> {
        keyboard::key_name(key)
    }

    fn usb_port(&self, info: &DeviceInfo) -> Option<UsbPort> {
        if matches!(info.link, Link::Bluetooth | Link::BluetoothLe | Link::Virtual) {
            return None;
        }
        usbport::of(info.instance_id.as_deref()?)
    }

    fn use_adapter(&self, id: &str, on: bool) -> Result<String, String> {
        if on { gcadapter::start(id) } else { gcadapter::stop(id) }
    }

    fn enable_full_reports(&self, device: &Device) -> Result<String, String> {
        // DualShock 4 firmware differs in which of its two calibration reports triggers this.
        for id in [0x05, 0x02] {
            hid::request_calibration(&device.info.path, id);
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(800) {
                if device.live().state.mode == ReportMode::Normal {
                    return Ok("Full reports are on. Reconnect the controller to go back to basic reports.".into());
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        Err("The controller stayed in basic mode. Press a button on it and try again.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ids_from_instance_paths() {
        assert_eq!(usb_ids(r"USB\VID_31E3&PID_1400&MI_00\6&1&1&0000"), Some((0x31E3, 0x1400)));
        assert_eq!(
            usb_ids(r"BTHENUM\{00001124-0000-1000-8000-00805F9B34FB}_VID&0002054C_PID&0CE6\7&1&0&A1B2C3D4E5F6_C00000000"),
            Some((0x054C, 0x0CE6))
        );
        assert_eq!(usb_ids(r"ROOT\SYSTEM\0001"), None);
        assert_eq!(usb_ids("USB\\VID_31"), None);
    }

    #[test]
    fn serials_made_up_by_windows_are_ignored() {
        assert_eq!(usb_serial(r"USB\VID_1234&PID_5678\ABC123"), Some("ABC123".into()));
        assert_eq!(usb_serial(r"USB\VID_1234&PID_5678\6&2EA52169&1&0000"), None);
        assert_eq!(usb_serial(r"USB\ROOT_HUB30\4&32CEE6DA&0&0"), None);
        assert_eq!(usb_serial(r"HID\VID_1234&PID_5678\ABC"), None);
    }
}
