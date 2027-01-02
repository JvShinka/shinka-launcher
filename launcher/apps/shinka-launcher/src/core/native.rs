//! The second engine: the game as a Windows program made on this computer from the user's own copy
//! (Tequila, after Hustler and Darner, all GPL-3.0-or-later). It lives in `nativo` inside Shinka's
//! folder with its own cache and its own copy of the saves, so the classic engine never notices it.
use super::{crowd, nvidia, own, rays};
use anyhow::{Context, Result, ensure};
use larp_launcher::{launch::Step, native_setup, store};
use larp_settings::lmb_config::LmbConfig;
use larp_settings_core::toml::{LmbDoc, LmbValue, parse_tolerant_bool};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const FOLDER: &str = "nativo";
pub const STARTER: &str = "ShinkaNativo.exe";
const GAME: &str = "game_scarlett_master.exe";
/// Where its saves and settings are, inside Shinka's folder.
pub const DATA: &str = "nativo/dados";
/// The game's own identity, the name of its folder of saves in both engines.
pub const TITLE: &str = "7952987A";

type Lines = BTreeMap<String, String>;

pub fn available(root: &Path) -> bool {
    root.join(FOLDER).join(STARTER).is_file()
}

/// Shinka's choices in the words of the native engine. Keys it shares with the classic one go as they are.
pub fn translate(cfg: &LmbConfig, doc: &LmbDoc) -> Lines {
    let g = &cfg.graphics;
    let switch = |on: bool| if on { "on" } else { "off" }.to_owned();
    let mut out = Lines::new();
    for (key, value) in &g.game {
        let value = match value.as_str() {
            "true" => "on",
            "false" => "off",
            v => v,
        };
        if value != "default" {
            let key = if key == "soft_shadows" { "shadow_soft_shadows" } else { key };
            out.insert(key.to_owned(), value.to_owned());
        }
    }
    // Unsaid, the engine turns the parallel queue on, and light and shadows flicker with it.
    for key in ["async_compute_enabled", "vrs_enabled"] {
        out.entry(key.into()).or_insert_with(|| "off".into());
    }
    let mut set = |key: &str, value: String| out.insert(key.into(), value);
    if cfg.display.resolution.contains('x') {
        set("resolution", cfg.display.resolution.clone());
    }
    set("upscaler", g.upscaler.trim_end_matches("-rr").to_owned());
    // With Ray Reconstruction on, its own mode decides the size the classic engine draws at; the native one has a single mode for both.
    let rr = !matches!(g.rr_mode.as_str(), "off" | "default" | "");
    // Ultra quality is not among the choices of Ray Reconstruction, so there the choice of DLSS itself stands.
    let own = !rr || g.upscaler_mode == "ultra-quality";
    // Shinka shortens two of the names, and the native engine ignores a word it does not know.
    let mode = match if own { g.upscaler_mode.as_str() } else { g.rr_mode.as_str() } {
        "perf" => "performance".to_owned(),
        "ultra-perf" => "ultra performance".to_owned(),
        other => other.replace('-', " "),
    };
    set("upscaler_mode", mode);
    // The same model as the normal engine, also where the person named none.
    let (key, usual) = larp_launcher::frontier::RR_MODEL;
    let model = cfg.overrides.iter().find(|(k, _)| k.trim().eq_ignore_ascii_case(key)).map_or(usual.into(), |(_, v)| v.trim().to_ascii_lowercase());
    if matches!(model.as_str(), "d" | "e" | "f") {
        set("rr_preset", model);
    }
    // The lighter presets turn Ray Reconstruction off with its own switch and leave its mode alone.
    let cleaned = g.rr_mode != "off" && doc.get("graphics", "ray_reconstruction").and_then(LmbValue::scalar_text).is_none_or(|v| parse_tolerant_bool(&v) != Some(false));
    set("ray_reconstruction", switch(cleaned));
    set("beer_rr", switch(cleaned && g.rt_ultra != "off"));
    // Path tracing needs Ray Reconstruction to clean it, so it is not asked for without it.
    let path = doc.get("graphics", "path_tracing").and_then(LmbValue::scalar_text).filter(|v| cleaned && matches!(v.as_str(), "lite" | "full"));
    set("path_tracing", path.unwrap_or_else(|| "off".into()));
    set("standalone_rtao", switch(rays::is_on(cfg, rays::OCCLUSION)));
    set("frame_generation", g.frame_generation.clone());
    if matches!(g.frame_generator.as_str(), "dlss" | "fsr" | "xess") {
        set("frame_generator", g.frame_generator.clone());
    }
    set("reflex", g.reflex.clone());
    set("depth_of_field", switch(g.depth_of_field));
    set("vignette", switch(g.vignette));
    set("heat_haze", switch(g.heatwave));
    set("rain_fix", switch(g.rain_fix));
    // Only "all" plays the opening film, as in the classic engine. The films inside the game always play.
    set("skip_intro", switch(g.movies != "all"));
    if let Some(n) = doc.get("graphics", "sharpening").and_then(LmbValue::scalar_text).and_then(|t| t.parse::<f64>().ok()) {
        set("upscaler_sharpening", if n < 0.05 { "off".into() } else { format!("{n:.1}") });
    }
    set("tree_tessellation_enabled", switch(g.tree_tessellation_enabled));
    if matches!(g.dlss_preset.as_str(), "j" | "k" | "l" | "m") {
        set("dlss_preset", g.dlss_preset.clone());
    }
    // The normal amount is left unsaid, so one chosen in the game's own menu stays.
    for c in crowd::CROWDS {
        let amount = crowd::amount(cfg, c);
        if amount != crowd::NORMAL {
            set(c.native, amount.into());
        }
    }
    // Said outright, so a lower cap of the game's own never holds the frames back.
    // The engine has no "no limit": any word it does not know leaves the game's own 30, so 0 is its highest.
    set("frame_rate", match cfg.display.frame_rate {
        0 => "240".into(),
        n @ (20 | 25 | 30 | 40 | 60 | 80 | 100 | 120 | 144 | 240) => n.to_string(),
        _ => "60".into(),
    });
    out
}

/// Without NVIDIA's files the native engine would fall to its own plain upscaler, so FSR is asked for
/// instead. The choice in `lmb.toml` stays, and DLSS comes back at the first start with the files in place.
fn possible(mut lines: Lines, files: nvidia::Files) -> Lines {
    let mut swap = |key: &str, from: &str, to: &str| {
        if let Some(v) = lines.get_mut(key).filter(|v| *v == from) {
            to.clone_into(v);
        }
    };
    if !files.dlss {
        swap("upscaler", "dlss", "fsr");
    }
    if !files.reconstruction {
        swap("ray_reconstruction", "on", "off");
        swap("beer_rr", "on", "off");
        swap("path_tracing", "lite", "off");
        swap("path_tracing", "full", "off");
    }
    if !files.generation {
        swap("frame_generator", "dlss", "fsr");
    }
    lines
}

fn parse(text: &str) -> Lines {
    text.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned())).collect()
}

/// The new text of settings.ini. Only what changed in Shinka since the last start is written,
/// so what was chosen in the game's own menu stays. What Shinka wrote and no longer asks for goes away:
/// otherwise a lighter preset would keep the heavy values of the one before it.
fn merged(ini: &str, before: &Lines, now: &Lines) -> String {
    let changed: Lines = now.iter().filter(|(k, v)| before.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), v.clone())).collect();
    let stays = |l: &&str| {
        let Some((k, v)) = l.split_once('=').map(|(k, v)| (k.trim(), v.trim())) else { return true };
        let left_over = !now.contains_key(k) && before.get(k).is_some_and(|old| old == v);
        !changed.contains_key(k) && !left_over
    };
    let mut out: Vec<String> = ini.lines().filter(stays).map(str::to_owned).collect();
    out.extend(changed.iter().map(|(k, v)| format!("{k} = {v}")));
    out.join("\r\n") + "\r\n"
}

/// Turned off inside the game, generated frames stayed off at every start while Shinka kept showing 2x.
/// What Shinka shows for them is what the game starts with, so a value the game changed counts as not written yet.
fn noticed(mut before: Lines, ini: &Lines) -> Lines {
    before.retain(|k, v| !matches!(k.as_str(), "frame_generation" | "frame_generator") || ini.get(k) == Some(v));
    before
}

/// Writes beside the file first, so an interrupted start never leaves half of it.
fn put(path: &Path, text: &str) -> Result<()> {
    let part = path.with_extension("part");
    fs::write(&part, text).and_then(|()| fs::rename(&part, path)).with_context(|| format!("{} não pôde ser gravado", path.display()))
}

fn read(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        other => other.with_context(|| format!("{} não pôde ser lido", path.display())),
    }
}

/// The first time, the native engine gets a copy of the saves of the other one.
pub fn seed(root: &Path) -> Result<PathBuf> {
    let data = root.join(FOLDER).join("dados");
    let title = data.join(TITLE);
    let own = root.join("data").join(TITLE);
    if !title.exists() {
        let part = data.join("copiando");
        if part.exists() {
            fs::remove_dir_all(&part)?;
        }
        fs::create_dir_all(&part)?;
        for folder in ["saves", "storage"].iter().filter(|f| own.join(f).is_dir()) {
            own::copy_checked(&own.join(folder), &part.join(folder))?;
        }
        fs::rename(&part, &title)?;
        println!("Jogos salvos copiados para o render nativo. Os originais não mudaram.");
    }
    Ok(data)
}

/// The folder of the native engine's saves and settings, ready to be used.
fn data(root: &Path, cfg: &LmbConfig, doc: &LmbDoc) -> Result<PathBuf> {
    let data = seed(root)?;
    // A restore the computer interrupted is undone before the game reads anything.
    larp_launcher::saves::recover_now_in(root, DATA).context("Os jogos salvos não puderam ser conferidos")?;
    let title = data.join(TITLE);
    let (ini, last) = (title.join("settings.ini"), title.join("shinka-ultimo.txt"));
    let now = possible(translate(cfg, doc), nvidia::look(root));
    let text = read(&ini)?;
    let before = noticed(parse(&read(&last)?), &parse(&text));
    if before != now {
        put(&ini, &merged(&text, &before, &now))?;
        put(&last, &(now.iter().map(|(k, v)| format!("{k} = {v}")).collect::<Vec<_>>().join("\r\n") + "\r\n"))?;
    }
    let keys = title.join("controls.ini");
    if !keys.exists() {
        let c = &cfg.controls;
        let centre = doc.get("controls", "vehicle_auto_center").and_then(LmbValue::scalar_text).unwrap_or_else(|| "auto".into());
        put(&keys, &format!("sensitivity = {}\r\ninvert_y = {}\r\nkeyboard_driving = {}\r\nvehicle_auto_center = {centre}\r\n", c.sensitivity, u8::from(c.invert_y), u8::from(c.keyboard_driving)))?;
    }
    Ok(data)
}

/// Light from other surfaces that does not come and go in patches. On unless the person's own `[overrides]` say no: it costs some frames a second.
fn steady_light(cfg: &LmbConfig) -> bool {
    let said = cfg.overrides.iter().find(|(k, _)| k.trim().eq_ignore_ascii_case("LARP_STEADY_INDIRECT_LIGHT"));
    said.and_then(|(_, v)| parse_tolerant_bool(v)).unwrap_or(true)
}

/// Everything the starter needs, without starting it.
pub fn command(root: &Path) -> Result<Command> {
    let folder = root.join(FOLDER);
    let starter = folder.join(STARTER);
    ensure!(starter.is_file(), "O render nativo não está nesta pasta do Shinka");
    let cfg = store::load_lmb(root)?;
    let doc = LmbDoc::parse(&read(&root.join("lmb.toml"))?);
    let source = native_setup::recorded_source(root).context("A pasta do jogo de origem não é conhecida")?;
    let game = source.join(GAME);
    ensure!(game.is_file(), "Não encontrei o {GAME} em {}", source.display());
    let data = data(root, &cfg, &doc)?;
    let (cache, logs) = (folder.join("cache"), root.join("logs"));
    fs::create_dir_all(&cache)?;
    fs::create_dir_all(&logs)?;
    let mut cmd = Command::new(starter);
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().to_ascii_uppercase().starts_with("LARP_") {
            cmd.env_remove(name);
        }
    }
    // The size of the picture is only heard at the start. Unsaid, the game draws for 3840x2160 whatever the monitor is.
    if let Some(size) = larp_launcher::frontier::effective_resolution(&cfg, &larp_launcher::discover::hardware()) {
        cmd.env("LARP_RESOLUTION", size);
    }
    let bin = root.join("bin");
    cmd.current_dir(&folder)
        .arg("run")
        .arg(&game)
        .args(["--execute", "--console", cfg.effective_console()])
        .stdin(Stdio::null())
        .env("LARP_ENGINE", "native")
        .env("SHINKA_NATIVE_ONLY", "1")
        .env("LARP_LOG", "info")
        .env("NO_COLOR", "1")
        .env("LARP_GAME_DIR", &source)
        .env("LARP_DATA_DIR", data)
        .env("LARP_CACHE_DIR", cache)
        .env("LARP_MODS_DIR", super::native_mods::folder(root))
        .env("LARP_LOG_FILE", logs.join("nativo.log"))
        .env("LARP_MNK_BINDINGS", folder.join("bindings.ini"))
        .env("LARP_DLSS_PATH", bin.join("streamline"))
        .env("LARP_STREAMLINE_DIR", bin.join("streamline"))
        .env("LARP_FSR_PATH", bin.join("fsr"))
        .env("LARP_XESS_PATH", bin.join("xess"))
        .env("LARP_RT", "hardware")
        // Otherwise the engine asks NVIDIA's driver to force Resizable BAR, which only an administrator may do.
        .env("LARP_PC_REBAR_PROFILE", "0")
        // Streamline holds the window only while frames are generated. Otherwise the end of a frame (Ray Reconstruction) never runs beside the next one.
        .env("LARP_SL_ON_DEMAND", "1")
        .env("LARP_WEATHER_FIX", if cfg.graphics.weather_fix { "1" } else { "0" })
        .env("LARP_STEADY_INDIRECT_LIGHT", if steady_light(&cfg) { "1" } else { "0" });
    if cfg.mods.clean_launch {
        cmd.env("LARP_NO_MODS", "1");
    }
    Ok(cmd)
}

/// What the starter says when it gives up, before the reason in its own words.
const REFUSAL: &str = "O render nativo não abriu: ";

/// Why the native engine did not open, from the play log: what it means for the person, and its own words.
pub fn refusal(log: &str) -> Option<(&'static str, String)> {
    const KNOWN: [(&str, &str); 10] = [
        ("another version of the game", "A sua cópia do jogo é de outra versão, e o render nativo só funciona com uma."),
        ("Resizable BAR", "O Resizable BAR está desligado, e o render nativo precisa dele. Ligue na BIOS: Resizable BAR e Above 4G Decoding ligados, CSM desligado. Na AMD, ele se chama Smart Access Memory."),
        ("no graphics card", "Nenhuma placa de vídeo respondeu. Atualize o driver em Diagnóstico, Instalação."),
        ("no Direct3D 12 device", "A placa não abriu o DirectX 12. Atualize o driver em Diagnóstico, Instalação."),
        ("lacks", "A placa ou o driver não tem tudo o que o render nativo pede. Atualize o driver em Diagnóstico, Instalação. Se continuar, esta placa só roda o motor normal."),
        ("graphics card", "A placa de vídeo não respondeu. Atualize o driver em Diagnóstico, Instalação, e reinicie o PC."),
        ("free on the disk", "Falta espaço no disco para preparar o render nativo."),
        ("Visual C++", "Falta o Visual C++ da Microsoft. Instale em Diagnóstico, Instalação."),
        ("ended while starting", "O jogo fechou enquanto abria. Crie o relatório de erros para descobrir a causa."),
        ("Access is denied", "O Windows bloqueou um arquivo. Veja se o antivírus tirou algo da pasta do Shinka."),
    ];
    let why = log.lines().rev().find_map(|l| l.split_once(REFUSAL)).map(|(_, why)| why.trim().to_owned())?;
    let plain = KNOWN.iter().find(|(said, _)| why.contains(said)).map_or("O motivo está abaixo, como o motor escreveu.", |(_, plain)| plain);
    Some((plain, why))
}

/// Runs the game with the native engine and stays until it closes. Without `records`, it writes only what went wrong.
pub fn run(root: &Path, records: bool, on_step: &dyn Fn(Step) -> Result<()>) -> Result<i32> {
    println!("Motor: render nativo");
    use std::os::windows::process::CommandExt;
    // The starter is a console program. Its words already go to the play log, so no black window.
    const NO_WINDOW: u32 = 0x0800_0000;
    let mut command = command(root)?;
    if !records {
        command.env("LARP_LOG", super::play::ERRORS_ONLY);
    }
    on_step(Step::Checked)?;
    on_step(Step::Opening)?;
    let mut game = command.creation_flags(NO_WINDOW).spawn().context("O render nativo não pôde ser aberto")?;
    let _ = on_step(Step::Opened);
    Ok(game.wait()?.code().unwrap_or(-1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::fixture;

    fn said(text: &str) -> Lines {
        let doc = LmbDoc::parse(text);
        translate(&LmbConfig::from_document(doc.clone()), &doc)
    }

    #[test]
    fn the_choices_of_shinka_reach_the_native_engine_in_its_words() {
        let got = said("[display]\nresolution = \"2560x1440\"\n[graphics]\nupscaler = \"dlss\"\nupscaler_mode = \"ultra-quality\"\nrr_mode = \"quality\"\nray_reconstruction = true\nrt_ultra = \"rr\"\nfg_backend = \"dlss_streamline\"\nfg_multiplier = \"2x\"\nlatency_mode = \"reflex_boost\"\ndepth_of_field = false\nsharpening = 0.2\nsoft_shadows = \"high\"\n");
        for (key, value) in [("resolution", "2560x1440"), ("upscaler", "dlss"), ("upscaler_mode", "ultra quality"), ("ray_reconstruction", "on"), ("beer_rr", "on"), ("depth_of_field", "off"), ("frame_rate", "240"), ("frame_generation", "2x"), ("reflex", "boost"), ("upscaler_sharpening", "0.2"), ("shadow_soft_shadows", "high")] {
            assert_eq!(got.get(key).map(String::as_str), Some(value), "{key}: {got:#?}");
        }
        assert!(got.values().all(|v| v != "true" && v != "false" && v != "default"), "{got:#?}");
    }

    #[test]
    fn a_frame_cap_the_engine_knows_is_passed_on_as_it_is() {
        for (chosen, sent) in [("0", "240"), ("30", "30"), ("60", "60"), ("144", "144"), ("75", "60")] {
            assert_eq!(said(&format!("[display]\nframe_rate = {chosen}\n"))["frame_rate"], sent, "{chosen}");
        }
    }

    #[test]
    fn the_queue_that_makes_light_flicker_is_off_until_the_person_asks_for_it() {
        let unsaid = said("");
        assert_eq!((unsaid["async_compute_enabled"].as_str(), unsaid["vrs_enabled"].as_str()), ("off", "off"));
        assert_eq!(said("[raw_block]\nasync_compute_enabled = true\n")["async_compute_enabled"], "on");
    }

    #[test]
    fn both_engines_use_the_same_model_of_reconstruction() {
        assert_eq!(said("")["rr_preset"], "d");
        assert_eq!(said("[overrides]\nLARP_DLSS_RR_PRESET = \"F\"\n")["rr_preset"], "f");
        assert!(!said("[overrides]\nLARP_DLSS_RR_PRESET = \"auto\"\n").contains_key("rr_preset"));
    }

    #[test]
    fn path_tracing_and_occlusion_reach_the_native_engine() {
        let off = said("");
        assert_eq!((off["path_tracing"].as_str(), off["standalone_rtao"].as_str()), ("off", "off"));
        assert_eq!(said("[graphics]\npath_tracing = \"full\"\n")["path_tracing"], "full");
        assert_eq!(said("[graphics]\npath_tracing = \"full\"\nray_reconstruction = false\n")["path_tracing"], "off");
        assert_eq!(said("[overrides]\nLARP_STANDALONE_RTAO = \"1\"\n")["standalone_rtao"], "on");
    }

    #[test]
    fn light_is_steady_in_the_native_engine_unless_the_person_says_no() {
        let of = |text: &str| steady_light(&LmbConfig::from_document(LmbDoc::parse(text)));
        assert!(of("") && of("[overrides]\nLARP_STEADY_INDIRECT_LIGHT = \"1\"\n"));
        assert!(!of("[overrides]\nLARP_STEADY_INDIRECT_LIGHT = \"0\"\n") && !of("[overrides]\nlarp_steady_indirect_light = \"off\"\n"));
    }

    #[test]
    fn a_refusal_of_the_engine_is_said_in_plain_words() {
        let (plain, why) = refusal("Motor: render nativo\nO render nativo não abriu: RTX runs without Resizable BAR, and the Native version needs it\noutra linha\n").unwrap();
        assert!(plain.contains("BIOS") && why.starts_with("RTX runs"), "{plain} {why}");
        assert!(refusal("O render nativo não abriu: Card lacks mesh shaders").unwrap().0.contains("driver"));
        assert!(refusal("O render nativo não abriu: algo novo").unwrap().1.contains("algo novo"));
        assert_eq!(refusal("Motor: render nativo\ntitle exited with 1"), None);
    }

    #[test]
    fn fewer_people_and_cars_reach_the_native_engine_and_the_normal_amount_is_unsaid() {
        let normal = said("");
        assert!(!normal.contains_key("crowd_density") && !normal.contains_key("traffic_density"));
        let fewer = said("[overrides]\nLARP_CROWD_DENSITY = \"50%\"\nLARP_TRAFFIC_DENSITY = \"25%\"\n");
        assert_eq!((fewer["crowd_density"].as_str(), fewer["traffic_density"].as_str()), ("50%", "25%"));
        // Back to normal, what Shinka wrote goes away.
        let ini = merged("", &Lines::new(), &fewer);
        assert!(!parse(&merged(&ini, &fewer, &normal)).contains_key("crowd_density"));
    }

    #[test]
    fn the_opening_film_is_left_out_as_in_the_classic_engine() {
        for (movies, skipped) in [("", "on"), ("movies = \"off\"\n", "on"), ("movies = \"intro\"\n", "on"), ("movies = \"all\"\n", "off")] {
            assert_eq!(said(&format!("[graphics]\n{movies}"))["skip_intro"], skipped, "{movies}");
        }
    }

    #[test]
    fn without_the_files_of_nvidia_the_native_engine_is_asked_for_fsr() {
        let wanted = said("[graphics]\nupscaler = \"dlss\"\nrr_mode = \"quality\"\nray_reconstruction = true\nrt_ultra = \"rr\"\nfg_backend = \"dlss_streamline\"\nfg_multiplier = \"2x\"\n");
        let got = possible(wanted.clone(), nvidia::Files::default());
        for (key, value) in [("upscaler", "fsr"), ("ray_reconstruction", "off"), ("beer_rr", "off")] {
            assert_eq!(got[key], value, "{key}");
        }
        assert!(got.values().all(|v| v != "dlss"), "{got:#?}");
        assert_eq!(got["upscaler_mode"], wanted["upscaler_mode"]);
        // With them, nothing is touched, and the change reaches the game's own file by itself.
        let all = nvidia::Files { dlss: true, reconstruction: true, generation: true };
        assert_eq!(possible(wanted.clone(), all), wanted);
        assert_eq!(parse(&merged(&merged("", &Lines::new(), &got), &got, &wanted))["upscaler"], "dlss");
        // Another upscaler does not depend on them.
        let fsr = said("[graphics]\nupscaler = \"xess\"\n");
        assert_eq!(possible(fsr, nvidia::Files::default())["upscaler"], "xess");
    }

    /// Only reads. Skipped on computers without the installation.
    #[test]
    fn the_real_settings_can_be_said_to_the_native_engine() {
        let Some(root) = fixture::real_install() else { return };
        let got = translate(&store::load_lmb(&root).unwrap(), &LmbDoc::parse(&read(&root.join("lmb.toml")).unwrap()));
        got.iter().for_each(|(k, v)| println!("NATIVO {k} = {v}"));
        assert!(["off", "dlss", "fsr", "xess"].contains(&&*got["upscaler"]), "{}", got["upscaler"]);
        assert!(got.len() > 20 && got.keys().all(|k| !k.contains(char::is_whitespace)));
    }

    #[test]
    fn a_choice_made_inside_the_game_stays_until_shinka_changes_the_same_one() {
        let of = |v: &str| parse(v);
        let first = merged("", &Lines::new(), &of("a = 1\nb = 2"));
        assert_eq!(of(&first), of("a = 1\nb = 2"));
        let played = first.replace("a = 1", "a = 9") + "menu = sim\r\n";
        assert_eq!(of(&merged(&played, &of("a = 1\nb = 2"), &of("a = 1\nb = 3"))), of("a = 9\nb = 3\nmenu = sim"));
        assert_eq!(of(&merged(&played, &of("a = 1\nb = 2"), &of("a = 2\nb = 2")))["a"], "2");
        // Shinka stopped asking for both: its own value goes, the one chosen in the game stays.
        assert_eq!(of(&merged(&played, &of("a = 1\nb = 2"), &Lines::new())), of("a = 9\nmenu = sim"));
    }

    #[test]
    fn generated_frames_turned_off_inside_the_game_come_back_as_shinka_shows_them() {
        let asked = parse("frame_generation = 2x\nframe_generator = dlss\nvignette = on");
        for played in ["frame_generation = off\nframe_generator = dlss\nvignette = off", "vignette = off"] {
            let before = noticed(asked.clone(), &parse(played));
            assert_ne!(before, asked);
            let got = parse(&merged(played, &before, &asked));
            assert_eq!((got["frame_generation"].as_str(), got["frame_generator"].as_str(), got["vignette"].as_str()), ("2x", "dlss", "off"));
        }
        assert_eq!(noticed(asked.clone(), &asked), asked);
    }

    #[test]
    fn a_lighter_preset_is_lighter_in_the_native_engine_too() {
        use crate::core::presets::Preset;
        let of = |p: Preset| {
            let mut cfg = LmbConfig::from_document(LmbDoc::parse("[graphics]\nupscaler = \"dlss\"\n"));
            p.apply(&mut cfg);
            let mut text = String::new();
            cfg.edit_document(|doc| text = doc.to_toml());
            let doc = LmbDoc::parse(&text);
            let cfg = LmbConfig::from_document(doc.clone());
            (cfg.effective_console().to_owned(), translate(&cfg, &doc))
        };
        for (preset, console, rr, mode) in [(Preset::Ps5Pro, "series-x", "on", "ultra quality"), (Preset::SeriesX, "series-x", "on", "quality"), (Preset::SeriesS, "series-s", "on", "quality"), (Preset::Performance, "series-s", "on", "performance")] {
            let (name, got) = of(preset);
            assert_eq!((name.as_str(), got["ray_reconstruction"].as_str(), got["upscaler_mode"].as_str()), (console, rr, mode), "{}", preset.title());
        }
    }

    #[test]
    fn the_saves_are_copied_once_and_the_classic_ones_stay_as_they_are() {
        let dir = tempfile::tempdir().unwrap();
        let (root, game) = (dir.path().join("Shinka"), dir.path().join("jogo"));
        fixture::prepared_with(&root, b"exe", Some(&game));
        let own = root.join("data").join(TITLE);
        fs::create_dir_all(own.join("saves/1")).unwrap();
        fs::write(own.join("saves/1/a"), "progresso").unwrap();
        assert!(!available(&root) && command(&root).is_err());
        fs::create_dir_all(root.join(FOLDER)).unwrap();
        fs::write(root.join(FOLDER).join(STARTER), b"x").unwrap();
        assert!(command(&root).unwrap_err().to_string().contains("Não encontrei o"));
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join(GAME), b"jogo").unwrap();
        let before = (fixture::listing(&root.join("data")), fixture::listing(&game));
        let cmd = command(&root).unwrap();
        assert!(cmd.get_envs().any(|(k, v)| k == "LARP_PC_REBAR_PROFILE" && v == Some("0".as_ref())), "the driver would be asked to force Resizable BAR");
        assert!(cmd.get_envs().any(|(k, v)| k == "LARP_SL_ON_DEMAND" && v == Some("1".as_ref())), "Streamline would hold the window with nothing generated");
        let var = |name: &str| cmd.get_envs().find(|(k, _)| *k == name).and_then(|(_, v)| v).map(PathBuf::from);
        let data = var("LARP_DATA_DIR").unwrap();
        assert_eq!((&data, var("LARP_GAME_DIR")), (&root.join("nativo/dados"), Some(game.clone())));
        assert!(var("LARP_CACHE_DIR").unwrap().starts_with(root.join(FOLDER)));
        let copy = data.join(TITLE).join("saves/1/a");
        assert_eq!(fs::read_to_string(&copy).unwrap(), "progresso");
        assert!(fs::read_to_string(data.join(TITLE).join("settings.ini")).unwrap().contains("frame_rate = 240"));
        // A second start keeps the progress made with this engine.
        fs::write(&copy, "mais longe").unwrap();
        command(&root).unwrap();
        assert_eq!(fs::read_to_string(&copy).unwrap(), "mais longe");
        fixture::assert_unchanged(&root.join("data"), &before.0);
        fixture::assert_unchanged(&game, &before.1);
    }
}
