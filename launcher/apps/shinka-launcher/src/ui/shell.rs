//! The frame around every page: header, navigation, footer, and what floats above them.
use super::{
    canvas::Canvas,
    home, icons,
    pages::{self, Layout, Popup},
    skin,
    theme::*,
    widgets::{self, Look, Tint, button, button_row, button_width, disabled, lamp, panel},
};
use crate::{
    app::{Act, App, Dialog, Page, Place, Toast, Tone, Typing, lab::{LabAct, Tab}, plural},
    core::{
        catalog::{Section, Topic},
        guard::Block,
        health::{self, Level},
        install::Ready,
        nvidia,
        shaders::size,
        update::Update,
    },
};
use larp_ui::{primitives::Rect, theme::Rgba};

pub const PAD: f32 = 36.0;
const NAV_Y: f32 = 94.0;
const NAV_H: f32 = 46.0;
/// Where pages begin.
pub const TOP: f32 = NAV_Y + NAV_H + 18.0;
pub const LOGO: Rect = Rect::new(PAD - 2.0, 27.0, 54.0, 54.0);
const NAV_X: u64 = 2;
const NAV_W: u64 = 3;
pub const TOAST: u64 = 4;
const PENDING: u64 = 5;
// 6 is the preparation's progress bar, in `pages`.
pub const MENU: u64 = 7;
pub const DIALOG: u64 = 9;
// Far from the small numbers the switches of the pages use: two owners of one number fight forever.
const TOPIC_X: u64 = 0x2A0;
const TOPIC_W: u64 = 0x2A1;
const TAB_X: u64 = 0x2A2;
const TAB_W: u64 = 0x2A3;

/// Room kept under a page.
/// The buttons below the first steps, which a notice never covers.
const FIRST_FOOT: f32 = 94.0;
pub fn bottom(app: &App) -> f32 {
    if dirty(app) { 78.0 } else { 28.0 }
}
fn dirty(app: &App) -> bool {
    !app.quick && app.settings.as_ref().is_some_and(|s| s.dirty())
}

pub fn page_icon(page: Page) -> &'static str {
    match page {
        Page::Home => icons::HOME,
        Page::Optimize => icons::WRENCH,
        Page::Settings(s) => match s {
            Section::Graphics => icons::IMAGE,
            Section::Display => icons::SCREEN,
            Section::Controls => icons::PAD,
            Section::Overlay => icons::LAYERS,
            Section::Experimental => icons::FLASK,
            Section::Launch => icons::START,
        },
        Page::Style => icons::BRUSH,
        Page::Mods => icons::MODS,
        Page::Saves => icons::DISK,
        Page::Install => icons::FOLDER,
        Page::Lab => icons::SHIELD,
        Page::Shaders => icons::CUBE,
    }
}

pub fn draw(app: &App, c: &mut Canvas, fade: f32) -> Layout {
    let mut layout = Layout { scale: c.scale, ..Default::default() };
    header(app, c);
    if let Some(f) = &app.first {
        super::first::draw(app, f, c, fade, &mut layout);
        above(app, c, &mut layout, None);
        return layout;
    }
    let end = navigation(app, c);
    search(app, c, end + 16.0);
    let mut popup: Popup = None;
    if app.page == Page::Home && app.query.trim().is_empty() {
        home::draw(app, c, fade, &mut layout, &mut popup);
    } else {
        work(app, c, fade, &mut layout, &mut popup);
    }
    if dirty(app) {
        pending(app, c);
    } else {
        c.motion.start(PENDING, 0.0);
    }
    above(app, c, &mut layout, popup);
    layout
}

/// What is above any page.
fn above(app: &App, c: &mut Canvas, layout: &mut Layout, popup: Popup) {
    toast(app, c);
    // What was just closed stays for a moment, without answering, while it fades.
    let open = c.motion.open(MENU, app.menu.is_some());
    if let (true, Some((row, anchor))) = (open > 0.0, popup) {
        layout.menu_max = pages::menu(app, c, row, anchor, open);
    }
    let open = c.motion.open(DIALOG, app.dialog.is_some());
    if let (true, Some(dialog)) = (open > 0.0, app.dialog.as_ref().or(app.closing.dialog.as_ref())) {
        modal(app, c, dialog, open);
    }
}

/// The state of the whole launcher in one word, with its color.
fn state(app: &App) -> (&'static str, Tint) {
    let ready = app.ready();
    if app.phase().starting() {
        ("INICIANDO", Tint::Good)
    } else if app.game || app.activity.iter().any(|b| matches!(b, Block::Game(_))) {
        ("JOGANDO", Tint::Good)
    } else if app.preparing.is_some() || app.activity.iter().any(|b| matches!(b, Block::Setup(_))) {
        ("PREPARANDO", Tint::Advice)
    } else {
        match (&app.root, ready) {
            (None, _) if app.first.is_some() => ("PRIMEIRA VEZ", Tint::Good),
            (None, _) => ("SEM INSTALAÇÃO", Tint::Advice),
            (_, None) => ("LENDO", Tint::Plain),
            (_, Some(Ready::Yes)) if app.outdated() => ("PREPARAR", Tint::Advice),
            (_, Some(Ready::Yes)) => ("PRONTO", Tint::Good),
            _ => ("INCOMPLETO", Tint::Bad),
        }
    }
}

fn header(app: &App, c: &mut Canvas) {
    // The crystal itself is in the backdrop, at `LOGO`.
    icons::wordmark(c, LOGO.right() + 15.0, 33.0, 14.0, TEXT, skin::accent());
    let (name, tint) = state(app);
    let mut words = format!("{name}  •  v{}", crate::core::VERSION);
    if app.waiting > 0 {
        words += &format!("  •  {} NA FILA", app.waiting);
    }
    widgets::badge(c, LOGO.right() + 14.0, 56.0, &words, tint);

    let mut x = c.w;
    let size = if app.maximized { icons::RESTORE } else { icons::MAXIMIZE };
    for (icon, act) in [(icons::CLOSE, Act::CloseWindow), (size, Act::Maximize), (icons::MINIMIZE, Act::Minimize)] {
        x -= 46.0;
        let r = Rect::new(x, 0.0, 46.0, 32.0);
        let feel = c.mouse(r, act.clone());
        let hot = if act == Act::CloseWindow { Rgba::hex(0xB3372B) } else { skin::hover() };
        c.fill(r, hot.alpha(0.9 * feel.warm), 0.0);
        icons::draw(c, icon, r.x + 15.5, r.y + 8.5, 15.0, SOFT.mix_srgb(TEXT, feel.warm));
    }
}

fn search(app: &App, c: &mut Canvas, from: f32) {
    let w = 330.0f32.min(c.w - PAD - from);
    let r = Rect::new(c.w - PAD - w, NAV_Y + 1.0, w, NAV_H - 2.0);
    let active = app.typing == Some(Typing::Search);
    let feel = c.field(r, Act::Search);
    if active {
        c.glow(r, skin::accent().alpha(0.2), 12.0, skin::r_card());
    }
    c.fill(r, skin::raised().mix_srgb(skin::hover(), if active { 1.0 } else { feel.warm }).alpha(0.82), skin::r_card());
    c.outline(r, if active { skin::accent() } else { skin::edge().mix_srgb(skin::bright(), feel.warm * 0.45) }, 1.0, skin::r_card());
    icons::draw(c, icons::SEARCH, r.x + 12.0, r.y + 13.0, 18.0, SOFT);
    let (tx, ty) = (r.x + 40.0, r.y + 11.0);
    if app.query.is_empty() {
        let hint = ["Buscar configurações (Ctrl+F)", "Buscar (Ctrl+F)"].into_iter().find(|h| c.measure(h, BODY) <= r.w - 50.0).unwrap_or("Buscar");
        c.fit(hint, tx, ty, r.w - 50.0, BODY, MUTED);
        if active {
            c.fill(Rect::new(tx - 2.0, ty + 2.0, 1.5, 18.0), skin::accent(), 0.0);
        }
    } else {
        let used = c.fit(&app.query, tx, ty, r.w - 80.0, BODY, TEXT);
        if active {
            c.fill(Rect::new(tx + used + 1.0, ty + 2.0, 1.5, 18.0), skin::accent(), 0.0);
        }
        widgets::round(c, Rect::new(r.right() - 34.0, r.y + 8.0, 28.0, 28.0), icons::CLOSE, Act::ClearSearch);
    }
    if feel.focus {
        c.ring(r, skin::r_card());
    }
}

/// The look of a place in the bar.
fn place_icon(place: Place) -> &'static str {
    match place {
        Place::Adjust => icons::SLIDERS,
        Place::Game => icons::FOLDER,
        Place::Shinka => icons::BRUSH,
        other => page_icon(other.pages()[0]),
    }
}

/// Draws the bar, as wide as its names. Returns where it ends.
fn navigation(app: &App, c: &mut Canvas) -> f32 {
    const ICON: f32 = 24.0;
    let words = Place::ALL.map(|p| c.measure(p.title(), NAV_B));
    let need = words.iter().sum::<f32>() + ICON * words.len() as f32 + 12.0;
    // The search keeps its place at the right in any window.
    let pad = ((c.w - PAD * 2.0 - 216.0 - need) / (2 * words.len()) as f32).clamp(4.0, 17.0);
    let bar = Rect::new(PAD, NAV_Y, need + pad * (2 * words.len()) as f32, NAV_H);
    c.glow(bar, Rgba::hex(0x02070A).alpha(0.45), 18.0, skin::r_panel() - 3.0);
    c.gradient(bar, [skin::hover().alpha(0.72), skin::raised().alpha(0.78), skin::raised().mix_srgb(skin::panel(), 0.5).alpha(0.82)], 180.0, skin::r_panel() - 3.0);
    c.outline(bar, skin::edge().alpha(0.85), 1.0, skin::r_panel() - 3.0);

    let current = app.query.trim().is_empty().then(|| Place::of(app.page));
    let mut x = bar.x + 6.0;
    let cells: Vec<(Place, Rect)> = Place::ALL.into_iter().zip(words).map(|(place, word)| {
        let r = Rect::new(x, bar.y + 6.0, word + pad * 2.0 + ICON, NAV_H - 12.0);
        x += r.w;
        (place, r)
    }).collect();
    if let Some((_, to)) = cells.iter().find(|(p, _)| Some(*p) == current) {
        // One light that slides to the place in use.
        let (x, w) = (c.motion.to(NAV_X, to.x), c.motion.to(NAV_W, to.w));
        let r = Rect::new(x, to.y, w, to.h);
        let tone = if current == Some(Place::Optimize) { GOLD } else { skin::accent() };
        c.glow(r, tone.alpha(0.17), 11.0, skin::r_card() - 1.0);
        c.gradient(r, [tone.mix_srgb(skin::ink(), 0.55), tone.mix_srgb(skin::ink(), 0.68), tone.mix_srgb(skin::ink(), 0.74)], 180.0, skin::r_card() - 1.0);
        c.outline(r, tone.alpha(0.75), 1.0, skin::r_card() - 1.0);
    }
    for (place, r) in cells {
        let feel = c.target(r, Act::Go(place.pages()[0]));
        let on = Some(place) == current;
        if !on {
            c.fill(r.inset(1.0, 1.0), skin::hover().mix_srgb(skin::edge(), 0.3).alpha(0.8 * feel.warm), skin::r_card() - 2.0);
        }
        let color = if on { TEXT } else { SOFT.mix_srgb(TEXT, feel.warm) };
        let x = r.x + pad;
        icons::draw(c, place_icon(place), x - 1.0, r.y + 8.5, 17.0, if on { if place == Place::Optimize { GOLD_HI } else { skin::bright() } } else { color });
        c.text(place.title(), x + ICON, r.y + (r.h - NAV.line) * 0.5, if on { NAV_B } else { NAV }, color);
        if feel.focus {
            c.ring(r.inset(3.0, 3.0), skin::r_small());
        }
    }
    bar.right()
}

pub fn unfold<T>(c: &mut Canvas, r: Rect, open: f32, up: bool, live: bool, draw: impl FnOnce(&mut Canvas) -> T) -> Option<T> {
    let h = r.h * (0.55 + 0.45 * open);
    let shown = Rect::new(r.x, if up { r.bottom() - h } else { r.y }, r.w, h);
    let from = if up { 8.0 } else { -8.0 };
    let shift = (1.0 - open) * from;
    c.floating(solid(open), shift, live, |c| floating(c, shown));
    let mut out = None;
    c.floating(open * open, shift, live, |c| c.clipped(shown.inset(0.0, 2.0), |c| out = Some(draw(c))));
    out
}

/// The surface of a box is opaque well before its words appear, so they never mix with the page behind.
fn solid(open: f32) -> f32 {
    1.0 - (1.0 - open).powi(3)
}

/// An opaque surface above everything else.
pub fn floating(c: &mut Canvas, r: Rect) {
    c.glow(r, Rgba::hex(0x010406).alpha(0.75), 30.0, skin::r_card() + 2.0);
    c.gradient(r, [skin::hover(), skin::raised(), skin::raised()], 180.0, skin::r_card() + 2.0);
    c.outline(r, skin::edge(), 1.0, skin::r_card() + 2.0);
}

/// The categories of a page, beside its title so they stay in place while it scrolls.
fn topics(c: &mut Canvas, x: f32, y: f32, tabs: &[(&str, Act)], on: usize, light: (u64, u64)) {
    let words: Vec<f32> = tabs.iter().map(|t| c.measure(t.0, NAV_B)).collect();
    let n = words.len() as f32;
    let room = c.w - PAD - x;
    let pad = ((room - words.iter().sum::<f32>() - 6.0 * (n - 1.0)) / (2.0 * n)).clamp(5.0, 15.0);
    let mut at = x;
    let cells: Vec<Rect> = words.iter().map(|w| {
        let r = Rect::new(at, y, w + pad * 2.0, 36.0);
        at += r.w + 6.0;
        r
    }).collect();
    for (i, r) in cells.iter().enumerate() {
        let feel = c.target(*r, tabs[i].1.clone());
        c.fill(*r, skin::raised().mix_srgb(skin::hover(), feel.warm).alpha(0.8), skin::r_card() - 1.0);
        c.outline(*r, skin::edge().mix_srgb(skin::accent(), feel.warm * 0.5).alpha(0.8), 1.0, skin::r_card() - 1.0);
        if feel.focus {
            c.ring(*r, skin::r_card() - 1.0);
        }
    }
    let lit = Rect::new(c.motion.to(light.0, cells[on].x), y, c.motion.to(light.1, cells[on].w), 36.0);
    c.glow(lit, skin::accent().alpha(0.17), 10.0, skin::r_card() - 1.0);
    c.gradient(lit, [skin::accent().mix_srgb(skin::ink(), 0.5), skin::accent().mix_srgb(skin::ink(), 0.64), skin::accent().mix_srgb(skin::ink(), 0.7)], 180.0, skin::r_card() - 1.0);
    c.outline(lit, skin::accent().alpha(0.8), 1.0, skin::r_card() - 1.0);
    for (i, r) in cells.iter().enumerate() {
        c.text(tabs[i].0, r.x + pad, r.y + (r.h - NAV.line) * 0.5, NAV_B, if i == on { TEXT } else { SOFT });
    }
}

/// A working page: its title, and one glass panel that scrolls.
fn work(app: &App, c: &mut Canvas, fade: f32, layout: &mut Layout, popup: &mut Popup) {
    let searching = !app.query.trim().is_empty();
    let advice = !searching && app.page == Page::Optimize;
    let light = if advice { GOLD } else { skin::accent() };
    let tile = Rect::new(PAD, TOP - 2.0, 40.0, 40.0);
    c.gradient(tile, [light.mix_srgb(skin::ink(), 0.5), light.mix_srgb(skin::ink(), 0.7), light.mix_srgb(skin::ink(), 0.78)], 160.0, skin::r_card());
    c.outline(tile, light.alpha(0.6), 1.0, skin::r_card());
    let place = Place::of(app.page);
    let grouped = place.pages().len() > 1;
    let icon = if searching { icons::SEARCH } else { place_icon(place) };
    icons::draw(c, icon, tile.x + 9.0, tile.y + 9.0, 22.0, if advice { GOLD_HI } else { skin::bright() });
    let used = c.text(if searching { "Busca" } else if grouped { place.title() } else { app.page.title() }, tile.right() + 14.0, tile.y + 3.0, TITLE, TEXT);
    let x = tile.right() + 14.0 + used + 28.0;
    let mut y = TOP + 52.0;
    if grouped && !searching {
        let pages = place.pages();
        let tabs: Vec<_> = pages.iter().map(|p| (p.rail(), Act::Go(*p))).collect();
        topics(c, x, TOP, &tabs, pages.iter().position(|p| *p == app.page).unwrap_or(0), (TAB_X, TAB_W));
    }
    match app.page {
        _ if searching => {}
        Page::Settings(Section::Graphics) => {
            topics(c, x, TOP, &Topic::ALL.map(|t| (t.title(), Act::Topic(t))), Topic::ALL.iter().position(|t| *t == app.topic).unwrap_or(0), (TOPIC_X, TOPIC_W));
        }
        Page::Lab if app.root.is_some() => {
            topics(c, PAD, y, &Tab::ALL.map(|t| (t.title(), Act::Lab(LabAct::Tab(t)))), Tab::ALL.iter().position(|t| *t == app.lab.tab).unwrap_or(0), (TOPIC_X, TOPIC_W));
            y += 48.0;
        }
        _ => {}
    }

    let mut r = Rect::new(PAD, y, c.w - PAD * 2.0, c.h - y - bottom(app));
    let side = pages::beside(app, c.w).then(|| {
        let w = (r.w * 0.26).clamp(290.0, 480.0);
        r.w -= w + 20.0;
        Rect::new(r.right() + 20.0, y, w, r.h)
    });
    panel(c, r, light);
    let view = r.inset(1.0, 10.0);
    layout.view = view.scaled(c.scale).snapped();
    let rise = (1.0 - fade) * 12.0;
    c.clipped(view, |c| {
        // On a very wide screen the page stays in the middle, with its names near their controls.
        let inner = (view.w - 56.0).min(1640.0);
        let area = Rect::new(view.x + ((view.w - inner) * 0.5).round() - 1.0, view.y + 14.0 - app.scroll + rise, inner, view.h);
        layout.content = pages::body(app, c, area, popup) + 38.0;
    });
    // Content fades where it continues past the panel.
    let (above, below) = ((app.scroll / 24.0).min(1.0), ((layout.content - view.h - app.scroll) / 24.0).clamp(0.0, 1.0));
    let strip = |y: f32| Rect::new(view.x + 8.0, y, view.w - 24.0, 34.0);
    let ink = skin::panel().mix_srgb(skin::ink(), 0.2);
    c.gradient(strip(view.bottom() - 34.0), [ink.alpha(0.0), ink.alpha(0.5 * below), ink.alpha(0.97 * below)], 180.0, 0.0);
    c.gradient(strip(view.y), [ink.alpha(0.97 * above), ink.alpha(0.5 * above), ink.alpha(0.0)], 180.0, 0.0);
    if let Some(side) = side {
        panel(c, side, light);
        c.clipped(side.inset(1.0, 10.0), |c| pages::inspector(app, c, side.inset(22.0, 22.0)));
    }
    if fade < 0.98 {
        c.fill(view, skin::panel().alpha((1.0 - fade) * 0.8), 0.0);
    }
    scrollbar(c, view, app.scroll, layout.content);
}

pub fn scrollbar(c: &mut Canvas, view: Rect, scroll: f32, content: f32) {
    if content <= view.h + 1.0 {
        return;
    }
    let h = (view.h * view.h / content).max(36.0);
    let y = view.y + (view.h - h) * (scroll / (content - view.h)).clamp(0.0, 1.0);
    c.fill(Rect::new(view.right() - 11.0, y, 5.0, h), skin::edge(), 2.5);
}

fn pending(app: &App, c: &mut Canvas) {
    let t = c.motion.to(PENDING, 1.0);
    let r = Rect::new(PAD, c.h - 66.0 + (1.0 - t) * 40.0, c.w - PAD * 2.0, 54.0);
    floating(c, r);
    c.outline(r, GOLD.alpha(0.5), 1.0, skin::r_card() + 2.0);
    lamp(c, r.x + 24.0, r.y + 27.0, 4.0, GOLD);
    let n = app.settings.as_ref().map_or(0, |s| s.changes().len()).max(1);
    let mut text = plural(n, "mudança não salva", "mudanças não salvas");
    if app.game_open() {
        text += "  •  o que der muda na hora, o resto quando o jogo fechar";
    }
    c.text(&text, r.x + 42.0, r.y + 16.0, LABEL, TEXT);
    let w = button_width(c, "Salvando…", false).max(120.0);
    let save = Rect::new(r.right() - 9.0 - w, r.y + 8.0, w, 38.0);
    if app.writing() {
        disabled(c, save, "Salvando…");
    } else {
        button(c, save, "Salvar", Look::Primary, Act::Save);
    }
    let dw = button_width(c, "Descartar", false);
    button(c, Rect::new(save.x - dw - 12.0, save.y, dw, 38.0), "Descartar", Look::Quiet, Act::Discard);
}

fn toast(app: &App, c: &mut Canvas) {
    let Some(t) = &app.toast else { return };
    let shown = c.motion.open(TOAST, !t.leaving);
    c.floating(shown, (1.0 - shown) * 18.0, false, |c| notice(app, c, t));
}

fn notice(app: &App, c: &mut Canvas, t: &Toast) {
    let max = (c.w - 120.0).min(640.0);
    let text_w = c.measure(&t.text, BODY).min(max - 62.0);
    let h = c.wrap_height(&t.text, text_w + 1.0, BODY) + 26.0;
    let w = text_w + 66.0;
    let r = Rect::new((c.w - w) * 0.5, c.h - if app.first.is_some() { FIRST_FOOT } else { bottom(app) } - h - 10.0, w, h);
    let (color, icon) = match t.tone {
        Tone::Good => (skin::accent(), icons::CHECK),
        Tone::Bad => (CLAY, icons::WARN),
        Tone::Info => (SOFT, icons::INFO),
    };
    floating(c, r);
    c.outline(r, color.alpha(0.6), 1.0, skin::r_card() + 2.0);
    icons::draw(c, icon, r.x + 16.0, r.y + 13.0, 22.0, color);
    c.wrap(&t.text, r.x + 48.0, r.y + 13.0, text_w + 1.0, BODY, TEXT);
}

fn modal(app: &App, c: &mut Canvas, dialog: &Dialog, open: f32) {
    let live = app.dialog.is_some();
    c.layer = 2;
    let all = Rect::new(0.0, 0.0, c.w, c.h);
    c.fill(all, skin::ink().alpha(0.76 * open), 0.0);
    if live {
        c.catcher(all, Act::Close);
    }
    message(app, c, dialog, open, live);
    c.layer = 0;
}

fn message(app: &App, c: &mut Canvas, dialog: &Dialog, open: f32, live: bool) {
    type Parts<'a> = (String, Vec<(String, String, Rgba)>, Vec<(&'a str, Look, Act)>);
    // How far something in progress is.
    let mut share = None;
    let (title, body, buttons): Parts = match dialog {
        Dialog::Blocked(blocks) => (
            "Nada foi alterado".into(),
            blocks.iter().map(|b| (b.title().to_owned(), b.detail(), GOLD_HI)).collect(),
            {
                let mut v = vec![("Entendi", Look::Primary, Act::Close)];
                if blocks.contains(&Block::Protected) {
                    v.push(("Desativar proteção", Look::Quiet, Act::AllowWrites));
                }
                v
            },
        ),
        Dialog::Confirm { title, body, yes, act } => (
            title.clone(),
            vec![(String::new(), body.clone(), SOFT)],
            vec![(yes, Look::Primary, act.clone()), ("Cancelar", Look::Quiet, Act::Close)],
        ),
        Dialog::Dlss => (
            "Baixar o DLSS".into(),
            vec![
                (String::new(), if app.nvidia.dlss { "Os arquivos já estão nesta pasta do Shinka.".into() } else { "O Shinka baixa direto da NVIDIA (263 MB), confere e instala sozinho. Vêm juntos o Ray Reconstruction, o Frame Generation e o Reflex.".into() }, SOFT),
                (String::new(), "Ao baixar, você aceita a licença NVIDIA RTX SDKs License.".into(), MUTED),
            ],
            vec![
                ("Baixar agora", Look::Primary, Act::Lab(crate::app::lab::LabAct::FetchNow(nvidia::ID.into()))),
                ("Já baixei", Look::Quiet, Act::Lab(crate::app::lab::LabAct::PickPackage(nvidia::ID.into()))),
                ("Fechar", Look::Quiet, Act::Close),
            ],
        ),
        Dialog::Neural { ready } => (
            "Dica: ative o DLSS 5 Neural Rendering".into(),
            {
                let mut v = vec![(String::new(), "Ele refaz luz e materiais com IA para um visual mais realista. Essa opção pode perder bastante desempenho.".into(), SOFT)];
                if !ready {
                    v.push(("Falta um arquivo da NVIDIA".into(), "A NVIDIA não publica o nvngx_dlssnr.dll para download. Se você já tem, o Shinka confere e põe no lugar. Sem ele, o jogo abre normalmente e ignora esta opção.".into(), GOLD_HI));
                }
                v
            },
            if *ready {
                vec![("Ativar DLSS 5", Look::Primary, Act::Neural), ("Agora não", Look::Quiet, Act::Close)]
            } else {
                vec![("Já tenho o arquivo", Look::Primary, Act::Lab(crate::app::lab::LabAct::PickPackage(crate::core::setup::NEURAL.into()))), ("Ativar mesmo assim", Look::Quiet, Act::Neural), ("Fechar", Look::Quiet, Act::Close)]
            },
        ),
        Dialog::Update => {
            let version = app.update.as_ref().and_then(Update::newer).unwrap_or_default();
            if app.busy("install-update") {
                let now = app.parcel.as_ref().map(|p| crate::ui::setup::download(p));
                let stop = now.as_ref().is_some_and(|n| n.2 < 1.0);
                share = Some(now.as_ref().map_or(1.0, |n| n.2));
                (
                    format!("Atualizando para o Shinka {version}"),
                    vec![(String::new(), now.map_or_else(|| "Copiando e conferindo os arquivos…".into(), |n| n.1), SOFT), (String::new(), "O Shinka abre de novo sozinho quando terminar.".into(), MUTED)],
                    if stop { vec![("Cancelar", Look::Quiet, Act::StopUpdate)] } else { Vec::new() },
                )
            } else {
                let (way, how) = match &app.update {
                    Some(Update::New { parcel: Some(p), .. }) if app.own.is_some() => (
                        ("Atualizar agora", Look::Primary, Act::Update),
                        format!("São {}, direto da página do projeto no GitHub. O Shinka baixa, confere, instala e abre de novo sozinho.", size(p.bytes)),
                    ),
                    Some(Update::New { page, .. }) => (("Abrir página", Look::Primary, Act::Web(page.clone())), "Baixe o ZIP na página e extraia por cima da pasta do Shinka.".into()),
                    _ => (("Atualizar agora", Look::Primary, Act::Update), "Ela já está neste PC. O Shinka confere, instala e abre de novo sozinho.".into()),
                };
                (
                    format!("Saiu o Shinka {version}. Quer atualizar agora?"),
                    vec![
                        (format!("Você usa o {}", crate::core::VERSION), how, skin::bright()),
                        (String::new(), "Seus ajustes e jogos salvos ficam como estão. Se o motor tiver mudado, o Shinka pede para preparar a pasta uma vez, em cerca de um minuto.".into(), SOFT),
                    ],
                    vec![way, ("Agora não", Look::Quiet, Act::Close)],
                )
            }
        }
        Dialog::Native { plain, why } => (
            "O render nativo não abriu".into(),
            vec![(String::new(), (*plain).into(), SOFT), ("O que o motor disse".into(), why.chars().take(420).collect(), GOLD_HI)],
            vec![("Abrir com o motor normal", Look::Primary, Act::PlayNormal), ("Criar relatório", Look::Quiet, Act::Report), ("Fechar", Look::Quiet, Act::Close)],
        ),
        // Two equal buttons: neither answer is pushed.
        Dialog::Records => (
            "Você quer enviar dados de diagnóstico para o desenvolvedor melhorar o launcher e a otimização?".into(),
            vec![
                ("Se sim".into(), "O Shinka grava neste PC o uso do launcher e o desempenho das partidas: FPS, memória e configuração. Nada sai sozinho: você lê o relatório e decide se envia.".into(), skin::bright()),
                ("Se não".into(), "Toda a gravação do launcher fica desligada, e o jogo anota só avisos e erros. Tudo funciona igual, menos Desempenho e SVPI, que usam esses dados.".into(), skin::bright()),
                (String::new(), "Dá para mudar quando quiser em Jogo, Instalação, no quadro Privacidade.".into(), SOFT),
            ],
            vec![("Sim", Look::Quiet, Act::Records(true)), ("Não", Look::Quiet, Act::Records(false))],
        ),
        Dialog::Send(path) => (
            "O relatório está pronto. Nada foi enviado".into(),
            vec![
                ("1. Leia o arquivo".into(), format!("{}. Seu nome e suas pastas foram trocados por palavras neutras.", path.display()), skin::bright()),
                ("2. Anexe na página do projeto".into(), "Arraste o arquivo para a página do GitHub. Ela é pública e pede uma conta.".into(), skin::bright()),
            ],
            vec![
                ("Abrir a página", Look::Primary, Act::Web(crate::core::components::issue_page(&app.repository()))),
                ("Abrir pasta", Look::Quiet, Act::Open(path.parent().unwrap_or(path).to_owned())),
                ("Fechar", Look::Quiet, Act::Close),
            ],
        ),
        Dialog::Health => (
            "Conferência do PC e do jogo".into(),
            match app.health_lines() {
                None => vec![(String::new(), "Conferindo…".into(), SOFT)],
                Some(Err(e)) => vec![("A conferência não terminou".into(), e, CLAY)],
                Some(Ok(lines)) => {
                    let developer = lines.iter().any(|l| l.title == health::DEVELOPER_ON);
                    let (fine, look): (Vec<_>, Vec<_>) = lines.into_iter().partition(|l| l.level == Level::Fine);
                    // What passed is one line, and the box never outgrows the window.
                    let mut out: Vec<_> = look
                        .into_iter()
                        .take(4)
                        .map(|l| {
                            let color = match l.level {
                                Level::Problem => CLAY,
                                Level::Warning => GOLD_HI,
                                _ => TEXT,
                            };
                            (l.title, l.detail, color)
                        })
                        .collect();
                    if developer {
                        out.push((health::DEVELOPER_ON.into(), "O jogo pode poupar trabalho do processador.".into(), skin::bright()));
                    }
                    out.push((plural(fine.len(), "item certo", "itens certos"), "O Shinka confere placa, driver, memória, disco e arquivos do jogo.".into(), skin::bright()));
                    out
                }
            },
            vec![("Fechar", Look::Primary, Act::Close), ("Conferir de novo", Look::Quiet, Act::Refresh)],
        ),
    };
    let w = 540.0f32.min(c.w - 48.0);
    let inner = w - 60.0;
    let mut h = 28.0 + c.wrap_height(&title, inner, HEAD) + 12.0;
    for (head, text, _) in &body {
        h += if head.is_empty() { 0.0 } else { LABEL.line } + c.wrap_height(text, inner, BODY) + 14.0;
    }
    if share.is_some() {
        h += 20.0;
    }
    h += 10.0 + 38.0 + 28.0;
    let r = Rect::new((c.w - w) * 0.5, (c.h - h) * 0.5, w, h);
    let shift = (1.0 - open) * 20.0;
    c.floating(solid(open), shift, live, |c| {
        c.glow(r, Rgba::hex(0x010406).alpha(0.8), 44.0, skin::r_panel());
        c.gradient(r, [skin::raised(), skin::panel(), skin::panel()], 170.0, skin::r_panel());
        widgets::panel_edge(c, r, skin::accent());
        c.catcher(r, Act::Nothing);
    });
    c.floating(open * open, shift, live, |c| {
        let mut y = r.y + 28.0;
        y += c.wrap(&title, r.x + 30.0, y, inner, HEAD, TEXT) + 12.0;
        for (head, text, color) in &body {
            if !head.is_empty() {
                c.text(head, r.x + 30.0, y, LABEL, *color);
                y += LABEL.line;
            }
            y += c.wrap(text, r.x + 30.0, y, inner, BODY, SOFT) + 14.0;
        }
        if let Some(share) = share {
            widgets::meter(c, Rect::new(r.x + 30.0, y + 2.0, inner, 8.0), share);
            y += 20.0;
        }
        button_row(c, r.x + 30.0, y + 10.0, &buttons);
    });
}
