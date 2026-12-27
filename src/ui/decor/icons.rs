//! One small picture per theme (sometimes several) for the space behind the cards, the string along
//! the top, the strip below the logo, and for scenes that need them.

use super::flags::{flag, maple};
use super::shapes::*;
use super::*;

/// Themes whose things float up instead of falling.
pub fn rises(theme: Theme) -> bool {
    matches!(theme, Theme::FirefliesAtDusk | Theme::NileCrocodile | Theme::PiedPiper | Theme::Turkey | Theme::PinkDream | Theme::KanyeWest)
}

/// How many different pictures a theme has.
fn kinds(theme: Theme) -> u32 {
    match theme {
        Theme::FirefliesAtDusk => 1,
        Theme::ForestSword | Theme::PirateNight | Theme::JumpAndRun | Theme::TallGrass | Theme::PinkDream | Theme::AirMail => 3,
        _ => 2,
    }
}

/// What fills the space between the pictures.
enum Dust {
    Dot,
    Streak,
    Leaf,
    Paper,
    Bubble,
}

fn dust(theme: Theme) -> (Dust, Color32) {
    match theme {
        Theme::DrumBeforeDawn => (Dust::Leaf, rgb(176, 124, 74)),
        Theme::LebronJames => (Dust::Dot, rgb(244, 240, 230)),
        Theme::KanyeWest => (Dust::Dot, rgb(255, 150, 84)),
        Theme::PirateNight | Theme::LongRoad => (Dust::Dot, GOLD),
        Theme::NileCrocodile | Theme::SwampLife => (Dust::Bubble, rgb(156, 226, 120)),
        Theme::StadiumRush => (Dust::Streak, rgb(64, 232, 128)),
        Theme::PaintParty => (Dust::Dot, PAINT[3]),
        Theme::TiedTogether => (Dust::Paper, rgb(92, 206, 240)),
        Theme::PinkDream => (Dust::Dot, rgb(255, 226, 120)),
        Theme::JumpAndRun => (Dust::Dot, rgb(255, 214, 80)),
        Theme::ForestSword => (Dust::Leaf, rgb(120, 196, 112)),
        Theme::CarnivalMoon => (Dust::Dot, rgb(206, 140, 255)),
        Theme::TallGrass => (Dust::Leaf, rgb(104, 196, 104)),
        Theme::BrickGalaxy | Theme::FarPlanets => (Dust::Dot, WHITE),
        Theme::FirefliesAtDusk => (Dust::Dot, rgb(255, 224, 130)),
        Theme::AirMail => (Dust::Leaf, rgb(150, 190, 244)),
        Theme::FamilyBusiness => (Dust::Leaf, rgb(206, 52, 44)),
        Theme::WinterCourtyard | Theme::Russia | Theme::PumpkinChristmas => (Dust::Dot, WHITE),
        Theme::PiedPiper => (Dust::Dot, rgb(236, 194, 70)),
        Theme::Germany => (Dust::Bubble, rgb(255, 214, 110)),
        Theme::France => (Dust::Paper, rgb(120, 160, 255)),
        Theme::Usa => (Dust::Paper, rgb(236, 84, 92)),
        Theme::Turkey => (Dust::Dot, rgb(96, 200, 206)),
        Theme::Sweden => (Dust::Paper, rgb(255, 212, 60)),
        Theme::SouthAfrica => (Dust::Dot, rgb(255, 190, 70)),
        Theme::Japan => (Dust::Leaf, rgb(255, 176, 200)),
        Theme::China => (Dust::Paper, rgb(255, 214, 90)),
        Theme::Canada => (Dust::Dot, WHITE),
        _ => (Dust::Paper, rgb(255, 224, 60)),
    }
}

/// One picture around the zero of `a`, about 10 in each direction.
pub fn icon(a: &Art, theme: Theme, kind: u32, t: f32) {
    let ball = |c: Color32| a.dot(0.0, 0.0, 9.0, c);
    match (theme, kind % kinds(theme)) {
        (Theme::DrumBeforeDawn, 0) => drum(a, 0.5 + 0.5 * (t * 6.0).sin()),
        (Theme::DrumBeforeDawn, _) => lantern(a, rgb(255, 178, 84)),
        (Theme::LebronJames, 0) => {
            ball(rgb(226, 118, 44));
            let seam = rgb(74, 34, 20);
            a.line(&[(-9.0, 0.0), (9.0, 0.0)], 0.9, seam);
            a.line(&[(0.0, -9.0), (0.0, 9.0)], 0.9, seam);
            a.arc(-10.5, 0.0, 7.4, -0.95, 0.95, 0.9, seam);
            a.arc(10.5, 0.0, 7.4, PI - 0.95, PI + 0.95, 0.9, seam);
        }
        (Theme::LebronJames, _) => a.crown(0.0, 6.0, 17.0, GOLD),
        (Theme::KanyeWest, 0) => {
            ball(rgb(24, 20, 22));
            for r in [7.4, 5.8] {
                a.arc(0.0, 0.0, r, 0.0, TAU, 0.5, rgb(66, 56, 60));
            }
            a.dot(0.0, 0.0, 3.6, rgb(255, 122, 48));
            a.dot(0.0, 0.0, 0.9, BLACK);
        }
        (Theme::KanyeWest, _) => {
            // Headphones.
            let c = rgb(232, 214, 190);
            a.arc(0.0, 0.0, 7.4, PI, TAU, 2.0, c);
            for s in [-1.0, 1.0] {
                a.rect(s * 7.0 - 2.4, -1.0, 4.8, 8.4, 2.0, dark(c, 0.2));
                a.rect(s * 5.2 - 1.2, 0.0, 2.4, 6.4, 1.0, rgb(255, 122, 48));
            }
        }
        (Theme::JumpAndRun, 0) => coin(a, rgb(255, 204, 48), t),
        (Theme::JumpAndRun, 1) => {
            // A spring with a plate on top.
            let v: Vec<(f32, f32)> = (0..=8).map(|i| (if i % 2 == 0 { -5.0 } else { 5.0 }, 8.0 - i as f32 * 1.6)).collect();
            a.line(&v, 1.6, rgb(196, 204, 220));
            a.rect(-8.0, 7.4, 16.0, 2.6, 1.0, rgb(92, 104, 130));
            a.rect(-8.0, -7.6, 16.0, 3.4, 1.4, rgb(255, 72, 58));
        }
        (Theme::JumpAndRun, _) => runner(&a.sub(0.0, 0.0, 0.62, 0.0, false), t * 6.0, false),
        (Theme::PirateNight, 0) => coin(a, rgb(236, 186, 70), t),
        (Theme::PirateNight, 1) => skull(a),
        (Theme::PirateNight, _) => {
            let c = rgb(170, 178, 192);
            a.arc(0.0, -7.6, 2.0, 0.0, TAU, 1.3, c);
            a.line(&[(0.0, -5.6), (0.0, 8.0)], 1.9, c);
            a.line(&[(-4.4, -3.0), (4.4, -3.0)], 1.7, c);
            a.arc(0.0, 0.6, 7.6, 0.3, PI - 0.3, 1.9, c);
            for s in [-1.0, 1.0] {
                a.poly(&[(s * 9.4, 4.6), (s * 5.0, 3.0), (s * 7.6, -1.2)], c);
            }
        }
        (Theme::NileCrocodile, 0) => crocodile_head(a, 0.5 + 0.5 * (t * 5.0).sin()),
        (Theme::NileCrocodile, _) => a.note(0.0, 0.0, 17.0, rgb(255, 214, 92)),
        (Theme::SwampLife, 0) => frog(a, 0.0),
        (Theme::SwampLife, _) => toadstool(a, rgb(196, 122, 60)),
        (Theme::StadiumRush, 0) => {
            a.car(0.0, 5.0, 24.0, 0.0, rgb(64, 232, 128), 1.0);
        }
        (Theme::StadiumRush, _) => {
            for i in 0..2 {
                let x = -7.0 + i as f32 * 7.0;
                for s in [-1.0, 1.0] {
                    a.poly(&[(x, s * 7.0), (x + 4.0, s * 7.0), (x + 9.0, 0.0), (x + 5.0, 0.0)], rgb(196, 255, 72));
                }
            }
        }
        (Theme::PaintParty, 0) => paint_drop(a, PAINT[4], (0.0, 0.0), t),
        (Theme::PaintParty, _) => roller(&a.sub(0.0, 0.0, 1.0, 0.5, false), PAINT[0]),
        (Theme::TiedTogether, 0) => {
            a.line(&[(-5.4, 3.0), (0.0, 6.0), (5.4, -3.0)], 1.5, rgb(250, 236, 200));
            buddy(&a.sub(-5.8, 2.6, 0.45, 0.0, false), rgb(255, 150, 54), (0.3, 0.0));
            buddy(&a.sub(5.8, -3.4, 0.45, 0.0, false), rgb(72, 190, 236), (-0.3, 0.0));
        }
        (Theme::TiedTogether, _) => checkers(a, 9.0),
        (Theme::PinkDream, 0) => a.star(0.0, 0.0, 10.0, 0.0, rgb(255, 222, 92)),
        (Theme::PinkDream, 1) => cupcake(a),
        (Theme::PinkDream, _) => sleepy_cloud(a),
        (Theme::ForestSword, 0) => sword(&a.sub(0.0, 0.0, 0.5, 0.7, false)),
        (Theme::ForestSword, 1) => {
            // A round crystal with a cut face.
            let c = rgb(60, 206, 150);
            a.hexagon(0.0, 0.0, 8.4, 0.0, 2.6, c);
            a.dot(0.0, 0.0, 7.0, c);
            a.poly(&[(-3.6, -3.0), (3.6, -3.0), (0.0, 5.2)], light(c, 0.45));
        }
        (Theme::ForestSword, _) => {
            // An acorn.
            a.oval(0.0, 2.4, 5.6, 7.4, 0.0, rgb(196, 134, 70));
            a.rect(-7.0, -6.4, 14.0, 6.4, 3.0, rgb(122, 80, 48));
            a.line(&[(0.0, -6.0), (1.4, -10.0)], 1.4, rgb(122, 80, 48));
        }
        (Theme::CarnivalMoon, 0) => ball_mask(a, rgb(132, 66, 168)),
        (Theme::CarnivalMoon, _) => lantern(a, rgb(255, 176, 84)),
        (Theme::TallGrass, 0) => beetle(a),
        (Theme::TallGrass, 1) => {
            // A small storm on its way.
            a.poly2(&[(1.0, 1.0), (5.0, 1.0), (1.6, 5.0), (4.4, 5.0), (-2.4, 11.0), (-0.4, 6.4), (-3.0, 6.4)], rgb(255, 222, 60));
            a.cloud(0.0, -1.4, 17.0, rgb(150, 164, 196));
        }
        (Theme::TallGrass, _) => {
            ball(rgb(74, 122, 230));
            a.dot(-3.0, -3.0, 2.2, rgb(150, 184, 255));
            a.star(0.0, -7.6, 4.4, 0.4, rgb(92, 184, 90));
        }
        (Theme::BrickGalaxy, 0) => brick_rocket(&a.sub(0.0, 1.0, 0.42, 0.0, false), t),
        (Theme::BrickGalaxy, _) => a.stud(0.0, 0.0, 9.0, t * 2.0, rgb(255, 206, 60)),
        (Theme::FarPlanets, 0) => {
            let c = rgb(226, 150, 92);
            a.arc_oval(12.4, 3.6, -0.3, PI, TAU, 1.6, rgb(150, 206, 240));
            a.dot(0.0, 0.0, 6.6, c);
            a.oval(-1.4, -2.4, 4.0, 1.2, -0.3, light(c, 0.25));
            a.arc_oval(12.4, 3.6, -0.3, 0.0, PI, 1.6, rgb(150, 206, 240));
        }
        (Theme::FarPlanets, _) => scout(&a.sub(0.0, 0.0, 0.5, -0.5, false), t),
        (Theme::LongRoad, 0) => {
            a.line(&[(-6.4, 8.4), (6.4, 5.6)], 2.4, WOOD);
            a.line(&[(6.4, 8.4), (-6.4, 5.6)], 2.4, dark(WOOD, 0.2));
            a.flame(0.0, 6.4, 15.0, t);
        }
        (Theme::LongRoad, _) => {
            // A backpack with a blanket on top.
            a.rect(-6.4, -5.0, 12.8, 14.0, 3.4, rgb(150, 100, 56));
            a.rect(-4.4, 1.0, 8.8, 6.0, 1.4, rgb(116, 74, 42));
            a.rect(-8.0, -9.6, 16.0, 5.0, 2.4, rgb(96, 140, 92));
            for s in [-1.0, 1.0] {
                a.line(&[(s * 3.4, -9.4), (s * 3.4, -4.8)], 1.0, rgb(226, 186, 110));
            }
        }
        (Theme::FirefliesAtDusk, _) => {
            // A fruit drop that shines like the fireflies.
            let on = 0.5 + 0.5 * (t * 2.0).sin();
            a.glow(0.0, 0.0, 14.0, rgb(255, 214, 110));
            a.dot(0.0, 0.0, 3.0 + on, rgb(255, 232, 160));
        }
        (Theme::AirMail, 0) => {
            a.rect(-8.6, -6.0, 17.2, 13.0, 1.2, rgb(196, 146, 92));
            a.line(&[(0.0, -6.0), (0.0, 7.0)], 1.3, rgb(236, 74, 82));
            a.line(&[(-8.6, 0.0), (8.6, 0.0)], 1.3, rgb(236, 74, 82));
        }
        (Theme::AirMail, 1) => {
            // A letter with a striped edge.
            a.rect(-9.0, -6.0, 18.0, 12.0, 1.0, WHITE);
            for i in 0..6 {
                a.rect(-8.6 + i as f32 * 3.0, 4.4, 1.8, 1.4, 0.0, [rgb(236, 74, 82), rgb(74, 110, 200)][i % 2]);
            }
            a.line(&[(-8.6, -5.6), (0.0, 1.4), (8.6, -5.6)], 0.9, rgb(150, 160, 184));
        }
        (Theme::AirMail, _) => gull(a, (t * 5.0).sin()),
        (Theme::FamilyBusiness, 0) => rose(a),
        (Theme::FamilyBusiness, _) => {
            ball(rgb(244, 146, 38));
            a.dot(-2.8, -3.2, 2.4, rgb(255, 188, 96));
            a.oval(3.4, -8.8, 3.8, 1.7, -0.5, rgb(88, 160, 72));
        }
        (Theme::WinterCourtyard, 0) => {
            // One stroke of a brush.
            for i in 0..14 {
                let g = -1.2 + i as f32 * 0.40;
                a.arc(0.0, 0.0, 7.2, g, g + 0.42, 3.4 - i as f32 * 0.18, rgb(222, 224, 230));
            }
        }
        (Theme::WinterCourtyard, _) => a.snowflake(rgb(214, 224, 238)),
        (Theme::PumpkinChristmas, 0) => {
            a.pumpkin(0.0, 10.0, 18.0, 0.5 + 0.5 * (t * 2.0).sin());
            santa_hat(&a.sub(0.0, -2.6, 0.8, -0.16, false));
        }
        (Theme::PumpkinChristmas, _) => a.gift(-7.5, 9.0, 15.0, rgb(92, 66, 140), rgb(240, 158, 48)),
        (Theme::PiedPiper, 0) => a.note(0.0, 0.0, 17.0, rgb(236, 194, 70)),
        (Theme::PiedPiper, _) => rat(a, t),
        (Theme::Germany, 0) => pretzel(a),
        (Theme::France, 0) => croissant(a),
        (Theme::Usa, 0) => burger(a),
        (Theme::Russia, 0) => doll(a, rgb(214, 46, 50), rgb(255, 214, 92)),
        (Theme::Turkey, 0) => tea(a, t),
        (Theme::Sweden, 0) => {
            // The key that comes with everything.
            a.line(&[(-7.0, 7.4), (-7.0, -5.0), (7.4, -5.0)], 2.6, rgb(178, 186, 200));
            a.line(&[(-6.4, 6.4), (-6.4, -4.4), (6.4, -4.4)], 0.7, rgb(226, 232, 240));
        }
        (Theme::SouthAfrica, 0) => {
            // A vuvuzela.
            let c = rgb(255, 190, 40);
            a.poly(&[(-9.6, 5.4), (-8.6, 7.4), (6.0, -0.2), (4.0, -4.6)], c);
            a.poly(&[(4.0, -4.8), (6.2, 0.2), (10.0, 1.2), (6.2, -8.0)], dark(c, 0.15));
            a.line(&[(6.2, -8.0), (10.0, 1.2)], 1.2, light(c, 0.5));
        }
        (Theme::Japan, 0) => blossom(a, rgb(255, 178, 204)),
        (Theme::China, 0) => lantern(a, rgb(226, 40, 40)),
        (Theme::Canada, 0) => maple(a, 0.0, 0.0, 10.0, 0.0, rgb(236, 52, 48)),
        (Theme::Brazil, 0) => football(a),
        (country, _) => flag(a, country, -10.0, -6.7, 20.0, t),
    }
}

/// Fills the space behind the cards.
#[allow(clippy::too_many_arguments)]
pub fn particle(a: &Art, theme: Theme, i: u32, x: f32, y: f32, turn: f32, size: f32, faint: f32, t: f32) {
    let quiet = theme == Theme::FirefliesAtDusk;
    if i.is_multiple_of(if quiet { 4 } else { 6 }) {
        // Flags and faces should not stand on their heads.
        let mut b = a.sub(x, y, 0.75 + size * 0.55, turn.sin() * 0.45, false);
        b.fade = (faint + 0.12).min(0.75);
        icon(&b, theme, i / 6, t + turn);
        return;
    }
    let (kind, c) = dust(theme);
    let c = if i.is_multiple_of(3) { color(theme.colors().accent) } else { c }.gamma_multiply(faint);
    match kind {
        Dust::Dot => a.dot(x, y, 0.8 + size * 1.7, c),
        Dust::Streak => a.line(&[(x, y), (x + 10.0 + size * 26.0, y)], 1.2, c),
        Dust::Leaf => a.oval(x, y, 4.6, 2.2, turn, c),
        Dust::Paper => a.turned(x, y, 3.4, turn, &[(-1.0, -0.55), (1.0, -0.55), (1.0, 0.55), (-1.0, 0.55)], c),
        Dust::Bubble => {
            let r = 1.8 + size * 4.0;
            a.p.circle_stroke(a.at(x, y), r * a.scale, Stroke::new(1.1, c));
        }
    }
}

/// Hangs on the string along the top.
pub fn ornament(a: &Art, theme: Theme, i: u32, x: f32, y: f32, swing: f32, t: f32) {
    // Two of the same kind next to each other would be boring, so countries change with their flag.
    let kind = i % kinds(theme);
    a.line(&[(x, y), (x + swing * 4.0, y + 2.0)], 1.0, pal().rim);
    icon(&a.sub(x + swing * 9.0, y + 9.0, 0.78, swing, false), theme, kind, t + i as f32);
}

/// Counts something below the logo.
pub fn strip(a: &Art, w: f32, theme: Theme, hits: u32, t: f32) {
    let Some((name, each)) = crate::special::counted(theme) else { return };
    let c = color(theme.colors().accent);
    let done = hits as f32 / each;
    icon(&a.sub(12.0, 13.0, 1.12, (t * 1.6).sin() * 0.10, false), theme, 0, t);
    let write = |x: f32, align: Align2, text: String, c: Color32| {
        a.p.text(a.at(x, 7.0), align, text, semibold(11.5 * a.scale), c);
    };
    write(30.0, Align2::LEFT_CENTER, name.to_owned(), mix(c, WHITE, 0.72));
    write(w, Align2::RIGHT_CENTER, format!("{}", done as u32), c);
    // Fills up until the next one. With very small steps, ten of them fill it once.
    let part = if each < 2.0 { (done / 10.0).fract() } else { done.fract() };
    a.rect(30.0, 16.0, w - 30.0, 6.0, 3.0, mix(pal().bg, c, 0.22));
    if part > 0.03 {
        a.rect(30.0, 16.0, (w - 30.0) * part, 6.0, 3.0, c);
    }
}

impl Art<'_> {
    /// A shape with corners that point inwards, filled as a fan around its middle.
    pub fn poly2(&self, points: &[(f32, f32)], c: Color32) {
        let v: Vec<Pos2> = points.iter().map(|(x, y)| self.at(*x, *y)).collect();
        let c = self.tint(c);
        let mut mesh = Mesh::default();
        for t in triangles(points) {
            let first = mesh.vertices.len() as u32;
            for i in t {
                mesh.colored_vertex(v[i], c);
            }
            mesh.add_triangle(first, first + 1, first + 2);
        }
        self.p.add(Shape::mesh(mesh));
        self.p.add(Shape::closed_line(v, Stroke::new(0.8, c)));
    }

    /// Part of an oval line around zero, as for the rings of a planet.
    #[allow(clippy::too_many_arguments)]
    pub fn arc_oval(&self, rx: f32, ry: f32, turn: f32, from: f32, to: f32, width: f32, c: Color32) {
        let b = self.sub(0.0, 0.0, 1.0, turn, false);
        let v: Vec<(f32, f32)> = (0..=18).map(|i| lerp(from..=to, i as f32 / 18.0).sin_cos()).map(|(s, k)| (k * rx, s * ry)).collect();
        b.line(&v, width, c);
    }

    pub fn snowflake(&self, c: Color32) {
        for i in 0..6 {
            let b = self.sub(0.0, 0.0, 1.0, i as f32 * PI / 3.0, false);
            b.line(&[(0.0, 0.0), (0.0, -9.0)], 1.0, c);
            b.line(&[(-2.6, -7.4), (0.0, -4.8), (2.6, -7.4)], 0.9, c);
        }
    }
}

/// Cuts a simple outline into triangles, ear by ear.
fn triangles(p: &[(f32, f32)]) -> Vec<[usize; 3]> {
    let cross = |a: usize, b: usize, c: usize| (p[b].0 - p[a].0) * (p[c].1 - p[a].1) - (p[b].1 - p[a].1) * (p[c].0 - p[a].0);
    let mut left: Vec<usize> = (0..p.len()).collect();
    let area: f32 = (1..p.len() - 1).map(|i| cross(0, i, i + 1)).sum();
    let side = area.signum();
    let mut out = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|i| {
            let (a, b, c) = (left[(i + n - 1) % n], left[*i], left[(i + 1) % n]);
            cross(a, b, c) * side > 0.0
                && left.iter().all(|q| [a, b, c].contains(q) || cross(a, b, *q) * side < 0.0 || cross(b, c, *q) * side < 0.0 || cross(c, a, *q) * side < 0.0)
        });
        let Some(i) = ear else { break };
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    if left.len() == 3 {
        out.push([left[0], left[1], left[2]]);
    }
    out
}

pub fn skull(a: &Art) {
    let bone = rgb(238, 232, 214);
    for s in [-0.8, 0.8] {
        a.line(&[(-8.6, s * 5.6 + 3.0), (8.6, -s * 5.6 + 3.0)], 2.0, dark(bone, 0.15));
    }
    a.dot(0.0, -2.0, 6.6, bone);
    a.rect(-3.6, 2.0, 7.2, 5.0, 1.2, bone);
    for s in [-1.0, 1.0] {
        a.dot(s * 2.6, -1.6, 1.8, BLACK);
    }
    a.poly(&[(0.0, 0.8), (1.0, 2.6), (-1.0, 2.6)], BLACK);
    for x in [-1.4, 1.4] {
        a.line(&[(x, 4.6), (x, 6.6)], 0.5, BLACK);
    }
}

/// A small crocodile that looks to the right. `open` moves the jaw.
pub fn crocodile_head(a: &Art, open: f32) {
    let green = rgb(92, 184, 84);
    let jaw = a.sub(-3.0, 2.0, 1.0, open * 0.45, false);
    jaw.rect(0.0, -0.4, 12.4, 3.6, 1.7, dark(green, 0.15));
    let top = a.sub(-3.0, 1.0, 1.0, -open * 0.35, false);
    top.rect(0.0, -4.0, 13.0, 4.2, 2.0, green);
    for i in 0..4 {
        let x = 4.4 + i as f32 * 2.1;
        top.poly(&[(x, 0.0), (x + 1.6, 0.0), (x + 0.8, 1.7)], WHITE);
    }
    top.dot(11.4, -3.2, 0.7, dark(green, 0.5));
    a.dot(-4.0, 0.0, 6.0, green);
    a.dot(-1.6, -5.6, 3.2, green);
    a.eye(-1.2, -5.8, 2.2, (0.3, 0.0));
}

/// One of two friends on a rope: a round one with a helmet lamp.
pub fn buddy(a: &Art, c: Color32, look: (f32, f32)) {
    for s in [-1.0, 1.0] {
        a.oval(s * 4.4, 9.6, 3.4, 2.2, 0.0, dark(c, 0.35));
    }
    a.dot(0.0, 0.0, 9.6, c);
    a.oval(0.0, 4.4, 5.8, 4.2, 0.0, light(c, 0.35));
    for s in [-1.0, 1.0] {
        a.eye(s * 3.4 + look.0, -2.4, 2.9, look);
    }
    a.arc(0.0, 2.4, 2.8, 0.2, PI - 0.2, 1.0, BLACK);
}

pub fn checkers(a: &Art, half: f32) {
    let u = half / 2.0;
    for i in 0..4 {
        for j in 0..3 {
            let c = if (i + j) % 2 == 0 { WHITE } else { rgb(28, 30, 38) };
            a.rect(-half + i as f32 * u, -half * 0.75 + j as f32 * u, u + 0.1, u + 0.1, 0.0, c);
        }
    }
}

pub fn rose(a: &Art) {
    let c = rgb(204, 34, 40);
    a.line(&[(0.0, 2.0), (0.8, 10.0)], 1.1, rgb(58, 122, 60));
    a.oval(3.2, 6.4, 2.9, 1.3, -0.5, rgb(74, 146, 72));
    a.dot(0.0, -2.6, 6.8, dark(c, 0.25));
    a.dot(-1.6, -3.0, 5.0, c);
    a.dot(1.6, -2.0, 4.2, dark(c, 0.12));
    a.arc(0.2, -3.0, 2.9, 0.4, 4.6, 0.9, light(c, 0.28));
    a.arc(0.4, -2.8, 1.3, 1.6, 6.0, 0.8, light(c, 0.28));
}

pub fn rat(a: &Art, t: f32) {
    let fur = rgb(134, 122, 124);
    let run = (t * 12.0).sin();
    a.line(&[(-6.6, 3.0), (-10.0, 1.4), (-12.4, 3.6 + run * 0.8)], 0.8, rgb(222, 160, 160));
    for (x, s) in [(-3.4, 1.0), (3.4, -1.0)] {
        a.line(&[(x, 4.0), (x + run * s * 1.6, 6.8)], 1.2, dark(fur, 0.3));
    }
    a.oval(-1.0, 1.6, 6.8, 4.2, 0.0, fur);
    a.poly(&[(3.4, -1.8), (10.0, 2.6), (3.4, 4.6)], fur);
    a.dot(3.2, -2.6, 2.2, dark(fur, 0.15));
    a.dot(3.2, -2.6, 1.2, rgb(222, 160, 160));
    a.dot(6.2, 0.6, 0.7, BLACK);
    a.dot(10.0, 2.6, 0.8, rgb(222, 140, 140));
}

pub fn pretzel(a: &Art) {
    let c = rgb(186, 112, 48);
    // Around once, and the two ends cross each other in the middle.
    let half = [(-4.4, 6.4), (-0.4, 2.2), (2.8, -2.4), (6.0, -6.2), (9.4, -3.4), (8.2, 3.0), (4.4, 7.0), (0.0, 8.2)];
    let mut knots = half.to_vec();
    knots.extend(half.iter().rev().skip(1).map(|(x, y)| (-x, *y)));
    let mut path = Vec::new();
    for i in 0..knots.len() - 1 {
        let k = |j: usize| knots[j.min(knots.len() - 1)];
        let (p, q, r, s) = (k(i.saturating_sub(1)), k(i), k(i + 1), k(i + 2));
        let curve = |p: f32, q: f32, r: f32, s: f32, t: f32| 0.5 * (2.0 * q + (r - p) * t + (2.0 * p - 5.0 * q + 4.0 * r - s) * t * t + (3.0 * q - p - 3.0 * r + s) * t * t * t);
        path.extend((0..4).map(|n| n as f32 / 4.0).map(|t| (curve(p.0, q.0, r.0, s.0, t), curve(p.1, q.1, r.1, s.1, t))));
    }
    a.line(&path, 3.0, dark(c, 0.30));
    a.line(&path, 2.0, c);
    for (i, k) in [13usize, 18, 23, 28, 33, 38, 43].into_iter().enumerate() {
        a.dot(path[k].0, path[k].1 + (i % 2) as f32 * 0.8 - 0.4, 0.55, WHITE);
    }
}

pub fn croissant(a: &Art) {
    let c = rgb(224, 154, 70);
    for i in 0..7 {
        let g = PI + 0.12 + i as f32 / 6.0 * (PI - 0.24);
        let r = 3.0 + 2.0 * (i as f32 / 6.0 * PI).sin();
        a.dot(g.cos() * 7.2, 4.0 + g.sin() * 6.4, r * 0.86, if i % 2 == 0 { c } else { dark(c, 0.14) });
    }
    for i in 1..6 {
        let g = PI + 0.12 + (i as f32 - 0.5) / 6.0 * (PI - 0.24);
        a.line(&[(g.cos() * 5.4, 4.0 + g.sin() * 4.2), (g.cos() * 9.6, 4.0 + g.sin() * 9.2)], 0.7, dark(c, 0.35));
    }
}

pub fn burger(a: &Art) {
    let bun = rgb(226, 152, 72);
    a.rect(-9.4, 4.0, 18.8, 5.0, 2.4, bun);
    a.rect(-9.8, 1.4, 19.6, 3.4, 1.6, rgb(112, 62, 38));
    a.poly(&[(-9.6, 0.4), (9.6, 0.4), (5.0, 3.6), (0.0, 1.4), (-5.0, 3.6)], rgb(255, 204, 60));
    a.waves(-9.4, 0.2, 18.8, 0.8, 0.0, 1.7, rgb(96, 186, 76));
    let v: Vec<(f32, f32)> = (0..=16).map(|i| (i as f32 / 16.0 * PI).sin_cos()).map(|(s, k)| (k * 9.6, -0.8 - s * 8.4)).collect();
    a.poly(&v, bun);
    for (x, y) in [(-4.6, -5.4), (0.0, -7.2), (4.4, -5.6), (-1.6, -4.0), (2.4, -3.6)] {
        a.oval(x, y, 0.9, 0.5, 0.4, rgb(255, 236, 196));
    }
}

/// A doll with a smaller doll inside.
pub fn doll(a: &Art, dress: Color32, scarf: Color32) {
    a.oval(0.0, 3.4, 6.6, 7.0, 0.0, dress);
    a.dot(0.0, -4.8, 4.9, scarf);
    a.dot(0.0, -4.4, 3.3, rgb(250, 218, 190));
    a.arc(0.0, -6.0, 2.6, PI + 0.2, TAU - 0.2, 1.2, rgb(110, 66, 40));
    for s in [-1.0, 1.0] {
        a.dot(s * 1.2, -4.4, 0.5, BLACK);
        a.dot(s * 1.9, -3.2, 0.7, rgb(244, 140, 140));
    }
    a.oval(0.0, 4.0, 3.9, 4.6, 0.0, rgb(250, 240, 214));
    for i in 0..5 {
        let (s, k) = (i as f32 / 5.0 * TAU).sin_cos();
        a.dot(k * 1.7, 4.0 + s * 1.7, 1.1, dress);
    }
    a.dot(0.0, 4.0, 0.9, scarf);
}

/// A tulip glass on its saucer.
pub fn tea(a: &Art, t: f32) {
    let c = rgb(196, 74, 30);
    a.oval(0.0, 8.6, 9.0, 1.9, 0.0, rgb(236, 236, 240));
    a.oval(0.0, 8.2, 5.0, 1.0, 0.0, rgb(226, 50, 56));
    a.poly(&[(-4.6, -6.0), (4.6, -6.0), (3.0, -0.4), (-3.0, -0.4)], c);
    a.oval(0.0, 3.2, 4.4, 4.6, 0.0, c);
    a.rect(-4.8, -7.6, 9.6, 2.0, 0.6, rgb(224, 238, 244));
    a.line(&[(-3.0, -4.6), (-2.0, 0.6), (-2.8, 4.0)], 0.8, light(c, 0.5));
    for s in [-1.0, 1.0] {
        a.line(&[(s * 1.6, -8.6), (s * 1.6 + (t * 2.0 + s).sin(), -10.6), (s * 1.6, -12.4)], 0.6, rgb(220, 226, 236).gamma_multiply(0.6));
    }
}

pub fn blossom(a: &Art, c: Color32) {
    for i in 0..5 {
        let (s, k) = (i as f32 / 5.0 * TAU - PI / 2.0).sin_cos();
        a.oval(k * 5.2, s * 5.2, 4.4, 3.4, s.atan2(k), c);
    }
    a.dot(0.0, 0.0, 2.2, rgb(232, 86, 130));
    for i in 0..5 {
        let (s, k) = (i as f32 / 5.0 * TAU + 0.3).sin_cos();
        a.dot(k * 3.2, s * 3.2, 0.6, rgb(255, 224, 120));
    }
}

pub fn lantern(a: &Art, c: Color32) {
    a.line(&[(0.0, -10.0), (0.0, -6.0)], 0.7, GOLD);
    a.glow(0.0, 0.0, 14.0, c);
    a.oval(0.0, 0.0, 8.2, 6.2, 0.0, c);
    a.oval(0.0, 0.0, 4.4, 6.2, 0.0, light(c, 0.14));
    a.oval(0.0, 0.0, 1.4, 6.2, 0.0, c);
    a.rect(-3.4, -7.0, 6.8, 1.8, 0.4, GOLD);
    a.rect(-3.4, 5.2, 6.8, 1.8, 0.4, GOLD);
    for x in [-1.6, 0.0, 1.6] {
        a.line(&[(x, 7.0), (x, 11.0)], 0.6, GOLD);
    }
}

pub fn football(a: &Art) {
    a.dot(0.0, 0.0, 9.0, rgb(244, 246, 250));
    let ink = rgb(28, 32, 42);
    let five = |x: f32, y: f32, r: f32, turn: f32| {
        let v: Vec<(f32, f32)> = (0..5).map(|i| (turn + i as f32 / 5.0 * TAU - PI / 2.0).sin_cos()).map(|(s, k)| (x + k * r, y + s * r)).collect();
        a.poly(&v, ink);
    };
    five(0.0, 0.0, 3.4, 0.0);
    for i in 0..5 {
        let g = i as f32 / 5.0 * TAU - PI / 2.0;
        let (s, k) = g.sin_cos();
        a.line(&[(k * 3.2, s * 3.2), (k * 6.4, s * 6.4)], 0.7, ink);
        let (s2, k2) = (g + 0.30).sin_cos();
        let (s3, k3) = (g - 0.30).sin_cos();
        a.poly(&[(k * 6.2, s * 6.2), (k2 * 8.8, s2 * 8.8), (k3 * 8.8, s3 * 8.8)], ink);
    }
}

pub fn coin(a: &Art, c: Color32, t: f32) {
    let flat = (t * 2.2).cos().abs().max(0.25);
    a.oval(0.0, 0.0, 8.6 * flat, 9.0, 0.0, dark(c, 0.30));
    a.oval(0.0, 0.0, 7.0 * flat, 7.4, 0.0, c);
    a.oval(0.0, 0.0, 2.0 * flat, 4.4, 0.0, dark(c, 0.25));
}

/// A drum with two sticks. `up` lifts one of them.
pub fn drum(a: &Art, up: f32) {
    let wood = rgb(158, 92, 52);
    a.rect(-8.0, -2.0, 16.0, 9.0, 1.4, wood);
    a.oval(0.0, 7.0, 8.0, 2.4, 0.0, dark(wood, 0.25));
    for i in 0..4 {
        let x = -7.4 + i as f32 * 3.7;
        a.line(&[(x, -1.6), (x + 1.85, 7.4), (x + 3.7, -1.6)], 0.6, rgb(255, 214, 140));
    }
    a.oval(0.0, -2.0, 8.2, 2.7, 0.0, rgb(244, 226, 196));
    for (s, k) in [(-1.0, up), (1.0, 1.0 - up)] {
        let tip = (s * 2.6, -3.0 - k * 4.4);
        a.line(&[tip, (s * 10.0, -8.0 - k * 2.6)], 1.1, rgb(226, 180, 120));
        a.dot(tip.0, tip.1, 1.4, WHITE);
    }
}

/// A frog that looks at you. `puffed` is the air in its throat.
pub fn frog(a: &Art, puffed: f32) {
    let c = rgb(122, 186, 74);
    for s in [-1.0, 1.0] {
        a.oval(s * 7.0, 5.2, 4.2, 3.2, s * 0.4, dark(c, 0.18));
        a.oval(s * 4.6, 8.2, 3.2, 1.2, 0.0, dark(c, 0.3));
    }
    a.oval(0.0, 2.4, 8.0, 6.2, 0.0, c);
    a.oval(0.0, 5.0 + puffed, 5.4, 3.4 + puffed * 1.6, 0.0, light(c, 0.5));
    for s in [-1.0, 1.0] {
        a.dot(s * 4.4, -4.0, 3.2, c);
        a.dot(s * 4.4, -4.2, 2.2, rgb(255, 224, 110));
        a.oval(s * 4.4, -4.2, 1.6, 0.8, 0.0, BLACK);
    }
    a.arc(0.0, -1.4, 5.4, 0.35, PI - 0.35, 0.9, dark(c, 0.5));
}

pub fn toadstool(a: &Art, c: Color32) {
    a.poly(&[(-2.2, 0.0), (2.2, 0.0), (3.2, 9.0), (-3.2, 9.0)], rgb(232, 220, 194));
    a.poly(&[(-10.0, 1.4), (-6.0, -4.6), (0.0, -8.4), (6.0, -4.6), (10.0, 1.4)], c);
    for (x, y, r) in [(-4.6, -2.0, 1.3), (1.0, -4.8, 1.6), (5.2, -1.2, 1.1)] {
        a.dot(x, y, r, light(c, 0.4));
    }
}

/// The paint of the party, from warm to cold.
pub const PAINT: [Color32; 6] = [rgb(255, 98, 122), rgb(255, 156, 92), rgb(255, 214, 104), rgb(118, 222, 154), rgb(70, 206, 214), rgb(146, 130, 248)];

/// The host: a drop of paint with a face.
pub fn paint_drop(a: &Art, c: Color32, look: (f32, f32), t: f32) {
    let squash = 1.0 + 0.05 * (t * 5.0).sin();
    // One outline for the round part and the tip.
    let mut v: Vec<(f32, f32)> = (0..=24).map(|i| (0.62 + i as f32 / 24.0 * (TAU - 1.24) - PI / 2.0).sin_cos()).map(|(s, k)| (k * 7.4 * squash, 2.0 + s * 7.0 / squash)).collect();
    v.push((0.9, -10.6 / squash));
    v.push((-0.9, -10.6 / squash));
    a.poly2(&v, c);
    a.oval(3.0, -1.6, 1.3, 2.6, 0.5, light(c, 0.65));
    for s in [-1.0, 1.0] {
        a.eye(s * 2.8, 2.0, 2.2, look);
        a.oval(s * 5.2, 5.0, 1.3, 0.8, 0.0, mix(c, rgb(255, 90, 110), 0.55));
    }
    a.arc(0.0, 4.4, 1.7, 0.3, PI - 0.3, 0.9, dark(c, 0.62));
}

/// A paint roller that is held from below.
pub fn roller(a: &Art, c: Color32) {
    a.line(&[(0.0, 10.0), (0.0, 1.0), (8.4, 1.0), (8.4, -5.6), (6.0, -5.6)], 1.2, rgb(178, 186, 200));
    a.rect(-1.7, 3.6, 3.4, 8.0, 1.4, rgb(255, 196, 60));
    a.rect(-7.6, -9.0, 14.0, 6.6, 2.2, c);
    a.rect(-6.8, -8.2, 12.4, 1.6, 0.8, light(c, 0.35));
}

pub fn cupcake(a: &Art) {
    a.poly(&[(-6.4, 1.0), (6.4, 1.0), (4.6, 9.4), (-4.6, 9.4)], rgb(126, 160, 236));
    for x in [-3.0, 0.0, 3.0] {
        a.line(&[(x, 1.6), (x * 0.76, 9.0)], 0.7, rgb(178, 200, 250));
    }
    let cream = rgb(255, 214, 230);
    for (y, w) in [(0.0, 7.8), (-3.4, 5.8), (-6.2, 3.6)] {
        a.rect(-w, y - 2.0, w * 2.0, 4.0, 2.0, if w > 7.0 { dark(cream, 0.06) } else { cream });
    }
    a.dot(0.0, -9.0, 1.9, rgb(232, 48, 76));
    for (x, y, i) in [(-4.0, -0.4, 0), (1.0, -3.0, 1), (4.2, 0.2, 2), (-1.6, -5.8, 3)] {
        a.rect(x, y, 1.6, 0.7, 0.3, LIGHTS[i]);
    }
}

/// A cloud in a nightcap.
pub fn sleepy_cloud(a: &Art) {
    a.cloud(0.0, 1.0, 20.0, rgb(236, 228, 250));
    let ink = rgb(110, 90, 150);
    for s in [-1.0, 1.0] {
        a.arc(s * 3.0, 0.6, 1.5, 0.3, PI - 0.3, 0.8, ink);
        a.oval(s * 5.4, 3.0, 1.2, 0.7, 0.0, rgb(255, 160, 190));
    }
    a.poly(&[(-1.6, -5.0), (6.0, -4.4), (9.0, -10.0)], rgb(122, 150, 236));
    a.dot(9.0, -10.0, 1.5, WHITE);
}

/// A small tin robot in the middle of a run. `step` moves its legs.
pub fn runner(a: &Art, step: f32, jump: bool) {
    let (tin, blue) = (rgb(226, 232, 242), rgb(60, 140, 236));
    let swing = if jump { 1.0 } else { step.sin() };
    for s in [-1.0, 1.0] {
        a.line(&[(s * 1.6, 5.0), (s * 1.6 + swing * s * 4.4, 11.0), (s * 1.6 + swing * s * 4.4 + 2.4, 11.4)], 2.2, dark(tin, 0.45));
        a.line(&[(s * 2.0, -1.0), (s * 2.4 - swing * s * 5.4, 3.0)], 1.8, dark(tin, 0.35));
    }
    a.rect(-5.0, -3.4, 10.0, 9.4, 2.4, blue);
    a.dot(0.0, 1.4, 2.0, rgb(255, 214, 80));
    a.rect(-6.6, -14.6, 13.2, 11.6, 3.4, tin);
    a.rect(-3.6, -12.0, 9.6, 5.6, 2.2, rgb(28, 36, 56));
    for x in [-0.6, 3.6] {
        a.rect(x - 0.8, -10.8, 1.6, 3.0, 0.8, rgb(124, 240, 220));
    }
    a.line(&[(0.0, -14.4), (-1.6, -18.6)], 1.0, dark(tin, 0.35));
    a.dot(-1.6, -19.0, 1.5, rgb(255, 72, 58));
}

/// A plain sword that points up.
pub fn sword(a: &Art) {
    let steel = rgb(206, 216, 232);
    a.poly(&[(-2.4, 4.0), (-2.4, -17.0), (0.0, -22.0), (2.4, -17.0), (2.4, 4.0)], steel);
    a.poly(&[(0.0, 4.0), (0.0, -22.0), (2.4, -17.0), (2.4, 4.0)], dark(steel, 0.2));
    a.rect(-7.0, 4.0, 14.0, 2.8, 1.2, rgb(212, 164, 70));
    a.rect(-1.4, 6.4, 2.8, 8.0, 0.8, rgb(122, 72, 44));
    a.dot(0.0, 15.6, 2.2, rgb(212, 164, 70));
}

/// A mask for a ball, with feathers on one side.
pub fn ball_mask(a: &Art, c: Color32) {
    for (i, g) in [-0.35f32, -0.75, -1.15].into_iter().enumerate() {
        a.oval(6.0 + g.cos() * 5.0, -2.6 + g.sin() * 6.4, 5.6, 1.7, g, [rgb(255, 142, 60), rgb(255, 206, 92), rgb(96, 200, 190)][i]);
    }
    for s in [-1.0, 1.0] {
        a.oval(s * 4.6, 1.4, 5.8, 4.4, s * -0.22, c);
        a.oval(s * 4.4, 1.6, 2.7, 1.7, s * -0.25, pal().bg);
        for i in 0..3 {
            a.dot(s * (2.4 + i as f32 * 2.6), -2.4 - i as f32 * 0.5, 0.6, GOLD);
        }
    }
    a.poly(&[(-1.8, -1.6), (1.8, -1.6), (0.0, 4.6)], c);
    a.dot(0.0, -1.0, 1.2, rgb(255, 206, 92));
    a.line(&[(-9.6, 3.4), (-10.6, 11.0)], 0.9, GOLD);
}

pub fn clock(a: &Art, t: f32) {
    a.dot(0.0, 0.0, 9.0, rgb(196, 150, 84));
    a.dot(0.0, 0.0, 7.4, rgb(246, 238, 218));
    for i in 0..12 {
        let (s, k) = (i as f32 / 12.0 * TAU).sin_cos();
        a.dot(k * 6.2, s * 6.2, if i % 3 == 0 { 0.7 } else { 0.4 }, BLACK);
    }
    for (g, r, w) in [(t * 0.9, 5.4, 0.7), (t * 0.075 - 1.9, 3.6, 1.1)] {
        a.line(&[(0.0, 0.0), ((g - PI / 2.0).cos() * r, (g - PI / 2.0).sin() * r)], w, BLACK);
    }
}

/// Something with six legs and good manners.
pub fn beetle(a: &Art) {
    let c = rgb(66, 170, 150);
    for s in [-1.0, 1.0] {
        for i in 0..3 {
            let y = -1.0 + i as f32 * 3.2;
            a.line(&[(s * 5.0, y), (s * 8.4, y - 1.2), (s * 9.8, y + 1.4)], 0.8, BLACK);
        }
        a.line(&[(s * 1.6, -7.6), (s * 4.0, -11.0)], 0.7, BLACK);
        a.dot(s * 4.0, -11.0, 0.8, BLACK);
    }
    a.dot(0.0, -5.6, 3.8, rgb(40, 52, 66));
    a.oval(0.0, 2.0, 6.6, 7.4, 0.0, c);
    a.line(&[(0.0, -4.6), (0.0, 9.0)], 0.8, dark(c, 0.5));
    for (x, y) in [(-3.2, 0.0), (3.2, 0.0), (-2.6, 5.0), (2.6, 5.0)] {
        a.dot(x, y, 1.4, rgb(255, 214, 58));
    }
    for s in [-1.0, 1.0] {
        a.eye(s * 1.8, -6.4, 1.3, (0.0, -0.2));
    }
}

/// A rocket of bricks with its engine on.
pub fn brick_rocket(a: &Art, t: f32) {
    let l = 30.0 + 4.0 * (t * 12.0).sin();
    a.poly(&[(-6.0, 20.0), (6.0, 20.0), (0.0, l + 6.0)], rgb(255, 150, 50));
    rocket_body(a);
}

pub fn rocket_body(a: &Art) {
    let (white, red, blue) = (rgb(226, 230, 238), rgb(222, 58, 48), rgb(52, 120, 220));
    for s in [-1.0, 1.0] {
        a.rect(s * 13.0 - 4.0, 8.0, 8.0, 14.0, 0.8, red);
        a.rect(s * 13.0 - 2.0, 5.6, 4.0, 3.0, 0.6, light(red, 0.15));
    }
    for (i, c) in [white, blue, white, white].into_iter().enumerate() {
        a.rect(-10.0, 12.0 - i as f32 * 9.0, 20.0, 8.6, 0.6, dark(c, 0.22));
        a.rect(-10.0, 12.0 - i as f32 * 9.0, 19.2, 7.8, 0.6, c);
    }
    a.dot(0.0, -6.0, 4.4, rgb(255, 206, 60));
    a.dot(0.0, -6.0, 3.0, rgb(110, 200, 240));
    a.rect(-6.0, -23.6, 12.0, 8.4, 0.6, red);
    a.rect(-3.0, -30.6, 6.0, 7.4, 0.6, red);
    a.rect(-1.8, -33.0, 3.6, 2.8, 0.6, light(red, 0.2));
}

/// A little ship with round wings, flying to the right.
pub fn scout(a: &Art, t: f32) {
    let c = rgb(92, 190, 255);
    a.oval(-17.0 - (t * 20.0).sin().abs() * 3.0, 0.0, 7.0, 2.4, 0.0, rgb(255, 170, 80));
    for s in [-1.0, 1.0] {
        a.oval(-5.0, s * 8.0, 9.0, 3.4, s * -0.45, dark(c, 0.35));
        a.dot(-11.0, s * 10.6, 2.0, rgb(255, 92, 84));
    }
    a.oval(0.0, 0.0, 16.0, 6.4, 0.0, rgb(214, 222, 236));
    a.oval(5.0, -1.6, 5.6, 3.2, 0.0, rgb(40, 70, 110));
    a.oval(6.4, -2.6, 2.6, 1.1, 0.0, rgb(150, 220, 255));
    a.line(&[(-9.0, 2.6), (8.0, 3.0)], 1.0, c);
}

pub fn gull(a: &Art, flap: f32) {
    let up = flap * 4.0;
    for s in [-1.0, 1.0] {
        a.line(&[(0.0, 0.0), (s * 5.4, -3.6 - up), (s * 11.0, -1.0 + up * 0.4)], 1.8, WHITE);
        a.dot(s * 11.0, -1.0 + up * 0.4, 1.2, rgb(70, 78, 96));
    }
    a.oval(0.0, 1.2, 4.0, 2.4, 0.0, WHITE);
    a.dot(3.4, 0.0, 1.9, WHITE);
    a.poly(&[(5.0, -0.4), (7.6, 0.4), (5.0, 1.0)], rgb(255, 176, 60));
}

/// A red hat that sits on zero.
pub fn santa_hat(a: &Art) {
    a.poly(&[(-7.0, 0.0), (7.0, 0.0), (8.6, -9.6), (1.0, -8.4)], rgb(214, 40, 44));
    a.dot(9.2, -9.0, 2.3, WHITE);
    a.rect(-8.2, -1.6, 16.4, 3.6, 1.8, WHITE);
}

/// It looks to the right and is busy.
pub fn hedgehog(a: &Art, t: f32) {
    let (coat, face) = (rgb(116, 84, 62), rgb(230, 194, 150));
    for i in 0..13 {
        let g = PI + 0.05 + i as f32 / 12.0 * 2.5;
        let (s, k) = g.sin_cos();
        a.poly(&[(k * 7.0 - s * 2.2, 3.0 + s * 6.0 + k * 2.2), (k * 12.4, 3.0 + s * 10.4), (k * 7.0 + s * 2.2, 3.0 + s * 6.0 - k * 2.2)], coat);
    }
    a.oval(-0.6, 2.4, 9.4, 7.0, 0.0, dark(coat, 0.15));
    a.poly(&[(4.0, -1.0), (14.0, 5.4), (4.0, 8.4)], face);
    a.dot(5.0, 3.6, 4.6, face);
    a.dot(13.8, 5.4 + (t * 8.0).sin() * 0.3, 1.4, BLACK);
    a.dot(8.0, 2.6, 0.9, BLACK);
    for x in [-5.0, 0.0, 5.0] {
        a.oval(x + (t * 9.0 + x).sin(), 9.0, 2.0, 1.2, 0.0, face);
    }
}
