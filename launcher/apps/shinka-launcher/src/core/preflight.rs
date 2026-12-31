//! Checks this PC against what the game's engine asks for. Everything here only reads: nothing is
//! installed, changed or sent. What could not be read is called "Não verificado", never compatible.
use super::{machine::gib, pe};
use anyhow::{Result, ensure};
use larp_launcher::{
    discover::{self, Hardware},
    native_preflight::{
        CapabilityCheck, CapabilityProbe, CheckSeverity, D3d12Runtime, GpuCapabilities, NativeCapabilities, NativePreflightPolicy,
        NativeProbeRequest, SystemCapabilityProbe,
    },
    pagefile,
    preflight::{HealthSeverity, pagefile_check},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Verdict {
    Block,
    Attention,
    Caveat,
    Unchecked,
    Optional,
    Compatible,
    NotApplicable,
}

impl Verdict {
    pub fn title(self) -> &'static str {
        match self {
            Self::Block => "Bloqueio",
            Self::Attention => "Atenção",
            Self::Caveat => "Compatível com ressalvas",
            Self::Unchecked => "Não verificado",
            Self::Optional => "Opcional",
            Self::Compatible => "Compatível",
            Self::NotApplicable => "Não se aplica",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Area {
    Cpu,
    Gpu,
    Direct3d,
    Memory,
    Storage,
    Power,
    System,
    Programs,
}

impl Area {
    pub const ALL: [Self; 8] = [Self::Power, Self::Cpu, Self::Gpu, Self::Direct3d, Self::Memory, Self::Storage, Self::System, Self::Programs];
    pub fn title(self) -> &'static str {
        match self {
            Self::Cpu => "Processador",
            Self::Gpu => "Placas de vídeo e driver",
            Self::Direct3d => "Direct3D 12",
            Self::Memory => "Memória",
            Self::Storage => "Disco",
            Self::Power => "Prontidão de desempenho",
            Self::System => "Windows, tela e som",
            Self::Programs => "Programas e bibliotecas",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub area: Area,
    pub name: String,
    pub verdict: Verdict,
    pub found: String,
    /// Why it matters, and what to do. Empty when there is nothing to say.
    pub note: String,
    /// The maker's official page, when it helps.
    pub link: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Report {
    /// Local time, already written for people.
    pub when: String,
    /// The card, driver and package it was made for. Another one makes it old.
    pub key: String,
    pub items: Vec<Item>,
}

impl Report {
    pub fn worst(&self) -> Verdict {
        // What nobody can read, like the temperature, does not hide what was read.
        self.items.iter().map(|i| i.verdict).filter(|v| *v != Verdict::Unchecked).min().unwrap_or(Verdict::Unchecked)
    }
    pub fn blocks(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|i| i.verdict == Verdict::Block)
    }
    pub fn load(state: &Path) -> Option<Self> {
        serde_json::from_slice(&fs::read(state.join(CACHE)).ok()?).ok()
    }
    pub fn save(&self, state: &Path) -> Result<()> {
        fs::create_dir_all(state)?;
        let temp = state.join("verificacao.json.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        Ok(fs::rename(temp, state.join(CACHE))?)
    }
}

const CACHE: &str = "verificacao.json";

/// What a report depends on. When any part changes, the check is made again.
pub fn key(hw: &Hardware, root: &Path) -> String {
    let build = fs::read(root.join(super::own::PACKAGE))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v["build"].as_u64())
        .unwrap_or(0);
    format!("{} | {} | {build}", hw.gpu.as_deref().unwrap_or("?"), hw.driver_version.as_deref().unwrap_or("?"))
}

/// One card, as Windows lists it.
#[derive(Clone, Debug, Default)]
pub struct Adapter {
    pub caps: GpuCapabilities,
    pub runtime: Option<D3d12Runtime>,
    pub dedicated_mib: u64,
    pub shared_mib: u64,
    /// What Windows lets one program use now.
    pub budget_mib: Option<u64>,
    /// How many times Windows lists it.
    pub listed: u32,
}

/// Everything read from the PC, apart from the rules, so the rules can be tried on PCs that are not here.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub cpu: String,
    /// "AMD" or "Intel", with the installed chipset package and its version.
    pub cpu_maker: Option<&'static str>,
    pub chipset: Option<(String, String)>,
    pub cores: Option<usize>,
    pub threads: usize,
    /// Instructions this package was built for, beyond the common base. None when the package does not say.
    pub build_needs: Option<Vec<String>>,
    /// Those that this processor lacks.
    pub build_lacks: Vec<String>,
    /// In Windows' order of preference for games. The first is the one the engine takes.
    pub adapters: Vec<Adapter>,
    /// The card the last match used, by its own log.
    pub used: Option<String>,
    pub native: Option<NativeCapabilities>,
    pub native_error: Option<String>,
    pub ram_mib: u64,
    pub ram_free_mib: u64,
    pub commit_mib: u64,
    pub commit_free_mib: u64,
    pub planned: Option<pagefile::Pagefile>,
    pub hw: Hardware,
    pub power: super::power::Power,
    pub generation: bool,
    pub hdr: Option<bool>,
    pub sound_outputs: Option<u32>,
    /// What the user told Windows about the game's card: 1 saves energy, 2 is the strongest.
    pub preference: Option<u32>,
    /// Each program with the libraries it lacks, or why it could not be read.
    pub programs: Vec<(String, Result<Vec<String>, String>)>,
}

fn has(name: &str) -> Option<bool> {
    macro_rules! ask {
        ($($n:tt)*) => { match name { $($n => Some(std::arch::is_x86_feature_detected!($n)),)* _ => None } };
    }
    ask!("adx" "aes" "pclmulqdq" "rdseed" "sha" "sse4a" "vaes" "vpclmulqdq" "xsave" "xsavec" "xsaveopt" "xsaves" "avx512f" "avx512bw" "avx512vl")
}

#[derive(Deserialize)]
struct Built {
    cpu: Option<Vec<String>>,
}

fn build_needs(root: &Path) -> Option<Vec<String>> {
    serde_json::from_slice::<Built>(&fs::read(root.join(super::own::PACKAGE)).ok()?).ok()?.cpu
}

/// Only the ones that exist are looked at. Packages came with both sets of names.
const PROGRAMS: [&str; 10] = ["ShinkaJogo.exe", "larp.exe", "ShinkaLauncher.exe", "nativo/ShinkaNativo.exe", "tools/larp_runtime.dll", "tools/larp_hal.dll", "tools/larp-convert.exe", "tools/shinka_runtime.dll", "tools/shinka_h.dll", "tools/shinka-convert.exe"];

pub fn gather(root: &Path, hw: Hardware, generation: bool, used: Option<String>, cancel: &AtomicBool, show: &dyn Fn(&'static str)) -> Result<Facts> {
    let step = |text| {
        show(text);
        ensure!(!cancel.load(Ordering::Relaxed), "Cancelado");
        Ok(())
    };
    step("Lendo o processador e a memória")?;
    let pc = super::machine::detect(None);
    let build_needs = build_needs(root);
    let build_lacks = build_needs.iter().flatten().filter(|n| has(n) == Some(false)).cloned().collect();
    let (commit_mib, commit_free_mib) = commit();
    step("Testando cada placa de vídeo")?;
    let mut adapters: Vec<Adapter> = Vec::new();
    let (mut native, mut native_error) = (None, None);
    for (luid, mut a) in cards() {
        ensure!(!cancel.load(Ordering::Relaxed), "Cancelado");
        // Windows can list one card twice.
        if let Some(same) = adapters.iter_mut().find(|o| (o.caps.vendor_id, o.caps.device_id, o.dedicated_mib) == (a.caps.vendor_id, a.caps.device_id, a.dedicated_mib)) {
            same.listed += 1;
            continue;
        }
        match SystemCapabilityProbe.probe(&NativeProbeRequest { source_dir: root, install_dir: root, adapter_luid: Some(luid) }) {
            Ok(caps) => {
                if let Some(gpu) = &caps.gpu {
                    a.caps = gpu.clone();
                }
                a.runtime = Some(caps.d3d12.clone());
                native.get_or_insert(caps);
            }
            Err(e) => native_error = Some(format!("{e:#}")),
        }
        adapters.push(a);
    }
    if native.is_none() {
        // Without any card the rest of the PC is still worth reading.
        match SystemCapabilityProbe.probe(&NativeProbeRequest { source_dir: root, install_dir: root, adapter_luid: None }) {
            Ok(caps) => native = Some(caps),
            Err(e) => native_error = Some(format!("{e:#}")),
        }
    }
    step("Conferindo programas e bibliotecas")?;
    let system = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32");
    let programs = PROGRAMS
        .iter()
        .filter(|p| root.join(p).is_file())
        .map(|p| {
            // The tools load their libraries from the installation's folder.
            let lacking = pe::missing(&root.join(p), &system).map(|l| l.into_iter().filter(|n| !root.join(n).is_file()).collect());
            ((*p).to_owned(), lacking.map_err(|e| format!("{e:#}")))
        })
        .collect();
    step("Conferindo Windows, tela e som")?;
    let cpu_maker = cpu_maker(&pc.cpu_name());
    Ok(Facts {
        cpu_maker,
        chipset: cpu_maker.and_then(super::chipset::installed),
        cpu: pc.cpu_name(),
        cores: pc.cores,
        threads: pc.threads,
        build_needs,
        build_lacks,
        adapters,
        used,
        native,
        native_error,
        ram_mib: pc.ram_total_mib,
        ram_free_mib: pc.ram_free_mib,
        commit_mib,
        commit_free_mib,
        planned: pagefile::planned_on_system_drive(),
        hw,
        power: super::power::read(),
        generation,
        hdr: hdr(),
        preference: preference(root),
        sound_outputs: Some(unsafe { windows::Win32::Media::Audio::waveOutGetNumDevs() }),
        programs,
    })
}

/// "Elementos gráficos" of Windows, for the programs of the game in this folder.
fn preference(root: &Path) -> Option<u32> {
    use windows::{
        Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
        core::{HSTRING, w},
    };
    ["ShinkaJogo.exe", "larp.exe", "nativo\\ShinkaNativo.exe"].iter().map(|n| root.join(n)).filter(|p| p.is_file()).find_map(|exe| {
        let mut text = [0u16; 512];
        let mut bytes = size_of_val(&text) as u32;
        let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\DirectX\\UserGpuPreferences"), &HSTRING::from(exe.as_os_str()), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut bytes)) };
        if read != ERROR_SUCCESS {
            return None;
        }
        chosen(&String::from_utf16_lossy(&text[..(bytes as usize / 2).min(text.len())]))
    })
}

/// "GpuPreference=2;", among other things that Windows keeps in the same text.
fn chosen(text: &str) -> Option<u32> {
    text.split(';').find_map(|part| part.trim_matches(char::from(0)).trim().strip_prefix("GpuPreference=")?.parse().ok())
}

fn commit() -> (u64, u64) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    match unsafe { GlobalMemoryStatusEx(&mut m) } {
        Ok(()) => (m.ullTotalPageFile >> 20, m.ullAvailPageFile >> 20),
        Err(_) => (0, 0),
    }
}

/// The card the game takes, as Windows' counters call it.
pub fn game_card() -> Option<u64> {
    cards().first().map(|c| c.0)
}

/// What Windows lets one program use now on that card, and the RAM it may borrow. Never added together.
pub fn game_memory() -> (Option<u64>, Option<u64>) {
    cards().first().map_or((None, None), |(_, a)| (a.budget_mib, Some(a.shared_mib)))
}

/// Every real card, the one Windows prefers for games first. No serial number is read.
fn cards() -> Vec<(u64, Adapter)> {
    use windows::{Win32::Graphics::Dxgi::*, core::Interface};
    let mut out = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory6>() else { return out };
        for i in 0..16 {
            let Ok(adapter) = factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE) else { break };
            let Ok(d) = adapter.GetDesc1() else { continue };
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            let budget = adapter.cast::<IDXGIAdapter3>().ok().and_then(|a| a.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info).ok()).map(|()| info.Budget >> 20);
            let caps = GpuCapabilities {
                name: String::from_utf16_lossy(&d.Description).trim_end_matches('\0').to_owned(),
                vendor_id: d.VendorId,
                device_id: d.DeviceId,
                ..Default::default()
            };
            let luid = u64::from(d.AdapterLuid.HighPart as u32) << 32 | u64::from(d.AdapterLuid.LowPart);
            out.push((luid, Adapter { caps, runtime: None, dedicated_mib: d.DedicatedVideoMemory as u64 >> 20, shared_mib: d.SharedSystemMemory as u64 >> 20, budget_mib: budget, listed: 1 }));
        }
    }
    out
}

/// Whether any screen shows HDR now.
fn hdr() -> Option<bool> {
    use windows::{
        Win32::Graphics::Dxgi::{Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, *},
        core::Interface,
    };
    let mut seen = None;
    unsafe {
        let factory = CreateDXGIFactory1::<IDXGIFactory1>().ok()?;
        for a in 0..16 {
            let Ok(adapter) = factory.EnumAdapters1(a) else { break };
            for o in 0..16 {
                let Ok(output) = adapter.EnumOutputs(o) else { break };
                if let Some(d) = output.cast::<IDXGIOutput6>().ok().and_then(|o| o.GetDesc1().ok()) {
                    seen = Some(seen == Some(true) || d.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020);
                }
            }
        }
    }
    seen
}

pub fn cpu_maker(name: &str) -> Option<&'static str> {
    if name.contains("AMD") {
        Some("AMD")
    } else if name.contains("Intel") {
        Some("Intel")
    } else {
        None
    }
}

pub fn vendor(id: u32) -> &'static str {
    match id {
        0x10de => "NVIDIA",
        0x1002 | 0x1022 => "AMD",
        0x8086 => "Intel",
        0x5143 | 0x4d4f4351 => "Qualcomm",
        _ => "outro fabricante",
    }
}

/// The maker's page for drivers. Shinka opens it in the browser and never installs a driver.
pub fn driver_page(id: u32) -> Option<&'static str> {
    match id {
        0x10de => Some("https://www.nvidia.com/Download/index.aspx"),
        0x1002 | 0x1022 => Some("https://www.amd.com/en/support/download/drivers.html"),
        0x8086 => Some("https://www.intel.com/content/www/us/en/download-center/home.html"),
        _ => None,
    }
}

pub fn evaluate(f: &Facts) -> Vec<Item> {
    use {Area::*, Verdict::*};
    let mut out: Vec<Item> = Vec::new();
    let mut put = |area, name: &str, verdict, found: String, note: &str| {
        out.push(Item { area, name: name.into(), verdict, found, note: note.into(), link: None });
    };
    let checks: Vec<CapabilityCheck> = f.native.clone().map(|c| NativePreflightPolicy::default().evaluate(c).checks).unwrap_or_default();
    let rated = |id: &str| {
        checks.iter().find(|c| c.id == id).map_or(Unchecked, |c| match c.severity {
            CheckSeverity::Pass => Compatible,
            CheckSeverity::Advisory => Caveat,
            CheckSeverity::Warn => Attention,
            CheckSeverity::Block => Block,
        })
    };

    // ------------------------------------------------------------ processor
    let cores = f.cores.map_or(format!("{} threads", f.threads), |c| format!("{c} núcleos e {} threads", f.threads));
    let base = rated("native.cpu");
    put(Cpu, "Instruções básicas", base, format!("{}, {cores}", f.cpu), if base == Block { "O motor precisa de AVX2, FMA e BMI2 (x86-64-v3). Sem elas o jogo fecha ao abrir." } else { "" });
    match &f.build_needs {
        None => put(Cpu, "Instruções desta compilação", Unchecked, "O pacote não diz para qual processador foi feito".into(), "Neste PC o motor já abriu. Em outro PC só um teste confirma."),
        Some(n) if n.is_empty() => put(Cpu, "Instruções desta compilação", Compatible, "Feita para qualquer processador x86-64-v3".into(), ""),
        Some(_) if f.build_lacks.is_empty() => put(Cpu, "Instruções desta compilação", Compatible, "O processador tem tudo o que ela usa".into(), ""),
        Some(_) => put(Cpu, "Instruções desta compilação", Attention, format!("Faltam {}", f.build_lacks.join(", ")), "Este pacote foi compilado para outro processador. O jogo pode fechar ao abrir. Use um pacote x86-64-v3."),
    }

    if let Some(maker) = f.cpu_maker {
        match &f.chipset {
            Some((name, version)) => put(Cpu, "Driver de chipset", Compatible, format!("{name} {version}"), "Se está em dia, só a página do fabricante diz."),
            None => put(Cpu, "Driver de chipset", Caveat, format!("Pacote de chipset {maker} não encontrado"), "O Windows usa o driver básico. Instale o do fabricante, pela página oficial ou pela da sua placa-mãe."),
        }
    }

    // ------------------------------------------------------------ cards
    if f.adapters.is_empty() {
        put(Gpu, "Placa de vídeo", if f.native_error.is_some() { Unchecked } else { Block }, f.native_error.clone().unwrap_or_else(|| "Nenhuma placa com Direct3D 12 encontrada".into()), "Confira se o driver está instalado.");
    }
    for (i, a) in f.adapters.iter().enumerate() {
        let memory = if a.caps.unified_memory { format!("usa a memória do PC, até {}", gib(a.shared_mib)) } else { format!("{} próprios", gib(a.dedicated_mib)) };
        let found = format!("{}, {memory}", a.caps.name);
        if i > 0 {
            put(Gpu, "Outra placa", NotApplicable, found, "O jogo usa a placa que o Windows prefere para jogos. Esta não atrapalha.");
            continue;
        }
        let (verdict, note) = match (&a.runtime, a.caps.unified_memory) {
            (Some(D3d12Runtime::Unavailable(_)), _) => (Block, "O Direct3D 12 não abriu nesta placa. Atualize o driver e o Windows."),
            (None, _) => (Unchecked, "Não foi possível testar esta placa."),
            (_, true) => (Caveat, "Gráficos integrados dividem a memória com o processador. O jogo não foi testado neste tipo de placa."),
            _ => (Compatible, ""),
        };
        put(Gpu, "Placa do jogo", verdict, found, note);
        let v = a.caps.driver_version.clone().unwrap_or_else(|| "versão desconhecida".into());
        let driver = rated("native.driver");
        put(Gpu, "Driver de vídeo", driver, format!("{} {v}", vendor(a.caps.vendor_id)), match driver {
            Attention => "Abaixo da versão mínima indicada. Baixe só na página oficial do fabricante.",
            Caveat => "Não há versão mínima conhecida para comparar.",
            _ => "",
        });
    }
    if let (Some(used), Some(first)) = (&f.used, f.adapters.first()) {
        let same = used.contains(first.caps.name.as_str()) || first.caps.name.contains(used.as_str());
        put(Gpu, "Placa usada na última partida", if same { Compatible } else { Attention }, used.clone(), if same { "" } else { "O jogo rodou em outra placa. Escolha a mais forte em Configurações do Windows, Tela, Elementos gráficos." });
    }

    // ------------------------------------------------------------ Direct3D
    if let Some(a) = f.adapters.first() {
        let c = &a.caps;
        let ready = !matches!(a.runtime, None | Some(D3d12Runtime::Unavailable(_)));
        let runtime = match &a.runtime {
            Some(D3d12Runtime::Agility { sdk_version }) => format!("Agility SDK {sdk_version}, junto do jogo"),
            Some(D3d12Runtime::System { .. }) => "O do Windows".into(),
            Some(D3d12Runtime::Unavailable(e)) => e.clone(),
            None => "Não testado".into(),
        };
        let v = rated("native.d3d12");
        put(Direct3d, "Direct3D 12", v, runtime, match v {
            Attention => "A biblioteca que acompanha o jogo não abriu. Confira a aba Componentes.",
            Block => "Sem ele o jogo não abre.",
            _ => "",
        });
        if ready {
            let v = rated("native.bindless");
            put(Direct3d, "Shaders e recursos", v, format!("Shader Model {}.{}, Binding Tier {}, barreiras avançadas: {}", c.shader_model >> 4, c.shader_model & 15, c.resource_binding_tier, yes(c.enhanced_barriers)), if v == Compatible { "" } else { "O motor usa Shader Model 6.6, Binding Tier 3 e barreiras avançadas. Atualize o driver e o Windows." });
            let (v, found) = match c.raytracing_tier {
                0 => (Attention, "Sem ray tracing por hardware".to_owned()),
                t if t < 11 => (Caveat, format!("DXR {}.{}", t / 10, t % 10)),
                t => (Compatible, format!("DXR {}.{}", t / 10, t % 10)),
            };
            put(Direct3d, "Ray tracing", v, found, if v == Compatible { "" } else { "A iluminação do jogo usa ray tracing. Só foi testada com DXR 1.1 ou mais novo." });
            let extras = c.wave_ops && c.native_16bit;
            put(Direct3d, "Operações em grupo e 16 bits", if extras { Compatible } else { Caveat }, format!("Em grupo: {}, 16 bits: {}", yes(c.wave_ops), yes(c.native_16bit)), if extras { "" } else { "FSR e XeSS ficam mais lentos ou indisponíveis sem elas." });
            put(Direct3d, "Envio direto para a placa (ReBAR)", if c.gpu_upload_heap { Compatible } else { Optional }, if c.gpu_upload_heap { "Ativo" } else { "Inativo" }.into(), if c.gpu_upload_heap { "" } else { "Ajuda no envio de dados. Depende da placa-mãe e da BIOS, que o Shinka não altera." });
        }
    }

    // ------------------------------------------------------------ memory
    let v = match f.ram_mib {
        0 => Unchecked,
        m if m >= 30_000 => Compatible,
        m if m >= 15_000 => Caveat,
        _ => Attention,
    };
    put(Memory, "Memória RAM", v, format!("{}, {} livres agora", gib(f.ram_mib), gib(f.ram_free_mib)), if matches!(v, Compatible | Unchecked) { "" } else { "O jogo só foi medido com 32 GB. Com menos, feche outros programas." });
    if f.commit_mib == 0 {
        put(Memory, "Memória virtual", Unchecked, "O Windows não informou".into(), "");
    } else {
        let v = match pagefile_check(f.commit_mib, f.ram_mib, f.planned).severity {
            HealthSeverity::Ok => Compatible,
            HealthSeverity::Tip => Caveat,
            _ => Attention,
        };
        put(Memory, "Memória virtual", v, format!("Limite de {}, {} livres (RAM mais arquivo de paginação)", gib(f.commit_mib), gib(f.commit_free_mib)), match v {
            Attention => "O indicado é 24 GB no total. Aumente o arquivo de paginação nas configurações do Windows.",
            Caveat => "O arquivo de paginação já foi aumentado. Falta reiniciar o PC.",
            _ => "",
        });
    }
    if let Some(a) = f.adapters.first() {
        let budget = a.budget_mib.map_or(String::new(), |b| format!(", {} liberados para um programa agora", gib(b)));
        let (v, note) = match a.dedicated_mib {
            _ if a.caps.unified_memory => (Caveat, "A memória da placa sai da RAM."),
            m if m >= 11_500 => (Compatible, ""),
            m if m >= 7_900 => (Caveat, "O jogo só foi medido com 12 GB. Com menos, ele troca texturas mais vezes."),
            _ => (Attention, "Pouca memória de vídeo. Espere texturas trocando e quadros presos."),
        };
        put(Memory, "Memória de vídeo", v, format!("{}{budget}", gib(if a.caps.unified_memory { a.shared_mib } else { a.dedicated_mib })), note);
    }

    // ------------------------------------------------------------ storage
    match &f.native {
        Some(c) => {
            let free = c.install.free_bytes.map(|b| b >> 20);
            let v = match free {
                None => Unchecked,
                Some(m) if m < 10 << 10 => Attention,
                Some(_) => Compatible,
            };
            put(Storage, "Espaço livre", v, free.map_or("Não informado".into(), gib), if v == Attention { "Cache de shaders e saves precisam de espaço. A preparação do jogo confere o dela antes de começar." } else { "" });
            let v = rated("native.fs.install");
            put(Storage, "Formato do disco", v, format!("{:?}", c.install.file_system).to_uppercase(), if v == Compatible { "" } else { "O indicado é NTFS." });
            put(Storage, "Tipo do disco", match c.install.nvme { Some(true) => Compatible, Some(false) => Caveat, None => Unchecked }, match c.install.nvme { Some(true) => "SSD NVMe", Some(false) => "Não é NVMe", None => "Não informado" }.into(), if c.install.nvme == Some(false) { "As texturas chegam mais devagar. Um SSD NVMe é o indicado." } else { "" });
            let v = rated("native.dstorage").min(rated("native.dstoragecore"));
            put(Storage, "DirectStorage", v, match c.dstorage.as_ref().and_then(|d| d.file_version) { Some([a, b, c, _]) => format!("Versão {a}.{b}.{c}"), None => "Não encontrado".into() }, if v == Compatible { "" } else { "Confira a aba Componentes." });
        }
        None => put(Storage, "Disco", Unchecked, f.native_error.clone().unwrap_or_else(|| "Não informado".into()), ""),
    }

    // ------------------------------------------------------------ Windows
    match f.native.as_ref().and_then(|c| c.windows) {
        Some(w) => {
            let v = if w.build >= 22_000 || (w.build, w.revision) >= (19_045, 3_393) { Compatible } else { Attention };
            put(System, "Windows", v, format!("Compilação {}.{}", w.build, w.revision), if v == Compatible { "" } else { "É preciso o Windows 11, ou o Windows 10 22H2 atualizado." });
        }
        None => put(System, "Windows", Unchecked, "Versão não informada".into(), ""),
    }
    match (f.hw.hags_enabled, f.generation) {
        (Some(true), _) => put(System, "Agendamento da GPU por hardware", Compatible, "Ligado".into(), ""),
        (Some(false), true) => put(System, "Agendamento da GPU por hardware", Attention, "Desligado".into(), "A geração de quadros está ligada e precisa dele. Fica em Configurações do Windows, Tela, Elementos gráficos."),
        (Some(false), false) => put(System, "Agendamento da GPU por hardware", Optional, "Desligado".into(), "Só faz falta para a geração de quadros."),
        (None, _) => put(System, "Agendamento da GPU por hardware", Unchecked, "O Windows não informou".into(), ""),
    }
    match (&f.hw.resolution, f.hw.refresh) {
        (Some(r), Some(hz)) => put(System, "Tela", Compatible, format!("{} a {hz} Hz, HDR {}", r.replace('x', " × "), match f.hdr { Some(true) => "ligado", Some(false) => "desligado", None => "não informado" }), ""),
        _ => put(System, "Tela", Unchecked, "Resolução não informada".into(), ""),
    }
    match f.sound_outputs {
        Some(0) => put(System, "Som", Attention, "Nenhuma saída de som".into(), "O jogo pode ficar mudo. Conecte um fone ou caixa de som."),
        Some(n) => put(System, "Som", Compatible, if n == 1 { "1 saída de som".into() } else { format!("{n} saídas de som") }, ""),
        None => put(System, "Som", Unchecked, "O Windows não informou".into(), ""),
    }

    // ------------------------------------------------------------ programs
    if f.programs.is_empty() {
        put(Programs, "Programas do jogo", Unchecked, "Nenhum programa encontrado na pasta".into(), "");
    }
    for (name, lacking) in &f.programs {
        let short = name.rsplit('/').next().unwrap_or(name);
        match lacking {
            Ok(l) if l.is_empty() => put(Programs, short, Compatible, "Todas as bibliotecas estão presentes".into(), ""),
            Ok(l) => put(Programs, short, Block, format!("Faltam {}", l.join(", ")), "Sem elas o programa não abre. Veja a aba Componentes."),
            Err(e) => put(Programs, short, Unchecked, e.clone(), ""),
        }
    }

    for s in super::power::judge(&f.power) {
        out.push(Item { area: Power, name: s.name.into(), verdict: s.verdict, found: s.found, note: s.note.into(), link: s.page.map(Into::into) });
    }
    // With two cards, what Windows was told to use for the game matters.
    if f.adapters.len() > 1 {
        let (verdict, found, note) = match f.preference {
            Some(1) => (Attention, "Economia de energia", "O Windows foi configurado para abrir o jogo na placa econômica. Troque para Alto desempenho em Elementos gráficos."),
            Some(2) => (Compatible, "Alto desempenho", ""),
            _ => (Compatible, "O Windows decide; o jogo pede a placa mais forte", ""),
        };
        out.push(Item { area: Power, name: "Placa escolhida para o jogo".into(), verdict, found: found.into(), note: note.into(), link: (verdict == Attention).then(|| super::power::GRAPHICS_PAGE.into()) });
    }

    for item in &mut out {
        if item.name == "Driver de chipset" {
            item.link = f.cpu_maker.and_then(|m| driver_page(if m == "AMD" { 0x1022 } else { 0x8086 })).map(Into::into);
        }
        if item.name == "Driver de vídeo" {
            item.link = f.adapters.first().and_then(|a| driver_page(a.caps.vendor_id)).map(Into::into);
        } else if item.area == Programs && item.verdict == Block && item.found.contains("140") {
            item.link = Some(super::components::VC_PAGE.into());
        }
    }
    out
}

fn yes(b: bool) -> &'static str {
    if b { "sim" } else { "não" }
}

/// The card, for the matrix of technologies.
pub fn card(f: &Facts) -> Option<super::tech::Card> {
    let c = &f.adapters.first()?.caps;
    let vendor = match c.vendor_id {
        0x10de => "nvidia",
        0x1002 | 0x1022 => "amd",
        0x8086 => "intel",
        _ => "",
    };
    Some(super::tech::Card {
        name: c.name.clone(),
        vendor: vendor.into(),
        arch: discover::detect_gpu_arch(Some(c.vendor_id), Some(&c.name)).unwrap_or_default().into(),
        shader_model: c.shader_model,
    })
}

/// Takes the names of this PC, its user and its folders out of a text that may be shown to others.
pub struct Cleaner(Vec<(String, &'static str)>);

impl Cleaner {
    /// `game` is the folder of the original game and `saves` where the saved games are, when known.
    pub fn new(root: &Path, game: Option<&Path>, saves: Option<&Path>) -> Self {
        let var = |n: &str| std::env::var(n).unwrap_or_default();
        let path = |p: Option<&Path>| p.map(|p| p.to_string_lossy().trim_start_matches(r"\\?\").to_owned()).unwrap_or_default();
        Self::with(vec![
            (path(Some(root)), "<INSTALL>"),
            (path(game), "<GAME>"),
            (path(saves), "<SAVE>"),
            (path(Some(&std::env::temp_dir())).trim_end_matches('\\').to_owned(), "<TEMP>"),
            (var("USERPROFILE"), "<USER>"),
            (var("SystemRoot"), "<SYSTEM>"),
            (var("COMPUTERNAME"), "<PC>"),
            (var("USERNAME"), "<USER>"),
        ])
    }
    fn with(list: Vec<(String, &'static str)>) -> Self {
        // A path written with the other slash is the same path. The longest goes first.
        let mut all: Vec<_> = list.into_iter().filter(|(s, _)| s.len() > 2).flat_map(|(s, to)| [(s.replace('\\', "/"), to), (s.replace('\\', "\\\\"), to), (s, to)]).collect();
        all.sort_by_key(|(s, _)| std::cmp::Reverse(s.len()));
        all.dedup();
        Self(all)
    }
    pub fn clean(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (what, to) in &self.0 {
            let (low, find) = (out.to_ascii_lowercase(), what.to_ascii_lowercase());
            let (mut next, mut from) = (String::with_capacity(out.len()), 0);
            for (at, _) in low.match_indices(&find) {
                next.push_str(&out[from..at]);
                next.push_str(to);
                from = at + find.len();
            }
            next.push_str(&out[from..]);
            out = next;
        }
        elsewhere(&out)
    }
}

/// Any folder that is still written in full, on any disk or in the network, becomes `<EXTERNAL>`. The
/// name of the file stays: it is what helps to understand the report.
fn elsewhere(text: &str) -> String {
    let b = text.as_bytes();
    let slash = |i: usize| matches!(b.get(i), Some(b'\\' | b'/'));
    let (mut out, mut from, mut i) = (String::with_capacity(text.len()), 0, 0);
    while i < b.len() {
        let fresh = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || slash(i - 1) || b[i - 1] == b'>');
        let disk = fresh && b[i].is_ascii_alphabetic() && b.get(i + 1) == Some(&b':') && slash(i + 2);
        let network = fresh && b[i] == b'\\' && b.get(i + 1) == Some(&b'\\') && b.get(i + 2).is_some_and(|c| c.is_ascii_alphanumeric());
        if !(disk || network) {
            i += 1;
            continue;
        }
        // Until something that a Windows path cannot have, or the end of the line. A name already hidden
        // in the middle of the path, as `<USER>`, does not end it.
        let end = text[i + 2..].find(['"', '\'', ':', '|', '?', '*', '\n', '\r', ',', ';', ')']).map_or(text.len(), |n| i + 2 + n);
        let folder = text[i..end].rfind(['\\', '/']).map_or(end, |n| i + n);
        out.push_str(&text[from..i]);
        out.push_str("<EXTERNAL>");
        (from, i) = (folder.max(i + 2), end);
    }
    out.push_str(&text[from..]);
    out
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use larp_launcher::native_preflight::{CpuCapabilities, DllMetadata, FileSystem, PackGpuMatch, VolumeCapabilities, WindowsBuild};

    fn gpu(name: &str, vendor_id: u32, driver: &str) -> GpuCapabilities {
        GpuCapabilities {
            name: name.into(),
            vendor_id,
            driver_version: Some(driver.into()),
            shader_model: 0x68,
            resource_binding_tier: 3,
            enhanced_barriers: true,
            direct_heap_indexing: true,
            gpu_upload_heap: true,
            shader_visible_views: 1_000_000,
            shader_visible_samplers: 2_048,
            raytracing_tier: 12,
            wave_ops: true,
            native_16bit: true,
            ..Default::default()
        }
    }

    /// A PC that has everything, around one card.
    pub fn pc(card: GpuCapabilities, dedicated_mib: u64) -> Facts {
        let volume = VolumeCapabilities { free_bytes: Some(500 << 30), file_system: FileSystem::Ntfs, nvme: Some(true) };
        let dll = Some(DllMetadata { bytes: 1, file_version: Some([1, 4, 0, 0]) });
        let runtime = D3d12Runtime::Agility { sdk_version: 621 };
        Facts {
            cpu: "Processador".into(),
            cores: Some(8),
            threads: 16,
            build_needs: Some(vec![]),
            native: Some(NativeCapabilities {
                windows: Some(WindowsBuild { build: 26_100, revision: 1 }),
                gpu: Some(card.clone()),
                d3d12: runtime.clone(),
                cpu: CpuCapabilities { avx2: true, fma: true, bmi2: true, other_missing_v3_features: vec![] },
                source: volume.clone(),
                install: volume,
                dstorage: dll.clone(),
                dstoragecore: dll.clone(),
                d3d12core: dll,
                pack_gpu_match: PackGpuMatch::Absent,
            }),
            adapters: vec![Adapter { caps: card, runtime: Some(runtime), dedicated_mib, shared_mib: 16_000, budget_mib: Some(dedicated_mib * 9 / 10), listed: 1 }],
            ram_mib: 32_694,
            ram_free_mib: 18_000,
            commit_mib: 50_000,
            commit_free_mib: 30_000,
            power: crate::core::power::Power { plugged: Some(true), battery: Some(false), saver: Some(false), mode: Some(crate::core::power::Mode::Balanced), plan: Some(1), ..Default::default() },
            hw: Hardware { hags_enabled: Some(true), power_saver_active: Some(false), resolution: Some("2560x1440".into()), refresh: Some(180), ..Default::default() },
            hdr: Some(false),
            sound_outputs: Some(2),
            programs: vec![("larp.exe".into(), Ok(vec![]))],
            ..Default::default()
        }
    }

    pub fn rtx5070() -> Facts {
        pc(gpu("NVIDIA GeForce RTX 5070", 0x10de, "621.47"), 11_943)
    }

    fn of(items: &[Item], name: &str) -> Verdict {
        items.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("{name}")).verdict
    }

    #[test]
    fn good_pcs_of_every_maker_pass() {
        for f in [
            rtx5070(),
            pc(gpu("AMD Radeon RX 9070 XT", 0x1002, "32.0.21043.1000"), 16_304),
            pc(gpu("Intel(R) Arc(TM) B580 Graphics", 0x8086, "32.0.101.7000"), 12_116),
        ] {
            let items = evaluate(&f);
            for i in items.iter().filter(|i| i.name != "Limite por temperatura") {
                assert_eq!(i.verdict, Verdict::Compatible, "{}: {}", i.name, i.found);
            }
            for area in Area::ALL {
                assert!(items.iter().any(|i| i.area == area), "{area:?}");
            }
        }
    }

    #[test]
    fn an_old_driver_leads_to_the_makers_own_page() {
        for (card, page) in [
            (gpu("GeForce RTX 3060", 0x10de, "400.00"), "nvidia.com"),
            (gpu("Radeon RX 6600", 0x1002, "31.0.0.0"), "amd.com"),
            (gpu("Arc A770", 0x8086, "31.0.0.0"), "intel.com"),
        ] {
            let items = evaluate(&pc(card, 8_100));
            let d = items.iter().find(|i| i.name == "Driver de vídeo").unwrap();
            assert_eq!(d.verdict, Verdict::Attention);
            assert!(d.link.as_ref().unwrap().contains(page));
            assert_eq!(of(&items, "Memória de vídeo"), Verdict::Caveat);
        }
    }

    #[test]
    fn a_notebook_with_two_cards_is_not_blocked_by_the_weak_one() {
        let mut f = rtx5070();
        f.adapters.push(Adapter { caps: GpuCapabilities { unified_memory: true, name: "Intel UHD".into(), ..Default::default() }, runtime: Some(D3d12Runtime::Unavailable("x".into())), ..Default::default() });
        f.used = Some("NVIDIA GeForce RTX 5070".into());
        let items = evaluate(&f);
        assert_eq!(of(&items, "Outra placa"), Verdict::NotApplicable);
        assert!(!items.iter().any(|i| i.verdict == Verdict::Block));
        f.used = Some("Intel UHD".into());
        assert_eq!(of(&evaluate(&f), "Placa usada na última partida"), Verdict::Attention);
    }

    #[test]
    fn what_stops_the_game_blocks_and_what_is_unknown_is_not_called_good() {
        let mut f = rtx5070();
        f.native.as_mut().unwrap().cpu.avx2 = false;
        assert_eq!(of(&evaluate(&f), "Instruções básicas"), Verdict::Block);
        let mut f = rtx5070();
        f.programs = vec![("larp.exe".into(), Ok(vec!["msvcp140.dll".into()]))];
        let items = evaluate(&f);
        assert_eq!(of(&items, "larp.exe"), Verdict::Block);
        assert!(items.iter().any(|i| i.link.as_deref().is_some_and(|l| l.contains("vc-redist"))));
        // Built for another processor.
        let mut f = rtx5070();
        f.build_needs = Some(vec!["sse4a".into()]);
        assert_eq!(of(&evaluate(&f), "Instruções desta compilação"), Verdict::Compatible);
        f.build_lacks = vec!["sse4a".into()];
        assert_eq!(of(&evaluate(&f), "Instruções desta compilação"), Verdict::Attention);
        f.build_needs = None;
        assert_eq!(of(&evaluate(&f), "Instruções desta compilação"), Verdict::Unchecked);
        // Nothing could be read at all.
        let empty = evaluate(&Facts { native_error: Some("sem acesso".into()), ..Default::default() });
        assert!(empty.iter().all(|i| !matches!(i.verdict, Verdict::Compatible | Verdict::Block)), "{empty:?}");
        // No card at all is a block, not a crash.
        assert_eq!(of(&evaluate(&Facts::default()), "Placa de vídeo"), Verdict::Block);
    }

    #[test]
    fn weak_and_partial_pcs_get_the_right_words() {
        let mut card = gpu("AMD Radeon 780M", 0x1002, "32.0.21043.1000");
        card.unified_memory = true;
        let mut f = pc(card, 512);
        f.ram_mib = 16_000;
        let items = evaluate(&f);
        assert_eq!((of(&items, "Placa do jogo"), of(&items, "Memória de vídeo"), of(&items, "Memória RAM")), (Verdict::Caveat, Verdict::Caveat, Verdict::Caveat));
        let mut f = rtx5070();
        f.hw.hags_enabled = Some(false);
        assert_eq!(of(&evaluate(&f), "Agendamento da GPU por hardware"), Verdict::Optional);
        f.generation = true;
        assert_eq!(of(&evaluate(&f), "Agendamento da GPU por hardware"), Verdict::Attention);
        f.commit_mib = 17_000;
        f.sound_outputs = Some(0);
        f.adapters[0].caps.raytracing_tier = 0;
        f.adapters[0].dedicated_mib = 6_100;
        let items = evaluate(&f);
        for name in ["Memória virtual", "Som", "Ray tracing", "Memória de vídeo"] {
            assert_eq!(of(&items, name), Verdict::Attention, "{name}");
        }
    }

    #[test]
    fn shared_texts_carry_no_names() {
        let c = Cleaner::with(vec![(r"C:\Users\fulano\Jogos\Shinka".into(), "<INSTALL>"), (r"C:\Users\fulano".into(), "<USER>"), ("fulano".into(), "<USER>")]);
        let text = r"abriu c:\users\Fulano\jogos\shinka\larp.exe, C:/Users/fulano/x e C:\\Users\\fulano\\y, conta fulano, ação";
        assert_eq!(c.clean(text), r"abriu <INSTALL>\larp.exe, <USER>/x e <USER>\\y, conta <USER>, ação");
        // Another disk and a folder of the network are hidden too, and addresses of the internet stay.
        let text = "em D:\\Coisas do Fulano\\Jogo\\a.dll, \\\\casa\\fotos\\b.dll e https://github.com/NVIDIA/DLSS às 10:30";
        assert_eq!(c.clean(text), "em <EXTERNAL>\\a.dll, <EXTERNAL>\\b.dll e https://github.com/NVIDIA/DLSS às 10:30");
        let all = Cleaner::new(Path::new(r"E:\Shinka"), Some(Path::new(r"F:\Meu jogo")), Some(Path::new(r"G:\Salvos")));
        assert_eq!(all.clean(r"E:\Shinka\x.exe; F:\Meu jogo\y.rpf; G:\Salvos\z"), r"<INSTALL>\x.exe; <GAME>\y.rpf; <SAVE>\z");
    }

    #[test]
    fn a_report_survives_the_disk() {
        let d = tempfile::tempdir().unwrap();
        let r = Report { when: "hoje".into(), key: "k".into(), items: evaluate(&rtx5070()) };
        r.save(d.path()).unwrap();
        assert_eq!(Report::load(d.path()).unwrap().items, r.items);
        fs::write(d.path().join(CACHE), b"{").unwrap();
        assert!(Report::load(d.path()).is_none());
    }

    /// Reads the real PC. Only asks that it ends and says something about each area.
    #[test]
    fn this_pc_can_be_read_and_the_reading_can_be_stopped() {
        let d = tempfile::tempdir().unwrap();
        let go = AtomicBool::new(false);
        let f = gather(d.path(), Hardware::default(), false, None, &go, &|_| ()).unwrap();
        assert!(f.threads > 0 && f.commit_mib >= f.ram_mib);
        assert!(evaluate(&f).len() > 10);
        assert!(gather(d.path(), Hardware::default(), false, None, &AtomicBool::new(true), &|_| ()).is_err());
    }
}

#[cfg(test)]
mod choice_tests {
    use super::*;

    #[test]
    fn the_choice_of_card_is_read_out_of_the_text_of_windows() {
        for (text, wanted) in [("GpuPreference=2;", Some(2)), ("SwapEffectUpgradeEnable=1;GpuPreference=1;", Some(1)), ("GpuPreference=1;\0\0", Some(1)), ("AutoHDREnable=1;", None), ("", None), ("GpuPreference=x;", None)] {
            assert_eq!(chosen(text), wanted, "{text:?}");
        }
    }

    #[test]
    fn a_game_sent_to_the_weak_card_is_a_point_of_attention() {
        let mut f = tests::rtx5070();
        let name = "Placa escolhida para o jogo";
        assert!(!evaluate(&f).iter().any(|i| i.name == name), "com uma placa só não há escolha");
        f.adapters.push(f.adapters[0].clone());
        for (choice, verdict) in [(None, Verdict::Compatible), (Some(2), Verdict::Compatible), (Some(1), Verdict::Attention)] {
            f.preference = choice;
            let items = evaluate(&f);
            let item = items.iter().find(|i| i.name == name).unwrap();
            assert_eq!(item.verdict, verdict);
            assert_eq!(item.link.is_some(), verdict == Verdict::Attention);
        }
    }
}
