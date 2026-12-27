//! The page about changing controllers: all mods, where to get them, how to begin and a comparison
//! of the controller before and after.

use super::words::{Button, Label, RichText, tr};
use super::mod_pictures;
use super::theme::*;
use crate::hub::Device;
use crate::mods::{self, Change, Check, Group, Kind, Mod, PLACES, Sort, QUESTIONS, Reading, STEPS, Settings, Skill, StickReading, change};
use crate::special::Date;
use eframe::egui::*;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ModsView {
    #[default]
    All,
    Shops,
    Steps,
    Compare,
}

impl ModsView {
    pub const ALL: [(Self, &'static str); 4] =
        [(Self::All, "All mods"), (Self::Shops, "Where to get them"), (Self::Steps, "Before you start"), (Self::Compare, "Before and after")];
}

pub struct ModsPage {
    pub view: ModsView,
    search: String,
    group: Option<Group>,
    /// `None` shows the mods for all controllers.
    pad: Option<Kind>,
    /// The controller that the filter was set for.
    set_for: Option<String>,
}

impl Default for ModsPage {
    fn default() -> Self {
        Self::new(ModsView::All)
    }
}

impl ModsPage {
    pub fn new(view: ModsView) -> Self {
        Self { view, search: String::new(), group: None, pad: None, set_for: None }
    }

    /// Returns the test that the user wants to see.
    pub fn show(&mut self, ui: &mut Ui, d: Option<&Device>, s: &mut Settings) -> Option<Check> {
        let mut wish = None;
        ui.label(RichText::new("Controller mods").font(semibold(25.0)));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (view, name) in ModsView::ALL {
                if choice(ui, self.view == view, name, 118.0) {
                    self.view = view;
                }
            }
        });
        ui.add_space(2.0);
        ScrollArea::vertical().id_salt(("mods", self.view as u8)).auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            ui.spacing_mut().item_spacing.y = GAP - 4.0;
            match self.view {
                ModsView::All => wish = self.all(ui, d, s),
                ModsView::Shops => shops(ui),
                ModsView::Steps => steps(ui),
                ModsView::Compare => wish = compare(ui, d, s),
            }
            ui.add_space(18.0);
        });
        wish
    }

    fn all(&mut self, ui: &mut Ui, d: Option<&Device>, s: &mut Settings) -> Option<Check> {
        // Another controller sets the filter once. After that the choice of the user counts.
        if let Some(d) = d.filter(|d| self.set_for.as_ref() != Some(&d.info.model_key())) {
            self.set_for = Some(d.info.model_key());
            self.pad = mods::kind(&d.info);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if choice(ui, self.pad.is_none(), "Every controller", 60.0) {
                self.pad = None;
            }
            for (pad, name) in Kind::ALL {
                if choice(ui, self.pad == Some(pad), name, 60.0) {
                    self.pad = Some(pad);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if choice(ui, self.group.is_none(), "Everything", 60.0) {
                self.group = None;
            }
            for (group, name) in Group::ALL {
                if choice(ui, self.group == Some(group), name, 60.0) {
                    self.group = Some(group);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (sort, name) in Sort::ALL {
                if choice(ui, s.sort == sort, name, 60.0) {
                    s.sort = sort;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.add(TextEdit::singleline(&mut self.search).hint_text(tr("Search, for example drift or soldering")).desired_width(320.0));
            ui.checkbox(&mut s.no_solder, tr("Without soldering"));
        });
        let mut found = mods::find(self.pad, self.group, &self.search);
        found.retain(|m| !s.no_solder || m.skill != Skill::Solder);
        s.sort.apply(&mut found);
        if found.is_empty() {
            muted(ui, "Nothing found. Try another word or another controller.");
        }
        let w = ui.available_width();
        let columns = (w / 330.0).floor().clamp(1.0, 4.0);
        let width = ((w - GAP * (columns - 1.0)) / columns).floor();
        let mut wish = None;
        // One block for each heading.
        for block in found.chunk_by(|a, b| s.sort.heading(a) == s.sort.heading(b)) {
            if let Some(heading) = s.sort.heading(block[0]) {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(heading).font(semibold(18.0)));
                    ui.label(RichText::new(block.len().to_string()).size(14.0).color(pal().muted));
                });
            }
            for line in block.chunks(columns as usize) {
                // Cards in one line are as tall as the longest text needs.
                let height = line.iter().map(|m| height(ui, m, width)).fold(0.0, f32::max);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for m in line {
                        if tile(ui, vec2(width, height), m) {
                            wish = m.check;
                        }
                    }
                });
            }
        }
        muted(ui, "The difficulty from 1 to 10 is an estimate for somebody who does it for the first time. It leans on the ratings of repair guides.");
        muted(ui, "Opening a controller usually ends its warranty. PadVoid explains and measures, but the screwdriver is yours.");
        wish
    }
}

const PICTURE: f32 = 58.0;

fn pads(m: &Mod) -> String {
    if m.pads.len() == Kind::ALL.len() {
        return "Every controller".into();
    }
    m.pads.iter().map(|p| p.name()).collect::<Vec<_>>().join(", ")
}

fn height(ui: &Ui, m: &Mod, width: f32) -> f32 {
    let inner = width - 36.0;
    let tall = |text: &str, w: f32, font: FontId| ui.painter().layout(tr(text), font, Color32::WHITE, w).size().y;
    let beside = inner - PICTURE - 12.0;
    let head = tall(m.name, beside, semibold(15.5)) + 44.0 + tall(&pads(m), beside, regular(12.5));
    head.max(PICTURE) + tall(m.what, inner, regular(13.5)) + tall(m.care, inner - 16.0, regular(13.0)) + if m.check.is_some() { 30.0 } else { 0.0 } + 54.0
}

/// Returns true if the user wants to test it.
fn tile(ui: &mut Ui, size: Vec2, m: &Mod) -> bool {
    let k = pal();
    let mut test = false;
    let bottom = ui.cursor().top() + size.y;
    card(ui, size, "", |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(PICTURE), Sense::hover());
            mod_pictures::draw(ui.painter(), r, m.picture);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(Label::new(RichText::new(m.name).font(semibold(15.5))).wrap());
                level(ui, m);
                ui.label(RichText::new(format!("{} · {}", tr(m.skill.name()), tr(m.time()))).size(12.5).color(k.muted));
                ui.add(Label::new(RichText::new(pads(m)).size(12.5).color(k.muted)).wrap());
            });
        });
        ui.add(Label::new(RichText::new(m.what).size(13.5)).wrap());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 17.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 3.0, mix(k.error, k.muted, 0.35));
            muted(ui, m.care);
        });
        if let Some(check) = m.check {
            // All buttons of a line sit at the same height.
            let r = Rect::from_min_size(pos2(ui.max_rect().left(), bottom - 15.0 - 24.0), vec2(ui.available_width(), 24.0));
            let mut line = ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)));
            test = line.link(RichText::new(check.name()).size(13.5).color(k.accent_hi)).clicked();
        }
    });
    test
}

/// Ten small steps that fill up with the difficulty, the number and a word.
fn level(ui: &mut Ui, m: &Mod) {
    let k = pal();
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = 18.0;
        ui.spacing_mut().item_spacing.x = 8.0;
        let (r, _) = ui.allocate_exact_size(vec2(69.0, 18.0), Sense::hover());
        // The harder it is, the more the color leans towards the warning color, but only a little.
        let c = mix(k.accent, k.error, (f32::from(m.level) - 4.0).max(0.0) / 6.0 * 0.6);
        for i in 0..10u8 {
            let bar = Rect::from_min_size(pos2(r.left() + f32::from(i) * 7.0, r.center().y - 4.0), vec2(5.0, 8.0));
            ui.painter().rect_filled(bar, 1.5, if i < m.level { c } else { k.line });
        }
        ui.label(RichText::new(format!("{}/10", m.level)).font(semibold(12.5)).color(k.text));
        ui.add(Label::new(RichText::new(m.difficulty()).size(12.5).color(k.text)).truncate());
    });
}

fn shops(ui: &mut Ui) {
    let k = pal();
    let w = ui.available_width();
    let columns = if w > 900.0 { 3 } else { 2 };
    let width = ((w - GAP * (columns as f32 - 1.0)) / columns as f32).floor();
    for line in PLACES.chunks(columns) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (name, url, text) in line {
                card(ui, vec2(width, 116.0), "", |ui| {
                    ui.hyperlink_to(RichText::new(*name).font(semibold(16.0)).color(k.accent_hi), *url);
                    muted(ui, text);
                });
            }
        });
    }
    section(ui, "Good questions for a seller", |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        for (question, why) in QUESTIONS {
            ui.add_space(5.0);
            ui.add(Label::new(RichText::new(question).font(semibold(14.0))).wrap());
            muted(ui, why);
        }
    });
    muted(ui, "PadVoid is not connected to these shops and gets nothing from them. The links open in your browser.");
}

fn steps(ui: &mut Ui) {
    let k = pal();
    let w = ui.available_width();
    let columns = if w > 1000.0 { 4 } else { 2 };
    let width = ((w - GAP * (columns as f32 - 1.0)) / columns as f32).floor();
    for (line, steps) in STEPS.chunks(columns).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (i, (title, text)) in steps.iter().enumerate() {
                card(ui, vec2(width, if columns == 4 { 184.0 } else { 152.0 }), "", |ui| {
                    ui.label(RichText::new((line * columns + i + 1).to_string()).font(semibold(24.0)).color(k.accent));
                    ui.add(Label::new(RichText::new(*title).font(semibold(14.5))).wrap());
                    muted(ui, text);
                });
            }
        });
    }
    section(ui, "In tournaments", |ui| {
        muted(ui, "Mods that do what a hand could do are usually fine. One press must stay one input, so turbo and macros are out. For Smash there is a common proposal for controller rules since 2024, and many events use it, but every organizer decides for their own event.");
    });
    super::smash_tab::sources(
        ui,
        &[
            ("SmashWiki, controller mods", "https://www.ssbwiki.com/Controller_modification"),
            ("PhobGCC", "https://phobgcc.com"),
            ("iFixit about TMR", "https://www.ifixit.com/News/115707/tmi-about-tmr"),
            ("iFixit, D-pad tape", "https://www.ifixit.com/Guide/How+to+Fix+D-Pad+Sensitivity+on+Switch+Pro+Controller/124493"),
        ],
    );
}

/// The values of the controller right now.
fn read(d: &Device) -> Reading {
    let rate = d.live().rate.summary(Instant::now());
    let l = d.live();
    Reading {
        day: mods::day(Date::today()),
        rate: (rate.samples > 200 && rate.overall_hz > 0.0).then_some(rate.overall_hz),
        sticks: [StickReading::of(&l.left), StickReading::of(&l.right)],
        triggers: l.trigger_max,
    }
}

fn compare(ui: &mut Ui, d: Option<&Device>, s: &mut Settings) -> Option<Check> {
    let Some(d) = d else {
        section(ui, "Before and after", |ui| {
            muted(ui, "Connect the controller that you want to change. PadVoid then saves its values, and shows later what became better.");
        });
        return None;
    };
    let k = pal();
    let mut wish = None;
    let now = read(d);
    let key = d.info.model_key();
    let before = s.before.get(&key).cloned();
    section(ui, &d.info.name, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        muted(ui, "Turn each stick around its edge in the ring test, let it snap back a few times from every side, and press both triggers fully. Then save. After the mod, do the same again and look here.");
        ui.horizontal_wrapped(|ui| {
            if ui.add(primary("Save as before").min_size(vec2(130.0, 34.0))).clicked() {
                s.before.insert(key.clone(), now.clone());
            }
            if ui.add(Button::new("Test the sticks").min_size(vec2(130.0, 34.0))).clicked() {
                wish = Some(Check::Sticks);
            }
            if before.is_some() && ui.add(Button::new("Forget").min_size(vec2(90.0, 34.0))).clicked() {
                s.before.remove(&key);
            }
        });
    });
    let old = before.unwrap_or_default();
    section(ui, &if old.day.is_empty() { "Nothing saved yet".to_owned() } else { format!("Saved on {}", old.day) }, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let w = ui.available_width();
        let columns = [0.0, w * 0.44, w * 0.61, w * 0.78];
        let line = |ui: &mut Ui, cells: [(&str, Color32); 4], strong: bool| {
            let (r, _) = ui.allocate_exact_size(vec2(w, 27.0), Sense::hover());
            let p = ui.painter();
            for ((text, c), x) in cells.into_iter().zip(columns) {
                let font = if strong { semibold(13.5) } else { regular(13.5) };
                p.text(pos2(r.left() + x, r.center().y), Align2::LEFT_CENTER, tr(text), font, c);
            }
            p.hline(r.x_range(), r.bottom(), Stroke::new(1.0, k.line));
        };
        line(ui, [("", k.muted), ("Before", k.muted), ("Now", k.muted), ("Difference", k.muted)], true);
        let mut value = |name: &str, a: Option<f32>, b: Option<f32>, unit: &str, digits: usize, margin: f32, more: bool| {
            let show = |v: Option<f32>| v.map_or("Not measured".to_owned(), |v| format!("{v:.digits$} {unit}"));
            let (text, c) = match (a, b) {
                (Some(a), Some(b)) => match change(a, b, margin, more) {
                    Change::Same => ("The same".to_owned(), k.muted),
                    Change::Better => (format!("Better by {:.digits$} {unit}", (b - a).abs()), k.accent_hi),
                    Change::Worse => (format!("Worse by {:.digits$} {unit}", (b - a).abs()), mix(k.error, k.muted, 0.2)),
                },
                _ => (String::new(), k.muted),
            };
            line(ui, [(name, k.text), (&show(a), if a.is_some() { k.text } else { k.muted }), (&show(b), if b.is_some() { k.text } else { k.muted }), (&text, c)], false);
        };
        value("Polling rate", old.rate, now.rate, "Hz", 0, now.rate.unwrap_or(0.0) * 0.05, true);
        let share = |v: Option<f32>| v.map(|v| v * 100.0);
        for (i, side) in ["Left stick", "Right stick"].into_iter().enumerate() {
            let (a, b) = (old.sticks[i], now.sticks[i]);
            value(&format!("{side}: off center after release"), share(a.rest), share(b.rest), "%", 1, 1.0, false);
            value(&format!("{side}: way to the edge"), share(a.reach), share(b.reach), "%", 1, 1.5, true);
            value(&format!("{side}: uneven circle"), share(a.uneven), share(b.uneven), "%", 1, 0.7, false);
            value(&format!("{side}: snapback"), share(a.snapback), share(b.snapback), "%", 1, 3.0, false);
        }
        let pressed = |v: f32| Some(v * 100.0).filter(|v| *v > 1.0);
        for (i, side) in ["Left trigger", "Right trigger"].into_iter().enumerate() {
            value(&format!("{side}: furthest value"), pressed(old.triggers[i]), pressed(now.triggers[i]), "%", 0, 1.5, true);
        }
    });
    muted(ui, "Small differences are normal, because no two rounds with a thumb are the same. PadVoid only speaks of a change when it is larger than that.");
    wish
}
