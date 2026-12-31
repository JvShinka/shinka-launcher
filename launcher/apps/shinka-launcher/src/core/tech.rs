//! What each graphics technology is really doing, one by one, from evidence: the code, the files, the
//! card, and what the game wrote in its own log. A file in the folder never counts as working.
use super::components::{FileState, Seen};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    NotIntegrated,
    InCode,
    FileMissing,
    PresentUnchecked,
    FileChecked,
    Loaded,
    DeviceRefused,
    DriverTooOld,
    Available,
    Enabled,
    Running,
    Failed,
    NotApplicable,
}

impl Status {
    pub fn title(self) -> &'static str {
        match self {
            Self::NotIntegrated => "Não integrado",
            Self::InCode => "Integrado no código",
            Self::FileMissing => "Arquivo ausente",
            Self::PresentUnchecked => "Presente, não validado",
            Self::FileChecked => "Arquivo validado",
            Self::Loaded => "Carregado pelo jogo",
            Self::DeviceRefused => "Recusado para esta placa",
            Self::DriverTooOld => "Driver insuficiente",
            Self::Available => "Disponível",
            Self::Enabled => "Ligado, sem confirmação",
            Self::Running => "Funcionou na última partida",
            Self::Failed => "Falhou",
            Self::NotApplicable => "Não se aplica",
        }
    }
}

/// How the frame generator of one maker behaved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Generation {
    pub readings: u32,
    pub working: u32,
    pub most: u32,
    pub last_state: String,
}

/// What the last session says about itself.
#[derive(Clone, Debug, Default)]
pub struct Session {
    pub found: bool,
    pub adapter: Option<String>,
    /// Name to whether it is supported, and the reason or requirement.
    pub supported: BTreeMap<String, (bool, String)>,
    pub loaded: BTreeMap<String, String>,
    pub upscalers: BTreeSet<String>,
    pub refusals: Vec<String>,
    pub generation: BTreeMap<String, Generation>,
    pub reflex: Option<bool>,
    pub xell: bool,
    pub storage_reads: u64,
}

fn after<'a>(line: &'a str, mark: &str) -> Option<&'a str> {
    line.split_once(mark).map(|(_, rest)| rest)
}
/// The value of `key=value` or `key="a value"`.
pub fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.match_indices(key).map(|(i, _)| (i, &line[i + key.len()..])).find(|(i, r)| {
        r.starts_with('=') && !line[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_')
    })?;
    let v = &rest.1[1..];
    Some(match v.strip_prefix('"') {
        Some(q) => q.split('"').next()?,
        None => v.split([' ', ',', '}']).next()?,
    })
}

impl Session {
    pub fn line(&mut self, line: &str) {
        if line.contains("host device: selected") {
            self.adapter = after(line, " adapter=").map(|a| a.split(" vendor=").next().unwrap_or(a).trim_matches('"').to_owned());
        } else if let Some(rest) = after(line, "Streamline: ") {
            if let Some((name, _)) = rest.split_once(" is supported on this GPU") {
                self.supported.insert(name.into(), (true, field(line, "requirements").unwrap_or_default().replace("(needs ", "(mínimo ").replace("OS ", "Windows ").replace("hardware GPU scheduling", "agendamento da GPU por hardware")));
            } else if let Some((name, why)) = rest.split_once(" is not supported here: ") {
                self.supported.insert(name.into(), (false, why.trim().into()));
            } else if let Some((name, _)) = rest.split_once(" loaded streamline=") {
                let v = |k| field(line, k).filter(|v| *v != "0.0.0");
                self.loaded.insert(name.into(), v("ngx").or(v("streamline")).unwrap_or_default().into());
            }
        } else if line.contains("upscaler: made for the title") {
            if let Some(name) = field(line, "upscaler") {
                self.upscalers.insert(name.into());
            }
        } else if line.contains("fg_state backend=") {
            let g = self.generation.entry(field(line, "backend").unwrap_or_default().into()).or_default();
            g.readings += 1;
            g.last_state = field(line, "status").unwrap_or_default().into();
            let many = field(line, "eff_mult").and_then(|v| v.parse().ok()).unwrap_or(1);
            let shown: f32 = field(line, "presented_per_real").and_then(|v| v.parse().ok()).unwrap_or(1.0);
            // The number of frames the card really showed, not the one that was asked.
            if g.last_state == "ok" && many > 1 && shown > 1.05 {
                g.working += 1;
                g.most = g.most.max(shown.round() as u32);
            }
        } else if line.contains("Reflex: low latency mode on") {
            self.reflex = Some(true);
        } else if line.contains("Reflex: low latency mode off") || line.contains("Reflex: not available") {
            self.reflex = Some(false);
        } else if line.contains("XeSS frame generation: generating") {
            let g = self.generation.entry("xess".into()).or_default();
            (g.readings, g.working, g.most, g.last_state) = (g.readings + 1, g.working + 1, g.most.max(2), "ok".into());
            self.xell = true;
        } else if line.contains("pc_dstorage: gpu_tex_hits=") {
            self.storage_reads = field(line, "mem_hits").and_then(|v| v.parse().ok()).unwrap_or(0);
        } else if (line.contains("refused") || line.contains("could not be loaded") || line.contains("not loaded")) && ["upscaler", "XeSS", "FidelityFX", "frame generation"].iter().any(|w| line.contains(w)) && self.refusals.len() < 8 {
            self.refusals.push(line.splitn(4, ' ').last().unwrap_or(line).trim().chars().take(220).collect());
        }
    }
}

/// What the user asked for, in the words of `lmb.toml`.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub upscaler: String,
    pub mode: String,
    pub reconstruction: bool,
    pub backend: String,
    pub multiplier: String,
    pub latency: String,
}

#[derive(Clone, Debug, Default)]
pub struct Card {
    pub name: String,
    pub vendor: String,
    pub arch: String,
    pub shader_model: u32,
}

#[derive(Clone, Debug)]
pub struct Tech {
    pub name: &'static str,
    pub vendor: &'static str,
    pub status: Status,
    /// The files, in a few words.
    pub files: String,
    pub reported: String,
    pub why: String,
}

struct Rule {
    name: &'static str,
    vendor: &'static str,
    /// The only maker whose cards run it. Empty for any card.
    only: &'static str,
    integrated: bool,
    component: &'static str,
    /// Its name in the game's log.
    logged: &'static str,
}

const fn rule(name: &'static str, vendor: &'static str, only: &'static str, component: &'static str, logged: &'static str) -> Rule {
    Rule { name, vendor, only, integrated: true, component, logged }
}

const RULES: [Rule; 16] = [
    rule("DLSS Super Resolution", "NVIDIA", "nvidia", "nvidia", "DLSS Super Resolution"),
    rule("DLAA", "NVIDIA", "nvidia", "nvidia", "DLSS Super Resolution"),
    rule("DLSS Ray Reconstruction", "NVIDIA", "nvidia", "nvidia", "DLSS Ray Reconstruction"),
    rule("DLSS Frame Generation", "NVIDIA", "nvidia", "nvidia", "DLSS Frame Generation"),
    rule("DLSS Multi Frame Generation", "NVIDIA", "nvidia", "nvidia", "DLSS Frame Generation"),
    rule("Reflex", "NVIDIA", "nvidia", "nvidia", "Reflex"),
    rule("Streamline", "NVIDIA", "nvidia", "nvidia", ""),
    rule("FSR", "AMD", "", "fsr", ""),
    rule("FSR Frame Generation", "AMD", "", "fsr", ""),
    Rule { integrated: false, ..rule("FSR Redstone: regeneração de raios e cache de radiância", "AMD", "amd", "", "") },
    Rule { integrated: false, ..rule("Anti-Lag 2", "AMD", "amd", "", "") },
    rule("XeSS", "Intel", "", "xess", ""),
    rule("XeSS Frame Generation", "Intel", "", "xess", ""),
    rule("XeLL", "Intel", "", "xess", ""),
    rule("DirectStorage", "Microsoft", "", "directstorage", ""),
    rule("DittoSR", "Código aberto", "", "", ""),
];

pub fn matrix(card: Option<&Card>, files: &[Seen], asked: &Asked, seen: &Session) -> Vec<Tech> {
    RULES.iter().map(|r| judge(r, card, files, asked, seen)).collect()
}

fn judge(r: &Rule, card: Option<&Card>, files: &[Seen], asked: &Asked, seen: &Session) -> Tech {
    use Status::*;
    let file = files.iter().find(|f| f.id == r.component).map(Seen::state);
    let files_text = match (&file, r.component) {
        (_, "") => "Não usa arquivo próprio".to_owned(),
        (None, _) => "Não conferidos".into(),
        (Some(FileState::Absent), _) => "Faltam arquivos".into(),
        (Some(FileState::Intact), _) => "Originais do fabricante".into(),
        (Some(FileState::Other), _) => "Outra versão, com assinatura válida".into(),
        (Some(FileState::Altered(why)), _) => format!("Alterados: {why}"),
    };
    let report = seen.supported.get(r.logged);
    let reported = match (report, seen.loaded.get(r.logged)) {
        (Some((true, need)), Some(v)) if !v.is_empty() => format!("Compatível e carregado, versão {v}. {need}"),
        (Some((true, need)), _) => format!("Compatível. {need}"),
        (Some((false, why)), _) => format!("Recusado: {why}"),
        _ if !seen.found => "Nenhuma partida registrada".into(),
        _ => String::new(),
    };
    let out = |status, why: String| Tech { name: r.name, vendor: r.vendor, status, files: files_text.clone(), reported: reported.clone(), why };
    if !r.integrated {
        return out(NotIntegrated, "O motor não tem esta tecnologia. Colocar uma DLL na pasta não a acrescenta.".into());
    }
    if let Some(c) = card.filter(|c| !r.only.is_empty() && c.vendor != r.only) {
        return out(NotApplicable, format!("Só funciona em placas {}. A sua é {}.", r.vendor, c.name));
    }
    match &file {
        Some(FileState::Absent) => return out(FileMissing, if r.component == super::nvidia::ID { "Não vem no Shinka: baixe da NVIDIA pela aba Componentes." } else { "Veja a aba Componentes para trazer os arquivos oficiais." }.into()),
        Some(FileState::Altered(why)) => return out(Failed, format!("O arquivo não é o do fabricante: {why}.")),
        _ => {}
    }
    if let Some((false, why)) = report {
        let old = why.to_ascii_lowercase().contains("driver");
        return out(if old { DriverTooOld } else { DeviceRefused }, format!("Resposta da biblioteca da NVIDIA: {why}"));
    }
    if r.name.contains("Multi Frame") && card.is_some_and(|c| c.arch != "blackwell") {
        return out(DeviceRefused, "Mais de um quadro gerado por quadro real pede uma GeForce RTX 50.".into());
    }

    let native = asked.mode == "native";
    let dlss = asked.upscaler == "dlss";
    let nv_generation = seen.generation.get("streamline").or_else(|| seen.generation.get("ngx"));
    let multiple = asked.multiplier.trim_end_matches('x').parse::<u32>().unwrap_or(0);
    let nv_asked = matches!(asked.backend.as_str(), "auto" | "dlss_streamline" | "dlss_ngx") && multiple > 1;
    let generated = |g: Option<&Generation>, least: u32| g.is_some_and(|g| g.working > 0 && g.most >= least);
    let (on, ran, note): (bool, bool, String) = match r.name {
        "DLSS Super Resolution" => (dlss && !asked.reconstruction && !native, seen.upscalers.contains("DLSS"), if dlss && asked.reconstruction { "O Ray Reconstruction está ligado e faz este trabalho no lugar dele.".into() } else { String::new() }),
        "DLAA" => (dlss && native, false, "É o DLSS na resolução nativa, sem aumento de escala.".into()),
        "DLSS Ray Reconstruction" => (dlss && asked.reconstruction, seen.upscalers.contains("DLSS Ray Reconstruction"), String::new()),
        "DLSS Frame Generation" => (nv_asked && multiple == 2, generated(nv_generation, 2), generation_note(nv_generation)),
        "DLSS Multi Frame Generation" => (nv_asked && multiple > 2, generated(nv_generation, 3), generation_note(nv_generation.filter(|g| g.most > 2))),
        "Reflex" => (asked.latency.starts_with("reflex"), seen.reflex == Some(true), String::new()),
        "Streamline" => (dlss || nv_asked, !seen.loaded.is_empty(), "É a camada que carrega o DLSS, a geração de quadros e o Reflex.".into()),
        "FSR" => (asked.upscaler == "fsr", seen.upscalers.contains("FSR"), "Funciona em qualquer placa. A versão por IA depende do que a biblioteca da AMD oferecer para ela.".into()),
        "FSR Frame Generation" => (asked.backend == "fsr" && multiple > 1, generated(seen.generation.get("fsr"), 2), String::new()),
        "XeSS" => (asked.upscaler == "xess", seen.upscalers.contains("XeSS"), "Funciona em qualquer placa com Shader Model 6.4. Nas Intel Arc usa o hardware próprio.".into()),
        "XeSS Frame Generation" => (asked.backend == "xess" && multiple > 1, generated(seen.generation.get("xess"), 2), String::new()),
        "XeLL" => (asked.backend == "xess" && multiple > 1, seen.xell, "Entra junto com a geração de quadros da Intel.".into()),
        "DirectStorage" => (true, seen.storage_reads > 0, if seen.storage_reads > 0 { format!("{} leituras do disco passaram por ele na última partida.", seen.storage_reads) } else { "Lê as texturas do disco.".into() }),
        "DittoSR" => (asked.upscaler == "dittosr", seen.upscalers.contains("DittoSR"), "Aumento de escala do próprio projeto, sem biblioteca externa.".into()),
        _ => (false, false, String::new()),
    };
    if r.vendor == "Intel" && card.is_some_and(|c| c.shader_model > 0 && c.shader_model < 0x64) {
        return out(DeviceRefused, "A placa não tem Shader Model 6.4.".into());
    }
    let refused = |word: &str| seen.refusals.iter().find(|l| l.contains(word)).cloned();
    let status = if ran {
        Running
    } else if on && seen.found && let Some(line) = refused(r.vendor).or_else(|| refused(r.name)) {
        return out(Failed, line);
    } else if on {
        Enabled
    } else if matches!(report, Some((true, _))) {
        Available
    } else if seen.loaded.contains_key(r.logged) {
        Loaded
    } else {
        match file {
            Some(FileState::Intact) => FileChecked,
            Some(FileState::Other) => PresentUnchecked,
            _ => InCode,
        }
    };
    let why = if note.is_empty() {
        match status {
            Running => "Confirmado pelo registro da última partida.",
            Enabled => "Está ligado nas configurações. Ainda falta uma partida que confirme.",
            Available => "A placa aceita. Está desligado nas suas configurações.",
            FileChecked => "Os arquivos são os do fabricante. Só uma partida com ele ligado confirma o resto.",
            _ => "",
        }
        .into()
    } else {
        note
    };
    out(status, why)
}

fn generation_note(g: Option<&Generation>) -> String {
    match g {
        Some(g) if g.working > 0 => format!("Gerou quadros em {} de {} leituras, até {} mostrados por quadro real.", g.working, g.readings, g.most),
        Some(g) => format!("Não gerou quadros em nenhuma das {} leituras. Último estado: {}.", g.readings, g.last_state),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::components::CATALOG;

    fn card(name: &str, vendor: &str, arch: &str, sm: u32) -> Card {
        Card { name: name.into(), vendor: vendor.into(), arch: arch.into(), shader_model: sm }
    }
    fn files(state: FileState) -> Vec<Seen> {
        CATALOG.components.iter().map(|c| Seen { id: &c.id, files: vec![state.clone()] }).collect()
    }
    fn session(lines: &[&str]) -> Session {
        let mut s = Session { found: true, ..Default::default() };
        lines.iter().for_each(|l| s.line(l));
        s
    }
    fn status(list: &[Tech], name: &str) -> Status {
        list.iter().find(|t| t.name == name).unwrap().status
    }
    /// Lines the engine really writes, from a match on an RTX 5070.
    const REAL: [&str; 9] = [
        r#"T  INFO larp_gpu::host: host device: selected high-performance adapter adapter=NVIDIA GeForce RTX 5070 vendor=0x10de vram_mb=11943"#,
        r#"T  INFO larp_gpu::slfg: Streamline: DLSS Super Resolution is supported on this GPU requirements="OS 10.0.26300 (needs 10.0.0), driver 621.47.0 (needs 512.15.0)""#,
        r#"T  INFO larp_gpu::slfg: Streamline: DLSS Ray Reconstruction is supported on this GPU requirements="driver""#,
        r#"T  INFO larp_gpu::slfg: Streamline: DLSS Frame Generation is supported on this GPU requirements="hardware GPU scheduling""#,
        r#"T  INFO larp_gpu::slfg: Streamline: DLSS Ray Reconstruction loaded streamline=2.14.16 ngx=310.9.16"#,
        r#"T  INFO larp_gpu::upscaler: upscaler: made for the title's frame reset upscaler="DLSS Ray Reconstruction" config=ObjectConfig { max_render: [1712, 960] }"#,
        r#"T  INFO larp_gpu::reflex: Reflex: low latency mode on; the update thread sleeps boost=true"#,
        r#"T  INFO larp_gpu::slfg: fg_state backend=streamline req_mult=2 eff_mult=2 presented_per_real=2.00 status=ok vram_est_mib=84"#,
        r#"T  INFO larp_gpu::pc_dstorage: pc_dstorage: gpu_tex_hits=0 gpu_tex_bytes=0 mem_hits=144858 mem_bytes=1"#,
    ];
    fn asked() -> Asked {
        Asked { upscaler: "dlss".into(), mode: "ultra-quality".into(), reconstruction: true, backend: "auto".into(), multiplier: "2x".into(), latency: "reflex_boost".into() }
    }

    #[test]
    fn a_real_match_proves_each_technology_apart() {
        let s = session(&REAL);
        assert_eq!(s.adapter.as_deref(), Some("NVIDIA GeForce RTX 5070"));
        let list = matrix(Some(&card("RTX 5070", "nvidia", "blackwell", 0x69)), &files(FileState::Intact), &asked(), &s);
        for (name, want) in [
            ("DLSS Ray Reconstruction", Status::Running),
            ("DLSS Super Resolution", Status::Available),
            ("DLSS Frame Generation", Status::Running),
            ("DLSS Multi Frame Generation", Status::Available),
            ("Reflex", Status::Running),
            ("DirectStorage", Status::Running),
            ("FSR", Status::FileChecked),
            ("XeSS", Status::FileChecked),
            ("Anti-Lag 2", Status::NotIntegrated),
            ("DittoSR", Status::InCode),
        ] {
            assert_eq!(status(&list, name), want, "{name}");
        }
    }

    #[test]
    fn asking_is_not_running_and_a_file_is_not_a_promise() {
        let gpu = card("RTX 5070", "nvidia", "blackwell", 0x69);
        let list = matrix(Some(&gpu), &files(FileState::Intact), &asked(), &Session::default());
        assert_eq!(status(&list, "DLSS Ray Reconstruction"), Status::Enabled);
        // The generator was asked for two and the card showed one.
        let idle = session(&["T INFO x: fg_state backend=streamline req_mult=2 eff_mult=1 presented_per_real=1.00 status=paused_no_inputs"]);
        let list = matrix(Some(&gpu), &files(FileState::Intact), &asked(), &idle);
        assert_eq!(status(&list, "DLSS Frame Generation"), Status::Enabled);
        for (state, want) in [(FileState::Absent, Status::FileMissing), (FileState::Altered("x".into()), Status::Failed)] {
            assert_eq!(status(&matrix(Some(&gpu), &files(state), &asked(), &Session::default()), "FSR"), want);
        }
    }

    #[test]
    fn other_cards_get_their_own_answers() {
        let none = Session::default();
        for (vendor, name) in [("amd", "Radeon RX 9070 XT"), ("intel", "Arc B580")] {
            let list = matrix(Some(&card(name, vendor, "", 0x66)), &files(FileState::Intact), &Asked::default(), &none);
            for nv in ["DLSS Super Resolution", "DLSS Ray Reconstruction", "Reflex", "Streamline"] {
                assert_eq!(status(&list, nv), Status::NotApplicable, "{name} {nv}");
            }
            assert_eq!(status(&list, "FSR"), Status::FileChecked);
            assert_eq!(status(&list, "XeSS"), Status::FileChecked);
        }
        // An older RTX: everything but more than one generated frame.
        let list = matrix(Some(&card("RTX 4070", "nvidia", "ada", 0x67)), &files(FileState::Intact), &Asked::default(), &none);
        assert_eq!(status(&list, "DLSS Multi Frame Generation"), Status::DeviceRefused);
        assert_eq!(status(&list, "DLSS Super Resolution"), Status::FileChecked);
        let refused = session(&[
            "T WARN larp_gpu::slfg: Streamline: DLSS Frame Generation is not supported here: eErrorAdapterNotSupported (5)",
            "T WARN larp_gpu::slfg: Streamline: DLSS Super Resolution is not supported here: eErrorDriverOutOfDate (3)",
        ]);
        let list = matrix(Some(&card("RTX 2060", "nvidia", "turing", 0x66)), &files(FileState::Intact), &Asked::default(), &refused);
        assert_eq!(status(&list, "DLSS Frame Generation"), Status::DeviceRefused);
        assert_eq!(status(&list, "DLSS Super Resolution"), Status::DriverTooOld);
        assert_eq!(status(&list, "DLAA"), Status::DriverTooOld);
        let list = matrix(Some(&card("Placa antiga", "intel", "", 0x60)), &files(FileState::Intact), &Asked::default(), &none);
        assert_eq!(status(&list, "XeSS"), Status::DeviceRefused);
        // No card could be read: nothing is called incompatible.
        assert!(matrix(None, &files(FileState::Intact), &Asked::default(), &none).iter().all(|t| !matches!(t.status, Status::NotApplicable | Status::DeviceRefused)));
    }
}
