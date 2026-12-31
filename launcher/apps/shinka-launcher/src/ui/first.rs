//! The three questions of the first start, one at a time, and the preparation that follows them.
use super::{
    canvas::Canvas,
    icons,
    pages::{Layout, PREPARE_BAR},
    shell, skin,
    theme::*,
    widgets::{Look, Tint, badge, button, button_width, card, disabled, icon_button, link, meter},
};
use crate::{
    app::{Act, App, first::{First, FirstAct, Stage}, plural},
    core::{games::EXE, optimizer::suits, perf, ports::Found, presets::Preset},
};
use larp_ui::primitives::Rect;
use std::sync::atomic::Ordering;

const WIDE: f32 = 940.0;

fn gib(bytes: u64) -> String {
    format!("{:.0} GB", bytes as f64 / f64::from(1 << 30))
}
fn mib(bytes: u64) -> String {
    let v = bytes as f64 / 1_048_576.0;
    if v < 10.0 { format!("{v:.1} MB").replace('.', ",") } else { format!("{v:.0} MB") }
}

pub fn draw(app: &App, f: &First, c: &mut Canvas, fade: f32, layout: &mut Layout) {
    let w = WIDE.min(c.w - shell::PAD * 2.0);
    let a = Rect::new(((c.w - w) * 0.5).round(), 112.0, w, c.h - 112.0 - 28.0);
    layout.view = Rect::new(0.0, 88.0, c.w, c.h - 88.0).scaled(c.scale).snapped();
    layout.content = 0.0;
    steps(app, f, c, a);
    let body = Rect::new(a.x, a.y + 62.0, a.w, a.h - 62.0);
    match f.stage {
        Stage::Game => game(app, f, c, body),
        Stage::Saves => saves(app, f, c, body),
        Stage::Graphics => graphics(app, f, c, body),
        Stage::Making => making(app, f, c, body),
    }
    if fade < 0.98 {
        c.fill(body, skin::ink().alpha((1.0 - fade) * 0.7), 0.0);
    }
}

fn steps(app: &App, f: &First, c: &mut Canvas, a: Rect) {
    let now = Stage::ALL.iter().position(|(s, _)| *s == f.stage).unwrap_or(Stage::ALL.len());
    let mut x = a.x;
    for (i, (stage, name)) in Stage::ALL.into_iter().enumerate() {
        let (t, ink) = if i == now { (NAV_B, TEXT) } else if i < now { (NAV, SOFT) } else { (NAV, MUTED) };
        let dot = Rect::new(x, a.y, 30.0, 30.0);
        if i <= now {
            c.fill(dot, if i == now { skin::accent() } else { skin::accent().alpha(0.3) }, 15.0);
        } else {
            c.outline(dot, skin::edge(), 1.0, 15.0);
        }
        c.center(&(i + 1).to_string(), dot, SMALL_B, if i == now { ON_COLOR } else { ink });
        let end = x + 40.0 + c.text(name, x + 40.0, a.y + 5.0, t, ink);
        if i < now && app.preparing.is_none() && f.stage != Stage::Making {
            c.target(Rect::new(x - 4.0, a.y - 4.0, end - x + 8.0, 38.0), Act::First(FirstAct::To(stage)));
        }
        x = end + 18.0;
        if i + 1 < Stage::ALL.len() {
            c.rule(x, a.y + 15.0, 44.0, skin::edge());
            x += 62.0;
        }
    }
}

/// The title and its explanation. Returns where the content goes.
fn ask(c: &mut Canvas, a: Rect, title: &str, text: &str) -> f32 {
    c.fit(title, a.x, a.y, a.w, TITLE, TEXT);
    a.y + 42.0 + c.wrap(text, a.x, a.y + 42.0, a.w.min(760.0), LEAD, SOFT) + 22.0
}

/// The buttons at the end of a step.
fn foot(c: &mut Canvas, a: Rect, back: Option<Stage>, next: (&str, Option<Act>)) {
    let y = a.bottom() - 54.0;
    if let Some(stage) = back {
        button(c, Rect::new(a.x, y, 130.0, 54.0), "Voltar", Look::Quiet, Act::First(FirstAct::To(stage)));
    }
    let w = button_width(c, next.0, true).max(220.0);
    let r = Rect::new(a.right() - w, y, w, 54.0);
    match next.1 {
        Some(act) if act == Act::First(FirstAct::Play) => icon_button(c, r, icons::START, next.0, Look::Primary, act),
        Some(act) => button(c, r, next.0, Look::Primary, act),
        None => disabled(c, r, next.0),
    }
}

fn game(app: &App, f: &First, c: &mut Canvas, a: Rect) {
    let source = app.game_source();
    let seeking = app.busy("find-game");
    let good: Vec<_> = app.games.iter().flatten().filter(|g| g.problem.is_none()).collect();
    let (title, text) = match (&source, &f.game) {
        (None, _) if seeking => ("Procurando o seu jogo…", format!("Olhando os nomes das pastas nos discos deste PC, à procura do {EXE}. Leva alguns segundos e nada é enviado.")),
        (None, _) if app.games.is_some() => ("Não encontrei o jogo neste PC", format!("Procurei o {EXE} nos discos internos. Se o jogo está compactado, extraia primeiro. Se está em um disco externo, escolha a pasta.")),
        (Some(_), Some(Ok(_))) if good.len() > 1 => ("Encontrei mais de um jogo", "Confira qual pasta usar. O Shinka só lê essa pasta: nada nela é mudado.".into()),
        (Some(p), Some(Ok(_))) if good.iter().any(|g| &g.path == p) => ("Encontrei o seu jogo", "Se for este, é só continuar. O Shinka só lê essa pasta: nada nela é mudado.".into()),
        _ => ("Onde está o seu jogo?", format!("Escolha a pasta do jogo, a que tem o {EXE} e os arquivos .rpf. O Shinka só lê essa pasta: nada nela é mudado.")),
    };
    let mut y = ask(c, a, title, &text);
    let r = Rect::new(a.x, y, a.w, 86.0);
    let bad = matches!(&f.game, Some(Err(_))) && source.is_some();
    card(c, r, if bad { Tint::Bad } else { Tint::Plain });
    icons::draw(c, icons::FOLDER, r.x + 22.0, r.y + 29.0, 28.0, if source.is_some() { skin::bright() } else { MUTED });
    let label = if source.is_some() { "Trocar" } else { "Escolher pasta" };
    let bw = button_width(c, label, false);
    let line = match &source {
        Some(p) => p.display().to_string(),
        None if seeking => "Procurando…".into(),
        None => "Nenhuma pasta escolhida".into(),
    };
    c.fit(&line, r.x + 68.0, r.y + 20.0, r.w - bw - 110.0, LABEL, TEXT);
    let status = match (&source, &f.game) {
        (None, _) => "O Shinka não traz o jogo: use a sua própria cópia.",
        (_, None) => "Lendo a pasta…",
        (_, Some(Ok(_))) => "Jogo reconhecido.",
        (_, Some(Err(_))) => "Esta pasta não serve.",
    };
    c.fit(status, r.x + 68.0, r.y + 44.0, r.w - bw - 110.0, SMALL, if bad { CLAY } else { SOFT });
    let look = if source.is_some() { Look::Quiet } else { Look::Primary };
    button(c, Rect::new(r.right() - bw - 20.0, r.y + 24.0, bw, 38.0), label, look, Act::PickSource);
    y += r.h + 18.0;
    match &f.game {
        Some(Err(e)) if source.is_some() => {
            c.wrap(e, a.x, y, a.w, BODY, CLAY);
        }
        Some(Ok(g)) => {
            let free = g.free.map_or(String::new(), |v| format!(" Há {} livres.", gib(v)));
            let short = !app.first_ready();
            let own = app.own.as_ref().map(|o| o.root.display().to_string()).unwrap_or_default();
            let end = if short { " Não cabe: libere espaço, ou mova a pasta do Shinka para outro disco e abra por lá." } else { "" };
            c.wrap(&format!("O jogo será preparado em {own} e ainda precisa de até {} neste disco.{free}{end}", gib(g.need)), a.x, y, a.w, BODY, if short { CLAY } else { SOFT });
        }
        _ => {}
    }
    y += 56.0;
    for other in good.iter().filter(|g| Some(&g.path) != source.as_ref()).take(2) {
        option(c, Rect::new(a.x, y, a.w, 58.0), false, "Usar esta outra pasta", &other.path.display().to_string(), Act::UseSource(other.path.clone()));
        y += 66.0;
    }
    if !seeking && (source.is_none() || matches!(&f.game, Some(Err(_)))) {
        link(c, "Procurar de novo", a.x, y, Act::FindGame);
    }
    let label = "Ir para o launcher completo";
    let lw = c.measure(label, LABEL);
    if a.w > lw + 260.0 {
        link(c, label, a.x, a.bottom() - 38.0, Act::First(FirstAct::Skip));
    }
    foot(c, a, None, ("Continuar", app.first_ready().then_some(Act::First(FirstAct::To(Stage::Saves)))));
}

fn when(f: &Found) -> String {
    let games = plural(f.games, "jogo salvo", "jogos salvos");
    if f.modified == 0 { games } else { format!("{games}, o último em {}", perf::local(f.modified as f64)) }
}

/// One answer in a list. Returns nothing: the whole row is the button.
fn option(c: &mut Canvas, r: Rect, on: bool, title: &str, detail: &str, act: Act) {
    let feel = c.target(r, act);
    let radius = skin::r_card();
    c.fill(r, skin::raised().mix_srgb(skin::hover(), if on { 1.0 } else { feel.warm }).alpha(0.86), radius);
    c.outline(r, if on { skin::accent() } else { skin::edge().mix_srgb(skin::bright(), feel.warm * 0.45) }, if on { 1.5 } else { 1.0 }, radius);
    let dot = Rect::new(r.x + 18.0, r.y + r.h * 0.5 - 9.0, 18.0, 18.0);
    c.outline(dot, if on { skin::accent() } else { FAINT }, 1.5, 9.0);
    if on {
        c.fill(dot.inset(5.0, 5.0), skin::accent(), 4.0);
    }
    c.fit(title, r.x + 52.0, r.y + 9.0, r.w - 70.0, LABEL, TEXT);
    c.fit(detail, r.x + 52.0, r.y + 31.0, r.w - 70.0, SMALL, SOFT);
    if feel.focus {
        c.ring(r, radius);
    }
}

fn saves(app: &App, f: &First, c: &mut Canvas, a: Rect) {
    let mut y = ask(c, a, "Você tem jogos salvos em outro port?", "Se tiver, o Shinka faz uma cópia conferida. O original fica onde está, sem mudança.");
    let row = 58.0;
    let room = a.bottom() - 54.0 - 20.0;
    match &f.found {
        None if app.busy("first-saves") => {
            c.text("Procurando nos discos deste PC…", a.x, y, BODY, skin::bright());
            y += 34.0;
        }
        None => {
            option(c, Rect::new(a.x, y, a.w, row), false, "Procurar neste PC", "Olha só os nomes das pastas nos discos internos, em até alguns segundos. Nada é enviado.", Act::First(FirstAct::FindSaves));
            y += row + 8.0;
        }
        Some(found) => {
            // The chosen one is always on the page, however many there are.
            let fits = (((room - y - 40.0 - 22.0) / (row + 8.0)) as usize).saturating_sub(1).max(1);
            let mut list: Vec<&Found> = found.iter().take(fits).collect();
            if let Some(s) = found.iter().find(|x| f.saves.as_ref() == Some(x))
                && !list.contains(&s)
            {
                list.pop();
                list.push(s);
            }
            for x in list {
                let detail = format!("{}  •  {}", when(x), x.path.display());
                option(c, Rect::new(a.x, y, a.w, row), f.saves.as_ref() == Some(x), &x.port, &detail, Act::First(FirstAct::Saves(Some(x.clone()))));
                y += row + 8.0;
            }
            if found.is_empty() {
                c.text("Nenhum foi encontrado nos lugares conhecidos.", a.x, y, BODY, MUTED);
                y += 30.0;
            }
        }
    }
    option(c, Rect::new(a.x, y, a.w, row), f.saves.is_none(), "Não tenho, quero começar do zero", "Dá para trazer depois, na página Jogos Salvos.", Act::First(FirstAct::Saves(None)));
    y += row + 14.0;
    if app.busy("first-folder") {
        c.text("Lendo a pasta…", a.x, y, LABEL, MUTED);
    } else {
        let w = link(c, "Está em outra pasta", a.x, y, Act::First(FirstAct::PickSaves));
        if let Some(e) = &f.saves_error {
            c.fit(e, a.x + w + 22.0, y + 2.0, a.w - w - 22.0, SMALL, CLAY);
        }
    }
    foot(c, a, Some(Stage::Game), ("Continuar", Some(Act::First(FirstAct::To(Stage::Graphics)))));
}

fn graphics(app: &App, f: &First, c: &mut Canvas, a: Rect) {
    let start = app.machine.as_ref().map(suits);
    let text = match &start {
        Some(s) => format!("{} Dá para mudar tudo depois.{}", s.why, if app.machine.as_ref().is_some_and(crate::core::machine::Machine::rtx) { " O DLSS é baixado à parte, no site da NVIDIA: o Shinka mostra como." } else { "" }),
        None => "Lendo a sua placa de vídeo… Dá para mudar tudo depois.".into(),
    };
    let y = ask(c, a, "Aplicar a configuração recomendada para este PC?", &text);
    let gap = 12.0;
    let (w, h) = ((a.w - gap * 2.0) / 3.0, ((a.bottom() - 54.0 - 22.0 - y - gap) * 0.5).clamp(96.0, 138.0));
    let best = start.map(|s| s.preset);
    for (i, p) in Preset::ALL.into_iter().enumerate() {
        let r = Rect::new(a.x + (w + gap) * (i % 3) as f32, y + (h + gap) * (i / 3) as f32, w, h);
        let on = f.preset == p;
        let feel = c.target(r, Act::First(FirstAct::Preset(p)));
        let radius = skin::r_card();
        if on {
            c.glow(r, skin::accent().alpha(0.18), 14.0, radius);
        }
        c.fill(r, skin::raised().mix_srgb(skin::hover(), if on { 1.0 } else { feel.warm }).alpha(0.88), radius);
        c.outline(r, if on { skin::accent() } else { skin::edge().mix_srgb(skin::bright(), feel.warm * 0.45) }, if on { 1.5 } else { 1.0 }, radius);
        let tw = c.text(p.title(), r.x + 18.0, r.y + 13.0, HEAD, if on { skin::bright() } else { TEXT });
        if best == Some(p) {
            badge(c, r.x + 18.0 + tw + 10.0, r.y + 14.0, "SUGERIDO", Tint::Good);
        }
        c.wrap(p.about(), r.x + 18.0, r.y + 43.0, r.w - 32.0, SMALL, SOFT);
        if feel.focus {
            c.ring(r, radius);
        }
    }
    foot(c, a, Some(Stage::Saves), ("JOGAR", Some(Act::First(FirstAct::Play))));
}

fn progress(c: &mut Canvas, a: Rect, y: f32, title: &str, detail: &str, share: f32, stop: Option<Act>) {
    c.fit(title, a.x, y, a.w, HEAD, skin::bright());
    let share = c.motion.to(PREPARE_BAR, share.clamp(0.0, 1.0));
    meter(c, Rect::new(a.x, y + 36.0, a.w, 10.0), share);
    c.fit(detail, a.x, y + 58.0, a.w, SMALL, SOFT);
    if let Some(act) = stop {
        button(c, Rect::new(a.x, a.bottom() - 54.0, 130.0, 54.0), "Parar", Look::Quiet, act);
    }
}

fn making(app: &App, f: &First, c: &mut Canvas, a: Rect) {
    if let Some(p) = &app.preparing {
        let y = ask(c, a, "Preparando o seu jogo", "O Shinka converte o jogo, as texturas e os shaders para este PC. Na primeira vez pode demorar bastante, conforme o disco e o processador. Quando terminar, o jogo abre sozinho.");
        let step = p.step();
        let title = if p.stopping() { "Parando…" } else if step.title.is_empty() { "Começando…" } else { &step.title };
        let share = if step.total > 0 { step.done as f32 / step.total as f32 } else { 0.0 };
        progress(c, a, y, title, &step.detail, share, (!p.stopping()).then_some(Act::StopPrepare));
    } else if app.busy("first-check") {
        let y = ask(c, a, "Conferindo este PC", "Placa de vídeo, driver, DirectX e as bibliotecas que o jogo usa.");
        progress(c, a, y, "Só um instante…", "", 0.0, None);
    } else if app.busy("component") {
        let y = ask(c, a, "Baixando do fabricante", "Cada arquivo é conferido antes de entrar no lugar. Se o Windows pedir permissão de administrador, é o instalador da Microsoft.");
        let (got, total) = (f.fetch.got.load(Ordering::Relaxed), f.fetch.total.load(Ordering::Relaxed));
        let name = f.fetch.name.lock().map(|n| n.clone()).unwrap_or_default();
        progress(c, a, y, &name, &format!("{} de {}", mib(got), mib(total)), if total > 0 { got as f32 / total as f32 } else { 0.0 }, Some(Act::First(FirstAct::StopFetch)));
    } else if !f.troubles.is_empty() {
        troubles(f, c, a);
    } else {
        let (title, text) = match &app.prepare_error {
            Some(e) => ("A preparação não terminou", e.as_str()),
            None => ("Preparação parada", "O que ficou pronto foi guardado. Ao continuar, ela segue de onde estava."),
        };
        ask(c, a, title, text);
        foot(c, a, Some(Stage::Graphics), (if app.prepare_error.is_some() { "Tentar de novo" } else { "Continuar" }, Some(Act::First(FirstAct::Play))));
    }
}

fn troubles(f: &First, c: &mut Canvas, a: Rect) {
    let needed = f.troubles.iter().any(|t| t.needed);
    let text = if needed { "O jogo precisa destes itens para abrir. O Shinka baixa só do endereço oficial de cada fabricante." } else { "Dá para continuar, mas o jogo pode não abrir ou não ficar bom." };
    let mut y = ask(c, a, "Falta acertar uma coisa neste PC", text);
    let row = 66.0;
    let fits = (((a.bottom() - 54.0 - 44.0 - y) / (row + 8.0)) as usize).max(1);
    for t in f.troubles.iter().take(fits) {
        let r = Rect::new(a.x, y, a.w, row);
        card(c, r, if t.needed { Tint::Bad } else { Tint::Advice });
        let offer = t.id.as_deref().and_then(crate::core::fetch::offer);
        let mut right = r.right() - 20.0;
        let mut at = |c: &mut Canvas, label: &str, act: Act| {
            right -= c.measure(label, LABEL);
            link(c, label, right, r.y + 22.0, act);
            right -= 26.0;
        };
        if let (None, Some(id)) = (offer, &t.id) {
            at(c, "Escolher pasta", Act::Lab(crate::app::lab::LabAct::PickPackage(id.clone())));
        }
        if let Some(page) = &t.page {
            at(c, "Página oficial", Act::Web(page.clone()));
        }
        let from = offer.map_or(String::new(), |o| format!(" Download de {}, da {}{}.", mib(o.bytes), o.from, if o.installs { ". O Windows pede permissão" } else { "" }));
        c.fit(&t.name, r.x + 20.0, r.y + 12.0, right - r.x - 24.0, LABEL, TEXT);
        c.fit(&format!("{}{from}", t.detail), r.x + 20.0, r.y + 36.0, right - r.x - 24.0, SMALL, SOFT);
        y += row + 8.0;
    }
    if f.troubles.len() > fits {
        c.text(&format!("E mais {}.", plural(f.troubles.len() - fits, "item", "itens")), a.x, y, SMALL, MUTED);
    }
    let y = a.bottom() - 54.0;
    if f.troubles.iter().any(crate::app::first::Trouble::fetchable) {
        foot(c, a, Some(Stage::Graphics), ("Baixar e continuar", Some(Act::First(FirstAct::Fetch))));
    } else {
        foot(c, a, Some(Stage::Graphics), ("Conferir de novo", Some(Act::First(FirstAct::Play))));
    }
    if !needed {
        let label = "Continuar assim mesmo";
        link(c, label, a.x + 156.0, y + 16.0, Act::First(FirstAct::Anyway));
    }
}
