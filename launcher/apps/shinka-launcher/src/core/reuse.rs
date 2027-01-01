//! Shaders that another installation of this PC already compiled. Each engine says in its own files whether they
//! serve: the classic one names them by its translator, the native one by the Direct3D library that made them.
//! The other installation is only read. Driver and card are checked by the engines, which redo what does not match.
use super::{guard, own, ports, shaders::{self, State}};
use anyhow::{Result, bail};
use larp_launcher::{discover, native_setup::NativeNames};
use std::{
    collections::HashSet,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

const RUNTIME: &str = "tools/shinka_runtime.dll";
const NATIVE: &str = "nativo/cache/pipelines/pc";

/// What is in a folder for one engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    /// Only the list of what to compile serves. The game still compiles, but knows it all beforehand.
    List,
    Ready,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub port: String,
    pub classic: Option<Fit>,
    pub native: Option<Fit>,
    pub bytes: u64,
    /// They are already in Shinka's own folder.
    pub here: bool,
}

impl Found {
    pub fn fit(&self, native: bool) -> Option<Fit> {
        if native { self.native } else { self.classic }
    }
}

struct Item {
    from: PathBuf,
    /// Inside the installation.
    to: PathBuf,
    bytes: u64,
}

/// What one engine can use of a folder.
#[derive(Default)]
struct Part {
    fit: Option<Fit>,
    items: Vec<Item>,
}

fn head<const N: usize>(path: &Path) -> Option<[u8; N]> {
    let mut out = [0; N];
    fs::File::open(path).ok()?.read_exact(&mut out).ok()?;
    Some(out)
}

fn item(from: PathBuf, to: PathBuf) -> Option<Item> {
    let bytes = fs::metadata(&from).ok().filter(|m| m.is_file() && m.len() > 0)?.len();
    Some(Item { from, to, bytes })
}

/// The date and the size a Windows library was built with: the native engine writes them in its cache.
fn stamp(library: &Path) -> Option<[u8; 8]> {
    let b: [u8; 4096] = head(library)?;
    let at = u32::from_le_bytes(b[0x3c..0x40].try_into().ok()?) as usize;
    let pe = b.get(at..at + 0x54)?;
    if !pe.starts_with(b"PE\0\0") {
        return None;
    }
    [&pe[8..12], &pe[0x50..0x54]].concat().try_into().ok()
}

/// Whether the folder was made by the same translator this package brings.
fn same_translator(root: &Path, from: &Path) -> bool {
    let Some(ours) = own::package(root).ok().and_then(|p| p.files.get(RUNTIME).cloned()) else { return false };
    discover::sha(&from.join(NativeNames::of_install(from).runtime)).is_ok_and(|s| s.eq_ignore_ascii_case(&ours))
}

fn classic(root: &Path, from: &Path) -> Part {
    let base = from.join("cache");
    let made = |name: &str| item(base.join("shaders").join(name), Path::new("cache/shaders").join(name));
    // The index goes last: without it a copy cut in the middle is not taken for a whole one.
    if let (Some(data), Some(index)) = (made("shaders.data"), made("shaders.index"))
        && same_translator(root, from)
    {
        let lists = own::files(&base.join("pipelines")).unwrap_or_default();
        let mut items: Vec<Item> = lists.into_iter().filter(|(f, _)| !f.starts_with("pc")).filter_map(|(f, _)| item(base.join("pipelines").join(&f), Path::new("cache/pipelines").join(&f))).collect();
        items.extend([data, index]);
        return Part { fit: Some(Fit::Ready), items };
    }
    let list = |name: &str, tag: &[u8; 8]| {
        let path = base.join("pipelines").join(name);
        (head::<8>(&path)? == *tag).then(|| item(path, Path::new("cache/pipelines").join(name)))?
    };
    let items: Vec<Item> = [list("created-pipelines.bin", b"VICPSOS1"), list("created-shaders.bin", b"VICPSHD1")].into_iter().flatten().collect();
    Part { fit: (!items.is_empty()).then_some(Fit::List), items }
}

fn native(root: &Path, from: &Path) -> Part {
    if !super::native::available(root) {
        return Part::default();
    }
    // Shinka's place, and the one of the port the native engine comes from.
    for place in [NATIVE, "cache/pipelines/pc"].map(|p| from.join(p)) {
        let at = |name: &str| item(place.join(name), Path::new(NATIVE).join(name));
        let mut items: Vec<Item> = ["created.bin", "drawn.bin"].into_iter().filter_map(at).collect();
        let fits = head::<64>(&place.join("pipelines.bin")).is_some_and(|h| {
            h.starts_with(b"HPCPIPE1") && stamp(&root.join("nativo/D3D12/D3D12Core.dll")).is_some_and(|s| h[32..40] == s)
        });
        if fits && let (Some(made), Some(list)) = (at("pipelines.bin"), at("pipelines.list")) {
            items.extend([made, list]);
            return Part { fit: Some(Fit::Ready), items };
        }
        if !items.is_empty() {
            return Part { fit: Some(Fit::List), items };
        }
    }
    Part::default()
}

/// What this folder has for Shinka. Most folders end in a few questions about names.
fn examine(root: &Path, from: &Path) -> Option<Found> {
    if !["cache/shaders", "cache/pipelines", NATIVE].iter().any(|p| from.join(p).is_dir()) {
        return None;
    }
    let (a, b) = (classic(root, from), native(root, from));
    let bytes = a.items.iter().chain(&b.items).map(|i| i.bytes).sum();
    (a.fit.is_some() || b.fit.is_some()).then(|| Found { path: from.to_owned(), port: ports::port(from), classic: a.fit, native: b.fit, bytes, here: false })
}

fn here(root: &Path) -> Option<Found> {
    let now = shaders::look(root);
    let fit = |s| match s {
        State::Made => Some(Fit::Ready),
        State::Listed => Some(Fit::List),
        State::Missing => None,
    };
    let (classic, native) = (fit(now.classic), now.native.and_then(fit));
    (classic.is_some() || native.is_some()).then(|| Found { path: root.to_owned(), port: "Shinka".into(), classic, native, bytes: now.classic_bytes + now.native_bytes, here: true })
}

/// Every folder with shaders that serve: first Shinka's own, then the known installations, then these places.
pub fn search(root: &Path, known: &[PathBuf], places: Vec<(PathBuf, u8)>) -> Vec<Found> {
    let places = known.iter().map(|k| (k.clone(), 0)).chain(places).collect();
    let (mut seen, mut out) = (HashSet::new(), Vec::new());
    ports::walk(root, places, &mut |dir| {
        if dir.canonicalize().is_ok_and(|real| seen.insert(real)) {
            out.extend(examine(root, dir));
        }
    });
    out.extend(here(root));
    out
}

/// The best for an engine: what is compiled before a list, what is here before what has to be copied, the larger.
pub fn best(found: &[Found], native: bool) -> Option<&Found> {
    found.iter().filter(|f| f.fit(native).is_some()).max_by_key(|f| (f.fit(native), f.here, f.bytes))
}

/// Copies what serves. What Shinka already compiled is never replaced.
pub fn bring(root: &Path, from: &Path, cancel: &AtomicBool, show: &mut dyn FnMut(own::Step)) -> Result<()> {
    if let Some(block) = guard::activity(from).first() {
        bail!("{} em {}. Feche antes de copiar os shaders.", block.title(), from.display());
    }
    let now = shaders::look(root);
    let mut items = Vec::new();
    if now.classic != State::Made {
        items.extend(classic(root, from).items);
    }
    if now.native.is_some_and(|s| s != State::Made) {
        items.extend(native(root, from).items);
    }
    let (whole, count, mut moved) = (items.iter().map(|i| i.bytes).sum(), items.len() as u64, 0);
    for (i, item) in items.iter().enumerate() {
        let mut at = moved;
        own::copy(&item.from, &root.join(&item.to), cancel, |n| {
            at += n;
            show(own::Step { title: "Copiando shaders que já estavam prontos".into(), detail: format!("{} de {count}", i + 1), done: at, total: whole, moved: at, whole });
        })?;
        moved += item.bytes;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fixture;

    fn put(root: &Path, name: &str, bytes: &[u8]) {
        fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
        fs::write(root.join(name), bytes).unwrap();
    }

    fn library(date: u32) -> Vec<u8> {
        let mut b = vec![0; 4096];
        b[0x3c] = 0x80;
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        b[0x88..0x8c].copy_from_slice(&date.to_le_bytes());
        b[0xd0..0xd4].copy_from_slice(&77u32.to_le_bytes());
        b
    }

    fn pipelines(date: u32) -> Vec<u8> {
        let mut b = vec![0; 80];
        b[..8].copy_from_slice(b"HPCPIPE1");
        b[32..36].copy_from_slice(&date.to_le_bytes());
        b[36..40].copy_from_slice(&77u32.to_le_bytes());
        b
    }

    /// A package with both engines, and another installation with shaders of both.
    fn two(translator: &[u8], date: u32) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let (root, other) = (d.path().join("Shinka"), d.path().join("outro/app.tequila.launcher"));
        fixture::package(&root);
        put(&root, "nativo/ShinkaNativo.exe", b"n");
        put(&root, "nativo/D3D12/D3D12Core.dll", &library(5));
        fixture::converted(&other, b"e", b"h", translator, None);
        for (name, bytes) in [
            ("cache/shaders/shaders.index", &b"i"[..]), ("cache/shaders/shaders.data", b"dados"),
            ("cache/pipelines/created-pipelines.bin", b"VICPSOS1lista"), ("cache/pipelines/blobs-x/b", b"blob"),
            ("cache/pipelines/pc/pipelines.list", b"l"), ("cache/pipelines/pc/created.bin", b"c"), ("cache/pipelines/pc/ready-1.bin", b"r"),
            ("cache/pipelines/pc/pipelines.bin", &pipelines(date)),
        ] {
            put(&other, name, bytes);
        }
        (d, root, other)
    }

    #[test]
    fn compiled_shaders_of_the_same_engine_are_found_and_copied_whole() {
        let (d, root, other) = two(b"runtime do shinka", 5);
        let before = fixture::listing(&other);
        let found = search(&root, &[], vec![(d.path().to_owned(), 2)]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].classic, found[0].native, found[0].port.as_str()), (Some(Fit::Ready), Some(Fit::Ready), "Tequila"));
        let mut last = own::Step::default();
        bring(&root, &other, &AtomicBool::new(false), &mut |s| last = s).unwrap();
        assert_eq!((last.moved, last.whole), (found[0].bytes, found[0].bytes));
        let now = shaders::look(&root);
        assert_eq!((now.classic, now.native), (State::Made, Some(State::Made)));
        assert!(root.join("cache/pipelines/blobs-x/b").is_file() && !root.join("cache/pipelines/pc").exists());
        assert!(!root.join("nativo/cache/pipelines/pc/ready-1.bin").exists());
        fixture::assert_unchanged(&other, &before);
        // Now they are at home, which is better than copying again. What is made is not replaced.
        let found = search(&root, std::slice::from_ref(&other), Vec::new());
        assert!(best(&found, false).unwrap().here && best(&found, true).unwrap().here);
        put(&other, "cache/shaders/shaders.data", b"outros");
        bring(&root, &other, &AtomicBool::new(false), &mut |_| panic!("nada a copiar")).unwrap();
    }

    #[test]
    fn shaders_of_another_engine_lend_only_the_list() {
        let (_d, root, other) = two(b"outro tradutor", 6);
        let found = search(&root, std::slice::from_ref(&other), Vec::new());
        assert_eq!((found[0].classic, found[0].native), (Some(Fit::List), Some(Fit::List)));
        bring(&root, &other, &AtomicBool::new(false), &mut |_| ()).unwrap();
        assert!(!root.join("cache/shaders").exists() && !root.join("nativo/cache/pipelines/pc/pipelines.bin").exists());
        assert_eq!(shaders::look(&root).classic, State::Listed);
        // A list with another layout is not a list.
        put(&other, "cache/pipelines/created-pipelines.bin", b"OUTRA   lista");
        assert_eq!(examine(&root, &other).unwrap().classic, None);
    }

    #[test]
    fn a_stopped_copy_is_not_taken_for_compiled_shaders() {
        let (_d, root, other) = two(b"runtime do shinka", 5);
        let cancel = AtomicBool::new(false);
        let stopped = bring(&root, &other, &cancel, &mut |_| cancel.store(true, std::sync::atomic::Ordering::Relaxed));
        assert!(stopped.is_err());
        let now = shaders::look(&root);
        assert!(now.classic != State::Made && now.native != Some(State::Made));
        bring(&root, &other, &AtomicBool::new(false), &mut |_| ()).unwrap();
        assert_eq!(shaders::look(&root).classic, State::Made);
    }
}
