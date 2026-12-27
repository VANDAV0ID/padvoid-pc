//! Command line entry point. Without arguments it opens the window.

// Without this, Windows would open a console next to the window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use padvoid_pc::backend::{self, Backend};
use padvoid_pc::hub::{Hub, refresh};
use padvoid_pc::model::format_bt_address;
use padvoid_pc::ui::{self, KeysView, ModsView, MouseView, Page, RunView, Section, SmashView, Start, Tab};
use padvoid_pc::usb;
use std::fmt::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

const HELP: &str = "PadVoid, a controller tester and device manager

  padvoid-pc                 open the window
  padvoid-pc --list [FILE]   list controllers as text, or write the list to FILE
  padvoid-pc --demo          open the window with simulated controllers
  padvoid-pc --viewer        open only the input viewer for OBS
  padvoid-pc --kbm-viewer    open only the viewer for keyboard and mouse
  padvoid-pc --version       print the version
  padvoid-pc --tab NAME      start on live, gyro, sticks, smash, practice, frames, latency, device, reaction,
                             speedrun, times, glossary, tech, mario64, speedkick, wall-kick, side-flip,
                             free-run, ocarina, kart, kart-world, lego, keyboard, key-speed, hall,
                             key-gaming, key-usb, mouse, mouse-move, mouse-tests, sensitivity,
                             mouse-usb, settings or feedback
";

fn list(backend: &dyn Backend) -> String {
    let hub = Hub::default();
    refresh(&hub, backend);
    // Long enough to measure controllers that report without being touched.
    std::thread::sleep(Duration::from_millis(1500));
    let snap = hub.snapshot();
    let mut o = String::new();
    let _ = writeln!(o, "{} controller(s) connected", snap.devices.len());
    for d in &snap.devices {
        let i = &d.info;
        let live = d.live();
        let r = live.rate.summary(Instant::now());
        let _ = writeln!(o, "\n{}", i.name);
        let mut line = |k: &str, v: String| {
            let _ = writeln!(o, "  {k:<13} {v}");
        };
        line("Type", format!("{} ({})", i.family.label(), i.form.unwrap_or("form not reported")));
        line("Input method", i.api.label());
        line("Connection", i.link.label().into());
        line("ID", format!("{:04X}:{:04X}", i.vid.unwrap_or(0), i.pid.unwrap_or(0)));
        line("Driver", i.driver.clone().unwrap_or_else(|| "-".into()));
        line("Device ID", i.instance_id.clone().unwrap_or_else(|| "-".into()));
        line("Battery", live.state.battery.map_or("-".into(), |b| b.label()));
        if let Some(p) = backend.usb_port(i) {
            let hubs: Vec<&str> = p.hubs.iter().map(|h| h.name.as_str()).collect();
            let or_unknown = |t: Option<String>| t.unwrap_or_else(|| "not reported".into());
            line("USB port", format!("{}, {}", p.place(), or_unknown(p.speed.map(|s| s.label().to_owned()))));
            line("  served by", or_unknown(p.host.clone()));
            line("  hubs", if hubs.is_empty() { "none".into() } else { hubs.join(" > ") });
            line("  USB 3 port", or_unknown(p.port_usb3.map(|b| b.to_string())));
            line("  USB-C", or_unknown(p.type_c.map(|b| b.to_string())));
            line("  power", or_unknown(p.max_ma.map(|m| format!("{m} mA"))));
            line("  highest rate", or_unknown(p.highest_rate().map(|h| format!("{h} Hz"))));
            for a in usb::advice(&p, 0) {
                line("  advice", a.title);
            }
        }
        line("Polling rate", if r.hz > 0.0 { format!("{:.0} Hz", r.hz) } else { "move a stick to measure".into() });
        if let Some(e) = &live.error {
            line("Problem", e.clone());
        }
    }
    for x in &snap.offline {
        let _ = writeln!(o, "\nPaired, not connected: {} ({})", x.name, format_bt_address(x.address));
    }
    for x in &snap.disabled {
        let _ = writeln!(o, "\nDisabled: {} ({})", x.name, x.instance_id);
    }
    o
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    #[cfg(windows)]
    if let ["--device-helper", action, instance] = args[..] {
        std::process::exit(backend::windows::run_helper(action, instance) as i32);
    }
    let after = |flag: &str| args.iter().position(|a| *a == flag).map(|i| args.get(i + 1).copied());
    if after("--help").is_some() {
        print!("{HELP}");
        return;
    }
    if after("--version").is_some() {
        println!("PadVoid {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let demo = after("--demo").is_some();
    let backend: Arc<dyn Backend> = if demo { Arc::new(backend::demo::DemoBackend) } else { backend::native() };
    if let Some(file) = after("--list") {
        let text = list(backend.as_ref());
        match file.filter(|f| !f.starts_with("--")) {
            Some(f) => {
                if let Err(e) = std::fs::write(f, text) {
                    eprintln!("Could not write {f}: {e}");
                    std::process::exit(1);
                }
            }
            None => print!("{text}"),
        }
        return;
    }
    let name = after("--tab").flatten().unwrap_or("live");
    // "settings" opens the first section. Each section also has its own name.
    let section = |s: &(Section, &str)| s.1.to_lowercase().replace(' ', "-") == name;
    let start = Start {
        tab: match name {
            "sticks" => Tab::Sticks,
            "gyro" => Tab::Gyro,
            "latency" => Tab::Latency,
            "device" => Tab::Device,
            _ => Tab::Live,
        },
        page: match name {
            "reaction" => Page::Reaction,
            "smash" | "practice" | "frames" => Page::Smash,
            "keyboard" | "key-speed" | "hall" | "key-gaming" | "key-usb" | "key-guide" => Page::Keyboard,
            "mouse" | "mouse-move" | "mouse-tests" | "sensitivity" | "mouse-usb" | "mouse-guide" => Page::Mouse,
            "tech" | "mario64" | "speedkick" | "wall-kick" | "side-flip" | "free-run" | "ocarina" | "kart" | "kart-world" | "lego" => Page::Speedtech,
            "speedrun" | "times" | "glossary" | "tools" => Page::Speedrun,
            "mods" | "mod-shops" | "mod-steps" | "before-after" => Page::Mods,
            "settings" => Page::Settings,
            _ if Section::ALL.iter().any(section) => Page::Settings,
            _ => Page::Controller,
        },
        smash: match name {
            "practice" => SmashView::Practice,
            "frames" => SmashView::Frames,
            _ => SmashView::Measure,
        },
        keys: match name {
            "key-speed" => KeysView::Speed,
            "hall" => KeysView::Hall,
            "key-gaming" => KeysView::Gaming,
            "key-usb" => KeysView::Port,
            "key-guide" => KeysView::Guide,
            _ => KeysView::Keys,
        },
        mouse: match name {
            "mouse-move" => MouseView::Movement,
            "mouse-tests" => MouseView::Tests,
            "sensitivity" => MouseView::Sensitivity,
            "mouse-usb" => MouseView::Port,
            "mouse-guide" => MouseView::Guide,
            _ => MouseView::Buttons,
        },
        run: match name {
            "times" => RunView::Times,
            "glossary" => RunView::Words,
            "tools" => RunView::Tools,
            _ => RunView::Start,
        },
        mods: match name {
            "mod-shops" => ModsView::Shops,
            "mod-steps" => ModsView::Steps,
            "before-after" => ModsView::Compare,
            _ => ModsView::All,
        },
        tech: ui::speedtech_page::Choice::named(name),
        section: Section::ALL.iter().find(|s| section(s)).map_or(Section::Looks, |s| s.0),
    };
    let result = if after("--viewer").is_some() {
        ui::viewer::run(backend)
    } else if after("--kbm-viewer").is_some() {
        ui::key_viewer::run(backend)
    } else {
        ui::run(backend, start, demo)
    };
    if let Err(e) = result {
        eprintln!("Could not open the window: {e}");
        std::process::exit(1);
    }
    padvoid_pc::update::again();
}
