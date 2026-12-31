//! The first start: where the game is (found by itself when it can be), saved games of another port, the graphics. "Jogar" does the rest.
//! Only a package that was never prepared shows it.
use super::{lab::LabDone, *};
use crate::core::{
    components::{self, FileState},
    fetch,
    ports::{self, Found},
    preflight,
};
use std::sync::atomic::AtomicU64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Game,
    Saves,
    Graphics,
    /// Checking, downloading what is missing, preparing.
    Making,
}

impl Stage {
    pub const ALL: [(Self, &'static str); 3] = [(Self::Game, "Seu jogo"), (Self::Saves, "Jogos salvos"), (Self::Graphics, "Gráficos")];
}

#[derive(Clone, Debug, PartialEq)]
pub enum FirstAct {
    To(Stage),
    PickSaves,
    /// Looks for saved games in the disks of this PC. Never done without this answer.
    FindSaves,
    UseSaves(PathBuf),
    Saves(Option<Found>),
    Preset(Preset),
    Play,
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
}

impl Trouble {
    pub fn fetchable(&self) -> bool {
        self.id.as_deref().is_some_and(|id| fetch::offer(id).is_some())
    }
}

pub struct First {
    pub stage: Stage,
    /// None while the folder is being read.
    pub game: Option<Result<Game, String>>,
    /// None until the person asks for a search, and while it runs.
    pub found: Option<Vec<Found>>,
    pub saves: Option<Found>,
    pub saves_error: Option<String>,
    pub preset: Preset,
    picked: bool,
    pub troubles: Vec<Trouble>,
    pub fetch: Arc<Fetching>,
}

/// A download in progress. The worker writes, the page reads.
#[derive(Default)]
pub struct Fetching {
    pub name: Mutex<String>,
    pub got: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

impl Fetching {
    pub fn show(&self, waker: &Waker) -> impl FnMut(u64, u64) {
        let mut last = Instant::now();
        move |got, total| {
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
    Checked(Vec<Trouble>),
    Fetched(Result<usize>),
}

fn read_game(dir: &Path, own: &Path) -> Result<Game, String> {
    let title = larp_launcher::native_setup::inspect_source(dir)
        .map_err(|e| games::why(&e))?;
    Ok(Game { need: title.texture_bytes + title.texture_bytes / 10 + (3 << 30), free: own::free_space(own) })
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
            FileState::Absent if c.optional => continue,
            // A newer one from Microsoft is as good.
            FileState::Other if c.id == "vcruntime" => continue,
            FileState::Absent => ("Está faltando.", true),
            FileState::Altered(_) => ("O arquivo está danificado ou não é o do fabricante.", true),
            FileState::Other => ("A versão é outra. Dá para jogar, mas esta não foi testada com o Shinka.", false),
        };
        out.push(Trouble { name: format!("{} {}", c.name, c.version), detail: detail.into(), id: Some(c.id.clone()), page: Some(c.source.clone()), needed });
    }
    let lost: Vec<&str> = missing.iter().map(String::as_str).filter(|m| !known.contains(m)).collect();
    if !lost.is_empty() {
        let detail = format!("Faltam {}. Extraia o ZIP do Shinka de novo. Se um antivírus retirou algum, veja a quarentena dele.", lost.join(", "));
        out.push(Trouble { name: "Arquivos do Shinka".into(), detail, id: None, page: None, needed: true });
    }
    let show = |_| waker();
    match preflight::gather(root, pc.hw.clone(), false, None, &AtomicBool::new(false), &show) {
        Ok(facts) => {
            for i in preflight::evaluate(&facts).into_iter().filter(|i| i.verdict == preflight::Verdict::Block || (i.name == "Driver de vídeo" && i.verdict == preflight::Verdict::Attention)) {
                out.push(Trouble { detail: format!("{}. {}", i.found.trim_end_matches('.'), i.note), name: i.name, id: None, page: i.link, needed: false });
            }
        }
        // Not knowing is not a reason to stop, but it is said.
        Err(e) => out.push(Trouble { name: "Verificação do PC".into(), detail: format!("Não foi possível terminar. Dá para continuar. Detalhe: {e:#}"), id: None, page: None, needed: false }),
    }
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
            preset: Preset::SeriesX,
            picked: false,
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
        let f = self.first.as_mut()?;
        match act {
            FirstAct::To(Stage::Making) => {}
            FirstAct::To(stage) if (stage == Stage::Game || ready) && !self.running.iter().any(|n| matches!(*n, "prepare" | "component" | "first-check")) => {
                f.stage = stage;
                f.troubles.clear();
                self.prepare_error = None;
                self.motion.start(PAGE_FADE, 0.0);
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
            FirstAct::Preset(p) => {
                f.preset = p;
                f.picked = true;
            }
            FirstAct::Play if ready && self.machine.is_some() => self.first_check_parts(),
            FirstAct::Play => self.say(Tone::Info, "Ainda lendo o seu PC. Tente de novo em um instante."),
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
        let ids: Vec<(String, String)> = f.troubles.iter().filter(|t| t.fetchable()).filter_map(|t| Some((t.id.clone()?, t.name.clone()))).collect();
        f.fetch = Arc::default();
        let (now, waker, state) = (f.fetch.clone(), self.waker.clone(), self.state.clone());
        self.spawn("component", move || {
            let work = || -> Result<usize> {
                let permit = guard::permit(&own, true)?;
                let mut n = 0;
                for (id, name) in ids {
                    if let Ok(mut s) = now.name.lock() {
                        s.clone_from(&name);
                    }
                    n += fetch::bring(&larp_launcher::updater::WinHttpClient, &own, &id, &state, &components::signature, &now.cancel, &mut now.show(&waker), &permit)
                        .map_err(|e| e.context(name))?;
                }
                Ok(n)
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
            FirstDone::Checked(list) => {
                f.troubles = list;
                if f.troubles.is_empty() {
                    self.prepare_now();
                }
            }
            FirstDone::Fetched(Ok(n)) => {
                self.say(Tone::Good, format!("{} e conferidos.", plural(n, "arquivo trazido", "arquivos trazidos")));
                self.first_check_parts();
            }
            FirstDone::Fetched(Err(e)) => {
                if f.fetch.cancel.load(Ordering::Relaxed) {
                    self.say(Tone::Info, "Download parado.");
                } else {
                    self.fail("O download não foi aceito", &e);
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
