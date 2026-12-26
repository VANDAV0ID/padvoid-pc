//! Actions that buttons, global hotkeys and controller combinations share.

use crate::backend::Backend;
use crate::hotkeys::PadCombos;
use crate::hub::{Device, Hub, NoticeKind};
use crate::layouts::Pad;
use crate::model::DisconnectMethod;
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
    NextController,
    ResetReadings,
    Vibrate,
    RecenterGyro,
    Disconnect,
    DisconnectWireless,
}

impl Action {
    pub const ALL: [Action; 8] = [
        Action::ShowWindow,
        Action::ToggleViewer,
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
            Action::NextController => "Select the next controller",
            Action::ResetReadings => "Reset readings",
            Action::Vibrate => "Vibrate",
            Action::RecenterGyro => "Recenter gyroscope",
            Action::Disconnect => "Disconnect the selected controller",
            Action::DisconnectWireless => "Disconnect all wireless controllers",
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
    viewer: Mutex<Option<Child>>,
    repaint: Mutex<Option<Hook>>,
    toggle_window: Mutex<Option<WindowToggle>>,
    buzz: Mutex<Option<Buzz>>,
    ports: Mutex<HashMap<String, Option<UsbPort>>>,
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
            viewer: Mutex::default(),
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
        lock(&self.ports).get(key).cloned()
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
            Action::ToggleViewer => {
                if let Err(e) = self.toggle_viewer() {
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

    pub fn viewer_open(&self) -> bool {
        let mut v = lock(&self.viewer);
        let open = v.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)));
        if !open {
            *v = None;
        }
        open
    }

    /// The viewer is a separate program run, so nothing in this window can disturb a recording.
    fn toggle_viewer(&self) -> Result<(), String> {
        if self.viewer_open() {
            self.close_viewer();
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| format!("The viewer could not be started: {e}"))?;
        let mut cmd = Command::new(exe);
        cmd.arg("--viewer").stdin(Stdio::piped());
        if self.demo {
            cmd.arg("--demo");
        }
        let child = cmd.spawn().map_err(|e| format!("The viewer could not be started: {e}"))?;
        *lock(&self.viewer) = Some(child);
        self.tell_viewer(self.selected().map(|d| d.info.key.clone()).as_deref());
        Ok(())
    }

    pub fn close_viewer(&self) {
        let child = lock(&self.viewer).take();
        if let Some(mut c) = child {
            if let Some(pipe) = &mut c.stdin {
                let _ = pipe.write_all(b"close\n").and_then(|()| pipe.flush());
            }
            std::thread::spawn(move || c.wait());
        }
    }

    fn tell_viewer(&self, key: Option<&str>) {
        if let (Some(c), Some(k)) = (&mut *lock(&self.viewer), key)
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

/// Looks up the USB port of every controller, and again from time to time because the neighbours
/// on a hub can change.
pub fn spawn_port_watch(c: Arc<Commander>) {
    let run = move || {
        let mut round = 0u32;
        loop {
            let devices = c.hub.snapshot().devices;
            lock(&c.ports).retain(|k, _| devices.iter().any(|d| d.info.key == *k));
            for d in &devices {
                if round.is_multiple_of(20) || !lock(&c.ports).contains_key(&d.info.key) {
                    let port = c.backend.usb_port(&d.info);
                    lock(&c.ports).insert(d.info.key.clone(), port);
                }
            }
            round += 1;
            std::thread::sleep(Duration::from_millis(500));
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
    use crate::model::PadState;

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
