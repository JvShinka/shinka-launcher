//! Newer versions of Shinka: from a folder of this computer, or from the releases of its own repository.
//! Never the original launcher's.
use super::{
    guard::Permit,
    own::{self, PACKAGE, Package},
};
use anyhow::{Context, Result, bail, ensure};
use larp_launcher::updater::{self, HttpClient, ReleaseInfo, UpdateChannel, UpdateCheckOptions, UpdateStatus};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Where new versions of Shinka are published, for a package that names no other place.
pub const HOME: &str = "JvShinka/shinka-launcher";

/// What an update replaced, until the next one.
const BEFORE: &str = "versao-anterior";

#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    /// The package names no repository yet.
    Unset,
    Latest,
    /// A newer package is in the folder of updates, ready to be installed.
    Ready(String),
    New { version: String, page: String },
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

/// Installs the waiting package over this one. Copies and checks everything first, then changes the
/// names, so a failure leaves the version that was there. Settings, saves and the game are not in a
/// package, so they are never touched. Returns how many files changed.
pub fn install(root: &Path, _permit: &Permit) -> Result<usize> {
    let mine = own::package(root)?;
    let (from, new) = waiting(&mine).context("Não há versão nova na pasta de atualizações")?;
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
        UpdateStatus::UpdateAvailable(info) => Ok(Update::New { page: page(repo, &info), version: info.version }),
        UpdateStatus::Skipped(why) => bail!("{why}"),
    }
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
        assert_eq!(ask(NEW, "1.4.0").unwrap(), Update::New { version: "1.5.0".into(), page });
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
        assert_eq!(found, Update::New { version: "1.5.0".into(), page: "https://github.com/alguem/shinka/releases".into() });
    }
}
