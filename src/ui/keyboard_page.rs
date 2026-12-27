//! The page for keyboards: a map of all keys, speed, the depth of Hall effect keys, habits that
//! matter in games, and a short guide.

use super::words::{Label, RichText, tr};
use super::parts::*;
use super::theme::*;
use crate::backend::Backend;
use crate::keys::{self, Depth, Key, KeyLive, Keyboard, PAIRS, Reader, Size, Socd};
use crate::latency::{DisplayDelay, Stats, median};
use crate::metrics::Press;
use crate::model::Link;
use eframe::egui::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum KeysView {
    #[default]
    Keys,
    Speed,
    Hall,
    Gaming,
    Port,
    Guide,
}

impl KeysView {
    const ALL: [(Self, &'static str); 6] = [
        (Self::Keys, "Keys"),
        (Self::Speed, "Speed & latency"),
        (Self::Hall, "Hall effect"),
        (Self::Gaming, "Gaming"),
        (Self::Port, "USB port"),
        (Self::Guide, "Guide"),
    ];
}

/// Many keyboards have their size in the name, such as "Wooting 80HE" or "K70 TKL".
fn guess_size(name: &str) -> Size {
    let n = name.to_ascii_uppercase();
    let has = |list: &[&str]| list.iter().any(|x| n.contains(x));
    if has(&["TKL", "80", "87", "TENKEYLESS"]) {
        Size::Tkl
    } else if has(&["75", "84"]) {
        Size::SeventyFive
    } else if has(&["65", "68", "67"]) {
        Size::SixtyFive
    } else if has(&["60", "61", "MINI"]) {
        Size::Sixty
    } else {
        Size::Full
    }
}

#[derive(Default)]
pub struct KeyboardPage {
    pub view: KeysView,
    chosen: Option<String>,
    names: HashMap<Key, String>,
    display: DisplayDelay,
    opened: Option<Instant>,
    versus: Versus,
}

pub struct Context<'a> {
    pub reader: &'a Reader,
    pub backend: &'a dyn Backend,
    /// The selected controller and its newest press, to compare with.
    pub pad: Option<(&'a str, Option<Press>)>,
    /// Show remarks about odd results.
    pub notes: bool,
}

impl KeyboardPage {
    pub fn new(view: KeysView) -> Self {
        Self { view, ..Default::default() }
    }

    pub fn leave(&mut self) {
        self.opened = None;
    }

    /// The name of a key as printed on the user's keyboard.
    pub fn name(&mut self, backend: &dyn Backend, key: Key) -> String {
        self.names
            .entry(key)
            .or_insert_with(|| {
                backend.key_name(key).or_else(|| keys::usual_name(key).map(str::to_owned)).unwrap_or_else(|| match key {
                    0x64..=0x6E => format!("F{}", key - 0x64 + 13),
                    _ => format!("Key {key:03X}"),
                })
            })
            .clone()
    }

    /// The keyboard to show: the one that was used last.
    fn pick(&mut self, reader: &Reader) -> Option<Arc<Keyboard>> {
        let all = reader.keyboards();
        let last = all.iter().filter_map(|k| Some((k.live().last_press()?.at, k))).max_by_key(|x| x.0).map(|x| x.1.info.key.clone());
        if let Some(l) = last {
            self.chosen = Some(l);
        }
        let real = |k: &&Arc<Keyboard>| !matches!(k.info.link, Some(Link::Virtual) | None);
        let chosen = all.iter().find(|k| Some(&k.info.key) == self.chosen.as_ref());
        // Before the first press: a keyboard whose depth is read, then real ones before receivers and
        // virtual ones, and then the fastest.
        let order = |k: &&Arc<Keyboard>| {
            let depth = reader.analog.load(Ordering::Relaxed) && k.info.is_wooting();
            (!depth, k.info.name.contains("Receiver"), std::cmp::Reverse(k.info.rate()))
        };
        let first = || all.iter().filter(real).min_by_key(order).or(all.first());
        chosen.or_else(first).cloned()
    }

    /// Call after every drawn frame.
    pub fn frame_drawn(&mut self, reader: &Reader, now: Instant) {
        let opened = *self.opened.get_or_insert(now);
        if now.saturating_duration_since(opened) > Duration::from_secs(1) {
            let press = self.pick(reader).and_then(|k| k.live().last_press());
            self.display.frame_drawn(press, now);
        }
    }

    /// True while something moves on the page.
    pub fn active(&self, reader: &Reader, now: Instant) -> bool {
        reader.depths().values().any(|d| d.now > 0.0)
            || reader.keyboards().iter().any(|k| {
                let l = k.live();
                !l.held.is_empty() || l.events.back().is_some_and(|e| now.saturating_duration_since(e.at) < Duration::from_secs(3))
            })
    }

    pub fn show(&mut self, ui: &mut Ui, x: &Context, s: &mut keys::Settings) {
        let now = Instant::now();
        let keyboard = self.pick(x.reader);
        // A copy, so that the thread that reads keys never waits for the drawing.
        let live = keyboard.as_ref().map(|k| k.live().clone()).unwrap_or_default();
        let info = keyboard.as_ref().map(|k| &k.info);
        let notes = if x.notes { crate::notes::keyboard(info, &live, now, |k| self.name(x.backend, k)) } else { Vec::new() };
        let reset = head(ui, "Keyboard", info, &notes, |ui| {
            let all = x.reader.keyboards();
            // With a Wooting keyboard, the depth is its own. The plugins of others do not say whose it is.
            let own = info.is_some_and(|i| i.is_wooting()) || !all.iter().any(|k| k.info.is_wooting());
            if x.reader.analog.load(Ordering::Relaxed) && own {
                chip(ui, "Key depth is read", true);
            }
            if all.len() > 1 {
                chip(ui, &format!("{} keyboards found, press a key to choose", all.len()), false);
            }
        });
        if reset {
            x.reader.reset();
            self.versus = Versus::default();
            self.display = DisplayDelay::default();
        }
        if let Some(p) = x.reader.problem() {
            ui.add(Label::new(RichText::new(p).color(pal().error)).wrap());
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (view, text) in KeysView::ALL {
                if choice(ui, self.view == view, text, 0.0) {
                    self.view = view;
                }
            }
        });
        ui.add_space(6.0);
        ScrollArea::vertical().id_salt(self.view as u8).auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            match self.view {
                KeysView::Keys => self.keys(ui, x, s, keyboard.as_deref(), &live, now),
                KeysView::Speed => self.speed(ui, x, keyboard.as_deref(), &live, now),
                KeysView::Hall => self.hall(ui, x, s, &live, now),
                KeysView::Gaming => self.gaming(ui, x, &live),
                KeysView::Port => port_view(ui, info, live.report_gap().map(|g| 1000.0 / g)),
                KeysView::Guide => guide(ui),
            }
            ui.add_space(18.0);
        });
    }

    fn keys(&mut self, ui: &mut Ui, x: &Context, s: &mut keys::Settings, k: Option<&Keyboard>, live: &KeyLive, now: Instant) {
        let guessed = guess_size(k.map_or("", |k| &k.info.name));
        let size = s.size.unwrap_or(guessed);
        // Keyboards for the US have the backslash there, the others something else.
        let iso_guess = live.stats.contains_key(&0x56) || self.name(x.backend, 0x2B) != "\\";
        let iso = s.iso.unwrap_or(iso_guess);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (z, text) in Size::ALL {
                if choice(ui, size == z, text, 0.0) {
                    s.size = (z != guessed).then_some(z);
                }
            }
            ui.add_space(12.0);
            for (i, text) in [(false, "ANSI"), (true, "ISO")] {
                if choice(ui, iso == i, text, 64.0) {
                    s.iso = Some(i);
                }
            }
        });
        let caps = keys::caps(size, iso);
        let depths: HashMap<Key, f32> = x.reader.depths().iter().filter(|d| d.1.now > 0.0).map(|(k, d)| (*k, d.now)).collect();
        let c = pal();
        let w = ui.available_width();
        let (columns, rows) = caps.iter().fold((0.0f32, 0.0f32), |a, c| (a.0.max(c.x + c.w), a.1.max(c.y + c.h)));
        let unit = ((w - 40.0) / columns).min(56.0).floor();
        let (r, _) = ui.allocate_exact_size(vec2(w, unit * rows + 40.0), Sense::hover());
        ui.painter().rect(r, c.radius, c.card, Stroke::new(1.0, c.line), StrokeKind::Inside);
        let origin = r.center() - vec2(columns, rows) * unit / 2.0;
        let mut tested = 0;
        for cap in &caps {
            let kr = Rect::from_min_size(origin + vec2(cap.x, cap.y) * unit, vec2(cap.w, cap.h) * unit).shrink(2.0);
            let stat = live.stats.get(&cap.key);
            let down = stat.is_some_and(|s| s.down.is_some());
            let used = stat.is_some_and(|s| s.count > 0);
            let worn = stat.is_some_and(|s| s.bounces > 1);
            tested += usize::from(used);
            let p = ui.painter();
            let fill = if down { c.button } else if used { mix(c.raised, c.accent, 0.22) } else { c.raised };
            let line = if worn { c.error } else if down { c.accent_hi } else if used { c.accent_dim } else { c.line };
            p.rect(kr, 6, fill, Stroke::new(if worn { 2.0 } else { 1.0 }, line), StrokeKind::Inside);
            if let Some(d) = depths.get(&cap.key).filter(|_| !down) {
                // The depth pushes the colour down from the top.
                let part = Rect::from_min_max(kr.min, pos2(kr.right(), lerp(kr.top()..=kr.bottom(), *d)));
                p.with_clip_rect(part).rect_filled(kr.shrink(1.0), 5, mix(c.raised, c.button, 0.75));
            }
            let name = self.name(x.backend, cap.key);
            let font = if name.chars().count() == 1 { semibold((unit * 0.36).min(17.0)) } else { regular((unit * 0.25).clamp(9.0, 12.5)) };
            let name = super::elided(ui, &name, font, if down { c.on_button } else { c.text }, kr.width() - 4.0);
            ui.painter().galley(kr.center() - name.size() / 2.0, name, c.text);
            if let Some(s) = stat.filter(|s| s.count > 0) {
                let mut text = if s.count == 1 { "1 press".to_owned() } else { format!("{} presses", s.count) };
                if let Some(h) = s.hold {
                    text += &format!("\nLast one held for {:.0} ms", ms(h));
                }
                if let Some(g) = s.shortest_gap {
                    text += &format!("\nFastest repeat {:.0} ms after the release", ms(g));
                }
                if s.bounces > 0 {
                    text += &format!("\n{} presses came less than {} ms after a release", s.bounces, keys::BOUNCE.as_millis());
                }
                ui.interact(kr, ui.unique_id().with(("key", cap.key)), Sense::hover()).on_hover_text(tr(text));
            }
        }
        let count = 6.0;
        let tw = ((ui.available_width() - 5.0 * GAP) / count).floor();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let size = vec2(tw, 74.0);
            tile(ui, size, "Keys tested", &format!("{tested} of {}", caps.len()), "Press every key once. Each one that arrives gets a color.");
            tile(ui, size, "Down now", &live.held.len().to_string(), "Keys that are held at this moment.");
            let most = "The most keys that arrived at the same time. Lay your hands flat on the keys to test it. Simple keyboards stop at 6 normal keys, or block some combinations.";
            tile(ui, size, "Most at once", &live.most.to_string(), most);
            tile(ui, size, "Presses", &live.total.to_string(), "All presses since the last reset.");
            tile(ui, size, "Per second", &format!("{}, best {}", live.per_second(now), live.peak), "Presses within the last second.");
            tile(ui, size, "Per minute", &live.per_minute(now).map_or("\u{2013}".into(), |n| n.to_string()), "At the pace of the last 15 seconds.");
        });
        ui.add_space(GAP - 8.0);
        let left = ((ui.available_width() - GAP) * 0.6).floor();
        let right = ui.available_width() - GAP - left;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(left, 262.0), "Latest keys", |ui| {
                if live.events.is_empty() {
                    muted(ui, "Press some keys. PadVoid reads them only while this page is open and the window is in front. Nothing is saved.");
                }
                ui.spacing_mut().item_spacing.y = 1.0;
                // The columns share the width.
                let share = (ui.available_width() / 490.0).min(1.0);
                let list: Vec<_> = live.events.iter().rev().take(7).copied().collect();
                for (i, e) in list.iter().enumerate() {
                    let before = list.get(i + 1).or_else(|| live.events.iter().rev().nth(i + 1));
                    let since = before.map(|b| ms(e.at.saturating_duration_since(b.at)));
                    let name = self.name(x.backend, e.key);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        let color = if e.down { c.accent_hi } else { c.muted };
                        cell(ui, 110.0 * share, 21.0, RichText::new(name).font(semibold(13.5)));
                        cell(ui, 90.0 * share, 21.0, RichText::new(if e.down { "Down" } else { "Up" }).size(13.0).color(color));
                        let since = since.filter(|s| *s < 5000.0).map_or(String::new(), |s| format!("{s:.1} ms later"));
                        cell(ui, 130.0 * share, 21.0, RichText::new(since).size(13.0));
                        cell(ui, 160.0 * share, 21.0, RichText::new(format!("Scan code {:02X}{}", e.key & 0xFF, if e.key > 0xFF { " (E0)" } else { "" })).size(12.5).color(c.muted));
                    });
                }
            });
            card(ui, vec2(right, 262.0), "Double presses", |ui| {
                let mut worn: Vec<_> = live.stats.iter().filter(|s| s.1.bounces > 0).collect();
                worn.sort_by_key(|s| std::cmp::Reverse(s.1.bounces));
                if worn.is_empty() {
                    big(ui, if live.total > 0 { "None found" } else { "\u{2013}" });
                } else {
                    let list: Vec<String> = worn.iter().take(5).map(|(k, s)| format!("{} ({})", self.name(x.backend, **k), s.bounces)).collect();
                    big(ui, list.join(", "));
                }
                let text = format!("A press less than {} ms after the release is faster than a finger. On normal switches it means a worn contact.", keys::BOUNCE.as_millis());
                muted(ui, &text);
                muted(ui, "With rapid trigger on a Hall effect keyboard, it can be a finger that trembles. A larger release distance helps.");
            });
        });
    }

    fn speed(&mut self, ui: &mut Ui, x: &Context, k: Option<&Keyboard>, live: &KeyLive, now: Instant) {
        muted(ui, "No program can feel when your finger starts to move. These tests measure the parts between the switch and the picture.");
        let w = ui.available_width();
        let third = ((w - GAP * 2.0) / 3.0).floor();
        let last = w - (third + GAP) * 2.0;
        let rate = k.and_then(|k| k.info.rate());
        // Narrow columns need more lines.
        let high = if third < 300.0 { 262.0 } else { 216.0 };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(third, high), "Polling rate", |ui| {
                big(ui, rate_text(rate));
                match live.report_gap() {
                    Some(g) => ui.label(tr(format!("Measured: reports {g:.2} ms apart, about {:.0} Hz", 1000.0 / g))),
                    None => ui.label(tr("Measured: roll over many keys for a few seconds")),
                };
                muted(ui, "The large number is what the keyboard asks the PC for. The measured one needs keys that change close together, and Windows blurs it above 1000 Hz.");
            });
            card(ui, vec2(third, high), "Wait for the next report", |ui| {
                match rate {
                    Some(hz) if hz > 0 => {
                        big(ui, format!("{:.2} ms", 500.0 / hz as f32));
                        ui.label(tr(format!("{:.3} ms at worst", 1000.0 / hz as f32)));
                    }
                    _ => big(ui, "Unknown"),
                }
                muted(ui, "How long a press waits on average until the PC asks again. 125 Hz costs 4 ms, 1000 Hz 0.5 ms and 8000 Hz 0.06 ms.");
            });
            card(ui, vec2(last, high), "PadVoid display delay", |ui| {
                let spread = |s: &Stats| format!("{:.1} to {:.1} ms over {} presses", s.min, s.max, s.n);
                match self.display.stats() {
                    Some(s) => {
                        big(ui, format!("{:.1} ms", s.mean));
                        ui.label(tr(spread(&s)));
                    }
                    None => big(ui, "Press a key"),
                }
                muted(ui, "From the report reaching this app to the drawn frame. Excludes graphics card and monitor.");
            });
        });
        ui.add_space(GAP - 8.0);
        let half = ((w - GAP) / 2.0).floor();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(half, 330.0), "Compare side by side", |ui| {
                const PAD: &str = "\u{0}pad";
                let own = k.map_or("", |k| &k.info.key);
                let mut rivals: Vec<Rival> = x.pad.iter().map(|p| (PAD.to_owned(), p.0.to_owned(), p.1)).collect();
                let others = x.reader.keyboards().into_iter().filter(|o| o.info.key != own && o.info.link != Some(Link::Virtual));
                rivals.extend(others.map(|b| (b.info.key.clone(), b.info.name.clone(), b.live().last_press())));
                self.versus.show(ui, k.map_or("The keyboard", |k| &k.info.name), live.last_press(), &rivals);
            });
            card(ui, vec2(w - GAP - half, 330.0), "Camera test", |ui| {
                let on = live.last_press().is_some_and(|p| now.saturating_duration_since(p.at) < Duration::from_millis(120));
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 150.0), Sense::hover());
                let c = pal();
                ui.painter().rect(r, c.control_radius, if on { Color32::WHITE } else { Color32::BLACK }, Stroke::new(1.0, c.line), StrokeKind::Inside);
                muted(ui, "Film your finger and this box in slow motion. The box flashes with every press. At 240 fps, each frame in between is 4.2 ms.");
            });
        });
    }

    fn hall(&mut self, ui: &mut Ui, x: &Context, s: &mut keys::Settings, live: &KeyLive, now: Instant) {
        let w = ui.available_width();
        if !x.reader.analog.load(Ordering::Relaxed) {
            card(ui, vec2(w, 250.0), "No key depth yet", |ui| {
                ui.add(Label::new("Hall effect keyboards measure how deep each key is. PadVoid reads this from Wooting keyboards directly, without other software.").wrap());
                ui.add(Label::new("Keyboards of other brands work if they have a plugin for the free Wooting Analog SDK. Most brands keep the depth to their own software, and then no other program can see it.").wrap());
                muted(ui, "The other views work with every keyboard. In Keys, the times between releases and presses show what rapid trigger does.");
                ui.hyperlink_to(tr("Wooting Analog SDK on GitHub"), "https://github.com/WootingKb/wooting-analog-sdk");
            });
            return;
        }
        let depths = x.reader.depths().clone();
        // The key that moves, or the last one that did.
        let newest = |d: &Depth| d.trace.iter().rev().find(|t| t.1 > 0.0).map(|t| t.0);
        let main = depths.iter().filter_map(|(k, d)| Some((newest(d)?, *k, d))).max_by(|a, b| {
            let near = |t: Instant| now.saturating_duration_since(t) < Duration::from_millis(60);
            (near(a.0), if near(a.0) { a.2.now } else { 0.0 }).partial_cmp(&(near(b.0), if near(b.0) { b.2.now } else { 0.0 })).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0))
        });
        let c = pal();
        let travel = s.travel;
        let mm = |v: f32| format!("{:.2} mm", v * travel);
        let left = 300.0;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let name = main.map(|m| self.name(x.backend, m.1));
            card(ui, vec2(left, 360.0), &name.map_or("Press a key slowly".into(), |n| format!("Key {n}")), |ui| {
                let d = main.map(|m| m.2.clone()).unwrap_or_default();
                let held = main.is_some_and(|m| live.held.contains(&m.1));
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(74.0, 270.0), Sense::hover());
                    let p = ui.painter();
                    p.rect(r, 8, c.raised, Stroke::new(1.0, c.line), StrokeKind::Inside);
                    let y = |v: f32| lerp(r.top() + 3.0..=r.bottom() - 3.0, v);
                    p.rect_filled(Rect::from_min_max(r.min + vec2(3.0, 3.0), pos2(r.right() - 3.0, y(d.now))), 6, if held { c.accent } else { c.accent_dim });
                    if let Some(a) = d.actuation {
                        p.hline(r.x_range(), y(a), Stroke::new(2.0, c.text));
                    }
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        big(ui, format!("{:.0}%", d.now * 100.0));
                        ui.label(tr(mm(d.now)));
                        ui.add_space(8.0);
                        for (label, value) in [("Works at", d.actuation), ("Lets go after", d.release), ("Again after", d.again), ("Deepest", (d.deepest > 0.0).then_some(d.deepest))] {
                            muted(ui, label);
                            ui.label(RichText::new(value.map_or("\u{2013}".into(), mm)).font(semibold(15.0)));
                        }
                    });
                });
            });
            card(ui, vec2(w - GAP - left, 360.0), "Movement of the last 3 seconds", |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if ui.available_width() < 620.0 { 262.0 } else { 282.0 }), Sense::hover());
                let p = ui.painter().with_clip_rect(r);
                p.rect(r, 8, c.raised, Stroke::new(1.0, c.line), StrokeKind::Inside);
                let y = |v: f32| lerp(r.top() + 10.0..=r.bottom() - 10.0, v);
                for i in 0..=4 {
                    let v = i as f32 / 4.0;
                    p.hline(r.x_range(), y(v), Stroke::new(1.0, c.grid));
                    p.text(pos2(r.left() + 8.0, y(v) + if i == 4 { -2.0 } else { 2.0 }), if i == 4 { Align2::LEFT_BOTTOM } else { Align2::LEFT_TOP }, tr(mm(v)), regular(11.0), c.muted);
                }
                let at = |t: Instant| r.right() - now.saturating_duration_since(t).as_secs_f32() / 3.0 * r.width();
                for (key, d) in &depths {
                    if d.trace.iter().all(|t| t.1 == 0.0) {
                        continue;
                    }
                    let first = main.is_some_and(|m| m.1 == *key);
                    let mut line: Vec<Pos2> = d.trace.iter().map(|t| pos2(at(t.0), y(t.1))).collect();
                    line.push(pos2(r.right(), y(d.now)));
                    p.add(Shape::line(line, Stroke::new(if first { 2.5 } else { 1.2 }, if first { c.accent_hi } else { c.accent_dim })));
                    if first && let Some(a) = d.actuation {
                        p.extend(Shape::dashed_line(&[pos2(r.left(), y(a)), pos2(r.right(), y(a))], Stroke::new(1.0, c.text), 6.0, 5.0));
                    }
                }
                // Presses and releases of the main key, as the PC sees them.
                if let Some(m) = main {
                    for e in live.events.iter().rev().take_while(|e| now.saturating_duration_since(e.at) < Duration::from_secs(3)).filter(|e| e.key == m.1) {
                        let v = m.2.trace.iter().rev().find(|t| t.0 <= e.at).map_or(0.0, |t| t.1);
                        let o = pos2(at(e.at), y(v));
                        p.circle(o, 5.0, if e.down { c.accent } else { c.card }, Stroke::new(1.5, c.text));
                    }
                }
                muted(ui, "Filled dots are presses, empty ones releases. The dashed line is where the key starts to work.");
            });
        });
        ui.add_space(GAP - 8.0);
        let half = ((w - GAP) / 2.0).floor();
        // Narrow columns need more lines.
        let high = if half < 460.0 { 282.0 } else { 236.0 };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(half, high), "Rapid trigger", |ui| {
                let d = main.map(|m| m.2);
                big(ui, match d.and_then(|d| d.rapid()) {
                    Some(true) => "On for this key",
                    Some(false) => "Off for this key",
                    None => "Press and let go",
                });
                if let Some(d) = d.filter(|d| d.rapid() == Some(true)) {
                    let text = format!("Lets go after {} upward{}", d.release.map_or("\u{2013}".into(), mm), d.again.map_or(String::new(), |a| format!(", works again after {} down", mm(a))));
                    ui.add(Label::new(text).wrap());
                }
                muted(ui, "Without it, a key works and stops at the same height. With it, the key stops as soon as it moves up, and works again as soon as it moves down. Hold a key halfway and move it a little to test it.");
                muted(ui, "Slow movements give the most exact distances. Fast ones look longer, because the finger moves on until the report arrives.");
            });
            card(ui, vec2(w - GAP - half, high), "Travel and calibration", |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr("Key travel"));
                    ui.spacing_mut().slider_width = (ui.available_width() - 90.0).clamp(80.0, 200.0);
                    ui.add(Slider::new(&mut s.travel, 2.0..=5.0).step_by(0.1).suffix(" mm"));
                });
                muted(ui, "The keyboard sends the depth as a share of the way. Millimetres are right if you set the travel of your switches. Most have 3.5 to 4.0 mm.");
                let deep = depths.values().filter(|d| d.deepest >= 0.98).count();
                let short: Vec<Key> = depths.iter().filter(|(k, d)| d.deepest < 0.98 && live.stats.get(k).is_some_and(|s| s.count >= 3)).map(|d| *d.0).collect();
                row(ui, "Keys that reached the bottom", deep.to_string());
                if !short.is_empty() {
                    let list: Vec<String> = short.iter().take(8).map(|k| self.name(x.backend, *k)).collect();
                    ui.add(Label::new(format!("Not all the way down yet: {}", list.join(", "))).wrap());
                }
                muted(ui, "Press each key firmly. If one never reaches 100%, calibrate the keyboard in its own software.");
            });
        });
    }

    fn gaming(&mut self, ui: &mut Ui, x: &Context, live: &KeyLive) {
        let w = ui.available_width();
        let half = ((w - GAP) / 2.0).floor();
        let c = pal();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            card(ui, vec2(half, 330.0), "Opposite directions (SOCD)", |ui| {
                big(ui, live.socd.map_or("Hold A, then press D", |s| s.1.text()));
                if let Some(((a, b), what)) = live.socd {
                    let pair = format!("{} and {}", self.name(x.backend, a), self.name(x.backend, b));
                    ui.label(tr(format!("Tested with {pair}")));
                    muted(ui, match what {
                        Socd::Both => "The keyboard sends what your fingers do, and the game decides.",
                        Socd::LastWins | Socd::LastWinsForGood => "The keyboard lets go of the first key by itself. Brands call this Snap Tap or similar.",
                        Socd::Neutral => "The keyboard cancels both keys. Many fighting game controllers do this.",
                    });
                }
                muted(ui, "Hold one key for a moment, press the opposite one as well, let the second one go and then the first.");
                muted(ui, "Games and tournaments differ in what they allow. Counter-Strike 2 kicks players from official matches for automatic counter-strafing, so check the rules first.");
                let pairs: Vec<String> = PAIRS.iter().map(|(a, b)| format!("{} + {}", self.name(x.backend, *a), self.name(x.backend, *b))).collect();
                muted(ui, &format!("Works with {}.", pairs.join(", ")));
            });
            card(ui, vec2(w - GAP - half, 330.0), "Counter-strafing", |ui| {
                let list: Vec<f32> = live.strafes.iter().copied().collect();
                big(ui, median(&list).map_or("Go left and right".into(), |m| match m {
                    m if m < -0.5 => format!("{:.0} ms overlap", -m),
                    m => format!("{m:.0} ms gap"),
                }));
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 132.0), Sense::hover());
                let p = ui.painter().with_clip_rect(r);
                p.rect(r, 8, c.raised, Stroke::new(1.0, c.line), StrokeKind::Inside);
                let middle = r.center().y;
                p.hline(r.x_range(), middle, Stroke::new(1.0, c.rim));
                p.text(r.min + vec2(8.0, 6.0), Align2::LEFT_TOP, tr("Gap"), regular(11.0), c.muted);
                p.text(r.left_bottom() + vec2(8.0, -6.0), Align2::LEFT_BOTTOM, tr("Overlap"), regular(11.0), c.muted);
                let step = (r.width() - 70.0) / 30.0;
                for (i, v) in list.iter().enumerate() {
                    let x = r.left() + 62.0 + i as f32 * step;
                    // 100 ms fill the height.
                    let h = (v / 100.0).clamp(-1.0, 1.0) * (r.height() / 2.0 - 8.0);
                    let bar = Rect::from_two_pos(pos2(x, middle), pos2(x + step - 3.0, middle - if h.abs() < 2.0 { 2.0 } else { h }));
                    p.rect_filled(bar, 2, if v.abs() <= 20.0 { c.accent_hi } else { c.accent_dim });
                }
                ui.label(tr(format!("{} of the last {} within 20 ms", list.iter().filter(|v| v.abs() <= 20.0).count(), list.len())));
                muted(ui, "The time between letting go of one direction and pressing the other. Close to 0 stops a character fastest in shooters.");
            });
        });
    }
}

fn guide(ui: &mut Ui) {
    let w = ui.available_width();
    word_lists(
        ui,
        ("How a key is noticed", &[
            ("Mechanical", "Two metal contacts touch. The keyboard waits a few ms until they are steady, which is called debounce."),
            ("Hall effect", "A sensor feels a magnet in the stem, so the depth is known. You can choose where the key works."),
            ("TMR", "Also reads a magnet, with a different sensor that needs less power."),
            ("Optical", "The stem opens or blocks a beam of light. No contact can bounce."),
            ("Electro-capacitive", "A spring changes an electric field. Topre is the best-known one."),
            ("Membrane", "Rubber domes press layers together. Common in offices and laptops."),
        ]),
        ("How a switch feels", &[
            ("Linear", "Smooth all the way. The usual choice for games and for rapid trigger."),
            ("Tactile", "A bump that you can feel near the point where it works."),
            ("Clicky", "A bump with a clear click. Loud."),
            ("Silent", "Soft parts at both ends dampen the sound."),
            ("Force", "Light ones need about 35 to 45 g, heavy ones 60 g and more."),
            ("Travel", "Often 4 mm to the bottom and 2 mm until it works. Low profile ones have about 3 mm."),
        ]),
    );
    word_lists(
        ui,
        ("Sizes", &[
            ("100%", "All keys with the number pad, 104 in ANSI and 105 in ISO."),
            ("96%", "The same keys, moved together."),
            ("80% or TKL", "Without the number pad. Leaves more room for the mouse."),
            ("75%", "Like TKL, but without gaps."),
            ("65%", "No function keys. The arrows stay."),
            ("60%", "No arrows either. They sit on a second layer behind Fn."),
            ("40%", "Only letters. Numbers and signs come from layers."),
            ("ANSI and ISO", "ISO has a tall Enter and one more key beside the left Shift. Nordic keyboards are ISO."),
        ]),
        ("Words worth knowing", &[
            ("Actuation point", "The depth at which a key starts to work."),
            ("Rapid trigger", "The key lets go as soon as it moves up, not at a fixed height."),
            ("Polling rate", "How often the PC asks for news. 1000 Hz is once per ms."),
            ("Scan rate", "How often the keyboard looks at its own keys. It limits the real speed."),
            ("N-key rollover", "All keys can be held at once, and every one arrives."),
            ("Hot-swap", "Switches can be changed without soldering."),
            ("QMK, ZMK, VIA", "Open firmware and tools with layers, combos and tap dance."),
            ("SOCD", "What happens when opposite directions are held."),
        ]),
    );
    card(ui, vec2(w, 232.0), "Look further", |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        for (name, url, text) in [
            ("Keebpedia", "https://keebpedia.com/switches/explore", "Compare switches by type, force and travel."),
            ("KeyLabDB", "https://www.keylabdb.com/en", "A database for keyboards and their parts."),
            ("Keyboards Ranked", "https://keyboardsranked.com", "Keyboards sorted by results and price."),
            ("KeymapDB", "https://keymapdb.com", "Keymaps that other people use, for keyboards with layers."),
        ] {
            ui.horizontal(|ui| {
                ui.scope(|ui| {
                    ui.set_min_width(140.0);
                    ui.hyperlink_to(tr(name), url);
                });
                muted(ui, text);
            });
        }
        muted(ui, "PadVoid does not send anything to these sites. The links open in your browser.");
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::KeyboardInfo;

    #[test]
    fn the_keyboard_with_depth_comes_first_until_a_key_is_pressed() {
        let reader = Reader::default();
        for (name, vid, link) in [("Software", None, Link::Virtual), ("USB Receiver", Some(0x046D), Link::Usb), ("Office", Some(0x258A), Link::Usb), ("Wooting 80HE", Some(0x31E3), Link::Usb)] {
            reader.keyboard(name, || KeyboardInfo { key: name.into(), name: name.into(), vid, pid: Some(1), link: Some(link), port: None });
        }
        let mut page = KeyboardPage::default();
        assert_eq!(page.pick(&reader).unwrap().info.name, "Office", "receivers and virtual ones come later");
        reader.analog.store(true, Ordering::Relaxed);
        assert_eq!(page.pick(&reader).unwrap().info.name, "Wooting 80HE");
        let office = reader.keyboards()[2].clone();
        reader.feed(&office, Instant::now(), 0x1E, true);
        assert_eq!(page.pick(&reader).unwrap().info.name, "Office", "the one that was used last");
    }

    #[test]
    fn sizes_are_guessed_from_names() {
        for (name, size) in [("Wooting 80HE", Size::Tkl), ("Wooting 60HE+", Size::Sixty), ("Apex Pro TKL", Size::Tkl), ("K70 RGB", Size::Full), ("GMMK Pro 75%", Size::SeventyFive), ("MAD68HE", Size::SixtyFive), ("", Size::Full)] {
            assert_eq!(guess_size(name), size, "{name}");
        }
    }
}
