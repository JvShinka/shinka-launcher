//! Diagnóstico, Instalação: what will be installed or updated, and little else. The first steps use the same rows.
use super::{
    canvas::Canvas,
    skin,
    theme::*,
    widgets::{Look, Tint, button_row, card_around, check, lamp, link, meter},
};
use crate::{
    app::{Act, App, first::Fetching, lab::LabAct, plural},
    core::{
        setup::{self, Part, State},
        shaders::size,
        speed,
    },
};
use larp_ui::primitives::Rect;
use std::sync::atomic::Ordering;

/// The words above the list. What is not from the card's maker is said.
pub fn about(third: bool) -> String {
    if third { format!("{OFFICIAL} Só o desbloqueio é de terceiros: vem da página do autor dele.") } else { OFFICIAL.into() }
}

pub const OFFICIAL: &str = "O Shinka só baixa de fontes oficiais, direto do fabricante, e confere cada arquivo antes de usar.";
/// The height of one row.
pub const ROW: f32 = 54.0;
const GAP: f32 = 16.0;

/// What is being downloaded, how it goes, and how much of it is done.
pub fn download(f: &Fetching) -> (String, String, f32) {
    let (got, total) = (f.got.load(Ordering::Relaxed), f.total.load(Ordering::Relaxed));
    let name = f.name.lock().map(|n| n.clone()).unwrap_or_default();
    let (detail, share) = if total == 0 {
        ("Começando…".into(), 0.0)
    } else if got >= total {
        ("Conferindo e instalando…".into(), 1.0)
    } else {
        (format!("{} de {}  •  {}  •  faltam {}", size(got), size(total), speed::words(f.rate.load(Ordering::Relaxed) as f64), size(total - got)), got as f32 / total as f32)
    };
    (name, detail, share)
}

/// One thing to install: its name, where it comes from, and whether it is new or an update.
/// `pick` shows a box that leaves it out.
pub fn row(c: &mut Canvas, r: Rect, name: &str, detail: &str, old: bool, pick: Option<(bool, Act)>) {
    let on = pick.as_ref().is_none_or(|p| p.0);
    let x = if let Some((on, act)) = pick {
        check(c, Rect::new(r.x, r.y + 16.0, 20.0, 20.0), on, act);
        r.x + 34.0
    } else {
        lamp(c, r.x + 10.0, r.y + 18.0, 4.0, if old { GOLD_HI } else { skin::accent() });
        r.x + 34.0
    };
    let word = if !on { "Não instalar" } else if old { "Atualizar" } else { "Instalar" };
    let ink = if !on { MUTED } else if old { GOLD_HI } else { skin::bright() };
    let room = r.right() - x - c.measure(word, SMALL_B) - 20.0;
    c.fit(name, x, r.y + 7.0, room, LABEL, if on { TEXT } else { MUTED });
    c.fit(detail, x, r.y + 29.0, room, SMALL, MUTED);
    c.right(word, r.right(), r.y + 17.0, SMALL_B, ink);
}

pub fn page(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let parts = &app.lab.parts;
    let due: Vec<&Part> = parts.iter().filter(|p| p.due()).collect();
    let a = Rect::new(a.x, a.y, a.w.min(900.0), a.h);
    let busy = app.busy("component");
    let mut h = card_around(c, a, Tint::Plain, |c, r| {
        if busy {
            let (name, detail, share) = app.lab.fetch.as_ref().map_or((String::new(), "Trabalhando…".into(), 0.0), |f| download(f));
            c.fit(if name.is_empty() { "Instalando" } else { &name }, r.x, r.y, r.w, HEAD, TEXT);
            meter(c, Rect::new(r.x, r.y + 36.0, r.w, 8.0), share);
            c.fit(&detail, r.x, r.y + 54.0, r.w, SMALL, SOFT);
            button_row(c, r.x, r.y + 84.0, &[("Parar", Look::Quiet, Act::Lab(LabAct::StopInstall))]);
            return 122.0;
        }
        let looking = app.busy("setup") || parts.is_empty();
        let title = if looking {
            "Vendo o que falta…".to_owned()
        } else if due.is_empty() {
            "Tudo instalado".into()
        } else {
            plural(due.len(), "item para instalar", "itens para instalar")
        };
        let mut y = r.y + c.wrap(&title, r.x, r.y, r.w, HEAD, TEXT) + 2.0;
        y += c.wrap(&about(due.iter().any(|p| p.id == setup::SM86)), r.x, y, r.w, BODY, SOFT) + 12.0;
        if looking {
            return y - r.y;
        }
        for p in &due {
            c.rule(r.x, y, r.w, skin::edge());
            row(c, Rect::new(r.x, y + 2.0, r.w, ROW), &p.name, &p.detail(), p.state == State::Old, None);
            y += ROW + 2.0;
        }
        y += 8.0;
        let all = format!("Instalar tudo, {}", size(due.iter().filter_map(|p| p.get.as_ref()).map(setup::Get::bytes).sum()));
        let mut items = Vec::new();
        if !due.is_empty() {
            items.push((all.as_str(), Look::Primary, Act::Lab(LabAct::Install(None))));
        }
        items.push(("Verificar de novo", Look::Quiet, Act::Lab(LabAct::LookParts)));
        button_row(c, r.x, y, &items);
        y + 38.0 - r.y
    }) + GAP;
    if busy || parts.is_empty() {
        return h;
    }
    // By hand: what cannot be told to be old, such as a driver only its maker's program compares.
    for p in parts.iter().filter(|p| !p.due() && p.get.is_some() && p.state != State::Ready) {
        h += card_around(c, Rect::new(a.x, a.y + h, a.w, 0.0), Tint::Plain, |c, r| {
            c.text(&p.name, r.x, r.y, LABEL, TEXT);
            let y = r.y + 24.0 + c.wrap(&p.note, r.x, r.y + 24.0, r.w, SMALL, SOFT) + 8.0;
            link(c, "Instalar este", r.x, y, Act::Lab(LabAct::Install(Some(p.id))));
            y + 24.0 - r.y
        }) + GAP;
    }
    let ready: Vec<&str> = parts.iter().filter(|p| matches!(p.state, State::Ready | State::BuiltIn)).map(|p| p.name.as_str()).collect();
    if !ready.is_empty() {
        c.text("Pronto neste PC", a.x, a.y + h, SMALL_B, SOFT);
        h += 22.0 + c.wrap(&format!("{}.", ready.join("  •  ")), a.x, a.y + h + 22.0, a.w, SMALL, MUTED) + 12.0;
    }
    for p in parts.iter().filter(|p| p.get.is_none() && matches!(p.state, State::Missing | State::Old | State::Unknown | State::Unpublished)) {
        c.text(&p.name, a.x, a.y + h, SMALL_B, SOFT);
        h += 22.0 + c.wrap(&p.note, a.x, a.y + h + 22.0, a.w, SMALL, MUTED) + 12.0;
        if p.id == setup::NEURAL {
            link(c, "Já tenho o arquivo", a.x, a.y + h - 4.0, Act::Lab(LabAct::PickPackage(p.id.into())));
            h += 32.0;
        }
    }
    h
}
