//! A small prepared installation for tests. Its executable is text unless a test replaces it.
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

pub fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn prepared(root: &Path) {
    prepared_with(root, b"executavel", None);
}

/// Writes the files the converter publishes, with a manifest that matches them.
pub fn prepared_with(root: &Path, exe: &[u8], source: Option<&Path>) {
    converted(root, exe, b"hal", b"runtime", source);
}

pub fn converted(root: &Path, exe: &[u8], hal: &[u8], runtime: &[u8], source: Option<&Path>) {
    fs::create_dir_all(root).unwrap();
    let source_line = source.map(|s| format!("{}\n", s.display())).unwrap_or_default();
    let files: [(&str, &[u8]); 4] = [
        ("ShinkaJogo.exe", exe),
        ("shinka_h.dll", hal),
        ("shinka_runtime.dll", runtime),
        ("shinka-game-dir.txt", source_line.as_bytes()),
    ];
    let mut hashes = BTreeMap::new();
    for (name, bytes) in files {
        fs::write(root.join(name), bytes).unwrap();
        hashes.insert(name, sha(bytes));
    }
    let manifest = serde_json::to_vec_pretty(&serde_json::json!({
        "schema_version": 1,
        "input_sha256": {"title_exe": sha(b"title code")},
        "output_sha256": hashes,
        "flags": {"direct_boot": true, "skip_shaders": true},
    }))
    .unwrap();
    fs::write(root.join("shinka-manifest.json"), &manifest).unwrap();
    fs::write(root.join("shinka-manifest.sha256"), format!("{}\n", sha(&manifest))).unwrap();
}

/// A Shinka package, before any preparation.
pub fn package(root: &Path) {
    let files: [(&str, &[u8]); 6] = [
        ("tools/shinka-convert.exe", b"c"),
        ("tools/shinka-baker.exe", b"b"),
        ("tools/scarlett-gut.exe", b"g"),
        ("tools/sga_157_detours.json", b"[]"),
        ("tools/shinka_h.dll", b"hal do shinka"),
        ("tools/shinka_runtime.dll", b"runtime do shinka"),
    ];
    let mut hashes = BTreeMap::new();
    for (name, bytes) in files {
        fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
        fs::write(root.join(name), bytes).unwrap();
        hashes.insert(name, sha(bytes));
    }
    let text = serde_json::json!({"version": "teste", "files": hashes}).to_string();
    fs::write(root.join(super::own::PACKAGE), text).unwrap();
}

/// A stand-in for the source game folder: text files with the names the original code looks for.
pub fn source(dir: &Path) {
    for (name, bytes) in [
        ("scarlett.exe", "title code"),
        ("MicrosoftGame.config", "<Game><TitleId>1A2B3C4D</TitleId></Game>"),
        ("shaders.rpf", "shader archive"),
        ("common.rpf", "content"),
        ("data/a.ttpf", "tiled"),
    ] {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
}

/// The texture pack that belongs to the stand-in source.
pub fn pack(root: &Path, source: &Path) {
    let meta = source.join("data/a.ttpf").metadata().unwrap();
    let time = meta.modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64;
    let mut h = vec![0u8; 160];
    h[..12].copy_from_slice(b"NVTXP001\x01\0\0\0");
    h[20] = 2;
    h[24..32].copy_from_slice(&meta.len().to_le_bytes());
    h[32..40].copy_from_slice(&(time / 100 + 116_444_736_000_000_000).to_le_bytes());
    h[80..88].copy_from_slice(&160u64.to_le_bytes());
    h[96..].fill(1);
    let path = root.join("packs/data/a.txp");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, h).unwrap();
}

/// Every file with its size and time, to prove nothing was written.
pub fn listing(root: &Path) -> Vec<(PathBuf, u64, Option<std::time::SystemTime>)> {
    let (mut dirs, mut out) = (vec![root.to_owned()], Vec::new());
    while let Some(dir) = dirs.pop() {
        for e in fs::read_dir(dir).unwrap().flatten() {
            // Asked from the file itself: the listing can carry a stale time for folders.
            let meta = fs::symlink_metadata(e.path()).unwrap();
            if meta.is_dir() {
                dirs.push(e.path());
            }
            out.push((e.path(), meta.len(), meta.modified().ok()));
        }
    }
    out.sort();
    out
}

/// Fails with only what changed. Another program using the folder is named, since it may be the cause.
pub fn assert_unchanged(root: &Path, before: &[(PathBuf, u64, Option<std::time::SystemTime>)]) {
    let now = listing(root);
    let changed: Vec<_> = now
        .iter()
        .filter(|x| !before.contains(x))
        .chain(before.iter().filter(|x| !now.iter().any(|y| y.0 == x.0)))
        .map(|x| x.0.display().to_string())
        .collect();
    assert!(changed.is_empty(), "mudou: {changed:#?}\nprogramas abertos: {:?}", launchers());
}

/// The original launcher and games open anywhere on this computer.
pub fn launchers() -> Vec<String> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let names = ["larp-launcher.exe", "shinkajogo.exe", "larp.exe", "native-vi.exe"];
    sys.processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_lowercase())
        .filter(|n| names.contains(&n.as_str()))
        .collect()
}

/// SHINKA_TEST_INSTALL, or the project's prepared installation when this computer has it.
pub fn real_install() -> Option<PathBuf> {
    let root = std::env::var_os("SHINKA_TEST_INSTALL").map_or_else(|| "Shinka".into(), PathBuf::from);
    // One prepared before the files had their present names says nothing about this version.
    let found = root.join("ShinkaJogo.exe").is_file();
    if !found {
        eprintln!("PULADO: {} não existe ou ainda tem os nomes antigos", root.display());
    }
    found.then_some(root)
}
