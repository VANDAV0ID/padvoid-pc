//! The page for the Super Smash Bros. games.

use super::words::{Button, Label, RichText, tr};
use super::arena::{Names, Play, best_line, keys};
use super::drop_gate::DropGate;
use super::live_tab::Scene;
use super::theme::*;
use crate::drill::{Drill, Kind, Step};
use crate::layouts::Pad;
use crate::metrics::Live;
use crate::model::{DeviceInfo, Stick, btn};
use crate::practice::{self, UCF_LOW, games};
use crate::settings::Smash;
use crate::smash::{
    DEAD_64, FLICK_64, FRAME_MS, FULL, Game, SPOT_DODGE, Scale, ScaleChoice, TAP, Tracker, chance_of, dash_chance, frames, in_game, in_melee,
    meaning, meaning_64, short_hop_chance,
};
use eframe::egui::*;
use std::time::{Duration, Instant};

/// Frames that the timeline shows.
const WINDOW: f32 = 60.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Measure,
    Practice,
    Frames,
}

/// What the tab remembers while the program runs.
#[derive(Default)]
pub struct SmashTab {
    pub view: View,
    play: Option<Play>,
    gate: DropGate,
    /// The filter of the frame data.
    group: usize,
    search: String,
}

impl SmashTab {
    pub fn new(view: View) -> Self {
        Self { view, ..Default::default() }
    }

    pub fn running(&self) -> bool {
        self.play.as_ref().is_some_and(|p| !p.done())
    }

    /// Stops a match when the tab is left.
    pub fn leave(&mut self) {
        if self.play.take().is_some() {
            crate::backend::demo::perform(Vec::new());
        }
    }

    pub fn show(&mut self, ui: &mut Ui, x: &Scene, live: &Live, s: &mut Smash) {
        let w = ui.available_width();
        let before = (s.game, s.character().to_owned());
        card(ui, vec2(w, 208.0), "Your game", |ui| setup(ui, x, s));
        if before != (s.game, s.character().to_owned()) {
            self.play = None;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (view, name) in [(View::Measure, "Measurements"), (View::Practice, "Practice"), (View::Frames, "Frame data")] {
                if choice(ui, self.view == view, name, 128.0) {
                    self.view = view;
                }
            }
        });
        if self.view != View::Practice {
            self.play = None;
        }
        match self.view {
            View::Measure => measure(ui, x, s),
            View::Practice => self.practice(ui, x, live, s),
            View::Frames => self.frames(ui, s),
        }
    }

    fn practice(&mut self, ui: &mut Ui, x: &Scene, live: &Live, s: &mut Smash) {
        let w = ui.available_width();
        let k = pal();
        let all = practice::drills(s.game, s.character(), s.ucf, s.shines);
        let at = all.iter().position(|d| d.id == s.drill).unwrap_or(0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (i, d) in all.iter().enumerate() {
                if choice(ui, i == at, d.name, 104.0) {
                    s.drill = d.id.to_owned();
                    self.play = None;
                }
            }
        });
        let d = &all[at];
        let key = format!("{:?} {} {}", s.game, s.character(), d.id);
        let mut start = false;
        ui.horizontal(|ui| {
            if self.running() {
                if ui.add_sized([120.0, 34.0], Button::new("Stop")).clicked() {
                    self.play = None;
                }
            } else {
                start = ui.add_sized([120.0, 34.0], primary("Start")).clicked();
            }
            if d.id == "multishine" {
                ui.add_space(8.0);
                ui.label(tr("Shines per round"));
                for n in [2, 3, 5] {
                    if choice(ui, s.shines == n, &n.to_string(), 40.0) {
                        s.shines = n;
                        self.play = None;
                    }
                }
            }
            if d.id == "shield-drop" && s.game == Game::Melee {
                ui.add_space(8.0);
                for (on, name) in [(true, "UCF 0.84"), (false, "Without UCF")] {
                    if choice(ui, s.ucf == on, name, 104.0) {
                        s.ucf = on;
                        self.play = None;
                    }
                }
            }
            ui.add_space(8.0);
            ui.label(RichText::new(best_line(s.best.get(&key))).size(13.0).color(k.muted));
        });
        if start {
            self.play = Some(Play::new(d.clone(), practice::HZ));
        }
        let names = Names {
            acts: [("Jump", &s.jump), ("Grab", &s.grab), ("Attack", &s.attack), ("Special", &s.special), ("Shield", &s.dodge)]
                .map(|(n, b)| [n.to_owned(), b.first().map_or(String::new(), |b| x.pad.button_name(*b))])
                .into(),
        };
        // Smash 64 drops with any movement, so there is no zone to aim at.
        let zone = match s.game {
            _ if d.id != "shield-drop" => None,
            Game::Melee => Some([TAP, if s.ucf { UCF_LOW } else { SPOT_DODGE }]),
            Game::ProjectPlus => Some([TAP, UCF_LOW]),
            Game::Brawl | Game::Smash4 => Some([SPOT_DODGE - 1.0, SPOT_DODGE]),
            Game::Smash64 | Game::Ultimate => None,
        };
        let drop = zone.is_some();
        let side = if drop { 290.0 } else { 0.0 };
        let size = vec2(if drop { w - side - GAP } else { w }, 412.0);
        let arena = |ui: &mut Ui, play: &mut Option<Play>, s: &mut Smash| match play {
            Some(p) => {
                let (game, scale) = (s.game, x.v.smash.scale);
                p.update(Instant::now(), &live.samples, &s.map(), |f| practice::in_units(game, scale, f));
                if x.info.key.starts_with("demo:") {
                    p.act_out(&s.map(), |a, b| Stick { x: scale.position(a), y: scale.position(b) });
                }
                p.show(ui, size, &names);
                if p.book() {
                    p.record = p.game.record(s.best.entry(key).or_default());
                }
            }
            None => intro(ui, size, d, &names),
        };
        if let Some(zone) = zone {
            let buttons = x.v.state.buttons;
            let shield = s.dodge.iter().any(|b| buttons >> b & 1 == 1);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                arena(ui, &mut self.play, s);
                if let Some(p) = &self.play {
                    self.gate.follow(p);
                }
                card(ui, vec2(side, size.y), "Your curve", |ui| self.gate.show(ui, x, zone, shield, self.play.is_some()));
            });
        } else {
            arena(ui, &mut self.play, s);
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let left = ((w - GAP) * 0.60).floor();
            card(ui, vec2(left, 172.0), "How it works", |ui| muted(ui, &d.about));
            card(ui, vec2(w - GAP - left, 172.0), "How safe was it?", |ui| match &self.play {
                Some(p) if !p.safety().is_empty() => {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (o, part) in p.safety().iter().take(3) {
                        row(ui, &if o.won() { "Success".to_owned() } else { o.text() }, format!("{:.0}%", part * 100.0));
                    }
                    muted(ui, "The game looks once per frame. This is what the same movement gives at every possible moment.");
                }
                _ => {
                    muted(ui, "After each round, this shows how often the same movement would have worked.");
                }
            });
        });
    }

    fn frames(&mut self, ui: &mut Ui, s: &Smash) {
        let w = ui.available_width();
        let k = pal();
        let line = |ui: &mut Ui, i: usize, cells: &[&str], widths: &[f32], head: bool| {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), if head { 40.0 } else { 27.0 }), Sense::hover());
            if i % 2 == 1 && !head {
                ui.painter().rect_filled(r, 5, k.raised.gamma_multiply(0.6));
            }
            let total: f32 = widths.iter().sum();
            let mut left = r.left() + 8.0;
            for (j, (text, w)) in cells.iter().zip(widths).enumerate() {
                let w = w / total * (r.width() - 8.0);
                let color = if head { k.muted } else if j == 0 { k.text } else { k.accent_hi };
                let font = if head { regular(12.0) } else if j == 0 { semibold(13.5) } else { regular(13.5) };
                let g = ui.painter().layout(tr(if text.is_empty() { "–".into() } else { (*text).to_owned() }), font, if text.is_empty() { k.muted } else { color }, w - 6.0);
                ui.painter().galley(pos2(left, r.center().y - g.size().y / 2.0), g, color);
                left += w;
            }
        };
        if !matches!(s.game, Game::Melee | Game::ProjectPlus) {
            self.table(ui, s, line);
            return;
        }
        if s.game == Game::ProjectPlus {
            section(ui, "Project+: jump squat, grabs and dash attacks", |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let widths = [2.0, 1.0, 1.1, 1.3, 1.6, 1.3, 1.3];
                line(ui, 0, &["Character", "Jump squat", "Grab hits", "Dash grab hits", "Dash attack hits", "Free after dash attack", "JC Grab window"], &widths, true);
                for (i, c) in practice::plus().iter().enumerate() {
                    let (squat, jc) = (c.squat.to_string(), format!("1 to {}", c.squat - 1));
                    let name = if c.name == s.plus { format!("▸ {}", c.name) } else { c.name.to_owned() };
                    line(ui, i, &[&name, &squat, c.grab, c.dash_grab, c.dash_attack, c.dash_attack_ends, &jc], &widths, false);
                }
                ui.add_space(8.0);
                muted(ui, "Frames count from 1, the first frame of the move. Olimar grabs with Pikmin, so the game's files show no fixed frames.");
            });
            sources(ui, &[("rukaidata.com, read from the files of Project+", "https://rukaidata.com/P+/")]);
            return;
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (i, g) in GROUPS.into_iter().enumerate() {
                if choice(ui, self.group == i, g, 96.0) {
                    self.group = i;
                }
            }
            ui.add_space(8.0);
            ui.add(TextEdit::singleline(&mut self.search).hint_text(tr("Search all characters")).desired_width(200.0));
        });
        let want = self.search.trim().to_lowercase();
        let found: Vec<&practice::Move> = practice::melee()
            .iter()
            .filter(|m| if want.is_empty() { m.character == s.character } else { format!("{} {}", m.character, m.name).to_lowercase().contains(&want) })
            .filter(|m| self.group == 0 || m.group == GROUPS[self.group])
            .collect();
        let title = if want.is_empty() { format!("{}, jump squat {} frames", s.character, practice::squat(s.game, &s.character)) } else { format!("{} moves found", found.len()) };
        ui.set_max_width(w);
        section(ui, &title, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let widths = [2.6, 1.0, 0.8, 1.0, 1.0, 1.0, 1.4];
            line(ui, 0, &["Move", "Hits in frames", "Total", "Free from frame", "Landing lag", "With L-cancel", "Auto cancel before / after"], &widths, true);
            for (i, m) in found.iter().take(140).enumerate() {
                let n = m.numbers;
                let name = if want.is_empty() { m.name.to_owned() } else { format!("{}: {}", m.character, m.name) };
                let hits = if n[0] == n[1] || n[1].is_empty() { n[0].to_owned() } else { format!("{} to {}", n[0], n[1]) };
                let auto = match (n[6], n[7]) {
                    ("", "") => String::new(),
                    (a, "") => format!("{a} / –"),
                    ("", b) => format!("– / {b}"),
                    (a, b) => format!("{a} / {b}"),
                };
                line(ui, i, &[&name, &hits, n[2], n[3], n[4], n[5], &auto], &widths, false);
            }
            ui.add_space(8.0);
            muted(
                ui,
                "For dodges, the frames are the invincible ones. For projectiles, they can last longer than the move itself.",
            );
        });
        sources(
            ui,
            &[
                ("meleeframedata.com", "https://meleeframedata.com"),
                ("collected by fightcore.gg", "https://www.fightcore.gg"),
                ("more guides: meleelibrary.com", "https://www.meleelibrary.com"),
            ],
        );
    }
}

impl SmashTab {
    /// The games that have one table for all characters.
    fn table(&mut self, ui: &mut Ui, s: &Smash, line: impl Fn(&mut Ui, usize, &[&str], &[f32], bool)) {
        let game = s.game;
        section(ui, &format!("What makes {} special", game.name()), |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            for (name, text) in games::lore(game) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let (r, _) = ui.allocate_exact_size(vec2(170.0, 19.0), Sense::hover());
                    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, tr(*name), semibold(13.5), pal().accent_hi);
                    ui.add(Label::new(RichText::new(*text).size(13.5)).wrap());
                });
            }
        });
        ui.add(TextEdit::singleline(&mut self.search).hint_text(tr("Search a character")).desired_width(200.0));
        let want = self.search.trim().to_lowercase();
        let list = games::fighters(game).filter(|f| want.is_empty() || f.name.to_lowercase().contains(&want));
        section(ui, &format!("{}: jump, dash and speed", game.name()), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Which numbers are known depends on the game.
            type Get = fn(&games::Fighter) -> String;
            let jump: (&str, Get) = ("Jump squat", |f| f.squat.to_string());
            let dash: (&str, Get) = ("First dash", |f| f.dash.to_owned());
            let run: (&str, Get) = ("Running speed", |f| f.run.to_owned());
            let full: (&str, Get) = ("Full hop height", |f| f.full_hop.to_owned());
            let short: (&str, Get) = ("Short hop height", |f| f.short_hop.to_owned());
            let columns: Vec<(&str, Get)> = match game {
                Game::Smash64 => vec![jump, ("Short hop window", |_| "3".into()), ("Pivot, stick back", |f| format!("1 to {}", games::pivot_frames(f.name)))],
                Game::Brawl => vec![
                    jump,
                    ("DACUS in dash attack frame", |f| if f.dacus == "3" { "3".into() } else { format!("3 to {}", f.dacus) }),
                    dash,
                    run,
                    full,
                ],
                Game::Smash4 => vec![jump, ("DITCIT window", |f| (f.squat - 1).to_string()), dash, run, full, short],
                _ => vec![jump, dash, ("Dash after a turn", |f| f.turned.to_owned()), run, full, short],
            };
            let widths: Vec<f32> = std::iter::once(1.7).chain(columns.iter().map(|_| 1.0)).collect();
            let head: Vec<&str> = std::iter::once("Character").chain(columns.iter().map(|c| c.0)).collect();
            line(ui, 0, &head, &widths, true);
            let mut none = true;
            for (i, f) in list.enumerate() {
                none = false;
                let name = if f.name == s.character() { format!("▸ {}", f.name) } else { f.name.to_owned() };
                let cells: Vec<String> = std::iter::once(name).chain(columns.iter().map(|c| c.1(f))).collect();
                line(ui, i, &cells.iter().map(String::as_str).collect::<Vec<_>>(), &widths, false);
            }
            if none {
                muted(ui, "Nobody with this name.");
            }
            ui.add_space(8.0);
            muted(ui, "Jump squat, dash and windows are in frames. Speeds and heights are in the units of the game.");
        });
        let more: &[(&str, &str)] = match game {
            Game::Smash64 => &[
                ("SmashWiki", "https://www.ssbwiki.com/Jump"),
                ("the decompiled code of Smash 64", "https://github.com/VetriTheRetri/ssb-decomp-re"),
            ],
            Game::Smash4 => &[
                ("SmashWiki, jumps", "https://www.ssbwiki.com/Jump"),
                ("dashes", "https://www.ssbwiki.com/Dash"),
                ("every move: kuroganehammer.com", "https://kuroganehammer.com/Smash4"),
            ],
            Game::Ultimate => &[
                ("SmashWiki, jumps", "https://www.ssbwiki.com/Jump"),
                ("dashes", "https://www.ssbwiki.com/Dash"),
                ("every move: ultimateframedata.com", "https://ultimateframedata.com"),
            ],
            _ => &[
                ("SmashWiki, jumps", "https://www.ssbwiki.com/Jump"),
                ("dashes", "https://www.ssbwiki.com/Dash"),
                ("DACUS", "https://www.ssbwiki.com/Dash_attack_canceled_up_smash"),
            ],
        };
        sources(ui, more);
    }
}

const GROUPS: [&str; 6] = ["All", "Ground attacks", "Aerials", "Grabs", "Dodges", "Specials"];

/// Links to where numbers come from.
pub fn sources(ui: &mut Ui, list: &[(&str, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Sources:").size(13.0).color(pal().muted));
        for (name, url) in list {
            ui.hyperlink_to(RichText::new(*name).size(13.0), *url);
        }
    });
}

/// What the arena shows before a match: the steps.
pub fn intro(ui: &mut Ui, size: Vec2, d: &Drill, names: &Names) {
    let k = pal();
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect(r, k.radius, k.card, Stroke::new(1.0, k.line), StrokeKind::Inside);
    let c = pos2(r.center().x, r.top() + 62.0);
    p.text(c, Align2::CENTER_CENTER, tr(d.name), semibold(34.0), k.text);
    let lists: Vec<(&str, &[Step])> = match &d.kind {
        Kind::Sequence(s) => vec![("Do this in a row", &s[..])],
        Kind::React { lead, cues, .. } => {
            let lead = (!lead.is_empty()).then_some(("First", &lead[..]));
            lead.into_iter().chain(cues.iter().map(|c| (c.show, &c.steps[..]))).take(8).collect()
        }
    };
    if let Kind::React { cues, .. } = &d.kind
        && cues.len() > 8
    {
        p.text(pos2(c.x, c.y + 28.0), Align2::CENTER_CENTER, tr(format!("{} different ones. Here are the first:", cues.len())), regular(13.0), k.muted);
    }
    let two = lists.len() > 3;
    let rows = if two { lists.len().div_ceil(2) } else { lists.len() } as f32;
    let area = Rect::from_min_max(pos2(r.left() + 20.0, r.top() + 98.0), pos2(r.right() - 20.0, r.bottom() - 12.0));
    let h = (area.height() / rows).min(120.0);
    let top = area.center().y - h * rows / 2.0;
    for (i, (title, steps)) in lists.into_iter().enumerate() {
        let (column, line) = if two { (i % 2, i / 2) } else { (0, i) };
        let w = if two { area.width() / 2.0 } else { area.width() };
        let cell = Rect::from_min_size(pos2(area.left() + column as f32 * w, top + line as f32 * h), vec2(w - 8.0, h));
        p.text(pos2(cell.center().x, cell.top() + 9.0), Align2::CENTER_CENTER, tr(title), semibold(14.0), k.accent_hi);
        keys(&p, Rect::from_min_max(cell.min + vec2(6.0, 20.0), cell.max), steps, names, usize::MAX, |_| None, steps.is_empty());
    }
}

fn measure(ui: &mut Ui, x: &Scene, s: &mut Smash) {
    let w = ui.available_width();
    let t = &x.v.smash;
    let squat = practice::squat(s.game, s.character());

    let left = ((w - GAP) * 0.52).floor();
    let right = w - GAP - left;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(left, 470.0), "Stick zones", |ui| zones(ui, x, s.game));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = GAP;
            match s.game.best_angle() {
                Some(best) => card(ui, vec2(right, 262.0), "Wavedash", |ui| wavedash(ui, t, best, squat)),
                None => card(ui, vec2(right, 262.0), "Dashes and pivots", |ui| dashes(ui, t, s.game, s.character())),
            }
            card(ui, vec2(right, 470.0 - 262.0 - GAP), "Short hop", |ui| short_hop(ui, t, s.game.short_hop(squat)));
        });
    });
    ui.add_space(GAP - 8.0);

    card(ui, vec2(w, 268.0), "Last second, frame by frame", |ui| timeline(ui, x));
    ui.add_space(GAP - 8.0);

    let third = ((w - GAP * 2.0) / 3.0).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(third, 246.0), "Dash back", |ui| dash_back(ui, t, s.game));
        card(ui, vec2(third, 246.0), "Snapback", |ui| snapback(ui, t, s.game));
        card(ui, vec2(w - (third + GAP) * 2.0, 246.0), "Full tilt and inputs", |ui| full_tilt(ui, x, s.game));
    });
}

fn setup(ui: &mut Ui, x: &Scene, s: &mut Smash) {
    let squat = practice::squat(s.game, s.character());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (game, name) in Game::ALL {
            if choice(ui, s.game == game, name, 96.0) {
                s.game = game;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let shown = format!("{}, jump squat {squat} frames", s.character());
        let all = practice::cast(s.game);
        ComboBox::from_id_salt("character").width(262.0).height(420.0).selected_text(tr(shown)).show_ui(ui, |ui| {
            for (name, n) in all {
                if ui.selectable_label(s.character() == name, tr(format!("{name}, {n}"))).clicked() {
                    s.choose(name);
                }
            }
        });
        ui.add_space(8.0);
        let natural = match Scale::of(x.info, ScaleChoice::Auto) {
            Scale::Full => "Automatic: full tilt is 1.0",
            _ => "Automatic: GameCube values",
        };
        let label = |c| match c {
            ScaleChoice::Auto => natural,
            ScaleChoice::GameCube => "Controller sends GameCube values",
            ScaleChoice::Full => "Full tilt is 1.0",
        };
        let r = ComboBox::from_id_salt("scale").width(250.0).selected_text(tr(label(s.scale))).show_ui(ui, |ui| {
            for c in [ScaleChoice::Auto, ScaleChoice::GameCube, ScaleChoice::Full] {
                ui.selectable_value(&mut s.scale, c, tr(label(c)));
            }
        });
        r.response.on_hover_text(
            tr("GameCube controllers and box controllers send the numbers that the game uses. With other controllers, an emulator \
             usually stretches the stick so that full tilt is 1.0."),
        );
    });
    ui.add_space(2.0);
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let w = (ui.available_width() - 4.0 * 8.0) / 5.0;
        for (name, list) in
            [("Jump", &mut s.jump), ("Shield and air dodge", &mut s.dodge), ("Grab", &mut s.grab), ("Attack", &mut s.attack), ("Special", &mut s.special)]
        {
            button_menu(ui, w, name, list, x.info, x.pad);
        }
    });
}

/// A menu for the buttons of one action. Several buttons can do the same.
pub fn button_menu(ui: &mut Ui, width: f32, name: &str, list: &mut Vec<u8>, info: &DeviceInfo, pad: &Pad) {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(RichText::new(name).size(12.5).color(pal().muted));
        let names: Vec<String> = list.iter().map(|b| pad.button_name(*b)).collect();
        let shown = if names.is_empty() { "No button".to_owned() } else { names.join(", ") };
        ComboBox::from_id_salt(name)
            .width(width)
            .truncate()
            .selected_text(tr(shown))
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                for b in info.buttons.iter().copied().filter(|b| *b != btn::START && *b != btn::GUIDE) {
                    let mut on = list.contains(&b);
                    if ui.toggle_value(&mut on, pad.button_name(b)).changed() {
                        list.retain(|o| *o != b);
                        if on {
                            list.push(b);
                        }
                    }
                }
            });
    });
}

/// The part of a circle beyond a straight line at `limit`, on the side of `angle` (degrees).
fn cap(p: &Painter, c: Pos2, r: f32, limit: f32, angle: f32, fill: Color32) {
    let half = limit.acos().to_degrees();
    let points = (0..=24)
        .map(|i| {
            let a = (angle - half + half * 2.0 * i as f32 / 24.0).to_radians();
            c + vec2(a.cos(), -a.sin()) * r
        })
        .collect();
    p.add(Shape::convex_polygon(points, fill, Stroke::NONE));
}

fn zones(ui: &mut Ui, x: &Scene, game: Game) {
    let t = &x.v.smash;
    let k = pal();
    let all = ui.available_rect_before_wrap();
    let area = Rect::from_min_max(all.min, all.max - vec2(0.0, 60.0));
    let size = area.height().min(area.width() * 0.68);
    let map = Rect::from_min_size(area.min + vec2(0.0, (area.height() - size) / 2.0), Vec2::splat(size));
    let p = ui.painter();
    let c = map.center();
    let melee = game == Game::Melee;
    let known = game.zones();
    let full = if known.is_some() { FULL } else { 100.0 };
    let r = size * 0.5 * 0.96;
    let one = r / full;
    p.circle_filled(c, r, k.bg);
    if let Some(z) = known {
        let dead = z.dead * one;
        let reach = (r * r - dead * dead).sqrt();
        if melee {
            // Inside these bands, the game ignores one axis.
            p.rect_filled(Rect::from_center_size(c, vec2(dead * 2.0, reach * 2.0)), 0, k.card);
            p.rect_filled(Rect::from_center_size(c, vec2(reach * 2.0, dead * 2.0)), 0, k.card);
            p.rect_filled(Rect::from_center_size(c, Vec2::splat(dead * 2.0)), 0, k.line);
        } else {
            // Smash 64 only asks for 8 units to walk, and for more in every other move.
            p.rect_filled(Rect::from_center_size(c, vec2(dead * 2.0, FLICK_64 * one * 2.0)), 3, k.line);
        }
        for (limit, angle, strength) in [(z.dash, 0.0, 0.42), (z.dash, 180.0, 0.42), (z.tap, 90.0, 0.20), (z.tap, 270.0, 0.20)] {
            cap(p, c, r, limit / FULL, angle, k.accent.gamma_multiply(strength));
        }
        let text = |x: f32, y: f32, t: &str| {
            p.text(c + vec2(x, -y) * one, Align2::CENTER_CENTER, tr(t), semibold(12.0), k.text);
        };
        let side = (z.dash + FULL) / 2.0 - 0.5;
        text(side, 0.0, "Dash");
        text(-side, 0.0, "Dash");
        text(0.0, 66.0, "Tap jump");
        text(0.0, -66.0, "Fast fall");
        p.text(c + vec2(0.0, if melee { 17.0 } else { 28.0 } * one), Align2::CENTER_CENTER, tr("Deadzone"), regular(11.0), k.muted);
        // The notch for shield drops without UCF.
        for side in [-1.0f32, 1.0].into_iter().filter(|_| melee) {
            let at = |y: f32| {
                let a = (y / FULL).asin();
                c + vec2(side * a.cos(), a.sin()) * r
            };
            let points = (0..=6).map(|i| at(lerp(TAP..=SPOT_DODGE, i as f32 / 6.0))).collect();
            p.add(Shape::line(points, Stroke::new(6.0, k.accent_hi)));
        }
    } else {
        for i in 1..5 {
            p.circle_stroke(c, r * i as f32 / 5.0, Stroke::new(1.0, k.grid));
        }
        p.line_segment([c - vec2(r, 0.0), c + vec2(r, 0.0)], Stroke::new(1.0, k.line));
        p.line_segment([c - vec2(0.0, r), c + vec2(0.0, r)], Stroke::new(1.0, k.line));
    }
    p.circle_stroke(c, r, Stroke::new(1.8, k.rim));
    // The direction of the longest wavedash.
    if let Some(a) = game.best_angle().map(f32::to_radians) {
        for side in [-1.0, 1.0] {
            p.add(Shape::dashed_line(&[c, c + vec2(side * a.cos(), a.sin()) * r], Stroke::new(1.3, k.edge), 5.0, 5.0));
        }
    }
    let to = |s: Stick| {
        let m = (s.magnitude() / full).max(1.0);
        c + vec2(s.x, -s.y) * one / m
    };
    let recent: Vec<Pos2> =
        t.trace.iter().filter(|s| x.v.now.saturating_duration_since(s.0) < Duration::from_millis(400)).map(|s| to(s.1)).collect();
    if recent.len() > 1 {
        p.add(Shape::line(recent, Stroke::new(1.6, k.accent_hi.gamma_multiply(0.7))));
    }
    let units = t.scale.units(x.v.state.left);
    p.circle(to(units), 7.5, k.accent, Stroke::new(2.0, k.accent_hi));

    let text = Rect::from_min_max(pos2(map.right() + 16.0, map.top() + 4.0), area.max);
    let mut right = ui.new_child(UiBuilder::new().max_rect(text).layout(Layout::top_down(Align::Min)));
    {
        let ui = &mut right;
        ui.spacing_mut().item_spacing.y = 4.0;
        if melee {
            let g = in_melee(units);
            // Always two lines high, so that the values below do not jump.
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
            let mut head = ui.new_child(UiBuilder::new().max_rect(r));
            head.add(Label::new(RichText::new(meaning(g)).font(semibold(18.0)).color(k.accent_hi)).wrap());
            row(ui, "X in game", format!("{:+.4}", g.x));
            row(ui, "Y in game", format!("{:+.4}", g.y));
        } else if known.is_some() {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
            let mut head = ui.new_child(UiBuilder::new().max_rect(r));
            head.add(Label::new(RichText::new(meaning_64(units)).font(semibold(18.0)).color(k.accent_hi)).wrap());
        }
        row(ui, "X units", format!("{:+.0}", units.x));
        row(ui, "Y units", format!("{:+.0}", units.y));
        row(ui, "Angle", if units.magnitude() > 8.0 { format!("{:.1}°", units.angle()) } else { "–".into() });
    }
    let below = Rect::from_min_max(pos2(all.left(), all.bottom() - 54.0), all.max);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(below).layout(Layout::top_down(Align::Min)));
    muted(
        &mut ui,
        match game {
            Game::Melee => {
                "Dash from 0.8000, tap jump and fast fall from 0.6625. The bright marks on the edge are the shield drop range without \
                 UCF, -0.6625 to -0.6875. Dashed lines point to the longest wavedash."
            }
            Game::Smash64 => {
                "Dash from 56 units, tap jump, fast fall and platform drop from 53. The stick has 2 frames from 20 units to the dash, and 3 \
                 up or down. The game cuts everything above 80."
            }
            Game::ProjectPlus => {
                "The circle is 100 units, the range that Project+ uses. Dashed lines point to the longest wavedash. Exact zones are not \
                 published for Project+, so none are drawn."
            }
            _ => {
                "The circle is 100 units of a GameCube stick. Nobody has published the exact zones of this game, so none are drawn. Practice \
                 uses 64 units for a dash, as in Melee."
            }
        },
    );
}

/// Attempts as marks on a scale of frames, with the good range filled.
fn scale(ui: &mut Ui, top: f32, good: [f32; 2], maybe: [f32; 2], marks: impl Iterator<Item = f32>) {
    let k = pal();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    let bar = Rect::from_min_max(r.min + vec2(4.0, 6.0), pos2(r.right() - 4.0, r.top() + 26.0));
    let at = |f: f32| lerp(bar.x_range().min..=bar.x_range().max, (f / top).clamp(0.0, 1.0));
    let p = ui.painter();
    p.rect(bar, 6, k.bg, Stroke::new(1.0, k.line), StrokeKind::Inside);
    for (range, strength) in [(maybe, 0.22), (good, 0.45)] {
        p.rect_filled(Rect::from_x_y_ranges(at(range[0])..=at(range[1]), bar.y_range().shrink(1.0)), 4, k.accent.gamma_multiply(strength));
    }
    for i in 0..=top as usize {
        p.vline(at(i as f32), bar.bottom()..=bar.bottom() + 4.0, Stroke::new(1.0, k.rim));
        p.text(pos2(at(i as f32), bar.bottom() + 5.0), Align2::CENTER_TOP, tr(i.to_string()), regular(11.0), k.muted);
    }
    let marks: Vec<f32> = marks.collect();
    for (i, m) in marks.iter().enumerate() {
        let last = i + 1 == marks.len();
        let line = if last { Stroke::new(3.5, k.accent_hi) } else { Stroke::new(2.0, k.edge) };
        p.vline(at(*m), bar.y_range().shrink(if last { -3.0 } else { 3.0 }), line);
    }
}

fn verdict(ui: &mut Ui, text: String, note: String) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(text).font(semibold(24.0)));
        ui.add(Label::new(RichText::new(note).size(13.0).color(pal().muted)).truncate());
    });
}

fn wavedash(ui: &mut Ui, t: &Tracker, best: f32, squat: u8) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let perfect = f32::from(squat);
    let Some(d) = t.dodges.back() else {
        verdict(ui, "Jump, then air dodge".into(), String::new());
        scale(ui, perfect + 5.0, [perfect - 0.5, perfect + 0.5], [perfect - 1.0, perfect + 1.0], std::iter::empty());
        muted(ui, &format!("Your character leaves the ground {squat} frames after the jump. An air dodge exactly then gives a perfect wavedash."));
        return;
    };
    let f = frames(d.after);
    let off = f - perfect;
    let how = if off.abs() <= 0.5 {
        "Perfect".to_owned()
    } else {
        format!("{:.1} frames {}", off.abs(), if off < 0.0 { "early" } else { "late" })
    };
    verdict(ui, how, format!("air dodge {f:.1} frames after the jump"));
    scale(
        ui,
        perfect + 5.0,
        [perfect - 0.5, perfect + 0.5],
        [perfect - 1.0, perfect + 1.0],
        t.dodges.iter().map(|d| frames(d.after)),
    );
    row(ui, "Chance to be frame perfect", format!("{:.0}%", chance_of(f, perfect) * 100.0));
    match d.angle() {
        None => row(ui, "Angle", "No direction"),
        Some(a) if a < 1.0 => row(ui, "Angle", "Not downwards, no wavedash"),
        Some(a) => {
            row(ui, "Angle below horizontal", format!("{a:.1}°, longest at {best}°"));
            row(ui, "Length", format!("{:.0}% of the longest", (a.to_radians().cos() / best.to_radians().cos()).min(1.0) * 100.0));
        }
    }
    let good = t.dodges.iter().filter(|d| (frames(d.after) - perfect).abs() <= 0.5).count();
    row(ui, "Good timing", format!("{good} of the last {}", t.dodges.len()));
}

/// What the last flicks to the side were, in games without a wavedash.
fn dashes(ui: &mut Ui, t: &Tracker, game: Game, character: &str) {
    ui.spacing_mut().item_spacing.y = 4.0;
    // Frames after a dash in which the stick may turn around, and from which a new dash works.
    let hold = games::pivot_frames(character) as f32;
    let (turn, again) = match game {
        Game::Smash64 => (hold, None),
        Game::Ultimate => (5.0, Some(14.0)),
        _ => (5.0, Some(15.0)),
    };
    let top = if again.is_some() { 24.0 } else { 12.0 };
    let last = t.flicks.back();
    let held = last.and_then(|f| f.held).map(frames);
    let after = last.and_then(|f| f.after).map(frames);
    let back = last.is_some_and(|f| f.back);
    let (what, note) = match (game, after, held) {
        _ if last.is_none() => ("Dash, then flick back".to_owned(), String::new()),
        (_, None, _) => ("Dash".into(), "now flick the stick again".into()),
        (Game::Smash64, Some(_), Some(h)) if back && h <= hold => ("Pivot".into(), format!("back for {h:.1} frames")),
        (Game::Smash64, Some(_), Some(h)) if back => ("Dash back".into(), format!("back for {h:.1} frames, a pivot needs {hold:.0} or less")),
        (Game::Smash4, Some(a), Some(h)) if back && a <= turn + 1.0 && h < 2.0 => {
            (format!("Perfect pivot, {:.0}% sure", chance_of(h, 1.0) * 100.0), format!("back for {h:.1} frames"))
        }
        (_, Some(a), _) if back && a <= turn + 1.0 => ("Dash dance".into(), format!("{a:.1} frames after the dash")),
        (_, Some(a), _) if again.is_some_and(|x| a >= x - 0.5) => {
            (if back { "Turned out of the dash".into() } else { "Fox-trot".to_owned() }, format!("{a:.1} frames after the dash"))
        }
        (_, Some(a), _) => (if back { "Between the windows".into() } else { "Too early for a new dash".to_owned() }, format!("{a:.1} frames after the dash")),
    };
    verdict(ui, what, note);
    if game == Game::Smash64 {
        scale(ui, top, [0.5, hold], [0.0, hold + 1.0], t.flicks.iter().filter(|f| f.back).filter_map(|f| f.held).map(frames));
        row(ui, "Stick held back", held.filter(|_| back).map_or("–".into(), |h| format!("{h:.1} frames")));
        row(ui, "Time since the dash", after.map_or("–".into(), |a| format!("{a:.1} frames")));
    } else {
        let from = again.unwrap_or(15.0);
        scale(ui, top, [1.0, turn], [from, from + 5.0], t.flicks.iter().filter_map(|f| f.after).map(frames));
        row(ui, "Time since the dash", after.map_or("–".into(), |a| format!("{a:.1} frames")));
        row(ui, "Stick held", held.map_or("–".into(), |h| format!("{h:.1} frames")));
    }
    ui.add_space(2.0);
    muted(
        ui,
        &match game {
            Game::Smash64 => format!("The filled part is how long the stick may stay back in a pivot: {hold:.0} frames with {character}. The number line shows the time held back."),
            Game::Ultimate => "The strong part is the dash dance at the start of a dash. From frame 15 on, you can turn around again without a skid.".into(),
            Game::Smash4 => "The strong part is where a dash dance or a perfect pivot begins, with the stick back for one frame. From frame 16 on, a new dash works.".into(),
            _ => "The strong part is the dash dance at the start of a dash. From frame 16 on, a new dash works. In Brawl, each dash can also trip.".into(),
        },
    );
}

/// `window` is the number of frames in which the game accepts the release.
fn short_hop(ui: &mut Ui, t: &Tracker, window: u8) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let (safe, top) = (f32::from(window), f32::from(window) + 6.0);
    match t.hold {
        Some(h) => {
            let f = frames(h);
            let chance = short_hop_chance(f, window);
            let what = match chance {
                c if c >= 1.0 => "Short hop".to_owned(),
                c if c <= 0.0 => "Full hop".to_owned(),
                c => format!("Short hop, {:.0}% sure", c * 100.0),
            };
            verdict(ui, what, format!("held for {f:.1} frames, {:.0} ms", h.as_secs_f32() * 1000.0));
            scale(ui, top, [0.0, safe], [safe, safe + 1.0], std::iter::once(f));
        }
        None => {
            verdict(ui, "Tap a jump button".into(), String::new());
            scale(ui, top, [0.0, safe], [safe, safe + 1.0], std::iter::empty());
        }
    }
    muted(ui, &format!("Release within {:.0} ms for a safe short hop. In the lighter part, it depends on when the game looks.", safe * FRAME_MS));
}

fn dash_back(ui: &mut Ui, t: &Tracker, game: Game) {
    ui.spacing_mut().item_spacing.y = 4.0;
    match t.dashes.back() {
        Some(d) => {
            let ms = |d: &Duration| d.as_secs_f32() * 1000.0;
            verdict(ui, format!("{:.1} ms", ms(d)), "in the tilt zone".into());
            let n = t.dashes.len() as f32;
            row(ui, "Average", format!("{:.1} ms", t.dashes.iter().map(ms).sum::<f32>() / n));
            let chance = t.dashes.iter().map(|d| dash_chance(*d, game.spare())).sum::<f32>() / n;
            let name = match game {
                Game::Melee => "Works without UCF",
                Game::Smash64 => "Quick enough for a dash",
                _ => "Never seen in the tilt zone",
            };
            row(ui, name, format!("{:.0}%", chance * 100.0));
            row(ui, "Dashes", format!("last {n}"));
        }
        None => verdict(ui, "Flick the stick".into(), "left or right".into()),
    }
    ui.add_space(2.0);
    muted(
        ui,
        match game {
            Game::Smash64 => "Smash 64 gives the stick 2 frames from 20 to 56 units. Slower than that, your character walks.",
            Game::Melee => {
                "If the game looks while the stick is between 0.2875 and 0.8000, Melee turns slowly instead of dashing back. UCF \
                 forgives one such frame."
            }
            _ => "The time between 23 and 64 units, the tilt zone of Melee. The shorter, the safer the dash in every game.",
        },
    );
}

fn snapback(ui: &mut Ui, t: &Tracker, game: Game) {
    ui.spacing_mut().item_spacing.y = 4.0;
    // From here on, a game can see the other direction. In Smash 64, 8 units already walk.
    let limit = if game == Game::Smash64 { DEAD_64 } else { crate::smash::DEAD };
    let worst = |i: usize| t.swings[i].iter().copied().fold(0.0f32, f32::max);
    if t.swings.iter().all(|s| s.is_empty()) {
        verdict(ui, "Let the stick go".into(), "from full tilt".into());
    } else {
        let w = worst(0).max(worst(1));
        verdict(ui, if w >= limit { "Too much".into() } else { "Safe".into() }, format!("{w:.0} units past the center at worst"));
        for (i, name) in ["Sideways, last", "Up or down, last"].into_iter().enumerate() {
            let last = t.swings[i].back().map_or("–".to_owned(), |v| format!("{v:.0} units"));
            row(ui, name, last);
        }
        row(ui, "Releases", format!("{}", t.swings[0].len() + t.swings[1].len()));
    }
    ui.add_space(2.0);
    muted(
        ui,
        match game {
            Game::Smash64 => "A released stick swings past the center. From 8 units on, Smash 64 lets your character walk, and from 20 on it turns around.",
            Game::Melee | Game::ProjectPlus => {
                "A released stick swings past the center. From 23 units on, Melee sees the other direction and turns your character around."
            }
            _ => "A released stick swings past the center. The limit is Melee's 23 units, as none is published for this game.",
        },
    );
}

fn full_tilt(ui: &mut Ui, x: &Scene, game: Game) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let v = x.v;
    let ipm = v.inputs.per_minute(v.now).map_or("–".to_owned(), |n| n.to_string());
    verdict(ui, ipm, "inputs per minute".into());
    row(ui, "Best", if v.inputs.pace.peak > 0 { v.inputs.pace.peak.to_string() } else { "after 20 s".into() });
    for (name, a) in [("Furthest right", 0.0f32), ("Furthest left", 180.0), ("Furthest up", 90.0), ("Furthest down", 270.0)] {
        let text = v.left.edge.reach(a).map_or("Not reached yet".to_owned(), |m| {
            let (sin, cos) = a.to_radians().sin_cos();
            let u = v.smash.scale.units(Stick { x: (cos * m).clamp(-1.0, 1.0), y: (sin * m).clamp(-1.0, 1.0) });
            if game == Game::Smash64 {
                return format!("{:.0} units", in_game(game, u).magnitude());
            }
            if game != Game::Melee {
                return format!("{:.0} units", u.magnitude());
            }
            let g = in_melee(u).magnitude();
            if g >= 0.9999 { "1.0000, full".to_owned() } else { format!("{g:.4}") }
        });
        row(ui, name, text);
    }
}

fn timeline(ui: &mut Ui, x: &Scene) {
    let t = &x.v.smash;
    let k = pal();
    let area = ui.available_rect_before_wrap();
    let Some(last) = t.last_input else {
        muted(ui, "Press something. The picture stops by itself a moment after your last input, so that you can read it.");
        return;
    };
    // Stands still when nothing happens any more.
    let end: Instant = x.v.now.min(last + Duration::from_millis(250));
    let names = 92.0;
    let plot = Rect::from_min_max(area.min + vec2(names, 0.0), area.max - vec2(0.0, 18.0));
    let at = |i: Instant| {
        let before = if i > end { -frames(i - end) } else { frames(end - i) };
        plot.right() - (before / WINDOW) * plot.width()
    };
    let start = end.checked_sub(Duration::from_secs_f32(WINDOW * FRAME_MS / 1000.0)).unwrap_or(end);
    let p = ui.painter();
    for i in 0..=WINDOW as usize {
        let px = lerp(plot.x_range().min..=plot.x_range().max, i as f32 / WINDOW);
        let strong = i % 10 == 0;
        p.vline(px, plot.y_range(), Stroke::new(1.0, if strong { k.line } else { k.grid }));
        if strong {
            let align = if i == 0 { Align2::LEFT_TOP } else if i == WINDOW as usize { Align2::RIGHT_TOP } else { Align2::CENTER_TOP };
            p.text(pos2(px, plot.bottom() + 3.0), align, tr(format!("{}", i as i32 - WINDOW as i32)), regular(11.0), k.muted);
        }
    }
    let seen = |b: u8| t.spans.iter().any(|s| s.button == b && s.to.is_none_or(|e| e >= start) && s.from <= end);
    let buttons: Vec<u8> = x.info.buttons.iter().copied().filter(|b| seen(*b)).take(7).collect();
    let stick = Rect::from_min_size(plot.min, vec2(plot.width(), 62.0));
    let lane = ((plot.height() - 66.0) / buttons.len().max(5) as f32).min(28.0);
    let clip = p.with_clip_rect(plot);
    let name = |y: f32, t: &str, c: Color32| {
        p.text(pos2(area.left(), y), Align2::LEFT_CENTER, tr(t), semibold(12.5), c);
    };
    name(stick.top() + 18.0, "Stick X", k.accent_hi);
    name(stick.top() + 42.0, "Stick Y", k.muted);
    p.hline(plot.x_range(), stick.center().y, Stroke::new(1.0, k.line));
    for (color, get) in [(k.muted, (|s: Stick| s.y) as fn(Stick) -> f32), (k.accent_hi, |s: Stick| s.x)] {
        let mut points: Vec<Pos2> = Vec::new();
        for (i, s) in t.trace.iter().filter(|s| s.0 <= end) {
            let y = stick.center().y - (get(*s) / 110.0).clamp(-1.0, 1.0) * stick.height() * 0.48;
            // Controllers hold a value until the next report.
            if let Some(before) = points.last().copied() {
                points.push(pos2(at(*i), before.y));
            }
            points.push(pos2(at(*i), y));
        }
        if let Some(q) = points.last().copied() {
            points.push(pos2(plot.right(), q.y));
        }
        clip.add(Shape::line(points, Stroke::new(1.8, color)));
    }
    for (i, b) in buttons.iter().enumerate() {
        let y = stick.bottom() + 4.0 + (i as f32 + 0.5) * lane;
        name(y, &x.pad.button_name(*b), k.text);
        for s in t.spans.iter().filter(|s| s.button == *b && s.from <= end) {
            let (from, to) = (at(s.from), s.to.map_or(plot.right(), &at).max(at(s.from) + 3.0));
            let r = Rect::from_min_max(pos2(from, y - lane * 0.36), pos2(to, y + lane * 0.36));
            clip.rect(r, 4, k.pressed, Stroke::new(1.0, k.accent_hi), StrokeKind::Inside);
            if let Some(e) = s.to
                && r.width() > 34.0
            {
                clip.text(r.center(), Align2::CENTER_CENTER, tr(format!("{:.1}", frames(e - s.from))), semibold(11.5), k.text);
            }
        }
    }
}
