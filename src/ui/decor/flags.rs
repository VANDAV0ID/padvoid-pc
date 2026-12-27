//! Flags of the countries, in simple shapes and in their real proportions of colors.

use super::*;

/// A flag that is 1.5 times as wide as high, with its corner at `x`, `y`.
pub fn flag(a: &Art, theme: Theme, x: f32, y: f32, w: f32, t: f32) {
    let h = w / 1.5;
    if theme == Theme::Norway {
        a.flag(x, y, w, w * 0.04, t);
        return;
    }
    // All stripes hang between two waves.
    const N: usize = 12;
    let wave = |u: f32| (u * 5.0 - t * 3.0).sin() * u * w * 0.035;
    let band = |u: [f32; 2], v: [f32; 2], c: Color32| {
        let n = ((u[1] - u[0]) * N as f32).ceil().max(1.0) as usize;
        for i in 0..n {
            let step = |i: usize| lerp(u[0]..=u[1], i as f32 / n as f32);
            // A little overlap hides the seams.
            let (l, r) = (step(i), (step(i + 1) + 0.008).min(u[1]));
            a.poly(&[(x + l * w, y + v[0] * h + wave(l)), (x + r * w, y + v[0] * h + wave(r)), (x + r * w, y + v[1] * h + wave(r)), (x + l * w, y + v[1] * h + wave(l))], c);
        }
    };
    let at = |u: f32, v: f32| (x + u * w, y + v * h + wave(u));
    let all = |c: Color32| band([0.0, 1.0], [0.0, 1.0], c);
    let rows = |c: [Color32; 3]| {
        for (i, c) in c.into_iter().enumerate() {
            band([0.0, 1.0], [i as f32 / 3.0, (i + 1) as f32 / 3.0], c);
        }
    };
    match theme {
        Theme::Germany => rows([rgb(20, 20, 20), rgb(221, 0, 0), rgb(255, 206, 0)]),
        Theme::Russia => rows([WHITE, rgb(0, 57, 166), rgb(213, 43, 30)]),
        Theme::France => {
            for (i, c) in [rgb(0, 38, 122), WHITE, rgb(224, 36, 50)].into_iter().enumerate() {
                band([i as f32 / 3.0, (i + 1) as f32 / 3.0], [0.0, 1.0], c);
            }
        }
        Theme::Usa => {
            all(WHITE);
            for i in 0..7 {
                band([0.0, 1.0], [i as f32 * 2.0 / 13.0, (i * 2 + 1) as f32 / 13.0], rgb(178, 34, 52));
            }
            band([0.0, 0.42], [0.0, 7.0 / 13.0], rgb(44, 48, 104));
            for i in 0..12 {
                let m = at(0.06 + (i % 4) as f32 * 0.10, 0.10 + (i / 4) as f32 * 0.165);
                a.dot(m.0, m.1, w * 0.018, WHITE);
            }
        }
        Theme::Turkey => {
            all(rgb(227, 10, 23));
            let m = at(0.36, 0.5);
            a.crescent(m.0, m.1, h * 0.27, 0.0, WHITE);
            let m = at(0.58, 0.5);
            a.star(m.0, m.1, h * 0.14, -PI / 2.0, WHITE);
        }
        Theme::Sweden => {
            all(rgb(0, 106, 167));
            band([0.0, 1.0], [0.40, 0.60], rgb(254, 204, 0));
            band([0.31, 0.44], [0.0, 1.0], rgb(254, 204, 0));
        }
        Theme::SouthAfrica => {
            band([0.0, 1.0], [0.0, 0.5], rgb(224, 60, 49));
            band([0.0, 1.0], [0.5, 1.0], rgb(0, 20, 137));
            let (green, gold) = (rgb(0, 119, 73), rgb(255, 184, 28));
            let arm = |wide: f32, c: Color32| {
                band([0.40, 1.0], [0.5 - wide, 0.5 + wide], c);
                for s in [-1.0f32, 1.0] {
                    let v = |k: f32| 0.5 + s * k;
                    a.poly(&[at(0.0, v(0.5)), at(0.0, v((0.5 - wide * 1.5).max(0.0))), at(0.33, v(0.0)), at(0.40 + wide, v(0.0)), at(0.40 + wide * 0.4, v(wide)), at(wide * 0.8, v(0.5))], c);
                }
            };
            arm(0.165, WHITE);
            arm(0.10, green);
            a.poly(&[at(0.0, 0.14), at(0.29, 0.5), at(0.0, 0.86)], gold);
            a.poly(&[at(0.0, 0.23), at(0.22, 0.5), at(0.0, 0.77)], rgb(16, 16, 16));
        }
        Theme::Japan => {
            all(WHITE);
            let m = at(0.5, 0.5);
            a.dot(m.0, m.1, h * 0.30, rgb(188, 0, 45));
        }
        Theme::China => {
            all(rgb(238, 28, 37));
            let gold = rgb(255, 222, 0);
            let m = at(0.17, 0.27);
            a.star(m.0, m.1, h * 0.16, 0.0, gold);
            for (u, v) in [(0.34, 0.11), (0.41, 0.21), (0.41, 0.35), (0.34, 0.46)] {
                let m = at(u, v);
                a.star(m.0, m.1, h * 0.055, 0.4, gold);
            }
        }
        Theme::Canada => {
            all(WHITE);
            band([0.0, 0.25], [0.0, 1.0], rgb(216, 6, 33));
            band([0.75, 1.0], [0.0, 1.0], rgb(216, 6, 33));
            let m = at(0.5, 0.5);
            maple(a, m.0, m.1, h * 0.36, 0.0, rgb(216, 6, 33));
        }
        Theme::Brazil => {
            all(rgb(0, 151, 57));
            a.poly(&[at(0.09, 0.5), at(0.5, 0.11), at(0.91, 0.5), at(0.5, 0.89)], rgb(254, 221, 0));
            let m = at(0.5, 0.5);
            a.dot(m.0, m.1, h * 0.245, rgb(1, 33, 105));
            a.arc(m.0 - w * 0.02, m.1 + h * 0.36, h * 0.42, -PI / 2.0 - 0.52, -PI / 2.0 + 0.62, h * 0.045, WHITE);
        }
        _ => {}
    }
}

/// A flag on a pole that stands at `x`, `base`.
pub fn on_pole(a: &Art, theme: Theme, x: f32, base: f32, h: f32, w: f32, t: f32) {
    a.line(&[(x, base), (x, base - h)], 1.8, rgb(208, 212, 220));
    a.dot(x, base - h, 1.8, GOLD);
    flag(a, theme, x + 1.0, base - h + 2.0, w, t);
}

/// A maple leaf of radius `r`.
pub fn maple(a: &Art, x: f32, y: f32, r: f32, turn: f32, c: Color32) {
    let b = a.sub(x, y, r, turn, false);
    b.line(&[(0.0, 0.3), (0.0, 1.0)], 0.09, c);
    for s in [-1.0, 1.0] {
        let part = |p: &[(f32, f32)]| b.poly(&p.iter().map(|(x, y)| (x * s, *y)).collect::<Vec<_>>(), c);
        // The tip, the large side lobe and the small lower one.
        part(&[(0.0, -1.0), (0.17, -0.66), (0.30, -0.70), (0.22, -0.20), (0.0, 0.1)]);
        part(&[(0.12, 0.10), (0.24, -0.18), (0.56, -0.52), (0.62, -0.38), (0.84, -0.40), (0.72, -0.10)]);
        part(&[(0.0, 0.0), (0.20, -0.16), (0.72, -0.12), (0.92, 0.02), (0.42, 0.40), (0.0, 0.46)]);
        part(&[(0.0, 0.20), (0.44, 0.30), (0.50, 0.52), (0.0, 0.50)]);
    }
}
