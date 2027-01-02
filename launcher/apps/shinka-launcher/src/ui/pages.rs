//! Page layouts. Drawing reads `App` and never changes it.
use super::{
    canvas::Canvas,
    icons, shell::{self, PAD},
    skin,
    theme::*,
    widgets::{self, Look, Tint, button, button_row, button_width, card, card_around, disabled, link, meter},
};
use crate::{
    app::{Act, App, Page, Typing, listed, plural},
    core::{
        boost::{self, BOOSTS},
        crowd::{self, CROWDS},
        rays::{self, RAYS},
        catalog::{Control, ROWS, Row, Section, Topic},
        install::Kind,
        optimizer::{Certainty, Profile},
        text_pt,
    },
};
use larp_launcher::mods::{ConflictSeverity, ModInventory, ViseStatus};
use larp_ui::{primitives::{Rect, Shape}, theme::Rgba};

pub const SLIDER_PAD: f32 = 9.0;
const ROW_H: f32 = 64.0;
const ROW_PAD: f32 = 20.0;
pub const PREPARE_BAR: u64 = 6;

#[derive(Clone, Copy, Debug, Default)]
pub struct Layout {
    pub scale: f32,
    /// Scrolling area, in window pixels.
    pub view: Rect,
    /// Height of everything in it, in design units.
    pub content: f32,
    pub menu_max: f32,
}

pub type Popup = Option<(usize, Rect)>;




/// Whether the page explains the selected setting in a panel of its own.
pub fn has_inspector(app: &App) -> bool {
    !listed(app).is_empty() && (app.settings.is_some() || app.root.is_none())
}

/// Whether that panel fits beside the page. Then the rows show only names.
pub fn beside(app: &App, w: f32) -> bool {
    has_inspector(app) && w - PAD * 2.0 > 1000.0
}

/// The setting under the pointer, whichever part of its row that is.
fn pointed(app: &App) -> Option<usize> {
    match app.pointer.hover.as_ref()? {
        Act::Inspect(i) | Act::Toggle(i) | Act::Pick(i, _) | Act::Menu(i) | Act::Slide(i) | Act::Edit(i) | Act::Reset(i) => Some(*i),
        _ => None,
    }
}

/// The line that opens the advanced part of a page.
fn fold(app: &App, c: &mut Canvas, a: Rect, y: f32, detail: &str) -> f32 {
    let r = Rect::new(a.x, y, a.w, 50.0);
    let feel = c.target(r, Act::Fold);
    c.fill(r, skin::raised().mix_srgb(skin::hover(), feel.warm).alpha(0.6), skin::r_card());
    c.outline(r, skin::edge().mix_srgb(skin::accent(), feel.warm * 0.5).alpha(0.8), 1.0, skin::r_card());
    let shape = if app.fold { Shape::TriangleUp } else { Shape::TriangleDown };
    c.triangle(Rect::new(r.x + 18.0, r.y + 22.0, 10.0, 6.0), shape, SOFT.mix_srgb(skin::accent(), feel.warm));
    let used = c.text("Avançado", r.x + 40.0, r.y + 14.0, LABEL, TEXT);
    c.fit(detail, r.x + 54.0 + used, r.y + 15.0, r.w - used - 72.0, SMALL, MUTED);
    if feel.focus {
        c.ring(r, skin::r_card());
    }
    70.0
}

/// A card for one entry of a list. Returns the area for its text and controls.
fn entry(c: &mut Canvas, a: Rect, y: f32, h: f32) -> Rect {
    let r = Rect::new(a.x, y, a.w, h);
    if c.visible(r) {
        card(c, r, Tint::Plain);
    }
    r.inset(18.0, 0.0)
}

/// A titled block in a card. Returns the height it used, with the space after it.
fn section(c: &mut Canvas, a: Rect, y: f32, tint: Tint, draw: impl Fn(&mut Canvas, Rect) -> f32) -> f32 {
    card_around(c, Rect::new(a.x, y, a.w, 0.0), tint, draw) + 16.0
}

pub fn body(app: &App, c: &mut Canvas, a: Rect, popup: &mut Popup) -> f32 {
    if !app.query.trim().is_empty() {
        return settings(app, c, a, popup);
    }
    match app.page {
        // Drawn by `home`, which has panels of its own.
        Page::Home => 0.0,
        Page::Install => install(app, c, a),
        Page::Style => super::style::draw(app, c, a),
        _ if app.root.is_none() => nothing(app, c, a),
        Page::Optimize => optimize(app, c, a),
        Page::Settings(_) => settings(app, c, a, popup),
        Page::Mods => mods(app, c, a),
        Page::Saves => saves(app, c, a),
        Page::Lab => super::lab::draw(app, c, a),
        Page::Shaders => super::shaders::draw(app, c, a),
    }
}

fn nothing(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    if app.own.is_some() {
        c.text("O jogo ainda não foi preparado", a.x, a.y + 24.0, HEAD, TEXT);
        let y = a.y + 54.0 + c.wrap("Esta página abre depois da preparação. O Shinka só precisa da pasta do jogo.", a.x, a.y + 54.0, a.w.min(620.0), BODY, SOFT) + 16.0;
        button_row(c, a.x, y, &[("Preparar o jogo", Look::Primary, Act::Begin)]);
        return y + 58.0 - a.y;
    }
    c.text("Escolha uma instalação primeiro", a.x, a.y + 24.0, HEAD, TEXT);
    let y = a.y + 54.0 + c.wrap("Esta página lê os arquivos da instalação preparada, a pasta que tem o ShinkaJogo.exe.", a.x, a.y + 54.0, a.w.min(620.0), BODY, SOFT) + 16.0;
    button_row(c, a.x, y, &[("Escolher pasta", Look::Primary, Act::PickFolder), ("Ver sugestões", Look::Quiet, Act::Go(Page::Install))]);
    y + 58.0 - a.y
}

fn intro(c: &mut Canvas, a: Rect, text: &str) -> f32 {
    c.wrap(text, a.x, a.y, a.w.min(760.0), BODY, SOFT) + 18.0
}








// ---------------------------------------------------------------- optimizer

fn optimize(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let mut y = a.y + intro(c, a, "Escolha um perfil. Nada muda até você aplicar. As sugestões são estimativas, ainda não medidas no jogo.");
    let mut x = a.x;
    for p in Profile::all() {
        let w = c.measure(p.title(), LABEL) + 28.0;
        if x + w > a.right() {
            x = a.x;
            y += 46.0;
        }
        let r = Rect::new(x, y, w, 38.0);
        let feel = c.target(r, Act::Profile(p));
        let on = app.profile == p;
        if on {
            c.glow(r, GOLD.alpha(0.22), 10.0, 8.0);
            c.gradient(r, [GOLD_HI, GOLD, GOLD.mix_srgb(skin::ink(), 0.12)], 160.0, 8.0);
        } else {
            c.fill(r, skin::raised().mix_srgb(skin::hover(), feel.warm).alpha(0.85), 8.0);
            c.outline(r, skin::edge().mix_srgb(GOLD, feel.warm * 0.7), 1.0, 8.0);
        }
        c.center(p.title(), r, LABEL, if on { ON_COLOR } else { TEXT });
        if feel.focus {
            c.ring(r, 8.0);
        }
        x += w + 8.0;
    }
    // The last one is the user's own: the options themselves.
    let own = "Personalizado";
    let w = button_width(c, own, false);
    if x + w > a.right() {
        x = a.x;
        y += 46.0;
    }
    button(c, Rect::new(x, y, w, 38.0), own, Look::Quiet, Act::Go(Page::Settings(Section::Graphics)));
    y += 52.0;
    y += c.wrap(app.profile.about(), a.x, y, a.w.min(820.0), BODY, SOFT) + 20.0;

    if let Some(done) = &app.applied {
        let r = Rect::new(a.x, y, a.w, 66.0);
        card(c, r, Tint::Good);
        c.text(&format!("{} aplicado", done.profile.title()), r.x + 18.0, r.y + 11.0, LABEL, skin::bright());
        c.text(&format!("{}. A configuração anterior ficou guardada.", plural(done.count, "mudança gravada e conferida", "mudanças gravadas e conferidas")), r.x + 18.0, r.y + 34.0, SMALL, SOFT);
        if let Some(id) = &done.backup {
            let w = button_width(c, "Desfazer", false);
            button(c, Rect::new(r.right() - w - 14.0, r.y + 14.0, w, 38.0), "Desfazer", Look::Quiet, Act::Restore(id.clone()));
        }
        y += 84.0;
    }

    let (Some(plan), Some(machine)) = (&app.plan, &app.machine) else {
        let text = if let Some(e) = &app.settings_error { e.as_str() } else { "Analisando este PC…" };
        y += c.wrap(text, a.x, y, a.w, BODY, MUTED);
        return y - a.y;
    };

    if let Some(start) = &plan.start {
        let w = a.w.min(820.0);
        y += c.wrap(&start.why, a.x, y, w, BODY, TEXT) + 6.0;
        for text in &start.warnings {
            y += c.wrap(text, a.x, y, w, BODY, GOLD_HI) + 6.0;
        }
        link(c, &format!("Ver {}", Profile::Preset(start.preset).title()), a.x, y + 2.0, Act::Profile(Profile::Preset(start.preset)));
        y += 44.0;
    }
    if !plan.proposals.is_empty() {
        let (wide, n) = (a.w > 860.0, app.chosen());
        let cols = if wide { (a.w * 0.30, a.w * 0.24) } else { (a.w * 0.42, a.w * 0.48) };
        c.text(&plural(plan.proposals.len(), "mudança proposta", "mudanças propostas"), a.x, y + 8.0, HEAD, TEXT);
        let label = if n == 0 { "Aplicar".to_owned() } else { format!("Aplicar {n}") };
        let bw = button_width(c, &label, false).max(120.0);
        let apply = Rect::new(a.right() - bw, y, bw, 38.0);
        if n == 0 || app.writing() {
            disabled(c, apply, if app.writing() { "Gravando…" } else { &label });
        } else {
            button(c, apply, &label, Look::Advice, Act::Apply);
        }
        let cw = button_width(c, "Cancelar", false);
        button(c, Rect::new(apply.x - cw - 10.0, y, cw, 38.0), "Cancelar", Look::Quiet, Act::Go(Page::Home));
        y += 52.0;
        for (i, p) in plan.proposals.iter().enumerate() {
            let row = &ROWS[p.row];
            let tx = a.x + 50.0;
            let (reason_x, reason_w) = if wide { (a.x + cols.0 + cols.1 + 40.0, a.w - cols.0 - cols.1 - 58.0) } else { (tx, a.w - 68.0) };
            let effect = format!("Efeito provável: {}", lower(p.impact));
            let text_h = c.wrap_height(&p.reason, reason_w, SMALL) + c.wrap_height(&effect, reason_w, SMALL);
            let h = if wide { (text_h + 26.0).max(64.0) } else { 62.0 + text_h };
            let r = Rect::new(a.x, y, a.w, h);
            if c.visible(r) {
                card(c, Rect::new(a.x, y, a.w, h), if p.selected { Tint::Advice } else { Tint::Plain });
                c.fit(row.label, tx, y + 12.0, cols.0 - 50.0, LABEL, TEXT);
                c.fit(row.group, tx, y + 34.0, cols.0 - 50.0, SMALL, MUTED);
                let vx = a.x + cols.0;
                let used = c.fit(&row.show(&p.from), vx, y + 12.0, cols.1 * 0.46, BODY, MUTED);
                let ax = vx + used + 10.0;
                c.line([ax, y + 23.0], [ax + 14.0, y + 23.0], 1.6, MUTED);
                c.line([ax + 9.0, y + 18.5], [ax + 14.0, y + 23.0], 1.6, MUTED);
                c.line([ax + 9.0, y + 27.5], [ax + 14.0, y + 23.0], 1.6, MUTED);
                c.fit(&row.show(&p.to), ax + 24.0, y + 12.0, (cols.1 - used - 40.0).max(60.0), LABEL, GOLD_HI);
                let tone = match p.certainty {
                    Certainty::Documented => skin::accent(),
                    Certainty::Estimate => SOFT,
                    Certainty::Unsure => CLAY,
                };
                c.text(p.certainty.title(), vx, y + 34.0, SMALL_B, tone);
                let ry = if wide { y + 12.0 } else { y + 56.0 };
                let used = c.wrap(&p.reason, reason_x, ry, reason_w, SMALL, SOFT);
                c.wrap(&effect, reason_x, ry + used, reason_w, SMALL, MUTED);
            }
            widgets::check(c, Rect::new(a.x + 16.0, y + 14.0, 20.0, 20.0), p.selected, Act::Tick(i));
            y += h + 8.0;
        }
        y += 16.0;
    } else {
        c.text("Sua configuração já corresponde a este perfil.", a.x, y, HEAD, TEXT);
        y += 40.0;
    }

    if app.profile == Profile::Recommended && !app.prefs.ignored.is_empty() {
        let used = c.text("Você ignorou alguns avisos.", a.x, y, BODY, MUTED);
        link(c, "Voltar a avisar", a.x + used + 14.0, y, Act::Unignore);
        y += 40.0;
    }
    y += engine(app, c, a, y);
    y += fold(app, c, a, y, "O que foi lido deste PC");
    if !app.fold {
        return y - a.y;
    }

    let col = if a.w > 860.0 { (a.w - 32.0) * 0.5 } else { a.w };
    let mut left = y;
    let listing = |c: &mut Canvas, title: &str, items: &[String], x: f32, mut y: f32| {
        if items.is_empty() {
            return y;
        }
        c.text(title, x, y, HEAD, TEXT);
        y += 32.0;
        for item in items {
            y += c.wrap(item, x, y, col, BODY, SOFT) + 8.0;
        }
        y + 12.0
    };
    left = listing(c, "O que ficou como está", &plan.notes, a.x, left);
    left = listing(c, "Não disponível neste PC", &plan.unsupported, a.x, left);
    let (fx, mut fy) = if col < a.w { (a.x + col + 32.0, y) } else { (a.x, left) };
    c.text("O que foi lido", fx, fy, HEAD, TEXT);
    let again = "Analisar de novo";
    let lw = c.measure(again, LABEL);
    if app.busy("machine") {
        c.right("Analisando…", fx + col, fy + 2.0, LABEL, MUTED);
    } else {
        link(c, again, fx + col - lw, fy + 2.0, Act::Analyze);
    }
    fy += 34.0;
    for (name, value) in machine.facts() {
        c.text(name, fx, fy, SMALL, MUTED);
        fy += c.wrap(&value, fx + 142.0, fy, col - 142.0, SMALL, TEXT) + 6.0;
    }
    left.max(fy) - a.y
}

/// The choice between the two engines, where the package brings both.
fn engine(app: &App, c: &mut Canvas, a: Rect, top: f32) -> f32 {
    if !app.root.as_deref().is_some_and(crate::core::native::available) {
        return 0.0;
    }
    let mut y = top;
    c.text("Motor do jogo", a.x, y, HEAD, TEXT);
    y += 32.0;
    let about = "Experimental. A primeira abertura prepara tudo e pode passar de meia hora. Usa uma cópia dos jogos salvos: o progresso de um motor não aparece no outro.";
    let w = a.w - 200.0;
    let h = 46.0 + c.wrap_height(about, w, SMALL);
    let r = entry(c, a, y, h);
    c.text("Render nativo", r.x, y + 11.0, LABEL, TEXT);
    c.wrap(about, r.x, y + 33.0, w, SMALL, MUTED);
    widgets::toggle(c, r.right(), y + h * 0.5, app.prefs.native, 19, Act::Native);
    y += h + 8.0;
    y + 18.0 - top
}

/// How many people and cars, for the native engine: under Experimental, or where a search finds them.
fn crowds(app: &App, c: &mut Canvas, a: Rect, top: f32) -> f32 {
    let Some(s) = &app.settings else { return 0.0 };
    let found = listed_crowds(app);
    if found.is_empty() {
        return 0.0;
    }
    let mut y = top + 12.0;
    c.fill(Rect::new(a.x, y + 5.0, 3.0, 17.0), skin::accent(), 1.5);
    c.text("Ruas: pessoas e carros", a.x + 13.0, y, HEAD, TEXT);
    y += 36.0;
    let native = app.prefs.native && app.root.as_deref().is_some_and(crate::core::native::available);
    if !native {
        y += c.wrap("Só vale com o render nativo ligado. O motor normal ignora esta escolha.", a.x, y, a.w, BODY, GOLD) + 8.0;
    }
    let options = crowd::AMOUNTS.map(|v| (v.to_owned(), if v == crowd::NORMAL { "Normal".to_owned() } else { v.to_owned() }));
    for i in found {
        let crowd = &CROWDS[i];
        let w = a.w - 330.0;
        let h = 46.0 + c.wrap_height(crowd.about, w, SMALL);
        let r = entry(c, a, y, h);
        c.text(crowd.label, r.x, y + 11.0, LABEL, TEXT);
        c.wrap(crowd.about, r.x, y + 33.0, w, SMALL, MUTED);
        widgets::segmented(c, r.right(), y + h * 0.5, 290.0, &options, crowd::amount(s.cfg(), crowd), |v| Act::Crowd(i, v));
        y += h + 8.0;
    }
    y - top
}

fn listed_crowds(app: &App) -> Vec<usize> {
    let query = plain(app.query.trim());
    let all = query.is_empty() && app.page == Page::Settings(Section::Experimental);
    let words = |c: &crowd::Crowd| plain(&format!("{} pessoas transito quantidade densidade", c.label));
    (0..CROWDS.len()).filter(|&i| all || query.len() > 1 && words(&CROWDS[i]).contains(&query)).collect()
}

/// Ray tracing choices that are not settings of the game: in RT, or where a search finds them.
fn rays(app: &App, c: &mut Canvas, a: Rect, top: f32) -> f32 {
    let Some(s) = &app.settings else { return 0.0 };
    let found = listed_rays(app);
    if found.is_empty() {
        return 0.0;
    }
    let mut y = top + 12.0;
    c.fill(Rect::new(a.x, y + 5.0, 3.0, 17.0), skin::accent(), 1.5);
    c.text("Modelo e extras do ray tracing", a.x + 13.0, y, HEAD, TEXT);
    y += 36.0;
    let native = app.prefs.native && app.root.as_deref().is_some_and(crate::core::native::available);
    for i in found {
        let ray = &RAYS[i];
        let about = if ray.native_only && !native { format!("{} Só vale no render nativo.", ray.about) } else { ray.about.to_owned() };
        let options: Vec<_> = ray.options.iter().map(|(v, l)| ((*v).to_owned(), (*l).to_owned())).collect();
        let w = a.w - 330.0;
        let h = 46.0 + c.wrap_height(&about, w, SMALL);
        let r = entry(c, a, y, h);
        c.text(ray.label, r.x, y + 11.0, LABEL, TEXT);
        c.wrap(&about, r.x, y + 33.0, w, SMALL, MUTED);
        widgets::segmented(c, r.right(), y + h * 0.5, 290.0, &options, rays::value(s.cfg(), ray), |v| Act::Ray(i, v));
        y += h + 8.0;
    }
    y - top
}

fn listed_rays(app: &App) -> Vec<usize> {
    let query = plain(app.query.trim());
    let all = query.is_empty() && app.page == Page::Settings(Section::Graphics) && app.topic == Topic::Rays;
    let words = |r: &rays::Ray| plain(&format!("{} rt ray tracing luz {}", r.label, r.key));
    (0..RAYS.len()).filter(|&i| all || query.len() > 1 && words(&RAYS[i]).contains(&query)).collect()
}

/// The engine's extra switches: under Experimental, those of ray tracing in RT, or the ones a search finds.
fn boosts(app: &App, c: &mut Canvas, a: Rect, top: f32) -> f32 {
    let Some(s) = &app.settings else { return 0.0 };
    let mut y = top;
    let mut group = "";
    let native = app.prefs.native && app.root.as_deref().is_some_and(crate::core::native::available);
    if native && !listed_boosts(app).is_empty() {
        y += c.wrap("O render nativo está ligado: estas chaves só valem no motor normal.", a.x, y, a.w, BODY, GOLD) + 8.0;
    }
    for i in listed_boosts(app) {
        let b = &BOOSTS[i];
        if b.group != group {
            group = b.group;
            y += 12.0;
            c.fill(Rect::new(a.x, y + 5.0, 3.0, 17.0), skin::accent(), 1.5);
            c.text(group, a.x + 13.0, y, HEAD, TEXT);
            y += 36.0;
        }
        let w = a.w - 200.0;
        let h = 46.0 + c.wrap_height(b.about, w, SMALL);
        let r = entry(c, a, y, h);
        c.text(b.label, r.x, y + 11.0, LABEL, TEXT);
        c.wrap(b.about, r.x, y + 33.0, w, SMALL, MUTED);
        widgets::toggle(c, r.right(), y + h * 0.5, boost::is_on(s.cfg(), b), 20 + i as u64, Act::Boost(i));
        y += h + 8.0;
    }
    y - top
}

fn listed_boosts(app: &App) -> Vec<usize> {
    let query = plain(app.query.trim());
    let here = |b: &crate::core::boost::Boost| query.is_empty() && if b.group == boost::RAYS {
        app.page == Page::Settings(Section::Graphics) && app.topic == Topic::Rays
    } else {
        app.page == Page::Settings(Section::Experimental)
    };
    let found = |b: &crate::core::boost::Boost| query.len() > 1 && plain(&format!("{} {}", b.label, b.group)).contains(&query);
    (0..BOOSTS.len()).filter(|&i| here(&BOOSTS[i]) || found(&BOOSTS[i])).collect()
}

/// Lower case without the accents of Portuguese, to compare what was typed.
fn plain(text: &str) -> String {
    text.to_lowercase().chars().map(|c| match c {
        'á' | 'à' | 'â' | 'ã' => 'a',
        'é' | 'ê' => 'e',
        'í' => 'i',
        'ó' | 'ô' | 'õ' => 'o',
        'ú' | 'ü' => 'u',
        'ç' => 'c',
        other => other,
    }).collect()
}

fn lower(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or(String::new(), |f| f.to_lowercase().collect::<String>() + chars.as_str())
}

// ---------------------------------------------------------------- settings

fn settings(app: &App, c: &mut Canvas, a: Rect, popup: &mut Popup) -> f32 {
    let mut y = a.y;
    if let Some(e) = &app.settings_error {
        y += c.wrap(&format!("O arquivo de configurações não pôde ser lido, então nada aqui pode ser salvo. {e}"), a.x, y, a.w, BODY, CLAY) + 14.0;
    } else if app.root.is_none() {
        y += c.wrap("Nenhuma instalação escolhida: estes são os valores padrão.", a.x, y, a.w, BODY, GOLD) + 14.0;
    } else if app.settings.is_none() {
        c.text("Lendo as configurações…", a.x, y, BODY, MUTED);
        return 40.0;
    }
    let rows = listed(app);
    let extra = listed_boosts(app).len() + listed_crowds(app).len() + listed_rays(app).len();
    if rows.is_empty() && extra == 0 {
        c.text("Nenhuma configuração com esse nome.", a.x, y + 10.0, HEAD, TEXT);
        c.text("Tente uma palavra só, como sombra, textura ou latência.", a.x, y + 42.0, BODY, SOFT);
        return 90.0;
    }
    let searching = !app.query.trim().is_empty();
    if searching {
        y += c.wrap(&plural(rows.len() + extra, "resultado", "resultados"), a.x, y, a.w, BODY, SOFT) + 8.0;
    } else if app.page == Page::Settings(Section::Graphics) && app.topic == Topic::Nvidia {
        // Names nobody is born knowing: say what they are before listing them.
        y += section(c, a, y, Tint::Good, |c, a| {
            icons::draw(c, icons::INFO, a.x, a.y + 1.0, 20.0, skin::accent());
            c.text("Em poucas palavras", a.x + 32.0, a.y, LABEL, skin::bright());
            26.0 + c.wrap(app.topic.about(), a.x + 32.0, a.y + 26.0, a.w - 32.0, BODY, SOFT)
        });
    } else if let Page::Settings(s) = app.page {
        let about = if s == Section::Graphics { app.topic.about() } else { s.about() };
        y += c.wrap(about, a.x, y, a.w, BODY, SOFT) + 10.0;
    }

    if app.lacks_dlss() && rows.iter().any(|&i| ROWS[i].key() == "upscaler" || (ROWS[i].section, ROWS[i].topic) == (Section::Graphics, Topic::Nvidia)) {
        y += section(c, a, y, Tint::Advice, |c, a| {
            c.text("Falta baixar o DLSS", a.x, a.y, LABEL, GOLD_HI);
            if let Some(now) = app.fetching() {
                return 26.0 + c.wrap(&now, a.x, a.y + 26.0, a.w, BODY, SOFT);
            }
            let h = 26.0 + c.wrap("O Shinka baixa direto da NVIDIA e instala sozinho. Até lá, o jogo usa FSR.", a.x, a.y + 26.0, a.w, BODY, SOFT) + 10.0;
            link(c, "Baixar agora", a.x, a.y + h, Act::Dlss);
            h + 26.0
        });
    }
    // With ray tracing, the settings of the game come first and the extra switches close the page.
    let rays_page = !searching && app.page == Page::Settings(Section::Graphics) && app.topic == Topic::Rays;
    if !rays_page {
        y += crowds(app, c, a, y);
        y += rays(app, c, a, y);
        y += boosts(app, c, a, y);
    }
    // Each group is a card of its own.
    let w = a.w - ROW_PAD * 2.0;
    let short = beside(app, c.w);
    for group in rows.chunk_by(|a, b| (ROWS[*a].group, ROWS[*a].section, ROWS[*a].topic) == (ROWS[*b].group, ROWS[*b].section, ROWS[*b].topic)) {
        let first = &ROWS[group[0]];
        y += 12.0;
        if c.visible(Rect::new(a.x, y, a.w, 26.0)) {
            let place = if first.section == Section::Graphics { first.topic.title() } else { first.section.title() };
            let title = if searching { format!("{place}: {}", first.group) } else { first.group.into() };
            c.fill(Rect::new(a.x, y + 5.0, 3.0, 17.0), skin::accent(), 1.5);
            c.text(&title, a.x + 13.0, y, HEAD, if searching { SOFT } else { TEXT });
        }
        y += 36.0;
        let heights: Vec<f32> = group.iter().map(|&i| ROW_H - SMALL.line + if short { 2.0 } else { c.wrap_height(ROWS[i].about, label_width(&ROWS[i], w), SMALL) }).collect();
        let whole = Rect::new(a.x, y, a.w, heights.iter().sum());
        if c.visible(whole) {
            card(c, whole, Tint::Plain);
        }
        for (n, (&i, h)) in group.iter().zip(heights).enumerate() {
            setting(app, c, i, Rect::new(a.x + ROW_PAD, y, w, h), n == 0, popup);
            y += h;
        }
        y += 10.0;
    }
    if rays_page {
        y += rays(app, c, a, y);
        y += boosts(app, c, a, y);
    }
    y - a.y
}

/// Room for the control and its reset button, by kind.
fn control_width(row: &Row, w: f32) -> f32 {
    let full: f32 = match row.control {
        Control::Toggle => 170.0,
        Control::Number { .. } => 200.0,
        Control::Slider { .. } => 330.0,
        _ => 270.0,
    };
    full.min(w * 0.5)
}
fn label_width(row: &Row, w: f32) -> f32 {
    w - control_width(row, w) - 14.0
}

fn setting(app: &App, c: &mut Canvas, i: usize, r: Rect, first: bool, popup: &mut Popup) {
    let row = &ROWS[i];
    let value = app.value(i);
    let changed = app.settings.as_ref().is_some_and(|s| s.saved_value(i) != value);
    let custom = !value.eq_ignore_ascii_case(row.default());
    let seen = c.visible(r);
    let short = beside(app, c.w);
    let picked = explained(app, &[]) == Some(i);
    c.catcher(r, Act::Inspect(i));
    if seen {
        if picked {
            c.fill(Rect::new(r.x - ROW_PAD + 4.0, r.y + 4.0, r.w + ROW_PAD * 2.0 - 8.0, r.h - 8.0), skin::accent().alpha(0.04), skin::r_small());
            c.fill(Rect::new(r.x - ROW_PAD + 4.0, r.y + 14.0, 3.0, r.h - 28.0), skin::accent(), 1.5);
        }
        if !first {
            c.rule(r.x, r.y, r.w, skin::edge().alpha(0.35));
        }
    }
    let ctl = control_width(row, r.w);
    let lw = label_width(row, r.w);
    let cy = r.y + r.h * 0.5;
    if seen {
        if changed {
            c.fill(Rect::new(r.x - 11.0, r.y + 19.0, 6.0, 6.0), GOLD, 3.0);
        }
        if short {
            c.fit(row.label, r.x, cy - LABEL.line * 0.5, lw, LABEL, TEXT);
        } else {
            c.fit(row.label, r.x, r.y + 10.0, lw, LABEL, TEXT);
            c.wrap(row.about, r.x, r.y + 32.0, lw, SMALL, MUTED);
        }
    }
    let mut right = r.right();
    if custom {
        // Always drawn at the same place, so controls stay aligned.
        let b = Rect::new(right - 26.0, cy - 13.0, 26.0, 26.0);
        let feel = c.target(b, Act::Reset(i));
        if seen {
            if feel.hover {
                c.fill(b, skin::hover(), skin::r_small());
            }
            undo_icon(c, b, if feel.hover { TEXT } else { MUTED });
            if feel.focus {
                c.ring(b.inset(2.0, 2.0), skin::r_small() - 2.0);
            }
        }
    }
    right -= 36.0;
    let max = ctl - 36.0;
    match row.control {
        Control::Toggle => widgets::toggle(c, right, cy, value == "on", 1000 + i as u64, Act::Toggle(i)),
        Control::Slider { min, max: top, .. } => {
            let text = row.show(&value);
            c.right(&text, right, cy - 11.0, LABEL, TEXT);
            let tw = 150.0f32.min(max - 118.0).max(60.0);
            let track = Rect::new(right - 112.0 - tw, cy - 2.0, tw, 4.0);
            let grab = Rect::new(track.x - SLIDER_PAD, cy - 14.0, tw + 2.0 * SLIDER_PAD, 28.0);
            let feel = c.target(grab, Act::Slide(i));
            let now = value.parse::<f32>().unwrap_or(min as f32).max(min as f32);
            let f = ((now - min as f32) / (top - min).max(1) as f32).clamp(0.0, 1.0);
            c.fill(track, skin::edge(), 2.0);
            c.gradient(Rect::new(track.x, track.y, tw * f, 4.0), [skin::accent().mix_srgb(skin::ink(), 0.2), skin::accent(), skin::bright()], 90.0, 2.0);
            let lit = if feel.down { 1.0 } else { feel.warm };
            let k = 7.5 + 1.5 * lit;
            let knob = Rect::new(track.x + tw * f - k, cy - k, k * 2.0, k * 2.0);
            c.glow(knob, skin::accent().alpha(0.35 * lit), 9.0, k);
            c.fill(knob, TEXT.mix_srgb(skin::bright(), lit), k);
            if feel.focus {
                c.ring(knob, k);
            }
        }
        Control::Number { .. } => {
            let b = Rect::new(right - 150.0, cy - 18.0, 150.0, 36.0);
            let feel = c.field(b, Act::Edit(i));
            let typing = match &app.typing {
                Some(Typing::Number(n, text)) if *n == i => Some(text),
                _ => None,
            };
            c.fill(b, if typing.is_some() || feel.hover { skin::hover() } else { skin::raised() }, skin::r_small() + 2.0);
            c.outline(b, if typing.is_some() { skin::accent() } else { skin::edge() }, 1.0, skin::r_small() + 2.0);
            match typing {
                Some(text) => {
                    let w = c.text(text, b.x + 12.0, cy - 11.0, BODY, TEXT);
                    c.fill(Rect::new(b.x + 13.0 + w, cy - 9.0, 1.5, 18.0), skin::accent(), 0.0);
                }
                None => {
                    c.fit(&row.show(&value), b.x + 12.0, cy - 11.0, 126.0, BODY, TEXT);
                }
            }
            if feel.focus {
                c.ring(b, skin::r_small() + 2.0);
            }
        }
        Control::Choice | Control::Monitor | Control::Preset => {
            let options = app.options(i);
            if row.control != Control::Choice || !widgets::segmented(c, right, cy, max, &options, &value, |v| Act::Pick(i, v)) {
                let b = Rect::new(right - 220.0f32.min(max), cy - 18.0, 220.0f32.min(max), 36.0);
                let label = options.iter().find(|(v, _)| *v == value).map_or_else(|| row.show(&value), |(_, l)| l.clone());
                widgets::select(c, b, &label, app.menu == Some(i), Act::Menu(i));
                if app.menu.or(app.closing.menu) == Some(i) {
                    *popup = Some((i, b));
                }
            }
        }
    }
}

fn undo_icon(c: &mut Canvas, r: Rect, color: Rgba) {
    let (cx, cy, k) = (r.x + r.w * 0.5, r.y + r.h * 0.5, 5.5);
    let at = |t: f32| [cx + k * t.cos(), cy + k * t.sin()];
    for i in 0..10 {
        let t = |n: i32| -2.5 + n as f32 * 0.46;
        c.line(at(t(i)), at(t(i + 1)), 1.6, color);
    }
    let tip = at(-2.5);
    c.line(tip, [tip[0] - 0.4, tip[1] - 4.6], 1.6, color);
    c.line(tip, [tip[0] + 4.6, tip[1] - 0.2], 1.6, color);
}

/// The setting being explained: the one under the pointer, or the last one used.
fn explained(app: &App, rows: &[usize]) -> Option<usize> {
    let busy = app.menu.or(match app.pointer.hover {
        _ if app.menu.is_some() => None,
        _ => pointed(app),
    });
    busy.or(app.inspected).filter(|i| rows.is_empty() || rows.contains(i))
}

pub fn inspector(app: &App, c: &mut Canvas, r: Rect) {
    let rows = listed(app);
    let Some(i) = explained(app, &rows).or(rows.first().copied()) else { return };
    let row = &ROWS[i];
    let mut y = r.y;
    icons::draw(c, icons::INFO, r.x, y + 1.0, 18.0, skin::accent());
    c.text("Sobre esta opção", r.x + 27.0, y, SMALL_B, skin::bright());
    y += 32.0;
    y += c.wrap(row.label, r.x, y, r.w, HEAD, TEXT) + 8.0;
    y += c.wrap(row.about, r.x, y, r.w, BODY, SOFT) + 16.0;
    let saved = app.settings.as_ref().map(|s| s.saved_value(i));
    let value = app.value(i);
    let choices: Vec<_> = app.options(i).into_iter().filter_map(|(raw, name)| text_pt::choice(row.key(), &raw).map(|t| (raw, name, t))).collect();
    if !choices.is_empty() {
        c.text("O que cada opção faz", r.x, y, SMALL_B, skin::bright());
        y += 26.0;
        for (raw, name, text) in choices {
            let h = 20.0 + c.wrap_height(text, r.w - 12.0, SMALL);
            if y + h > r.bottom() {
                return;
            }
            let on = raw.eq_ignore_ascii_case(&value);
            if on {
                c.fill(Rect::new(r.x, y + 1.0, 3.0, h - 1.0), skin::accent(), 1.5);
            }
            c.fit(&name, r.x + 12.0, y, r.w - 12.0, SMALL_B, if on { skin::bright() } else { TEXT });
            c.wrap(text, r.x + 12.0, y + 20.0, r.w - 12.0, SMALL, SOFT);
            y += h + 9.0;
        }
        y += 6.0;
    }
    let mut facts = vec![("Agora", row.show(&value))];
    if let Some(saved) = saved.filter(|s| *s != value) {
        facts.push(("No arquivo", row.show(&saved)));
    }
    facts.push(("Padrão", row.show(row.default())));
    facts.push(("Quando vale", row.applies().into()));
    if matches!(row.control, Control::Slider { .. } | Control::Number { .. }) {
        facts.push(("Aceita", row.limits()));
    }
    for (name, text) in facts {
        if y + 44.0 > r.bottom() {
            break;
        }
        c.text(name, r.x, y, SMALL, MUTED);
        y += 18.0;
        y += c.wrap(&text, r.x, y, r.w, BODY, TEXT) + 10.0;
    }
}


pub fn menu(app: &App, c: &mut Canvas, row: usize, anchor: Rect, open: f32) -> f32 {
    c.layer = 1;
    let live = app.menu.is_some();
    if live {
        c.catcher(Rect::new(0.0, 0.0, c.w, c.h), Act::Close);
    }
    let options = app.options(row);
    let now = app.value(row);
    // Options with an explanation get a second line for it. The small list of the home page has only names.
    let short = app.at_home();
    let notes: Vec<Option<&str>> = options.iter().map(|(v, _)| if short { None } else { text_pt::choice(ROWS[row].key(), v) }).collect();
    let step: f32 = if notes.iter().any(Option::is_some) { 52.0 } else { 34.0 };
    let widest = options.iter().map(|(_, l)| c.measure(l, BODY)).fold(0.0, f32::max);
    let widest = notes.iter().flatten().map(|n| c.measure(n, SMALL)).fold(widest, f32::max);
    let w = anchor.w.max(widest + 44.0).min(anchor.right() - shell::PAD);
    let full = options.len() as f32 * step + 12.0;
    let below = c.h - anchor.bottom() - 18.0;
    let above = anchor.y - 18.0;
    let up = below < full.min(260.0) && above > below;
    let h = full.min(if up { above } else { below }).min(440.0);
    let y = (if up { anchor.y - h - 6.0 } else { anchor.bottom() + 6.0 }).min(c.h - h - 12.0).max(12.0);
    let r = Rect::new(anchor.right() - w, y, w, h);
    let max = (full - h).max(0.0);
    // The keyboard can move past the visible part, so follow the focused option.
    let mut scroll = app.menu_scroll.min(max);
    if app.pointer.ring
        && let Some(at) = options.iter().position(|(v, _)| app.pointer.focus == Some(Act::Pick(row, v.clone())))
    {
        let top = at as f32 * step;
        scroll = scroll.min(top).max(top + step + 12.0 - h).clamp(0.0, max);
    }
    shell::unfold(c, r, open, up, live, |c| {
        c.clipped(r.inset(0.0, 6.0), |c| {
            for (n, (value, label)) in options.iter().enumerate() {
                let cell = Rect::new(r.x + 6.0, r.y + 6.0 + n as f32 * step - scroll, w - 12.0, step);
                let feel = c.target(cell, Act::Pick(row, value.clone()));
                let on = value.eq_ignore_ascii_case(&now);
                c.fill(cell, skin::hover().mix_srgb(skin::edge(), 0.35).alpha(if feel.focus { 1.0 } else { feel.warm }), skin::r_small());
                if on {
                    c.fill(Rect::new(cell.x + 6.0, cell.y + 10.0, 3.0, step - 20.0), skin::accent(), 1.5);
                }
                c.fit(label, cell.x + 18.0, cell.y + 6.0, w - 40.0, BODY, if on { skin::bright() } else { TEXT });
                if let Some(note) = notes[n] {
                    c.fit(note, cell.x + 18.0, cell.y + 28.0, w - 40.0, SMALL, MUTED);
                }
                if feel.focus {
                    c.ring(cell.inset(3.0, 3.0), skin::r_small() - 2.0);
                }
            }
        });
    });
    c.layer = 0;
    max
}

// ---------------------------------------------------------------- tools

fn mods(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let mut y = a.y + intro(c, a, if app.native_in_use() {
        "Mods do render nativo, o motor ligado agora. Ele usa arquivos .asi e .dll. Os do motor normal ficam separados."
    } else {
        "Mods do motor normal, o que está ligado agora. Os do render nativo ficam separados."
    });
    let clean = app.settings.as_ref().is_some_and(|s| s.cfg().mods.clean_launch);
    let r = entry(c, a, y, 66.0);
    c.text("Sessão limpa", r.x, y + 12.0, LABEL, TEXT);
    c.fit("Abre o jogo sem nenhum mod, para testes.", r.x, y + 34.0, r.w - 180.0, SMALL, MUTED);
    widgets::toggle(c, r.right(), y + 33.0, clean, 11, Act::CleanLaunch);
    y += 82.0;
    let Some(inv) = &app.mods else {
        c.text("Procurando mods…", a.x, y + 8.0, BODY, MUTED);
        return y + 40.0 - a.y;
    };
    for m in &inv.mods {
        let r = entry(c, a, y, 62.0);
        if c.visible(r) {
            c.fit(&m.name, r.x, y + 10.0, r.w - 210.0, LABEL, TEXT);
            c.fit(&format!("{}, {}", m.display_dir, larp_launcher::updater::format_bytes(m.size_bytes)), r.x, y + 32.0, r.w - 210.0, SMALL, MUTED);
        }
        if m.protected {
            c.right("Protegido", r.right(), y + 22.0, SMALL, MUTED);
        } else {
            let id = 5000 + m.id.bytes().fold(7u64, |h, b| h.wrapping_mul(131).wrapping_add(b.into()));
            widgets::toggle(c, r.right(), y + 31.0, m.enabled, id, Act::ToggleMod(m.id.clone()));
            let w = c.measure("Excluir", LABEL);
            link(c, "Excluir", r.right() - 80.0 - w, y + 20.0, Act::DropMod(m.id.clone()));
        }
        y += 70.0;
    }
    y += 8.0;
    if inv.mods.is_empty() {
        c.text("Nenhum mod instalado.", a.x, y, BODY, SOFT);
        y += 34.0;
    }
    for conflict in &inv.conflicts {
        let color = if conflict.severity == ConflictSeverity::Info { SOFT } else { GOLD };
        y += c.wrap(&conflict.title, a.x, y, a.w, LABEL, color);
        y += c.wrap(&conflict.detail, a.x, y, a.w.min(760.0), SMALL, SOFT) + 14.0;
    }
    if app.writing() {
        let w = button_width(c, "Trabalhando…", false);
        disabled(c, Rect::new(a.x, y, w, 38.0), "Trabalhando…");
    } else {
        button_row(c, a.x, y, &[("Importar arquivo", Look::Primary, Act::PickMod(false)), ("Importar pasta", Look::Quiet, Act::PickMod(true)), ("Atualizar lista", Look::Quiet, Act::Refresh)]);
    }
    y += 62.0;
    if !app.native_in_use() {
        y += section(c, a, y, Tint::Plain, |c, a| vise(app, inv, c, a));
    }
    y - a.y
}

/// The trainer and script host of the normal engine, made by someone else.
fn vise(app: &App, inv: &ModInventory, c: &mut Canvas, a: Rect) -> f32 {
    let mut h = c.wrap("VISE", a.x, a.y, a.w, LABEL, TEXT) + 2.0;
    let version = inv.vise.version();
    let text = match &inv.vise {
        ViseStatus::Active { version } => format!("Versão {version}, ligado. Roda scripts e plugins dentro do jogo."),
        ViseStatus::Paused { version } => format!("Versão {version}, desligado. Nada dele entra no jogo."),
        ViseStatus::ForeignProxy => "Outro mod ocupa o lugar do VISE. Ao instalar, o arquivo dele ganha uma cópia.".into(),
        ViseStatus::NotInstalled => "Não instalado. Alguns mods precisam dele para rodar scripts e plugins. É feito por outra pessoa.".into(),
    };
    h += c.wrap(&text, a.x, a.y + h, a.w.min(760.0), SMALL, SOFT) + 12.0;
    if app.writing() {
        c.text("Trabalhando…", a.x, a.y + h + 8.0, BODY, MUTED);
        return h + 38.0;
    }
    let mut items = vec![(if version.is_some() { "Atualizar VISE" } else { "Instalar VISE" }, Look::Quiet, Act::GetVise)];
    if version.is_some() {
        let on = inv.vise_active();
        items.push((if on { "Desligar" } else { "Ligar" }, Look::Quiet, Act::SwitchVise(!on)));
    }
    if let Some(on) = inv.vise_menu_enabled {
        items.push((if on { "Desligar menu" } else { "Ligar menu" }, Look::Quiet, Act::SwitchViseMenu(!on)));
    }
    let back = inv.vise_rollback_version.as_ref().map(|v| format!("Voltar à {v}"));
    if let Some(label) = &back {
        items.push((label.as_str(), Look::Quiet, Act::UndoVise));
    }
    button_row(c, a.x, a.y + h, &items);
    h + 38.0
}

/// Why the last folder was refused, with the right one when it is close by.
fn refusal(app: &App, c: &mut Canvas, a: Rect, y: f32) -> f32 {
    let Some(r) = &app.refused else { return 0.0 };
    let (x, w) = (a.x + 18.0, (a.w - 36.0).min(760.0));
    let mut h = 14.0;
    let path = r.path.display().to_string();
    let detail = r.problem.detail();
    let rows = if r.nearby.is_empty() { 0.0 } else { 30.0 + 34.0 * r.nearby.len() as f32 };
    let full = 14.0 + c.wrap_height(r.problem.title(), w, LABEL) + 4.0 + c.wrap_height(&path, w, SMALL) + 6.0 + c.wrap_height(&detail, w, BODY) + 10.0 + rows + 6.0;
    card(c, Rect::new(a.x, y, a.w, full), Tint::Bad);
    h += c.wrap(r.problem.title(), x, y + h, w, LABEL, CLAY) + 4.0;
    h += c.wrap(&path, x, y + h, w, SMALL, SOFT) + 6.0;
    h += c.wrap(&detail, x, y + h, w, BODY, TEXT) + 10.0;
    if !r.nearby.is_empty() {
        c.text("Instalação preparada encontrada perto daí:", x, y + h, BODY, SOFT);
        h += 30.0;
        for p in &r.nearby {
            let lw = c.measure("Usar esta", LABEL);
            c.fit(&p.display().to_string(), x, y + h, a.w - lw - 60.0, BODY, TEXT);
            link(c, "Usar esta", a.right() - lw - 18.0, y + h, Act::Use(p.clone()));
            h += 34.0;
        }
    }
    full + 22.0
}

/// Shinka's own folder: how to prepare it, its progress, or that it is in use.
fn own_section(app: &App, c: &mut Canvas, a: Rect, y: f32) -> f32 {
    use crate::app::Part;
    let Some(own) = &app.own else { return 0.0 };
    let w = a.w.min(760.0);
    let in_use = app.root.as_ref().is_some_and(|r| crate::core::prefs::same(r, &own.root));
    c.text("Pasta própria do Shinka", a.x, y, HEAD, TEXT);
    let mut h = 32.0;
    h += c.wrap(&own.root.display().to_string(), a.x, y + h, a.w, BODY, TEXT) + 6.0;
    if let Some(p) = &app.preparing {
        let step = p.step();
        let title = if p.stopping() { "Parando…" } else if step.title.is_empty() { "Começando…" } else { &step.title };
        c.text(title, a.x, y + h, LABEL, skin::bright());
        h += 28.0;
        let bar = Rect::new(a.x, y + h, w, 8.0);
        let share = if step.total > 0 { (step.done as f32 / step.total as f32).clamp(0.0, 1.0) } else { 0.0 };
        // Moves smoothly between the steps the worker reports.
        let share = c.motion.to(PREPARE_BAR, share);
        meter(c, bar, share);
        h += 18.0;
        c.fit(&step.detail, a.x, y + h, w, SMALL, SOFT);
        h += 22.0;
        let speed = p.speed();
        let [read, write] = speed.rate().map(crate::core::speed::words);
        c.fit(&format!("{}. Leitura {read}, escrita {write}. {} escritos até agora.", speed.doing(), crate::core::shaders::size(speed.written())), a.x, y + h, w, SMALL, SOFT);
        h += 32.0;
        button_row(c, a.x, y + h, &[("Parar", Look::Quiet, Act::StopPrepare)]);
        h += 38.0;
    } else if !own.missing.is_empty() {
        h += c.wrap(&format!("Faltam arquivos do pacote: {}. Extraia ou monte o pacote de novo.", own.missing.join(", ")), a.x, y + h, w, BODY, CLAY);
    } else if own.prepared && own.outdated {
        h += c.wrap("O motor do Shinka mudou. Prepare a pasta de novo antes de jogar: leva cerca de um minuto. Texturas, jogos salvos e configurações ficam como estão.", a.x, y + h, w, BODY, GOLD_HI) + 14.0;
        if let Some(e) = &app.prepare_error {
            h += c.wrap(&format!("A preparação não terminou. {e}"), a.x, y + h, w, BODY, CLAY) + 12.0;
        }
        let label = "Preparar pasta do Shinka";
        let r = Rect::new(a.x, y + h, button_width(c, label, false), 38.0);
        if app.game_source().is_some() && !app.game && !app.writing() {
            button(c, r, label, Look::Primary, Act::Prepare);
        } else {
            disabled(c, r, label);
        }
        h += 38.0;
    } else if own.prepared {
        let text = if in_use { "Em uso. O jogo abre com as DLLs desta pasta e não usa nada de outra instalação." } else { "Pronta. Tem as próprias DLLs, configurações e texturas." };
        h += c.wrap(text, a.x, y + h, w, BODY, SOFT);
        if !in_use {
            button_row(c, a.x, y + h + 12.0, &[("Usar esta pasta", Look::Primary, Act::Use(own.root.clone()))]);
            h += 50.0;
        }
    } else {
        h += c.wrap("O jogo será preparado aqui dentro, com o runtime e as ferramentas do Shinka. Depois disso, esta pasta funciona sem depender de outra instalação e ocupa cerca de 65 GB.", a.x, y + h, w, BODY, SOFT) + 14.0;
        let source = app.game_source();
        c.text("Jogo de origem", a.x, y + h, BODY, MUTED);
        let label = if source.is_some() { "Trocar" } else { "Escolher" };
        let lw = c.measure(label, LABEL);
        let text = source.as_ref().map_or("Não escolhido".into(), |p| p.display().to_string());
        c.fit(&text, a.x + 132.0, y + h, w - 132.0 - lw - 20.0, BODY, if source.is_some() { TEXT } else { GOLD });
        link(c, label, a.x + w - lw, y + h, Act::PickSource);
        h += 38.0;
        if let Some(donor) = app.donor() {
            h += c.wrap(&format!("Copiar de {}. A instalação de lá só é lida.", donor.display()), a.x, y + h, w, SMALL, MUTED) + 10.0;
            for (part, on, title, detail) in [
                (Part::Textures, app.bring.textures, "Texturas prontas", "Evita preparar tudo de novo. São cerca de 65 GB, conferidos depois da cópia."),
                (Part::Settings, app.bring.settings, "Configurações", "As escolhas atuais, com as pastas trocadas para as do Shinka."),
                (Part::Saves, app.bring.saves, "Jogos salvos", "Uma cópia conferida. Os originais ficam onde estão."),
            ] {
                widgets::check(c, Rect::new(a.x + 2.0, y + h + 6.0, 20.0, 20.0), on, Act::Bring(part));
                c.text(title, a.x + 38.0, y + h, LABEL, TEXT);
                c.fit(detail, a.x + 38.0, y + h + 21.0, w - 38.0, SMALL, SOFT);
                h += 48.0;
            }
            h += 4.0;
        }
        if let Some(e) = &app.prepare_error {
            h += c.wrap(&format!("A preparação não terminou. {e}"), a.x, y + h, w, BODY, CLAY) + 12.0;
        }
        let label = "Preparar pasta do Shinka";
        let r = Rect::new(a.x, y + h, button_width(c, label, false), 38.0);
        if source.is_some() && !app.game && !app.writing() {
            button(c, r, label, Look::Primary, Act::Prepare);
        } else {
            disabled(c, r, label);
        }
        h += 38.0;
    }
    h
}

/// How the game would start, resolved without starting it.
fn start_section(app: &App, c: &mut Canvas, a: Rect, y: f32) -> f32 {
    let mut h = 0.0;
    c.text("Como o jogo é iniciado", a.x, y + h, HEAD, TEXT);
    h += 32.0;
    match &app.launch {
        None => {
            let text = if app.busy("launch") || app.busy("machine") { "Conferindo os arquivos…" } else { "Disponível quando a instalação estiver completa." };
            c.text(text, a.x, y + h, BODY, MUTED);
            h += 34.0;
        }
        Some(Err(_)) if app.outdated() => {
            h += c.wrap("O jogo espera a nova preparação, no alto desta página.", a.x, y + h, a.w.min(760.0), BODY, GOLD_HI) + 14.0;
        }
        Some(Err(e)) => {
            h += c.wrap(&format!("O jogo não abriria agora. {e}"), a.x, y + h, a.w.min(760.0), BODY, CLAY) + 14.0;
        }
        Some(Ok(l)) => {
            let args = if l.args.is_empty() { "Nenhum".into() } else { l.args.join(" ") };
            for (name, value) in [
                ("Executável", l.exe.display().to_string()),
                ("Pasta", l.folder.display().to_string()),
                ("Argumentos", args),
                ("Variáveis", format!("{} definidas pelo Shinka só para o jogo", l.vars.len())),
                ("Origem", l.game_dir.display().to_string()),
            ] {
                c.text(name, a.x, y + h, BODY, MUTED);
                h += c.wrap(&value, a.x + 116.0, y + h, a.w - 116.0, BODY, TEXT) + 5.0;
            }
            h += c.wrap("O Shinka abre o executável direto e acompanha o processo até ele fechar.", a.x, y + h, a.w.min(760.0), SMALL, SOFT);
        }
    }
    h
}

/// Undoing a change and collecting the logs, for when something goes wrong.
fn rescue(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let mut h = 0.0;
    c.text("Se algo der errado", a.x, a.y, HEAD, TEXT);
    h += 32.0;
    let last = app.snapshots.first();
    let text = match last {
        Some(s) => format!("O Shinka guarda sozinho a configuração anterior a cada mudança. Última cópia: {}.", s.display_time),
        None => "O Shinka guarda sozinho a configuração anterior a cada mudança. Ainda não há nenhuma cópia.".into(),
    };
    h += c.wrap(&text, a.x, a.y + h, a.w.min(760.0), BODY, SOFT) + 14.0;
    if app.writing() {
        c.text("Trabalhando…", a.x, a.y + h + 8.0, BODY, MUTED);
    } else {
        let mut items = Vec::new();
        if let Some(s) = last {
            items.push(("Desfazer última mudança", Look::Quiet, Act::Restore(s.id.clone())));
        }
        items.push(("Criar relatório de erros", Look::Quiet, Act::Report));
        if let Some(root) = &app.root {
            items.push(("Abrir logs", Look::Quiet, Act::Open(root.join("logs"))));
        }
        button_row(c, a.x, a.y + h, &items);
    }
    h += 38.0;
    if let Some(path) = &app.report {
        h += 12.0;
        h += c.wrap(&format!("Relatório: {}", path.display()), a.x, a.y + h, a.w, SMALL, SOFT) + 4.0;
        link(c, "Abrir pasta do relatório", a.x, a.y + h, Act::Open(path.parent().unwrap_or(path).to_owned()));
        h += 26.0;
    }
    h
}

fn saves(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let mut y = a.y + intro(c, a, if app.native_in_use() {
        "Jogos salvos do render nativo, o motor ligado agora. Os do motor normal ficam separados. As cópias ficam em pastas com data, dentro da instalação."
    } else {
        "Jogos salvos do motor normal, o que está ligado agora. Os do render nativo ficam separados. As cópias ficam em pastas com data, dentro da instalação."
    });
    let label = if app.busy("backup") { "Copiando…" } else { "Fazer cópia agora" };
    let w = button_width(c, label, false);
    let r = Rect::new(a.x, y, w, 38.0);
    if app.writing() {
        disabled(c, r, label);
    } else {
        let items = [(label, Look::Primary, Act::BackupSaves), ("Importar pasta", Look::Quiet, Act::PickGames(true)), ("Importar ZIP", Look::Quiet, Act::PickGames(false))];
        button_row(c, a.x, y, &items);
    }
    y += 60.0;
    match &app.saves {
        None => {
            c.text("Procurando cópias…", a.x, y, BODY, MUTED);
        }
        Some(list) if list.is_empty() => {
            c.text("Nenhuma cópia de jogos salvos nesta instalação.", a.x, y, BODY, MUTED);
        }
        Some(list) => {
            for path in list {
                let r = entry(c, a, y, 48.0);
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                c.fit(&name, r.x, y + 13.0, r.w - 240.0, LABEL, TEXT);
                let w = c.measure("Abrir pasta", LABEL);
                link(c, "Abrir pasta", r.right() - w, y + 13.0, Act::Open(path.clone()));
                let back = c.measure("Restaurar", LABEL);
                link(c, "Restaurar", r.right() - w - 28.0 - back, y + 13.0, Act::RestoreGames(path.clone()));
                y += 56.0;
            }
        }
    }
    y += if app.saves.as_ref().is_some_and(|s| !s.is_empty()) { 10.0 } else { 40.0 };
    y - a.y
}

fn install(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let mut y = a.y + intro(c, a, "A pasta preparada do jogo, a que tem o ShinkaJogo.exe.");
    y += refusal(app, c, a, y);
    if app.own.is_some() {
        y += section(c, a, y, Tint::Plain, |c, a| own_section(app, c, a, a.y));
    }
    if let Some(root) = &app.root {
        y += section(c, a, y, Tint::Plain, |c, a| {
        let mut y = a.y;
        c.text("Em uso", a.x, y, HEAD, TEXT);
        y += 32.0;
        y += c.wrap(&root.display().to_string(), a.x, y, a.w, BODY, TEXT) + 10.0;
        if let Some(i) = &app.install {
            let mut facts: Vec<(&str, String)> = vec![
                ("Versão", i.version.clone().unwrap_or_else(|| "Não informada".into())),
                ("Estado", i.state_text()),
                ("Texturas", i.textures_text()),
            ];
            if let Some(f) = i.runtime.as_ref().filter(|_| app.fold) {
                facts.push(("Tipo", if i.kind == Kind::Native { "Nativa" } else { "Formato antigo, com o motor em bin" }.into()));
                facts.push(("Motor", format!("{}, {}", f.name, larp_launcher::updater::format_bytes(f.bytes))));
                facts.push(("SHA-256", f.sha256.clone()));
            }
            facts.push(("Cópias", i.backups.to_string()));
            for (name, value) in facts {
                c.text(name, a.x, y, BODY, MUTED);
                y += c.wrap(&value, a.x + 116.0, y, a.w - 116.0, BODY, TEXT) + 5.0;
            }
        }
        y - a.y
        });
        let r = Rect::new(a.x, y, a.w, 74.0);
        let on = app.writable();
        card(c, r, if on { Tint::Good } else { Tint::Advice });
        let (title, detail) = if on {
            ("Alterações liberadas", "Você pode mudar tudo e iniciar o jogo. Cada mudança guarda uma cópia antes.")
        } else {
            ("Proteção ativada", "Nenhum arquivo desta pasta muda enquanto estiver assim.")
        };
        c.text(title, r.x + 18.0, r.y + 14.0, LABEL, if on { skin::bright() } else { GOLD_HI });
        c.fit(detail, r.x + 18.0, r.y + 38.0, r.w - 200.0, SMALL, SOFT);
        let (label, act) = if on { ("Ativar proteção", Act::ForbidWrites) } else { ("Desativar proteção", Act::AllowWrites) };
        let w = button_width(c, label, false);
        button(c, Rect::new(r.right() - w - 16.0, r.y + 18.0, w, 38.0), label, Look::Quiet, act);
        y += 96.0;
        button_row(c, a.x, y, &[("Escolher outra pasta", Look::Quiet, Act::PickFolder), ("Abrir pasta", Look::Quiet, Act::Open(root.clone()))]);
        y += 62.0;
        if app.fold && app.install.as_ref().is_some_and(|i| i.kind == Kind::Native) {
            y += section(c, a, y, Tint::Plain, |c, a| start_section(app, c, a, a.y));
        }
        if app.fold {
            y += section(c, a, y, Tint::Plain, |c, a| rescue(app, c, a));
        }
    } else {
        button_row(c, a.x, y, &[("Escolher pasta", Look::Primary, Act::PickFolder)]);
        y += 62.0;
    }
    let mut others: Vec<_> = app.prefs.installs.iter().map(|k| k.path.clone()).collect();
    for p in &app.near {
        if !others.iter().any(|o| crate::core::prefs::same(o, p)) {
            others.push(p.clone());
        }
    }
    // A folder that was moved or deleted is not offered again.
    others.retain(|p| p.is_dir() && app.root.as_ref().is_none_or(|r| !crate::core::prefs::same(r, p)));
    if !others.is_empty() {
        c.text("Outras instalações encontradas", a.x, y, HEAD, TEXT);
        y += 36.0;
        for path in others {
            let r = entry(c, a, y, 48.0);
            let w = c.measure("Usar esta", LABEL);
            c.fit(&path.display().to_string(), r.x, y + 13.0, r.w - w - 24.0, BODY, SOFT);
            link(c, "Usar esta", r.right() - w, y + 13.0, Act::Use(path));
            y += 56.0;
        }
        y += 10.0;
    }
    y += fold(app, c, a, y, "Início do jogo e recuperação");
    y += section(c, a, y, Tint::Plain, |c, a| privacy(app, c, a));
    y - a.y
}

fn privacy(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let mut y = a.y;
    c.text("Privacidade", a.x, y, HEAD, TEXT);
    y += 36.0;
    let on = app.prefs.recording();
    c.text("Dados de diagnóstico", a.x, y, LABEL, TEXT);
    widgets::toggle(c, a.right(), y + 11.0, on, 21, Act::Records(!on));
    y += 26.0;
    y += c.wrap(if on { "Ligado: o uso do launcher e o desempenho das partidas ficam gravados neste PC. Nada é enviado sozinho." } else { "Desligado: o launcher não grava nada disso, e o jogo anota só avisos e erros." }, a.x, y, a.w - 90.0, BODY, SOFT) + 14.0;
    let asks = !app.prefs.no_update_check;
    c.text("Procurar atualizações ao abrir", a.x, y, LABEL, TEXT);
    widgets::toggle(c, a.right(), y + 11.0, asks, 22, Act::AutoUpdates);
    y += 26.0;
    y += c.wrap(if asks { "Ligado: ao abrir, o Shinka pergunta ao GitHub se saiu uma versão nova. Ele só baixa depois do seu sim." } else { "Desligado: o Shinka só procura quando você clica." }, a.x, y, a.w - 90.0, BODY, SOFT) + 14.0;
    for text in [
        "O Shinka não tem conta nem anúncios e não envia estatísticas. Ele usa a internet para procurar atualizações, ver o driver mais novo da sua placa, baixar o que você pede e abrir páginas.",
        "Preferências, histórico de desempenho e relatórios ficam só neste PC, na pasta abaixo. Para remover o Shinka, feche-o, guarde os jogos salvos que quiser e apague a pasta dele e esta.",
    ] {
        y += c.wrap(text, a.x, y, a.w, BODY, SOFT) + 8.0;
    }
    y += c.wrap(&app.state.display().to_string(), a.x, y, a.w, SMALL, MUTED) + 12.0;
    let mut items = vec![("Abrir pasta dos dados", Look::Quiet, Act::Open(app.state.clone()))];
    if on && app.root.is_some() {
        items.push(("Enviar ao desenvolvedor", Look::Quiet, Act::Lab(crate::app::lab::LabAct::Send)));
    }
    button_row(c, a.x, y, &items);
    y + 40.0 - a.y
}
