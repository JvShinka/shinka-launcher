//! Shinka controls. Sizes are in design units.
use super::{canvas::Canvas, icons, skin, theme::*};
use crate::app::Act;
use larp_ui::{
    primitives::{Rect, Shape},
    theme::Rgba,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Primary,
    Advice,
    Quiet,
}

/// The color family of a surface.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tint {
    Plain,
    Good,
    Advice,
    Bad,
}

impl Tint {
    pub fn ink(self) -> Rgba {
        match self {
            Self::Plain => SOFT,
            Self::Good => skin::bright(),
            Self::Advice => GOLD_HI,
            Self::Bad => CLAY,
        }
    }
    fn dim(self) -> Rgba {
        match self {
            Self::Plain => skin::raised(),
            Self::Good => skin::deep(),
            Self::Advice => GOLD_DIM,
            Self::Bad => CLAY_DIM,
        }
    }
    fn edge(self) -> Rgba {
        match self {
            Self::Plain => skin::edge().alpha(0.75),
            Self::Good => skin::accent().alpha(0.5),
            Self::Advice => GOLD.alpha(0.5),
            Self::Bad => CLAY.alpha(0.55),
        }
    }
}

/// A large glass surface. `light` colors the reflection along its top edge.
pub fn panel(c: &mut Canvas, r: Rect, light: Rgba) {
    c.glow(r, Rgba::hex(0x02070A).alpha(0.55), 26.0, skin::r_panel());
    c.gradient(r, [skin::panel().mix_srgb(light, 0.07).alpha(0.9), skin::panel().alpha(0.9), skin::panel().mix_srgb(skin::ink(), 0.25).alpha(0.92)], 165.0, skin::r_panel());
    panel_edge(c, r, light);
}

pub fn panel_edge(c: &mut Canvas, r: Rect, light: Rgba) {
    c.outline(r, skin::edge().alpha(0.8), 1.0, skin::r_panel());
    let shine = light.alpha(0.75);
    c.gradient(Rect::new(r.x + skin::r_panel(), r.y, r.w - skin::r_panel() * 2.0, 1.0), [light.alpha(0.0), shine, light.alpha(0.0)], 90.0, 0.0);
}

/// A small surface inside a panel.
pub fn card(c: &mut Canvas, r: Rect, tint: Tint) {
    let base = tint.dim();
    let strong = if tint == Tint::Plain { 0.72 } else { 0.86 };
    c.gradient(r, [base.mix_srgb(TEXT, 0.045).alpha(strong), base.alpha(strong), base.mix_srgb(skin::ink(), 0.2).alpha(strong)], 170.0, skin::r_card());
    c.outline(r, tint.edge(), 1.0, skin::r_card());
}

/// A card as tall as what `draw` puts in it. Returns its height.
pub fn card_around(c: &mut Canvas, r: Rect, tint: Tint, draw: impl Fn(&mut Canvas, Rect) -> f32) -> f32 {
    const PAD_X: f32 = 18.0;
    const PAD_Y: f32 = 15.0;
    let inner = Rect::new(r.x + PAD_X, r.y + PAD_Y, r.w - PAD_X * 2.0, 0.0);
    let h = c.dry(|c| draw(c, inner)) + PAD_Y * 2.0;
    card(c, Rect::new(r.x, r.y, r.w, h), tint);
    draw(c, inner);
    h
}

pub fn button_width(c: &mut Canvas, label: &str, large: bool) -> f32 {
    let t = if large { HEAD } else { LABEL };
    c.measure(label, t) + if large { 56.0 } else { 36.0 }
}

pub fn button(c: &mut Canvas, r: Rect, label: &str, look: Look, act: Act) {
    icon_button(c, r, "", label, look, act);
}

/// A button with an optional icon before the label.
pub fn icon_button(c: &mut Canvas, r: Rect, icon: &str, label: &str, look: Look, act: Act) {
    let feel = c.target(r, act);
    let large = r.h >= 46.0;
    let radius = if large { skin::r_card() } else { skin::r_small() + 1.0 };
    let r = if feel.down { r.inset(1.0, 1.0) } else { r };
    let ink = match look {
        Look::Quiet => {
            c.gradient(r, [skin::hover().mix_srgb(TEXT, 0.05 + 0.07 * feel.warm), skin::raised().mix_srgb(skin::hover(), feel.warm), skin::raised().mix_srgb(skin::hover(), feel.warm)], 180.0, radius);
            c.outline(r, skin::edge().mix_srgb(skin::bright(), feel.warm * 0.55), 1.0, radius);
            TEXT
        }
        _ => {
            let (body, high) = if look == Look::Primary { (skin::accent(), skin::bright()) } else { (GOLD, GOLD_HI) };
            let deep = body.mix_srgb(skin::ink(), if feel.down { 0.34 } else { 0.18 });
            c.glow(r, body.alpha(if large { 0.22 } else { 0.12 } + 0.16 * feel.warm), if large { 18.0 } else { 10.0 }, radius);
            // Light crosses the button from the middle, brighter under the pointer.
            let center = body.mix_srgb(high, if feel.down { 0.1 } else { 0.62 + 0.38 * feel.warm });
            c.gradient(r, [deep, center, deep.mix_srgb(body, 0.45)], 100.0, radius);
            c.outline(r, high.alpha(0.85), 1.0, radius);
            ON_COLOR
        }
    };
    let side: f32 = if large { 22.0 } else { 18.0 };
    // Smaller letters first: neither the label nor its icon is ever dropped.
    let tries = [(HEAD, side, 10.0), (LABEL, side.min(18.0), 8.0), (SMALL_B, 16.0, 7.0)];
    let (t, size, gap) = tries
        .into_iter()
        .skip(usize::from(!large))
        .find(|(t, size, gap)| c.measure(label, *t) + if icon.is_empty() { 0.0 } else { size + gap } <= r.w - 20.0)
        .unwrap_or(tries[2]);
    let (size, gap) = if icon.is_empty() { (0.0, 0.0) } else { (size, gap) };
    let w = c.measure(label, t);
    let x = r.x + (r.w - w - size - gap) * 0.5;
    if icon == icons::START {
        c.triangle(Rect::new(x + 3.0, r.y + r.h * 0.5 - 9.0, 16.0, 18.0), Shape::TriangleRight, ink);
    } else if !icon.is_empty() {
        icons::draw(c, icon, x, r.y + (r.h - size) * 0.5, size, ink);
    }
    c.text(label, x + size + gap, r.y + (r.h - t.line) * 0.5, t, ink);
    if feel.focus {
        c.ring(r, radius);
    }
}

/// Lays buttons from the left. Returns the x after the last one.
pub fn button_row(c: &mut Canvas, x: f32, y: f32, items: &[(&str, Look, Act)]) -> f32 {
    let mut x = x;
    for (label, look, act) in items {
        let w = button_width(c, label, false);
        button(c, Rect::new(x, y, w, 38.0), label, *look, act.clone());
        x += w + 10.0;
    }
    x
}

pub fn disabled(c: &mut Canvas, r: Rect, label: &str) {
    let radius = if r.h >= 46.0 { skin::r_card() } else { skin::r_small() + 1.0 };
    c.fill(r, skin::panel().alpha(0.85), radius);
    c.outline(r, skin::line(), 1.0, radius);
    let t = if r.h >= 46.0 { HEAD } else { LABEL };
    c.center(label, r, t, FAINT.mix_srgb(MUTED, 0.6));
}

pub fn link(c: &mut Canvas, label: &str, x: f32, y: f32, act: Act) -> f32 {
    let w = c.measure(label, LABEL);
    let r = Rect::new(x - 6.0, y - 4.0, w + 12.0, 30.0);
    let feel = c.target(r, act);
    c.text(label, x, y, LABEL, skin::accent().mix_srgb(skin::bright(), feel.warm));
    c.fill(Rect::new(x, y + 22.0, w * feel.warm, 1.0), skin::bright().alpha(0.8), 0.0);
    if feel.focus {
        c.ring(r.inset(2.0, 2.0), skin::r_small());
    }
    w
}

/// A round button with only an icon.
pub fn round(c: &mut Canvas, r: Rect, icon: &str, act: Act) {
    let feel = c.target(r, act);
    c.fill(r, skin::hover().alpha(0.9 * feel.warm), skin::r_small());
    icons::draw(c, icon, r.x + (r.w - 18.0) * 0.5, r.y + (r.h - 18.0) * 0.5, 18.0, MUTED.mix_srgb(skin::bright(), feel.warm));
    if feel.focus {
        c.ring(r.inset(2.0, 2.0), skin::r_small() - 2.0);
    }
}

pub fn toggle(c: &mut Canvas, right: f32, cy: f32, on: bool, id: u64, act: Act) {
    let r = Rect::new(right - 46.0, cy - 13.0, 46.0, 26.0);
    let feel = c.target(r.inset(-6.0, -8.0), act);
    let t = c.motion.to(id, if on { 1.0 } else { 0.0 });
    let track = skin::raised().mix_srgb(skin::accent(), t);
    if t > 0.02 {
        c.glow(r, skin::accent().alpha(0.22 * t), 9.0, 13.0);
    }
    c.fill(r, track.mix_srgb(TEXT, 0.12 * feel.warm), 13.0);
    c.outline(r, skin::edge().mix_srgb(skin::bright(), t), 1.0, 13.0);
    let x = r.x + 4.0 + t * 20.0;
    c.fill(Rect::new(x, r.y + 4.0, 18.0, 18.0), SOFT.mix_srgb(ON_COLOR, t), 9.0);
    let label = if on { "Ligado" } else { "Desligado" };
    let w = c.measure(label, SMALL);
    c.text(label, r.x - 12.0 - w, cy - 9.0, SMALL, if on { TEXT } else { MUTED });
    if feel.focus {
        c.ring(r, 13.0);
    }
}

/// Side-by-side options. Returns false, drawing nothing, when they do not fit in `max`.
pub fn segmented(c: &mut Canvas, right: f32, cy: f32, max: f32, options: &[(String, String)], now: &str, act: impl Fn(String) -> Act) -> bool {
    let widths: Vec<f32> = options.iter().map(|(_, l)| c.measure(l, SMALL_B) + 22.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + 6.0;
    if options.len() > 4 || total > max {
        return false;
    }
    let r = Rect::new(right - total, cy - 17.0, total, 34.0);
    c.fill(r, skin::ink().alpha(0.8), skin::r_small() + 2.0);
    c.outline(r, skin::edge().alpha(0.6), 1.0, skin::r_small() + 2.0);
    let mut x = r.x + 3.0;
    for ((value, label), w) in options.iter().zip(widths) {
        let cell = Rect::new(x, r.y + 3.0, w, 28.0);
        let feel = c.target(cell, act(value.clone()));
        let on = value.eq_ignore_ascii_case(now);
        if on {
            c.fill(cell, skin::deep().mix_srgb(skin::accent(), 0.14), skin::r_small());
            c.outline(cell, skin::accent().alpha(0.55), 1.0, skin::r_small());
        } else {
            c.fill(cell, skin::hover().alpha(feel.warm), skin::r_small());
        }
        c.center(label, cell, SMALL_B, if on { skin::bright() } else { SOFT });
        if feel.focus {
            c.ring(cell.inset(3.0, 3.0), skin::r_small() - 2.0);
        }
        x += w;
    }
    true
}

pub fn select(c: &mut Canvas, r: Rect, label: &str, open: bool, act: Act) {
    let feel = c.target(r, act);
    let lit = if open { 1.0 } else { feel.warm };
    c.fill(r, skin::raised().mix_srgb(skin::hover(), lit), skin::r_small() + 1.0);
    c.outline(r, if open { skin::accent() } else { skin::edge().mix_srgb(skin::bright(), lit * 0.45) }, 1.0, skin::r_small() + 1.0);
    c.fit(label, r.x + 12.0, r.y + (r.h - 22.0) * 0.5, r.w - 42.0, BODY, TEXT);
    let shape = if open { Shape::TriangleUp } else { Shape::TriangleDown };
    c.triangle(Rect::new(r.right() - 22.0, r.y + r.h * 0.5 - 3.0, 10.0, 6.0), shape, SOFT);
    if feel.focus {
        c.ring(r, skin::r_small() + 1.0);
    }
}

/// A small label in its own frame. Returns its width.
pub fn badge(c: &mut Canvas, x: f32, y: f32, text: &str, tint: Tint) -> f32 {
    let w = c.measure(text, SMALL_B) + 18.0;
    let r = Rect::new(x, y, w, 24.0);
    c.fill(r, tint.dim(), skin::r_small() - 1.0);
    c.outline(r, tint.edge(), 1.0, skin::r_small() - 1.0);
    c.text(text, x + 9.0, y + 3.0, SMALL_B, tint.ink());
    w
}

/// A light that is on. Its glow never moves, so an idle window stays idle.
pub fn lamp(c: &mut Canvas, cx: f32, cy: f32, k: f32, color: Rgba) {
    let r = Rect::new(cx - k, cy - k, k * 2.0, k * 2.0);
    c.glow(r, color.alpha(0.55), k * 2.2, k);
    c.fill(r, color, k);
}

/// A share of a whole, from 0 to 1.
pub fn meter(c: &mut Canvas, r: Rect, share: f32) {
    let k = r.h * 0.5;
    c.fill(r, skin::hover().mix_srgb(skin::edge(), 0.35), k);
    let part = Rect::new(r.x, r.y, (r.w * share.clamp(0.0, 1.0)).max(r.h), r.h);
    c.glow(part, skin::accent().alpha(0.25), 6.0, k);
    c.gradient(part, [skin::accent().mix_srgb(skin::ink(), 0.25), skin::accent(), skin::bright()], 90.0, k);
}

/// The same share, as a ring.
pub fn ring_meter(c: &mut Canvas, cx: f32, cy: f32, k: f32, share: f32) {
    const PARTS: usize = 48;
    let at = |i: f32| {
        let a = (i / PARTS as f32 * 360.0 - 90.0).to_radians();
        [cx + k * a.cos(), cy + k * a.sin()]
    };
    c.outline(Rect::new(cx - k - 2.5, cy - k - 2.5, k * 2.0 + 5.0, k * 2.0 + 5.0), skin::hover().mix_srgb(skin::edge(), 0.35), 5.0, k + 2.5);
    let end = share.clamp(0.0, 1.0) * PARTS as f32;
    for i in 0..end.ceil() as usize {
        c.line(at(i as f32), at((i as f32 + 1.0).min(end)), 5.0, skin::accent());
    }
}

pub fn check(c: &mut Canvas, r: Rect, on: bool, act: Act) {
    let feel = c.target(r.inset(-8.0, -8.0), act);
    c.fill(r, if on { GOLD } else { skin::raised().mix_srgb(skin::hover(), feel.warm) }, 5.0);
    c.outline(r, if on { GOLD_HI } else { skin::edge().mix_srgb(GOLD_HI, feel.warm * 0.6) }, 1.0, 5.0);
    if on {
        let p = |x: f32, y: f32| [r.x + r.w * x, r.y + r.h * y];
        c.line(p(0.25, 0.52), p(0.43, 0.7), 2.2, ON_COLOR);
        c.line(p(0.43, 0.7), p(0.76, 0.32), 2.2, ON_COLOR);
    }
    if feel.focus {
        c.ring(r, 5.0);
    }
}
