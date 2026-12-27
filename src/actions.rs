//! Actions that buttons, global hotkeys and controller combinations share.

use crate::backend::Backend;
use crate::hotkeys::PadCombos;
use crate::hub::{Device, Hub, NoticeKind};
use crate::layouts::Pad;
use crate::model::{DisconnectMethod, Link};
use crate::settings::Shared;
use crate::smash::Scale;
use crate::usb::UsbPort;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Shows or hides the main window. With `true` it only shows it.
type WindowToggle = Box<dyn Fn(bool) + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Action {
    ShowWindow,
    ToggleViewer,
    ToggleKeyViewer,
    NextController,
    ResetReadings,
    Vibrate,
    RecenterGyro,
    Disconnect,
    DisconnectWireless,
}

impl Action {
    pub const ALL: [Action; 9] = [
        Action::ShowWindow,
        Action::ToggleViewer,
        Action::ToggleKeyViewer,
        Action::NextController,
        Action::ResetReadings,
        Action::Vibrate,
        Action::RecenterGyro,
        Action::Disconnect,
        Action::DisconnectWireless,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::ShowWindow => "Show or hide PadVoid",
            Action::ToggleViewer => "Open or close the input viewer",
            Action::ToggleKeyViewer => "Open or close the KBM viewer",
            Action::NextController => "Select the next controller",
            Action::ResetReadings => "Reset readings",
            Action::Vibrate => "Vibrate",
            Action::RecenterGyro => "Recenter gyroscope",
            Action::Disconnect => "Disconnect the selected controller",
            Action::DisconnectWireless => "Disconnect all wireless controllers",
        }
    }
}

/// The windows for OBS. Each is a program run of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viewer {
    Controller,
    Keys,
}

impl Viewer {
    pub const ALL: [Self; 2] = [Self::Controller, Self::Keys];

    /// The argument that opens it.
    pub fn argument(self) -> &'static str {
        match self {
            Self::Controller => "--viewer",
            Self::Keys => "--kbm-viewer",
        }
    }
}

type Hook = Box<dyn Fn() + Send + Sync>;

/// Motors that run while the user holds a button.
struct Buzz {
    device: Arc<Device>,
    strength: [f32; 2],
    until: Instant,
}

/// Carries out actions from any thread.
pub struct Commander {
    pub hub: Arc<Hub>,
    pub backend: Arc<dyn Backend>,
    pub settings: Shared,
    demo: bool,
    selected: Mutex<Option<String>>,
    /// A USB controller whose switch-off still needs the user's confirmation.
    confirm: Mutex<Option<Arc<Device>>>,
    vibrated: Mutex<HashSet<String>>,
    busy: AtomicUsize,
    resets: AtomicU64,
    viewers: Mutex<[Option<Child>; 2]>,
    repaint: Mutex<Option<Hook>>,
    toggle_window: Mutex<Option<WindowToggle>>,
    buzz: Mutex<Option<Buzz>>,
    ports: Mutex<HashMap<String, PortReading>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Commander {
    pub fn new(hub: Arc<Hub>, backend: Arc<dyn Backend>, settings: Shared, demo: bool) -> Arc<Self> {
        Arc::new(Self {
            hub,
            backend,
            settings,
            demo,
            selected: Mutex::default(),
            confirm: Mutex::default(),
            vibrated: Mutex::default(),
            busy: AtomicUsize::new(0),
            resets: AtomicU64::new(0),
            viewers: Mutex::default(),
            repaint: Mutex::default(),
            toggle_window: Mutex::default(),
            buzz: Mutex::default(),
            ports: Mutex::default(),
        })
    }

    /// `toggle` gets `true` when the window must become visible in any case.
    pub fn connect_window(&self, repaint: Hook, toggle: WindowToggle) {
        *lock(&self.repaint) = Some(repaint);
        *lock(&self.toggle_window) = Some(toggle);
    }

    fn repaint(&self) {
        if let Some(f) = &*lock(&self.repaint) {
            f();
        }
    }

    fn show_window(&self, always: bool) {
        if let Some(f) = &*lock(&self.toggle_window) {
            f(always);
        }
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst) > 0
    }

    /// Changes whenever readings are reset, so that the window clears its own test results too.
    pub fn resets(&self) -> u64 {
        self.resets.load(Ordering::SeqCst)
    }

    pub fn selected_key(&self) -> Option<String> {
        lock(&self.selected).clone()
    }

    pub fn select(&self, key: Option<String>) {
        let mut s = lock(&self.selected);
        if *s != key {
            s.clone_from(&key);
            drop(s);
            self.tell_viewer(key.as_deref());
        }
    }

    /// The selected controller, or the first one.
    pub fn selected(&self) -> Option<Arc<Device>> {
        let devices = self.hub.snapshot().devices;
        let key = self.selected_key();
        devices.iter().find(|d| Some(&d.info.key) == key.as_ref()).or(devices.first()).cloned()
    }

    pub fn has_vibrated(&self, key: &str) -> bool {
        lock(&self.vibrated).contains(key)
    }

    /// Keeps the motors running for a moment. Call it again and again for as long as they should run.
    pub fn buzz(&self, device: &Arc<Device>, strength: [f32; 2]) {
        lock(&self.vibrated).insert(device.info.key.clone());
        let until = Instant::now() + Duration::from_millis(250);
        *lock(&self.buzz) = Some(Buzz { device: device.clone(), strength, until });
    }

    /// What is known about the USB port of a controller. The outer `None` means "not looked up yet".
    pub fn usb_port(&self, key: &str) -> Option<Option<UsbPort>> {
        lock(&self.ports).get(key).map(|r| r.port.clone())
    }

    pub fn pending_confirmation(&self) -> Option<Arc<Device>> {
        lock(&self.confirm).clone()
    }

    pub fn answer_confirmation(self: &Arc<Self>, yes: bool) {
        let device = lock(&self.confirm).take();
        if let Some(d) = device.filter(|_| yes) {
            self.disconnect(d, DisconnectMethod::Disable);
        }
    }

    fn disconnect(self: &Arc<Self>, d: Arc<Device>, how: DisconnectMethod) {
        let me = self.clone();
        self.work(move |b| {
            let r = b.disconnect(&d, how);
            me.hub.request_rescan();
            std::thread::sleep(Duration::from_millis(700));
            // Ending the connection on purpose is no sign of a loose cable.
            me.hub.forget_losses(&d.info.key);
            r
        });
    }

    /// Runs a device action in the background, then shows its result and rescans.
    pub fn work(self: &Arc<Self>, f: impl FnOnce(&dyn Backend) -> Result<String, String> + Send + 'static) {
        let me = self.clone();
        me.busy.fetch_add(1, Ordering::SeqCst);
        std::thread::spawn(move || {
            me.hub.report(f(me.backend.as_ref()));
            me.hub.request_rescan();
            me.busy.fetch_sub(1, Ordering::SeqCst);
            me.repaint();
        });
    }

    pub fn wireless(&self) -> Vec<Arc<Device>> {
        let mut v = self.hub.snapshot().devices;
        v.retain(|d| d.info.disconnect.first().is_some_and(|m| *m != DisconnectMethod::Disable));
        v
    }

    /// Carries out an action. `device` is the controller that asked for it, if any did.
    pub fn run(self: &Arc<Self>, action: Action, device: Option<Arc<Device>>) {
        let target = device.or_else(|| self.selected());
        let missing = || self.hub.notify(NoticeKind::Info, "No controller is connected.");
        match action {
            Action::ShowWindow => self.show_window(false),
            Action::ToggleViewer | Action::ToggleKeyViewer => {
                let which = if action == Action::ToggleViewer { Viewer::Controller } else { Viewer::Keys };
                if let Err(e) = self.toggle_viewer(which) {
                    self.hub.notify(NoticeKind::Error, e);
                }
            }
            Action::NextController => {
                let devices = self.hub.snapshot().devices;
                let now = target.and_then(|t| devices.iter().position(|d| d.info.key == t.info.key));
                if let Some(d) = now.and_then(|i| devices.get((i + 1) % devices.len())) {
                    self.select(Some(d.info.key.clone()));
                }
            }
            Action::ResetReadings => {
                if let Some(d) = target {
                    d.live().reset_stats();
                    lock(&self.vibrated).remove(&d.info.key);
                    self.resets.fetch_add(1, Ordering::SeqCst);
                }
            }
            Action::RecenterGyro => {
                if let Some(d) = target {
                    d.live().gyro.recenter();
                }
            }
            _ if self.is_busy() => {}
            Action::Vibrate => match target {
                Some(d) if d.info.can_rumble => {
                    lock(&self.vibrated).insert(d.info.key.clone());
                    let strength = self.settings.read(|s| s.function.vibration);
                    self.work(move |b| b.rumble(&d, strength));
                }
                Some(d) => self.hub.notify(NoticeKind::Info, format!("{} has no vibration that can be tested here.", d.info.name)),
                None => missing(),
            },
            Action::Disconnect => match target {
                Some(d) => match d.info.disconnect.first() {
                    Some(DisconnectMethod::Disable) => {
                        *lock(&self.confirm) = Some(d);
                        self.show_window(true);
                    }
                    Some(&m) => self.disconnect(d, m),
                    None => self.hub.notify(NoticeKind::Info, "Unplug the cable to disconnect this controller."),
                },
                None => missing(),
            },
            Action::DisconnectWireless => {
                let all = self.wireless();
                if all.is_empty() {
                    self.hub.notify(NoticeKind::Info, "No wireless controller is connected.");
                } else {
                    self.work(move |b| disconnect_all(b, &all));
                }
            }
        }
        self.repaint();
    }

    pub fn viewer_open(&self, which: Viewer) -> bool {
        let v = &mut lock(&self.viewers)[which as usize];
        let open = v.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)));
        if !open {
            *v = None;
        }
        open
    }

    /// A viewer is a separate program run, so nothing in this window can disturb a recording.
    fn toggle_viewer(&self, which: Viewer) -> Result<(), String> {
        if self.viewer_open(which) {
            self.close_viewer(which);
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| format!("The viewer could not be started: {e}"))?;
        let mut cmd = Command::new(exe);
        cmd.arg(which.argument()).stdin(Stdio::piped());
        if self.demo {
            cmd.arg("--demo");
        }
        let child = cmd.spawn().map_err(|e| format!("The viewer could not be started: {e}"))?;
        lock(&self.viewers)[which as usize] = Some(child);
        self.tell_viewer(self.selected().map(|d| d.info.key.clone()).as_deref());
        Ok(())
    }

    fn close_viewer(&self, which: Viewer) {
        let child = lock(&self.viewers)[which as usize].take();
        if let Some(mut c) = child {
            if let Some(pipe) = &mut c.stdin {
                let _ = pipe.write_all(b"close\n").and_then(|()| pipe.flush());
            }
            std::thread::spawn(move || c.wait());
        }
    }

    pub fn close_viewers(&self) {
        Viewer::ALL.into_iter().for_each(|v| self.close_viewer(v));
    }

    /// Only the viewer for controllers follows the selection.
    fn tell_viewer(&self, key: Option<&str>) {
        if let (Some(c), Some(k)) = (&mut lock(&self.viewers)[Viewer::Controller as usize], key)
            && let Some(pipe) = &mut c.stdin
        {
            // A closed viewer is noticed the next time its state is asked for.
            let _ = writeln!(pipe, "select {k}").and_then(|()| pipe.flush());
        }
    }
}

fn disconnect_all(b: &dyn Backend, all: &[Arc<Device>]) -> Result<String, String> {
    let failed: Vec<String> = all
        .iter()
        .filter_map(|d| b.disconnect(d, d.info.disconnect[0]).err().map(|e| format!("{}: {e}", d.info.name)))
        .collect();
    if failed.is_empty() {
        Ok(format!("{} wireless {} disconnected.", all.len(), if all.len() == 1 { "controller" } else { "controllers" }))
    } else {
        Err(failed.join(" "))
    }
}

/// Applies the settings to new controllers and listens for combinations, even while the window is
/// minimized or another program is in front.
pub fn spawn_service(c: Arc<Commander>) {
    std::thread::Builder::new()
        .name("service".into())
        .spawn(move || {
            let mut combos = HashMap::new();
            loop {
                serve(&c, &mut combos, Instant::now());
                std::thread::sleep(Duration::from_millis(20));
            }
        })
        .expect("start service thread");
}

/// Keeps the motors going while a button is held, and stops them when it is not any more, even if
/// the window freezes or is minimized in between.
pub fn spawn_motors(c: Arc<Commander>) {
    let run = move || {
        let mut last: Option<(Arc<Device>, [f32; 2], Instant)> = None;
        loop {
            std::thread::sleep(Duration::from_millis(15));
            let now = Instant::now();
            let want = {
                let mut b = lock(&c.buzz);
                if b.as_ref().is_some_and(|b| b.until < now) {
                    *b = None;
                }
                b.as_ref().map(|b| (b.device.clone(), b.strength))
            };
            let result = match (want, &last) {
                (None, None) => continue,
                (None, Some((d, ..))) => {
                    let r = c.backend.set_motors(d, [0.0; 2]);
                    last = None;
                    r
                }
                // Repeating keeps controllers going that stop on their own.
                (Some((d, s)), Some((e, t, at))) if Arc::ptr_eq(&d, e) && s == *t && now.duration_since(*at) < Duration::from_millis(400) => continue,
                (Some((d, s)), _) => {
                    let r = c.backend.set_motors(&d, s);
                    last = Some((d, s, now));
                    r
                }
            };
            if let Err(e) = result {
                c.hub.notify(NoticeKind::Error, e);
                *lock(&c.buzz) = None;
                last = None;
            }
        }
    };
    std::thread::Builder::new().name("motors".into()).spawn(run).expect("start motor thread");
}

struct PortReading {
    /// A controller that was plugged in again is a new device, even if it has the same key.
    device: Arc<Device>,
    port: Option<UsbPort>,
    at: Instant,
}

impl PortReading {
    /// Neighbours on a hub can change at any time. A problem is often over in a moment, because
    /// Windows is still setting up the port.
    fn is_old(&self, d: &Arc<Device>) -> bool {
        let unsettled = match &self.port {
            Some(p) => p.problem.is_some(),
            None => d.info.link == Link::Usb,
        };
        !Arc::ptr_eq(&self.device, d) || self.at.elapsed() >= Duration::from_millis(if unsettled { 300 } else { 2000 })
    }
}

/// Reads the ports that need it. `homes` remembers where each controller was last, by its key.
fn read_ports(c: &Commander, homes: &mut HashMap<String, (String, String)>) {
    let devices = c.hub.snapshot().devices;
    lock(&c.ports).retain(|k, _| devices.iter().any(|d| d.info.key == *k));
    for d in &devices {
        let (key, model) = (&d.info.key, d.info.model_key());
        if lock(&c.ports).get(key).is_some_and(|r| !r.is_old(d)) {
            continue;
        }
        let port = c.backend.usb_port(&d.info);
        if let Some(place) = port.as_ref().and_then(|p| p.location.clone()) {
            // In another port now. Without a serial number, Windows then also gives it a new key.
            // What happened in the old port says nothing about this one.
            homes.retain(|k, (m, l)| {
                let moved = *l != place && (k == key || *m == model && !devices.iter().any(|d| d.info.key == *k));
                if moved {
                    c.hub.forget_losses(k);
                }
                !moved
            });
            homes.insert(key.clone(), (model, place));
        }
        let changed = lock(&c.ports)
            .insert(key.clone(), PortReading { device: d.clone(), port: port.clone(), at: Instant::now() })
            .is_none_or(|r| r.port != port);
        if changed {
            c.repaint();
        }
    }
}

/// Looks up the USB port of every controller, right away after it was plugged in or moved.
pub fn spawn_port_watch(c: Arc<Commander>) {
    let run = move || {
        let mut homes = HashMap::new();
        loop {
            read_ports(&c, &mut homes);
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    std::thread::Builder::new().name("usb-ports".into()).spawn(run).expect("start port thread");
}

fn serve(c: &Arc<Commander>, combos: &mut HashMap<String, PadCombos>, now: Instant) {
    let (window, drift, hotkeys) =
        c.settings.read(|s| (s.function.rate_window_s, s.function.correct_gyro_drift, s.hotkeys.clone()));
    let (smash, pads) = c.settings.read(|s| (s.smash.clone(), s.pads.clone()));
    let devices = c.hub.snapshot().devices;
    combos.retain(|k, _| devices.iter().any(|d| d.info.key == *k));
    for d in &devices {
        let buttons = {
            let mut l = d.live();
            l.rate.window_s = window;
            l.gyro.correct_drift = drift;
            let pad = Pad::of(&d.info, pads.get(&d.info.model_key()));
            l.smash.scale = Scale::of(&d.info, smash.scale);
            l.smash.game = smash.game;
            (l.smash.jump, l.smash.dodge) = (pad.mask(&smash.jump), pad.mask(&smash.dodge));
            l.tick(now);
            l.state.buttons
        };
        let masks = hotkeys
            .bindings
            .iter()
            .filter(|_| hotkeys.enabled)
            .map(|(a, b)| (*a, b.pad.iter().fold(0u128, |m, b| m | 1 << (*b).min(127))));
        let hold = Duration::from_secs_f32(hotkeys.hold_s);
        for a in combos.entry(d.info.key.clone()).or_default().update(now, buttons, masks, hold) {
            c.run(a, Some(d.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::demo::DemoBackend;
    use crate::hotkeys::Binding;
    use crate::hub::refresh;
    use crate::model::{DeviceInfo, PadState};

    fn commander() -> Arc<Commander> {
        let hub = Arc::new(Hub::default());
        refresh(&hub, &DemoBackend);
        Commander::new(hub, Arc::new(DemoBackend), Shared::default(), true)
    }

    #[test]
    fn next_controller_goes_around() {
        let c = commander();
        let keys: Vec<String> = c.hub.snapshot().devices.iter().map(|d| d.info.key.clone()).collect();
        assert_eq!(c.selected().unwrap().info.key, keys[0]);
        for want in keys.iter().skip(1).chain(&keys[..1]) {
            c.run(Action::NextController, None);
            assert_eq!(c.selected_key().as_ref(), Some(want));
        }
    }

    /// A PC with one controller that can be moved between ports.
    struct Moving(Mutex<(DeviceInfo, Option<UsbPort>)>);

    impl Moving {
        fn plug(&self, key: &str, port: &str, problem: Option<&str>) {
            let mut s = lock(&self.0);
            s.0.key = key.into();
            s.1 = Some(UsbPort { location: Some(port.into()), problem: problem.map(Into::into), ..Default::default() });
        }
    }

    impl Backend for Moving {
        fn name(&self) -> &'static str {
            "moving"
        }
        fn fingerprint(&self) -> u64 {
            0
        }
        fn scan(&self) -> crate::backend::Scan {
            let s = lock(&self.0);
            crate::backend::Scan { devices: s.1.iter().map(|_| s.0.clone()).collect(), ..Default::default() }
        }
        fn open(&self, _: Arc<Device>) -> Result<(), String> {
            Ok(())
        }
        fn usb_port(&self, _: &DeviceInfo) -> Option<UsbPort> {
            lock(&self.0).1.clone()
        }
    }

    /// With and without a serial number: Windows keeps the key of a controller only if it has one.
    #[test]
    fn a_new_port_clears_the_old_warnings_at_once() {
        for keys in [["pad", "pad"], ["pad at 1", "pad at 2"]] {
            let info = DeviceInfo { link: Link::Usb, ..crate::backend::demo::demo_devices().remove(0) };
            let (hub, b) = (Arc::new(Hub::default()), Arc::new(Moving(Mutex::new((info, None)))));
            let c = Commander::new(hub.clone(), b.clone(), Shared::default(), true);
            let mut homes = HashMap::new();
            let mut step = |key: &str, port: &str, problem: Option<&str>| {
                lock(&b.0).1 = None;
                refresh(&hub, b.as_ref());
                read_ports(&c, &mut homes);
                assert!(c.usb_port(key).is_none(), "nothing old is shown while it is unplugged");
                b.plug(key, port, problem);
                refresh(&hub, b.as_ref());
                read_ports(&c, &mut homes);
                let p = c.usb_port(key).unwrap().unwrap();
                assert_eq!((p.location.as_deref(), p.problem.as_deref()), (Some(port), problem));
                hub.times_lost(key)
            };
            assert_eq!(step(keys[0], "1", None), 0);
            assert_eq!(step(keys[0], "1", None), 1);
            assert_eq!(step(keys[0], "1", Some("Not enough power.")), 2, "a loose cable in the same port still counts");
            assert_eq!(step(keys[1], "2", None), 0, "another port starts from zero, without the old problem");
            assert_eq!(step(keys[0], "1", None), 0, "and so does the first one after coming back");
        }
    }

    #[test]
    fn a_problem_is_checked_again_quickly() {
        let info = DeviceInfo { link: Link::Usb, ..crate::backend::demo::demo_devices().remove(0) };
        let (hub, b) = (Arc::new(Hub::default()), Arc::new(Moving(Mutex::new((info, None)))));
        b.plug("pad", "1", Some("Windows could not set up the device."));
        refresh(&hub, b.as_ref());
        let c = Commander::new(hub, b.clone(), Shared::default(), true);
        spawn_port_watch(c.clone());
        let wait = |want: Option<&str>| {
            let start = Instant::now();
            while c.usb_port("pad").flatten().is_none_or(|p| p.problem.as_deref() != want) {
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(5));
            }
            start.elapsed()
        };
        wait(Some("Windows could not set up the device."));
        b.plug("pad", "1", None);
        assert!(wait(None) < Duration::from_millis(1000));
    }

    #[test]
    fn held_motors_stop_on_their_own() {
        struct Motors(Mutex<Vec<[f32; 2]>>);
        impl Backend for Motors {
            fn name(&self) -> &'static str {
                "motors"
            }
            fn fingerprint(&self) -> u64 {
                0
            }
            fn scan(&self) -> crate::backend::Scan {
                DemoBackend.scan()
            }
            fn open(&self, _: Arc<Device>) -> Result<(), String> {
                Ok(())
            }
            fn set_motors(&self, _: &Device, s: [f32; 2]) -> Result<(), String> {
                lock(&self.0).push(s);
                Ok(())
            }
        }
        let (hub, b) = (Arc::new(Hub::default()), Arc::new(Motors(Mutex::default())));
        refresh(&hub, b.as_ref());
        let c = Commander::new(hub, b.clone(), Shared::default(), true);
        spawn_motors(c.clone());
        let d = c.hub.snapshot().devices[1].clone();
        c.buzz(&d, [0.5, 0.0]);
        std::thread::sleep(Duration::from_millis(80));
        c.buzz(&d, [0.8, 0.0]);
        std::thread::sleep(Duration::from_millis(900));
        let seen = lock(&b.0).clone();
        assert_eq!((seen[0], *seen.last().unwrap()), ([0.5, 0.0], [0.0; 2]));
        assert!(seen.contains(&[0.8, 0.0]) && seen.len() <= 4, "{seen:?}");
        assert!(c.has_vibrated(&d.info.key));
    }

    #[test]
    fn usb_controllers_are_never_switched_off_without_an_answer() {
        let c = commander();
        let usb = c.hub.snapshot().devices[1].clone();
        c.run(Action::Disconnect, Some(usb.clone()));
        assert_eq!(c.pending_confirmation().unwrap().info.key, usb.info.key);
        assert!(!c.is_busy());
        c.answer_confirmation(false);
        assert!(c.pending_confirmation().is_none() && !c.is_busy());
    }

    #[test]
    fn a_reset_reaches_only_the_controller_that_asked() {
        let c = commander();
        let d = c.hub.snapshot().devices;
        for x in &d {
            x.live().trigger_max = [1.0; 2];
            x.live().state = PadState::default();
        }
        c.run(Action::ResetReadings, Some(d[2].clone()));
        assert_eq!(c.resets(), 1);
        assert!(d[0].live().trigger_max[0] == 1.0);
    }

    #[test]
    fn a_combination_on_the_controller_runs_its_action() {
        let c = commander();
        let mut s = c.settings.get();
        s.hotkeys.bindings.insert(Action::ResetReadings, Binding { keys: None, pad: vec![4, 5] });
        let try_it = |s: &crate::settings::Settings| {
            c.settings.set(s.clone());
            let (before, t) = (c.resets(), Instant::now());
            let d = c.hub.snapshot().devices[0].clone();
            // The demo keeps writing its own buttons, so one round can get lost.
            for i in 0..50 {
                let mut combos = HashMap::new();
                for ms in [0, 1000] {
                    d.live().state.buttons = 0b11 << 4;
                    serve(&c, &mut combos, t + Duration::from_millis(i * 2000 + ms));
                }
                if c.resets() > before {
                    return true;
                }
            }
            false
        };
        assert!(try_it(&s));
        s.hotkeys.enabled = false;
        assert!(!try_it(&s), "hotkeys are switched off");
    }
}
