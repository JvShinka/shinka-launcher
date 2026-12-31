//! NVIDIA's files do not come with Shinka: each person downloads them from NVIDIA, who asks for its
//! licence there. This says which ones are in place, so nothing that needs them is shown as ready.
use super::components;
use std::path::Path;

/// The component that holds all of them. One package of NVIDIA has every file.
pub const ID: &str = "nvidia";
pub const PACKAGE: &str = "streamline-sdk-v2.14.16.zip";
const FOLDERS: [&str; 2] = ["bin/streamline", "bin/dlss"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Files {
    pub dlss: bool,
    pub reconstruction: bool,
    pub generation: bool,
}

pub fn look(root: &Path) -> Files {
    let has = |name: &str| FOLDERS.iter().any(|d| root.join(d).join(name).is_file());
    let base = has("sl.interposer.dll") && has("sl.common.dll");
    let dlss = base && has("sl.dlss.dll") && has("nvngx_dlss.dll");
    Files {
        dlss,
        reconstruction: dlss && has("sl.dlss_d.dll") && has("nvngx_dlssd.dll"),
        generation: base && has("sl.dlss_g.dll") && has("nvngx_dlssg.dll"),
    }
}

/// The page of the exact version Shinka was tested with.
pub fn page() -> &'static str {
    components::find(ID).map_or("", |c| c.source.as_str())
}

impl Files {
    /// Whether a choice asks for a file that is not here.
    pub fn lack(self, key: &str, value: &str) -> bool {
        match key {
            "upscaler" => value == "dlss" && !self.dlss,
            "ray_reconstruction" => value == "on" && !self.reconstruction,
            "fg_backend" => value.starts_with("dlss") && !self.generation,
            _ => false,
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Stand-ins with the right names, for tests that only ask whether they are there.
    pub fn place(root: &Path) {
        for w in &components::find(ID).unwrap().files {
            std::fs::create_dir_all(root.join(&w.path).parent().unwrap()).unwrap();
            std::fs::write(root.join(&w.path), b"x").unwrap();
        }
    }

    #[test]
    fn a_choice_is_ready_only_with_its_own_files() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(look(d.path()), Files::default());
        place(d.path());
        let all = look(d.path());
        assert_eq!(all, Files { dlss: true, reconstruction: true, generation: true });
        std::fs::remove_file(d.path().join("bin/streamline/nvngx_dlssd.dll")).unwrap();
        let some = look(d.path());
        assert_eq!(some, Files { reconstruction: false, ..all });
        assert!(some.lack("ray_reconstruction", "on") && !some.lack("ray_reconstruction", "off") && !some.lack("upscaler", "dlss"));
        assert!(Files::default().lack("upscaler", "dlss") && !Files::default().lack("upscaler", "fsr") && Files::default().lack("fg_backend", "dlss_ngx"));
        assert!(page().contains("/NVIDIA-RTX/Streamline/releases/tag/v") && PACKAGE.contains(page().rsplit('/').next().unwrap()));
    }

    /// The same path of the "Já baixei" button, on an installation made for a test, with the real files.
    #[test]
    #[ignore = "precisa da pasta com o pacote da NVIDIA e de uma instalação de teste"]
    fn the_real_package_goes_to_its_place() {
        let var = |k: &str| std::path::PathBuf::from(std::env::var_os(k).expect(k));
        let (root, from, state) = (var("SHINKA_DLSS_ROOT"), var("SHINKA_DLSS_FROM"), tempfile::tempdir().unwrap());
        assert_eq!(look(&root), Files::default(), "a instalação já tinha arquivos da NVIDIA");
        let permit = crate::core::guard::permit_in(state.path(), &root, true).unwrap();
        let n = components::repair(&root, ID, &from, &components::signature, &Default::default(), &permit).unwrap();
        assert_eq!((n, look(&root)), (10, Files { dlss: true, reconstruction: true, generation: true }));
    }
}
