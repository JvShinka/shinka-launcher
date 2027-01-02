//! The home page: play on the left, this PC in the middle, what needs attention on the right.
use super::{
    backdrop::Scene,
    canvas::{Canvas, Feel},
    icons,
    pages::{Layout, Popup},
    shell::{self, LOGO, PAD, TOP},
    skin,
    theme::*,
    widgets::{self, Look, Tint, badge, card, card_around, disabled, icon_button, lamp, meter, panel, ring_meter},
};
use crate::{
    app::{Act, Fix, App, Page, check_id, plural},
    core::{
        catalog::{ROWS, index},
        guard::Block,
        health::Level,
        install::Ready,
        VERSION,
        machine::{Machine, gib},
        update::Update,
    },
};
use larp_ui::{
    primitives::{Rect, Shape},
    theme::Rgba,
};

const WRITING: u64 = 40;
const MEMORY: u64 = 41;
const NATIVE: u64 = 0x2A4;
/// Height of the title, the buttons and the tiles under the picture.
const UNDER: f32 = 326.0;
const SHORTEST: f32 = 446.0;

struct Places {
    play: Rect,
    pc: Rect,
    alerts: Rect,
    end: f32,
}

fn places(w: f32, h: f32, bottom: f32, scroll: f32) -> Places {
    let (x, y, w) = (PAD, TOP - scroll, w - PAD * 2.0);
    let tall = (h - TOP - bottom).clamp(SHORTEST, 1400.0);
    let gap = 22.0;
    if w >= 1030.0 {
        let left = ((w - gap * 2.0) * 0.5).round();
        let col = (w - gap * 2.0 - left) * 0.5;
        Places {
            play: Rect::new(x, y, left, tall),
            pc: Rect::new(x + left + gap, y, col, tall),
            alerts: Rect::new(x + left + col + gap * 2.0, y, col, tall),
            end: tall,
        }
    } else {
        // Narrow windows stack the two side panels.
        let left = ((w - gap) * 0.56).round();
        let (col, pc, alerts) = (w - gap - left, 440.0, 260.0);
        Places {
            play: Rect::new(x, y, left, tall),
            pc: Rect::new(x + left + gap, y, col, pc),
            alerts: Rect::new(x + left + gap, y + pc + gap, col, alerts),
            end: tall.max(pc + gap + alerts),
        }
    }
}

/// What the backdrop has to paint for this window, in pixels.
pub fn scene(app: &App, w: f32, h: f32, scale: f32) -> Scene {
    let home = app.page == Page::Home && app.query.trim().is_empty() && app.first.is_none();
    let bottom = shell::bottom(app);
    let stage = home.then(|| {
        let r = places(w, h, bottom, app.scroll).play;
        let seen = Rect::new(0.0, TOP - 2.0, w, h - TOP - bottom + 4.0);
        (r.scaled(scale).snapped(), ((r.h - UNDER + 78.0) * scale).round(), seen.scaled(scale))
    });
    Scene { logo: LOGO.scaled(scale).snapped(), stage, radius: skin::r_panel() * scale, dim: app.prefs.look.dim.factor(), accent: app.prefs.look.accent }
}

pub fn draw(app: &App, c: &mut Canvas, fade: f32, layout: &mut Layout, popup: &mut Popup) {
    let bottom = shell::bottom(app);
    let at = places(c.w, c.h, bottom, app.scroll);
    let view = Rect::new(0.0, TOP - 2.0, c.w, c.h - TOP - bottom + 4.0);
    layout.view = view.scaled(c.scale).snapped();
    layout.content = at.end + 4.0;
    // Shadows may leave the panels, so only a page that scrolls is cut.
    let mut all = |c: &mut Canvas| {
        play(app, c, at.play, popup);
        pc(app, c, at.pc);
        alerts(app, c, at.alerts);
    };
    if layout.content > view.h + 1.0 {
        c.clipped(view, all);
        shell::scrollbar(c, view, app.scroll, layout.content);
    } else {
        all(c);
    }
    if fade < 0.98 {
        c.fill(view, skin::ink().alpha((1.0 - fade) * 0.7), 0.0);
    }
}

fn blocked(app: &App) -> (bool, bool) {
    let has = |f: fn(&Block) -> bool| app.activity.iter().any(f);
    (app.game || has(|b| matches!(b, Block::Game(_))), has(|b| matches!(b, Block::Setup(_))))
}

fn play(app: &App, c: &mut Canvas, r: Rect, popup: &mut Popup) {
    let install = app.install.as_ref();
    let (playing, preparing) = blocked(app);
    let (title, line, tint) = match (app.root.is_some(), install) {
        (false, _) if app.own.is_some() => ("FALTA PREPARAR O JOGO", "O Shinka só precisa da pasta do jogo. O resto ele faz.".to_owned(), Tint::Advice),
        (false, _) => ("FALTAM ARQUIVOS DO SHINKA", "Aqui só há o ShinkaLauncher.exe. Extraia o ZIP inteiro em uma pasta e abra por lá.".to_owned(), Tint::Bad),
        (true, None) => ("LENDO A INSTALAÇÃO", "Conferindo versão, texturas e configurações.".to_owned(), Tint::Plain),
        (true, Some(_)) if app.phase().starting() => ("INICIANDO O JOGO", format!("{}…", app.phase().text()), Tint::Plain),
        (true, Some(_)) if playing => ("JOGO EM EXECUÇÃO", "As configurações ficam só para leitura até você fechar o jogo.".to_owned(), Tint::Good),
        (true, Some(_)) if preparing => ("PREPARANDO O JOGO", "A preparação do jogo está em andamento nesta instalação.".to_owned(), Tint::Advice),
        (true, Some(_)) if app.preparing.is_some() => ("PREPARANDO A PASTA", "Acompanhe na página Instalação.".to_owned(), Tint::Advice),
        (true, Some(_)) if app.busy("find-game") => ("PROCURANDO O JOGO", "Olhando os nomes das pastas nos discos deste PC.".to_owned(), Tint::Advice),
        (true, Some(_)) if let Some(dir) = &app.lost => ("NÃO ENCONTREI O JOGO", format!("O {} não está mais em {}.", crate::core::games::EXE, dir.display()), Tint::Bad),
        (true, Some(_)) if app.outdated() => ("MOTOR NOVO", "Falta preparar a pasta uma vez. Leva cerca de um minuto.".to_owned(), Tint::Advice),
        (true, Some(i)) if i.lacks_textures() && app.ready() != Some(Ready::Yes) => ("FALTAM AS TEXTURAS", i.why_incomplete().unwrap_or_default(), Tint::Advice),
        (true, Some(i)) => match app.ready().unwrap_or(i.ready()) {
            Ready::Yes => ("PRONTO PARA JOGAR", summary(app), Tint::Good),
            Ready::Incomplete => ("INSTALAÇÃO INCOMPLETA", i.why_incomplete().unwrap_or_default(), Tint::Bad),
            Ready::Missing => ("ARQUIVOS AUSENTES", format!("Faltam na instalação: {}.", i.missing.join(", ")), Tint::Bad),
        },
    };
    c.glow(r, Rgba::hex(0x02070A).alpha(0.55), 26.0, skin::r_panel());
    // The panel's body and its picture are in the backdrop.
    c.gradient(Rect::new(r.x, r.bottom() - UNDER + 60.0, r.w, UNDER - 60.0), [skin::panel().alpha(0.0), skin::panel().alpha(0.35), skin::panel().mix_srgb(skin::accent(), 0.08).alpha(0.7)], 180.0, skin::r_panel());
    widgets::panel_edge(c, r, skin::accent());

    let (x, w) = (r.x + 25.0, r.w - 50.0);
    let ready = app.ready() == Some(Ready::Yes) && !playing && !preparing;
    let bare = !ready && !playing && !preparing && app.own.is_some() && install.is_some_and(|i| i.lacks_textures());
    let mut tags = if title == "PRONTO PARA JOGAR" { tags(app) } else { Vec::new() };
    let mut tags_w: f32 = tags.iter().map(|t| c.measure(t, SMALL_B) + 26.0).sum();
    if c.measure(&line, LEAD) + 14.0 + tags_w > w {
        // They repeat the line beside them, so a small window goes without.
        tags.clear();
        tags_w = 0.0;
    }
    let under = r.bottom() - UNDER;
    let extra = (c.wrap_height(&line, w - tags_w, LEAD) - LEAD.line).max(0.0);
    let ty = under + 14.0 - extra;
    let size = if c.measure(title, DISPLAY) + 33.0 <= w { DISPLAY } else { TITLE };
    lamp(c, x + 7.0, ty + size.line * 0.5, 7.0, if tint == Tint::Good { skin::accent() } else { tint.ink() });
    c.text(title, x + 31.0, ty, size, TEXT);
    let ly = ty + 52.0;
    let used = c.wrap(&line, x, ly, w - tags_w, LEAD, SOFT);
    let mut tx = x + c.measure(&line, LEAD).min(w - tags_w) + 14.0;
    if used <= LEAD.line {
        for (i, tag) in tags.iter().enumerate() {
            tx += badge(c, tx, ly, tag, if i == 0 { Tint::Good } else { Tint::Plain }) + 8.0;
        }
    }

    let by = under + 108.0;
    let half = (w - 18.0) * 0.5;
    let first = Rect::new(x, by, half, 56.0);
    let lost = app.lost.is_some() && !playing && !preparing && app.preparing.is_none();
    if app.root.is_none() && app.own.is_some() {
        icon_button(c, first, icons::START, "PREPARAR O JOGO", Look::Primary, Act::Begin);
    } else if app.root.is_none() {
        icon_button(c, first, icons::FOLDER, "ESCOLHER PASTA", Look::Primary, Act::PickFolder);
    } else if lost && app.busy("find-game") {
        disabled(c, first, "PROCURANDO");
    } else if lost {
        icon_button(c, first, icons::REFRESH, "PROCURAR O JOGO", Look::Primary, Act::FindGame);
    } else if ready && app.outdated() && app.preparing.is_none() {
        icon_button(c, first, icons::REFRESH, "PREPARAR", Look::Primary, Act::Prepare);
    } else if ready && app.preparing.is_none() {
        icon_button(c, first, icons::START, "INICIAR", Look::Primary, Act::Play);
    } else if bare && app.preparing.is_none() {
        icon_button(c, first, icons::REFRESH, "PREPARAR", Look::Primary, Act::Go(Page::Install));
    } else if app.phase().can_stop() {
        icon_button(c, first, icons::CLOSE, "CANCELAR INÍCIO", Look::Quiet, Act::StopStart);
    } else {
        disabled(c, first, if app.phase().starting() { "INICIANDO" } else if playing { "EM EXECUÇÃO" } else { "INICIAR" });
    }
    let second = Rect::new(x + half + 18.0, by, half, 56.0);
    if lost {
        icon_button(c, second, icons::FOLDER, "ESCOLHER A PASTA", Look::Advice, Act::PickSource);
    } else {
        icon_button(c, second, icons::GEAR, "OTIMIZAR PARA MEU PC", Look::Advice, Act::Go(Page::Optimize));
    }

    let y = by + 56.0 + 22.0;
    c.rule(x, y, w, skin::edge().alpha(0.7));
    let runtime = install.and_then(|i| i.version.clone()).map_or("—".into(), |v| v.trim_start_matches('v').to_owned());
    let native = app.root.as_deref().is_some_and(crate::core::native::available);
    let tiles = [
        (icons::TIMER, "Motor", runtime),
        ("", "Render nativo", if !native { "Não incluído" } else if app.prefs.native { "Ligado" } else { "Desligado" }.to_owned()),
        (icons::SLIDERS, "Predefinição", app.settings.as_ref().map_or("—".into(), |s| crate::core::catalog::index("profile").map_or("—".into(), |i| ROWS[i].show(&s.value(i))))),
        ("", "Gravação", if app.root.is_none() { "—" } else if app.writable() { "Liberada" } else { "Desativada" }.to_owned()),
    ];
    let (gap, ty) = (10.0, y + 20.0);
    let tw = (w - gap * 3.0) / 4.0;
    // Two lines per value when one of them needs it, with every name at the same height.
    let tight = tiles.iter().any(|(_, _, v)| c.measure(v, TINY) > tw - 20.0);
    for (i, (icon, name, value)) in tiles.iter().enumerate() {
        let t = Rect::new(x + i as f32 * (tw + gap), ty, tw, 96.0);
        if i == 3 {
            let open = app.root.is_some() && app.writable();
            let act = app.root.is_some().then_some(if open { Act::ForbidWrites } else { Act::AllowWrites });
            switch(c, t, open, act, WRITING);
        } else if i == 1 {
            switch(c, t, native && app.prefs.native, native.then_some(Act::Native), NATIVE);
        } else if i == 2 {
            preset(app, c, t, popup);
            icons::draw(c, icon, t.x + 12.0, t.y + 12.0, 24.0, SOFT);
        } else {
            card(c, t, Tint::Plain);
            icons::draw(c, icon, t.x + 12.0, t.y + 12.0, 24.0, SOFT);
        }
        if !tight {
            c.text(name, t.x + 13.0, t.y + 43.0, SMALL, MUTED);
            fitting(c, &[value], t.x + 13.0, t.y + 63.0, tw - 20.0, TEXT);
        } else {
            c.text(name, t.x + 13.0, t.y + 36.0, SMALL, MUTED);
            c.wrap(value, t.x + 13.0, t.y + 55.0, tw - 18.0, TINY, TEXT);
        }
    }
}

/// A card that is also a switch: lit while on, dark while off, and only a card without an action.
fn switch(c: &mut Canvas, t: Rect, open: bool, act: Option<Act>, id: u64) {
    card(c, t, Tint::Plain);
    let feel = act.map_or_else(Feel::default, |act| c.target(t, act));
    let lit = c.motion.to(id, if open { 1.0 } else { 0.0 });
    let accent = skin::accent();
    if lit > 0.02 {
        c.glow(t, accent.alpha(0.16 * lit), 12.0, skin::r_card());
        c.gradient(t, [accent.alpha(0.20 * lit), accent.alpha(0.10 * lit), accent.alpha(0.05 * lit)], 170.0, skin::r_card());
    }
    answer(c, t, &feel, lit);
    let color = MUTED.mix_srgb(accent, lit);
    let bulb = Rect::new(t.x + 19.0, t.y + 19.0, 10.0, 10.0);
    if lit > 0.02 {
        c.glow(bulb, accent.alpha(0.55 * lit), 11.0, 5.0);
    }
    c.fill(bulb, color.alpha(0.45 + 0.55 * lit), 5.0);
    c.outline(Rect::new(t.x + 15.0, t.y + 15.0, 18.0, 18.0), color, 1.4, 9.0);
}

/// The card that opens the small list of presets.
fn preset(app: &App, c: &mut Canvas, t: Rect, popup: &mut Popup) {
    card(c, t, Tint::Plain);
    let Some(row) = index("profile").filter(|_| app.settings.is_some()) else { return };
    let open = app.menu == Some(row);
    let feel = c.target(t, Act::Menu(row));
    answer(c, t, &feel, if open { 1.0 } else { 0.0 });
    let shape = if open { Shape::TriangleUp } else { Shape::TriangleDown };
    c.triangle(Rect::new(t.right() - 23.0, t.y + 21.0, 10.0, 6.0), shape, SOFT.mix_srgb(skin::accent(), feel.warm));
    if app.menu.or(app.closing.menu) == Some(row) {
        *popup = Some((row, t));
    }
}

/// How a card that is also a button answers the mouse and the keyboard.
fn answer(c: &mut Canvas, t: Rect, feel: &Feel, lit: f32) {
    if feel.warm > 0.02 {
        c.fill(t, TEXT.alpha(if feel.down { 0.09 } else { 0.05 } * feel.warm), skin::r_card());
    }
    c.outline(t, skin::edge().mix_srgb(skin::accent(), lit.max(0.45 * feel.warm)), 1.0, skin::r_card());
    if feel.focus {
        c.ring(t, skin::r_card());
    }
}

const TINY: Type = Type { size: 12.0, line: 17.0, bold: true };

/// Bold text in the largest size that fits. Each text is a shorter way to say the one before.
fn fitting(c: &mut Canvas, texts: &[&str], x: f32, y: f32, w: f32, color: Rgba) {
    let all = texts.iter().flat_map(|s| [LABEL, SMALL_B, TINY].map(|t| (*s, t)));
    let last = (texts[texts.len() - 1], TINY);
    let (text, t) = all.into_iter().find(|(s, t)| c.measure(s, *t) <= w).unwrap_or(last);
    c.fit(text, x, y + (LABEL.line - t.line) * 0.5, w, t, color);
}

fn shown(app: &App, key: &str) -> String {
    index(key).map_or(String::new(), |i| ROWS[i].show(&app.value(i)))
}

/// The upscaler the game will really use.
fn upscaler(app: &App) -> String {
    let waits = app.lacks_dlss() && index("upscaler").is_some_and(|i| app.value(i) == "dlss");
    if waits { "FSR".into() } else { shown(app, "upscaler") }
}

fn upscaling(app: &App) -> bool {
    index("upscaler").is_some_and(|i| app.value(i) != "off")
}

/// Which setting decides the size the game is drawn at. With Ray Reconstruction on, it is its mode.
fn mode_in_use(app: &App) -> &'static str {
    let rr = index("rr_mode").is_some_and(|i| !matches!(app.value(i).as_str(), "off" | "default" | ""));
    let ultra = native_on(app) && index("upscaler_mode").is_some_and(|i| app.value(i) == "ultra-quality");
    if rr && !ultra { "rr_mode" } else { "upscaler_mode" }
}

fn native_on(app: &App) -> bool {
    app.prefs.native && app.root.as_deref().is_some_and(crate::core::native::available)
}

fn summary(app: &App) -> String {
    let mut out = String::new();
    if app.settings.is_some() {
        out = if upscaling(app) { format!("{} em {}", upscaler(app), shown(app, mode_in_use(app))) } else { "Sem upscaling".into() };
    }
    if let Some(m) = &app.machine
        && let Some(size) = &m.hw.resolution
    {
        out += &format!("{}{}", if out.is_empty() { "" } else { "  •  " }, size.replace('x', " × "));
        if let Some(hz) = m.hw.refresh {
            out += &format!(" @ {hz} Hz");
        }
    }
    out
}

fn tags(app: &App) -> Vec<String> {
    let mut out = Vec::new();
    if app.settings.is_some() && upscaling(app) {
        out.push(upscaler(app));
    }
    if let Some((_, h)) = app.machine.as_ref().and_then(|m| m.hw.resolution.as_deref()).and_then(|r| r.split_once('x')) {
        out.push(format!("{h}p"));
    }
    out
}

/// Title of a side panel. Returns where its content starts.
fn heading(c: &mut Canvas, r: Rect, icon: &str, title: &str, light: Rgba, ink: Rgba) -> f32 {
    c.crown(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, 58.0), [light.alpha(0.13), light.alpha(0.055), light.alpha(0.012)], 180.0, skin::r_panel() - 1.0);
    c.gradient(Rect::new(r.x + 24.0, r.y + 1.0, r.w - 48.0, 58.0), [light.alpha(0.0), light.alpha(0.06), light.alpha(0.0)], 90.0, 0.0);
    icons::draw(c, icon, r.x + 20.0, r.y + 17.0, 26.0, ink);
    c.text(title, r.x + 56.0, r.y + 16.0, Type { size: 20.0, line: 28.0, bold: true }, TEXT);
    let y = r.y + 59.0;
    c.gradient(Rect::new(r.x + 20.0, y, r.w - 40.0, 1.0), [light.alpha(0.15), light.alpha(0.75), light.alpha(0.15)], 90.0, 0.0);
    y + 16.0
}

fn pc(app: &App, c: &mut Canvas, r: Rect) {
    panel(c, r, skin::accent());
    let top = heading(c, r, icons::CHIP, "ESTE PC", skin::accent(), skin::accent());
    let (x, w) = (r.x + 18.0, r.w - 36.0);
    let Some(m) = &app.machine else {
        c.text("Lendo o hardware…", x + 4.0, top + 4.0, BODY, MUTED);
        return;
    };
    let known = [m.hw.gpu.is_some(), m.cpu.is_some(), m.ram_total_mib > 0, m.hw.resolution.is_some(), m.hw.driver_version.is_some()];
    let read = known.iter().filter(|k| **k).count();
    c.right(&format!("{read} de 5 lidos"), r.right() - 20.0, r.y + 21.0, SMALL, if read == 5 { skin::bright() } else { GOLD_HI });

    let gap = 10.0;
    let vram = m.vram_used_mib.zip(m.hw.dedicated_mib.map(|v| v as u64)).filter(|(_, all)| *all > 0);
    let extra = if vram.is_some() { 38.0 } else { 18.0 };
    let unit = ((r.bottom() - 18.0 - top - gap * 4.0 - extra) / 5.0).clamp(54.0, 140.0);
    let mut y = top;
    let mut line = |c: &mut Canvas, icon: &str, name: &str, value: &str, h: f32, right: f32| {
        let k = Rect::new(x, y, w, h);
        card(c, k, Tint::Plain);
        icons::draw(c, icon, k.x + 14.0, k.y + (unit - 30.0) * 0.5, 30.0, skin::accent());
        let ty = k.y + (unit - 42.0) * 0.5;
        c.text(name, k.x + 57.0, ty, SMALL, MUTED);
        let short = value.trim_start_matches("NVIDIA GeForce ").trim_start_matches("AMD Radeon ");
        let short = short.split(" (").next().and_then(|s| s.split(" a ").next()).unwrap_or(value);
        fitting(c, &[value, short], k.x + 57.0, ty + 19.0, w - 67.0 - right, TEXT);
        y += h + gap;
        k
    };
    let k = line(c, icons::GPU, "Placa de vídeo", &m.gpu_name(), unit + extra, 0.0);
    let ty = k.y + (unit - 42.0) * 0.5 + 41.0;
    match vram {
        Some((used, all)) => {
            let mut text = format!("{} de {} em uso", gib(used), m.vram());
            if c.measure(&text, SMALL) > w - 67.0 {
                text = format!("{} em uso", gib(used));
            }
            c.fit(&text, k.x + 57.0, ty, w - 67.0, SMALL, SOFT);
            meter(c, Rect::new(k.x + 57.0, ty + 25.0, w - 75.0, 7.0), used as f32 / all as f32);
        }
        None => {
            c.text(&format!("{} de memória", m.vram()), k.x + 57.0, ty, SMALL, SOFT);
        }
    }
    line(c, icons::CHIP, "Processador", &m.cpu_name(), unit, 0.0);
    let freeing = app.busy("memory");
    let aimed = app.pointer.hover == Some(Act::FreeMemory) || (app.pointer.ring && app.pointer.focus == Some(Act::FreeMemory));
    let name = if freeing { "Liberando…" } else if aimed && app.freed.is_none() { "Liberar memória" } else { "Memória" };
    let value = match app.freed {
        Some((mib, _)) if mib >= 100 => format!("{} liberados", gib(mib)),
        Some(_) => "Já estava livre".into(),
        None => m.ram(),
    };
    let k = line(c, icons::RAM, name, &value, unit, 42.0);
    if m.ram_total_mib > 0 {
        memory(c, k, 1.0 - m.ram_free_mib as f32 / m.ram_total_mib as f32, freeing);
    }
    let k = line(c, icons::SCREEN, "Monitor", &m.monitor(), unit, 40.0);
    if app.busy("machine") {
        icons::draw(c, icons::REFRESH, k.right() - 41.0, k.y + unit * 0.5 - 9.0, 18.0, FAINT);
    } else {
        widgets::round(c, Rect::new(k.right() - 49.0, k.y + unit * 0.5 - 17.0, 34.0, 34.0), icons::REFRESH, Act::Analyze);
    }
    let vendor = vendor(m);
    let vw = if vendor.is_empty() { 0.0 } else { c.measure(vendor, SMALL_B) + 30.0 };
    let k = line(c, icons::SHIELD, "Driver", &m.driver(), unit, vw);
    if !vendor.is_empty() {
        badge(c, k.right() - vw - 2.0, k.y + unit * 0.5 - 12.0, vendor, Tint::Good);
    }
}

/// The memory card is a button: its ring shows what is in use and empties when idle memory is given back.
fn memory(c: &mut Canvas, k: Rect, share: f32, freeing: bool) {
    let feel = if freeing { Feel::default() } else { c.target(k, Act::FreeMemory) };
    answer(c, k, &feel, if freeing { 1.0 } else { 0.0 });
    let (x, y) = (k.right() - 28.0, k.y + k.h * 0.5);
    let share = c.motion.to(MEMORY, share);
    ring_meter(c, x, y, 14.0, share);
    let color = if freeing { skin::bright() } else { MUTED.mix_srgb(skin::bright(), feel.warm) };
    icons::draw(c, icons::BOLT, x - 7.5, y - 7.5, 15.0, color);
}

fn vendor(m: &Machine) -> &'static str {
    match m.hw.vendor {
        Some(0x10de) => "NVIDIA",
        Some(0x1002) => "AMD",
        Some(0x8086) => "Intel",
        _ => "",
    }
}

struct Notice {
    tint: Tint,
    title: String,
    detail: String,
    act: Option<(&'static str, Act)>,
    /// How to dismiss it for good, when that is allowed.
    skip: Option<Act>,
}

/// The button that solves a warning of the check, or takes to where it is solved.
fn solution(app: &App, id: &str) -> (&'static str, Act) {
    let system = |label, name| (label, Act::Fix(Fix::System(name)));
    match id {
        "rt_gi_ultra" => ("Desligar", Act::Fix(Fix::Set("rt_gi_ultra", "off"))),
        "graphics.tree_tessellation" => ("Desligar", Act::Fix(Fix::Set("tree_tessellation", "off"))),
        "shader_replace.missing" => ("Voltar ao automático", Act::Fix(Fix::Set("shader_replace", "auto"))),
        "driver.nvidia" => crate::core::preflight::driver_page(0x10de).map_or(("Ver conferência", Act::Health), |url| ("Atualizar driver", Act::Web(url.into()))),
        "windows.hags" => system("Abrir a opção", "ms-settings:display-advancedgraphics"),
        "windows.developer_mode" => system("Abrir a opção", "ms-settings:developers"),
        "windows.power_plan" => system("Abrir energia", "ms-settings:powersleep"),
        "system.pagefile" => system("Ajustar memória virtual", "SystemPropertiesPerformance.exe"),
        "config.ignored_env_ini" | "overlay.stale_mfg_unlocker" | "overlay.stale_dxgi_proxy" => {
            app.root.clone().map_or(("Ver conferência", Act::Health), |root| ("Abrir a pasta", Act::Open(root)))
        }
        id if id.starts_with("game.") => ("Ver instalação", Act::Go(Page::Install)),
        _ => ("Ver conferência", Act::Health),
    }
}

const NO_DLSS: &str = "Falta baixar o DLSS";

/// Everything known to need attention, most serious first. Nothing here is guessed.
fn notices(app: &App) -> Vec<Notice> {
    let mut out = Vec::new();
    let titles: Vec<String> = app.health_lines().and_then(Result::ok).into_iter().flatten().map(|l| l.title).collect();
    let mut add = |tint, title: &str, detail: &str, act: Option<(&'static str, Act)>| {
        let from_check = titles.iter().any(|t| t == title);
        out.push(Notice { tint, title: title.into(), detail: detail.into(), skip: match &act {
            Some((_, Act::Go(Page::Optimize))) => Some(Act::Ignore),
            Some((_, Act::Dlss)) => Some(Act::IgnoreCheck(title.into())),
            Some((_, Act::Health | Act::Fix(_) | Act::Go(Page::Install) | Act::Web(_) | Act::Open(_))) if tint == Tint::Advice && from_check => Some(Act::IgnoreCheck(title.into())),
            _ => None,
        }, act });
    };
    if let Some(e) = &app.settings_error {
        let copies = app.root.as_ref().map(|r| ("Abrir cópias", Act::Open(r.join("settings-backup"))));
        add(Tint::Bad, "As configurações não puderam ser lidas", e, copies);
    }
    if let Some(version) = app.own.as_ref().and_then(|o| o.newer.as_ref()) {
        if app.busy("install-update") {
            add(Tint::Advice, "Atualizando o Shinka…", "Copiando e conferindo os arquivos. Ele abre de novo sozinho.", None);
        } else {
            add(Tint::Advice, "Atualização pronta", &format!("Um Shinka {version} mais novo está na pasta de atualizações. Seus ajustes e jogos salvos ficam como estão."), Some(("Atualizar agora", Act::Update)));
        }
    }
    if let Some(Update::New { version, page, parcel }) = &app.update {
        if app.busy("install-update") {
            let now = app.parcel.as_ref().map_or_else(String::new, |p| crate::ui::setup::download(p).1);
            add(Tint::Advice, "Atualizando o Shinka", &now, Some(("Cancelar", Act::StopUpdate)));
        } else {
            let way = if parcel.is_some() && app.own.is_some() { ("Atualizar agora", Act::Update) } else { ("Abrir página", Act::Web(page.clone())) };
            add(Tint::Advice, "Atualização disponível", &format!("Saiu o Shinka {version}. Você usa o {VERSION}."), Some(way));
        }
    }
    let checked = app.health_lines();
    let mut calm = None;
    match &checked {
        None => {}
        Some(Err(_)) => add(Tint::Advice, "Conferência não terminou", "O PC e o jogo não puderam ser conferidos.", Some(("Conferir de novo", Act::Refresh))),
        Some(Ok(lines)) => {
            let bad: Vec<_> = lines.iter().filter(|l| l.level <= Level::Warning)
                .filter(|l| l.level == Level::Problem || !app.prefs.ignored.contains(&check_id(&l.title)))
                .collect();
            if bad.is_empty() {
                calm = Some(plural(lines.len(), "item conferido, nenhum problema.", "itens conferidos, nenhum problema."));
            }
            // One notice each, so every one has its own way out.
            for line in bad {
                let tint = if line.level == Level::Problem { Tint::Bad } else { Tint::Advice };
                add(tint, &line.title, &line.detail, Some(solution(app, &line.id)));
            }
        }
    }
    if app.lacks_dlss() && !app.prefs.ignored.contains(&check_id(NO_DLSS)) && index("upscaler").is_some_and(|i| app.value(i) == "dlss") {
        match app.fetching() {
            Some(now) => add(Tint::Advice, "Baixando o DLSS", &now, None),
            None => add(Tint::Advice, NO_DLSS, "O Shinka baixa direto da NVIDIA. Até lá, o jogo usa FSR.", Some(("Baixar agora", Act::Dlss))),
        }
    }
    if app.root.is_none() && app.own.is_some() {
        add(Tint::Advice, "Jogo ainda não preparado", "O Shinka procura a pasta do jogo e prepara tudo uma vez.", Some(("Preparar o jogo", Act::Begin)));
    } else if app.root.is_none() {
        add(Tint::Advice, "Nenhuma instalação escolhida", "Escolha a pasta para ver o estado.", Some(("Ver sugestões", Act::Go(Page::Install))));
    } else if !app.writable() {
        add(Tint::Advice, "Gravação desativada", "Para salvar ajustes ou jogar, ligue de novo.", Some(("Liberar gravação", Act::AllowWrites)));
    }
    for block in app.activity.iter().take(2) {
        add(Tint::Advice, block.title(), "A gravação espera até ele fechar.", Some(("Já fechei, conferir", Act::Refresh)));
    }
    if app.outdated() && app.preparing.is_none() {
        add(Tint::Advice, "O motor do Shinka mudou", "Prepare a pasta uma vez antes de jogar. Leva cerca de um minuto.", Some(("Ir preparar", Act::Go(Page::Install))));
    }
    if app.own.as_ref().is_some_and(|o| !o.prepared || app.preparing.is_some()) {
        if app.preparing.is_some() {
            add(Tint::Advice, "Preparando a pasta do Shinka", "Você pode acompanhar na página Instalação.", Some(("Acompanhar", Act::Go(Page::Install))));
        } else {
            let here = app.root.as_deref().zip(app.own.as_ref()).is_some_and(|(r, o)| crate::core::prefs::same(r, &o.root));
            let about = if here { "Falta uma parte da preparação nesta pasta." } else { "Por enquanto o Shinka usa outra instalação." };
            add(Tint::Advice, "Pasta própria não preparada", about, Some(("Preparar pasta", Act::Go(Page::Install))));
        }
    }
    if let Some(s) = &app.shaders {
        let native = s.native.filter(|_| app.prefs.native);
        let (title, about, tint) = super::shaders::words(native.unwrap_or(s.classic));
        let see = Some(("Abrir Shaders", Act::Go(Page::Shaders)));
        if s.lost {
            add(Tint::Bad, "Pasta dos shaders não encontrada", "Eles foram movidos para um disco que não está acessível. Ligue o disco antes de jogar.", see);
        } else {
            let engine = if native.is_some() { "Render nativo" } else { "Motor normal" };
            add(tint, &format!("{title} • {engine}"), &if tint == Tint::Good { super::shaders::total(s) } else { format!("{about} {}", super::shaders::total(s)) }, see);
        }
    }
    match &app.update {
        Some(Update::Latest) => add(Tint::Good, "Shinka atualizado", &format!("Você já tem o {VERSION} mais novo."), None),
        Some(Update::Unset) => add(Tint::Advice, "Atualizações ainda não ligadas", &format!("Você usa o Shinka {VERSION}. Falta indicar de onde vêm as versões novas."), None),
        _ => {}
    }
    let n = app.suggested();
    if n > 0 {
        add(Tint::Advice, &plural(n, "ajuste sugerido", "ajustes sugeridos"), "Estimativa, ainda não medida no jogo.", Some((if n == 1 { "Revisar ajuste" } else { "Revisar ajustes" }, Act::Go(Page::Optimize))));
    }
    if let Some(text) = calm {
        add(Tint::Good, "PC e jogo conferidos", &text, Some(("Ver conferência", Act::Health)));
    }
    if let Some(m) = &app.machine {
        match (&m.caps, &m.caps_error) {
            (Some(caps), _) if caps.gpu.is_some() => {
                let facts = m.facts();
                let text = facts.iter().find(|(n, _)| *n == "Direct3D 12").map_or("", |(_, v)| v.as_str());
                add(Tint::Good, "Direct3D 12 reconhecido", text, None);
            }
            (_, Some(_)) => add(Tint::Advice, "Direct3D 12 não conferido", "A leitura da placa falhou.", Some(("Conferir de novo", Act::Refresh))),
            _ => {}
        }
    }
    out
}

fn alerts(app: &App, c: &mut Canvas, r: Rect) {
    let list = notices(app);
    let worst = if list.iter().any(|n| n.tint == Tint::Bad) {
        Tint::Bad
    } else if list.iter().any(|n| n.tint == Tint::Advice) {
        Tint::Advice
    } else {
        Tint::Good
    };
    let light = match worst {
        Tint::Bad => CLAY,
        Tint::Advice => GOLD,
        _ => skin::accent(),
    };
    panel(c, r, light);
    let icon = if worst == Tint::Good { icons::CHECK } else { icons::WARN };
    let mut y = heading(c, r, icon, "AVISOS", light, light);
    let (x, w) = (r.x + 18.0, r.w - 36.0);
    // The search for updates has its own place at the foot of the panel.
    let foot = r.bottom() - 40.0;
    if app.root.is_some() {
        if app.busy("update") {
            c.text("Procurando atualizações…", x + 4.0, foot, LABEL, MUTED);
        } else {
            widgets::link(c, "Procurar atualizações", x + 4.0, foot, Act::CheckUpdates);
        }
    }
    let r = Rect::new(r.x, r.y, r.w, r.h - 36.0);
    for (i, n) in list.iter().enumerate() {
        let body = |c: &mut Canvas, a: Rect| {
            let title = if n.tint == Tint::Good { n.title.clone() } else { n.title.to_uppercase() };
            let mut h = c.wrap(&title, a.x, a.y, a.w, LABEL, n.tint.ink()) + 3.0;
            h += c.wrap(&n.detail, a.x, a.y + h, a.w, SMALL, SOFT);
            if let Some((label, act)) = &n.act {
                h += 12.0;
                action(c, Rect::new(a.x, a.y + h, a.w, 38.0), label, n.tint, act.clone());
                h += 38.0;
            }
            if let Some(skip) = &n.skip {
                h += 10.0;
                let w = c.measure("Ignorar aviso", LABEL);
                widgets::link(c, "Ignorar aviso", a.x + (a.w - w) * 0.5, a.y + h, skip.clone());
                h += 22.0;
            }
            h
        };
        let probe = Rect::new(x + 18.0, y, w - 36.0, 0.0);
        let h = c.dry(|c| body(c, probe)) + 30.0;
        let left = list.len() - i;
        if y + h > r.bottom() - 14.0 - if left > 1 { 26.0 } else { 0.0 } && i > 0 {
            c.text(&format!("e mais {}", plural(left, "aviso", "avisos")), x + 4.0, y, SMALL, MUTED);
            return;
        }
        y += card_around(c, Rect::new(x, y, w, 0.0), n.tint, body) + 12.0;
    }
    if worst == Tint::Good && y + 30.0 < r.bottom() {
        c.wrap("Nada precisa da sua atenção.", x + 4.0, y + 2.0, w, BODY, MUTED);
    }
}

/// The button of a notice, in the notice's own color.
fn action(c: &mut Canvas, r: Rect, label: &str, tint: Tint, act: Act) {
    let feel = c.target(r, act);
    let ink = tint.ink();
    c.fill(r, ink.alpha(0.13 + 0.13 * feel.warm), skin::r_small() + 1.0);
    c.outline(r, ink.alpha(0.45 + 0.4 * feel.warm), 1.0, skin::r_small() + 1.0);
    let w = c.measure(label, LABEL);
    let x = r.x + (r.w - w - 26.0) * 0.5;
    c.text(label, x, r.y + 8.0, LABEL, TEXT);
    icons::draw(c, icons::ARROW, x + w + 8.0 + 3.0 * feel.warm, r.y + 10.0, 18.0, ink);
    if feel.focus {
        c.ring(r, skin::r_small() + 1.0);
    }
}
