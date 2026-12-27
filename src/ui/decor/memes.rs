//! Scenes for the memes. Everything in them is our own.

use super::icons::*;
use super::shapes::*;
use super::*;

pub fn scene(a: &Art, theme: Theme, t: f32, hits: u32) -> bool {
    match theme {
        Theme::DrumBeforeDawn => drum_before_dawn(a, t, hits),
        Theme::LebronJames => court(a, t, hits),
        Theme::KanyeWest => studio(a, t, hits),
        Theme::PirateNight => pirates(a, t, hits),
        Theme::NileCrocodile => nile(a, t, hits),
        Theme::SwampLife => swamp(a, t, hits),
        _ => return false,
    }
    true
}

/// A village at 4 am. Every press switches on a light.
fn drum_before_dawn(a: &Art, t: f32, hits: u32) {
    a.sky(14.0, 4.0, 232.0, 60.0, 26, t);
    a.crescent(206.0, 34.0, 17.0, 2.6, rgb(255, 232, 176));
    a.peaks(142.0, &[(60.0, 62.0, 52.0), (196.0, 60.0, 44.0)], rgb(38, 28, 34), None);
    a.ground(rgb(66, 46, 34));
    for (i, (x, w)) in [(30.0, 30.0), (68.0, 34.0), (196.0, 34.0), (232.0, 28.0)].into_iter().enumerate() {
        a.house(x, 142.0, w, 24.0, rgb(112, 78, 54), rgb(70, 42, 34), hits % 5 > i as u32);
    }
    // Lanterns between the houses.
    let rope: Vec<(f32, f32)> = (0..=16).map(|i| i as f32 / 16.0).map(|u| (26.0 + u * 208.0, 72.0 + (u * PI).sin() * 14.0)).collect();
    a.line(&rope, 1.0, rgb(120, 92, 70));
    for i in 1..6 {
        let (x, y) = rope[i * 16 / 6];
        lantern(&a.sub(x, y + 9.0, 0.62, (t * 1.3 + i as f32).sin() * 0.10, false), LIGHTS[i % 2]);
    }
    // The drum itself, with rings of sound.
    let beat = (t * 1.5).fract();
    for i in 0..3 {
        let r = 24.0 + (beat + i as f32 * 0.33) % 1.0 * 32.0;
        let k = 1.0 - (r - 24.0) / 32.0;
        for g in [PI, 0.0] {
            a.arc(130.0, 112.0, r, g - 0.55, g + 0.55, 1.8, rgb(255, 178, 84).gamma_multiply(k * 0.8));
        }
    }
    drum(&a.sub(130.0, 122.0, 3.1, 0.0, false), if beat < 0.5 { beat * 2.0 } else { 2.0 - beat * 2.0 });
    for (i, x) in [98.0, 130.0, 162.0].into_iter().enumerate() {
        if (t * 1.5 % 4.0) as usize > i {
            a.text(x, 62.0 - i as f32 * 7.0, 13.0 + i as f32 * 2.0, "BAM", rgb(255, 208, 130));
        }
    }
}

/// A hall, a ball on its way and a crown above it.
fn court(a: &Art, t: f32, hits: u32) {
    let (purple, gold) = (rgb(94, 44, 142), rgb(253, 185, 39));
    // The crowd.
    a.rect(14.0, 52.0, 232.0, 66.0, 8.0, rgb(40, 22, 62));
    for i in 0..90 {
        let c = [purple, gold, WHITE, rgb(150, 110, 200)][i as usize % 4];
        let jump = (t * 4.0 + i as f32 * 1.3).sin().max(0.0) * 1.6;
        a.dot(20.0 + (i % 18) as f32 * 13.0 + noise(i, 41) * 4.0, 60.0 + (i / 18) as f32 * 12.0 - jump, 2.6, c.gamma_multiply(0.42));
    }
    for (x, c, n) in [(48.0, gold, "23"), (78.0, purple, "6")] {
        a.poly(&[(x - 11.0, 4.0), (x + 11.0, 4.0), (x + 11.0, 32.0), (x, 39.0), (x - 11.0, 32.0)], c);
        a.text(x, 18.0, 14.0, n, if c == gold { purple } else { gold });
    }
    a.ground(rgb(196, 134, 76));
    a.arc_oval_at(188.0, 149.0, 40.0, 7.0, 1.4, WHITE);
    a.line(&[(40.0, 146.0), (220.0, 146.0)], 1.2, WHITE.gamma_multiply(0.6));
    // The board counts two points for each press.
    a.rect(106.0, 6.0, 60.0, 28.0, 4.0, rgb(16, 12, 24));
    a.text(136.0, 13.0, 8.0, "THE KING", gold);
    a.text(136.0, 25.0, 13.0, &format!("{:03}", hits * 2 % 1000), rgb(255, 96, 72));
    // The basket from the side.
    a.line(&[(240.0, 148.0), (240.0, 70.0), (222.0, 58.0)], 4.0, rgb(92, 96, 112));
    a.rect(218.0, 32.0, 4.0, 40.0, 1.0, WHITE);
    let rim = 66.0;
    let u = (t * 0.55).fract();
    let sag = if (0.62..0.74).contains(&u) { 3.0 } else { 0.0 };
    for i in 0..5 {
        let x = 196.0 + i as f32 * 5.0;
        a.line(&[(x, rim), (lerp(x..=206.0, 0.35), rim + 17.0 + sag)], 0.8, WHITE);
    }
    a.line(&[(199.0, rim + 8.0), (213.0, rim + 8.0)], 0.7, WHITE);
    a.line(&[(194.0, rim), (218.0, rim)], 2.4, rgb(255, 96, 40));
    // Up, through the net and back over the floor.
    let (x, y) = if u < 0.6 {
        let k = u / 0.6;
        (lerp(62.0..=206.0, k), 112.0 - 46.0 * k - (k * PI).sin() * 38.0)
    } else if u < 0.78 {
        (206.0, 66.0 + ((u - 0.6) / 0.18).powi(2) * 74.0)
    } else {
        let k = (u - 0.78) / 0.22;
        (206.0 - k * 60.0, 140.0 - (k * PI * 2.0).sin().abs() * 20.0 * (1.0 - k))
    };
    icon(&a.sub(x, y, 0.92, t * 3.0, false), Theme::LebronJames, 0, t);
    // Chalk in the air.
    for i in 0..26 {
        let k = (t * 0.22 + noise(i, 44)).fract();
        a.dot(60.0 + (noise(i, 45) - 0.5) * 70.0 * (0.3 + k), 130.0 - k * 62.0, 1.0 + 2.6 * k, WHITE.gamma_multiply((1.0 - k) * 0.35));
    }
    a.crown(60.0, 100.0 + (t * 1.6).sin() * 3.0, 40.0, gold);
}

/// A sunset behind the record of the year. It may still change.
fn studio(a: &Art, t: f32, hits: u32) {
    for (r, c) in [(64.0, rgb(92, 32, 26)), (54.0, rgb(148, 54, 32)), (44.0, rgb(214, 86, 40)), (34.0, rgb(255, 142, 66)), (24.0, rgb(255, 196, 120))] {
        a.dot(130.0, 74.0, r, c);
    }
    let ink = rgb(30, 16, 14);
    a.peaks(142.0, &[(38.0, 44.0, 42.0), (92.0, 50.0, 30.0), (176.0, 60.0, 36.0), (226.0, 36.0, 50.0)], ink, None);
    a.ground(rgb(70, 40, 30));
    // Bars of an equalizer. Every press shakes them.
    for i in 0..22 {
        let h = 6.0 + 26.0 * ((t * (2.0 + noise(i, 51) * 3.0) + i as f32 * 0.8 + hits as f32 * 1.7).sin() * 0.5 + 0.5) * (0.4 + 0.6 * noise(i, 52));
        a.rect(21.0 + i as f32 * 10.0, 134.0 - h, 6.0, h, 1.5, mix(rgb(255, 122, 48), rgb(255, 214, 150), i as f32 / 22.0));
    }
    // The turntable.
    a.rect(74.0, 116.0, 112.0, 30.0, 5.0, rgb(228, 208, 180));
    a.rect(74.0, 134.0, 112.0, 12.0, 4.0, rgb(196, 172, 142));
    a.oval(122.0, 122.0, 38.0, 8.0, 0.0, rgb(24, 20, 22));
    a.oval(122.0, 121.0, 26.0, 5.2, 0.0, rgb(48, 40, 44));
    a.oval(122.0, 121.0, 12.0, 2.6, 0.0, rgb(255, 122, 48));
    let g = t * 3.0;
    a.line(&[(122.0 + g.cos() * 13.0, 121.0 + g.sin() * 2.8), (122.0 + g.cos() * 34.0, 121.6 + g.sin() * 6.8)], 1.2, rgb(110, 98, 104));
    a.dot(174.0, 121.0, 4.0, rgb(92, 80, 72));
    a.line(&[(174.0, 119.0), (168.0, 112.0), (146.0, 119.0 + (t * 6.0).sin() * 0.4)], 2.0, rgb(120, 106, 96));
    for i in 0..5 {
        a.dot(88.0 + i as f32 * 9.0, 140.0, 2.2, if hits as usize % 5 == i { rgb(255, 92, 60) } else { rgb(110, 92, 78) });
    }
    // Two stacks of records that never got released.
    for (x, n) in [(34.0, 6), (218.0, 4)] {
        for i in 0..n {
            let c = [rgb(206, 92, 52), rgb(236, 206, 164), rgb(120, 58, 42), rgb(244, 160, 84)][(i + x as usize) % 4];
            a.rect(x - 18.0 + (i as f32 * 1.7).sin() * 2.0, 142.0 - i as f32 * 5.0, 36.0, 4.4, 1.0, c);
        }
    }
    icon(&a.sub(34.0, 96.0 + (t * 1.4).sin() * 2.0, 1.5, -0.1, false), Theme::KanyeWest, 1, t);
}

/// A ship at night, a chest on a skerry.
fn pirates(a: &Art, t: f32, hits: u32) {
    a.sky(12.0, 4.0, 236.0, 70.0, 28, t);
    let moon = rgb(250, 226, 160);
    a.glow(62.0, 46.0, 46.0, moon);
    a.dot(62.0, 46.0, 23.0, moon);
    for (x, y, r) in [(54.0, 40.0, 4.0), (70.0, 52.0, 5.5), (66.0, 36.0, 2.5)] {
        a.dot(x, y, r, dark(moon, 0.14));
    }
    let sea = [rgb(20, 34, 62), rgb(16, 28, 52), rgb(12, 22, 42)];
    a.waves(10.0, 122.0, 240.0, 2.4, t * 1.1, 8.0, sea[0]);
    a.rect(6.0, 122.0, 248.0, 34.0, 12.0, sea[0]);
    // The ship rolls in the waves.
    let s = a.sub(148.0, 126.0 + (t * 1.1).sin() * 2.0, 1.0, (t * 0.8).sin() * 0.045, false);
    let (hull, trim) = (rgb(46, 32, 34), rgb(196, 150, 70));
    for (x, h) in [(-30.0, 78.0), (2.0, 94.0), (32.0, 70.0)] {
        s.line(&[(x, -8.0), (x, -h)], 2.2, rgb(88, 62, 46));
        let blow = 5.0 + (t * 1.7 + x).sin() * 1.6;
        for (k, w) in [(0.94, 10.0), (0.60, 14.0)] {
            let (top, low) = (-h * k, -h * k + h * 0.29);
            s.poly(&[(x - w, top), (x + w, top), (x + w + blow, (top + low) / 2.0), (x + w, low), (x - w, low), (x - w + blow * 0.7, (top + low) / 2.0)], rgb(30, 28, 38));
            s.line(&[(x - w, top), (x + w, top)], 1.4, rgb(120, 88, 60));
        }
    }
    skull(&s.sub(4.6, -44.0, 0.85, 0.0, false));
    s.poly(&[(2.0, -94.0), (20.0 + (t * 5.0).sin(), -100.0), (2.0, -103.0)], rgb(190, 32, 40));
    s.poly(&[(-58.0, -22.0), (-40.0, -12.0), (44.0, -12.0), (62.0, -20.0), (44.0, 14.0), (-40.0, 14.0)], hull);
    s.line(&[(-56.0, -20.0), (-40.0, -11.0), (44.0, -11.0), (60.0, -18.0)], 1.8, trim);
    s.line(&[(60.0, -18.0), (80.0, -32.0)], 2.0, rgb(88, 62, 46));
    for i in 0..5 {
        s.rect(-34.0 + i as f32 * 16.0, -4.0, 7.0, 6.0, 1.0, rgb(255, 190, 90).gamma_multiply(0.75 + 0.25 * (t * 3.0 + i as f32).sin()));
    }
    for (i, c) in sea.into_iter().enumerate() {
        let y = 136.0 + i as f32 * 7.0;
        a.waves(10.0, y, 240.0, 2.2, -t * (1.2 + i as f32 * 0.3) + i as f32, 7.0, c);
        a.waves(10.0, y - 4.0, 240.0, 2.2, -t * (1.2 + i as f32 * 0.3) + i as f32, 0.8, rgb(120, 150, 200).gamma_multiply(0.5));
    }
    // The chest opens with every second press.
    a.oval(46.0, 151.0, 38.0, 9.0, 0.0, rgb(70, 70, 82));
    let open = hits % 2 == 1;
    let c = a.sub(46.0, 146.0, 1.0, 0.0, false);
    if open {
        c.glow(0.0, -16.0, 40.0, GOLD);
        c.sub(-14.0, -14.0, 1.0, -0.9, false).rect(0.0, -9.0, 28.0, 9.0, 4.0, rgb(112, 66, 36));
        for i in 0..7 {
            coin(&c.sub(-10.0 + i as f32 * 3.4, -15.0 - noise(i, 47) * 4.0, 0.42, 0.0, false), GOLD, t + i as f32);
        }
    } else {
        c.rect(-14.0, -24.0, 28.0, 12.0, 5.0, rgb(112, 66, 36));
    }
    c.rect(-14.0, -15.0, 28.0, 15.0, 1.0, rgb(134, 80, 44));
    c.rect(-14.0, -15.0, 28.0, 2.0, 0.0, trim);
    c.rect(-2.6, -15.0, 5.2, 6.0, 1.0, trim);
}

/// Low water, high patience.
fn nile(a: &Art, t: f32, hits: u32) {
    a.dot(206.0, 40.0, 17.0, rgb(255, 214, 110));
    a.glow(206.0, 40.0, 40.0, rgb(255, 214, 110));
    // Two old ones, half in the shade.
    for (x, h) in [(74.0, 66.0), (130.0, 46.0)] {
        a.poly(&[(x - h * 0.8, 112.0), (x + h * 0.8, 112.0), (x, 112.0 - h)], rgb(222, 178, 104));
        a.poly(&[(x + h * 0.18, 112.0), (x + h * 0.8, 112.0), (x, 112.0 - h)], rgb(176, 134, 78));
    }
    a.rect(8.0, 110.0, 244.0, 12.0, 6.0, rgb(196, 160, 92));
    a.palm(214.0, 114.0, 56.0, t);
    a.palm(24.0, 116.0, 62.0, t + 1.0);
    let water = rgb(28, 112, 116);
    a.rect(6.0, 118.0, 248.0, 40.0, 14.0, water);
    for i in 0..4 {
        a.waves(16.0, 124.0 + i as f32 * 8.0, 228.0, 1.2, t * (1.0 + i as f32 * 0.2) + i as f32 * 2.0, 1.0, rgb(130, 214, 204).gamma_multiply(0.55));
    }
    // Long, green and not in a hurry.
    let c = a.sub(118.0, 132.0 + (t * 1.3).sin() * 1.4, 1.0, 0.0, false);
    let (green, belly) = (rgb(84, 170, 78), rgb(206, 224, 140));
    let tail: Vec<(f32, f32)> = (0..=8).map(|i| i as f32 / 8.0).map(|u| (-26.0 - u * 56.0, 2.0 + (t * 2.4 - u * 4.0).sin() * 5.0 * u)).collect();
    for (i, w) in tail.windows(2).enumerate() {
        c.line(w, 13.0 - i as f32 * 1.4, green);
    }
    c.oval(0.0, 2.0, 40.0, 11.0, 0.0, green);
    c.oval(2.0, 7.0, 34.0, 6.0, 0.0, belly);
    for i in 0..8 {
        let x = -34.0 + i as f32 * 8.6;
        c.poly(&[(x - 4.0, -5.6 - (4.0 - (i as f32 - 4.0).abs()) * 0.8), (x + 4.0, -5.6 - (4.0 - (i as f32 - 4.0).abs()) * 0.8), (x, -13.0 - (4.0 - (i as f32 - 4.0).abs()) * 0.7)], dark(green, 0.22));
    }
    let snap = if hits % 2 == 1 { 0.5 + 0.5 * (t * 16.0).sin() } else { (t * 0.9).sin().max(0.0) };
    crocodile_head(&c.sub(42.0, -4.0, 2.5, -0.04, false), snap);
    // The bird pays no rent.
    let b = c.sub(-10.0, -18.0 - (t * 5.0).sin().max(0.0) * 2.0, 0.8, 0.0, false);
    b.oval(0.0, 0.0, 6.0, 4.4, 0.0, WHITE);
    b.dot(5.0, -4.6, 3.0, WHITE);
    b.dot(6.0, -5.0, 0.7, BLACK);
    b.poly(&[(7.6, -5.4), (12.0, -4.0), (7.6, -3.4)], rgb(255, 160, 50));
    b.line(&[(0.0, 4.0), (0.0, 7.6)], 0.9, rgb(255, 160, 50));
    a.rect(8.0, 144.0, 244.0, 13.0, 6.5, dark(water, 0.12));
    a.waves(16.0, 145.0, 228.0, 1.3, -t * 1.4, 1.2, rgb(150, 226, 216).gamma_multiply(0.7));
    for i in 0..3 {
        let u = (t * 0.25 + i as f32 * 0.33).fract();
        let c = [rgb(255, 214, 92), rgb(130, 226, 92), rgb(120, 206, 255)][i];
        a.note(176.0 + u * 34.0 + (t * 2.0 + i as f32).sin() * 4.0, 104.0 - u * 62.0, 11.0, c.gamma_multiply((1.0 - u) * 1.2));
    }
}

/// Fog, frogs and a mail boat that nearly made it.
fn swamp(a: &Art, t: f32, hits: u32) {
    let far = rgb(46, 66, 36);
    a.dot(200.0, 40.0, 16.0, rgb(232, 236, 170).gamma_multiply(0.75));
    for (x, h) in [(22.0, 104.0), (62.0, 84.0), (168.0, 90.0), (236.0, 112.0)] {
        a.line(&[(x, 146.0), (x + 3.0, 146.0 - h * 0.5), (x - 2.0, 146.0 - h)], 8.0, far);
        for (k, s) in [(0.62, 1.0), (0.80, -1.0)] {
            a.line(&[(x, 146.0 - h * k), (x + s * 20.0, 134.0 - h * k)], 3.4, far);
            // Moss hangs from the branches.
            for i in 0..3 {
                let m = x + s * (8.0 + i as f32 * 5.0);
                a.line(&[(m, 140.0 - h * k - i as f32 * 2.0), (m + (t + m).sin(), 154.0 - h * k + noise(i, 61) * 5.0)], 2.0, rgb(84, 112, 52));
            }
        }
    }
    let mud = rgb(74, 84, 42);
    a.ground(mud);
    a.oval(130.0, 149.0, 104.0, 10.0, 0.0, rgb(92, 106, 50));
    // A hut on legs, with smoke.
    for x in [84.0, 112.0] {
        a.line(&[(x, 146.0), (x + 2.0, 112.0)], 3.4, WOOD);
    }
    a.sub(98.0, 114.0, 1.0, 0.05, false).house(0.0, 0.0, 44.0, 30.0, rgb(140, 100, 62), rgb(96, 128, 54), true);
    for i in 0..4 {
        let u = (t * 0.16 + i as f32 * 0.25).fract();
        a.dot(114.0 + (t + i as f32).sin() * 3.0 + u * 12.0, 72.0 - u * 48.0, 3.0 + u * 6.0, rgb(200, 206, 190).gamma_multiply((1.0 - u) * 0.35));
    }
    a.line(&[(108.0, 92.0), (108.0, 76.0)], 5.0, rgb(92, 70, 52));
    toadstool(&a.sub(212.0, 136.0, 1.5, 0.05, false), rgb(196, 122, 60));
    toadstool(&a.sub(228.0, 142.0, 0.9, -0.1, false), rgb(186, 86, 62));
    // The sign and the boat.
    a.line(&[(40.0, 148.0), (40.0, 118.0)], 3.0, WOOD);
    let s = a.sub(40.0, 114.0, 1.0, -0.08, false);
    s.rect(-24.0, -9.0, 48.0, 17.0, 2.0, rgb(168, 126, 80));
    s.text(0.0, -0.4, 9.5, "NO MAIL", rgb(60, 40, 26));
    // Two frogs take turns. The mud makes bubbles.
    let jump = (t * 1.1).fract();
    let up = if jump < 0.4 { (jump / 0.4 * PI).sin() } else { 0.0 };
    for (x, y) in [(150.0, 150.0), (186.0, 154.0)] {
        a.oval(x, y, 17.0, 4.6, 0.0, rgb(88, 156, 70));
        a.poly(&[(x, y), (x + 17.0, y - 3.0), (x + 17.0, y + 3.0)], rgb(92, 106, 50));
    }
    let first = ((t * 1.1) as u32).is_multiple_of(2);
    let puffed = (t * 3.0).sin().max(0.0);
    frog(&a.sub(150.0, 141.0 - if first { up * 26.0 } else { 0.0 }, 1.1, 0.0, false), if first { 0.0 } else { puffed });
    frog(&a.sub(186.0, 146.0 - if first { 0.0 } else { up * 26.0 }, 0.95, 0.0, true), if first { puffed } else { 0.0 });
    for i in 0..5 {
        let u = (t * 0.5 + noise(i, 63) + hits as f32 * 0.21).fract();
        let x = 66.0 + i as f32 * 30.0;
        let r = u * 4.4;
        a.p.circle_stroke(a.at(x, 156.0 - u * 3.0), r * a.scale, Stroke::new(1.2 * a.scale, rgb(170, 186, 96).gamma_multiply(1.0 - u)));
    }
    for i in 0..6 {
        let g = t * (0.5 + noise(i, 64)) + i as f32;
        let on = 0.5 + 0.5 * (t * 2.4 + i as f32 * 2.0).sin();
        a.dot(130.0 + g.cos() * 90.0, 92.0 + (g * 1.7).sin() * 30.0, 1.6, rgb(226, 255, 120).gamma_multiply(0.25 + 0.7 * on));
    }
}

impl Art<'_> {
    /// A flat ring on the floor.
    pub fn arc_oval_at(&self, x: f32, y: f32, rx: f32, ry: f32, width: f32, c: Color32) {
        self.sub(x, y, 1.0, 0.0, false).arc_oval(rx, ry, 0.0, 0.0, TAU, width, c);
    }
}
