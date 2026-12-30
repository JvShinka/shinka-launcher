//! Downloads a maker's library when the user asks for it. Only the addresses written here are used,
//! always over HTTPS. A library is taken only if it is the published file, byte by byte. Microsoft's
//! installer changes with every release, so it is run only with Microsoft's own valid signature, and
//! Windows itself asks for permission.
use super::{
    components::{self, Signer},
    guard::Permit,
};
use anyhow::{Context, Result, bail, ensure};
use larp_launcher::updater::{CancelToken, HttpClient, ResponseHead, ResponseSink};
use std::{
    fs,
    io::Write,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

pub struct Offer {
    id: &'static str,
    url: &'static str,
    pub bytes: u64,
    /// Where it comes from, for the user.
    pub from: &'static str,
    /// An installer: Windows asks for the administrator's permission.
    pub installs: bool,
}

const DLSS: &str = "NVIDIA, no GitHub";
const OFFERS: [Offer; 6] = [
    Offer { id: "streamline", url: "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip", bytes: 290_000_000, from: DLSS, installs: false },
    Offer { id: "dlss-sr", url: "https://github.com/NVIDIA/DLSS/raw/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlss.dll", bytes: 62_000_000, from: DLSS, installs: false },
    Offer { id: "dlss-rr", url: "https://github.com/NVIDIA/DLSS/raw/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlssd.dll", bytes: 48_400_000, from: DLSS, installs: false },
    Offer { id: "dlss-fg", url: "https://github.com/NVIDIA/DLSS/raw/v310.9.16/lib/Windows_x86_64/rel/nvngx_dlssg.dll", bytes: 7_600_000, from: DLSS, installs: false },
    Offer { id: "sdl3", url: "https://github.com/libsdl-org/SDL/releases/download/release-3.4.20/SDL3-3.4.20-win32-x64.zip", bytes: 1_300_000, from: "SDL, no GitHub", installs: false },
    Offer { id: "vcruntime", url: "https://aka.ms/vs/17/release/vc_redist.x64.exe", bytes: 26_900_000, from: "Microsoft", installs: true },
];

/// How a component can be downloaded. The other makers only publish it behind a page of their own.
pub fn offer(id: &str) -> Option<&'static Offer> {
    OFFERS.iter().find(|o| o.id == id)
}

struct ToFile<'a> {
    file: fs::File,
    got: u64,
    total: u64,
    most: u64,
    cancel: &'a AtomicBool,
    show: &'a mut dyn FnMut(u64, u64),
}

impl ResponseSink for ToFile<'_> {
    fn head(&mut self, head: &ResponseHead) -> Result<()> {
        ensure!(head.status == 200, "o servidor respondeu {}", head.status);
        self.total = head.content_length.unwrap_or(self.total);
        ensure!(self.total <= self.most, "o arquivo é maior do que o esperado");
        Ok(())
    }
    fn chunk(&mut self, bytes: &[u8]) -> Result<()> {
        ensure!(!self.cancel.load(Ordering::Relaxed), "Cancelado");
        self.got += bytes.len() as u64;
        ensure!(self.got <= self.most, "o arquivo é maior do que o esperado");
        self.file.write_all(bytes)?;
        (self.show)(self.got, self.total);
        Ok(())
    }
}

/// Downloads one component and puts it in place. `work` is a folder of the launcher, emptied at the end.
#[allow(clippy::too_many_arguments)]
pub fn bring(client: &dyn HttpClient, root: &Path, id: &str, work: &Path, signer: Signer, cancel: &AtomicBool, show: &mut dyn FnMut(u64, u64), permit: &Permit) -> Result<usize> {
    let offer = offer(id).context("Este componente só pode ser baixado na página do fabricante")?;
    let dir = work.join("baixados").join(offer.id);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    let result = (|| {
        let to = dir.join(offer.url.rsplit('/').next().unwrap_or("arquivo"));
        let most = offer.bytes * 2;
        let mut sink = ToFile { file: fs::File::create(&to)?, got: 0, total: offer.bytes, most, cancel, show };
        client.stream(offer.url, most as usize, &[], &mut sink, &CancelToken::default()).context("O download não terminou")?;
        sink.file.sync_all()?;
        drop(sink);
        if offer.installs {
            install(&to, signer)?;
            components::take_from_windows(root, signer, permit)
        } else {
            components::repair(root, id, &dir, signer, cancel, permit)
        }
    })();
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir(work.join("baixados"));
    result
}

/// Runs Microsoft's installer. It raises the question of Windows by itself, and the user answers it.
fn install(program: &Path, signer: Signer) -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    // Held open for reading only, so nothing can change it between the check and the start.
    let _held = fs::OpenOptions::new().read(true).share_mode(1).open(program)?;
    let name = signer(program).context("O instalador baixado não tem assinatura válida e não foi aberto")?;
    ensure!(name == "Microsoft Corporation", "O instalador baixado foi assinado por {name}, não pela Microsoft, e não foi aberto");
    let code = std::process::Command::new(program).args(["/install", "/passive", "/norestart"]).status().context("O instalador da Microsoft não abriu")?.code();
    match code {
        // 1638: a newer one is already there. 3010: done, and Windows wants a restart some day.
        Some(0 | 1638 | 3010) => Ok(()),
        Some(1602 | 1223) => bail!("A instalação foi cancelada"),
        other => bail!("O instalador da Microsoft terminou com o código {}", other.unwrap_or(-1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::guard;

    struct Fake(u32, Vec<u8>);
    impl HttpClient for Fake {
        fn get_bytes(&self, _: &str, _: usize) -> Result<Vec<u8>> {
            unreachable!()
        }
        fn get_bytes_with_headers(&self, _: &str, _: usize, _: &[(&str, &str)]) -> Result<Vec<u8>> {
            unreachable!()
        }
        fn stream(&self, url: &str, _: usize, _: &[(&str, &str)], sink: &mut dyn ResponseSink, _: &CancelToken) -> Result<()> {
            assert!(url.starts_with("https://"));
            sink.head(&ResponseHead { status: self.0, content_length: Some(self.1.len() as u64), content_range: None })?;
            sink.chunk(&self.1)
        }
    }

    #[test]
    fn a_download_that_is_not_the_published_file_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (root, state) = (dir.path().join("raiz"), dir.path().join("estado"));
        fs::create_dir_all(&root).unwrap();
        let permit = guard::permit_in(&state, &root, true).unwrap();
        let signer = |_: &Path| -> Result<String> { bail!("sem assinatura") };
        let mut seen = Vec::new();
        for (fake, id) in [(Fake(200, b"outra coisa".to_vec()), "dlss-sr"), (Fake(404, Vec::new()), "dlss-fg"), (Fake(200, b"MZ falso".to_vec()), "vcruntime")] {
            let e = bring(&fake, &root, id, &state, &signer, &AtomicBool::new(false), &mut |a, b| seen.push((a, b)), &permit);
            assert!(e.is_err(), "{id}");
        }
        assert_eq!(seen, [(11, 11), (8, 8)]);
        let stopped = bring(&Fake(200, vec![1]), &root, "sdl3", &state, &signer, &AtomicBool::new(true), &mut |_, _| (), &permit);
        assert!(format!("{:#}", stopped.unwrap_err()).contains("Cancelado"));
        assert!(fs::read_dir(&root).unwrap().next().is_none(), "nada foi gravado");
        assert!(!state.join("baixados").exists());
    }

    #[test]
    fn every_offer_is_a_known_component_with_a_safe_address() {
        for o in &OFFERS {
            assert!(components::find(o.id).is_some(), "{}", o.id);
            assert!(o.url.starts_with("https://github.com/") || o.url.starts_with("https://aka.ms/"));
        }
        assert!(offer("xess").is_none());
    }
}
