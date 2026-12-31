//! Runs the game through the shared launch service in a separate Shinka process,
//! so closing the window never cuts the service that supervises the game.
use super::{
    guard,
    launching::{self, GAVE_UP, GaveUp},
    native,
    prefs::{Prefs, state_dir},
};
use anyhow::{Context, Result};
use larp_launcher::launch::Step;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

const HARDWARE: &str = "SHINKA_HARDWARE";

pub fn log_path(state: &Path) -> PathBuf {
    state.join("play.log")
}

/// Starts the supervisor process.
pub fn start(state: &Path, root: &Path, hardware: &str) -> Result<Child> {
    fs::create_dir_all(state)?;
    launching::clean(state);
    let log = fs::File::create(log_path(state)).context("Não foi possível criar o registro da partida")?;
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg("--play")
        .arg(root)
        .env(HARDWARE, hardware)
        .env("LMB_LAUNCHER_PARENT", "1")
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    cmd.spawn().context("Não foi possível abrir o processo da partida")
}

/// The supervisor itself. The permit is held until the game closes.
pub fn supervise(root: &Path) -> Result<i32> {
    let state = state_dir()?;
    let prefs = Prefs::load(&state);
    let _permit = guard::permit(root, prefs.writable(root))?;
    let on_step = |step: Step| launching::reached(&state, step);
    let result = if prefs.native && native::available(root) {
        native::run(root, &on_step)
    } else {
        let hardware = std::env::var(HARDWARE).ok();
        larp_launcher::launch::play_with_steps(root, hardware.as_deref(), None, false, &on_step)
    };
    match result {
        Err(e) if e.is::<GaveUp>() => {
            println!("{e}");
            Ok(GAVE_UP)
        }
        other => other,
    }
}

/// The last useful line of the play log.
pub fn last_line(state: &Path) -> Option<String> {
    let text = fs::read(log_path(state)).ok()?;
    String::from_utf8_lossy(&text).lines().rev().map(str::trim).find(|l| !l.is_empty()).map(str::to_owned)
}
