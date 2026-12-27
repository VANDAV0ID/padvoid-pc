//! Identity, published specifications, lookups in public databases and the raw report.

use super::words::{Label, RichText, tr};
use super::live_tab::Scene;
use super::online::{self, OnlineData};
use super::theme::*;
use crate::hub::{Hub, NoticeKind};
use crate::lookup::{self, OnlineInfo};
use crate::model::{DeviceInfo, Family, format_bt_address};
use super::parts::usb_port;
use eframe::egui::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

enum Lookup {
    Running,
    Done(Box<OnlineInfo>),
}

type Lookups = Arc<Mutex<HashMap<(u16, u16), Lookup>>>;

#[derive(Default)]
pub struct DeviceTab {
    lookups: Lookups,
    search: String,
}

impl DeviceTab {
    /// Returns a new choice of Gamepadla page. `None` inside means automatic.
    pub fn show(&mut self, ui: &mut Ui, x: &Scene, hub: &Hub, data: &OnlineData) -> Option<Option<String>> {
        let i = x.info;
        let w = (ui.available_width() - GAP) / 2.0;
        let hex = |x: Option<u16>| x.map_or("Not reported".into(), |x| format!("{x:04X}"));
        let mut picked = None;
        let height = 500.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(w, height), "Identity", |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                row(ui, "Type", i.family.label());
                row(ui, "Form", i.form.unwrap_or("Not reported"));
                row(ui, "Input method", i.api.label());
                row(ui, "Connection", i.link.label());
                row(ui, "Manufacturer", i.manufacturer.as_deref().unwrap_or("Not reported"));
                row(ui, "Vendor ID", hex(i.vid));
                row(ui, "Product ID", hex(i.pid));
                row(ui, "Version", hex(i.version));
                row(ui, "Driver", i.driver.as_deref().unwrap_or("Not reported"));
                row(ui, "Serial number", i.serial.as_deref().unwrap_or("Not reported"));
                if let Some(a) = i.bt_address {
                    row(ui, "Bluetooth address", format_bt_address(a));
                }
                ui.add_space(4.0);
                ui.label(RichText::new("Device ID").size(13.0).color(pal().muted));
                let id = i.instance_id.as_deref().unwrap_or("Not reported");
                ui.add(Label::new(RichText::new(id).monospace()).wrap());
                ui.add_space(4.0);
                if ui.button(tr("Copy details")).clicked() {
                    ui.ctx().copy_text(details_text(i));
                    hub.notify(NoticeKind::Info, "Details copied.");
                }
            });
            card(ui, vec2(w, height), "Lab data from Gamepadla", |ui| picked = self.lab(ui, x, data));
        });
        ui.add_space(GAP - 8.0);
        let full = ui.available_width();
        if x.s.parts.usb_port
            && let Some(port) = x.port
        {
            card(ui, vec2(full, 330.0), "USB port", |ui| usb_port(ui, port, Some(x.v.rate.hz).filter(|h| *h > 0.0), x.drops));
            ui.add_space(GAP - 8.0);
        }
        if i.family == Family::GcUltimate || i.name.contains("Slippi mode") || i.vid == Some(0x2E8A) {
            card(ui, vec2(full, 232.0), "Modes of the GC Ultimate", |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                row(ui, "Slippi, blue-green light", "Hold Y while you plug it in. 1000 Hz, read by Slippi like an adapter");
                row(ui, "SInput, blue light", "Hold B. 1000 Hz over USB, with motion and analog triggers");
                row(ui, "XInput, green light", "Hold X. For games that only know Xbox controllers");
                row(ui, "GameCube, N64, SNES", "Needs the matching cable for the console");
                muted(
                    ui,
                    "Slippi mode only works over USB. Windows shows no controller then, so look under \"GameCube adapters\" on the left and click Read. \
                     Other controllers with HOJA firmware work the same way, but the buttons for the modes can differ.",
                );
            });
            ui.add_space(GAP - 8.0);
        }
        card(ui, vec2(full, 250.0), "Public databases", |ui| self.databases(ui, i));
        if x.s.parts.raw_report {
            ui.add_space(GAP - 8.0);
            card(ui, vec2(full, 148.0), "Last raw report", |ui| {
                let hex: Vec<String> = x.v.raw.iter().map(|b| format!("{b:02X}")).collect();
                let text = if hex.is_empty() { "Nothing received yet".into() } else { hex.join(" ") };
                ui.add(Label::new(RichText::new(text).monospace().color(pal().accent_hi)).wrap());
            });
        }
        picked
    }

    fn lab(&mut self, ui: &mut Ui, x: &Scene, data: &OnlineData) -> Option<Option<String>> {
        let mut picked = None;
        if x.s.online.gamepadla {
            picked = online::model_picker(ui, data, x.info, &x.s.online, &mut self.search);
        }
        match x.lab {
            online::Lab::Ready(r) => {
                ui.hyperlink_to(tr(format!("{} on gamepadla.com", r.name)), &r.url);
                ScrollArea::vertical().id_salt("lab").auto_shrink(false).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 10.0);
                    ui.spacing_mut().item_spacing.y = 5.0;
                    for (name, value) in &r.specs {
                        row(ui, name, value);
                    }
                    if r.specs.is_empty() {
                        muted(ui, "The page lists no specifications.");
                    }
                });
            }
            online::Lab::Loading => {
                ui.horizontal(|ui| {
                    ui.add(Spinner::new().color(pal().accent));
                    ui.label(tr("Loading"));
                });
            }
            other => {
                muted(ui, &other.note().replace("on the Device tab", "above"));
            }
        }
        picked
    }

    fn databases(&self, ui: &mut Ui, i: &DeviceInfo) {
        let (Some(vid), Some(pid)) = (i.vid, i.pid) else {
            muted(ui, "This controller did not report an ID to look up.");
            return;
        };
        let mut start = false;
        {
            let map = self.lookups.lock().unwrap_or_else(PoisonError::into_inner);
            match map.get(&(vid, pid)) {
                None => {
                    muted(
                        ui,
                        "Finds the registered maker, the product name and background information. \
                         The databases are downloaded and searched on this PC, so your controller's ID is not sent. \
                         Wikipedia only receives an article title.",
                    );
                    ui.add_space(4.0);
                    start = ui.add(primary("Look up online")).clicked();
                }
                Some(Lookup::Running) => {
                    ui.horizontal(|ui| {
                        ui.add(Spinner::new().color(pal().accent));
                        ui.label(tr("Downloading databases"));
                    });
                }
                Some(Lookup::Done(o)) => {
                    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        ui.set_max_width(ui.available_width() - 10.0);
                        online_result(ui, o);
                        ui.add_space(6.0);
                        start = ui.button(tr("Look up again")).clicked();
                    });
                }
            }
        }
        if start {
            let set = move |m: &Lookups, l| {
                m.lock().unwrap_or_else(PoisonError::into_inner).insert((vid, pid), l);
            };
            set(&self.lookups, Lookup::Running);
            let (map, ctx, family) = (self.lookups.clone(), ui.ctx().clone(), i.family);
            std::thread::spawn(move || {
                set(&map, Lookup::Done(Box::new(lookup::look_up(vid, pid, family))));
                ctx.request_repaint();
            });
        }
    }
}

fn details_text(i: &DeviceInfo) -> String {
    let id = |x: Option<u16>| x.map_or("-".into(), |x| format!("{x:04X}"));
    format!(
        "Name: {}\nType: {}\nInput method: {}\nConnection: {}\nVendor ID: {}\nProduct ID: {}\nVersion: {}\nDriver: {}\nDevice ID: {}\n",
        i.name,
        i.family.label(),
        i.api.label(),
        i.link.label(),
        id(i.vid),
        id(i.pid),
        id(i.version),
        i.driver.as_deref().unwrap_or("-"),
        i.instance_id.as_deref().unwrap_or("-"),
    )
}

fn online_result(ui: &mut Ui, o: &OnlineInfo) {
    ui.spacing_mut().item_spacing.y = 5.0;
    if o.found_nothing() && o.problems.is_empty() {
        ui.label(tr("None of the databases know this ID."));
        muted(ui, "That is common for new or small-brand controllers.");
    }
    ui.columns(2, |c| {
        let ui = &mut c[0];
        if let Some(v) = &o.vendor {
            row(ui, "ID registered to", v);
        }
        if let Some(p) = &o.product {
            row(ui, "Registered product", p);
        }
        if let Some(n) = &o.sdl_name {
            row(ui, "Name in SDL", n);
        }
        if let Some(t) = &o.sdl_type {
            row(ui, "Treated by games as", t.trim_end_matches("Controller"));
        }
        if !o.community_names.is_empty() {
            let shown: Vec<&str> = o.community_names.iter().take(4).map(String::as_str).collect();
            ui.label(RichText::new("Known to players as").size(13.0).color(pal().muted));
            ui.add(Label::new(shown.join(", ")).wrap());
        }
        let ui = &mut c[1];
        if let Some(a) = &o.article {
            ui.label(RichText::new(&a.title).font(semibold(15.0)));
            ui.add(Label::new(RichText::new(&a.extract).size(13.0)).wrap());
            ui.hyperlink_to(tr("Read on Wikipedia"), &a.url);
        }
    });
    for p in &o.problems {
        ui.add(Label::new(RichText::new(p).size(13.0).color(pal().error)).wrap());
    }
    if !o.sources.is_empty() {
        muted(ui, &format!("Sources: {}", o.sources.join(", ")));
    }
}
