//! Colours, fonts and the few building blocks every screen uses.
//!
//! All colours follow from the main and the accent colour in the settings. The defaults use a
//! hand-tuned palette.

use super::words::{Button, Label, RichText, tr};
use crate::lang::{self, Lang};
use crate::notes::Note;
use crate::settings::{DEFAULT_ACCENT, DEFAULT_MAIN, Looks, Rgb};
use eframe::egui::*;
use std::cell::Cell;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub bg: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub hover: Color32,
    pub line: Color32,
    pub grid: Color32,
    /// Outer circle around a stick.
    pub rim: Color32,
    pub accent: Color32,
    /// Accent for text and thin lines. Always readable on a card.
    pub accent_hi: Color32,
    pub accent_dim: Color32,
    pub banner: Color32,
    pub selected: Color32,
    pub pressed: Color32,
    pub button: Color32,
    pub on_button: Color32,
    /// Traced outer edge of a stick.
    pub edge: Color32,
    pub text: Color32,
    pub muted: Color32,
    /// Only for errors.
    pub error: Color32,
    pub body: [Color32; 2],
    pub body_line: Color32,
    /// Buttons and stick wells on the drawn controller.
    pub part: Color32,
    pub part_line: Color32,
    pub cap: Color32,
    pub ink: Color32,
    pub radius: u8,
    pub control_radius: u8,
}

pub const GAP: f32 = 14.0;

pub const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn color(c: Rgb) -> Color32 {
    rgb(c[0], c[1], c[2])
}

const DEFAULT: Palette = Palette {
    bg: rgb(4, 6, 11),
    sidebar: rgb(7, 10, 17),
    card: rgb(11, 16, 27),
    raised: rgb(18, 26, 42),
    hover: rgb(26, 38, 62),
    line: rgb(27, 38, 60),
    grid: rgb(19, 27, 44),
    rim: rgb(46, 68, 112),
    accent: rgb(47, 125, 255),
    accent_hi: rgb(134, 187, 255),
    accent_dim: rgb(20, 48, 96),
    banner: rgb(12, 27, 54),
    selected: rgb(15, 34, 70),
    pressed: rgb(24, 76, 172),
    button: rgb(30, 98, 224),
    on_button: Color32::WHITE,
    edge: rgb(56, 118, 222),
    text: rgb(232, 239, 251),
    muted: rgb(146, 163, 191),
    error: rgb(255, 128, 128),
    body: [rgb(40, 53, 82), rgb(19, 26, 43)],
    body_line: rgb(76, 101, 150),
    part: rgb(9, 13, 23),
    part_line: rgb(62, 82, 122),
    cap: rgb(37, 50, 79),
    ink: rgb(134, 187, 255),
    radius: 18,
    control_radius: 11,
};

thread_local! {
    static CURRENT: Cell<Palette> = const { Cell::new(DEFAULT) };
}

/// The palette in use. Only the thread that draws needs it.
pub fn pal() -> Palette {
    CURRENT.get()
}

fn luminance(c: Color32) -> f32 {
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

/// Contrast ratio from 1 to 21, as used for readability guidelines.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Moves a colour towards `to` until it can be read on `on`.
fn readable(c: Color32, to: Color32, on: Color32, ratio: f32) -> Color32 {
    (0..20).map(|i| mix(c, to, i as f32 / 20.0)).find(|x| contrast(*x, on) >= ratio).unwrap_or(to)
}

impl Palette {
    pub fn of(l: &Looks) -> Palette {
        let mut p = if l.main == DEFAULT_MAIN && l.accent == DEFAULT_ACCENT {
            DEFAULT
        } else {
            Self::derive(color(l.main), color(l.accent))
        };
        if let Some(b) = l.body {
            let b = color(b);
            p.body = [mix(b, Color32::WHITE, 0.10), mix(b, Color32::BLACK, 0.30)];
            p.body_line = mix(b, if luminance(b) > 0.4 { Color32::BLACK } else { Color32::WHITE }, 0.35);
            p.part = mix(b, Color32::BLACK, 0.72);
            p.part_line = mix(b, Color32::BLACK, 0.45);
            p.cap = mix(b, Color32::BLACK, 0.55);
            p.ink = readable(p.accent_hi, Color32::WHITE, p.part, 4.5);
        }
        p.radius = l.radius;
        p.control_radius = (f32::from(l.radius) * 0.62).round() as u8;
        p
    }

    fn derive(main: Color32, accent: Color32) -> Palette {
        let (light, dark) = (DEFAULT.text, rgb(14, 19, 30));
        let is_dark = contrast(light, main) >= contrast(dark, main);
        let (text, away) = if is_dark { (light, Color32::WHITE) } else { (dark, Color32::BLACK) };
        // Surfaces keep the hue of the main colour, so that a dark red main gives dark red cards.
        let top = f32::from(main.r().max(main.g()).max(main.b())).max(1.0);
        // Bright colours have no room left in their own hue, so they are lifted towards white.
        let white = 0.18 + 0.82 * (top / 255.0).powi(2);
        let tint = |v: u8| if top < 2.0 { 1.0 } else { f32::from(v) / top * (1.0 - white) + white };
        // Raised surfaces are lighter on a dark main colour and darker on a light one. Medium
        // colours go the other way, away from the text, because it is hardest to read there.
        let up = if is_dark { luminance(main) < 0.08 } else { luminance(main) < 0.6 };
        let lift = |k: f32| {
            let f = |v: u8| {
                let step = if up { k * tint(v) } else { -k * 0.72 };
                (f32::from(v) + step).round().clamp(0.0, 255.0) as u8
            };
            rgb(f(main.r()), f(main.g()), f(main.b()))
        };
        let (card, raised, line) = (lift(16.0), lift(31.0), lift(49.0));
        let accent_hi = readable(mix(accent, away, if is_dark { 0.35 } else { 0.1 }), away, raised, 4.5);
        let button = mix(accent, Color32::BLACK, 0.12);
        let on_button = if contrast(Color32::WHITE, button) >= 3.6 { Color32::WHITE } else { dark };
        let dim = mix(main, accent, 0.36);
        let part = if is_dark { lift(12.0) } else { mix(main, Color32::BLACK, 0.80) };
        Palette {
            bg: main,
            sidebar: lift(6.0),
            card,
            raised,
            hover: lift(51.0),
            line,
            grid: lift(33.0),
            rim: mix(line, accent, 0.25),
            accent,
            accent_hi,
            // Text sits on this one, so it must stay close enough to the background.
            accent_dim: if contrast(text, dim) >= 4.5 { dim } else { mix(main, accent, 0.18) },
            banner: mix(main, accent, 0.16),
            selected: mix(main, accent, 0.22),
            pressed: if contrast(text, mix(main, accent, 0.58)) >= 4.5 { mix(main, accent, 0.58) } else { dim },
            button,
            on_button,
            edge: mix(main, accent, 0.85),
            text,
            muted: readable(mix(text, card, 0.38), text, raised, 4.5),
            error: readable(rgb(235, 80, 80), text, card, 4.5),
            body: [lift(72.0), lift(32.0)],
            body_line: mix(lift(115.0), accent, 0.15),
            part,
            part_line: lift(98.0),
            cap: lift(68.0),
            ink: readable(accent_hi, if is_dark { away } else { Color32::WHITE }, part, 4.5),
            radius: 18,
            control_radius: 11,
        }
    }
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn install_fonts(ctx: &Context) {
    fonts_for(ctx, &[lang::current()]);
}

fn fonts_for(ctx: &Context, langs: &[Lang]) {
    let mut fonts = FontDefinitions::default();
    let mut bold = fonts.families[&FontFamily::Proportional].clone();
    // Fonts that come with Windows. Other systems keep egui's built-in fonts.
    if cfg!(windows) {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        for (name, file) in [("segoe", "segoeui.ttf"), ("segoe-semibold", "seguisb.ttf")] {
            if let Ok(bytes) = std::fs::read(format!(r"{root}\Fonts\{file}")) {
                fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(bytes)));
                if name == "segoe" {
                    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, name.into());
                } else {
                    bold.insert(0, name.into());
                }
            }
        }
    }
    // Letters that the first font does not have. These files are large, so only when needed.
    for files in langs.iter().filter_map(|l| l.fonts()) {
        for (file, thick) in files.iter().zip([false, true]) {
            let name = file.to_string_lossy().into_owned();
            if !fonts.font_data.contains_key(&name) {
                let Ok(bytes) = std::fs::read(file) else { continue };
                fonts.font_data.insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
            }
            if thick {
                bold.push(name);
            } else {
                fonts.families.entry(FontFamily::Proportional).or_default().push(name.clone());
                fonts.families.entry(FontFamily::Monospace).or_default().push(name);
            }
        }
    }
    fonts.families.insert(FontFamily::Name("semibold".into()), bold);
    ctx.set_fonts(fonts);
}

/// The language of a window, with the letters it needs.
#[derive(Default)]
pub struct Letters {
    lang: Lang,
    /// Also the letters for the names of all languages.
    names: bool,
}

impl Letters {
    /// Call it at the start of every frame.
    pub fn follow(&mut self, ctx: &Context, lang: Lang, names: bool) {
        if (self.lang, self.names) == (lang, names) {
            lang::set(lang);
            return;
        }
        // The names stay readable until the letters of a language are loaded, so one frame waits.
        if self.lang.fonts() != lang.fonts() || self.names != names {
            let all = Lang::ALL.map(|l| l.0);
            let mut wanted = vec![lang];
            if names {
                wanted.extend(all);
            }
            fonts_for(ctx, &wanted);
        }
        ctx.request_repaint();
        *self = Self { lang, names };
    }
}

/// Switches everything to these looks. Cheap enough to call many times per second.
pub fn apply(ctx: &Context, looks: &Looks) {
    let c = Palette::of(looks);
    CURRENT.set(c);
    ctx.set_theme(Theme::Dark);
    ctx.set_zoom_factor(looks.scale);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(10.0, 8.0);
        s.spacing.button_padding = vec2(14.0, 8.0);
        s.spacing.interact_size.y = 34.0;
        s.text_styles = [
            (TextStyle::Heading, semibold(22.0)),
            (TextStyle::Body, regular(14.0)),
            (TextStyle::Button, semibold(13.5)),
            (TextStyle::Small, regular(12.5)),
            (TextStyle::Monospace, FontId::monospace(12.5)),
        ]
        .into();
        let v = &mut s.visuals;
        v.panel_fill = c.bg;
        v.window_fill = c.card;
        v.window_stroke = Stroke::new(1.0, c.line);
        v.window_corner_radius = CornerRadius::same(c.radius);
        v.menu_corner_radius = CornerRadius::same(c.control_radius);
        v.extreme_bg_color = c.bg;
        v.hyperlink_color = c.accent_hi;
        v.selection.bg_fill = c.accent_dim;
        v.selection.stroke = Stroke::new(1.0, c.accent_hi);
        v.slider_trailing_fill = true;
        v.override_text_color = None;
        for (w, fill, line, text) in [
            (&mut v.widgets.noninteractive, c.card, c.line, c.text),
            (&mut v.widgets.inactive, c.raised, c.line, c.text),
            (&mut v.widgets.hovered, c.hover, c.accent, c.text),
            (&mut v.widgets.active, c.accent_dim, c.accent_hi, c.text),
            (&mut v.widgets.open, c.raised, c.accent, c.text),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, line);
            w.fg_stroke = Stroke::new(1.0, text);
            w.corner_radius = CornerRadius::same(c.control_radius);
            w.expansion = 0.0;
        }
    });
}

/// A rounded panel of a fixed size with a title. Content that does not fit is clipped.
pub fn card<R>(ui: &mut Ui, size: Vec2, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let c = pal();
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(rect, c.radius, c.card, Stroke::new(1.0, c.line), StrokeKind::Inside);
    let inner = rect.shrink2(vec2(18.0, 15.0));
    let mut child = ui.new_child(
        UiBuilder::new().id_salt(title).max_rect(inner).layout(Layout::top_down(Align::Min)),
    );
    child.shrink_clip_rect(rect.shrink(1.0));
    if !title.is_empty() {
        child.label(RichText::new(title).font(semibold(14.5)));
    }
    let answer = add(&mut child);
    #[cfg(test)]
    TOO_FULL.with_borrow_mut(|all| {
        let over = child.min_rect().max - inner.max;
        if over.x > 6.0 || over.y > 6.0 {
            all.push(format!("card {title:?} is {:.0} too narrow and {:.0} too low", over.x.max(0.0), over.y.max(0.0)));
        }
    });
    answer
}

#[cfg(test)]
thread_local! {
    /// Cards whose content did not fit.
    pub static TOO_FULL: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A rounded panel as wide as the window and as tall as its content.
pub fn section<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let c = pal();
    Frame::new()
        .fill(c.card)
        .stroke(Stroke::new(1.0, c.line))
        .corner_radius(c.radius)
        .inner_margin(Margin::symmetric(18, 15))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(RichText::new(title).font(semibold(14.5)));
            }
            add(ui)
        })
        .inner
}

/// Goes to the next line if a chip with this text does not fit any more. Frames do not do that.
fn make_room(ui: &mut Ui, text: &str, extra: f32) {
    let w = ui.painter().layout_no_wrap(tr(text), FontId::proportional(12.5), Color32::WHITE).size().x + 26.0 + extra;
    if ui.available_size_before_wrap().x < w {
        ui.end_row();
    }
}

pub fn chip(ui: &mut Ui, text: &str, strong: bool) {
    make_room(ui, text, 0.0);
    let c = pal();
    let (fill, line, color) =
        if strong { (c.accent_dim, c.accent, c.text) } else { (c.raised, c.line, c.muted) };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, line))
        .corner_radius(13.min(c.radius))
        .inner_margin(Margin::symmetric(11, 4))
        .show(ui, |ui| ui.add(Label::new(RichText::new(text).size(12.5).color(color)).extend()));
}

/// A chip with a warning sign that can be clicked.
pub fn alert(ui: &mut Ui, text: &str) -> Response {
    make_room(ui, text, 20.0);
    let c = pal();
    let r = Frame::new()
        .fill(mix(c.raised, c.error, 0.10))
        .stroke(Stroke::new(1.0, c.error))
        .corner_radius(13.min(c.radius))
        .inner_margin(Margin::symmetric(11, 4))
        .show(ui, |ui| {
            // A single label, so that this chip is as tall as the others.
            let mut job = text::LayoutJob::default();
            job.append(&tr(text), 20.0, TextFormat::simple(FontId::proportional(12.5), c.text));
            let r = ui.add(Label::new(job).extend().selectable(false)).rect;
            warning_sign(ui.painter(), Rect::from_center_size(pos2(r.left() + 7.0, r.center().y), vec2(14.0, 14.0)), c.error);
        });
    let r = r.response.interact(Sense::click());
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, tr(text)));
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// A calm chip that says how many results are out of the ordinary. A click explains them.
pub fn notes_chip(ui: &mut Ui, list: &[Note]) {
    if list.is_empty() {
        return;
    }
    let c = pal();
    let hue = mix(c.error, c.muted, 0.35);
    let text = if list.len() == 1 { "1 thing to look at".to_owned() } else { format!("{} things to look at", list.len()) };
    make_room(ui, &text, 14.0);
    let r = Frame::new()
        .fill(c.raised)
        .stroke(Stroke::new(1.0, c.line))
        .corner_radius(13.min(c.radius))
        .inner_margin(Margin::symmetric(11, 4))
        .show(ui, |ui| {
            let mut job = text::LayoutJob::default();
            job.append(&tr(&text), 14.0, TextFormat::simple(FontId::proportional(12.5), c.muted));
            let r = ui.add(Label::new(job).extend().selectable(false)).rect;
            ui.painter().circle_filled(pos2(r.left() + 4.0, r.center().y), 3.5, hue);
        });
    let r = r.response.interact(Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    r.widget_info(|| WidgetInfo::labeled(Role::Button, true, tr(&text)));
    Popup::menu(&r).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_width(430.0);
        ui.spacing_mut().item_spacing.y = 4.0;
        ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for (i, n) in list.iter().enumerate() {
                if i > 0 {
                    ui.add_space(6.0);
                }
                remark(ui, &n.title, &n.text);
            }
        });
    });
}

/// One result that is out of the ordinary, with its explanation.
pub fn remark(ui: &mut Ui, title: &str, text: &str) {
    let c = pal();
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (r, _) = ui.allocate_exact_size(vec2(8.0, 18.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 3.5, mix(c.error, c.muted, 0.35));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(Label::new(RichText::new(title).font(semibold(13.5))).wrap());
            muted(ui, text);
        });
    });
}

pub fn warning_sign(p: &Painter, r: Rect, c: Color32) {
    let s = r.width();
    let at = |x: f32, y: f32| r.min + vec2(x, y) * s;
    p.add(Shape::closed_line(vec![at(0.5, 0.06), at(0.98, 0.92), at(0.02, 0.92)], Stroke::new(s * 0.10, c)));
    p.line_segment([at(0.5, 0.36), at(0.5, 0.62)], Stroke::new(s * 0.11, c));
    p.circle_filled(at(0.5, 0.77), s * 0.065, c);
}

pub fn primary(text: &str) -> eframe::egui::Button<'static> {
    let c = pal();
    Button::new(RichText::new(text).color(c.on_button)).fill(c.button).stroke(Stroke::new(1.0, c.accent))
}

/// One of several choices that belong together.
pub fn choice(ui: &mut Ui, on: bool, text: &str, width: f32) -> bool {
    let c = pal();
    let b = Button::new(RichText::new(text).color(if on { c.text } else { c.muted }))
        .fill(if on { c.accent_dim } else { Color32::TRANSPARENT })
        .stroke(Stroke::new(1.0, if on { c.accent } else { c.line }))
        .min_size(vec2(width, 34.0));
    let r = ui.add(b);
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, tr(text)));
    r.clicked()
}

/// A left-aligned label of a fixed size, so that the controls behind it line up.
pub fn cell(ui: &mut Ui, width: f32, height: f32, text: eframe::egui::RichText) -> Response {
    ui.allocate_ui_with_layout(vec2(width, height), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_size(vec2(width, height));
        ui.add(Label::new(text).truncate())
    })
    .inner
}

/// Hue, saturation and brightness from 0 to 1, as in common paint programs. egui's own version
/// works with linear light, which squeezes all dark colours into one end of the slider.
pub fn to_hsv(c: Rgb) -> [f32; 3] {
    let [r, g, b] = c.map(|v| f32::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, if max > 0.0 { d / max } else { 0.0 }, max]
}

pub fn from_hsv([h, s, v]: [f32; 3]) -> Rgb {
    [5.0f32, 3.0, 1.0].map(|n| {
        let k = (n + h * 6.0) % 6.0;
        let x = v - v * s * k.min(4.0 - k).clamp(0.0, 1.0);
        (x * 255.0).round().clamp(0.0, 255.0) as u8
    })
}

/// A label on the left and a value on the right of the available width.
pub fn row(ui: &mut Ui, label: &str, value: impl Into<String>) {
    // `horizontal` takes its height from the interaction size, which is meant for buttons.
    let height = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 21.0);
    ui.horizontal(|ui| {
        // In some languages the name is much longer. It leaves at least a third to the value.
        let width = ui.painter().layout_no_wrap(tr(label), regular(13.0), Color32::WHITE).size().x;
        let room = ui.available_width() * 0.66;
        let size = if width > room { (13.0 * room / width).max(10.0) } else { 13.0 };
        ui.label(RichText::new(label).size(size).color(pal().muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // In a narrow card, a value gets smaller before it is cut off.
            let value = value.into();
            let width = ui.painter().layout_no_wrap(tr(value.clone()), semibold(13.5), Color32::WHITE).size().x;
            let size = if width > ui.available_width() { (13.5 * ui.available_width() / width * 0.98).max(10.0) } else { 13.5 };
            ui.add(Label::new(RichText::new(value).font(semibold(size))).truncate());
        });
    });
    ui.spacing_mut().interact_size.y = height;
}

pub fn muted(ui: &mut Ui, text: &str) -> Response {
    ui.add(Label::new(RichText::new(text).size(13.0).color(pal().muted)).wrap())
}

/// An on/off switch with a label and an optional explanation. Returns true after a change.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str, hint: &str) -> bool {
    let c = pal();
    let width = ui.available_width();
    let text = ui.painter().layout(tr(label), regular(14.0), c.text, width - 56.0);
    let note = (!hint.is_empty()).then(|| ui.painter().layout(tr(hint), regular(12.5), c.muted, width - 56.0));
    let height = text.size().y + note.as_ref().map_or(0.0, |n| n.size().y + 2.0);
    let (rect, mut r) = ui.allocate_exact_size(vec2(width, height.max(24.0) + 4.0), Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    r.widget_info(|| WidgetInfo::selected(Role::Switch, true, *on, tr(label)));
    let t = ui.ctx().animate_bool(r.id, *on);
    let track = Rect::from_min_size(rect.min + vec2(0.0, 3.0), vec2(40.0, 22.0));
    let line = if r.hovered() || r.has_focus() { c.accent } else { mix(c.line, c.accent, t) };
    let p = ui.painter();
    p.rect(track, 11, mix(c.raised, c.button, t), Stroke::new(1.0, line), StrokeKind::Inside);
    let knob = pos2(lerp(track.left() + 11.0..=track.right() - 11.0, t), track.center().y);
    p.circle_filled(knob, 7.0, mix(c.muted, c.on_button, t));
    let y = rect.top() + if note.is_some() { 0.0 } else { (rect.height() - text.size().y) / 2.0 };
    let below = y + text.size().y + 1.0;
    p.galley(pos2(rect.left() + 52.0, y), text, c.text);
    if let Some(n) = note {
        p.galley(pos2(rect.left() + 52.0, below), n, c.muted);
    }
    r.on_hover_cursor(CursorIcon::PointingHand).changed()
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// Matches the Windows 11 title bar to the app. Windows 10 ignores the request.
#[cfg(windows)]
pub fn tint_title_bar(window: &impl raw_window_handle::HasWindowHandle) {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DwmSetWindowAttribute};
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    for (attribute, c) in [(DWMWA_CAPTION_COLOR, pal().sidebar), (DWMWA_TEXT_COLOR, pal().muted)] {
        let color = u32::from_le_bytes([c.r(), c.g(), c.b(), 0]);
        // SAFETY: the window handle is valid while `window` is borrowed, and both attributes
        // take a 4-byte colour.
        unsafe {
            DwmSetWindowAttribute(h.hwnd.get() as _, attribute as u32, (&raw const color).cast(), size_of::<u32>() as u32);
        }
    }
}

/// Gives the window the icons of the program file. They are made for each size, while one large
/// picture that is made smaller here would turn into a grey dot.
#[cfg(windows)]
pub fn window_icons(window: &impl raw_window_handle::HasWindowHandle) {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON, SM_CXSMICON, SendMessageW, WM_SETICON,
    };
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let hwnd = h.hwnd.get() as _;
    for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
        // SAFETY: the window handle is valid while `window` is borrowed. Number 1 is the icon that
        // build.rs puts into the program file. Without it, LoadImageW returns null. The icons are
        // needed as long as the window is open, so they are never freed.
        unsafe {
            let size = GetSystemMetricsForDpi(metric, GetDpiForWindow(hwnd));
            let icon = LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as _, IMAGE_ICON, size, size, LR_DEFAULTCOLOR);
            if !icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_stays_readable_with_every_colour() {
        let levels = [0u8, 40, 90, 128, 170, 215, 255];
        for r in levels {
            for g in levels {
                for b in levels {
                    for accent in [[47, 125, 255], [255, 255, 0], [0, 0, 0], [255, 255, 255], [128, 128, 128], [r, g, b]] {
                        let p = Palette::of(&Looks { main: [r, g, b], accent, ..Default::default() });
                        let what = format!("main {r},{g},{b} accent {accent:?}");
                        // Mid greys cannot reach more than about 4.6 with either black or white.
                        for (name, a, on, least) in [
                            ("text", p.text, p.card, 4.0),
                            ("text on raised", p.text, p.raised, 4.0),
                            ("muted", p.muted, p.card, 3.2),
                            ("accent text", p.accent_hi, p.card, 3.2),
                            ("button", p.on_button, p.button, 3.4),
                            ("line", p.line, p.card, 1.02),
                        ] {
                            assert!(contrast(a, on) >= least, "{name} {:.2} with {what}", contrast(a, on));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn special_themes_are_readable() {
        use crate::special::{Date, Theme};
        for theme in Theme::GROUPS.iter().flat_map(|g| g.1.iter().copied()) {
            let special = crate::settings::Special { theme: Some(theme), ..Default::default() };
            let p = Palette::of(&special.over(&Looks::default(), Date::new(2026, 7, 1)));
            for (name, a, on, least) in [
                ("text", p.text, p.card, 9.0),
                ("muted", p.muted, p.card, 4.5),
                ("accent text", p.accent_hi, p.card, 4.5),
                ("button", p.on_button, p.button, 3.6),
                ("pressed", p.text, p.pressed, 4.5),
                ("accent", p.accent, p.card, 3.0),
                ("symbols on the controller", p.ink, p.part, 4.5),
            ] {
                assert!(contrast(a, on) >= least, "{name} {:.2} with {}", contrast(a, on), theme.label());
            }
        }
    }

    #[test]
    fn hsv_goes_both_ways() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let c = [r as u8, g as u8, b as u8];
                    assert_eq!(from_hsv(to_hsv(c)), c);
                }
            }
        }
        assert_eq!(from_hsv([0.0, 1.0, 1.0]), [255, 0, 0]);
        assert_eq!(from_hsv([1.0, 1.0, 1.0]), [255, 0, 0]);
        assert_eq!(from_hsv([2.0 / 3.0, 1.0, 0.5]), [0, 0, 128]);
    }

    #[test]
    fn default_colours_are_untouched() {
        assert_eq!(Palette::of(&Looks::default()), DEFAULT);
    }
}
