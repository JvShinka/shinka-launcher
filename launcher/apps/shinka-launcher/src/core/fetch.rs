//! Downloads a maker's library when the user asks for it, with its licence named before the click. Only the
//! addresses written here are used, always over HTTPS. Big files come in several connections at once. A library is taken only if it is the published file, byte by byte. Microsoft's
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
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};

pub struct Offer {
    pub id: &'static str,
    url: &'static str,
    pub bytes: u64,
    /// Where it comes from, for the user.
    pub from: &'static str,
    /// An installer: Windows asks for the administrator's permission.
    pub installs: bool,
}

const OFFERS: [Offer; 5] = [
    Offer { id: "nvidia", url: "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip", bytes: 276_016_170, from: "NVIDIA, no GitHub", installs: false },
    // Microsoft's packages are ZIP files with another name.
    Offer { id: "agility", url: "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.621.0/microsoft.direct3d.d3d12.1.621.0.nupkg", bytes: 35_577_910, from: "Microsoft, no NuGet", installs: false },
    Offer { id: "directstorage", url: "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.directstorage/1.4.0/microsoft.direct3d.directstorage.1.4.0.nupkg", bytes: 4_521_454, from: "Microsoft, no NuGet", installs: false },
    Offer { id: "sdl3", url: "https://github.com/libsdl-org/SDL/releases/download/release-3.4.20/SDL3-3.4.20-win32-x64.zip", bytes: 1_300_000, from: "SDL, no GitHub", installs: false },
    Offer { id: "vcruntime", url: "https://aka.ms/vs/17/release/vc_redist.x64.exe", bytes: 26_900_000, from: "Microsoft", installs: true },
];

/// How a component can be downloaded. The others come with Shinka.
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

/// Files from this size on are worth several connections.
const BIG: u64 = 32 << 20;
const LANES: usize = 8;
const PIECE: u64 = 16 << 20;

/// Learns the size of a file from a server that gives parts of it.
struct Probe(Option<u64>);
impl ResponseSink for Probe {
    fn head(&mut self, head: &ResponseHead) -> Result<()> {
        ensure!(head.status == 206, "o servidor não entrega por partes");
        self.0 = head.content_range.as_deref().and_then(|r| r.strip_prefix("bytes 0-0/")?.trim().parse().ok());
        Ok(())
    }
    fn chunk(&mut self, _: &[u8]) -> Result<()> {
        Ok(())
    }
}

/// The size of a file, without downloading it.
pub fn size(client: &(dyn HttpClient + Sync), url: &str, headers: &[(&str, &str)]) -> Result<u64> {
    let mut probe = Probe(None);
    let headers: Vec<_> = headers.iter().copied().chain([("Range", "bytes=0-0")]).collect();
    client.stream(url, 64 << 10, &headers, &mut probe, &CancelToken::default())?;
    probe.0.filter(|n| *n > 0).context("o servidor não informou o tamanho")
}

/// One part of a file, written where it belongs.
struct Piece<'a> {
    file: &'a fs::File,
    at: u64,
    end: u64,
    got: &'a AtomicU64,
    stop: &'a dyn Fn() -> bool,
}

impl ResponseSink for Piece<'_> {
    fn head(&mut self, head: &ResponseHead) -> Result<()> {
        let right = head.content_range.as_deref().is_some_and(|r| r.starts_with(&format!("bytes {}-", self.at)));
        ensure!(head.status == 206 && right, "o servidor respondeu {} a uma parte", head.status);
        Ok(())
    }
    fn chunk(&mut self, bytes: &[u8]) -> Result<()> {
        use std::os::windows::fs::FileExt;
        ensure!(!(self.stop)(), "Cancelado");
        ensure!(self.at + bytes.len() as u64 <= self.end, "veio mais do que o pedido");
        let mut left = bytes;
        while !left.is_empty() {
            let n = self.file.seek_write(left, self.at)?;
            ensure!(n > 0, "o disco não aceitou a gravação");
            self.at += n as u64;
            left = &left[n..];
        }
        self.got.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        Ok(())
    }
}

/// Downloads a file, in several connections when it is big and the server allows it. What arrives is
/// checked by the caller.
#[allow(clippy::too_many_arguments)]
pub fn download(client: &(dyn HttpClient + Sync), url: &str, headers: &[(&str, &str)], to: &Path, expected: u64, most: u64, cancel: &AtomicBool, show: &mut dyn FnMut(u64, u64)) -> Result<()> {
    ensure!(!cancel.load(Ordering::Relaxed), "Cancelado");
    if expected >= BIG
        && let Ok(total) = size(client, url, headers)
    {
        ensure!(total <= most, "o arquivo é maior do que o esperado");
        match lanes(client, url, headers, to, total, cancel, show) {
            Ok(()) => return Ok(()),
            Err(e) if cancel.load(Ordering::Relaxed) => return Err(e),
            // One connection is slower, and some networks only allow that.
            Err(_) => {}
        }
    }
    let mut sink = ToFile { file: fs::File::create(to)?, got: 0, total: expected, most, cancel, show };
    client.stream(url, most as usize, headers, &mut sink, &CancelToken::default()).context("O download não terminou")?;
    sink.file.sync_all()?;
    Ok(())
}

fn lanes(client: &(dyn HttpClient + Sync), url: &str, headers: &[(&str, &str)], to: &Path, total: u64, cancel: &AtomicBool, show: &mut dyn FnMut(u64, u64)) -> Result<()> {
    let file = fs::File::create(to)?;
    file.set_len(total).context("Não há espaço para o download")?;
    let (got, next, failed) = (AtomicU64::new(0), AtomicU64::new(0), AtomicBool::new(false));
    let stop = || cancel.load(Ordering::Relaxed) || failed.load(Ordering::Relaxed);
    let lane = || -> Result<()> {
        loop {
            let from = next.fetch_add(PIECE, Ordering::Relaxed);
            if from >= total {
                return Ok(());
            }
            let end = (from + PIECE).min(total);
            let mut piece = Piece { file: &file, at: from, end, got: &got, stop: &stop };
            let mut tries = 0;
            // A connection that fell goes on from where it was.
            while piece.at < end {
                let range = format!("bytes={}-{}", piece.at, end - 1);
                let headers: Vec<_> = headers.iter().copied().chain([("Range", range.as_str())]).collect();
                let before = piece.at;
                let result = client.stream(url, PIECE as usize, &headers, &mut piece, &CancelToken::default());
                ensure!(!stop(), "Cancelado");
                if piece.at < end {
                    tries = if piece.at > before { 0 } else { tries + 1 };
                    if tries >= 3 {
                        return Err(result.err().unwrap_or_else(|| anyhow::anyhow!("a conexão terminou antes da hora")));
                    }
                    std::thread::sleep(Duration::from_millis(300));
                }
            }
        }
    };
    std::thread::scope(|s| {
        let running: Vec<_> = (0..LANES)
            .map(|_| s.spawn(|| lane().inspect_err(|_| failed.store(true, Ordering::Relaxed))))
            .collect();
        while running.iter().any(|r| !r.is_finished()) {
            show(got.load(Ordering::Relaxed), total);
            std::thread::sleep(Duration::from_millis(50));
        }
        running.into_iter().try_for_each(|r| r.join().unwrap_or_else(|_| bail!("o download falhou")))
    })?;
    show(total, total);
    file.sync_all()?;
    Ok(())
}

/// Downloads one component and puts it in place. `work` is a folder of the launcher, emptied at the end.
#[allow(clippy::too_many_arguments)]
pub fn bring(client: &(dyn HttpClient + Sync), root: &Path, id: &str, work: &Path, signer: Signer, cancel: &AtomicBool, show: &mut dyn FnMut(u64, u64), permit: &Permit) -> Result<usize> {
    let offer = offer(id).context("Este componente só pode ser baixado na página do fabricante")?;
    let dir = work.join("baixados").join(offer.id);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    let result = (|| {
        let to = dir.join(offer.url.rsplit('/').next().unwrap_or("arquivo")).with_extension(if offer.installs { "exe" } else { "zip" });
        download(client, offer.url, &[], &to, offer.bytes, offer.bytes * 2, cancel, show)?;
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
        for (fake, id) in [(Fake(200, b"outra coisa".to_vec()), "sdl3"), (Fake(404, Vec::new()), "sdl3"), (Fake(200, b"MZ falso".to_vec()), "vcruntime")] {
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
            assert!(["https://github.com/NVIDIA-RTX/", "https://github.com/libsdl-org/", "https://api.nuget.org/v3-flatcontainer/microsoft.", "https://aka.ms/"].iter().any(|h| o.url.starts_with(h)), "{}", o.url);
        }
        assert!(offer(crate::core::nvidia::ID).unwrap().url.ends_with(crate::core::nvidia::PACKAGE));
        assert!(offer("xess").is_none());
    }

    /// Gives parts, and drops each connection once in the middle.
    struct Parts(Vec<u8>, AtomicU64);
    impl HttpClient for Parts {
        fn get_bytes(&self, _: &str, _: usize) -> Result<Vec<u8>> {
            unreachable!()
        }
        fn get_bytes_with_headers(&self, _: &str, _: usize, _: &[(&str, &str)]) -> Result<Vec<u8>> {
            unreachable!()
        }
        fn stream(&self, _: &str, _: usize, headers: &[(&str, &str)], sink: &mut dyn ResponseSink, _: &CancelToken) -> Result<()> {
            let range = headers.iter().find(|h| h.0 == "Range").expect("only parts").1.strip_prefix("bytes=").unwrap();
            let (a, b) = range.split_once('-').unwrap();
            let (a, b) = (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap());
            sink.head(&ResponseHead { status: 206, content_length: Some((b - a + 1) as u64), content_range: Some(format!("bytes {a}-{b}/{}", self.0.len())) })?;
            let end = if self.1.fetch_add(1, Ordering::Relaxed) % 2 == 1 { a + (b - a) / 2 } else { b };
            self.0[a..=end].chunks(1 << 20).try_for_each(|c| sink.chunk(c))
        }
    }

    #[test]
    fn a_big_file_comes_in_parts_and_is_whole_at_the_end() {
        let dir = tempfile::tempdir().unwrap();
        let bytes: Vec<u8> = (0..BIG + 12_345).map(|i| (i * 31 % 251) as u8).collect();
        let to = dir.path().join("grande");
        let mut last = (0, 0);
        let client = Parts(bytes.clone(), AtomicU64::new(0));
        download(&client, "https://x", &[], &to, BIG, 2 * BIG, &AtomicBool::new(false), &mut |a, b| last = (a, b)).unwrap();
        assert!(fs::read(&to).unwrap() == bytes);
        assert_eq!(last, (bytes.len() as u64, bytes.len() as u64));
        assert!(download(&client, "https://x", &[], &to, BIG, BIG, &AtomicBool::new(false), &mut |_, _| ()).is_err(), "bigger than allowed");
    }
}
