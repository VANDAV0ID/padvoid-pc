//! Tools for Super Smash Bros. Melee and Project+.

use super::live_tab::Scene;
use super::theme::*;
use crate::model::{Stick, btn};
use crate::settings::Smash;
use crate::smash::{
    CHARACTERS, DASH, DEAD, FRAME_MS, FULL, Game, Scale, ScaleChoice, SPOT_DODGE, TAP, Tracker, chance_of, dash_chance, frames,
    in_melee, meaning, short_hop_chance,
};
use eframe::egui::*;
use std::time::{Duration, Instant};

/// Frames that the timeline shows.
const WINDOW: f32 = 60.0;

fn squat(s: &Smash) -> u8 {
    match s.game {
        Game::Melee => CHARACTERS.iter().find(|c| c.0 == s.character).map_or(3, |c| c.1),
        Game::ProjectPlus => s.squat,
    }
}

pub fn show(ui: &mut Ui, x: &Scene, s: &mut Smash) {
    let w = ui.available_width();
    let t = &x.v.smash;
    let squat = squat(s);
    card(ui, vec2(w, 182.0), "Your game", |ui| setup(ui, x, s, squat));
    ui.add_space(GAP - 8.0);

    let left = ((w - GAP) * 0.52).floor();
    let right = w - GAP - left;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(left, 470.0), "Stick zones", |ui| zones(ui, x, s.game));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = GAP;
            card(ui, vec2(right, 262.0), "Wavedash", |ui| wavedash(ui, t, s.game, squat));
            card(ui, vec2(right, 470.0 - 262.0 - GAP), "Short hop", |ui| short_hop(ui, t, squat));
        });
    });
    ui.add_space(GAP - 8.0);

    card(ui, vec2(w, 268.0), "Last second, frame by frame", |ui| timeline(ui, x));
    ui.add_space(GAP - 8.0);

    let third = ((w - GAP * 2.0) / 3.0).floor();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        card(ui, vec2(third, 246.0), "Dash back", |ui| dash_back(ui, t, s.game));
        card(ui, vec2(third, 246.0), "Snapback", |ui| snapback(ui, t));
        card(ui, vec2(w - (third + GAP) * 2.0, 246.0), "Full tilt and inputs", |ui| full_tilt(ui, x, s.game));
    });
}

fn setup(ui: &mut Ui, x: &Scene, s: &mut Smash, squat: u8) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (game, name) in [(Game::Melee, "Melee"), (Game::ProjectPlus, "Project+")] {
            if choice(ui, s.game == game, name, 84.0) {
                s.game = game;
            }
        }
        ui.add_space(8.0);
        match s.game {
            Game::Melee => {
                let shown = format!("{}, jump squat {squat} frames", s.character);
                ComboBox::from_id_salt("character").width(250.0).height(420.0).selected_text(shown).show_ui(ui, |ui| {
                    for (name, n) in CHARACTERS {
                        if ui.selectable_label(s.character == name, format!("{name}, {n}")).clicked() {
                            s.character = name.to_owned();
                        }
                    }
                });
            }
            Game::ProjectPlus => {
                ui.label("Jump squat of your character");
                let mut n = f32::from(s.squat);
                ui.spacing_mut().slider_width = 130.0;
                ui.add(Slider::new(&mut n, 2.0..=9.0).step_by(1.0).suffix(" frames").fixed_decimals(0));
                s.squat = n as u8;
            }
        }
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
        let r = ComboBox::from_id_salt("scale").width(250.0).selected_text(label(s.scale)).show_ui(ui, |ui| {
            for c in [ScaleChoice::Auto, ScaleChoice::GameCube, ScaleChoice::Full] {
                ui.selectable_value(&mut s.scale, c, label(c));
            }
        });
        r.response.on_hover_text(
            "GameCube controllers and box controllers send the numbers that the game uses. With other controllers, an emulator \
             usually stretches the stick so that full tilt is 1.0.",
        );
    });
    ui.add_space(2.0);
    ui.spacing_mut().item_spacing.y = 6.0;
    for (name, list) in [("Jump with", &mut s.jump), ("Air dodge with", &mut s.dodge)] {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            cell(ui, 104.0, 34.0, RichText::new(name).size(13.0).color(pal().muted));
            for b in [btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH, btn::L1, btn::R1, btn::L2, btn::R2] {
                if !x.info.buttons.contains(&b) {
                    continue;
                }
                let on = list.contains(&b);
                if choice(ui, on, &x.pad.button_name(b), 44.0) {
                    if on {
                        list.retain(|o| *o != b);
                    } else {
                        list.push(b);
                    }
                }
            }
        });
    }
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
    let full = if melee { FULL } else { 100.0 };
    let r = size * 0.5 * 0.96;
    let one = r / full;
    p.circle_filled(c, r, k.bg);
    if melee {
        // Inside these bands, the game ignores one axis.
        let dead = DEAD * one;
        let reach = (r * r - dead * dead).sqrt();
        p.rect_filled(Rect::from_center_size(c, vec2(dead * 2.0, reach * 2.0)), 0, k.card);
        p.rect_filled(Rect::from_center_size(c, vec2(reach * 2.0, dead * 2.0)), 0, k.card);
        p.rect_filled(Rect::from_center_size(c, Vec2::splat(dead * 2.0)), 0, k.line);
        for (limit, angle, strength) in [(DASH, 0.0, 0.42), (DASH, 180.0, 0.42), (TAP, 90.0, 0.20), (TAP, 270.0, 0.20)] {
            cap(p, c, r, limit / FULL, angle, k.accent.gamma_multiply(strength));
        }
        let text = |x: f32, y: f32, t: &str| {
            p.text(c + vec2(x, -y) * one, Align2::CENTER_CENTER, t, semibold(12.0), k.text);
        };
        text(71.5, 0.0, "Dash");
        text(-71.5, 0.0, "Dash");
        text(0.0, 66.0, "Tap jump");
        text(0.0, -66.0, "Fast fall");
        p.text(c + vec2(0.0, 17.0 * one), Align2::CENTER_CENTER, "Deadzone", regular(11.0), k.muted);
        // The notch for shield drops without UCF.
        for side in [-1.0f32, 1.0] {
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
    let a = game.best_angle().to_radians();
    for side in [-1.0, 1.0] {
        p.add(Shape::dashed_line(&[c, c + vec2(side * a.cos(), a.sin()) * r], Stroke::new(1.3, k.edge), 5.0, 5.0));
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
        }
        row(ui, "X units", format!("{:+.0}", units.x));
        row(ui, "Y units", format!("{:+.0}", units.y));
        row(ui, "Angle", if units.magnitude() > 8.0 { format!("{:.1}°", units.angle()) } else { "–".into() });
    }
    let below = Rect::from_min_max(pos2(all.left(), all.bottom() - 54.0), all.max);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(below).layout(Layout::top_down(Align::Min)));
    muted(
        &mut ui,
        if melee {
            "Dash from 0.8000, tap jump and fast fall from 0.6625. The bright marks on the edge are the shield drop range without \
             UCF, -0.6625 to -0.6875. Dashed lines point to the longest wavedash."
        } else {
            "The circle is 100 units, the range that Project+ uses. Dashed lines point to the longest wavedash. Exact zones are not \
             published for Project+, so none are drawn."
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
        p.text(pos2(at(i as f32), bar.bottom() + 5.0), Align2::CENTER_TOP, i.to_string(), regular(11.0), k.muted);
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

fn wavedash(ui: &mut Ui, t: &Tracker, game: Game, squat: u8) {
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
    let best = game.best_angle();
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

fn short_hop(ui: &mut Ui, t: &Tracker, squat: u8) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let (safe, top) = (f32::from(squat) - 1.0, f32::from(squat) + 5.0);
    match t.hold {
        Some(h) => {
            let f = frames(h);
            let chance = short_hop_chance(f, squat);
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
            let chance = t.dashes.iter().map(|d| dash_chance(*d)).sum::<f32>() / n;
            row(ui, if game == Game::Melee { "Works without UCF" } else { "Never seen in the tilt zone" }, format!("{:.0}%", chance * 100.0));
            row(ui, "Dashes", format!("last {n}"));
        }
        None => verdict(ui, "Flick the stick".into(), "left or right".into()),
    }
    ui.add_space(2.0);
    muted(
        ui,
        "If the game looks while the stick is between 0.2875 and 0.8000, Melee turns slowly instead of dashing back. UCF \
         forgives one such frame.",
    );
}

fn snapback(ui: &mut Ui, t: &Tracker) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let worst = |i: usize| t.swings[i].iter().copied().fold(0.0f32, f32::max);
    if t.swings.iter().all(|s| s.is_empty()) {
        verdict(ui, "Let the stick go".into(), "from full tilt".into());
    } else {
        let w = worst(0).max(worst(1));
        verdict(ui, if w >= DEAD { "Too much".into() } else { "Safe".into() }, format!("{w:.0} units past the center at worst"));
        for (i, name) in ["Sideways, last", "Up or down, last"].into_iter().enumerate() {
            let last = t.swings[i].back().map_or("–".to_owned(), |v| format!("{v:.0} units"));
            row(ui, name, last);
        }
        row(ui, "Releases", format!("{}", t.swings[0].len() + t.swings[1].len()));
    }
    ui.add_space(2.0);
    muted(ui, "A released stick swings past the center. From 23 units on, Melee sees the other direction and turns your character around.");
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
            if game == Game::ProjectPlus {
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
            p.text(pos2(px, plot.bottom() + 3.0), align, format!("{}", i as i32 - WINDOW as i32), regular(11.0), k.muted);
        }
    }
    let seen = |b: u8| t.spans.iter().any(|s| s.button == b && s.to.is_none_or(|e| e >= start) && s.from <= end);
    let buttons: Vec<u8> = x.info.buttons.iter().copied().filter(|b| seen(*b)).take(7).collect();
    let stick = Rect::from_min_size(plot.min, vec2(plot.width(), 62.0));
    let lane = ((plot.height() - 66.0) / buttons.len().max(5) as f32).min(28.0);
    let clip = p.with_clip_rect(plot);
    let name = |y: f32, t: &str, c: Color32| {
        p.text(pos2(area.left(), y), Align2::LEFT_CENTER, t, semibold(12.5), c);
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
                clip.text(r.center(), Align2::CENTER_CENTER, format!("{:.1}", frames(e - s.from)), semibold(11.5), k.text);
            }
        }
    }
}
