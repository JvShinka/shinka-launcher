//! Icon, manifest and version resource. Uses the Windows SDK `rc.exe`, as the original launcher does.
//! The version is written only in Cargo.toml: `@DOTS@`, `@COMMAS@` and `@SHORT@` are filled from it.
use std::{env, fs, path::PathBuf, process::Command};

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <assemblyIdentity version="@DOTS@" processorArchitecture="amd64" name="Shinka.Launcher" type="win32"/>
  <description>Shinka Launcher</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <asmv3:application><asmv3:windowsSettings>
    <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
  </asmv3:windowsSettings></asmv3:application>
</assembly>
"#;

const RC: &str = r#"1 24 "shinka.manifest"
1 ICON "shinka.ico"
1 VERSIONINFO
FILEVERSION @COMMAS@
PRODUCTVERSION @COMMAS@
FILEFLAGSMASK 0x3f
FILEFLAGS 0x0
FILEOS 0x40004
FILETYPE 0x1
FILESUBTYPE 0x0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Shinka Launcher\0"
      VALUE "FileDescription", "Shinka Launcher\0"
      VALUE "FileVersion", "@DOTS@\0"
      VALUE "InternalName", "ShinkaLauncher\0"
      VALUE "LegalCopyright", "GPL-3.0. Autores em CREDITOS.txt.\0"
      VALUE "OriginalFilename", "ShinkaLauncher.exe\0"
      VALUE "ProductName", "Shinka Launcher\0"
      VALUE "ProductVersion", "@SHORT@\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#;

#[path = "src/ui/crystal.rs"]
mod crystal;

fn dib(size: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(40u32.to_le_bytes());
    out.extend((size as i32).to_le_bytes());
    out.extend((size as i32 * 2).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((size * size * 4).to_le_bytes());
    out.extend([0u8; 16]);
    for row in (0..size).rev() {
        for col in 0..size {
            let mut sum = [0.0f32; 4];
            for s in 0..16 {
                let (ox, oy) = ((s % 4) as f32 / 4.0 + 0.125, (s / 4) as f32 / 4.0 + 0.125);
                let p = crystal::crystal(
                    (col as f32 + ox) / size as f32,
                    (row as f32 + oy) / size as f32,
                    1.0 / size as f32,
                    crystal::EMERALD,
                );
                for c in 0..3 {
                    sum[c] += p[c] * p[3];
                }
                sum[3] += p[3];
            }
            let a = sum[3].max(1e-6);
            out.extend([2, 1, 0].map(|c| (sum[c] / a * 255.0).round() as u8));
            out.push((sum[3] / 16.0 * 255.0).round() as u8);
        }
    }
    let mask = size.div_ceil(32) * 4 * size;
    out.extend(std::iter::repeat_n(0u8, mask as usize));
    out
}

fn ico() -> Vec<u8> {
    let sizes = [16u32, 24, 32, 48, 64, 256];
    let images: Vec<_> = sizes.iter().map(|&s| dib(s)).collect();
    let mut out = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (size, image) in sizes.iter().zip(&images) {
        out.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((image.len() as u32).to_le_bytes());
        out.extend(offset.to_le_bytes());
        offset += image.len() as u32;
    }
    images.into_iter().for_each(|i| out.extend(i));
    out
}

/// Puts the version of Cargo.toml in a template. Windows wants four numbers.
fn versioned(template: &str) -> String {
    let short = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let numbers: Vec<u16> = short.split('.').map(|n| n.parse().expect("the version is three numbers")).collect();
    assert_eq!(numbers.len(), 3, "the version is three numbers");
    let four = format!("{short}.0");
    template.replace("@DOTS@", &four).replace("@COMMAS@", &four.replace('.', ",")).replace("@SHORT@", &short)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/ui/crystal.rs");
    println!("cargo:rerun-if-changed=../../../locales/pt-BR.json");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    fs::write(out.join("shinka.manifest"), versioned(MANIFEST)).expect("manifest");
    fs::write(out.join("shinka.ico"), ico()).expect("icon");
    fs::write(out.join("shinka.rc"), versioned(RC)).expect("rc");
    let ok = Command::new("rc.exe")
        .current_dir(&out)
        .args(["/nologo", "/fo", "shinka.res", "shinka.rc"])
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        println!(
            "cargo:rustc-link-arg-bins={}",
            out.join("shinka.res").display()
        );
    } else if env::var("PROFILE").as_deref() == Ok("release") {
        panic!("rc.exe unavailable: a release needs the icon, the manifest and the version resource. Open a Visual Studio prompt");
    } else {
        println!(
            "cargo:warning=rc.exe unavailable: the executable has no icon or version resource"
        );
    }
}
