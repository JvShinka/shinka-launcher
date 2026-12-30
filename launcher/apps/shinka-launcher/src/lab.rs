//! The Diagnóstico page: what it knows, and the work it asks for. Checks only read. The single write is
//! the repair of a component, which the user asks for, one at a time.
use super::*;
use crate::core::{
    components::{self, Seen},
    dossier::{self, Dossier},
    fetch,
    perf::{self, Finding, Match, Sampler, Summary},
    preflight::{self, Report, Verdict},
    tech::{self, Asked, Tech},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Pc,
    Tech,
    Components,
    Speed,
}

impl Tab {
    pub const ALL: [Self; 4] = [Self::Pc, Self::Tech, Self::Components, Self::Speed];
    pub fn title(self) -> &'static str {
        match self {
            Self::Pc => "Este PC",
            Self::Tech => "Tecnologias",
            Self::Components => "Componentes",
            Self::Speed => "Desempenho",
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
    PlayAnyway,
    PrepareAnyway,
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

fn read_speed(root: &Path, state: &Path, setup: &str, samples: (Vec<perf::Sample>, u32)) -> Speed {
    let mut last = Match::read(&root.join("logs").join("play.log.err"));
    (last.samples, last.sampling_us) = samples;
    let summary = perf::summary(&last, setup);
    let matches = perf::remember(state, &summary).unwrap_or_else(|_| perf::history(state));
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
        let (hw, asked, setup, state) = (pc.hw.clone(), self.asked(), self.setup(), self.state.clone());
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
                let speed = read_speed(&root, &state, &setup, Default::default());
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

    pub(super) fn match_began(&mut self) {
        self.lab.sampler = self.prefs.measure.then(Sampler::start);
    }

    pub(super) fn match_ended(&mut self) {
        let samples = self.lab.sampler.take().map(Sampler::finish).unwrap_or_default();
        // The native engine writes another kind of log.
        let Some(root) = self.root.clone().filter(|_| !self.prefs.native) else { return };
        let (state, setup) = (self.state.clone(), self.setup());
        self.spawn("speed", move || Done::Lab(LabDone::Speed(Box::new(read_speed(&root, &state, &setup, samples)))));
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
                self.lab.techs.clear();
                self.lab.files.clear();
                if self.page == Page::Lab {
                    self.enter_lab();
                }
            }
            LabDone::Repaired(Ok(n)) => {
                self.say(Tone::Good, if n == 0 { "Os arquivos já eram os originais.".into() } else { format!("{} e conferidos.", plural(n, "arquivo trazido", "arquivos trazidos")) });
                self.check_pc(true);
            }
            LabDone::Repaired(Err(e)) => self.fail("O componente não mudou", &e),
            LabDone::Undone(Ok(n)) => {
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
                let root = self.root.clone()?;
                let d = Dossier { report: self.lab.report.as_ref(), techs: &self.lab.techs, files: &self.lab.files, findings: &self.lab.findings, matches: &self.lab.matches };
                let done = dossier::write(&self.state, &root, &d);
                self.lab_done(LabDone::Exported(done));
            }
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
