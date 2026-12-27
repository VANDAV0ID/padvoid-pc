//! The drawn controller, sticks and bars.

use super::pad_art::twin;
use super::pad_shapes::sheet;
use super::theme::*;
use crate::gyro::rotate;
use crate::gate::{Dead, Gate, Surround};
use crate::model::Stick;
use crate::settings::Shape as Form;
use crate::stick::{BINS, Outline, StickTracker};
use eframe::egui::epaint::Mesh;
use eframe::egui::*;

/// A filled strip between two rows of points.
fn strip(points: impl Iterator<Item = [Pos2; 2]>, colors: [Color32; 2]) -> Mesh {
    let mut mesh = Mesh::default();
    for (i, pair) in points.enumerate() {
        mesh.colored_vertex(pair[0], colors[0]);
        mesh.colored_vertex(pair[1], colors[1]);
        if i > 0 {
            let n = i as u32 * 2;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    mesh
}

/// Colours of the drawn controller. The input viewer uses its own.
#[derive(Clone, Copy)]
pub struct Skin {
    /// Upper and lower colour. `None` draws only the outline.
    pub body: Option<[Color32; 2]>,
    pub line: Color32,
    pub width: f32,
    pub part: Color32,
    pub part_line: Color32,
    pub cap: Color32,
    pub ink: Color32,
    pub on: Color32,
    pub on_line: Color32,
    pub on_ink: Color32,
    pub real_colors: bool,
    /// Lines of the compact designs, their width compared to the usual one, and what is behind them.
    pub bright: Color32,
    pub bold: f32,
    pub backing: Option<Color32>,
    /// The background that OBS removes.
    pub key: Option<Color32>,
}

/// How far apart two colors are for OBS's chroma key filter, which ignores brightness. With its own
/// settings, it removes everything below 0.40 and fades what is below 0.48.
pub fn key_distance(a: Color32, b: Color32) -> f32 {
    let plane = |c: Color32| {
        let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| f32::from(v) / 255.0);
        vec2(-0.100644 * r - 0.338572 * g + 0.439216 * b, 0.439216 * r - 0.398942 * g - 0.040274 * b)
    };
    (plane(a) - plane(b)).length()
}

impl Skin {
    pub fn app(real_colors: bool) -> Self {
        let c = pal();
        Self {
            body: Some(c.body),
            line: c.body_line,
            width: 1.8,
            part: c.part,
            part_line: c.part_line,
            cap: c.cap,
            ink: c.ink,
            on: c.accent,
            on_line: c.accent_hi,
            on_ink: c.on_button,
            real_colors,
            bright: c.text,
            bold: 1.0,
            backing: None,
            key: None,
        }
    }

    /// The color itself, or a paler one if OBS would remove it together with the background.
    pub fn keep(&self, c: Color32) -> Color32 {
        let Some(key) = self.key else { return c };
        // White is the farthest that a pale color gets. Next to a grey background, there is nothing to do.
        let white = key_distance(Color32::WHITE, key);
        let enough = (white - 0.02).min(0.50);
        if white < 0.35 || key_distance(c, key) >= enough {
            return c;
        }
        (1..=20).map(|i| mix(c, Color32::WHITE, i as f32 / 20.0)).find(|c| key_distance(*c, key) >= enough).unwrap_or(Color32::WHITE)
    }
}

/// Cuts the corners of a convex shape and rounds them.
pub fn rounded(corners: &[(f32, f32)], r: f32) -> Vec<Pos2> {
    let n = corners.len();
    let at = |i: usize| pos2(corners[i % n].0, corners[i % n].1);
    (0..n)
        .flat_map(|i| {
            let (a, b, c) = (at(i + n - 1), at(i), at(i + 1));
            let (from, to) = (b + (a - b).normalized() * r, b + (c - b).normalized() * r);
            (0..=6).map(move |k| {
                let t = k as f32 / 6.0;
                from.lerp(b, t).lerp(b.lerp(to, t), t)
            })
        })
        .collect()
}

fn edge_point(c: Pos2, r: f32, i: usize, reach: f32) -> Pos2 {
    let a = (i as f32 + 0.5) / BINS as f32 * std::f32::consts::TAU;
    c + vec2(a.cos(), -a.sin()) * reach * r
}

pub fn outline(p: &Painter, c: Pos2, r: f32, o: &Outline, stroke: Stroke) {
    if o.0.iter().all(|x| *x > 0.0) {
        p.add(Shape::closed_line((0..BINS).map(|i| edge_point(c, r, i, o.0[i])).collect(), stroke));
        return;
    }
    let mut run: Vec<Pos2> = Vec::new();
    // Two rounds, so that a run across 0 degrees stays in one piece.
    let start = (0..BINS).find(|i| o.0[*i] <= 0.0).unwrap_or(0);
    for k in 0..=BINS {
        let i = (start + k) % BINS;
        if o.0[i] > 0.0 {
            run.push(edge_point(c, r, i, o.0[i]));
        } else if run.len() > 1 {
            p.add(Shape::line(std::mem::take(&mut run), stroke));
        } else {
            run.clear();
        }
    }
}

/// A large stick in solid colours for the input viewer.
pub fn flat_stick(p: &Painter, c: Pos2, r: f32, s: Stick, path: Option<&Outline>, k: &Skin, gate: Gate) {
    let thin = Stroke::new(k.width, k.part_line);
    let r = r / gate.longest();
    if gate == Gate::Circle {
        p.circle(c, r, k.part, thin);
    } else {
        p.add(Shape::convex_polygon(gate_points(c, r, gate), k.part, thin));
    }
    for n in gate.notches() {
        let at = c + vec2(n.to_radians().cos(), -n.to_radians().sin()) * r * gate.reach(n);
        p.circle_filled(at, r * 0.035, k.part_line);
    }
    p.line_segment([c - vec2(r, 0.0), c + vec2(r, 0.0)], Stroke::new(k.width * 0.6, k.part_line));
    p.line_segment([c - vec2(0.0, r), c + vec2(0.0, r)], Stroke::new(k.width * 0.6, k.part_line));
    if let Some(o) = path {
        outline(p, c, r, o, Stroke::new(k.width * 1.4, k.on_line));
    }
    let to = c + vec2(s.x, -s.y) * r;
    p.line_segment([c, to], Stroke::new(k.width * 1.4, k.on));
    p.circle(to, r * 0.13, k.on, Stroke::new(k.width, k.on_line));
}

pub struct StickLook {
    pub outline_width: f32,
    pub glow: bool,
}

/// Radius of the 100% circle inside `rect`. Diagonals of square sticks reach further.
fn stick_radius(rect: Rect, around: &Surround) -> f32 {
    rect.width().min(rect.height()) * 0.5 / (around.gate.longest() * around.scale * 1.07).max(1.10)
}

pub fn gate_points(c: Pos2, r: f32, gate: Gate) -> Vec<Pos2> {
    gate.path().into_iter().map(|(a, m)| c + vec2(a.to_radians().cos(), -a.to_radians().sin()) * m * r).collect()
}

/// The area that counts as no movement. It lights up while the stick is in it.
fn deadzone(p: &Painter, c: Pos2, r: f32, around: &Surround, now: Stick) {
    let k = pal();
    let size = around.size * r;
    let ignored = around.ignored(now);
    let line = Stroke::new(1.4, mix(k.muted, k.accent_hi, 0.45));
    let fill = |on: bool| k.accent.gamma_multiply(if on { 0.34 } else { 0.13 });
    match around.dead {
        Dead::Auto | Dead::Off => {}
        Dead::Round => {
            p.circle(c, size, fill(ignored[0]), line);
        }
        Dead::Square => {
            let far = around.gate.reach(0.0) * around.scale * r;
            // Beside the square, one axis still counts as zero. These areas pull towards straight.
            for (on, half) in [(ignored[0], vec2(size, far)), (ignored[1], vec2(far, size))] {
                let one = on && ignored != [true; 2];
                p.rect_filled(Rect::from_center_size(c, half * 2.0), 0, k.accent.gamma_multiply(if one { 0.24 } else { 0.06 }));
            }
            p.rect(Rect::from_center_size(c, Vec2::splat(size * 2.0)), 0, fill(ignored == [true; 2]), line, StrokeKind::Middle);
        }
    }
}

/// Marks at the corners of the gate. The one that holds the stick lights up.
fn notches(p: &Painter, c: Pos2, r: f32, around: &Surround, now: Stick, glow: bool) {
    let k = pal();
    let held = around.notch(now);
    for n in around.gate.notches() {
        let reach = around.gate.reach(n) * around.scale * r;
        let polar = |a: f32, m: f32| c + vec2(a.to_radians().cos(), -a.to_radians().sin()) * m;
        let on = held == Some(n);
        let tip = polar(n, reach + 9.0);
        if on && glow {
            p.circle_filled(polar(n, reach), 17.0, k.accent.gamma_multiply(0.30));
        }
        let groove = vec![polar(n - 3.4, reach - 1.0), tip, polar(n + 3.4, reach - 1.0)];
        let (fill, line) = if on { (k.accent_hi, k.text) } else { (k.bg, k.rim) };
        p.add(Shape::convex_polygon(groove, fill, Stroke::new(if on { 2.0 } else { 1.6 }, line)));
    }
}

/// The stick inside its unit circle, with the traced outer edge, a short trail and the angle.
/// `pointed` is a direction to read the furthest tilt from.
pub fn stick(p: &Painter, rect: Rect, t: &StickTracker, trail: &[Stick], look: &StickLook, pointed: Option<f32>, around: &Surround) {
    let k = pal();
    let c = rect.center();
    let r = stick_radius(rect, around);
    let to = |s: Stick| c + vec2(s.x, -s.y) * r;
    let polar = |angle: f32, m: f32| c + vec2(angle.to_radians().cos(), -angle.to_radians().sin()) * r * m;
    let round = around.gate == Gate::Circle && (around.scale - 1.0).abs() < 0.03;
    if round {
        p.circle(c, r, k.bg, Stroke::new(1.8, k.rim));
    } else {
        // The 100% circle stays as a thin line behind the gate, because all figures refer to it.
        p.circle(c, r, k.bg.gamma_multiply(0.55), Stroke::new(1.0, k.grid));
        notches(p, c, r, around, t.now, look.glow);
        p.add(Shape::convex_polygon(gate_points(c, r * around.scale, around.gate), k.bg, Stroke::new(1.8, k.rim)));
    }
    for m in [0.25, 0.5, 0.75] {
        p.circle_stroke(c, r * m, Stroke::new(1.0, k.grid));
    }
    p.line_segment([c - vec2(r, 0.0), c + vec2(r, 0.0)], Stroke::new(1.0, k.line));
    p.line_segment([c - vec2(0.0, r), c + vec2(0.0, r)], Stroke::new(1.0, k.line));
    // A tick every 15 degrees makes single directions easier to find.
    for i in 0..24 {
        let a = i as f32 * 15.0;
        let len = if i % 6 == 0 { 0.07 } else if i % 3 == 0 { 0.05 } else { 0.025 };
        let edge = if round { 1.0 } else { around.gate.reach(a) * around.scale };
        p.line_segment([polar(a, edge), polar(a, edge - len)], Stroke::new(1.2, k.rim));
    }
    deadzone(p, c, r, around, t.now);

    if look.glow {
        outline(p, c, r, &t.edge, Stroke::new(look.outline_width * 3.2, k.edge.gamma_multiply(0.16)));
    }
    outline(p, c, r, &t.edge, Stroke::new(look.outline_width, k.edge));
    outline(p, c, r, &t.ring, Stroke::new(look.outline_width, k.accent_hi));
    if t.edge.complete()
        && let (Some(lo), Some(hi)) = (t.edge.lowest(), t.edge.highest())
    {
        p.circle(polar(hi.0, hi.1), 4.0, k.bg, Stroke::new(2.0, k.accent_hi));
        p.circle(polar(lo.0, lo.1), 4.0, k.accent_hi, Stroke::new(2.0, k.bg));
    }

    for (i, w) in trail.windows(2).enumerate() {
        let age = i as f32 / trail.len() as f32;
        p.line_segment([to(w[0]), to(w[1])], Stroke::new(2.5 * age + 0.5, k.accent.gamma_multiply(age * 0.6)));
    }
    let m = t.now.magnitude();
    if m > 0.05 {
        let angle = t.now.angle();
        let steps = (angle / 3.0).ceil().max(1.0) as usize;
        let arc: Vec<Pos2> = (0..=steps).map(|i| polar(angle * i as f32 / steps as f32, 0.18)).collect();
        p.add(Shape::line(arc, Stroke::new(2.0, k.accent_hi)));
        p.line_segment([c, to(t.now)], Stroke::new(2.0, k.accent));
    }
    if let Some(a) = pointed {
        p.add(Shape::dashed_line(&[c, polar(a, 1.0)], Stroke::new(1.2, k.muted), 5.0, 4.0));
        if let Some(reach) = t.edge.at(a) {
            p.circle(polar(a, reach), 5.0, k.text, Stroke::new(2.0, k.accent));
        }
    }
    if look.glow {
        p.circle_filled(to(t.now), 16.0, k.accent.gamma_multiply(0.22));
    }
    p.circle(to(t.now), 8.5, k.accent, Stroke::new(2.0, k.accent_hi));
}

pub fn bar(p: &Painter, rect: Rect, value: f32) {
    let c = pal();
    let r = (rect.height().min(rect.width()) / 2.0) as u8;
    p.rect(rect, r, c.bg, Stroke::new(1.0, c.line), StrokeKind::Inside);
    if value > 0.003 {
        let fill = rect.with_max_x(lerp(rect.left()..=rect.right(), value.clamp(0.0, 1.0)));
        p.with_clip_rect(fill.intersect(p.clip_rect())).rect_filled(rect, r, c.accent);
    }
}

/// A bar for a -1..1 axis that grows from the middle.
pub fn center_bar(p: &Painter, rect: Rect, value: f32) {
    let c = pal();
    let r = (rect.height() / 2.0) as u8;
    p.rect(rect, r, c.bg, Stroke::new(1.0, c.line), StrokeKind::Inside);
    let x = lerp(rect.left()..=rect.right(), (value.clamp(-1.0, 1.0) + 1.0) / 2.0);
    let fill = Rect::from_x_y_ranges(rect.center().x.min(x)..=rect.center().x.max(x), rect.y_range());
    p.with_clip_rect(fill.intersect(p.clip_rect())).rect_filled(rect, r, c.accent);
    p.vline(rect.center().x, rect.y_range(), Stroke::new(1.0, c.muted));
}

/// The controller lying in space, turned by `q`. Seen from the player's side, from above.
pub fn tilted(p: &Painter, rect: Rect, q: [f32; 4], shape: Form, k: &Skin) {
    let t = twin(shape);
    let body = sheet(t.body, true, 1.0);
    let middle = body.bounds.center().y;
    let scale = (rect.width() / 2.2).min(rect.height() / 1.75);
    let colors = k.body.unwrap_or([k.part; 2]);
    // The camera looks down at 40 degrees.
    let (sin, cos) = 40f32.to_radians().sin_cos();
    let turn = |x: f32, y: f32, z: f32| rotate(q, [x, y, z]);
    let project = |v: [f32; 3]| {
        let up = v[1] * cos - v[2] * sin;
        let depth = v[1] * sin + v[2] * cos;
        rect.center() + vec2(v[0], -up) * scale * (4.5 / (4.5 - depth))
    };
    let facing = |v: [f32; 3]| v[1] * sin + v[2] * cos;
    let on = |a: Pos2, h: f32| project(turn(a.x, h, a.y - middle));
    let face = |h: f32, colors: [Color32; 2]| {
        let mut mesh = Mesh::default();
        for q in &body.strips {
            let n = mesh.vertices.len() as u32;
            for a in q {
                mesh.colored_vertex(on(*a, h), mix(colors[0], colors[1], (a.y - body.bounds.top()) / body.bounds.height()));
            }
            mesh.add_triangle(n, n + 1, n + 2);
            mesh.add_triangle(n, n + 2, n + 3);
        }
        p.add(Shape::mesh(mesh));
    };
    let line = |h: f32| body.lines[0].iter().map(|a| on(*a, h)).collect::<Vec<_>>();
    let h = 0.12;
    let top_visible = facing(turn(0.0, 1.0, 0.0)) > 0.0;
    let (near, far) = if top_visible { (h, -h) } else { (-h, h) };
    let shade = |c: Color32, t: f32| mix(c, Color32::BLACK, t);
    let side = mix(colors[1], k.line, 0.30);
    face(far, [side; 2]);
    let (near_line, far_line) = (line(near), line(far));
    let n = near_line.len();
    let walls = (0..=n).map(|i| [near_line[i % n], far_line[i % n]]);
    p.add(Shape::mesh(strip(walls, [side; 2])));
    p.add(Shape::closed_line(far_line, Stroke::new(1.2, shade(k.line, 0.25))));
    face(near, if top_visible { colors } else { [shade(colors[0], 0.45), shade(colors[1], 0.45)] });
    p.add(Shape::closed_line(near_line, Stroke::new(1.8, k.line)));
    if !top_visible {
        return;
    }
    let disc = |(x, y): (f32, f32), r: f32, lift: f32, fill: Color32, line: Color32| {
        let points = (0..28)
            .map(|i| {
                let a = i as f32 / 28.0 * std::f32::consts::TAU;
                on(pos2(x + r * a.cos(), y + r * a.sin()), h + lift)
            })
            .collect();
        p.add(Shape::convex_polygon(points, fill, Stroke::new(1.2, line)));
    };
    if let Some(corners) = t.touchpad {
        let points = rounded(corners, 0.045).iter().map(|a| on(*a, h)).collect();
        p.add(Shape::convex_polygon(points, k.part, Stroke::new(1.2, k.part_line)));
    }
    disc(t.dpad, t.well * 0.95, 0.0, k.part, k.part_line);
    for (dx, dy) in [(0.0, 1.0), (1.0, 0.0), (-1.0, 0.0), (0.0, -1.0)] {
        disc((t.face.0 + dx * t.gap.0, t.face.1 + dy * t.gap.1), t.button * 0.92, 0.02, k.part, k.on);
    }
    for at in t.sticks {
        disc(at, t.well, 0.0, k.part, k.part_line);
        disc(at, t.cap, 0.14, k.cap, k.on_line);
    }
}
