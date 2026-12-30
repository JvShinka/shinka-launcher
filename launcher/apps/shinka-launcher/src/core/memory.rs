//! Gives idle memory of the open programs back to Windows, once, when the user asks. Nothing is closed or
//! deleted: a page that is needed again returns by itself. It never raises its own rights, so what belongs
//! to Windows or to another user stays as it is.
use super::guard;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use windows::Win32::{
    Foundation::CloseHandle,
    System::{
        ProcessStatus::K32EmptyWorkingSet,
        SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA},
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Freed {
    pub programs: usize,
    pub gained_mib: u64,
}

/// Memory Windows can hand out right now.
pub fn available_mib() -> Option<u64> {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
    Some(m.ullAvailPhys >> 20)
}

/// The game, its tools and Shinka itself: slowing them down is the opposite of the intention.
fn kept(root: Option<&Path>) -> Vec<u32> {
    let own = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_owned));
    let folders: Vec<PathBuf> = root.map(Path::to_owned).into_iter().chain(own).collect();
    let mut out: Vec<u32> = folders.iter().flat_map(|f| guard::processes(f)).map(|p| p.pid).collect();
    out.push(std::process::id());
    out
}

fn trim(pid: u32) -> bool {
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, pid) else { return false };
        let done = K32EmptyWorkingSet(process).as_bool();
        let _ = CloseHandle(process);
        done
    }
}

/// Every other program that is open. The list comes before the look at the folders: a game that starts
/// in between is not in the list, so it is never touched.
fn others(root: Option<&Path>) -> Vec<u32> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let kept = kept(root);
    sys.processes().keys().map(|p| p.as_u32()).filter(|p| *p > 4 && !kept.contains(p)).collect()
}

/// Asks once and does not wait for the result. Returns how many programs answered.
pub fn hand_back(root: Option<&Path>) -> usize {
    others(root).into_iter().filter(|p| trim(*p)).count()
}

pub fn free(root: Option<&Path>) -> Freed {
    let before = available_mib().unwrap_or_default();
    let programs = hand_back(root);
    // Windows writes what changed to the page file first, so the gain grows for some seconds.
    let (mut now, mut still) = (available_mib().unwrap_or_default(), 0);
    for _ in 0..52 {
        std::thread::sleep(Duration::from_millis(250));
        let next = available_mib().unwrap_or_default();
        still = if next > now + 16 { 0 } else { still + 1 };
        now = next;
        if still == 8 {
            break;
        }
    }
    Freed { programs, gained_mib: now.saturating_sub(before) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_gives_its_memory_back_and_keeps_working() {
        use std::{io::Write, process::{Command, Stdio}};
        let mut child = Command::new("cmd").args(["/q", "/k", "prompt $"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(trim(child.id()));
        writeln!(child.stdin.take().unwrap(), "echo ainda-funciona\nexit").unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(String::from_utf8_lossy(&out.stdout).contains("ainda-funciona"));
    }

    #[test]
    fn shinka_and_the_game_folder_are_left_alone_and_windows_is_refused() {
        let exe = std::env::current_exe().unwrap();
        assert!(kept(exe.parent()).contains(&std::process::id()));
        // A program that runs from the game's folder is never in the list; the ones outside are.
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("ShinkaJogo.exe");
        std::fs::copy(std::env::var("ComSpec").unwrap(), &game).unwrap();
        let start = |exe: &Path| std::process::Command::new(exe).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().unwrap();
        let (mut inside, mut outside) = (start(&game), start(Path::new(&std::env::var("ComSpec").unwrap())));
        let list = others(Some(dir.path()));
        let (first, second) = (inside.id(), outside.id());
        let _ = (inside.kill(), inside.wait(), outside.kill(), outside.wait());
        assert!(!list.contains(&first) && list.contains(&second) && !list.contains(&std::process::id()));
        // The system process belongs to Windows.
        assert!(!trim(4));
        assert!(available_mib().unwrap() > 0);
    }

    /// Measures this computer. Run by hand.
    #[test]
    #[ignore]
    fn measure() {
        let start = available_mib().unwrap();
        let freed = free(Some(Path::new(r"C:\Shinka")));
        println!("MEDIDA antes {start} MiB, {freed:?}");
        for s in [5, 10, 15, 30] {
            std::thread::sleep(Duration::from_secs(if s == 5 { 5 } else if s == 30 { 15 } else { 5 }));
            println!("MEDIDA depois de {s} s: {} MiB livres", available_mib().unwrap());
        }
    }
}
