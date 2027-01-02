//! Shinka's own folder: the launcher, its libraries and tools, and the game prepared by it.
//! Preparation runs the project's shared service with the tools in this folder. Another installation
//! is only read, and only when the user asks to bring something from it. Afterwards nothing points to it.
use super::{components, guard, install, machine::Machine, optimizer, ports, presets::Preset, reuse, settings::Settings, shaders};
use anyhow::{Context, Result, bail, ensure};
use larp_launcher::{
    native_setup::{self, NativeNames, PACKS_DIR, SetupCancelled, SetupJournal, SetupProgress, SetupRequest, SetupStage, ToolRunner},
    store,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

/// Beside ShinkaLauncher.exe when it runs from a complete package.
pub const PACKAGE: &str = "shinka-package.json";
const SPARE: u64 = 3 << 30;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Package {
    pub(super) version: String,
    /// When the package was made, as a number that only grows. Tells two builds of one version apart.
    pub(super) build: u64,
    /// The folder of this computer where new packages are left.
    pub(super) updates: String,
    /// "dono/projeto" on GitHub, where new versions of Shinka are published.
    repository: String,
    pub(super) files: BTreeMap<String, String>,
}

/// Which package this is, in few characters, so matches of two engines are never mixed up.
pub fn build(root: &Path) -> Option<String> {
    package(root).ok().map(|p| format!("{} ({})", p.version, p.build))
}

/// The repository the package names, once there is one.
pub fn repository(root: &Path) -> Option<String> {
    package(root).ok().map(|p| p.repository).filter(|r| super::update::valid(r))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    pub root: PathBuf,
    pub missing: Vec<String>,
    pub prepared: bool,
    /// Prepared with other libraries than the package has now: the game waits for a quick new preparation.
    pub outdated: bool,
    /// The version of a newer package waiting in the folder of updates.
    pub newer: Option<String>,
}

pub(super) fn package(root: &Path) -> Result<Package> {
    let text = fs::read(root.join(PACKAGE)).with_context(|| format!("{PACKAGE} não pôde ser lido"))?;
    let found: Package = serde_json::from_slice(&text).with_context(|| format!("{PACKAGE} está danificado"))?;
    let safe = |name: &String| Path::new(name).components().all(|c| matches!(c, Component::Normal(_)));
    ensure!(!found.files.is_empty() && found.files.keys().all(safe), "{PACKAGE} está danificado");
    Ok(found)
}

/// Reads only names and the preparation record.
pub fn examine(root: &Path) -> Option<Own> {
    let package = package(root).ok()?;
    let root = larp_launcher::resolved_root(root).ok()?;
    let outdated = outdated(&root, &package).unwrap_or(false);
    let newer = super::update::waiting(&package).map(|(_, p)| p.version);
    // The texts are for reading: without one everything still works.
    let text = |f: &str| f.ends_with(".txt") || f.ends_with(".md");
    let missing = package.files.into_keys().filter(|f| !text(f) && !root.join(f).is_file()).collect();
    // The record outlives the packs when somebody clears the folder, and then the game refuses to open.
    let textures = SetupJournal::load(&root).ok().flatten().is_some_and(|j| {
        j.textures.finished.is_some() && j.textures.verified.keys().all(|name| root.join(PACKS_DIR).join(name).is_file())
    });
    Some(Own { prepared: textures && install::check(&root).is_ok(), outdated, newer, missing, root })
}

/// Compares the record of the preparation with the package's list. Reads no large file.
fn outdated(root: &Path, package: &Package) -> Option<bool> {
    let (used, ours) = (NativeNames::of_install(root), NativeNames::shipped(|name| package.files.contains_key(&format!("tools/{name}"))));
    let record: serde_json::Value = serde_json::from_slice(&fs::read(root.join(used.manifest)).ok()?).ok()?;
    // Prepared when the files still had other names.
    Some(used != ours || [ours.runtime, ours.hal].iter().any(|name| {
        let used = record["output_sha256"][name].as_str();
        let ours = package.files.get(&format!("tools/{name}"));
        used.zip(ours).is_some_and(|(used, ours)| !used.eq_ignore_ascii_case(ours))
    }))
}

/// What to copy from an installation that is already prepared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bring {
    pub textures: bool,
    pub settings: bool,
    pub saves: bool,
}

#[derive(Clone, Debug)]
pub struct Job {
    pub source: PathBuf,
    pub from: Option<PathBuf>,
    pub bring: Bring,
    /// The graphics chosen in the first steps, with the PC they have to suit.
    pub graphics: Option<(Preset, Box<Machine>)>,
    /// A folder with saved games of another port.
    pub saves: Option<PathBuf>,
    /// Where the shaders go and what is reused. None: they stay as they are.
    pub shaders: Option<shaders::Plan>,
}

/// One line of progress. `total` is zero when the size of the step is unknown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub title: String,
    pub detail: String,
    pub done: u64,
    pub total: u64,
    /// Bytes ready and bytes of the whole step. Zero when it does not count them.
    pub moved: u64,
    pub whole: u64,
}

pub(super) fn files(root: &Path) -> Result<Vec<(PathBuf, u64)>> {
    let (mut dirs, mut out) = (vec![root.to_owned()], Vec::new());
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).with_context(|| format!("{} não pôde ser lida", dir.display()))? {
            let entry = entry?;
            // Links are left out: a copy must not lead back to the other installation.
            let kind = entry.file_type()?;
            if kind.is_dir() {
                dirs.push(entry.path());
            } else if kind.is_file() {
                out.push((entry.path().strip_prefix(root)?.to_owned(), entry.metadata()?.len()));
            }
        }
    }
    out.sort();
    Ok(out)
}

pub fn free_space(dir: &Path) -> Option<u64> {
    use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::HSTRING};
    let mut free = 0;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

/// Free space the preparation still needs. Textures an earlier, interrupted one left ready are not counted again.
pub fn space_needed(root: &Path, texture_bytes: u64) -> u64 {
    let have: u64 = files(&root.join(PACKS_DIR)).map_or(0, |f| f.iter().map(|p| p.1).sum());
    // Packs end up about as large as the archives they come from.
    (texture_bytes + texture_bytes / 10).saturating_sub(have) + SPARE
}

fn stop(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) { Err(SetupCancelled.into()) } else { Ok(()) }
}

/// Copies through a temporary name, so an interrupted copy never looks finished.
pub(super) fn copy(from: &Path, to: &Path, cancel: &AtomicBool, mut on: impl FnMut(u64)) -> Result<()> {
    let mut name = to.as_os_str().to_owned();
    name.push(".part");
    let part = PathBuf::from(name);
    fs::create_dir_all(to.parent().context("destino inválido")?)?;
    let copied = (|| {
        let (mut input, mut output) = (fs::File::open(from)?, fs::File::create(&part)?);
        let mut buffer = vec![0; 4 << 20];
        loop {
            stop(cancel)?;
            let n = input.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            output.write_all(&buffer[..n])?;
            on(n as u64);
        }
        output.set_modified(input.metadata()?.modified()?)?;
        drop(output);
        anyhow::Ok(fs::rename(&part, to)?)
    })();
    if copied.is_err() {
        let _ = fs::remove_file(&part);
    }
    copied.with_context(|| format!("{} não pôde ser copiado", from.display()))
}

fn verify_package(root: &Path, cancel: &AtomicBool, show: &mut dyn FnMut(Step)) -> Result<()> {
    let files = package(root)?.files;
    let total = files.len() as u64;
    for (i, (name, wanted)) in files.iter().enumerate() {
        stop(cancel)?;
        show(Step { title: "Conferindo os arquivos do Shinka".into(), detail: name.clone(), done: i as u64, total, ..Step::default() });
        let found = larp_launcher::discover::sha(&root.join(name)).with_context(|| format!("{name} está ausente"))?;
        let sound = found.eq_ignore_ascii_case(wanted) || components::from_maker(root, name, &components::signature);
        ensure!(sound, "{name} não é o arquivo original do pacote do Shinka");
    }
    Ok(())
}

fn bring_textures(root: &Path, from: &Path, cancel: &AtomicBool, show: &mut dyn FnMut(Step)) -> Result<()> {
    let base = from.join(PACKS_DIR);
    let packs: Vec<_> = files(&base)?.into_iter().filter(|(f, _)| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("txp"))).collect();
    let total: u64 = packs.iter().map(|p| p.1).sum();
    let mut done = 0;
    for (i, (name, bytes)) in packs.iter().enumerate() {
        let to = root.join(PACKS_DIR).join(name);
        let detail = format!("{} de {}: {}", i + 1, packs.len(), name.display());
        // The setup checks the contents of every pack afterwards and removes a damaged one.
        if !to.metadata().is_ok_and(|m| m.len() == *bytes) {
            let mut at = done;
            copy(&base.join(name), &to, cancel, |n| {
                at += n;
                show(Step { title: "Copiando texturas".into(), detail: detail.clone(), done: at, total, moved: at, whole: total });
            })?;
        }
        done += bytes;
    }
    Ok(())
}

/// Copies the saved games and compares every byte. The older automatic backups stay where they are.
fn bring_saves(root: &Path, from: &Path, cancel: &AtomicBool, show: &mut dyn FnMut(Step)) -> Result<()> {
    let (base, own) = (from.join("data"), root.join("data"));
    if !base.is_dir() || own.exists() {
        return Ok(());
    }
    let temp = root.join("data.part");
    if temp.exists() {
        fs::remove_dir_all(&temp)?;
    }
    let skip = |f: &Path| f.components().any(|c| matches!(c.as_os_str().to_str(), Some("save-backups" | "temp")));
    let list: Vec<_> = files(&base)?.into_iter().filter(|(f, _)| !skip(f)).collect();
    fs::create_dir_all(&temp)?;
    for (i, (name, _)) in list.iter().enumerate() {
        show(Step { title: "Copiando jogos salvos".into(), detail: name.display().to_string(), done: i as u64, total: list.len() as u64, ..Step::default() });
        let (a, b) = (base.join(name), temp.join(name));
        copy(&a, &b, cancel, |_| ())?;
        ensure!(fs::read(&a)? == fs::read(&b)?, "A cópia de {} saiu diferente do original", name.display());
    }
    Ok(fs::rename(&temp, &own)?)
}

/// Copies a folder and compares every byte with the original.
pub fn copy_checked(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for (name, _) in files(from)? {
        let (a, b) = (from.join(&name), to.join(&name));
        copy(&a, &b, &AtomicBool::new(false), |_| ())?;
        ensure!(fs::read(&a)? == fs::read(&b)?, "A cópia de {} saiu diferente do original", name.display());
    }
    Ok(())
}

fn write_settings(root: &Path, job: &Job) -> Result<()> {
    if !root.join("lmb.toml").exists() {
        first_settings(root, job)?;
    }
    if let Some((preset, pc)) = &job.graphics {
        let mut settings = Settings::load(root)?;
        // Only what this card can do, as in the Otimizar page.
        for p in optimizer::plan(optimizer::Profile::Preset(*preset), settings.doc(), pc).proposals {
            settings.set(p.row, &p.to);
        }
        // The unlock installed in the first steps does nothing until its option is on.
        if larp_launcher::sm86_fg::is_installed(root)
            && let Some(row) = super::catalog::index("sm86_fg")
        {
            settings.set(row, "on");
        }
        settings.name(*preset);
        settings.edit(|cfg| cfg.meta.game_dir = job.source.display().to_string());
        store::save_lmb(root, settings.cfg(), "Shinka: primeira configuração")?;
    }
    Ok(())
}

fn first_settings(root: &Path, job: &Job) -> Result<()> {
    let from = job.from.as_deref().filter(|f| job.bring.settings && f.join("lmb.toml").is_file());
    let mut cfg = store::load_lmb(from.unwrap_or(root))?;
    // Paths of the other installation must not come along.
    cfg.meta.cache_dir = root.join("cache").display().to_string();
    cfg.meta.old_cache_dir.clear();
    cfg.meta.game_dir = job.source.display().to_string();
    cfg.meta.setup_done = true;
    cfg.updates.check_on_startup = false;
    store::save_lmb(root, &cfg, "Shinka: pasta própria")?;
    Ok(())
}

fn translate(p: SetupProgress) -> Step {
    let title = match p.stage {
        SetupStage::CheckingSource => "Conferindo a pasta do jogo",
        SetupStage::Converting => "Convertendo o executável com as DLLs do Shinka",
        SetupStage::VerifyingConversion => "Conferindo o executável convertido",
        SetupStage::VerifyingExistingTextures => "Conferindo as texturas copiadas",
        SetupStage::BakingTextures => "Preparando texturas",
        SetupStage::VerifyingTextures => "Conferindo as texturas",
        SetupStage::BakingShaders | SetupStage::VerifyingShaders => "Preparando shaders",
        SetupStage::Complete => "Finalizando",
    };
    let detail = if p.item_total > 1 { format!("{} de {}", p.item_current, p.item_total) } else { String::new() };
    Step { title: title.into(), detail, done: p.item_current, total: p.item_total, moved: p.bytes_done, whole: p.bytes_total }
}

/// Prepares the game in Shinka's own folder. What was finished is kept when it stops halfway.
pub fn prepare(own: &Path, job: &Job, runner: &dyn ToolRunner, cancel: &AtomicBool, show: &mut dyn FnMut(Step)) -> Result<()> {
    let root = larp_launcher::resolved_root(own)?;
    let title = native_setup::inspect_source(&job.source).context("Esta pasta não tem os arquivos do jogo de origem")?;
    let from = job.from.as_deref().filter(|f| !super::prefs::same(f, &root));
    if let Some(from) = from
        && (job.bring.saves || job.bring.settings)
        && let Some(block) = guard::activity(from).first()
    {
        bail!("{} em {}. Feche antes de copiar os jogos salvos e as configurações.", block.title(), from.display());
    }
    verify_package(&root, cancel, show)?;
    let need = space_needed(&root, title.texture_bytes);
    if let Some(free) = free_space(&root) {
        let gb = |n: u64| n.div_ceil(1 << 30);
        ensure!(free >= need, "Faltam {} GB livres neste disco. A preparação precisa de {} GB.", gb(need - free), gb(need));
    }
    write_settings(&root, job)?;
    if let Some(saves) = &job.saves {
        show(Step { title: "Copiando jogos salvos".into(), ..Default::default() });
        ports::bring(&root, &title.dir, saves)?;
    }
    if let Some(plan) = &job.shaders {
        stop(cancel)?;
        show(Step { title: "Preparando a pasta dos shaders".into(), ..Default::default() });
        shaders::settle(&root, plan)?;
        if let Some(from) = plan.from.as_deref().filter(|f| !super::prefs::same(f, &root)) {
            reuse::bring(&root, from, cancel, show)?;
        }
    }
    if let Some(from) = from {
        if job.bring.saves {
            bring_saves(&root, from, cancel, show)?;
        }
        if job.bring.textures {
            bring_textures(&root, from, cancel, show)?;
        }
    }
    native_setup::run_setup(&SetupRequest::new(&root, &title.dir), runner, cancel, &mut |p| show(translate(p)))?;
    Ok(())
}

/// The reason a tool gave, without the command line it ran. The whole text stays in the logs.
pub fn reason(error: &anyhow::Error) -> String {
    let text = format!("{error:#}");
    let said = text.rsplit_once("stderr:").or_else(|| text.contains(" stopped with exit code ").then(|| text.rsplit_once("ERROR:"))?);
    let Some((_, said)) = said else { return text };
    let said = said.split("stdout:").next().unwrap_or_default().trim();
    let said = said.strip_prefix("Error:").unwrap_or(said).trim();
    if said.is_empty() { text } else { format!("Uma ferramenta parou com este erro: {said}. O registro completo está em logs\\native-setup.log.") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{fixture, launch};
    use larp_launcher::native_setup::{Tool, ToolCommand, ToolExit, ToolStream};
    use std::{cell::RefCell, time::Duration};

    /// Does what the converter and the baker would do, with text files.
    #[derive(Default)]
    struct Stand {
        ran: RefCell<Vec<(PathBuf, String)>>,
        broken: bool,
    }
    impl ToolRunner for Stand {
        fn run(&self, command: &ToolCommand, _: &AtomicBool, say: &mut dyn FnMut(ToolStream, &str)) -> Result<ToolExit> {
            let args: Vec<String> = command.args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
            let value = |flag: &str| PathBuf::from(&args[args.iter().position(|a| a == flag).unwrap() + 1]);
            self.ran.borrow_mut().push((command.program.clone(), args[0].clone()));
            let mut out = |line: &str| say(ToolStream::Stdout, line);
            match (command.tool, args[0].as_str()) {
                (_, "--version") => out("1"),
                (Tool::Converter, "convert") if self.broken => {
                    say(ToolStream::Stderr, "ERROR: \"C:\\x\\scarlett-gut.exe\" \"patch\" failed (exit code: 1). stderr: Error: listas diferentes stdout:");
                    return Ok(ToolExit { code: Some(1) });
                }
                (Tool::Converter, "convert") => {
                    let hal = fs::read(value("--tools-dir").join("shinka_h.dll"))?;
                    fixture::converted(&value("--out-dir"), b"convertido", &hal, &fs::read(value("--runtime-dll"))?, Some(&value("--game-dir")));
                }
                (Tool::Converter, "verify") => out("PASS"),
                (Tool::TextureBaker, "verify-pack") => {
                    let ok = fs::read(value("--pack"))?.starts_with(b"NVTXP001");
                    return Ok(ToolExit { code: Some(i32::from(!ok)) });
                }
                (Tool::TextureBaker, "ttpf-bake") => {
                    let packs = value("--out-dir");
                    let kept = packs.join("data/a.txp").is_file();
                    if !kept {
                        fixture::pack(packs.parent().unwrap(), &value("--game-dir"));
                    }
                    out(if kept { "kept data/a.ttpf" } else { "baked data/a.ttpf textures=1 units=1 linear_bytes=9 packed_bytes=9" });
                    out("ttpf-bake PASS");
                }
                other => panic!("{other:?}"),
            }
            Ok(ToolExit { code: Some(0) })
        }
    }

    struct Bench {
        _dir: tempfile::TempDir,
        own: PathBuf,
        other: PathBuf,
        job: Job,
    }

    fn bench() -> Bench {
        let dir = tempfile::tempdir().unwrap();
        let (own, other, source) = (dir.path().join("Shinka"), dir.path().join("larp"), dir.path().join("jogo"));
        fixture::package(&own);
        fixture::source(&source);
        fixture::prepared_with(&other, b"do larp", Some(&source));
        fixture::pack(&other, &source);
        fs::write(other.join("lmb.toml"), format!("[meta]\ncache_dir = '{}'\n\n[graphics]\nupscaler_mode = \"perf\"\n", other.join("cache").display())).unwrap();
        for (name, text) in [("data/1/saves/a", "progresso"), ("data/1/save-backups/x/a", "antigo")] {
            fs::create_dir_all(other.join(name).parent().unwrap()).unwrap();
            fs::write(other.join(name), text).unwrap();
        }
        let bring = Bring { textures: true, settings: true, saves: true };
        Bench { job: Job { source, from: Some(other.clone()), bring, graphics: None, saves: None, shaders: None }, _dir: dir, own, other }
    }

    #[test]
    fn the_own_folder_works_after_the_other_installation_is_gone() {
        let b = bench();
        assert!(!examine(&b.own).unwrap().prepared);
        let before = fixture::listing(&b.other);
        let (tools, mut steps) = (Stand::default(), Vec::new());
        prepare(&b.own, &b.job, &tools, &AtomicBool::new(false), &mut |s| steps.push(s.title)).unwrap();
        fixture::assert_unchanged(&b.other, &before);
        for title in ["Copiando texturas", "Copiando jogos salvos", "Convertendo o executável com as DLLs do Shinka"] {
            assert!(steps.iter().any(|s| s == title), "{steps:?}");
        }
        let root = larp_launcher::resolved_root(&b.own).unwrap();
        for (program, _) in tools.ran.borrow().iter() {
            assert!(program.starts_with(root.join("tools")) || program.starts_with(b.own.join("tools")), "{}", program.display());
        }
        // Everything that could lead back is gone before the folder is used.
        fs::remove_dir_all(&b.other).unwrap();
        assert!(examine(&b.own).unwrap().prepared);
        assert_eq!(fs::read(b.own.join("shinka_runtime.dll")).unwrap(), b"runtime do shinka");
        assert_eq!(fs::read(b.own.join("data/1/saves/a")).unwrap(), b"progresso");
        assert!(!b.own.join("data/1/save-backups").exists());
        let toml = fs::read_to_string(b.own.join("lmb.toml")).unwrap();
        assert!(toml.contains("perf") && !toml.contains(&b.other.display().to_string()), "{toml}");
        let plan = launch::resolve(&root, &larp_launcher::discover::hardware()).unwrap();
        assert_eq!(plan.exe, root.join("ShinkaJogo.exe"));
        let gone = b.other.display().to_string().to_lowercase();
        assert!(plan.vars.iter().all(|(_, v)| !v.to_lowercase().contains(&gone)), "{:?}", plan.vars);
    }

    #[test]
    fn textures_already_prepared_need_no_room_again() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(space_needed(d.path(), 1000), 1100 + SPARE);
        let packs = d.path().join(PACKS_DIR).join("pack");
        fs::create_dir_all(&packs).unwrap();
        fs::write(packs.join("a.txp"), [0; 700]).unwrap();
        assert_eq!(space_needed(d.path(), 1000), 400 + SPARE);
        fs::write(packs.join("b.txp"), [0; 700]).unwrap();
        assert_eq!(space_needed(d.path(), 1000), SPARE);
    }

    #[test]
    fn it_can_prepare_everything_by_itself() {
        let mut b = bench();
        b.job.from = None;
        fs::remove_dir_all(&b.other).unwrap();
        prepare(&b.own, &b.job, &Stand::default(), &AtomicBool::new(false), &mut |_| ()).unwrap();
        assert!(examine(&b.own).unwrap().prepared);
        assert!(!b.own.join("data").exists());
        // Without the packs the record alone does not make it ready.
        fs::remove_dir_all(b.own.join(PACKS_DIR)).unwrap();
        assert!(!examine(&b.own).unwrap().prepared);
    }

    #[test]
    fn the_first_steps_choose_the_graphics_and_bring_saves_of_another_port() {
        let mut b = bench();
        b.job.from = None;
        let port = b.other.with_file_name("app.tequila.launcher");
        let save = "1A2B3C4D/saves/0009000000000001/00000000-0000-0000-0000-00001a2b3c4d/SARC0000~a/f";
        fs::create_dir_all(port.join("data").join(save).parent().unwrap()).unwrap();
        fs::write(port.join("data").join(save), b"progresso").unwrap();
        b.job.saves = Some(port.join("data/1A2B3C4D/saves"));
        b.job.graphics = Some((Preset::Basic, Box::new(Machine::sample())));
        prepare(&b.own, &b.job, &Stand { broken: true, ..Stand::default() }, &AtomicBool::new(false), &mut |_| ()).unwrap_err();
        // Another choice after a stop is the one that counts.
        b.job.graphics = Some((Preset::Ps5Pro, Box::new(Machine::sample())));
        prepare(&b.own, &b.job, &Stand::default(), &AtomicBool::new(false), &mut |_| ()).unwrap();
        assert_eq!(fs::read(b.own.join("data").join(save)).unwrap(), b"progresso");
        let settings = Settings::load(&larp_launcher::resolved_root(&b.own).unwrap()).unwrap();
        assert_eq!(crate::core::presets::active(settings.doc()), "ps5_pro");
        assert!(examine(&b.own).unwrap().prepared);
    }

    #[test]
    fn the_first_steps_choose_where_shaders_go_and_reuse_the_ones_of_this_pc() {
        let mut b = bench();
        let disk = b.own.with_file_name("outro disco");
        fs::create_dir_all(&disk).unwrap();
        fs::create_dir_all(b.other.join("cache/pipelines")).unwrap();
        fs::write(b.other.join("cache/pipelines/created-pipelines.bin"), b"VICPSOS1lista").unwrap();
        b.job.shaders = Some(shaders::Plan { place: Some(disk.clone()), from: Some(b.other.clone()), fresh: false });
        prepare(&b.own, &b.job, &Stand { broken: true, ..Stand::default() }, &AtomicBool::new(false), &mut |_| ()).unwrap_err();
        prepare(&b.own, &b.job, &Stand::default(), &AtomicBool::new(false), &mut |_| ()).unwrap();
        assert!(examine(&b.own).unwrap().prepared);
        assert!(disk.join(shaders::FOLDER).join("cache/pipelines/created-pipelines.bin").is_file());
        assert_eq!(shaders::look(&b.own).classic, shaders::State::Listed);
    }

    #[test]
    fn a_new_engine_in_the_package_asks_for_a_new_preparation() {
        let b = bench();
        assert!(!examine(&b.own).unwrap().outdated);
        prepare(&b.own, &b.job, &Stand::default(), &AtomicBool::new(false), &mut |_| ()).unwrap();
        assert!(!examine(&b.own).unwrap().outdated);
        fs::write(b.own.join("tools/shinka_runtime.dll"), b"motor novo").unwrap();
        let text = fs::read_to_string(b.own.join(PACKAGE)).unwrap();
        fs::write(b.own.join(PACKAGE), text.replace(&fixture::sha(b"runtime do shinka"), &fixture::sha(b"motor novo"))).unwrap();
        let own = examine(&b.own).unwrap();
        assert!(own.prepared && own.outdated);
        prepare(&b.own, &Job { from: None, ..b.job.clone() }, &Stand::default(), &AtomicBool::new(false), &mut |_| ()).unwrap();
        assert!(!examine(&b.own).unwrap().outdated);
        assert_eq!(fs::read(b.own.join("shinka_runtime.dll")).unwrap(), b"motor novo");
    }

    #[test]
    fn a_failed_conversion_says_why_and_the_next_run_reuses_the_copies() {
        let b = bench();
        let broken = Stand { broken: true, ..Stand::default() };
        let failed = prepare(&b.own, &b.job, &broken, &AtomicBool::new(false), &mut |_| ()).unwrap_err();
        let said = reason(&failed);
        let plain = reason(&anyhow::anyhow!("larp-convert.exe stopped with exit code 1. ERROR: resolving x.dll"));
        assert!(plain.starts_with("Uma ferramenta parou com este erro: resolving x.dll."), "{plain}");
        assert!(said.contains("listas diferentes") && !said.contains("scarlett-gut"), "{said}");
        assert!(!examine(&b.own).unwrap().prepared);
        let mut steps = Vec::new();
        prepare(&b.own, &b.job, &Stand::default(), &AtomicBool::new(false), &mut |s| steps.push(s.title)).unwrap();
        assert!(examine(&b.own).unwrap().prepared);
        assert!(!steps.iter().any(|s| s.starts_with("Copiando")), "{steps:?}");
    }

    #[test]
    fn stopping_and_changed_files_leave_nothing_half_done() {
        let b = bench();
        let stopped = prepare(&b.own, &b.job, &Stand::default(), &AtomicBool::new(true), &mut |_| ()).unwrap_err();
        assert!(stopped.is::<SetupCancelled>(), "{stopped:#}");
        // Stopped in the middle of the copy: no partial file stays, and the next run finishes.
        let cancel = AtomicBool::new(false);
        let stopped = prepare(&b.own, &b.job, &Stand::default(), &cancel, &mut |s| {
            if s.title == "Copiando jogos salvos" {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        assert!(stopped.unwrap_err().chain().any(|e| e.is::<SetupCancelled>()));
        assert!(!b.own.join("data").exists());
        prepare(&b.own, &b.job, &Stand::default(), &AtomicBool::new(false), &mut |_| ()).unwrap();
        assert!(examine(&b.own).unwrap().prepared && !b.own.join("data.part").exists());

        std::thread::sleep(Duration::from_millis(5));
        fs::write(b.own.join("tools/shinka_runtime.dll"), b"outra").unwrap();
        let changed = prepare(&b.own, &b.job, &Stand::default(), &AtomicBool::new(false), &mut |_| ()).unwrap_err();
        assert!(changed.to_string().contains("tools/shinka_runtime.dll"), "{changed:#}");
    }
}
