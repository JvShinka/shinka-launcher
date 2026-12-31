//! The makers' libraries that Shinka uses: which ones, from where, and whether the files here are the
//! ones the makers published. The files come from the official package, brought by the user or by
//! `fetch`, and only those with the expected SHA-256 are taken from it.
use super::{guard::Permit, pe, update::hash};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    fs,
    io::Read,
    path::{Component as Part, Path, PathBuf},
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Debug, Deserialize)]
pub struct Catalog {
    pub schema: u32,
    pub components: Vec<Component>,
}

#[derive(Debug, Deserialize)]
pub struct Component {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub version: String,
    pub arch: String,
    pub optional: bool,
    pub needs: String,
    pub licence: String,
    pub redistribution: String,
    /// The maker's own page, opened in the browser.
    pub source: String,
    pub files: Vec<Wanted>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Wanted {
    pub path: String,
    pub bytes: u64,
    pub version: String,
    pub sha256: String,
    /// Empty when the maker does not sign the file.
    pub signer: String,
}

/// Part of the program, so it cannot be changed without changing the program.
pub static CATALOG: LazyLock<Catalog> =
    LazyLock::new(|| {
        let catalog: Catalog = serde_json::from_str(include_str!("../../component-catalog.json")).expect("component catalog");
        assert_eq!(catalog.schema, 1);
        catalog
    });

pub fn find(id: &str) -> Option<&'static Component> {
    CATALOG.components.iter().find(|c| c.id == id)
}

/// Pages the launcher may open in the browser: the makers' own, and the releases of the repository that
/// publishes this copy of Shinka. Any other address is refused, even on GitHub.
pub fn official(url: &str, repository: &str) -> bool {
    let releases = format!("https://github.com/{repository}/releases");
    let ours = super::update::valid(repository) && (url == issue_page(repository) || url.strip_prefix(&releases).is_some_and(|rest| rest.is_empty() || (rest.starts_with('/') && !rest.contains(".."))));
    ours || url == VC_PAGE
        || CATALOG.components.iter().any(|c| c.source == url)
        || [0x10de, 0x1002, 0x8086].iter().any(|v| super::preflight::driver_page(*v) == Some(url))
}

/// Where a person writes to the developer. The page is public and nothing is filled in for them.
pub fn issue_page(repository: &str) -> String {
    format!("https://github.com/{repository}/issues/new")
}

pub const VC_PAGE: &str = "https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileState {
    Absent,
    /// The published file, byte by byte.
    Intact,
    /// Another version, with a valid signature of the same maker.
    Other,
    /// Neither the published file nor one signed by its maker.
    Altered(String),
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub id: &'static str,
    pub files: Vec<FileState>,
}

impl Seen {
    /// What the whole component is worth: its worst file.
    pub fn state(&self) -> FileState {
        let rank = |f: &FileState| match f {
            FileState::Altered(_) => 3,
            FileState::Absent => 2,
            FileState::Other => 1,
            FileState::Intact => 0,
        };
        self.files.iter().max_by_key(|f| rank(f)).cloned().unwrap_or(FileState::Absent)
    }
}

pub type Signer<'a> = &'a dyn Fn(&Path) -> Result<String>;

/// The signature as Windows sees it, without asking the network.
pub fn signature(path: &Path) -> Result<String> {
    larp_launcher::signer_name(path)
}

fn examine(path: &Path, wanted: &Wanted, signer: Signer) -> FileState {
    let Ok(meta) = fs::symlink_metadata(path) else { return FileState::Absent };
    if !meta.is_file() {
        return FileState::Altered("não é um arquivo comum".into());
    }
    if meta.len() == wanted.bytes && hash(path).is_ok_and(|h| h.eq_ignore_ascii_case(&wanted.sha256)) {
        return FileState::Intact;
    }
    if wanted.signer.is_empty() {
        return FileState::Altered("conteúdo diferente do publicado, e o fabricante não assina este arquivo".into());
    }
    match signer(path) {
        Ok(name) if name == wanted.signer => FileState::Other,
        Ok(name) => FileState::Altered(format!("assinado por {name}, não por {}", wanted.signer)),
        Err(_) => FileState::Altered("sem assinatura válida".into()),
    }
}

pub fn look(root: &Path, signer: Signer) -> Vec<Seen> {
    CATALOG
        .components
        .iter()
        .map(|c| Seen { id: &c.id, files: c.files.iter().map(|w| examine(&root.join(&w.path), w, signer)).collect() })
        .collect()
}

/// A path that stays inside the folder it is joined to.
fn contained(path: &str) -> bool {
    !path.is_empty() && !path.contains(':') && Path::new(path).components().all(|p| matches!(p, Part::Normal(_)))
}

/// Refuses a folder that leads somewhere else, so a write never leaves the installation.
fn no_links(root: &Path, path: &str) -> Result<()> {
    ensure!(contained(path), "Caminho recusado: {path}");
    let mut at = root.to_owned();
    for part in Path::new(path).components() {
        at.push(part);
        if let Ok(meta) = fs::symlink_metadata(&at) {
            #[cfg(windows)]
            let link = std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0;
            #[cfg(not(windows))]
            let link = meta.file_type().is_symlink();
            ensure!(!link, "{} é um atalho para outra pasta", at.display());
        }
    }
    Ok(())
}

const BEFORE: &str = "componentes-anteriores";
const STAGE: &str = "componentes-chegando";

/// Every file and package under the folder the user chose. Links are not followed.
fn offered(folder: &Path, cancel: &AtomicBool) -> Result<Vec<PathBuf>> {
    let (mut out, mut open) = (Vec::new(), vec![(folder.to_owned(), 0)]);
    while let Some((dir, depth)) = open.pop() {
        for entry in fs::read_dir(&dir).with_context(|| format!("{} não abriu", dir.display()))?.flatten() {
            ensure!(!cancel.load(Ordering::Relaxed), "Cancelado");
            ensure!(out.len() < 50_000, "A pasta tem arquivos demais. Escolha só a do pacote oficial");
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && depth < 10 {
                open.push((entry.path(), depth + 1));
            } else if kind.is_file() {
                out.push(entry.path());
            }
        }
    }
    Ok(out)
}

fn bring(offered: &[PathBuf], wanted: &Wanted, to: &Path) -> Result<bool> {
    let name = Path::new(&wanted.path).file_name().context("nome")?.to_string_lossy().to_ascii_lowercase();
    let same = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&name));
    let right = |p: &Path| hash(p).is_ok_and(|h| h.eq_ignore_ascii_case(&wanted.sha256));
    for path in offered.iter().filter(|p| same(p)) {
        if fs::metadata(path).is_ok_and(|m| m.len() == wanted.bytes) && fs::copy(path, to).is_ok() && right(to) {
            return Ok(true);
        }
    }
    for path in offered.iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))) {
        let Ok(mut zip) = zip::ZipArchive::new(fs::File::open(path)?) else { continue };
        for i in 0..zip.len() {
            let Ok(entry) = zip.by_index(i) else { continue };
            // Only the name is compared. The place in the package never chooses where anything is written.
            let Some(inside) = entry.enclosed_name() else { continue };
            if !entry.is_file() || !same(&inside) || entry.size() != wanted.bytes {
                continue;
            }
            // The declared size may lie; never take more than expected.
            std::io::copy(&mut entry.take(wanted.bytes + 1), &mut fs::File::create(to)?)?;
            if right(to) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn swap(root: &Path, from: &Path, to_old: &Path, files: &[&Wanted]) -> Result<()> {
    let mut done: Vec<(&Wanted, bool)> = Vec::new();
    let result = (|| -> Result<()> {
        for w in files {
            no_links(root, &w.path)?;
            let (now, old) = (root.join(&w.path), to_old.join(&w.path));
            fs::create_dir_all(now.parent().context("pasta")?)?;
            fs::create_dir_all(old.parent().context("pasta")?)?;
            let had = now.exists();
            if had {
                fs::rename(&now, &old).with_context(|| format!("{} está em uso", w.path))?;
            }
            done.push((w, had));
            fs::rename(from.join(&w.path), &now).with_context(|| format!("{} não pôde ser gravado", w.path))?;
        }
        Ok(())
    })();
    if result.is_err() {
        for (w, had) in done.into_iter().rev() {
            let now = root.join(&w.path);
            if now.exists() {
                let _ = fs::rename(&now, from.join(&w.path));
            }
            if had {
                let _ = fs::rename(to_old.join(&w.path), &now);
            }
        }
    }
    result
}

/// Puts back the published files of one component, taken from a folder or ZIP the user chose. All files
/// are found and checked before the first one is replaced. Returns how many changed.
pub fn repair(root: &Path, id: &str, folder: &Path, signer: Signer, cancel: &AtomicBool, _permit: &Permit) -> Result<usize> {
    repair_with(root, find(id).context("Componente desconhecido")?, folder, signer, cancel)
}

fn repair_with(root: &Path, component: &Component, folder: &Path, signer: Signer, cancel: &AtomicBool) -> Result<usize> {
    let need: Vec<&Wanted> = component.files.iter().filter(|w| examine(&root.join(&w.path), w, signer) != FileState::Intact).collect();
    if need.is_empty() {
        return Ok(0);
    }
    for w in &need {
        no_links(root, &w.path)?;
    }
    no_links(root, STAGE)?;
    no_links(root, BEFORE)?;
    let stage = root.join(STAGE).join(&component.id);
    let _ = fs::remove_dir_all(&stage);
    let result = (|| {
        let list = offered(folder, cancel)?;
        let mut lacking = Vec::new();
        for w in &need {
            ensure!(!cancel.load(Ordering::Relaxed), "Cancelado");
            let to = stage.join(&w.path);
            fs::create_dir_all(to.parent().context("pasta")?)?;
            if !bring(&list, w, &to)? {
                lacking.push(format!("{} {}", w.path.rsplit('/').next().unwrap_or(&w.path), w.version));
                continue;
            }
            let program = pe::read(&to)?;
            ensure!(program.x64 && program.dll, "{} não é uma biblioteca de 64 bits", w.path);
            if !w.signer.is_empty() {
                let name = signer(&to).with_context(|| format!("{} não tem assinatura válida", w.path))?;
                ensure!(name == w.signer, "{} foi assinado por {name}", w.path);
            }
        }
        if !lacking.is_empty() {
            bail!("Nada foi trocado. Não encontrei na pasta a versão exata de: {}", lacking.join(", "));
        }
        let before = root.join(BEFORE).join(&component.id);
        let _ = fs::remove_dir_all(&before);
        swap(root, &stage, &before, &need)?;
        Ok(need.len())
    })();
    let _ = fs::remove_dir_all(&stage);
    let _ = fs::remove_dir(root.join(STAGE));
    result
}

/// Another version than the published one, with the valid signature of the same maker.
pub fn from_maker(root: &Path, path: &str, signer: Signer) -> bool {
    let wanted = CATALOG.components.iter().flat_map(|c| &c.files).find(|w| w.path == path);
    wanted.is_some_and(|w| examine(&root.join(path), w, signer) == FileState::Other)
}

/// Copies Microsoft's runtime from Windows, where its installer has just put it.
pub fn take_from_windows(root: &Path, signer: Signer, _permit: &Permit) -> Result<usize> {
    let system = PathBuf::from(std::env::var_os("SystemRoot").context("SystemRoot")?).join("System32");
    take(root, find("vcruntime").context("vcruntime")?, &system, signer)
}

fn take(root: &Path, component: &Component, system: &Path, signer: Signer) -> Result<usize> {
    let sound = |s: FileState| matches!(s, FileState::Intact | FileState::Other);
    let need: Vec<&Wanted> = component.files.iter().filter(|w| !sound(examine(&root.join(&w.path), w, signer))).collect();
    no_links(root, STAGE)?;
    no_links(root, BEFORE)?;
    let stage = root.join(STAGE).join(&component.id);
    let _ = fs::remove_dir_all(&stage);
    let result = (|| {
        for w in &need {
            let to = stage.join(&w.path);
            fs::create_dir_all(to.parent().context("pasta")?)?;
            fs::copy(system.join(&w.path), &to).with_context(|| format!("{} não está no Windows", w.path))?;
            ensure!(sound(examine(&to, w, signer)), "{} do Windows não tem a assinatura esperada", w.path);
        }
        let before = root.join(BEFORE).join(&component.id);
        let _ = fs::remove_dir_all(&before);
        swap(root, &stage, &before, &need)?;
        Ok(need.len())
    })();
    let _ = fs::remove_dir_all(&stage);
    let _ = fs::remove_dir(root.join(STAGE));
    result
}

pub fn can_undo(root: &Path, id: &str) -> bool {
    root.join(BEFORE).join(id).is_dir()
}

/// Returns to the files a repair replaced.
pub fn undo(root: &Path, id: &str, _permit: &Permit) -> Result<usize> {
    undo_with(root, find(id).context("Componente desconhecido")?)
}

fn undo_with(root: &Path, component: &Component) -> Result<usize> {
    let before = root.join(BEFORE).join(&component.id);
    let files: Vec<&Wanted> = component.files.iter().filter(|w| before.join(&w.path).is_file()).collect();
    ensure!(!files.is_empty(), "Não há versão anterior guardada");
    let aside = root.join(STAGE).join(&component.id);
    swap(root, &before, &aside, &files)?;
    let _ = fs::remove_dir_all(&aside);
    let _ = fs::remove_dir(root.join(STAGE));
    let _ = fs::remove_dir_all(&before);
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{fixture::sha, pe::tests::program};
    use std::io::Write;

    const MAKER: &str = "Fabricante";

    fn signer(path: &Path) -> Result<String> {
        let bytes = fs::read(path)?;
        ensure!(bytes.ends_with(b"assinado"), "sem assinatura");
        Ok(MAKER.into())
    }
    fn dll(name: &str) -> Vec<u8> {
        let mut b = program(0x8664, &[name]);
        b.extend(b"assinado");
        b
    }
    fn component(files: &[(&str, &[u8])]) -> Component {
        let files = files.iter().map(|(p, b)| Wanted { path: (*p).into(), bytes: b.len() as u64, version: "2.0".into(), sha256: sha(b), signer: MAKER.into() }).collect();
        Component { id: "teste".into(), name: "Teste".into(), vendor: MAKER.into(), version: "2.0".into(), arch: "x64".into(), optional: true, needs: String::new(), licence: "x".into(), redistribution: "x".into(), source: "https://example.com".into(), files }
    }
    fn put(path: PathBuf, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    fn pack(path: &Path, entries: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, bytes) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn the_catalog_is_pinned_contained_and_official() {
        const HOSTS: [&str; 7] = ["https://github.com/NVIDIA-RTX/", "https://github.com/NVIDIA/", "https://gpuopen.com/", "https://github.com/intel/", "https://devblogs.microsoft.com/", "https://learn.microsoft.com/", "https://github.com/libsdl-org/"];
        let mut seen = std::collections::BTreeSet::new();
        for c in &CATALOG.components {
            assert!(HOSTS.iter().any(|h| c.source.starts_with(h)), "{}", c.source);
            assert!(!c.files.is_empty() && !c.licence.is_empty() && !c.redistribution.is_empty() && c.arch == "x64" && c.version != "latest");
            assert!(contained(&c.id) && seen.insert(c.id.clone()));
            for w in &c.files {
                assert!(contained(&w.path) && seen.insert(w.path.clone()), "{}", w.path);
                assert!(w.sha256.len() == 64 && w.bytes > 0 && !w.version.is_empty());
                // Only SDL is published without a signature.
                assert_eq!(w.signer.is_empty(), c.id == "sdl3", "{}", w.path);
            }
        }
        for bad in ["", "../x.dll", "a/../../x.dll", "C:/x.dll", "/x.dll", "x.dll:fluxo"] {
            assert!(!contained(bad), "{bad}");
        }
    }

    #[test]
    fn only_known_pages_are_opened() {
        use crate::core::update::HOME;
        for c in &CATALOG.components {
            assert!(official(&c.source, HOME), "{}", c.source);
        }
        for good in [VC_PAGE.to_owned(), format!("https://github.com/{HOME}/releases"), format!("https://github.com/{HOME}/releases/tag/v9.0.0"), issue_page(HOME)] {
            assert!(official(&good, HOME), "{good}");
        }
        for bad in ["", "https://github.com/", "https://github.com/outro/projeto/releases", "http://github.com/NVIDIA/DLSS/releases", "file:///C:/Windows", "calc.exe", "https://example.com"] {
            assert!(!official(bad, HOME), "{bad}");
        }
        for rest in ["issues", "issues/new?body=x", "releases-falso", "releases/../../outro", ""] {
            assert!(!official(&format!("https://github.com/{HOME}/{rest}"), HOME), "{rest}");
        }
        assert!(!official("https://github.com//releases", ""));
    }

    #[test]
    fn each_kind_of_file_is_told_apart() {
        let d = tempfile::tempdir().unwrap();
        let good = dll("a.dll");
        let c = component(&[("bin/a.dll", &good)]);
        let at = d.path().join("bin/a.dll");
        let state = || examine(&at, &c.files[0], &signer);
        assert_eq!(state(), FileState::Absent);
        put(at.clone(), &good);
        assert_eq!(state(), FileState::Intact);
        put(at.clone(), &dll("outra-versao.dll"));
        assert_eq!(state(), FileState::Other);
        put(at.clone(), b"trocado por outra coisa");
        assert!(matches!(state(), FileState::Altered(_)));
        let foreign = |_: &Path| Ok("Outra Empresa".to_owned());
        assert!(matches!(examine(&at, &c.files[0], &foreign), FileState::Altered(why) if why.contains("Outra Empresa")));
    }

    #[test]
    fn a_repair_takes_only_the_exact_files_and_can_be_undone() {
        let d = tempfile::tempdir().unwrap();
        let (root, from) = (d.path().join("jogo"), d.path().join("pacote"));
        let (a, b) = (dll("a.dll"), dll("b.dll"));
        let c = component(&[("bin/a.dll", &a), ("bin/b.dll", &b)]);
        let old = dll("versao-antiga.dll");
        put(root.join("bin/a.dll"), &old);
        put(from.join("sdk/a.dll"), &a);
        let go = AtomicBool::new(false);
        // One is missing: nothing changes.
        let e = repair_with(&root, &c, &from, &signer, &go).unwrap_err().to_string();
        assert!(e.contains("b.dll 2.0"), "{e}");
        assert_eq!(fs::read(root.join("bin/a.dll")).unwrap(), old);
        assert!(!root.join("bin/b.dll").exists() && !root.join(STAGE).exists());
        // The other comes in a package that also tries to write outside the folder.
        pack(&from.join("sdk.zip"), &[("../../fora.dll", b"x"), ("C:/fora.dll", b"x"), ("lib/b.dll", b"mesmo nome, outro conteudo"), ("lib/x64/b.dll", &b)]);
        assert_eq!(repair_with(&root, &c, &from, &signer, &go).unwrap(), 2);
        assert_eq!((fs::read(root.join("bin/a.dll")).unwrap(), fs::read(root.join("bin/b.dll")).unwrap()), (a.clone(), b));
        assert!(!d.path().join("fora.dll").exists() && !root.join("fora.dll").exists() && !root.join(STAGE).exists());
        assert_eq!(repair_with(&root, &c, &from, &signer, &go).unwrap(), 0);
        assert!(can_undo(&root, "teste"));
        assert_eq!(undo_with(&root, &c).unwrap(), 1);
        assert_eq!(fs::read(root.join("bin/a.dll")).unwrap(), old);
        assert!(!can_undo(&root, "teste"));
        // Cancelled, wrong signature, or not a library: refused, and what was there stays.
        assert!(repair_with(&root, &c, &from, &signer, &AtomicBool::new(true)).is_err());
        let foreign = |_: &Path| Ok("Outra Empresa".to_owned());
        assert!(repair_with(&root, &c, &from, &foreign, &go).is_err());
        assert_eq!(fs::read(root.join("bin/a.dll")).unwrap(), old);
    }

    #[test]
    fn a_failure_in_the_middle_puts_everything_back() {
        let d = tempfile::tempdir().unwrap();
        let (root, stage) = (d.path().join("jogo"), d.path().join("novo"));
        let (a, b) = (dll("a.dll"), dll("b.dll"));
        let c = component(&[("bin/a.dll", &a), ("bin/b.dll", &b)]);
        put(root.join("bin/a.dll"), b"antigo a");
        put(root.join("bin/b.dll"), b"antigo b");
        put(stage.join("bin/a.dll"), &a);
        // The second file is not there to be moved.
        let files: Vec<&Wanted> = c.files.iter().collect();
        assert!(swap(&root, &stage, &d.path().join("velho"), &files).is_err());
        assert_eq!(fs::read(root.join("bin/a.dll")).unwrap(), b"antigo a");
        assert_eq!(fs::read(root.join("bin/b.dll")).unwrap(), b"antigo b");
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_that_leads_elsewhere_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let (root, other) = (d.path().join("jogo"), d.path().join("outro"));
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&other).unwrap();
        // A junction needs no special right.
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(root.join("bin")).arg(&other).output().unwrap();
        assert!(made.status.success());
        let a = dll("a.dll");
        put(d.path().join("pacote/a.dll"), &a);
        let e = repair_with(&root, &component(&[("bin/a.dll", &a)]), &d.path().join("pacote"), &signer, &AtomicBool::new(false)).unwrap_err().to_string();
        assert!(e.contains("atalho") && !other.join("a.dll").exists(), "{e}");
    }
}
