//! Saved games of other ports. They all keep the console's own format, `data/<title>/saves`, so a
//! folder can be found by its shape. Looking only reads names and dates; the copy is made by the
//! shared service, which checks it, and the original folder is never changed.
use super::prefs::same;
use anyhow::{Context, Result};
use larp_launcher::{discover, saves};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, UNIX_EPOCH},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The `saves` folder itself.
    pub path: PathBuf,
    /// The port it belongs to, or the name of its folder.
    pub port: String,
    pub games: usize,
    /// Seconds since 1970 of the newest file.
    pub modified: u64,
}

const NAMES: [(&str, &str); 11] = [
    ("shinka", "Shinka"),
    ("tequila", "Tequila"),
    ("suspect", "Suspect Native"),
    ("darner", "Darner"),
    ("hustler", "Hustler"),
    ("vodka", "Vodka"),
    ("frontier", "LARP Frontier"),
    ("more-better", "LarpMoreBetter"),
    ("morebetter", "LarpMoreBetter"),
    ("larp", "LARP"),
    ("native-vi", "Native-VI"),
];
/// Folders of Windows and of programs, where no port keeps anything.
pub(super) const SKIP: [&str; 9] = ["windows", "programdata", "program files", "program files (x86)", "recovery", "system volume information", "node_modules", "perflogs", "msocache"];
const PATIENCE: Duration = Duration::from_secs(10);

pub(super) fn port(holder: &Path) -> String {
    let last = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // The closest folder with a known name says it: "app.tequila.launcher/data".
    for dir in holder.ancestors().take(3) {
        let name = last(dir).to_lowercase();
        if let Some((_, port)) = NAMES.iter().find(|(key, _)| name.contains(key)) {
            return (*port).into();
        }
    }
    last(holder)
}

pub(super) fn folders(dir: &Path) -> impl Iterator<Item = PathBuf> {
    // A link is not a folder here: it could lead back to a place already seen.
    fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path())
}

fn measure(saves: &Path) -> (usize, u64) {
    let (mut games, mut newest, mut any, mut open) = (0, 0, false, vec![(saves.to_owned(), 0)]);
    while let Some((dir, depth)) = open.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && depth < 6 {
                games += usize::from(e.file_name().to_string_lossy().to_ascii_uppercase().starts_with("SARC"));
                open.push((e.path(), depth + 1));
            } else if kind.is_file() {
                any = true;
                let when = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
                newest = newest.max(when.map_or(0, |d| d.as_secs()));
            }
        }
    }
    (if any { games.max(1) } else { 0 }, newest)
}

fn probe(dir: &Path, seen: &mut HashSet<PathBuf>, out: &mut Vec<Found>) {
    for data in [dir.join("data"), dir.join("dados")] {
        if !fs::symlink_metadata(&data).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        for title in folders(&data).filter(|t| t.file_name().is_some_and(|n| discover::valid_title_id(&n.to_string_lossy()))) {
            let saves = title.join("saves");
            let Ok(real) = saves.canonicalize() else { continue };
            if !seen.insert(real) {
                continue;
            }
            let (games, modified) = measure(&saves);
            if games > 0 {
                out.push(Found { path: saves, port: port(dir), games, modified });
            }
        }
    }
}

pub(super) fn drives() -> Vec<PathBuf> {
    use windows::{Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives}, core::HSTRING};
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| format!("{}:\\", char::from(b'A' + i)))
        // Only disks inside the PC: a network place could take minutes to answer.
        .filter(|d| unsafe { GetDriveTypeW(&HSTRING::from(d.as_str())) } == 3)
        .map(PathBuf::from)
        .collect()
}

/// Every folder with saved games in the places where ports live, the newest first.
pub fn search(own: &Path, game: Option<&Path>) -> Vec<Found> {
    search_in(own, usual(own, game))
}

/// The places where ports live, the likeliest first.
pub fn usual(own: &Path, game: Option<&Path>) -> Vec<(PathBuf, u8)> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut places: Vec<(PathBuf, u8)> = ["LOCALAPPDATA", "APPDATA"].into_iter().filter_map(var).map(|p| (p, 2)).collect();
    places.extend([own.parent(), game.and_then(Path::parent), game].into_iter().flatten().map(|p| (p.to_owned(), 2)));
    if let Some(home) = var("USERPROFILE") {
        places.extend(["Desktop", "Documents", "Downloads", "Saved Games"].map(|d| (home.join(d), 2)));
    }
    places.extend(drives().into_iter().map(|d| (d, 3)));
    places
}

fn search_in(own: &Path, places: Vec<(PathBuf, u8)>) -> Vec<Found> {
    let (mut seen, mut out) = (HashSet::new(), Vec::new());
    walk(own, places, &mut |dir| probe(dir, &mut seen, &mut out));
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.path.cmp(&b.path)));
    out
}

/// Visits the folders of these places for a few seconds, without Shinka's own and the ones of Windows.
pub(super) fn walk(own: &Path, places: Vec<(PathBuf, u8)>, visit: &mut dyn FnMut(&Path)) {
    let end = Instant::now() + PATIENCE;
    let mut walked = HashSet::new();
    for (place, depth) in places {
        let mut level = vec![place];
        for step in 0..=depth {
            let mut next = Vec::new();
            for dir in level {
                if Instant::now() > end {
                    break;
                }
                if same(&dir, own) {
                    continue;
                }
                visit(&dir);
                if step < depth && walked.insert((dir.clone(), depth - step)) {
                    next.extend(folders(&dir).filter(|d| {
                        let name = d.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                        !name.starts_with(['$', '.']) && !SKIP.contains(&name.as_str())
                    }));
                }
            }
            level = next;
        }
    }
}

/// Whether a folder the user chose has saved games in a layout the copy understands.
pub fn recognise(folder: &Path) -> Result<Found> {
    let mut out = Vec::new();
    probe(folder, &mut HashSet::new(), &mut out);
    if let Some(found) = out.into_iter().max_by_key(|f| f.modified) {
        return Ok(found);
    }
    let known = saves::infer_title_id(folder).is_some();
    let (games, modified) = measure(folder);
    (known && games > 0)
        .then(|| Found { path: folder.to_owned(), port: port(folder), games, modified })
        .context("Esta pasta não tem jogos salvos que o Shinka reconheça. Escolha a pasta do outro port, ou a pasta saves dele.")
}

/// Copies the saved games into Shinka's own folder. What is there already is kept in a backup.
pub fn bring(root: &Path, game: &Path, from: &Path) -> Result<()> {
    let title = saves::import_title_id(&discover::title_id(root, Some(game)), from)?;
    saves::import_saves(root, &title, from, false).context("Os jogos salvos não puderam ser copiados")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fixture;

    const SLOT: &str = "saves/0009000000000001/00000000-0000-0000-0000-00001a2b3c4d";

    fn port_at(root: &Path) {
        for (slot, text) in [("SARC0000~a", "um"), ("SARC0015~b", "dois"), ("Player~c", "perfil")] {
            let dir = root.join("1A2B3C4D").join(SLOT).join(slot);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("dados.bin"), text).unwrap();
        }
    }

    #[test]
    fn saves_of_other_ports_are_found_by_their_shape_and_copied() {
        let dir = tempfile::tempdir().unwrap();
        let (own, local, game) = (dir.path().join("Shinka"), dir.path().join("Local"), dir.path().join("jogo"));
        fs::create_dir_all(&own).unwrap();
        fixture::source(&game);
        port_at(&local.join("app.tequila.launcher/data"));
        port_at(&local.join("suspect-native/data"));
        port_at(&dir.path().join("Outro/nativo/dados"));
        port_at(&own.join("data"));
        fs::create_dir_all(local.join("vazio/data/1A2B3C4D/saves")).unwrap();
        fs::create_dir_all(local.join("larp/dxcache")).unwrap();
        let before = fixture::listing(&local);
        let found = search_in(&own, vec![(local.clone(), 2), (dir.path().to_owned(), 2)]);
        let mut ports: Vec<_> = found.iter().map(|f| (f.port.as_str(), f.games)).collect();
        ports.sort_unstable();
        assert_eq!(ports, [("Suspect Native", 2), ("Tequila", 2), ("nativo", 2)]);

        fs::remove_dir_all(own.join("data")).unwrap();
        let from = found.iter().find(|f| f.port == "Tequila").unwrap();
        bring(&own.canonicalize().unwrap(), &game, &from.path).unwrap();
        assert_eq!(fs::read(own.join("data/1A2B3C4D").join(SLOT).join("SARC0015~b/dados.bin")).unwrap(), b"dois");
        fixture::assert_unchanged(&local, &before);
    }

    #[test]
    fn a_chosen_folder_is_recognised_at_any_level() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Darner");
        port_at(&root.join("data"));
        for folder in ["", "data/1A2B3C4D", "data/1A2B3C4D/saves"] {
            assert_eq!(recognise(&root.join(folder)).unwrap().games, 2, "{folder}");
        }
        fs::create_dir_all(dir.path().join("fotos")).unwrap();
        fs::write(dir.path().join("fotos/a.txt"), "x").unwrap();
        assert!(recognise(&dir.path().join("fotos")).is_err());
    }
}
