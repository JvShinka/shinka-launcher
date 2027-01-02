//! Proposes changes for this PC. It only reads: the user reviews and applies.
//! Nothing here has been measured in the game, and every proposal says so.
use super::{
    catalog::{ROWS, index},
    machine::Machine,
    presets::Preset,
};
use larp_settings_core::toml::LmbDoc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Profile {
    Recommended,
    Preset(Preset),
}

impl Profile {
    /// The suggestion for this PC, then the same list and order of the Gráficos page.
    pub fn all() -> impl Iterator<Item = Self> {
        std::iter::once(Self::Recommended).chain(Preset::ALL.map(Self::Preset))
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Recommended => "Recomendado para este PC",
            // What each one is for comes first. The console is the one it imitates.
            Self::Preset(Preset::HighEnd) => "Qualidade máxima (PC de ponta)",
            Self::Preset(Preset::Ps5Pro) => "Qualidade (PS5 Pro)",
            Self::Preset(Preset::Original) => "Imagem do LarpMoreBetter 0.8.1",
            Self::Preset(Preset::SeriesX) => "Equilibrado (Series X)",
            Self::Preset(Preset::SeriesS) => "Equilibrado leve (Series S)",
            Self::Preset(Preset::Performance) => "Desempenho",
            Self::Preset(Preset::Basic) => "Desempenho máximo (PC básico)",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Self::Recommended => "Parte do que você já usa e muda só o que tem motivo neste hardware. Mantém a imagem: não promete FPS a mais.",
            Self::Preset(p) => p.about(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Certainty {
    /// Follows from how the option works or from the project's own documentation.
    Documented,
    Estimate,
    /// Depends on the scene and may not help.
    Unsure,
}

impl Certainty {
    pub fn title(self) -> &'static str {
        match self {
            Self::Documented => "Documentado",
            Self::Estimate => "Estimativa",
            Self::Unsure => "Incerto",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    pub row: usize,
    pub from: String,
    pub to: String,
    pub reason: String,
    pub impact: &'static str,
    pub certainty: Certainty,
    pub selected: bool,
}

impl Proposal {
    /// The same suggestion later on, for the ones the user dismissed.
    pub fn id(&self) -> String {
        format!("{}={}", ROWS[self.row].key(), self.to)
    }
}

/// The preset to start from on this PC, and what it was chosen by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    pub preset: Preset,
    pub why: String,
    /// Things that hold the game back and that no preset solves.
    pub warnings: Vec<String>,
}

/// Where a card of this size starts, the heaviest first, as places in `Preset::BY_POWER`. The sizes are the
/// 16, 12, 10, 8 and 6 GB classes, a little under them because Windows never shows the whole number.
fn class(vram_mib: usize) -> usize {
    match vram_mib {
        15_000.. => 1,
        11_000.. => 2,
        9_000.. => 3,
        5_500.. => 4,
        _ => 5,
    }
}

/// The size of the card only says where to begin. An old card and a 4K screen each go one step down;
/// nothing goes up, because no preset was measured on other PCs. There is no score.
pub fn suits(pc: &Machine) -> Start {
    let vram = pc.hw.dedicated_mib;
    let mut at = class(vram.unwrap_or(0));
    let mut because = Vec::new();
    let arch = pc.hw.arch_name();
    let old = vram.is_some_and(|v| v >= 5_500) && !matches!(arch, "blackwell" | "ada" | "ampere" | "rdna4" | "rdna3" | "rdna2" | "arc");
    if old {
        at += 1;
        let known = arch == "turing" || pc.hw.gpu.as_deref().is_some_and(|g| g.to_uppercase().contains("GTX"));
        because.push(if known { "a placa é de uma geração anterior" } else { "a geração da placa não foi reconhecida" });
    }
    let pixels = pc.hw.resolution.as_deref().and_then(|r| {
        let (w, h) = r.split_once('x')?;
        Some(w.trim().parse::<u64>().ok()? * h.trim().parse::<u64>().ok()?)
    });
    if pixels.is_some_and(|p| p > 6_000_000) {
        at += 1;
        because.push("a tela tem muitos pixels");
    }
    let preset = Preset::BY_POWER[at.min(Preset::BY_POWER.len() - 1)];

    let mut found = Vec::new();
    if let (Some(gpu), true) = (&pc.hw.gpu, vram.is_some()) {
        found.push(format!("uma {gpu} com {} de memória de vídeo", pc.vram()));
    }
    if let Some(cores) = pc.cores {
        found.push(format!("um processador de {cores} núcleos"));
    }
    if pc.ram_total_mib > 0 {
        found.push(format!("{} de RAM", super::machine::gib(pc.ram_total_mib)));
    }
    if pc.hw.resolution.is_some() {
        found.push(format!("uma tela de {}", pc.monitor()));
    }
    let list = match found.split_last() {
        None => "Este PC não informou a placa, então a sugestão é a mais leve".to_owned(),
        Some((last, [])) => format!("Encontramos {last}"),
        Some((last, rest)) => format!("Encontramos {} e {last}", rest.join(", ")),
    };
    let step = if because.is_empty() { String::new() } else { format!(", um passo mais leve porque {}", because.join(" e ")) };
    let why = format!("{list}. O ponto de partida é {}{step}. É uma estimativa: só uma partida medida confirma.", Profile::Preset(preset).title());

    let mut warnings = Vec::new();
    if pc.cores.is_some_and(|c| c < 6) {
        warnings.push("Com menos de 6 núcleos, o processador deve limitar os quadros em qualquer predefinição.".into());
    }
    if (1..15_000).contains(&pc.ram_total_mib) {
        warnings.push("Com menos de 16 GB de RAM, feche outros programas antes de jogar.".into());
    }
    if let (Some(v), Some(b)) = (vram, pc.vram_budget_mib)
        && v >= 4_000
        && b * 10 < v as u64 * 7
    {
        warnings.push(format!("O Windows só libera {} de {} da placa agora. Outro programa pode estar usando o resto.", super::machine::gib(b), pc.vram()));
    }
    Start { preset, why, warnings }
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// Only for the recommendation.
    pub start: Option<Start>,
    pub proposals: Vec<Proposal>,
    /// Facts worth knowing that change nothing.
    pub notes: Vec<String>,
    pub unsupported: Vec<String>,
}

pub fn plan(profile: Profile, doc: &LmbDoc, pc: &Machine) -> Plan {
    let mut plan = match profile {
        Profile::Recommended => recommended(doc, pc),
        Profile::Preset(p) => preset(p, doc, pc),
    };
    limits(&mut plan, pc);
    plan
}

struct Builder<'a> {
    doc: &'a LmbDoc,
    out: Vec<Proposal>,
}

impl Builder<'_> {
    fn now(&self, key: &str) -> String {
        index(key).map_or(String::new(), |i| ROWS[i].value(self.doc))
    }
    fn push(&mut self, key: &str, to: &str, reason: String, impact: &'static str, certainty: Certainty, selected: bool) {
        let Some(row) = index(key) else { return };
        let from = ROWS[row].value(self.doc);
        if from != to && ROWS[row].accepts(to) {
            self.out.push(Proposal { row, from, to: to.into(), reason, impact, certainty, selected });
        }
    }
}

fn recommended(doc: &LmbDoc, pc: &Machine) -> Plan {
    use Certainty::*;
    let vram = pc.hw.dedicated_mib.unwrap_or(0) as u64;
    let (vendor, rtx) = (pc.hw.vendor_name(), pc.rtx());
    let mut b = Builder { doc, out: Vec::new() };
    let mut notes = Vec::new();

    let wanted = if rtx {
        Some("dlss")
    } else {
        match vendor {
            "amd" => Some("fsr"),
            "intel" => Some("xess"),
            _ => None,
        }
    };
    let upscaler = b.now("upscaler");
    if let Some(wanted) = wanted
        && (upscaler == "off" || (upscaler == "dlss" && !rtx))
    {
        b.push("upscaler", wanted, format!("É o upscaling próprio para {}.{}", pc.gpu_name(), if rtx && pc.lacks_dlss { " Falta baixar os arquivos da NVIDIA: até lá, o jogo usa FSR." } else { "" }), "Mais quadros com pouca perda de nitidez", Documented, true);
    } else if upscaler == "dlss" && rtx {
        notes.push(if pc.lacks_dlss { "DLSS mantido, mas faltam os arquivos da NVIDIA: até você baixar, o jogo usa FSR." } else { "DLSS mantido: é o upscaling próprio para placas RTX." }.into());
    }

    let mode = b.now("upscaler_mode");
    if vram >= 11_000 && matches!(mode.as_str(), "balanced" | "perf" | "ultra-perf") {
        b.push("upscaler_mode", "quality", format!("{} com {} comporta uma escala maior em {}.", pc.gpu_name(), pc.vram(), pc.monitor()), "Imagem mais nítida, menos quadros por segundo", Estimate, true);
    } else if mode == "quality" && vram >= 11_000 {
        notes.push("Upscaling em Qualidade mantido: é o ponto alto de nitidez antes do modo nativo.".into());
    }

    // Less memory than the game's full textures ask for. It changes the image, so it waits for the user.
    if (1..9_000).contains(&vram) {
        b.push("texture_detail", "1 level down", format!("Com {}, texturas completas trocam o tempo todo e chegam borradas. Um nível abaixo cabe melhor.", pc.vram()), "Texturas um pouco menos nítidas, menos trocas", Estimate, false);
    }
    if vram >= 11_000 {
        b.push("texture_detail", "full", format!("{} de memória de vídeo comportam as texturas completas.", pc.vram()), "Texturas mais nítidas, mais memória de vídeo", Estimate, true);
    }
    b.push("aniso_16", "on", "Custo baixo em placas atuais e melhora visível em ruas e calçadas.".into(), "Superfícies inclinadas mais nítidas", Estimate, true);

    // The whole card belongs to the game. Windows still tells it how much is free, so it does not overrun.
    if vram >= 11_000 {
        b.push(
            "vram_limit",
            "off",
            format!("Libera os {} para o jogo. O Windows continua avisando o jogo quando a memória aperta.", pc.vram()),
            "Texturas ficam mais tempo na placa",
            Documented,
            true,
        );
    }
    // The game's own value is on (play.log of 2026-12-28). The 0.8.1, which did not flicker here, ran without it.
    if b.now("async_compute_enabled") != "off" {
        b.push(
            "async_compute_enabled",
            "off",
            "Com esta fila, a placa calcula luz enquanto desenha, e a luz pode chegar fora de hora. O LarpMoreBetter 0.8.1, que não piscava no PC de teste, roda sem ela.".into(),
            "Menos chance de luz e sombra piscarem; pode custar alguns quadros",
            Unsure,
            true,
        );
    }
    // Measured on 2026-12-28 with a 12 GB card: 3000 MB kept the pool full and the game refused
    // 25 to 47 thousand loads a minute. The guide that suggests it predates the native build.
    if vram >= 11_000 && b.now("stream_budget") != "0" {
        b.push(
            "stream_budget",
            "0",
            format!("Um limite fixo deixa texturas borradas ou ausentes. No automático, o jogo usa o que cabe nos {} da placa.", pc.vram()),
            "Texturas mais nítidas, mais memória de vídeo",
            Documented,
            true,
        );
    }
    if rtx && b.now("ray_reconstruction") == "off" {
        b.push("ray_reconstruction", "on", "Reduz o ruído de luzes e reflexos com ray tracing em placas RTX. O custo depende da cena.".into(), "Reflexos mais limpos, menos quadros por segundo", Unsure, false);
    }
    if pc.ram_total_mib >= 24_000 {
        b.push("low_memory", "auto", format!("{} de RAM não precisam do modo de memória reduzida.", super::machine::gib(pc.ram_total_mib)), "Nenhuma perda visual", Documented, true);
    }
    if let (Some(native), now) = (pc.hw.resolution.as_deref(), b.now("resolution"))
        && now != "match_monitor"
        && now != native
    {
        b.push("resolution", "match_monitor", format!("O monitor é {}. Outra resolução é esticada ou reduzida.", pc.monitor()), "Imagem na resolução do monitor", Documented, true);
    }
    // Shadows stay as they are: high to medium gave nothing measurable on 2026-12-28 and looked worse.
    for (key, name) in [("rt_gi_ultra", "Luz indireta ultra"), ("tree_tessellation", "Tesselação das árvores")] {
        if b.now(key) == "on" {
            notes.push(format!("{name} está ligada e custa caro. Mantive porque reduzir qualidade é decisão sua."));
        }
    }
    if b.now("fg_multiplier") != "off" {
        notes.push("Geração de quadros mantida como você escolheu.".into());
    }
    Plan { start: Some(suits(pc)), proposals: b.out, notes, unsupported: Vec::new() }
}

fn preset(preset: Preset, doc: &LmbDoc, pc: &Machine) -> Plan {
    let target = preset.target(doc);
    let vram = pc.hw.dedicated_mib.unwrap_or(0);
    let proposals = ROWS
        .iter()
        .enumerate()
        .filter(|(_, r)| r.quality() && !r.inert())
        .filter_map(|(row, r)| {
            let (from, to) = (r.value(doc), r.value(&target));
            (from != to).then(|| Proposal {
                row,
                from,
                to,
                reason: match r.key() {
                    "upscaler_mode" => format!("Escala da predefinição {}.", preset.title()),
                    "vram_limit" => "A placa inteira fica para o jogo.".into(),
                    _ => format!("Valor da predefinição {}.", preset.title()),
                },
                impact: impact(r.key(), preset),
                certainty: Certainty::Estimate,
                selected: true,
            })
        })
        .collect();
    let mut notes = vec!["Controles, tela, painel de desempenho e outras escolhas pessoais não mudam.".into()];
    if preset == Preset::HighEnd && vram > 0 && vram < 15_000 {
        notes.push(format!("{} é pouco para este perfil. Espere troca de texturas em áreas densas.", pc.vram()));
    }
    Plan { start: None, proposals, notes, unsupported: Vec::new() }
}

fn impact(key: &str, preset: Preset) -> &'static str {
    let up = !matches!(preset, Preset::SeriesS | Preset::Performance | Preset::Basic);
    match key {
        "upscaler_mode" if up => "Mais nitidez, menos quadros por segundo",
        "upscaler_mode" => "Mais quadros por segundo, menos nitidez",
        "vram_limit" => "Mais memória de vídeo para o jogo",
        "fg_multiplier" | "fg_backend" => "Fluidez e latência",
        "latency_mode" => "Latência",
        k if k.contains("texture") || k.contains("tex_lod") => "Nitidez e memória de vídeo",
        k if k.contains("shadow") => "Sombras e custo da placa",
        k if k.contains("water") => "Água e custo da placa",
        k if k.starts_with("rt_") || k == "ray_reconstruction" || k == "bvh_quality" => "Luzes, reflexos e custo da placa",
        _ => "Detalhe da imagem e custo da placa",
    }
}

/// Leaves only what this hardware can use.
pub fn only_possible(proposals: &mut Vec<Proposal>, pc: &Machine) {
    let mut plan = Plan { proposals: std::mem::take(proposals), ..Default::default() };
    limits(&mut plan, pc);
    *proposals = plan.proposals;
}

/// Options this hardware cannot use. Proposals for them are dropped.
fn limits(plan: &mut Plan, pc: &Machine) {
    let (vendor, arch) = (pc.hw.vendor_name(), pc.hw.arch_name());
    let mut drop: Vec<&str> = Vec::new();
    // Each feature has a requirement of its own: a card without one of them may well have the others.
    if vendor != "nvidia" || !matches!(arch, "turing" | "ampere" | "ada" | "blackwell") {
        plan.unsupported.push("DLSS e Ray Reconstruction precisam de uma placa NVIDIA RTX.".into());
        drop.extend(["ray_reconstruction", "rr_mode", "dlss_preset"]);
        plan.proposals.retain(|p| p.to != "dlss");
    }
    if vendor != "nvidia" {
        plan.unsupported.push("O Reflex precisa de uma placa NVIDIA GeForce, RTX ou não.".into());
        drop.push("latency_mode");
    }
    if vendor == "nvidia" && !matches!(arch, "ada" | "blackwell") {
        plan.unsupported.push("A geração de quadros do DLSS precisa de uma placa RTX 40 ou 50. A do FSR não depende disso.".into());
    }
    if vendor == "nvidia" && arch != "ada" {
        plan.unsupported.push("O multiplicador de quadros para placas antigas só atua na linha RTX 40.".into());
    }
    if pc.cpu.is_some() && pc.cpu_variant() != "znver5" {
        plan.unsupported.push(format!(
            "A versão do motor para Zen 5 não serve neste processador. {} usa a versão comum.",
            pc.cpu_name()
        ));
    }
    plan.proposals.retain(|p| !drop.contains(&ROWS[p.row].key()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{guard, settings::Settings};
    use larp_launcher::discover;

    const CURRENT: &str = "[meta]\nconsole = \"series-x\"\nlauncher_preset = \"series_x\"\nprofile = \"series_x\"\n[graphics]\nfg_backend = \"auto\"\nfg_multiplier = \"2x\"\nlatency_mode = \"reflex_boost\"\nstream_budget = 0\nupscaler = \"dlss\"\nupscaler_mode = \"quality\"\nvram_limit = \"off\"\n[ui]\nperf_overlay = \"off\"\n";

    fn get<'a>(plan: &'a Plan, key: &str) -> Option<&'a Proposal> {
        plan.proposals.iter().find(|p| ROWS[p.row].key() == key)
    }

    #[test]
    fn recommendation_for_the_reference_pc_keeps_quality() {
        let plan = plan(Profile::Recommended, &LmbDoc::parse(CURRENT), &Machine::sample());
        assert!(get(&plan, "upscaler").is_none() && get(&plan, "upscaler_mode").is_none());
        assert!(get(&plan, "vram_limit").is_none(), "the whole card is for the game");
        assert!(get(&plan, "stream_budget").is_none());
        assert!(plan.unsupported.iter().any(|t| t.contains("Zen 5")));
        for p in &plan.proposals {
            assert!(!p.reason.is_empty() && ROWS[p.row].accepts(&p.to));
        }
    }

    #[test]
    fn every_technology_is_judged_by_its_own_requirement() {
        let said = |gpu: &str, vendor: u32, arch: &str| {
            let mut pc = Machine::sample();
            (pc.hw.gpu, pc.hw.vendor, pc.hw.gpu_arch) = (Some(gpu.into()), Some(vendor), Some(arch.into()));
            plan(Profile::Recommended, &LmbDoc::parse(CURRENT), &pc).unsupported.join(" ")
        };
        let rtx50 = said("NVIDIA GeForce RTX 5070", 0x10de, "blackwell");
        assert!(!rtx50.contains("Reconstruction") && !rtx50.contains("Reflex") && !rtx50.contains("RTX 40 ou 50"), "{rtx50}");
        let rtx30 = said("NVIDIA GeForce RTX 3070", 0x10de, "ampere");
        assert!(rtx30.contains("RTX 40 ou 50") && !rtx30.contains("Reconstruction") && !rtx30.contains("Reflex"), "{rtx30}");
        let gtx = said("NVIDIA GeForce GTX 1080 Ti", 0x10de, "pascal");
        assert!(gtx.contains("Reconstruction") && !gtx.contains("Reflex"), "{gtx}");
        let amd = said("AMD Radeon RX 9070 XT", 0x1002, "rdna4");
        assert!(amd.contains("Reconstruction") && amd.contains("Reflex") && !amd.contains("RTX 40"), "{amd}");
    }

    #[test]
    fn each_size_of_card_has_its_start_and_age_and_screen_lower_it() {
        let start = |gpu: &str, vendor: u32, vram: usize, screen: &str| {
            let mut pc = Machine::sample();
            pc.hw.gpu_arch = discover::detect_gpu_arch(Some(vendor), Some(gpu)).map(Into::into);
            (pc.hw.gpu, pc.hw.vendor, pc.hw.dedicated_mib, pc.hw.resolution) = (Some(gpu.into()), Some(vendor), Some(vram), Some(screen.into()));
            suits(&pc)
        };
        use Preset::*;
        for (gpu, vendor, vram, screen, preset) in [
            ("NVIDIA GeForce RTX 5080", 0x10de, 16_100, "2560x1440", Ps5Pro),
            ("NVIDIA GeForce RTX 5070", 0x10de, 11_994, "2560x1440", SeriesX),
            ("NVIDIA GeForce RTX 3080", 0x10de, 10_053, "2560x1440", SeriesS),
            ("NVIDIA GeForce RTX 4060", 0x10de, 7_957, "1920x1080", Performance),
            ("NVIDIA GeForce RTX 3050", 0x10de, 5_996, "1920x1080", Performance),
            // Old with much memory is not better than new with less.
            ("NVIDIA GeForce GTX 1080 Ti", 0x10de, 11_127, "1920x1080", SeriesS),
            ("NVIDIA GeForce GTX 1070", 0x10de, 8_087, "1920x1080", Basic),
            ("AMD Radeon RX 9070 XT", 0x1002, 16_304, "3840x2160", SeriesX),
            ("Intel(R) UHD Graphics 770", 0x8086, 128, "1920x1080", Basic),
        ] {
            let s = start(gpu, vendor, vram, screen);
            assert_eq!(s.preset, preset, "{gpu} em {screen}: {}", s.why);
            assert!(s.why.contains(gpu) && s.why.contains("estimativa"), "{}", s.why);
        }
        let nothing = suits(&Machine::default());
        assert_eq!(nothing.preset, Basic);
        assert!(nothing.why.contains("não informou"), "nada inventado: {}", nothing.why);
    }

    #[test]
    fn a_smaller_texture_is_offered_to_small_cards_and_never_chosen_for_the_user() {
        let mut pc = Machine::sample();
        pc.hw.dedicated_mib = Some(8_000);
        let p = plan(Profile::Recommended, &LmbDoc::parse(CURRENT), &pc);
        assert_eq!(get(&p, "texture_detail").map(|p| (p.to.as_str(), p.selected)), Some(("1 level down", false)));
        assert!(get(&plan(Profile::Recommended, &LmbDoc::parse(CURRENT), &Machine::sample()), "texture_detail").is_none_or(|p| p.to == "full"));
    }

    #[test]
    fn shadows_are_left_as_they_are() {
        let doc = LmbDoc::parse("[graphics]\nlocal_shadow_quality = \"high\"\n[raw_block]\nrt_directional_shadows = \"high\"\nshadow_grass_shadows = \"high\"\n");
        let p = plan(Profile::Recommended, &doc, &Machine::sample());
        for key in ["local_shadow_quality", "rt_directional_shadows", "shadow_grass_shadows"] {
            assert!(get(&p, key).is_none(), "{key}");
        }
    }

    #[test]
    fn the_parallel_queue_is_turned_off_once() {
        let off = format!("{CURRENT}[raw_block]\nasync_compute_enabled = false\n");
        let p = plan(Profile::Recommended, &LmbDoc::parse(&off), &Machine::sample());
        assert_eq!(get(&p, "async_compute_enabled").map(|p| p.to.as_str()), None);
        let p = plan(Profile::Recommended, &LmbDoc::parse(CURRENT), &Machine::sample());
        assert_eq!(get(&p, "async_compute_enabled").map(|p| (p.to.as_str(), p.selected)), Some(("off", true)));
    }

    #[test]
    fn a_fixed_texture_budget_goes_back_to_automatic() {
        let fixed = CURRENT.replace("stream_budget = 0", "stream_budget = 3000");
        let p = plan(Profile::Recommended, &LmbDoc::parse(&fixed), &Machine::sample());
        assert_eq!(get(&p, "stream_budget").map(|p| (p.to.as_str(), p.selected)), Some(("0", true)));
        let mut small = Machine::sample();
        small.hw.dedicated_mib = Some(8_192);
        assert!(get(&plan(Profile::Recommended, &LmbDoc::parse(&fixed), &small), "stream_budget").is_none());
    }

    #[test]
    fn a_lower_scale_is_raised_but_a_higher_one_is_left_alone() {
        let low = CURRENT.replace("\"quality\"", "\"perf\"");
        let p = plan(Profile::Recommended, &LmbDoc::parse(&low), &Machine::sample());
        assert_eq!(get(&p, "upscaler_mode").unwrap().to, "quality");
        let native = CURRENT.replace("\"quality\"", "\"native\"");
        let p = plan(Profile::Recommended, &LmbDoc::parse(&native), &Machine::sample());
        assert!(get(&p, "upscaler_mode").is_none());
    }

    #[test]
    fn profiles_only_touch_quality_settings_and_respect_the_card() {
        let doc = LmbDoc::parse(CURRENT);
        for profile in Profile::all() {
            for pc in [Machine::sample(), Machine::default()] {
                for p in plan(profile, &doc, &pc).proposals {
                    let row = &ROWS[p.row];
                    assert!(row.quality() || row.key() == "resolution", "{}", row.key());
                    assert!(row.accepts(&p.to), "{} = {}", row.key(), p.to);
                }
            }
        }
        let mut amd = Machine::sample();
        amd.hw.vendor = Some(0x1002);
        amd.hw.gpu = Some("AMD Radeon RX 9070 XT".into());
        amd.hw.gpu_arch = Some("rdna4".into());
        let p = plan(Profile::Recommended, &doc, &amd);
        assert_eq!(get(&p, "upscaler").unwrap().to, "fsr");
        assert!(get(&p, "ray_reconstruction").is_none());
    }

    #[test]
    fn applying_a_profile_writes_exactly_the_selected_items_and_can_be_undone() {
        for profile in [Profile::Recommended, Profile::Preset(Preset::HighEnd), Profile::Preset(Preset::Basic)] {
            let (dir, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
            let path = dir.path().join("lmb.toml");
            let current = CURRENT.replace("vram_limit = \"off\"", "vram_limit = \"80\"");
            std::fs::write(&path, &current).unwrap();
            let mut s = Settings::load(dir.path()).unwrap();
            let proposals = plan(profile, s.doc(), &Machine::sample()).proposals;
            let chosen: Vec<_> = proposals.into_iter().filter(|p| p.selected).collect();
            assert!(!chosen.is_empty());
            for p in &chosen {
                assert!(s.set(p.row, &p.to));
            }
            if let Profile::Preset(p) = profile {
                s.name(p);
                assert_eq!(s.value(index("profile").unwrap()), p.id());
            }
            let named = usize::from(profile != Profile::Recommended);
            assert_eq!(s.changes().len(), chosen.len() + named, "{profile:?}");
            let permit = guard::permit_in(state.path(), dir.path(), true).unwrap();
            let id = s.save(&permit, profile.title()).unwrap().unwrap();
            let read = Settings::load(dir.path()).unwrap();
            for p in &chosen {
                assert_eq!(read.value(p.row), p.to, "{}", ROWS[p.row].key());
            }
            s.restore(&permit, &id).unwrap();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), current);
        }
    }
}
