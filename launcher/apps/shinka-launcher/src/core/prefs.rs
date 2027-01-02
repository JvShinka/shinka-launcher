//! Shinka's own state folder, preferences and log. Nothing here is shared with the original launcher.
use crate::ui::{
    opening::Way,
    skin::{Look, or_default},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const MAX_LOG: u64 = 1 << 20;

/// Shinka's own data, beside the executable, when it runs from its complete package.
const OWN_FOLDER: &str = "launcher";

/// The complete package keeps everything in its folder. A loose executable uses the user's profile.
/// `SHINKA_STATE_DIR` replaces both, so tests never touch the user's state.
pub fn state_dir() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("SHINKA_STATE_DIR") {
        let dir = PathBuf::from(dir);
        ensure!(dir.is_absolute(), "SHINKA_STATE_DIR deve ser um caminho absoluto");
        return Ok(dir);
    }
    if let Some(own) = std::env::current_exe().ok().and_then(|exe| own_state(exe.parent()?)) {
        return Ok(own);
    }
    profile_state()
}

fn own_state(package: &Path) -> Option<PathBuf> {
    package.join(super::own::PACKAGE).is_file().then(|| package.join(OWN_FOLDER))
}

fn profile_state() -> Result<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA ausente")?);
    ensure!(base.is_absolute(), "LOCALAPPDATA inválido");
    Ok(base.join("ShinkaLauncher"))
}

/// Versions before 1.4 kept the preferences in the user's profile. Brings them once; the old copy stays.
pub fn adopt_profile_state(state: &Path) {
    if std::env::var_os("SHINKA_STATE_DIR").is_none()
        && let Ok(old) = profile_state()
    {
        adopt(&old, state);
    }
}

fn adopt(old: &Path, state: &Path) {
    if same(old, state) || state.join("shinka.json").exists() || !old.join("shinka.json").is_file() {
        return;
    }
    let _ = fs::create_dir_all(state);
    for name in ["shinka.log", "shinka.json"] {
        let _ = fs::copy(old.join(name), state.join(name));
    }
    note(state, &format!("Dados do launcher trazidos de {}", old.display()));
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    pub path: PathBuf,
    /// Set only by the user. While on, Shinka never writes to this installation.
    /// Files from 0.1.1 have "writable" instead, which was off by default and is ignored.
    #[serde(default)]
    pub protected: bool,
    /// The settings as they were when the user last left "Personalizado" for a preset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub personal: Option<String>,
}

/// The page Shinka starts on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opens {
    #[default]
    Home,
    Graphics,
    Optimize,
    Saves,
}

impl Opens {
    pub const ALL: [Self; 4] = [Self::Home, Self::Graphics, Self::Optimize, Self::Saves];
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Início",
            Self::Graphics => "Gráficos",
            Self::Optimize => "Otimizar",
            Self::Saves => "Jogos Salvos",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub schema: u32,
    pub selected: Option<PathBuf>,
    pub installs: Vec<Known>,
    /// A folder with the preparation tools. Optional, and never the installation itself.
    pub tools: Option<PathBuf>,
    pub reduce_motion: bool,
    /// The launcher appears at once, without its opening.
    pub no_opening: bool,
    #[serde(deserialize_with = "or_default")]
    pub opening: Way,
    /// The picture of the home page. Without it, the bundled one is used.
    pub cover: Option<PathBuf>,
    #[serde(deserialize_with = "or_default")]
    pub look: Look,
    #[serde(deserialize_with = "or_default")]
    pub opens: Opens,
    /// Stays on screen when the game starts, instead of going beside the clock.
    pub keep_on_play: bool,
    /// Leaves the other programs' idle memory alone when the game starts.
    pub keep_memory: bool,
    /// Starts the game with the native engine, where the package has it.
    pub native: bool,
    /// Whether Shinka may keep a record of its use and of the matches, for the diagnosis. None until the
    /// person answers, and nothing is recorded meanwhile.
    #[serde(deserialize_with = "or_default")]
    pub records: Option<bool>,
    /// Reads the counters of Windows once a second during a match. Needs `records` too.
    pub measure: bool,
    /// Does not ask the repository for a newer Shinka when it opens.
    pub no_update_check: bool,
    /// Never announces suggested changes on the home page.
    pub quiet: bool,
    /// Suggestions the user dismissed, as `key=value`.
    #[serde(deserialize_with = "or_default")]
    pub ignored: Vec<String>,
    /// Shinka Visual Performance: what it may suggest, and what it changed.
    #[serde(deserialize_with = "or_default")]
    pub visual: super::svpi::Mode,
    #[serde(deserialize_with = "or_default")]
    pub trial: Option<super::svpi::Trial>,
}

impl Prefs {
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join("shinka.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let temp = dir.join("shinka.json.tmp");
        let mut file = fs::File::create(&temp)?;
        file.write_all(&serde_json::to_vec_pretty(&Self { schema: 1, ..self.clone() })?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(temp, dir.join("shinka.json"))?;
        Ok(())
    }

    pub fn recording(&self) -> bool {
        self.records == Some(true)
    }

    pub fn writable(&self, root: &Path) -> bool {
        !self.installs.iter().any(|k| same(&k.path, root) && k.protected)
    }

    pub fn select(&mut self, root: &Path) {
        if !self.installs.iter().any(|k| same(&k.path, root)) {
            self.installs.push(Known { path: root.to_owned(), protected: false, personal: None });
        }
        self.selected = Some(root.to_owned());
    }

    pub fn set_writable(&mut self, root: &Path, on: bool) {
        self.select(root);
        for known in &mut self.installs {
            if same(&known.path, root) {
                known.protected = !on;
            }
        }
    }
}

impl Prefs {
    pub fn personal(&self, root: &Path) -> Option<&str> {
        self.installs.iter().find(|k| same(&k.path, root))?.personal.as_deref()
    }

    pub fn set_personal(&mut self, root: &Path, text: String) {
        self.select(root);
        if let Some(known) = self.installs.iter_mut().find(|k| same(&k.path, root)) {
            known.personal = Some(text);
        }
    }
}

pub fn same(a: &Path, b: &Path) -> bool {
    let key = |p: &Path| {
        p.to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    key(a) == key(b)
}

pub fn now() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

/// For whoever has no preferences at hand: writes only where the person agreed to it.
pub fn note(dir: &Path, line: &str) {
    if Prefs::load(dir).recording() {
        log(dir, line);
    }
}

/// Appends to Shinka's own log, never to `install\logs`. The caller knows that recording is on.
pub fn log(dir: &Path, line: &str) {
    let path = dir.join("shinka.log");
    let _ = fs::create_dir_all(dir);
    if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_LOG) {
        let _ = fs::rename(&path, dir.join("shinka.previous.log"));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{} {}", now(), line.replace(['\r', '\n'], " "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_package_keeps_its_own_state_and_brings_the_old_one_once() {
        let dir = tempfile::tempdir().unwrap();
        let (package, old) = (dir.path().join("Shinka"), dir.path().join("perfil"));
        fs::create_dir_all(&package).unwrap();
        fs::create_dir_all(&old).unwrap();
        assert_eq!(own_state(&package), None);
        fs::write(package.join(super::super::own::PACKAGE), "{}").unwrap();
        let state = own_state(&package).unwrap();
        assert_eq!(state, package.join("launcher"));

        adopt(&old, &state);
        assert!(!state.exists(), "nothing to bring");
        fs::write(old.join("shinka.json"), r#"{"schema":1,"reduce_motion":true}"#).unwrap();
        adopt(&old, &state);
        assert!(Prefs::load(&state).reduce_motion);
        fs::write(old.join("shinka.json"), "{}").unwrap();
        adopt(&old, &state);
        assert!(Prefs::load(&state).reduce_motion, "the package's own copy wins");
        assert!(old.join("shinka.json").is_file());
    }

    #[test]
    fn installs_are_free_to_change_and_a_protection_survives_a_reload() {
        let dir = tempfile::tempdir().unwrap();
        let root = Path::new(r"C:\Jogos\LMB");
        fs::write(dir.path().join("shinka.json"), r#"{"schema":1,"installs":[{"path":"C:\\Jogos\\LMB","writable":false}]}"#).unwrap();
        let mut prefs = Prefs::load(dir.path());
        assert_eq!(prefs.installs.len(), 1);
        assert!(prefs.writable(root));
        prefs.set_writable(Path::new(r"c:/jogos/lmb/"), false);
        prefs.save(dir.path()).unwrap();
        let again = Prefs::load(dir.path());
        assert!(!again.writable(root));
        assert_eq!(again.installs.len(), 1);
    }
}
