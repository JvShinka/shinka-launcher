//! Runs the game through the shared launch service in a separate Shinka process,
//! so closing the window never cuts the service that supervises the game.
use super::{
    guard,
    launching::{self, GAVE_UP, GaveUp},
    native, queue,
    prefs::{Prefs, state_dir},
};
use anyhow::{Context, Result};
use larp_launcher::launch::{ENGINE_INBOX, ENGINE_LOG, Step};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};

const HARDWARE: &str = "SHINKA_HARDWARE";
/// How much the engines write when the person did not agree to recording: no frame reports, only what
/// explains a game that does not open.
pub const ERRORS_ONLY: &str = "warn";

pub fn log_path(state: &Path) -> PathBuf {
    state.join("play.log")
}

/// Without the agreement, asks the normal engine to write only what went wrong. It reaches the game through the launch
/// service, which drops every inherited `LARP_*`: that is why `LARP_LOG` itself would not work here.
fn limit_log(cmd: &mut Command, records: bool) {
    if records {
        cmd.env_remove(ENGINE_LOG);
    } else {
        cmd.env(ENGINE_LOG, ERRORS_ONLY);
    }
}

/// Starts the supervisor process.
pub fn start(state: &Path, root: &Path, hardware: &str) -> Result<Child> {
    fs::create_dir_all(state)?;
    launching::clean(state);
    queue::clean(state);
    let log = fs::File::create(log_path(state)).context("Não foi possível criar o registro da partida")?;
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg("--play")
        .arg(root)
        .env(HARDWARE, hardware)
        .env("LMB_LAUNCHER_PARENT", "1")
        .env(ENGINE_INBOX, queue::live_file(state))
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    limit_log(&mut cmd, Prefs::load(state).recording());
    cmd.spawn().context("Não foi possível abrir o processo da partida")
}

/// The supervisor itself. The permit is held until the game closes.
pub fn supervise(root: &Path) -> Result<i32> {
    let state = state_dir()?;
    let prefs = Prefs::load(&state);
    let permit = guard::permit(root, prefs.writable(root))?;
    // What still waits from the match before this one must be in this one.
    apply_queue(&state, root, &permit);
    let on_step = |step: Step| launching::reached(&state, step);
    let result = if prefs.native && native::available(root) {
        native::run(root, prefs.recording(), &on_step)
    } else {
        let hardware = std::env::var(HARDWARE).ok();
        larp_launcher::launch::play_with_steps(root, hardware.as_deref(), None, false, &on_step)
    };
    queue::clean(&state);
    // The launcher may be closed by now, so the changes do not depend on it.
    apply_queue(&state, root, &permit);
    match result {
        Err(e) if e.is::<GaveUp>() => {
            println!("{e}");
            Ok(GAVE_UP)
        }
        other => other,
    }
}

/// A failure leaves the changes waiting, and never stops a match.
fn apply_queue(state: &Path, root: &Path, permit: &guard::Permit) {
    if let Err(e) = queue::flush(state, root, permit) {
        println!("As mudanças guardadas continuam na fila: {e:#}");
    }
}

/// Why the native engine did not open, when that is what the last match says.
pub fn refusal(state: &Path) -> Option<(&'static str, String)> {
    native::refusal(&String::from_utf8_lossy(&fs::read(log_path(state)).ok()?))
}

/// The last useful line of the play log.
pub fn last_line(state: &Path) -> Option<String> {
    let text = fs::read(log_path(state)).ok()?;
    String::from_utf8_lossy(&text).lines().rev().map(str::trim).find(|l| !l.is_empty()).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_the_agreement_the_engine_writes_only_errors() {
        let asked = |records| {
            let mut cmd = Command::new("x");
            limit_log(&mut cmd, records);
            cmd.get_envs().find(|(k, _)| *k == ENGINE_LOG).and_then(|(_, v)| v).map(|v| v.to_string_lossy().into_owned())
        };
        assert_eq!((asked(false).as_deref(), asked(true)), (Some("warn"), None));
        assert!(!ENGINE_LOG.starts_with("LARP_"), "the launch service would drop it");
    }
}
