//! The Personalização page. Every choice applies at once and is kept with Shinka's preferences.
use super::{
    canvas::Canvas,
    opening::Way,
    skin::{self, Accent, Base, COLORS, Corners, Dim, Light, Look, Pace, Pattern, Size, Style, THEMES},
    theme::*,
    widgets::{self, Look as Button, Tint, button, button_width, card},
};
use crate::{
    app::{Act, App},
    core::prefs::Opens,
};
use larp_ui::primitives::Rect;

/// Steps of the free color bar.
const HUES: u16 = 48;

fn heading(c: &mut Canvas, a: Rect, y: f32, title: &str) -> f32 {
    c.fill(Rect::new(a.x, y + 5.0, 3.0, 17.0), skin::accent(), 1.5);
    c.text(title, a.x + 13.0, y, HEAD, TEXT);
    36.0
}

pub fn draw(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let look = app.prefs.look;
    let mut y = a.y;
    let back = "Voltar ao original";
    let bw = button_width(c, back, false);
    c.wrap("Deixe o Shinka com a sua cara. Tudo muda na hora e fica guardado.", a.x, y + 8.0, a.w - bw - 20.0, BODY, SOFT);
    button(c, Rect::new(a.right() - bw, y, bw, 38.0), back, Button::Quiet, Act::OriginalLook);
    y += 56.0;

    y += heading(c, a, y, "Temas prontos");
    y += themes(c, a, y, look) + 22.0;

    y += heading(c, a, y, "Cor principal");
    y += colors(c, a, y, look.accent) + 26.0;

    y += heading(c, a, y, "Fundo");
    y += rows(c, a, y, &[
        Choice::new("Cor do fundo", "O tom dos painéis e do fundo.", Base::ALL, look.base, Base::title, Style::Base),
        Choice::new("Desenho", "O que aparece atrás dos painéis.", Pattern::ALL, look.pattern, Pattern::title, Style::Pattern),
        Choice::new("Luz do fundo", "A força do brilho nos cantos da janela.", &[Light::Soft, Light::Normal, Light::Strong], look.light, Light::title, Style::Light),
    ]) + 22.0;

    y += heading(c, a, y, "Formas e movimento");
    let still = app.prefs.reduce_motion;
    y += rows(c, a, y, &[
        Choice::new("Cantos", "O formato de botões e painéis.", &[Corners::Sharp, Corners::Smooth, Corners::Round], look.corners, Corners::title, Style::Corners),
        Choice::new("Tamanho da interface", "Aumenta letras e botões. Em janelas pequenas, cresce só até caber.", &[Size::Small, Size::Normal, Size::Large, Size::Huge], look.size, Size::title, Style::Size),
        Choice::new("Velocidade das animações", if still { "Sem efeito enquanto Reduzir animações estiver ligado." } else { "O ritmo com que listas e janelas abrem." }, &[Pace::Slow, Pace::Normal, Pace::Fast], look.pace, Pace::title, Style::Pace),
    ]);
    y += switch(c, a, y, "Reduzir animações", "Desliga os movimentos do Shinka. O jogo tem a própria opção em Painel no jogo.", still, 12, Act::ReduceMotion) + 22.0;

    y += heading(c, a, y, "Animação ao abrir");
    y += opening(app, c, a, y) + 22.0;

    y += heading(c, a, y, "Tela inicial");
    y += picture(app, c, a, y);
    y += rows(c, a, y, &[Choice::new("Brilho da imagem", "Clareia ou escurece a foto da tela inicial.", &[Dim::Dark, Dim::Normal, Dim::Bright], look.dim, Dim::title, Style::Dim)]) + 22.0;

    y += heading(c, a, y, "Comportamento");
    let opens = Choice { name: "Página ao abrir", about: "Onde o Shinka começa.", items: Opens::ALL.iter().map(|o| (o.title(), *o == app.prefs.opens, Act::Opens(*o))).collect() };
    y += rows(c, a, y, &[opens]);
    y += switch(c, a, y, "Ir para perto do relógio ao iniciar o jogo", "O Shinka vira um ícone ao lado do relógio. Um clique traz de volta.", !app.prefs.keep_on_play, 15, Act::HideOnPlay);
    y += switch(c, a, y, "Liberar memória ao iniciar o jogo", "Pede de volta a memória parada dos outros programas. O jogo não é tocado.", !app.prefs.keep_memory, 18, Act::MemoryOnPlay);
    y += switch(c, a, y, "Mostrar ajustes sugeridos", "O aviso da tela inicial com recomendações para este PC.", !app.prefs.quiet, 16, Act::Quiet);
    y + 6.0 - a.y
}

fn themes(c: &mut Canvas, a: Rect, y: f32, look: Look) -> f32 {
    let cols = if a.w > 900.0 { 4 } else { 2 };
    let (gap, h) = (12.0, 92.0);
    let w = (a.w - gap * (cols - 1) as f32) / cols as f32;
    let current = look.theme();
    for (i, &(name, accent, base, pattern)) in THEMES.iter().enumerate() {
        let r = Rect::new(a.x + (i % cols) as f32 * (w + gap), y + (i / cols) as f32 * (h + gap), w, h);
        let feel = c.target(r, Act::Style(Style::Theme(i)));
        if !c.visible(r) {
            continue;
        }
        // Each card wears the theme it offers.
        let p = skin::palette(&Look { accent, base, pattern, ..look });
        let on = current == Some(i);
        if on {
            c.glow(r, p.accent.alpha(0.25), 12.0, skin::r_card());
        }
        c.gradient(r, [p.raised.mix_srgb(p.accent, 0.22 + 0.10 * feel.warm), p.panel, p.ink], 160.0, skin::r_card());
        c.outline(r, if on { p.accent } else { p.edge.mix_srgb(p.accent, feel.warm) }, if on { 2.0 } else { 1.0 }, skin::r_card());
        c.text(name, r.x + 16.0, r.y + 13.0, LABEL, TEXT);
        if on {
            c.right("Em uso", r.right() - 14.0, r.y + 15.0, SMALL_B, p.bright);
        }
        let b = Rect::new(r.x + 16.0, r.y + 52.0, w * 0.42, 24.0);
        c.gradient(b, [p.accent.mix_srgb(p.ink, 0.18), p.accent.mix_srgb(p.bright, 0.6), p.accent.mix_srgb(p.ink, 0.1)], 100.0, skin::r_small());
        for (n, color) in [p.hover, p.deep, p.bright].into_iter().enumerate() {
            let k = Rect::new(b.right() + 12.0 + n as f32 * 28.0, b.y + 2.0, 20.0, 20.0);
            c.fill(k, color, 10.0);
            c.outline(k, p.edge, 1.0, 10.0);
        }
        if feel.focus {
            c.ring(r, skin::r_card());
        }
    }
    let lines = THEMES.len().div_ceil(cols) as f32;
    lines * h + (lines - 1.0) * gap
}

fn colors(c: &mut Canvas, a: Rect, y: f32, now: Accent) -> f32 {
    let step = (a.w / COLORS.len() as f32).min(92.0);
    let h = 196.0;
    let whole = Rect::new(a.x, y, a.w, h);
    if c.visible(whole) {
        card(c, whole, Tint::Plain);
    }
    let left = a.x + (a.w - step * COLORS.len() as f32) * 0.5;
    for (i, &(name, accent)) in COLORS.iter().enumerate() {
        let r = Rect::new(left + i as f32 * step, y + 10.0, step, 84.0);
        let feel = c.target(r, Act::Style(Style::Accent(accent)));
        let color = skin::accents(accent).0;
        let k = 17.0 + 2.0 * feel.warm;
        let dot = Rect::new(r.x + r.w * 0.5 - k, r.y + 28.0 - k, k * 2.0, k * 2.0);
        let on = accent == now;
        if on {
            c.glow(dot, color.alpha(0.4), 12.0, k);
            c.outline(dot.inset(-5.0, -5.0), color, 2.0, k + 5.0);
        }
        c.fill(dot, color, k);
        let w = c.measure(name, SMALL).min(r.w);
        c.fit(name, r.x + (r.w - w) * 0.5, r.y + 58.0, r.w, SMALL, if on { TEXT } else { MUTED });
        if feel.focus {
            c.ring(r.inset(4.0, 2.0), skin::r_small());
        }
    }
    // Any other hue, in one bar.
    let (x, w) = (a.x + 20.0, a.w - 40.0);
    c.text("Outra cor", x, y + 108.0, SMALL_B, SOFT);
    c.right("Clique na barra para escolher qualquer tom.", x + w, y + 108.0, SMALL, MUTED);
    let cell = w / f32::from(HUES);
    for i in 0..HUES {
        let hue = i * 360 / HUES;
        let r = Rect::new(x + f32::from(i) * cell, y + 138.0, cell, 32.0);
        let act = Act::Style(Style::Accent(Accent::Hue(hue)));
        let feel = c.mouse(r, act);
        let on = now == Accent::Hue(hue);
        let grow = if on { 6.0 } else { 4.0 * feel.warm };
        c.fill(Rect::new(r.x, r.y - grow, r.w + 0.6, r.h + grow * 2.0), skin::accents(Accent::Hue(hue)).0, if on { 3.0 } else { 0.0 });
        if on {
            c.outline(Rect::new(r.x - 1.0, r.y - grow - 1.0, r.w + 2.0, r.h + grow * 2.0 + 2.0), TEXT, 1.5, 3.0);
        }
    }
    h
}

struct Choice<'a> {
    name: &'a str,
    about: &'a str,
    items: Vec<(&'static str, bool, Act)>,
}

impl<'a> Choice<'a> {
    fn new<T: Copy + PartialEq>(name: &'a str, about: &'a str, all: &[T], now: T, title: fn(T) -> &'static str, style: fn(T) -> Style) -> Self {
        Self { name, about, items: all.iter().map(|v| (title(*v), *v == now, Act::Style(style(*v)))).collect() }
    }
}

/// One card per choice: its name on the left and every option in sight on the right.
fn rows(c: &mut Canvas, a: Rect, y: f32, list: &[Choice]) -> f32 {
    let mut used = 0.0;
    for row in list {
        let widths: Vec<f32> = row.items.iter().map(|(t, ..)| c.measure(t, SMALL_B) + 26.0).collect();
        let total = widths.iter().sum::<f32>() + 6.0 * (widths.len() - 1) as f32;
        let beside = total + 270.0 < a.w - 36.0;
        let room = if beside { a.w - 36.0 - total - 20.0 } else { a.w - 36.0 };
        let about = c.wrap_height(row.about, room, SMALL);
        let h = if beside { (44.0 + about).max(62.0) } else { 44.0 + about + 46.0 };
        let r = Rect::new(a.x, y + used, a.w, h);
        if c.visible(r) {
            card(c, r, Tint::Plain);
            c.text(row.name, r.x + 18.0, r.y + 11.0, LABEL, TEXT);
            c.wrap(row.about, r.x + 18.0, r.y + 33.0, room, SMALL, MUTED);
        }
        let mut x = if beside { r.right() - 18.0 - total } else { r.x + 18.0 };
        let cy = if beside { r.y + h * 0.5 } else { r.bottom() - 29.0 };
        for ((title, on, act), w) in row.items.iter().zip(widths) {
            chip(c, Rect::new(x, cy - 16.0, w, 32.0), title, *on, act.clone());
            x += w + 6.0;
        }
        used += h + 8.0;
    }
    used
}

fn chip(c: &mut Canvas, r: Rect, title: &str, on: bool, act: Act) {
    let feel = c.target(r, act);
    let k = skin::r_small() + 1.0;
    if on {
        c.fill(r, skin::deep().mix_srgb(skin::accent(), 0.14), k);
        c.outline(r, skin::accent().alpha(0.8), 1.0, k);
    } else {
        c.fill(r, skin::ink().alpha(0.6).mix_srgb(skin::hover(), feel.warm), k);
        c.outline(r, skin::edge().alpha(0.6), 1.0, k);
    }
    c.center(title, r, SMALL_B, if on { skin::bright() } else { SOFT.mix_srgb(TEXT, feel.warm) });
    if feel.focus {
        c.ring(r, k);
    }
}

fn switch(c: &mut Canvas, a: Rect, y: f32, name: &str, about: &str, on: bool, id: u64, act: Act) -> f32 {
    let r = Rect::new(a.x, y, a.w, 62.0);
    if c.visible(r) {
        card(c, r, Tint::Plain);
        c.text(name, r.x + 18.0, r.y + 11.0, LABEL, TEXT);
        c.fit(about, r.x + 18.0, r.y + 33.0, r.w - 190.0, SMALL, MUTED);
    }
    widgets::toggle(c, r.right() - 18.0, r.y + 31.0, on, id, act);
    70.0
}

fn opening(app: &App, c: &mut Canvas, a: Rect, y: f32) -> f32 {
    let on = !app.prefs.no_opening;
    let about = if app.prefs.reduce_motion { "Sem efeito enquanto Reduzir animações estiver ligado." } else { "Dura cerca de um segundo. Um clique pula." };
    let mut used = switch(c, a, y, "Mostrar animação ao abrir", about, on, 17, Act::Opening);
    let label = "Ver agora";
    if app.opens() {
        let w = button_width(c, label, false);
        button(c, Rect::new(a.right() - 170.0 - w, y + 12.0, w, 38.0), label, Button::Quiet, Act::PlayOpening);
    }
    let (gap, h) = (12.0, 176.0);
    let w = (a.w - gap * 2.0) / 3.0;
    for (i, way) in Way::ALL.into_iter().enumerate() {
        let r = Rect::new(a.x + i as f32 * (w + gap), y + used, w, h);
        let feel = c.target(r, Act::OpeningWay(way));
        if !c.visible(r) {
            continue;
        }
        let chosen = on && app.prefs.opening == way;
        card(c, r, Tint::Plain);
        c.outline(r, if chosen { skin::accent() } else { skin::edge().mix_srgb(skin::accent(), feel.warm) }, if chosen { 2.0 } else { 1.0 }, skin::r_card());
        let s = Rect::new(r.x + 14.0, r.y + 14.0, w - 28.0, 82.0);
        c.fill(s, skin::ink(), skin::r_small());
        sketch(c, s, way);
        c.text(way.title(), r.x + 16.0, r.y + 105.0, LABEL, TEXT);
        if chosen {
            c.right("Em uso", r.right() - 14.0, r.y + 107.0, SMALL_B, skin::bright());
        }
        c.wrap(way.about(), r.x + 16.0, r.y + 129.0, w - 30.0, SMALL, MUTED);
        if feel.focus {
            c.ring(r, skin::r_card());
        }
    }
    used += h;
    used
}

/// A still of each opening, inside `r`.
fn sketch(c: &mut Canvas, r: Rect, way: Way) {
    let (x, y) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    c.clipped(r, |c| match way {
        Way::Crystal => {
            for i in 0..16 {
                let t = i as f32 / 16.0 * std::f32::consts::TAU + 0.1;
                let (near, far) = (12.0 + (i % 3) as f32 * 5.0, 30.0 + (i * 7 % 5) as f32 * 8.0);
                let at = |d: f32| [x + t.cos() * d * 1.5, y + t.sin() * d];
                c.line(at(near), at(far), 1.4, skin::accent().alpha(0.55));
                c.line(at(far - 5.0), at(far), 2.2, skin::bright());
            }
        }
        Way::Slash => {
            for side in [-1.0f32, 1.0] {
                let at = |l: f32| [x + side * 34.0 + 0.469 * l, y - 0.883 * l];
                c.line(at(-80.0), at(80.0), 9.0, skin::accent().alpha(0.22));
                c.line(at(-80.0), at(80.0), 2.6, skin::bright());
            }
        }
        Way::Wave => {
            for (k, a) in [(14.0, 0.35), (25.0, 0.6), (36.0, 1.0)] {
                let ring = Rect::new(x - k, y - k, k * 2.0, k * 2.0);
                c.glow(ring, skin::accent().alpha(0.25 * a), 8.0, k);
                c.outline(ring, skin::bright().alpha(a), 1.6, k);
            }
        }
    });
}

fn picture(app: &App, c: &mut Canvas, a: Rect, y: f32) -> f32 {
    let r = Rect::new(a.x, y, a.w, 66.0);
    let own = app.prefs.cover.is_some();
    let (pick, back) = (button_width(c, "Trocar imagem", false), button_width(c, "Usar a original", false));
    let room = pick + if own { back + 10.0 } else { 0.0 };
    if c.visible(r) {
        card(c, r, Tint::Plain);
        c.text("Imagem", r.x + 18.0, r.y + 12.0, LABEL, TEXT);
        let from = app.prefs.cover.as_ref().map_or("Um quadro das suas gravações do jogo.".into(), |p| p.display().to_string());
        c.fit(&from, r.x + 18.0, r.y + 34.0, r.w - room - 56.0, SMALL, MUTED);
    }
    let x = r.right() - 18.0 - pick;
    button(c, Rect::new(x, y + 14.0, pick, 38.0), "Trocar imagem", Button::Quiet, Act::PickCover);
    if own {
        button(c, Rect::new(x - 10.0 - back, y + 14.0, back, 38.0), "Usar a original", Button::Quiet, Act::BundledCover);
    }
    74.0
}

