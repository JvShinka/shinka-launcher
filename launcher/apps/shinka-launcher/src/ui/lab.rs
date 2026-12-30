//! The Diagnóstico page. Every state is a word beside its color, never a color alone.
use super::{
    canvas::Canvas,
    skin,
    theme::*,
    widgets::{Look, Tint, button_row, card_around, lamp, link, meter, toggle},
};
use crate::{
    app::{Act, App, lab::{LabAct, Tab}, plural},
    core::{
        components::{CATALOG, FileState},
        dossier,
        perf::{Compared, NOISE_MS, compare},
        preflight::{Area, Item, Verdict},
        tech::Status,
    },
};
use larp_ui::{primitives::Rect, theme::Rgba};

const GAP: f32 = 16.0;
/// Below this a page has one column.
const WIDE: f32 = 1_040.0;
const MEASURE: u64 = 0x1AB;

fn color(v: Verdict) -> Rgba {
    match v {
        Verdict::Block => CLAY,
        Verdict::Attention => GOLD_HI,
        Verdict::Caveat => GOLD,
        Verdict::Compatible => skin::accent(),
        _ => MUTED,
    }
}

pub fn draw(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let mut y = a.y + status(app, c, a);
    y += match app.lab.tab {
        Tab::Pc => pc(app, c, Rect::new(a.x, y, a.w, 0.0)),
        Tab::Tech => techs(app, c, Rect::new(a.x, y, a.w, 0.0)),
        Tab::Components => components(app, c, Rect::new(a.x, y, a.w, 0.0)),
        Tab::Speed => speed(app, c, Rect::new(a.x, y, a.w, 0.0)),
    };
    y - a.y
}

/// Cards in one or two columns, each in the shorter one.
fn columns(c: &mut Canvas, a: Rect, n: usize, draw: impl Fn(&mut Canvas, Rect, usize) -> f32) -> f32 {
    let two = a.w >= WIDE && n > 1;
    let w = if two { (a.w - GAP) * 0.5 } else { a.w };
    let mut y = [a.y; 2];
    for i in 0..n {
        let k = usize::from(two && y[1] < y[0]);
        y[k] += draw(c, Rect::new(a.x + k as f32 * (w + GAP), y[k], w, 0.0), i) + GAP;
    }
    y[0].max(y[1]) - a.y
}

/// What the last check says in one line, and what can be done with it.
fn status(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let busy = app.busy("check");
    let tint = match app.lab.report.as_ref().map(|r| r.worst()) {
        _ if busy => Tint::Plain,
        Some(Verdict::Block) => Tint::Bad,
        Some(Verdict::Attention) => Tint::Advice,
        Some(_) => Tint::Good,
        None => Tint::Plain,
    };
    card_around(c, a, tint, |c, r| {
        let (title, text) = if busy {
            ("Conferindo este PC".to_owned(), format!("{}…", app.lab.step()))
        } else if let Some(e) = &app.lab.error {
            ("A verificação não terminou".into(), e.clone())
        } else if let Some(report) = &app.lab.report {
            let n = |v| report.items.iter().filter(|i| i.verdict == v).count();
            let title = match report.worst() {
                Verdict::Block => "Este PC tem um bloqueio",
                Verdict::Attention => "O jogo pode abrir, mas há pontos de atenção",
                _ => "Nenhum bloqueio encontrado neste PC",
            };
            let mut parts = vec![plural(n(Verdict::Compatible), "item compatível", "itens compatíveis")];
            for (v, one, many) in [(Verdict::Block, "bloqueio", "bloqueios"), (Verdict::Attention, "ponto de atenção", "pontos de atenção"), (Verdict::Caveat, "ressalva", "ressalvas"), (Verdict::Unchecked, "não verificado", "não verificados")] {
                if n(v) > 0 {
                    parts.push(plural(n(v), one, many));
                }
            }
            (title.into(), format!("{}. Conferido em {}.", parts.join(", "), report.when))
        } else {
            ("Este PC ainda não foi conferido".into(), "A verificação só lê. Ela não instala, não muda e não envia nada.".into())
        };
        let mut y = r.y + c.wrap(&title, r.x, r.y, r.w, HEAD, TEXT) + 2.0;
        y += c.wrap(&text, r.x, y, r.w, BODY, SOFT) + 12.0;
        let mut items = Vec::new();
        if !busy {
            items.push(("Conferir tudo", Look::Primary, Act::Lab(LabAct::Check)));
            if app.lab.report.is_some() {
                items.push(("Salvar relatório", Look::Quiet, Act::Lab(LabAct::Export)));
            }
            if let Some(path) = app.lab.exported.as_deref().and_then(|p| p.parent()) {
                items.push(("Abrir pasta", Look::Quiet, Act::Open(path.to_owned())));
            }
        } else if !app.lab.stopping() {
            items.push(("Parar", Look::Quiet, Act::Lab(LabAct::Stop)));
        }
        button_row(c, r.x, y, &items);
        y + 38.0 - r.y
    }) + GAP
}

/// A name with its state at the right, and what is known about it below.
fn line(c: &mut Canvas, r: Rect, y: f32, name: &str, state: &str, ink: Rgba, texts: &[(&str, Rgba)]) -> f32 {
    lamp(c, r.x + 5.0, y + 11.0, 4.0, ink);
    let x = r.x + 20.0;
    let room = r.right() - x;
    let mut h = 0.0;
    // A long name keeps its own line, so neither is cut.
    if c.measure(name, LABEL) + c.measure(state, SMALL_B) + 16.0 <= room {
        c.text(name, x, y, LABEL, TEXT);
        c.right(state, r.right(), y + 2.0, SMALL_B, ink);
        h += LABEL.line;
    } else {
        h += c.wrap(name, x, y, room, LABEL, TEXT);
        c.text(state, x, y + h, SMALL_B, ink);
        h += SMALL_B.line;
    }
    for (text, ink) in texts.iter().filter(|t| !t.0.is_empty()) {
        h += c.wrap(text, x, y + h, room, SMALL, *ink) + 1.0;
    }
    h + 12.0
}

fn pc(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let Some(report) = &app.lab.report else { return 0.0 };
    let groups: Vec<(Area, Vec<&Item>)> = Area::ALL.into_iter().map(|area| (area, report.items.iter().filter(|i| i.area == area).collect::<Vec<_>>())).filter(|(_, l)| !l.is_empty()).collect();
    columns(c, a, groups.len(), |c, r, i| {
        let (area, items) = &groups[i];
        card_around(c, r, Tint::Plain, |c, r| {
            c.text(area.title(), r.x, r.y, HEAD, TEXT);
            let mut y = r.y + 36.0;
            for item in items {
                y += line(c, r, y, &item.name, item.verdict.title(), color(item.verdict), &[(&item.found, SOFT), (&item.note, GOLD_HI)]);
                if let Some(url) = item.link.as_ref().filter(|_| item.verdict != Verdict::Compatible) {
                    link(c, "Abrir página oficial", r.x + 20.0, y - 6.0, Act::Web(url.clone()));
                    y += 30.0;
                }
            }
            y - r.y - 8.0
        })
    })
}

fn waiting(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let text = if app.busy("check") { "Os resultados aparecem quando a verificação terminar." } else { "Use Conferir tudo para ler os arquivos e a última partida." };
    c.wrap(text, a.x, a.y + 4.0, a.w, BODY, SOFT) + 12.0
}

fn techs(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    if app.lab.techs.is_empty() {
        return waiting(app, c, a);
    }
    let top = c.wrap("Um arquivo na pasta não prova que a tecnologia funciona. A situação vem do código, dos arquivos, da placa e do que o jogo registrou na última partida. O Shinka nunca troca suas opções por conta própria.", a.x, a.y, a.w.min(900.0), BODY, SOFT) + 16.0;
    let mut vendors: Vec<&str> = Vec::new();
    for t in &app.lab.techs {
        if !vendors.contains(&t.vendor) {
            vendors.push(t.vendor);
        }
    }
    top + columns(c, Rect::new(a.x, a.y + top, a.w, 0.0), vendors.len(), |c, r, i| {
        card_around(c, r, Tint::Plain, |c, r| {
            c.text(vendors[i], r.x, r.y, HEAD, TEXT);
            let mut y = r.y + 36.0;
            for t in app.lab.techs.iter().filter(|t| t.vendor == vendors[i]) {
                let ink = match t.status {
                    Status::Running => skin::bright(),
                    Status::Available | Status::Enabled | Status::Loaded | Status::FileChecked => skin::accent(),
                    Status::Failed => CLAY,
                    Status::FileMissing | Status::DriverTooOld | Status::DeviceRefused => GOLD_HI,
                    _ => MUTED,
                };
                let quiet = matches!(t.status, Status::NotIntegrated | Status::NotApplicable);
                let facts = if quiet { String::new() } else { format!("Arquivos: {}.{}{}", t.files, if t.reported.is_empty() { "" } else { " Jogo: " }, t.reported) };
                y += line(c, r, y, t.name, t.status.title(), ink, &[(&t.why, SOFT), (&facts, MUTED)]);
            }
            y - r.y - 8.0
        })
    })
}

fn components(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    if app.lab.files.is_empty() {
        return waiting(app, c, a);
    }
    let top = c.wrap("São as bibliotecas dos fabricantes que o motor usa, sempre em uma versão fixa. O Shinka compara cada arquivo com o publicado e confere a assinatura. Ele não baixa nada sozinho: se faltar algo, você traz o pacote oficial.", a.x, a.y, a.w.min(900.0), BODY, SOFT) + 16.0;
    top + columns(c, Rect::new(a.x, a.y + top, a.w, 0.0), CATALOG.components.len(), |c, r, i| {
        let item = &CATALOG.components[i];
        let state = app.lab.files.iter().find(|s| s.id == item.id).map_or(FileState::Absent, |s| s.state());
        let (word, ink, tint) = match &state {
            FileState::Intact => ("Original", skin::accent(), Tint::Plain),
            FileState::Other => ("Outra versão", GOLD_HI, Tint::Plain),
            FileState::Absent if item.optional => ("Ausente, opcional", MUTED, Tint::Plain),
            FileState::Absent => ("Ausente", CLAY, Tint::Bad),
            FileState::Altered(_) => ("Alterado", CLAY, Tint::Bad),
        };
        card_around(c, r, tint, |c, r| {
            let size = item.files.iter().map(|f| f.bytes).sum::<u64>() as f32 / 1_048_576.0;
            let facts = format!("{}, {} {}, {} MB. Requisito: {}.", item.vendor, plural(item.files.len(), "arquivo", "arquivos"), item.arch, pt(size, 1), item.needs);
            let found = if state == FileState::Intact { String::new() } else { format!("{}.", dossier::state(&state)) };
            let mut y = r.y + line(c, r, r.y, &format!("{} {}", item.name, item.version), word, ink, &[(&facts, SOFT), (&format!("Licença: {}. {}.", item.licence, item.redistribution), MUTED), (&found, GOLD_HI)]);
            let x = r.x + 20.0;
            if app.busy("component") {
                let share = app.lab.fetch.as_ref().map(|f| (f.got.load(std::sync::atomic::Ordering::Relaxed), f.total.load(std::sync::atomic::Ordering::Relaxed)));
                let text = match share {
                    Some((got, total)) if total > 0 => format!("Baixando… {}%", got * 100 / total),
                    _ => "Trabalhando…".into(),
                };
                c.text(&text, x, y, SMALL, MUTED);
                return y + 24.0 - r.y;
            }
            let mut at = x;
            let mut items = vec![("Página oficial", Act::Web(item.source.clone()))];
            if state != FileState::Intact {
                if crate::core::fetch::offer(&item.id).is_some() {
                    items.push(("Baixar", Act::Lab(LabAct::Fetch(item.id.clone()))));
                }
                items.push(("Trazer arquivos", Act::Lab(LabAct::Repair(item.id.clone()))));
            }
            if app.lab.undo.contains(&item.id.as_str()) {
                items.push(("Voltar à versão anterior", Act::Lab(LabAct::Undo(item.id.clone()))));
            }
            for (label, act) in items {
                if at > x && at + c.measure(label, LABEL) > r.right() {
                    at = x;
                    y += 30.0;
                }
                at += link(c, label, at, y, act) + 26.0;
            }
            y + 26.0 - r.y
        })
    })
}

fn pt(v: f32, digits: usize) -> String {
    format!("{v:.digits$}").replace('.', ",")
}

fn speed(app: &App, c: &mut Canvas, a: Rect) -> f32 {
    let last = app.lab.matches.last();
    let two = a.w >= WIDE;
    let w = if two { (a.w - GAP) * 0.5 } else { a.w };
    let left = Rect::new(a.x, a.y, w, 0.0);
    let mut h = card_around(c, left, Tint::Plain, |c, r| {
        c.text("Última partida medida", r.x, r.y, HEAD, TEXT);
        let mut y = r.y + 32.0;
        let Some(s) = last else {
            y += c.wrap("Ainda não há partida com tempo de jogo livre. Jogue alguns minutos pela cidade e volte aqui. O Shinka lê o registro que o jogo já grava, sem custo durante a partida.", r.x, y, r.w, BODY, SOFT);
            return y - r.y;
        };
        let big = c.text(&pt(s.fps, 1), r.x, y, DISPLAY, skin::bright());
        c.text("FPS renderizados, em média", r.x + big + 12.0, y + 18.0, BODY, SOFT);
        y += 54.0;
        let shown = if s.shown > 1.0 { format!("Com quadros gerados, a tela mostra até {} por quadro real. Eles não entram na conta.", pt(s.shown, 0)) } else { "Sem quadros gerados.".into() };
        y += c.wrap(&shown, r.x, y, r.w, SMALL, MUTED) + 8.0;
        for (name, value) in [
            ("Início", s.began.clone()),
            ("Menor e maior", format!("{} e {} FPS", pt(s.low, 1), pt(s.high, 1))),
            ("Quadros lentos (5%)", format!("a partir de {} ms", pt(s.p95, 1))),
            ("Quadro mais longo", format!("{} ms", pt(s.longest, 0))),
        ] {
            c.text(name, r.x, y, BODY, MUTED);
            c.fit(&value, r.x + 170.0, y, r.w - 170.0, BODY, TEXT);
            y += 25.0;
        }
        if s.vram_budget > 0 {
            c.text("Memória de vídeo", r.x, y, BODY, MUTED);
            c.fit(&format!("{} de {} MB no pico", s.vram_peak, s.vram_budget), r.x + 170.0, y, r.w - 170.0, BODY, TEXT);
            y += 28.0;
            meter(c, Rect::new(r.x, y, r.w, 8.0), s.vram_peak as f32 / s.vram_budget as f32);
            y += 14.0;
        }
        y - r.y
    }) + GAP;
    h += card_around(c, Rect::new(a.x, a.y + h, w, 0.0), Tint::Plain, |c, r| {
        c.fit("Medição detalhada", r.x, r.y + 2.0, r.w - 150.0, LABEL, TEXT);
        toggle(c, r.right(), r.y + 13.0, app.prefs.measure, MEASURE, Act::Lab(LabAct::Measure));
        let cost = app.lab.last.as_ref().filter(|m| !m.samples.is_empty()).map_or(String::new(), |m| format!(" Na última partida, cada leitura levou {} ms.", pt(m.sampling_us as f32 / 1_000.0, 1)));
        32.0 + c.wrap(&format!("Lê os contadores do Windows uma vez por segundo durante o jogo, para dizer se o limite é a placa ou o processador. Fica desligada até você ligar.{cost}"), r.x, r.y + 32.0, r.w, SMALL, SOFT)
    }) + GAP;

    let (x, top) = if two { (a.x + w + GAP, a.y) } else { (a.x, a.y + h) };
    let mut k = 0.0;
    if !app.lab.findings.is_empty() {
        k += card_around(c, Rect::new(x, top, w, 0.0), Tint::Plain, |c, r| {
            c.text("O que segurou a partida", r.x, r.y, HEAD, TEXT);
            let mut y = r.y + 36.0;
            for f in &app.lab.findings {
                y += line(c, r, y, &f.title, f.sure.title(), if f.trouble { GOLD_HI } else { skin::accent() }, &[(&f.evidence, SOFT)]);
            }
            y - r.y - 8.0
        }) + GAP;
    }
    if last.is_some() {
        k += card_around(c, Rect::new(x, top + k, w, 0.0), Tint::Plain, |c, r| {
            c.text("Comparar partidas", r.x, r.y, HEAD, TEXT);
            let mut y = r.y + 32.0;
            let (text, ink) = match app.lab.pair().map(|(old, new)| (old, compare(old, new))) {
                None => ("Com duas partidas guardadas, o Shinka compara a última com a que você escolher.".to_owned(), SOFT),
                Some((old, result)) => {
                    let at = |ms: f32| format!("{} ms por quadro, em cenas parecidas com {}", pt(ms.abs(), 1), old.began);
                    match result {
                        Compared::Little => (format!("Faltam cenas parecidas com {}. Passe pelos mesmos lugares nas duas partidas.", old.began), SOFT),
                        Compared::Same { ms, .. } => (format!("Empate. A diferença foi de {}, menor que a variação normal de {} ms entre partidas.", at(ms), pt(NOISE_MS, 1)), SOFT),
                        Compared::Faster { ms, .. } => (format!("A última foi mais rápida: menos {}. Repita ao menos três vezes antes de confiar.", at(ms)), skin::bright()),
                        Compared::Slower { ms, .. } => (format!("A última foi mais lenta: mais {}. Repita ao menos três vezes antes de confiar.", at(ms)), GOLD_HI),
                    }
                }
            };
            y += c.wrap(&text, r.x, y, r.w, BODY, ink) + 12.0;
            let base = app.lab.pair().map(|(old, _)| old.id);
            for s in app.lab.matches.iter().rev().take(8) {
                let newest = last.is_some_and(|l| l.id == s.id);
                let state = format!("{} FPS", pt(s.fps, 1));
                c.rule(r.x, y - 4.0, r.w, skin::edge().alpha(0.35));
                y += line(c, r, y + 4.0, &s.began, &state, if newest || base == Some(s.id) { skin::bright() } else { MUTED }, &[(&s.setup, SOFT)]);
                if newest {
                    c.text("A última", r.x + 20.0, y - 6.0, SMALL_B, SOFT);
                } else if base == Some(s.id) {
                    c.text("Comparando com esta", r.x + 20.0, y - 6.0, SMALL_B, skin::bright());
                } else {
                    link(c, "Comparar com esta", r.x + 20.0, y - 8.0, Act::Lab(LabAct::Base(s.id)));
                }
                y += 26.0;
            }
            y - r.y
        }) + GAP;
    }
    if two { h.max(k) } else { h + k }
}
