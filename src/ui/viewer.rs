//! The input viewer: a separate window with a plain background that OBS can remove.
//!
//! It runs as its own process (`padvoid-pc --viewer`) and follows the selection of the main
//! window. Everything is drawn in flat, solid colours, because glow and transparency would leave
//! a coloured fringe after keying.

use super::pad_art::{self, value_boxes};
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
    modified: Option<SystemTime>,
    checked: Instant,
    /// Kept while a controller is gone, so that a short dropout does not empty the picture.
    pad: Pad,
}

fn modified() -> Option<SystemTime> {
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

/// Draws the viewer's picture. The settings page uses it as a preview.
pub fn draw(p: &Painter, rect: Rect, s: &settings::Viewer, state: &PadState, pad: &Pad, paths: [&Outline; 2], values: &[(String, String)]) {
    p.rect_filled(rect, 0, color(s.background));
    let mut area = rect.shrink(rect.width().min(rect.height()) * 0.04);
    let skin = skin(s);
    if !values.is_empty() {
        let height = (area.height() * 0.13).min(area.width() * 0.10);
        value_boxes(p, area.with_min_y(area.bottom() - height), values, &skin);
        area.max.y -= height + area.height() * 0.03;
    }
    let shown = s.stick_paths.then_some(paths);
    let (picture, sticks) = match (s.controller, s.big_sticks) {
        (true, true) => {
            let y = lerp(area.top()..=area.bottom(), 0.62);
            (Some(area.with_max_y(y)), Some(area.with_min_y(y + area.height() * 0.03)))
        }
        (false, true) => (None, Some(area)),
        _ => (Some(area), None),
    };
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

impl Viewer {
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
            window_options(ctx, &s.viewer);
        }
        self.settings = s;
    }
}

fn window_options(ctx: &Context, s: &settings::Viewer) {
    ctx.send_viewport_cmd(ViewportCommand::Decorations(s.border));
    let level = if s.on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
    ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
}

impl eframe::App for Viewer {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        color(self.settings.viewer.background).to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.reload(&ctx);
        let devices = self.hub.snapshot().devices;
        let key = self.selected.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let device = devices.iter().find(|d| Some(&d.info.key) == key.as_ref()).or(devices.first());
        let mut state = PadState::default();
        let mut paths = [Outline::default(), Outline::default()];
        let mut idle = true;
        let mut numbers = Vec::new();
        if let Some(d) = device {
            let l = d.live();
            self.pad = pad_for(&d.info, &self.settings);
            numbers = values(&l, &d.info, &self.pad, &self.settings.viewer, Instant::now());
            state = l.state.clone();
            idle = l.rate.last().is_none_or(|t| t.elapsed() > Duration::from_millis(500));
            if self.settings.viewer.stick_paths {
                paths = [l.left.edge.clone(), l.right.edge.clone()];
            }
        }
        CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            let r = ui.max_rect();
            draw(ui.painter(), r, &self.settings.viewer, &state, &self.pad, [&paths[0], &paths[1]], &numbers);
            // Without a border, the picture itself moves the window.
            let drag = ui.interact(r, ui.unique_id().with("drag"), Sense::click_and_drag());
            if drag.drag_started_by(PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            let turned = ui.input(|i| i.smooth_scroll_delta().y);
            if turned != 0.0 && !self.settings.viewer.border {
                let size = (r.size() * (1.0 + turned / 600.0)).clamp(vec2(240.0, 180.0), vec2(2400.0, 1800.0));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            }
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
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
fn listen(selected: Arc<Mutex<Option<String>>>, ctx: Context) {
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
    let s = settings.viewer.clone();
    let level = if s.on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal };
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(TITLE)
            .with_app_id("padvoid-viewer")
            .with_inner_size([900.0, 720.0])
            .with_min_inner_size([240.0, 180.0])
            .with_decorations(s.border)
            .with_window_level(level)
            .with_icon(super::icon()),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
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
            modified: modified(),
            checked: Instant::now(),
            pad: Pad::sample(Form::Xbox, Family::Generic),
        }) as Box<dyn eframe::App>)
    };
    eframe::run_native(TITLE, options, Box::new(start))
}
