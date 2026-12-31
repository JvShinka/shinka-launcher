//! Hardware facts. Everything here only reads; what cannot be read is reported as unavailable.
use larp_launcher::{
    discover::{self, Hardware},
    native_preflight::{
        CapabilityProbe, D3d12Runtime, NativeCapabilities, NativeProbeRequest, SystemCapabilityProbe,
    },
};
use std::path::Path;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

#[derive(Clone, Debug, Default)]
pub struct Machine {
    pub hw: Hardware,
    /// Whether DLSS still waits for NVIDIA's files. Told by the app, which knows the folder.
    pub lacks_dlss: bool,
    pub cpu: Option<String>,
    pub cores: Option<usize>,
    pub threads: usize,
    pub ram_total_mib: u64,
    pub ram_free_mib: u64,
    /// Video memory in use by every program when the hardware was read.
    pub vram_used_mib: Option<u64>,
    /// What Windows lets one program use now on that card, and the RAM it may borrow.
    pub vram_budget_mib: Option<u64>,
    pub vram_shared_mib: Option<u64>,
    pub os: String,
    pub caps: Option<NativeCapabilities>,
    pub caps_error: Option<String>,
}

pub fn detect(root: Option<&Path>) -> Machine {
    let sys = System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing())
            .with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    let cpu = sys.cpus().first().map(|c| c.brand().trim().to_owned()).filter(|s| !s.is_empty());
    let (caps, caps_error) = match root.map(|root| {
        SystemCapabilityProbe.probe(&NativeProbeRequest {
            source_dir: root,
            install_dir: root,
            adapter_luid: None,
        })
    }) {
        Some(Ok(caps)) => (Some(caps), None),
        Some(Err(e)) => (None, Some(format!("{e:#}"))),
        None => (None, None),
    };
    let (vram_budget_mib, vram_shared_mib) = super::preflight::game_memory();
    Machine {
        hw: discover::hardware(),
        lacks_dlss: false,
        cpu,
        cores: System::physical_core_count(),
        threads: std::thread::available_parallelism().map_or(0, usize::from),
        ram_total_mib: sys.total_memory() >> 20,
        ram_free_mib: sys.available_memory() >> 20,
        vram_used_mib: vram_used().map(|b| b >> 20),
        vram_budget_mib,
        vram_shared_mib,
        os: System::long_os_version().unwrap_or_else(|| "Windows".into()),
        caps,
        caps_error,
    }
}

/// Windows' own counter of dedicated video memory, only for the card the game takes. Another card of the
/// PC, such as the integrated one, is never counted in its place.
fn vram_used() -> Option<u64> {
    use windows::{Win32::System::Performance::*, core::w};
    let luid = super::preflight::game_card()?;
    let ours = counter_prefix(luid);
    unsafe {
        let mut query = PDH_HQUERY::default();
        if PdhOpenQueryW(None, 0, &mut query) != 0 {
            return None;
        }
        let read = || -> Option<u64> {
            let mut counter = PDH_HCOUNTER::default();
            if PdhAddEnglishCounterW(query, w!("\\GPU Adapter Memory(*)\\Dedicated Usage"), 0, &mut counter) != 0
                || PdhCollectQueryData(query) != 0
            {
                return None;
            }
            let (mut bytes, mut count) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut bytes, &mut count, None);
            let mut buffer = vec![0u64; bytes as usize / 8 + 1];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if bytes == 0 || PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut bytes, &mut count, Some(items)) != 0 {
                return None;
            }
            std::slice::from_raw_parts(items, count as usize)
                .iter()
                .filter(|i| i.szName.to_string().is_ok_and(|n| n.to_ascii_lowercase().starts_with(&ours)))
                .map(|i| i.FmtValue.Anonymous.largeValue.max(0) as u64)
                .reduce(|a, b| a + b)
        }();
        PdhCloseQuery(query);
        read
    }
}

/// "luid_0x00000000_0x0000c1b2_": how the counters name an adapter.
fn counter_prefix(luid: u64) -> String {
    format!("luid_0x{:08x}_0x{:08x}_", luid >> 32, luid & 0xffff_ffff)
}

/// Takes out what makers add after the model: "with Radeon Graphics", "8-Core Processor", "CPU @ 3.60GHz".
fn short_cpu(name: &str) -> String {
    let name = name.split(" with ").next().unwrap_or(name).split(" @ ").next().unwrap_or(name);
    let words: Vec<&str> = name.split_whitespace().filter(|w| !matches!(*w, "Processor" | "CPU") && !w.ends_with("-Core")).collect();
    words.join(" ").replace("(R)", "").replace("(TM)", "")
}

const NONE: &str = "Indisponível";

pub fn gib(mib: u64) -> String {
    let v = mib as f64 / 1024.0;
    if (v - v.round()).abs() < 0.15 {
        format!("{:.0} GB", v.round())
    } else {
        format!("{v:.1} GB").replace('.', ",")
    }
}

impl Machine {
    /// A card that runs DLSS.
    pub fn rtx(&self) -> bool {
        self.hw.vendor_name() == "nvidia" && matches!(self.hw.arch_name(), "turing" | "ampere" | "ada" | "blackwell")
    }
    pub fn cpu_name(&self) -> String {
        self.cpu
            .as_deref()
            .map(short_cpu)
            .unwrap_or_else(|| NONE.into())
    }
    pub fn cpu_detail(&self) -> String {
        match self.cores {
            Some(c) => format!("{c} núcleos, {} threads", self.threads),
            None => format!("{} threads", self.threads),
        }
    }
    /// The build variant this processor can run. Zen 5 is the only one with its own variant.
    pub fn cpu_variant(&self) -> &'static str {
        if discover::zen() { "znver5" } else { "x86-64-v3" }
    }
    pub fn gpu_name(&self) -> String {
        self.hw.gpu.clone().unwrap_or_else(|| NONE.into())
    }
    pub fn vram(&self) -> String {
        self.hw.dedicated_mib.map_or(NONE.into(), |v| gib(v as u64))
    }
    pub fn driver(&self) -> String {
        self.hw.driver_version.clone().unwrap_or_else(|| NONE.into())
    }
    pub fn ram(&self) -> String {
        format!("{} ({} livres)", gib(self.ram_total_mib), gib(self.ram_free_mib))
    }
    pub fn monitor(&self) -> String {
        match (&self.hw.resolution, self.hw.refresh) {
            (Some(r), Some(hz)) => format!("{} a {hz} Hz", r.replace('x', " × ")),
            (Some(r), None) => r.replace('x', " × "),
            _ => NONE.into(),
        }
    }

    pub fn facts(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![
            ("Processador", format!("{}, {}", self.cpu_name(), self.cpu_detail())),
            ("Motor usado", if discover::zen() { "Versão para Zen 5" } else { "Versão comum (AVX2)" }.into()),
            ("Placa de vídeo", format!("{}, {}", self.gpu_name(), self.vram())),
            (
                "Memória de vídeo",
                match (self.vram_budget_mib, self.vram_shared_mib) {
                    (Some(b), Some(s)) => format!("{} próprios, {} liberados agora. Pode usar até {} da RAM, bem mais lentos", self.vram(), gib(b), gib(s)),
                    _ => self.vram(),
                },
            ),
            ("Driver", self.driver()),
            ("Memória", self.ram()),
            ("Sistema", self.os.clone()),
            ("Monitor", self.monitor()),
            (
                "Taxa variável (VRR)",
                match self.hw.vrr_supported {
                    Some(true) => "Compatível".into(),
                    Some(false) => "Não informada pelo Windows".into(),
                    None => NONE.into(),
                },
            ),
        ];
        let caps = self.caps.as_ref();
        let sm = caps.and_then(|c| c.gpu.as_ref()).map(|g| {
            let sm = g.shader_model;
            format!("Shader Model {}.{}", sm >> 4, sm & 15)
        });
        let runtime = caps.map(|c| match &c.d3d12 {
            D3d12Runtime::Agility { sdk_version } => format!("Agility SDK {sdk_version}"),
            D3d12Runtime::System { .. } => "do Windows".into(),
            D3d12Runtime::Unavailable(_) => NONE.to_lowercase(),
        });
        out.push((
            "Direct3D 12",
            match (sm, runtime) {
                (Some(sm), Some(rt)) => format!("{sm}, {rt}"),
                _ => self.caps_error.as_ref().map_or(NONE.into(), |e| format!("{NONE}: {e}")),
            },
        ));
        out.push((
            "DirectStorage",
            match caps {
                Some(c) => match (&c.dstorage, &c.dstoragecore) {
                    (Some(d), Some(_)) => match d.file_version {
                        Some([a, b, c, _]) => format!("DLLs {a}.{b}.{c} na instalação; uso no jogo não verificado"),
                        None => "DLLs na instalação; uso no jogo não verificado".into(),
                    },
                    _ => "DLLs não encontradas na instalação".into(),
                },
                None => NONE.into(),
            },
        ));
        out
    }

    #[cfg(test)]
    pub fn sample() -> Self {
        Self {
            hw: Hardware {
                gpu: Some("NVIDIA GeForce RTX 5070".into()),
                vendor: Some(0x10de),
                dedicated_mib: Some(11_994),
                resolution: Some("2560x1440".into()),
                refresh: Some(165),
                driver_version: Some("591.44".into()),
                gpu_arch: Some("blackwell".into()),
                ..Default::default()
            },
            cpu: Some("AMD Ryzen 7 7700X 8-Core Processor".into()),
            cores: Some(8),
            threads: 16,
            ram_total_mib: 32_694,
            ram_free_mib: 18_000,
            vram_used_mib: Some(2_150),
            vram_budget_mib: Some(11_200),
            vram_shared_mib: Some(16_300),
            os: "Windows 11".into(),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_counters_are_read_for_any_maker() {
        for (long, short) in [
            ("AMD Ryzen 7 5800X 8-Core Processor", "AMD Ryzen 7 5800X"),
            ("AMD Ryzen 9 7950X 16-Core Processor", "AMD Ryzen 9 7950X"),
            ("AMD Ryzen 7 7840HS with Radeon 780M Graphics", "AMD Ryzen 7 7840HS"),
            ("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz", "Intel Core i7-9700K"),
            ("13th Gen Intel(R) Core(TM) i5-13600K", "13th Gen Intel Core i5-13600K"),
        ] {
            assert_eq!(short_cpu(long), short);
        }
        assert_eq!(counter_prefix(0x1_0000_c1b2), "luid_0x00000001_0x0000c1b2_");
    }

    #[test]
    fn unknown_facts_say_so() {
        let empty = Machine::default();
        let facts = empty.facts();
        assert!(facts.iter().filter(|(_, v)| v.contains(NONE)).count() >= 5);
        let m = Machine::sample();
        assert_eq!((m.cpu_name().as_str(), m.vram().as_str()), ("AMD Ryzen 7 7700X", "11,7 GB"));
        assert_eq!(m.monitor(), "2560 × 1440 a 165 Hz");
    }
}
