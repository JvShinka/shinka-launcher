//! What starting the game would do right now: executable, folder, arguments and variables.
//!
//! This is a read-only account of launch::prepare for a native installation. The start itself runs
//! the shared service (core/play.rs), which repeats every check, so this never replaces one. The
//! test at the end starts a harmless stand-in through that service and compares what it received.
use anyhow::{Context, Result, ensure};
use larp_settings::lmb_config::LmbConfig;
use larp_launcher::{
    discover::{self, Hardware, LaunchTarget},
    frontier, mods,
    native_setup::{self, ReadyShaders, ShaderSettings},
    sm86_fg, store,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct Launch {
    pub exe: PathBuf,
    pub folder: PathBuf,
    /// Empty for a native installation: the game takes everything from the variables.
    pub args: Vec<String>,
    pub vars: BTreeMap<String, String>,
    pub game_dir: PathBuf,
    pub notes: Vec<String>,
}

fn text(path: PathBuf) -> Result<String> {
    Ok(path.to_str().with_context(|| format!("{} não é um caminho válido", path.display()))?.to_owned())
}

/// Fails with the first thing that would stop the game from starting.
pub fn resolve(root: &Path, hw: &Hardware) -> Result<Launch> {
    let root = &larp_launcher::resolved_root(root)?;
    ensure!(
        discover::launch_target(root) == LaunchTarget::NativeDirect,
        "Esta instalação usa o formato antigo do motor. Os detalhes só aparecem para o formato atual."
    );
    let release = discover::verify_with_options(root, false).context("Os arquivos do jogo não passaram na conferência")?;
    let ready = native_setup::recorded_state(root).context("A preparação não está completa")?;
    let source = native_setup::launch_source(root, &ready).context("A pasta do jogo de origem não está disponível")?;
    let packs = native_setup::require_texture_bake(root, &source.dir).context("As texturas não estão prontas")?;

    let mut notes = Vec::new();
    let mut cfg = if root.join("lmb.toml").is_file() {
        store::load_lmb(root).context("O arquivo de configurações (lmb.toml) não pôde ser lido")?
    } else {
        notes.push("Ainda não há arquivo de configurações. Ele será criado com os valores padrão ao iniciar.".into());
        LmbConfig::default()
    };
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let inherited = frontier::inherited_env_cache_dir();
    let pack = match &ready.shaders {
        ReadyShaders::LocalPack(p) if p.hdr == ShaderSettings::of(&cfg).hdr => Some(p),
        _ => None,
    };
    if pack.is_none() {
        // Changes only this copy of the settings: the cache folder follows the shader version.
        let change = frontier::reconcile_cache_epoch_with_inherited(
            root, &mut cfg, frontier::ReleaseShaders::of(&release), local.as_deref(), inherited.as_deref(),
        );
        notes.extend(change.notice);
    }

    let host = frontier::Host::probe(root, cfg.effective_console() == "series-s", hw.clone());
    let (mut vars, warnings) = variables(root, &cfg, &host)?;
    notes.extend(warnings);
    let inventory = mods::inventory::scan(root, &cfg, local.as_deref());
    if cfg.mods.clean_launch {
        for key in ["LARP_NO_MODS", "VISE_XINPUT_NO_BOOTSTRAP", "VISE_DISABLE_BOOTSTRAP"] {
            vars.insert(key.into(), "1".into());
        }
    } else if inventory.has_reshade && inventory.vise_active() {
        vars.entry("VISE_MENU_OVERLAY".into()).or_insert_with(|| "dx12".into());
    }

    let overridden = |key: &str| cfg.overrides.keys().any(|k| k.trim().eq_ignore_ascii_case(key));
    let mut default = |key: &str, value: String| {
        if !overridden(key) {
            vars.insert(key.into(), value);
        }
    };
    if packs.sealed {
        default("LARP_TTPF_PACKS_SEAL", "preflight".into());
    }
    if native_setup::has_direct_storage(root) {
        default("LARP_PC_DSTORAGE", "1".into());
    } else {
        notes.push("Faltam as DLLs do DirectStorage ao lado do jogo, então os pacotes de texturas não são usados.".into());
    }
    let streamline = ["bin/streamline", "bin/dlss"]
        .map(|d| root.join(d))
        .into_iter()
        .chain(cfg.overrides.iter().find(|(k, v)| k.trim().eq_ignore_ascii_case("LARP_DLSS_PATH") && !v.is_empty()).map(|(_, v)| root.join(v)))
        .find(|d| d.join("sl.interposer.dll").is_file())
        .unwrap_or_else(|| root.join("bin/streamline"));
    for (key, dir) in [
        ("LARP_STREAMLINE_DIR", streamline),
        ("LARP_FSR_PATH", root.join("bin/fsr")),
        ("LARP_XESS_PATH", root.join("bin/xess")),
    ] {
        if dir.is_dir() && std::env::var_os(key).is_none() {
            default(key, text(dir)?);
        }
    }
    if std::env::var_os("LARP_DLSS_PATH").is_none()
        && let Some(dir) = ["bin/dlss", "bin/streamline", "streamline", "dlss"]
            .into_iter()
            .find(|d| root.join(d).join("nvngx_dlss.dll").is_file())
    {
        default("LARP_DLSS_PATH", text(root.join(dir))?);
    }
    if let Some(pack) = pack {
        for (key, value) in &pack.switches {
            default(key, value.clone());
        }
        if let Some(table) = &pack.tune_table {
            default("LARP_SHADER_TUNE_JSON", text(root.join(table))?);
        }
    }
    if cfg.graphics.prewarm_tier != "full" {
        default("LARP_PREWARM_TIER", cfg.graphics.prewarm_tier.clone());
    }
    vars.entry("LARP_SHADER_PACK_ONLY".into()).or_insert_with(|| "0".into());
    let data = text(root.join(vars.get("LARP_DATA_DIR").map_or("data", String::as_str)))?;
    let cache = match pack {
        Some(pack) => pack.cache_dir.clone(),
        None => frontier::resolved_cache_dir_with_inherited(root, &cfg, local.as_deref(), inherited.as_deref()),
    };
    for (key, value) in [
        ("LARP_GAME_DIR", text(root.join(&source.dir))?),
        ("LARP_TTPF_PACKS", text(root.join(native_setup::PACKS_DIR))?),
        ("LARP_DATA_DIR", data),
        ("LARP_CACHE_DIR", text(root.join(cache))?),
        ("LARP_PROGRESS_FILE", text(root.join("logs").join("prewarm-progress.json"))?),
        ("LARP_CONFIG", text(root.join("lmb.toml"))?),
    ] {
        vars.insert(key.into(), value);
    }
    vars.retain(|key, _| !larp_settings::lmb_config::is_retired_ownership_override(key));
    Ok(Launch {
        folder: release.exe.parent().context("O executável não tem pasta")?.to_owned(),
        exe: release.exe.clone(),
        args: Vec::new(),
        vars,
        game_dir: source.dir,
        notes,
    })
}

/// v07_env writes the SM86 proxy's own settings when that proxy is installed and in use. Naming the
/// proxy beforehand makes it skip that step, so nothing is written here.
fn variables(root: &Path, cfg: &LmbConfig, host: &frontier::Host) -> Result<(BTreeMap<String, String>, Vec<String>)> {
    const PROXY: &str = "LARP_SM86_FG_DLL";
    let named = cfg.overrides.keys().any(|k| k.trim().eq_ignore_ascii_case(PROXY));
    if named || !sm86_fg::is_installed(root) {
        return frontier::v07_env(root, cfg, host);
    }
    let mut copy = cfg.clone();
    copy.overrides.insert(PROXY.into(), text(sm86_fg::proxy_path(root))?);
    let (mut vars, notes) = frontier::v07_env(root, &copy, host)?;
    if vars.get("LARP_SM86_FG").is_none_or(|v| v != "1") {
        vars.remove(PROXY);
    }
    Ok((vars, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{fixture, guard, play, prefs::Prefs};
    use std::{fs, process::Command, time::{Duration, Instant}};

    const CHILD: &str = "SHINKA_TEST_PLAY";

    fn hardware() -> Hardware {
        Hardware { vendor: Some(0x1002), ..Default::default() }
    }

    fn standin() -> Vec<u8> {
        let exe = std::env::current_exe().unwrap();
        let path = exe.parent().and_then(Path::parent).unwrap().join("examples/standin.exe");
        fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// Points HKEY_CURRENT_USER at a private hive file, because the shared service registers the
    /// executable in the user's registry and a test must not.
    fn private_registry(file: &Path) {
        use windows::{Win32::System::Registry::*, core::HSTRING};
        unsafe {
            let mut key = HKEY::default();
            RegLoadAppKeyW(&HSTRING::from(file), &mut key, KEY_ALL_ACCESS.0, REG_PROCESS_APPKEY, None).ok().unwrap();
            RegOverridePredefKey(HKEY_CURRENT_USER, Some(key)).ok().unwrap();
        }
    }

    /// Runs in a process of its own, started by the next test with private folders.
    #[test]
    fn supervised_start_in_a_child_process() {
        let Some(root) = std::env::var_os(CHILD).map(PathBuf::from) else { return };
        private_registry(&root.with_file_name("registro.dat"));
        assert_eq!(play::supervise(&root).unwrap(), 7);
    }

    #[test]
    fn the_start_uses_exactly_the_planned_executable_folder_arguments_and_variables() {
        // Every launch on this computer shares one lock. Someone using the original launcher goes first.
        assert_eq!(fixture::launchers(), Vec::<String>::new(), "feche os outros launchers e o jogo antes deste teste");
        let dir = tempfile::tempdir().unwrap();
        let base = larp_launcher::resolved_root(dir.path()).unwrap();
        let (root, game, state) = (base.join("jogo preparado"), base.join("origem"), base.join("estado"));
        fixture::source(&game);
        fixture::prepared_with(&root, &standin(), Some(&game));
        fixture::pack(&root, &game);
        fs::write(root.join("lmb.toml"), "[graphics]\nupscaler = \"off\"\n\n[overrides]\nLARP_TESTE = \"sim\"\n").unwrap();
        let mut prefs = Prefs::load(&state);
        prefs.set_writable(&root, true);
        prefs.save(&state).unwrap();

        let me = std::env::current_exe().unwrap();
        let mut child = Command::new(me)
            .args(["--exact", "core::launch::tests::supervised_start_in_a_child_process", "--nocapture"])
            .env(CHILD, &root)
            .env("SHINKA_STATE_DIR", &state)
            .env("LOCALAPPDATA", base.join("local"))
            .env("SHINKA_HARDWARE", serde_json::to_string(&hardware()).unwrap())
            .stdout(fs::File::create(base.join("saida.txt")).unwrap())
            .stderr(fs::File::create(base.join("erro.txt")).unwrap())
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(40);
        let seen = root.join("standin.json");
        while !seen.is_file() && child.try_wait().unwrap().is_none() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        let noise = || fs::read_to_string(base.join("saida.txt")).unwrap() + &fs::read_to_string(base.join("erro.txt")).unwrap();
        assert!(seen.is_file(), "{}", noise());
        // While it runs, Shinka sees the game and refuses other writes.
        assert!(guard::activity(&root).iter().any(|b| matches!(b, guard::Block::Game(_))));
        fs::write(root.join("continuar"), b"").unwrap();
        assert!(child.wait().unwrap().success(), "{}", noise());

        let got: serde_json::Value = serde_json::from_slice(&fs::read(&seen).unwrap()).unwrap();
        let session: serde_json::Value = serde_json::from_slice(&fs::read(root.join("logs/session.json")).unwrap()).unwrap();
        assert_eq!((&session["exit_code"], &session["pending"]), (&7.into(), &false.into()));

        // The same plan, made where the variables of this test process match the child's.
        let before = fixture::listing(&root);
        let plan = resolve(&root, &hardware()).unwrap();
        fixture::assert_unchanged(&root, &before);
        assert_eq!(got["exe"], plan.exe.to_str().unwrap());
        assert_eq!(got["folder"], plan.folder.to_str().unwrap());
        assert_eq!(got["args"], serde_json::json!(plan.args));
        let mut received: BTreeMap<String, String> = serde_json::from_value(got["vars"].clone()).unwrap();
        let mut planned = plan.vars.clone();
        // The cache lives under LOCALAPPDATA, which is private to the child.
        let name = |m: &mut BTreeMap<String, String>| PathBuf::from(m.remove("LARP_CACHE_DIR").unwrap()).file_name().unwrap().to_owned();
        assert_eq!(name(&mut received), name(&mut planned));
        assert_eq!(received, planned);
        assert_eq!(planned["LARP_TESTE"], "sim");
        assert_eq!(planned["LARP_GAME_DIR"], game.to_str().unwrap());
    }

    #[test]
    fn a_plan_names_what_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let (root, game) = (dir.path().join("jogo"), dir.path().join("origem"));
        fixture::prepared_with(&root, b"exe", Some(&game));
        let why = |root: &Path| format!("{:#}", resolve(root, &hardware()).unwrap_err());
        assert!(why(&root).starts_with("A pasta do jogo de origem não está disponível"), "{}", why(&root));
        fixture::source(&game);
        assert!(why(&root).starts_with("As texturas não estão prontas"), "{}", why(&root));
        fixture::pack(&root, &game);
        assert!(resolve(&root, &hardware()).is_ok());
        fs::write(root.join("ShinkaJogo.exe"), b"trocado").unwrap();
        assert!(why(&root).starts_with("Os arquivos do jogo não passaram"), "{}", why(&root));
    }

    /// Only reads: nothing is started. Skipped on computers without the installation.
    #[test]
    fn the_real_install_gives_a_complete_plan_without_being_touched() {
        let Some(root) = fixture::real_install() else { return };
        let before = fixture::listing(&root);
        let plan = resolve(&root, &hardware());
        fixture::assert_unchanged(&root, &before);
        let plan = plan.unwrap();
        let root = larp_launcher::resolved_root(&root).unwrap();
        assert_eq!((&plan.exe, &plan.folder), (&root.join("ShinkaJogo.exe"), &root));
        assert!(plan.args.is_empty());
        for key in ["LARP_GAME_DIR", "LARP_CONFIG", "LARP_CACHE_DIR", "LARP_DATA_DIR", "LARP_TTPF_PACKS"] {
            assert!(Path::new(&plan.vars[key]).is_absolute(), "{key}");
        }
        assert!(plan.vars.values().all(|v| !v.to_ascii_lowercase().contains("larp-launcher")));
    }
}
