//! The first start: where the game is (found by itself when it can be), saved games of another port, the graphics. "Jogar" does the rest.
//! Only a package that was never prepared shows it.
use super::{lab::LabDone, *};
use crate::core::{
    components::{self, FileState},
    ports::{self, Found},
    preflight, reuse,
    drivers::NVIDIA,
    nvidia,
    setup::{self, Get},
};
use std::sync::atomic::AtomicU64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Game,
    Saves,
    /// The room it takes, the engine and the shaders.
    Setup,
    Graphics,
    /// Checking, downloading what is missing, preparing.
    Making,
}

impl Stage {
    pub const ALL: [(Self, &'static str); 4] = [(Self::Game, "Seu jogo"), (Self::Saves, "Jogos salvos"), (Self::Setup, "Instalação"), (Self::Graphics, "Gráficos")];
}

#[derive(Clone, Debug, PartialEq)]
pub enum FirstAct {
    To(Stage),
    PickSaves,
    /// Looks for saved games in the disks of this PC. Never done without this answer.
    FindSaves,
    UseSaves(PathBuf),
    Saves(Option<Found>),
    /// Starts with the native engine, or with the normal one.
    Native(bool),
    PickPlace,
    /// Where the shaders go. None: Shinka's own folder.
    Place(Option<PathBuf>),
    /// Uses the shaders found in this PC, or makes all of them again.
    Reuse(bool),
    Preset(Preset),
    /// Prepares and starts the game.
    Play,
    /// Prepares and opens the settings, without starting the game.
    Settings,
    /// What happens when the preparation ends, changed while it runs.
    Stay(bool),
    /// Checks and prepares once more, with the same answers.
    Again,
    /// Leaves one thing out of the download, or puts it back.
    Pick(usize),
    /// Downloads everything that has a safe address, one after the other.
    Fetch,
    StopFetch,
    Anyway,
    /// Leaves for the complete launcher.
    Skip,
}

/// What the chosen folder says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub need: u64,
    pub free: Option<u64>,
}

/// Something of this PC or of the package that should be solved before playing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub name: String,
    pub detail: String,
    /// The component, when it is one.
    pub id: Option<String>,
    pub page: Option<String>,
    /// The preparation cannot work without it.
    pub needed: bool,
    /// How Shinka solves it by itself.
    pub get: Option<Get>,
    /// There is one already, and this is a newer one.
    pub old: bool,
    /// The person prefers not to install it now.
    pub skip: bool,
}

impl Trouble {
    /// Whether it goes in the next download.
    pub fn chosen(&self) -> bool {
        self.get.is_some() && !self.skip
    }
}

fn offer(id: &str) -> Option<Get> {
    crate::core::fetch::offer(id).map(|o| Get::Component(o.id))
}

pub struct First {
    pub stage: Stage,
    /// None while the folder is being read.
    pub game: Option<Result<Game, String>>,
    /// None until the person asks for a search, and while it runs.
    pub found: Option<Vec<Found>>,
    pub saves: Option<Found>,
    pub saves_error: Option<String>,
    /// Where the shaders go and the free space there, when it is not Shinka's folder.
    pub place: Option<(PathBuf, Option<u64>)>,
    pub place_error: Option<String>,
    /// Shaders that serve, in this PC. None until the search ends.
    pub shaders: Option<Vec<reuse::Found>>,
    pub reuse: bool,
    /// Ends in the settings instead of in the game.
    pub stay: bool,
    pub preset: Preset,
    picked: bool,
    /// What is optional was offered and answered: it is not asked twice.
    asked: bool,
    pub troubles: Vec<Trouble>,
    pub fetch: Arc<Fetching>,
}

impl First {
    /// The shaders worth offering: for the chosen engine, or at least for the other one.
    pub fn offered(&self, native: bool) -> Option<&reuse::Found> {
        let found = self.shaders.as_deref()?;
        reuse::best(found, native).or_else(|| reuse::best(found, !native))
    }

    pub(super) fn plan(&self, native: bool) -> crate::core::shaders::Plan {
        let from = self.offered(native).filter(|f| self.reuse && !f.here).map(|f| f.path.clone());
        crate::core::shaders::Plan { place: self.place.as_ref().map(|p| p.0.clone()), from, fresh: !self.reuse }
    }
}

/// A download in progress. The worker writes, the page reads.
#[derive(Default)]
pub struct Fetching {
    pub name: Mutex<String>,
    pub got: AtomicU64,
    pub total: AtomicU64,
    /// Bytes per second.
    pub rate: AtomicU64,
    pub cancel: AtomicBool,
}

impl Fetching {
    pub fn begin(&self, name: &str, i: usize, of: usize) {
        if let Ok(mut s) = self.name.lock() {
            *s = if of > 1 { format!("{name}  ({i} de {of})") } else { name.into() };
        }
        self.got.store(0, Ordering::Relaxed);
        self.total.store(0, Ordering::Relaxed);
        self.rate.store(0, Ordering::Relaxed);
    }
    pub fn show(&self, waker: &Waker) -> impl FnMut(u64, u64) {
        let mut last = Instant::now();
        let mut mark = (Instant::now(), 0);
        move |got, total| {
            let passed = mark.0.elapsed();
            if passed > Duration::from_millis(500) {
                let rate = got.saturating_sub(mark.1) as f64 / passed.as_secs_f64();
                self.rate.store(rate as u64, Ordering::Relaxed);
                mark = (Instant::now(), got);
            }
            self.got.store(got, Ordering::Relaxed);
            self.total.store(total, Ordering::Relaxed);
            if last.elapsed() > Duration::from_millis(100) {
                last = Instant::now();
                waker();
            }
        }
    }
}

pub(super) enum FirstDone {
    Game(PathBuf, Result<Game, String>),
    Found(Vec<Found>),
    Saves(Result<Found>),
    Place(PathBuf, Result<Option<u64>>),
    Shaders(Vec<reuse::Found>),
    Checked(Vec<Trouble>),
    Fetched(Result<usize>),
}

fn read_game(dir: &Path, own: &Path) -> Result<Game, String> {
    let title = larp_launcher::native_setup::inspect_source(dir)
        .map_err(|e| games::why(&e))?;
    Ok(Game { need: own::space_needed(own, title.texture_bytes), free: own::free_space(own) })
}

/// Reads the package and the PC. Changes nothing.
fn troubles(root: &Path, missing: &[String], pc: &Machine, waker: &Waker) -> Vec<Trouble> {
    let mut out = Vec::new();
    let seen = components::look(root, &components::signature);
    let mut known: Vec<&str> = Vec::new();
    for (c, s) in components::CATALOG.components.iter().zip(&seen) {
        known.extend(c.files.iter().map(|w| w.path.as_str()));
        let (detail, needed) = match s.state() {
            FileState::Intact => continue,
            FileState::Absent if c.id == nvidia::ID && pc.rtx() => ("", false),
            FileState::Absent if c.id == "fsr" || (c.id == "xess" && pc.hw.vendor_name() == "intel") => ("Está faltando. Ele vem no pacote do Shinka: extraia o ZIP de novo.", false),
            FileState::Absent if c.optional => continue,
            // A newer one from Microsoft is as good.
            FileState::Other if c.id == "vcruntime" => continue,
            FileState::Absent => ("Está faltando.", true),
            FileState::Altered(_) => ("O arquivo está danificado ou não é o do fabricante.", true),
            FileState::Other => ("A versão é outra. Dá para jogar, mas esta não foi testada com o Shinka.", false),
        };
        let name = if c.id == nvidia::ID { "DLSS completo, com Frame Generation".into() } else { format!("{} {}", c.name, c.version) };
        out.push(Trouble { name, detail: detail.into(), id: Some(c.id.clone()), page: Some(c.source.clone()), needed, get: offer(&c.id), old: matches!(s.state(), FileState::Other), skip: false });
    }
    let lost: Vec<&str> = missing.iter().map(String::as_str).filter(|m| !known.contains(m)).collect();
    if !lost.is_empty() {
        let detail = format!("Faltam {}. Extraia o ZIP do Shinka de novo. Se um antivírus retirou algum, veja a quarentena dele.", lost.join(", "));
        out.push(Trouble { name: "Arquivos do Shinka".into(), detail, id: None, page: None, needed: true, get: None, old: false, skip: false });
    }
    // The newest driver, from the maker of the card. Without an answer, only a driver that is too old is said.
    let latest = setup::latest(pc).ok();
    let found = pc.hw.driver_version.clone().unwrap_or_default();
    let driver = |l: &crate::core::drivers::Latest| Trouble { name: "Driver de vídeo".into(), detail: if l.maker == NVIDIA { found.clone() } else { String::new() }, id: None, page: None, needed: false, get: Some(Get::Driver(l.clone())), old: true, skip: false };
    let mut newer = latest.as_ref().filter(|l| l.newer == Some(true)).map(driver);
    let show = |_| waker();
    match preflight::gather(root, pc.hw.clone(), false, None, &AtomicBool::new(false), &show) {
        Ok(facts) => {
            for i in preflight::evaluate(&facts).into_iter().filter(|i| i.verdict == preflight::Verdict::Block || (i.name == "Driver de vídeo" && i.verdict == preflight::Verdict::Attention)) {
                if i.name == "Driver de vídeo" && let Some(l) = &latest {
                    newer.get_or_insert_with(|| driver(l));
                    continue;
                }
                out.push(Trouble { detail: format!("{}. {}", i.found.trim_end_matches('.'), i.note), name: i.name, id: None, page: i.link, needed: false, get: None, old: false, skip: false });
            }
        }
        // Not knowing is not a reason to stop, but it is said.
        Err(e) => out.push(Trouble { name: "Verificação do PC".into(), detail: format!("Não foi possível terminar. Dá para continuar. Detalhe: {e:#}"), id: None, page: None, needed: false, get: None, old: false, skip: false }),
    }
    if setup::wants_unlock(pc) && !larp_launcher::sm86_fg::is_installed(root) {
        out.push(Trouble { name: "Desbloqueio do Frame Generation".into(), detail: String::new(), id: None, page: None, needed: false, get: Some(Get::Sm86), old: false, skip: false });
    }
    out.extend(newer);
    out
}

impl App {
    /// Starts the first steps when this package was never prepared.
    pub(super) fn begin_first(&mut self) {
        if self.root.is_some() || !self.own.as_ref().is_some_and(|o| !o.prepared) {
            return;
        }
        self.page = Page::Home;
        self.first = Some(First {
            stage: Stage::Game,
            game: None,
            found: None,
            saves: None,
            saves_error: None,
            place: None,
            place_error: None,
            shaders: None,
            reuse: true,
            stay: false,
            preset: Preset::SeriesX,
            picked: false,
            asked: false,
            troubles: Vec::new(),
            fetch: Arc::default(),
        });
        self.first_machine();
        // The game is looked for at once. Another installation may still know where it is.
        self.act(Act::FindGame);
        self.first_game();
    }

    pub(super) fn first_machine(&mut self) {
        if let (Some(f), Some(pc)) = (&mut self.first, &self.machine)
            && !f.picked
        {
            f.preset = optimizer::suits(pc).preset;
        }
    }

    /// Reads the chosen folder, or the one another installation came from.
    pub(super) fn first_game(&mut self) {
        let (Some(own), Some(source)) = (self.own.as_ref().map(|o| o.root.clone()), self.game_source()) else { return };
        let Some(f) = &mut self.first else { return };
        f.game = None;
        // An earlier look at another folder no longer matters.
        self.running.retain(|n| *n != "first-game");
        let (dir, at) = (source, own);
        self.spawn("first-game", move || {
            let game = read_game(&dir, &at);
            Done::First(FirstDone::Game(dir, game))
        });
    }

    fn first_find_saves(&mut self) {
        let Some(own) = self.own.as_ref().map(|o| o.root.clone()) else { return };
        let source = self.game_source();
        if let Some(f) = &mut self.first {
            f.found = None;
        }
        self.spawn("first-saves", move || Done::First(FirstDone::Found(ports::search(&own, source.as_deref()))));
    }

    /// Names of folders only, and a few bytes of the ones that have shaders.
    fn first_find_shaders(&mut self) {
        let Some(own) = self.own.as_ref().map(|o| o.root.clone()) else { return };
        let known: Vec<PathBuf> = self.prefs.installs.iter().map(|k| k.path.clone()).chain(self.near.iter().cloned()).collect();
        let places = self.places.clone();
        let source = self.game_source();
        self.spawn("first-shaders", move || {
            let places = places.unwrap_or_else(|| ports::usual(&own, source.as_deref()));
            Done::First(FirstDone::Shaders(reuse::search(&own, &known, places)))
        });
    }

    fn first_check_parts(&mut self) {
        let (Some(own), Some(pc)) = (self.own.clone(), self.machine.clone()) else { return };
        if let Some(f) = &mut self.first {
            f.stage = Stage::Making;
            f.troubles.clear();
        }
        self.prepare_error = None;
        let waker = self.waker.clone();
        self.spawn("first-check", move || {
            let missing = own::examine(&own.root).map(|o| o.missing).unwrap_or_default();
            Done::First(FirstDone::Checked(troubles(&own.root, &missing, &pc, &waker)))
        });
    }

    pub(super) fn first_act(&mut self, act: FirstAct) -> Option<Effect> {
        let ready = self.first_ready();
        let searching = self.busy("first-saves");
        let own = self.own.as_ref().map(|o| o.root.clone());
        let f = self.first.as_mut()?;
        match act {
            FirstAct::To(Stage::Making) => {}
            FirstAct::To(stage) if (stage == Stage::Game || ready) && !self.running.iter().any(|n| matches!(*n, "prepare" | "component" | "first-check")) => {
                f.stage = stage;
                f.asked = false;
                f.troubles.clear();
                self.prepare_error = None;
                let look = stage == Stage::Setup && f.shaders.is_none();
                self.motion.start(PAGE_FADE, 0.0);
                if look {
                    self.first_find_shaders();
                }
            }
            FirstAct::To(_) => {}
            FirstAct::PickSaves => return Some(Effect::PickSaves),
            FirstAct::FindSaves if searching => {}
            FirstAct::FindSaves => self.first_find_saves(),
            FirstAct::UseSaves(path) => {
                f.saves_error = None;
                self.spawn("first-folder", move || Done::First(FirstDone::Saves(ports::recognise(&path))));
            }
            FirstAct::Saves(found) => {
                f.saves_error = None;
                f.saves = found;
            }
            FirstAct::Native(on) => {
                self.prefs.native = on;
                self.store_prefs();
            }
            FirstAct::PickPlace => return Some(Effect::PickPlace),
            FirstAct::Place(None) => (f.place, f.place_error) = (None, None),
            FirstAct::Place(Some(path)) => {
                f.place_error = None;
                let own = own?;
                self.spawn("first-place", move || {
                    let free = crate::core::shaders::place(&own, &path).map(|_| own::free_space(&path));
                    Done::First(FirstDone::Place(path, free))
                });
            }
            FirstAct::Reuse(on) => f.reuse = on,
            FirstAct::Stay(on) => f.stay = on,
            FirstAct::Preset(p) => {
                f.preset = p;
                f.picked = true;
            }
            FirstAct::Play | FirstAct::Settings | FirstAct::Again if ready && self.machine.is_some() => {
                if act != FirstAct::Again {
                    f.stay = act == FirstAct::Settings;
                    f.asked = false;
                }
                self.first_check_parts();
            }
            FirstAct::Play | FirstAct::Settings | FirstAct::Again => self.say(Tone::Info, "Ainda lendo o seu PC. Tente de novo em um instante."),
            FirstAct::Pick(i) => {
                if let Some(t) = f.troubles.get_mut(i).filter(|t| !t.needed) {
                    t.skip = !t.skip;
                }
            }
            FirstAct::Fetch => self.first_fetch(),
            FirstAct::StopFetch => f.fetch.cancel.store(true, Ordering::Relaxed),
            FirstAct::Anyway if !f.troubles.iter().any(|t| t.needed) => self.prepare_now(),
            FirstAct::Anyway => {}
            FirstAct::Skip => {
                self.first = None;
                self.go(Page::Install);
            }
        }
        None
    }

    /// Whether the game folder can be used, so the next steps are open.
    pub fn first_ready(&self) -> bool {
        self.first.as_ref().is_some_and(|f| matches!(&f.game, Some(Ok(g)) if g.free.is_none_or(|free| free > g.need)))
    }

    fn first_fetch(&mut self) {
        let (Some(own), Some(f)) = (self.own.as_ref().map(|o| o.root.clone()), &mut self.first) else { return };
        let list: Vec<(String, Get)> = f.troubles.iter().filter(|t| t.chosen()).filter_map(|t| Some((t.name.clone(), t.get.clone()?))).collect();
        f.fetch = Arc::default();
        let (now, waker, state) = (f.fetch.clone(), self.waker.clone(), self.state.clone());
        self.spawn("component", move || {
            let work = || -> Result<usize> {
                let permit = guard::permit(&own, true)?;
                let mut failed = Vec::new();
                for (i, (name, get)) in list.iter().enumerate() {
                    now.begin(name, i + 1, list.len());
                    let done = setup::bring(&larp_launcher::updater::WinHttpClient, &own, get, &state, &components::signature, &now.cancel, &mut now.show(&waker), &permit);
                    anyhow::ensure!(!now.cancel.load(Ordering::Relaxed), "Cancelado");
                    // One that fails does not stop the next.
                    if let Err(e) = done {
                        failed.push(format!("{name}: {e:#}"));
                    }
                }
                anyhow::ensure!(failed.is_empty(), "{}", failed.join(". "));
                Ok(list.len())
            };
            Done::First(FirstDone::Fetched(work()))
        });
    }

    pub(super) fn first_done(&mut self, done: FirstDone) {
        let current = self.game_source();
        let Some(f) = &mut self.first else { return };
        match done {
            FirstDone::Game(dir, game) => {
                if current.is_some_and(|c| c == dir) {
                    f.game = Some(game);
                }
            }
            FirstDone::Found(found) => {
                // The newest is marked: the answer is still the person's.
                if f.saves.is_none() && f.stage != Stage::Making {
                    f.saves = found.first().cloned();
                }
                f.found = Some(found);
            }
            FirstDone::Saves(Ok(found)) => {
                let list = f.found.get_or_insert_default();
                if !list.iter().any(|x| x.path == found.path) {
                    list.insert(0, found.clone());
                }
                f.saves = Some(found);
            }
            FirstDone::Saves(Err(e)) => f.saves_error = Some(format!("{e:#}")),
            FirstDone::Place(path, Ok(free)) => f.place = Some((path, free)),
            FirstDone::Place(_, Err(e)) => f.place_error = Some(format!("{e:#}")),
            FirstDone::Shaders(found) => f.shaders = Some(found),
            FirstDone::Checked(mut list) => {
                list.retain(|t| t.needed || !f.asked);
                f.troubles = list;
                if f.troubles.is_empty() {
                    self.prepare_now();
                }
            }
            FirstDone::Fetched(Ok(n)) => {
                f.asked = true;
                self.say(Tone::Good, format!("{}.", plural(n, "item instalado", "itens instalados")));
                // The driver may be another one now.
                self.detect();
                self.first_check_parts();
            }
            FirstDone::Fetched(Err(e)) => {
                if f.fetch.cancel.load(Ordering::Relaxed) {
                    self.say(Tone::Info, "Download parado.");
                } else {
                    self.fail("Nem tudo foi instalado", &e);
                    self.first_check_parts();
                }
            }
        }
    }

    /// Where components are repaired: the installation, or the package in the first steps.
    pub(super) fn parts_root(&self) -> Option<(PathBuf, bool)> {
        match (&self.root, &self.first, &self.own) {
            (Some(root), ..) => Some((root.clone(), self.writable())),
            (None, Some(_), Some(own)) => Some((own.root.clone(), true)),
            _ => None,
        }
    }

    pub(super) fn parts_done(&mut self, done: LabDone) {
        if self.first.is_some() {
            if let LabDone::Repaired(r) = done {
                self.first_done(FirstDone::Fetched(r));
            }
        } else {
            self.lab_done(done);
        }
    }

    /// The match the person asked for with "Jogar", once the prepared folder is read.
    pub(super) fn play_when_ready(&mut self) {
        let waiting = ["install", "machine", "check", "activity", "shaders"].iter().any(|n| self.busy(n));
        if self.autoplay && !waiting && self.install.is_some() && self.machine.is_some() && (self.settings.is_some() || self.settings_error.is_some()) {
            self.autoplay = false;
            self.pending = self.start_match(false);
        }
    }
}
