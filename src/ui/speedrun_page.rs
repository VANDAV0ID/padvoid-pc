//! The page for speedrunning: how to begin, exact times from videos, the words of
//! runners and useful links.

use super::words::{Button, Label, RichText, tr};
use super::theme::*;
use crate::speedrun::{self, METHODS, READY, Retime, STEPS, SYSTEMS, Settings, TOOLS, clock, parse_frame, trim};
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RunView {
    #[default]
    Start,
    Times,
    Words,
    Tools,
}

impl RunView {
    pub const ALL: [(Self, &'static str); 4] = [
        (Self::Start, "Getting started"),
        (Self::Times, "Exact times"),
        (Self::Words, "Glossary"),
        (Self::Tools, "Tools"),
    ];
}

/// What the user wants from other parts of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Viewer,
    Latency,
    Sticks,
    Live,
}

pub struct SpeedrunPage {
    pub view: RunView,
    search: String,
    system: usize,
    frames: String,
    video: usize,
    start: String,
    end: String,
    loads: Vec<[String; 2]>,
}

impl Default for SpeedrunPage {
    fn default() -> Self {
        Self::new(RunView::Start)
    }
}

impl SpeedrunPage {
    pub fn new(view: RunView) -> Self {
        Self {
            view,
            search: String::new(),
            system: 0,
            frames: "1".into(),
            video: 0,
            start: String::new(),
            end: String::new(),
            loads: Vec::new(),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, s: &mut Settings) -> Option<Wish> {
        let mut wish = None;
        ui.label(RichText::new("Speedrunning").font(semibold(25.0)));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (view, name) in RunView::ALL {
                if choice(ui, self.view == view, name, 118.0) {
                    self.view = view;
                }
            }
        });
        ui.add_space(2.0);
        ScrollArea::vertical().id_salt(self.view as u8).auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            ui.spacing_mut().item_spacing.y = GAP - 4.0;
            match self.view {
                RunView::Start => wish = getting_started(ui, s),
                RunView::Times => self.times(ui),
                RunView::Words => self.words(ui),
                RunView::Tools => tools(ui),
            }
            ui.add_space(18.0);
        });
        wish
    }

    fn times(&mut self, ui: &mut Ui) {
        let k = pal();
        let w = ui.available_width();
        let third = ((w - GAP * 2.0) / 3.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (short, name, text) in METHODS {
                card(ui, vec2(third, 158.0), &format!("{short}: {name}"), |ui| muted(ui, text));
            }
        });
        let half = ((w - GAP) / 2.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            ui.vertical(|ui| {
                ui.set_width(half);
                section(ui, "Measure a run from its video", |ui| self.retime(ui));
            });
            ui.vertical(|ui| {
                ui.set_width(half);
                section(ui, "Frames and time", |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    system_menu(ui, "system", &mut self.system);
                    let fps = SYSTEMS[self.system].1;
                    ui.horizontal(|ui| {
                        ui.add(TextEdit::singleline(&mut self.frames).desired_width(130.0));
                        ui.label(tr("frames or a time"));
                    });
                    match parse_frame(&self.frames, fps) {
                        Some(n) => {
                            ui.label(RichText::new(clock(n as f64 / fps, 3)).font(semibold(30.0)).color(k.accent_hi));
                            row(ui, "Frames", n.to_string());
                            row(ui, "Milliseconds", format!("{:.2}", n as f64 * 1000.0 / fps));
                        }
                        None => {
                            muted(ui, "Write a number of frames such as 7, or a time such as 1:23.45.");
                        }
                    }
                    row(ui, "Frames per second", trim(fps));
                    row(ui, "One frame", format!("{:.3} ms", 1000.0 / fps));
                });
                section(ui, "How often consoles draw", |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (name, fps) in &SYSTEMS[5..19] {
                        row(ui, name, format!("{} Hz", trim(*fps)));
                    }
                    muted(ui, "PAL versions of old games often run slower, so many leaderboards list them on their own.");
                });
            });
        });
        super::smash_tab::sources(
            ui,
            &[("TASVideos, frame rates", "https://tasvideos.org/PlatformFramerates"), ("LiveSplit", "https://livesplit.org"), ("Speed Demos Archive, rules", "https://speeddemosarchive.com")],
        );
    }

    fn retime(&mut self, ui: &mut Ui) {
        let k = pal();
        ui.spacing_mut().item_spacing.y = 8.0;
        muted(ui, "Find the first and the last frame that the rules name. Write them as frame numbers or as times. On YouTube, stop at the frame, right-click the video, choose \"Copy debug info\" and paste it here.");
        system_menu(ui, "video", &mut self.video);
        let fps = SYSTEMS[self.video].1;
        let field = |ui: &mut Ui, name: &str, text: &mut String| {
            ui.horizontal(|ui| {
                cell(ui, 64.0, 26.0, RichText::new(name).color(k.muted));
                ui.add(TextEdit::singleline(text).desired_width(150.0).hint_text(tr("754 or 0:12.57")));
                let n = parse_frame(text, fps);
                // A pasted text is long, so only its frame stays.
                if let Some(n) = n.filter(|_| text.trim_start().starts_with('{')) {
                    *text = n.to_string();
                }
                match n {
                    Some(n) => ui.label(RichText::new(format!("frame {n}")).color(k.muted)),
                    None if text.is_empty() => ui.label(tr("")),
                    None => ui.label(RichText::new("not a time").color(k.error)),
                };
                n
            })
            .inner
        };
        let start = field(ui, "Start", &mut self.start);
        let end = field(ui, "End", &mut self.end);
        let mut loads = Some(0);
        let mut remove = None;
        for (i, [a, b]) in self.loads.iter_mut().enumerate() {
            ui.separator();
            let from = field(ui, "Load from", a);
            let to = field(ui, "to", b);
            loads = match (loads, from, to) {
                (Some(l), Some(a), Some(b)) if b >= a => Some(l + b - a),
                _ => None,
            };
            if ui.link(tr("Remove this loading screen")).clicked() {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            self.loads.remove(i);
        }
        if self.loads.len() < 40 && ui.button(tr("Take out a loading screen")).clicked() {
            self.loads.push(Default::default());
        }
        let Some((start, end)) = start.zip(end) else { return };
        let Some(loads) = loads else {
            muted(ui, "A loading screen still needs its start and its end.");
            return;
        };
        if end <= start || loads > end - start {
            ui.label(RichText::new("The end has to come after the start.").color(k.error));
            return;
        }
        let r = Retime { start, end, fps, loads };
        ui.label(RichText::new(clock(if loads > 0 { r.without_loads() } else { r.with_loads() }, 3)).font(semibold(34.0)).color(k.accent_hi));
        if loads > 0 {
            row(ui, "With loading screens", clock(r.with_loads(), 3));
        }
        muted(ui, &r.note());
        if ui.button(tr("Copy this text")).clicked() {
            ui.ctx().copy_text(r.note());
        }
    }

    fn words(&mut self, ui: &mut Ui) {
        let k = pal();
        ui.add(TextEdit::singleline(&mut self.search).hint_text(tr("Search, for example RNG or skip")).desired_width(320.0));
        let found = speedrun::words(&self.search);
        section(ui, &format!("{} words", found.len()), |ui| {
            let columns = if ui.available_width() > 700.0 { 2 } else { 1 };
            let width = (ui.available_width() - 24.0 * (columns as f32 - 1.0)) / columns as f32;
            let rows = found.len().div_ceil(columns);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                for list in found.chunks(rows.max(1)) {
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for (word, text) in list {
                            ui.label(RichText::new(*word).font(semibold(14.0)).color(k.accent_hi));
                            muted(ui, text);
                            ui.add_space(7.0);
                        }
                    });
                }
            });
        });
    }
}

fn system_menu(ui: &mut Ui, id: &str, at: &mut usize) {
    ComboBox::from_id_salt(id).width(300.0).height(420.0).selected_text(tr(SYSTEMS[*at].0)).show_ui(ui, |ui| {
        for (i, (name, fps)) in SYSTEMS.iter().enumerate() {
            ui.selectable_value(at, i, tr(format!("{name}, {}", trim(*fps))));
        }
    });
}

fn getting_started(ui: &mut Ui, s: &mut Settings) -> Option<Wish> {
    let k = pal();
    let w = ui.available_width();
    let mut wish = None;
    let columns = if w > 1000.0 { 4 } else { 2 };
    let width = ((w - GAP * (columns as f32 - 1.0)) / columns as f32).floor();
    for (line, steps) in STEPS.chunks(columns).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (i, (title, text)) in steps.iter().enumerate() {
                card(ui, vec2(width, if columns == 4 { 212.0 } else { 172.0 }), "", |ui| {
                    ui.label(RichText::new((line * columns + i + 1).to_string()).font(semibold(24.0)).color(k.accent));
                    ui.add(Label::new(RichText::new(*title).font(semibold(14.5))).wrap());
                    muted(ui, text);
                });
            }
        });
    }
    let left = ((w - GAP) * 0.56).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.vertical(|ui| {
            ui.set_width(left);
            let done = (0..READY.len()).filter(|i| s.ready >> i & 1 == 1).count();
            section(ui, &format!("Before a run: {done} of {}", READY.len()), |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                // The empty boxes need a line on dark cards.
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.5, k.rim);
                for (i, (name, hint)) in READY.iter().enumerate() {
                    let mut on = s.ready >> i & 1 == 1;
                    if ui.checkbox(&mut on, tr(*name)).on_hover_text(tr(if hint.is_empty() { *name } else { *hint })).changed() {
                        s.ready = s.ready & !(1 << i) | u32::from(on) << i;
                    }
                }
                if done > 0 && ui.link(tr("Clear the list")).clicked() {
                    s.ready = 0;
                }
            });
        });
        ui.vertical(|ui| {
            ui.set_width(w - GAP - left);
            ui.spacing_mut().item_spacing.y = GAP;
            section(ui, "How PadVoid helps", |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let mut line = |ui: &mut Ui, name: &str, text: &str, to: Wish| {
                    ui.horizontal(|ui| {
                        if ui.add_sized([142.0, 30.0], Button::new(name)).clicked() {
                            wish = Some(to);
                        }
                        ui.add(Label::new(RichText::new(text).size(13.0).color(k.muted)).wrap());
                    });
                };
                line(ui, "Input viewer", "Shows your inputs in the video. Some leaderboards ask for that.", Wish::Viewer);
                line(ui, "Check the sticks", "Finds drift and weak angles before a run does.", Wish::Sticks);
                line(ui, "Measure the delay", "Compares cable, dongle and Bluetooth.", Wish::Latency);
                line(ui, "Count your mashing", "Presses per second for every button.", Wish::Live);
            });
            section(ui, "Controllers and rules", |ui| {
                muted(ui, "One press should be one input. Turbo, macros and scripts are forbidden nearly everywhere. Emulators, box controllers, adapters and remapped buttons depend on the game, so ask the moderators before a long grind. On a keyboard, look up the rules for Snap Tap and rapid trigger.");
            });
        });
    });
    wish
}

fn tools(ui: &mut Ui) {
    let k = pal();
    let w = ui.available_width();
    let columns = if w > 900.0 { 3 } else { 2 };
    let width = ((w - GAP * (columns as f32 - 1.0)) / columns as f32).floor();
    for line in TOOLS.chunks(columns) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (name, url, text) in line {
                card(ui, vec2(width, 132.0), "", |ui| {
                    ui.hyperlink_to(RichText::new(*name).font(semibold(16.0)).color(k.accent_hi), *url);
                    muted(ui, text);
                });
            }
        });
    }
    muted(ui, "PadVoid is not connected to these projects. The links open in your browser.");
}
