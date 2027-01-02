//! Every setting the runtime knows, taken from the shared registry. Shinka adds no key of its own.
//! Value rules follow `larp-launcher/src/gui/rows.rs` (GPL-3.0, Larp More Better).
use super::text_pt;
use larp_settings::lmb_config::LmbConfig;
use larp_settings_core::{
    registry::{BlockKind, Kind, PresetScope, RAW_BLOCK_REGISTRY, REGISTRY, SearchHit, SettingId, Surface, Tab, When},
    toml::{LmbDoc, LmbValue, parse_tolerant_bool},
};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Section {
    Graphics,
    Display,
    Controls,
    Overlay,
    Experimental,
    Launch,
}

/// The categories inside the Gráficos page.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default)]
pub enum Topic {
    #[default]
    General,
    Nvidia,
    Rays,
    Light,
    Textures,
    Scenery,
    Advanced,
}

impl Topic {
    pub const ALL: [Self; 7] = [Self::General, Self::Nvidia, Self::Rays, Self::Light, Self::Textures, Self::Scenery, Self::Advanced];
    pub fn title(self) -> &'static str {
        match self {
            Self::General => "Geral",
            Self::Nvidia => "DLSS e NVIDIA",
            Self::Rays => "RT",
            Self::Light => "Luz e sombras",
            Self::Textures => "Texturas",
            Self::Scenery => "Cenário",
            Self::Advanced => "Avançado",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Self::General => "A predefinição e os efeitos de imagem.",
            Self::Nvidia => "O DLSS desenha o jogo menor e usa IA para completar a imagem, o que dá mais quadros. A geração de quadros cria quadros extras entre os reais: fica mais fluido, mas não mais rápido nos comandos. O Reflex diminui o atraso. Na dúvida, deixe em Padrão ou Automático.",
            Self::Rays => "Tudo o que usa ray tracing. Quanto mais opções ligadas, mais trabalho para a placa. Onde um nível tem defeito conhecido, a explicação avisa.",
            Self::Light => "Sombras, água e névoa. O que usa ray tracing está em RT.",
            Self::Textures => "Detalhe das superfícies e a memória da placa que elas usam.",
            Self::Scenery => "Até onde objetos e árvores aparecem com detalhe.",
            Self::Advanced => "Ajustes internos do jogo, um por um, separados por assunto. Eles refinam o que está nas outras categorias. Padrão deixa o jogo decidir.",
        }
    }
}

impl Section {
    pub const ALL: [Self; 6] = [
        Self::Graphics,
        Self::Display,
        Self::Controls,
        Self::Overlay,
        Self::Experimental,
        Self::Launch,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Graphics => "Gráficos",
            Self::Display => "Tela",
            Self::Controls => "Controles",
            Self::Overlay => "Painel no jogo",
            Self::Experimental => "Experimental",
            Self::Launch => "Inicialização",
        }
    }
    /// The page that holds these settings in the original launcher.
    pub fn original(self) -> &'static str {
        match self {
            Self::Graphics => "Graphics, Raw Engine Tweaks",
            Self::Display => "Display",
            Self::Controls => "Controls",
            Self::Overlay => "Painel no jogo",
            Self::Experimental => "Experimental",
            Self::Launch => "Launch",
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Self::Graphics => "Upscaling, ray tracing, texturas e efeitos.",
            Self::Display => "Resolução, ritmo de quadros e HDR.",
            Self::Controls => "Teclado, mouse, câmera e DualSense.",
            Self::Overlay => "Painel de desempenho, menu F10 e avisos dentro do jogo.",
            Self::Experimental => "Opções em teste. Ligue uma de cada vez; valem na próxima vez que o jogo abrir.",
            Self::Launch => "O que acontece antes de o jogo abrir.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Toggle,
    Choice,
    Slider { min: i64, max: i64, step: i64, unit: &'static str },
    Number { min: i64, max: i64, unit: &'static str },
    Monitor,
    Preset,
}

impl Control {
    pub fn name(self) -> String {
        match self {
            Self::Toggle => "Interruptor".into(),
            Self::Choice => "Lista de opções".into(),
            Self::Slider { .. } => "Controle deslizante".into(),
            Self::Number { .. } => "Campo numérico".into(),
            Self::Monitor => "Lista de monitores".into(),
            Self::Preset => "Lista de predefinições".into(),
        }
    }
}

pub struct Row {
    pub source: SearchHit,
    pub section: Section,
    /// Where it is in the Gráficos page.
    pub topic: Topic,
    pub group: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub control: Control,
    haystack: String,
}

pub static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    let mut rows: Vec<Row> = REGISTRY
        .iter()
        .map(SearchHit::Setting)
        .chain(RAW_BLOCK_REGISTRY.iter().map(SearchHit::RawBlock))
        .map(Row::new)
        .collect();
    // Keep each group together, in the order the groups first appear.
    let order: Vec<(Section, &str)> = rows.iter().fold(Vec::new(), |mut v, r| {
        if !v.contains(&(r.section, r.group)) {
            v.push((r.section, r.group));
        }
        v
    });
    rows.sort_by_key(|r| order.iter().position(|g| *g == (r.section, r.group)));
    rows
});

pub fn index(key: &str) -> Option<usize> {
    ROWS.iter().position(|r| r.key() == key)
}

pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

pub fn search(query: &str) -> Vec<usize> {
    let query = fold(query);
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(bool, usize)> = ROWS
        .iter()
        .enumerate()
        .filter(|(_, r)| !r.inert() && words.iter().all(|w| r.haystack.contains(w)))
        .map(|(i, r)| (!fold(r.label).contains(words[0]), i))
        .collect();
    hits.sort();
    hits.into_iter().map(|(_, i)| i).collect()
}

impl Row {
    fn new(source: SearchHit) -> Self {
        let key = source.key();
        let (section, control) = match source {
            SearchHit::Setting(def) => (
                match def.tab {
                    Tab::Graphics if def.id == SettingId::StreamBudget => Section::Launch,
                    Tab::Graphics => Section::Graphics,
                    Tab::DisplayHdr => Section::Display,
                    Tab::Controls => Section::Controls,
                    Tab::OverlayHud => Section::Overlay,
                    Tab::Experimental => Section::Experimental,
                    Tab::PreLaunch => Section::Launch,
                },
                match (def.id, def.kind) {
                    (SettingId::Monitor, _) => Control::Monitor,
                    (SettingId::GraphicsPreset, _) => Control::Preset,
                    (_, Kind::Bool) => Control::Toggle,
                    (_, Kind::IntRange { min, max, unit, .. }) if max > 1000 => {
                        Control::Number { min, max, unit }
                    }
                    (_, Kind::IntRange { min, max, step, unit }) => Control::Slider {
                        // 0 stands for the game's own field of view.
                        min: min - i64::from(def.id == SettingId::FirstPersonFov),
                        max,
                        step,
                        unit,
                    },
                    _ => Control::Choice,
                },
            ),
            SearchHit::RawBlock(_) => (Section::Graphics, Control::Choice),
        };
        let raw = matches!(source, SearchHit::RawBlock(_));
        let entry = if raw { text_pt::raw(key) } else { text_pt::entry(key) };
        let pick = |own: Option<&'static str>, part| {
            own.filter(|s| !s.is_empty()).or_else(|| text_pt::locale(key, part))
        };
        let label = pick(entry.map(|e| e.label), "label").unwrap_or(source.label());
        let about = pick(entry.map(|e| e.about), "about").unwrap_or("");
        let group = match entry {
            Some(e) => e.group,
            None => "Outros",
        };
        let own = text_pt::topic(group);
        let section = if own.is_some() { Section::Graphics } else { section };
        let topic = own.unwrap_or(if raw { Topic::Advanced } else { Topic::General });
        let haystack = fold(&format!("{label} {} {key} {about} {group}", source.label()));
        Self { source, section, topic, group, label, about, control, haystack }
    }

    pub fn key(&self) -> &'static str {
        self.source.key()
    }

    /// One of the engine's own parameters, without a name in the game's menus.
    pub fn raw(&self) -> bool {
        matches!(self.source, SearchHit::RawBlock(_))
    }

    /// Kept by the game but read by nothing, so it is never offered.
    pub fn inert(&self) -> bool {
        // Shinka looks for its own updates, in Instalação: the two inherited switches change nothing.
        if self.raw() { text_pt::inert(self.key()) } else { matches!(self.location(), ("updates", _)) }
    }

    pub fn location(&self) -> (&'static str, &'static str) {
        match self.source {
            SearchHit::Setting(def) => (def.section, def.key),
            SearchHit::RawBlock(raw) => ("raw_block", raw.key),
        }
    }

    pub fn default(&self) -> &'static str {
        match self.source {
            SearchHit::Setting(def) => def.default,
            SearchHit::RawBlock(_) => "default",
        }
    }

    /// Whether graphics presets own this setting.
    pub fn quality(&self) -> bool {
        match self.source {
            SearchHit::Setting(def) => def.preset_scope == PresetScope::Quality,
            SearchHit::RawBlock(_) => true,
        }
    }

    /// An open game can take it, at once or when it redraws the image.
    pub fn live(&self) -> bool {
        match self.source {
            SearchHit::Setting(def) => def.when != When::Restart && def.surface != Surface::LauncherOnly,
            SearchHit::RawBlock(raw) => raw.when != When::Restart,
        }
    }

    pub fn applies(&self) -> &'static str {
        let (when, launcher) = match self.source {
            SearchHit::Setting(def) => (def.when, def.surface == Surface::LauncherOnly),
            SearchHit::RawBlock(raw) => (raw.when, false),
        };
        match when {
            When::Live if launcher => "Usado pelo launcher.",
            When::Live => "Muda na hora, mesmo com o jogo aberto.",
            When::FrameReset => "Com o jogo aberto, a imagem pisca e muda.",
            When::Restart => "Vale no próximo início do jogo.",
        }
    }

    pub fn limits(&self) -> String {
        match self.source {
            SearchHit::Setting(def) => match def.kind {
                Kind::Bool => "on, off".into(),
                Kind::Enum(values) => values.iter().map(|c| c.text).collect::<Vec<_>>().join(", "),
                Kind::IntRange { min, max, step, unit } => {
                    format!("{min} a {max}{}{unit}, passo {step}", if unit.is_empty() { "" } else { " " })
                }
                Kind::FloatStep { values } => {
                    values.iter().map(f64::to_string).collect::<Vec<_>>().join(", ")
                }
                Kind::Text => "texto (primary, 1 a 9 ou \\\\.\\DISPLAYn)".into(),
            },
            SearchHit::RawBlock(raw) => std::iter::once("default")
                .chain(raw.choices.iter().map(|c| c.text))
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    pub fn value(&self, doc: &LmbDoc) -> String {
        let (section, key) = self.location();
        let Some(value) = doc.get(section, key) else {
            return self.default().into();
        };
        let raw_switch = matches!(self.source, SearchHit::RawBlock(def) if def.kind == BlockKind::Bool);
        if self.control == Control::Toggle || (raw_switch && value.as_bool().is_some()) {
            let on = value.as_bool().unwrap_or(self.default() == "on");
            return if on { "on" } else { "off" }.into();
        }
        if let LmbValue::Array(items) = value {
            return items.iter().filter_map(LmbValue::as_str).collect::<Vec<_>>().join(", ");
        }
        let text = value.scalar_text().unwrap_or_else(|| self.default().into());
        // 1 and 1.0 are the same choice: use the registry's spelling.
        let number = text.parse::<f64>().ok();
        self.choices()
            .into_iter()
            .find(|c| c.eq_ignore_ascii_case(&text) || (number.is_some() && c.parse::<f64>().ok() == number))
            .unwrap_or(text)
    }

    pub fn accepts(&self, raw: &str) -> bool {
        match self.source {
            SearchHit::Setting(def) => def.accepts(raw),
            SearchHit::RawBlock(def) => raw == "default" || def.accepts(raw),
        }
    }

    /// Changes only this key (and the bindings, for a controls preset). Rejects unknown values.
    pub fn set(&self, cfg: &mut LmbConfig, raw: &str) -> bool {
        if !self.accepts(raw) {
            return false;
        }
        if matches!(self.source, SearchHit::Setting(def) if def.id == SettingId::ControlPreset)
            && raw != "custom"
        {
            cfg.apply_controls_preset(raw);
        }
        let (section, key) = self.location();
        cfg.edit_document(|doc| {
            let value: LmbValue = match self.source {
                SearchHit::RawBlock(_) if raw == "default" => {
                    doc.remove(section, key);
                    return;
                }
                SearchHit::RawBlock(def) if def.kind == BlockKind::Bool => {
                    LmbValue::Bool(parse_tolerant_bool(raw).unwrap_or_default())
                }
                _ => raw.into(),
            };
            doc.set(section, key, value);
        });
        true
    }

    pub fn choices(&self) -> Vec<String> {
        match self.source {
            // Shinka's own list, best image first. "Personalizado" is a state, not a choice.
            SearchHit::Setting(def) if def.id == SettingId::GraphicsPreset => {
                super::presets::Preset::ALL.iter().map(|p| p.id().into()).collect()
            }
            SearchHit::Setting(def) => match def.kind {
                Kind::Enum(values) => values.iter().map(|c| c.text.into()).collect(),
                Kind::FloatStep { values } => values.iter().map(f64::to_string).collect(),
                Kind::Bool => vec!["off".into(), "on".into()],
                _ => vec![],
            },
            SearchHit::RawBlock(raw) => std::iter::once("default".into())
                .chain(raw.choices.iter().map(|c| c.text.into()))
                .collect(),
        }
    }

    pub fn show(&self, raw: &str) -> String {
        let key = self.key();
        if let Control::Slider { unit, .. } | Control::Number { unit, .. } = self.control {
            return match (key, raw, unit) {
                ("first_person_fov", "0", _) => "Padrão do jogo".into(),
                ("frame_rate", "0", _) => "Sem limite".into(),
                ("hdr_peak_nits", "0", _) => "Do monitor".into(),
                ("card_budget" | "stream_budget", "0", _) => "Automático".into(),
                (_, _, "") => raw.into(),
                (_, _, "%" | "°") => format!("{raw}{unit}"),
                (_, _, "refreshes") => format!("{raw} ciclos"),
                _ => format!("{raw} {unit}"),
            };
        }
        let known = match (key, raw) {
            ("profile", _) => return super::presets::label(raw).into(),
            ("monitor", "primary") => "Principal",
            ("monitor", _) => return format!("Monitor {raw}"),
            ("resolution", "match_monitor") => "Igual ao monitor",
            ("resolution" | "sun_shadow_sharpness", _) => {
                return if key == "resolution" { raw.replace('x', " × ") } else { format!("{raw}%") };
            }
            ("fg_multiplier", _) if raw.ends_with('x') => return raw.replace('x', "×"),
            ("vram_limit", _) if raw != "off" => return format!("{raw}%"),
            ("hdr_brightness" | "motion_blur_scale" | "view_distance", _) => {
                return format!("{}×", raw.replace('.', ","));
            }
            (_, "ultra+") => "Ultra+",
            ("water_reflection_res_x" | "water_reflection_res_y", _) if raw != "default" => return format!("{raw} pixels"),
            _ if self.raw() && (key.starts_with("tex_lod_scale") || key == "grass_lod") && raw != "default" => {
                return format!("{}×", raw.replace('.', ","));
            }
            ("hdr_tonemap", "vanilla") => "Do jogo",
            ("movies", "all") => "Ligado",
            ("console", "series-x") => "Series X",
            ("console", "series-s") => "Series S",
            ("texture_detail", "full") => "Completo",
            (_, "on") => "Ligado",
            (_, "off") => "Desligado",
            (_, "default") => "Padrão",
            (_, "auto") => "Automático",
            (_, "auto_vrr") => "VRR automático",
            (_, "manual") => "Manual",
            (_, "native") => "Nativo",
            (_, "ultra-quality") => "Ultra qualidade",
            (_, "quality") => "Qualidade",
            (_, "balanced") => "Equilibrado",
            (_, "perf") => "Desempenho",
            (_, "ultra-perf") => "Ultra desempenho",
            (_, "projection") => "Projeção",
            (_, "real") => "Real",
            (_, "low") => "Baixo",
            (_, "medium") => "Médio",
            (_, "high") => "Alto",
            (_, "ultra") => "Ultra",
            (_, "max") => "Máximo",
            (_, "full") => "Completo",
            (_, "smart") => "Inteligente",
            (_, "essential") => "Essencial",
            (_, "fast") => "Rápido",
            (_, "lite") => "Lite",
            (_, "crisp") => "Nítido",
            (_, "raw") => "Reflexos puros",
            (_, "1 level down") => "1 nível abaixo",
            (_, "2 levels down") => "2 níveis abaixo",
            (_, "borderless") => "Sem bordas",
            (_, "fullscreen") => "Tela cheia",
            (_, "windowed") => "Janela",
            (_, "keys") => "Teclado",
            (_, "classic") => "Clássico",
            (_, "modern") => "Moderno",
            (_, "custom") => "Personalizado",
            (_, "mini") => "Mínimo",
            (_, "stable") => "Estável",
            (_, "experimental") => "Experimental",
            (_, "top-left") => "Superior esquerdo",
            (_, "top-center") => "Superior central",
            (_, "top-right") => "Superior direito",
            (_, "bottom-left") => "Inferior esquerdo",
            (_, "bottom-right") => "Inferior direito",
            (_, "square_dpad_down") => "Quadrado + seta para baixo",
            (_, "stick_clicks") => "Clique nos analógicos",
            (_, "steam_grip") => "Alças do Steam",
            (_, "reflex") => "Reflex",
            (_, "reflex_boost") => "Reflex + Boost",
            (_, "frame_warp") => "Frame Warp (teste)",
            (_, "dlss_streamline") => "DLSS (Streamline)",
            (_, "dlss_ngx") => "DLSS (NGX)",
            (_, "dittosr") => "DittoSR",
            (_, "xess") => "XeSS",
            (_, "renodrt") => "RenoDRT",
            (_, "renodx") => "RenoDX",
            (_, "psychov") => "PsychoV",
            (_, "xbox") => "Xbox",
            (_, "playstation") => "PlayStation",
            (_, "steam") => "Steam",
            (_, "vodka") => "Vodka",
            (_, "dice") => "DICE",
            (_, "reinhard") => "Reinhard",
            (_, "off_") => "Desligado",
            _ if raw.parse::<f64>().is_ok() => return raw.replace('.', ","),
            _ => {
                return if raw.len() <= 5 && raw.chars().all(|c| c.is_ascii_alphanumeric()) {
                    raw.to_ascii_uppercase()
                } else {
                    raw.replace('_', " ")
                };
            }
        };
        known.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_registry_entry_has_one_row_with_portuguese_text() {
        assert_eq!(ROWS.len(), REGISTRY.len() + RAW_BLOCK_REGISTRY.len());
        let mut seen = std::collections::BTreeSet::new();
        for row in ROWS.iter() {
            assert!(seen.insert(row.location()), "duplicate {:?}", row.location());
            assert!(!row.about.is_empty(), "no explanation: {}", row.key());
            assert!(row.group != "Outros", "no group: {}", row.key());
            assert!(row.section != Section::Graphics || row.raw() || text_pt::topic(row.group).is_some(), "no category: {}", row.key());
        }
        // No two options on the same page and group may read the same.
        let mut names = std::collections::BTreeSet::new();
        let mut texts = std::collections::BTreeSet::new();
        for row in ROWS.iter().filter(|r| !r.inert()) {
            assert!(names.insert((row.section.title(), row.group, row.label)), "repeated name: {}", row.label);
            assert!(texts.insert(row.about), "repeated explanation: {}", row.key());
        }
        assert_eq!(text_pt::RAW.len(), RAW_BLOCK_REGISTRY.len());
        assert_eq!(ROWS.iter().filter(|r| r.inert()).count(), 6);
        for entry in text_pt::RAW {
            assert!(index(entry.key).is_some(), "text for an unknown key: {}", entry.key);
            assert_eq!(entry.label.is_empty(), text_pt::inert(entry.key), "{}", entry.key);
        }
        for entry in text_pt::ENTRIES {
            assert!(index(entry.key).is_some(), "text for an unknown key: {}", entry.key);
        }
    }

    #[test]
    fn every_choice_is_accepted_and_survives_a_round_trip() {
        for row in ROWS.iter() {
            for raw in row.choices() {
                let mut cfg = LmbConfig::default();
                assert!(row.set(&mut cfg, &raw), "{} = {raw}", row.key());
                let back = row.value(&LmbDoc::parse(&cfg.document().to_toml()));
                let same = back == raw
                    || back.parse::<f64>().ok().is_some_and(|b| raw.parse() == Ok(b));
                assert!(same, "{}: {raw} came back as {back}", row.key());
                assert!(!row.show(&raw).is_empty());
            }
            assert!(!row.set(&mut LmbConfig::default(), "valor-inexistente") || row.key() == "monitor");
        }
    }

    #[test]
    fn everything_from_nvidia_is_in_one_place_and_explained() {
        for row in ROWS.iter().filter(|r| !r.raw()) {
            let name = row.source.label().to_lowercase();
            let theirs = ["dlss", "reconstruction", "frame generation", "sm86", "mfg", "latency"].iter().any(|w| name.contains(w));
            // Ray Reconstruction only cleans ray tracing, so it is beside it.
            let place = if name.contains("reconstruction") { Topic::Rays } else { Topic::Nvidia };
            assert!(!theirs || (row.section, row.topic) == (Section::Graphics, place), "{}", row.key());
        }
        for key in ["upscaler", "upscaler_mode", "rr_mode", "dlss_preset", "fg_backend", "fg_multiplier", "latency_mode", "rt_ultra"] {
            for raw in ROWS[index(key).unwrap()].choices() {
                assert!(text_pt::choice(key, &raw).is_some(), "{key} = {raw}");
            }
        }
    }

    #[test]
    fn everything_with_ray_tracing_is_in_its_own_place() {
        for row in ROWS.iter().filter(|r| !r.inert()) {
            let name = row.source.label().to_lowercase();
            let rays = row.key().starts_with("rt_") || ["ray-traced", "ray traced", "ray reconstruction", "path tracing", "bvh"].iter().any(|w| name.contains(w));
            assert!(!rays || (row.section, row.topic) == (Section::Graphics, Topic::Rays), "{}", row.key());
        }
        for key in ["reflection_quality", "global_illumination_quality", "ambient_lighting_quality", "bvh_quality"] {
            assert_eq!(ROWS[index(key).unwrap()].topic, Topic::Rays, "{key}");
        }
    }

    #[test]
    fn search_ignores_accents_and_finds_original_names() {
        let keys = |q| search(q).into_iter().map(|i| ROWS[i].key()).collect::<Vec<_>>();
        assert!(keys("memoria de video").contains(&"vram_limit"));
        assert!(keys("frame generation").contains(&"fg_backend"));
        assert!(keys("fg_multiplier").contains(&"fg_multiplier"));
        assert!(keys("   ").is_empty());
    }
}
