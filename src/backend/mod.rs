//! The operating-system boundary. A new platform needs one implementation of [`Backend`].

use crate::hub::Device;
use crate::model::{AdapterDevice, DeviceInfo, DisabledDevice, DisconnectMethod, OfflineDevice};
use crate::usb::UsbPort;
use std::sync::Arc;
use std::time::Duration;

pub mod demo;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod windows;

#[derive(Default)]
pub struct Scan {
    pub devices: Vec<DeviceInfo>,
    pub offline: Vec<OfflineDevice>,
    pub disabled: Vec<DisabledDevice>,
    pub adapters: Vec<AdapterDevice>,
}

fn unsupported<T>() -> Result<T, String> {
    Err("This platform backend does not support that yet.".into())
}

/// Everything the app needs from the operating system.
///
/// Only the first four methods are required. Actions run on a worker thread, so they may block.
/// They return a sentence for the user in both the success and the failure case.
pub trait Backend: Send + Sync {
    fn name(&self) -> &'static str;

    /// A cheap value that changes whenever a full [`Backend::scan`] would find something new.
    fn fingerprint(&self) -> u64;

    fn scan(&self) -> Scan;

    /// Starts a thread that feeds [`crate::metrics::Live::apply`] until [`Device::stopping`]
    /// is true, and calls [`Device::mark_ended`] if the device goes away first.
    fn open(&self, device: Arc<Device>) -> Result<(), String>;

    fn disconnect(&self, _device: &Device, _method: DisconnectMethod) -> Result<String, String> {
        unsupported()
    }

    fn enable(&self, _device: &DisabledDevice) -> Result<String, String> {
        unsupported()
    }

    /// Sets the strong and the weak motor to a strength from 0 to 1. It lasts until the next call,
    /// but some controllers stop on their own after a few seconds.
    fn set_motors(&self, _device: &Device, _strength: [f32; 2]) -> Result<(), String> {
        unsupported()
    }

    /// Runs the strong motor and then the weak one, each briefly.
    fn rumble(&self, device: &Device, strength: [f32; 2]) -> Result<String, String> {
        if strength == [0.0; 2] {
            return Err("Both motors are set to 0%.".into());
        }
        for (s, ms) in [([strength[0], 0.0], 350), ([0.0; 2], 120), ([0.0, strength[1]], 350)] {
            self.set_motors(device, s)?;
            std::thread::sleep(Duration::from_millis(ms));
        }
        self.set_motors(device, [0.0; 2])?;
        Ok(format!("Vibration sent: left motor at {:.0}%, then right motor at {:.0}%.", strength[0] * 100.0, strength[1] * 100.0))
    }

    /// The USB port behind a controller, or `None` for wireless ones and if nothing is known.
    fn usb_port(&self, _info: &DeviceInfo) -> Option<UsbPort> {
        None
    }

    /// Starts or stops reading a GameCube adapter.
    fn use_adapter(&self, _id: &str, _on: bool) -> Result<String, String> {
        unsupported()
    }

    /// Switches a Bluetooth PlayStation controller from basic to full reports.
    fn enable_full_reports(&self, _device: &Device) -> Result<String, String> {
        unsupported()
    }
}

/// The backend for the platform this was compiled for.
pub fn native() -> Arc<dyn Backend> {
    #[cfg(windows)]
    return Arc::new(windows::WindowsBackend);
    #[cfg(target_os = "linux")]
    return Arc::new(linux::LinuxBackend);
    #[cfg(not(any(windows, target_os = "linux")))]
    return Arc::new(demo::DemoBackend);
}
