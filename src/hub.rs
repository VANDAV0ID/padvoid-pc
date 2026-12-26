//! Shared state between the device threads and the UI, and the thread that keeps it current.

use crate::backend::Backend;
use crate::metrics::Live;
use crate::model::{AdapterDevice, DeviceInfo, DisabledDevice, OfflineDevice};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub struct Device {
    pub info: DeviceInfo,
    live: Mutex<Live>,
    stop: AtomicBool,
    ended: AtomicBool,
}

impl Device {
    pub fn new(info: DeviceInfo) -> Arc<Self> {
        Arc::new(Self {
            info,
            live: Mutex::new(Live::default()),
            stop: AtomicBool::new(false),
            ended: AtomicBool::new(false),
        })
    }

    pub fn live(&self) -> MutexGuard<'_, Live> {
        lock(&self.live)
    }

    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Called by a reader thread when it can no longer read the device.
    pub fn mark_ended(&self) {
        self.ended.store(true, Ordering::Relaxed);
    }
}

#[derive(Default, Clone)]
pub struct Snapshot {
    pub devices: Vec<Arc<Device>>,
    /// Paired Bluetooth controllers that are switched off or out of range.
    pub offline: Vec<OfflineDevice>,
    pub disabled: Vec<DisabledDevice>,
    /// GameCube adapters that PadVoid can read when asked to.
    pub adapters: Vec<AdapterDevice>,
    pub ready: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeKind {
    Info,
    Error,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub text: String,
    pub kind: NoticeKind,
    pub at: Instant,
}

#[derive(Default)]
pub struct Hub {
    snapshot: Mutex<Snapshot>,
    notice: Mutex<Option<Notice>>,
    rescan: Mutex<bool>,
    wake: Condvar,
    /// When which controller vanished.
    lost: Mutex<Vec<(String, Instant)>>,
}

/// Lost connections older than this say nothing about the cable any more.
const REMEMBER: Duration = Duration::from_secs(600);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Hub {
    pub fn snapshot(&self) -> Snapshot {
        lock(&self.snapshot).clone()
    }

    pub fn notify(&self, kind: NoticeKind, text: impl Into<String>) {
        *lock(&self.notice) = Some(Notice { text: text.into(), kind, at: Instant::now() });
    }

    pub fn report(&self, result: Result<String, String>) {
        match result {
            Ok(t) => self.notify(NoticeKind::Info, t),
            Err(t) => self.notify(NoticeKind::Error, t),
        }
    }

    pub fn notice(&self) -> Option<Notice> {
        lock(&self.notice).clone()
    }

    pub fn dismiss_notice(&self) {
        *lock(&self.notice) = None;
    }

    /// How often this controller vanished during the last ten minutes.
    pub fn times_lost(&self, key: &str) -> usize {
        lock(&self.lost).iter().filter(|l| l.0 == key && l.1.elapsed() < REMEMBER).count()
    }

    /// A connection that the user ended says nothing about the cable.
    pub fn forget_losses(&self, key: &str) {
        lock(&self.lost).retain(|l| l.0 != key);
    }

    pub fn request_rescan(&self) {
        *lock(&self.rescan) = true;
        self.wake.notify_all();
    }

    fn wait_for_rescan(&self, timeout: Duration) -> bool {
        let guard = lock(&self.rescan);
        let (mut flag, _) = self
            .wake
            .wait_timeout_while(guard, timeout, |f| !*f)
            .unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *flag)
    }
}

/// Keeps the device list current for as long as the process runs.
pub fn spawn_manager(hub: Arc<Hub>, backend: Arc<dyn Backend>) {
    std::thread::Builder::new()
        .name("device-manager".into())
        .spawn(move || {
            let mut last = None;
            let mut forced = true;
            loop {
                let fingerprint = backend.fingerprint();
                let reader_ended =
                    hub.snapshot().devices.iter().any(|d| d.ended.load(Ordering::Relaxed));
                if forced || reader_ended || last != Some(fingerprint) {
                    last = Some(fingerprint);
                    refresh(&hub, backend.as_ref());
                }
                forced = hub.wait_for_rescan(Duration::from_millis(500));
            }
        })
        .expect("start device manager thread");
}

/// Scans once and starts or stops readers so that they match what is connected.
pub fn refresh(hub: &Hub, backend: &dyn Backend) {
    let scan = backend.scan();
    let mut old: HashMap<String, Arc<Device>> =
        hub.snapshot().devices.into_iter().map(|d| (d.info.key.clone(), d)).collect();
    let mut devices = Vec::with_capacity(scan.devices.len());
    for info in scan.devices {
        match old.remove(&info.key) {
            Some(d) if !d.ended.load(Ordering::Relaxed) && d.info == info => devices.push(d),
            previous => {
                if let Some(p) = previous {
                    p.stop.store(true, Ordering::Relaxed);
                }
                let d = Device::new(info);
                if let Err(e) = backend.open(d.clone()) {
                    d.live().error = Some(e);
                }
                devices.push(d);
            }
        }
    }
    let now = Instant::now();
    let mut lost = lock(&hub.lost);
    lost.retain(|l| now.saturating_duration_since(l.1) < REMEMBER);
    for gone in old.into_values() {
        gone.stop.store(true, Ordering::Relaxed);
        lost.push((gone.info.key.clone(), now));
    }
    drop(lost);
    *lock(&hub.snapshot) =
        Snapshot { devices, offline: scan.offline, disabled: scan.disabled, adapters: scan.adapters, ready: true };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Scan;
    use crate::backend::demo::demo_devices;
    use std::sync::atomic::AtomicUsize;

    struct Fake {
        scan: Mutex<Vec<DeviceInfo>>,
        opened: AtomicUsize,
    }

    impl Backend for Fake {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn fingerprint(&self) -> u64 {
            0
        }
        fn scan(&self) -> Scan {
            Scan { devices: lock(&self.scan).clone(), ..Default::default() }
        }
        fn open(&self, _: Arc<Device>) -> Result<(), String> {
            self.opened.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }
    }

    #[test]
    fn readers_follow_the_device_list() {
        let all = demo_devices();
        let hub = Hub::default();
        let fake = Fake { scan: Mutex::new(all.clone()), opened: AtomicUsize::new(0) };
        refresh(&hub, &fake);
        refresh(&hub, &fake);
        assert_eq!(fake.opened.load(Ordering::Relaxed), all.len(), "unchanged devices are kept");

        let first = hub.snapshot().devices[0].clone();
        *lock(&fake.scan) = all[1..].to_vec();
        refresh(&hub, &fake);
        assert!(first.stopping(), "removed devices are stopped");
        assert_eq!(hub.snapshot().devices.len(), all.len() - 1);
        assert_eq!((hub.times_lost(&all[0].key), hub.times_lost(&all[1].key)), (1, 0));
        hub.forget_losses(&all[0].key);
        assert_eq!(hub.times_lost(&all[0].key), 0);

        hub.snapshot().devices[0].mark_ended();
        refresh(&hub, &fake);
        assert_eq!(fake.opened.load(Ordering::Relaxed), all.len() + 1, "ended readers restart");
    }
}
