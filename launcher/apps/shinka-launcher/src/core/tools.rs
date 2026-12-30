//! The LarpMoreBetter distribution folder: the original launcher and the preparation tools.
//! Optional and independent of the installation. Only functions Shinka does not have yet use it.
use larp_launcher::native_setup::{GENERATIONS, LAUNCHER_EXE, TOOLS_DIR};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tools {
    pub root: PathBuf,
    pub launcher: Option<PathBuf>,
    /// Converter and bakers found.
    pub programs: Vec<&'static str>,
}

/// What a folder offers, or nothing when it holds neither a launcher nor tools.
pub fn examine(root: &Path) -> Option<Tools> {
    if !root.is_absolute() {
        return None;
    }
    let launcher = Some(root.join(LAUNCHER_EXE)).filter(|p| p.is_file());
    let programs: Vec<_> = GENERATIONS
        .iter()
        .flat_map(|n| [n.converter, n.texture_baker, n.shader_baker])
        .filter(|f| root.join(TOOLS_DIR).join(f).is_file() || root.join(f).is_file())
        .collect();
    (launcher.is_some() || !programs.is_empty()).then(|| Tools { root: root.to_owned(), launcher, programs })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_are_found_without_being_an_installation() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(examine(dir.path()), None);
        std::fs::write(dir.path().join(LAUNCHER_EXE), b"x").unwrap();
        let found = examine(dir.path()).unwrap();
        assert!(found.launcher.is_some() && found.programs.is_empty());
        std::fs::create_dir(dir.path().join(TOOLS_DIR)).unwrap();
        std::fs::write(dir.path().join("tools/shinka-baker.exe"), b"x").unwrap();
        assert_eq!(examine(dir.path()).unwrap().programs, ["shinka-baker.exe"]);
        assert_eq!(examine(&dir.path().join("tools")).unwrap().launcher, None);
    }
}
