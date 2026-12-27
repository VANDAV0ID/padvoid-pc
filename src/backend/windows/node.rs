//! Device-tree helpers on top of the Configuration Manager API.

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::Properties::*;
use windows_sys::Win32::Foundation::DEVPROPKEY;
use windows_sys::core::GUID;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn from_wide(w: &[u16]) -> String {
    let end = w.iter().position(|c| *c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end]).trim().to_owned()
}

fn split_list(w: &[u16]) -> Vec<String> {
    w.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

/// Paths of the present interfaces of one class.
pub fn interfaces(class: &GUID) -> Vec<String> {
    // The list can grow between the two calls, so try again if it did.
    for _ in 0..4 {
        let mut len = 0;
        // SAFETY: `len` outlives the call and a null device ID means "all devices".
        let r = unsafe {
            CM_Get_Device_Interface_List_SizeW(&mut len, class, null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT)
        };
        if r != CR_SUCCESS || len < 2 {
            return Vec::new();
        }
        let mut buf = vec![0u16; len as usize];
        // SAFETY: `buf` holds `len` UTF-16 units.
        let r = unsafe {
            CM_Get_Device_Interface_ListW(class, null(), buf.as_mut_ptr(), len, CM_GET_DEVICE_INTERFACE_LIST_PRESENT)
        };
        match r {
            CR_SUCCESS => return split_list(&buf),
            CR_BUFFER_SMALL => continue,
            _ => return Vec::new(),
        }
    }
    Vec::new()
}

type Changed = Box<dyn Fn() + Send + Sync>;

/// Windows calls this on one of its own threads, so it only passes the news on.
unsafe extern "system" fn on_change(_: HCMNOTIFICATION, context: *const c_void, action: CM_NOTIFY_ACTION, _: *const CM_NOTIFY_EVENT_DATA, _: u32) -> u32 {
    if matches!(action, CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL | CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL) {
        // SAFETY: `watch` passes a box that is never freed.
        let changed = unsafe { &*context.cast::<Changed>() };
        changed();
    }
    0
}

/// Calls `changed` whenever a device of any kind comes or goes, until the program ends.
pub fn watch(changed: Changed) {
    // SAFETY: all zeros is valid for this plain C structure.
    let mut filter: CM_NOTIFY_FILTER = unsafe { std::mem::zeroed() };
    filter.cbSize = size_of::<CM_NOTIFY_FILTER>() as u32;
    filter.Flags = CM_NOTIFY_FILTER_FLAG_ALL_INTERFACE_CLASSES;
    filter.FilterType = CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE;
    let context: &'static Changed = Box::leak(Box::new(changed));
    let mut handle = null_mut();
    // SAFETY: the filter outlives the call, and the context lives forever. Without the
    // notification, the regular check still finds every change.
    unsafe { CM_Register_Notification(&filter, std::ptr::from_ref(context).cast(), Some(on_change), &mut handle) };
}

/// The device instance ID that owns an interface path.
pub fn interface_instance(path: &str) -> Option<String> {
    let path = wide(path);
    let mut ty = 0;
    let mut buf = [0u16; 512];
    let mut size = size_of_val(&buf) as u32;
    // SAFETY: `size` is the byte size of `buf`, and all pointers outlive the call.
    let r = unsafe {
        CM_Get_Device_Interface_PropertyW(
            path.as_ptr(),
            &DEVPKEY_Device_InstanceId,
            &mut ty,
            buf.as_mut_ptr().cast(),
            &mut size,
            0,
        )
    };
    (r == CR_SUCCESS && ty == DEVPROP_TYPE_STRING).then(|| from_wide(&buf))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Node(u32);

impl Node {
    /// Finds a device that is currently in the device tree. Disabled devices are included.
    pub fn locate(instance_id: &str) -> Option<Node> {
        let id = wide(instance_id);
        let mut n = 0;
        // SAFETY: `id` is NUL-terminated and both pointers outlive the call.
        let r = unsafe { CM_Locate_DevNodeW(&mut n, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
        (r == CR_SUCCESS).then_some(Node(n))
    }

    pub fn id(self) -> String {
        let mut buf = [0u16; 512];
        // SAFETY: the length matches `buf`.
        unsafe { CM_Get_Device_IDW(self.0, buf.as_mut_ptr(), buf.len() as u32, 0) };
        from_wide(&buf)
    }

    pub fn parent(self) -> Option<Node> {
        let mut n = 0;
        // SAFETY: `n` outlives the call.
        (unsafe { CM_Get_Parent(&mut n, self.0, 0) } == CR_SUCCESS).then_some(Node(n))
    }

    /// Parent, grandparent and so on up to the root.
    pub fn ancestors(self) -> impl Iterator<Item = Node> {
        std::iter::successors(self.parent(), |n| n.parent())
    }

    pub fn children(self) -> Vec<Node> {
        self.descendants().into_iter().filter(|n| n.parent() == Some(self)).collect()
    }

    pub fn descendants(self) -> Vec<Node> {
        let mut out = Vec::new();
        let mut child = 0;
        // SAFETY: `child` and `next` outlive the calls.
        if unsafe { CM_Get_Child(&mut child, self.0, 0) } != CR_SUCCESS {
            return out;
        }
        loop {
            out.push(Node(child));
            out.extend(Node(child).descendants());
            let mut next = 0;
            if unsafe { CM_Get_Sibling(&mut next, child, 0) } != CR_SUCCESS {
                return out;
            }
            child = next;
        }
    }

    fn property(self, key: &DEVPROPKEY) -> Option<(DEVPROPTYPE, Vec<u16>)> {
        let mut ty = 0;
        let mut size = 0;
        // SAFETY: a null buffer with size 0 asks for the required size.
        unsafe { CM_Get_DevNode_PropertyW(self.0, key, &mut ty, null_mut(), &mut size, 0) };
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u16; (size as usize).div_ceil(2)];
        // SAFETY: `buf` holds at least `size` bytes.
        let r = unsafe { CM_Get_DevNode_PropertyW(self.0, key, &mut ty, buf.as_mut_ptr().cast(), &mut size, 0) };
        (r == CR_SUCCESS).then_some((ty, buf))
    }

    pub fn text(self, key: &DEVPROPKEY) -> Option<String> {
        let (ty, buf) = self.property(key)?;
        (ty == DEVPROP_TYPE_STRING).then(|| from_wide(&buf)).filter(|s| !s.is_empty())
    }

    pub fn list(self, key: &DEVPROPKEY) -> Vec<String> {
        match self.property(key) {
            Some((DEVPROP_TYPE_STRING_LIST, buf)) => split_list(&buf),
            _ => Vec::new(),
        }
    }

    pub fn number(self, key: &DEVPROPKEY) -> Option<u32> {
        let (ty, buf) = self.property(key)?;
        (ty == DEVPROP_TYPE_UINT32 && buf.len() >= 2).then(|| u32::from(buf[0]) | u32::from(buf[1]) << 16)
    }

    pub fn service(self) -> Option<String> {
        self.text(&DEVPKEY_Device_Service)
    }

    pub fn is_disabled(self) -> bool {
        let (mut status, mut problem) = (0, 0);
        // SAFETY: both pointers outlive the call.
        let r = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, self.0, 0) };
        r == CR_SUCCESS && status & DN_HAS_PROBLEM != 0 && problem == CM_PROB_DISABLED
    }

    /// True for nodes that are a game controller and nothing else.
    pub fn is_controller(self) -> bool {
        let service = self.service().unwrap_or_default().to_ascii_lowercase();
        if matches!(service.as_str(), "xusb21" | "xusb22" | "xboxgip" | "xinputhid") {
            return true;
        }
        self.list(&DEVPKEY_Device_HardwareIds)
            .iter()
            .chain(&self.list(&DEVPKEY_Device_CompatibleIds))
            .any(|id| {
                let id = id.to_ascii_uppercase();
                id == "HID_DEVICE_SYSTEM_GAME" || id == "HID_DEVICE_UP:0001_U:0005" || id == "HID_DEVICE_UP:0001_U:0004"
            })
    }

    /// Disabling this node would also take away a keyboard or a mouse.
    pub fn carries_keyboard_or_mouse(self) -> bool {
        std::iter::once(self)
            .chain(self.descendants())
            .filter_map(|n| n.text(&DEVPKEY_Device_Class))
            .any(|c| c.eq_ignore_ascii_case("Keyboard") || c.eq_ignore_ascii_case("Mouse"))
    }

    /// Needs administrator rights. Lasts until the device is enabled or Windows restarts.
    pub fn disable(self) -> u32 {
        // SAFETY: plain values only.
        unsafe { CM_Disable_DevNode(self.0, CM_DISABLE_UI_NOT_OK) }
    }

    /// Needs administrator rights.
    pub fn enable(self) -> u32 {
        // SAFETY: plain values only.
        unsafe { CM_Enable_DevNode(self.0, 0) }
    }
}

/// Every device in the tree, including disabled ones.
pub fn all_present() -> Vec<Node> {
    let mut len = 0;
    // SAFETY: a null filter with FILTER_PRESENT lists all present devices.
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut len, null(), CM_GETIDLIST_FILTER_PRESENT) } != CR_SUCCESS {
        return Vec::new();
    }
    let mut buf = vec![0u16; len as usize + 1024];
    // SAFETY: the length matches `buf`.
    let r = unsafe {
        CM_Get_Device_ID_ListW(null(), buf.as_mut_ptr(), buf.len() as u32, CM_GETIDLIST_FILTER_PRESENT)
    };
    if r != CR_SUCCESS {
        return Vec::new();
    }
    split_list(&buf).iter().filter_map(|id| Node::locate(id)).collect()
}

/// The Bluetooth address inside an ID such as `BTHENUM\{..}_VID&..\7&1&0&A1B2C3D4E5F6_C00000000`
/// or `BTHENUM\DEV_A1B2C3D4E5F6\..`.
pub fn bluetooth_address(id: &str) -> Option<u64> {
    let id = id.to_ascii_uppercase();
    if !id.starts_with("BTH") {
        return None;
    }
    id.split(['\\', '&', '_'])
        .filter(|p| p.len() == 12 && p.bytes().all(|b| b.is_ascii_hexdigit()))
        .find_map(|p| u64::from_str_radix(p, 16).ok().filter(|a| *a != 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_bluetooth_addresses() {
        let hid = r"BTHENUM\{00001124-0000-1000-8000-00805F9B34FB}_VID&0002054C_PID&0CE6\7&1A2B3C4D&0&A1B2C3D4E5F6_C00000000";
        assert_eq!(bluetooth_address(hid), Some(0xA1B2_C3D4_E5F6));
        assert_eq!(bluetooth_address(r"BTHENUM\DEV_A1B2C3D4E5F6\7&1&0&BLUETOOTHDEVICE_A1B2C3D4E5F6"), Some(0xA1B2_C3D4_E5F6));
        let le = r"BTHLEDEVICE\{00001812-0000-1000-8000-00805F9B34FB}_DEV_VID&02045E_PID&0B13_REV&0509_A1B2C3D4E5F6\8&1&0&001B";
        assert_eq!(bluetooth_address(le), Some(0xA1B2_C3D4_E5F6));
        assert_eq!(bluetooth_address(r"USB\VID_054C&PID_0CE6\A1B2C3D4E5F6"), None);
        assert_eq!(bluetooth_address(r"BTH\MS_BTHBRB\6&1&1&1"), None);
    }
}
