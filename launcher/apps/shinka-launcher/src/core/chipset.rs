//! The chipset driver package of the processor's maker, as Windows lists installed programs. Read only.
use windows::{
    Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
    core::{HSTRING, PCWSTR, PWSTR},
};

const UNINSTALL: [&str; 2] = [
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
];

/// Whether a program's name is the chipset package of this maker ("AMD" or "Intel").
pub fn is_chipset(name: &str, maker: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains(&maker.to_ascii_lowercase()) && name.contains("chipset")
}

/// Name and version of the installed package.
pub fn installed(maker: &str) -> Option<(String, String)> {
    UNINSTALL.iter().find_map(|path| unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(*path), None, KEY_READ, &mut key) != ERROR_SUCCESS {
            return None;
        }
        let mut found = None;
        for index in 0.. {
            let mut buffer = [0u16; 256];
            let mut length = buffer.len() as u32;
            if RegEnumKeyExW(key, index, Some(PWSTR(buffer.as_mut_ptr())), &mut length, None, None, None, None) != ERROR_SUCCESS {
                break;
            }
            let entry = PCWSTR(buffer.as_ptr());
            if let Some(name) = text(key, entry, "DisplayName").filter(|n| is_chipset(n, maker)) {
                found = Some((name, text(key, entry, "DisplayVersion").unwrap_or_default()));
                break;
            }
        }
        let _ = RegCloseKey(key);
        found
    })
}

unsafe fn text(key: HKEY, sub: PCWSTR, value: &str) -> Option<String> {
    let mut buffer = [0u16; 256];
    let mut bytes = size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(key, sub, &HSTRING::from(value), RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut bytes))
    };
    (status == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buffer[..bytes as usize / 2]).trim_end_matches('\0').to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_makers_chipset_package_counts() {
        assert!(is_chipset("AMD Chipset Software", "AMD"));
        assert!(is_chipset("Intel(R) Chipset Device Software", "Intel"));
        assert!(!is_chipset("AMD Software", "AMD"));
        assert!(!is_chipset("Intel(R) Chipset Device Software", "AMD"));
    }
}
