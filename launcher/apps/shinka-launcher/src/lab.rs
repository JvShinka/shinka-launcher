//! The Diagnóstico page: what it knows, and the work it asks for. Checks only read. The single write is
//! the repair of a component, which the user asks for, one at a time.
use super::*;
use crate::core::{
    components::{self, Seen},
    dossier::{self, Dossier},
    fetch, nvidia,
    perf::{self, Finding, Match, Sampler, Summary},
    preflight::{self, Report, Verdict},
    presets::Preset,
    svpi::{self, Changed, Mode, Trial},
    tech::{self, Asked, Tech},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Pc,
    Tech,
    Components,
    Speed,
    Visual,
}

impl Tab {
    pub const ALL: [Self; 5] = [Self::Pc, Self::Tech, Self::Components, Self::Speed, Self::Visual];
    pub fn title(self) -> &'static str {
        match self {
            Self::Pc => "Este PC",
            Self::Tech => "Tecnologias",
            Self::Components => "Componentes",
            Self::Speed => "Desempenho",
            Self::Visual => "SVPI",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LabAct {
    Tab(Tab),
    Check,
    Stop,
    /// Explains a repair before anything is chosen.
    Repair(String),
    PickPackage(String),
    /// Says where a component comes from before downloading it, and then does it.
    Fetch(String),
    FetchNow(String),
    UsePackage(String, PathBuf),
    Undo(String),
    /// Adds the counters of Windows to the next matches.
    Measure,
    /// The match the last one is compared with.
    Base(u64),
    Export,
    /// Writes the report and explains how it reaches the developer.
    Send,
    PlayAnyway,
    PrepareAnyway,
    /// Shinka Visual Performance.
    Mode(Mode),
    Tick(usize),
    Improve,
    Undone,
}

#[derive(Default)]
pub struct Lab {
    pub tab: Tab,
    pub report: Option<Report>,
    pub error: Option<String>,
    /// Empty until the complete check has run.
    pub techs: Vec<Tech>,
    pub files: Vec<Seen>,
    /// Components with an earlier version kept.
    pub undo: Vec<&'static str>,
    pub last: Option<Match>,
    pub findings: Vec<Finding>,
    /// The oldest first.
    pub matches: Vec<Summary>,
    pub base: Option<u64>,
    pub exported: Option<PathBuf>,
    /// The download in progress, for the page.
    pub fetch: Option<Arc<super::first::Fetching>>,
    /// What Shinka Visual Performance would change now.
    pub visual: Vec<optimizer::Proposal>,
    /// The state before a write that may still fail.
    pub(super) trial_before: Option<Trial>,
    cancel: Arc<AtomicBool>,
    step: Arc<Mutex<&'static str>>,
    sampler: Option<Sampler>,
}

pub(super) struct Checked {
    report: Report,
    /// Only a complete check looks inside every component.
    full: Option<(Vec<Tech>, Vec<Seen>, Vec<&'static str>)>,
    speed: Speed,
}

pub(super) struct Speed {
    last: Match,
    matches: Vec<Summary>,
}

pub(super) enum LabDone {
    Checked(Result<Box<Checked>>),
    Speed(Box<Speed>),
    Repaired(Result<usize>),
    Undone(Result<usize>),
    Exported(Result<PathBuf>),
}

impl Lab {
    pub fn on(tab: Tab) -> Self {
        Self { tab, ..Default::default() }
    }
    pub fn step(&self) -> &'static str {
        self.step.lock().map(|s| *s).unwrap_or_default()
    }
    pub fn stopping(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
    #[cfg(test)]
    pub fn sampler_is_off(&self) -> bool {
        self.sampler.is_none()
    }
    /// The last match and the one it is compared with.
    pub fn pair(&self) -> Option<(&Summary, &Summary)> {
        let (new, before) = self.matches.split_last()?;
        let old = match self.base {
            Some(id) => before.iter().find(|s| s.id == id)?,
            None => before.last()?,
        };
        Some((old, new))
    }
    fn speed(&mut self, s: Speed) {
        self.findings = if s.last.readings.is_empty() { Vec::new() } else { perf::diagnose(&s.last) };
        self.last = Some(s.last);
        self.matches = s.matches;
    }
}

/// Reads what the engine wrote. The match joins the history only when the person agreed to recording.
fn read_speed(root: &Path, state: &Path, setup: &str, samples: (Vec<perf::Sample>, u32), keep: bool) -> Speed {
    let mut last = Match::read(&root.join("logs").join("play.log.err"));
    (last.samples, last.sampling_us) = samples;
    let summary = perf::summary(&last, setup);
    let matches = if keep { perf::remember(state, &summary).ok() } else { None }.unwrap_or_else(|| perf::history(state));
    Speed { last, matches }
}

impl App {
    fn asked(&self) -> Asked {
        let value = |key: &str| index(key).map(|row| self.value(row)).unwrap_or_default();
        Asked {
            upscaler: value("upscaler"),
            mode: value("upscaler_mode"),
            reconstruction: value("ray_reconstruction") == "on",
            backend: value("fg_backend"),
            multiplier: value("fg_multiplier"),
            latency: value("latency_mode"),
        }
    }

    /// What the match runs with, in one line, so two matches can be told apart.
    fn setup(&self) -> String {
        let a = self.asked();
        let build = self.own.as_ref().and_then(|o| own::build(&o.root)).map_or(String::new(), |b| format!("{b}, "));
        let rr = if a.reconstruction { " com RR" } else { "" };
        format!("{build}{} {}{rr}, quadros gerados {}", a.upscaler, a.mode, a.multiplier)
    }

    fn game_open(&self) -> bool {
        self.game || self.activity.iter().any(|b| matches!(b, Block::Game(_)))
    }

    /// The quick check reads the PC. The complete one also examines every component.
    fn check_pc(&mut self, full: bool) {
        let (Some(root), Some(pc)) = (self.root.clone(), &self.machine) else { return };
        if self.game_open() || self.busy("check") {
            return;
        }
        let (hw, asked, setup, state, keep) = (pc.hw.clone(), self.asked(), self.setup(), self.state.clone(), self.prefs.recording());
        let generation = asked.multiplier != "off" && !asked.multiplier.is_empty() && asked.backend != "off";
        self.lab.cancel = Arc::default();
        self.lab.error = None;
        let (cancel, step, waker) = (self.lab.cancel.clone(), self.lab.step.clone(), self.waker.clone());
        self.spawn("check", move || {
            let show = |text| {
                if let Ok(mut s) = step.lock() {
                    *s = text;
                }
                waker();
            };
            let work = || -> Result<Box<Checked>> {
                show("Lendo a última partida");
                let speed = read_speed(&root, &state, &setup, Default::default(), keep);
                let key = preflight::key(&hw, &root);
                let facts = preflight::gather(&root, hw, generation, speed.last.tech.adapter.clone(), &cancel, &show)?;
                let report = Report { when: perf::local(perf::now()), key, items: preflight::evaluate(&facts) };
                let full = if full {
                    show("Conferindo os arquivos dos fabricantes");
                    let files = components::look(&root, &components::signature);
                    anyhow::ensure!(!cancel.load(Ordering::Relaxed), "Cancelado");
                    let techs = tech::matrix(preflight::card(&facts).as_ref(), &files, &asked, &speed.last.tech);
                    let undo = components::CATALOG.components.iter().map(|c| c.id.as_str()).filter(|id| components::can_undo(&root, id)).collect();
                    Some((techs, files, undo))
                } else {
                    None
                };
                let _ = report.save(&state);
                Ok(Box::new(Checked { report, full, speed }))
            };
            Done::Lab(LabDone::Checked(work()))
        });
    }

    /// A check for a PC, driver or package that has none yet. Only Shinka's own folder asks for it by itself.
    pub(super) fn first_check(&mut self) {
        let (Some(root), Some(pc)) = (&self.root, &self.machine) else { return };
        let ours = self.own.as_ref().is_some_and(|o| prefs::same(&o.root, root));
        let key = preflight::key(&pc.hw, root);
        if self.lab.report.is_none() {
            self.lab.report = Report::load(&self.state).filter(|r| r.key == key);
        }
        if ours && self.lab.report.is_none() {
            self.check_pc(false);
        }
    }

    pub(super) fn enter_lab(&mut self) {
        self.look_again();
        if self.lab.files.is_empty() && self.lab.error.is_none() {
            self.check_pc(true);
        }
    }

    /// Asks before going on where the last check found something that stops the game.
    pub(super) fn gate(&mut self, act: LabAct) -> bool {
        let found: Vec<String> = self.lab.report.iter().flat_map(Report::blocks).map(|i| format!("{}: {}.", i.name, i.found)).collect();
        if found.is_empty() {
            return true;
        }
        self.dialog = Some(Dialog::Confirm {
            title: "Este PC tem um bloqueio".into(),
            body: format!("{} O jogo provavelmente não vai abrir. Se você já corrigiu, confira de novo em Diagnóstico.", found.join(" ")),
            yes: "Continuar assim mesmo",
            act: Act::Lab(act),
        });
        false
    }

    /// Works out the suggestions again: another match, another mode or other settings.
    pub(super) fn look_again(&mut self) {
        self.lab.visual = match (&self.settings, &self.machine) {
            (Some(s), Some(pc)) => svpi::plan(self.prefs.visual, s.doc(), pc, &self.visual_limits(), self.lab.matches.last()),
            _ => Vec::new(),
        };
    }

    pub fn visual_limits(&self) -> Vec<perf::Limit> {
        svpi::limits(&self.lab.findings)
    }

    /// Card and driver, and the screen: what makes two matches comparable.
    fn conditions(&self) -> (String, String) {
        let hw = self.machine.as_ref().map(|m| &m.hw);
        let text = |v: Option<&String>| v.cloned().unwrap_or_default();
        (format!("{} | {}", text(hw.and_then(|h| h.gpu.as_ref())), text(hw.and_then(|h| h.driver_version.as_ref()))), text(hw.and_then(|h| h.resolution.as_ref())))
    }

    /// What was applied to this installation and is still there.
    pub fn trial(&self) -> Option<&Trial> {
        let root = self.root.as_ref()?;
        self.prefs.trial.as_ref().filter(|t| prefs::same(&t.root, root) && !t.standing(|row| self.value(row)).is_empty())
    }

    pub fn visual_effect(&self) -> Option<svpi::Effect> {
        let (pc, screen) = self.conditions();
        Some(svpi::effect(self.trial()?, &self.lab.matches, &pc, &screen))
    }

    /// Whether the settings can be written now. Says why when they cannot.
    fn may_write(&mut self) -> bool {
        let blocks = self.blocks();
        if !blocks.is_empty() {
            self.dialog = Some(Dialog::Blocked(blocks));
            return false;
        }
        if self.writing() {
            self.say(Tone::Info, "Espere a gravação atual terminar.");
            return false;
        }
        if self.settings.as_ref().is_none_or(Settings::dirty) {
            self.say(Tone::Bad, "Salve ou descarte as mudanças pendentes antes.");
            return false;
        }
        true
    }

    fn improve(&mut self) {
        let chosen: Vec<_> = self.lab.visual.iter().filter(|p| p.selected).cloned().collect();
        if chosen.is_empty() || !self.may_write() {
            return;
        }
        let (Some(root), preset) = (self.root.clone(), index("profile").map(|i| self.value(i)).unwrap_or_default()) else { return };
        let Some(s) = &mut self.settings else { return };
        for p in &chosen {
            if !s.set(p.row, &p.to) {
                s.discard();
                self.say(Tone::Bad, format!("{} não aceitou o valor proposto. Nada mudou.", ROWS[p.row].label));
                return;
            }
        }
        let (pc, screen) = self.conditions();
        let changes = chosen.iter().map(|p| Changed { key: ROWS[p.row].key().into(), from: p.from.clone(), to: p.to.clone() }).collect();
        let trial = Trial { root: root.clone(), at: perf::now() as u64, mode: self.prefs.visual, pc, screen, preset, changes };
        // Written down before the settings: if Shinka closes in the middle, it still knows what to undo.
        self.lab.trial_before = self.prefs.trial.take();
        self.prefs.trial = Some(match &self.lab.trial_before {
            Some(old) if prefs::same(&old.root, &root) => trial.join(old),
            _ => trial,
        });
        self.store_prefs();
        self.save(format!("Shinka: SVPI, modo {}", self.prefs.visual.title()), Purpose::Visual(chosen.len()));
    }

    fn take_back(&mut self) {
        let Some(trial) = self.trial().cloned() else { return };
        if !self.may_write() {
            return;
        }
        let standing: Vec<(usize, String)> = trial.standing(|row| self.value(row)).into_iter().map(|(row, c)| (row, c.from.clone())).collect();
        let Some(s) = &mut self.settings else { return };
        for (row, from) in &standing {
            if !s.set(*row, from) {
                s.discard();
                self.say(Tone::Bad, format!("{} não aceitou o valor anterior. Use as cópias em Jogos Salvos.", ROWS[*row].label));
                return;
            }
        }
        // The name of the preset comes back only when everything in it did.
        if let Some(p) = Preset::from_id(&trial.preset).filter(|p| p.matches(s.doc())) {
            s.name(p);
        }
        self.save("Shinka: SVPI desfeito".into(), Purpose::VisualUndone(standing.len()));
    }

    /// None without an installation.
    fn write_dossier(&self) -> Option<Result<PathBuf>> {
        let root = self.root.as_ref()?;
        let d = Dossier { report: self.lab.report.as_ref(), techs: &self.lab.techs, files: &self.lab.files, findings: &self.lab.findings, matches: &self.lab.matches };
        let game = larp_launcher::native_setup::recorded_source(root);
        Some(dossier::write(&self.state, root, game.as_deref(), &d))
    }

    pub(super) fn match_began(&mut self) {
        self.lab.sampler = (self.prefs.recording() && self.prefs.measure).then(Sampler::start);
    }

    /// Turned off in the middle of a match, the counters stop at once.
    pub(super) fn records_changed(&mut self) {
        if !self.prefs.recording() {
            self.lab.sampler = None;
        }
    }

    pub(super) fn match_ended(&mut self) {
        let samples = self.lab.sampler.take().map(Sampler::finish).unwrap_or_default();
        // The native engine writes another kind of log.
        let Some(root) = self.root.clone().filter(|_| self.prefs.recording() && !self.prefs.native) else { return };
        let (state, setup) = (self.state.clone(), self.setup());
        self.spawn("speed", move || Done::Lab(LabDone::Speed(Box::new(read_speed(&root, &state, &setup, samples, true)))));
    }

    pub(super) fn lab_done(&mut self, done: LabDone) {
        if matches!(done, LabDone::Repaired(_)) {
            self.lab.fetch = None;
        }
        match done {
            LabDone::Checked(Ok(c)) => {
                if let Some((techs, files, undo)) = c.full {
                    (self.lab.techs, self.lab.files, self.lab.undo) = (techs, files, undo);
                }
                let (blocks, look) = (c.report.blocks().count(), c.report.items.iter().filter(|i| i.verdict == Verdict::Attention).count());
                self.log(&format!("PC conferido: {}, {}", plural(blocks, "bloqueio", "bloqueios"), plural(look, "ponto de atenção", "pontos de atenção")));
                self.lab.report = Some(c.report);
                // What was measured in the match that just ended is not in the log.
                if self.lab.last.as_ref().is_none_or(|m| m.first != c.speed.last.first) {
                    self.lab.speed(c.speed);
                }
                self.look_again();
            }
            LabDone::Checked(Err(e)) => {
                if self.lab.stopping() {
                    self.say(Tone::Info, "Verificação parada.");
                } else {
                    self.lab.error = Some(format!("{e:#}"));
                }
            }
            LabDone::Speed(s) => {
                self.lab.speed(*s);
                self.look_again();
                self.lab.techs.clear();
                self.lab.files.clear();
                if self.page == Page::Lab {
                    self.enter_lab();
                }
            }
            LabDone::Repaired(Ok(n)) => {
                self.look_nvidia();
                self.say(Tone::Good, if n == 0 { "Os arquivos já eram os originais.".into() } else { format!("{} e conferidos.", plural(n, "arquivo trazido", "arquivos trazidos")) });
                self.check_pc(true);
            }
            LabDone::Repaired(Err(e)) => self.fail("O componente não mudou", &e),
            LabDone::Undone(Ok(n)) => {
                self.look_nvidia();
                self.say(Tone::Good, format!("{} de volta.", plural(n, "arquivo anterior", "arquivos anteriores")));
                self.check_pc(true);
            }
            LabDone::Undone(Err(e)) => self.fail("A versão anterior não voltou", &e),
            LabDone::Exported(Ok(path)) => {
                self.say(Tone::Good, "Relatório salvo, sem nomes nem pastas suas.");
                self.lab.exported = Some(path);
            }
            LabDone::Exported(Err(e)) => self.fail("O relatório não foi salvo", &e),
        }
    }

    pub(super) fn lab_act(&mut self, act: LabAct) -> Option<Effect> {
        match act {
            LabAct::Tab(tab) => {
                self.go(Page::Lab);
                if self.lab.tab != tab {
                    self.motion.start(PAGE_FADE, 0.0);
                }
                self.lab.tab = tab;
            }
            LabAct::Check if self.game_open() => self.say(Tone::Info, "Feche o jogo antes de conferir. A verificação usa a placa por um instante."),
            LabAct::Check => self.check_pc(true),
            LabAct::Stop => self.lab.cancel.store(true, Ordering::Relaxed),
            LabAct::Repair(id) => {
                let c = components::find(&id)?;
                let blocks = self.blocks();
                if !blocks.is_empty() {
                    self.dialog = Some(Dialog::Blocked(blocks));
                    return None;
                }
                if id == nvidia::ID {
                    self.dialog = Some(Dialog::Dlss);
                    return None;
                }
                let size = c.files.iter().map(|f| f.bytes).sum::<u64>() as f32 / 1_048_576.0;
                self.dialog = Some(Dialog::Confirm {
                    title: format!("Trazer {} {}", c.name, c.version),
                    body: format!(
                        "Baixe o pacote na página oficial e escolha a pasta onde ele está. O Shinka procura dentro dela, também em arquivos ZIP, e só aceita os {} deste componente ({size:.0} MB) se forem idênticos aos publicados por {}. Nada é executado. A versão atual fica guardada para voltar atrás. Licença: {}.",
                        plural(c.files.len(), "arquivo", "arquivos"),
                        c.vendor,
                        c.licence
                    ),
                    yes: "Escolher pasta",
                    act: Act::Lab(LabAct::PickPackage(id)),
                });
            }
            LabAct::PickPackage(id) => {
                self.dialog = None;
                return Some(Effect::PickPackage(id));
            }
            LabAct::UsePackage(id, folder) if !self.writing() => {
                let (root, writable) = self.parts_root()?;
                self.lab.cancel = Arc::default();
                let cancel = self.lab.cancel.clone();
                self.spawn("component", move || {
                    Done::Lab(LabDone::Repaired(
                        guard::permit(&root, writable).and_then(|permit| components::repair(&root, &id, &folder, &components::signature, &cancel, &permit)),
                    ))
                });
            }
            LabAct::Fetch(id) => {
                let (c, offer) = (components::find(&id)?, fetch::offer(&id)?);
                let blocks = self.blocks();
                if !blocks.is_empty() {
                    self.dialog = Some(Dialog::Blocked(blocks));
                    return None;
                }
                let how = if offer.installs {
                    "É o instalador da Microsoft: ele só abre com a assinatura dela, e o Windows vai pedir a sua permissão."
                } else {
                    "Só entram arquivos idênticos aos publicados. A versão atual fica guardada para voltar atrás."
                };
                self.dialog = Some(Dialog::Confirm {
                    title: format!("Baixar {} {}?", c.name, c.version),
                    body: format!("São {:.0} MB, da {}. {how} Licença: {}.", offer.bytes as f64 / 1_048_576.0, offer.from, c.licence),
                    yes: "Baixar",
                    act: Act::Lab(LabAct::FetchNow(id)),
                });
            }
            LabAct::FetchNow(id) if !self.writing() => {
                self.dialog = None;
                let (root, writable) = (self.root.clone()?, self.writable());
                let now = Arc::<super::first::Fetching>::default();
                self.lab.fetch = Some(now.clone());
                let (state, waker) = (self.state.clone(), self.waker.clone());
                self.spawn("component", move || {
                    Done::Lab(LabDone::Repaired(guard::permit(&root, writable).and_then(|permit| {
                        fetch::bring(&larp_launcher::updater::WinHttpClient, &root, &id, &state, &components::signature, &now.cancel, &mut now.show(&waker), &permit)
                    })))
                });
            }
            LabAct::Undo(id) if !self.writing() => {
                let (root, writable) = (self.root.clone()?, self.writable());
                self.spawn("component", move || Done::Lab(LabDone::Undone(guard::permit(&root, writable).and_then(|permit| components::undo(&root, &id, &permit)))));
            }
            LabAct::UsePackage(..) | LabAct::Undo(_) | LabAct::FetchNow(_) => self.say(Tone::Info, "Espere a gravação atual terminar."),
            LabAct::Measure => {
                self.prefs.measure = !self.prefs.measure;
                self.store_prefs();
            }
            LabAct::Base(id) => self.lab.base = Some(id),
            LabAct::Export => {
                let done = self.write_dossier()?;
                self.lab_done(LabDone::Exported(done));
            }
            LabAct::Send => match self.write_dossier()? {
                Ok(path) => self.dialog = Some(Dialog::Send(path)),
                Err(e) => self.fail("O relatório não foi salvo", &e),
            },
            LabAct::Mode(mode) => {
                self.prefs.visual = mode;
                self.store_prefs();
                self.look_again();
            }
            LabAct::Tick(i) => {
                if let Some(p) = self.lab.visual.get_mut(i) {
                    p.selected = !p.selected;
                }
            }
            LabAct::Improve => self.improve(),
            LabAct::Undone => self.take_back(),
            LabAct::PlayAnyway => {
                self.dialog = None;
                return self.start_match(true);
            }
            LabAct::PrepareAnyway => {
                self.dialog = None;
                self.prepare_now();
            }
        }
        None
    }
}
