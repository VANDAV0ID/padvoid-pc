//! Small designs after the input displays that speedrunners put on their streams: thick lines with
//! nothing between them, which fill up when a button is pressed.

use super::super::pad_view::gate_points;
use super::super::theme::contrast;
use super::*;
use crate::gate::Gate;

/// Takes the place of green on a green background, where a second blue does not confuse.
const SKY: Color32 = Color32::from_rgb(60, 190, 255);
const SLAB: Color32 = Color32::from_rgb(116, 120, 128);

struct Scene<'a> {
    raw: &'a PadState,
    /// The same state with the usual names of the buttons and the drawn range of the sticks.
    s: &'a PadState,
    pad: &'a Pad,
    paths: [Option<&'a Outline>; 2],
}

impl Scene<'_> {
    /// How far a button is pressed. Only triggers know more than two values.
    fn value(&self, b: u8) -> f32 {
        let analog = match b {
            btn::L2 => self.s.lt,
            btn::R2 => self.s.rt,
            _ => 0.0,
        };
        if analog > 0.0 { analog.min(1.0) } else { f32::from(self.s.pressed(b)) }
    }

    /// A button by its letter on a GameCube controller.
    fn cube(&self, letter: char) -> bool {
        self.s.pressed(gamecube_button(letter, self.pad.family))
    }

    fn label(&self, b: u8) -> String {
        self.pad.family.button_label(b)
    }
}

/// The part of a stick that moves.
#[derive(Clone, Copy)]
enum Knob<'a> {
    Ring,
    Disc,
    /// One inside the other, like the grooves on the real one.
    Rings,
    Letter(&'a str),
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
    Bottom,
}

/// A closed shape. One that is not convex also has pairs of points across it.
struct Blob {
    edge: Vec<Pos2>,
    across: Vec<[Pos2; 2]>,
}

impl Blob {
    fn convex(edge: Vec<Pos2>) -> Self {
        Self { edge, across: Vec::new() }
    }

    fn strip(across: Vec<[Pos2; 2]>) -> Self {
        let edge = across.iter().map(|a| a[0]).chain(across.iter().rev().map(|a| a[1])).collect();
        Self { edge, across }
    }

    fn fill(&self, p: &Painter, color: Color32) {
        if self.across.is_empty() {
            p.add(Shape::convex_polygon(self.edge.clone(), color, Stroke::NONE));
            return;
        }
        let mut mesh = epaint::Mesh::default();
        for (i, pair) in self.across.iter().enumerate() {
            mesh.colored_vertex(pair[0], color);
            mesh.colored_vertex(pair[1], color);
            if i > 0 {
                let n = i as u32 * 2;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        p.add(Shape::mesh(mesh));
    }
}

/// Draws in the units of one design, so that its measures stay readable.
struct Pen<'a> {
    c: &'a Canvas<'a>,
    mid: Pos2,
    unit: f32,
    line: f32,
    /// The color of everything without its own one.
    ink: Color32,
}

impl<'a> Pen<'a> {
    fn new(c: &'a Canvas<'a>, line: f32) -> Pen<'a> {
        Self { c, mid: Pos2::ZERO, unit: c.scale, line: line * c.scale * c.skin.bold, ink: c.skin.bright }
    }

    fn framed(c: &'a Canvas<'a>, frame: [f32; 4], line: f32) -> Pen<'a> {
        let [left, top, right, bottom] = frame;
        let unit = c.scale * 2.0 / (right - left);
        Self { c, mid: pos2((left + right) / 2.0, (top + bottom) / 2.0), unit, line: line * unit * c.skin.bold, ink: c.skin.bright }
    }

    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.c.center + (pos2(x, y) - self.mid) * self.unit
    }

    /// A color of its own that also survives the background.
    fn tint(&self, c: Color32, instead: Color32) -> Color32 {
        let k = self.c.skin;
        if k.keep(c) == c {
            c
        } else if k.keep(instead) == instead {
            instead
        } else {
            k.keep(c)
        }
    }

    /// The color of letters inside a shape.
    fn inside(&self, on: bool, color: Color32) -> Color32 {
        match on {
            false => color,
            true if contrast(Color32::BLACK, color) > contrast(Color32::WHITE, color) => Color32::BLACK,
            true => Color32::WHITE,
        }
    }

    fn blob(&self, b: &Blob, color: Color32, value: f32, from: Side) {
        let p = self.c.p;
        if let Some(dark) = self.c.skin.backing {
            b.fill(p, dark);
        }
        if value > 0.004 {
            let area = Rect::from_points(&b.edge).expand(1.0);
            let v = value.min(1.0);
            let part = match from {
                Side::Left => area.with_max_x(lerp(area.left()..=area.right(), v)),
                Side::Right => area.with_min_x(lerp(area.right()..=area.left(), v)),
                Side::Bottom => area.with_min_y(lerp(area.bottom()..=area.top(), v)),
            };
            b.fill(&p.with_clip_rect(part.intersect(p.clip_rect())), color);
        }
        p.add(Shape::closed_line(b.edge.clone(), Stroke::new(self.line, color)));
    }

    /// Everything that the pen draws round: a ring that becomes a disc.
    fn ring(&self, x: f32, y: f32, r: f32, color: Color32, on: bool) {
        let fill = if on { color } else { self.c.skin.backing.unwrap_or(Color32::TRANSPARENT) };
        self.c.p.circle(self.at(x, y), r * self.unit, fill, Stroke::new(self.line, color));
    }

    fn marked(&self, x: f32, y: f32, r: f32, color: Color32, s: &Scene, b: u8) {
        let on = s.s.pressed(b);
        self.ring(x, y, r, color, on);
        self.c.mark(s.pad.family, b, self.at(x, y), r * self.unit * 0.98, self.inside(on, color));
    }

    /// A long round shape, turned by `angle` degrees.
    #[allow(clippy::too_many_arguments)]
    fn capsule(&self, x: f32, y: f32, w: f32, h: f32, angle: f32, color: Color32, value: f32, from: Side) {
        let (sin, cos) = angle.to_radians().sin_cos();
        let (long, r) = ((w - h) / 2.0, h / 2.0);
        let points = (0..48).map(|i| {
            let t = (i as f32 + 0.5) / 48.0 * TAU;
            let (a, b) = (if t.cos() >= 0.0 { long } else { -long } + r * t.cos(), r * t.sin());
            self.at(x + a * cos - b * sin, y + a * sin + b * cos)
        });
        self.blob(&Blob::convex(points.collect()), color, value, from);
    }

    /// A box whose corners have different radii, starting at the upper left one.
    #[allow(clippy::too_many_arguments)]
    fn plate(&self, x: f32, y: f32, w: f32, h: f32, radii: [f32; 4], color: Color32, value: f32, text: &str) {
        let (w, h) = (w / 2.0, h / 2.0);
        let mut points = Vec::new();
        for (i, r) in radii.into_iter().enumerate() {
            let (sx, sy) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i];
            let c = (x + sx * (w - r), y + sy * (h - r));
            for n in 0..=8 {
                let a = (180.0 + 90.0 * i as f32 + 90.0 * n as f32 / 8.0).to_radians();
                points.push(self.at(c.0 + r * a.cos(), c.1 + r * a.sin()));
            }
        }
        self.blob(&Blob::convex(points), color, value, Side::Bottom);
        let level = lerp(y + h..=y - h, value.min(1.0));
        self.split_text(self.at(x, y), h * self.unit * 1.45, text, self.at(x, level).y, [color, self.inside(true, color)]);
    }

    /// Letters over a box that is filled up to `level`, so that both halves stay readable.
    fn split_text(&self, c: Pos2, r: f32, text: &str, level: f32, ink: [Color32; 2]) {
        let all = self.c.p.clip_rect();
        for (part, ink) in [(all.with_max_y(level.min(all.bottom())), ink[0]), (all.with_min_y(level.max(all.top())), ink[1])] {
            if part.is_positive() {
                let p = self.c.p.with_clip_rect(part);
                Canvas { p: &p, skin: self.c.skin, center: self.c.center, scale: self.c.scale, span: self.c.span }.sign(c, r, Sign::Text(text), ink);
            }
        }
    }

    /// Four arms that do not touch. `reach` is where an arm has its tip, its shoulders and its end.
    fn split(&self, x: f32, y: f32, reach: [f32; 3], half: f32, arrows: bool, s: &Scene) {
        let [tip, near, far] = reach;
        for (b, dx, dy) in ARMS {
            let on = s.s.pressed(b);
            let at = |along: f32, across: f32| (x + dx * along - dy * across, y + dy * along + dx * across);
            let corners = [at(far, -half), at(far, half), at(near, half), at(tip, 0.0), at(near, -half)];
            let points = rounded(&corners, half * 0.42).iter().map(|p| self.at(p.x, p.y)).collect();
            self.blob(&Blob::convex(points), self.ink, f32::from(on), Side::Bottom);
            if arrows {
                let c = at((near + far) / 2.0, 0.0);
                self.c.sign(self.at(c.0, c.1), half * self.unit * 0.95, Sign::Arrow(dx, dy), self.inside(on, self.ink));
            }
        }
    }

    /// A cross in one piece.
    fn plus(&self, x: f32, y: f32, long: f32, half: f32, arrows: bool, s: &Scene) {
        let quarter = [(half, -long), (half, -half), (long, -half)];
        let corners: Vec<(f32, f32)> = (0..4)
            .flat_map(|i| {
                let (sin, cos) = (i as f32 * TAU / 4.0).sin_cos();
                quarter.map(|(a, b)| (x + a * cos - b * sin, y + a * sin + b * cos))
            })
            .collect();
        let edge: Vec<Pos2> = rounded(&corners, half * 0.30).iter().map(|p| self.at(p.x, p.y)).collect();
        if let Some(dark) = self.c.skin.backing {
            for size in [vec2(long, half), vec2(half, long)] {
                self.c.p.rect_filled(Rect::from_center_size(self.at(x, y), size * 2.0 * self.unit), half * 0.3 * self.unit, dark);
            }
        }
        for (b, dx, dy) in ARMS {
            let on = s.s.pressed(b);
            let at = |along: f32, across: f32| self.at(x + dx * along - dy * across, y + dy * along + dx * across);
            if on {
                let house = vec![at(long, -half), at(long, half), at(half, half), at(0.0, 0.0), at(half, -half)];
                Blob::convex(house).fill(self.c.p, self.ink);
            }
            if arrows {
                self.c.sign(at((long + half) / 2.0, 0.0), half * self.unit * 0.80, Sign::Arrow(dx, dy), self.inside(on, self.ink));
            }
        }
        self.c.p.add(Shape::closed_line(edge, Stroke::new(self.line, self.ink)));
    }

    /// A bent button around another one. `angle` is where its middle is, 90 is up. A thin one has
    /// pointed ends.
    #[allow(clippy::too_many_arguments)]
    fn bean(&self, x: f32, y: f32, radius: f32, angle: f32, length: f32, width: f32, pointed: bool, color: Color32, on: bool) {
        let (long, half, n) = (length / 2.0, width / 2.0, 28);
        let pairs = (0..=n).map(|i| {
            // Closer together at both ends.
            let along = -(i as f32 / n as f32 * TAU / 2.0).cos() * long;
            let left = long - along.abs();
            let h = if pointed {
                half * (1.0 - (along / long).powi(2)).max(0.0).powf(0.65)
            } else {
                half * (1.0 - (1.0 - left / half).clamp(0.0, 1.0).powi(2)).max(0.0).sqrt()
            };
            let a = angle.to_radians() - along / radius;
            [radius + h, radius - h].map(|r| self.at(x + r * a.cos(), y - r * a.sin()))
        });
        self.blob(&Blob::strip(pairs.collect()), color, f32::from(on), Side::Bottom);
    }

    /// A shoulder button along the upper edge of the body, outside of it or inside.
    fn shoulder(&self, body: &Sheet, [from, to]: [f32; 2], lift: f32, value: f32) {
        self.lid(|x| body.top_at(x), [from, to], lift, value);
    }

    fn lid(&self, top: impl Fn(f32) -> f32, [from, to]: [f32; 2], lift: f32, value: f32) {
        let pairs = (0..=24).map(|i| {
            // Closer together at both round ends.
            let t = (1.0 - (i as f32 / 24.0 * TAU / 2.0).cos()) / 2.0;
            let x = lerp(from..=to, t);
            let round = (1.0 - (2.0 * t - 1.0).abs().powf(3.0)).max(0.0).sqrt();
            [self.at(x, top(x) + lift * round), self.at(x, top(x))]
        });
        self.blob(&Blob::strip(pairs.collect()), self.ink, value, Side::Bottom);
    }

    /// A stick in its gate. Its moving part reaches over the edge a little.
    #[allow(clippy::too_many_arguments)]
    fn stick(&self, x: f32, y: f32, gate: Gate, size: f32, knob: f32, look: Knob, color: Color32, side: usize, s: &Scene) {
        let (tilt, down) = [(s.s.left, btn::L3), (s.s.right, btn::R3)][side];
        let (p, k, c) = (self.c.p, self.c.skin, self.at(x, y));
        let r = size * self.unit / gate.longest();
        let line = Stroke::new(self.line, color);
        let back = k.backing.unwrap_or(Color32::TRANSPARENT);
        if matches!(gate, Gate::Circle | Gate::Auto) {
            p.circle(c, r, back, line);
        } else {
            p.add(Shape::convex_polygon(gate_points(c, r, gate), back, line));
        }
        if let Some(o) = s.paths[side] {
            outline(p, c, r, o, Stroke::new(self.line * 0.6, k.on));
        }
        let at = c + vec2(tilt.x, -tilt.y) * (size - knob * 0.72) * self.unit;
        let (cap, on) = (knob * self.unit, s.s.pressed(down));
        match look {
            Knob::Disc => {
                p.circle(at, cap, color, if on { Stroke::new(self.line, mix(color, Color32::WHITE, 0.6)) } else { Stroke::NONE });
            }
            Knob::Ring => {
                p.circle(at, cap, if on { color } else { back }, line);
            }
            Knob::Rings => {
                p.circle(at, cap, if on { color } else { back }, line);
                for part in [0.80, 0.48, 0.18] {
                    p.circle_stroke(at, cap * part, Stroke::new(self.line * 0.8, self.inside(on, color)));
                }
            }
            Knob::Letter(text) => {
                p.circle(at, cap, if on { color } else { back }, line);
                self.c.sign(at, cap * 0.98, Sign::Text(text), self.inside(on, color));
            }
        }
    }
}

const OUTLINE: [f32; 4] = [2.0, 0.0, 498.0, 276.0];
const SOLID: [f32; 4] = [50.0, 320.0, 271.0, 470.0];
const CUBE_ROW: [f32; 4] = [110.0, 1256.0, 622.0, 1411.0];
const CUBE_BLOCK: [f32; 4] = [781.0, 57.0, 1449.0, 404.0];
const WIDE_64: [f32; 4] = [16.0, 33.0, 306.0, 183.0];
const BLOCK_64: [f32; 4] = [768.0, 449.0, 1408.0, 807.0];
const ROW_64: [f32; 4] = [799.0, 854.0, 1481.0, 1094.0];
const LETTERS: [f32; 4] = [24.0, 244.0, 712.0, 434.0];
const CLASSIC: [f32; 4] = [249.0, 543.0, 481.0, 674.0];

/// Rounded corners of a shoulder button: a wide one towards the middle for triggers.
const TRIGGER_CORNERS: [[f32; 4]; 2] = [[8.0, 8.0, 24.0, 8.0], [8.0, 8.0, 8.0, 24.0]];
const BUMPER_CORNERS: [[f32; 4]; 2] = [[20.0, 7.0, 7.0, 7.0], [7.0, 20.0, 7.0, 7.0]];

impl Canvas<'_> {
    fn color_of(&self, family: Family, b: u8) -> Color32 {
        let i = [btn::SOUTH, btn::EAST, btn::WEST, btn::NORTH].iter().position(|x| *x == b).unwrap_or(0);
        let list = match family {
            Family::GameCube | Family::GcUltimate => [GREEN, RED, GREY, GREY],
            f if f.is_playstation() => SONY_COLORS,
            f if f.is_nintendo() => SNES_COLORS,
            _ => XBOX_COLORS,
        };
        self.skin.keep(list[i])
    }

    /// What a button is called, as a sign or in very few letters.
    fn mark(&self, family: Family, b: u8, c: Pos2, r: f32, ink: Color32) {
        let sony = family.is_playstation();
        let plus = family.is_nintendo() || family == Family::GcUltimate;
        let sign = match b {
            btn::GUIDE => Sign::Home,
            btn::START if plus => Sign::Plus,
            btn::SELECT if plus => Sign::Minus,
            btn::START => Sign::Menu,
            btn::SELECT => Sign::View,
            btn::SOUTH if sony => Sign::Cross,
            btn::EAST if sony => Sign::Circle,
            btn::WEST if sony => Sign::Square,
            btn::NORTH if sony => Sign::Triangle,
            _ => return self.sign(c, r, Sign::Text(&family.button_label(b)), ink),
        };
        self.sign(c, r, sign, ink);
    }

    /// Everything a modern controller has, in thick lines.
    fn outline_pad(&self, x: &Scene) {
        let p = &Pen::framed(self, OUTLINE, 4.6);
        let sony = x.pad.family.is_playstation();
        for (i, sx, b2, b1) in [(0, 62.0, btn::L2, btn::L1), (1, 438.0, btn::R2, btn::R1)] {
            p.plate(sx, 29.0, 66.0, 48.0, TRIGGER_CORNERS[i], p.ink, x.value(b2), &x.label(b2));
            p.plate(sx, 78.0, 66.0, 36.0, BUMPER_CORNERS[i], p.ink, x.value(b1), &x.label(b1));
        }
        let (high, low) = ((60.0, 160.0), (177.0, 223.0));
        let (stick, cross) = if sony { (low, high) } else { (high, low) };
        p.stick(stick.0, stick.1, x.pad.gates[0], 48.0, 29.0, Knob::Letter("L"), p.ink, 0, x);
        p.stick(500.0 - low.0, low.1, x.pad.gates[1], 48.0, 29.0, Knob::Letter("R"), p.ink, 1, x);
        p.plus(cross.0, cross.1, 42.0, 14.5, false, x);
        p.marked(212.0, 134.0, 16.0, p.ink, x, btn::SELECT);
        p.marked(288.0, 134.0, 16.0, p.ink, x, btn::START);
        for (b, dx, dy) in FACE {
            p.marked(430.0 + dx * 41.0, 173.0 + dy * 41.0, 23.5, self.color_of(x.pad.family, b), x, b);
        }
    }

    /// Grey plates with white letters, which light up in the accent color.
    fn solid_pad(&self, x: &Scene) {
        let p = &Pen::framed(self, SOLID, 1.3);
        let k = self.skin;
        let ink = |on: bool| if on { k.on_ink } else { Color32::WHITE };
        let slab = |x0: f32, y0: f32, b: u8| {
            let r = Rect::from_center_size(p.at(x0, y0), vec2(42.0, 19.0) * p.unit);
            let v = x.value(b);
            self.p.rect_filled(r, 5.5 * p.unit, SLAB);
            if v > 0.004 {
                let part = r.with_min_y(lerp(r.bottom()..=r.top(), v)).expand2(vec2(1.0, 0.0));
                self.p.with_clip_rect(part.intersect(self.p.clip_rect())).rect_filled(r, 5.5 * p.unit, k.on);
            }
            p.split_text(r.center(), 15.0 * p.unit, &x.label(b), lerp(r.bottom()..=r.top(), v), [Color32::WHITE, k.on_ink]);
        };
        for (x0, y0, b) in [(114.0, 334.0, btn::L2), (114.0, 357.0, btn::L1), (206.0, 334.0, btn::R2), (206.0, 357.0, btn::R1)] {
            slab(x0, y0, b);
        }
        let disc = |x0: f32, y0: f32, r: f32, b: u8| {
            let on = x.s.pressed(b);
            self.p.circle_filled(p.at(x0, y0), r * p.unit, if on { k.on } else { SLAB });
            self.mark(x.pad.family, b, p.at(x0, y0), r * p.unit * if r < 8.0 { 1.15 } else { 1.0 }, ink(on));
        };
        disc(134.0, 389.0, 7.0, btn::SELECT);
        disc(160.0, 389.0, 13.0, btn::GUIDE);
        disc(186.0, 389.0, 7.0, btn::START);
        for (b, dx, dy) in FACE {
            disc(240.0 + dx * 19.5, 397.0 + dy * 19.5, 10.5, b);
        }
        let sony = x.pad.family.is_playstation();
        let (high, low) = ((78.0, 395.0), (127.0, 440.0));
        let (stick, cross) = if sony { (low, high) } else { (high, low) };
        slab(73.0, 446.0, btn::L3);
        slab(247.0, 446.0, btn::R3);
        let thin = Stroke::new(p.line, SLAB);
        for (i, (x0, y0), s) in [(0, stick, x.s.left), (1, (193.0, 440.0), x.s.right)] {
            let (c, r) = (p.at(x0, y0), 24.0 * p.unit);
            self.p.circle(c, r, k.backing.unwrap_or(Color32::TRANSPARENT), thin);
            if let Some(o) = x.paths[i] {
                outline(self.p, c, r, o, Stroke::new(p.line, k.on));
            }
            self.p.circle_filled(c + vec2(s.x, -s.y) * 11.0 * p.unit, 15.5 * p.unit, if s.magnitude() > 0.1 { k.on } else { SLAB });
        }
        for (b, dx, dy) in ARMS {
            let on = x.s.pressed(b);
            let at = |along: f32, across: f32| (cross.0 + dx * along - dy * across, cross.1 + dy * along + dx * across);
            let corners = [at(23.0, -7.0), at(23.0, 7.0), at(9.0, 7.0), at(2.5, 0.0), at(9.0, -7.0)];
            let points = rounded(&corners, 2.2).iter().map(|q| p.at(q.x, q.y)).collect();
            self.p.add(Shape::convex_polygon(points, if on { k.on } else { k.backing.unwrap_or(Color32::TRANSPARENT) }, thin));
            let c = at(15.5, 0.0);
            self.sign(p.at(c.0, c.1), 8.0 * p.unit, Sign::Arrow(dx, dy), if on { k.on_ink } else { SLAB });
        }
    }

    /// The parts of a GameCube controller next to each other.
    fn cube_row(&self, x: &Scene) {
        let p = &Pen::framed(self, CUBE_ROW, 6.0);
        p.capsule(174.0, 1273.0, 120.0, 23.0, 0.0, p.ink, x.value(btn::L2), Side::Left);
        p.capsule(303.0, 1273.0, 120.0, 23.0, 0.0, p.ink, x.value(btn::R2), Side::Right);
        p.stick(174.0, 1349.0, Gate::GameCube, 57.0, 32.0, Knob::Ring, p.ink, 0, x);
        p.stick(303.0, 1349.0, Gate::GameCube, 50.0, 24.0, Knob::Disc, p.tint(YELLOW, YELLOW), 1, x);
        p.ring(420.0, 1284.0, 16.0, p.ink, x.s.pressed(btn::START));
        p.split(402.0, 1361.0, [4.0, 15.0, 37.0], 11.0, false, x);
        p.ring(470.0, 1385.0, 21.0, p.tint(RED, RED), x.cube('B'));
        p.ring(533.0, 1362.0, 33.0, p.tint(GREEN, SKY), x.cube('A'));
        p.bean(533.0, 1362.0, 60.0, 101.0, 74.0, 26.0, false, p.ink, x.cube('Y'));
        p.bean(533.0, 1362.0, 64.0, 7.0, 74.0, 26.0, false, p.ink, x.cube('X'));
        p.bean(533.0, 1362.0, 95.0, 54.0, 72.0, 14.0, true, p.tint(PURPLE, PURPLE), x.s.pressed(btn::R1));
    }

    /// The same with the d-pad below, and marks that slide along the triggers.
    fn cube_block(&self, x: &Scene) {
        let p = &Pen::framed(self, CUBE_BLOCK, 6.0);
        for (sx, side, b, from) in [(876.0, 1.0, btn::L2, Side::Right), (1099.0, -1.0, btn::R2, Side::Left)] {
            let v = x.value(b);
            p.capsule(sx, 76.0, 160.0, 25.0, 0.0, p.ink, f32::from(v > 0.98), from);
            // From the inner end to the outer one.
            let mark = sx + side * lerp(62.0..=-62.0, v);
            self.p.line_segment([p.at(mark, 64.0), p.at(mark, 88.0)], Stroke::new(p.line * 1.6, p.ink));
        }
        p.stick(876.0, 211.0, Gate::GameCube, 89.0, 58.0, Knob::Rings, p.ink, 0, x);
        p.stick(1099.0, 211.0, Gate::GameCube, 69.0, 39.0, Knob::Disc, p.tint(YELLOW, YELLOW), 1, x);
        p.plus(1000.0, 344.0, 54.0, 21.0, true, x);
        p.ring(1214.0, 175.0, 21.0, p.ink, x.s.pressed(btn::START));
        p.ring(1238.0, 270.0, 29.0, p.tint(RED, RED), x.cube('B'));
        p.ring(1325.0, 206.0, 59.0, p.tint(GREEN, SKY), x.cube('A'));
        p.bean(1325.0, 206.0, 94.0, 105.0, 90.0, 40.0, false, p.ink, x.cube('Y'));
        p.bean(1325.0, 206.0, 92.0, 13.0, 90.0, 40.0, false, p.ink, x.cube('X'));
        p.capsule(1408.0, 87.0, 66.0, 25.0, 34.0, p.tint(PURPLE, PURPLE), f32::from(x.s.pressed(btn::R1)), Side::Bottom);
    }

    fn c_buttons(&self, p: &Pen, (cx, cy): (f32, f32), gap: f32, r: f32, x: &Scene) {
        for (b, dx, dy) in [(spot::C_UP, 0.0, -1.0), (spot::C_DOWN, 0.0, 1.0), (spot::C_LEFT, -1.0, 0.0), (spot::C_RIGHT, 1.0, 0.0)] {
            p.ring(cx + dx * gap, cy + dy * gap, r, p.tint(YELLOW, YELLOW), x.pad.c_button(x.raw, b));
        }
    }

    /// A Nintendo 64 controller with its three shoulder buttons on top.
    fn wide_64(&self, x: &Scene) {
        let p = &Pen::framed(self, WIDE_64, 3.6);
        let flat = |x0: f32, on: f32| p.capsule(x0, 47.0, 80.0, 18.0, 0.0, p.ink, on, Side::Bottom);
        flat(62.0, x.value(btn::L1));
        flat(161.0, f32::from(x.value(btn::L2) > 0.3));
        flat(260.0, x.value(btn::R1));
        p.split(62.0, 110.0, [3.0, 13.0, 33.0], 9.5, false, x);
        p.ring(161.0, 82.0, 13.5, p.tint(RED, RED), x.s.pressed(btn::START));
        p.stick(161.0, 142.0, Gate::N64, 35.0, 19.0, Knob::Ring, p.ink, 0, x);
        p.ring(211.0, 120.0, 14.5, p.tint(GREEN, SKY), x.cube('B'));
        p.ring(238.0, 150.0, 14.5, p.tint(BLUE, BLUE), x.cube('A'));
        self.c_buttons(p, (270.0, 98.0), 22.5, 12.0, x);
    }

    /// Only what is needed most, in very thick lines around a large stick.
    fn block_64(&self, x: &Scene) {
        let p = &Pen::framed(self, BLOCK_64, 12.0);
        for (x0, y0, b) in [(890.0, 473.0, btn::L1), (1290.0, 473.0, btn::R1), (1090.0, 527.0, btn::L2)] {
            p.capsule(x0, y0, 178.0, 26.0, 0.0, p.ink, f32::from(x.value(b) > 0.3), Side::Bottom);
        }
        p.ring(1090.0, 473.0, 17.0, p.ink, x.s.pressed(btn::START));
        p.stick(890.0, 638.0, Gate::N64, 114.0, 68.0, Knob::Ring, p.ink, 0, x);
        p.ring(1088.0, 627.0, 47.0, p.tint(RED, RED), x.cube('B'));
        p.ring(1170.0, 742.0, 47.0, p.tint(GREEN, SKY), x.cube('A'));
        self.c_buttons(p, (1290.0, 632.0), 71.0, 35.0, x);
    }

    /// One flat row, small enough for a corner of the screen.
    fn row_64(&self, x: &Scene) {
        let p = &Pen::framed(self, ROW_64, 10.0);
        p.stick(895.0, 974.0, Gate::N64, 89.0, 50.0, Knob::Ring, p.ink, 0, x);
        p.ring(1084.0, 939.0, 34.0, p.tint(RED, RED), x.s.pressed(btn::START));
        p.capsule(1084.0, 1053.0, 124.0, 50.0, 0.0, p.ink, f32::from(x.value(btn::L2) > 0.3), Side::Bottom);
        p.capsule(1282.0, 886.0, 196.0, 40.0, 0.0, p.ink, x.value(btn::R1), Side::Bottom);
        p.ring(1199.0, 962.0, 34.0, p.tint(GREEN, SKY), x.cube('B'));
        p.ring(1248.0, 1042.0, 34.0, p.tint(BLUE, BLUE), x.cube('A'));
        self.c_buttons(p, (1389.0, 1000.0), 53.0, 30.0, x);
    }

    /// Arrows and names, pale until they are pressed.
    fn letters(&self, x: &Scene) {
        let p = &Pen::framed(self, LETTERS, 11.0);
        let dark = contrast(Color32::BLACK, p.ink) > contrast(Color32::WHITE, p.ink);
        let pale = mix(p.ink, if dark { Color32::BLACK } else { Color32::WHITE }, 0.52);
        let tone = |on: bool| if on { p.ink } else { pale };
        for (b, dx, dy) in ARMS {
            let at = |along: f32, across: f32| p.at(120.0 + dx * along - dy * across, 340.0 + dy * along + dx * across);
            let line = Stroke::new(p.line, tone(x.pad.direction(x.raw, b)));
            self.p.line_segment([at(12.0, 0.0), at(84.0, 0.0)], line);
            self.p.add(Shape::line(vec![at(61.0, -25.0), at(86.0, 0.0), at(61.0, 25.0)], line));
        }
        let word = |x0: f32, y0: f32, size: f32, b: u8| {
            let text = tr(x.label(b)).to_string();
            self.p.text(p.at(x0, y0), Align2::CENTER_CENTER, text, semibold((size * p.unit).max(1.0)), tone(x.value(b) > 0.3));
        };
        // Rows of names in the middle. They shrink if they are too long for it.
        let row = |y0: f32, size: f32, gap: f32, list: &[u8]| {
            let set = |size: f32| -> Vec<_> {
                let lay = |b: &u8| self.p.layout_no_wrap(tr(x.label(*b)).to_string(), semibold((size * p.unit).max(1.0)), tone(x.value(*b) > 0.3));
                list.iter().map(lay).collect()
            };
            let long = |v: &[std::sync::Arc<Galley>]| v.iter().map(|g| g.size().x).sum::<f32>() + gap * p.unit * (list.len() - 1) as f32;
            let mut words = set(size);
            let room = 290.0 * p.unit;
            if long(&words) > room {
                words = set(size * room / long(&words) * 0.98);
            }
            let mut at = p.at(378.0, y0) - vec2(long(&words) / 2.0, 0.0);
            for g in words {
                let width = g.size().x;
                self.p.galley(at - vec2(0.0, g.size().y / 2.0), g, p.ink);
                at.x += width + gap * p.unit;
            }
        };
        row(274.0, 36.0, 32.0, &[btn::L2, btn::L1, btn::R1, btn::R2]);
        row(340.0, 38.0, 24.0, &[btn::SELECT, btn::START]);
        row(406.0, 36.0, 32.0, &[btn::L3, btn::R3]);
        let sony = x.pad.family.is_playstation();
        for (b, dx, dy) in FACE {
            let c = (620.0 + dx * 66.0, 340.0 + dy * 60.0);
            if sony {
                self.mark(x.pad.family, b, p.at(c.0, c.1), 44.0 * p.unit, tone(x.s.pressed(b)));
            } else {
                word(c.0, c.1, 56.0, b);
            }
        }
    }

    /// The line drawings use the parts of the large pictures with another skin.
    fn icon(&self, x: &Scene) {
        let k = self.skin;
        let on_ink = if contrast(Color32::BLACK, k.bright) > 4.5 { Color32::BLACK } else { Color32::WHITE };
        let back = k.backing.unwrap_or(Color32::TRANSPARENT);
        let width = 0.034 * self.scale * k.bold;
        let skin = Skin {
            body: None, line: k.bright, width, part: back, part_line: k.bright, cap: back, ink: k.bright, on: k.bright, on_line: k.bright,
            on_ink, real_colors: false, ..*k
        };
        let c = &Canvas { p: self.p, skin: &skin, center: self.center, scale: self.scale, span: self.span };
        let fill = |s: &Sheet| {
            if let Some(dark) = k.backing {
                c.strips(s, |p| c.at(p.x, p.y), [dark; 2]);
            }
        };
        let p = &Pen::new(c, 0.024);
        match x.pad.shape {
            Form::NesIcon => c.nes_icon(p, x),
            Form::SnesIcon => {
                let body = sheet(shapes::SNES, true, 1.0);
                fill(&body);
                for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
                    p.shoulder(&body, [side * 0.352, side * 0.790], -0.060, x.value(b));
                }
                c.body(&body);
                p.plus(-0.575, 0.068, 0.165, 0.055, false, x);
                p.ring(-0.575, 0.068, 0.262, p.ink, false);
                p.ring(0.575, 0.068, 0.330, p.ink, false);
                for (b, dx, dy) in FACE {
                    p.ring(0.575 + dx * 0.180, 0.068 + dy * 0.180, 0.070, p.ink, x.s.pressed(b));
                }
                for (x0, b) in [(-0.140, btn::SELECT), (0.080, btn::START)] {
                    p.capsule(x0, 0.130, 0.190, 0.070, -38.0, p.ink, x.value(b), Side::Bottom);
                }
            }
            Form::CubeIcon => {
                let body = sheet(shapes::GAMECUBE, true, 1.0);
                fill(&body);
                for (side, b) in [(-1.0, btn::L2), (1.0, btn::R2)] {
                    p.shoulder(&body, [side * 0.480, side * 0.840], -0.068, x.value(b));
                }
                // Z lies in front of the right trigger.
                p.shoulder(&body, [0.480, 0.810], 0.058, x.value(btn::R1));
                c.body(&body);
                p.stick(-0.615, -0.265, Gate::Circle, 0.180, 0.095, Knob::Ring, p.ink, 0, x);
                p.stick(0.325, 0.190, Gate::Circle, 0.165, 0.080, Knob::Ring, p.ink, 1, x);
                p.plus(-0.330, 0.190, 0.145, 0.046, false, x);
                p.ring(0.605, -0.250, 0.118, p.ink, x.cube('A'));
                p.ring(0.375, -0.137, 0.062, p.ink, x.cube('B'));
                p.bean(0.605, -0.250, 0.205, 11.0, 0.225, 0.080, false, p.ink, x.cube('X'));
                p.bean(0.605, -0.250, 0.205, 105.0, 0.225, 0.080, false, p.ink, x.cube('Y'));
                p.ring(0.0, -0.240, 0.040, p.ink, x.s.pressed(btn::START));
            }
            Form::Icon64 => {
                let body = sheet(shapes::N64, true, 1.0);
                fill(&body);
                for (side, b) in [(-1.0, btn::L1), (1.0, btn::R1)] {
                    p.shoulder(&body, [side * 0.440, side * 0.820], -0.052, x.value(b));
                }
                c.body(&body);
                p.ring(-0.615, -0.330, 0.225, p.ink, false);
                p.plus(-0.615, -0.330, 0.150, 0.050, false, x);
                p.ring(0.0, -0.300, 0.066, p.ink, x.s.pressed(btn::START));
                p.stick(0.0, 0.110, Gate::Circle, 0.200, 0.115, Knob::Ring, p.ink, 0, x);
                p.ring(0.530, -0.140, 0.072, p.ink, x.cube('A'));
                p.ring(0.385, -0.282, 0.072, p.ink, x.cube('B'));
                self.c_ring(p, x);
                // The Z trigger is on the back of the middle grip.
                p.ring(0.0, 0.620, 0.075, p.ink, x.value(btn::L2) > 0.3);
                c.sign(p.at(0.0, 0.620), 0.075 * p.unit, Sign::Text("Z"), p.inside(x.value(btn::L2) > 0.3, p.ink));
            }
            _ => c.classic(x),
        }
    }

    /// The four C buttons of the line drawing, without their yellow.
    fn c_ring(&self, p: &Pen, x: &Scene) {
        for (b, dx, dy) in [(spot::C_UP, 0.0, -1.0), (spot::C_DOWN, 0.0, 1.0), (spot::C_LEFT, -1.0, 0.0), (spot::C_RIGHT, 1.0, 0.0)] {
            p.ring(0.690 + dx * 0.112, -0.410 + dy * 0.112, 0.054, p.ink, x.pad.c_button(x.raw, b));
        }
    }

    fn nes_icon(&self, p: &Pen, x: &Scene) {
        let frame = |half: [f32; 4], r: f32, line: f32| {
            let r2 = Rect::from_min_max(p.at(half[0], half[1]), p.at(half[2], half[3]));
            self.p.rect(r2, r * p.unit, self.skin.part, Stroke::new(line, p.ink), StrokeKind::Middle);
        };
        frame([-0.980, -0.410, 0.980, 0.410], 0.060, self.skin.width);
        frame([-0.890, -0.290, 0.890, 0.320], 0.025, p.line * 0.8);
        p.plus(-0.640, 0.020, 0.185, 0.062, false, x);
        for y in [-0.200, -0.050] {
            p.capsule(-0.075, y, 0.560, 0.085, 0.0, p.ink, 0.0, Side::Bottom);
        }
        frame([-0.355, 0.050, 0.205, 0.265], 0.050, p.line);
        for (x0, b) in [(-0.205, btn::SELECT), (0.055, btn::START)] {
            p.capsule(x0, 0.158, 0.170, 0.070, 0.0, p.ink, x.value(b), Side::Bottom);
        }
        for (x0, b) in [(0.415, btn::SOUTH), (0.690, btn::EAST)] {
            frame([x0 - 0.125, 0.030, x0 + 0.125, 0.280], 0.025, p.line * 0.8);
            p.ring(x0, 0.155, 0.085, p.ink, x.s.pressed(b));
        }
    }

    /// The controller for the virtual games of the Wii, with everything a modern one has.
    fn classic(&self, x: &Scene) {
        let p = &Pen::framed(self, CLASSIC, 3.0);
        let c = (365.0, 612.0);
        let (long, high) = (110.0, 54.0);
        let top = |x0: f32| c.1 - (1.0 - ((x0 - c.0) / long).abs().min(1.0).powf(2.5)).powf(1.0 / 2.5) * high;
        for (side, b1, b2) in [(-1.0, btn::L1, btn::L2), (1.0, btn::R1, btn::R2)] {
            p.lid(top, [c.0 + side * 46.0, c.0 + side * 84.0], -8.0, x.value(b1));
            p.lid(top, [c.0 + side * 15.0, c.0 + side * 36.0], -7.0, x.value(b2));
        }
        let body: Vec<Pos2> = (0..96)
            .map(|i| {
                let a = i as f32 / 96.0 * TAU;
                let bend = |v: f32| v.signum() * v.abs().powf(2.0 / 2.5);
                p.at(c.0 + bend(a.cos()) * long, c.1 + bend(a.sin()) * high)
            })
            .collect();
        self.p.add(Shape::convex_polygon(body, self.skin.part, Stroke::new(self.skin.width, p.ink)));
        p.plus(297.0, 598.0, 19.0, 6.2, false, x);
        for (x0, b) in [(346.0, btn::SELECT), (365.0, btn::GUIDE), (384.0, btn::START)] {
            p.ring(x0, 598.0, 4.6, p.ink, x.s.pressed(b));
        }
        for (b, dx, dy) in FACE {
            p.ring(433.0 + dx * 18.5, 598.0 + dy * 18.5, 8.0, p.ink, x.s.pressed(b));
        }
        p.stick(334.0, 636.0, Gate::GameCube, 17.5, 9.0, Knob::Ring, p.ink, 0, x);
        p.stick(396.0, 636.0, Gate::GameCube, 17.5, 9.0, Knob::Ring, p.ink, 1, x);
    }

    /// Draws one of the compact designs, or returns false for all other shapes.
    pub(super) fn compact(&self, raw: &PadState, s: &PadState, pad: &Pad, paths: [Option<&Outline>; 2]) -> bool {
        if !pad.shape.is_compact() {
            return false;
        }
        let mut moved = s.clone();
        (moved.left, moved.right) = (pad.tilt(s.left), pad.tilt(s.right));
        if matches!(pad.shape.model(), Form::Nes | Form::Snes) {
            for b in [btn::UP, btn::DOWN, btn::LEFT, btn::RIGHT] {
                moved.set(b, pad.direction(raw, b));
            }
        }
        let x = &Scene { raw, s: &moved, pad, paths };
        match pad.shape {
            Form::OutlinePad => self.outline_pad(x),
            Form::SolidPad => self.solid_pad(x),
            Form::CubeRow => self.cube_row(x),
            Form::CubeBlock => self.cube_block(x),
            Form::Wide64 => self.wide_64(x),
            Form::Block64 => self.block_64(x),
            Form::Row64 => self.row_64(x),
            Form::Letters => self.letters(x),
            _ => self.icon(x),
        }
        true
    }
}

/// The space that a compact design needs: half of its width, its top and its bottom.
pub(super) fn space(shape: Form) -> Option<[f32; 3]> {
    let of = |f: [f32; 4]| {
        let high = (f[3] - f[1]) / (f[2] - f[0]);
        [1.0, -high, high]
    };
    let icon = |body: &'static [P], above: f32| {
        let b = sheet(body, true, 1.0).bounds;
        [1.03, b.top() - above, b.bottom() + 0.03]
    };
    Some(match shape {
        Form::OutlinePad => of(OUTLINE),
        Form::SolidPad => of(SOLID),
        Form::CubeRow => of(CUBE_ROW),
        Form::CubeBlock => of(CUBE_BLOCK),
        Form::Wide64 => of(WIDE_64),
        Form::Block64 => of(BLOCK_64),
        Form::Row64 => of(ROW_64),
        Form::Letters => of(LETTERS),
        Form::NesIcon => [1.01, -0.440, 0.440],
        Form::SnesIcon => icon(shapes::SNES, 0.08),
        Form::CubeIcon => icon(shapes::GAMECUBE, 0.09),
        Form::Icon64 => icon(shapes::N64, 0.03),
        Form::ClassicIcon => of(CLASSIC),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With OBS's own settings, the filter must leave every color of these designs alone.
    #[test]
    fn colors_survive_the_background() {
        for key in [Color32::from_rgb(0, 255, 0), Color32::from_rgb(255, 0, 255)] {
            let skin = Skin { key: Some(key), ..Skin::app(true) };
            for c in [RED, GREEN, YELLOW, PURPLE, BLUE, GREY, SKY, SLAB].into_iter().chain(XBOX_COLORS).chain(SONY_COLORS) {
                let kept = skin.keep(c);
                assert!(super::super::super::pad_view::key_distance(kept, key) >= 0.49, "{c:?} on {key:?} became {kept:?}");
            }
        }
        // Without a background to remove, everything keeps its color.
        assert_eq!(Skin::app(true).keep(GREEN), GREEN);
        // The green buttons of the small designs become blue instead of pale.
        let skin = Skin { key: Some(Color32::from_rgb(0, 255, 0)), ..Skin::app(true) };
        assert_eq!(skin.keep(SKY), SKY);
    }
}
