//! Asks the USB hub drivers about the port that a controller is plugged into.

use super::node::{Node, interface_instance, interfaces, wide};
use crate::usb::{Endpoint, Hub, Speed, UsbPort, parse_configuration};
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, PoisonError};
use windows_sys::Win32::Devices::Properties::*;
use windows_sys::Win32::Devices::Usb::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::DeviceIoControl;

struct HubHandle(HANDLE);

impl Drop for HubHandle {
    fn drop(&mut self) {
        // SAFETY: owned and valid.
        unsafe { CloseHandle(self.0) };
    }
}

impl HubHandle {
    fn open(hub: Node) -> Option<Self> {
        let id = hub.id();
        let path = interfaces(&GUID_DEVINTERFACE_USB_HUB)
            .into_iter()
            .find(|p| interface_instance(p).is_some_and(|i| i.eq_ignore_ascii_case(&id)))?;
        let w = wide(&path);
        // SAFETY: `w` is NUL-terminated. The handle is owned by the returned value.
        let h = unsafe { CreateFileW(w.as_ptr(), GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut()) };
        (h != INVALID_HANDLE_VALUE).then_some(Self(h))
    }

    /// Sends `buf` and returns how many bytes of the answer are in it.
    fn ask(&self, code: u32, buf: &mut [u8]) -> Option<usize> {
        let mut n = 0;
        // SAFETY: the driver reads and writes at most `buf.len()` bytes, and `buf` outlives the call.
        let ok = unsafe {
            DeviceIoControl(self.0, code, buf.as_ptr().cast(), buf.len() as u32, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n, null_mut())
        };
        (ok != 0).then_some(n as usize)
    }

    fn bus_powered(&self) -> bool {
        // Node type, a hub descriptor of 71 bytes and the flag. Type 0 is a hub.
        let mut b = [0u8; 256];
        self.ask(IOCTL_USB_GET_NODE_INFORMATION, &mut b).is_some_and(|n| n > 75 && b[75] != 0)
    }
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

fn problem(status: u32) -> Option<&'static str> {
    Some(match status {
        2 => "Windows could not recognize the device on this port.",
        3 => "The device on this port failed.",
        4 => "The device drew too much current, and the port was switched off.",
        5 => "The port does not give enough power for this device.",
        6 => "The devices on this connection need more data rate than there is.",
        7 => "There are too many hubs in a row.",
        _ => return None,
    })
}

fn connection(h: &HubHandle, port: u32, out: &mut UsbPort) {
    let request = |len: usize| {
        let mut b = vec![0u8; len];
        b[..4].copy_from_slice(&port.to_le_bytes());
        b
    };
    // Number, device descriptor (18), configuration, speed, hub flag, address, pipe count, status,
    // and 11 bytes for each open pipe.
    let mut b = request(35 + 11 * 32);
    if h.ask(IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX, &mut b).is_some_and(|n| n >= 35) {
        out.speed = [Speed::Low, Speed::Full, Speed::High, Speed::Super].get(usize::from(b[23])).copied();
        let pipes = u32_at(&b, 27).min(32) as usize;
        out.inputs = (0..pipes)
            .map(|i| &b[35 + 11 * i..46 + 11 * i])
            .filter(|e| e[2] & 0x80 != 0)
            .map(|e| Endpoint { address: e[2], kind: e[3] & 3, interval: e[6] })
            .collect();
        out.problem = problem(u32_at(&b, 31)).map(str::to_owned);
    }
    // Number, length and the wish to hear about USB 3.
    let mut b = request(16);
    b[4] = 16;
    b[8] = 4;
    if h.ask(IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX_V2, &mut b).is_some() {
        out.port_usb3 = Some(b[8] & 4 != 0);
        if b[12] & 4 != 0 {
            out.speed = Some(Speed::SuperPlus);
        } else if b[12] & 1 != 0 {
            out.speed = Some(Speed::Super);
        }
    }
    // A USB 3 socket is two ports in one, and the driver names the other one.
    let mut b = request(1024);
    if h.ask(IOCTL_USB_GET_PORT_CONNECTOR_PROPERTIES, &mut b).is_some_and(|n| n >= 16) {
        out.type_c = Some(b[8] & 8 != 0);
        if u16::from_le_bytes([b[14], b[15]]) != 0 {
            out.port_usb3 = Some(true);
        }
    }
}

/// The current that a device asks for. This question goes to the device itself, so it is asked
/// only once per device.
fn current(h: &HubHandle, port: u32, device: &str, super_speed: bool) -> Option<u32> {
    type Known = HashMap<(String, bool), Option<u32>>;
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    // The same device can ask for more in a USB 3 port.
    let device = (device.to_owned(), super_speed);
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_or_insert_default();
    if let Some(v) = known.get(&device) {
        return *v;
    }
    let mut b = vec![0u8; 12 + 1024];
    b[..4].copy_from_slice(&port.to_le_bytes());
    b[6..8].copy_from_slice(&0x0200u16.to_le_bytes()); // first configuration descriptor
    b[10..12].copy_from_slice(&1024u16.to_le_bytes());
    let n = h.ask(IOCTL_USB_GET_DESCRIPTOR_FROM_NODE_CONNECTION, &mut b).unwrap_or(0);
    let ma = (n > 12).then(|| parse_configuration(&b[12..n], super_speed).1).flatten();
    known.insert(device, ma);
    ma
}

fn name(n: Node) -> Option<String> {
    n.text(&DEVPKEY_Device_BusReportedDeviceDesc)
        .or_else(|| n.text(&DEVPKEY_Device_FriendlyName))
        .or_else(|| n.text(&DEVPKEY_Device_DeviceDesc))
}

/// Finds the port behind a controller's device node. Bluetooth controllers have none.
pub fn of(instance_id: &str) -> Option<UsbPort> {
    let node = Node::locate(instance_id)?;
    let is_hub = |n: Node| {
        n.id().to_ascii_uppercase().starts_with("USB\\ROOT_HUB")
            || n.service().is_some_and(|s| s.to_ascii_uppercase().starts_with("USBHUB"))
    };
    let mut line = std::iter::once(node).chain(node.ancestors()).skip_while(|n| {
        // The first node directly below a hub is the whole device.
        !n.id().to_ascii_uppercase().starts_with("USB\\") || !n.parent().is_some_and(is_hub)
    });
    let device = line.next()?;
    let mut out = UsbPort { port: device.number(&DEVPKEY_Device_Address), ..Default::default() };
    for hub in line {
        if hub.id().to_ascii_uppercase().starts_with("USB\\ROOT_HUB") {
            // The bus only calls it "USB controller". The driver knows its real name.
            out.host = hub.parent().and_then(|h| h.text(&DEVPKEY_Device_FriendlyName).or_else(|| h.text(&DEVPKEY_Device_DeviceDesc)));
            break;
        }
        if is_hub(hub) {
            let bus_powered = HubHandle::open(hub).is_some_and(|h| h.bus_powered());
            out.hubs.push(Hub { name: name(hub).unwrap_or_else(|| "USB hub".into()), bus_powered });
        }
    }
    let hub = device.parent()?;
    out.location = out.port.map(|p| format!("{}#{p}", hub.id()));
    if !out.hubs.is_empty() {
        out.neighbours = hub.children().into_iter().filter(|n| *n != device).filter_map(name).collect();
    }
    if let (Some(h), Some(port)) = (HubHandle::open(hub), out.port) {
        connection(&h, port, &mut out);
        out.max_ma = current(&h, port, &device.id(), out.speed >= Some(Speed::Super));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Compares every USB device in this PC with the device tree of Windows.
    #[test]
    #[ignore = "depends on the devices in this PC"]
    fn every_device_has_a_port() {
        let mut seen = 0;
        for path in interfaces(&GUID_DEVINTERFACE_USB_DEVICE) {
            let id = interface_instance(&path).unwrap();
            let node = Node::locate(&id).unwrap();
            let Some(p) = of(&id) else { continue };
            let hubs = node.ancestors().filter(|n| n.service().is_some_and(|s| s.to_ascii_uppercase().starts_with("USBHUB"))).count();
            println!("{id}\n    {}, {:?}, {:?}, max {:?} mA, {:?} Hz, USB 3: {:?}, next to {:?}", p.place(), p.speed, p.hubs, p.max_ma, p.highest_rate(), p.port_usb3, p.neighbours);
            assert_eq!(p.port, node.number(&DEVPKEY_Device_Address), "{id}");
            // The root hub counts as a hub in the tree, but not for the user.
            assert_eq!(p.hubs.len() + 1, hubs, "{id}");
            assert!(p.speed.is_some() && p.host.is_some(), "{id}");
            seen += 1;
        }
        assert!(seen > 0);
    }
}
