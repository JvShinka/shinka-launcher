//! Finds and describes a prepared installation: the folder the game runs from.
//!
//! The requirements are the original code's own, not a guess. A direct launch goes through
//! discover::verify_native, native_setup::recorded_state and NativeManifest::load, which read the
//! executable, the two libraries, the manifest and its hash. None of them reads larp-launcher.exe,
//! and tools\ is only compared when it exists.
use anyhow::Result;
use larp_launcher::{
    discover,
    native_setup::{self, CURRENT, GENERATIONS, NativeNames, PACKS_DIR, SetupJournal},
    store,
};
use std::{
    fmt, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// The game program beside its libraries, started directly.
    #[default]
    Native,
    /// The older layout, with the engine in bin\.
    Hosted,
}

/// Why a folder cannot be used as a prepared installation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NoFolder,
    Unrelated,
    /// Tools or a launcher, but no prepared game.
    ToolsOnly,
    Missing(Vec<&'static str>),
}

impl Problem {
    pub fn title(&self) -> &'static str {
        match self {
            Self::NoFolder => "Esta pasta não existe",
            Self::Unrelated => "Nenhuma instalação preparada nesta pasta",
            Self::ToolsOnly => "Esta é uma pasta de ferramentas",
            Self::Missing(_) => "Arquivos obrigatórios ausentes",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Self::NoFolder => "Confira se o disco está conectado e se a pasta não mudou de lugar.".into(),
            Self::Unrelated => format!(
                "Escolha a pasta preparada, a que tem {}.",
                list(&required(&CURRENT))
            ),
            Self::ToolsOnly => "Ela tem ferramentas de preparo, mas o jogo ainda não foi preparado nela. Escolha a pasta que tem o ShinkaJogo.exe.".into(),
            Self::Missing(files) => format!(
                "A pasta parece uma instalação preparada, mas falta {}. Sem isso o jogo não abre. Esses arquivos são criados pela preparação do jogo.",
                list(files)
            ),
        }
    }
}

/// A refused choice, with prepared installations found right above or below it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub path: PathBuf,
    pub problem: Problem,
    pub nearby: Vec<PathBuf>,
}
impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}. {}", self.path.display(), self.problem.title(), self.problem.detail())?;
        for p in &self.nearby {
            write!(f, " Instalação preparada encontrada em {}.", p.display())?;
        }
        Ok(())
    }
}
impl std::error::Error for Refusal {}

fn list(files: &[&str]) -> String {
    match files {
        [] => String::new(),
        [one] => (*one).into(),
        [start @ .., last] => format!("{} e {last}", start.join(", ")),
    }
}

/// What verify_native and NativeManifest::load open before a direct launch.
pub fn required(names: &NativeNames) -> [&'static str; 5] {
    [names.exe, names.hal, names.runtime, names.manifest, names.manifest_sha]
}

fn hosted(root: &Path) -> bool {
    ["bin/larp.exe", "bin/larp-znver5.exe", "bin/larp-alderlake.exe"].iter().any(|f| root.join(f).is_file())
}

/// A launcher or the preparation tools, in the folder itself or in its `tools`.
fn has_tools(root: &Path) -> bool {
    let dir = root.join(native_setup::TOOLS_DIR);
    root.join(native_setup::LAUNCHER_EXE).is_file()
        || GENERATIONS.iter().any(|n| [n.converter, n.texture_baker, n.shader_baker].iter().any(|t| dir.join(t).is_file()))
}

/// Classifies a folder by its files alone. Reads nothing but directory entries.
pub fn check(root: &Path) -> Result<Kind, Problem> {
    if !root.is_absolute() || !root.is_dir() {
        return Err(Problem::NoFolder);
    }
    let has = |name: &str| root.join(name).is_file();
    // The tools folder keeps copies of the two libraries, so it is told apart by the converters.
    let is_tools = GENERATIONS.iter().any(|n| [n.converter, n.texture_baker, n.shader_baker].iter().any(|t| has(t)));
    let best = GENERATIONS
        .iter()
        .map(|n| required(n).into_iter().partition::<Vec<_>, _>(|f| has(f)))
        .max_by_key(|(found, _)| found.len())
        .unwrap_or_default();
    match best {
        (_, missing) if missing.is_empty() => Ok(Kind::Native),
        (found, _) if hosted(root) && !found.contains(&"larp.exe") && !found.contains(&CURRENT.exe) => Ok(Kind::Hosted),
        (found, missing) if !found.is_empty() && !is_tools => Err(Problem::Missing(missing)),
        _ if is_tools || has_tools(root) => Err(Problem::ToolsOnly),
        _ => Err(Problem::Unrelated),
    }
}

/// Accepts a prepared installation, or says exactly what is wrong. Never switches folders by itself.
pub fn validate(path: &Path) -> Result<PathBuf, Refusal> {
    let refuse = |problem| Refusal { path: path.to_owned(), nearby: nearby(path), problem };
    check(path).map_err(refuse)?;
    larp_launcher::resolved_root(path).map_err(|_| refuse(Problem::NoFolder))
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> =
        fs::read_dir(dir).into_iter().flatten().flatten().take(64).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    all.sort();
    all
}

/// Prepared installations one level below or up to three levels above a refused choice.
fn nearby(path: &Path) -> Vec<PathBuf> {
    if !path.is_absolute() {
        return Vec::new();
    }
    let mut out = folders(path);
    out.extend(path.ancestors().skip(1).take(3).map(Path::to_owned));
    out.retain(|p| check(p).is_ok());
    out.truncate(3);
    out
}

/// Installations next to Shinka. Never scans drives.
pub fn suggestions(exe: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut near: Vec<PathBuf> = exe.ancestors().skip(1).take(3).map(Path::to_owned).collect();
    for dir in near.clone().iter().skip(1) {
        near.extend(folders(dir));
    }
    for dir in near {
        if check(&dir).is_ok()
            && let Ok(root) = larp_launcher::resolved_root(&dir)
            && !out.iter().any(|p| super::prefs::same(p, &root))
        {
            out.push(root);
        }
    }
    out.truncate(6);
    out
}

#[derive(Clone, Debug, Default)]
pub struct Install {
    pub kind: Kind,
    pub version: Option<String>,
    pub runtime: Option<FileFact>,
    /// Required files that are gone.
    pub missing: Vec<&'static str>,
    /// Every file is there, but the preparation's own records say it did not finish.
    pub unfinished: Option<String>,
    /// Packs that are on the disk, not only in the record of the preparation.
    pub textures: usize,
    pub textures_total: Option<usize>,
    pub backups: usize,
}

#[derive(Clone, Debug, Default)]
pub struct FileFact {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ready {
    Yes,
    Incomplete,
    Missing,
}

impl Install {
    pub fn ready(&self) -> Ready {
        if !self.missing.is_empty() {
            Ready::Missing
        } else if self.why_incomplete().is_some() {
            Ready::Incomplete
        } else {
            Ready::Yes
        }
    }

    /// The native engine makes its own textures, so it opens without the packs.
    pub fn ready_for(&self, native: bool) -> Ready {
        if native && self.missing.is_empty() && self.unfinished.is_none() { Ready::Yes } else { self.ready() }
    }

    /// Only the texture packs are missing.
    pub fn lacks_textures(&self) -> bool {
        self.missing.is_empty() && self.unfinished.is_none() && self.why_incomplete().is_some()
    }

    pub fn why_incomplete(&self) -> Option<String> {
        self.unfinished.clone().or_else(|| {
            let total = self.textures_total.filter(|t| self.textures < *t)?;
            Some(if self.textures == 0 {
                "As texturas do jogo não estão nesta pasta. Prepare a pasta para criar de novo.".into()
            } else {
                format!("Só {} de {total} pacotes de texturas estão prontos. O jogo só abre com todos.", self.textures)
            })
        })
    }

    pub fn state_text(&self) -> String {
        match self.ready() {
            Ready::Yes => "Instalação preparada válida".into(),
            Ready::Incomplete => format!("Instalação incompleta. {}", self.why_incomplete().unwrap_or_default()),
            Ready::Missing => format!("Arquivos obrigatórios ausentes: {}", list(&self.missing)),
        }
    }

    pub fn textures_text(&self) -> String {
        match (self.textures, self.textures_total) {
            (0, None) => "Nenhum pacote registrado".into(),
            (n, Some(total)) if n >= total => format!("{total} pacotes prontos"),
            (n, Some(total)) => format!("{n} de {total} pacotes"),
            (n, None) => format!("{n} pacotes verificados"),
        }
    }
}

fn fact(path: &Path) -> Option<FileFact> {
    Some(FileFact {
        name: path.file_name()?.to_string_lossy().into_owned(),
        bytes: path.metadata().ok()?.len(),
        sha256: discover::sha(path).ok()?,
    })
}

/// Asks the original code whether the preparation finished, and explains a refusal.
fn unfinished(root: &Path, journal: &Result<Option<SetupJournal>>) -> Option<String> {
    let error = native_setup::recorded_state(root).err()?;
    Some(match journal {
        Err(e) => format!("O registro da preparação não pôde ser lido. Detalhe: {e:#}"),
        Ok(Some(j)) if j.pending.is_some() || j.conversion.is_none() => {
            "A preparação do jogo começou nesta pasta, mas não terminou o executável.".into()
        }
        _ => refusal(&format!("{error:#}")),
    })
}

fn refusal(text: &str) -> String {
    known_refusal(text).unwrap_or_else(|| format!("Os registros da preparação não conferem com os arquivos. Detalhe: {text}"))
}

/// The refusals of the original code, said in Portuguese. The whole text stays in the logs.
pub fn known_refusal(text: &str) -> Option<String> {
    const KNOWN: [(&str, &str); 14] = [
        ("The update changed", "O motor foi atualizado, mas o executável do jogo ainda é o anterior."),
        ("Setup has not finished", "A preparação do jogo não terminou nesta pasta."),
        ("Finish texture baking", "Ainda faltam pacotes de textura."),
        ("was changed after setup", "Um arquivo do motor foi trocado depois da preparação."),
        ("shader pack is missing", "O pacote de shaders preparado está ausente ou incompleto."),
        ("shader setup file is missing", "Um arquivo usado para preparar os shaders mudou ou sumiu."),
        ("belongs to another build", "O pacote de shaders é de outra versão do motor."),
        ("older cache format", "O pacote de shaders usa um formato antigo."),
        ("does not match the setup journal", "O motor desta pasta não é o que foi preparado."),
        ("runtime variant has changed", "O tipo de motor mudou depois da preparação."),
        ("changed since setup", "Os arquivos do jogo original mudaram depois da preparação."),
        ("does not match larp-manifest.sha256", "Um arquivo do motor foi trocado depois da preparação."),
        ("does not match shinka-manifest.sha256", "Um arquivo do motor foi trocado depois da preparação."),
        ("Cannot read", "Falta um registro da preparação nesta pasta."),
    ];
    if text.contains("The source game folder") {
        return Some("A pasta do jogo original não foi encontrada ou está incompleta. Ligue o disco ou escolha a pasta de novo.".into());
    }
    let (_, plain) = KNOWN.iter().find(|(said, _)| text.contains(said))?;
    Some(format!("{plain} Prepare o jogo de novo ou volte à versão anterior."))
}

/// Shinka's packages also carry the version of the code they come from, which the game's files and
/// caches are checked against. People see Shinka's.
fn own_version(root: &Path) -> Option<String> {
    let text = std::fs::read(root.join(native_setup::RELEASE_MANIFEST)).ok()?;
    let v: serde_json::Value = serde_json::from_slice(text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text)).ok()?;
    Some(v["shinka_version"].as_str()?.to_owned())
}

/// Everything here is read-only.
pub fn inspect(root: &Path) -> Install {
    let (kind, missing) = match check(root) {
        Ok(kind) => (kind, Vec::new()),
        Err(Problem::Missing(files)) => (Kind::Native, files),
        Err(_) => (Kind::Native, required(&CURRENT).to_vec()),
    };
    let journal = SetupJournal::load(root);
    let unfinished = (kind == Kind::Native && missing.is_empty()).then(|| unfinished(root, &journal)).flatten();
    let journal = journal.ok().flatten();
    let runtime = NativeNames::of_install(root).runtime;
    Install {
        kind,
        version: own_version(root).or_else(|| discover::read_version_manifest(root).ok().map(|m| m.version)),
        runtime: [runtime, "bin/larp.exe"].iter().find_map(|f| fact(&root.join(f))),
        missing,
        unfinished,
        // The record outlives the packs when somebody clears the folder.
        textures: journal.as_ref().map_or(0, |j| j.textures.verified.keys().filter(|name| root.join(PACKS_DIR).join(name).is_file()).count()),
        textures_total: journal.as_ref().and_then(|j| j.textures.finished.as_ref()).map(|k| k.archive_count),
        backups: store::snapshots(root).map_or(0, |s| s.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{fixture, settings::Settings};

    #[test]
    fn a_refusal_of_the_original_code_is_said_in_portuguese() {
        let said = refusal("Open the launcher and run setup again: larp-manifest.json does not match larp-manifest.sha256");
        assert_eq!(said, "Um arquivo do motor foi trocado depois da preparação. Prepare o jogo de novo ou volte à versão anterior.");
        assert!(known_refusal("larp_runtime.dll was changed after setup").is_some());
        assert!(known_refusal("The update changed larp_runtime.dll. Open the launcher").unwrap().starts_with("O motor foi atualizado"));
        assert!(known_refusal("The source game folder is not at D:\\x.").unwrap().contains("Ligue o disco"));
        assert!(refusal("something new").ends_with("Detalhe: something new"));
    }

    #[test]
    fn a_prepared_install_needs_no_original_launcher_or_tools() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("jogos").join("jogo");
        fixture::prepared(&root);
        assert!(!root.join("larp-launcher.exe").exists() && !root.join("tools").exists());
        let before = fixture::listing(&root);
        let found = validate(&root).unwrap();
        let seen = inspect(&found);
        assert_eq!((seen.kind, seen.ready()), (Kind::Native, Ready::Yes), "{}", seen.state_text());
        fixture::assert_unchanged(&root, &before);
        assert_eq!(suggestions(&dir.path().join("jogos/shinka/ShinkaLauncher.exe")), [found]);
    }

    #[test]
    fn people_see_the_version_of_shinka_and_not_of_the_code_it_comes_from() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(native_setup::RELEASE_MANIFEST);
        fs::write(&file, r#"{"version":"0.9.1","shinka_version":"1.4.0"}"#).unwrap();
        assert_eq!(own_version(dir.path()).as_deref(), Some("1.4.0"));
        fs::write(&file, r#"{"version":"0.9.1"}"#).unwrap();
        assert_eq!(own_version(dir.path()), None);
    }
    #[test]
    fn an_incomplete_install_names_every_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        fixture::prepared(dir.path());
        for gone in ["shinka_h.dll", "shinka-manifest.sha256"] {
            fs::remove_file(dir.path().join(gone)).unwrap();
        }
        let refused = validate(dir.path()).unwrap_err();
        assert_eq!(refused.problem, Problem::Missing(vec!["shinka_h.dll", "shinka-manifest.sha256"]));
        let text = refused.to_string();
        assert!(text.contains("Arquivos obrigatórios ausentes") && text.contains("shinka_h.dll e shinka-manifest.sha256"), "{text}");
        assert_eq!(inspect(dir.path()).ready(), Ready::Missing);
    }

    #[test]
    fn records_that_do_not_match_are_reported_as_incomplete() {
        let dir = tempfile::tempdir().unwrap();
        fixture::prepared(dir.path());
        fs::write(dir.path().join("shinka-manifest.json"), b"{}").unwrap();
        let seen = inspect(&validate(dir.path()).unwrap());
        assert_eq!(seen.ready(), Ready::Incomplete);
        assert!(seen.state_text().starts_with("Instalação incompleta. Um arquivo do motor foi trocado"), "{}", seen.state_text());
        let half = Install { textures: 10, textures_total: Some(57), ..Default::default() };
        assert!(half.state_text().contains("10 de 57"));
        let cleared = Install { textures_total: Some(57), ..Default::default() };
        assert_eq!((cleared.ready(), cleared.ready_for(true), cleared.ready_for(false)), (Ready::Incomplete, Ready::Yes, Ready::Incomplete));
        assert!(cleared.lacks_textures() && cleared.state_text().contains("Prepare a pasta"));
        let broken = Install { unfinished: Some("x".into()), ..cleared };
        assert!(broken.ready_for(true) == Ready::Incomplete && !broken.lacks_textures());
    }

    #[test]
    fn a_wrong_folder_says_why_and_points_to_the_right_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("install");
        fixture::prepared(&root);
        for wrong in [dir.path().to_owned(), root.join("bin")] {
            fs::create_dir_all(&wrong).unwrap();
            let refused = validate(&wrong).unwrap_err();
            assert_eq!((&refused.problem, &refused.nearby), (&Problem::Unrelated, &vec![root.clone()]));
        }
        let other = dir.path().join("distribuição");
        fs::create_dir_all(other.join("tools")).unwrap();
        fs::write(other.join("larp-launcher.exe"), b"x").unwrap();
        fs::write(other.join("tools/shinka-convert.exe"), b"x").unwrap();
        fs::write(other.join("tools/shinka_runtime.dll"), b"x").unwrap();
        for tools in [other.clone(), other.join("tools")] {
            assert_eq!(validate(&tools).unwrap_err().problem, Problem::ToolsOnly);
        }
        assert_eq!(validate(Path::new("relativo")).unwrap_err().problem, Problem::NoFolder);
    }

    /// The user's prepared installation, only read. Skipped on computers without it.
    #[test]
    fn the_real_install_is_recognised_and_left_untouched() {
        let Some(root) = fixture::real_install() else { return };
        let before = fixture::listing(&root);
        let found = validate(&root).unwrap();
        let seen = inspect(&found);
        assert_eq!((seen.kind, seen.ready()), (Kind::Native, Ready::Yes), "{}", seen.state_text());
        assert_eq!(seen.runtime.as_ref().map(|r| r.name.as_str()), Some("shinka_runtime.dll"));
        let settings = Settings::load(&found).unwrap();
        assert!(!settings.dirty());
        fixture::assert_unchanged(&root, &before);
        assert!(before.len() > 20);
    }

    /// The same real files without larp-launcher.exe and tools, in a temporary folder.
    #[test]
    fn the_real_files_are_enough_without_the_original_launcher() {
        let Some(real) = fixture::real_install() else { return };
        let dir = tempfile::tempdir().unwrap();
        let names = required(&CURRENT);
        for name in names.into_iter().chain(["moonshot-setup.json", "release-manifest.json", "lmb.toml"]) {
            fs::copy(real.join(name), dir.path().join(name)).unwrap();
        }
        let seen = inspect(&validate(dir.path()).unwrap());
        assert_eq!((seen.kind, seen.ready()), (Kind::Native, Ready::Yes), "{}", seen.state_text());
        assert!(!Settings::load(dir.path()).unwrap().dirty());
    }
}
