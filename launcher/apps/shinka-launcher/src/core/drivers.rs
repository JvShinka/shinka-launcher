//! The newest video driver, asked of the card's own maker, and its installer. Only the addresses written
//! here are used. Nothing runs without the maker's valid signature, and Windows asks for permission.
use super::{components::Signer, fetch, machine::Machine};
use anyhow::{Context, Result, bail, ensure};
use larp_launcher::{discover::parse_driver_version, updater::HttpClient};
use std::path::Path;

pub const NVIDIA: u32 = 0x10de;
pub const AMD: u32 = 0x1002;
pub const INTEL: u32 = 0x8086;

const CARDS: &str = "https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3";
const LOOKUP: &str = "https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup";
const NVIDIA_FILES: &str = ".download.nvidia.com/";
const AMD_PAGE: &str = "https://www.amd.com/en/support/download/drivers.html";
const AMD_FILES: &str = "https://drivers.amd.com/drivers/installer/";
const INTEL_FILE: &str = "https://dsadata.intel.com/installer";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Latest {
    pub maker: u32,
    /// Intel only publishes the program that looks for the driver.
    pub version: Option<String>,
    pub url: String,
    pub bytes: u64,
    /// Whether it is newer than the one in this PC. None when that cannot be told.
    pub newer: Option<bool>,
}

impl Latest {
    pub fn from(&self) -> &'static str {
        match self.maker {
            NVIDIA => "NVIDIA",
            AMD => "AMD",
            _ => "Intel",
        }
    }

    /// AMD's file name travels with the page that links to it. Without that page, its server refuses.
    fn headers(&self) -> &'static [(&'static str, &'static str)] {
        if self.maker == AMD { &[("Referer", AMD_PAGE)] } else { &[] }
    }
}

fn plain(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    name.split_whitespace().filter(|w| *w != "nvidia").collect::<Vec<_>>().join(" ")
}

/// The family and the number by which NVIDIA knows a card, from its public list.
fn card(list: &str, gpu: &str) -> Option<(u32, u32)> {
    list.split("<LookupValue ").skip(1).find_map(|item| {
        let between = |a: &str, b: &str| item.split_once(a)?.1.split_once(b).map(|x| x.0);
        (plain(between("<Name>", "</Name>")?) == plain(gpu)).then_some(())?;
        Some((between("ParentID=\"", "\"")?.parse().ok()?, between("<Value>", "</Value>")?.parse().ok()?))
    })
}

fn nvidia_answer(json: &[u8]) -> Option<(String, String)> {
    let json: serde_json::Value = serde_json::from_slice(json).ok()?;
    let info = &json["IDS"][0]["downloadInfo"];
    let (version, url) = (info["Version"].as_str()?, info["DownloadURL"].as_str()?);
    let host = url.strip_prefix("https://")?;
    let safe = host.find('/').is_some_and(|i| host[..=i].ends_with(NVIDIA_FILES)) && url.ends_with(".exe") && parse_driver_version(version).is_some();
    safe.then(|| (version.to_owned(), url.to_owned()))
}

fn amd_answer(page: &str) -> Option<(String, String)> {
    let rest = &page[page.find(AMD_FILES)?..];
    let url = &rest[..rest.find(".exe")? + 4];
    if url.len() > 300 || url.contains(['"', '\'', '<', ' ']) || url.contains("..") {
        return None;
    }
    let version = url.split_once("edition-")?.1.split('-').next()?;
    version.contains('.').then(|| (version.to_owned(), url.to_owned()))
}

fn numbers(v: &str) -> Vec<u32> {
    v.split('.').map_while(|n| n.trim().parse().ok()).collect()
}

/// Asks the maker. NVIDIA is told the model of the card and the version of Windows, as on its own page.
pub fn look(client: &(dyn HttpClient + Sync), pc: &Machine) -> Result<Latest> {
    const TEXT: usize = 8 << 20;
    let mut latest = match pc.hw.vendor_name() {
        "nvidia" => {
            let list = String::from_utf8_lossy(&client.get_bytes(CARDS, TEXT).context("A NVIDIA não respondeu")?).into_owned();
            let (family, model) = card(&list, &pc.gpu_name()).context("A NVIDIA não lista esta placa pelo nome")?;
            let system = if pc.hw.is_windows_11_or_newer { 135 } else { 57 };
            let url = format!("{LOOKUP}&psfid={family}&pfid={model}&osID={system}&languageCode=1046&beta=0&isWHQL=1&dltype=-1&dch=1&upCRD=0&sort1=0&numberOfResults=1");
            let (version, url) = nvidia_answer(&client.get_bytes(&url, TEXT).context("A NVIDIA não respondeu")?).context("A resposta da NVIDIA não trouxe um driver para esta placa")?;
            let newer = pc.hw.driver_version.as_deref().and_then(parse_driver_version).map(|have| parse_driver_version(&version).is_some_and(|new| new > have));
            Latest { maker: NVIDIA, version: Some(version), url, bytes: 0, newer }
        }
        "amd" => {
            let page = String::from_utf8_lossy(&client.get_bytes(AMD_PAGE, TEXT).context("A AMD não respondeu")?).into_owned();
            let (version, url) = amd_answer(&page).context("A página da AMD não trouxe o instalador")?;
            let newer = adrenalin().map(|have| numbers(&version) > numbers(&have));
            Latest { maker: AMD, version: Some(version), url, bytes: 0, newer }
        }
        "intel" => Latest { maker: INTEL, version: None, url: INTEL_FILE.into(), bytes: 0, newer: None },
        _ => bail!("Esta placa não tem um driver que o Shinka saiba procurar"),
    };
    latest.bytes = fetch::size(client, &latest.url, latest.headers()).context("O instalador não está disponível agora")?;
    Ok(latest)
}

/// The version of AMD's driver package, which Windows keeps apart from the version of the driver itself.
fn adrenalin() -> Option<String> {
    use windows::{
        Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
        core::{HSTRING, w},
    };
    (0..16).find_map(|i| {
        let key = HSTRING::from(format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}"));
        let (mut text, mut bytes) = ([0u16; 128], 256u32);
        let read = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &key, w!("RadeonSoftwareVersion"), RRF_RT_REG_SZ, None, Some(text.as_mut_ptr().cast()), Some(&mut bytes)) };
        (read == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&text[..bytes as usize / 2]).trim_end_matches('\0').to_owned())
    })
    .filter(|v| !numbers(v).is_empty())
}

/// Downloads the installer and runs it. NVIDIA's goes by itself after the permission of Windows. AMD and
/// Intel publish no such way for theirs, so their window opens and the person follows it.
pub fn bring(client: &(dyn HttpClient + Sync), latest: &Latest, dir: &Path, signer: Signer, cancel: &std::sync::atomic::AtomicBool, show: &mut dyn FnMut(u64, u64)) -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let to = dir.join("driver.exe");
    fetch::download(client, &latest.url, latest.headers(), &to, latest.bytes, 3 << 30, cancel, show)?;
    // Held open for reading only, so nothing can change it between the check and the start.
    let _held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&to)?;
    let name = signer(&to).context("O instalador baixado não tem assinatura válida e não foi aberto")?;
    ensure!(signed_by(latest.maker, &name), "O instalador baixado foi assinado por {name}, não pela {}, e não foi aberto", latest.from());
    let args = if latest.maker == NVIDIA { "-passive -noreboot -nofinish" } else { "" };
    match elevated(&to, args)? {
        0 | 3010 => Ok(()),
        code => bail!("O instalador da {} terminou com o código {code}", latest.from()),
    }
}

fn signed_by(maker: u32, name: &str) -> bool {
    match maker {
        NVIDIA => name == "NVIDIA Corporation",
        AMD => matches!(name, "Advanced Micro Devices Inc." | "Advanced Micro Devices, Inc." | "Advanced Micro Devices"),
        _ => name == "Intel Corporation",
    }
}

/// Starts a program as administrator, after the question of Windows, and waits for it.
fn elevated(program: &Path, args: &str) -> Result<u32> {
    use windows::{
        Win32::{
            Foundation::{CloseHandle, ERROR_CANCELLED},
            System::{
                Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize},
                Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
            },
            UI::{
                Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
                WindowsAndMessaging::SW_SHOWNORMAL,
            },
        },
        core::{HSTRING, PCWSTR, w},
    };
    let (file, args) = (HSTRING::from(program.as_os_str()), HSTRING::from(args));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(args.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let started = ShellExecuteExW(&mut info);
        if com {
            CoUninitialize();
        }
        if let Err(e) = started {
            ensure!(e.code() != ERROR_CANCELLED.to_hresult(), "A permissão do Windows não foi dada");
            return Err(e).context("O instalador não abriu");
        }
        ensure!(!info.hProcess.is_invalid(), "O instalador não abriu");
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 0;
        let read = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        read?;
        Ok(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_is_found_by_its_whole_name() {
        let list = r#"<LookupValue ParentID="129"><Name>GeForce RTX 4070 Laptop GPU</Name><Value>1006</Value></LookupValue><LookupValue ParentID="127"><Name>NVIDIA GeForce RTX 4070 Ti</Name><Value>1001</Value></LookupValue><LookupValue ParentID="127"><Name>NVIDIA GeForce RTX 4070</Name><Value>1015</Value></LookupValue>"#;
        assert_eq!(card(list, "NVIDIA GeForce RTX 4070"), Some((127, 1015)));
        assert_eq!(card(list, "NVIDIA GeForce RTX 4070 Laptop GPU"), Some((129, 1006)));
        assert_eq!(card(list, "NVIDIA GeForce RTX 9999"), None);
    }

    #[test]
    fn only_the_makers_own_addresses_are_taken() {
        let nvidia = |url: &str| nvidia_answer(format!(r#"{{"IDS":[{{"downloadInfo":{{"Version":"621.47","DownloadURL":"{url}"}}}}]}}"#).as_bytes());
        assert!(nvidia("https://us.download.nvidia.com/Windows/621.47/a.exe").is_some());
        for bad in ["http://us.download.nvidia.com/a.exe", "https://exemplo.com/x.download.nvidia.com/a.exe", "https://download.nvidia.com.exemplo.com/a.exe", "https://us.download.nvidia.com/a.zip"] {
            assert!(nvidia(bad).is_none(), "{bad}");
        }
        let page = format!("<a href=\"{AMD_FILES}26.20/whql/amd-software-adrenalin-edition-26.12.1-minimalsetup-261214_web.exe\">");
        assert_eq!(amd_answer(&page).unwrap().0, "26.12.1");
        assert!(amd_answer("<a href=\"https://exemplo.com/amd-software-adrenalin-edition-26.12.1-x.exe\">").is_none());
        assert!(numbers("26.12.1") > numbers("26.9.2"));
        assert!(signed_by(NVIDIA, "NVIDIA Corporation") && !signed_by(NVIDIA, "Intel Corporation") && !signed_by(AMD, "Outro"));
    }
}
