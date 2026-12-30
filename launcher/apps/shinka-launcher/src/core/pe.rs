//! Reads what a Windows program is built for and which libraries it needs, without running it.
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pe {
    pub x64: bool,
    pub dll: bool,
    /// Libraries loaded with the program, in lower case.
    pub imports: Vec<String>,
}

/// A program never needs more, so a damaged file cannot keep the launcher busy.
const MAX_IMPORTS: usize = 512;

fn u16_at(b: &[u8], at: usize) -> Result<usize> {
    Ok(u16::from_le_bytes(b.get(at..at + 2).context("cabeçalho cortado")?.try_into()?) as usize)
}
fn u32_at(b: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(b.get(at..at + 4).context("cabeçalho cortado")?.try_into()?) as usize)
}

pub fn read(path: &Path) -> Result<Pe> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut head = Vec::new();
    (&mut file).take(1 << 16).read_to_end(&mut head)?;
    ensure!(head.starts_with(b"MZ"), "não é um programa do Windows");
    let nt = u32_at(&head, 60)?;
    ensure!(head.get(nt..nt + 4) == Some(b"PE\0\0"), "não é um programa do Windows");
    let (machine, sections, optional) = (u16_at(&head, nt + 4)?, u16_at(&head, nt + 6)?, u16_at(&head, nt + 20)?);
    let mut out = Pe { x64: machine == 0x8664, dll: u16_at(&head, nt + 22)? & 0x2000 != 0, imports: Vec::new() };
    if !out.x64 || optional < 128 || u32_at(&head, nt + 24 + 108)? < 2 {
        return Ok(out);
    }
    let table = u32_at(&head, nt + 24 + 120)?;
    if table == 0 {
        return Ok(out);
    }
    let mut map = Vec::new();
    for i in 0..sections {
        let s = nt + 24 + optional + i * 40;
        map.push((u32_at(&head, s + 12)?, u32_at(&head, s + 16)?, u32_at(&head, s + 20)?));
    }
    let mut at = |rva: usize, most: usize| -> Result<Vec<u8>> {
        let (from, len, raw) = *map.iter().find(|(v, n, _)| rva >= *v && rva - v < *n).context("endereço fora do arquivo")?;
        let place = (raw + (rva - from)) as u64;
        ensure!(place < size, "arquivo cortado");
        file.seek(SeekFrom::Start(place))?;
        let mut bytes = Vec::new();
        (&mut file).take(most.min(len - (rva - from)) as u64).read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    for i in 0..MAX_IMPORTS {
        let entry = at(table + i * 20, 20)?;
        let name = u32_at(&entry, 12)?;
        if name == 0 {
            break;
        }
        let text = at(name, 260)?;
        let end = text.iter().position(|b| *b == 0).context("nome sem fim")?;
        out.imports.push(String::from_utf8_lossy(&text[..end]).to_ascii_lowercase());
    }
    Ok(out)
}

/// Libraries that a program names and that are neither beside it nor in Windows.
pub fn missing(program: &Path, system: &Path) -> Result<Vec<String>> {
    let folder = program.parent().unwrap_or(Path::new("."));
    Ok(read(program)?
        .imports
        .into_iter()
        // Names Windows resolves by itself; there is no file for them.
        .filter(|n| !n.starts_with("api-ms-") && !n.starts_with("ext-ms-"))
        .filter(|n| !folder.join(n).is_file() && !system.join(n).is_file())
        .collect())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A program with one section that names the given libraries.
    pub fn program(machine: u16, imports: &[&str]) -> Vec<u8> {
        let mut b = vec![0u8; 0x400];
        b[..2].copy_from_slice(b"MZ");
        b[60..64].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        let mut put = |at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
        put(0x84, &machine.to_le_bytes());
        put(0x86, &1u16.to_le_bytes());
        put(0x94, &240u16.to_le_bytes());
        put(0x96, &0x2022u16.to_le_bytes());
        put(0x98, &0x20bu16.to_le_bytes());
        put(0x98 + 108, &16u32.to_le_bytes());
        put(0x98 + 120, &0x1000u32.to_le_bytes());
        let section = 0x98 + 240;
        put(section + 12, &0x1000u32.to_le_bytes());
        put(section + 16, &0x1000u32.to_le_bytes());
        put(section + 20, &0x400u32.to_le_bytes());
        let mut data = vec![0u8; 0x1000];
        let mut name = 0x800;
        for (i, import) in imports.iter().enumerate() {
            data[i * 20 + 12..i * 20 + 16].copy_from_slice(&(0x1000 + name as u32).to_le_bytes());
            data[name..name + import.len()].copy_from_slice(import.as_bytes());
            name += import.len() + 1;
        }
        b.extend(data);
        b
    }

    #[test]
    fn a_missing_library_is_named_and_the_ones_of_windows_are_not() {
        let d = tempfile::tempdir().unwrap();
        let (app, sys) = (d.path().join("app"), d.path().join("sys"));
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(&sys).unwrap();
        let exe = app.join("jogo.exe");
        std::fs::write(&exe, program(0x8664, &["KERNEL32.dll", "MSVCP140.dll", "SDL3.dll", "api-ms-win-crt-math-l1-1-0.dll"])).unwrap();
        std::fs::write(app.join("SDL3.dll"), b"x").unwrap();
        std::fs::write(sys.join("kernel32.dll"), b"x").unwrap();
        assert_eq!(missing(&exe, &sys).unwrap(), ["msvcp140.dll"]);
        std::fs::write(&exe, program(0x14c, &[])).unwrap();
        assert!(!read(&exe).unwrap().x64);
        for bad in [&b"MZ"[..], b"", b"texto qualquer que nao e programa"] {
            std::fs::write(&exe, bad).unwrap();
            assert!(read(&exe).is_err());
        }
        // Cut in the middle of the list.
        let cut = program(0x8664, &["a.dll"]);
        std::fs::write(&exe, &cut[..0x500]).unwrap();
        assert!(read(&exe).is_err());
    }
}
