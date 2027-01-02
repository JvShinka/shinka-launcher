//! Application state. `act` is the only place where a user action changes anything.
use crate::{
    core::{
        boost::{self, BOOSTS},
        crowd::{self, CROWDS},
        rays::{self, RAYS},
        content,
        catalog::{self, Control, ROWS, Section, Topic, index},
        guard::{self, Block, Refused},
        health,
        cover,
        games::{self, Seen},
        install::{self, Install, Kind, Refusal},
        launch::{self, Launch},
        launching::{self, Phase},
        machine::{self, Machine},
        memory, nvidia,
        own::{self, Bring, Job, Own, Step},
        optimizer::{self, Plan, Profile},
        play,
        prefs::{self, Opens, Prefs},
        presets::{self, Preset},
        queue::{self, Queue},
        shaders::{self, Shaders},
        speed::Speed,
        settings::{self, Settings},
        update::{self, Update},
    },
    ui::{
        backdrop,
        canvas::{Canvas, Motion, Pointer, Target},
        home,
        opening::Way,
        pages::{self, Layout},
        shell,
        skin::{self, Style},
    },
};
use anyhow::Result;
use larp_settings::lmb_config::LmbConfig;
use larp_launcher::{
    discover, frontier,
    native_setup::{self, ProcessRunner, SetupCancelled},
    mods::{ModEntry, ModInventory},
    preflight::HealthReport,
    report,
    store::{self, SnapshotInfo},
};
use larp_settings_core::toml::LmbDoc;
use larp_ui::{
    primitives::{FramePacket, OutputSpec, Rect, SLOT_MIDDLE},
    raster::Image,
    text::TextSystem,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

#[path = "lab.rs"]
pub mod lab;
use lab::{Lab, LabAct, LabDone};
#[path = "first.rs"]
pub mod first;
use first::{First, FirstAct, FirstDone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Optimize,
    Settings(Section),
    Style,
    Mods,
    Saves,
    Install,
    /// What this PC, its files and the last matches say.
    Lab,
    Shaders,
}

impl Page {
    pub fn all() -> Vec<Self> {
        let mut v = vec![Self::Home, Self::Optimize];
        v.extend(Section::ALL.map(Self::Settings));
        v.extend([
            Self::Style,
            Self::Mods,
            Self::Saves,
            Self::Install,
            Self::Lab,
            Self::Shaders,
        ]);
        v
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Início",
            Self::Optimize => "Otimizar para meu PC",
            Self::Settings(s) => s.title(),
            Self::Style => "Personalização",
            Self::Mods => "Mods",
            Self::Saves => "Jogos Salvos",
            Self::Install => "Instalação",
            Self::Lab => "Diagnóstico",
            Self::Shaders => "Shaders",
        }
    }
    pub fn rail(self) -> &'static str {
        match self {
            Self::Optimize => "Otimizar",
            Self::Saves => "Salvos",
            other => other.title(),
        }
    }
}

/// What the bar shows. A place with several pages lists them beside its title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Home,
    Graphics,
    Adjust,
    Optimize,
    Lab,
    Shaders,
    Game,
    Shinka,
}

impl Place {
    pub const ALL: [Self; 8] = [Self::Home, Self::Graphics, Self::Adjust, Self::Optimize, Self::Lab, Self::Shaders, Self::Game, Self::Shinka];
    pub fn title(self) -> &'static str {
        match self {
            Self::Home => "Início",
            Self::Graphics => "Gráficos",
            Self::Adjust => "Ajustes",
            Self::Optimize => "Otimizar",
            Self::Lab => "Diagnóstico",
            Self::Shaders => "Shaders",
            Self::Game => "Jogo",
            Self::Shinka => "Personalização",
        }
    }
    pub fn pages(self) -> &'static [Page] {
        match self {
            Self::Home => &[Page::Home],
            Self::Graphics => &[Page::Settings(Section::Graphics)],
            Self::Adjust => &[
                Page::Settings(Section::Display),
                Page::Settings(Section::Controls),
                Page::Settings(Section::Overlay),
                Page::Settings(Section::Launch),
                Page::Settings(Section::Experimental),
            ],
            Self::Optimize => &[Page::Optimize],
            Self::Lab => &[Page::Lab],
            Self::Shaders => &[Page::Shaders],
            Self::Game => &[Page::Install, Page::Saves, Page::Mods],
            Self::Shinka => &[Page::Style],
        }
    }
    pub fn of(page: Page) -> Self {
        Self::ALL.into_iter().find(|p| p.pages().contains(&page)).unwrap_or(Self::Home)
    }
}

/// Everything the interface can ask for.
/// How a warning is solved from its own button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// Changes one setting and saves it.
    Set(&'static str, &'static str),
    System(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Go(Page),
    /// An answer of the first start.
    First(FirstAct),
    /// Something of the Diagnóstico page.
    Lab(LabAct),
    /// A category of the Gráficos page.
    Topic(Topic),
    /// The checks of this PC, in a box.
    Health,
    /// Solves a warning.
    Fix(Fix),
    Search,
    ClearSearch,
    Inspect(usize),
    Toggle(usize),
    Pick(usize, String),
    Menu(usize),
    /// Gives idle memory of the open programs back to Windows.
    FreeMemory,
    Slide(usize),
    Edit(usize),
    Reset(usize),
    Save,
    Discard,
    Profile(Profile),
    Tick(usize),
    Analyze,
    Apply,
    Restore(String),
    ConfirmRestore(String),
    PickFolder,
    Use(PathBuf),
    /// Looks for the game in the disks of this PC.
    FindGame,
    /// Opens the first steps again.
    Begin,
    PickSource,
    UseSource(PathBuf),
    Bring(Part),
    Prepare,
    StopPrepare,
    AllowWrites,
    ForbidWrites,
    Play,
    /// Gives up a start before the game's process exists.
    StopStart,
    Open(PathBuf),
    /// Chooses a mod: a folder, or else a file.
    PickMod(bool),
    BringMod(PathBuf),
    ConfirmMod(PathBuf),
    DropMod(String),
    ConfirmDropMod(String),
    GetVise,
    ConfirmVise,
    UndoVise,
    SwitchVise(bool),
    SwitchViseMenu(bool),
    /// Chooses saved games to bring: a folder, or else a ZIP.
    PickGames(bool),
    BringGames(PathBuf),
    ConfirmGames(PathBuf),
    RestoreGames(PathBuf),
    ConfirmRestoreGames(PathBuf),
    Refresh,
    ReduceMotion,
    /// One change to the launcher's appearance.
    Style(Style),
    OriginalLook,
    Opens(Opens),
    HideOnPlay,
    MemoryOnPlay,
    RemakeShaders,
    DeleteShaders,
    PickShaders,
    /// Without the lists, or with them.
    ClearShaders(bool),
    MoveShaders(PathBuf),
    ShadersHome,
    /// Chooses between the classic and the native engine.
    Native,
    Quiet,
    /// The answer about recording.
    Records(bool),
    /// Whether the launcher has an opening, which one, and a look at it now.
    Opening,
    OpeningWay(Way),
    PlayOpening,
    /// Dismisses the changes suggested now.
    Ignore,
    /// Dismisses one warning of the check, by its title. Problems are always shown.
    IgnoreCheck(String),
    Unignore,
    /// A performance switch, by its place in `BOOSTS`.
    Boost(usize),
    /// How many people or cars, by its place in `CROWDS`.
    Crowd(usize, String),
    /// A ray tracing choice, by its place in `RAYS`.
    Ray(usize, String),
    PickCover,
    UseCover(PathBuf),
    BundledCover,
    /// Opens or closes the advanced part of a page.
    Fold,
    Minimize,
    Maximize,
    CloseWindow,
    CheckUpdates,
    /// Whether Shinka asks for a newer version when it opens.
    AutoUpdates,
    StopUpdate,
    /// The native engine did not open: once more, with the normal one.
    PlayNormal,
    /// Installs the package waiting in the folder of updates.
    Update,
    /// A page of Shinka's repository, in the browser.
    Web(String),
    /// Explains how to download DLSS from NVIDIA.
    Dlss,
    /// Turns on DLSS 5 from the tip of the top preset.
    Neural,
    Quit,
    BackupSaves,
    ToggleMod(String),
    CleanLaunch,
    Report,
    Close,
    /// Swallows clicks on a surface that does nothing by itself.
    Nothing,
}

/// What can be copied into Shinka's own folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Textures,
    Settings,
    Saves,
}

/// Work only the window can do.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// A page of the Windows settings, or one of its own windows. Only fixed names.
    System(&'static str),
    PickFolder,
    PickShaders,
    /// The folder for the shaders, in the first steps.
    PickPlace,
    PickSource,
    PickSaves,
    /// Whether a folder is chosen instead of a file.
    PickMod(bool),
    PickGames(bool),
    PickCover,
    /// The folder with the official package of a component.
    PickPackage(String),
    Minimize,
    Maximize,
    Open(PathBuf),
    Web(String),
    Launch(PathBuf, String),
    Quit,
    /// Shows the opening again.
    Opening,
}

#[derive(Clone, Debug)]
pub enum Input {
    Move(f32, f32),
    Leave,
    Down(f32, f32),
    Up(f32, f32),
    Wheel(f32),
    Key(Key),
    Char(char),
    Search,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Tab,
    BackTab,
    Enter,
    Space,
    Escape,
    Backspace,
    Left,
    Right,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    Blocked(Vec<Block>),
    Confirm { title: String, body: String, yes: &'static str, act: Act },
    /// What the checks found. The text is read from the app, so a new check shows at once.
    Health,
    /// How to download DLSS from NVIDIA. It does not come with Shinka.
    Dlss,
    /// The tip about DLSS 5. `ready` tells whether its file is there.
    Neural { ready: bool },
    /// A newer Shinka. The text is read from the app, and it becomes the progress of the update.
    Update,
    /// Why the native engine did not open: what it means, and the engine's own words.
    Native { plain: &'static str, why: String },
    /// Whether Shinka may record its use and the matches. Asked once, and changed on the Instalação page.
    Records,
    /// A report is ready and the person decides whether it goes to the developer.
    Send(PathBuf),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Bad,
    Info,
}

pub struct Toast {
    pub text: String,
    pub tone: Tone,
    until: Instant,
    /// Its time is over and it is fading out.
    pub leaving: bool,
}

/// The last box of each kind, kept so it can still be drawn while it closes.
#[derive(Default)]
pub struct Closing {
    pub menu: Option<usize>,
    pub dialog: Option<Dialog>,
}

/// What the last apply did, kept on the page so it can be undone.
#[derive(Clone, Debug)]
pub struct Applied {
    pub profile: Profile,
    pub count: usize,
    pub backup: Option<String>,
}

/// The reloaded settings, the backup's id and the new list of backups.
type Stored = (Box<Settings>, Option<String>, Vec<SnapshotInfo>);

enum Done {
    Machine(Box<Machine>),
    Install(Box<Install>, Result<Box<Settings>, String>, Vec<SnapshotInfo>, Option<PathBuf>),
    Games(Vec<Seen>),
    Activity(Vec<Block>),
    Saved(Result<Stored>, Purpose),
    /// Kept for when the game closes, with what the open game may take at once.
    Queued(Result<Box<Settings>>, Vec<String>, Purpose),
    /// How many changes wait, and how many of them the open game took.
    Live(usize, usize),
    Health(Box<Result<HealthReport, String>>, Vec<frontier::Guardrail>),
    /// The flag in these tells which engine the list is from.
    Mods(Box<ModInventory>, bool),
    ModChanged(Result<String>, Box<ModInventory>, bool),
    Saves(Vec<PathBuf>, bool),
    SavesBackup(Result<Option<PathBuf>, anyhow::Error>, Vec<PathBuf>, bool),
    SavesChanged(Result<String>, Vec<PathBuf>, bool),
    /// The flag: nobody asked, so only a newer version is worth a word.
    Update(Result<Update, String>, bool),
    Updated(Result<usize>),
    Report(Result<PathBuf, anyhow::Error>),
    Game(Result<i32, String>),
    Near(Vec<PathBuf>),
    Launch(Result<Box<Launch>, String>),
    Freed(memory::Freed),
    HandedBack(usize),
    Prepared(Result<()>),
    Lab(LabDone),
    First(FirstDone),
    Shaders(Box<Shaders>),
    /// What was done, and how it is now.
    ShadersChanged(Result<String>, Box<Shaders>),
}

#[derive(Clone, Debug)]
enum Purpose {
    Edit(usize),
    Profile(Profile, usize),
    /// A preset chosen on the home page, which is saved at once.
    Quick,
    Restore,
    /// Shinka Visual Performance wrote its changes, or took them back.
    Visual(usize),
    VisualUndone(usize),
    /// The game closed, so what was waiting went in.
    Waited(usize),
}

/// A preparation in progress. The worker writes the step, the page reads it.
pub struct Preparing {
    cancel: Arc<AtomicBool>,
    step: Arc<Mutex<Step>>,
    speed: Arc<Mutex<Speed>>,
}

impl Preparing {
    pub fn step(&self) -> Step {
        self.step.lock().map(|s| s.clone()).unwrap_or_default()
    }
    pub fn speed(&self) -> Speed {
        self.speed.lock().map(|s| s.clone()).unwrap_or_default()
    }
    pub fn stopping(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// Measures the disk twice a second for as long as the preparation is on the page.
fn watch_disk(speed: &Arc<Mutex<Speed>>, root: PathBuf, waker: Waker) {
    let seen = Arc::downgrade(speed);
    std::thread::spawn(move || {
        let mut last = Instant::now();
        while let Some(speed) = seen.upgrade() {
            if let Ok(mut s) = speed.lock() {
                s.add(crate::core::speed::now(), last.elapsed().as_secs_f64(), own::free_space(&root));
            }
            last = Instant::now();
            drop(speed);
            waker();
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

pub type Waker = Arc<dyn Fn() + Send + Sync>;

pub struct App {
    pub state: PathBuf,
    /// When this window started to open, for the log.
    pub born: Instant,
    pub prefs: Prefs,
    pub page: Page,
    pub root: Option<PathBuf>,
    /// Which of NVIDIA's files are in that folder.
    pub nvidia: nvidia::Files,
    pub install: Option<Install>,
    /// The last folder that could not be used, shown until another one is.
    pub refused: Option<Refusal>,
    /// The folder Shinka runs from, when it is a complete package.
    pub own: Option<Own>,
    pub source: Option<PathBuf>,
    /// The game folders found in this PC. None until a search ends.
    pub games: Option<Vec<Seen>>,
    /// Where the game was when it was prepared, if it is not there any more.
    pub lost: Option<PathBuf>,
    /// Where to look for the game. None: the usual places of this PC.
    places: Option<Vec<games::Place>>,
    pub bring: Bring,
    pub preparing: Option<Preparing>,
    pub prepare_error: Option<String>,
    pub launch: Option<Result<Box<Launch>, String>>,
    pub settings: Option<Settings>,
    pub settings_error: Option<String>,
    /// Settings saved with the game open, until it closes.
    pub waiting: usize,
    /// Edits nobody saved, while the settings are read again after a match.
    loose: Option<Queue>,
    pub snapshots: Vec<SnapshotInfo>,
    pub activity: Vec<Block>,
    pub near: Vec<PathBuf>,
    pub machine: Option<Machine>,
    pub profile: Profile,
    pub plan: Option<Plan>,
    pub applied: Option<Applied>,
    pub health: Option<Result<HealthReport, String>>,
    pub guardrails: Vec<frontier::Guardrail>,
    pub mods: Option<ModInventory>,
    pub saves: Option<Vec<PathBuf>>,
    pub update: Option<Update>,
    /// A newer version waits for a quiet moment to be asked about.
    offer: bool,
    /// A picture of a download is being drawn.
    pretend: bool,
    /// The package on its way.
    pub parcel: Option<Arc<first::Fetching>>,
    /// The top preset goes to the file with DLSS 5 on.
    neural: bool,
    /// The update is in place: the window gives way to the new program.
    pub restart: Option<PathBuf>,
    pub report: Option<PathBuf>,
    pub query: String,
    pub typing: Option<Typing>,
    pub topic: Topic,
    pub menu: Option<usize>,
    /// A choice of the home page is being saved, so nothing is pending for the user.
    pub quick: bool,
    pub lab: Lab,
    /// The questions of the first start, while they last.
    pub first: Option<First>,
    /// The first preparation ended: the match starts as soon as the folder is read.
    autoplay: bool,
    /// Work for the window that no click asked for.
    pub pending: Option<Effect>,
    pub menu_scroll: f32,
    /// The advanced part of the page is open.
    pub fold: bool,
    /// Kept by the window, so the right button is drawn.
    pub maximized: bool,
    pub inspected: Option<usize>,
    pub dialog: Option<Dialog>,
    pub closing: Closing,
    pub toast: Option<Toast>,
    /// What the last press on the memory card gave back, in MiB, and until when it is shown.
    pub freed: Option<(u64, Instant)>,
    pub shaders: Option<Shaders>,
    pub scroll: f32,
    scroll_to: f32,
    pub pointer: Pointer,
    pub running: Vec<&'static str>,
    pub game: bool,
    /// The start of this match, step by step.
    pub start: Option<Arc<launching::Watch>>,
    os_reduce: bool,
    mouse: Option<(f32, f32)>,
    drag: Option<(usize, Target)>,
    layout: Layout,
    targets: Vec<Target>,
    motion: Motion,
    packet: FramePacket,
    text: Option<TextSystem>,
    land: Image,
    /// The window is being resized: a stretched background will do until it stops.
    pub resizing: bool,
    stretched: bool,
    cover: Image,
    scene: backdrop::Scene,
    pub backdrop: Image,
    pub backdrop_rev: u64,
    /// The background of the other kind of page, so that changing pages paints nothing.
    spare: Option<(backdrop::Scene, Image, u64)>,
    painted: u64,
    revision: u64,
    last: Instant,
    epoch: u64,
    tx: Sender<(&'static str, u64, Done)>,
    rx: Receiver<(&'static str, u64, Done)>,
    waker: Waker,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Typing {
    Search,
    Number(usize, String),
}

const PAGE_FADE: u64 = 1;
const TOAST: Duration = Duration::from_secs(6);
/// How long the open game has to answer. An engine that does not listen never will.
const LIVE_PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 6 });

impl App {
    pub fn new(state: PathBuf, waker: Waker) -> Self {
        let prefs = Prefs::load(&state);
        let (tx, rx) = channel();
        let picture = prefs.cover.clone();
        // The fonts and the picture are most of the work before the first frame.
        let picture = std::thread::spawn(move || picture.as_deref().and_then(|p| cover::load(p).ok()).unwrap_or_else(cover::bundled));
        let text = TextSystem::new();
        let cover = picture.join().unwrap_or_else(|_| Image::new(16, 9));
        skin::wear(&prefs.look);
        let page = match prefs.opens {
            Opens::Home => Page::Home,
            Opens::Graphics => Page::Settings(Section::Graphics),
            Opens::Optimize => Page::Optimize,
            Opens::Saves => Page::Saves,
        };
        Self {
            page,
            root: None,
            nvidia: nvidia::Files::default(),
            install: None,
            refused: None,
            own: None,
            source: None,
            games: None,
            lost: None,
            // A test never reads the disks of the computer it runs on.
            places: cfg!(test).then(Vec::new),
            bring: Bring { textures: true, settings: true, saves: true },
            preparing: None,
            prepare_error: None,
            launch: None,
            settings: None,
            settings_error: None,
            waiting: 0,
            loose: None,
            snapshots: Vec::new(),
            activity: Vec::new(),
            near: Vec::new(),
            machine: None,
            profile: Profile::Recommended,
            plan: None,
            applied: None,
            health: None,
            guardrails: Vec::new(),
            mods: None,
            saves: None,
            update: None,
            offer: false,
            pretend: false,
            parcel: None,
            neural: false,
            restart: None,
            report: None,
            query: String::new(),
            typing: None,
            topic: Topic::default(),
            menu: None,
            quick: false,
            lab: Lab::default(),
            first: None,
            autoplay: false,
            pending: None,
            menu_scroll: 0.0,
            fold: false,
            maximized: false,
            inspected: None,
            dialog: None,
            closing: Closing::default(),
            toast: None,
            freed: None,
            shaders: None,
            scroll: 0.0,
            scroll_to: 0.0,
            pointer: Pointer::default(),
            running: Vec::new(),
            game: false,
            start: None,
            os_reduce: false,
            mouse: None,
            drag: None,
            layout: Layout::default(),
            targets: Vec::new(),
            motion: Motion::new(prefs.reduce_motion),
            packet: FramePacket::with_capacity(),
            text: Some(text),
            land: Image::new(1, 1),
            resizing: false,
            stretched: false,
            cover,
            scene: backdrop::Scene::default(),
            backdrop: Image::new(1, 1),
            backdrop_rev: 0,
            spare: None,
            painted: 0,
            revision: 0,
            last: Instant::now(),
            epoch: 0,
            tx,
            rx,
            waker,
            born: Instant::now(),
            state,
            prefs,
        }
    }

    pub fn start(&mut self) {
        self.log(&format!("Shinka {} iniciado", crate::core::VERSION));
        self.own = std::env::current_exe().ok().and_then(|e| own::examine(e.parent()?));
        let own = self.own.as_ref().filter(|o| o.prepared).map(|o| o.root.clone());
        if let Some(root) = self.prefs.selected.clone().or(own) {
            match install::validate(&root) {
                Ok(root) => self.open_install(root),
                Err(refusal) => self.refuse(refusal),
            }
        } else {
            self.detect();
            self.begin_first();
        }
        if self.prefs.records.is_none() {
            self.dialog = Some(Dialog::Records);
        }
        if self.own.is_some() && !self.prefs.no_update_check {
            self.look_for_update(true);
        }
        self.spawn("near", || {
            Done::Near(std::env::current_exe().map(|e| install::suggestions(&e)).unwrap_or_default())
        });
    }

    fn look_for_update(&mut self, alone: bool) {
        let own = self.own.as_ref().map(|o| o.root.clone());
        self.spawn("update", move || {
            let client = &larp_launcher::updater::WinHttpClient;
            let found = update::look(own.as_deref(), crate::core::VERSION, client);
            Done::Update(found.map_err(|e| format!("{e:#}")), alone)
        });
    }

    /// For the pictures of the pages: no question comes between them, and a download that is not there.
    pub fn hush_update(&mut self) {
        self.offer = false;
    }
    pub fn show_download(&mut self) {
        let now = first::Fetching::default();
        for (n, v) in [(&now.got, 88_000_000), (&now.total, 204_556_154), (&now.rate, 21_000_000)] {
            n.store(v, std::sync::atomic::Ordering::Relaxed);
        }
        self.parcel = Some(Arc::new(now));
        self.pretend = true;
    }
    pub fn show_nothing(&mut self) {
        (self.parcel, self.pretend) = (None, false);
    }

    /// Asks about the newer version when nothing else is going on.
    fn ask_update(&mut self) -> bool {
        let choosing = self.first.as_ref().is_some_and(|f| f.stage != first::Stage::Game);
        if !self.offer || self.dialog.is_some() || self.menu.is_some() || choosing || self.game_open() || self.start.is_some() || self.writing() {
            return false;
        }
        self.offer = false;
        self.dialog = Some(Dialog::Update);
        true
    }

    /// Nothing is written unless the person agreed.
    pub fn log(&self, line: &str) {
        if self.prefs.recording() {
            prefs::log(&self.state, line);
        }
    }

    pub fn say(&mut self, tone: Tone, text: impl Into<String>) {
        let text = text.into();
        self.log(&text);
        self.toast = Some(Toast { text, tone, until: Instant::now() + TOAST, leaving: false });
        self.motion.start(shell::TOAST, 0.0);
    }

    fn fail(&mut self, what: &str, error: &anyhow::Error) {
        if let Some(refused) = error.downcast_ref::<Refused>() {
            if let [Block::Game(_)] = refused.0[..] {
                self.say(Tone::Info, format!("{what}: isso só dá com o jogo fechado."));
                return;
            }
            self.log(&format!("{what}: recusado: {refused}"));
            self.dialog = Some(Dialog::Blocked(refused.0.clone()));
        } else {
            self.say(Tone::Bad, format!("{what}: {error:#}"));
        }
    }

    fn spawn(&mut self, name: &'static str, work: impl FnOnce() -> Done + Send + 'static) {
        if self.running.contains(&name) {
            return;
        }
        self.running.push(name);
        let (tx, waker, epoch) = (self.tx.clone(), self.waker.clone(), self.epoch);
        std::thread::spawn(move || {
            let done = work();
            let _ = tx.send((name, epoch, done));
            waker();
        });
    }

    pub fn busy(&self, name: &str) -> bool {
        self.running.contains(&name) || (self.pretend && name == "install-update")
    }
    /// A write is in flight, so nothing else may change the settings.
    pub fn writing(&self) -> bool {
        self.busy("save") || self.busy("mod") || self.busy("backup") || self.busy("report") || self.busy("prepare") || self.busy("install-update") || self.busy("component") || self.busy("shaders")
    }
    pub fn writable(&self) -> bool {
        self.root.as_deref().is_some_and(|r| self.prefs.writable(r))
    }
    pub fn blocks(&self) -> Vec<Block> {
        let mut out = if self.writable() { Vec::new() } else { vec![Block::Protected] };
        out.extend(self.activity.iter().cloned());
        out
    }

    /// The same, for the settings: with the game open they wait for it to close, so that stops nothing.
    pub fn stops(&self) -> Vec<Block> {
        self.blocks().into_iter().filter(|b| !matches!(b, Block::Game(_))).collect()
    }

    /// Puts in the file what was saved during the match, once nothing uses the installation.
    fn deliver(&mut self) {
        if self.waiting == 0 || self.game || self.writing() || self.busy("install") || !self.blocks().is_empty() {
            return;
        }
        let (Some(root), n) = (self.root.clone(), self.waiting) else { return };
        let state = self.state.clone();
        self.spawn("save", move || {
            let result = guard::permit(&root, true).and_then(|permit| {
                let (s, id) = match queue::flush(&state, &root, &permit)? {
                    Some(done) => done,
                    // The supervisor of the match was faster.
                    None => (Settings::load(&root)?, None),
                };
                Ok((Box::new(s), id, store::list_snapshots(&root).unwrap_or_default()))
            });
            Done::Saved(result, Purpose::Waited(n))
        });
    }

    fn detect(&mut self) {
        let root = self.root.clone();
        self.spawn("machine", move || Done::Machine(Box::new(machine::detect(root.as_deref()))));
    }

    /// Keeps the reason on the page, with the folder, instead of only in a passing notice.
    fn refuse(&mut self, refusal: Refusal) {
        self.log(&format!("Pasta recusada: {refusal}"));
        self.refused = Some(refusal);
        self.go(Page::Install);
    }

    fn open_install(&mut self, root: PathBuf) {
        self.epoch += 1;
        self.refused = None;
        self.log(&format!("Instalação em uso: {}", root.display()));
        self.running.clear();
        self.prefs.select(&root);
        self.store_prefs();
        self.root = Some(root);
        self.install = None;
        self.lost = None;
        self.settings = None;
        self.settings_error = None;
        self.snapshots.clear();
        self.plan = None;
        self.applied = None;
        self.health = None;
        self.guardrails.clear();
        self.mods = None;
        self.saves = None;
        self.update = None;
        self.report = None;
        self.lab = Lab::on(self.lab.tab);
        self.reload();
        self.detect();
    }

    fn reload(&mut self) {
        let Some(root) = self.root.clone() else { return };
        self.launch = None;
        self.spawn("install", move || {
            Done::Install(
                Box::new(install::inspect(&root)),
                Settings::load(&root).map(Box::new).map_err(|e| format!("{e:#}")),
                store::list_snapshots(&root).unwrap_or_default(),
                games::lost(&root),
            )
        });
        self.check_activity();
        self.measure_shaders();
    }

    fn measure_shaders(&mut self) {
        if let Some(root) = self.root.clone().filter(|r| shaders::manages(r)) {
            self.spawn("shaders-size", move || Done::Shaders(Box::new(shaders::look(&root))));
        } else {
            self.shaders = None;
        }
    }

    /// Works on the shaders away from the window. The permit keeps the game and other windows out.
    fn shader_work(&mut self, work: impl FnOnce(&Path) -> Result<String> + Send + 'static) {
        self.dialog = None;
        let Some(root) = self.root.clone() else { return };
        let (state, writable) = (self.state.clone(), self.writable());
        self.spawn("shaders", move || {
            let result = guard::permit_in(&state, &root, writable).and_then(|_permit| work(&root));
            Done::ShadersChanged(result, Box::new(shaders::look(&root)))
        });
    }

    /// Looks at the processes once. Called on focus and before writes, never on a timer.
    pub fn check_activity(&mut self) {
        #[cfg(not(test))]
        self.developer_mode_is(larp_launcher::discover::developer_mode());
        self.look_nvidia();
        let Some(root) = self.root.clone() else { return };
        self.spawn("activity", move || Done::Activity(guard::activity(&root)));
    }

    /// The person may put the files in the folder by hand, so they are looked for again with every return.
    fn look_nvidia(&mut self) {
        let now = self.root.as_deref().map(nvidia::look).unwrap_or_default();
        if now != self.nvidia {
            self.nvidia = now;
            self.replan();
        }
    }

    /// A card that runs DLSS, in a Shinka without NVIDIA's files. The game then uses FSR.
    pub fn lacks_dlss(&self) -> bool {
        self.root.is_some() && !self.nvidia.dlss && self.machine.as_ref().is_some_and(Machine::rtx)
    }

    /// A choice this card could run, if NVIDIA's files were here.
    fn waits_for_nvidia(&self, row: usize, value: &str) -> bool {
        self.root.is_some() && self.nvidia.lack(ROWS[row].key(), value) && self.machine.as_ref().is_some_and(Machine::rtx)
    }

    /// Developer Mode can change while the window is open: the checks made with the old answer are made again.
    fn developer_mode_is(&mut self, now: Option<bool>) {
        let Some(pc) = self.machine.as_mut().filter(|pc| now.is_some() && pc.hw.developer_mode != now) else { return };
        pc.hw.developer_mode = now;
        self.health = None;
        self.diagnose();
    }

    fn store_prefs(&mut self) {
        if let Err(e) = self.prefs.save(&self.state) {
            self.say(Tone::Bad, format!("Não foi possível guardar as preferências do Shinka: {e:#}"));
        }
    }

    /// Takes finished background work. Returns whether anything changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok((name, epoch, done)) = self.rx.try_recv() {
            if epoch != self.epoch {
                continue;
            }
            self.running.retain(|n| *n != name);
            self.finish(done);
            changed = true;
        }
        if let Some(t) = self.toast.as_mut().filter(|t| !t.leaving && t.until <= Instant::now()) {
            t.leaving = true;
            changed = true;
        }
        if self.busy("memory") {
            // The ring follows the memory while it empties.
            let before = self.machine.as_ref().map(|m| m.ram_free_mib);
            self.read_memory();
            changed |= before != self.machine.as_ref().map(|m| m.ram_free_mib);
        }
        self.play_when_ready();
        changed |= self.ask_update();
        if self.freed.is_some_and(|(_, until)| until <= Instant::now()) {
            self.freed = None;
            // Programs have taken back what they use by now.
            self.read_memory();
            changed = true;
        }
        changed
    }

    fn read_memory(&mut self) {
        if let (Some(m), Some(free)) = (&mut self.machine, memory::available_mib()) {
            m.ram_free_mib = free.min(m.ram_total_mib);
        }
    }

    pub fn next_timer(&self) -> Option<Duration> {
        let toast = self.toast.as_ref().filter(|t| !t.leaving).map(|t| t.until);
        let step = self.busy("memory").then(|| Instant::now() + Duration::from_millis(250));
        toast.into_iter().chain(self.freed.map(|f| f.1)).chain(step).min().map(|until| until.saturating_duration_since(Instant::now()))
    }

    /// Waits for background work. Only for tests and captures, never for the window.
    pub fn settle(&mut self) {
        let end = Instant::now() + Duration::from_secs(60);
        while !self.running.is_empty() && Instant::now() < end {
            self.poll();
            std::thread::sleep(Duration::from_millis(5));
        }
        self.poll();
    }

    fn finish(&mut self, done: Done) {
        match done {
            Done::Machine(m) => {
                self.machine = Some(*m);
                self.replan();
                self.enter();
                self.first_machine();
                self.first_check();
            }
            Done::Games(found) => self.games_found(found),
            Done::Install(install, settings, snapshots, lost) => {
                if self.install.is_none() {
                    self.log(&format!("Instalação lida em {} ms", self.born.elapsed().as_millis()));
                }
                self.install = Some(*install);
                self.snapshots = snapshots;
                self.lost = lost;
                match settings {
                    Ok(mut s) => {
                        if let Some(queue) = queue::read(&self.state, &s.root) {
                            s.lay(&queue);
                            s.hold();
                        }
                        let before = std::mem::replace(&mut self.waiting, s.waiting());
                        if before > 0 && self.waiting == 0 {
                            self.say(Tone::Good, format!("{} no arquivo. Valem na próxima partida.", plural(before, "mudança guardada entrou", "mudanças guardadas entraram")));
                        }
                        if let Some(loose) = self.loose.take() {
                            s.lay(&loose);
                        }
                        self.settings = Some(*s);
                        self.settings_error = None;
                    }
                    Err(e) => {
                        self.settings = None;
                        self.settings_error = Some(e);
                    }
                }
                self.replan();
                self.enter();
                self.deliver();
            }
            Done::Activity(blocks) => {
                self.activity = blocks;
                self.deliver();
            }
            Done::Queued(result, lines, purpose) => match result {
                Ok(mut settings) => {
                    self.quick = false;
                    if let Some(personal) = settings.take_left() {
                        self.prefs.set_personal(&settings.root, personal.to_toml());
                        self.store_prefs();
                    }
                    self.waiting = settings.waiting();
                    self.settings = Some(*settings);
                    self.launch = None;
                    self.applied = None;
                    if let Purpose::Profile(profile, count) = purpose {
                        self.applied = Some(Applied { profile, count, backup: None });
                    } else if matches!(purpose, Purpose::VisualUndone(_)) {
                        self.prefs.trial = None;
                        self.store_prefs();
                    }
                    let (state, n) = (self.state.clone(), self.waiting);
                    self.spawn("live", move || Done::Live(n, queue::send(&state, &lines, LIVE_PATIENCE)));
                    if let (false, Some(root)) = (self.game, self.root.clone()) {
                        // Another window or an earlier launcher opened the game, so nobody tells when it closes.
                        self.spawn("game-wait", move || Done::Activity(guard::wait_for_game(&root)));
                    }
                    self.replan();
                }
                Err(e) => {
                    self.quick = false;
                    if matches!(purpose, Purpose::Visual(_)) {
                        self.prefs.trial = self.lab.trial_before.take();
                        self.store_prefs();
                    }
                    self.fail("Nada foi salvo", &e);
                }
            },
            Done::Live(..) if self.waiting == 0 => {}
            Done::Live(n, 0) => self.say(Tone::Good, format!("{}. O Shinka aplica quando o jogo fechar.", plural(n, "mudança salva", "mudanças salvas"))),
            Done::Live(n, now) if now >= n => self.say(Tone::Good, format!("{} e já valendo no jogo.", plural(n, "mudança salva", "mudanças salvas"))),
            Done::Live(n, now) => {
                self.say(Tone::Good, format!("{}: {now} já valendo no jogo, o resto quando ele fechar.", plural(n, "mudança salva", "mudanças salvas")));
            }
            Done::Near(paths) => {
                self.near = paths;
                // Another installation may already know where the game is.
                if self.first.as_ref().is_some_and(|f| f.game.is_none()) && !self.busy("first-game") {
                    self.first_game();
                }
            }
            Done::HandedBack(n) => {
                self.log(&format!("Memória parada pedida de volta a {} ao iniciar o jogo", plural(n, "programa", "programas")));
                self.read_memory();
            }
            Done::Freed(freed) => {
                self.log(&format!("Memória: {} MiB devolvidos por {}", freed.gained_mib, plural(freed.programs, "programa", "programas")));
                self.freed = Some((freed.gained_mib, Instant::now() + TOAST));
                self.read_memory();
            }
            Done::Shaders(now) => self.shaders = Some(*now),
            Done::ShadersChanged(result, now) => {
                self.shaders = Some(*now);
                match result {
                    Ok(text) => self.say(Tone::Good, text),
                    Err(e) => self.fail("Os shaders não foram mudados", &e),
                }
            }
            Done::Launch(plan) => self.launch = Some(plan),
            Done::Lab(done) => self.parts_done(done),
            Done::First(done) => self.first_done(done),
            Done::Prepared(result) => self.prepared(result),
            Done::Saved(result, purpose) => match result {
                Ok((mut settings, backup, snapshots)) => {
                    self.quick = false;
                    if matches!(purpose, Purpose::Waited(_))
                        && let Some(loose) = self.settings.as_ref().and_then(Settings::loose)
                    {
                        settings.lay(&loose);
                    }
                    self.waiting = 0;
                    if let Some(personal) = settings.take_left() {
                        self.prefs.set_personal(&settings.root, personal.to_toml());
                        self.store_prefs();
                    }
                    self.settings = Some(*settings);
                    self.snapshots = snapshots;
                    self.launch = None;
                    self.applied = None;
                    match purpose {
                        Purpose::Visual(n) => {
                            self.say(Tone::Good, format!("{} e no arquivo. Jogue para medir o efeito.", plural(n, "mudança conferida", "mudanças conferidas")));
                        }
                        Purpose::VisualUndone(n) => {
                            self.prefs.trial = None;
                            self.store_prefs();
                            self.say(Tone::Good, format!("{} de volta.", plural(n, "configuração anterior", "configurações anteriores")));
                        }
                        Purpose::Edit(n) => self.say(Tone::Good, plural(n, "mudança salva", "mudanças salvas")),
                        Purpose::Waited(n) => self.say(Tone::Good, format!("{} no arquivo. Valem na próxima partida.", plural(n, "mudança guardada entrou", "mudanças guardadas entraram"))),
                        Purpose::Restore => self.say(Tone::Good, "Configurações restauradas."),
                        // The card shows its name. A notice would cover it.
                        Purpose::Quick => self.log("Predefinição trocada na página inicial."),
                        Purpose::Profile(profile, count) => {
                            self.say(Tone::Good, format!("{} aplicado e conferido no arquivo.", profile.title()));
                            self.applied = Some(Applied { profile, count, backup });
                        }
                    }
                    self.replan();
                }
                Err(e) => {
                    self.quick = false;
                    if matches!(purpose, Purpose::Visual(_)) {
                        // Nothing was written, so there is nothing to measure or to undo.
                        self.prefs.trial = self.lab.trial_before.take();
                        self.store_prefs();
                    }
                    if matches!(purpose, Purpose::Profile(..) | Purpose::Quick | Purpose::Visual(_) | Purpose::VisualUndone(_))
                        && let Some(s) = &mut self.settings
                    {
                        s.discard();
                    }
                    self.fail("Nada foi salvo", &e);
                }
            },
            Done::Health(report, guardrails) => {
                self.health = Some(*report);
                self.guardrails = guardrails;
            }
            Done::Mods(inv, native) => self.show_mods(inv, native),
            Done::ModChanged(result, inv, native) => {
                self.show_mods(inv, native);
                match result {
                    Ok(text) => self.say(Tone::Good, text),
                    Err(e) => self.fail("Os mods não mudaram", &e),
                }
            }
            Done::Saves(list, native) => self.show_saves(list, native),
            Done::SavesChanged(result, list, native) => {
                self.show_saves(list, native);
                match result {
                    Ok(text) => self.say(Tone::Good, text),
                    Err(e) => self.fail("Os jogos salvos não mudaram", &e),
                }
            }
            Done::SavesBackup(result, list, native) => {
                self.show_saves(list, native);
                match result {
                    Ok(Some(_)) => self.say(Tone::Good, "Cópia dos jogos salvos feita."),
                    Ok(None) => self.say(Tone::Info, "Nenhum jogo salvo para copiar nesta instalação."),
                    Err(e) => self.fail("A cópia não foi feita", &e),
                }
            }
            Done::Update(Ok(found), alone) => {
                match &found {
                    Update::New { .. } | Update::Ready(_) => self.offer = true,
                    _ if alone => {}
                    Update::Latest => self.say(Tone::Good, "O Shinka já está na versão mais nova."),
                    Update::Unset => self.say(Tone::Info, "O Shinka ainda não sabe de onde vêm as versões novas."),
                }
                self.update = Some(found);
                self.own = self.own.take().and_then(|o| own::examine(&o.root));
            }
            Done::Updated(Ok(n)) => {
                self.log(&format!("Shinka atualizado: {}", plural(n, "arquivo trocado", "arquivos trocados")));
                self.restart = self.own.as_ref().map(|o| o.root.join("ShinkaLauncher.exe"));
            }
            Done::Updated(Err(_)) if self.parcel.as_ref().is_some_and(|p| p.cancel.load(std::sync::atomic::Ordering::Relaxed)) => {
                self.say(Tone::Info, "Atualização cancelada. Nada mudou.");
            }
            Done::Updated(Err(e)) => self.fail("O Shinka não foi atualizado", &e),
            // Without internet the launcher opens as always.
            Done::Update(Err(e), true) => self.log(&format!("Não foi possível procurar atualizações: {e}")),
            Done::Update(Err(e), false) => self.say(Tone::Bad, format!("Não foi possível procurar atualizações: {e}")),
            Done::Report(Ok(path)) => {
                self.say(Tone::Good, "Relatório criado.");
                self.report = Some(path);
            }
            Done::Game(result) => {
                self.game = false;
                let ended = match (self.start.take(), &result) {
                    (Some(s), Ok(code)) => s.end(*code),
                    _ => Phase::Idle,
                };
                self.match_ended();
                self.loose = self.settings.as_ref().and_then(Settings::loose);
                let detail = play::last_line(&self.state).map(|l| install::known_refusal(&l).unwrap_or(l)).unwrap_or_default();
                match result {
                    Ok(code) if code != 0 && let Some((plain, why)) = play::refusal(&self.state) => {
                        self.log(&format!("O render nativo não abriu: {why}"));
                        self.dialog = Some(Dialog::Native { plain, why });
                    }
                    _ if ended == Phase::Cancelled => self.say(Tone::Info, "Início cancelado. O jogo não foi aberto."),
                    Ok(code) if ended == Phase::Failed => {
                        self.say(Tone::Bad, format!("O jogo não abriu. Nada foi perdido. Código {code}. {detail}"));
                    }
                    Ok(0) => self.say(Tone::Good, "O jogo foi fechado."),
                    Ok(code) => self.say(Tone::Bad, format!("O jogo terminou com o código {code}. {detail}")),
                    Err(e) => self.say(Tone::Bad, format!("A partida não pôde ser acompanhada: {e}")),
                }
                self.reload();
            }
            Done::Report(Err(e)) => self.fail("O relatório não foi criado", &e),
        }
    }

    fn replan(&mut self) {
        self.look_again();
        let (Some(settings), Some(pc)) = (&self.settings, &self.machine) else {
            self.plan = None;
            return;
        };
        let pc = Machine { lacks_dlss: self.lacks_dlss(), ..pc.clone() };
        let mut plan = optimizer::plan(self.profile, settings.doc(), &pc);
        if self.profile == Profile::Recommended {
            // Dismissed suggestions stay on the page, unmarked, and are not announced.
            for p in &mut plan.proposals {
                p.selected &= !self.prefs.ignored.contains(&p.id());
            }
        }
        if self.neural
            && let Some(row) = index("dlss_nr")
            && settings.value(row) == "off"
        {
            plan.proposals.push(optimizer::Proposal {
                row,
                from: "off".into(),
                to: "on".into(),
                reason: "Você aceitou a dica desta predefinição.".into(),
                impact: "Visual mais realista, bem menos quadros por segundo",
                certainty: optimizer::Certainty::Unsure,
                selected: true,
            });
        }
        self.plan = Some(plan);
    }

    /// The tip that comes with the top preset.
    fn tip(&mut self) {
        let ready = self.root.as_deref().is_some_and(crate::core::setup::neural);
        self.dialog = Some(Dialog::Neural { ready });
    }

    /// The engine the next match opens with, when it is in this folder.
    pub fn native_in_use(&self) -> bool {
        self.prefs.native && self.root.as_deref().is_some_and(crate::core::native::available)
    }

    /// A list of the other engine came too late: this one's is read instead.
    fn show_mods(&mut self, inv: Box<ModInventory>, native: bool) {
        self.mods = (native == self.native_in_use()).then_some(*inv);
        if self.mods.is_none() {
            self.enter();
        }
    }
    fn show_saves(&mut self, list: Vec<PathBuf>, native: bool) {
        self.saves = (native == self.native_in_use()).then_some(list);
        if self.saves.is_none() {
            self.enter();
        }
    }

    /// Changes the mods of the engine in use and reads the list again, whatever happened.
    fn mod_work(&mut self, work: impl FnOnce(&Path, &LmbConfig, bool) -> Result<String> + Send + 'static) {
        self.dialog = None;
        if let (Some(root), Some(s)) = (self.root.clone(), &self.settings) {
            let (writable, cfg, native) = (self.writable(), s.cfg().clone(), self.native_in_use());
            self.spawn("mod", move || {
                let result = guard::permit(&root, writable).and_then(|_permit| work(&root, &cfg, native));
                Done::ModChanged(result, Box::new(content::mods(&root, &cfg, native)), native)
            });
        }
    }

    fn save_work(&mut self, work: impl FnOnce(&Path, bool) -> Result<String> + Send + 'static) {
        self.dialog = None;
        if let Some(root) = self.root.clone() {
            let (writable, native) = (self.writable(), self.native_in_use());
            self.spawn("backup", move || {
                let result = guard::permit(&root, writable).and_then(|_permit| work(&root, native));
                Done::SavesChanged(result, content::backups(&root, native), native)
            });
        }
    }

    fn mod_named(&self, id: &str) -> Option<ModEntry> {
        self.mods.as_ref()?.mods.iter().find(|m| m.id == id && !m.protected).cloned()
    }

    /// Loads what a page needs when it opens.
    fn enter(&mut self) {
        let (Some(root), Some(settings)) = (self.root.clone(), &self.settings) else { return };
        let cfg = settings.cfg().clone();
        match self.page {
            Page::Mods if self.mods.is_none() => {
                let native = self.native_in_use();
                self.spawn("mods", move || Done::Mods(Box::new(content::mods(&root, &cfg, native)), native));
            }
            Page::Saves if self.saves.is_none() => {
                let native = self.native_in_use();
                self.spawn("saves", move || Done::Saves(content::backups(&root, native), native));
            }
            Page::Home if self.health.is_none() => self.diagnose(),
            Page::Optimize => self.replan(),
            Page::Lab => self.enter_lab(),
            Page::Install if self.launch.is_none() => {
                let ready = self.install.as_ref().is_some_and(|i| i.kind == Kind::Native && i.missing.is_empty());
                if let (true, Some(pc)) = (ready, &self.machine) {
                    let hw = pc.hw.clone();
                    self.spawn("launch", move || {
                        Done::Launch(launch::resolve(&root, &hw).map(Box::new).map_err(|e| {
                            let text = format!("{e:#}");
                            install::known_refusal(&text).unwrap_or(text)
                        }))
                    });
                }
            }
            _ => {}
        }
    }

    /// What the last check found, in Portuguese. None while there is none.
    pub fn health_lines(&self) -> Option<Result<Vec<health::Line>, String>> {
        let native = self.native_in_use();
        Some(self.health.as_ref()?.as_ref().map(|r| {
            let mut lines = health::lines(r, &self.guardrails, self.machine.as_ref().and_then(|m| m.hw.developer_mode));
            lines.retain(|l| !(native && l.id == "rt_gi_ultra"));
            lines
        }).map_err(String::clone))
    }

    fn diagnose(&mut self) {
        let (Some(root), Some(s), Some(pc)) = (self.root.clone(), &self.settings, &self.machine) else {
            return;
        };
        let (cfg, hw) = (s.cfg().clone(), pc.hw.clone());
        // The project's full check writes logs\system.log, so it needs the same permission as a save.
        let full = self.blocks().is_empty();
        self.spawn("health", move || {
            let report = if full {
                larp_launcher::preflight::run_health_checks(&root, &cfg, &hw, None, None)
            } else {
                read_only_checks(&root)
            }
            .map_err(|e| format!("{e:#}"));
            Done::Health(Box::new(report), frontier::evaluate_guardrails(&root, &cfg, &hw))
        });
    }

    pub fn go(&mut self, page: Page) {
        if self.page != page || !self.query.is_empty() {
            self.motion.start(PAGE_FADE, 0.0);
        }
        self.page = page;
        self.query.clear();
        self.typing = None;
        self.menu = None;
        self.fold = false;
        self.inspected = None;
        self.scroll = 0.0;
        self.scroll_to = 0.0;
        self.enter();
    }

    fn save(&mut self, summary: String, purpose: Purpose) {
        let Some(mut s) = self.settings.clone() else { return };
        let (state, writable, playing) = (self.state.clone(), self.writable(), self.game_open());
        self.spawn("save", move || {
            if writable && (playing || guard::activity(&s.root).iter().any(|b| matches!(b, Block::Game(_)))) {
                let lines = queue::live_lines(&s.changes());
                return Done::Queued(queue::keep(&state, &mut s).map(|()| Box::new(s)), lines, purpose);
            }
            let result = guard::permit(&s.root, writable)
                .and_then(|permit| queue::save(&state, &mut s, &permit, &summary))
                .map(|id| (Box::new(s.clone()), id, store::list_snapshots(&s.root).unwrap_or_default()));
            Done::Saved(result, purpose)
        });
    }

    pub fn at_home(&self) -> bool {
        self.page == Page::Home && self.query.trim().is_empty()
    }

    /// A preset chosen on the home page is ready to play with. Other pending changes keep waiting for the user.
    fn quick(&mut self, row: usize, value: &str) {
        if value == self.value(row) {
            return;
        }
        let blocks = self.stops();
        if !blocks.is_empty() {
            self.dialog = Some(Dialog::Blocked(blocks));
            return;
        }
        let dirty = |app: &Self| app.settings.as_ref().is_some_and(Settings::dirty);
        let clean = !dirty(self);
        if self.set(row, value) && clean && dirty(self) {
            self.quick = true;
            self.save(format!("Shinka: predefinição {}", ROWS[row].show(value)), Purpose::Quick);
        }
    }

    /// What "Personalizado" brings back while a preset is in use.
    fn personal(&self) -> Option<LmbDoc> {
        let s = self.settings.as_ref()?;
        s.left().cloned().or_else(|| self.prefs.personal(&s.root).map(LmbDoc::parse))
    }

    /// Changes worth announcing on the home page.
    pub fn suggested(&self) -> usize {
        if self.profile == Profile::Recommended && !self.prefs.quiet { self.chosen() } else { 0 }
    }

    fn wear(&mut self, look: skin::Look) {
        if look == self.prefs.look {
            return;
        }
        self.prefs.look = look;
        skin::wear(&look);
        // The next frame paints the background again.
        self.land = Image::new(1, 1);
        self.spare = None;
        self.motion.start(PAGE_FADE, 0.35);
        self.store_prefs();
    }

    pub fn chosen(&self) -> usize {
        self.plan.as_ref().map_or(0, |p| p.proposals.iter().filter(|p| p.selected).count())
    }

    pub fn act(&mut self, act: Act) -> Option<Effect> {
        let locked = self.writing();
        match act {
            Act::Go(page) => self.go(page),
            Act::First(act) => return self.first_act(act),
            Act::Topic(topic) => {
                self.go(Page::Settings(Section::Graphics));
                if self.topic != topic {
                    self.motion.start(PAGE_FADE, 0.0);
                }
                self.topic = topic;
            }
            Act::Health => self.dialog = Some(Dialog::Health),
            Act::Fix(Fix::System(name)) => return Some(Effect::System(name)),
            Act::Fix(Fix::Set(key, value)) if !locked => {
                let blocks = self.stops();
                if !blocks.is_empty() {
                    self.dialog = Some(Dialog::Blocked(blocks));
                } else if self.settings.as_ref().is_some_and(Settings::dirty) {
                    self.say(Tone::Bad, "Salve ou descarte as mudanças pendentes antes.");
                } else if let Some(row) = catalog::index(key)
                    && self.set(row, value)
                    && self.settings.as_ref().is_some_and(Settings::dirty)
                {
                    self.save(format!("Shinka: {key}"), Purpose::Edit(1));
                }
            }
            Act::Search => {
                self.typing = Some(Typing::Search);
                self.pointer.focus = Some(Act::Search);
            }
            Act::ClearSearch => {
                self.query.clear();
                self.typing = None;
                self.reset_scroll();
            }
            Act::Inspect(row) => self.inspected = Some(row),
            Act::Toggle(row) if !locked => {
                let next = if self.value(row) == "on" { "off" } else { "on" };
                if self.waits_for_nvidia(row, next) {
                    self.dialog = Some(Dialog::Dlss);
                } else {
                    self.set(row, next);
                }
            }
            Act::Pick(row, value) if !locked => {
                self.menu = None;
                if value != self.value(row) && self.waits_for_nvidia(row, &value) {
                    self.dialog = Some(Dialog::Dlss);
                } else if ROWS[row].control == Control::Preset && self.at_home() {
                    self.quick(row, &value);
                } else {
                    self.set(row, &value);
                }
            }
            Act::Menu(row) => {
                self.menu = (self.menu != Some(row)).then_some(row);
                self.menu_scroll = 0.0;
                self.inspected = Some(row);
                self.pointer.focus = self.menu.map(|r| Act::Pick(r, self.value(r))).or(Some(Act::Menu(row)));
            }
            Act::Slide(row) => self.inspected = Some(row),
            Act::Edit(row) => {
                self.typing = Some(Typing::Number(row, String::new()));
                self.inspected = Some(row);
            }
            Act::Reset(row) if !locked => {
                let default = ROWS[row].default();
                if !self.set(row, default) {
                    self.say(Tone::Bad, "O padrão desta opção não pôde ser aplicado.");
                }
            }
            Act::Save if !locked => {
                self.commit_typing();
                if let Some(s) = &self.settings {
                    let changes = s.changes();
                    let n = changes.len().max(usize::from(s.dirty()));
                    let names: Vec<&str> = changes.iter().take(3).map(|c| ROWS[c.row].key()).collect();
                    let more = if changes.len() > 3 { " …" } else { "" };
                    self.save(format!("Shinka: {}{more}", names.join(", ")), Purpose::Edit(n));
                }
            }
            Act::Discard if !locked => {
                self.typing = None;
                if let Some(s) = &mut self.settings {
                    s.discard();
                }
                self.replan();
            }
            Act::Profile(p) => {
                self.profile = p;
                self.applied = None;
                self.neural = false;
                self.reset_scroll();
                self.replan();
                if p == Profile::Preset(Preset::HighEnd) {
                    self.tip();
                }
            }
            Act::Tick(i) => {
                if let Some(p) = self.plan.as_mut().and_then(|p| p.proposals.get_mut(i)) {
                    p.selected = !p.selected;
                }
            }
            Act::FreeMemory => {
                let root = self.root.clone();
                self.freed = None;
                self.spawn("memory", move || Done::Freed(memory::free(root.as_deref())));
            }
            Act::Analyze => {
                self.applied = None;
                self.detect();
                self.reload();
            }
            Act::Apply if !locked => self.apply(),
            Act::Restore(id) => {
                let when = self.snapshots.iter().find(|s| s.id == id).map_or("", |s| s.display_time.as_str());
                self.dialog = Some(Dialog::Confirm {
                    title: "Restaurar esta cópia?".into(),
                    body: format!("As configurações voltam ao que eram antes da gravação de {when}. O arquivo atual também ganha uma cópia, então dá para voltar."),
                    yes: "Restaurar",
                    act: Act::ConfirmRestore(id),
                });
            }
            Act::ConfirmRestore(id) if !locked => {
                self.dialog = None;
                if let Some(mut s) = self.settings.clone() {
                    let writable = self.writable();
                    self.spawn("save", move || {
                        let result = settings::restore_with_guard(&mut s, writable, &id).map(|()| {
                            (Box::new(s.clone()), None, store::list_snapshots(&s.root).unwrap_or_default())
                        });
                        Done::Saved(result, Purpose::Restore)
                    });
                }
            }
            Act::PickFolder => return Some(Effect::PickFolder),
            Act::Use(_) if self.game || locked => {
                self.say(Tone::Info, "Espere a operação atual terminar antes de trocar de instalação.");
            }
            Act::Use(path) => match install::validate(&path) {
                Ok(root) => self.open_install(root),
                Err(refusal) => self.refuse(refusal),
            },
            Act::FindGame if !locked => {
                let own = self.own.as_ref().map_or_else(PathBuf::new, |o| o.root.clone());
                self.find_game(self.places.clone().unwrap_or_else(|| games::usual(&own)));
            }
            Act::Begin => self.begin_first(),
            Act::PickSource => return Some(Effect::PickSource),
            // The game moved: the chosen folder is checked and the preparation points to it.
            Act::UseSource(path) if self.first.is_none() && self.lost.is_some() => {
                if !locked {
                    self.find_game(vec![(path, 1)]);
                }
            }
            Act::UseSource(path) => {
                self.prepare_error = None;
                self.source = Some(path);
                self.first_game();
            }
            Act::Bring(part) if !locked => {
                let on = match part {
                    Part::Textures => &mut self.bring.textures,
                    Part::Settings => &mut self.bring.settings,
                    Part::Saves => &mut self.bring.saves,
                };
                *on = !*on;
            }
            Act::Prepare if !locked => {
                if self.gate(LabAct::PrepareAnyway) {
                    self.prepare_now();
                }
            }
            Act::StopPrepare => {
                if let Some(p) = &self.preparing {
                    p.cancel.store(true, Ordering::Relaxed);
                }
            }
            Act::AllowWrites | Act::ForbidWrites => {
                self.dialog = None;
                if let Some(root) = self.root.clone() {
                    let on = act == Act::AllowWrites;
                    self.prefs.set_writable(&root, on);
                    self.health = None;
                    self.store_prefs();
                    self.log(&format!("Gravação {} em {}", if on { "liberada" } else { "desativada" }, root.display()));
                }
            }
            Act::Play => return self.play(),
            Act::StopStart if self.start.as_ref().is_some_and(|s| s.just_began()) => {}
            Act::StopStart => {
                if self.phase().can_stop() {
                    match launching::ask_to_stop(&self.state) {
                        Ok(()) => self.say(Tone::Info, "Cancelando o início…"),
                        Err(e) => self.fail("O início não foi cancelado", &e),
                    }
                } else if self.game {
                    self.say(Tone::Info, "O jogo já está aberto. Feche por dentro dele.");
                }
            }
            Act::Open(path) => return Some(Effect::Open(path)),
            Act::Refresh => {
                self.check_activity();
                self.mods = None;
                self.saves = None;
                self.health = None;
                self.reload();
                self.enter();
            }
            Act::ReduceMotion => {
                self.prefs.reduce_motion = !self.prefs.reduce_motion;
                self.motion.reduce = self.prefs.reduce_motion || self.os_reduce;
                self.store_prefs();
            }
            Act::Style(style) => self.wear(self.prefs.look.with(style)),
            Act::OriginalLook => self.wear(skin::Look::default()),
            Act::Opens(page) => {
                self.prefs.opens = page;
                self.store_prefs();
            }
            Act::RemakeShaders | Act::DeleteShaders if !locked => {
                let keep = act == Act::RemakeShaders;
                let bytes = self.shaders.as_ref().map_or(0, |s| s.bytes());
                self.dialog = Some(Dialog::Confirm {
                    title: if keep { "Refazer os shaders?" } else { "Excluir os shaders?" }.into(),
                    body: if keep {
                        format!("Os shaders prontos dos dois motores são apagados, de um total de {}. A lista fica, e eles são feitos de novo ao abrir o jogo. Essa abertura demora bem mais. Não dá para desfazer.", shaders::size(bytes))
                    } else {
                        format!("Os shaders dos dois motores e a lista deles são apagados, até {}. O jogo faz tudo do zero, e as primeiras partidas podem engasgar. Não dá para desfazer.", shaders::size(bytes))
                    },
                    yes: if keep { "Refazer" } else { "Excluir" },
                    act: Act::ClearShaders(keep),
                });
            }
            Act::ClearShaders(keep) if !locked => self.shader_work(move |root| {
                let given = shaders::size(shaders::clear(root, keep)?);
                Ok(if keep { format!("Pronto: {given} apagados. Os shaders são refeitos ao abrir o jogo.") } else { format!("Shaders excluídos: {given} liberados.") })
            }),
            Act::PickShaders if !locked => return Some(Effect::PickShaders),
            Act::MoveShaders(to) if !locked => self.shader_work(move |root| Ok(format!("Shaders movidos para {}.", shaders::relocate(root, Some(&to))?.display()))),
            Act::ShadersHome if !locked => self.shader_work(|root| shaders::relocate(root, None).map(|_| "Os shaders voltaram para a pasta do Shinka.".into())),
            Act::Native => {
                self.prefs.native = !self.prefs.native;
                self.store_prefs();
                // Each engine has its own.
                self.mods = None;
                self.saves = None;
                self.enter();
            }
            Act::MemoryOnPlay => {
                self.prefs.keep_memory = !self.prefs.keep_memory;
                self.store_prefs();
            }
            Act::HideOnPlay => {
                self.prefs.keep_on_play = !self.prefs.keep_on_play;
                self.store_prefs();
            }
            Act::Opening => {
                self.prefs.no_opening = !self.prefs.no_opening;
                self.store_prefs();
            }
            Act::OpeningWay(way) => {
                self.prefs.opening = way;
                self.prefs.no_opening = false;
                self.store_prefs();
            }
            Act::PlayOpening if self.opens() => return Some(Effect::Opening),
            Act::Records(on) => {
                self.dialog = None;
                self.prefs.records = Some(on);
                self.store_prefs();
                self.records_changed();
                self.say(Tone::Info, if on { "Dados de diagnóstico ligados. Eles ficam só neste PC." } else { "Dados de diagnóstico desligados. O que já foi gravado continua na pasta dos dados." });
            }
            Act::Quiet => {
                self.prefs.quiet = !self.prefs.quiet;
                self.store_prefs();
            }
            Act::Ignore => {
                if self.profile == Profile::Recommended
                    && let Some(plan) = &self.plan
                {
                    let new = plan.proposals.iter().filter(|p| p.selected).map(optimizer::Proposal::id);
                    self.prefs.ignored.extend(new);
                    self.store_prefs();
                    self.replan();
                    self.say(Tone::Good, "Aviso ignorado. A sugestão continua em Otimizar.");
                }
            }
            Act::IgnoreCheck(title) => {
                self.prefs.ignored.push(check_id(&title));
                self.store_prefs();
                self.say(Tone::Good, "Aviso ignorado. Ele continua em Ver conferência.");
            }
            Act::Unignore => {
                self.prefs.ignored.clear();
                self.store_prefs();
                self.replan();
            }
            Act::Boost(i) if !locked => {
                if let (Some(b), Some(s)) = (BOOSTS.get(i), &mut self.settings) {
                    s.edit(|cfg| boost::flip(cfg, b));
                }
            }
            Act::Ray(i, value) if !locked => {
                if let (Some(r), Some(s)) = (RAYS.get(i), &mut self.settings) {
                    s.edit(|cfg| rays::set(cfg, r, &value));
                }
            }
            Act::Crowd(i, amount) if !locked => {
                if let (Some(c), Some(s)) = (CROWDS.get(i), &mut self.settings) {
                    s.edit(|cfg| crowd::set(cfg, c, &amount));
                }
            }
            Act::PickCover => return Some(Effect::PickCover),
            Act::UseCover(path) => match cover::load(&path) {
                Ok(image) => self.set_cover(image, Some(path)),
                Err(e) => self.say(Tone::Bad, format!("{e:#}")),
            },
            Act::BundledCover => self.set_cover(cover::bundled(), None),
            Act::Fold => {
                self.fold = !self.fold;
                self.menu = None;
            }
            Act::Minimize => return Some(Effect::Minimize),
            Act::Maximize => return Some(Effect::Maximize),
            Act::CloseWindow => return self.close(),
            Act::CheckUpdates => self.look_for_update(false),
            Act::AutoUpdates => {
                self.prefs.no_update_check = !self.prefs.no_update_check;
                self.store_prefs();
            }
            Act::StopUpdate => {
                if let Some(p) = &self.parcel {
                    p.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
            Act::PlayNormal => {
                self.dialog = None;
                self.prefs.native = false;
                self.store_prefs();
                return self.play();
            }
            Act::Update if !locked => {
                if self.settings.as_ref().is_some_and(Settings::dirty) {
                    self.say(Tone::Bad, "Salve ou descarte as mudanças pendentes antes de atualizar.");
                } else if let Some(root) = self.own.as_ref().map(|o| o.root.clone()) {
                    let (writable, state, waker) = (self.prefs.writable(&root), self.state.clone(), self.waker.clone());
                    let found = match &self.update {
                        Some(Update::New { version, parcel: Some(parcel), .. }) => Some((version.clone(), parcel.clone())),
                        _ => None,
                    };
                    let now = Arc::new(first::Fetching::default());
                    self.parcel = found.is_some().then(|| now.clone());
                    self.spawn("install-update", move || {
                        Done::Updated(guard::permit(&root, writable).and_then(|permit| match found {
                            Some((version, parcel)) => update::bring(&larp_launcher::updater::WinHttpClient, &root, &version, &parcel, &state, &now.cancel, &mut now.show(&waker), &permit),
                            None => update::install(&root, &permit),
                        }))
                    });
                }
            }
            Act::Web(url) => return Some(Effect::Web(url)),
            Act::Dlss => self.dialog = Some(Dialog::Dlss),
            Act::Lab(act) => return self.lab_act(act),
            Act::Neural if !locked => {
                self.dialog = None;
                if self.page == Page::Optimize {
                    self.neural = true;
                    self.replan();
                } else if let Some(row) = index("dlss_nr") {
                    self.set(row, "on");
                }
            }
            Act::BackupSaves if !locked => {
                if let Some(root) = self.root.clone() {
                    let (writable, native) = (self.writable(), self.native_in_use());
                    self.spawn("backup", move || {
                        let result = guard::permit(&root, writable).and_then(|_permit| content::back_up(&root, native));
                        Done::SavesBackup(result, content::backups(&root, native), native)
                    });
                }
            }
            Act::PickGames(folder) if !locked => return Some(Effect::PickGames(folder)),
            Act::BringGames(path) if !locked => {
                self.dialog = Some(Dialog::Confirm {
                    title: "Trazer estes jogos salvos?".into(),
                    body: format!("Eles vêm de {}. O Shinka copia os seus antes, e os que tiverem o mesmo nome são trocados. Lá nada muda.", path.display()),
                    yes: "Trazer",
                    act: Act::ConfirmGames(path),
                });
            }
            Act::ConfirmGames(path) if !locked => self.save_work(move |root, native| content::bring(root, &path, native)),
            Act::RestoreGames(path) if !locked => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.dialog = Some(Dialog::Confirm {
                    title: "Voltar a esta cópia?".into(),
                    body: format!("Os jogos salvos voltam a ser os da cópia {name}. Os de agora ganham uma cópia antes, então dá para voltar."),
                    yes: "Restaurar",
                    act: Act::ConfirmRestoreGames(path),
                });
            }
            Act::ConfirmRestoreGames(path) if !locked => self.save_work(move |root, native| content::restore(root, &path, native)),
            Act::PickMod(folder) if !locked => return Some(Effect::PickMod(folder)),
            Act::BringMod(path) if !locked => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.dialog = Some(Dialog::Confirm {
                    title: "Instalar este mod?".into(),
                    body: format!("{name}. Um mod é um programa que roda dentro do jogo, com acesso ao seu PC. O Shinka não tem como dizer se ele é seguro, então instale só o que vem de quem você confia."),
                    yes: "Instalar",
                    act: Act::ConfirmMod(path),
                });
            }
            Act::ConfirmMod(path) if !locked => self.mod_work(move |root, cfg, native| content::import(root, &path, cfg, native)),
            Act::DropMod(id) if !locked => {
                if let Some(entry) = self.mod_named(&id) {
                    self.dialog = Some(Dialog::Confirm {
                        title: "Excluir este mod?".into(),
                        body: format!("{} sai do PC e não dá para desfazer. Para só parar de usar, desligue o mod.", entry.name),
                        yes: "Excluir",
                        act: Act::ConfirmDropMod(id),
                    });
                }
            }
            Act::ConfirmDropMod(id) if !locked => {
                if let Some(entry) = self.mod_named(&id) {
                    self.mod_work(move |root, _, native| content::remove(root, &entry, native).map(|()| "Mod excluído.".into()));
                }
            }
            Act::GetVise if !locked => {
                self.dialog = Some(Dialog::Confirm {
                    title: "Baixar e instalar o VISE?".into(),
                    body: "O VISE é feito por outra pessoa e vem da página dela no GitHub (letilav0/VISE). Ele roda dentro do jogo. O Shinka confere se o arquivo chegou inteiro e guarda a versão atual para você poder voltar.".into(),
                    yes: "Baixar e instalar",
                    act: Act::ConfirmVise,
                });
            }
            Act::ConfirmVise if !locked => self.mod_work(|root, cfg, _| content::install_vise(root, cfg, &larp_launcher::updater::WinHttpClient)),
            Act::UndoVise if !locked => self.mod_work(|root, cfg, _| content::undo_vise(root, cfg)),
            Act::SwitchVise(on) if !locked => self.mod_work(move |root, _, _| content::switch_vise(root, on)),
            Act::SwitchViseMenu(on) if !locked => self.mod_work(move |root, _, _| content::switch_vise_menu(root, on)),
            Act::ToggleMod(id) if !locked => {
                if let Some(entry) = self.mod_named(&id) {
                    self.mod_work(move |root, _, native| content::toggle(root, &entry, native).map(|()| "Mod atualizado.".into()));
                }
            }
            Act::CleanLaunch if !locked => {
                if let Some(s) = &mut self.settings {
                    s.edit(|cfg| cfg.mods.clean_launch = !cfg.mods.clean_launch);
                }
            }
            Act::Report if !locked => {
                if let (Some(root), Some(pc)) = (self.root.clone(), &self.machine) {
                    let (writable, hw) = (self.writable(), pc.hw.clone());
                    self.spawn("report", move || {
                        Done::Report(guard::permit(&root, writable).and_then(|_permit| {
                            let private = report::runtime_canaries(&root, &discover::steam_roots());
                            report::build(report::ReportPlan {
                                include_save: false,
                                version: "",
                                root: &root,
                                canaries: &private.iter().map(String::as_str).collect::<Vec<_>>(),
                                hardware: Some(&hw),
                            })
                        }))
                    });
                }
            }
            Act::Quit => return Some(Effect::Quit),
            Act::Close => {
                if self.dialog.take().is_none() {
                    self.menu = None;
                }
            }
            Act::Nothing => {}
            _ => self.say(Tone::Info, "Espere a gravação atual terminar."),
        }
        None
    }

    fn set_cover(&mut self, image: Image, from: Option<PathBuf>) {
        self.cover = image;
        // The next frame paints it again.
        self.painted = 0;
        self.spare = None;
        self.prefs.cover = from;
        self.store_prefs();
        self.say(Tone::Good, "Imagem da página inicial trocada.");
    }

    fn apply(&mut self) {
        let Some(plan) = &self.plan else { return };
        let chosen: Vec<_> = plan.proposals.iter().filter(|p| p.selected).cloned().collect();
        let blocks = self.stops();
        if !blocks.is_empty() {
            self.dialog = Some(Dialog::Blocked(blocks));
            return;
        }
        let Some(s) = &mut self.settings else { return };
        if s.dirty() {
            self.say(Tone::Bad, "Salve ou descarte as mudanças pendentes antes de aplicar um perfil.");
            return;
        }
        if matches!(self.profile, Profile::Preset(_)) {
            s.leave();
        }
        for p in &chosen {
            if !s.set(p.row, &p.to) {
                s.discard();
                self.say(Tone::Bad, format!("{} não aceitou o valor proposto. Nada mudou.", ROWS[p.row].label));
                return;
            }
        }
        if let Profile::Preset(p) = self.profile {
            s.name(p);
        }
        let n = chosen.len();
        if n > 0 {
            self.save(format!("Shinka: perfil {}", self.profile.title()), Purpose::Profile(self.profile, n));
        }
    }

    /// The other installation that can lend finished work to Shinka's own folder.
    pub fn donor(&self) -> Option<PathBuf> {
        let own = &self.own.as_ref()?.root;
        let known = self.prefs.installs.iter().map(|k| &k.path);
        self.root.iter().chain(known).chain(&self.near).find(|p| !prefs::same(p, own) && install::check(p).is_ok()).cloned()
    }

    /// The game folder the user chose, or the one the other installation came from.
    pub fn game_source(&self) -> Option<PathBuf> {
        self.source.clone().or_else(|| {
            // A folder that was prepared before already knows where its game came from, also after its textures are gone.
            let own = self.own.as_ref().and_then(|o| native_setup::recorded_source(&o.root));
            own.or_else(|| native_setup::recorded_source(&self.donor()?))
        })
    }

    /// Who publishes this copy of Shinka, as "dono/projeto".
    pub fn repository(&self) -> String {
        self.own.as_ref().and_then(|o| own::repository(&o.root)).unwrap_or_else(|| update::HOME.into())
    }

    fn find_game(&mut self, places: Vec<games::Place>) {
        let own = self.own.as_ref().map_or_else(PathBuf::new, |o| o.root.clone());
        self.games = None;
        self.spawn("find-game", move || Done::Games(games::search(&own, &places)));
    }

    fn games_found(&mut self, found: Vec<Seen>) {
        self.log(&format!("Procura do jogo: {}", plural(found.len(), "pasta", "pastas")));
        let best = found.first().cloned();
        self.games = Some(found);
        if let Some(f) = &self.first {
            // What the person chose, or what is already right, is not replaced.
            if self.source.is_none() && !matches!(f.game, Some(Ok(_)))
                && let Some(best) = best
            {
                self.source = Some(best.path);
                self.first_game();
            }
        } else if self.lost.is_some() {
            match best {
                Some(Seen { path, problem: None }) if self.in_own_folder() => {
                    self.say(Tone::Good, format!("Encontrei o jogo em {}. Ajustando a pasta do Shinka.", path.display()));
                    self.source = Some(path);
                    self.prepare_now();
                }
                Some(Seen { path, problem: None }) => self.say(Tone::Info, format!("O jogo está em {}, mas esta instalação não é a do Shinka. Prepare a pasta do Shinka na página Instalação.", path.display())),
                Some(Seen { problem: Some(e), .. }) => self.say(Tone::Bad, e),
                None => self.say(Tone::Bad, format!("Não encontrei o {}. Ligue o disco onde o jogo está ou escolha a pasta.", games::EXE)),
            }
        }
    }

    /// Whether the open installation is the prepared folder of this copy of Shinka.
    fn in_own_folder(&self) -> bool {
        self.own.as_ref().is_some_and(|o| o.prepared && self.root.as_deref().is_some_and(|r| prefs::same(r, &o.root)))
    }

    /// Whether the package has another engine than the one the game was prepared with.
    /// Whether the chosen engine can open the game from this folder.
    pub fn ready(&self) -> Option<install::Ready> {
        let native = self.prefs.native && self.root.as_deref().is_some_and(crate::core::native::available);
        self.install.as_ref().map(|i| i.ready_for(native))
    }

    pub fn outdated(&self) -> bool {
        self.in_own_folder() && self.own.as_ref().is_some_and(|o| o.outdated)
    }

    fn prepare_now(&mut self) {
        let (Some(own), Some(source)) = (self.own.clone(), self.game_source()) else { return };
        if self.game {
            self.say(Tone::Info, "Feche o jogo antes de preparar a pasta do Shinka.");
            return;
        }
        // A new engine changes only the program: nothing is copied from anywhere else.
        let from = if own.prepared { None } else { self.donor() };
        let first = self.first.as_ref();
        // The first steps ask everything themselves. Only finished textures are reused without a question.
        let bring = if first.is_some() { Bring { textures: true, settings: false, saves: false } } else { self.bring };
        let graphics = first.and_then(|f| Some((f.preset, Box::new(self.machine.clone()?))));
        let job = Job { source, from, bring, graphics, saves: first.and_then(|f| f.saves.as_ref()).map(|s| s.path.clone()), shaders: first.map(|f| f.plan(self.prefs.native)) };
        let (cancel, step) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Step::default())));
        let speed = Arc::new(Mutex::new(Speed::default()));
        watch_disk(&speed, own.root.clone(), self.waker.clone());
        self.preparing = Some(Preparing { cancel: cancel.clone(), step: step.clone(), speed });
        self.prepare_error = None;
        self.log(&format!("Preparando {} a partir de {}", own.root.display(), job.source.display()));
        let waker = self.waker.clone();
        self.spawn("prepare", move || {
            let mut last = Instant::now();
            let mut show = |now: Step| {
                let changed = step.lock().is_ok_and(|mut s| {
                    let changed = s.title != now.title;
                    *s = now;
                    changed
                });
                if changed || last.elapsed() > Duration::from_millis(150) {
                    last = Instant::now();
                    waker();
                }
            };
            Done::Prepared(
                guard::permit(&own.root, true)
                    .and_then(|_permit| own::prepare(&own.root, &job, &ProcessRunner, &cancel, &mut show)),
            )
        });
    }

    /// A preparation that only exists in a picture.
    pub fn show_preparing(&mut self, title: &str, detail: &str, done: u64, total: u64) {
        const GB: u64 = 1 << 30;
        let step = Step { title: title.into(), detail: detail.into(), done, total, moved: 24 * GB, whole: 65 * GB };
        let (mut speed, mut io) = (Speed::default(), crate::core::speed::Io::default());
        for i in 0..50u64 {
            speed.add(io, 0.5, Some(241 * GB));
            io.read += (180 + 60 * (i % 7)) << 20;
            io.written += (520 + 45 * (i % 5)) << 20;
        }
        self.preparing = Some(Preparing { cancel: Arc::default(), step: Arc::new(Mutex::new(step)), speed: Arc::new(Mutex::new(speed)) });
    }

    fn prepared(&mut self, result: Result<()>) {
        self.preparing = None;
        self.own = self.own.take().and_then(|o| own::examine(&o.root));
        match result {
            Ok(()) => {
                if let Some(own) = self.own.clone() {
                    let stay = self.first.take().map(|f| f.stay);
                    self.autoplay = stay == Some(false);
                    self.open_install(own.root);
                    if stay == Some(true) {
                        self.go(Page::Settings(Section::Graphics));
                        self.say(Tone::Good, "Pasta do Shinka pronta. Ajuste o que quiser e inicie o jogo quando preferir.");
                    } else {
                        self.say(Tone::Good, "Pasta do Shinka pronta. O jogo agora abre por ela.");
                    }
                }
            }
            Err(e) if e.chain().any(|c| c.is::<SetupCancelled>()) => {
                self.say(Tone::Info, "Preparação parada. O que ficou pronto foi guardado.");
            }
            Err(e) => {
                self.log(&format!("A preparação falhou: {e:#}"));
                self.prepare_error = Some(own::reason(&e));
            }
        }
    }

    fn play(&mut self) -> Option<Effect> {
        self.start_match(false)
    }

    /// `sure`: the user already saw what the last check found.
    fn start_match(&mut self, sure: bool) -> Option<Effect> {
        if self.busy("shaders") {
            self.say(Tone::Info, "Espere o trabalho nos shaders terminar.");
            return None;
        }
        if self.shaders.as_ref().is_some_and(|s| s.lost) {
            self.go(Page::Shaders);
            self.say(Tone::Bad, "A pasta para onde os shaders foram não está acessível. Ligue o disco antes de jogar.");
            return None;
        }
        if let Some(dir) = &self.lost {
            let text = format!("Não encontrei o {} em {}. Se o jogo está em um disco externo, ligue o disco. Se mudou de lugar, clique em Procurar o jogo.", games::EXE, dir.display());
            self.go(Page::Home);
            self.say(Tone::Bad, text);
            return None;
        }
        if self.outdated() {
            self.go(Page::Install);
            self.say(Tone::Info, "O motor do Shinka mudou. Prepare a pasta uma vez antes de jogar.");
            return None;
        }
        let blocks = self.blocks();
        if blocks == [Block::Protected] {
            self.dialog = Some(Dialog::Confirm {
                title: "Desativar a proteção para iniciar?".into(),
                body: "Iniciar o jogo grava registros e travas nesta instalação e pode atualizar o arquivo de configurações. Enquanto ela estiver protegida, o Shinka só lê. Depois de desativar, clique em Iniciar de novo.".into(),
                yes: "Desativar proteção",
                act: Act::AllowWrites,
            });
            return None;
        }
        if !blocks.is_empty() {
            self.dialog = Some(Dialog::Blocked(blocks));
            return None;
        }
        if self.settings.as_ref().is_some_and(Settings::dirty) {
            self.say(Tone::Bad, "Salve ou descarte as mudanças antes de iniciar.");
            return None;
        }
        let state = self.install.as_ref().map(|i| (self.ready() == Some(install::Ready::Yes), i.state_text()));
        match state {
            Some((true, _)) if !self.game => {}
            Some((false, why)) => {
                self.say(Tone::Bad, why);
                return None;
            }
            _ => return None,
        }
        if !sure && !self.gate(LabAct::PlayAnyway) {
            return None;
        }
        let hw = self.machine.as_ref().and_then(|m| serde_json::to_string(&m.hw).ok())?;
        Some(Effect::Launch(self.root.clone()?, hw))
    }

    pub fn launch(&mut self, root: &Path, hardware: &str) {
        match play::start(&self.state, root, hardware) {
            Ok(mut child) => {
                self.game = true;
                let native = self.prefs.native && crate::core::native::available(root);
                self.start = Some(launching::Watch::begin(&self.state, root, native, self.waker.clone()));
                self.match_began();
                self.say(Tone::Info, "Iniciando o jogo…");
                if !self.prefs.keep_memory {
                    // Beside the game, not before it: it opens without waiting.
                    let root = root.to_owned();
                    self.spawn("memory", move || Done::HandedBack(memory::hand_back(Some(&root))));
                }
                self.spawn("game", move || {
                    Done::Game(child.wait().map(|s| s.code().unwrap_or(-1)).map_err(|e| e.to_string()))
                });
            }
            Err(e) => self.fail("O jogo não foi iniciado", &e),
        }
    }

    /// Where the start is now. Idle once nothing is starting.
    pub fn phase(&self) -> Phase {
        self.start.as_ref().map_or(Phase::Idle, |s| s.phase())
    }

    /// The window's close button.
    pub fn close(&mut self) -> Option<Effect> {
        if self.preparing.is_some() {
            if self.first.is_none() {
                self.go(Page::Install);
            }
            self.say(Tone::Info, "A preparação está em andamento. Pare-a antes de sair.");
            return None;
        }
        if self.writing() {
            self.say(Tone::Info, "Espere a gravação atual terminar.");
            return None;
        }
        self.commit_typing();
        if self.settings.as_ref().is_some_and(Settings::dirty) {
            self.dialog = Some(Dialog::Confirm {
                title: "Sair sem salvar?".into(),
                body: "As mudanças que você fez nas configurações serão perdidas.".into(),
                yes: "Sair sem salvar",
                act: Act::Quit,
            });
            return None;
        }
        Some(Effect::Quit)
    }

    /// Windows' own preference counts as well as Shinka's.
    pub fn system_motion(&mut self, reduce: bool) {
        self.os_reduce = reduce;
        self.motion.reduce = reduce || self.prefs.reduce_motion;
    }
    pub fn release(&mut self) {
        self.drag = None;
        self.pointer.down = None;
    }
    pub fn pointer_inside(&self) -> bool {
        self.mouse.is_some()
    }

    pub fn value(&self, row: usize) -> String {
        self.settings.as_ref().map_or_else(|| ROWS[row].default().into(), |s| s.value(row))
    }

    fn set(&mut self, row: usize, value: &str) -> bool {
        self.inspected = Some(row);
        if ROWS[row].control == Control::Preset
            && value != self.value(row)
            && let Some(preset) = Preset::from_id(value)
            && let Some(s) = &mut self.settings
        {
            s.choose(preset);
            if preset == Preset::HighEnd {
                self.tip();
            }
            return true;
        }
        if ROWS[row].control == Control::Preset && value == presets::CUSTOM && value != self.value(row) {
            let Some(personal) = self.personal() else { return false };
            if let Some(s) = &mut self.settings {
                s.choose_personal(&personal);
            }
            return true;
        }
        self.settings.as_mut().is_some_and(|s| s.set(row, value))
    }

    fn reset_scroll(&mut self) {
        self.scroll = 0.0;
        self.scroll_to = 0.0;
    }

    fn commit_typing(&mut self) {
        if let Some(Typing::Number(row, text)) = self.typing.take()
            && !text.is_empty()
            && !self.set(row, &text)
        {
            self.say(Tone::Bad, format!("{}: use um número de {}.", ROWS[row].label, ROWS[row].limits()));
        }
    }

    fn top(&self) -> u8 {
        self.targets.iter().map(|t| t.layer).max().unwrap_or(0)
    }

    fn hit(&self, x: f32, y: f32) -> Option<&Target> {
        let top = self.top();
        self.targets
            .iter()
            .rev()
            .find(|t| t.layer == top && t.rect.contains(x, y) && t.clip.contains(x, y))
    }

    pub fn cursor(&self) -> Cursor {
        let Some(t) = self.mouse.and_then(|(x, y)| self.hit(x, y)) else { return Cursor::Arrow };
        match (&t.act, t.text) {
            (_, true) => Cursor::Text,
            (Act::Nothing | Act::Close | Act::Inspect(_) | Act::Minimize | Act::Maximize | Act::CloseWindow, _) => Cursor::Arrow,
            _ => Cursor::Hand,
        }
    }

    pub fn input(&mut self, input: Input) -> Option<Effect> {
        match input {
            // There is nothing to search yet.
            Input::Search if self.first.is_some() => {}
            Input::Move(x, y) => {
                self.mouse = Some((x, y));
                if let Some((row, target)) = self.drag.clone() {
                    self.slide(row, &target, x);
                }
                self.pointer.hover = self.hit(x, y).map(|t| t.act.clone());
            }
            Input::Leave => {
                self.mouse = None;
                self.pointer.hover = None;
            }
            Input::Down(x, y) => {
                self.mouse = Some((x, y));
                self.pointer.ring = false;
                let hit = self.hit(x, y).cloned();
                if self.typing.is_some() && hit.as_ref().is_none_or(|t| !t.text) {
                    match self.typing {
                        Some(Typing::Number(..)) => self.commit_typing(),
                        _ => self.typing = None,
                    }
                }
                self.pointer.focus = hit.as_ref().filter(|t| t.focus).map(|t| t.act.clone());
                self.pointer.nth = hit.as_ref().map_or(0, |t| self.nth(t));
                self.pointer.down = hit.as_ref().map(|t| t.act.clone());
                if let Some(t) = hit
                    && let Act::Slide(row) = t.act
                    && !self.writing()
                {
                    self.inspected = Some(row);
                    self.slide(row, &t, x);
                    self.drag = Some((row, t));
                }
            }
            Input::Up(x, y) => {
                let down = self.pointer.down.take();
                if self.drag.take().is_some() {
                    return None;
                }
                let hit = self.hit(x, y).map(|t| t.act.clone());
                if let Some(act) = hit
                    && Some(&act) == down.as_ref()
                {
                    return self.act(act);
                }
            }
            Input::Wheel(ticks) => {
                if self.menu.is_some() {
                    self.menu_scroll = (self.menu_scroll - ticks * 72.0).max(0.0);
                } else if self.dialog.is_none() {
                    self.scroll_by(-ticks * 108.0);
                }
            }
            Input::Search => return self.act(Act::Search),
            Input::Char(c) => match &mut self.typing {
                Some(Typing::Search) => {
                    if self.query.chars().count() < 60 {
                        self.query.push(c);
                        self.reset_scroll();
                    }
                }
                Some(Typing::Number(_, text)) => {
                    if c.is_ascii_digit() && text.len() < 6 {
                        text.push(c);
                    }
                }
                None if c == '/' && self.dialog.is_none() => return self.act(Act::Search),
                None => {}
            },
            Input::Key(key) => return self.key(key),
        }
        None
    }

    fn slide(&mut self, row: usize, target: &Target, x: f32) {
        let Control::Slider { min, max, step, .. } = ROWS[row].control else { return };
        let pad = pages::SLIDER_PAD * self.layout.scale;
        let f = ((x - target.rect.x - pad) / (target.rect.w - 2.0 * pad).max(1.0)).clamp(0.0, 1.0);
        let v = min + ((max - min) as f32 * f / step as f32).round() as i64 * step;
        self.set_slider(row, v.clamp(min, max));
    }

    fn set_slider(&mut self, row: usize, value: i64) {
        // Below 60 the field-of-view slider means "the game's own value", stored as 0.
        let value = if ROWS[row].key() == "first_person_fov" && value < 60 { 0 } else { value };
        self.set(row, &value.to_string());
    }

    fn step(&mut self, dir: i64) -> bool {
        let Some(focus) = self.pointer.focus.clone() else { return false };
        match focus {
            Act::Slide(row) if !self.writing() => {
                if let Control::Slider { min, max, step, .. } = ROWS[row].control {
                    let now = self.value(row).parse::<i64>().unwrap_or(min).clamp(min, max);
                    let big = if max - min >= 200 { 5 } else { 1 };
                    self.set_slider(row, (now + dir * step * big).clamp(min, max));
                }
                true
            }
            Act::Menu(row) if !self.writing() && ROWS[row].control != Control::Preset => {
                let options = self.options(row);
                let now = self.value(row);
                let at = options.iter().position(|o| o.0 == now).unwrap_or(0) as i64;
                let next = (at + dir).clamp(0, options.len() as i64 - 1) as usize;
                if let Some((value, _)) = options.get(next).cloned() {
                    self.set(row, &value);
                }
                true
            }
            _ => false,
        }
    }

    /// Value and label of every option of a list.
    pub fn options(&self, row: usize) -> Vec<(String, String)> {
        let r = &ROWS[row];
        if r.control == Control::Monitor {
            let mut out = vec![("primary".to_owned(), "Principal".to_owned())];
            if let Some(m) = &self.machine {
                out.extend(m.hw.monitors.iter().map(|m| {
                    (m.index.to_string(), format!("{}: {} × {} a {} Hz", m.index, m.width, m.height, m.refresh))
                }));
            }
            let now = self.value(row);
            if !out.iter().any(|(v, _)| *v == now) {
                out.push((now.clone(), r.show(&now)));
            }
            return out;
        }
        let own = r.control == Control::Preset && (self.value(row) == presets::CUSTOM || self.personal().is_some());
        let own = own.then(|| presets::CUSTOM.to_owned());
        let named = |v: String| {
            let wait = if self.waits_for_nvidia(row, &v) { " (falta baixar)" } else { "" };
            let name = r.show(&v) + wait;
            (v, name)
        };
        own.into_iter().chain(r.choices()).map(named).collect()
    }

    fn key(&mut self, key: Key) -> Option<Effect> {
        self.pointer.ring = true;
        match key {
            Key::Tab | Key::BackTab => {
                if matches!(self.typing, Some(Typing::Number(..))) {
                    self.commit_typing();
                }
                self.typing = None;
                self.focus(if key == Key::Tab { 1 } else { -1 });
            }
            Key::Escape => {
                if self.dialog.is_some() || self.menu.is_some() {
                    return self.act(Act::Close);
                }
                if matches!(self.typing, Some(Typing::Number(..))) {
                    self.typing = None;
                } else if !self.query.is_empty() || self.typing.is_some() {
                    return self.act(Act::ClearSearch);
                } else if self.page != Page::Home {
                    self.go(Page::Home);
                }
            }
            Key::Backspace => match &mut self.typing {
                Some(Typing::Search) => {
                    self.query.pop();
                    self.reset_scroll();
                }
                Some(Typing::Number(_, text)) => {
                    text.pop();
                }
                None => {}
            },
            Key::Space if self.typing == Some(Typing::Search) => return self.input(Input::Char(' ')),
            Key::Enter | Key::Space => {
                if matches!(self.typing, Some(Typing::Number(..))) {
                    self.commit_typing();
                } else if self.typing == Some(Typing::Search) {
                    self.typing = None;
                    self.focus_first_result();
                } else if let Some(act) = self.pointer.focus.clone()
                    && self.targets.iter().any(|t| t.act == act && t.layer == self.top())
                {
                    return self.act(act);
                }
            }
            Key::Left if self.typing.is_none() => {
                if !self.step(-1) {
                    self.focus(-1);
                }
            }
            Key::Right if self.typing.is_none() => {
                if !self.step(1) {
                    self.focus(1);
                }
            }
            Key::Up if self.typing.is_none() => self.focus(-1),
            Key::Down => {
                if self.typing == Some(Typing::Search) {
                    self.typing = None;
                    self.focus_first_result();
                } else {
                    self.focus(1);
                }
            }
            Key::PageUp => self.scroll_by(-self.layout.view.h / self.layout.scale.max(0.1) * 0.85),
            Key::PageDown => self.scroll_by(self.layout.view.h / self.layout.scale.max(0.1) * 0.85),
            Key::Home if self.typing.is_none() => self.scroll_by(-1e6),
            Key::End if self.typing.is_none() => self.scroll_by(1e6),
            _ => {}
        }
        None
    }

    fn focus_first_result(&mut self) {
        let first = self.targets.iter().find(|t| {
            t.focus && t.clip == self.layout.view && !matches!(t.act, Act::Inspect(_))
        });
        if let Some(t) = first.cloned() {
            self.pointer.focus = Some(t.act.clone());
            self.pointer.nth = self.nth(&t);
            self.reveal(&t);
        }
    }

    /// How many controls before `t` do the same thing.
    fn nth(&self, t: &Target) -> usize {
        self.targets.iter().filter(|o| o.act == t.act).position(|o| o.rect == t.rect).unwrap_or(0)
    }

    fn focus(&mut self, dir: i32) {
        let top = self.top();
        let stops: Vec<&Target> = self.targets.iter().filter(|t| t.layer == top && t.focus).collect();
        if stops.is_empty() {
            return;
        }
        let n = stops.len() as i32;
        let at = self
            .pointer
            .focus
            .as_ref()
            .and_then(|f| {
                let same = |t: &&&Target| t.act == *f;
                stops.iter().position(|t| t.act == *f && self.nth(t) == self.pointer.nth).or_else(|| stops.iter().position(|t| same(&t)))
            })
            .map_or(if dir > 0 { 0 } else { n - 1 }, |i| (i as i32 + dir).rem_euclid(n));
        let target = stops[at as usize].clone();
        if let Some(row) = row_of(&target.act) {
            self.inspected = Some(row);
        }
        self.pointer.nth = self.nth(&target);
        self.pointer.focus = Some(target.act.clone());
        self.reveal(&target);
    }

    fn reveal(&mut self, t: &Target) {
        let (view, s) = (self.layout.view, self.layout.scale.max(0.1));
        if t.layer != 0 || t.clip != view {
            return;
        }
        // `scroll` may still be moving: measure from where the target will be.
        let y = t.rect.y - (self.scroll_to - self.scroll) * s;
        let margin = 48.0 * s;
        if y < view.y + margin {
            self.scroll_by((y - view.y - margin) / s);
        } else if y + t.rect.h > view.bottom() - margin {
            self.scroll_by((y + t.rect.h - view.bottom() + margin) / s);
        }
    }

    /// How far the page scrolls. Less than a unit is only rounding.
    fn furthest(&self) -> f32 {
        let left = self.layout.content - self.layout.view.h / self.layout.scale.max(0.1);
        if left < 1.0 { 0.0 } else { left }
    }
    fn scroll_by(&mut self, delta: f32) {
        let max = self.furthest();
        self.scroll_to = (self.scroll_to + delta).clamp(0.0, max);
    }

    fn paint(&mut self, scene: backdrop::Scene) {
        self.painted += 1;
        self.backdrop = backdrop::compose(&self.land, &self.cover, &scene);
        self.backdrop_rev = self.painted;
        self.scene = scene;
    }

    /// Paints ahead the background that the next change of page will need. For quiet moments.
    pub fn prepare_other(&mut self) -> Option<(&Image, u64)> {
        let s = self.layout.scale;
        if self.spare.is_some() || self.stretched || self.painted == 0 || s <= 0.0 {
            return None;
        }
        let (page, scroll, query) = (self.page, self.scroll, std::mem::take(&mut self.query));
        self.page = if self.scene.stage.is_some() { Page::Style } else { Page::Home };
        self.scroll = 0.0;
        let scene = home::scene(self, self.land.width as f32 / s, self.land.height as f32 / s, s);
        (self.page, self.scroll, self.query) = (page, scroll, query);
        self.painted += 1;
        self.spare = Some((scene, backdrop::compose(&self.land, &self.cover, &scene), self.painted));
        self.spare.as_ref().map(|(_, image, rev)| (image, *rev))
    }

    /// Whether the window starts with its opening.
    pub fn opens(&self) -> bool {
        !self.prefs.no_opening && !self.motion.reduce
    }

    /// Draws one frame. Returns whether an animation still needs another one.
    pub fn frame(&mut self, spec: OutputSpec, dpi: f32) -> bool {
        skin::wear(&self.prefs.look);
        let (w, h) = (spec.width as f32, spec.height as f32);
        // The size is the person's choice and the display's, never the window's: a larger window
        // shows more instead of magnifying. It only gives way where a page would no longer fit.
        let most = (w / (1000.0 * dpi)).min(h / (660.0 * dpi)).max(0.8);
        let fit = self.prefs.look.size.factor().min(most);
        // Steps of 1/20 keep the glyph atlas stable while the window is being resized.
        let scale = (fit * dpi * 20.0).round() / 20.0;

        let now = Instant::now();
        // After a rest the time since the last frame says nothing: start gently instead of jumping.
        let longest = if self.motion.moving { 0.05 } else { 1.0 / 120.0 };
        self.motion.dt = (now - self.last).as_secs_f32().min(longest) * self.prefs.look.pace.factor();
        self.last = now;
        self.motion.moving = false;
        if let Some(text) = &mut self.text {
            text.set_scale(scale);
        }

        let diff = self.scroll_to - self.scroll;
        if self.motion.reduce || diff.abs() < 0.5 {
            self.scroll = self.scroll_to;
        } else {
            self.scroll += diff * (1.0 - (-self.motion.dt * 20.0).exp());
            self.motion.moving = true;
        }
        let sized = (self.land.width, self.land.height) == (spec.width, spec.height) && (self.resizing || !self.stretched);
        if !sized {
            self.stretched = self.resizing && self.land.width > 1;
            self.land = if self.stretched {
                backdrop::stretch(&self.land, spec.width, spec.height)
            } else {
                backdrop::landscape(spec.width, spec.height, &self.prefs.look)
            };
        }
        let scene = home::scene(self, w / scale, h / scale, scale);
        if !sized || self.backdrop.width != self.land.width || self.backdrop.height != self.land.height || self.painted == 0 {
            self.spare = None;
            self.paint(scene);
        } else if scene != self.scene {
            // Keeps what was on screen: pages with and without the picture take turns.
            let ready = self.spare.take().filter(|(s, ..)| *s == scene);
            let old = (self.scene, std::mem::replace(&mut self.backdrop, Image::new(1, 1)), self.backdrop_rev);
            match ready {
                Some((_, image, rev)) => (self.scene, self.backdrop, self.backdrop_rev) = (scene, image, rev),
                None => self.paint(scene),
            }
            // A picture that is moving with the page is not worth keeping.
            if old.0.stage.is_some() != scene.stage.is_some() {
                self.spare = Some(old);
            }
        }
        if self.menu.is_some() && self.menu != self.closing.menu {
            self.closing.menu = self.menu;
            self.motion.start(shell::MENU, 0.0);
        }
        if self.dialog.is_some() && self.dialog != self.closing.dialog {
            self.closing.dialog.clone_from(&self.dialog);
        }
        self.pointer.at = self.mouse;
        for attempt in 0..2 {
            self.revision += 1;
            let mut packet = std::mem::take(&mut self.packet);
            // Taken, not replaced: a new one would read both fonts again.
            let mut text = self.text.take().unwrap_or_default();
            let mut targets = std::mem::take(&mut self.targets);
            let mut motion = std::mem::take(&mut self.motion);
            let pointer = self.pointer.clone();
            packet.reset(spec, self.revision);
            let _ = packet.begin_slot(SLOT_MIDDLE);
            let mut canvas = Canvas::new(&mut packet, &mut text, &mut targets, &mut motion, &pointer, scale);
            let fade = canvas.motion.to(PAGE_FADE, 1.0);
            let layout = shell::draw(self, &mut canvas, fade);
            let overflow = canvas.overflow;
            packet.finish();
            packet.require_atlas(text.atlas());
            let full = text.overflowed();
            (self.packet, self.text, self.targets, self.motion) = (packet, Some(text), targets, motion);
            self.layout = layout;
            if self.toast.as_ref().is_some_and(|t| t.leaving) && self.motion.value(shell::TOAST) == 0.0 {
                self.toast = None;
            }
            if overflow {
                self.log("Quadro acima do limite de desenho");
            }
            if !full || attempt == 1 {
                break;
            }
            // Too many glyph sizes: rebuild the atlas with only what this frame needs.
            if let Some(text) = &mut self.text {
                text.start_generation();
            }
        }
        let max = self.furthest();
        if self.scroll_to > max {
            self.scroll_to = max;
            self.scroll = self.scroll.min(max);
            self.motion.moving = true;
        }
        self.menu_scroll = self.menu_scroll.min(self.layout.menu_max);
        self.pointer.hover = self.mouse.and_then(|(x, y)| self.hit(x, y)).map(|t| t.act.clone());
        self.motion.moving
    }

    /// Controls in the window's own top strip, in pixels. The rest of the strip moves the window.
    pub fn strip(&self) -> (f32, Vec<(Rect, bool)>) {
        let high = 86.0 * self.layout.scale;
        let hits = self.targets.iter().filter(|t| t.rect.y < high && !matches!(t.act, Act::Close | Act::Nothing));
        (high, hits.map(|t| (t.rect, t.act == Act::Maximize)).collect())
    }

    pub fn packet(&self) -> &FramePacket {
        &self.packet
    }
    pub fn text(&self) -> &TextSystem {
        self.text.as_ref().expect("only missing inside `frame`")
    }
    #[cfg(test)]
    pub fn targets(&self) -> &[Target] {
        &self.targets
    }

    pub fn software(&self) -> Image {
        larp_ui::raster::render(
            &self.packet,
            &self.backdrop,
            self.text().atlas().pixels(),
            larp_ui::text::ATLAS_SIZE,
            Default::default(),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    Hand,
    Text,
}

pub fn row_of(act: &Act) -> Option<usize> {
    match act {
        Act::Inspect(r) | Act::Toggle(r) | Act::Pick(r, _) | Act::Menu(r) | Act::Slide(r) | Act::Edit(r) | Act::Reset(r) => Some(*r),
        _ => None,
    }
}

/// How a dismissed warning of the check is remembered.
pub fn check_id(title: &str) -> String {
    format!("conferencia={title}")
}

pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The part of the project's diagnosis that writes nothing.
fn read_only_checks(root: &Path) -> Result<HealthReport> {
    use larp_launcher::{native_preflight::*, native_setup};
    let source = native_setup::recorded_source(root);
    let request = NativeProbeRequest {
        source_dir: source.as_deref().unwrap_or(root),
        install_dir: root,
        adapter_luid: None,
    };
    let checks = run_native_preflight(&SystemCapabilityProbe, &request, &NativePreflightPolicy::default())?;
    let mut report = HealthReport { checks: Vec::new(), system_log: String::new() };
    report.append_native_preflight(&checks);
    Ok(report)
}

/// Rows a settings page or a search shows.
pub fn listed(app: &App) -> Vec<usize> {
    if !app.query.trim().is_empty() {
        return catalog::search(&app.query);
    }
    match app.page {
        Page::Settings(section) => (0..ROWS.len())
            .filter(|&i| !ROWS[i].inert() && ROWS[i].section == section && (section != Section::Graphics || ROWS[i].topic == app.topic))
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
