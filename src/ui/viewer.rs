//! The input viewer: a separate window with a plain background that OBS can remove.
//!
//! It runs as its own process (`padvoid-pc --viewer`) and follows the selection of the main
//! window. Everything is drawn in flat, solid colours, because glow and transparency would leave
//! a coloured fringe after keying.

use super::pad_art::{self, value_boxes, value_grid};
use super::pad_view::{self, Skin};
use super::theme::{self, color, mix};
use crate::backend::Backend;
use crate::hub::{Hub, spawn_manager};
use crate::layouts::{Pad, Shape as Form};
use crate::metrics::Live;
use crate::model::{DeviceInfo, Family, PadState, Stick};
use crate::settings::{self, Settings};
use crate::stick::Outline;
use eframe::egui::*;
use std::io::BufRead;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

pub const TITLE: &str = "PadVoid Viewer";

struct Viewer {
    hub: Arc<Hub>,
    selected: Arc<Mutex<Option<String>>>,
    settings: Settings,
    letters: theme::Letters,
    modified: Option<SystemTime>,
    checked: Instant,
    /// Kept while a controller is gone, so that a short dropout does not empty the picture.
    pad: Pad,
    /// The size that the layout asked for last.
    fitted: Vec2,
}

pub fn modified() -> Option<SystemTime> {
    std::fs::metadata(Settings::path()?).and_then(|m| m.modified()).ok()
}

pub fn skin(s: &settings::Viewer) -> Skin {
    let accent = color(s.accent);
    Skin {
        body: s.filled.then_some([color(s.body); 2]),
        line: color(s.line),
        width: s.outline_width,
        part: color(s.parts),
        part_line: color(s.line),
        cap: mix(color(s.parts), color(s.line), 0.30),
        ink: color(s.line),
        on: accent,
        on_line: mix(accent, Color32::WHITE, 0.45),
        on_ink: if theme::contrast(Color32::WHITE, accent) >= 3.0 { Color32::WHITE } else { Color32::BLACK },
        real_colors: s.real_button_colors,
        // The usual line is made for the body of a controller. Alone over a game, white is easier to see.
        bright: if s.line == settings::Viewer::default().line { Color32::WHITE } else { color(s.line) },
        bold: s.outline_width / settings::Viewer::default().outline_width,
        backing: s.dark_compact.then(|| color(s.parts)),
        key: Some(color(s.background)),
    }
}

/// The layout for the viewer: its own one, or else the one chosen for the controller.
pub fn pad_for(info: &DeviceInfo, s: &Settings) -> Pad {
    let mut pad = Pad::of(info, s.pads.get(&info.model_key()));
    if s.viewer.shape != Form::Auto {
        pad.shape = s.viewer.shape;
    }
    if pad.shape == Form::Axes {
        // The viewer always needs a picture.
        pad.shape = Form::Xbox;
    }
    pad
}

/// The numbers that are switched on, each with its name.
pub fn values(l: &Live, info: &DeviceInfo, pad: &Pad, s: &settings::Viewer, now: Instant) -> Vec<(String, String)> {
    let mut v = Vec::new();
    if s.stick_values {
        let text = |s: Stick| format!("{:+.2}  {:+.2}", s.x, s.y);
        if info.layout.left_stick {
            v.push(("Left stick".into(), text(l.state.left)));
        }
        if info.layout.right_stick {
            v.push(("Right stick".into(), text(l.state.right)));
        }
    }
    if s.clicks {
        let text = l.busiest(now).map_or("0".into(), |(b, n)| format!("{}  {n}", pad.button_name(b)));
        v.push(("Clicks per second".into(), text));
    }
    if s.inputs_per_minute {
        v.push(("Inputs per minute".into(), l.inputs.per_minute(now).map_or("0".into(), |n| n.to_string())));
    }
    v
}

/// Draws the viewer's picture. The settings page uses it as a preview. `turned` is the position of
/// the controller in space, if it is known.
#[allow(clippy::too_many_arguments)]
pub fn draw(p: &Painter, rect: Rect, s: &settings::Viewer, state: &PadState, pad: &Pad, paths: [&Outline; 2], turned: Option<[f32; 4]>, values: &[(String, String)]) {
    p.rect_filled(rect, 0, color(s.background));
    let mut area = rect.shrink(rect.width().min(rect.height()) * 0.04);
    let skin = skin(s);
    let turned = turned.filter(|_| s.gyro);
    if !s.controller && !s.big_sticks && turned.is_none() {
        // Only the numbers are wanted, so they get the whole window.
        value_grid(p, area, values, &skin);
        return;
    }
    if !values.is_empty() {
        let height = (area.height() * 0.13).min(area.width() * 0.10);
        value_boxes(p, area.with_min_y(area.bottom() - height), values, &skin);
        area.max.y -= height + area.height() * 0.03;
    }
    let shown = s.stick_paths.then_some(paths);
    // Up to three pictures share the height. The first one is the most important.
    let parts = [(s.controller, 0.60), (s.big_sticks, 0.36), (turned.is_some(), 0.40)];
    let all: f32 = parts.iter().filter(|p| p.0).map(|p| p.1).sum();
    let gap = area.height() * 0.03;
    let mut y = area.top();
    let [picture, sticks, space] = parts.map(|(on, share)| {
        on.then(|| {
            let h = area.height() * share / all;
            let r = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), h - if share < all { gap } else { 0.0 }));
            y += h;
            r
        })
    });
    if let (Some(r), Some(q)) = (space, turned) {
        pad_view::tilted(p, r, q, pad.shape, &skin);
    }
    if let Some(r) = picture {
        pad_art::controller(p, r, state, pad, &skin, shown);
    }
    if let Some(r) = sticks {
        let size = r.height().min(r.width() * 0.48);
        for (i, (side, stick, path)) in [(-1.0, state.left, paths[0]), (1.0, state.right, paths[1])].into_iter().enumerate() {
            let c = r.center() + vec2(side * size * 0.54, 0.0);
            pad_view::flat_stick(p, c, size * 0.46, stick, shown.map(|_| path), &skin, pad.gates[i]);
        }
    }
}

/// The window for a compact layout is as wide and high as the picture, so that nothing has to be
/// cut off in OBS. `None` keeps the usual size.
fn close_fit(s: &settings::Viewer, shape: Form) -> Option<Vec2> {
    if !shape.is_compact() || !s.controller || s.big_sticks || s.gyro {
        return None;
    }
    let ratio = pad_art::extent(shape).aspect_ratio();
    let picture = if ratio > 1.25 { vec2(900.0, 900.0 / ratio) } else { vec2(720.0 * ratio, 720.0) };
    // The edge, and the row of numbers below the picture.
    let edge = picture.min_elem() * 0.09;
    let numbers = if s.stick_values || s.clicks || s.inputs_per_minute { picture.y * 0.19 } else { 0.0 };
    Some((picture + vec2(edge, edge + numbers)).round())
}

const USUAL: Vec2 = vec2(900.0, 720.0);

impl Viewer {
    /// Follows a change of the layout. After that, the user is free to resize the window.
    fn fit(&mut self, ctx: &Context) {
        let size = close_fit(&self.settings.viewer, self.pad.shape).unwrap_or(USUAL);
        if size != self.fitted {
            self.fitted = size;
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
    }

    fn reload(&mut self, ctx: &Context) {
        if self.checked.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.checked = Instant::now();
        let m = modified();
        if m == self.modified {
            return;
        }
        self.modified = m;
        let s = Settings::load();
        if s.viewer != self.settings.viewer {
            window_options(ctx, s.viewer.border, s.viewer.on_top);
        }
        self.settings = s;
    }
}

fn level(on_top: bool) -> WindowLevel {
    if on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal }
}

pub fn window_options(ctx: &Context, border: bool, on_top: bool) {
    ctx.send_viewport_cmd(ViewportCommand::Decorations(border));
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level(on_top)));
}

/// Without a border, the picture itself moves the window and the wheel changes its size.
pub fn move_and_size(ui: &Ui, r: Rect, border: bool, smallest: Vec2, escape: bool) {
    let ctx = ui.ctx();
    let drag = ui.interact(r, ui.unique_id().with("drag"), Sense::click_and_drag());
    if drag.drag_started_by(PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    let turned = ui.input(|i| i.smooth_scroll_delta().y);
    if turned != 0.0 && !border {
        let size = (r.size() * (1.0 + turned / 600.0)).clamp(smallest, vec2(2400.0, 1800.0));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    }
    if escape && ctx.input(|i| i.key_pressed(Key::Escape)) {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
}

pub fn window(title: &str, id: &str, size: Vec2, smallest: Vec2, border: bool, on_top: bool) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(title)
            .with_app_id(id)
            .with_inner_size(size)
            .with_min_inner_size(smallest)
            .with_decorations(border)
            .with_window_level(level(on_top))
            .with_icon(super::icon()),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    }
}

const SMALLEST: Vec2 = vec2(240.0, 100.0);

impl eframe::App for Viewer {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        color(self.settings.viewer.background).to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.reload(&ctx);
        self.letters.follow(&ctx, self.settings.language, false);
        let devices = self.hub.snapshot().devices;
        let key = self.selected.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let device = devices.iter().find(|d| Some(&d.info.key) == key.as_ref()).or(devices.first());
        let mut state = PadState::default();
        let mut paths = [Outline::default(), Outline::default()];
        let mut idle = true;
        let mut numbers = Vec::new();
        let mut turned = None;
        if let Some(d) = device {
            let l = d.live();
            self.pad = pad_for(&d.info, &self.settings);
            self.fit(&ctx);
            numbers = values(&l, &d.info, &self.pad, &self.settings.viewer, Instant::now());
            state = l.state.clone();
            turned = state.motion.map(|_| l.gyro.q);
            idle = l.rate.last().is_none_or(|t| t.elapsed() > Duration::from_millis(500));
            if self.settings.viewer.stick_paths {
                paths = [l.left.edge.clone(), l.right.edge.clone()];
            }
        }
        CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            let r = ui.max_rect();
            draw(ui.painter(), r, &self.settings.viewer, &state, &self.pad, [&paths[0], &paths[1]], turned, &numbers);
            move_and_size(ui, r, self.settings.viewer.border, SMALLEST, true);
        });
        if idle {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else {
            ctx.request_repaint();
        }
    }
}

/// Follows "select <key>" and "close" from the main window. A viewer that was started alone has
/// nobody to listen to and shows the first controller. If the main window crashes, the viewer stays
/// open so that a recording can go on.
pub fn listen(selected: Arc<Mutex<Option<String>>>, ctx: Context) {
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { return };
            if let Some(key) = line.strip_prefix("select ") {
                *selected.lock().unwrap_or_else(PoisonError::into_inner) = Some(key.trim_end().to_owned());
            } else if line.trim_end() == "close" {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                ctx.request_repaint();
                // A minimized window draws no frames and would miss the request.
                std::thread::sleep(Duration::from_secs(1));
                std::process::exit(0);
            }
            ctx.request_repaint();
        }
    });
}

/// Opens the viewer and blocks until it is closed.
pub fn run(backend: Arc<dyn Backend>) -> eframe::Result {
    let settings = Settings::load();
    let options = window(TITLE, "padvoid-viewer", USUAL, SMALLEST, settings.viewer.border, settings.viewer.on_top);
    let start = move |cc: &eframe::CreationContext<'_>| {
        theme::install_fonts(&cc.egui_ctx);
        #[cfg(windows)]
        theme::window_icons(cc);
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let hub = Arc::new(Hub::default());
        spawn_manager(hub.clone(), backend);
        let selected = Arc::default();
        listen(Arc::clone(&selected), cc.egui_ctx.clone());
        Ok(Box::new(Viewer {
            hub,
            selected,
            settings,
            letters: Default::default(),
            modified: modified(),
            checked: Instant::now(),
            pad: Pad::sample(Form::Xbox, Family::Generic),
            fitted: USUAL,
        }) as Box<dyn eframe::App>)
    };
    eframe::run_native(TITLE, options, Box::new(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_fits_compact_layouts_closely() {
        let s = settings::Viewer { stick_values: false, clicks: false, inputs_per_minute: false, ..Default::default() };
        assert_eq!(close_fit(&s, Form::Xbox), None);
        for shape in Form::ALL.into_iter().filter(|s| s.is_compact()) {
            let size = close_fit(&s, shape).unwrap();
            assert!(size.x >= SMALLEST.x && size.y >= SMALLEST.y && size.x <= 1000.0 && size.y <= 800.0, "{shape:?}: {size:?}");
            // The picture is as wide as the window except for the edge.
            let area = Rect::from_min_size(Pos2::ZERO, size).shrink(size.min_elem() * 0.04);
            let picture = pad_art::extent(shape);
            let scale = (area.width() / picture.width()).min(area.height() / picture.height());
            let used = picture.size() * scale;
            assert!(used.x > size.x * 0.88 && used.y > size.y * 0.88, "{shape:?}: {used:?} of {size:?}");
            let more = close_fit(&settings::Viewer { clicks: true, ..s.clone() }, shape).unwrap();
            assert!(more.y > size.y && more.x == size.x);
        }
        assert_eq!(close_fit(&settings::Viewer { big_sticks: true, ..s }, Form::OutlinePad), None);
    }
}
