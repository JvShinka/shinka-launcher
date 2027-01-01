//! Everything the game can use in this PC, in one list: what is in place, what is missing, and how
//! Shinka gets it. Used by Diagnóstico, Instalação and by the first steps.
use super::{
    components::{self, FileState, Signer},
    drivers::{self, Latest},
    fetch,
    guard::Permit,
    machine::Machine,
    nvidia,
};
use anyhow::{Context, Result, ensure};
use larp_launcher::{
    sm86_fg,
    updater::{CancelToken, HttpClient},
};
use std::{fs, path::Path, sync::atomic::{AtomicBool, Ordering}};

pub const DRIVER: &str = "driver";
pub const SM86: &str = "sm86";
pub const NEURAL: &str = "dlss5";
const NEURAL_FILE: &str = "nvngx_dlssnr.dll";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Ready,
    /// Part of the engine or of the card: there is nothing to install.
    BuiltIn,
    Missing,
    Old,
    /// Could not be told.
    Unknown,
    /// The maker does not publish it.
    Unpublished,
}

/// How Shinka gets something by itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Get {
    Component(&'static str),
    Driver(Latest),
    Sm86,
}

impl Get {
    pub fn bytes(&self) -> u64 {
        match self {
            Self::Component(id) => fetch::offer(id).map_or(0, |o| o.bytes),
            Self::Driver(l) => l.bytes,
            Self::Sm86 => 145_644_848,
        }
    }
    pub fn from(&self) -> &'static str {
        match self {
            Self::Component(id) => fetch::offer(id).map_or("", |o| o.from),
            Self::Driver(l) => l.from(),
            Self::Sm86 => "de terceiros, sdli1995 no GitHub",
        }
    }
    pub fn detail(&self, now: &str) -> String {
        let mut out = format!("{}  •  {}", super::shaders::size(self.bytes()), self.from());
        if let Self::Driver(Latest { version: Some(new), .. }) = self {
            // AMD numbers the driver and its package differently, so only NVIDIA's can be compared by eye.
            let from = if matches!(self, Self::Driver(l) if l.maker == drivers::NVIDIA) && !now.is_empty() { format!("{now} → {new}") } else { format!("Versão {new}") };
            out = format!("{from}  •  {out}");
        }
        out
    }
    /// Windows asks for the administrator's permission.
    pub fn asks(&self) -> bool {
        match self {
            Self::Component(id) => fetch::offer(id).is_some_and(|o| o.installs),
            Self::Driver(_) => true,
            Self::Sm86 => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub id: &'static str,
    pub name: String,
    pub note: String,
    pub state: State,
    pub get: Option<Get>,
    /// The version in this PC, when it matters.
    pub now: String,
}

impl Part {
    /// Its size and where it comes from, after the versions when it is an update.
    pub fn detail(&self) -> String {
        self.get.as_ref().map_or_else(String::new, |g| g.detail(&self.now))
    }
    /// Goes along with "install everything".
    pub fn due(&self) -> bool {
        matches!(self.state, State::Missing | State::Old) && self.get.is_some()
    }
    pub fn licence(&self) -> &'static str {
        components::find(self.id).map_or("", |c| c.licence.as_str())
    }
}

/// An RTX that NVIDIA leaves without frame generation.
pub fn wants_unlock(pc: &Machine) -> bool {
    pc.rtx() && matches!(pc.hw.arch_name(), "turing" | "ampere")
}

/// Asks the maker of this card. In words when it does not answer. Tests never use the network.
pub fn latest(pc: &Machine) -> Result<Latest, String> {
    if cfg!(test) {
        return Err("Sem rede nos testes".into());
    }
    drivers::look(&larp_launcher::updater::WinHttpClient, pc).map_err(|e| format!("{e:#}"))
}

/// DLSS 5 in this folder, in any of the places the engine looks.
pub fn neural(root: &Path) -> bool {
    ["", "fp8", "fp16", "standard"].iter().any(|d| root.join("bin/dlssnr").join(d).join(NEURAL_FILE).is_file())
}

/// Puts in place the DLSS 5 file the person already has. NVIDIA does not publish it on its own, so
/// Shinka does not download it, and it only takes one with NVIDIA's signature, as the card does.
pub fn take_neural(root: &Path, from: &Path, signer: Signer, _permit: &Permit) -> Result<usize> {
    let mut found = None;
    let mut folders = vec![(from.to_owned(), 0)];
    while let Some((folder, depth)) = folders.pop() {
        let file = folder.join(NEURAL_FILE);
        if file.is_file() {
            found = Some(file);
            break;
        }
        if depth < 4 {
            let inside = fs::read_dir(&folder).into_iter().flatten().flatten();
            folders.extend(inside.filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| (e.path(), depth + 1)));
        }
    }
    let file = found.with_context(|| format!("Não achei o {NEURAL_FILE} nesta pasta"))?;
    let who = signer(&file).with_context(|| format!("O {NEURAL_FILE} não tem assinatura válida, e a placa recusaria"))?;
    ensure!(who == "NVIDIA Corporation", "O {NEURAL_FILE} é assinado por {who}, não pela NVIDIA");
    // The engine takes this build on every RTX.
    let to = root.join("bin/dlssnr/fp16");
    fs::create_dir_all(&to)?;
    let part = to.join("nvngx_dlssnr.part");
    fs::copy(&file, &part).and_then(|_| fs::rename(&part, to.join(NEURAL_FILE))).inspect_err(|_| drop(fs::remove_file(&part))).context("O arquivo não pôde ser copiado")?;
    Ok(1)
}

/// Reads the folder. `driver` is what the maker said, or why it did not.
pub fn parts(root: &Path, pc: &Machine, driver: &Result<Latest, String>, signer: Signer) -> Vec<Part> {
    let seen = components::look(root, signer);
    let (vendor, arch, rtx) = (pc.hw.vendor_name(), pc.hw.arch_name(), pc.rtx());
    let mut out = Vec::new();
    let mut component = |id: &'static str, name: &str, note: &str| {
        let state = match seen.iter().find(|s| s.id == id).map(|s| s.state()) {
            Some(FileState::Intact) => State::Ready,
            // A newer one from Microsoft is as good.
            Some(FileState::Other) if id == "vcruntime" => State::Ready,
            Some(FileState::Other) => State::Old,
            _ => State::Missing,
        };
        let get = fetch::offer(id).map(|_| Get::Component(id));
        let note = if state == State::Ready || get.is_some() { note.to_owned() } else { format!("{note} Vem no pacote do Shinka: extraia o ZIP de novo.") };
        let note = if state == State::Old { format!("{note} Esta é outra versão, sem teste com o Shinka.") } else { note };
        out.push(Part { id, name: name.into(), note, state, get, now: String::new() });
    };
    if rtx {
        component(nvidia::ID, "DLSS completo", "Upscaling, Ray Reconstruction, Frame Generation, Multi Frame Generation e Reflex.");
    }
    component("fsr", "AMD FSR", if vendor == "amd" { "Upscaling e geração de quadros da sua placa." } else { "Upscaling e geração de quadros. Serve em qualquer placa." });
    component("xess", "Intel XeSS", "Upscaling da Intel. Serve em qualquer placa.");
    component("agility", "DirectX 12", "A parte do DirectX que o jogo leva com ele. O resto já está no Windows.");
    component("directstorage", "DirectStorage", "Carrega as texturas direto do SSD.");
    component("vcruntime", "Visual C++", "Componente da Microsoft que o jogo precisa para abrir.");
    component("sdl3", "SDL", "Controles e janela do jogo.");

    let mut fixed = |id, name: &str, note: &str, state, get| out.push(Part { id, name: name.into(), note: note.into(), state, get, now: if id == DRIVER { pc.hw.driver_version.clone().unwrap_or_default() } else { String::new() } });
    if rtx {
        match arch {
            "turing" | "ampere" => {
                let state = if sm86_fg::is_installed(root) { State::Ready } else { State::Missing };
                fixed(SM86, "Desbloqueio do Frame Generation", "Para RTX 20 e 30. É de terceiros, não da NVIDIA.", state, Some(Get::Sm86));
            }
            "ada" => fixed("mfg", "Desbloqueio do Multi Frame Generation", "O motor do Shinka já libera na RTX 40.", State::BuiltIn, None),
            _ => fixed("mfg", "Multi Frame Generation", "A RTX 50 já faz por conta própria.", State::BuiltIn, None),
        }
    }
    fixed("engine", "Path tracing e Frame Warp", "Fazem parte do motor. É só ligar em Gráficos.", State::BuiltIn, None);
    if rtx {
        if neural(root) {
            fixed(NEURAL, "DLSS 5", "O arquivo está na pasta do Shinka.", State::Ready, None);
        } else {
            fixed(NEURAL, "DLSS 5", "A NVIDIA não publica este arquivo para download, então ele não entra sozinho. Se você já tem o nvngx_dlssnr.dll, escolha a pasta dele.", State::Unpublished, None);
        }
    }
    let have = format!("Versão neste PC: {}.", pc.driver());
    let (note, state, get) = match driver {
        Ok(l) => {
            let new = l.version.as_ref().map_or(" A Intel só publica o assistente dela, que procura o driver certo.".to_owned(), |v| format!(" Mais novo da {}: {v}.", l.from()));
            let state = match l.newer {
                Some(true) => State::Old,
                Some(false) => State::Ready,
                None => State::Unknown,
            };
            (have + &new, state, (state != State::Ready).then(|| Get::Driver(l.clone())))
        }
        Err(why) => (format!("{have} {why}."), State::Unknown, None),
    };
    fixed(DRIVER, "Driver de vídeo", &note, state, get);
    out
}

/// Downloads one of them and puts it in place. `work` is the launcher's own folder, emptied at the end.
#[allow(clippy::too_many_arguments)]
pub fn bring(client: &(dyn HttpClient + Sync), root: &Path, get: &Get, work: &Path, signer: Signer, cancel: &AtomicBool, show: &mut dyn FnMut(u64, u64), permit: &Permit) -> Result<()> {
    match get {
        Get::Component(id) => fetch::bring(client, root, id, work, signer, cancel, show, permit).map(drop),
        Get::Driver(latest) => {
            let dir = work.join("baixados").join(DRIVER);
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir)?;
            let result = drivers::bring(client, latest, &dir, signer, cancel, show);
            let _ = fs::remove_dir_all(&dir);
            let _ = fs::remove_dir(work.join("baixados"));
            result
        }
        Get::Sm86 => {
            let token = CancelToken::default();
            let mut progress = |p: larp_launcher::updater::UpdateProgress| {
                if cancel.load(Ordering::Relaxed) {
                    token.cancel();
                }
                show(p.bytes_done, p.bytes_total.unwrap_or_else(|| get.bytes()));
            };
            sm86_fg::RELEASE.download_and_stage(client, &token, root, &mut progress).context("O desbloqueio não foi baixado")?.install(root)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;

    fn on(vendor: u32, gpu: &str, arch: &str, driver: Result<Latest, String>) -> Vec<Part> {
        let dir = tempfile::tempdir().unwrap();
        let mut pc = Machine::sample();
        (pc.hw.vendor, pc.hw.gpu, pc.hw.gpu_arch) = (Some(vendor), Some(gpu.into()), Some(arch.into()));
        parts(dir.path(), &pc, &driver, &|_: &Path| -> Result<String> { bail!("sem assinatura") })
    }
    fn latest(maker: u32, newer: Option<bool>) -> Result<Latest, String> {
        Ok(Latest { maker, version: Some("1.2".into()), url: "https://x".into(), bytes: 9, newer })
    }
    fn part<'a>(list: &'a [Part], id: &str) -> Option<&'a Part> {
        list.iter().find(|p| p.id == id)
    }

    #[test]
    fn the_file_of_dlss_5_goes_in_only_with_the_signature_of_its_maker() {
        let d = tempfile::tempdir().unwrap();
        let (root, from, state) = (d.path().join("shinka"), d.path().join("meu"), d.path().join("estado"));
        fs::create_dir_all(from.join("dentro")).unwrap();
        fs::create_dir_all(&root).unwrap();
        let permit = crate::core::guard::permit_in(&state, &root, true).unwrap();
        let take = |signer: Signer| take_neural(&root, &from, signer, &permit);
        assert!(take(&|_: &Path| Ok("NVIDIA Corporation".into())).is_err(), "no file");
        fs::write(from.join("dentro").join(NEURAL_FILE), b"x").unwrap();
        assert!(take(&|_: &Path| bail!("sem assinatura")).is_err() && take(&|_: &Path| Ok("Outro".into())).is_err() && !neural(&root));
        assert_eq!(take(&|_: &Path| Ok("NVIDIA Corporation".into())).unwrap(), 1);
        assert!(neural(&root) && from.join("dentro").join(NEURAL_FILE).is_file());
    }

    #[test]
    fn each_card_gets_its_own_list() {
        let rtx = on(drivers::NVIDIA, "NVIDIA GeForce RTX 4070", "ada", latest(drivers::NVIDIA, Some(true)));
        assert!(part(&rtx, nvidia::ID).unwrap().due() && part(&rtx, DRIVER).unwrap().due());
        assert_eq!(part(&rtx, "mfg").unwrap().state, State::BuiltIn);
        assert_eq!(part(&rtx, NEURAL).unwrap().state, State::Unpublished);
        assert_eq!(rtx.last().unwrap().id, DRIVER, "the driver goes last");

        let old = on(drivers::NVIDIA, "NVIDIA GeForce RTX 3070", "ampere", latest(drivers::NVIDIA, Some(false)));
        let unlock = part(&old, SM86).unwrap();
        assert!(unlock.due() && unlock.detail().contains("terceiros"), "it says it is not the maker's");
        assert!(!part(&old, DRIVER).unwrap().due());

        let amd = on(drivers::AMD, "AMD Radeon RX 7800 XT", "rdna3", latest(drivers::AMD, Some(true)));
        assert!(part(&amd, nvidia::ID).is_none() && part(&amd, NEURAL).is_none() && part(&amd, "fsr").is_some());
        assert!(part(&amd, DRIVER).unwrap().due());
        let offline = on(drivers::AMD, "AMD Radeon RX 7800 XT", "rdna3", Err("Sem internet".into()));
        assert_eq!(part(&offline, DRIVER).unwrap().get, None);
    }
}
