//! The version is written once, in Cargo.toml. These fail when anything that is shipped says another one.
use super::VERSION;
use std::{fs, path::PathBuf};

fn repository(file: &str) -> String {
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(file);
    fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

#[test]
fn it_is_three_plain_numbers() {
    let numbers: Vec<_> = VERSION.split('.').map(str::parse::<u16>).collect();
    assert!(numbers.len() == 3 && numbers.iter().all(Result::is_ok), "{VERSION}");
}

#[test]
fn the_lock_file_and_the_changelog_say_the_same() {
    let lock = repository("launcher/Cargo.lock").replace('\r', "");
    assert!(lock.contains(&format!("name = \"shinka-launcher\"\nversion = \"{VERSION}\"")), "Cargo.lock");
    let log = repository("CHANGELOG.md");
    let newest = log.lines().find_map(|l| l.strip_prefix("## ")).expect("a version in CHANGELOG.md");
    assert_eq!(newest.split_whitespace().next(), Some(VERSION), "CHANGELOG.md");
}

#[cfg(target_env = "msvc")]
#[test]
fn the_properties_of_the_program_say_the_same() {
    let made = |name: &str| fs::read_to_string(PathBuf::from(env!("OUT_DIR")).join(name)).unwrap();
    let (rc, manifest) = (made("shinka.rc"), made("shinka.manifest"));
    let commas = format!("{},0", VERSION.replace('.', ","));
    for line in [format!("FILEVERSION {commas}"), format!("PRODUCTVERSION {commas}"), format!("\"FileVersion\", \"{VERSION}.0"), format!("\"ProductVersion\", \"{VERSION}")] {
        assert!(rc.contains(&line), "{line}");
    }
    assert!(manifest.contains(&format!("assemblyIdentity version=\"{VERSION}.0\"")));
    assert!(!rc.contains('@') && !manifest.contains('@'));
}

/// A number typed by hand again in the code or in the texts that go in the package.
#[test]
fn nobody_wrote_it_by_hand() {
    let build = include_str!("../../build.rs");
    let parts: Vec<_> = VERSION.split('.').collect();
    assert!(!build.contains(VERSION) && !build.contains(&parts.join(",")), "build.rs");
    assert!(include_str!("mod.rs").contains("VERSION: &str = env!(\"CARGO_PKG_VERSION\")"));
    for file in ["README.md", "launcher/distribution/LEIA-ME.txt"] {
        let text = repository(file);
        let title = text.lines().next().unwrap_or_default();
        assert!(!title.chars().any(|c| c.is_ascii_digit()), "{file}: {title}");
    }
}
