//! Drawing surface in design units (1 unit = 1 px at 96 DPI) on top of the shared `larp-ui` packet.
//! Every click target carries the action it performs, so what is drawn is what can be used.
use super::{skin, theme::Type};
use crate::app::Act;
use larp_ui::{
    primitives::{FramePacket, Kind, QuadInstance, Rect, Shape, pack_radius},
    text::{TextSystem, Weight},
    theme::Rgba,
};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Target {
    pub act: Act,
    /// Window pixels.
    pub rect: Rect,
    pub clip: Rect,
    pub layer: u8,
    pub focus: bool,
    pub text: bool,
}

#[derive(Default)]
pub struct Motion {
    values: HashMap<u64, f32>,
    /// Controls the pointer touched, fading in and out.
    warm: Vec<(Act, usize, f32)>,
    /// Set while a layout is only being measured.
    frozen: bool,
    pub dt: f32,
    pub reduce: bool,
    pub moving: bool,
}

impl Motion {
    pub fn new(reduce: bool) -> Self {
        Self { reduce, ..Default::default() }
    }
    /// Moves a value toward `target`. Settles in about 160 ms, or at once with reduced motion.
    pub fn to(&mut self, id: u64, target: f32) -> f32 {
        let value = self.values.entry(id).or_insert(target);
        if self.frozen {
            return *value;
        }
        if self.reduce || (*value - target).abs() < 0.004 {
            *value = target;
        } else {
            *value += (target - *value) * (1.0 - (-self.dt * 22.0).exp());
            self.moving = true;
        }
        *value
    }
    /// How far a floating box is open, from 0 to 1. It can turn back halfway without a jump.
    pub fn open(&mut self, id: u64, open: bool) -> f32 {
        let (goal, seconds) = if open { (1.0, 0.2) } else { (0.0, 0.14) };
        let value = self.values.entry(id).or_insert(0.0);
        if self.reduce {
            *value = goal;
        } else if *value != goal {
            let step = self.dt / seconds;
            *value = if open { (*value + step).min(1.0) } else { (*value - step).max(0.0) };
            self.moving = true;
        }
        1.0 - (1.0 - *value).powi(3)
    }
    pub fn value(&self, id: u64) -> f32 {
        self.values.get(&id).copied().unwrap_or(0.0)
    }
    pub fn start(&mut self, id: u64, value: f32) {
        self.values.insert(id, value);
    }
    /// 0 at rest, 1 under the pointer. Only touched controls are remembered.
    fn warmth(&mut self, act: &Act, nth: usize, hover: bool) -> f32 {
        let at = self.warm.iter().position(|(a, n, _)| *n == nth && a == act);
        let Some(at) = at.or_else(|| {
            hover.then(|| {
                self.warm.push((act.clone(), nth, 0.0));
                self.warm.len() - 1
            })
        }) else {
            return 0.0;
        };
        let goal = if hover { 1.0 } else { 0.0 };
        let value = &mut self.warm[at].2;
        if self.reduce || (*value - goal).abs() < 0.02 {
            *value = goal;
        } else {
            *value += (goal - *value) * (1.0 - (-self.dt * 18.0).exp());
            self.moving = true;
        }
        let value = *value;
        if value == 0.0 {
            self.warm.swap_remove(at);
        }
        value
    }
}

#[derive(Default, Clone)]
pub struct Pointer {
    pub hover: Option<Act>,
    pub focus: Option<Act>,
    /// Focus rings show only while the keyboard is in use.
    pub ring: bool,
    pub down: Option<Act>,
    /// Which of the controls with the focused action has the focus, when a page repeats one.
    pub nth: usize,
    /// Window pixels.
    pub at: Option<(f32, f32)>,
}

pub struct Canvas<'a> {
    packet: &'a mut FramePacket,
    text: &'a mut TextSystem,
    pub targets: &'a mut Vec<Target>,
    pub motion: &'a mut Motion,
    pub pointer: &'a Pointer,
    pub scale: f32,
    pub w: f32,
    pub h: f32,
    clips: Vec<(u32, Rect)>,
    pub layer: u8,
    pub overflow: bool,
    dry: bool,
    /// Opacity, vertical shift in pixels, and whether controls answer, for a box that opens or closes.
    veil: f32,
    shift: f32,
    inert: bool,
}

pub(super) fn quad(kind: Kind, rect: [f32; 4], color: Rgba) -> QuadInstance {
    let mut q: QuadInstance = bytemuck_zeroed();
    q.kind = kind as u8;
    q.rect = rect;
    q.color[0] = color.pack();
    q.opacity = 255;
    q
}

fn bytemuck_zeroed() -> QuadInstance {
    // SAFETY: `QuadInstance` is a plain `repr(C)` value (`Pod`), so all-zero bytes are valid.
    unsafe { std::mem::zeroed() }
}

impl<'a> Canvas<'a> {
    pub fn new(
        packet: &'a mut FramePacket,
        text: &'a mut TextSystem,
        targets: &'a mut Vec<Target>,
        motion: &'a mut Motion,
        pointer: &'a Pointer,
        scale: f32,
    ) -> Self {
        let (pw, ph) = (packet.width() as f32, packet.height() as f32);
        targets.clear();
        Self {
            packet,
            text,
            targets,
            motion,
            pointer,
            scale,
            w: pw / scale,
            h: ph / scale,
            clips: vec![(0, Rect::new(0.0, 0.0, pw, ph))],
            layer: 0,
            overflow: false,
            dry: false,
            veil: 1.0,
            shift: 0.0,
            inert: false,
        }
    }

    fn px(&self, r: Rect) -> Rect {
        r.scaled(self.scale).snapped()
    }
    fn clip(&self) -> (u32, Rect) {
        *self.clips.last().expect("root clip")
    }
    fn push(&mut self, mut q: QuadInstance) {
        if self.dry {
            return;
        }
        q.clip = self.clip().0;
        q.opacity = (self.veil * 255.0).round() as u8;
        q.rect[1] += self.shift;
        q.rect[3] += self.shift;
        self.overflow |= self.packet.push_quad(q).is_err();
    }
    /// Whether any part of `r` can be seen, so long lists skip hidden rows.
    pub fn visible(&self, r: Rect) -> bool {
        let (r, c) = (self.px(r), self.clip().1);
        r.x < c.right() && r.right() > c.x && r.y < c.bottom() && r.bottom() > c.y
    }

    /// Runs a layout without drawing it, for the height it returns.
    pub fn dry(&mut self, layout: impl FnOnce(&mut Self) -> f32) -> f32 {
        let before = std::mem::replace(&mut self.dry, true);
        self.motion.frozen = true;
        let height = layout(self);
        self.dry = before;
        self.motion.frozen = before;
        height
    }

    /// Draws a box that is opening or closing: `shift` in design units, controls only when `live`.
    /// Everything inside moves by the same whole pixels, so text never shakes against its box.
    pub fn floating<T>(&mut self, veil: f32, shift: f32, live: bool, draw: impl FnOnce(&mut Self) -> T) -> T {
        let before = (self.veil, self.shift, self.inert);
        (self.veil, self.shift, self.inert) = (veil.clamp(0.0, 1.0), (shift * self.scale).round(), !live);
        let out = draw(self);
        (self.veil, self.shift, self.inert) = before;
        out
    }

    pub fn clipped(&mut self, r: Rect, draw: impl FnOnce(&mut Self)) {
        let (mut p, c) = (self.px(r), self.clip().1);
        p.y += self.shift;
        let (x0, y0) = (p.x.max(c.x), p.y.max(c.y));
        let (x1, y1) = (p.right().min(c.right()).max(x0), p.bottom().min(c.bottom()).max(y0));
        match self.packet.push_clip([x0, y0, x1, y1]) {
            Ok(i) => {
                self.clips.push((i, Rect::new(x0, y0, x1 - x0, y1 - y0)));
                draw(self);
                self.clips.pop();
            }
            Err(_) => self.overflow = true,
        }
    }

    pub fn fill(&mut self, r: Rect, color: Rgba, radius: f32) {
        // Rounding to pixels would leave a dot where a line has not started to grow.
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let p = self.px(r);
        let mut q = quad(Kind::Solid, [p.x, p.y, p.right(), p.bottom()], color);
        q.radii = [pack_radius(radius * self.scale); 4];
        self.push(q);
    }
    pub fn outline(&mut self, r: Rect, color: Rgba, width: f32, radius: f32) {
        let p = self.px(r);
        let mut q = quad(Kind::Border, [p.x, p.y, p.right(), p.bottom()], color);
        q.stroke = (width * self.scale).max(1.0);
        q.radii = [pack_radius(radius * self.scale); 4];
        self.push(q);
    }
    /// Three colors along `angle` (0 up, 90 right, 180 down).
    pub fn gradient(&mut self, r: Rect, colors: [Rgba; 3], angle: f32, radius: f32) {
        let p = self.px(r);
        let mut q = quad(Kind::Gradient, [p.x, p.y, p.right(), p.bottom()], colors[0]);
        q.color = colors.map(Rgba::pack);
        q.param = angle;
        q.radii = [pack_radius(radius * self.scale); 4];
        self.push(q);
    }
    /// A gradient with only the two upper corners round.
    pub fn crown(&mut self, r: Rect, colors: [Rgba; 3], angle: f32, radius: f32) {
        let p = self.px(r);
        let mut q = quad(Kind::Gradient, [p.x, p.y, p.right(), p.bottom()], colors[0]);
        q.color = colors.map(Rgba::pack);
        q.param = angle;
        let k = pack_radius(radius * self.scale);
        q.radii = [k, k, 0, 0];
        self.push(q);
    }
    /// Light or shadow that leaves the edge of `r` and fades out over `reach`.
    pub fn glow(&mut self, r: Rect, color: Rgba, reach: f32, radius: f32) {
        let p = self.px(r);
        let mut q = quad(Kind::Border, [p.x, p.y, p.right(), p.bottom()], color.alpha(0.0));
        q.color[1] = color.pack();
        q.param = reach * self.scale;
        q.radii = [pack_radius(radius * self.scale); 4];
        self.push(q);
    }
    pub fn rule(&mut self, x: f32, y: f32, w: f32, color: Rgba) {
        let (y, t) = ((y * self.scale).round(), self.scale.round().max(1.0));
        self.push(quad(
            Kind::Solid,
            [(x * self.scale).round(), y, ((x + w) * self.scale).round(), y + t],
            color,
        ));
    }
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, color: Rgba) {
        let s = self.scale;
        let mut q = quad(Kind::SparklineSeg, [a[0] * s, a[1] * s, b[0] * s, b[1] * s], color);
        q.stroke = width * s;
        self.push(q);
    }
    pub fn triangle(&mut self, r: Rect, shape: Shape, color: Rgba) {
        let r = r.scaled(self.scale);
        let mut q = quad(Kind::Solid, [r.x, r.y, r.right(), r.bottom()], color);
        q.shape = shape as u8;
        self.push(q);
    }

    fn font(&self, t: Type) -> (Weight, f32) {
        let weight = if t.bold { Weight::Semibold } else { Weight::Regular };
        (weight, (t.size * self.scale).round().max(1.0))
    }
    pub fn measure(&mut self, s: &str, t: Type) -> f32 {
        let (weight, px) = self.font(t);
        self.text.measure(s, weight, px, false) / self.scale
    }
    /// One line. `y` is the top of the line box.
    pub fn text(&mut self, s: &str, x: f32, y: f32, t: Type, color: Rgba) -> f32 {
        let (weight, px) = self.font(t);
        let base = y + t.line * 0.5 + t.size * 0.36;
        let (ox, oy) = ((x * self.scale).round(), (base * self.scale).round());
        if self.dry {
            return self.measure(s, t);
        }
        let (clip, veil, shift) = (self.clip().0, (self.veil * 255.0).round() as u8, self.shift);
        let packet = &mut *self.packet;
        let mut full = false;
        let width = self.text.layout(s, weight, px, false, ox, oy, |g| {
            let (w, h) = ((g.uv[2] - g.uv[0]) as f32, (g.uv[3] - g.uv[1]) as f32);
            let (gx, gy) = (g.x as f32, g.y as f32 + shift);
            let mut q = quad(Kind::Glyph, [gx, gy, gx + w, gy + h], color);
            q.uv = g.uv;
            q.clip = clip;
            q.opacity = veil;
            full |= packet.push_quad(q).is_err();
        });
        self.overflow |= full;
        width / self.scale
    }
    /// One line that ends in an ellipsis when it does not fit.
    pub fn fit(&mut self, s: &str, x: f32, y: f32, max: f32, t: Type, color: Rgba) -> f32 {
        if self.measure(s, t) <= max {
            return self.text(s, x, y, t, color);
        }
        let mut chars: Vec<char> = s.chars().collect();
        while !chars.is_empty() {
            chars.pop();
            let cut: String = chars.iter().collect::<String>().trim_end().to_owned() + "…";
            if self.measure(&cut, t) <= max {
                return self.text(&cut, x, y, t, color);
            }
        }
        0.0
    }
    pub fn right(&mut self, s: &str, right: f32, y: f32, t: Type, color: Rgba) -> f32 {
        let w = self.measure(s, t);
        self.text(s, right - w, y, t, color);
        w
    }
    pub fn center(&mut self, s: &str, r: Rect, t: Type, color: Rgba) {
        let w = self.measure(s, t);
        self.text(s, r.x + (r.w - w) * 0.5, r.y + (r.h - t.line) * 0.5, t, color);
    }
    fn lines(&mut self, s: &str, max: f32, t: Type) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for paragraph in s.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                // Paths have no spaces: break them where they overflow.
                let mut word = word.to_owned();
                while self.measure(&word, t) > max && word.chars().count() > 4 {
                    let mut head = word.clone();
                    while self.measure(&head, t) > max {
                        head.pop();
                    }
                    if !line.is_empty() {
                        out.push(std::mem::take(&mut line));
                    }
                    word = word[head.len()..].to_owned();
                    out.push(head);
                }
                let next = if line.is_empty() { word.clone() } else { format!("{line} {word}") };
                if self.measure(&next, t) <= max {
                    line = next;
                } else {
                    out.push(std::mem::replace(&mut line, word));
                }
            }
            out.push(line);
        }
        out
    }
    /// Wrapped text. Returns its height.
    pub fn wrap(&mut self, s: &str, x: f32, y: f32, max: f32, t: Type, color: Rgba) -> f32 {
        let lines = self.lines(s, max, t);
        for (i, line) in lines.iter().enumerate() {
            self.text(line, x, y + i as f32 * t.line, t, color);
        }
        lines.len() as f32 * t.line
    }
    pub fn wrap_height(&mut self, s: &str, max: f32, t: Type) -> f32 {
        self.lines(s, max, t).len() as f32 * t.line
    }

    /// Registers a control. Hidden rows still take keyboard focus, which scrolls them into view.
    pub fn target(&mut self, r: Rect, act: Act) -> Feel {
        self.add(r, act, true, false)
    }
    pub fn field(&mut self, r: Rect, act: Act) -> Feel {
        self.add(r, act, true, true)
    }
    /// For the mouse only, like the window buttons.
    pub fn mouse(&mut self, r: Rect, act: Act) -> Feel {
        self.add(r, act, false, false)
    }
    /// Clickable but skipped by the keyboard, such as the area behind a dialog.
    pub fn catcher(&mut self, r: Rect, act: Act) {
        self.add(r, act, false, false);
    }
    fn add(&mut self, r: Rect, act: Act, focus: bool, text: bool) -> Feel {
        if self.dry || self.inert {
            return Feel::default();
        }
        let (rect, clip) = (self.px(r), self.clip().1);
        let under = self.pointer.at.is_some_and(|(x, y)| rect.contains(x, y));
        let hover = under && self.pointer.hover.as_ref() == Some(&act);
        let nth = self.targets.iter().filter(|t| t.act == act).count();
        let feel = Feel {
            warm: self.motion.warmth(&act, nth, hover),
            hover,
            focus: self.pointer.ring && self.pointer.focus.as_ref() == Some(&act) && self.pointer.nth == nth,
            down: under && self.pointer.down.as_ref() == Some(&act),
        };
        self.targets.push(Target { act, rect, clip, layer: self.layer, focus, text });
        feel
    }
    pub fn ring(&mut self, r: Rect, radius: f32) {
        self.outline(r.inset(-3.0, -3.0), skin::accent(), 2.0, radius + 3.0);
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Feel {
    /// Eased version of `hover`.
    pub warm: f32,
    pub hover: bool,
    pub focus: bool,
    pub down: bool,
}
