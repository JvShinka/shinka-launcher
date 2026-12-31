//! What is really happening between the click and the game's window. The supervisor writes each step it
//! reaches, the engine writes how many shaders it prepared, and Windows tells whether the window is there.
//! Nothing here waits on purpose: the picture on the screen follows these states.
use anyhow::{Result, bail};
use larp_launcher::launch::{self, Step};
use std::{
    fs,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

/// How the supervisor leaves when the user gave up in time.
pub const GAVE_UP: i32 = 0x5C;
const STEP: &str = "inicio.txt";
const STOP: &str = "inicio-cancelar.txt";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    /// The supervisor confers files, settings and locks.
    Validating,
    /// Everything is right; the last files are written.
    Preparing,
    Launching,
    CompilingShaders {
        done: u32,
        total: u32,
    },
    WaitingForWindow,
    Running,
    Failed,
    Cancelled,
}

impl Phase {
    pub fn text(self) -> String {
        match self {
            Self::Idle => String::new(),
            Self::Validating => "Conferindo os arquivos".into(),
            Self::Preparing => "Preparando a partida".into(),
            Self::Launching => "Abrindo o jogo".into(),
            Self::CompilingShaders { done, total } => format!("Preparando shaders: {done} de {total}"),
            Self::WaitingForWindow => "Esperando a janela do jogo".into(),
            Self::Running => "Jogo aberto".into(),
            Self::Failed => "O jogo não abriu".into(),
            Self::Cancelled => "Início cancelado".into(),
        }
    }
    /// The real share, when there is one.
    pub fn share(self) -> Option<f32> {
        match self {
            Self::CompilingShaders { done, total } if total > 0 => Some((done as f32 / total as f32).clamp(0.0, 1.0)),
            _ => None,
        }
    }
    /// Only before the game's process exists. After that, stopping is closing the game.
    pub fn can_stop(self) -> bool {
        matches!(self, Self::Validating | Self::Preparing)
    }
    /// The game's process exists.
    pub fn opened(self) -> bool {
        matches!(self, Self::Launching | Self::CompilingShaders { .. } | Self::WaitingForWindow | Self::Running)
    }
    pub fn ended(self) -> bool {
        matches!(self, Self::Idle | Self::Failed | Self::Cancelled)
    }
    pub fn starting(self) -> bool {
        !self.ended() && self != Self::Running
    }
}

/// What can be seen from outside at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    pub step: Option<Step>,
    /// Prepared and total, while the engine works on them.
    pub shaders: Option<(u32, u32)>,
    pub window: bool,
    /// The supervisor left with this code.
    pub code: Option<i32>,
}

/// The only place where one state becomes another.
pub fn next(now: Phase, seen: Seen) -> Phase {
    if now.ended() {
        return now;
    }
    if let Some(code) = seen.code {
        return match (now, code) {
            (_, GAVE_UP) if !now.opened() => Phase::Cancelled,
            // The match itself ended. How it ended is told by whoever reads the code.
            (Phase::Running, _) => Phase::Idle,
            _ => Phase::Failed,
        };
    }
    if now == Phase::Running || seen.window {
        return Phase::Running;
    }
    let to = match (seen.step, seen.shaders) {
        (Some(Step::Opened), Some((done, total))) if total > 1 && done < total => Phase::CompilingShaders { done, total },
        (Some(Step::Opened), _) if now.opened() => Phase::WaitingForWindow,
        (Some(Step::Opening | Step::Opened), _) => Phase::Launching,
        (Some(Step::Checked), _) => Phase::Preparing,
        (None, _) => Phase::Validating,
    };
    // A late reading never takes the picture back to a point where stopping was possible.
    if now.opened() && !to.opened() { now } else { to }
}

const DOUBLE_CLICK: Duration = Duration::from_millis(800);

/// Follows one start from a thread of its own.
pub struct Watch {
    phase: Mutex<Phase>,
    over: AtomicBool,
    began: Option<Instant>,
}

impl Watch {
    pub fn fixed(phase: Phase) -> Arc<Self> {
        Arc::new(Self { phase: Mutex::new(phase), over: AtomicBool::new(true), began: None })
    }
    pub fn begin(state: &Path, root: &Path, native: bool, waker: Arc<dyn Fn() + Send + Sync>) -> Arc<Self> {
        let me = Arc::new(Self { phase: Mutex::new(Phase::Validating), over: AtomicBool::new(false), began: Some(Instant::now()) });
        let (watch, state, root) = (me.clone(), state.to_owned(), root.to_owned());
        let follow = move || {
            let began = Instant::now();
            while !watch.over.load(Relaxed) {
                let step = read_step(&state);
                let opened = step == Some(Step::Opened);
                // The native engine does not write how many shaders are left.
                let shaders = (opened && !native).then(|| launch::read_prewarm_progress(&root)).flatten().filter(|p| p.phase != "window_ready").map(|p| (p.done, p.total));
                watch.see(Seen { step, shaders, window: opened && window_is_there(), code: None }, &*waker);
                if watch.phase() == Phase::Running {
                    return;
                }
                // Long preparations need no hurry, and the game needs the PC.
                std::thread::sleep(Duration::from_millis(if began.elapsed().as_secs() < 30 { 120 } else { 500 }));
            }
        };
        if std::thread::Builder::new().name("inicio".into()).spawn(follow).is_err() {
            me.over.store(true, Relaxed);
        }
        me
    }
    fn see(&self, seen: Seen, waker: &(dyn Fn() + Send + Sync)) {
        let mut phase = self.phase.lock().unwrap_or_else(|e| e.into_inner());
        let to = next(*phase, seen);
        if std::mem::replace(&mut *phase, to) != to {
            drop(phase);
            waker();
        }
    }
    /// The second click of a double click lands where the button to cancel has just appeared.
    pub fn just_began(&self) -> bool {
        self.began.is_some_and(|b| b.elapsed() < DOUBLE_CLICK)
    }
    pub fn phase(&self) -> Phase {
        *self.phase.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// The supervisor left. Returns how the start or the match ended.
    pub fn end(&self, code: i32) -> Phase {
        self.over.store(true, Relaxed);
        self.see(Seen { code: Some(code), ..Default::default() }, &|| {});
        self.phase()
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.over.store(true, Relaxed);
    }
}

// ---------------------------------------------------------------- between the two processes

/// Before a start: nothing of the last one may be read as if it were this one.
pub fn clean(state: &Path) {
    for name in [STEP, STOP] {
        let _ = fs::remove_file(state.join(name));
    }
}

/// Asks the supervisor to leave before it opens the game.
pub fn ask_to_stop(state: &Path) -> Result<()> {
    fs::write(state.join(STOP), "cancelar")?;
    Ok(())
}

#[derive(Debug)]
pub struct GaveUp;
impl std::fmt::Display for GaveUp {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Início cancelado antes de abrir o jogo")
    }
}
impl std::error::Error for GaveUp {}

/// Runs in the supervisor. An error stops the start, which is only possible before the game exists.
pub fn reached(state: &Path, step: Step) -> Result<()> {
    if step != Step::Opened && state.join(STOP).exists() {
        bail!(GaveUp);
    }
    let text = match step {
        Step::Checked => "conferido",
        Step::Opening => "abrindo",
        Step::Opened => "aberto",
    };
    // Only for the picture: a start does not fail because of it.
    let part = state.join("inicio.part");
    let _ = fs::write(&part, text).and_then(|()| fs::rename(&part, state.join(STEP)));
    Ok(())
}

fn read_step(state: &Path) -> Option<Step> {
    match fs::read_to_string(state.join(STEP)).ok()?.trim() {
        "conferido" => Some(Step::Checked),
        "abrindo" => Some(Step::Opening),
        "aberto" => Some(Step::Opened),
        _ => None,
    }
}

/// The programs that own the game's window. `ShinkaNativo.exe` only opens the native game, and the window
/// belongs to the program it opens.
fn shows_the_game(exe: &str) -> bool {
    let exe = exe.to_lowercase();
    ["\\shinkajogo.exe", "\\larp.exe", "\\shinkanativo.exe", "\\nativo\\native\\tequila.exe"].iter().any(|g| exe.ends_with(g))
}

/// Whether the game already has a window of its own on the screen.
fn window_is_there() -> bool {
    use windows::{
        Win32::{
            Foundation::*,
            System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
            UI::WindowsAndMessaging::*,
        },
        core::{BOOL, PWSTR},
    };
    unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> BOOL {
        unsafe {
            let mut r = RECT::default();
            if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || GetWindowRect(hwnd, &mut r).is_err() || r.right - r.left < 600 || r.bottom - r.top < 400 {
                return true.into();
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return true.into() };
            let (mut name, mut n) = ([0u16; 1024], 1024);
            let read = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut n);
            let _ = CloseHandle(process);
            if read.is_ok() && shows_the_game(&String::from_utf16_lossy(&name[..n as usize])) {
                *(found.0 as *mut bool) = true;
                return false.into();
            }
        }
        true.into()
    }
    let mut found = false;
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut found as isize)) };
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(steps: &[Seen]) -> Vec<Phase> {
        let mut now = Phase::Validating;
        steps.iter().map(|s| { now = next(now, *s); now }).collect()
    }
    fn at(step: Step) -> Seen {
        Seen { step: Some(step), ..Default::default() }
    }

    #[test]
    fn a_first_start_shows_every_state_in_order() {
        use Phase::*;
        let shaders = |done| Seen { shaders: Some((done, 90)), ..at(Step::Opened) };
        assert_eq!(
            walk(&[Seen::default(), at(Step::Checked), at(Step::Opening), at(Step::Opened), shaders(3), shaders(89), shaders(90), Seen { window: true, ..at(Step::Opened) }, at(Step::Opened), Seen { code: Some(0), ..Default::default() }]),
            [Validating, Preparing, Launching, WaitingForWindow, CompilingShaders { done: 3, total: 90 }, CompilingShaders { done: 89, total: 90 }, WaitingForWindow, Running, Running, Idle]
        );
    }

    #[test]
    fn the_window_of_both_engines_is_known() {
        for exe in [r"C:\Jogos\Shinka\larp.exe", r"C:\Jogos\Shinka\ShinkaJogo.exe", r"D:\São João\Shinka\nativo\native\tequila.exe"] {
            assert!(shows_the_game(exe), "{exe}");
        }
        // Another copy of that launcher, and ours, are not this game.
        for exe in [r"C:\Programas\Tequila\tequila.exe", r"C:\Jogos\Shinka\ShinkaLauncher.exe"] {
            assert!(!shows_the_game(exe), "{exe}");
        }
    }

    #[test]
    fn a_fast_start_skips_what_did_not_happen() {
        assert_eq!(walk(&[Seen { window: true, ..at(Step::Opened) }]), [Phase::Running]);
        // The engine writes 0 of 1 when there is nothing to prepare. That is not progress.
        assert_eq!(walk(&[at(Step::Opened), Seen { shaders: Some((0, 1)), ..at(Step::Opened) }]), [Phase::Launching, Phase::WaitingForWindow]);
    }

    #[test]
    fn leaving_before_the_window_is_a_failure_whatever_the_code() {
        for code in [0, 1, 7, GAVE_UP] {
            assert_eq!(walk(&[at(Step::Opened), Seen { code: Some(code), ..Default::default() }])[1], Phase::Failed, "{code}");
        }
        assert_eq!(walk(&[Seen { code: Some(1), ..Default::default() }]), [Phase::Failed]);
        assert_eq!(walk(&[at(Step::Checked), Seen { code: Some(GAVE_UP), ..Default::default() }])[1], Phase::Cancelled);
    }

    #[test]
    fn it_never_goes_back_and_never_restarts_by_itself() {
        assert_eq!(walk(&[at(Step::Opened), at(Step::Checked), Seen::default()]), [Phase::Launching, Phase::Launching, Phase::Launching]);
        for end in [Phase::Failed, Phase::Cancelled, Phase::Idle] {
            assert_eq!(next(end, Seen { window: true, ..at(Step::Opened) }), end);
        }
        assert!(Phase::Validating.can_stop() && !Phase::Launching.can_stop() && !Phase::Running.can_stop());
    }

    #[test]
    fn stopping_works_until_the_game_exists() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path();
        reached(state, Step::Checked).unwrap();
        assert_eq!(read_step(state), Some(Step::Checked));
        ask_to_stop(state).unwrap();
        assert!(reached(state, Step::Opening).unwrap_err().is::<GaveUp>());
        assert_eq!(read_step(state), Some(Step::Checked), "o jogo não foi aberto");
        reached(state, Step::Opened).unwrap();
        clean(state);
        assert_eq!(read_step(state), None);
        reached(state, Step::Opening).unwrap();
    }

    #[test]
    fn the_watcher_follows_the_files_and_wakes_the_window_only_on_changes() {
        use std::sync::atomic::AtomicUsize;
        let dir = tempfile::tempdir().unwrap();
        let woken = Arc::new(AtomicUsize::new(0));
        let count = woken.clone();
        let watch = Watch::begin(dir.path(), dir.path(), true, Arc::new(move || { count.fetch_add(1, Relaxed); }));
        let wait = |phase| {
            let end = Instant::now() + Duration::from_secs(5);
            while watch.phase() != phase {
                assert!(Instant::now() < end, "{phase:?}, em {:?}", watch.phase());
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        reached(dir.path(), Step::Checked).unwrap();
        wait(Phase::Preparing);
        reached(dir.path(), Step::Opening).unwrap();
        wait(Phase::Launching);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(woken.load(Relaxed), 2);
        assert_eq!(watch.end(3), Phase::Failed);
    }
}
