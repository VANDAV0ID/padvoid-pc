//! Scenes for countries.

use super::flags::*;
use super::icons::*;
use super::shapes::*;
use super::*;

pub fn scene(a: &Art, theme: Theme, t: f32, hits: u32) -> bool {
    match theme {
        Theme::Germany => germany(a, t, hits),
        Theme::France => france(a, t, hits),
        Theme::Usa => usa(a, t, hits),
        Theme::Russia => russia(a, t, hits),
        Theme::Turkey => turkey(a, t, hits),
        Theme::Sweden => sweden(a, t, hits),
        Theme::SouthAfrica => south_africa(a, t, hits),
        Theme::Japan => japan(a, t, hits),
        Theme::China => china(a, t, hits),
        Theme::Canada => canada(a, t, hits),
        Theme::Brazil => brazil(a, t, hits),
        _ => return false,
    }
    true
}

/// A castle, a mug, and a train that is nearly on time.
fn germany(a: &Art, t: f32, hits: u32) {
    a.peaks(126.0, &[(40.0, 48.0, 58.0), (212.0, 54.0, 66.0)], rgb(74, 84, 100), Some(rgb(226, 232, 242)));
    a.hill(126.0, 74.0, 50.0, rgb(46, 92, 58));
    for (i, x) in [66.0, 80.0, 172.0, 188.0, 58.0].into_iter().enumerate() {
        a.spruce(x, 128.0, 30.0 + noise(i as u32, 11) * 10.0, rgb(30, 74, 48), false);
    }
    // The castle on the hill.
    let (wall, roof) = (rgb(236, 232, 224), rgb(72, 92, 128));
    a.rect(104.0, 72.0, 46.0, 32.0, 0.0, wall);
    a.poly(&[(102.0, 72.0), (152.0, 72.0), (146.0, 60.0), (108.0, 60.0)], roof);
    for (x, w, top) in [(96.0, 12.0, 58.0), (120.0, 13.0, 40.0), (148.0, 11.0, 52.0)] {
        a.rect(x, top, w, 104.0 - top, 0.0, light(wall, 0.3));
        a.poly(&[(x - 2.0, top), (x + w + 2.0, top), (x + w / 2.0, top - 21.0)], roof);
        a.rect(x + w / 2.0 - 1.6, top + 7.0, 3.2, 6.0, 1.4, rgb(255, 206, 110));
    }
    flag(a, Theme::Germany, 127.0, 11.0, 19.0, t);
    a.line(&[(126.5, 22.0), (126.5, 10.0)], 1.2, rgb(208, 212, 220));
    for i in 0..4 {
        a.rect(112.0 + i as f32 * 9.0, 82.0, 3.6, 7.0, 1.6, rgb(255, 206, 110));
    }
    a.rect(120.0, 92.0, 13.0, 12.0, 5.0, rgb(92, 70, 58));
    a.ground(rgb(84, 126, 62));
    // Every press adds a minute.
    a.rect(16.0, 98.0, 58.0, 22.0, 3.0, rgb(20, 40, 92));
    a.line(&[(45.0, 120.0), (45.0, 144.0)], 2.6, rgb(150, 156, 168));
    a.text(45.0, 104.4, 7.0, "ICE 27", WHITE);
    a.text(45.0, 113.8, 7.6, &format!("+{} min", 5 + hits % 240), rgb(255, 214, 80));
    a.rect(14.0, 146.0, 232.0, 2.6, 0.0, rgb(110, 100, 94));
    let u = there_and_back(t * 0.035);
    let x = lerp(20.0..=96.0, u);
    for i in 0..3 {
        a.rect(x + i as f32 * 27.0, 130.0, 26.0, 15.0, if i == 2 { 6.0 } else { 2.0 }, rgb(240, 242, 246));
        a.rect(x + i as f32 * 27.0, 140.0, 26.0, 2.4, 0.0, rgb(222, 30, 38));
        a.rect(x + 2.0 + i as f32 * 27.0, 133.0, 21.0, 4.6, 1.4, rgb(40, 48, 64));
    }
    // The mug and the pretzel.
    let beer = rgb(246, 176, 40);
    a.arc(236.0, 131.0, 9.0, -PI / 2.0, PI / 2.0, 3.6, rgb(214, 226, 236));
    a.rect(206.0, 114.0, 29.0, 38.0, 3.0, beer);
    for i in 0..3 {
        a.rect(210.0 + i as f32 * 8.0, 122.0, 4.6, 25.0, 2.0, light(beer, 0.3));
    }
    for i in 0..5 {
        let k = (t * 0.5 + noise(i, 12)).fract();
        a.dot(210.0 + i as f32 * 5.0, 148.0 - k * 28.0, 0.9, WHITE);
    }
    for (x, r) in [(208.0, 5.4), (216.0, 7.0), (225.0, 6.6), (233.0, 5.0)] {
        a.dot(x, 113.0, r, rgb(255, 250, 238));
    }
    pretzel(&a.sub(184.0, 140.0, 1.35, (t * 1.2).sin() * 0.08, false));
}

/// A tower, a café and a snail in no hurry.
fn france(a: &Art, t: f32, hits: u32) {
    a.dot(206.0, 40.0, 13.0, rgb(255, 232, 180));
    a.cloud(56.0, 34.0, 44.0, WHITE.gamma_multiply(0.3));
    for i in 0..9 {
        let h = 26.0 + noise(i, 13) * 14.0;
        let x = 12.0 + i as f32 * 26.4;
        a.rect(x, 140.0 - h, 25.0, h + 6.0, 0.0, [rgb(66, 74, 110), rgb(76, 84, 122)][i as usize % 2]);
        a.poly(&[(x, 140.5 - h), (x + 25.0, 140.5 - h), (x + 21.0, 132.0 - h), (x + 4.0, 132.0 - h)], rgb(44, 52, 82));
        for j in 0..3 {
            a.rect(x + 3.6 + j as f32 * 7.0, 146.0 - h, 4.0, 6.0, 0.6, rgb(255, 214, 130).gamma_multiply(if noise(i * 3 + j, 14) > 0.4 { 0.9 } else { 0.25 }));
        }
    }
    // Iron, but elegant.
    let iron = rgb(168, 124, 88);
    let leg = |s: f32| {
        let v: Vec<(f32, f32)> = (0..=10).map(|i| i as f32 / 10.0).map(|k| (130.0 + s * (2.0 + 32.0 * (1.0 - k).powf(2.4)), 146.0 - k * 124.0)).collect();
        a.line(&v, 5.0, iron);
        v
    };
    let (l, r) = (leg(-1.0), leg(1.0));
    for i in 0..9 {
        a.line(&[l[i], r[i + 1]], 1.0, iron);
        a.line(&[r[i], l[i + 1]], 1.0, iron);
    }
    for (y, w) in [(110.0, 24.0), (78.0, 14.0), (30.0, 6.0)] {
        a.rect(130.0 - w, y, w * 2.0, 5.0, 1.0, light(iron, 0.15));
    }
    a.arc(130.0, 146.0, 19.0, PI + 0.25, TAU - 0.25, 2.6, iron);
    a.line(&[(130.0, 24.0), (130.0, 8.0)], 1.6, iron);
    let g = (t * 0.7).cos();
    a.poly(&[(130.0, 24.0), (130.0 + g * 96.0, 10.0), (130.0 + g * 96.0, 30.0)], rgb(255, 240, 180).gamma_multiply(0.13));
    // It sparkles, a lot more after a press.
    for i in 0..if hits % 2 == 1 { 44 } else { 14 } {
        let k = noise(i, 15);
        let half = 2.0 + 32.0 * (1.0 - k).powf(2.4);
        let on = (t * 7.0 + i as f32 * 2.7).sin();
        if on > 0.0 {
            a.star(130.0 + (noise(i, 16) - 0.5) * 2.0 * half, 146.0 - k * 122.0, 2.8 * on, 0.0, rgb(255, 246, 196));
        }
    }
    a.ground(rgb(116, 112, 126));
    // The café.
    a.line(&[(204.0, 148.0), (204.0, 92.0)], 2.0, rgb(196, 200, 212));
    for i in 0..6 {
        let (x0, x1) = (174.0 + i as f32 * 10.0, 184.0 + i as f32 * 10.0);
        let c = [rgb(224, 48, 60), WHITE, rgb(48, 78, 170)][i % 3];
        a.poly(&[(x0, 96.0), (x1, 96.0), (204.5, 78.0), (203.5, 78.0)], c);
        a.oval((x0 + x1) / 2.0, 96.0, 5.0, 2.6, 0.0, c);
    }
    a.dot(204.0, 77.6, 1.8, rgb(196, 200, 212));
    a.oval(204.0, 128.0, 20.0, 4.6, 0.0, rgb(240, 236, 228));
    croissant(&a.sub(195.0, 121.0, 0.85, 0.0, false));
    a.rect(207.0, 118.0, 10.0, 8.0, 2.4, WHITE);
    a.arc(218.0, 122.0, 2.8, -1.4, 1.4, 1.2, WHITE);
    a.line(&[(211.0, 115.0), (211.0 + (t * 2.0).sin(), 110.0), (212.0, 106.0)], 1.0, WHITE.gamma_multiply(0.5));
    let b = a.sub(46.0, 136.0, 1.0, -0.62, false);
    b.rect(-34.0, -5.0, 68.0, 11.0, 5.5, rgb(222, 156, 78));
    for i in 0..6 {
        b.line(&[(-26.0 + i as f32 * 10.0, -3.0), (-21.0 + i as f32 * 10.0, 3.0)], 1.8, rgb(250, 212, 150));
    }
    // The snail holds its speed.
    let s = a.sub(lerp(78.0..=106.0, there_and_back(t * 0.012)), 150.0, 1.0, 0.0, (t * 0.012).fract() > 0.5);
    s.rect(-12.0, 0.0, 26.0, 5.0, 2.5, rgb(226, 206, 170));
    s.line(&[(12.0, 1.0), (15.0, -8.0)], 2.6, rgb(226, 206, 170));
    for x in [13.6, 17.0] {
        s.line(&[(15.0, -8.0), (x + (t * 1.5).sin(), -13.0)], 0.9, rgb(226, 206, 170));
        s.dot(x + (t * 1.5).sin(), -13.4, 1.0, BLACK);
    }
    s.dot(-1.0, -5.0, 9.0, rgb(164, 104, 66));
    s.arc(-1.0, -5.0, 5.6, 0.0, 4.8, 1.5, rgb(222, 164, 110));
    s.arc(-1.0, -5.0, 2.6, 2.0, 7.0, 1.3, rgb(222, 164, 110));
}

/// A long road, a large burger.
fn usa(a: &Art, t: f32, hits: u32) {
    a.sky(12.0, 4.0, 236.0, 60.0, 22, t);
    for i in 0..3 {
        let phase = (t * 0.42 + i as f32 * 0.35 + hits as f32 * 0.17).fract();
        let c = [rgb(255, 86, 92), WHITE, rgb(110, 160, 255)][(i + hits as usize) % 3];
        a.burst([56.0, 128.0, 204.0][i], [34.0, 26.0, 38.0][i], 27.0, phase, c);
    }
    let rock = rgb(178, 86, 58);
    for (x, w, h) in [(48.0, 62.0, 40.0), (108.0, 30.0, 54.0), (212.0, 72.0, 46.0)] {
        a.poly(&[(x - w * 0.62, 132.0), (x + w * 0.62, 132.0), (x + w * 0.44, 132.0 - h * 0.5), (x - w * 0.44, 132.0 - h * 0.5)], dark(rock, 0.18));
        a.poly(&[(x - w * 0.40, 133.0 - h * 0.5), (x + w * 0.40, 133.0 - h * 0.5), (x + w * 0.37, 132.0 - h), (x - w * 0.37, 132.0 - h)], rock);
        a.rect(x - w * 0.38, 138.0 - h, w * 0.76, 3.0, 0.0, light(rock, 0.18));
    }
    a.ground(rgb(206, 140, 88));
    a.poly(&[(96.0, 162.0), (164.0, 162.0), (134.0, 134.0), (126.0, 134.0)], rgb(62, 62, 72));
    for i in 0..4 {
        let k = (i as f32 / 4.0 + t * 0.5).fract().powi(2);
        a.rect(130.0 - 1.4 * k - 0.4, 134.0 + k * 24.0, 0.8 + 2.8 * k, 1.0 + 4.0 * k, 0.0, rgb(255, 214, 80));
    }
    // A cactus says hello.
    let green = rgb(66, 140, 84);
    a.line(&[(30.0, 150.0), (30.0, 112.0)], 8.0, green);
    a.line(&[(30.0, 134.0), (19.0, 134.0), (19.0, 122.0)], 5.0, green);
    a.line(&[(30.0, 128.0), (42.0, 128.0), (42.0, 112.0 + (t * 3.0).sin() * 1.5)], 5.0, green);
    on_pole(a, Theme::Usa, 66.0, 150.0, 54.0, 32.0, t);
    // Road sign without a famous number.
    a.line(&[(170.0, 154.0), (170.0, 118.0)], 2.4, rgb(150, 156, 168));
    a.rect(151.0, 96.0, 38.0, 24.0, 4.0, rgb(30, 120, 74));
    a.rect(152.4, 97.4, 35.2, 21.2, 3.0, rgb(36, 140, 86));
    a.text(170.0, 103.0, 6.6, "NEXT", WHITE);
    a.text(170.0, 112.4, 6.6, "2,000 mi", WHITE);
    // The burger has its own truck.
    let x = 212.0 + (t * 0.8).sin() * 5.0;
    let y = 149.0 + (t * 14.0).sin() * 0.4;
    a.rect(x - 32.0, y - 14.0, 46.0, 11.0, 2.0, rgb(52, 92, 186));
    a.poly(&[(x + 12.0, y - 3.0), (x + 34.0, y - 3.0), (x + 34.0, y - 12.0), (x + 26.0, y - 23.0), (x + 12.0, y - 23.0)], rgb(52, 92, 186));
    a.poly(&[(x + 16.0, y - 12.0), (x + 30.0, y - 12.0), (x + 24.0, y - 20.0), (x + 16.0, y - 20.0)], rgb(170, 216, 240));
    a.dot(x + 33.0, y - 8.0, 1.8, rgb(255, 236, 160));
    burger(&a.sub(x - 11.0, y - 27.0, 1.7, (t * 1.6).sin() * 0.04, false));
    for w in [x - 20.0, x + 22.0] {
        a.dot(w, y - 2.0, 6.0, rgb(26, 28, 34));
        a.dot(w, y - 2.0, 2.4, rgb(170, 178, 192));
    }
}

/// Domes, dolls and a bear with a hobby.
fn russia(a: &Art, t: f32, hits: u32) {
    a.cloud(44.0, 30.0, 44.0, WHITE.gamma_multiply(0.22));
    a.cloud(222.0, 26.0, 40.0, WHITE.gamma_multiply(0.18));
    for (i, x) in [16.0, 34.0, 226.0, 244.0].into_iter().enumerate() {
        a.spruce(x, 144.0, 48.0 + (i % 2) as f32 * 10.0, rgb(30, 74, 66), true);
    }
    // Our own cathedral: towers in different heights, domes like onions.
    let brick = rgb(190, 74, 56);
    a.rect(88.0, 104.0, 84.0, 42.0, 0.0, brick);
    for (x, w, top, c, d) in [
        (94.0, 15.0, 86.0, rgb(46, 150, 110), rgb(244, 204, 80)),
        (166.0, 15.0, 88.0, rgb(230, 162, 54), rgb(190, 50, 46)),
        (112.0, 15.0, 72.0, rgb(60, 110, 210), WHITE),
        (148.0, 15.0, 74.0, rgb(206, 60, 90), rgb(120, 206, 160)),
        (130.0, 19.0, 56.0, rgb(244, 196, 66), rgb(214, 150, 40)),
    ] {
        a.rect(x - w / 2.0, top, w, 146.0 - top, 0.0, light(brick, 0.10));
        for k in 0..3 {
            a.rect(x - w / 2.0, top + 4.0 + k as f32 * 13.0, w, 2.0, 0.0, rgb(250, 236, 214));
        }
        a.rect(x - 2.0, top + 9.0, 4.0, 6.0, 2.0, rgb(255, 206, 110));
        let r = w * 0.64;
        a.dot(x, top - r * 0.72, r, c);
        a.poly(&[(x - r * 0.80, top - r * 1.25), (x + r * 0.80, top - r * 1.25), (x, top - r * 2.7)], c);
        for k in [-0.5f32, 0.0, 0.5] {
            a.line(&[(x + k * r * 1.1, top - r * 0.05), (x + k * r * 1.5, top - r * 0.8), (x + k * r * 0.5, top - r * 1.8)], 1.3, d);
        }
        a.line(&[(x, top - r * 2.6), (x, top - r * 3.1)], 1.0, GOLD);
        a.dot(x, top - r * 3.1, 1.3, GOLD);
    }
    a.rect(121.0, 122.0, 18.0, 24.0, 9.0, rgb(74, 42, 38));
    a.ground(rgb(226, 232, 244));
    // One more doll comes out with every press.
    let n = 1 + hits % 4;
    for i in 0..n {
        let k = 1.45 - i as f32 * 0.28;
        let hop = (t * 2.4 + i as f32).sin().max(0.0) * 2.0;
        doll(&a.sub(184.0 + i as f32 * (17.0 - i as f32 * 1.4), 153.0 - k * 10.4 - hop, k, (t * 2.4 + i as f32).cos() * 0.05, false), [rgb(214, 46, 50), rgb(52, 110, 200), rgb(46, 150, 100), rgb(200, 90, 170)][i as usize], [rgb(255, 214, 92), rgb(255, 160, 90)][i as usize % 2]);
    }
    // The bear plays the balalaika.
    let fur = rgb(134, 86, 54);
    let b = a.sub(60.0, 152.0, 1.0, (t * 2.6).sin() * 0.05, false);
    for s in [-1.0, 1.0] {
        b.oval(s * 10.0, -3.0, 7.0, 4.4, 0.0, dark(fur, 0.2));
        b.dot(s * 8.4, -46.0, 4.6, fur);
        b.dot(s * 8.4, -46.0, 2.3, light(fur, 0.35));
    }
    b.oval(0.0, -16.0, 15.0, 17.0, 0.0, fur);
    b.dot(0.0, -38.0, 11.6, fur);
    b.oval(0.0, -33.6, 6.0, 4.6, 0.0, light(fur, 0.45));
    b.oval(0.0, -35.8, 2.4, 1.7, 0.0, BLACK);
    for s in [-1.0, 1.0] {
        b.dot(s * 4.4, -40.6, 1.5, BLACK);
    }
    let strum = (t * 10.0).sin() * 3.0;
    b.poly(&[(-11.0, -6.0), (11.0, -9.0), (2.0, -24.0)], rgb(222, 140, 60));
    b.dot(1.0, -12.4, 2.3, rgb(90, 50, 30));
    b.line(&[(2.0, -22.0), (17.0, -40.0)], 2.2, rgb(110, 66, 40));
    b.line(&[(12.0, -24.0), (18.0, -30.0), (13.0, -35.0)], 5.0, fur);
    b.line(&[(-12.0, -24.0), (-13.0, -14.0), (0.0, -12.0 + strum)], 5.0, fur);
    for i in 0..26 {
        let u = (t * (0.08 + 0.06 * noise(i, 17)) + noise(i, 18)).fract();
        a.dot(14.0 + noise(i, 19) * 232.0 + (t + i as f32).sin() * 4.0, 6.0 + u * 144.0, 0.9 + noise(i, 20) * 1.2, WHITE.gamma_multiply(0.85));
    }
}

/// Balloons in the morning, tea at all times.
fn turkey(a: &Art, t: f32, hits: u32) {
    a.dot(48.0, 104.0, 20.0, rgb(255, 196, 110));
    a.glow(48.0, 104.0, 50.0, rgb(255, 170, 100));
    // Rocks with hats on.
    let rock = [rgb(214, 160, 116), rgb(196, 140, 102), rgb(226, 178, 132)];
    for (i, (x, w, h)) in [(24.0, 26.0, 44.0), (52.0, 22.0, 60.0), (82.0, 28.0, 38.0), (176.0, 26.0, 54.0), (206.0, 24.0, 70.0), (236.0, 28.0, 42.0)].into_iter().enumerate() {
        a.poly(&[(x - w * 0.6, 146.0), (x + w * 0.6, 146.0), (x + w * 0.24, 146.0 - h), (x - w * 0.24, 146.0 - h)], rock[i % 3]);
        a.poly(&[(x + w * 0.1, 146.0), (x + w * 0.6, 146.0), (x + w * 0.24, 146.0 - h), (x + w * 0.06, 146.0 - h)], dark(rock[i % 3], 0.14));
        a.poly(&[(x - w * 0.36, 148.0 - h), (x + w * 0.36, 148.0 - h), (x, 134.0 - h)], rgb(126, 88, 74));
        a.rect(x - 3.0, 122.0, 6.0, 8.0, 2.6, rgb(92, 60, 54));
    }
    a.ground(rgb(222, 178, 128));
    let colors = [[rgb(238, 48, 56), WHITE], [rgb(40, 144, 152), rgb(255, 214, 110)], [rgb(255, 150, 60), rgb(90, 60, 130)], [rgb(80, 120, 214), rgb(255, 236, 200)]];
    for i in 0..5 {
        let c = colors[(i + hits as usize) % 4];
        let (x, y, k) = ([40.0, 88.0, 134.0, 182.0, 224.0][i], [40.0, 62.0, 30.0, 52.0, 28.0][i], [0.85, 0.7, 1.2, 0.8, 0.7][i]);
        let b = a.sub(x + (t * 0.3 + i as f32).sin() * 6.0, y + (t * 0.5 + i as f32 * 1.9).sin() * 6.0, k, 0.0, false);
        b.poly(&[(-13.0, 8.0), (13.0, 8.0), (5.0, 22.0), (-5.0, 22.0)], c[0]);
        b.dot(0.0, 0.0, 16.0, c[0]);
        b.oval(0.0, 0.0, 9.6, 16.0, 0.0, c[1]);
        b.oval(0.0, 0.0, 4.4, 16.0, 0.0, c[0]);
        b.poly(&[(-5.6, 12.0), (5.6, 12.0), (2.4, 22.0), (-2.4, 22.0)], c[1]);
        for s in [-1.0, 1.0] {
            b.line(&[(s * 4.4, 22.0), (s * 3.0, 28.0)], 0.6, WHITE);
        }
        if (t * 0.8 + i as f32).sin() > 0.4 {
            b.flame(0.0, 28.0, 7.0, t);
        }
        b.rect(-3.8, 28.0, 7.6, 5.6, 1.0, rgb(150, 96, 56));
    }
    // The carpet, the tea and the owner of the street.
    let carpet = rgb(178, 30, 44);
    a.poly(&[(78.0, 146.0), (184.0, 146.0), (194.0, 160.0), (68.0, 160.0)], carpet);
    a.poly(&[(84.0, 148.0), (178.0, 148.0), (185.0, 158.0), (77.0, 158.0)], rgb(40, 90, 110));
    for i in 0..5 {
        let x = 91.0 + i as f32 * 20.0;
        a.poly(&[(x - 7.0, 153.0), (x, 149.0), (x + 7.0, 153.0), (x, 157.0)], [rgb(255, 206, 110), carpet][i % 2]);
    }
    tea(&a.sub(112.0, 134.0, 1.7, 0.0, false), t);
    let fur = rgb(232, 154, 80);
    let c = a.sub(154.0, 150.0, 1.0, 0.0, false);
    let tail: Vec<(f32, f32)> = (0..=6).map(|i| i as f32 / 6.0).map(|u| (15.0 + u * 11.0, -4.0 - u * 18.0 + (t * 2.0 + u * 3.0).sin() * 2.4 * u)).collect();
    c.line(&tail, 4.0, fur);
    c.oval(4.0, -9.0, 14.0, 10.0, 0.0, fur);
    for i in 0..3 {
        c.line(&[(4.0 + i as f32 * 5.0, -18.0), (5.0 + i as f32 * 5.0, -12.0)], 1.6, dark(fur, 0.25));
    }
    for x in [-6.0, 1.0] {
        c.oval(x, -1.4, 4.2, 2.6, 0.0, WHITE);
    }
    let h = c.sub(-7.0, -21.0, 0.95, (t * 0.9).sin() * 0.08, false);
    for s in [-1.0, 1.0] {
        h.poly(&[(s * 8.6, -2.0), (s * 7.6, -11.6), (s * 1.4, -7.0)], fur);
    }
    h.dot(0.0, 0.0, 9.0, fur);
    h.oval(0.0, 3.6, 4.6, 3.4, 0.0, WHITE);
    h.dot(0.0, 2.0, 1.1, rgb(226, 110, 120));
    for s in [-1.0, 1.0] {
        if (t * 0.3).fract() < 0.8 {
            h.oval(s * 3.8, -1.6, 1.8, 2.0, 0.0, rgb(120, 200, 120));
            h.oval(s * 3.8, -1.6, 0.7, 1.7, 0.0, BLACK);
        } else {
            h.arc(s * 3.8, -2.0, 1.7, 0.3, PI - 0.3, 0.9, BLACK);
        }
    }
}

/// How the podium looks from the Norwegian side.
fn sweden(a: &Art, t: f32, hits: u32) {
    let sky = rgb(150, 200, 232);
    a.cloud(56.0, 26.0, 44.0, sky.gamma_multiply(0.4));
    a.hill(56.0, 48.0, 30.0, rgb(36, 84, 70));
    a.hill(206.0, 50.0, 36.0, rgb(32, 76, 66));
    // A red cottage. It is nice, and that has to be said quietly.
    a.house(28.0, 144.0, 30.0, 22.0, rgb(170, 44, 38), rgb(62, 58, 66), true);
    for s in [-15.0, 14.0] {
        a.rect(28.0 + s, 122.0, 2.0, 22.0, 0.0, WHITE);
    }
    a.ground(rgb(222, 230, 242));
    // First, second, and a place of its own.
    let block = |x: f32, h: f32, n: &str, c: Color32| {
        a.rect(x - 22.0, 150.0 - h, 44.0, h, 2.0, c);
        a.rect(x - 22.0, 150.0 - h, 44.0, 4.0, 2.0, light(c, 0.35));
        a.text(x, 152.0 - h * 0.5, 15.0f32.min(h * 0.66), n, WHITE);
    };
    block(130.0, 50.0, "1", rgb(214, 160, 40));
    block(86.0, 26.0, "2", rgb(120, 134, 156));
    block(174.0, 18.0, "3", rgb(156, 98, 62));
    // Norway on top, as usual.
    on_pole(a, Theme::Norway, 150.0, 101.0, 62.0, 36.0, t);
    a.moose(124.0, 100.0, 40.0, true, t, false);
    a.confetti(92.0, 6.0, 76.0, 90.0, 18, t, &[FLAG_RED, WHITE, rgb(80, 110, 190), GOLD]);
    // Second is also Norway. That is how it goes on skis.
    a.sub(86.0, 124.0, 1.0, 0.0, false).flag(-9.0, -34.0, 18.0, 0.8, t);
    a.line(&[(77.0, 124.0), (77.0, 90.0)], 1.4, rgb(208, 212, 220));
    a.waffle(94.0, 114.0, 19.0, t * 0.3);
    // Third: a wooden horse, assembled at home, one leg to spare.
    let fall = if hits % 2 == 1 { 0.34 } else { 0.10 + (t * 5.0).sin() * 0.05 };
    let h = a.sub(174.0, 132.0, 1.0, fall, false);
    let red = rgb(206, 52, 40);
    for x in [-9.0, -4.0, 8.0] {
        h.rect(x - 2.2, -13.0, 4.4, 13.0, 1.0, red);
    }
    h.rect(-12.0, -23.0, 24.0, 12.0, 4.0, red);
    h.poly(&[(4.0, -20.0), (12.0, -18.0), (15.0, -34.0), (8.0, -36.0)], red);
    h.poly(&[(8.0, -36.0), (20.0, -32.0), (20.0, -27.0), (10.0, -28.0)], red);
    h.arc(0.0, -18.0, 6.0, 0.2, PI - 0.2, 1.6, rgb(255, 214, 60));
    h.line(&[(-8.0, -22.6), (8.0, -22.6)], 1.8, rgb(40, 110, 180));
    h.dot(15.0, -31.6, 0.9, BLACK);
    a.rect(203.0, 151.0, 13.0, 4.4, 1.0, red);
    flag(a, Theme::Sweden, 191.0, 112.0, 15.0, t);
    a.line(&[(191.0, 136.0), (191.0, 111.0)], 1.2, rgb(208, 212, 220));
    // The instructions, some screws and the plate of meatballs.
    let p = a.sub(229.0, 137.0, 1.0, 0.10, false);
    p.rect(-14.0, -17.0, 28.0, 34.0, 1.0, WHITE);
    p.dot(-5.0, -9.0, 3.2, rgb(60, 66, 80));
    p.dot(-5.0, -9.0, 2.2, WHITE);
    p.line(&[(-5.0, -5.6), (-5.0, 3.0)], 1.0, rgb(60, 66, 80));
    p.text(6.0, -5.0, 14.0, "?", rgb(60, 66, 80));
    p.rect(-9.0, 7.0, 18.0, 2.0, 0.0, rgb(150, 158, 174));
    p.rect(-9.0, 11.0, 12.0, 2.0, 0.0, rgb(150, 158, 174));
    let n = 3 + hits / 9 % 8;
    for i in 0..n {
        let s = a.sub(50.0 + i as f32 * 5.4, 156.0 - (i % 2) as f32 * 3.0, 0.5, i as f32 * 1.3, false);
        s.line(&[(0.0, -3.0), (0.0, 5.0)], 1.8, rgb(150, 158, 174));
        s.line(&[(-3.0, -3.6), (3.0, -3.6)], 2.2, rgb(110, 118, 136));
    }
}

/// A flat mountain, a fire and somebody in a dinner jacket.
fn south_africa(a: &Art, t: f32, hits: u32) {
    a.dot(206.0, 74.0, 23.0, rgb(255, 170, 66));
    a.glow(206.0, 74.0, 54.0, rgb(255, 150, 60));
    let rock = rgb(92, 84, 104);
    a.poly(&[(10.0, 128.0), (36.0, 78.0), (156.0, 76.0), (190.0, 128.0)], rock);
    a.poly(&[(36.0, 78.0), (156.0, 76.0), (150.0, 88.0), (44.0, 90.0)], light(rock, 0.16));
    for i in 0..6 {
        let x = 48.0 + i as f32 * 19.0;
        a.line(&[(x, 92.0), (x - 6.0 + i as f32 * 2.0, 122.0)], 1.8, dark(rock, 0.2));
    }
    // The tablecloth slowly slides down.
    for i in 0..9 {
        let u = (t * 0.04 + i as f32 / 9.0).fract();
        a.oval(40.0 + u * 116.0, 76.0 + (u * 9.0 + t * 0.4).sin() * 1.6, 15.0, 5.0, 0.0, WHITE.gamma_multiply(0.75));
    }
    a.rect(10.0, 120.0, 240.0, 12.0, 6.0, rgb(38, 110, 150));
    a.waves(16.0, 124.0, 228.0, 1.0, t * 1.4, 1.0, rgb(180, 226, 240).gamma_multiply(0.7));
    a.ground(rgb(206, 162, 96));
    // An acacia for the shade.
    a.line(&[(224.0, 150.0), (222.0, 122.0), (208.0, 104.0)], 4.0, rgb(82, 56, 42));
    a.line(&[(222.0, 122.0), (238.0, 104.0)], 3.0, rgb(82, 56, 42));
    for (x, y, w) in [(222.0, 98.0, 30.0), (208.0, 103.0, 19.0), (238.0, 104.0, 16.0)] {
        a.oval(x, y, w, 6.6, 0.0, rgb(64, 112, 58));
    }
    // The braai. More fire after a press.
    let hot = if hits % 2 == 1 { 1.5 } else { 1.0 };
    for s in [-1.0, 1.0] {
        a.line(&[(70.0 + s * 10.0, 140.0), (70.0 + s * 17.0, 156.0)], 2.2, rgb(70, 74, 86));
    }
    for i in 0..5 {
        a.flame(56.0 + i as f32 * 7.0, 138.0, (10.0 + 4.0 * noise(i, 28)) * hot, t + i as f32);
    }
    a.poly(&[(46.0, 132.0), (94.0, 132.0), (87.0, 144.0), (53.0, 144.0)], rgb(46, 48, 58));
    a.line(&[(44.0, 130.0), (96.0, 130.0)], 1.8, rgb(186, 194, 208));
    let spiral: Vec<(f32, f32)> = (0..=36).map(|i| i as f32 / 36.0).map(|u| (62.0 + (u * 15.0).cos() * u * 11.0, 126.0 + (u * 15.0).sin() * u * 3.6)).collect();
    a.line(&spiral, 2.8, rgb(150, 70, 48));
    a.rect(77.0, 124.0, 14.0, 5.0, 2.4, rgb(178, 92, 58));
    for i in 0..4 {
        let u = (t * 0.3 + i as f32 * 0.25).fract();
        a.dot(70.0 + (t + i as f32).sin() * 4.0 + u * 8.0, 118.0 - u * 48.0, 3.0 + u * 5.0, WHITE.gamma_multiply((1.0 - u) * 0.22));
    }
    // Two locals from the beach.
    for (i, x) in [142.0, 170.0].into_iter().enumerate() {
        let rock = (t * 4.0 + i as f32 * 1.4).sin() * 0.09;
        let p = a.sub(x, 154.0 - i as f32 * 3.0, 1.0 - i as f32 * 0.14, rock, i == 1);
        for s in [-1.0, 1.0] {
            p.oval(s * 4.4, -1.0, 4.4, 1.7, 0.0, rgb(60, 58, 66));
            p.oval(s * 10.4, -16.0, 2.6, 9.0, s * -0.28 + (t * 3.0).sin() * 0.1, rgb(30, 32, 42));
        }
        p.oval(0.0, -15.0, 10.6, 14.6, 0.0, rgb(30, 32, 42));
        p.oval(0.6, -13.0, 7.8, 11.8, 0.0, WHITE);
        p.arc(0.6, -14.0, 7.0, PI + 0.5, TAU - 0.5, 1.6, rgb(30, 32, 42));
        p.dot(0.0, -32.0, 7.4, rgb(30, 32, 42));
        p.oval(-1.8, -31.0, 4.0, 4.6, 0.0, WHITE);
        p.dot(3.0, -33.0, 1.7, rgb(244, 150, 160));
        p.dot(3.0, -32.6, 0.9, BLACK);
        p.poly(&[(5.6, -33.4), (13.0, -30.4), (5.6, -29.0)], rgb(44, 46, 56));
    }
    on_pole(a, Theme::SouthAfrica, 112.0, 150.0, 48.0, 27.0, t);
}

/// A mountain, a gate and a train that is never late.
fn japan(a: &Art, t: f32, hits: u32) {
    a.dot(186.0, 50.0, 29.0, rgb(222, 44, 62));
    // The mountain with its white top.
    let slope = |s: f32| -> Vec<(f32, f32)> { (0..=8).map(|i| i as f32 / 8.0).map(|k| (112.0 + s * (13.0 + 78.0 * (1.0 - k).powf(1.7)), 128.0 - k * 86.0)).collect() };
    let (l, r) = (slope(-1.0), slope(1.0));
    for i in 0..8 {
        let c = if i >= 5 { rgb(244, 246, 252) } else { rgb(84, 96, 140) };
        a.poly(&[l[i], r[i], (r[i + 1].0, r[i + 1].1 - 0.4), (l[i + 1].0, l[i + 1].1 - 0.4)], c);
    }
    for i in 0..5 {
        let x = 92.0 + i as f32 * 10.0;
        a.poly(&[(x - 5.0, 73.6), (x + 5.0, 73.6), (x, 83.0 + (i % 2) as f32 * 4.0)], rgb(244, 246, 252));
    }
    a.cloud(70.0, 96.0, 46.0, WHITE.gamma_multiply(0.75));
    a.cloud(160.0, 104.0, 40.0, WHITE.gamma_multiply(0.6));
    a.rect(10.0, 122.0, 240.0, 4.0, 1.0, rgb(150, 156, 176));
    for i in 0..7 {
        a.rect(24.0 + i as f32 * 34.0, 125.0, 5.0, 22.0, 0.0, rgb(120, 126, 148));
    }
    // It crosses the picture in a second and apologizes.
    let u = (t * 0.22).fract();
    if u < 0.42 {
        let x = lerp(-40.0..=210.0, u / 0.42);
        for i in 0..5 {
            let (l, r) = ((x + i as f32 * 22.0 - 60.0).max(8.0), (x + i as f32 * 22.0 - 39.0).min(250.0));
            if r > l + 1.0 {
                a.rect(l, 110.0, r - l, 12.0, if i == 4 { 5.0 } else { 1.0 }, rgb(244, 246, 252));
                a.rect(l, 117.0, r - l, 2.0, 0.0, rgb(40, 90, 190));
                a.rect(l + 1.0, 112.4, (r - l - 2.0).max(0.0), 3.0, 1.0, rgb(50, 60, 84));
            }
        }
    }
    a.ground(rgb(104, 150, 96));
    // The gate.
    let gate = rgb(226, 74, 48);
    a.line(&[(202.0, 152.0), (205.0, 98.0)], 5.4, gate);
    a.line(&[(242.0, 152.0), (239.0, 98.0)], 5.4, gate);
    a.rect(198.0, 106.0, 48.0, 5.0, 1.0, gate);
    a.poly(&[(190.0, 92.0), (254.0, 92.0), (250.0, 99.0), (194.0, 99.0)], gate);
    a.poly(&[(188.0, 88.0), (256.0, 88.0), (254.0, 93.0), (190.0, 93.0)], rgb(44, 40, 52));
    a.rect(219.0, 98.0, 6.0, 9.0, 0.0, rgb(44, 40, 52));
    // The deer bows back after a press.
    let bow = if hits % 2 == 1 { 0.5 + 0.35 * (t * 4.0).sin() } else { 0.05 };
    let fur = rgb(196, 134, 82);
    let d = a.sub(156.0, 153.0, 1.0, 0.0, false);
    for x in [-9.0, -5.0, 7.0, 11.0] {
        d.line(&[(x, -13.0), (x, 0.0)], 2.2, dark(fur, 0.25));
    }
    d.oval(0.0, -17.0, 15.0, 8.0, 0.0, fur);
    for (x, y) in [(-6.0, -20.0), (0.0, -22.0), (5.0, -18.0), (-1.0, -17.0)] {
        d.dot(x, y, 1.1, WHITE);
    }
    d.dot(-14.6, -20.0, 2.2, WHITE);
    let n = d.sub(11.0, -20.0, 1.0, bow * 1.9, false);
    n.line(&[(0.0, 0.0), (6.0, -13.0)], 6.0, fur);
    n.oval(9.0, -16.0, 6.4, 4.0, 0.3, fur);
    n.dot(14.6, -14.6, 1.2, BLACK);
    n.dot(9.6, -17.6, 0.9, BLACK);
    n.oval(3.0, -19.0, 3.2, 1.5, 0.5, fur);
    for s in [0.0, 3.0] {
        n.line(&[(5.0 + s, -19.0), (4.0 + s * 1.4, -27.0), (7.0 + s * 1.4, -31.0)], 1.2, rgb(110, 76, 52));
    }
    // The branch, and what falls from it.
    let wood = rgb(92, 62, 60);
    a.line(&[(6.0, 14.0), (36.0, 26.0), (66.0, 24.0), (92.0, 36.0)], 4.0, wood);
    a.line(&[(36.0, 26.0), (50.0, 44.0), (66.0, 50.0)], 2.6, wood);
    a.line(&[(8.0, 40.0), (26.0, 50.0), (34.0, 64.0)], 2.6, wood);
    for i in 0..17u32 {
        let spot = [(18.0, 18.0), (30.0, 20.0), (40.0, 30.0), (52.0, 20.0), (64.0, 30.0), (76.0, 26.0), (90.0, 38.0), (46.0, 40.0), (56.0, 50.0), (68.0, 48.0), (16.0, 44.0), (28.0, 54.0), (34.0, 66.0), (24.0, 30.0), (82.0, 38.0), (60.0, 16.0), (12.0, 28.0)][i as usize];
        let sway = (t * 1.2 + i as f32).sin();
        blossom(&a.sub(spot.0 + sway, spot.1, 0.62 + noise(i, 29) * 0.25, i as f32 + sway * 0.1, false), [rgb(255, 178, 204), rgb(255, 208, 224), rgb(248, 150, 186)][i as usize % 3]);
    }
    for i in 0..13 {
        let u = (t * (0.10 + 0.06 * noise(i, 30)) + noise(i, 31)).fract();
        a.oval(14.0 + noise(i, 32) * 120.0 + u * 60.0, 40.0 + u * 112.0, 2.8, 1.5, t * 2.0 + i as f32, rgb(255, 190, 212));
    }
}

/// A very long wall and an expert for sofas.
fn china(a: &Art, t: f32, hits: u32) {
    a.dot(60.0, 42.0, 16.0, rgb(255, 224, 150));
    let hills = [rgb(66, 92, 90), rgb(50, 78, 74), rgb(42, 66, 58)];
    a.peaks(136.0, &[(56.0, 60.0, 62.0), (130.0, 70.0, 84.0), (212.0, 62.0, 70.0)], hills[0], None);
    a.peaks(140.0, &[(92.0, 60.0, 44.0), (176.0, 66.0, 52.0)], hills[1], None);
    // The wall goes over all the hills.
    let stone = rgb(206, 178, 138);
    let line = [(14.0, 118.0), (40.0, 100.0), (66.0, 108.0), (94.0, 92.0), (122.0, 102.0), (150.0, 82.0), (178.0, 90.0), (206.0, 70.0), (246.0, 88.0)];
    for w in line.windows(2) {
        let ((x1, y1), (x2, y2)) = (w[0], w[1]);
        a.poly(&[(x1, y1), (x2 + 0.6, y2), (x2 + 0.6, y2 + 11.0), (x1, y1 + 11.0)], stone);
        for i in 0..5 {
            let k = i as f32 / 5.0;
            a.rect(lerp(x1..=x2, k), lerp(y1..=y2, k) - 3.0, 3.0, 4.4, 0.0, stone);
        }
    }
    for (x, y) in [(40.0, 100.0), (94.0, 92.0), (150.0, 82.0), (206.0, 70.0)] {
        a.rect(x - 9.0, y - 13.0, 18.0, 27.0, 0.0, light(stone, 0.14));
        a.rect(x - 11.0, y - 16.0, 22.0, 4.0, 0.0, dark(stone, 0.18));
        for s in [-1.0, 1.0] {
            a.rect(x + s * 4.0 - 1.6, y - 7.0, 3.2, 5.0, 1.4, rgb(92, 64, 54));
        }
    }
    a.ground(hills[2]);
    // A pavilion with corners that point to the sky.
    let red = rgb(206, 44, 40);
    for x in [206.0, 218.0, 232.0, 244.0] {
        a.rect(x - 1.6, 118.0, 3.2, 32.0, 0.0, red);
    }
    for (y, w) in [(118.0, 27.0), (105.0, 19.0)] {
        a.poly(&[(225.0 - w, y), (225.0 + w, y), (225.0 + w * 0.55, y - 9.0), (225.0 - w * 0.55, y - 9.0)], rgb(44, 110, 92));
        for s in [-1.0, 1.0] {
            a.poly(&[(225.0 + s * w, y), (225.0 + s * (w + 5.0), y - 6.0), (225.0 + s * w * 0.8, y - 4.0)], rgb(44, 110, 92));
        }
        a.rect(225.0 - w * 0.9, y - 1.0, w * 1.8, 2.0, 0.0, GOLD);
    }
    a.dot(225.0, 94.0, 2.6, GOLD);
    // Lanterns rise with the presses.
    for i in 0..4 {
        let u = (t * 0.05 + i as f32 * 0.25 + hits as f32 * 0.06).fract();
        let b = a.sub(100.0 + i as f32 * 26.0 + (t * 0.7 + i as f32).sin() * 5.0, 116.0 - u * 96.0, 0.75, (t + i as f32).sin() * 0.08, false);
        lantern(&b, [rgb(226, 40, 40), rgb(255, 130, 50)][i % 2]);
    }
    // Black, white and busy with lunch.
    let b = a.sub(70.0, 154.0, 1.25, (t * 1.0).sin() * 0.03, false);
    let (white, black) = (rgb(244, 244, 240), rgb(30, 30, 36));
    for s in [-1.0, 1.0] {
        b.dot(s * 9.0, -41.0, 4.8, black);
    }
    b.oval(0.0, -13.0, 16.0, 14.0, 0.0, white);
    b.oval(0.0, -20.0, 15.0, 6.4, 0.0, black);
    b.dot(0.0, -32.0, 12.4, white);
    for s in [-1.0, 1.0] {
        b.oval(s * 5.0, -32.4, 3.2, 4.2, s * 0.5, black);
        b.dot(s * 4.6, -33.0, 1.3, WHITE);
        b.oval(s * 12.0, -3.0, 6.4, 5.4, 0.0, black);
        b.oval(s * 12.4, -2.4, 3.2, 2.8, 0.0, rgb(92, 84, 90));
    }
    b.oval(0.0, -27.6, 2.2, 1.5, 0.0, black);
    let chew = (t * 7.0).sin() * 0.7;
    b.arc(0.0, -25.6 + chew * 0.4, 2.2, 0.2, PI - 0.2, 0.9, black);
    b.line(&[(24.0, -34.0), (4.0, -23.4 + chew)], 2.4, rgb(110, 170, 80));
    for (x, y) in [(24.0, -34.0), (19.0, -31.0)] {
        b.oval(x + 3.0, y - 4.0, 5.6, 1.7, -0.7, rgb(84, 150, 72));
        b.oval(x + 5.0, y + 1.0, 5.6, 1.7, 0.3, rgb(96, 164, 80));
    }
    b.line(&[(-12.0, -20.0), (-10.0, -13.0), (-2.0, -15.0)], 6.0, black);
    b.line(&[(12.0, -20.0), (15.0, -14.0), (12.0, -26.0)], 6.0, black);
}

/// A lake in the morning. Somebody is already on the water.
fn canada(a: &Art, t: f32, hits: u32) {
    a.dot(52.0, 40.0, 13.0, rgb(255, 230, 170));
    a.peaks(112.0, &[(58.0, 56.0, 62.0), (130.0, 62.0, 84.0), (204.0, 60.0, 70.0)], rgb(92, 106, 138), Some(rgb(240, 244, 252)));
    for i in 0..15 {
        let x = 14.0 + i as f32 * 16.6;
        a.spruce(x, 117.0, 24.0 + noise(i, 24) * 20.0, [rgb(28, 82, 62), rgb(36, 98, 70)][i as usize % 2], false);
    }
    let water = rgb(52, 124, 160);
    a.rect(6.0, 112.0, 248.0, 46.0, 16.0, water);
    for (x, h) in [(58.0, 14.0), (130.0, 20.0), (204.0, 16.0)] {
        a.poly(&[(x - 34.0, 113.0), (x + 34.0, 113.0), (x, 113.0 + h)], light(water, 0.14));
    }
    for i in 0..4 {
        a.waves(20.0, 122.0 + i as f32 * 8.0, 220.0, 0.9, t * 1.1 + i as f32 * 1.7, 0.9, rgb(190, 226, 242).gamma_multiply(0.6));
    }
    on_pole(a, Theme::Canada, 26.0, 134.0, 56.0, 32.0, t);
    a.oval(28.0, 136.0, 20.0, 5.0, 0.0, rgb(110, 118, 112));
    // The goose is not sorry.
    let g = a.sub(218.0 + (t * 0.5).sin() * 8.0, 140.0, 1.0, 0.0, (t * 0.5).cos() > 0.0);
    g.oval(0.0, 0.0, 13.0, 6.0, 0.0, rgb(150, 126, 102));
    g.oval(3.0, -1.0, 9.0, 4.0, 0.1, rgb(120, 98, 80));
    g.line(&[(-10.0, -2.0), (-13.0, -10.0), (-11.0, -17.0)], 4.0, rgb(28, 28, 34));
    g.dot(-12.0, -18.0, 3.4, rgb(28, 28, 34));
    g.dot(-10.6, -16.4, 1.7, WHITE);
    g.poly(&[(-14.6, -19.4), (-20.0, -17.4), (-14.6, -16.0)], rgb(50, 50, 58));
    if (t * 0.3).fract() > 0.72 || hits % 2 == 1 {
        a.text(204.0, 104.0, 11.0, "HONK", WHITE);
    }
    // The moose has right of way, also at sea.
    let roll = (t * 1.2).sin() * 0.05;
    let c = a.sub(116.0 + (t * 0.3).sin() * 14.0, 140.0 + (t * 1.2).cos(), 1.0, roll, false);
    let row = t * 2.2;
    c.moose(-4.0, 6.0, 50.0, true, 0.0, false);
    c.line(&[(12.0 + row.cos() * 8.0, -22.0), (24.0 + row.cos() * 12.0, 12.0 + row.sin() * 3.0)], 1.8, WOOD);
    c.oval(24.4 + row.cos() * 12.0, 13.0 + row.sin() * 3.0, 2.6, 5.4, -0.2, WOOD);
    let red = rgb(206, 46, 44);
    c.poly(&[(-50.0, -9.0), (-40.0, 0.0), (-34.0, 10.0), (34.0, 10.0), (40.0, 0.0), (50.0, -9.0), (36.0, -3.0), (-36.0, -3.0)], red);
    c.rect(-38.0, -3.0, 76.0, 13.0, 5.0, red);
    c.line(&[(-48.0, -8.0), (-36.0, -2.4), (36.0, -2.4), (48.0, -8.0)], 1.8, rgb(250, 230, 196));
    maple(&c, 0.0, 4.0, 5.0, 0.0, WHITE);
    for i in 0..9 {
        let u = (t * (0.07 + 0.04 * noise(i, 25)) + noise(i, 26)).fract();
        maple(a, 20.0 + noise(i, 27) * 220.0 + (t * 0.8 + i as f32).sin() * 8.0, 8.0 + u * 140.0, 4.6, t * 0.8 + i as f32, [rgb(236, 52, 48), rgb(244, 132, 46), rgb(250, 190, 70)][i as usize % 3]);
    }
}

/// The bay, the beach and a ball that never comes down.
fn brazil(a: &Art, t: f32, hits: u32) {
    a.dot(58.0, 44.0, 18.0, rgb(255, 226, 90));
    a.glow(58.0, 44.0, 44.0, rgb(255, 226, 90));
    a.rect(8.0, 100.0, 244.0, 36.0, 12.0, rgb(30, 130, 160));
    // The bay with its round rocks.
    let rock = rgb(64, 96, 84);
    a.oval(176.0, 104.0, 25.0, 54.0, 0.04, rock);
    a.oval(168.0, 100.0, 11.0, 44.0, 0.04, light(rock, 0.10));
    a.oval(222.0, 108.0, 32.0, 25.0, 0.0, dark(rock, 0.15));
    a.oval(122.0, 108.0, 28.0, 17.0, 0.0, dark(rock, 0.15));
    a.rect(8.0, 106.0, 244.0, 32.0, 10.0, rgb(30, 130, 160));
    a.line(&[(178.0, 51.0), (238.0, 86.0)], 0.9, rgb(226, 232, 240));
    let u = there_and_back(t * 0.05);
    let (cx, cy) = (lerp(184.0..=232.0, u), lerp(54.5..=82.5, u));
    a.line(&[(cx, cy), (cx, cy + 5.0)], 1.0, WHITE);
    a.rect(cx - 6.0, cy + 5.0, 12.0, 8.0, 2.0, rgb(255, 214, 40));
    a.rect(cx - 4.6, cy + 6.6, 9.2, 3.4, 0.8, rgb(40, 60, 90));
    for i in 0..3 {
        a.waves(14.0, 114.0 + i as f32 * 7.0, 232.0, 1.3, t * 1.5 + i as f32 * 2.0, 1.1, rgb(176, 234, 240).gamma_multiply(0.75));
    }
    a.ground(rgb(244, 218, 152));
    a.palm(30.0, 148.0, 92.0, t);
    a.palm(222.0, 150.0, 68.0, t + 1.4);
    // Waves in black and white under everybody's feet.
    for i in 0..3 {
        a.waves(58.0, 153.0 + i as f32 * 3.6, 144.0, 1.5, 0.0, 1.8, rgb(52, 50, 54));
    }
    // Every press is another touch.
    let k = (t * 0.95).fract();
    let up = 4.0 * k * (1.0 - k);
    let from_left = ((t * 0.95) as u32).is_multiple_of(2);
    let (x0, x1) = if from_left { (98.0, 148.0) } else { (148.0, 98.0) };
    let ball = (lerp(x0..=x1, k), 124.0 - up * 62.0);
    for (i, x) in [90.0, 156.0].into_iter().enumerate() {
        let c = [rgb(255, 220, 0), rgb(0, 156, 78)][i];
        let kick = if (i == 0) == from_left { (1.0 - k * 3.0).max(0.0) } else { (k * 3.0 - 2.0).max(0.0) };
        let p = a.sub(x, 152.0, 1.0, 0.0, i == 1);
        let skin = [rgb(150, 98, 66), rgb(204, 148, 108)][i];
        p.line(&[(-1.0, -19.0), (-3.0, -9.0), (-3.0, 0.0)], 3.0, skin);
        p.line(&[(2.0, -19.0), (6.0 + kick * 4.0, -12.0 - kick * 4.0), (5.0 + kick * 9.0, -1.0 - kick * 13.0)], 3.0, skin);
        p.rect(-6.0, -24.0, 12.0, 8.0, 2.0, rgb(40, 80, 180));
        p.rect(-6.0, -39.0, 12.0, 17.0, 3.0, c);
        p.line(&[(-5.0, -36.0), (-12.0, -30.0 - kick * 6.0)], 2.6, skin);
        p.line(&[(5.0, -36.0), (12.0, -31.0 - kick * 6.0)], 2.6, skin);
        p.dot(0.0, -45.0, 5.8, skin);
        p.arc(0.0, -46.4, 5.0, PI, TAU, 3.0, rgb(40, 28, 26));
        p.text(0.0, -31.0, 7.6, ["10", "9"][i], if i == 0 { rgb(0, 120, 60) } else { rgb(255, 220, 0) });
    }
    football(&a.sub(ball.0, ball.1, 0.72, t * 5.0, false));
    a.text(123.0, 14.0, 10.5, &format!("{} touches", hits), rgb(255, 236, 120));
    // Somebody stole a stick cap.
    let b = a.sub(206.0, 134.0 + (t * 2.0).sin() * 0.8, 1.0, 0.0, true);
    b.line(&[(-12.0, 13.0), (16.0, 13.0)], 3.0, WOOD);
    b.oval(0.0, 2.0, 8.4, 12.0, 0.2, rgb(28, 28, 36));
    b.dot(3.0, -10.0, 7.4, rgb(28, 28, 36));
    b.oval(5.0, -5.6, 4.8, 5.0, 0.0, WHITE);
    b.oval(16.6, -9.0, 11.0, 4.4, 0.16, rgb(255, 160, 30));
    b.oval(24.0, -7.0, 3.6, 3.0, 0.3, rgb(40, 34, 40));
    b.dot(4.6, -11.6, 2.0, rgb(90, 180, 240));
    b.dot(4.8, -11.6, 1.0, BLACK);
    b.dot(25.0, -1.6, 3.4, rgb(60, 66, 80));
}
