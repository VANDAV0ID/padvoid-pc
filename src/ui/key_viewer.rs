//! The viewer for keyboard and mouse: a second separate window for OBS, next to the one for
//! controllers (`padvoid-pc --kbm-viewer`).
//!
//! It reads keys and the mouse while games are in front, but only as long as its window is open and
//! only the part that is switched on. Like the other viewer it draws in flat, solid colours.

use super::mouse_page::outline;
use super::pad_art::{value_boxes, value_grid};
use super::pad_view::Skin;
use super::theme::{self, color, mix, semibold};
use super::viewer;
use super::words::tr;
use crate::backend::Backend;
use crate::keys::{self, Key, KeySet};
use crate::mouse::{self, BACK, BUTTONS, FORWARD, LEFT, MIDDLE, RIGHT};
use crate::settings::{self, Settings};
use eframe::egui::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant, SystemTime};

pub const TITLE: &str = "PadVoid KBM Viewer";
const SMALLEST: Vec2 = vec2(200.0, 90.0);

/// What is pressed at one moment.
#[derive(Clone, Debug, Default)]
pub struct State {
    /// Keys that are down, the oldest first.
    pub held: Vec<Key>,
    /// How deep keys are, from 0 to 1.
    pub depths: BTreeMap<Key, f32>,
    pub buttons: [bool; BUTTONS.len()],
    /// Up is positive.
    pub wheel: i32,
    /// Direction and speed of the mouse, at most 1 long. Down is positive.
    pub movement: Vec2,
    pub values: Vec<(String, String)>,
}

impl State {
    /// A moment for the preview in the settings.
    pub fn sample(s: &settings::KeyViewer) -> Self {
        let mut values = Vec::new();
        for (on, name, value) in [
            (s.per_second, "Keys per second", "6"),
            (s.per_minute, "Keys per minute", "212"),
            (s.clicks, "Clicks per second", "4"),
            (s.speed, "Mouse speed", "38 cm/s"),
        ] {
            if on {
                values.push((name.to_owned(), value.to_owned()));
            }
        }
        Self {
            held: vec![0x2A, 0x11],
            depths: [(0x20, 0.45)].into(),
            buttons: [true, false, false, false, false],
            wheel: 0,
            movement: vec2(0.55, -0.30),
            values,
        }
    }
}

/// How fast the mouse moved in the last moment, in counts per second. Down is positive.
fn speed(l: &mouse::MouseLive, now: Instant) -> Vec2 {
    const WINDOW: Duration = Duration::from_millis(50);
    let recent = |t: &&mouse::Move| now.saturating_duration_since(t.at) < WINDOW;
    let (Some(last), Some(first)) = (l.trail.back().filter(recent), l.trail.iter().rev().take_while(recent).last()) else { return Vec2::ZERO };
    vec2((last.x - first.x) as f32, (first.y - last.y) as f32) / WINDOW.as_secs_f32()
}

/// The names on the keys, which are only asked for once.
#[derive(Default)]
pub struct Names(HashMap<Key, String>);

impl Names {
    pub fn fill(&mut self, backend: &dyn Backend, keys: impl Iterator<Item = Key>) {
        for key in keys {
            self.0.entry(key).or_insert_with(|| match (backend.key_name(key), keys::usual_name(key)) {
                (Some(n), _) => n,
                (_, Some(n)) => n.to_owned(),
                _ => match key {
                    0x64..=0x6E => format!("F{}", key - 0x64 + 13),
                    _ => format!("{key:03X}"),
                },
            });
        }
    }

    fn get(&self, key: Key) -> &str {
        self.0.get(&key).map(String::as_str).or(keys::usual_name(key)).unwrap_or("?")
    }
}

fn skin(s: &settings::KeyViewer) -> Skin {
    let accent = color(s.accent);
    Skin {
        body: Some([color(s.keys); 2]),
        line: color(s.line),
        width: s.outline_width,
        part: color(s.keys),
        part_line: color(s.line),
        cap: mix(color(s.keys), color(s.line), 0.30),
        ink: color(s.letters),
        on: accent,
        on_line: mix(accent, Color32::WHITE, 0.45),
        on_ink: if theme::contrast(Color32::WHITE, accent) >= 3.0 { Color32::WHITE } else { Color32::BLACK },
        real_colors: false,
        bright: color(s.letters),
        bold: 1.0,
        backing: None,
        key: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn key_cap(p: &Painter, r: Rect, key: Key, name: &str, down: bool, depth: f32, unit: f32, k: &Skin) {
    let round = unit * 0.17;
    p.rect_filled(r, round, if down { k.on } else { k.part });
    if !down && depth > 0.02 {
        // The colour follows the key on its way down.
        let part = r.with_max_y(lerp(r.top()..=r.bottom(), depth.min(1.0)));
        p.with_clip_rect(part.intersect(p.clip_rect())).rect_filled(r, round, mix(k.part, k.on, 0.65));
    }
    p.rect_stroke(r, round, Stroke::new(k.width, if down { k.on_line } else { k.part_line }), StrokeKind::Inside);
    let ink = if down { k.on_ink } else { k.ink };
    let turn = match key {
        0x148 => Some(vec2(0.0, -1.0)),
        0x150 => Some(vec2(0.0, 1.0)),
        0x14B => Some(vec2(-1.0, 0.0)),
        0x14D => Some(vec2(1.0, 0.0)),
        _ => None,
    };
    if let Some(d) = turn {
        let (c, a) = (r.center(), unit * 0.15);
        let side = vec2(d.y, d.x) * a * 1.15;
        p.add(Shape::convex_polygon(vec![c + d * a, c - d * a * 0.8 + side, c - d * a * 0.8 - side], ink, Stroke::NONE));
        return;
    }
    let size = unit * if name.chars().count() == 1 { 0.40 } else { 0.25 };
    let text = tr(name);
    let mut g = p.layout_no_wrap(text.clone(), semibold(size), ink);
    let room = r.width() - unit * 0.18;
    if g.size().x > room {
        g = p.layout_no_wrap(text, semibold(size * room / g.size().x), ink);
    }
    p.galley(r.center() - g.size() / 2.0, g, ink);
}

fn keyboard(p: &Painter, r: Rect, s: &settings::KeyViewer, iso: bool, state: &State, names: &Names, k: &Skin) {
    let depth = |key: Key| if s.depth { state.depths.get(&key).copied().unwrap_or(0.0) } else { 0.0 };
    if s.set == KeySet::Pressed {
        // The size does not follow the number of keys, or they would jump all the time.
        let unit = r.height().min(r.width() / 4.6);
        let widths: Vec<f32> = state.held.iter().map(|key| if names.get(*key).chars().count() == 1 { 1.0 } else { 1.5 }).collect();
        let total: f32 = widths.iter().sum();
        let unit = unit.min(r.width() / total.max(1.0));
        let mut x = r.center().x - total * unit / 2.0;
        for (key, w) in state.held.iter().zip(widths) {
            let cap = Rect::from_min_size(pos2(x, r.center().y - unit / 2.0), vec2(w, 1.0) * unit).shrink(unit * 0.04);
            key_cap(p, cap, *key, names.get(*key), true, 1.0, unit, k);
            x += w * unit;
        }
        return;
    }
    let caps = s.set.caps(iso);
    let (columns, rows) = extent(&caps);
    let unit = (r.width() / columns).min(r.height() / rows);
    let origin = r.center() - vec2(columns, rows) * unit / 2.0;
    for cap in &caps {
        let kr = Rect::from_min_size(origin + vec2(cap.x, cap.y) * unit, vec2(cap.w, cap.h) * unit).shrink(unit * 0.04);
        key_cap(p, kr, cap.key, names.get(cap.key), state.held.contains(&cap.key), depth(cap.key), unit, k);
    }
}

fn extent(caps: &[keys::Cap]) -> (f32, f32) {
    caps.iter().fold((1.0, 1.0), |a, c| (a.0.max(c.x + c.w), a.1.max(c.y + c.h)))
}

/// Width of the mouse with its side buttons, as a share of its height.
const MOUSE: f32 = 0.64;

fn mouse_picture(p: &Painter, r: Rect, s: &settings::KeyViewer, state: &State, k: &Skin) {
    let hh = r.height().min(r.width() / MOUSE) * 0.5;
    let hw = hh * 0.575;
    // The side buttons need some room on the left.
    let c = r.center() + vec2(hh * 0.045, 0.0);
    let edge = |from: f32, to: f32, side: f32| outline(c, vec2(hw, hh), from, to, side);
    let body_line = Stroke::new(k.width, k.line);
    let colors = |b: usize| if state.buttons[b] { (k.on, Stroke::new(k.width, k.on_line)) } else { (k.part, Stroke::new(k.width, k.part_line)) };
    for (b, y) in [(FORWARD, -0.10), (BACK, 0.16)] {
        let (fill, line) = colors(b);
        let side = Rect::from_center_size(c + vec2(-hw - hh * 0.02, hh * y), vec2(hh * 0.13, hh * 0.23));
        p.rect(side, hh * 0.05, fill, line, StrokeKind::Inside);
    }
    let mut body = edge(0.0, 1.0, 1.0);
    body.extend(edge(0.0, 1.0, -1.0).into_iter().rev());
    p.add(Shape::convex_polygon(body.clone(), color(s.body), Stroke::NONE));
    let split = 0.42;
    for (b, side) in [(LEFT, -1.0f32), (RIGHT, 1.0)] {
        let (fill, line) = colors(b);
        let mut shape = edge(0.004, split, side);
        shape.push(c + vec2(side * hh * 0.012, -hh + 2.0 * hh * split));
        shape.push(c + vec2(side * hh * 0.012, -hh * 0.995));
        p.add(Shape::convex_polygon(shape.clone(), fill, Stroke::NONE));
        shape.push(shape[0]);
        p.add(Shape::line(shape, line));
    }
    body.push(body[0]);
    p.add(Shape::line(body, body_line));
    let wheel = Rect::from_center_size(c - vec2(0.0, hh * 0.56), vec2(hh * 0.16, hh * 0.40));
    p.rect_filled(wheel.expand(hh * 0.035), hh * 0.11, color(s.body));
    let (fill, line) = colors(MIDDLE);
    p.rect(wheel, hh * 0.08, fill, line, StrokeKind::Inside);
    // Both arrows are always there, so that nothing jumps.
    for up in [1, -1] {
        let on = state.wheel == up;
        let d = -up as f32;
        let (o, a) = (wheel.center() + vec2(0.0, d * hh * 0.10), hh * 0.036);
        let c = if on && !state.buttons[MIDDLE] { k.on_line } else if state.buttons[MIDDLE] { k.on_ink } else { mix(k.part, k.line, 0.7) };
        p.add(Shape::convex_polygon(vec![o + vec2(0.0, d * a), o + vec2(a * 1.2, -d * a * 0.7), o + vec2(-a * 1.2, -d * a * 0.7)], c, Stroke::NONE));
    }
    if s.movement {
        let (o, size) = (c + vec2(0.0, hh * 0.36), hh * 0.34);
        p.circle(o, size, k.part, body_line);
        for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
            p.line_segment([o - d * size * 0.9, o + d * size * 0.9], Stroke::new((k.width * 0.5).max(1.0), mix(k.part, k.line, 0.45)));
        }
        let to = o + state.movement * size * 0.78;
        p.line_segment([o, to], Stroke::new(k.width * 1.3, k.on));
        p.circle(to, size * 0.17, k.on, Stroke::new(k.width * 0.8, k.on_line));
    }
}

/// Draws the picture. The settings page uses it as a preview.
pub fn draw(p: &Painter, rect: Rect, s: &settings::KeyViewer, iso: bool, state: &State, names: &Names) {
    p.rect_filled(rect, 0, color(s.background));
    let k = skin(s);
    let mut area = rect.shrink(rect.width().min(rect.height()) * 0.05);
    if !s.keyboard && !s.mouse {
        value_grid(p, area, &state.values, &k);
        return;
    }
    if !state.values.is_empty() {
        let height = (area.height() * 0.17).min(area.width() * 0.10);
        value_boxes(p, area.with_min_y(area.bottom() - height), &state.values, &k);
        area.max.y -= height + area.height() * 0.04;
    }
    // The widths for a height of 1.
    let caps = s.set.caps(iso);
    let wide = if caps.is_empty() { 2.6 } else { extent(&caps).0 / extent(&caps).1 };
    let small = matches!(s.set, KeySet::Movement | KeySet::Arrows | KeySet::Pressed);
    let tall = if small { 1.0 } else { 0.86 };
    let (keys_w, mouse_w) = (if s.keyboard { wide } else { 0.0 }, if s.mouse { MOUSE * tall } else { 0.0 });
    let gap = if s.keyboard && s.mouse { 0.10 } else { 0.0 };
    let h = area.height().min(area.width() / (keys_w + gap + mouse_w));
    let mut x = area.center().x - (keys_w + gap + mouse_w) * h / 2.0;
    let mut place = |w: f32, tall: f32| {
        let r = Rect::from_center_size(pos2(x + w * h / 2.0, area.center().y), vec2(w, tall) * h);
        x += (w + gap) * h;
        r
    };
    for mouse in [s.mouse_left, !s.mouse_left] {
        if mouse && s.mouse {
            mouse_picture(p, place(mouse_w, tall), s, state, &k);
        } else if !mouse && s.keyboard {
            keyboard(p, place(keys_w, 1.0), s, iso, state, names, &k);
        }
    }
}

struct Window {
    backend: Arc<dyn Backend>,
    keys: Arc<keys::Reader>,
    mice: Arc<mouse::Reader>,
    settings: Settings,
    letters: theme::Letters,
    modified: Option<SystemTime>,
    checked: Instant,
    names: Names,
    movement: Vec2,
}

impl Window {
    fn reload(&mut self, ctx: &Context) {
        if self.checked.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.checked = Instant::now();
        let m = viewer::modified();
        if m == self.modified {
            return;
        }
        self.modified = m;
        let s = Settings::load();
        if s.key_viewer != self.settings.key_viewer {
            viewer::window_options(ctx, s.key_viewer.border, s.key_viewer.on_top);
        }
        self.settings = s;
    }

    /// Everything that is pressed on all keyboards and mice.
    fn state(&mut self, now: Instant, dt: f32) -> State {
        let s = &self.settings.key_viewer;
        let mut o = State::default();
        let (mut per_second, mut per_minute, mut clicks) = (0, 0, 0);
        for k in self.keys.keyboards() {
            let l = k.live();
            o.held.extend(&l.held);
            per_second += l.per_second(now);
            per_minute += l.per_minute(now).unwrap_or(0);
        }
        if s.keyboard && s.depth {
            o.depths = self.keys.depths().iter().filter(|d| d.1.now > 0.0).map(|(k, d)| (*k, d.now)).collect();
        }
        let mut fastest = Vec2::ZERO;
        for m in self.mice.mice() {
            let l = m.live();
            for (on, b) in o.buttons.iter_mut().zip(&l.buttons) {
                *on |= b.down.is_some();
            }
            clicks += l.per_second(now);
            if let Some((at, up)) = l.wheel.last()
                && now.saturating_duration_since(at) < Duration::from_millis(160)
            {
                o.wheel = if up { 1 } else { -1 };
            }
            let v = speed(&l, now);
            if v.length() > fastest.length() {
                fastest = v;
            }
        }
        // Slow and fast movements both stay visible, and the dot glides instead of jumping.
        let length = fastest.length() * s.movement_scale;
        let to = if length > 0.0 { fastest.normalized() * (1.0 - (-length / 5000.0).exp()) } else { Vec2::ZERO };
        self.movement += (to - self.movement) * (1.0 - (-dt * 28.0).exp());
        if self.movement.length() < 0.004 {
            self.movement = Vec2::ZERO;
        }
        o.movement = self.movement;
        let cm = fastest.length() / self.settings.mouse.dpi.max(1) as f32 * 2.54;
        for (on, name, value) in [
            (s.per_second, "Keys per second", per_second.to_string()),
            (s.per_minute, "Keys per minute", per_minute.to_string()),
            (s.clicks, "Clicks per second", clicks.to_string()),
            (s.speed, "Mouse speed", format!("{cm:.0} cm/s")),
        ] {
            if on {
                o.values.push((name.to_owned(), value));
            }
        }
        o
    }
}

impl eframe::App for Window {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        color(self.settings.key_viewer.background).to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.reload(&ctx);
        self.letters.follow(&ctx, self.settings.language, false);
        let s = self.settings.key_viewer.clone();
        // What is not shown is not read.
        if self.keys.want(s.keyboard || s.per_second || s.per_minute, true) {
            self.backend.read_keyboards(self.keys.clone());
        }
        if self.mice.want(s.mouse || s.clicks || s.speed, true) {
            self.backend.read_mice(self.mice.clone());
        }
        let now = Instant::now();
        let state = self.state(now, ctx.input(|i| i.stable_dt).min(0.1));
        let iso = self.settings.keyboard.iso.unwrap_or_else(|| self.backend.key_name(0x2B).is_some_and(|n| n != "\\"));
        let shown: Vec<Key> = s.set.caps(iso).iter().map(|c| c.key).chain(state.held.iter().copied()).collect();
        self.names.fill(self.backend.as_ref(), shown.into_iter());
        CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            let r = ui.max_rect();
            draw(ui.painter(), r, &s, iso, &state, &self.names);
            // Escape is a key to show, so it only closes a window that has no button for that.
            viewer::move_and_size(ui, r, s.border, SMALLEST, !s.border);
        });
        let busy = !state.held.is_empty() || !state.depths.is_empty() || state.buttons.contains(&true) || state.wheel != 0 || state.movement != Vec2::ZERO;
        if busy {
            ctx.request_repaint();
        } else {
            // The first press after a pause wakes the window up by itself.
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

/// Redraws as soon as something is pressed or moves. Until then the window rests.
fn wake(keys: Arc<keys::Reader>, mice: Arc<mouse::Reader>, ctx: Context) {
    let _ = std::thread::Builder::new().name("wake".into()).spawn(move || {
        let mut before = (0u64, 0i64, 0u64);
        loop {
            std::thread::sleep(Duration::from_millis(3));
            let mut now = (0u64, 0i64, 0u64);
            for k in keys.keyboards() {
                now.0 += k.live().events.back().map_or(0, |e| e.seq);
            }
            for m in mice.mice() {
                let l = m.live();
                now.1 += l.x.wrapping_mul(3).wrapping_add(l.y);
                now.2 += u64::from(l.wheel.up) + u64::from(l.wheel.down) + l.last_press().map_or(0, |p| p.seq);
            }
            if now != before {
                before = now;
                ctx.request_repaint();
            }
        }
    });
}

/// Opens the viewer and blocks until it is closed.
pub fn run(backend: Arc<dyn Backend>) -> eframe::Result {
    let settings = Settings::load();
    let s = &settings.key_viewer;
    let options = viewer::window(TITLE, "padvoid-kbm-viewer", vec2(900.0, 420.0), SMALLEST, s.border, s.on_top);
    let start = move |cc: &eframe::CreationContext<'_>| {
        theme::install_fonts(&cc.egui_ctx);
        #[cfg(windows)]
        theme::window_icons(cc);
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        viewer::listen(Arc::default(), cc.egui_ctx.clone());
        let (keys, mice) = (Arc::new(keys::Reader::default()), Arc::new(mouse::Reader::default()));
        keys.everywhere.store(true, Ordering::Relaxed);
        mice.everywhere.store(true, Ordering::Relaxed);
        wake(keys.clone(), mice.clone(), cc.egui_ctx.clone());
        Ok(Box::new(Window {
            backend,
            keys,
            mice,
            settings,
            letters: Default::default(),
            modified: viewer::modified(),
            checked: Instant::now(),
            names: Names::default(),
            movement: Vec2::ZERO,
        }) as Box<dyn eframe::App>)
    };
    eframe::run_native(TITLE, options, Box::new(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speed_only_counts_the_last_moment() {
        let start = Instant::now();
        let mut l = mouse::MouseLive::default();
        let at = |ms: u64| start + Duration::from_millis(ms);
        for ms in 0..100 {
            l.moved(at(ms), 10, -5);
        }
        let v = speed(&l, at(99));
        assert!((v.x - 9800.0).abs() < 400.0 && (v.y + 4900.0).abs() < 200.0, "{v:?}");
        assert_eq!(speed(&l, at(200)), Vec2::ZERO);
    }

    #[test]
    #[ignore = "writes pictures to look at"]
    fn pictures_of_the_kbm_viewer() {
        let mut names = Names::default();
        names.fill(crate::backend::native().as_ref(), KeySet::Full.caps(true).iter().map(|c| c.key));
        for (i, (set, _)) in KeySet::ALL.into_iter().enumerate() {
            let s = settings::KeyViewer { set, mouse_left: i % 3 == 2, per_second: i % 2 == 1, clicks: i % 2 == 1, background: [58, 60, 66], ..Default::default() };
            let size = [900, 420];
            let rgb = super::super::picture::render(size, 1.0, 2, |ui| draw(ui.painter(), ui.max_rect(), &s, true, &State::sample(&s), &names));
            super::super::picture::save(&format!("Kbm{set:?}"), size, &rgb);
        }
        let s = settings::KeyViewer { keyboard: false, mouse: false, per_second: true, per_minute: true, clicks: true, speed: true, ..Default::default() };
        let rgb = super::super::picture::render([900, 420], 1.0, 2, |ui| draw(ui.painter(), ui.max_rect(), &s, true, &State::sample(&s), &names));
        super::super::picture::save("KbmValues", [900, 420], &rgb);
    }
}
