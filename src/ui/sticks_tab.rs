//! The full analysis of both sticks: large circles, checks, figures and the reach per direction.

use super::words::{Button, RichText, tr};
use super::live_tab::{SETUP, Scene, angle_text, setup, stick_circle};
use super::theme::*;
use super::{data_rate, resolution_text};
use crate::gamepadla::LabStick;
use crate::gate::{self, Gate};
use crate::layouts::PadChoice;
use crate::model::Stick;
use crate::stick::{Finding, Outline, StickTracker, axis_volts};
use eframe::egui::*;
use std::collections::VecDeque;

const MIDDLE: f32 = 236.0;
const DIRECTIONS: usize = 16;

/// `ring` is the test that keeps the normal outline and records a second one inside it.
/// Returns true when it should be switched, and new settings for the gates.
pub fn show(ui: &mut Ui, x: &Scene, trails: &[VecDeque<Stick>; 2]) -> (bool, Option<PadChoice>) {
    let mut choice = None;
    let (l, v, parts) = (x.info.layout, x.v, &x.s.parts);
    let sticks: Vec<(usize, &str, &StickTracker)> = [(l.left_stick, 0, "Left stick", &v.left), (l.right_stick, 1, "Right stick", &v.right)]
        .into_iter()
        .filter(|s| s.0)
        .map(|s| (s.1, s.2, s.3))
        .collect();
    if sticks.is_empty() {
        muted(ui, "This device has no analog sticks.");
        return (false, None);
    }
    let w = ui.available_width();
    let n = sticks.len() as f32;
    let middle = if parts.checks { MIDDLE + GAP } else { 0.0 };
    let cw = ((w - middle - GAP * (n - 1.0)) / n).floor();
    let circle = (cw - 36.0).min(520.0) * x.s.looks.stick_size;
    let notched = sticks.iter().any(|s| !x.surround(s.0).gate.notches().is_empty());
    let rows = 9.0 + f32::from(u8::from(lab(x, 0).is_some())) + f32::from(u8::from(notched));
    let details = if parts.stick_details { rows * 25.0 + 6.0 } else { 0.0 };
    let menus = if parts.gates { SETUP + 8.0 } else { 0.0 };
    let height = circle + 76.0 + details + menus;
    let mut switch_ring = false;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (k, (i, name, t)) in sticks.iter().enumerate() {
            if k == 1 && parts.checks {
                switch_ring = checks(ui, x, height, &sticks);
            }
            card(ui, vec2(cw, height), "", |ui| {
                header(ui, name, t);
                let area = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), circle));
                stick_circle(ui, Rect::from_center_size(area.center(), Vec2::splat(circle)), t, &trails[*i], x, *i);
                ui.advance_cursor_after_rect(area);
                if parts.gates {
                    ui.add_space(8.0);
                    choice = setup(ui, x, *i).or(choice.take());
                }
                if parts.stick_details {
                    ui.add_space(6.0);
                    figures(ui, x, t, *i);
                }
            });
        }
        if sticks.len() == 1 && parts.checks {
            switch_ring = checks(ui, x, height, &sticks);
        }
    });
    if sticks.iter().any(|s| s.2.ring_mode || s.2.ring_test.laps() > 0.1) {
        ui.add_space(GAP - 8.0);
        section(ui, "Ring test", |ui| {
            muted(ui, "Put a small ring around the stick, for example a cut piece of a straw or a 3D-printed one, so that it stops at about half tilt. \
                       Roll along it with light pressure, a few rounds in both directions. The line shows how far each direction is from the average.");
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 28.0;
                let width = (ui.available_width() - 28.0 * (sticks.len() as f32 - 1.0)) / sticks.len() as f32;
                for (_, name, t) in &sticks {
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        super::snap_view::ring(ui, name, &t.ring_test, t.ring_mode);
                    });
                }
            });
        });
    }
    if parts.snapback {
        ui.add_space(GAP - 8.0);
        card(ui, vec2(w, 342.0), "Snapback", |ui| super::snap_view::snapback(ui, x, &sticks));
    }
    if parts.directions {
        ui.add_space(GAP - 8.0);
        card(ui, vec2(w, 60.0 + (DIRECTIONS / 4) as f32 * 29.0 + 22.0), "Furthest tilt by direction", |ui| {
            directions(ui, &sticks);
        });
    }
    (switch_ring, choice)
}

fn header(ui: &mut Ui, name: &str, t: &StickTracker) {
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 26.0;
        ui.label(RichText::new(name).font(semibold(14.5)));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(angle_text(t.now)).font(semibold(18.0)).color(pal().accent_hi));
            ui.label(RichText::new(format!("{:.0}%", t.now.magnitude() * 100.0)).size(13.0).color(pal().muted));
        });
    });
}

/// What Gamepadla measured on the same stick of this model.
fn lab<'a>(x: &'a Scene, side: usize) -> Option<&'a LabStick> {
    x.lab.report().filter(|_| x.s.parts.lab).and_then(|r| r.sticks.as_ref()).map(|s| &s[side])
}

fn two_values(ui: &mut Ui, name: &str, own: &str, lab: &str, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), Sense::hover());
    let p = ui.painter();
    p.text(r.left_center(), Align2::LEFT_CENTER, tr(name), regular(13.0), pal().muted);
    p.text(r.right_center() - vec2(62.0, 0.0), Align2::RIGHT_CENTER, tr(own), semibold(13.5), color);
    p.text(r.right_center(), Align2::RIGHT_CENTER, tr(lab), semibold(13.5), pal().muted);
}

fn percent(v: Option<f32>) -> String {
    v.map_or("–".to_owned(), |v| format!("{:.1}%", v * 100.0))
}

fn at(v: Option<(f32, f32)>) -> String {
    v.map_or("–".to_owned(), |(a, r)| format!("{:.1}% at {a:.0}°", r * 100.0))
}

/// Own measurements, with the published value for this model next to them.
fn figures(ui: &mut Ui, x: &Scene, t: &StickTracker, side: usize) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let parts = &x.s.parts;
    let lab = lab(x, side);
    // With lab values there are two columns: this controller and the tested one.
    let line = |ui: &mut Ui, name: &str, own: String, of: fn(&LabStick) -> &Option<String>| match lab {
        Some(l) => two_values(ui, name, &own, of(l).as_deref().unwrap_or("–"), pal().text),
        None => row(ui, name, own),
    };
    if lab.is_some() {
        two_values(ui, "", "Yours", "Lab", pal().muted);
    }
    let circle = match t.edge.circle_error() {
        Some(v) => format!("{:.1}%", v * 100.0),
        None => format!("Roll it, {:.0}%", t.edge.coverage() * 100.0),
    };
    line(ui, "Circle error", circle, |l| &l.circle_error);
    let asymmetry = if t.ring.complete() { t.ring.asymmetry() } else { t.edge.asymmetry() };
    line(ui, "Asymmetry", percent(asymmetry), |l| &l.asymmetry);
    line(ui, "Center error", percent(t.center_error()), |l| &l.center_error);
    let around = x.surround(side);
    if !around.gate.notches().is_empty() {
        let text = match around.worst_notch(&t.edge) {
            Some((n, off)) => format!("{:.0}° beside {}", off.abs(), gate::direction(n).to_lowercase()),
            None if around.gate == Gate::Notched || t.edge.complete() => "No corners found".into(),
            None => "Roll it first".into(),
        };
        row(ui, "Worst notch", text);
    }
    row(ui, "Shortest reach", at(t.edge.lowest()));
    row(ui, "Longest reach", at(t.edge.highest()));
    match lab.is_some_and(|l| l.outer_deadzone.is_some()) {
        true => line(ui, "Outer deadzone", "–".into(), |l| &l.outer_deadzone),
        false => row(ui, "Average reach", percent(t.edge.average())),
    }
    if parts.bit_depth {
        line(ui, "Resolution", resolution_text(&t.steps, 2.0), |l| &l.resolution);
    }
    if parts.data_rate {
        row(ui, "Data rate, X and Y", data_rate(&t.steps, 2.0, 2.0, x.v.rate.hz));
    }
    if parts.voltage {
        let v = |a: f32| axis_volts(a, x.s.function.voltage);
        row(ui, "Signal X, Y", format!("{:.2} V, {:.2} V", v(t.now.x), v(t.now.y)));
    }
}

fn checks(ui: &mut Ui, x: &Scene, height: f32, sticks: &[(usize, &str, &StickTracker)]) -> bool {
    let k = pal();
    card(ui, vec2(MIDDLE, height), "Checks", |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        let columns = |ui: &mut Ui, name: &str, cells: Vec<(String, Color32)>, help: &str| {
            let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 25.0), Sense::hover());
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, tr(name), regular(13.0), k.muted);
            for (i, (text, color)) in cells.iter().rev().enumerate() {
                let right = pos2(r.right() - i as f32 * 44.0, r.center().y);
                ui.painter().text(right, Align2::RIGHT_CENTER, tr(text), semibold(13.0), *color);
            }
            if !help.is_empty() {
                response.on_hover_text(tr(help));
            }
        };
        columns(ui, "", sticks.iter().map(|s| (if s.0 == 0 { "Left" } else { "Right" }.to_owned(), k.text)).collect(), "");
        type Test = (&'static str, fn(&StickTracker) -> Finding, fn(f32) -> String, &'static str);
        let list: [Test; 5] = [
            ("Snapping", StickTracker::cardinal_snapping, |v| format!("{v:.1}°"),
             "The controller reports exactly up, down, left or right although the stick points slightly beside it.\nTo test: roll slowly past all four straight directions."),
            ("Inner deadzone", StickTracker::inner_deadzone, |_| "Yes".into(),
             "Every release reads as exactly the same center, so small offsets are being hidden.\nTo test: tilt the stick and let it go at least 5 times."),
            ("Center skip", StickTracker::center_skip, |v| format!("{:.0}%", v * 100.0),
             "The reported position jumps over very small tilts.\nTo test: move slowly away from the center several times."),
            ("Low resolution", StickTracker::low_resolution, |v| format!("{v:.1} bit"),
             "Fewer than 8 bits, or 256 steps.\nTo test: move the stick slowly from one side to the other."),
            ("Short range", StickTracker::incomplete_range, |v| format!("{:.0}%", v * 100.0),
             "The stick does not reach 97% in every direction.\nTo test: roll it around its full edge."),
        ];
        for (name, test, show, help) in list {
            let cells = sticks
                .iter()
                .map(|(_, _, t)| match test(t) {
                    Finding::Waiting => ("–".to_owned(), k.muted),
                    Finding::None => ("None".to_owned(), k.accent_hi),
                    Finding::Found { value, .. } => (show(value), k.error),
                })
                .collect();
            columns(ui, name, cells, help);
        }
        let waiting = sticks.iter().any(|(_, _, t)| list.iter().any(|c| c.1(t) == Finding::Waiting));
        ui.add_space(4.0);
        if waiting {
            muted(ui, "A dash needs more movement. Point at a check to see how to do it.");
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Controller").font(semibold(14.5)));
        ui.spacing_mut().item_spacing.y = 4.0;
        let hz = x.v.rate.hz;
        row(ui, "Polling", if hz > 0.0 { format!("{hz:.0} Hz") } else { "–".into() });
        row(ui, "Connection", x.info.link.label());
        row(ui, "Jitter", if hz > 0.0 { format!("{:.2} ms", x.v.rate.jitter_ms) } else { "–".into() });

        ui.add_space(8.0);
        let ring = sticks.iter().any(|s| s.2.ring_mode);
        let clicked = ui.add_sized([ui.available_width(), 34.0], Button::new(if ring { "Stop ring test" } else { "Ring test" })).clicked();
        muted(ui, if ring {
            "Roll each stick along the ring. The bright line should be a circle around the middle."
        } else {
            "Shows if half tilt is even in all directions. Put a small ring around the stick that stops it early."
        });
        if x.s.parts.lab {
            ui.add_space(6.0);
            muted(ui, &x.lab.note());
        }
        clicked
    })
}

fn directions(ui: &mut Ui, sticks: &[(usize, &str, &StickTracker)]) {
    let k = pal();
    let columns = 4;
    let rows = DIRECTIONS / columns;
    let gap = 26.0;
    let width = (ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32;
    let origin = ui.cursor().min + vec2(0.0, 2.0);
    let name = |a: f32| match a as u32 {
        0 => "Right",
        45 => "Up right",
        90 => "Up",
        135 => "Up left",
        180 => "Left",
        225 => "Down left",
        270 => "Down",
        315 => "Down right",
        _ => "",
    };
    let reach = Outline::reach;
    for i in 0..DIRECTIONS {
        let a = i as f32 * 360.0 / DIRECTIONS as f32;
        let (c, r) = ((i / rows) as f32, (i % rows + 1) as f32);
        let cell = Rect::from_min_size(origin + vec2(c * (width + gap), r * 29.0 - 7.0), vec2(width, 29.0));
        let p = ui.painter();
        if i % rows == 0 {
            for (j, s) in sticks.iter().rev().enumerate() {
                let right = pos2(cell.right() - j as f32 * 62.0, cell.top() - 5.0);
                p.text(right, Align2::RIGHT_CENTER, tr(if s.0 == 0 { "Left" } else { "Right" }), semibold(12.5), k.text);
            }
        }
        p.text(cell.left_center(), Align2::LEFT_CENTER, tr(format!("{a:.0}°")), semibold(13.0), k.text);
        // A narrow window has only room for the angles.
        if width > 220.0 {
            p.text(cell.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, tr(name(a)), regular(12.5), k.muted);
        }
        for (j, s) in sticks.iter().rev().enumerate() {
            let right = pos2(cell.right() - j as f32 * 62.0, cell.center().y);
            let value = reach(&s.2.edge, a);
            let text = value.map_or("–".to_owned(), |v| format!("{:.1}%", v * 100.0));
            let color = match value {
                None => k.muted,
                Some(v) if v < 0.97 => k.error,
                Some(_) => k.accent_hi,
            };
            p.text(right, Align2::RIGHT_CENTER, tr(text), semibold(13.0), color);
        }
    }
}
