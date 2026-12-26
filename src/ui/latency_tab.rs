//! The latency tests. See [`crate::latency`] and [`crate::mic`] for what each one covers.

use super::live_tab::Scene;
use super::theme::*;
use crate::gamepadla::Timing;
use crate::hub::{Device, Snapshot};
use crate::latency::{Comparison, DisplayDelay, Event, FlickLog, Phase, Reaction, ReportWait, Stats, median};
use crate::metrics::{Live, Press};
use crate::mic::{Part, Recorder, SoundTest};
use crate::stick::{Flick, StickTracker};
use eframe::egui::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct LatencyTab {
    display: DisplayDelay,
    reaction: Reaction,
    comparison: Comparison,
    compare_sticks: bool,
    other: Option<String>,
    opened: Option<Instant>,
    flicks: FlickLog,
    sound: SoundTest,
    recorder: Option<Recorder>,
    problem: Option<String>,
}

/// Enough samples for a median that a few bad ones cannot move.
const ENOUGH: usize = 10;

fn big(ui: &mut Ui, text: String) {
    ui.label(RichText::new(text).font(semibold(30.0)).color(pal().accent_hi));
}

fn spread(s: &Stats) -> String {
    format!("{:.1} to {:.1} ms over {}", s.min, s.max, if s.n == 1 { "1 press".into() } else { format!("{} presses", s.n) })
}

/// The newest flick of either stick. The sum of both counters still grows with every flick.
fn newest_flick(left: &StickTracker, right: &StickTracker) -> Option<Flick> {
    let seq = left.flick.map_or(0, |f| f.seq) + right.flick.map_or(0, |f| f.seq);
    [left.flick, right.flick].into_iter().flatten().max_by_key(|f| f.at).map(|f| Flick { seq, ..f })
}

fn newest_crossing(left: &StickTracker, right: &StickTracker) -> Option<Event> {
    let all = [left.crossing, right.crossing];
    let seq = all.iter().flatten().map(|c| c.0).sum();
    all.into_iter().flatten().map(|c| c.1).max().map(|at| Event { seq, at })
}

impl LatencyTab {
    pub fn frame_drawn(&mut self, press: Option<Press>, now: Instant) {
        // The first frames after opening the window or switching controllers are slow and say
        // nothing about normal use.
        let opened = *self.opened.get_or_insert(now);
        if now.saturating_duration_since(opened) > Duration::from_secs(1) {
            self.display.frame_drawn(press, now);
        }
    }

    /// The microphone must not stay open when nobody looks at the test.
    pub fn leave(&mut self) {
        self.recorder = None;
    }

    pub fn show(&mut self, ui: &mut Ui, x: &Scene, d: &Arc<Device>, snap: &Snapshot) {
        let v = x.v;
        let w = ui.available_width();
        let flick = newest_flick(&v.left, &v.right);
        self.flicks.update(flick);
        if let Some(r) = &self.recorder {
            let heard = r.take();
            self.sound.update(v.now, flick, v.press.map(Event::from), heard.into_iter());
            if let Some(e) = r.error() {
                self.problem = Some(e);
                self.recorder = None;
            }
        }
        muted(
            ui,
            "Software cannot see the moment your thumb moves, so no program can measure the full delay by itself. \
             These tests measure the parts that can be measured. The microphone and camera tests get closest.",
        );
        let third = ((w - GAP * 2.0) / 3.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(third, 190.0), "Wait for the next report", |ui| {
                match ReportWait::from_rate(&v.rate) {
                    Some(r) => {
                        big(ui, format!("{:.2} ms", r.average_ms));
                        ui.label(format!("{:.2} ms at worst", r.worst_ms));
                    }
                    None => big(ui, "Move a stick".into()),
                }
                muted(ui, "How long an input waits inside the controller, calculated from its polling rate.");
            });
            card(ui, vec2(third, 190.0), "PadVoid display delay", |ui| {
                match self.display.stats() {
                    Some(s) => {
                        big(ui, format!("{:.1} ms", s.mean));
                        ui.label(spread(&s));
                    }
                    None => big(ui, "Press a button".into()),
                }
                muted(ui, "From the report reaching this app to the drawn frame. Excludes graphics card and monitor.");
            });
            card(ui, vec2(w - (third + GAP) * 2.0, 190.0), "Camera test", |ui| {
                let recent = |at: Instant| v.now.saturating_duration_since(at) < Duration::from_millis(120);
                let on = v.press.is_some_and(|p| recent(p.at)) || flick.is_some_and(|f| recent(f.at));
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
                let k = pal();
                ui.painter().rect(r, k.control_radius, if on { Color32::WHITE } else { Color32::BLACK }, Stroke::new(1.0, k.line), StrokeKind::Inside);
                muted(ui, "Film your thumb and this box in slow motion. It flashes for presses and full tilts. At 240 fps, each frame in between is 4.2 ms.");
            });
        });
        ui.add_space(GAP - 8.0);
        let half = ((w - GAP) / 2.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(half, 410.0), "Stick delay by sound", |ui| self.microphone(ui, x));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = GAP;
                let lab = x.s.parts.lab;
                let h = if lab { 410.0 - 186.0 - GAP } else { 410.0 };
                if lab {
                    card(ui, vec2(w - GAP - half, 186.0), "Measured in the lab", |ui| self.lab(ui, x));
                }
                card(ui, vec2(w - GAP - half, h), "Center to edge", |ui| self.flick(ui, v));
            });
        });
        ui.add_space(GAP - 8.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(half, 350.0), "Compare two controllers", |ui| self.compare(ui, d, v, snap));
            card(ui, vec2(w - GAP - half, 350.0), "Reaction test", |ui| self.react(ui, v));
        });
    }

    fn microphone(&mut self, ui: &mut Ui, x: &Scene) {
        let Some(r) = &self.recorder else {
            muted(
                ui,
                "Your microphone hears the stick hit its rim, and PadVoid measures how much later the controller \
                 reports full tilt. A button press is timed the same way, which cancels out the microphone's own delay.",
            );
            muted(ui, "Hold the controller close to the microphone in a quiet room. Sound is analyzed live. It is not stored or sent.");
            if self.sound.stick.is_empty() {
                ui.add_space(6.0);
            } else {
                self.sound_result(ui, x);
            }
            if let Some(p) = &self.problem {
                ui.add(Label::new(RichText::new(p).color(pal().error)).wrap());
            }
            if ui.add(primary("Turn on the microphone")).clicked() {
                self.sound = SoundTest::default();
                self.problem = None;
                match Recorder::start() {
                    Ok(r) => self.recorder = Some(r),
                    Err(e) => self.problem = Some(e),
                }
            }
            return;
        };
        let name = r.name.clone();
        let mut stop = false;
        ui.horizontal(|ui| {
            for (part, text, n) in [
                (Part::Stick, "1. Flick the stick", self.sound.stick.len()),
                (Part::Button, "2. Press a button", self.sound.button.len()),
            ] {
                if choice(ui, self.sound.part == part, &format!("{text} ({n})"), 0.0) {
                    self.sound.part = part;
                }
            }
            stop = ui.button("Stop").clicked();
        });
        let count = match self.sound.part {
            Part::Stick => self.sound.stick.len(),
            Part::Button => self.sound.button.len(),
        };
        muted(ui, match self.sound.part {
            Part::Stick => "Flick a stick quickly so that it clicks against its rim, then let it return. Repeat 10 times or more.",
            Part::Button => "Hit a face button sharply, 10 times or more, at the same distance from the microphone.",
        });
        if count < ENOUGH && self.sound.missed > 5 && self.sound.missed as usize > count {
            muted(ui, "Many movements had no clear sound. Move closer to the microphone or raise its volume in Windows.");
        }
        self.sound_result(ui, x);
        ui.add(Label::new(RichText::new(format!("Listening with {name}")).size(12.5).color(pal().muted)).truncate());
        if stop {
            self.recorder = None;
        }
    }

    fn sound_result(&self, ui: &mut Ui, x: &Scene) {
        let s = &self.sound;
        let lab = x.lab.report().and_then(|r| r.for_link(x.info.link)).and_then(|l| l.button);
        let enough = s.stick.len() >= ENOUGH && s.button.len() >= ENOUGH;
        match (s.estimate(lab.map(|b| b.avg)).filter(|_| enough), s.stick_minus_button().filter(|_| enough)) {
            (Some(total), Some(more)) => {
                big(ui, format!("{total:.1} ms"));
                ui.label(format!("Estimated stick delay. The stick arrives {:.1} ms {} than a button.", more.abs(), if more >= 0.0 { "later" } else { "earlier" }));
            }
            (None, Some(more)) => {
                big(ui, format!("{more:+.1} ms"));
                ui.label("Stick compared with a button. Positive means that the stick is slower.");
            }
            _ => {
                big(ui, median(&s.stick).map_or("–".into(), |m| format!("{m:.1} ms")));
                muted(ui, "Raw value that still contains the microphone's delay. Finish both steps for a result.");
            }
        }
    }

    fn lab(&self, ui: &mut Ui, x: &Scene) {
        ui.spacing_mut().item_spacing.y = 4.0;
        let Some(r) = x.lab.report() else {
            muted(ui, &x.lab.note());
            return;
        };
        let Some(l) = r.for_link(x.info.link).or(r.latency.first()) else {
            muted(ui, &format!("Gamepadla has a page for {} but no latency test.", r.name));
            return;
        };
        let show = |t: Option<Timing>| match t {
            Some(t) => format!("{:.1} ms  ({:.1} to {:.1})", t.avg, t.min, t.max),
            None => "Not tested".into(),
        };
        row(ui, "Stick delay", show(l.stick));
        row(ui, "Button delay", show(l.button));
        row(ui, "Tested over", format!("{}, {}", l.link, l.mode));
        ui.hyperlink_to(format!("{} on gamepadla.com", r.name), &r.url);
        if r.for_link(x.info.link).is_none() {
            muted(ui, "Your connection type was not tested.");
        } else {
            muted(ui, "From full tilt or press to the PC, for this model. Not measured on your unit.");
        }
    }

    fn flick(&mut self, ui: &mut Ui, v: &super::View) {
        ui.spacing_mut().item_spacing.y = 4.0;
        match self.flicks.fastest() {
            Some(f) => {
                big(ui, format!("{f:.1} ms"));
                let middle = median(&self.flicks.travel_ms).unwrap_or(f);
                let reports = median(&self.flicks.reports).unwrap_or(0.0);
                ui.label(format!("Fastest of {}. Typical {middle:.1} ms over {reports:.0} reports.", self.flicks.travel_ms.len()));
                if let Some(b) = v.left.back.or(v.right.back) {
                    row(ui, "Last return to center", format!("{:.1} ms", b.as_secs_f32() * 1000.0));
                }
            }
            None => big(ui, "Flick a stick".into()),
        }
        muted(ui, "Time from the first movement to 99% tilt. Includes your thumb, so the fastest try counts. Smoothing in the controller makes it longer.");
    }

    fn compare(&mut self, ui: &mut Ui, d: &Arc<Device>, v: &super::View, snap: &Snapshot) {
        let others: Vec<&Arc<Device>> = snap.devices.iter().filter(|x| x.info.key != d.info.key).collect();
        if others.is_empty() {
            muted(ui, "Connect a second controller. Press a button or push a stick on both at the same moment, and this shows which one reaches the PC first.");
            return;
        }
        let selected = others.iter().find(|x| Some(&x.info.key) == self.other.as_ref()).copied().unwrap_or(others[0]);
        let mut pick = selected.info.key.clone();
        ComboBox::from_id_salt("other").width(ui.available_width()).selected_text(selected.info.name.as_str()).show_ui(ui, |ui| {
            for o in &others {
                ui.selectable_value(&mut pick, o.info.key.clone(), o.info.name.as_str());
            }
        });
        let before = self.compare_sticks;
        ui.horizontal(|ui| {
            for (sticks, text) in [(false, "Buttons"), (true, "Sticks")] {
                if choice(ui, self.compare_sticks == sticks, text, 92.0) {
                    self.compare_sticks = sticks;
                }
            }
        });
        if self.other.as_ref() != Some(&pick) || before != self.compare_sticks {
            self.comparison = Comparison::default();
            self.other = Some(pick);
        }
        let event = |l: &Live| if self.compare_sticks { newest_crossing(&l.left, &l.right) } else { l.last_press.map(Event::from) };
        let own = if self.compare_sticks { newest_crossing(&v.left, &v.right) } else { v.press.map(Event::from) };
        self.comparison.update(own, event(&selected.live()));
        match self.comparison.stats() {
            Some(s) => {
                // Positive means that the other controller arrived later.
                let (winner, by) = if s.mean >= 0.0 { (&d.info.name, s.mean) } else { (&selected.info.name, -s.mean) };
                big(ui, format!("{by:.1} ms"));
                let verdict = if s.is_clear() { format!("{winner} arrives earlier on average") } else { "No clear difference".into() };
                ui.add(Label::new(verdict).wrap());
                row(ui, "Pairs", format!("{}, spread ± {:.1} ms", s.n, s.deviation));
                if s.n < ENOUGH {
                    muted(ui, "Do at least 10 pairs before you trust the average.");
                }
                if ui.button("Start over").clicked() {
                    self.comparison = Comparison::default();
                }
            }
            None if self.compare_sticks => {
                big(ui, "Push both".into());
                muted(ui, "Press the two sticks against each other and push them the same way. The moment each one passes half tilt is compared.");
            }
            None => {
                big(ui, "Press both".into());
                muted(ui, "Push the two controllers together so that one press hits a button on each. Uneven presses add error, so repeat it.");
            }
        }
    }

    fn react(&mut self, ui: &mut Ui, v: &super::View) {
        self.reaction.update(v.press, v.now);
        let k = pal();
        let (fill, text, ink) = match self.reaction.phase {
            Phase::Idle if self.reaction.results.is_empty() => (k.raised, "Click to start", k.text),
            Phase::Idle => (k.raised, "Click to go again", k.text),
            Phase::Armed { .. } => (k.bg, "Wait for the flash", k.text),
            Phase::Go { .. } => (k.button, "Press now", k.on_button),
            Phase::TooEarly => (k.raised, "Too early. Click to try again", k.text),
        };
        let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 128.0), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
        ui.painter().rect(r, k.control_radius, fill, Stroke::new(1.0, if response.hovered() { k.accent } else { k.line }), StrokeKind::Inside);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, text, semibold(18.0), ink);
        if response.clicked() {
            self.reaction.arm(Instant::now());
        }
        match (self.reaction.results.last(), self.reaction.stats()) {
            (Some(last), Some(s)) => {
                big(ui, format!("{last:.0} ms"));
                row(ui, "Average", format!("{:.0} ms over {}", s.mean, s.n));
                row(ui, "Best", format!("{:.0} ms", s.min));
            }
            _ => {
                muted(ui, "Press any controller button when the box lights up.");
            }
        }
        muted(ui, "Includes your own reaction time and the monitor. Use it to compare setups.");
    }
}
