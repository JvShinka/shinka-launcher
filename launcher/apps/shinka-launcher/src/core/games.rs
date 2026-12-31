//! The person's own copy of the game: the folder with `game_scarlett_master.exe` and the .rpf files.
//! Looking only reads names. Nothing in that folder is ever changed, and nothing about it leaves the PC.
use super::{
    ports::{SKIP, drives, folders},
    prefs::same,
};
use larp_launcher::native_setup::{self, RETAIL_SOURCE_EXE, SOURCE_EXE, SourceIncomplete};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// The file that says a folder is the game.
pub const EXE: &str = RETAIL_SOURCE_EXE;
const PATIENCE: Duration = Duration::from_secs(20);

/// A folder and how many levels below it are looked at.
pub type Place = (PathBuf, u8);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub path: PathBuf,
    /// Why it cannot be used: a copy that was not extracted to the end, for example.
    pub problem: Option<String>,
}

/// What is wrong with a folder, in words for the person.
pub fn why(e: &anyhow::Error) -> String {
    let Some(gone) = e.downcast_ref::<SourceIncomplete>() else {
        return format!("Não foi possível ler esta pasta. Detalhe: {e:#}");
    };
    if gone.missing.is_empty() || gone.missing.iter().any(|m| m.starts_with(EXE)) {
        return format!("Não encontrei o {EXE} nesta pasta. Escolha a pasta do jogo, a que tem esse arquivo e os .rpf.");
    }
    let names: Vec<_> = gone.missing.iter().map(|m| m.replace("content archives (.rpf)", "os arquivos .rpf").replace("texture archives (.ttpf)", "as texturas (.ttpf)")).collect();
    format!("O jogo está nesta pasta, mas incompleto. Falta: {}. Extraia ou copie o jogo de novo.", names.join(", "))
}

/// The places where a game folder usually is, the likeliest first.
pub fn usual(own: &Path) -> Vec<Place> {
    let mut places: Vec<Place> = own.parent().map(|p| (p.to_owned(), 2)).into_iter().collect();
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        places.extend(["Desktop", "Downloads", "Documents"].map(|d| (home.join(d), 3)));
    }
    places.extend(drives().into_iter().map(|d| (d, 3)));
    places
}

/// Every game folder in these places. The ones that can be used come first.
pub fn search(own: &Path, places: &[Place]) -> Vec<Seen> {
    let end = Instant::now() + PATIENCE;
    let (mut out, mut known, mut walked) = (Vec::new(), HashSet::new(), HashSet::new());
    for (place, depth) in places {
        let mut level = vec![place.clone()];
        for step in 0..=*depth {
            let mut next = Vec::new();
            for dir in level {
                if Instant::now() > end {
                    break;
                }
                if same(&dir, own) {
                    continue;
                }
                if [EXE, SOURCE_EXE].iter().any(|n| dir.join(n).is_file()) {
                    if known.insert(dir.canonicalize().unwrap_or_else(|_| dir.clone())) {
                        out.push(Seen { problem: native_setup::inspect_source(&dir).err().map(|e| why(&e)), path: dir });
                    }
                    // Nothing else is inside a game folder.
                    continue;
                }
                if step < *depth && walked.insert((dir.clone(), depth - step)) {
                    next.extend(folders(&dir).filter(|d| {
                        let name = d.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                        // Some keep their games among the programs.
                        !name.starts_with(['$', '.']) && (name.starts_with("program files") || !SKIP.contains(&name.as_str()))
                    }));
                }
            }
            level = next;
        }
    }
    out.sort_by_key(|s| s.problem.is_some());
    out
}

/// The folder a prepared installation reads the game from, when the game is no longer there.
pub fn lost(root: &Path) -> Option<PathBuf> {
    let dir = native_setup::recorded_source(root)?;
    native_setup::source_files(&dir).is_err().then_some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fixture;
    use std::fs;

    #[test]
    fn the_game_is_found_by_its_files_whatever_the_folder_is_called() {
        let dir = tempfile::tempdir().unwrap();
        let own = dir.path().join("Shinka");
        fixture::source(&own);
        let (whole, half, deep) = (dir.path().join("Jogos/qualquer nome"), dir.path().join("Baixados/pela metade"), dir.path().join("a/b/c/d/longe"));
        fixture::source(&whole);
        fs::rename(whole.join("scarlett.exe"), whole.join(EXE)).unwrap();
        fixture::source(&deep);
        fs::create_dir_all(&half).unwrap();
        fs::write(half.join(EXE), "title code").unwrap();
        fixture::source(&dir.path().join("Windows/jogo"));
        let before = fixture::listing(dir.path());
        let found = search(&own, &[(dir.path().to_owned(), 2), (dir.path().join("Jogos"), 2)]);
        assert_eq!(found.iter().map(|s| s.path.clone()).collect::<Vec<_>>(), [whole, half]);
        assert_eq!(found[0].problem, None);
        assert!(found[1].problem.as_ref().unwrap().contains("shaders.rpf"), "{found:?}");
        assert!(search(&own, &[(dir.path().join("nada"), 3)]).is_empty());
        fixture::assert_unchanged(dir.path(), &before);
    }

    #[test]
    fn a_folder_without_the_game_says_which_file_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let said = |d: &Path| why(&native_setup::inspect_source(d).unwrap_err());
        assert!(said(dir.path()).contains(EXE));
        assert!(said(&dir.path().join("não existe")).contains(EXE));
        fixture::source(dir.path());
        fs::remove_file(dir.path().join("data/a.ttpf")).unwrap();
        assert!(said(dir.path()).contains("as texturas (.ttpf)"));
    }

    #[test]
    fn a_game_that_moved_after_the_preparation_is_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let (root, game) = (dir.path().join("Shinka"), dir.path().join("jogo"));
        fixture::source(&game);
        fixture::prepared(&root);
        assert_eq!(lost(&root), None, "sem pasta anotada não há o que perder");
        fixture::prepared_with(&root, b"executavel", Some(&game));
        assert_eq!(lost(&root), None);
        fs::rename(&game, dir.path().join("outro lugar")).unwrap();
        assert_eq!(lost(&root), Some(game));
    }

    /// Reads the real disks: `cargo test -- --ignored the_disks_of_this_pc --nocapture`.
    #[test]
    #[ignore = "lê os discos deste PC"]
    fn the_disks_of_this_pc() {
        let start = Instant::now();
        let found = search(Path::new("C:\\nenhum"), &usual(Path::new("C:\\nenhum\\x")));
        println!("{} ms, {found:#?}", start.elapsed().as_millis());
    }
}
