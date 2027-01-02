//! Mods and saved games of the engine in use. Each engine has its own folder for both.
use super::{native, native_mods, ports};
use anyhow::{Context, Result, anyhow, ensure};
use larp_launcher::{
    discover,
    mods::{ModEntry, ModInventory, inventory, router, vise},
    saves,
    updater::HttpClient,
};
use larp_settings::lmb_config::LmbConfig;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- mods

pub fn mods(root: &Path, cfg: &LmbConfig, native: bool) -> ModInventory {
    if native { native_mods::scan(root) } else { inventory::scan(root, cfg, None) }
}

pub fn toggle(root: &Path, entry: &ModEntry, native: bool) -> Result<()> {
    if native { native_mods::toggle(root, entry) } else { inventory::toggle_mod(root, entry).map(drop).map_err(plain) }
}

pub fn remove(root: &Path, entry: &ModEntry, native: bool) -> Result<()> {
    if native { native_mods::remove(root, entry) } else { inventory::remove_mod(root, entry).map_err(plain) }
}

/// Brings mods in and says what came.
pub fn import(root: &Path, from: &Path, cfg: &LmbConfig, native: bool) -> Result<String> {
    if native {
        return Ok(format!("Instalado: {}.", native_mods::import(root, from)?.join(", ")));
    }
    let done = router::import_paths(root, &[from.to_owned()], cfg).map_err(plain)?;
    ensure!(!done.installed.is_empty(), "Nenhum mod entrou: o que veio já existe ou não é aceito");
    let names: Vec<_> = done.installed.iter().map(|i| i.name.as_str()).collect();
    let mut text = format!("Instalado: {}.", names.join(", "));
    if !done.warnings.is_empty() {
        text += &format!(" {} não entrou.", super::super::app::plural(done.warnings.len(), "arquivo", "arquivos"));
    }
    if done.needs_vise_hint {
        text += " Ele precisa do VISE para funcionar.";
    }
    Ok(text)
}

/// Always from the author's own page, whatever address the settings file names.
pub fn install_vise(root: &Path, cfg: &LmbConfig, client: &dyn HttpClient) -> Result<String> {
    let mut cfg = cfg.clone();
    cfg.mods.vise_release_url.clear();
    let done = vise::install_vise_online(root, &cfg, client, None).map_err(plain)?;
    Ok(format!("VISE {} instalado.", done.version))
}

pub fn undo_vise(root: &Path, cfg: &LmbConfig) -> Result<String> {
    vise::rollback_vise(root, cfg).map(|v| format!("O VISE voltou à versão {v}.")).map_err(plain)
}

pub fn switch_vise(root: &Path, on: bool) -> Result<String> {
    vise::toggle_vise_master(root, on).map_err(plain)?;
    Ok(if on { "VISE ligado." } else { "VISE desligado." }.into())
}

pub fn switch_vise_menu(root: &Path, on: bool) -> Result<String> {
    vise::toggle_vise_menu(root, on).map_err(plain)?;
    Ok(if on { "Menu do VISE ligado." } else { "Menu do VISE desligado." }.into())
}

// ---------------------------------------------------------------- saves

/// Where the saves of an engine are, inside the installation, and the folder of the game there.
fn home(root: &Path, native: bool) -> (&'static str, String) {
    if native { (native::DATA, native::TITLE.into()) } else { (saves::HOME, discover::title_id(root, None)) }
}

pub fn backups(root: &Path, native: bool) -> Vec<PathBuf> {
    let (home, title) = home(root, native);
    saves::list_backups_in(root, home, &title).unwrap_or_default()
}

pub fn back_up(root: &Path, native: bool) -> Result<Option<PathBuf>> {
    let (home, title) = home(root, native);
    saves::backup_now_in(root, home, &title).map_err(plain)
}

/// The saves go back to that copy. The current ones get a copy first.
pub fn restore(root: &Path, from: &Path, native: bool) -> Result<String> {
    let (home, title) = home(root, native);
    let done = saves::restore_backup_in(root, home, &title, from).map_err(plain)?;
    Ok(said("Cópia restaurada", done.backup_dir.as_deref()))
}

/// Brings saves from a folder or a ZIP. The ones with the same name are replaced, after a copy of everything.
pub fn bring(root: &Path, from: &Path, native: bool) -> Result<String> {
    let (home, title) = home(root, native);
    let (source, title) = if from.is_dir() {
        let found = ports::recognise(from)?;
        let title = saves::import_title_id(&title, &found.path).map_err(plain)?;
        (found.path, title)
    } else {
        // Anything could be in a ZIP, so it must say that it is this game's.
        let inside = saves::infer_title_id(from).context("Este ZIP não tem jogos salvos que o Shinka reconheça. Ele precisa ter a pasta com o código do jogo e a pasta saves dentro dela.")?;
        let title = saves::import_title_id(&title, from).map_err(plain)?;
        ensure!(inside.eq_ignore_ascii_case(&title), "Os jogos salvos deste ZIP são de outro jogo");
        (from.to_owned(), title)
    };
    if native {
        // Otherwise the first start would find the folder there and leave out the rest of it.
        native::seed(root)?;
    }
    let done = saves::import_saves_in(root, home, &title, &source, false).map_err(plain)?;
    ensure!(done.copied_files > 0, "Nenhum jogo salvo foi encontrado aí dentro");
    Ok(said("Jogos salvos importados", done.backup_dir.as_deref()))
}

fn said(what: &str, before: Option<&Path>) -> String {
    match before.and_then(Path::file_name) {
        Some(name) => format!("{what}. Os que estavam aqui ficaram na cópia {}.", name.to_string_lossy()),
        None => format!("{what}."),
    }
}

// ---------------------------------------------------------------- words

/// The shared services speak English. The reasons a person may meet are said in Portuguese.
fn plain(e: anyhow::Error) -> anyhow::Error {
    const KNOWN: [(&str, &str); 19] = [
        ("Another launch or save is in progress", "Outra operação está usando os jogos salvos. Espere terminar."),
        ("Your saves are unchanged", "Não foi possível trocar os jogos salvos. Os seus continuam como estavam."),
        ("stopped partway", "A troca parou no meio. O Shinka termina de desfazer no próximo início, e os seus jogos salvos estão guardados."),
        ("same directory", "Esta já é a pasta de jogos salvos em uso."),
        ("already in the launcher's save folder", "Esta já é a pasta de jogos salvos em uso."),
        ("contains the launcher's own saves", "Esta pasta contém os jogos salvos do próprio Shinka. Escolha a pasta de onde eles devem vir."),
        ("Select your game folder first", "O Shinka ainda não sabe qual é o jogo. Escolha a pasta do jogo antes."),
        ("has no save files", "Esta cópia está vazia."),
        ("Cannot read this backup", "Esta cópia não pôde ser lida."),
        ("larger than", "Há um arquivo grande demais para ser um jogo salvo."),
        ("Invalid or corrupt .zip", "Este ZIP está danificado ou não é um ZIP."),
        ("SHA-256", "O arquivo baixado do VISE não pôde ser conferido, então nada foi instalado."),
        ("HTML release fallback both failed", "Não foi possível falar com a página do VISE. Confira a internet."),
        ("Failed to download", "O VISE não pôde ser baixado. Confira a internet."),
        ("No supported mod files", "Nenhum mod que o motor normal aceite foi encontrado aí dentro."),
        ("Unsupported file type", "Este tipo de arquivo não é um mod que o motor normal aceite."),
        ("Refusing to install executable", "Programas e scripts não são instalados pelo Shinka."),
        ("protected engine", "Este arquivo é do motor do jogo e não pode vir de um mod."),
        ("No previous VISE version", "Não há uma versão anterior do VISE guardada."),
    ];
    let text = format!("{e:#}");
    match KNOWN.iter().find(|(said, _)| text.contains(said)) {
        Some((_, words)) => anyhow!("{words}"),
        None => e,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{fixture, native_mods::tests::zip_of};
    use std::fs;

    const SLOT: &str = "saves/0009000000000001/jogo";

    fn save(title: &Path, text: &str) {
        fs::create_dir_all(title.join(SLOT)).unwrap();
        fs::write(title.join(SLOT).join("a.bin"), text).unwrap();
    }
    fn now(title: &Path) -> String {
        fs::read_to_string(title.join(SLOT).join("a.bin")).unwrap()
    }

    #[test]
    fn each_engine_restores_and_imports_only_its_own_saves() {
        for native in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("Shinka");
            fixture::prepared(&root);
            let root = larp_launcher::resolved_root(&root).unwrap();
            let (classic, other) = (root.join("data").join(native::TITLE), root.join(native::DATA).join(native::TITLE));
            save(&classic, "classico");
            save(&other, "nativo");
            let (mine, theirs) = if native { (&other, &classic) } else { (&classic, &other) };
            let before = fixture::listing(theirs);

            let copy = back_up(&root, native).unwrap().unwrap();
            assert!(copy.starts_with(mine));
            save(mine, "depois");
            let text = restore(&root, &copy, native).unwrap();
            assert!(text.contains("ficaram na cópia"), "{text}");
            assert_eq!(now(mine), if native { "nativo" } else { "classico" });
            // What was there before the restore is kept as well.
            let kept = backups(&root, native);
            assert!(kept.iter().any(|b| fs::read_to_string(b.join("0009000000000001/jogo/a.bin")).unwrap() == "depois"), "{kept:?}");

            let port = dir.path().join("Outro/data").join(native::TITLE);
            save(&port, "de outro port");
            let from = fixture::listing(&port);
            bring(&root, &dir.path().join("Outro"), native).unwrap();
            assert_eq!(now(mine), "de outro port");
            fixture::assert_unchanged(&port, &from);

            let zip = dir.path().join("saves.zip");
            zip_of(&zip, &[(&format!("data/{}/{SLOT}/a.bin", native::TITLE), b"do zip")]);
            bring(&root, &zip, native).unwrap();
            assert_eq!(now(mine), "do zip");
            for (name, inside) in [("fotos.zip", "fotos/a.bin".to_owned()), ("alheio.zip", format!("data/1A2B3C4D/{SLOT}/a.bin"))] {
                let zip = dir.path().join(name);
                zip_of(&zip, &[(&inside, b"x")]);
                assert!(bring(&root, &zip, native).is_err(), "{name}");
            }
            assert_eq!(now(mine), "do zip");
            assert!(restore(&root, &port, native).is_err(), "only Shinka's own copies");
            fixture::assert_unchanged(theirs, &before);
        }
    }

    #[test]
    fn an_import_before_the_first_native_match_keeps_the_rest_of_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Shinka");
        fixture::prepared(&root);
        let root = larp_launcher::resolved_root(&root).unwrap();
        let classic = root.join("data").join(native::TITLE);
        save(&classic, "classico");
        fs::create_dir_all(classic.join("storage")).unwrap();
        fs::write(classic.join("storage/b"), "b").unwrap();
        let port = dir.path().join("Outro/data").join(native::TITLE);
        save(&port, "novo");
        bring(&root, &dir.path().join("Outro"), true).unwrap();
        let own = root.join(native::DATA).join(native::TITLE);
        assert_eq!((now(&own).as_str(), now(&classic).as_str()), ("novo", "classico"));
        assert!(own.join("storage/b").is_file());
        assert_eq!(backups(&root, true).len(), 1);
    }
}
