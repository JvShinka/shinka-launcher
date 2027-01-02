//! Mods of the native engine: the `.asi` and `.dll` files of `nativo\mods`, which it loads by itself.
//! The ones in `disabled` are kept and never loaded.
use super::native::FOLDER;
use anyhow::{Context, Result, bail, ensure};
use larp_launcher::{
    mods::{ModEntry, ModInventory, ModKind, move_no_replace, pe, router, safe_rel_path, vise},
    no_link,
};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

const OFF: &str = "disabled";
const MAX_FILES: usize = 4_000;
const MAX_BYTES: u64 = 2 << 30;
/// Programs and scripts never come with a mod, and the other two are the engine's own.
const NEVER: [&str; 11] = ["exe", "msi", "bat", "cmd", "ps1", "vbs", "js", "scr", "com", "reg", "lnk"];
const OWN: [&str; 2] = ["load-order.txt", "all-off.txt"];

pub fn folder(root: &Path) -> PathBuf {
    root.join(FOLDER).join("mods")
}

fn ext(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn is_mod(path: &Path) -> bool {
    matches!(ext(path).as_str(), "asi" | "dll")
}

pub fn scan(root: &Path) -> ModInventory {
    let dir = folder(root);
    let mut mods = Vec::new();
    for (at, enabled) in [(dir.clone(), true), (dir.join(OFF), false)] {
        for path in fs::read_dir(at).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && is_mod(p)) {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            mods.push(ModEntry {
                id: format!("nativo:{}{}", name.to_lowercase(), if enabled { "" } else { ":off" }),
                kind: if ext(&path) == "asi" { ModKind::AsiPlugin } else { ModKind::NativeDll },
                enabled,
                display_dir: if enabled { r"nativo\mods\" } else { r"nativo\mods\disabled\" }.into(),
                loader: String::new(),
                size_bytes: path.metadata().map_or(0, |m| m.len()),
                file_count: 1,
                description: String::new(),
                sha256_prefix: None,
                protected: false,
                shadowed_by: None,
                dual_copy: false,
                is_dir: false,
                name,
                path,
            });
        }
    }
    mods.sort_by_key(|m| m.name.to_lowercase());
    ModInventory { mods, ..Default::default() }
}

/// A file of the list, when it is still in its place.
fn listed<'a>(root: &Path, entry: &'a ModEntry) -> Result<&'a Path> {
    let dir = folder(root);
    let name = entry.path.file_name().context("Mod sem nome")?;
    let place = if entry.enabled { dir.join(name) } else { dir.join(OFF).join(name) };
    ensure!(entry.path == place && place.is_file(), "O arquivo do mod não está mais na pasta");
    no_link(&place)?;
    Ok(&entry.path)
}

pub fn toggle(root: &Path, entry: &ModEntry) -> Result<()> {
    let from = listed(root, entry)?;
    let name = from.file_name().context("Mod sem nome")?;
    let to = if entry.enabled { folder(root).join(OFF) } else { folder(root) };
    fs::create_dir_all(&to)?;
    ensure!(!to.join(name).exists(), "Já existe um {} na outra pasta", entry.name);
    move_no_replace(from, &to.join(name))
}

pub fn remove(root: &Path, entry: &ModEntry) -> Result<()> {
    fs::remove_file(listed(root, entry)?).context("O arquivo do mod não pôde ser excluído")
}

/// Brings a mod from a file, a folder or a ZIP. Returns the names of the mods that came in.
pub fn import(root: &Path, from: &Path) -> Result<Vec<String>> {
    no_link(from)?;
    let files = if from.is_dir() {
        ensure!(!root.starts_with(from) && !from.starts_with(root), "Escolha uma pasta fora da pasta do Shinka");
        let mut out = Vec::new();
        walk(from, from, &mut out, &mut 0)?;
        out
    } else if ext(from) == "zip" {
        ensure!(!vise::is_vise_bundle_zip(from), "O VISE é do motor normal. O render nativo não usa.");
        unpack(from)?
    } else {
        ensure!(is_mod(from), "O render nativo usa mods .asi e .dll, soltos, em pasta ou em ZIP");
        ensure!(from.metadata()?.len() <= MAX_BYTES, "Este arquivo é grande demais para um mod");
        vec![(PathBuf::from(from.file_name().context("Arquivo sem nome")?), fs::read(from)?)]
    };
    // The mods are the files nearest to the top. What comes beside them keeps its place.
    let base = files
        .iter()
        .filter(|(p, _)| is_mod(p))
        .map(|(p, _)| p.parent().unwrap_or(Path::new("")).to_owned())
        .min_by_key(|p| p.components().count())
        .context("Nenhum mod .asi ou .dll aqui dentro")?;
    let dir = folder(root);
    let (mut names, mut plan) = (Vec::new(), Vec::new());
    for (path, bytes) in &files {
        let Ok(rel) = path.strip_prefix(&base) else { continue };
        let name = rel.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).unwrap_or_default();
        if NEVER.contains(&ext(rel).as_str()) || OWN.contains(&name.as_str()) || first == OFF {
            continue;
        }
        let top = rel.components().count() == 1;
        if is_mod(rel) {
            ensure!(router::protected_engine_reason(&name).is_none(), "{name} é um arquivo do motor e não pode vir de um mod");
            pe::validate_x64_dll_bytes(bytes).with_context(|| format!("{name} não é uma biblioteca de 64 bits do Windows"))?;
            ensure!(!dir.join(rel).exists() && !(top && dir.join(OFF).join(rel).exists()), "{name} já está instalado. Exclua o atual antes de importar outro.");
            if top {
                names.push(rel.to_string_lossy().into_owned());
            }
        } else if dir.join(rel).exists() {
            // Settings the person already changed stay.
            continue;
        }
        plan.push((dir.join(rel), bytes));
    }
    let mut written = Vec::new();
    let result = plan.iter().try_for_each(|(to, bytes)| {
        let parent = to.parent().context("Mod sem pasta")?;
        fs::create_dir_all(parent)?;
        no_link(parent)?;
        written.push(to);
        fs::write(to, bytes).with_context(|| format!("{} não pôde ser gravado", to.display()))
    });
    if let Err(e) = result {
        for path in written {
            let _ = fs::remove_file(path);
        }
        return Err(e);
    }
    Ok(names)
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>, total: &mut u64) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        no_link(&path)?;
        if path.is_dir() {
            walk(&path, base, out, total)?;
        } else {
            *total += path.metadata()?.len();
            ensure!(out.len() < MAX_FILES && *total <= MAX_BYTES, "Esta pasta é grande demais para um mod. Escolha só a pasta do mod.");
            out.push((safe_rel_path(path.strip_prefix(base)?)?, fs::read(&path)?));
        }
    }
    Ok(())
}

fn unpack(from: &Path) -> Result<Vec<(PathBuf, Vec<u8>)>> {
    let mut zip = zip::ZipArchive::new(fs::File::open(from)?).context("Este ZIP está danificado ou não é um ZIP")?;
    ensure!(zip.len() <= MAX_FILES, "Este ZIP tem arquivos demais para um mod");
    let (mut out, mut total) = (Vec::new(), 0);
    for n in 0..zip.len() {
        let entry = zip.by_index(n)?;
        if entry.is_symlink() {
            bail!("Este ZIP tem um atalho dentro dele e foi recusado");
        }
        if !entry.is_file() {
            continue;
        }
        let rel = safe_rel_path(&entry.enclosed_name().context("Este ZIP tenta gravar fora da pasta e foi recusado")?)?;
        let size = entry.size();
        total += size;
        ensure!(total <= MAX_BYTES, "Este ZIP é grande demais para um mod");
        let mut bytes = Vec::new();
        entry.take(size + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 == size, "Este ZIP está danificado");
        out.push((rel, bytes));
    }
    Ok(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    /// A real 64-bit library of Windows, the only kind the check lets in.
    pub fn library() -> Vec<u8> {
        fs::read(r"C:\Windows\System32\version.dll").unwrap()
    }

    pub fn zip_of(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn a_zip_brings_the_mod_with_its_files_and_no_program() {
        let dir = tempfile::tempdir().unwrap();
        let (root, from, dll) = (dir.path().join("Shinka"), dir.path().join("mod.zip"), library());
        zip_of(&from, &[("Pacote/Menu.asi", &dll), ("Pacote/menu.ini", b"novo"), ("Pacote/Dados/a.bin", b"a"), ("Pacote/instalar.exe", b"x"), ("Pacote/all-off.txt", b""), ("leia.txt", b"x")]);
        fs::create_dir_all(folder(&root)).unwrap();
        fs::write(folder(&root).join("menu.ini"), "da pessoa").unwrap();
        assert_eq!(import(&root, &from).unwrap(), ["Menu.asi"]);
        let at = folder(&root);
        assert!(at.join("Dados/a.bin").is_file());
        for gone in ["instalar.exe", "all-off.txt", "leia.txt"] {
            assert!(!at.join(gone).exists(), "{gone}");
        }
        assert_eq!(fs::read_to_string(at.join("menu.ini")).unwrap(), "da pessoa");
        assert!(import(&root, &from).unwrap_err().to_string().contains("já está instalado"));

        let entry = scan(&root).mods.remove(0);
        assert!(entry.enabled);
        toggle(&root, &entry).unwrap();
        assert!(toggle(&root, &entry).is_err(), "it moved");
        let entry = scan(&root).mods.remove(0);
        assert!(!entry.enabled && at.join("disabled/Menu.asi").is_file());
        remove(&root, &entry).unwrap();
        assert!(scan(&root).mods.is_empty());
    }

    #[test]
    fn what_is_not_a_mod_is_refused_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (root, dll) = (dir.path().join("Shinka"), library());
        let zips: [(&str, &[(&str, &[u8])]); 4] = [
            ("falso.zip", &[("a.asi", b"texto")]),
            ("motor.zip", &[("sl.interposer.dll", &dll)]),
            ("vazio.zip", &[("leia.txt", b"x")]),
            ("fora.zip", &[("../../a.asi", &dll)]),
        ];
        for (name, files) in zips {
            let from = dir.path().join(name);
            zip_of(&from, files);
            assert!(import(&root, &from).is_err(), "{name}");
        }
        let text = dir.path().join("nota.txt");
        fs::write(&text, "x").unwrap();
        assert!(import(&root, &text).is_err());
        assert!(!folder(&root).exists());
    }
}
