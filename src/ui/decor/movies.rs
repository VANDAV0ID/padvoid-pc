//! Scenes in the mood of movies, with our own places and people.

use super::icons::*;
use super::shapes::*;
use super::*;

pub fn scene(a: &Art, theme: Theme, t: f32, hits: u32) -> bool {
    match theme {
        Theme::FirefliesAtDusk => pond(a, t, hits),
        Theme::AirMail => harbor(a, t, hits),
        Theme::FamilyBusiness => office(a, t, hits),
        Theme::WinterCourtyard => courtyard(a, t, hits),
        Theme::PumpkinChristmas => two_holidays(a, t, hits),
        Theme::PiedPiper => hamelin(a, t, hits),
        _ => return false,
    }
    true
}

/// A pond after sunset. Nothing here blinks fast or makes jokes.
fn pond(a: &Art, t: f32, hits: u32) {
    for (y, c) in [(60.0, rgb(38, 40, 44)), (76.0, rgb(66, 54, 48)), (90.0, rgb(112, 76, 54)), (102.0, rgb(168, 108, 66))] {
        a.rect(12.0, y, 236.0, 18.0, 8.0, c);
    }
    a.sky(16.0, 6.0, 228.0, 48.0, 18, t * 0.5);
    a.peaks(120.0, &[(48.0, 56.0, 32.0), (120.0, 66.0, 24.0), (206.0, 62.0, 38.0)], rgb(30, 38, 34), None);
    for (i, x) in [18.0, 36.0, 224.0, 242.0].into_iter().enumerate() {
        a.tree(x, 126.0, 44.0 + noise(i as u32, 91) * 16.0, rgb(24, 40, 30));
    }
    let water = rgb(40, 48, 52);
    a.rect(6.0, 118.0, 248.0, 40.0, 16.0, water);
    a.rect(60.0, 119.0, 140.0, 5.0, 2.5, rgb(120, 82, 58).gamma_multiply(0.6));
    for i in 0..4 {
        a.waves(26.0 + i as f32 * 10.0, 128.0 + i as f32 * 7.0, 190.0 - i as f32 * 14.0, 0.7, t * 0.6 + i as f32, 0.8, rgb(150, 124, 98).gamma_multiply(0.4));
    }
    // Paper boats with a candle, one after the other.
    for i in 0..3 {
        let u = (t * 0.018 + i as f32 * 0.31 + 0.1).fract();
        let (x, y) = (lerp(26.0..=226.0, u), 134.0 + i as f32 * 6.0 + (t * 0.9 + i as f32).sin() * 0.8);
        a.glow(x, y - 6.0, 20.0, rgb(255, 196, 96));
        a.poly(&[(x - 10.0, y - 2.0), (x + 10.0, y - 2.0), (x + 6.0, y + 4.0), (x - 6.0, y + 4.0)], rgb(236, 224, 200));
        a.poly(&[(x - 4.0, y - 2.0), (x + 4.0, y - 2.0), (x, y - 11.0)], rgb(250, 240, 220));
        a.dot(x, y - 4.6, 1.8, rgb(255, 206, 104));
        a.line(&[(x - 5.0, y + 8.0), (x + 5.0, y + 8.0)], 1.4, rgb(255, 206, 104).gamma_multiply(0.35));
    }
    // Reeds on both sides.
    for i in 0..26u32 {
        let left = i < 13;
        let x = if left { 10.0 + i as f32 * 4.4 } else { 194.0 + (i - 13) as f32 * 4.4 };
        let h = 24.0 + noise(i, 92) * 26.0;
        let lean = (t * 0.7 + i as f32 * 0.5).sin() * 3.0;
        a.line(&[(x, 158.0), (x + lean * 0.3, 158.0 - h * 0.6), (x + lean, 158.0 - h)], 1.8, [rgb(44, 58, 38), rgb(58, 74, 46)][i as usize % 2]);
        if i % 4 == 1 {
            a.line(&[(x + lean, 158.0 - h), (x + lean, 150.0 - h)], 3.6, rgb(110, 76, 50));
        }
    }
    // A few more lights for every press, up to forty.
    let n = 16 + hits / 5 % 25;
    for i in 0..n {
        let g = t * (0.16 + 0.14 * noise(i, 93)) + noise(i, 94) * TAU;
        let (x, y) = (34.0 + noise(i, 95) * 192.0 + g.cos() * 13.0, 60.0 + noise(i, 96) * 82.0 + (g * 1.7).sin() * 8.0);
        let on = (0.5 + 0.5 * (t * 0.9 + i as f32 * 2.3).sin()).powi(2);
        a.dot(x, y, 5.0, rgb(255, 214, 110).gamma_multiply(0.18 * on));
        a.dot(x, y, 1.5, rgb(255, 236, 160).gamma_multiply(0.25 + 0.75 * on));
    }
}

/// A town by the sea, and a red plane full of parcels.
fn harbor(a: &Art, t: f32, hits: u32) {
    a.cloud(54.0, 30.0, 52.0, WHITE.gamma_multiply(0.8));
    a.cloud(214.0, 24.0, 42.0, WHITE.gamma_multiply(0.65));
    a.rect(8.0, 104.0, 244.0, 44.0, 12.0, rgb(48, 120, 176));
    for i in 0..4 {
        a.waves(14.0, 110.0 + i as f32 * 7.0, 90.0, 1.0, t * 1.3 + i as f32 * 1.4, 1.0, rgb(186, 224, 246).gamma_multiply(0.7));
    }
    // Houses climb up the hill.
    a.hill(182.0, 72.0, 48.0, rgb(92, 150, 96));
    let walls = [rgb(248, 236, 214), rgb(244, 206, 160), rgb(236, 224, 236), rgb(214, 230, 240)];
    let roofs = [rgb(212, 92, 62), rgb(188, 74, 58), rgb(226, 118, 72)];
    for (i, (x, y, w)) in [(142.0, 122.0, 20.0), (166.0, 112.0, 20.0), (214.0, 114.0, 21.0), (236.0, 126.0, 18.0), (128.0, 140.0, 22.0), (154.0, 138.0, 24.0), (210.0, 138.0, 25.0), (238.0, 144.0, 20.0)].into_iter().enumerate() {
        a.house(x, y, w, w * 0.85, walls[i % 4], roofs[i % 3], i % 3 != 1);
    }
    a.rect(180.0, 74.0, 17.0, 68.0, 1.0, rgb(240, 226, 200));
    a.poly(&[(177.0, 74.0), (200.0, 74.0), (188.5, 52.0)], roofs[0]);
    clock(&a.sub(188.5, 87.0, 0.78, 0.0, false), t);
    a.ground(rgb(196, 178, 148));
    // The bakery that never closes.
    a.rect(82.0, 118.0, 34.0, 30.0, 2.0, rgb(250, 226, 178));
    for i in 0..5 {
        a.rect(80.0 + i as f32 * 7.6, 114.0, 7.8, 8.0, 2.0, if i % 2 == 0 { rgb(244, 74, 82) } else { WHITE });
    }
    a.rect(86.0, 126.0, 14.0, 13.0, 1.0, rgb(255, 210, 120));
    a.rect(104.0, 126.0, 9.0, 22.0, 1.0, rgb(150, 96, 62));
    for i in 0..3 {
        a.oval(89.0 + i as f32 * 4.0, 136.0, 2.4, 1.5, 0.0, rgb(196, 122, 60));
    }
    // The boat, the pier and the lighthouse.
    a.rect(20.0, 88.0, 12.0, 46.0, 1.0, WHITE);
    for i in 0..3 {
        a.rect(20.0, 94.0 + i as f32 * 14.0, 12.0, 6.0, 0.0, rgb(244, 74, 82));
    }
    a.rect(18.0, 82.0, 16.0, 7.0, 2.0, rgb(60, 70, 96));
    let g = (t * 0.8).cos();
    let reach = g * if g < 0.0 { 32.0 } else { 60.0 };
    a.poly(&[(26.0, 84.5), (26.0 + reach, 74.0), (26.0 + reach, 95.0)], rgb(255, 240, 170).gamma_multiply(0.25));
    a.oval(28.0, 138.0, 22.0, 6.0, 0.0, rgb(110, 116, 120));
    let s = a.sub(62.0, 126.0 + (t * 1.4).sin() * 1.2, 1.0, (t * 1.1).sin() * 0.05, false);
    s.poly(&[(-12.0, 0.0), (12.0, 0.0), (8.0, 6.0), (-8.0, 6.0)], rgb(140, 88, 58));
    s.line(&[(0.0, 0.0), (0.0, -20.0)], 1.2, WOOD);
    s.poly(&[(1.0, -19.0), (11.0, -3.0), (1.0, -3.0)], WHITE);
    for i in 0..3 {
        let g = t * (0.5 + i as f32 * 0.12) + i as f32 * 2.0;
        gull(&a.sub(74.0 + g.cos() * 46.0, 84.0 + (g * 1.4).sin() * 12.0, 0.55, 0.0, g.sin() > 0.0), (t * 6.0 + i as f32).sin());
    }
    // The plane. Every second press drops a parcel.
    let u = (t * 0.075).fract();
    let (x, y) = (lerp(26.0..=234.0, u), 46.0 + (t * 0.9).sin() * 8.0);
    let p = a.sub(x, y, 1.0, (t * 0.9).cos() * 0.10, false);
    p.oval(-1.0, 0.0, 21.0, 7.0, 0.0, rgb(244, 74, 82));
    p.poly(&[(-20.0, -1.0), (-24.0, -11.0), (-16.0, -11.0), (-11.0, -3.0)], rgb(206, 50, 62));
    p.rect(-9.0, -14.0, 18.0, 3.0, 1.5, rgb(250, 240, 224));
    p.rect(-9.0, 2.0, 18.0, 3.4, 1.7, rgb(250, 240, 224));
    p.line(&[(-5.0, -12.0), (-5.0, 3.0)], 1.0, WOOD);
    p.line(&[(5.0, -12.0), (5.0, 3.0)], 1.0, WOOD);
    p.dot(1.0, -7.0, 3.6, rgb(250, 214, 184));
    p.arc(1.0, -7.6, 3.6, PI, TAU, 1.8, rgb(110, 72, 48));
    p.dot(3.0, -7.0, 1.3, rgb(110, 190, 230));
    let wave = (t * 7.0).sin() * 1.5;
    p.line(&[(-2.0, -5.0), (-9.0, -6.0 + wave), (-15.0, -4.6 - wave)], 2.2, WHITE);
    p.oval(20.0, 0.0, 1.2, 9.0 * (t * 30.0).sin().abs().max(0.3), 0.0, rgb(226, 230, 240));
    p.dot(20.0, 0.0, 1.9, rgb(60, 70, 96));
    p.dot(-3.0, 9.0, 2.6, rgb(50, 54, 66));
    p.dot(8.0, 9.0, 2.6, rgb(50, 54, 66));
    let fall = (t * 0.45 + f32::from(hits % 2 == 1) * 0.5).fract();
    let (px, py) = ((x - fall * 14.0).clamp(24.0, 236.0), y + 14.0 + fall * 70.0);
    let k = a.sub(px, py, 0.5, (t * 2.0).sin() * 0.2, false);
    let dome: Vec<(f32, f32)> = (0..=12).map(|i| (i as f32 / 12.0 * PI).sin_cos()).map(|(s, c)| (c * 20.0, -24.0 - s * 14.0)).collect();
    k.poly(&dome, rgb(255, 236, 190));
    for s in [-1.0, 1.0] {
        k.line(&[(s * 19.0, -24.0), (s * 5.0, -6.0)], 1.0, WHITE);
    }
    icon(&k, Theme::AirMail, 0, t);
}

/// Behind half closed blinds, somebody counts.
fn office(a: &Art, t: f32, hits: u32) {
    a.rect(16.0, 8.0, 228.0, 138.0, 8.0, rgb(58, 34, 26));
    for i in 0..7 {
        a.rect(20.0 + i as f32 * 32.0, 96.0, 28.0, 46.0, 2.0, rgb(74, 44, 32));
    }
    // The window, and its light on the wall.
    let light_c = rgb(255, 196, 110);
    a.rect(32.0, 18.0, 62.0, 66.0, 2.0, rgb(34, 20, 16));
    for i in 0..10 {
        let open = 3.2 + (t * 0.3).sin() * 0.5;
        a.rect(35.0, 21.0 + i as f32 * 6.2, 56.0, open, 0.5, light_c.gamma_multiply(0.85));
    }
    a.line(&[(96.0, 18.0), (96.0, 70.0)], 0.9, rgb(226, 196, 150));
    for i in 0..7 {
        let y = 32.0 + i as f32 * 8.0;
        a.poly(&[(118.0, y), (232.0, y + 14.0), (232.0, y + 17.0), (118.0, y + 3.0)], light_c.gamma_multiply(0.08));
    }
    // A family picture and a clock.
    a.rect(186.0, 24.0, 42.0, 32.0, 2.0, rgb(196, 150, 70));
    a.rect(189.0, 27.0, 36.0, 26.0, 1.0, rgb(236, 220, 190));
    for (i, (x, h)) in [(195.0, 12.0), (202.0, 16.0), (210.0, 14.0), (218.0, 9.0)].into_iter().enumerate() {
        a.poly(&[(x - 4.0, 53.0), (x + 4.0, 53.0), (x + 2.0, 53.0 - h * 0.7), (x - 2.0, 53.0 - h * 0.7)], [rgb(50, 40, 40), rgb(110, 40, 40)][i % 2]);
        a.dot(x, 52.0 - h * 0.9, 2.6, rgb(206, 160, 126));
    }
    clock(&a.sub(150.0, 38.0, 1.1, 0.0, false), t);
    a.ground(rgb(96, 34, 30));
    // A big chair that nobody else may use.
    let leather = rgb(104, 40, 30);
    a.rect(104.0, 58.0, 54.0, 72.0, 14.0, leather);
    a.rect(110.0, 64.0, 42.0, 56.0, 9.0, dark(leather, 0.2));
    for i in 0..6 {
        a.dot(120.0 + (i % 3) as f32 * 11.0, 76.0 + (i / 3) as f32 * 15.0, 1.4, light(leather, 0.25));
    }
    // The grandmother, who is the one that everybody respects.
    let nod = (t * 0.8).sin() * 1.2;
    a.poly(&[(114.0, 126.0), (148.0, 126.0), (142.0, 96.0), (120.0, 96.0)], rgb(34, 30, 40));
    a.dot(131.0, 88.0 + nod, 10.0, rgb(226, 186, 156));
    a.arc(131.0, 85.0 + nod, 9.6, PI - 0.2, TAU + 0.2, 4.6, rgb(206, 206, 214));
    a.dot(131.0, 73.0 + nod, 4.8, rgb(206, 206, 214));
    for s in [-1.0, 1.0] {
        a.p.circle_stroke(a.at(131.0 + s * 4.0, 88.0 + nod), 3.0 * a.scale, Stroke::new(1.0 * a.scale, rgb(196, 150, 70)));
        a.dot(131.0 + s * 4.0, 88.0 + nod, 1.0, BLACK);
    }
    a.line(&[(128.0, 94.4 + nod), (134.0, 94.0 + nod)], 1.0, rgb(150, 70, 66));
    // The desk with everything that a business needs.
    a.rect(44.0, 116.0, 172.0, 9.0, 2.0, rgb(140, 84, 50));
    a.rect(52.0, 125.0, 156.0, 27.0, 1.0, rgb(108, 62, 38));
    for x in [58.0, 112.0, 166.0] {
        a.rect(x, 130.0, 36.0, 16.0, 1.0, rgb(126, 74, 44));
        a.dot(x + 18.0, 138.0, 1.6, rgb(226, 176, 90));
    }
    a.line(&[(62.0, 116.0), (62.0, 98.0)], 2.2, rgb(196, 150, 70));
    a.poly(&[(50.0, 99.0), (74.0, 99.0), (69.0, 87.0), (55.0, 87.0)], rgb(46, 124, 88));
    a.poly(&[(50.0, 99.0), (74.0, 99.0), (90.0, 116.0), (36.0, 116.0)], rgb(255, 224, 150).gamma_multiply(0.22));
    // Oranges, and a phone that rings after a press.
    a.poly(&[(168.0, 108.0), (204.0, 108.0), (196.0, 117.0), (176.0, 117.0)], rgb(214, 206, 196));
    for (x, y) in [(177.0, 105.0), (186.0, 104.0), (195.0, 105.0), (182.0, 97.5), (191.0, 97.5)] {
        icon(&a.sub(x, y, 0.55, 0.0, false), Theme::FamilyBusiness, 1, t);
    }
    let ring = if hits % 2 == 1 { (t * 40.0).sin() * 1.2 } else { 0.0 };
    a.rect(90.0, 108.0, 20.0, 8.0, 3.0, rgb(24, 22, 26));
    a.dot(100.0, 109.0, 4.4, rgb(24, 22, 26));
    a.dot(100.0, 110.0, 2.6, rgb(150, 144, 140));
    let hook = a.sub(100.0, 102.0 - ring.abs(), 1.0, ring * 0.06, false);
    hook.line(&[(-9.0, 1.0), (-5.0, -1.6), (5.0, -1.6), (9.0, 1.0)], 3.4, rgb(24, 22, 26));
    if ring != 0.0 {
        for s in [-1.0, 1.0] {
            a.arc(100.0, 102.0, 15.0, if s > 0.0 { -0.6 } else { PI - 0.2 }, if s > 0.0 { 0.2 } else { PI + 0.6 }, 1.2, light_c);
        }
    }
    super::icons::rose(&a.sub(214.0, 105.0, 1.0, 0.06, false));
    a.rect(210.0, 109.0, 8.0, 9.0, 2.0, rgb(150, 196, 214).gamma_multiply(0.7));
    for i in 0..3 {
        a.rect(144.0 + i as f32 * 1.5, 112.0 - i as f32 * 2.4, 20.0, 2.6, 0.4, [rgb(236, 226, 204), rgb(226, 212, 184), rgb(244, 236, 220)][i]);
    }
}

/// Snow, bamboo and a gate that is older than the house.
fn courtyard(a: &Art, t: f32, hits: u32) {
    let ink = rgb(48, 50, 58);
    let red = rgb(196, 54, 48);
    a.dot(196.0, 44.0, 23.0, red);
    a.peaks(120.0, &[(60.0, 62.0, 56.0), (128.0, 54.0, 38.0)], rgb(74, 78, 90), Some(rgb(214, 220, 230)));
    // The wall with its roof.
    a.rect(14.0, 100.0, 232.0, 42.0, 0.0, rgb(196, 198, 206));
    a.rect(14.0, 128.0, 232.0, 14.0, 0.0, rgb(96, 98, 108));
    a.poly(&[(8.0, 102.0), (252.0, 102.0), (244.0, 91.0), (16.0, 91.0)], ink);
    a.rect(14.0, 88.0, 232.0, 5.0, 2.5, WHITE);
    // The gate.
    a.rect(98.0, 78.0, 7.0, 68.0, 0.0, rgb(92, 58, 46));
    a.rect(155.0, 78.0, 7.0, 68.0, 0.0, rgb(92, 58, 46));
    a.rect(105.0, 88.0, 50.0, 56.0, 0.0, rgb(58, 40, 36));
    a.line(&[(130.0, 88.0), (130.0, 144.0)], 1.6, rgb(26, 20, 20));
    for s in [-1.0, 1.0] {
        a.p.circle_stroke(a.at(130.0 + s * 6.0, 118.0), 2.8 * a.scale, Stroke::new(1.2 * a.scale, rgb(196, 160, 90)));
    }
    a.poly(&[(82.0, 80.0), (178.0, 80.0), (170.0, 70.0), (90.0, 70.0)], ink);
    a.poly(&[(96.0, 71.0), (164.0, 71.0), (154.0, 54.0), (106.0, 54.0)], dark(ink, 0.2));
    a.poly(&[(82.0, 80.0), (74.0, 74.0), (92.0, 71.0)], ink);
    a.poly(&[(178.0, 80.0), (186.0, 74.0), (168.0, 71.0)], ink);
    a.rect(104.0, 49.0, 52.0, 6.0, 3.0, WHITE);
    a.rect(88.0, 66.0, 84.0, 5.0, 2.5, WHITE);
    a.ground(rgb(226, 230, 238));
    // Raked lines, and footprints that end at the gate.
    for i in 0..4 {
        a.arc_oval_at(66.0, 151.0, 15.0 + i as f32 * 8.0, 3.0 + i as f32 * 1.6, 0.8, rgb(176, 184, 198));
    }
    a.oval(66.0, 147.0, 9.0, 6.0, 0.0, rgb(92, 96, 108));
    a.oval(66.0, 143.0, 7.0, 2.6, 0.0, WHITE);
    let steps = 2 + hits % 6;
    for i in 0..steps {
        a.oval(176.0 - i as f32 * 7.6, 158.0 - i as f32 * 1.7 + (i % 2) as f32 * 2.6, 2.2, 1.1, 0.4, rgb(160, 168, 184));
    }
    // A stone lantern.
    let stone = rgb(134, 138, 150);
    a.rect(200.0, 124.0, 9.0, 26.0, 1.0, stone);
    a.rect(194.0, 146.0, 21.0, 6.0, 1.5, dark(stone, 0.15));
    a.rect(195.0, 110.0, 19.0, 15.0, 1.0, stone);
    a.glow(204.5, 117.0, 24.0, rgb(255, 196, 110));
    a.rect(199.0, 113.0, 11.0, 9.0, 1.0, rgb(255, 206, 120).gamma_multiply(0.85 + 0.15 * (t * 5.0).sin()));
    a.poly(&[(188.0, 111.0), (221.0, 111.0), (211.0, 101.0), (198.0, 101.0)], dark(stone, 0.2));
    a.rect(192.0, 99.0, 25.0, 5.0, 2.5, WHITE);
    // Bamboo bends and does not break.
    for (i, x) in [24.0, 33.0, 41.0, 236.0, 244.0].into_iter().enumerate() {
        let lean = (t * 0.6 + i as f32).sin() * 3.0 + if i < 3 { 5.0 } else { -4.0 };
        let h = 92.0 + noise(i as u32, 97) * 26.0;
        let at = |k: f32| (x + lean * k * k, 154.0 - h * k);
        for j in 0..6 {
            let (p, q) = (at(j as f32 / 6.0), at((j as f32 + 0.92) / 6.0));
            a.line(&[p, q], 3.4, [rgb(96, 128, 92), rgb(116, 146, 104)][i % 2]);
        }
        for k in [0.6, 0.78, 0.94] {
            let (px, py) = at(k);
            for s in [-1.0, 1.0] {
                a.oval(px + s * 7.0, py + 2.0, 7.0, 1.7, s * 0.4 + 0.1, rgb(84, 118, 86));
            }
        }
    }
    for i in 0..34 {
        let u = (t * (0.05 + 0.05 * noise(i, 98)) + noise(i, 99)).fract();
        a.dot(14.0 + noise(i, 90) * 232.0 + (t * 0.7 + i as f32).sin() * 5.0, 6.0 + u * 142.0, 0.9 + noise(i, 89) * 1.1, WHITE.gamma_multiply(0.9));
    }
}

/// Somebody planned both holidays for the same evening.
fn two_holidays(a: &Art, t: f32, hits: u32) {
    a.sky(12.0, 4.0, 236.0, 80.0, 24, t);
    let moon = rgb(255, 226, 150);
    a.glow(70.0, 48.0, 48.0, moon);
    a.dot(70.0, 48.0, 27.0, moon);
    for (i, (x, w, h, lean)) in [(28.0, 30.0, 40.0, -0.07), (214.0, 34.0, 50.0, 0.06), (244.0, 20.0, 34.0, 0.10)].into_iter().enumerate() {
        let b = a.sub(x, 146.0, 1.0, lean, false);
        b.house(0.0, 0.0, w, h, [rgb(62, 50, 88), rgb(74, 58, 104)][i % 2], rgb(38, 30, 60), true);
        b.poly(&[(-w * 0.34, -h - w * 0.26), (w * 0.34, -h - w * 0.26), (0.0, -h - w * 0.55)], WHITE);
    }
    a.ground(rgb(216, 222, 240));
    // The tree, with lights of both kinds.
    a.spruce(134.0, 150.0, 122.0, rgb(38, 78, 62), true);
    for i in 0..13 {
        let row = i / 4;
        let y = 62.0 + row as f32 * 24.0 + (i % 4) as f32 * 3.0;
        let x = 134.0 + ((i % 4) as f32 - 1.5) * (8.0 + row as f32 * 6.4);
        let on = 0.5 + 0.5 * (t * 2.4 + i as f32 * 1.9).sin();
        match i % 3 {
            0 => a.pumpkin(x, y + 5.0, 9.5, on),
            1 => a.bat(x, y, 12.0, (t * 7.0 + i as f32).sin(), rgb(28, 22, 44)),
            _ => {
                a.glow(x, y, 8.0, LIGHTS[i % 5]);
                a.dot(x, y, 2.6, mix(dark(LIGHTS[i % 5], 0.4), LIGHTS[i % 5], on));
            }
        }
    }
    a.star(134.0, 27.0, 9.0, (t * 1.2).sin() * 0.15, GOLD);
    // The snowman with a local tradition.
    let s = a.sub(68.0, 152.0, 1.0, (t * 1.1).sin() * 0.04, false);
    s.dot(0.0, -11.0, 13.0, rgb(238, 242, 250));
    s.dot(0.0, -30.0, 9.6, rgb(246, 248, 254));
    s.line(&[(-11.0, -16.0), (-24.0, -26.0), (-27.0, -32.0)], 1.8, WOOD);
    s.line(&[(11.0, -16.0), (23.0, -25.0 - (t * 4.0).sin() * 4.0)], 1.8, WOOD);
    for d in [-1.0, 1.0] {
        s.dot(d * 3.4, -32.0, 1.5, rgb(240, 158, 48));
        s.poly(&[(d * 3.2, -25.6), (d * 1.4, -25.6), (d * 2.3, -22.0)], WHITE);
        s.line(&[(d * 3.4, -25.8), (0.0, -25.4)], 0.9, BLACK);
    }
    s.poly(&[(-0.4, -30.6), (0.6, -28.6), (9.0, -28.4)], rgb(240, 140, 50));
    s.rect(-8.6, -23.4, 17.2, 4.0, 2.0, rgb(150, 96, 214));
    for y in [-13.0, -7.0] {
        s.dot(0.0, y, 1.3, BLACK);
    }
    // Gifts. One of them moves, more so after a press.
    let wild = if hits % 2 == 1 { 1.0 } else { 0.25 };
    a.gift(104.0, 154.0, 20.0, rgb(240, 158, 48), rgb(62, 46, 94));
    a.sub(172.0, 154.0 - (t * 9.0).sin().abs() * 5.0 * wild, 1.0, (t * 11.0).sin() * 0.12 * wild, false).gift(-12.0, 0.0, 24.0, rgb(120, 78, 176), rgb(140, 226, 130));
    a.pumpkin(200.0, 156.0, 25.0, 0.5 + 0.5 * (t * 3.0).sin());
    santa_hat(&a.sub(200.0, 139.0, 0.85, -0.12, false));
    // A sleigh with whatever was available.
    let u = (t * 0.07).fract();
    let (x, y) = (lerp(30.0..=222.0, u), 40.0 - (u * PI).sin() * 20.0);
    let dir = (u * PI).cos() * -0.22;
    for i in 0..2 {
        a.bat(x + 22.0 + i as f32 * 14.0, y - 2.0 - (t * 3.0 + i as f32).sin() * 1.6, 15.0, (t * 12.0 + i as f32).sin(), rgb(118, 92, 160));
    }
    a.line(&[(x + 8.0, y), (x + 36.0, y - 2.0)], 0.7, rgb(226, 196, 130));
    let k = a.sub(x, y, 1.0, dir, false);
    k.poly(&[(-11.0, -6.0), (9.0, -2.0), (7.0, 5.0), (-9.0, 5.0)], rgb(190, 44, 54));
    k.line(&[(-11.0, 8.0), (9.0, 8.0), (12.0, 5.0)], 1.3, GOLD);
    k.dot(-3.0, -7.0, 4.6, rgb(112, 78, 60));
    k.pumpkin(3.0, -1.0, 8.0, 1.0);
    for i in 0..24 {
        let u = (t * (0.07 + 0.05 * noise(i, 98)) + noise(i, 99)).fract();
        a.dot(14.0 + noise(i, 90) * 232.0 + (t + i as f32).sin() * 4.0, 6.0 + u * 142.0, 0.8 + noise(i, 89) * 1.1, WHITE.gamma_multiply(0.8));
    }
}

/// The old story: a town, a flute and a long line of rats.
fn hamelin(a: &Art, t: f32, hits: u32) {
    a.crescent(210.0, 26.0, 13.0, 2.7, rgb(255, 232, 170));
    a.sky(12.0, 4.0, 236.0, 40.0, 16, t);
    // Timber houses, a little crooked.
    let beams = rgb(84, 50, 40);
    for (i, (x, w, h, lean)) in [(34.0, 44.0, 60.0, 0.03), (84.0, 40.0, 74.0, -0.03), (132.0, 42.0, 56.0, 0.02), (180.0, 42.0, 70.0, -0.02), (226.0, 40.0, 58.0, -0.04)].into_iter().enumerate() {
        let b = a.sub(x, 146.0, 1.0, lean, false);
        let wall = [rgb(236, 218, 184), rgb(226, 196, 158), rgb(214, 206, 190)][i % 3];
        b.rect(-w / 2.0, -h, w, h, 0.0, wall);
        b.poly(&[(-w * 0.58, -h), (w * 0.58, -h), (0.0, -h - w * 0.62)], [rgb(150, 62, 48), rgb(122, 54, 50)][i % 2]);
        for k in [0.0, 0.5, 1.0] {
            b.line(&[(-w / 2.0, -h * k - 0.8), (w / 2.0, -h * k - 0.8)], 1.8, beams);
        }
        b.line(&[(-w / 2.0, 0.0), (-w / 2.0, -h)], 1.8, beams);
        b.line(&[(w / 2.0, 0.0), (w / 2.0, -h)], 1.8, beams);
        b.line(&[(-w / 2.0, -h * 0.5), (-w * 0.12, -h)], 1.4, beams);
        b.line(&[(w / 2.0, -h * 0.5), (w * 0.12, -h)], 1.4, beams);
        for s in [-0.24, 0.24] {
            let on = !(hits / 3 + i as u32 * 2 + u32::from(s > 0.0)).is_multiple_of(3);
            b.rect(s * w - 4.0, -h * 0.40, 8.0, 10.0, 1.0, if on { rgb(255, 206, 110) } else { rgb(70, 58, 66) });
        }
    }
    a.ground(rgb(140, 122, 112));
    for i in 0..12 {
        a.oval(28.0 + i as f32 * 18.0, 145.0 + (i % 3) as f32 * 5.0, 6.0, 2.0, 0.0, rgb(120, 104, 98));
    }
    // He walks, and the coat has two colors.
    let step = (t * 4.0).sin();
    let (x, y) = (194.0, 150.0 - step.abs() * 2.0);
    let (red, gold) = (rgb(190, 42, 48), rgb(236, 194, 70));
    for (s, c) in [(-1.0, gold), (1.0, red)] {
        a.line(&[(x, y - 24.0), (x + s * step * 7.0, y - 1.0), (x + s * step * 7.0 + 6.0, y - 0.6)], 3.6, c);
    }
    a.poly(&[(x - 11.0, y - 18.0), (x, y - 18.0), (x, y - 50.0), (x - 6.0, y - 50.0)], red);
    a.poly(&[(x, y - 18.0), (x + 11.0, y - 18.0), (x + 6.0, y - 50.0), (x, y - 50.0)], gold);
    let sway = (t * 2.0).sin() * 2.0;
    a.poly(&[(x - 5.0, y - 48.0), (x - 22.0, y - 26.0 + sway), (x - 14.0, y - 20.0 + sway), (x, y - 40.0)], dark(red, 0.25));
    a.dot(x + 1.0, y - 57.0, 7.0, rgb(240, 202, 168));
    a.poly(&[(x - 9.0, y - 59.0), (x + 11.0, y - 61.0), (x - 14.0, y - 75.0)], red);
    a.line(&[(x - 7.0, y - 68.0), (x - 20.0, y - 80.0 + sway)], 1.8, gold);
    a.dot(x + 3.6, y - 57.6, 0.9, BLACK);
    a.line(&[(x + 6.0, y - 54.0), (x + 29.0, y - 47.0 + sway * 0.6)], 2.4, rgb(214, 160, 96));
    a.line(&[(x + 4.0, y - 45.0), (x + 12.0, y - 42.0), (x + 15.0, y - 51.0)], 2.8, gold);
    a.line(&[(x + 4.0, y - 43.0), (x + 18.0, y - 40.0), (x + 22.0, y - 49.0)], 2.8, red);
    for i in 0..5 {
        let u = (t * 0.3 + i as f32 * 0.2).fract();
        let c = [gold, rgb(255, 122, 110), rgb(140, 206, 255)][i % 3];
        a.note(x + 26.0 - u * 118.0, 82.0 - (u * PI).sin() * 40.0 + (t * 3.0 + i as f32).sin() * 3.0, 11.0, c.gamma_multiply((1.0 - u).min(u * 5.0).min(1.0)));
    }
    // Every press makes one more rat follow, up to twelve.
    let n = 5 + hits % 8;
    for i in 0..n {
        let row = i % 2;
        let rx = 168.0 - i as f32 * 12.4;
        let hop = (t * 9.0 + i as f32 * 1.3).sin().max(0.0) * 3.0;
        rat(&a.sub(rx, 148.0 + row as f32 * 7.0 - hop, 0.78, 0.0, false), t + i as f32 * 0.2);
    }
}
