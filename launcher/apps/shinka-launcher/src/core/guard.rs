//! Decides whether an installation may be written to right now, and holds the lock while it is.
use super::prefs::{same, state_dir};
use anyhow::{Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// The user turned the protection on for this installation.
    Protected,
    Original(u32),
    Game(u32),
    /// A Native Setup tool from this installation is running.
    Setup(String),
    OtherShinka,
}

impl Block {
    pub fn title(&self) -> &'static str {
        match self {
            Self::Protected => "Instalação protegida",
            Self::Original(_) => "Launcher original aberto",
            Self::Game(_) => "Jogo em execução",
            Self::Setup(_) => "Preparação do jogo em andamento",
            Self::OtherShinka => "Outra operação do Shinka",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Self::Protected => "Você ativou a proteção desta instalação. Desative para salvar mudanças.".into(),
            Self::Original(pid) => format!("O launcher original (PID {pid}) está usando esta instalação. Feche-o antes de gravar: os dois poderiam sobrescrever o mesmo arquivo."),
            Self::Game(pid) => format!("O jogo (PID {pid}) está usando esta instalação. Feche-o antes de gravar."),
            Self::Setup(name) => format!("{name} está trabalhando nesta instalação. Espere a preparação terminar."),
            Self::OtherShinka => "Outra janela do Shinka está gravando nesta instalação. Espere terminar.".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub exe: PathBuf,
}

/// Read-only snapshot of the processes that run from an installation.
pub fn processes(root: &Path) -> Vec<Process> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    let mut found: Vec<Process> = sys
        .processes()
        .values()
        .filter_map(|p| {
            let exe = p.exe()?.to_owned();
            exe.ancestors()
                .skip(1)
                .any(|dir| same(dir, root))
                .then(|| Process {
                    pid: p.pid().as_u32(),
                    name: p.name().to_string_lossy().into_owned(),
                    exe,
                })
        })
        .collect();
    found.sort_by_key(|p| p.pid);
    found
}

/// Whether a process of the native engine is a match, by the first word it was started with.
fn playing(pid: u32) -> bool {
    let pid = sysinfo::Pid::from_u32(pid);
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always));
    sys.process(pid).is_some_and(|p| p.cmd().get(1).is_none_or(|word| word == "run"))
}

fn classify(root: &Path, p: &Process) -> Option<Block> {
    let name = p.name.to_ascii_lowercase();
    if p.pid == std::process::id() || name == "shinkalauncher.exe" {
        return None;
    }
    if p.exe.parent().is_some_and(|dir| same(dir, &root.join("tools"))) {
        return Some(Block::Setup(p.name.clone()));
    }
    // The native engine never opens this installation's settings or saves, but two games at once would
    // fight for the card. Its helper that finishes pipelines after a match has the same name as the game.
    if name == "shinkanativo.exe" {
        return playing(p.pid).then_some(Block::Game(p.pid));
    }
    match name.as_str() {
        "larp-launcher.exe" => Some(Block::Original(p.pid)),
        "shinkajogo.exe" | "larp.exe" | "native-vi.exe" | "larp-znver5.exe" | "larp-alderlake.exe" => {
            Some(Block::Game(p.pid))
        }
        _ => None,
    }
}

pub fn activity(root: &Path) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for block in processes(root).iter().filter_map(|p| classify(root, p)) {
        if !out.iter().any(|b| b.title() == block.title()) {
            out.push(block);
        }
    }
    out
}

pub fn blocks(root: &Path, writable: bool) -> Vec<Block> {
    let mut out = if writable { Vec::new() } else { vec![Block::Protected] };
    out.extend(activity(root));
    out
}

/// Held for the whole write. The file lives in Shinka's folder, so a refused write leaves no trace
/// in the installation. The shared services take the original launcher's own lock as well.
#[derive(Debug)]
pub struct Permit(#[expect(dead_code)] fs::File);

#[derive(Debug)]
pub struct Refused(pub Vec<Block>);
impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text: Vec<String> = self.0.iter().map(Block::detail).collect();
        f.write_str(&text.join(" "))
    }
}
impl std::error::Error for Refused {}

/// A file name of its own for each installation.
pub fn key(root: &Path) -> String {
    let path = root.to_string_lossy().trim_start_matches(r"\\?\").replace('/', "\\");
    let mut name = larp_settings::digest(path.trim_end_matches('\\').to_lowercase().as_bytes());
    name.truncate(24);
    name
}

/// Waits until the game closes, looking now and then.
pub fn wait_for_game(root: &Path) -> Vec<Block> {
    loop {
        let found = activity(root);
        if !found.iter().any(|b| matches!(b, Block::Game(_))) {
            return found;
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}

pub fn permit(root: &Path, writable: bool) -> Result<Permit> {
    permit_in(&state_dir()?, root, writable)
}

pub fn permit_in(state: &Path, root: &Path, writable: bool) -> Result<Permit> {
    let found = blocks(root, writable);
    if !found.is_empty() {
        return Err(Refused(found).into());
    }
    let dir = state.join("locks");
    fs::create_dir_all(&dir)?;
    let file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(format!("{}.lock", key(root))))
        .context("Não foi possível criar a trava do Shinka")?;
    if file.try_lock().is_err() {
        return Err(Refused(vec![Block::OtherShinka]).into());
    }
    Ok(Permit(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(root: &Path, rel: &str) -> Option<Block> {
        let exe = root.join(rel);
        classify(
            root,
            &Process { pid: 7, name: exe.file_name().unwrap().to_string_lossy().into(), exe },
        )
    }

    #[test]
    fn recognises_everything_that_shares_the_installation() {
        let root = Path::new(r"C:\x");
        assert_eq!(at(root, "larp-launcher.exe"), Some(Block::Original(7)));
        assert_eq!(at(root, "larp.exe"), Some(Block::Game(7)));
        assert!(matches!(at(root, r"tools\baker.exe"), Some(Block::Setup(_))));
        assert_eq!(at(root, "ShinkaLauncher.exe"), None);
    }

    #[test]
    fn protected_installs_and_concurrent_writes_are_refused() {
        let state = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let refused = |r: Result<Permit>| r.unwrap_err().downcast::<Refused>().unwrap().0;
        assert_eq!(
            refused(permit_in(state.path(), root.path(), false)),
            [Block::Protected]
        );
        let first = permit_in(state.path(), root.path(), true).unwrap();
        assert_eq!(
            refused(permit_in(state.path(), root.path(), true)),
            [Block::OtherShinka]
        );
        let other = tempfile::tempdir().unwrap();
        assert!(permit_in(state.path(), other.path(), true).is_ok());
        drop(first);
        assert!(permit_in(state.path(), root.path(), true).is_ok());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }
}
