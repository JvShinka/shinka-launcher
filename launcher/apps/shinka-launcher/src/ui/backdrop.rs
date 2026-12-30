//! The picture behind the interface: petrol depths, green light and contour lines, plus what needs
//! real pixels (the crystal and the home picture). Built once per size and layout, never per frame.
use super::{
    crystal::{EMERALD, crystal},
    skin::{self, Accent, Look, Pattern},
};
use larp_ui::{primitives::Rect, raster::Image, theme::Rgba};

fn floats(c: Rgba) -> [f32; 3] {
    [c.r, c.g, c.b].map(f32::from)
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (fade(x - ix), fade(y - iy));
    let at = |dx: i32, dy: i32| hash(ix as i32 + dx, iy as i32 + dy);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * u;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * u;
    top + (low - top) * v
}

fn height(x: f32, y: f32) -> f32 {
    noise(x * 1.5 + 3.0, y * 1.9 + 7.0) * 0.78 + noise(x * 3.1 + 11.0, y * 3.7) * 0.22
}

/// Runs `work(y, line)` for every row, split between a few threads.
pub(super) fn rows(rgba: &mut [u8], w: usize, work: impl Fn(usize, &mut [u8]) + Sync) {
    let h = rgba.len() / (w * 4);
    let workers = std::thread::available_parallelism().map_or(2, usize::from).clamp(1, 6);
    let band = h.div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        for (n, lines) in rgba.chunks_mut(band * w * 4).enumerate() {
            let work = &work;
            scope.spawn(move || {
                for (dy, line) in lines.chunks_mut(w * 4).enumerate() {
                    work(n * band + dy, line);
                }
            });
        }
    });
}

/// How strongly the chosen pattern marks a point, from 0 to 1. `x` and `y` are in window heights.
fn mark(pattern: Pattern, x: f32, y: f32, step: f32) -> f32 {
    // Distance to the nearest line of a set `cell` apart, in pixels.
    let near = |v: f32, cell: f32| (v / cell - (v / cell).round()).abs() * cell / step;
    match pattern {
        Pattern::Dots => {
            let (a, b) = (near(x, 0.03), near(y, 0.03));
            (2.1 - (a * a + b * b).sqrt()).clamp(0.0, 1.0)
        }
        Pattern::Grid => (1.0 - near(x, 0.055)).max(1.0 - near(y, 0.055)).clamp(0.0, 1.0) * 0.55,
        Pattern::Slashes => (1.6 - near(x * 0.883 + y * 0.469, 0.045)).clamp(0.0, 1.0) * 0.7,
        Pattern::Contour | Pattern::Plain => 0.0,
    }
}

pub fn landscape(width: u32, height_px: u32, look: &Look) -> Image {
    const LEVELS: f32 = 17.0;
    let (w, h) = (width.max(1) as usize, height_px.max(1) as usize);
    let mut rgba = vec![255u8; w * h * 4];
    let step = 1.0 / h as f32;
    let colors = skin::palette(look);
    let (ink, accent, tint) = (floats(colors.ink), floats(colors.accent), floats(colors.bright));
    let force = look.light.factor();
    rows(&mut rgba, w, |row, line| {
        let y = row as f32 * step;
        let above: Vec<f32> = (0..=w).map(|x| height(x as f32 * step, y)).collect();
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let v = above[x] * LEVELS;
            let below = height(x as f32 * step, y + step) * LEVELS;
            let slope = ((above[x + 1] * LEVELS - v).powi(2) + (below - v).powi(2)).sqrt().max(1e-4);
            let contour = (1.2 - (v - v.round()).abs() / slope).clamp(0.0, 1.0);
            // Light and lines gather in the upper right, a second glow rests in the lower left.
            let spot = |cx: f32, cy: f32, rx: f32, ry: f32| {
                (1.0 - (((fx - cx) / rx).powi(2) + ((y - cy) / ry).powi(2)).sqrt()).clamp(0.0, 1.0)
            };
            let (sun, low, mist) = (spot(0.93, 0.02, 0.55, 0.62).powf(1.4), spot(0.02, 0.98, 0.5, 0.55).powf(1.5), spot(0.55, 0.55, 0.9, 0.8));
            let reach = ((fx - 0.34) * 1.5).clamp(0.0, 1.0) * (1.15 - y).clamp(0.0, 1.0);
            let drawn = match look.pattern {
                Pattern::Contour => contour * if (v.round() as i32).rem_euclid(3) == 0 { 0.5 } else { 0.25 },
                other => mark(other, x as f32 * step, y, step) * 0.42,
            };
            let alpha = (drawn * reach * (0.55 + 0.45 * force)).min(1.0);
            let glow = (sun * 0.29 + low * 0.2 + mist * 0.012) * force;
            let base: [f32; 3] = std::array::from_fn(|c| ink[c] * (0.88 + 0.35 * mist) + accent[c] * glow);
            // One level of dither hides banding in the dark gradient.
            let d = hash(x as i32, row as i32) - 0.5;
            for c in 0..3 {
                line[x * 4 + c] = (base[c] + (tint[c] - base[c]) * alpha + d).round().clamp(0.0, 255.0) as u8;
            }
        }
    });
    Image { width: w as u32, height: h as u32, rgba }
}

/// Where the pixel parts go, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Scene {
    pub logo: Rect,
    /// The home panel, the height of the picture at its top, and the area it may be seen in.
    pub stage: Option<(Rect, f32, Rect)>,
    pub radius: f32,
    /// Brightness of the home picture.
    pub dim: f32,
    pub accent: Accent,
}

/// The dark side, the lit side and the edges of the crystal in the chosen color.
pub(super) fn facets(accent: Accent) -> [[f32; 3]; 3] {
    if accent == Accent::Emerald {
        return EMERALD;
    }
    let (body, high, _) = skin::accents(accent);
    let (body, high) = (floats(body).map(|v| v / 255.0), floats(high).map(|v| v / 255.0));
    [body.map(|v| v * 0.26), std::array::from_fn(|i| (body[i] + high[i]) * 0.5), high.map(|v| 0.55 + v * 0.45)]
}

pub fn compose(land: &Image, cover: &Image, scene: &Scene) -> Image {
    // Read here: the rows are painted by other threads.
    let accent = skin::accents(scene.accent).0;
    let panel = floats(skin::panel());
    let facets = facets(scene.accent);
    let light = floats(accent);
    let mut out = land.clone();
    let w = out.width as usize;
    let l = scene.logo;
    if l.w > 1.0 {
        let reach = l.w * 0.95;
        let (cx, cy) = (l.x + l.w * 0.5, l.y + l.h * 0.5);
        rows(&mut out.rgba, w, |row, line| {
            let y = row as f32 + 0.5;
            if (y - cy).abs() > reach {
                return;
            }
            for x in (cx - reach).max(0.0) as usize..((cx + reach) as usize).min(w) {
                let px = &mut line[x * 4..x * 4 + 3];
                let far = ((x as f32 - cx).powi(2) + (y - cy).powi(2)).sqrt() / reach;
                blend(px, light, (1.0 - far).clamp(0.0, 1.0).powi(2) * 0.4);
                let mut sum = [0.0f32; 4];
                for s in 0..16 {
                    let (ox, oy) = ((s % 4) as f32 / 4.0 + 0.125, (s / 4) as f32 / 4.0 + 0.125);
                    let p = crystal((x as f32 + ox - l.x) / l.w, (y - 0.5 + oy - l.y) / l.h, 1.0 / l.w, facets);
                    sum = std::array::from_fn(|c| sum[c] + p[c] * if c < 3 { p[3] } else { 1.0 });
                }
                if sum[3] > 0.0 {
                    blend(px, [0, 1, 2].map(|c| sum[c] / sum[3] * 255.0), sum[3] / 16.0);
                }
            }
        });
    }
    if let Some((r, tall, seen)) = scene.stage {
        let (cw, ch) = (cover.width as f32, cover.height as f32);
        // Fill the picture area, keeping the proportions and a little more of the upper part.
        let k = (r.w / cw).max(tall / ch);
        let (sx, sy) = ((cw - r.w / k) * 0.5, (ch - tall / k) * 0.4);
        rows(&mut out.rgba, w, |row, line| {
            let y = row as f32 + 0.5;
            if y < r.y.max(seen.y) || y >= r.bottom().min(seen.bottom()) {
                return;
            }
            for x in r.x.max(0.0) as usize..(r.right() as usize).min(w) {
                let fx = x as f32 + 0.5;
                let (dx, dy) = ((r.x + scene.radius - fx).max(fx - r.right() + scene.radius), (r.y + scene.radius - y).max(y - r.bottom() + scene.radius));
                let edge = if dx > 0.0 && dy > 0.0 { scene.radius - (dx * dx + dy * dy).sqrt() + 0.5 } else { 1.0 };
                let edge = edge.clamp(0.0, 1.0);
                let px = &mut line[x * 4..x * 4 + 3];
                blend(px, panel, edge * 0.9);
                let t = (y - r.y) / tall;
                if t < 1.0 {
                    let color = sample(cover, sx + (fx - r.x) / k, sy + (y - r.y) / k, 1.0 / k);
                    // Dusk: darker toward the edges, so the light on the page is the buttons'.
                    let side = ((fx - r.x) / r.w - 0.5).abs() * 2.0;
                    let dim = 0.74 - 0.30 * side.powi(3) - 0.12 * (1.0 - t * 3.0).max(0.0);
                    let color = color.map(|v| (255.0 * (v / 255.0).powf(1.25) * dim * scene.dim).min(255.0));
                    // The picture melts into the panel, so the title is always readable.
                    let melt = 1.0 - ((t - 0.42) / 0.55).clamp(0.0, 1.0);
                    blend(px, color, edge * melt * melt * (3.0 - 2.0 * melt));
                }
            }
        });
    }
    out
}

/// A quick copy at another size, for while the window is being resized.
pub fn stretch(from: &Image, width: u32, height: u32) -> Image {
    let (w, h) = (width.max(1) as usize, height.max(1) as usize);
    let mut rgba = vec![255u8; w * h * 4];
    rows(&mut rgba, w, |row, line| {
        let y = row * from.height as usize / h * from.width as usize;
        for (x, px) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let at = (y + x * from.width as usize / w) * 4;
            px.copy_from_slice(&from.rgba[at..at + 4]);
        }
    });
    Image { width: w as u32, height: h as u32, rgba }
}

fn blend(px: &mut [u8], color: [f32; 3], a: f32) {
    for c in 0..3 {
        px[c] = (px[c] as f32 + (color[c] - px[c] as f32) * a).round().clamp(0.0, 255.0) as u8;
    }
}

/// Bilinear, averaged over the `step` source pixels one output pixel covers.
fn sample(img: &Image, x: f32, y: f32, step: f32) -> [f32; 3] {
    let n = (step.ceil() as i32).clamp(1, 4);
    let mut out = [0.0; 3];
    for j in 0..n {
        for i in 0..n {
            let at = |v: f32, i: i32, max: u32| (v + ((i as f32 + 0.5) / n as f32 - 0.5) * step - 0.5).clamp(0.0, max as f32 - 1.0);
            let (px, py) = (at(x, i, img.width), at(y, j, img.height));
            let (x0, y0) = (px as u32, py as u32);
            let (fx, fy) = (px - x0 as f32, py - y0 as f32);
            for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                let p = (((y0 + dy).min(img.height - 1) * img.width + (x0 + dx).min(img.width - 1)) * 4) as usize;
                for c in 0..3 {
                    out[c] += img.rgba[p + c] as f32 * k / (n * n) as f32;
                }
            }
        }
    }
    out
}
