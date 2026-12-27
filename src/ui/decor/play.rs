//! Scenes in the mood of games, with our own places, vehicles and creatures.

use super::icons::*;
use super::shapes::*;
use super::*;

pub fn scene(a: &Art, theme: Theme, t: f32, hits: u32) -> bool {
    match theme {
        Theme::StadiumRush => stadium(a, t, hits),
        Theme::PaintParty => paint(a, t, hits),
        Theme::TiedTogether => rope(a, t, hits),
        Theme::PinkDream => dream(a, t, hits),
        Theme::JumpAndRun => level(a, t, hits),
        Theme::ForestSword => forest(a, t, hits),
        Theme::CarnivalMoon => carnival(a, t, hits),
        Theme::TallGrass => meadow(a, t, hits),
        Theme::BrickGalaxy => bricks(a, t, hits),
        Theme::FarPlanets => planets(a, t, hits),
        Theme::LongRoad => road(a, t, hits),
        _ => return false,
    }
    true
}

/// A loop at night. The car takes it every time, more or less.
fn stadium(a: &Art, t: f32, hits: u32) {
    let (lime, neon) = (rgb(196, 255, 72), rgb(54, 224, 118));
    for i in 0..16 {
        let x = 14.0 + i as f32 * 15.5;
        a.spruce(x, 126.0, 34.0 + noise(i, 31) * 26.0, [rgb(10, 52, 32), rgb(14, 64, 40)][i as usize % 2], false);
    }
    // Lamps and their light.
    for (x, lean) in [(28.0, 0.5), (232.0, -0.5)] {
        let sway = (t * 0.7 + x).sin() * 0.08;
        a.poly(&[(x - 4.0, 34.0), (x + 4.0, 34.0), (x + (lean + sway) * 130.0 + 26.0, 140.0), (x + (lean + sway) * 130.0 - 26.0, 140.0)], neon.gamma_multiply(0.09));
        a.line(&[(x, 134.0), (x, 34.0)], 2.6, rgb(40, 84, 64));
        a.rect(x - 11.0, 26.0, 22.0, 9.0, 2.0, rgb(24, 58, 42));
        for i in 0..4 {
            a.dot(x - 7.5 + i as f32 * 5.0, 30.5, 1.9, rgb(232, 255, 236));
        }
    }
    a.ground(rgb(18, 92, 52));
    a.oval(130.0, 149.0, 112.0, 10.0, 0.0, rgb(24, 112, 62));
    let (cx, cy, r) = (124.0, 97.0, 39.0);
    let base = cy + r;
    // The road is flat, except where it is not.
    a.line(&[(16.0, base + 4.0), (204.0, base + 4.0)], 7.0, rgb(52, 60, 62));
    a.line(&[(16.0, base + 1.0), (204.0, base + 1.0)], 1.4, lime);
    a.arc(cx, cy, r + 4.0, 0.0, TAU, 7.0, rgb(52, 60, 62));
    a.arc(cx, cy, r + 1.0, 0.0, TAU, 1.4, neon);
    for i in 0..18 {
        if (i + (t * 9.0) as i32) % 6 == 0 {
            let g = i as f32 / 18.0 * TAU;
            a.dot(cx + g.cos() * (r + 4.0), cy + g.sin() * (r + 4.0), 2.0, lime);
        }
    }
    // Arrows that push.
    for i in 0..4 {
        let on = ((t * 6.0) as i32 + 4 - i) % 4 == 0;
        let x = 30.0 + i as f32 * 11.0;
        let c = if on { lime } else { rgb(70, 116, 66) };
        for s in [-1.0, 1.0] {
            a.poly(&[(x, base + 4.0 + s * 3.0), (x + 3.0, base + 4.0 + s * 3.0), (x + 7.0, base + 4.0), (x + 4.0, base + 4.0)], c);
        }
    }
    // The finish.
    a.line(&[(216.0, base + 10.0), (216.0, 88.0)], 3.0, rgb(150, 160, 170));
    a.line(&[(248.0, base + 10.0), (248.0, 88.0)], 3.0, rgb(150, 160, 170));
    checkers(&a.sub(232.0, 88.0, 1.0, 0.0, false), 18.0);
    a.rect(84.0, 8.0, 80.0, 26.0, 5.0, rgb(6, 30, 18));
    a.rect(84.0, 8.0, 80.0, 2.0, 1.0, neon);
    let time = t % 47.0;
    a.text(124.0, 21.5, 15.0, &format!("0:{:02}.{:03}", time as u32, (time.fract() * 1000.0) as u32), lime);
    // Straight, around, straight and into the air.
    let u = (t * 0.34).fract();
    let (x, y, turn) = if u < 0.28 {
        (lerp(18.0..=cx, u / 0.28), base, 0.0)
    } else if u < 0.66 {
        let k = (u - 0.28) / 0.38;
        // Slower at the top, as it should be.
        let g = k * TAU - (k * TAU).sin() * 0.16;
        (cx + g.sin() * r, cy + g.cos() * r, -g)
    } else {
        let k = (u - 0.66) / 0.34;
        let up = ((k - 0.45) / 0.55).max(0.0);
        (lerp(cx..=240.0, k), base - (up * PI).sin() * 20.0, -(up * PI).cos() * 0.35 * f32::from(up > 0.0))
    };
    let body = [neon, rgb(255, 92, 62), rgb(90, 190, 255), rgb(255, 210, 60)][hits as usize % 4];
    if u < 0.26 || u > 0.68 {
        for i in 0..5 {
            let (from, to) = ((x - 16.0 - i as f32 * 5.0).max(4.0), (x - 26.0 - i as f32 * 8.0).max(2.0));
            a.line(&[(from, y - 3.0 - i as f32 * 2.4), (to, y - 3.0 - i as f32 * 2.4)], 1.0, lime.gamma_multiply(0.6 - i as f32 * 0.1));
        }
    }
    a.car(x, y, 31.0, turn, body, 1.0);
    if u > 0.86 {
        a.burst(232.0, 70.0, 26.0, ((u - 0.86) / 0.14).min(0.98), lime);
    }
    a.confetti(200.0, 40.0, 54.0, 90.0, 16, t, &[lime, neon, WHITE, rgb(255, 210, 60)]);
}

/// A bucket of the party. Paint goes in between its back and its front.
fn bucket(a: &Art, x: f32, y: f32, label: Color32, front: bool) {
    let b = a.sub(x, y, 1.82, 0.0, false);
    let steel = rgb(206, 212, 232);
    if !front {
        b.oval(0.0, -13.0, 12.6, 3.0, 0.0, light(steel, 0.35));
        b.oval(0.0, -13.0, 11.4, 2.3, 0.0, dark(steel, 0.55));
        return;
    }
    b.oval(0.0, 10.0, 9.8, 1.9, 0.0, dark(steel, 0.10));
    b.poly(&[(-12.0, -12.4), (12.0, -12.4), (9.8, 10.4), (-9.8, 10.4)], steel);
    b.poly(&[(5.0, -12.4), (12.0, -12.4), (9.8, 10.4), (4.2, 10.4)], dark(steel, 0.14));
    b.poly(&[(-11.5, -7.0), (11.5, -7.0), (10.4, 4.6), (-10.4, 4.6)], label);
    b.poly(&[(4.8, -7.0), (11.5, -7.0), (10.4, 4.6), (4.4, 4.6)], dark(label, 0.14));
    b.rect(-12.8, -13.6, 25.6, 2.6, 1.3, light(steel, 0.35));
}

/// An arc of paint from one bucket to the other, and its host in the middle.
fn paint(a: &Art, t: f32, hits: u32) {
    // Evening light in two colors.
    a.glow(64.0, 74.0, 78.0, PAINT[0].gamma_multiply(0.30));
    a.glow(196.0, 74.0, 78.0, PAINT[4].gamma_multiply(0.30));
    a.sky(14.0, 4.0, 232.0, 50.0, 22, t);
    for (i, (x, w, h)) in [(22.0, 26.0, 40.0), (50.0, 20.0, 58.0), (72.0, 30.0, 34.0), (160.0, 28.0, 38.0), (190.0, 20.0, 62.0), (212.0, 28.0, 44.0)].into_iter().enumerate() {
        a.rect(x, 142.0 - h, w, h, 2.5, rgb(44, 36, 88));
        for n in 0..((h / 11.0) as u32) {
            for m in 0..2 {
                let lit = noise(i as u32 * 31 + n * 7 + m, 5) > 0.45;
                a.rect(x + 5.0 + m as f32 * (w - 15.0), 147.0 - h + n as f32 * 11.0, 5.0, 5.0, 1.2, if lit { rgb(255, 220, 150) } else { rgb(62, 52, 112) });
            }
        }
    }
    // Six bands, one inside the other, each a little lighter on its upper side.
    let (cx, cy, width) = (130.0, 107.0, 6.6);
    let middle = 80.0 - 2.5 * width;
    for (s, c) in [(-1.0, PAINT[0]), (1.0, PAINT[4])] {
        bucket(a, cx + s * middle, 131.0, c, false);
    }
    let wobble = (t * 1.4).sin() * 0.8;
    for (i, c) in PAINT.into_iter().enumerate() {
        let r = 80.0 - i as f32 * width + wobble * (1.0 - i as f32 / 6.0);
        a.arc(cx, cy, r, PI, TAU, width + 0.6, c);
        a.arc(cx, cy, r + width * 0.24, PI + 0.05, TAU - 0.05, 1.3, light(c, 0.38));
    }
    // Light that runs along with the paint.
    for i in 0..12u32 {
        let band = i % 6;
        let u = (t * (0.16 + 0.02 * band as f32) + noise(i, 41)).fract();
        let g = PI + 0.14 + u * (PI - 0.42);
        let r = 80.0 - band as f32 * width + wobble * (1.0 - band as f32 / 6.0);
        a.arc(cx, cy, r, g, g + 0.13, 2.2, WHITE.gamma_multiply(0.55 * (u * PI).sin()));
    }
    a.ground(rgb(58, 46, 112));
    // The newest splashes are on top, and all of them lie flat on the floor.
    for k in (0..9u32).rev() {
        let i = hits.wrapping_add(1000).wrapping_sub(k);
        let (x, c) = (lerp(30.0..=230.0, noise(i, 21)), PAINT[i as usize % 6]);
        let (y, r) = (lerp(144.0..=151.0, noise(i, 22)), 7.0 + noise(i, 23) * 7.0);
        a.oval(x, y, r, r * 0.26, 0.0, c);
        a.oval(x - r * 0.25, y - r * 0.06, r * 0.42, r * 0.07, 0.0, light(c, 0.45));
        for s in [-1.0, 1.0] {
            a.oval(x + s * (r + 3.0), y + s * 0.8, 1.6, 0.8, 0.0, c);
        }
    }
    for (s, c) in [(-1.0, PAINT[0]), (1.0, PAINT[4])] {
        bucket(a, cx + s * middle, 131.0, c, true);
    }
    // Some drops jump out where the paint arrives.
    for (i, c) in PAINT.into_iter().enumerate() {
        for n in 0..2 {
            let u = (t * 1.1 + noise(i as u32 * 5 + n, 61)).fract();
            let out = (noise(i as u32 * 9 + n, 62) - 0.5) * 66.0;
            a.dot(cx + middle + out * u, 106.0 - (u * PI).sin() * 15.0 + u * 8.0, 1.8 * (1.0 - u * 0.5), c);
        }
    }
    // The host jumps with every press and wears the last color.
    let hop = (t * 2.6).sin().abs() * 7.0;
    a.oval(cx, 146.0, 13.0 - hop * 0.5, 2.6, 0.0, rgb(40, 32, 84));
    let last = PAINT[hits as usize % 6];
    let host = a.sub(cx, 133.0 - hop, 1.45, (t * 1.3).sin() * 0.10, false);
    host.line(&[(6.4, 2.0), (10.5, -4.0)], 1.8, dark(last, 0.10));
    host.line(&[(9.2, 0.0), (13.2, -12.0)], 1.3, rgb(214, 170, 116));
    host.line(&[(13.0, -11.5), (14.0, -14.5)], 3.0, PAINT[(hits as usize + 1) % 6]);
    host.line(&[(-6.4, 3.0), (-10.0, 6.0)], 1.8, dark(last, 0.10));
    paint_drop(&host, last, ((t * 0.8).sin() * 0.4, -0.2), t);
}

/// Two round friends, one rope and a lot of nothing below.
fn rope(a: &Art, t: f32, hits: u32) {
    for (x, y, w) in [(50.0, 34.0, 44.0), (196.0, 26.0, 54.0), (128.0, 54.0, 34.0)] {
        a.cloud(x + (t * 0.2 + y).sin() * 6.0, y, w, rgb(120, 150, 210).gamma_multiply(0.45));
    }
    // What nobody wants to fall into.
    a.rect(14.0, 146.0, 232.0, 14.0, 7.0, rgb(214, 66, 36));
    a.waves(18.0, 146.0, 224.0, 2.0, t * 1.4, 4.0, rgb(255, 150, 54));
    for i in 0..5 {
        let u = (t * 0.6 + noise(i, 27)).fract();
        a.dot(40.0 + i as f32 * 46.0, 146.0 - (u * PI).sin() * 16.0, 2.8 * (1.0 - u * 0.5), rgb(255, 190, 80));
    }
    let rock = |x: f32, y: f32, w: f32| {
        a.poly(&[(x - w * 0.42, y + 4.0), (x + w * 0.42, y + 4.0), (x + w * 0.12, y + w * 0.55), (x - w * 0.16, y + w * 0.5)], rgb(84, 74, 104));
        a.rect(x - w / 2.0, y, w, 8.0, 4.0, rgb(98, 190, 110));
    };
    rock(44.0, 92.0, 56.0);
    rock(218.0, 84.0, 58.0);
    // The hammer that turns above the gap.
    let g = t * 1.5;
    let h = a.sub(178.0, 112.0, 1.0, g, false);
    h.line(&[(0.0, 0.0), (0.0, -20.0)], 3.0, rgb(150, 158, 180));
    h.rect(-8.0, -28.0, 16.0, 10.0, 2.0, rgb(236, 70, 88));
    a.dot(178.0, 112.0, 4.0, rgb(92, 100, 124));
    // The finish on the other side.
    a.line(&[(238.0, 84.0), (238.0, 46.0)], 2.0, rgb(206, 212, 224));
    checkers(&a.sub(226.0, 54.0 + (t * 4.0).sin() * 0.6, 1.0, 0.0, false), 12.0);
    // One stands and pulls, the other one swings.
    let (orange, blue) = (rgb(255, 150, 54), rgb(72, 190, 236));
    let swap = hits % 2 == 1;
    let (one, two) = if swap { (blue, orange) } else { (orange, blue) };
    let phi = (t * 1.9).sin() * 1.05;
    let long = 58.0 + 7.0 * phi.cos();
    let from = (58.0, 81.0);
    let to = (from.0 + 16.0 + phi.sin() * long, 74.0 + phi.cos() * long * 0.82);
    let cord: Vec<(f32, f32)> = (0..=10)
        .map(|i| i as f32 / 10.0)
        .map(|k| (lerp(from.0..=to.0, k) + (1.0 - (k - 0.5).abs() * 2.0) * phi.cos() * 5.0, lerp(from.1..=to.1, k)))
        .collect();
    a.line(&cord, 2.6, rgb(250, 230, 180));
    for i in (0..10).step_by(2) {
        a.line(&[cord[i], cord[i + 1]], 1.0, rgb(196, 142, 84));
    }
    buddy(&a.sub(from.0 - 6.0, from.1 + (t * 12.0).sin() * 0.5, 1.05, -0.12, false), one, (0.5, 0.2));
    buddy(&a.sub(to.0, to.1, 1.05, -phi * 0.8, false), two, (0.1, -0.5));
    let shout = ["Pull!", "Swing!", "Not yet!", "Now!"][(t * 0.6) as usize % 4];
    a.text(86.0, 54.0, 12.0, shout, WHITE);
}

/// Everything here is soft.
fn dream(a: &Art, t: f32, hits: u32) {
    let lilac = rgb(150, 116, 190);
    a.crescent(48.0, 38.0, 20.0, 0.5, rgb(255, 228, 150));
    for i in 0..9 {
        let on = 0.6 + 0.4 * (t * 1.4 + i as f32 * 1.9).sin();
        a.star(20.0 + noise(i, 33) * 220.0, 10.0 + noise(i, 34) * 56.0, 2.0 + 2.4 * noise(i, 35), t * 0.3 + i as f32, rgb(255, 226, 130).gamma_multiply(on));
    }
    // A rainbow from cloud to cloud.
    for (i, c) in [rgb(255, 120, 150), rgb(255, 190, 110), rgb(250, 236, 140), rgb(140, 220, 170), rgb(130, 180, 250)].into_iter().enumerate() {
        a.arc(150.0, 128.0, 74.0 - i as f32 * 5.0, PI, TAU, 5.2, c.gamma_multiply(0.75));
    }
    a.ground(rgb(120, 84, 156));
    for (x, y, w, c) in [(72.0, 134.0, 70.0, light(lilac, 0.45)), (226.0, 132.0, 58.0, light(lilac, 0.45)), (34.0, 146.0, 60.0, light(lilac, 0.62)), (196.0, 150.0, 66.0, light(lilac, 0.62))] {
        a.cloud(x + (t * 0.5 + x).sin() * 3.0, y, w, c);
    }
    // The bed flies, of course.
    let b = a.sub(134.0, 104.0 + (t * 1.2).sin() * 5.0, 1.0, (t * 0.9).sin() * 0.05, false);
    b.rect(-46.0, -30.0, 6.0, 46.0, 3.0, rgb(196, 122, 84));
    b.rect(38.0, -16.0, 6.0, 32.0, 3.0, rgb(196, 122, 84));
    b.rect(-42.0, 0.0, 84.0, 12.0, 4.0, rgb(214, 142, 100));
    b.rect(-40.0, -9.0, 80.0, 12.0, 5.0, WHITE);
    b.rect(-38.0, -18.0, 24.0, 12.0, 6.0, rgb(255, 236, 246));
    // Somebody breathes under the blanket.
    let breath = (t * 1.6).sin() * 1.8;
    b.poly(&[(-14.0, 2.0), (-10.0, -14.0 - breath), (4.0, -20.0 - breath), (22.0, -14.0 - breath * 0.6), (40.0, -8.0), (40.0, 4.0)], rgb(255, 136, 184));
    for (x, y) in [(-2.0, -12.0), (10.0, -6.0), (20.0, -10.0), (30.0, -2.0), (0.0, -2.0)] {
        b.star(x, y - breath * 0.6, 3.0, 0.2, rgb(255, 214, 232));
    }
    b.dot(-22.0, -17.0, 9.0, rgb(250, 214, 184));
    b.arc(-20.0, -16.4, 2.0, 0.3, PI - 0.3, 1.0, rgb(120, 76, 80));
    b.poly(&[(-31.0, -20.0), (-15.0, -24.0), (-34.0, -36.0)], rgb(110, 150, 240));
    b.dot(-34.0, -36.0, 2.6, WHITE);
    for i in 0..3 {
        let u = (t * 0.3 + i as f32 * 0.33).fract();
        b.text(-12.0 + u * 20.0, -30.0 - u * 30.0, 7.0 + u * 7.0, "Z", WHITE.gamma_multiply(1.0 - u));
    }
    for (i, g) in [0.0, 2.1, 4.2].into_iter().enumerate() {
        let g = g + t * 0.5;
        icon(&a.sub(134.0 + g.cos() * 92.0, 86.0 + g.sin() * 22.0, 0.85, (t + i as f32).sin() * 0.2, false), Theme::PinkDream, 1 + i as u32 % 2, t);
    }
    // One star per press falls.
    let u = (t * 0.7 + hits as f32 * 0.31).fract();
    a.star(220.0 - u * 60.0, 14.0 + u * 44.0, 5.0 * (1.0 - u) + 1.0, u * 6.0, rgb(255, 236, 150));
}

/// The first level of a game that does not exist.
fn level(a: &Art, t: f32, hits: u32) {
    a.cloud(56.0, 32.0, 44.0, WHITE.gamma_multiply(0.75));
    a.cloud(196.0, 22.0, 36.0, WHITE.gamma_multiply(0.6));
    a.hill(66.0, 56.0, 46.0, rgb(38, 96, 92));
    a.hill(196.0, 62.0, 62.0, rgb(32, 82, 86));
    // Blocks of ground with a gap that is just wide enough.
    for (x, w) in [(12.0, 98.0), (142.0, 108.0)] {
        a.rect(x, 132.0, w, 26.0, 3.0, rgb(150, 92, 58));
        for i in 0..(w / 13.0) as u32 {
            a.rect(x + 3.0 + i as f32 * 13.0, 144.0, 9.0, 4.0, 1.0, rgb(124, 72, 46));
            a.rect(x + 7.0 + i as f32 * 12.6, 151.0, 7.0, 4.0, 1.0, rgb(124, 72, 46));
        }
        a.rect(x, 130.0, w, 7.0, 3.0, rgb(92, 196, 92));
    }
    let hover = (t * 1.2).sin() * 8.0;
    a.rect(64.0, 86.0, 46.0, 8.0, 3.0, rgb(236, 158, 74));
    a.rect(64.0, 86.0, 46.0, 2.6, 1.3, rgb(255, 206, 130));
    a.rect(166.0, 76.0 + hover, 40.0, 8.0, 3.0, rgb(110, 124, 226));
    a.rect(166.0, 76.0 + hover, 40.0, 2.6, 1.3, rgb(176, 188, 255));
    // The coins of a run: they are gone for a moment, then back.
    let u = (t * 0.28).fract();
    let x = lerp(20.0..=236.0, u);
    for i in 0..7 {
        let k = i as f32 / 6.0;
        let cx = 94.0 + k * 66.0;
        if x < cx - 4.0 || x > cx + 66.0 {
            coin(&a.sub(cx, 100.0 - (k * PI).sin() * 34.0, 0.52, 0.0, false), rgb(255, 204, 48), t + k);
        }
    }
    for i in 0..3 {
        coin(&a.sub(76.0 + i as f32 * 11.0, 76.0, 0.46, 0.0, false), rgb(255, 204, 48), t * 1.1 + i as f32);
    }
    // Spikes, a spring and the flag at the end.
    for i in 0..3 {
        a.poly(&[(178.0 + i as f32 * 7.0, 130.5), (185.0 + i as f32 * 7.0, 130.5), (181.5 + i as f32 * 7.0, 121.0)], rgb(196, 204, 220));
    }
    let spring = if (0.30..0.38).contains(&u) { 0.7 } else { 0.0 };
    icon(&a.sub(98.0, 122.0 + spring * 4.0, 0.8, 0.0, false), Theme::JumpAndRun, 1, t);
    a.line(&[(238.0, 131.0), (238.0, 78.0)], 2.2, rgb(226, 232, 242));
    let wave = (t * 4.0).sin() * 1.6;
    a.poly(&[(238.0, 80.0), (220.0, 87.0 + wave), (238.0, 95.0)], if hits % 2 == 1 { rgb(92, 214, 110) } else { rgb(255, 72, 58) });
    // Run, bounce over the gap, hop over the spikes.
    let (y, jump, spin) = match u {
        u if (0.36..0.64).contains(&u) => (119.0 - ((u - 0.36) / 0.28 * PI).sin() * 54.0, true, (u - 0.36) / 0.28 * TAU),
        u if (0.70..0.88).contains(&u) => (119.0 - ((u - 0.70) / 0.18 * PI).sin() * 26.0, true, 0.0),
        _ => (119.0, false, 0.0),
    };
    runner(&a.sub(x, y, 1.0, spin, false), t * 16.0, jump);
    a.text(34.0, 12.0, 10.0, &format!("COINS {:03}", hits % 1000), WHITE);
}

/// A clearing with a stone in the middle.
fn forest(a: &Art, t: f32, hits: u32) {
    for i in 0..9 {
        let x = 16.0 + i as f32 * 28.5;
        a.rect(x - 5.0, 20.0, 10.0, 122.0, 2.0, rgb(24, 46, 38));
        a.dot(x, 22.0 + noise(i, 36) * 12.0, 22.0, rgb(20, 62, 46));
    }
    // Light falls through the leaves.
    let glow = 0.13 + 0.03 * (t * 0.9).sin();
    a.poly(&[(118.0, 6.0), (150.0, 6.0), (178.0, 146.0), (92.0, 146.0)], rgb(255, 244, 180).gamma_multiply(glow));
    a.ground(rgb(52, 118, 70));
    for (i, (x, h)) in [(24.0, 92.0), (238.0, 100.0)].into_iter().enumerate() {
        a.rect(x - 9.0, 146.0 - h, 18.0, h, 3.0, rgb(86, 62, 44));
        a.dot(x + 1.0, 142.0 - h, 26.0, [rgb(34, 98, 62), rgb(38, 108, 68)][i]);
        a.dot(x - 12.0, 152.0 - h, 18.0, rgb(44, 120, 74));
    }
    // The sword waits. It moves a little when somebody tries.
    let pull = if hits % 2 == 1 { 3.0 + (t * 30.0).sin() * 0.7 } else { 0.0 };
    a.glow(135.0, 84.0, 44.0, rgb(255, 240, 180));
    // It points down, so the handle is on top.
    sword(&a.sub(135.0, 90.0 - pull, 1.7, PI, false));
    a.poly(&[(102.0, 148.0), (110.0, 118.0), (126.0, 110.0), (148.0, 111.0), (162.0, 122.0), (168.0, 148.0)], rgb(128, 136, 142));
    a.poly(&[(102.0, 148.0), (110.0, 118.0), (126.0, 110.0), (130.0, 148.0)], rgb(150, 160, 164));
    for (x, y, r) in [(112.0, 126.0, 7.0), (156.0, 142.0, 8.0), (124.0, 146.0, 6.0)] {
        a.oval(x, y, r, r * 0.5, 0.2, rgb(88, 150, 86));
    }
    a.line(&[(140.0, 116.0), (146.0, 128.0), (142.0, 138.0)], 1.0, rgb(92, 100, 108));
    // Jars, or what is left of them.
    for (i, x) in [48.0, 68.0, 86.0].into_iter().enumerate() {
        if hits % 4 > i as u32 {
            for j in 0..5 {
                let g = PI + j as f32 * 0.7 + 0.2;
                a.poly(&[(x + g.cos() * 9.0, 150.0 + g.sin() * 5.0), (x + g.cos() * 9.0 + 4.0, 149.0 + g.sin() * 5.0), (x + g.cos() * 9.0 + 1.0, 145.0 + g.sin() * 5.0)], rgb(206, 126, 76));
            }
        } else {
            a.oval(x, 143.0, 8.0, 9.0, 0.0, rgb(196, 112, 66));
            a.rect(x - 4.4, 130.0, 8.8, 6.0, 1.6, rgb(214, 132, 82));
            a.line(&[(x - 7.4, 141.0), (x + 7.4, 141.0)], 1.8, rgb(250, 214, 150));
        }
    }
    // Somebody lives here.
    let u = there_and_back(t * 0.06);
    hedgehog(&a.sub(lerp(184.0..=220.0, u), 144.0, 1.0, 0.0, (t * 0.06).fract() > 0.5), t);
    for i in 0..4 {
        let g = t * (0.7 + i as f32 * 0.13) + i as f32 * 1.7;
        let (x, y) = (135.0 + g.cos() * (40.0 + i as f32 * 14.0), 70.0 + (g * 1.6).sin() * 26.0);
        a.glow(x, y, 9.0, rgb(180, 240, 255));
        a.dot(x, y, 1.9, rgb(226, 250, 255));
    }
}

/// A canal, a gondola and a moon made of paper. Every press pulls it a little higher.
fn carnival(a: &Art, t: f32, hits: u32) {
    a.sky(12.0, 4.0, 236.0, 50.0, 22, t);
    // Palaces on the other side.
    for (i, (x, w, h)) in [(14.0, 40.0, 58.0), (55.0, 34.0, 46.0), (90.0, 40.0, 64.0), (131.0, 36.0, 50.0), (168.0, 40.0, 60.0), (209.0, 38.0, 48.0)].into_iter().enumerate() {
        let wall = [rgb(196, 96, 84), rgb(226, 166, 96), rgb(150, 98, 146)][i % 3];
        a.rect(x, 126.0 - h, w, h, 1.0, wall);
        a.rect(x - 1.5, 124.0 - h, w + 3.0, 4.0, 1.0, light(wall, 0.35));
        for r in 0..2 {
            for c in 0..3 {
                let (wx, wy) = (x + w * (0.12 + 0.29 * c as f32), 134.0 - h + r as f32 * 20.0);
                let on = noise((i * 9 + r * 3 + c) as u32, 77) > 0.35;
                a.rect(wx, wy, w * 0.17, 11.0, w * 0.085, if on { rgb(255, 214, 124) } else { dark(wall, 0.5) });
            }
        }
    }
    let water = rgb(42, 62, 112);
    a.rect(8.0, 122.0, 244.0, 36.0, 12.0, water);
    for i in 0..4 {
        a.waves(16.0, 128.0 + i as f32 * 7.0, 228.0, 1.0, t * 1.2 + i as f32 * 1.6, 1.0, rgb(255, 196, 120).gamma_multiply(0.35));
    }
    // The bridge with four dancers who hold the ropes.
    let stone = rgb(214, 196, 178);
    let arch = |x: f32| 116.0 - (((x - 24.0) / 212.0) * PI).sin() * 16.0;
    let xs: Vec<f32> = (0..=20).map(|i| 24.0 + i as f32 * 10.6).collect();
    for w in xs.windows(2) {
        a.poly(&[(w[0], arch(w[0])), (w[1] + 0.3, arch(w[1])), (w[1] + 0.3, arch(w[1]) + 9.0), (w[0], arch(w[0]) + 9.0)], stone);
    }
    let up = 6.0 * (hits % 40) as f32 / 40.0;
    let (mx, my, r) = (130.0 + (t * 0.5).sin() * 3.0, 42.0 - up, 27.0);
    let places = [52.0, 98.0, 162.0, 208.0];
    for (i, x) in places.into_iter().enumerate() {
        let side = [-0.8, -0.35, 0.35, 0.8][i];
        a.line(&[(mx + side * r, my + (1.0f32 - side * side).sqrt() * r), (x + if i < 2 { 7.0 } else { -7.0 }, arch(x) - 24.0)], 0.9, rgb(236, 214, 190));
    }
    let paper = rgb(255, 232, 178);
    a.glow(mx, my, r * 1.8, rgb(255, 196, 110));
    a.dot(mx, my, r, paper);
    for k in [0.92, 0.55, 0.12] {
        a.p.add(Shape::ellipse_stroke(a.at(mx, my), vec2(r * k, r) * a.scale, Stroke::new(1.0 * a.scale, rgb(222, 178, 116))));
    }
    a.rect(mx - 6.0, my - r - 3.0, 12.0, 4.0, 1.0, rgb(196, 96, 84));
    // A patch, because somebody tied the knot wrong.
    a.turned(mx + 10.0, my + 6.0, 5.0, 0.3, &[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)], rgb(255, 196, 150));
    for (i, x) in places.into_iter().enumerate() {
        let hop = (t * 3.2 + i as f32 * 1.6).sin().abs() * 2.4;
        let c = [rgb(255, 142, 60), rgb(92, 190, 180), rgb(236, 92, 150), rgb(250, 204, 90)][i];
        let b = a.sub(x, arch(x) - hop, 0.95, (t * 1.6 + i as f32).sin() * 0.06, i > 1);
        b.poly(&[(-8.0, 0.0), (8.0, 0.0), (4.0, -18.0), (-4.0, -18.0)], c);
        b.line(&[(3.0, -16.0), (8.0, -25.0)], 2.2, c);
        b.line(&[(-3.0, -16.0), (6.0, -21.0)], 2.2, dark(c, 0.15));
        b.dot(0.0, -22.6, 5.6, rgb(236, 196, 164));
        ball_mask(&b.sub(0.0, -23.4, 0.55, 0.0, false), dark(c, 0.35));
    }
    // The gondola says that it has right of way.
    let u = there_and_back(t * 0.04);
    let g = a.sub(lerp(66.0..=194.0, u), 142.0 + (t * 1.3).sin(), 1.0, (t * 1.3).cos() * 0.03, (t * 0.04).fract() > 0.5);
    let black = rgb(24, 20, 32);
    g.poly(&[(-42.0, -8.0), (-26.0, 0.0), (26.0, 0.0), (42.0, -12.0), (30.0, 7.0), (-30.0, 7.0)], black);
    g.line(&[(40.0, -10.0), (43.0, -20.0), (47.0, -20.0)], 2.2, GOLD);
    g.line(&[(-26.0, 0.0), (26.0, 0.0)], 1.4, rgb(196, 54, 62));
    for (x, c) in [(4.0, rgb(150, 98, 196)), (15.0, rgb(226, 74, 86))] {
        g.rect(x - 4.4, -12.0, 8.8, 12.0, 3.0, c);
        g.dot(x, -16.0, 4.4, rgb(236, 196, 164));
        ball_mask(&g.sub(x, -16.6, 0.44, 0.0, false), dark(c, 0.4));
    }
    let push = (t * 1.6).sin() * 4.0;
    g.line(&[(-20.0, 0.0), (-20.0, -12.0)], 3.4, black);
    g.rect(-24.0, -23.0, 8.0, 13.0, 2.0, WHITE);
    for i in 0..3 {
        g.rect(-24.0, -21.0 + i as f32 * 4.0, 8.0, 1.6, 0.0, rgb(196, 54, 62));
    }
    g.dot(-20.0, -27.0, 4.0, rgb(236, 196, 164));
    g.rect(-26.0, -31.6, 12.0, 2.2, 1.0, rgb(240, 214, 150));
    g.rect(-23.4, -34.0, 6.8, 3.4, 1.0, rgb(240, 214, 150));
    g.line(&[(-10.0 + push, -30.0), (-30.0 - push, 12.0)], 1.8, WOOD);
    g.line(&[(-18.0, -20.0), (-14.0 + push * 0.6, -21.0)], 2.2, WHITE);
    a.confetti(60.0, 60.0, 140.0, 70.0, 20, t, &[rgb(255, 142, 60), rgb(92, 190, 180), rgb(236, 92, 150), rgb(250, 204, 90)]);
}

/// Something is in there. It has antennas.
fn meadow(a: &Art, t: f32, hits: u32) {
    a.dot(44.0, 36.0, 14.0, rgb(255, 222, 110));
    a.cloud(118.0, 30.0, 42.0, WHITE.gamma_multiply(0.65));
    a.cloud(208.0, 44.0, 52.0, WHITE.gamma_multiply(0.5));
    a.hill(70.0, 62.0, 56.0, rgb(52, 124, 92));
    a.hill(192.0, 60.0, 46.0, rgb(44, 108, 86));
    a.house(214.0, 114.0, 26.0, 16.0, rgb(244, 232, 210), rgb(212, 70, 62), true);
    a.line(&[(206.0, 118.0), (180.0, 128.0), (150.0, 134.0), (132.0, 150.0)], 7.0, rgb(214, 182, 126));
    a.ground(rgb(78, 160, 88));
    // The creature looks out from time to time, and always after a press.
    let peek = if hits % 2 == 1 { 1.0 } else { (t * 0.9).sin().max(0.0) };
    let b = a.sub(92.0, 137.0 - peek * 21.0, 1.75, (t * 3.0).sin() * 0.05, false);
    let fur = rgb(255, 170, 74);
    for s in [-1.0, 1.0] {
        b.line(&[(s * 3.0, -6.0), (s * 5.0, -13.0), (s * 9.0, -14.0 + (t * 4.0 + s).sin())], 1.1, dark(fur, 0.3));
        b.dot(s * 9.0, -14.0 + (t * 4.0 + s).sin(), 2.1, rgb(110, 226, 220));
    }
    b.oval(0.0, 2.0, 9.0, 8.6, 0.0, fur);
    b.oval(0.0, 5.6, 5.4, 4.6, 0.0, light(fur, 0.55));
    for s in [-1.0, 1.0] {
        b.eye(s * 3.6, -0.4, 2.5, (0.25 * (t * 0.7).sin(), 0.1));
        b.dot(s * 6.6, 3.2, 1.2, rgb(255, 122, 104));
    }
    b.oval(0.0, 3.2, 1.0, 0.7, 0.0, dark(fur, 0.6));
    let shake = if peek > 0.05 { (t * 14.0).sin() * 2.4 } else { 0.0 };
    let blade = |x: f32, base: f32, h: f32, lean: f32, c: Color32| {
        a.poly(&[(x - 3.4, base), (x + 3.4, base), (x + 1.4 + lean * 0.5, base - h * 0.6), (x + lean, base - h)], c);
    };
    for i in 0..26u32 {
        let x = 38.0 + i as f32 * 4.4;
        let near = (1.0 - (x - 92.0).abs() / 34.0).max(0.0);
        let lean = (t * 1.3 + i as f32 * 0.6).sin() * 3.0 + shake * near;
        blade(x, 154.0, 26.0 + noise(i, 37) * 16.0, lean, [rgb(40, 132, 74), rgb(58, 158, 84), rgb(86, 186, 98)][i as usize % 3]);
    }
    // The equipment: a net, a lunch box and a lot of optimism.
    let n = a.sub(192.0, 136.0, 1.0, 0.35 + (t * 1.1).sin() * 0.05, false);
    n.line(&[(0.0, 18.0), (0.0, -20.0)], 2.4, WOOD);
    n.poly(&[(-11.0, -30.0), (11.0, -30.0), (7.0, -8.0), (0.0, -3.0), (-7.0, -8.0)], WHITE.gamma_multiply(0.35));
    for i in 0..4 {
        n.line(&[(-9.0 + i as f32 * 6.0, -30.0), (-4.6 + i as f32 * 3.0, -7.0)], 0.6, WHITE.gamma_multiply(0.7));
        n.line(&[(-10.0 + i as f32, -25.0 + i as f32 * 5.6), (10.0 - i as f32, -25.0 + i as f32 * 5.6)], 0.6, WHITE.gamma_multiply(0.7));
    }
    n.arc_oval_at(0.0, -30.0, 11.0, 3.6, 2.0, rgb(226, 62, 56));
    a.rect(212.0, 138.0, 24.0, 15.0, 3.0, rgb(62, 120, 214));
    a.rect(212.0, 143.0, 24.0, 2.0, 0.0, rgb(255, 214, 58));
    a.arc(224.0, 138.0, 5.0, PI, TAU, 2.0, rgb(40, 84, 160));
    beetle(&a.sub(160.0 + (t * 0.4).sin() * 10.0, 144.0, 0.62, (t * 0.4).cos() * 1.2, false));
    for i in 0..3 {
        let g = t * (0.8 + i as f32 * 0.2) + i as f32 * 2.0;
        let (x, y) = (136.0 + g.cos() * 74.0, 84.0 + (g * 2.1).sin() * 16.0);
        let flap = (t * 12.0 + i as f32).sin() * 0.5 + 0.7;
        for s in [-1.0, 1.0] {
            a.oval(x + s * 3.0 * flap, y, 3.0 * flap, 4.0, s * 0.4, [rgb(255, 214, 58), rgb(255, 150, 190), WHITE][i]);
        }
        a.line(&[(x, y - 3.0), (x, y + 3.0)], 1.0, BLACK);
    }
}

/// Space, as found in the box under the bed.
fn bricks(a: &Art, t: f32, hits: u32) {
    a.sky(10.0, 4.0, 240.0, 130.0, 46, t);
    // A planet with corners. Each press adds a brick, and at the end it starts again.
    let (cx, cy) = (70.0, 58.0);
    let rows: [i32; 8] = [3, 5, 6, 7, 7, 6, 5, 3];
    let all: i32 = rows.iter().sum();
    let built = (hits as i32 / 2 + 24) % (all + 6);
    let mut n = 0;
    for (r, w) in rows.into_iter().enumerate().rev() {
        for i in 0..w {
            n += 1;
            if n <= built {
                let c = [rgb(66, 140, 226), rgb(92, 186, 96), rgb(66, 140, 226), rgb(236, 240, 246), rgb(92, 186, 96)][((r * 7 + i as usize * 3) ^ (i as usize)) % 5];
                let (x, y) = (cx + (i as f32 - w as f32 / 2.0) * 11.0, cy + (r as f32 - 4.0) * 9.0);
                a.rect(x + 1.6, y - 1.8, 3.2, 2.4, 0.5, light(c, 0.2));
                a.rect(x + 6.2, y - 1.8, 3.2, 2.4, 0.5, light(c, 0.2));
                a.rect(x, y, 10.8, 8.8, 0.6, dark(c, 0.28));
                a.rect(x, y, 10.2, 8.0, 0.6, c);
            }
        }
    }
    // The plate that everything stands on.
    let plate = rgb(120, 128, 146);
    a.poly(&[(30.0, 134.0), (230.0, 134.0), (250.0, 158.0), (10.0, 158.0)], plate);
    for i in 0..3 {
        for j in 0..14 {
            let k = i as f32 / 2.0;
            let x = lerp(lerp(36.0..=18.0, k)..=lerp(224.0..=242.0, k), j as f32 / 13.0);
            a.oval(x, 138.0 + i as f32 * 8.0, 4.0, 2.0, 0.0, dark(plate, 0.25));
            a.oval(x, 137.0 + i as f32 * 8.0, 4.0, 2.0, 0.0, light(plate, 0.18));
        }
    }
    // The base with its missing door.
    let house = [rgb(236, 240, 246), rgb(255, 206, 60)];
    for r in 0..4 {
        for i in 0..5 {
            if !(i == 2 && r < 2) {
                a.brick(24.0 + i as f32 * 10.0, 146.0 - r as f32 * 10.0, 1, house[(r + i) as usize % 2]);
            }
        }
    }
    a.arc(49.0, 98.0, 7.0, PI, TAU, 2.6, rgb(190, 198, 214));
    a.line(&[(49.0, 91.0), (49.0, 80.0)], 1.4, rgb(190, 198, 214));
    a.dot(49.0, 79.0, 2.0, if (t * 2.0).fract() < 0.5 { rgb(255, 72, 62) } else { rgb(110, 34, 34) });
    // The rocket on its way to the shelf.
    let u = (t * 0.16).fract();
    let up = if u < 0.35 { 0.0 } else { ((u - 0.35) / 0.65).powi(2) };
    let shake = if (0.22..0.5).contains(&u) { (t * 40.0).sin() * 0.7 } else { 0.0 };
    let y = 116.0 - up * 62.0;
    if u > 0.22 {
        for i in 0..8 {
            let g = noise(i, 38) * TAU;
            a.dot(182.0 + g.cos() * (10.0 + up * 34.0), 146.0 + g.sin() * 4.0, 5.0 * (1.0 - up).max(0.0) + 1.0, WHITE.gamma_multiply(0.35 * (1.0 - up)));
        }
    }
    let r = a.sub(182.0 + shake, y, 0.92, 0.0, false);
    if u > 0.22 {
        for (k, c) in [(1.0, rgb(255, 120, 36)), (0.6, rgb(255, 226, 120))] {
            let l = 16.0 * k * (1.0 + 0.2 * (t * 26.0).sin());
            r.poly(&[(-7.0 * k, 21.0), (7.0 * k, 21.0), (0.0, 21.0 + l)], c);
        }
    }
    rocket_body(&r);
    for i in 0..4 {
        let g = t * 0.5 + i as f32 * 1.6;
        a.stud(222.0 + g.cos() * 15.0, 50.0 + g.sin() * 32.0, 4.6, t * 2.0 + i as f32, [rgb(255, 206, 60), rgb(200, 206, 218)][i % 2]);
    }
}

/// A desert under three moons.
fn planets(a: &Art, t: f32, hits: u32) {
    a.sky(10.0, 4.0, 240.0, 92.0, 48, t);
    icon(&a.sub(58.0, 44.0, 2.9, 0.0, false), Theme::FarPlanets, 0, t);
    a.dot(196.0, 30.0, 9.0, rgb(150, 206, 190));
    a.dot(199.0, 28.0, 2.0, rgb(110, 166, 150));
    a.dot(222.0, 54.0, 5.0, rgb(206, 170, 226));
    a.dot(126.0, 22.0, 3.4, rgb(240, 226, 190));
    // Mesas far away, and the dunes in front.
    let far = rgb(104, 62, 84);
    for (x, w, h) in [(34.0, 40.0, 26.0), (92.0, 26.0, 40.0), (228.0, 46.0, 32.0)] {
        a.poly(&[(x - w * 0.5, 130.0), (x + w * 0.5, 130.0), (x + w * 0.36, 130.0 - h), (x - w * 0.36, 130.0 - h)], far);
    }
    a.hill(78.0, 70.0, 28.0, rgb(168, 98, 84));
    a.hill(196.0, 58.0, 20.0, rgb(188, 114, 88));
    a.ground(rgb(222, 150, 104));
    for i in 0..3 {
        a.waves(40.0 + i as f32 * 20.0, 147.0 + i as f32 * 4.0, 120.0, 0.9, i as f32, 0.9, rgb(188, 114, 88));
    }
    // The space port: one dome, one tower, one toilet.
    let dome: Vec<(f32, f32)> = (0..=16).map(|i| (i as f32 / 16.0 * PI).sin_cos()).map(|(s, k)| (176.0 + k * 25.0, 146.0 - s * 23.0)).collect();
    a.poly(&dome, rgb(226, 230, 240));
    a.rect(151.0, 139.0, 50.0, 7.0, 1.0, rgb(150, 160, 184));
    a.rect(168.0, 132.0, 13.0, 14.0, 4.0, rgb(60, 80, 116));
    for i in 0..3 {
        a.dot(160.0 + i as f32 * 16.0, 129.0 - (i % 2) as f32 * 1.0, 2.2, if (t * 2.0) as usize % 3 == i { rgb(255, 214, 110) } else { rgb(110, 124, 156) });
    }
    a.line(&[(212.0, 146.0), (212.0, 100.0)], 4.0, rgb(150, 160, 184));
    a.rect(204.0, 92.0, 16.0, 10.0, 3.0, rgb(92, 190, 255));
    let turn = (t * 0.8).sin();
    a.line(&[(212.0 - turn * 9.0, 90.0), (212.0 + turn * 9.0, 84.0)], 2.2, WHITE);
    // Ships come and go. The hits decide about the color of the beam.
    for i in 0..3 {
        let u = (t * (0.10 + i as f32 * 0.03) + i as f32 * 0.37).fract();
        let (x, y) = (lerp(8.0..=250.0, u), 78.0 - i as f32 * 20.0 + (u * PI).sin() * -12.0);
        scout(&a.sub(x, y, 0.42 + i as f32 * 0.10, (u * PI).cos() * -0.2, false), t + i as f32);
    }
    // The robot is friendly and has opinions.
    let b = a.sub(110.0 + (t * 0.5).sin() * 22.0, 136.0 + (t * 6.0).sin() * 0.5, 1.0, (t * 0.5).cos() * 0.05, (t * 0.5).cos() < 0.0);
    let c = [rgb(255, 176, 70), rgb(120, 226, 160), rgb(255, 122, 150), rgb(120, 190, 255)][hits as usize % 4];
    for x in [-8.0, 0.0, 8.0] {
        b.dot(x, 10.0, 4.4, rgb(62, 68, 88));
        b.dot(x, 10.0, 1.6, rgb(150, 160, 184));
    }
    b.rect(-13.0, -4.0, 26.0, 12.0, 4.0, c);
    b.line(&[(2.0, -4.0), (4.0, -14.0)], 2.4, rgb(150, 160, 184));
    b.rect(-3.0, -22.0, 17.0, 10.0, 4.0, light(c, 0.35));
    b.dot(8.4, -17.0, 3.4, rgb(40, 50, 76));
    b.dot(9.0, -17.4, 1.3, rgb(150, 240, 255));
    b.line(&[(-10.0, -4.0), (-16.0, -12.0 + (t * 3.0).sin() * 3.0)], 1.8, rgb(150, 160, 184));
    if (t * 0.4).fract() > 0.6 {
        let text = ["beep", "boop", "bzzt", "beep?"][(t * 0.4) as usize % 4];
        a.text(110.0 + (t * 0.5).sin() * 22.0, 100.0, 10.0, text, WHITE);
    }
}

/// From the garden to the mountains, on foot.
fn road(a: &Art, t: f32, hits: u32) {
    a.sky(12.0, 4.0, 236.0, 50.0, 20, t);
    a.glow(130.0, 98.0, 74.0, rgb(255, 170, 80));
    let tops = [(40.0, 46.0, 62.0), (92.0, 50.0, 88.0), (152.0, 54.0, 72.0), (208.0, 52.0, 94.0)];
    a.peaks(136.0, &tops, rgb(66, 60, 82), Some(rgb(226, 230, 244)));
    // Huts below the peaks. One more light with every press.
    for (i, (x, _, h)) in tops.into_iter().enumerate() {
        let on = hits % 5 > i as u32;
        let (x, y) = (x - 14.0, 138.0 - h * 0.45);
        if on {
            a.glow(x, y - 4.0, 13.0, rgb(255, 190, 90));
        }
        a.house(x, y, 11.0, 8.0, rgb(150, 98, 66), rgb(92, 50, 44), on);
    }
    a.hill(60.0, 58.0, 34.0, rgb(58, 88, 46));
    a.hill(206.0, 52.0, 26.0, rgb(50, 78, 44));
    a.ground(rgb(78, 108, 54));
    // The road gets smaller and does not stop.
    let path = [(92.0, 162.0, 17.0), (116.0, 150.0, 12.0), (158.0, 142.0, 8.5), (166.0, 135.0, 6.0), (146.0, 129.0, 4.4), (138.0, 123.0, 3.0)];
    for w in path.windows(2) {
        let ((x1, y1, w1), (x2, y2, w2)) = (w[0], w[1]);
        a.poly(&[(x1 - w1, y1), (x1 + w1, y1), (x2 + w2, y2), (x2 - w2, y2)], rgb(196, 160, 104));
    }
    // A signpost that knows everything.
    a.line(&[(200.0, 154.0), (200.0, 108.0)], 3.0, WOOD);
    for (y, m, text) in [(114.0, false, "FAR"), (125.0, true, "FARTHER")] {
        let b = a.sub(200.0, y, 1.0, 0.0, m);
        b.poly(&[(-8.0, -4.6), (24.0, -4.6), (30.0, 0.0), (24.0, 4.6), (-8.0, 4.6)], rgb(170, 124, 76));
        a.text(200.0 + if m { -9.0 } else { 9.0 }, y, 6.6, text, rgb(58, 38, 24));
    }
    // The camp of tonight.
    a.poly(&[(16.0, 148.0), (60.0, 148.0), (38.0, 118.0)], rgb(186, 112, 60));
    a.poly(&[(32.0, 148.0), (44.0, 148.0), (38.0, 124.0)], rgb(70, 44, 32));
    icon(&a.sub(76.0, 142.0, 0.95, 0.0, false), Theme::LongRoad, 0, t);
    a.glow(76.0, 138.0, 34.0, rgb(255, 170, 70));
    // Four people with red cheeks, much too large backpacks and one good mood.
    for (i, (shirt, pack, cap)) in [
        (rgb(226, 92, 62), rgb(60, 110, 160), rgb(250, 204, 90)),
        (rgb(92, 160, 190), rgb(196, 132, 60), rgb(226, 74, 86)),
        (rgb(236, 190, 80), rgb(96, 140, 84), rgb(70, 110, 180)),
        (rgb(150, 110, 180), rgb(186, 74, 66), rgb(110, 180, 130)),
    ]
    .into_iter()
    .enumerate()
    {
        let k = 1.0 - i as f32 * 0.12;
        let step = (t * 5.0 + i as f32 * 1.7).sin();
        let b = a.sub(112.0 + i as f32 * 15.0, 155.0 - i as f32 * 3.0 - step.abs() * 1.0, k, 0.0, false);
        for s in [-1.0, 1.0] {
            b.line(&[(0.0, -9.0), (s * step * 4.0, 0.0)], 2.6, rgb(66, 60, 72));
        }
        b.rect(-9.6, -21.0, 8.0, 13.0, 3.0, pack);
        b.rect(-10.4, -24.4, 8.8, 4.0, 2.0, light(pack, 0.3));
        b.rect(-4.0, -20.0, 8.0, 12.0, 3.0, shirt);
        b.line(&[(1.0, -17.0), (7.0, -13.0)], 2.2, dark(shirt, 0.15));
        b.line(&[(7.0 + step, -17.0), (8.0 - step * 2.0, 0.0)], 1.1, WOOD);
        b.dot(0.6, -24.6, 4.4, rgb(238, 204, 172));
        b.dot(3.2, -23.6, 1.0, rgb(232, 126, 110));
        b.poly(&[(-4.2, -25.4), (5.0, -25.4), (3.4, -30.4), (-2.8, -30.4)], cap);
        b.dot(0.4, -31.0, 1.6, WHITE);
    }
}
