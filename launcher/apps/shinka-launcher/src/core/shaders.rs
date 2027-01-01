//! The compiled shaders of both engines: how much they take, making them again, deleting and moving them.
//! Only the folders named here are ever touched. A moved folder leaves a junction in its place, so the engines
//! and the settings keep the path they know.
use super::{guard, own};
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

/// The folder made inside the one the person chooses.
pub const FOLDER: &str = "Shinka-shaders";

/// How much the shaders of one engine can take after the first matches.
pub const ROOM: u64 = 6 << 30;

/// Where each cache lives in the installation, and its name after a move.
const PLACES: [(&str, &str); 3] = [("cache", "cache"), ("cache-nvidia", "cache-nvidia"), ("nativo/cache", "nativo-cache")];

/// What is compiled, against the lists that say what to compile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Made,
    /// The list is there: the next start compiles from it.
    Listed,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shaders {
    pub classic: State,
    /// `None` where the package has no native engine.
    pub native: Option<State>,
    pub classic_bytes: u64,
    pub native_bytes: u64,
    pub driver_bytes: u64,
    /// The launcher, both engines and their tools: all but shaders and prepared textures.
    pub launcher_bytes: u64,
    pub texture_bytes: u64,
    /// Where they are after a move.
    pub moved: Option<PathBuf>,
    /// They were moved to a folder that is not there now, such as one on a disk that is unplugged.
    pub lost: bool,
}

impl Shaders {
    pub fn bytes(&self) -> u64 {
        self.classic_bytes + self.native_bytes + self.driver_bytes
    }
}

pub fn size(bytes: u64) -> String {
    const GB: f64 = (1u64 << 30) as f64;
    let b = bytes as f64;
    if b >= GB { format!("{:.1} GB", b / GB).replace('.', ",") } else { format!("{} MB", bytes.div_ceil(1 << 20)) }
}

/// Only Shinka's own package: other installations keep theirs where they want.
pub fn manages(root: &Path) -> bool {
    root.join(own::PACKAGE).is_file()
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink())
}

/// Bytes of the files in a folder. The folder itself may be a link, the ones inside are not followed.
fn weight(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else { return 0 };
    entries.flatten().map(|e| match e.metadata() {
        Ok(m) if m.is_dir() => weight(&e.path()),
        Ok(m) if m.is_file() => m.len(),
        _ => 0,
    }).sum()
}

fn filled(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.len() > 0)
}

fn state(made: bool, listed: bool) -> State {
    if made { State::Made } else if listed { State::Listed } else { State::Missing }
}

pub fn look(root: &Path) -> Shaders {
    let (cache, native) = (root.join("cache"), root.join("nativo/cache/pipelines/pc"));
    let links: Vec<PathBuf> = PLACES.iter().map(|(at, _)| root.join(at)).filter(|p| is_link(p)).collect();
    let [classic_bytes, driver_bytes, native_bytes] = PLACES.map(|(at, _)| weight(&root.join(at)));
    let texture_bytes = weight(&root.join("packs"));
    // Links inside are not followed, so what was moved is not in this sum.
    let inside: u64 = PLACES.iter().map(|(at, _)| root.join(at)).filter(|p| !is_link(p)).map(|p| weight(&p)).sum();
    Shaders {
        classic: state(filled(&cache.join("shaders/shaders.index")) && filled(&cache.join("shaders/shaders.data")), filled(&cache.join("pipelines/created-pipelines.bin"))),
        native: super::native::available(root).then(|| state(filled(&native.join("pipelines.list")) && filled(&native.join("pipelines.bin")), filled(&native.join("created.bin")))),
        classic_bytes,
        native_bytes,
        driver_bytes,
        launcher_bytes: weight(root).saturating_sub(texture_bytes + inside),
        texture_bytes,
        moved: links.first().and_then(|l| fs::read_link(l).ok()).and_then(|t| Some(t.parent()?.to_owned())),
        lost: links.iter().any(|l| !l.is_dir()),
    }
}

/// Nothing of the installation may be running but the launcher: also the native engine goes on compiling by itself.
fn quiet(root: &Path) -> Result<()> {
    let me = std::process::id();
    if let Some(p) = guard::processes(root).into_iter().find(|p| p.pid != me && !p.name.eq_ignore_ascii_case("ShinkaLauncher.exe")) {
        bail!("{} (PID {}) está aberto nesta pasta. Feche o jogo e tente de novo.", p.name, p.pid);
    }
    Ok(())
}

fn ready(root: &Path) -> Result<()> {
    ensure!(manages(root), "Só os shaders da pasta própria do Shinka podem ser mudados");
    quiet(root)
}

/// Deletes one file or folder. A link is taken away without touching what it leads to.
fn remove(path: &Path) -> Result<()> {
    let Ok(meta) = fs::symlink_metadata(path) else { return Ok(()) };
    let done = if meta.file_type().is_symlink() {
        fs::remove_dir(path).or_else(|_| fs::remove_file(path))
    } else if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    done.with_context(|| format!("{} não pôde ser apagado", path.display()))
}

/// Deletes the compiled shaders. With `keep_lists` the next start makes all of them again from the lists; without,
/// the engines find out anew what the game uses. Returns the bytes given back.
pub fn clear(root: &Path, keep_lists: bool) -> Result<u64> {
    ready(root)?;
    let before = look(root).bytes();
    for (at, _) in PLACES {
        let place = root.join(at);
        // The disk it was moved to is gone: a new empty folder takes its place.
        if is_link(&place) && !place.is_dir() {
            ensure!(!keep_lists, "A pasta para onde os shaders foram não está acessível. Ligue o disco ou use Excluir shaders para começar uma pasta nova.");
            remove(&place)?;
            fs::create_dir_all(&place)?;
        }
    }
    let cache = root.join("cache");
    remove(&cache.join("shaders"))?;
    for (folder, lists) in [
        (cache.join("pipelines"), &["created-pipelines.bin", "created-shaders.bin", "dispatched-compute.txt", "drawn-pipelines.txt", "quad-pipelines.txt"][..]),
        (root.join("nativo/cache/pipelines/pc"), &["created.bin", "drawn.bin"][..]),
        (root.join("cache-nvidia"), &[][..]),
    ] {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name();
            if !(keep_lists && lists.iter().any(|l| name.eq_ignore_ascii_case(l))) {
                remove(&entry.path())?;
            }
        }
    }
    Ok(before.saturating_sub(look(root).bytes()))
}

#[cfg(windows)]
fn fixed_disk(path: &Path) -> bool {
    use windows::{Win32::Storage::FileSystem::GetDriveTypeW, core::HSTRING};
    let Some(std::path::Component::Prefix(p)) = path.components().next() else { return false };
    let drive = p.as_os_str().to_string_lossy().trim_start_matches(r"\\?\").to_owned();
    // 3 is a fixed disk. A junction cannot lead to the network, and a pen drive would leave the game without its cache.
    drive.len() == 2 && unsafe { GetDriveTypeW(&HSTRING::from(format!("{drive}\\"))) } == 3
}
#[cfg(not(windows))]
fn fixed_disk(_: &Path) -> bool {
    true
}

/// Makes `link` lead to `to`. A junction needs no special right.
#[cfg(windows)]
fn junction(link: &Path, to: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let plain = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").replace('/', "\\");
    let out = std::process::Command::new("cmd")
        .raw_arg(r#"/d /v:off /c mklink /J "%SHINKA_LINK%" "%SHINKA_TO%""#)
        .env("SHINKA_LINK", plain(link))
        .env("SHINKA_TO", plain(to))
        .creation_flags(0x0800_0000)
        .output()?;
    ensure!(out.status.success() && link.is_dir(), "O atalho de pasta não pôde ser criado em {}", link.display());
    Ok(())
}
#[cfg(not(windows))]
fn junction(_: &Path, _: &Path) -> Result<()> {
    bail!("Só no Windows")
}

fn same_bytes(a: &Path, b: &Path) -> Result<bool> {
    let (mut a, mut b) = (fs::File::open(a)?, fs::File::open(b)?);
    let (mut x, mut y) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(b.read(&mut y)? == 0);
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (a, b, kind) = (entry.path(), to.join(entry.file_name()), entry.file_type()?);
        if kind.is_dir() {
            copy(&a, &b)?;
        } else if kind.is_file() {
            fs::copy(&a, &b).with_context(|| format!("{} não pôde ser copiado", a.display()))?;
            ensure!(same_bytes(&a, &b)?, "A cópia de {} saiu diferente do original", a.display());
        }
    }
    Ok(())
}

/// Brings the folder `real` to `new`, which is not there yet. The old one leaves only when `settle` worked.
fn carry(real: &Path, new: &Path, settle: impl FnOnce() -> Result<()>) -> Result<()> {
    if fs::rename(real, new).is_ok() {
        return settle().inspect_err(|_| {
            let _ = fs::rename(new, real);
        });
    }
    // Another disk. The original stays under another name until everything works.
    let old = real.with_extension("mudando");
    ensure!(!old.exists(), "{} ficou de uma mudança interrompida. Confira essa pasta antes de tentar de novo.", old.display());
    if let Err(e) = copy(real, new) {
        let _ = fs::remove_dir_all(new);
        return Err(e);
    }
    let settled = fs::rename(real, &old).with_context(|| format!("{} está em uso", real.display())).and_then(|()| {
        settle().inspect_err(|_| {
            let _ = fs::rename(&old, real);
        })
    });
    if settled.is_err() {
        let _ = fs::remove_dir_all(new);
        return settled;
    }
    remove(&old)
}

/// The folder the shaders would have inside `picked`, once it is known to serve.
pub fn place(root: &Path, picked: &Path) -> Result<PathBuf> {
    let at = fs::canonicalize(picked).with_context(|| format!("{} não está acessível", picked.display()))?;
    let at = PathBuf::from(at.to_string_lossy().trim_start_matches(r"\\?\"));
    ensure!(fixed_disk(&at), "Escolha uma pasta em um disco interno deste PC. Rede e pen drive não servem.");
    let home = fs::canonicalize(root)?;
    ensure!(!fs::canonicalize(&at)?.starts_with(&home), "Escolha uma pasta fora da pasta do Shinka. Para deixar nela, use a opção padrão.");
    let dest = at.join(FOLDER);
    for (at, name) in PLACES {
        let (link, new) = (root.join(at), dest.join(name));
        let ours = is_link(&link) && fs::read_link(&link).is_ok_and(|to| super::prefs::same(&to, &new));
        ensure!(ours || fs::symlink_metadata(&new).is_err(), "{} já existe. Escolha outra pasta.", new.display());
    }
    Ok(dest)
}

/// What the first steps decided about the shaders, done before anything is prepared.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// The folder that receives them. None: Shinka's own.
    pub place: Option<PathBuf>,
    /// The installation that lends the ones it has.
    pub from: Option<PathBuf>,
    /// Makes again the ones Shinka already has.
    pub fresh: bool,
}

/// Puts the caches where the person wants. Doing it twice changes nothing.
pub fn settle(root: &Path, plan: &Plan) -> Result<()> {
    if look(root).lost {
        clear(root, false)?;
    } else if plan.fresh {
        clear(root, true)?;
    }
    match &plan.place {
        Some(to) => {
            for (at, _) in PLACES {
                if !at.starts_with("nativo") || super::native::available(root) {
                    fs::create_dir_all(root.join(at))?;
                }
            }
            relocate(root, Some(to))?;
        }
        None if look(root).moved.is_some() => {
            relocate(root, None)?;
        }
        None => {}
    }
    Ok(())
}

/// Moves every cache to `picked`, or back to the installation with `None`. Returns where they are now.
pub fn relocate(root: &Path, picked: Option<&Path>) -> Result<PathBuf> {
    ready(root)?;
    let now = look(root);
    ensure!(!now.lost, "A pasta para onde os shaders foram não está acessível. Ligue o disco e tente de novo.");
    let dest = match picked {
        Some(p) => place(root, p)?,
        None => root.to_owned(),
    };
    let real = |link: &Path| if is_link(link) { fs::read_link(link).unwrap_or_else(|_| link.to_owned()) } else { link.to_owned() };
    let moves: Vec<(PathBuf, PathBuf, PathBuf)> = PLACES.iter().filter_map(|(at, name)| {
        let link = root.join(at);
        let new = if picked.is_some() { dest.join(name) } else { link.clone() };
        let from = real(&link);
        // Nothing there, or already in its place.
        (link.is_dir() && !super::prefs::same(&from, &new)).then_some((link, from, new))
    }).collect();
    let need: u64 = moves.iter().map(|(_, from, _)| weight(from)).sum();
    let disk = if picked.is_some() { dest.parent().unwrap_or(&dest) } else { root };
    if let Some(free) = own::free_space(disk) {
        ensure!(free > need + (1 << 30), "Falta espaço: são {} e há {} livres.", size(need), size(free));
    }
    if picked.is_some() {
        fs::create_dir_all(&dest)?;
    }
    for (link, from, new) in &moves {
        let linked = is_link(link);
        if new == link {
            // Back home: the link gives its place to the folder.
            fs::remove_dir(link)?;
            if let Err(e) = carry(from, link, || Ok(())) {
                junction(link, from)?;
                return Err(e);
            }
        } else {
            carry(from, new, || {
                if linked {
                    fs::remove_dir(link)?;
                }
                junction(link, new).inspect_err(|_| {
                    if linked {
                        let _ = junction(link, from);
                    }
                })
            })?;
        }
    }
    // The folder Shinka made goes away once empty; anything else in it keeps it.
    if let Some(old) = now.moved.filter(|o| o.file_name().is_some_and(|n| n == FOLDER)) {
        let _ = fs::remove_dir(old);
    }
    Ok(dest)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn installation(root: &Path) {
        for (name, text) in [
            (own::PACKAGE, "{}"), ("ShinkaLauncher.exe", "programa"), ("saves.txt", "meu"), ("packs/a.pack", "texturas"),
            ("cache/shaders/shaders.index", "i"), ("cache/shaders/shaders.data", "d"), ("cache/outro.txt", "fica"),
            ("cache/pipelines/created-pipelines.bin", "lista"), ("cache/pipelines/blobs-x/b", "b"),
            ("cache-nvidia/a.nvph", "nv"),
            ("nativo/cache/pipelines/pc/created.bin", "lista"), ("nativo/cache/pipelines/pc/pipelines.bin", "p"), ("nativo/cache/dstorage/data.bin", "t"),
        ] {
            fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            fs::write(root.join(name), text).unwrap();
        }
    }

    #[test]
    fn making_again_keeps_the_lists_and_deleting_takes_only_shaders() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        installation(root);
        assert_eq!(look(root).classic, State::Made);
        clear(root, true).unwrap();
        assert_eq!(look(root).classic, State::Listed);
        assert!(root.join("nativo/cache/pipelines/pc/created.bin").is_file() && !root.join("nativo/cache/pipelines/pc/pipelines.bin").exists());
        clear(root, false).unwrap();
        assert_eq!(look(root).classic, State::Missing);
        for kept in ["saves.txt", "packs/a.pack", "cache/outro.txt", "nativo/cache/dstorage/data.bin", "ShinkaLauncher.exe"] {
            assert!(root.join(kept).is_file(), "{kept}");
        }
    }

    #[test]
    fn they_move_out_on_and_back_and_the_old_path_keeps_working() {
        let d = tempfile::tempdir().unwrap();
        let (root, a, b) = (d.path().join("jogo & 100%"), d.path().join("disco a"), d.path().join("disco b"));
        installation(&root);
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let before = look(&root);
        for to in [&a, &b] {
            relocate(&root, Some(to)).unwrap();
            assert!(is_link(&root.join("cache")) && to.join(FOLDER).join("nativo-cache/dstorage/data.bin").is_file());
            assert_eq!(fs::read_to_string(root.join("cache/shaders/shaders.data")).unwrap(), "d");
            let now = look(&root);
            assert_eq!((now.bytes(), now.launcher_bytes, now.classic, now.lost), (before.bytes(), before.launcher_bytes, State::Made, false));
        }
        assert!(!a.join(FOLDER).exists());
        relocate(&root, None).unwrap();
        assert!(!is_link(&root.join("cache")) && look(&root) == before && !b.join(FOLDER).exists());
    }

    #[test]
    fn a_new_installation_gets_its_place_before_any_shader_exists() {
        let d = tempfile::tempdir().unwrap();
        let (root, a, b) = (d.path().join("jogo"), d.path().join("a"), d.path().join("b"));
        for (p, name) in [(&root, own::PACKAGE), (&root, "nativo/ShinkaNativo.exe"), (&a, "x"), (&b, "x")] {
            fs::create_dir_all(p.join(name).parent().unwrap()).unwrap();
            fs::write(p.join(name), "x").unwrap();
        }
        let to = |place: Option<&PathBuf>| Plan { place: place.cloned(), ..Plan::default() };
        settle(&root, &to(None)).unwrap();
        assert!(!root.join("cache").exists());
        // Twice: a preparation that stopped starts again with the same answers.
        for _ in 0..2 {
            settle(&root, &to(Some(&a))).unwrap();
            fs::write(root.join("nativo/cache/novo"), "n").unwrap();
            assert!(a.join(FOLDER).join("nativo-cache/novo").is_file() && a.join(FOLDER).join("cache").is_dir());
        }
        // Another answer moves them, and the default brings them home.
        settle(&root, &to(Some(&b))).unwrap();
        assert!(b.join(FOLDER).join("nativo-cache/novo").is_file() && !a.join(FOLDER).exists());
        settle(&root, &to(None)).unwrap();
        assert!(!is_link(&root.join("nativo/cache")) && root.join("nativo/cache/novo").is_file());
        // Made again: the list stays, what was compiled goes.
        installation(&root);
        settle(&root, &Plan { fresh: true, ..Plan::default() }).unwrap();
        assert_eq!(look(&root).classic, State::Listed);
    }

    #[test]
    fn deleting_after_a_move_empties_the_new_place_and_survives_a_missing_disk() {
        let d = tempfile::tempdir().unwrap();
        let (root, a) = (d.path().join("jogo"), d.path().join("a"));
        installation(&root);
        fs::create_dir_all(&a).unwrap();
        relocate(&root, Some(&a)).unwrap();
        clear(&root, false).unwrap();
        assert!(is_link(&root.join("cache")) && !a.join(FOLDER).join("cache/shaders").exists() && a.join(FOLDER).join("cache/outro.txt").is_file());
        fs::rename(&a, d.path().join("desligado")).unwrap();
        assert!(look(&root).lost && relocate(&root, None).is_err() && clear(&root, true).is_err());
        clear(&root, false).unwrap();
        assert!(!look(&root).lost && !is_link(&root.join("cache")));
        assert!(d.path().join("desligado").join(FOLDER).join("cache/outro.txt").is_file());
    }

    #[test]
    fn a_place_that_does_not_serve_changes_nothing() {
        let d = tempfile::tempdir().unwrap();
        let (root, a) = (d.path().join("jogo"), d.path().join("a"));
        installation(&root);
        fs::create_dir_all(a.join(FOLDER).join("cache")).unwrap();
        for to in [root.join("packs"), a, d.path().join("não existe"), PathBuf::from(r"\\localhost\nada")] {
            assert!(relocate(&root, Some(&to)).is_err(), "{to:?}");
            assert!(!is_link(&root.join("cache")) && !is_link(&root.join("cache-nvidia")));
        }
        fs::remove_file(root.join(own::PACKAGE)).unwrap();
        assert!(clear(&root, false).is_err() && root.join("cache/shaders/shaders.data").is_file());
    }

    #[test]
    fn a_copy_to_another_disk_is_whole() {
        let d = tempfile::tempdir().unwrap();
        installation(d.path());
        let to = d.path().join("copia");
        copy(&d.path().join("cache"), &to).unwrap();
        assert_eq!(weight(&to), weight(&d.path().join("cache")));
        fs::write(to.join("outro.txt"), "Fica").unwrap();
        assert!(!same_bytes(&d.path().join("cache/outro.txt"), &to.join("outro.txt")).unwrap());
    }
}
