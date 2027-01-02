//! Newer versions of Shinka: from a folder of this computer, or from the releases of its own repository.
//! Never the original launcher's.
use super::{
    fetch,
    guard::Permit,
    own::{self, PACKAGE, Package},
};
use anyhow::{Context, Result, bail, ensure};
use larp_launcher::updater::{self, HttpClient, ReleaseInfo, UpdateChannel, UpdateCheckOptions, UpdateStatus};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// Where new versions of Shinka are published, for a package that names no other place.
pub const HOME: &str = "JvShinka/shinka-launcher";

/// What an update replaced, until the next one.
const BEFORE: &str = "versao-anterior";

/// The package of a release. What arrives has to have this size and this hash.
#[derive(Clone, Debug, PartialEq)]
pub struct Parcel {
    url: String,
    pub bytes: u64,
    sha256: String,
}

impl Parcel {
    /// For the pictures of the pages.
    pub fn sample() -> Self {
        Self { url: String::new(), bytes: 204_556_154, sha256: String::new() }
    }
}

/// No package of Shinka is near this, whatever the page says.
const MOST: u64 = 2 << 30;

#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// The package names no repository yet.
    Unset,
    Latest,
    /// A newer package is in the folder of updates, ready to be installed.
    Ready(String),
    /// Without a package that can be checked, only the page is offered.
    New { version: String, page: String, parcel: Option<Parcel> },
}

impl Update {
    /// The version to ask about, when there is one.
    pub fn newer(&self) -> Option<&str> {
        match self {
            Self::Ready(version) | Self::New { version, .. } => Some(version),
            _ => None,
        }
    }
}

/// The folder with a newer package, and that package.
pub(super) fn waiting(mine: &Package) -> Option<(PathBuf, Package)> {
    let dir = PathBuf::from(&mine.updates);
    if !dir.is_absolute() {
        return None;
    }
    let new = own::package(&dir).ok()?;
    let rank = |p: &Package| (updater::compare_versions(&p.version, "0.0.0").is_some(), p.build);
    let newer = match updater::compare_versions(&new.version, &mine.version) {
        Some(std::cmp::Ordering::Greater) => true,
        Some(std::cmp::Ordering::Less) => false,
        _ => rank(&new) > rank(mine),
    };
    newer.then_some((dir, new))
}

/// Looks in the folder of updates first. With nothing waiting there, asks the repository.
pub fn look(root: Option<&Path>, version: &str, client: &dyn HttpClient) -> Result<Update> {
    let mine = root.and_then(|r| own::package(r).ok());
    if let Some((_, new)) = mine.as_ref().and_then(waiting) {
        return Ok(Update::Ready(new.version));
    }
    check(Some(root.and_then(own::repository).as_deref().unwrap_or(HOME)), version, client)
}

pub(super) fn hash(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut file = fs::File::open(path).with_context(|| format!("{} não abriu", path.display()))?;
    let mut sum = Sha256::new();
    std::io::copy(&mut file, &mut sum)?;
    Ok(format!("{:x}", sum.finalize()))
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// Installs the package waiting in the folder of updates.
pub fn install(root: &Path, permit: &Permit) -> Result<usize> {
    let (from, new) = waiting(&own::package(root)?).context("Não há versão nova na pasta de atualizações")?;
    put(root, &from, &new, permit)
}

/// Downloads the package of a release, checks it and installs it. `work` is a folder of the launcher, emptied at the end.
#[allow(clippy::too_many_arguments)]
pub fn bring(client: &(dyn HttpClient + Sync), root: &Path, version: &str, parcel: &Parcel, work: &Path, cancel: &AtomicBool, show: &mut dyn FnMut(u64, u64), permit: &Permit) -> Result<usize> {
    own::package(root)?;
    let dir = work.join("baixados").join("atualizacao");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    let result = (|| {
        let zip = dir.join("shinka.zip");
        fetch::download(client, &parcel.url, &[], &zip, parcel.bytes, parcel.bytes, cancel, show)?;
        ensure!(hash(&zip)?.eq_ignore_ascii_case(&parcel.sha256), "O arquivo baixado não é o publicado, e nada foi instalado");
        let from = dir.join("pacote");
        unpack(&zip, &from)?;
        let new = own::package(&from)?;
        ensure!(updater::compare_versions(&new.version, version) == Some(std::cmp::Ordering::Equal), "O pacote baixado é de outra versão ({})", new.version);
        ensure!(!cancel.load(std::sync::atomic::Ordering::Relaxed), "Cancelado");
        put(root, &from, &new, permit)
    })();
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir(work.join("baixados"));
    result
}

/// Takes the package out of its ZIP: the files its own list names, and nothing else.
fn unpack(zip: &Path, to: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(fs::File::open(zip)?).context("O arquivo baixado não é um ZIP")?;
    let top = zip.file_names().flatten().find_map(|n| n.strip_suffix(PACKAGE).filter(|t| t.matches('/').count() <= 1).map(str::to_owned)).context("O ZIP não tem um pacote do Shinka")?;
    fs::create_dir_all(to)?;
    let mut left = MOST;
    let mut take = |name: &str| -> Result<()> {
        let entry = zip.by_name(&format!("{top}{}", name.replace('\\', "/"))).with_context(|| format!("Falta {name} no pacote"))?;
        let path = to.join(name);
        fs::create_dir_all(path.parent().context("destino inválido")?)?;
        let wrote = std::io::copy(&mut entry.take(left), &mut fs::File::create(&path)?).with_context(|| format!("{name} não pôde ser gravado"))?;
        left -= wrote;
        ensure!(left > 0, "O pacote é maior do que o esperado");
        Ok(())
    };
    take(PACKAGE)?;
    // Reading the list also refuses names that lead out of the folder.
    own::package(to)?.files.keys().try_for_each(|name| take(name))
}

/// Puts a package over this one. Copies and checks everything first, then changes the
/// names, so a failure leaves the version that was there. Settings, saves and the game are not in a
/// package, so they are never touched. Returns how many files changed.
fn put(root: &Path, from: &Path, new: &Package, _permit: &Permit) -> Result<usize> {
    let mut fresh: Vec<PathBuf> = Vec::new();
    let staged = (|| {
        for (name, wanted) in &new.files {
            let to = root.join(name);
            if to.is_file() && hash(&to)?.eq_ignore_ascii_case(wanted) {
                continue;
            }
            fs::create_dir_all(to.parent().context("destino inválido")?)?;
            let part = beside(&to, ".novo");
            fresh.push(PathBuf::from(name));
            fs::copy(from.join(name), &part).with_context(|| format!("{name} não pôde ser copiado"))?;
            ensure!(hash(&part)?.eq_ignore_ascii_case(wanted), "{name} chegou diferente do que o pacote diz");
        }
        fresh.push(PACKAGE.into());
        fs::copy(from.join(PACKAGE), beside(&root.join(PACKAGE), ".novo"))?;
        Ok(())
    })();
    let clean = || {
        for name in &fresh {
            let _ = fs::remove_file(beside(&root.join(name), ".novo"));
        }
    };
    if let Err(e) = staged {
        clean();
        return Err(e);
    }
    let before = root.join(BEFORE);
    let mut moved: Vec<(&PathBuf, bool)> = Vec::new();
    let swapped: Result<()> = (|| {
        if before.exists() {
            fs::remove_dir_all(&before).context("A cópia da versão anterior está em uso")?;
        }
        for name in &fresh {
            let (to, old) = (root.join(name), before.join(name));
            fs::create_dir_all(old.parent().context("destino inválido")?)?;
            let had = to.exists();
            if had {
                // Works for a program that is running, unlike writing over it.
                fs::rename(&to, &old).with_context(|| format!("{} está em uso", name.display()))?;
            }
            moved.push((name, had));
            fs::rename(beside(&to, ".novo"), &to).with_context(|| format!("{} não pôde ser trocado", name.display()))?;
        }
        Ok(())
    })();
    if let Err(e) = swapped {
        for (name, had) in moved.into_iter().rev() {
            let to = root.join(name);
            let _ = fs::remove_file(&to);
            if had {
                let _ = fs::rename(before.join(name), &to);
            }
        }
        clean();
        return Err(e);
    }
    Ok(fresh.len() - 1)
}

/// "dono/projeto", as GitHub writes it. Anything else is not used in an address.
pub fn valid(repository: &str) -> bool {
    let part = |s: &str| !s.is_empty() && s.len() <= 100 && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    repository.split_once('/').is_some_and(|(owner, name)| part(owner) && part(name))
}

pub fn check(repository: Option<&str>, version: &str, client: &dyn HttpClient) -> Result<Update> {
    let Some(repo) = repository.filter(|r| valid(r)) else { return Ok(Update::Unset) };
    let options = UpdateCheckOptions { channel: UpdateChannel::Stable, skipped_version: None, ignore_skipped: true };
    let api = format!("https://api.github.com/repos/{repo}/releases");
    match updater::check_for_updates_with_options(version, &api, None, &options, client).with_context(|| format!("github.com/{repo} não respondeu"))? {
        UpdateStatus::UpToDate(_) => Ok(Update::Latest),
        UpdateStatus::UpdateAvailable(info) => Ok(Update::New { page: page(repo, &info), parcel: parcel(repo, &info), version: info.version }),
        UpdateStatus::Skipped(why) => bail!("{why}"),
    }
}

/// The package of the release, only from the repository itself and only with a hash to check it against.
fn parcel(repo: &str, info: &ReleaseInfo) -> Option<Parcel> {
    let url = info.asset_url.clone().filter(|u| u.starts_with(&format!("https://github.com/{repo}/releases/download/")) && u.ends_with("-win64.zip"))?;
    let bytes = info.total_bytes.filter(|n| (1..=MOST).contains(n))?;
    Some(Parcel { url, bytes, sha256: info.asset_sha256.clone()? })
}

/// The page of the release, only if it belongs to the repository.
fn page(repo: &str, info: &ReleaseInfo) -> String {
    let home = format!("https://github.com/{repo}/releases");
    info.html_url.clone().filter(|u| u.starts_with(&format!("{home}/"))).unwrap_or(home)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{fixture, guard};

    /// An installed package and a newer one, that changes the engine and brings one more tool.
    fn folders(dir: &Path) -> (PathBuf, PathBuf) {
        let (mine, next) = (dir.join("Shinka"), dir.join("atualização"));
        let write = |root: &Path, build: u64, updates: &Path, files: &[(&str, &str)]| {
            let list: std::collections::BTreeMap<_, _> = files.iter().map(|(n, t)| (*n, fixture::sha(t.as_bytes()))).collect();
            for (name, text) in files {
                fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
                fs::write(root.join(name), text).unwrap();
            }
            let text = serde_json::json!({"version": "1.4.0", "build": build, "updates": updates, "files": list}).to_string();
            fs::write(root.join(PACKAGE), text).unwrap();
        };
        write(&mine, 1, &next, &[("tools/shinka_runtime.dll", "antigo"), ("LICENSE", "igual")]);
        write(&next, 2, &next, &[("tools/shinka_runtime.dll", "novo"), ("LICENSE", "igual"), ("tools/extra.exe", "x")]);
        fs::write(mine.join("lmb.toml"), "minhas escolhas").unwrap();
        (mine, next)
    }

    #[test]
    fn a_local_package_is_found_installed_and_the_old_files_stay_aside() {
        let dir = tempfile::tempdir().unwrap();
        let (mine, _) = folders(dir.path());
        let look = || look(Some(&mine), "1.4.0", &Net("[]")).unwrap();
        assert_eq!(look(), Update::Ready("1.4.0".into()));
        let permit = guard::permit_in(&dir.path().join("estado"), &mine, true).unwrap();
        // A program that is open can still be replaced.
        assert_eq!(install(&mine, &permit).unwrap(), 2);
        let read = |name: &str| fs::read_to_string(mine.join(name)).unwrap();
        assert_eq!((read("tools/shinka_runtime.dll"), read("tools/extra.exe"), read("lmb.toml")), ("novo".into(), "x".into(), "minhas escolhas".into()));
        assert_eq!(read("versao-anterior/tools/shinka_runtime.dll"), "antigo");
        assert!(!mine.join("tools/shinka_runtime.dll.novo").exists());
        assert_eq!(look(), Update::Latest);
        assert!(install(&mine, &permit).is_err());
    }

    #[test]
    fn a_damaged_package_or_a_file_in_use_changes_nothing() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (mine, next) = folders(dir.path());
        let permit = guard::permit_in(&dir.path().join("estado"), &mine, true).unwrap();
        let files = || fixture::listing(&mine).into_iter().filter(|f| f.0.is_file()).collect::<Vec<_>>();
        let before = files();
        fs::write(next.join("tools/shinka_runtime.dll"), "estragado").unwrap();
        assert!(install(&mine, &permit).is_err());
        assert_eq!(files(), before);
        fs::write(next.join("tools/shinka_runtime.dll"), "novo").unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(mine.join("tools/shinka_runtime.dll")).unwrap();
        assert!(install(&mine, &permit).is_err());
        drop(held);
        assert_eq!(fs::read_to_string(mine.join("tools/shinka_runtime.dll")).unwrap(), "antigo");
        assert!(!mine.join("tools/extra.exe").exists());
        assert_eq!(install(&mine, &permit).unwrap(), 2);
    }

    /// Gives one file, whatever the address.
    struct Shelf(Vec<u8>);
    impl HttpClient for Shelf {
        fn get_bytes(&self, _: &str, _: usize) -> Result<Vec<u8>> {
            Ok(self.0.clone())
        }
    }

    fn zipped(dir: &Path, files: &[(&str, &str)]) -> Vec<u8> {
        use std::io::Write;
        let path = dir.join("feito.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        fs::read(path).unwrap()
    }

    #[test]
    fn a_release_is_downloaded_checked_and_installed() {
        let dir = tempfile::tempdir().unwrap();
        let (mine, next) = folders(dir.path());
        let (state, keep) = (dir.path().join("estado"), fs::read_to_string(mine.join("lmb.toml")).unwrap());
        let permit = guard::permit_in(&state, &mine, true).unwrap();
        let list = fs::read_to_string(next.join(PACKAGE)).unwrap();
        let good = zipped(dir.path(), &[("Shinka/shinka-package.json", &list), ("Shinka/tools/shinka_runtime.dll", "novo"), ("Shinka/LICENSE", "igual"), ("Shinka/tools/extra.exe", "x"), ("Shinka/lmb.toml", "de outra pessoa")]);
        let bring = |bytes: &[u8], sum: &[u8], version: &str| {
            let parcel = Parcel { url: "https://github.com/x/y/releases/download/v/S-win64.zip".into(), bytes: bytes.len() as u64, sha256: fixture::sha(sum) };
            super::bring(&Shelf(bytes.to_vec()), &mine, version, &parcel, &state, &AtomicBool::new(false), &mut |_, _| {}, &permit)
        };
        // The time of a folder changes when a file is staged in it and taken away. The files may not.
        let files = || fixture::listing(&mine).into_iter().filter(|f| f.0.is_file()).collect::<Vec<_>>();
        let before = files();
        let lacking = zipped(dir.path(), &[("Shinka/shinka-package.json", &list), ("Shinka/LICENSE", "igual")]);
        let wrong = zipped(dir.path(), &[("Shinka/shinka-package.json", &list), ("Shinka/tools/shinka_runtime.dll", "trocado"), ("Shinka/LICENSE", "igual"), ("Shinka/tools/extra.exe", "x")]);
        assert!(bring(&good, b"outro", "1.4.0").is_err(), "not the published file");
        assert!(bring(&good, &good, "1.9.0").is_err(), "another version");
        assert!(bring(&lacking, &lacking, "1.4.0").is_err() && bring(&wrong, &wrong, "1.4.0").is_err() && bring(b"nada", b"nada", "1.4.0").is_err());
        assert!(files() == before, "nothing changed");
        assert_eq!(bring(&good, &good, "1.4.0").unwrap(), 2);
        assert_eq!(fs::read_to_string(mine.join("tools/shinka_runtime.dll")).unwrap(), "novo");
        assert_eq!(fs::read_to_string(mine.join("lmb.toml")).unwrap(), keep, "only what the list names");
        assert!(!state.join("baixados").exists());
    }

    #[test]
    fn a_release_offers_its_package_and_never_the_source() {
        let sum = "ab".repeat(32);
        let asset = |repo: &str, name: &str, digest: &str| format!(r#"{{"name":"{name}","size":9,"digest":"{digest}","browser_download_url":"https://github.com/{repo}/releases/download/v1.5.0/{name}"}}"#);
        let got = |assets: &str| {
            let text = format!(r#"[{{"tag_name":"v1.5.0","draft":false,"prerelease":false,"assets":[{assets}]}}]"#);
            match check(Some("alguem/shinka"), "1.4.0", &Net(text.leak())).unwrap() {
                Update::New { parcel, .. } => parcel,
                other => panic!("{other:?}"),
            }
        };
        let digest = format!("sha256:{sum}");
        let source = asset("alguem/shinka", "Shinka-1.5.0-codigo-fonte.zip", &digest);
        let found = got(&format!("{source},{}", asset("alguem/shinka", "Shinka-1.5.0-win64.zip", &digest))).unwrap();
        assert!(found.url.ends_with("Shinka-1.5.0-win64.zip") && found.sha256 == sum && found.bytes == 9);
        assert_eq!(got(&source), None);
        assert_eq!(got(&asset("alguem/shinka", "Shinka-1.5.0-win64.zip", "")), None, "nothing to check it against");
        assert_eq!(got(&asset("outro/shinka", "Shinka-1.5.0-win64.zip", &digest)), None);
    }

    struct Net(&'static str);
    impl HttpClient for Net {
        fn get_bytes(&self, url: &str, _: usize) -> Result<Vec<u8>> {
            assert!([HOME, "alguem/shinka"].iter().any(|r| url == format!("https://api.github.com/repos/{r}/releases")), "{url}");
            anyhow::ensure!(!self.0.is_empty(), "HTTP 404");
            Ok(self.0.into())
        }
    }
    const NEW: &str = r#"[{"tag_name":"v1.5.0","html_url":"https://github.com/alguem/shinka/releases/tag/v1.5.0","body":"","draft":false,"prerelease":false,"assets":[]}]"#;

    #[test]
    fn it_compares_shinka_with_the_releases_of_its_own_repository() {
        let ask = |net, version| check(Some("alguem/shinka"), version, &Net(net));
        let page = "https://github.com/alguem/shinka/releases/tag/v1.5.0".to_owned();
        assert_eq!(ask(NEW, "1.4.0").unwrap(), Update::New { version: "1.5.0".into(), page, parcel: None });
        assert_eq!(ask(NEW, "1.5.0").unwrap(), Update::Latest);
        assert_eq!(ask("[]", "1.4.0").unwrap(), Update::Latest);
        assert!(ask("", "1.4.0").is_err());
    }

    #[test]
    fn with_nothing_waiting_the_releases_are_asked_even_without_a_package() {
        let dir = tempfile::tempdir().unwrap();
        let (_, next) = folders(dir.path());
        for root in [None, Some(dir.path()), Some(next.as_path())] {
            assert!(matches!(look(root, "1.4.0", &Net(NEW)).unwrap(), Update::New { .. }), "{root:?}");
        }
    }

    #[test]
    fn without_a_repository_nothing_is_asked() {
        for bad in [None, Some(""), Some("shinka"), Some("a/b/c"), Some("a/../b"), Some("a/b?x"), Some("../b")] {
            assert_eq!(check(bad, "1.4.0", &Net(NEW)).unwrap(), Update::Unset, "{bad:?}");
        }
    }

    #[test]
    fn a_page_from_elsewhere_is_never_opened() {
        let other = NEW.replace("github.com/alguem/shinka/releases/tag", "exemplo.com/x");
        let found = check(Some("alguem/shinka"), "1.4.0", &Net(Box::leak(other.into_boxed_str()))).unwrap();
        assert_eq!(found, Update::New { version: "1.5.0".into(), page: "https://github.com/alguem/shinka/releases".into(), parcel: None });
    }
}
