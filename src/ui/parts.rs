//! Parts that the pages for keyboards and mice share.

use super::words::{Label, RichText, tr};
use super::theme::*;
use crate::keys::KeyboardInfo;
use crate::latency::{Comparison, Event};
use crate::metrics::Press;
use crate::usb::{self, Level, UsbPort};
use eframe::egui::*;
use std::time::Duration;

const ENOUGH: usize = 10;

pub fn big(ui: &mut Ui, text: impl Into<String>) {
    ui.label(RichText::new(text.into()).font(semibold(30.0)).color(pal().accent_hi));
}

pub fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}

/// A small box with a number and what it means.
pub fn tile(ui: &mut Ui, size: Vec2, label: &str, value: &str, hint: &str) {
    let k = pal();
    let (r, response) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect(r, k.control_radius, k.card, Stroke::new(1.0, k.line), StrokeKind::Inside);
    p.text(r.min + vec2(14.0, 12.0), Align2::LEFT_TOP, tr(label), regular(12.5), k.muted);
    p.text(r.left_bottom() + vec2(14.0, -10.0), Align2::LEFT_BOTTOM, tr(value), semibold(22.0), k.text);
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, tr(format!("{label}: {value}"))));
    response.on_hover_text(tr(hint));
}

pub fn rate_text(hz: Option<u32>) -> String {
    hz.map_or("Unknown".into(), |h| format!("{h} Hz"))
}

/// The name of the device and what is known about it. Returns true if the readings shall start over.
pub fn head(ui: &mut Ui, name: &str, info: Option<&KeyboardInfo>, notes: &[crate::notes::Note], more: impl FnOnce(&mut Ui)) -> bool {
    let mut reset = false;
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(10.0);
            reset = ui.button(tr("Reset readings")).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(RichText::new(info.map_or(name, |i| &i.name)).font(semibold(25.0))).truncate());
            });
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(7.0, 6.0);
        if let Some(i) = info {
            if let Some(l) = i.link {
                chip(ui, l.label(), true);
            }
            if let Some(hz) = i.rate() {
                chip(ui, &format!("Asks for {hz} Hz"), true);
            }
            if let (Some(v), Some(p)) = (i.vid, i.pid) {
                chip(ui, &format!("ID {v:04X}:{p:04X}"), false);
            }
            if let Some(p) = &i.port {
                chip(ui, &p.place(), false);
                if let Some(a) = usb::advice(p, 0).into_iter().find(|a| a.level == Level::Warning) {
                    alert(ui, &a.title).on_hover_text(tr(&a.text));
                }
            }
        }
        more(ui);
        notes_chip(ui, notes);
    });
    reset
}

/// The page with the USB port, also for devices without one.
pub fn port_view(ui: &mut Ui, info: Option<&KeyboardInfo>, hz: Option<f32>) {
    let w = ui.available_width();
    match info.and_then(|i| i.port.as_ref()) {
        Some(p) => {
            card(ui, vec2(w, 360.0), "USB port", |ui| usb_port(ui, p, hz, 0));
            ui.add_space(GAP - 8.0);
            card(ui, vec2(w, 118.0), "Compare ports", |ui| {
                muted(ui, "Plug the device into another port and watch the values. They change as soon as Windows has found it again, usually within a second or two. A port directly on the PC beats a hub.");
            });
        }
        None => card(ui, vec2(w, 150.0), "USB port", |ui| {
            ui.label(tr("This device has no USB port of its own."));
            muted(ui, "That is normal for Bluetooth, for laptops and for software. Use another device to choose it here, or look at the port of its receiver.");
        }),
    }
}

/// Two devices pressed at the same moment.
#[derive(Default)]
pub struct Versus {
    comparison: Comparison,
    other: Option<String>,
}

/// A device to compare with: a key that stays the same, its name and its newest press.
pub type Rival = (String, String, Option<Press>);

impl Versus {
    pub fn show(&mut self, ui: &mut Ui, own: &str, press: Option<Press>, rivals: &[Rival]) {
        let Some(first) = rivals.first() else {
            muted(ui, "Connect a controller or a second device. Press both at the same moment, and this shows which one reaches the PC first.");
            return;
        };
        let selected = rivals.iter().find(|n| Some(&n.0) == self.other.as_ref()).unwrap_or(first);
        let mut pick = selected.0.clone();
        ComboBox::from_id_salt("other").width(ui.available_width()).selected_text(tr(selected.1.as_str())).show_ui(ui, |ui| {
            for r in rivals {
                ui.selectable_value(&mut pick, r.0.clone(), tr(r.1.as_str()));
            }
        });
        if self.other.as_ref() != Some(&pick) {
            self.comparison = Comparison::default();
            self.other = Some(pick.clone());
        }
        let theirs = rivals.iter().find(|r| r.0 == pick).and_then(|r| r.2);
        self.comparison.update(press.map(Event::from), theirs.map(Event::from));
        match self.comparison.stats() {
            Some(s) => {
                let (winner, by) = if s.mean >= 0.0 { (own, s.mean) } else { (selected.1.as_str(), -s.mean) };
                big(ui, format!("{by:.1} ms"));
                let verdict = if s.is_clear() { format!("{winner} arrives earlier on average") } else { "No clear difference".into() };
                ui.add(Label::new(verdict).wrap());
                row(ui, "Pairs", format!("{}, spread ± {:.1} ms", s.n, s.deviation));
                if s.n < ENOUGH {
                    muted(ui, "Do at least 10 pairs before you trust the average.");
                }
                if ui.button(tr("Start over")).clicked() {
                    self.comparison = Comparison::default();
                }
            }
            None => {
                big(ui, "Press both");
                muted(ui, "Press a key or button on each device with one hand at the same moment. Uneven presses add error, so repeat it.");
            }
        }
    }

}

/// Everything about the port of a device, with advice on the right. `hz` is the measured rate.
pub fn usb_port(ui: &mut Ui, port: &UsbPort, hz: Option<f32>, drops: usize) {
    let area = ui.available_rect_before_wrap();
    let half = ((area.width() - 28.0) / 2.0).floor();
    let left = Rect::from_min_size(area.min, vec2(half, area.height()));
    let right = Rect::from_min_max(pos2(left.right() + 28.0, area.top()), area.max);
    let k = pal();
    ui.painter().vline(left.right() + 14.0, area.y_range(), Stroke::new(1.0, k.line));
    let mut facts = ui.new_child(UiBuilder::new().max_rect(left).layout(Layout::top_down(Align::Min)));
    {
        let ui = &mut facts;
        ui.spacing_mut().item_spacing.y = 4.0;
        let unknown = || "Not reported".to_owned();
        row(ui, "Plugged into", port.place());
        row(ui, "Connector", match port.type_c {
            Some(true) => "USB-C",
            Some(false) => "USB-A or built in",
            None => "Not reported",
        });
        row(ui, "Port", match port.port_usb3 {
            Some(true) => "USB 3",
            Some(false) => "USB 2",
            None => "Not reported",
        });
        row(ui, "Connected at", port.speed.map_or_else(unknown, |s| s.label().to_owned()));
        row(ui, "Highest polling rate", port.highest_rate().map_or_else(unknown, |h| format!("{h} Hz")));
        row(ui, "Measured now", hz.map_or("Nothing yet".into(), |h| format!("{h:.0} Hz")));
        row(ui, "Power it may use", port.max_ma.map_or_else(unknown, |m| format!("{m} mA")));
        row(ui, "Served by", port.host.clone().unwrap_or_else(unknown));
        let path: Vec<String> = port
            .hubs
            .iter()
            .rev()
            .map(|h| if h.bus_powered { format!("{} (no own power)", h.name) } else { h.name.clone() })
            .collect();
        row(ui, "Hubs in between", if path.is_empty() { "None".into() } else { path.join(", ") });
        if !port.neighbours.is_empty() {
            let all = port.neighbours.join(", ");
            row(ui, "On the same hub", all.clone());
            ui.interact(ui.min_rect(), ui.unique_id().with("neighbours"), Sense::hover()).on_hover_text(tr(all));
        }
    }
    let mut advice = ui.new_child(UiBuilder::new().max_rect(right).layout(Layout::top_down(Align::Min)));
    ScrollArea::vertical().id_salt("advice").auto_shrink(false).show(&mut advice, |ui| {
        ui.set_max_width(ui.available_width() - 10.0);
        ui.spacing_mut().item_spacing.y = 3.0;
        for a in usb::advice(port, drops) {
            ui.horizontal(|ui| {
                ui.spacing_mut().interact_size.y = 20.0;
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                let p = ui.painter();
                let color = match a.level {
                    Level::Warning => {
                        warning_sign(p, r, k.error);
                        k.error
                    }
                    Level::Note => {
                        p.circle_stroke(r.center(), 6.0, Stroke::new(1.6, k.accent_hi));
                        k.accent_hi
                    }
                    Level::Good => {
                        let c = r.center();
                        p.add(Shape::line(vec![c + vec2(-6.0, 0.0), c + vec2(-2.0, 4.5), c + vec2(6.0, -5.0)], Stroke::new(2.2, k.accent_hi)));
                        k.accent_hi
                    }
                };
                ui.label(RichText::new(&a.title).font(semibold(14.5)).color(color));
            });
            muted(ui, &a.text);
            ui.add_space(8.0);
        }
    });
}

/// Two lists of words with explanations next to each other, as high as the longer one needs.
pub fn word_lists(ui: &mut Ui, a: (&str, &[(&str, &str)]), b: (&str, &[(&str, &str)])) {
    let w = ui.available_width();
    let half = ((w - GAP) / 2.0).floor();
    let list = |ui: &mut Ui, items: &[(&str, &str)]| {
        ui.spacing_mut().item_spacing.y = 5.0;
        for (name, text) in items {
            ui.horizontal_top(|ui| {
                cell(ui, 128.0, 20.0, RichText::new(*name).font(semibold(13.5)));
                ui.add(Label::new(RichText::new(*text).size(13.5).color(pal().muted)).wrap());
            });
        }
    };
    // As high as the longer list needs.
    let height = |ui: &Ui, items: &[(&str, &str)]| -> f32 {
        let wrap = half - 36.0 - 134.0 - ui.spacing().item_spacing.x;
        let line = |text: &str| ui.painter().layout(tr(text), regular(13.5), Color32::WHITE, wrap).size().y;
        items.iter().map(|i| line(i.1).max(20.0) + 6.0).sum()
    };
    let h = 66.0 + height(ui, a.1).max(height(ui, b.1));
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(half, h), a.0, |ui| list(ui, a.1));
        card(ui, vec2(w - GAP - half, h), b.0, |ui| list(ui, b.1));
    });
    ui.add_space(GAP - 8.0);
}
