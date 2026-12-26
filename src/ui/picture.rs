//! Turns egui's output into a picture without a window, so that drawings can be looked at after a
//! test run: `PADVOID_PICTURES=<folder> cargo test pictures -- --ignored`

use eframe::egui::*;
use std::path::PathBuf;

/// Draws `ui` on a plain background and returns it as rows of RGB bytes.
pub fn render(size: [usize; 2], zoom: f32, frames: usize, mut ui: impl FnMut(&mut Ui)) -> Vec<u8> {
    let ctx = Context::default();
    super::theme::install_fonts(&ctx);
    ctx.set_zoom_factor(1.0);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(size[0] as f32, size[1] as f32) / zoom);
    let mut atlas: Vec<Color32> = Vec::new();
    let mut atlas_size = [1, 1];
    let mut pixels = vec![[0.0f32; 3]; size[0] * size[1]];
    for frame in 0..frames.max(2) {
        let mut input = RawInput { screen_rect: Some(screen), time: Some(frame as f64 / 60.0), ..Default::default() };
        if let Some(v) = input.viewports.get_mut(&ViewportId::ROOT) {
            v.native_pixels_per_point = Some(zoom);
        }
        let mut out = ctx.run_ui(input, &mut ui);
        for (id, deltas) in &out.textures_delta.set {
            if *id != TextureId::default() {
                continue;
            }
            for delta in deltas {
                let ImageData::Color(image) = &delta.image;
                let width = image.resolution()[0];
                match delta.pos {
                    None => {
                        atlas_size = image.resolution();
                        atlas = image.pixels().to_vec();
                    }
                    Some([x, y]) => {
                        for (row, line) in image.pixels().chunks(width).enumerate() {
                            let at = (y + row) * atlas_size[0] + x;
                            atlas[at..at + line.len()].copy_from_slice(line);
                        }
                    }
                }
            }
        }
        out.textures_delta.clear();
        if frame + 1 < frames.max(2) {
            continue;
        }
        for c in ctx.tessellate(out.shapes, out.pixels_per_point) {
            let epaint::Primitive::Mesh(mesh) = c.primitive else { continue };
            // Pictures other than the font are left out.
            if mesh.texture_id == TextureId::default() {
                draw(&mesh, c.clip_rect, zoom, size, &mut pixels, &atlas, atlas_size);
            }
        }
    }
    pixels.iter().flatten().map(|v| v.round().clamp(0.0, 255.0) as u8).collect()
}

fn draw(m: &Mesh, clip: Rect, zoom: f32, size: [usize; 2], out: &mut [[f32; 3]], atlas: &[Color32], atlas_size: [usize; 2]) {
    let limit = |v: f32, n: usize| (v * zoom).round().clamp(0.0, n as f32);
    let (x0, x1) = (limit(clip.left(), size[0]), limit(clip.right(), size[0]));
    let (y0, y1) = (limit(clip.top(), size[1]), limit(clip.bottom(), size[1]));
    for t in m.indices.as_chunks::<3>().0 {
        let v = [t[0], t[1], t[2]].map(|i| m.vertices[i as usize]);
        let p = v.map(|v| v.pos * zoom);
        let area = (p[1] - p[0]).x * (p[2] - p[0]).y - (p[1] - p[0]).y * (p[2] - p[0]).x;
        if area.abs() < 1e-6 {
            continue;
        }
        let low = |f: fn(&Pos2) -> f32| p.iter().map(f).fold(f32::MAX, f32::min);
        let high = |f: fn(&Pos2) -> f32| p.iter().map(f).fold(f32::MIN, f32::max);
        let (left, right) = (low(|p| p.x).floor().max(x0) as usize, high(|p| p.x).ceil().min(x1) as usize);
        let (top, bottom) = (low(|p| p.y).floor().max(y0) as usize, high(|p| p.y).ceil().min(y1) as usize);
        let c = v.map(|v| v.color.to_array().map(f32::from));
        for y in top..bottom {
            for x in left..right {
                let q = pos2(x as f32 + 0.5, y as f32 + 0.5);
                let side = |a: Pos2, b: Pos2| ((b - a).x * (q - a).y - (b - a).y * (q - a).x) / area;
                let w = [side(p[1], p[2]), side(p[2], p[0]), side(p[0], p[1])];
                // Pixels on a shared edge belong to one of the two triangles.
                if w.iter().zip([(p[1], p[2]), (p[2], p[0]), (p[0], p[1])]).any(|(w, (a, b))| *w < 0.0 || *w == 0.0 && (a.y > b.y) == (area > 0.0)) {
                    continue;
                }
                let mix = |f: [f32; 3]| f[0] * w[0] + f[1] * w[1] + f[2] * w[2];
                let u = mix(v.map(|v| v.uv.x)) * atlas_size[0] as f32 - 0.5;
                let t = mix(v.map(|v| v.uv.y)) * atlas_size[1] as f32 - 0.5;
                let texel = |x: f32, y: f32| {
                    let x = x.clamp(0.0, atlas_size[0] as f32 - 1.0) as usize;
                    let y = y.clamp(0.0, atlas_size[1] as f32 - 1.0) as usize;
                    atlas[y * atlas_size[0] + x].to_array().map(|v| f32::from(v) / 255.0)
                };
                let (fu, ft) = (u - u.floor(), t - t.floor());
                let (a, b) = (texel(u.floor(), t.floor()), texel(u.floor() + 1.0, t.floor()));
                let (d, e) = (texel(u.floor(), t.floor() + 1.0), texel(u.floor() + 1.0, t.floor() + 1.0));
                let tex = |i: usize| (a[i] * (1.0 - fu) + b[i] * fu) * (1.0 - ft) + (d[i] * (1.0 - fu) + e[i] * fu) * ft;
                let alpha = mix(c.map(|c| c[3])) / 255.0 * tex(3);
                let to = &mut out[y * size[0] + x];
                for i in 0..3 {
                    to[i] = to[i] * (1.0 - alpha) + mix(c.map(|c| c[i])) * tex(i);
                }
            }
        }
    }
}

/// Where to put the pictures, if someone wants to look at them.
pub fn folder() -> Option<PathBuf> {
    std::env::var_os("PADVOID_PICTURES").map(PathBuf::from)
}

pub fn save(name: &str, size: [usize; 2], rgb: &[u8]) {
    let Some(folder) = folder() else { return };
    let mut file = format!("P6 {} {} 255\n", size[0], size[1]).into_bytes();
    file.extend(rgb);
    std::fs::write(folder.join(format!("{name}.ppm")), file).unwrap();
}
