//! Shinka Visual Performance Intelligence. It turns what the last match measured into a few changes that
//! can be undone, and then compares matches before and after. It never says there was a gain without that
//! comparison, and it changes nothing by itself. The rules are Shinka's own and are all in this file.
use super::{
    catalog::{ROWS, index},
    machine::Machine,
    optimizer::{self, Certainty, Profile, Proposal},
    perf::{self, Compared, Finding, Limit, Summary},
};
use larp_settings_core::toml::LmbDoc;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    /// The engine as it is. Nothing is suggested.
    #[default]
    Off,
    Smart,
    Quality,
    Performance,
    Custom,
}

impl Mode {
    pub const ALL: [Self; 5] = [Self::Off, Self::Smart, Self::Quality, Self::Performance, Self::Custom];
    pub fn title(self) -> &'static str {
        match self {
            Self::Off => "Desligado",
            Self::Smart => "Inteligente",
            Self::Quality => "Qualidade otimizada",
            Self::Performance => "Desempenho",
            Self::Custom => "Personalizado",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Self::Off => "O jogo usa só as suas configurações. O Shinka mede, mas não sugere nada aqui.",
            Self::Smart => "Só desfaz limites que atrapalham este PC, com motivo documentado. A imagem não perde qualidade.",
            Self::Quality => "O mesmo do Inteligente e, se a última partida mostrou folga, melhora a imagem dentro dela.",
            Self::Performance => "Ataca o limite medido na última partida. Cada item diz o que muda na imagem.",
            Self::Custom => "Mostra todas as mudanças possíveis para este PC. Nada vem marcado.",
        }
    }
}

/// Changes that take a limit away without touching the image. The texture budget was measured on a
/// 12 GB card (2026-12-28); the other two follow from how the engine uses them.
const SAFE: [&str; 3] = ["stream_budget", "vram_limit", "low_memory"];
/// Video memory above this share is not spare.
const SPARE: f32 = 0.80;
const SCALES: [&str; 6] = ["native", "ultra-quality", "quality", "balanced", "perf", "ultra-perf"];

/// The changes for this mode. Empty is a real answer: nothing here has a reason to change.
pub fn plan(mode: Mode, doc: &LmbDoc, pc: &Machine, limits: &[Limit], last: Option<&Summary>) -> Vec<Proposal> {
    if mode == Mode::Off {
        return Vec::new();
    }
    let known = optimizer::plan(Profile::Recommended, doc, pc).proposals;
    let mut out: Vec<Proposal> = known.iter().filter(|p| SAFE.contains(&ROWS[p.row].key()) && p.certainty == Certainty::Documented).cloned().collect();
    if matches!(mode, Mode::Performance | Mode::Custom) {
        out.extend(faster(doc, &known, limits));
    }
    if matches!(mode, Mode::Quality | Mode::Custom) {
        let better = nicer(doc, &known, limits, last);
        out.extend(better.into_iter().filter(|b| !out.iter().any(|p| p.row == b.row)).collect::<Vec<_>>());
    }
    for p in &mut out {
        p.selected = mode != Mode::Custom;
    }
    // What this card cannot use is never offered.
    optimizer::only_possible(&mut out, pc);
    out
}

fn change(doc: &LmbDoc, key: &str, to: &str, reason: &str, impact: &'static str, certainty: Certainty) -> Option<Proposal> {
    let row = index(key)?;
    let from = ROWS[row].value(doc);
    (from != to && ROWS[row].accepts(to)).then(|| Proposal { row, from, to: to.into(), reason: reason.into(), impact, certainty, selected: true })
}

fn now(doc: &LmbDoc, key: &str) -> String {
    index(key).map_or(String::new(), |i| ROWS[i].value(doc))
}

fn next_scale(doc: &LmbDoc, lower: bool) -> Option<&'static str> {
    let at = SCALES.iter().position(|s| *s == now(doc, "upscaler_mode"))?;
    // The last one is too blurred to be anybody's suggestion.
    if lower { SCALES[..5].get(at + 1) } else { SCALES.get(at.checked_sub(1)?) }.copied()
}

/// One concession for each limit that was measured. Without a measured limit there is none.
fn faster(doc: &LmbDoc, known: &[Proposal], limits: &[Limit]) -> Vec<Proposal> {
    let mut out = Vec::new();
    for limit in limits {
        match limit {
            Limit::Gpu if now(doc, "upscaler") == "off" => out.extend(known.iter().filter(|p| ROWS[p.row].key() == "upscaler").cloned()),
            Limit::Gpu => out.extend(next_scale(doc, true).and_then(|to| {
                change(doc, "upscaler_mode", to, "A placa foi o limite na última partida. Desenhar menos pixels alivia a placa.", "Mais quadros, imagem um pouco menos nítida", Certainty::Estimate)
            })),
            Limit::Vram | Limit::Streaming => out.extend(
                change(doc, "texture_detail", "1 level down", "Na última partida faltou memória de vídeo ou textura pronta. Texturas menores cabem melhor.", "Menos trocas, texturas um pouco menos nítidas", Certainty::Estimate).filter(|p| p.from == "full"),
            ),
            Limit::Cpu => out.extend(
                change(doc, "view_distance", "0.75", "O processador foi o limite na última partida, e ele prepara cada objeto da tela. Menos objetos ao longe aliviam.", "Menos objetos ao longe; o ganho varia com a cena", Certainty::Unsure).filter(|p| p.from == "1"),
            ),
            Limit::Waiting => out.extend(known.iter().filter(|p| ROWS[p.row].key() == "async_compute_enabled").cloned()),
            // No setting solves these.
            Limit::Ram | Limit::Shaders | Limit::Unknown => {}
        }
    }
    out.sort_by_key(|p| p.row);
    out.dedup_by_key(|p| p.row);
    out
}

/// Whether the last match left video memory over.
pub fn spare(last: Option<&Summary>) -> bool {
    last.is_some_and(|s| s.free >= 6 && s.vram_budget > 0 && (s.vram_peak as f32) < s.vram_budget as f32 * SPARE)
}

/// A better image, only out of room that was measured.
fn nicer(doc: &LmbDoc, known: &[Proposal], limits: &[Limit], last: Option<&Summary>) -> Vec<Proposal> {
    if !spare(last) || limits.contains(&Limit::Vram) {
        return Vec::new();
    }
    let mut out: Vec<Proposal> = known.iter().filter(|p| ["texture_detail", "aniso_16"].contains(&ROWS[p.row].key()) && p.to != "1 level down").cloned().collect();
    if limits.contains(&Limit::Cpu) && !limits.contains(&Limit::Gpu) && now(doc, "upscaler") != "off" {
        out.extend(next_scale(doc, false).and_then(|to| {
            change(doc, "upscaler_mode", to, "O processador foi o limite na última partida, então a placa tem folga para desenhar mais pixels.", "Imagem mais nítida; confira os quadros na partida seguinte", Certainty::Estimate)
        }));
    }
    out
}

pub fn limits(findings: &[Finding]) -> Vec<Limit> {
    let mut out: Vec<Limit> = findings.iter().filter(|f| f.trouble || f.limit == Some(Limit::Unknown)).filter_map(|f| f.limit).collect();
    out.dedup();
    out
}

// ---------------------------------------------------------------- what was applied

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Changed {
    pub key: String,
    pub from: String,
    pub to: String,
}

/// What this feature wrote, so it can be measured and undone. Kept in Shinka's preferences.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trial {
    pub root: PathBuf,
    /// Seconds since 1970. Matches that began before it are the "before".
    pub at: u64,
    pub mode: Mode,
    /// Card and driver. With other ones the matches are not comparable.
    pub pc: String,
    pub screen: String,
    /// The preset in use, which comes back with the values.
    pub preset: String,
    pub changes: Vec<Changed>,
}

impl Trial {
    /// What is still as it was written. The user may have changed the rest, and that is not touched.
    pub fn standing(&self, value: impl Fn(usize) -> String) -> Vec<(usize, &Changed)> {
        self.changes.iter().filter_map(|c| Some((index(&c.key)?, c))).filter(|(row, c)| value(*row) == c.to).collect()
    }
    /// Another round over this one: what comes back is still the value from before the first.
    pub fn join(mut self, old: &Trial) -> Self {
        for c in &mut self.changes {
            if let Some(first) = old.changes.iter().find(|o| o.key == c.key && o.to == c.from) {
                c.from.clone_from(&first.from);
            }
        }
        self.changes.extend(old.changes.iter().filter(|o| !self.changes.iter().any(|c| c.key == o.key)).cloned().collect::<Vec<_>>());
        self.preset.clone_from(&old.preset);
        self
    }
}

/// Matches needed on each side before a difference is called a result.
pub const ENOUGH: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Another card, driver or screen.
    OtherPc,
    /// Matches on each side so far.
    Waiting { before: usize, after: usize },
    /// Enough matches, without scenes alike.
    Little,
    Same { ms: f32 },
    Faster { ms: f32 },
    Slower { ms: f32 },
}

/// The last three matches of each side. Before: only those with the same settings as the last one of them.
pub fn effect(trial: &Trial, matches: &[Summary], pc: &str, screen: &str) -> Effect {
    if trial.pc != pc || trial.screen != screen {
        return Effect::OtherPc;
    }
    let (before, after): (Vec<Summary>, Vec<Summary>) = matches.iter().filter(|s| s.free > 0).cloned().partition(|s| s.id < trial.at);
    let same = |list: Vec<Summary>| -> Vec<Summary> {
        let setup = list.last().map(|s| s.setup.clone());
        list.into_iter().rev().filter(|s| Some(&s.setup) == setup.as_ref()).take(ENOUGH).collect()
    };
    let (before, after) = (same(before), same(after));
    if before.len() < ENOUGH || after.len() < ENOUGH {
        return Effect::Waiting { before: before.len(), after: after.len() };
    }
    match perf::compare(&perf::pooled(&before), &perf::pooled(&after)) {
        Compared::Little => Effect::Little,
        Compared::Same { ms, .. } => Effect::Same { ms },
        Compared::Faster { ms, .. } => Effect::Faster { ms },
        Compared::Slower { ms, .. } => Effect::Slower { ms },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::perf::Band;

    const DOC: &str = "[graphics]\nupscaler = \"dlss\"\nupscaler_mode = \"quality\"\nvram_limit = \"80\"\nstream_budget = 3000\ntexture_detail = \"full\"\n";

    fn keys(p: &[Proposal]) -> Vec<(&'static str, &str)> {
        p.iter().map(|p| (ROWS[p.row].key(), p.to.as_str())).collect()
    }
    fn tight() -> Summary {
        Summary { free: 20, vram_peak: 10_900, vram_budget: 11_200, ..Default::default() }
    }
    fn loose() -> Summary {
        Summary { free: 20, vram_peak: 6_000, vram_budget: 11_200, ..Default::default() }
    }
    fn a_match(id: u64, setup: &str, ms: f32) -> Summary {
        Summary { id, setup: setup.into(), free: 20, bands: [(4_000, Band { readings: 20, ms_sum: ms * 20.0 })].into(), ..Default::default() }
    }

    #[test]
    fn off_suggests_nothing_and_smart_never_touches_the_image() {
        let (doc, pc) = (LmbDoc::parse(DOC), Machine::sample());
        let all = [Limit::Gpu, Limit::Cpu, Limit::Vram, Limit::Streaming, Limit::Waiting];
        assert!(plan(Mode::Off, &doc, &pc, &all, Some(&tight())).is_empty());
        let smart = plan(Mode::Smart, &doc, &pc, &all, Some(&tight()));
        assert!(!smart.is_empty() && smart.iter().all(|p| p.selected && SAFE.contains(&ROWS[p.row].key())), "{:?}", keys(&smart));
        let clean = LmbDoc::parse("[graphics]\nupscaler = \"dlss\"\nvram_limit = \"off\"\nstream_budget = 0\n");
        assert!(plan(Mode::Smart, &clean, &pc, &all, Some(&tight())).is_empty(), "sem motivo, nada a mudar");
    }

    #[test]
    fn a_concession_needs_a_measured_limit() {
        let (doc, pc) = (LmbDoc::parse(DOC), Machine::sample());
        let with = |limits: &[Limit]| {
            let p = plan(Mode::Performance, &doc, &pc, limits, Some(&tight()));
            keys(&p).into_iter().filter(|(k, _)| !SAFE.contains(k)).map(|(k, v)| (k, v.to_owned())).collect::<Vec<_>>()
        };
        for nothing in [&[][..], &[Limit::Unknown], &[Limit::Shaders, Limit::Ram]] {
            assert!(with(nothing).is_empty(), "{nothing:?}");
        }
        assert_eq!(with(&[Limit::Gpu]), [("upscaler_mode", "balanced".to_owned())]);
        assert_eq!(with(&[Limit::Vram, Limit::Streaming]), [("texture_detail", "1 level down".to_owned())]);
        assert_eq!(with(&[Limit::Cpu]), [("view_distance", "0.75".to_owned())]);
    }

    #[test]
    fn a_better_image_needs_room_that_was_measured() {
        let doc = LmbDoc::parse(&DOC.replace("\"full\"", "\"1 level down\""));
        let pc = Machine::sample();
        let has = |last: Option<&Summary>, limits: &[Limit], key| plan(Mode::Quality, &doc, &pc, limits, last).iter().any(|p| ROWS[p.row].key() == key);
        assert!(!has(None, &[], "texture_detail") && !has(Some(&tight()), &[], "texture_detail"));
        assert!(has(Some(&loose()), &[], "texture_detail"));
        assert!(has(Some(&loose()), &[Limit::Cpu], "upscaler_mode") && !has(Some(&loose()), &[Limit::Gpu], "upscaler_mode"));
    }

    #[test]
    fn custom_marks_nothing_and_every_value_is_accepted() {
        for vram in [4_000, 6_000, 8_000, 12_000, 16_000] {
            let mut pc = Machine::sample();
            pc.hw.dedicated_mib = Some(vram);
            for mode in Mode::ALL {
                for limit in [Limit::Gpu, Limit::Cpu, Limit::Vram, Limit::Waiting] {
                    let p = plan(mode, &LmbDoc::parse(DOC), &pc, &[limit], Some(&loose()));
                    let mut rows: Vec<_> = p.iter().map(|p| p.row).collect();
                    rows.sort_unstable();
                    rows.dedup();
                    assert_eq!(rows.len(), p.len(), "a mesma opção duas vezes");
                    assert!(p.iter().all(|p| ROWS[p.row].accepts(&p.to) && p.selected == (mode != Mode::Custom)));
                }
            }
        }
    }

    #[test]
    fn a_gain_needs_three_matches_on_each_side_and_more_than_chance() {
        let trial = Trial { at: 100, pc: "a".into(), screen: "s".into(), ..Default::default() };
        let run = |old: &[f32], new: &[f32]| {
            let all: Vec<Summary> = old.iter().enumerate().map(|(i, ms)| a_match(10 + i as u64, "x", *ms)).chain(new.iter().enumerate().map(|(i, ms)| a_match(200 + i as u64, "x", *ms))).collect();
            effect(&trial, &all, "a", "s")
        };
        assert_eq!(run(&[33.0, 33.0, 33.0], &[20.0, 20.0]), Effect::Waiting { before: 3, after: 2 });
        assert!(matches!(run(&[33.0, 33.0, 33.0], &[32.0, 32.5, 31.0]), Effect::Same { .. }));
        assert!(matches!(run(&[33.0, 33.0, 33.0], &[25.0, 25.0, 25.0]), Effect::Faster { ms } if ms < -7.0));
        assert!(matches!(run(&[33.0, 33.0, 33.0], &[40.0, 40.0, 40.0]), Effect::Slower { .. }));
        assert_eq!(effect(&trial, &[], "outra placa", "s"), Effect::OtherPc);
        // Matches with other settings before it do not count.
        let mixed = [a_match(1, "y", 10.0), a_match(2, "x", 33.0), a_match(200, "x", 33.0)];
        assert_eq!(effect(&trial, &mixed, "a", "s"), Effect::Waiting { before: 1, after: 1 });
    }

    #[test]
    fn undoing_two_rounds_goes_back_to_the_first_value_and_leaves_what_the_user_changed() {
        let c = |key: &str, from: &str, to: &str| Changed { key: key.into(), from: from.into(), to: to.into() };
        let first = Trial { preset: "series_x".into(), changes: vec![c("upscaler_mode", "quality", "balanced"), c("vram_limit", "80", "off")], ..Default::default() };
        let second = Trial { preset: "custom".into(), changes: vec![c("upscaler_mode", "balanced", "perf")], ..Default::default() }.join(&first);
        assert_eq!(second.changes, [c("upscaler_mode", "quality", "perf"), c("vram_limit", "80", "off")]);
        assert_eq!(second.preset, "series_x");
        let left = second.standing(|row| if ROWS[row].key() == "vram_limit" { "off".into() } else { "native".into() });
        assert_eq!(left.iter().map(|(_, c)| c.key.as_str()).collect::<Vec<_>>(), ["vram_limit"]);
    }
}
