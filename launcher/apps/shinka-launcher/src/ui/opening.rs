//! What the opening looks like at any instant: the crystal comes together, a frame grows out of it
//! and the first page appears, in one of three ways. Pure drawing data, so the
//! same instant always gives the same picture. The window that shows it is in `opening.rs`.
use super::{
    canvas::quad,
    crystal::crystal,
    skin::{self, Look},
};
use larp_ui::{
    primitives::{FramePacket, Kind, OutputSpec, QuadInstance, SLOT_MIDDLE, pack_radius},
    raster::Image,
    theme::Rgba,
};

/// How the first page appears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Way {
    /// A few rays leave the crystal and the page follows them from left to right.
    #[default]
    Crystal,
    /// The two slashes of the name part and leave the page between them.
    Slash,
    /// A ring of light uncovers the page.
    Wave,
}

impl Way {
    pub const ALL: [Self; 3] = [Self::Crystal, Self::Slash, Self::Wave];
    pub fn title(self) -> &'static str {
        match self {
            Self::Crystal => "Cristal",
            Self::Slash => "Corte",
            Self::Wave => "Onda",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Self::Crystal => "O cristal solta alguns raios e a tela cresce a partir dele.",
            Self::Slash => "As duas barras do logo se abrem e mostram a tela.",
            Self::Wave => "Um anel de luz sai do cristal e revela a tela.",
        }
    }
}

/// The crystal comes together.
pub const GATHER: f32 = 0.24;
/// From the first ray inside the frame to the finished page.
pub const BURST: f32 = 0.78;
const GROW: (f32, f32) = (0.05, 0.50);
const SHATTER: f32 = 0.24;
const REVEAL: (f32, f32) = (SHATTER, 0.70);

/// One picture of the crystal per 180 Hz refresh.
const CELLS_IN: usize = 44;
const CELLS_OUT: usize = 44;
const COLUMNS: usize = 11;

const HALO: usize = 20;
const RAYS: usize = 26;
const CHIPS: usize = 10;

/// Window pixels: left, top, right, bottom.
pub type Area = [u32; 4];

#[derive(Clone)]
pub struct Stage {
    pub w: u32,
    pub h: u32,
    pub scale: f32,
    way: Way,
    ink: Rgba,
    accent: Rgba,
    bright: Rgba,
}

/// Where the opening is. `since` counts from the start, `burst` from the moment the page is ready.
#[derive(Clone, Copy, Debug, Default)]
pub struct At {
    pub since: f32,
    pub burst: Option<f32>,
}

/// What lies under the drawn shapes.
#[derive(Default)]
pub struct Under {
    /// Filled with the ink of the theme.
    pub ink: Vec<Area>,
    /// Taken from the finished background.
    pub page: Vec<Area>,
    /// A cell of the sheet and where it goes.
    pub cell: Option<(Area, (u32, u32))>,
}

fn ease(from: f32, to: f32, t: f32) -> f32 {
    let x = ((t - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn out(from: f32, to: f32, t: f32) -> f32 {
    1.0 - (1.0 - ((t - from) / (to - from)).clamp(0.0, 1.0)).powi(3)
}
/// A fixed "random" number from 0 to 1.
fn pick(i: usize, salt: u32) -> f32 {
    let mut h = (i as u32 + 1).wrapping_mul(0x9E37_79B1) ^ salt.wrapping_mul(0x85EB_CA77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    (h ^ (h >> 13)) as f32 / u32::MAX as f32
}

impl Stage {
    pub fn new(w: u32, h: u32, scale: f32, look: &Look, way: Way) -> Self {
        let p = skin::palette(look);
        Self { w, h, scale, way, ink: p.ink, accent: p.accent, bright: p.bright }
    }

    pub fn ink(&self) -> Rgba {
        self.ink
    }

    fn cell(&self) -> u32 {
        (176.0 * self.scale).round() as u32 & !1
    }

    /// Every picture of the crystal, side by side. Colors are multiplied by their opacity.
    pub fn sheet(&self, look: &Look) -> Image {
        let (n, total) = (self.cell() as usize, CELLS_IN + CELLS_OUT);
        let (w, h) = (n * COLUMNS, n * total.div_ceil(COLUMNS));
        let facets = super::backdrop::facets(look.accent);
        let ink = [self.ink.r, self.ink.g, self.ink.b].map(f32::from);
        let round = 14.0 * self.scale;
        let mut image = Image::new(w as u32, h as u32);
        super::backdrop::rows(&mut image.rgba, w, |row, line| {
            for col in 0..COLUMNS {
                let i = row / n * COLUMNS + col;
                if i >= total {
                    continue;
                }
                let y = (row % n) as f32;
                let leaving = i >= CELLS_IN;
                let u = if leaving { (i - CELLS_IN) as f32 / (CELLS_OUT - 1) as f32 } else { i as f32 / (CELLS_IN - 1) as f32 };
                for x in 0..n {
                    let mut sum = [0.0f32; 4];
                    for (ox, oy) in [(0.375, 0.125), (0.875, 0.375), (0.125, 0.625), (0.625, 0.875)] {
                        let p = shards((x as f32 + ox) / n as f32, (y + oy) / n as f32, 1.0 / n as f32, u, leaving, facets);
                        sum = std::array::from_fn(|c| sum[c] + p[c] * if c < 3 { p[3] * 255.0 } else { 1.0 } * 0.25);
                    }
                    // While it breaks, the crystal stands on the small dark frame that appears around it.
                    if leaving {
                        let half = n as f32 * 0.5;
                        let (dx, dy) = ((x as f32 + 0.5 - half).abs() - half + round, (y + 0.5 - half).abs() - half + round);
                        let far = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() - round;
                        let base = (0.5 - far).clamp(0.0, 1.0) * ((i - CELLS_IN) as f32 / 8.0).min(1.0);
                        let rest = (1.0 - sum[3]) * base;
                        sum = std::array::from_fn(|c| sum[c] + rest * if c < 3 { ink[c] } else { 1.0 });
                    }
                    let px = &mut line[(col * n + x) * 4..][..4];
                    for c in 0..3 {
                        px[c] = sum[c].round().clamp(0.0, 255.0) as u8;
                    }
                    px[3] = (sum[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        });
        image
    }

    fn frame(&self, t: f32) -> [f32; 4] {
        let n = self.cell() as f32;
        let (gw, gh) = match self.way {
            Way::Crystal => (ease(GROW.0, GROW.1, t), ease(GROW.0, GROW.1, t)),
            // First a wide bar, then the whole height.
            Way::Slash => (out(GROW.0, 0.30, t), ease(0.20, GROW.1, t)),
            Way::Wave => (ease(GROW.0, 0.38, t), ease(GROW.0, 0.38, t)),
        };
        // Whole pixels: the background under the outline is copied, not drawn.
        let half = |full: f32, g: f32| ((n + (full - n) * g) * 0.5).round();
        let (w, h) = (self.w as f32, self.h as f32);
        let (hw, hh) = (half(w, gw), half(h, gh));
        let (cx, cy) = ((w * 0.5).round(), (h * 0.5).round());
        if gw >= 1.0 && gh >= 1.0 { [0.0, 0.0, w, h] } else { [(cx - hw).max(0.0), (cy - hh).max(0.0), (cx + hw).min(w), (cy + hh).min(h)] }
    }
    fn radius(&self, t: f32) -> f32 {
        (14.0 - 6.0 * ease(GROW.0, GROW.1, t)) * self.scale
    }

    pub fn under(&self, at: At) -> Under {
        let n = self.cell();
        let place = ((self.w / 2).saturating_sub(n / 2), (self.h / 2).saturating_sub(n / 2));
        let cell = |i: usize| {
            let (x, y) = ((i % COLUMNS) as u32 * n, (i / COLUMNS) as u32 * n);
            Some(([x, y, x + n.min(self.w), y + n.min(self.h)], place))
        };
        let index = |t: f32, count: usize| ((t * (count - 1) as f32) as usize).min(count - 1);
        let Some(t) = at.burst else {
            return Under { cell: cell(index(at.since / GATHER, CELLS_IN)), ..Default::default() };
        };
        let mut under = Under::default();
        if t > GROW.0 {
            let strips = strips(self.frame(t), self.radius(t));
            if t < REVEAL.0 { under.ink = strips } else { under.page = strips }
        }
        if t < SHATTER {
            under.cell = cell(CELLS_IN + index(t / SHATTER, CELLS_OUT));
        }
        under
    }

    /// The shapes over it. `page` is the last frame the launcher made of itself.
    pub fn draw(&self, packet: &mut FramePacket, revision: u64, at: At, page: Option<&FramePacket>) {
        let (w, h, s) = (self.w as f32, self.h as f32, self.scale);
        packet.reset(OutputSpec::new(self.w, self.h, 1), revision);
        let _ = packet.begin_slot(SLOT_MIDDLE);
        let mut pen = Pen { packet, clip: 0 };
        let (cx, cy) = (w * 0.5, h * 0.5);
        if at.burst.is_none() {
            // The renderer refuses a frame without shapes, and the first instant has none to show.
            pen.solid([0.0, 0.0, 1.0, 1.0], self.ink.alpha(0.0), 0.0);
        }

        // Light around the crystal, breathing while it waits.
        let calm = 0.85 + 0.15 * (at.since * 7.0).cos();
        let lit = ease(0.02, GATHER, at.since) * calm * (1.0 - at.burst.map_or(0.0, |t| ease(0.05, 0.4, t)));
        pen.glow(cx, cy, 30.0 * s, 90.0 * s, self.accent.alpha(0.30 * lit));

        // A flat ring of short rays opens on the floor under it.
        let halo = if self.way == Way::Crystal { HALO } else { 0 };
        for i in 0..halo {
            let life = (at.since - 0.10 - 0.05 * pick(i, 1)) / 0.44;
            let a = (i as f32 + 0.6 * pick(i, 2)) / HALO as f32 * std::f32::consts::TAU;
            let reach = (150.0 + 120.0 * pick(i, 3)) * s;
            pen.ray([cx, cy + 34.0 * s], [a.cos(), a.sin() * 0.36], life, 44.0 * s, reach, 1.5 * s, self);
        }

        let Some(t) = at.burst else {
            packet.finish();
            return;
        };
        let f = self.frame(t);
        if let Some(page) = page.filter(|_| t >= REVEAL.0) {
            let band = w * 0.34;
            let front = -0.05 * w + (1.10 * w + band) * ease(0.10, 0.66, t);
            let swept = self.way == Way::Crystal;
            let shown = |x: f32| if swept { ease(0.0, band, front - x) } else { 1.0 };
            if swept && front < w + band {
                // The rest of the page is still ink: solid beyond the front, fading behind it.
                pen.veil(f, self.ink, band, front);
                if front < f[2] {
                    pen.solid([front.max(f[0]), f[1], f[2], f[3]], self.ink, 0.0);
                }
            }
            // Clip 0 is the whole window, as in the page's own list.
            let clips: Vec<u32> = page.clips().iter().map(|c| pen.packet.push_clip([c[0].max(f[0]), c[1].max(f[1]), c[2].min(f[2]).max(c[0].max(f[0])), c[3].min(f[3]).max(c[1].max(f[1]))]).unwrap_or(0)).collect();
            for q in page.quads() {
                let mut q = *q;
                let x = (q.rect[0].max(0.0) + q.rect[2].min(w)) * 0.5;
                q.opacity = (f32::from(q.opacity) * shown(x)).round() as u8;
                q.clip = clips[q.clip as usize];
                if q.opacity > 0 {
                    let _ = pen.packet.push_quad(q);
                }
            }
        }

        // What uncovers the page, inside the frame.
        pen.clip = pen.packet.push_clip(f).unwrap_or(0);
        let far = (w * w + h * h).sqrt();
        match self.way {
            // Everything is in sight by now.
            _ if t >= REVEAL.1 => {}
            Way::Crystal => {}
            Way::Slash => {
                let d = far * 0.5 * ease(REVEAL.0, REVEAL.1, t);
                let (n, along) = ([0.883, 0.469], [0.469, -0.883]);
                for side in [-1.0f32, 1.0] {
                    let line = |off: f32| {
                        let at = |l: f32| [cx + n[0] * side * off + along[0] * l, cy + n[1] * side * off + along[1] * l];
                        (at(-far), at(far))
                    };
                    if t >= REVEAL.0 {
                        let (a, b) = line(d + far * 0.5);
                        pen.line(a, b, far, self.ink);
                    }
                    let lit = ease(0.10, 0.22, t) * (1.0 - ease(0.60, REVEAL.1, t));
                    let (a, b) = line(d + 9.0 * s);
                    pen.line(a, b, 26.0 * s, self.accent.alpha(0.10 * lit));
                    pen.line(a, b, 9.0 * s, self.accent.alpha(0.35 * lit));
                    pen.line(a, b, 3.0 * s, self.bright.alpha(0.95 * lit));
                }
            }
            Way::Wave => {
                let k = far * 0.5 * ease(REVEAL.0 - 0.06, REVEAL.1, t);
                if t >= REVEAL.0 && k < far * 0.5 {
                    // A ring of ink wide enough to hide everything the light has not reached.
                    let o = k + far * 0.6;
                    pen.ring([cx - o, cy - o, cx + o, cy + o], self.ink, far * 0.6, o);
                }
                let lit = ease(0.08, 0.20, t) * (1.0 - ease(0.56, REVEAL.1, t));
                let r = [cx - k, cy - k, cx + k, cy + k];
                pen.border(r, self.accent.alpha(0.0), self.accent.alpha(0.45 * lit), 34.0 * s, k);
                pen.ring(r, self.bright.alpha(0.9 * lit), 2.5 * s, k);
            }
        }
        let (rays, chips) = if self.way == Way::Crystal { (RAYS, CHIPS) } else { (0, 0) };
        let flash = ease(0.0, 0.06, t) * (1.0 - ease(0.06, 0.26, t));
        pen.glow(cx, cy, 6.0 * s, 70.0 * s, self.bright.alpha(0.55 * flash));
        for i in 0..rays {
            let life = (t - 0.06 - 0.07 * pick(i, 4)) / (0.42 + 0.12 * pick(i, 5));
            let a = (i as f32 + 0.8 * pick(i, 6)) / RAYS as f32 * std::f32::consts::TAU;
            let reach = w * (0.34 + 0.26 * pick(i, 7));
            pen.ray([cx, cy], [a.cos(), a.sin()], life, 12.0 * s, reach, 1.9 * s, self);
        }
        for i in 0..chips {
            let life = (t - 0.08 - 0.05 * pick(i, 8)) / 0.58;
            if (0.0..1.0).contains(&life) {
                let a = (i as f32 + pick(i, 9)) / CHIPS as f32 * std::f32::consts::TAU;
                let far = 20.0 * s + w * (0.16 + 0.30 * pick(i, 10)) * out(0.0, 1.0, life);
                let (x, y, k) = (cx + a.cos() * far, cy + a.sin() * far, (1.6 + 1.4 * pick(i, 11)) * s);
                pen.solid([x - k, y - k, x + k, y + k], self.bright.alpha(0.8 * (1.0 - ease(0.45, 1.0, life))), 0.6 * s);
            }
        }

        // The edge of the frame, gone by the time the window takes over.
        pen.clip = 0;
        let edge = ease(0.0, GROW.0, t) * (1.0 - ease(GROW.1 - 0.08, BURST - 0.04, t));
        pen.border(f, self.accent.alpha(0.0), self.accent.alpha(0.35 * edge), 16.0 * s, self.radius(t));
        pen.border(f, self.bright.alpha(0.9 * edge), self.bright.alpha(0.0), 0.0, self.radius(t));
        packet.finish();
    }
}

struct Pen<'a> {
    packet: &'a mut FramePacket,
    clip: u32,
}

impl Pen<'_> {
    fn push(&mut self, mut q: QuadInstance) {
        q.clip = self.clip;
        let _ = self.packet.push_quad(q);
    }
    fn solid(&mut self, r: [f32; 4], color: Rgba, radius: f32) {
        let mut q = quad(Kind::Solid, r, color);
        q.radii = [pack_radius(radius); 4];
        self.push(q);
    }
    /// Ink over the part of the page that is just appearing, in thin columns that get darker.
    fn veil(&mut self, r: [f32; 4], ink: Rgba, band: f32, front: f32) {
        const STEPS: usize = 48;
        let step = band / STEPS as f32;
        for i in 0..STEPS {
            let (x0, x1) = ((front - band + step * i as f32).round(), (front - band + step * (i + 1) as f32).round());
            let (x0, x1) = (x0.max(r[0]), x1.min(r[2]));
            if x1 > x0 {
                let a = 1.0 - ease(0.0, band, front - (x0 + x1) * 0.5);
                self.solid([x0, r[1], x1, r[3]], ink.alpha(a), 0.0);
            }
        }
    }
    fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, color: Rgba) {
        let mut q = quad(Kind::SparklineSeg, [a[0], a[1], b[0], b[1]], color);
        q.stroke = width;
        self.push(q);
    }
    fn ring(&mut self, r: [f32; 4], color: Rgba, width: f32, radius: f32) {
        let mut q = quad(Kind::Border, r, color);
        q.stroke = width;
        q.radii = [pack_radius(radius); 4];
        self.push(q);
    }
    fn glow(&mut self, x: f32, y: f32, k: f32, reach: f32, color: Rgba) {
        if color.a > 0 {
            self.solid([x - k, y - k, x + k, y + k], color, k);
            self.border([x - k, y - k, x + k, y + k], color.alpha(0.0), color, reach, k);
        }
    }
    fn border(&mut self, r: [f32; 4], line: Rgba, glow: Rgba, reach: f32, radius: f32) {
        if line.a == 0 && glow.a == 0 {
            return;
        }
        let mut q = quad(Kind::Border, r, line);
        q.color[1] = glow.pack();
        q.stroke = 1.5;
        q.param = reach;
        q.radii = [pack_radius(radius); 4];
        self.push(q);
    }
    /// A streak with a bright head that flies out, stretches and fades. `life` runs from 0 to 1.
    #[allow(clippy::too_many_arguments)]
    fn ray(&mut self, from: [f32; 2], dir: [f32; 2], life: f32, start: f32, reach: f32, width: f32, stage: &Stage) {
        if !(0.0..1.0).contains(&life) {
            return;
        }
        let head = start + reach * out(0.0, 1.0, life);
        let tail = start + reach * out(0.0, 1.0, (life - 0.16).max(0.0)) * 0.96;
        let fade = ease(0.0, 0.08, life) * (1.0 - ease(0.45, 1.0, life));
        let at = |d: f32| [from[0] + dir[0] * d, from[1] + dir[1] * d];
        let mut line = |a: f32, b: f32, k: f32, color: Rgba| {
            let (a, b) = (at(a), at(b));
            let mut q = quad(Kind::SparklineSeg, [a[0], a[1], b[0], b[1]], color);
            q.stroke = k;
            self.push(q);
        };
        let third = (head - tail) / 3.0;
        line(tail, head, width * 3.2, stage.accent.alpha(0.13 * fade));
        line(tail, tail + third, width * 0.6, stage.accent.alpha(0.35 * fade));
        line(tail + third, tail + third * 2.0, width * 0.8, stage.accent.alpha(0.65 * fade));
        line(tail + third * 2.0, head, width, stage.bright.alpha(0.95 * fade));
    }
}

/// The three pieces of the crystal at `u` of its way in or out, in a unit square.
fn shards(x: f32, y: f32, fine: f32, u: f32, leaving: bool, facets: [[f32; 3]; 3]) -> [f32; 4] {
    // The crystal fills this much of a cell; the rest is room for its pieces.
    const FILL: f32 = 0.60;
    let (nx, ny) = (0.883f32, 0.469f32);
    let (size, fade) = if leaving { (1.0 + 0.10 * out(0.0, 1.0, u), 1.0 - ease(0.30, 0.95, u)) } else { (0.80 + 0.20 * out(0.0, 0.9, u), ease(0.0, 0.45, u)) };
    if fade <= 0.0 {
        return [0.0; 4];
    }
    let away = if leaving { u * u * (3.0 - 2.0 * u) } else { 1.0 - out(0.0, 0.85, u) };
    let (px, py) = ((x - 0.5) / (FILL * size), (y - 0.5) / (FILL * size));
    for shard in [-1.0f32, 0.0, 1.0] {
        // The outer pieces part sideways, the middle one keeps rising.
        let (side, rise) = if shard == 0.0 { (0.0, if leaving { 0.30 } else { -0.34 }) } else { (shard * 0.20, shard * if leaving { -0.16 } else { 0.30 }) };
        let (qx, qy) = (px - (nx * side + ny * rise) * away, py - (ny * side - nx * rise) * away);
        let cross = qx * nx + qy * ny;
        let own = if cross.abs() < 0.125 { 0.0 } else { cross.signum() };
        if own != shard || qx.abs() > 0.5 || qy.abs() > 0.5 {
            continue;
        }
        let mut c = crystal(qx + 0.5, qy + 0.5, fine / (FILL * size), facets);
        if c[3] > 0.0 {
            if leaving {
                let hot = ease(0.0, 0.5, u) * 0.75;
                for i in 0..3 {
                    c[i] += (facets[2][i] - c[i]) * hot;
                }
            }
            c[3] = fade;
            return c;
        }
    }
    [0.0; 4]
}

/// A rectangle with round corners, in whole rows.
fn strips(f: [f32; 4], radius: f32) -> Vec<Area> {
    let [x0, y0, x1, y1] = f.map(|v| v.max(0.0) as u32);
    let r = (radius.round() as u32).min((x1 - x0) / 2).min((y1 - y0) / 2);
    let mut out = Vec::with_capacity(r as usize * 2 + 1);
    for i in 0..r {
        let up = r as f32 - i as f32 - 0.5;
        let cut = (r as f32 - ((r * r) as f32 - up * up).max(0.0).sqrt()).round() as u32;
        out.push([x0 + cut, y0 + i, x1 - cut, y0 + i + 1]);
        out.push([x0 + cut, y1 - i - 1, x1 - cut, y1 - i]);
    }
    if y1 - r > y0 + r {
        out.push([x0, y0 + r, x1, y1 - r]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(way: Way) -> Stage {
        Stage::new(1360, 850, 1.0, &Look::default(), way)
    }

    #[test]
    fn every_instant_draws_inside_the_window() {
        for s in Way::ALL.map(stage) {
        let mut packet = FramePacket::with_capacity();
        let mut page = FramePacket::with_capacity();
        page.reset(OutputSpec::new(1360, 850, 1), 1);
        page.begin_slot(SLOT_MIDDLE).unwrap();
        page.push_quad(quad(Kind::Solid, [10.0, 10.0, 90.0, 40.0], Rgba::hex(0xFFFFFF))).unwrap();
        page.finish();
        for i in 0..=220 {
            let since = i as f32 / 180.0;
            let at = At { since, burst: (since > GATHER).then_some(since - GATHER) };
            s.draw(&mut packet, i as u64 + 1, at, Some(&page));
            packet.validate(OutputSpec::new(1360, 850, 1)).unwrap();
            assert!(!packet.quads().is_empty(), "an empty frame is refused");
            assert!(packet.quads().len() < 400, "few rays: {}", packet.quads().len());
            let under = s.under(at);
            for a in under.ink.iter().chain(&under.page) {
                assert!(a[0] < a[2] && a[1] < a[3] && a[2] <= 1360 && a[3] <= 850, "{a:?}");
            }
            if let Some((a, (x, y))) = under.cell {
                assert!(x + a[2] - a[0] <= 1360 && y + a[3] - a[1] <= 850);
            }
        }
        }
    }

    #[test]
    fn it_ends_exactly_on_the_page() {
        for s in Way::ALL.map(stage) {
        let mut packet = FramePacket::with_capacity();
        let mut page = FramePacket::with_capacity();
        page.reset(OutputSpec::new(1360, 850, 1), 1);
        page.begin_slot(SLOT_MIDDLE).unwrap();
        for x in [0.0, 700.0, 1300.0] {
            page.push_quad(quad(Kind::Solid, [x, 10.0, x + 40.0, 40.0], Rgba::hex(0xFFFFFF))).unwrap();
        }
        page.finish();
        let at = At { since: 5.0, burst: Some(BURST) };
        s.draw(&mut packet, 1, at, Some(&page));
        let left: Vec<_> = packet.quads().iter().map(|q| (q.rect, q.opacity)).collect();
        assert_eq!(left, page.quads().iter().map(|q| (q.rect, q.opacity)).collect::<Vec<_>>());
        let under = s.under(at);
        assert!(under.cell.is_none() && under.ink.is_empty());
        assert_eq!(under.page.last(), Some(&[0, 8, 1360, 842]));
        }
    }

    #[test]
    fn the_opening_stays_short() {
        assert!(GATHER + BURST <= 1.1);
        assert!(HALO + RAYS + CHIPS < 60, "the video throws hundreds");
    }
}
