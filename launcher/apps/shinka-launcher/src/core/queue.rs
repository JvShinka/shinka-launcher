//! Changes saved while the game is open. The game keeps its settings file to itself until it closes, so
//! they wait in Shinka's folder and go into the file afterwards. Only what changed is kept: whatever the
//! person chose in the game's own menu meanwhile stays.
//!
//! What the engine can take in the middle of a match is also handed to it at once (`send`).
use super::{
    catalog::{Control, ROWS},
    guard::{self, Permit},
    settings::{Change, Settings},
};
use anyhow::{Context, Result};
use larp_settings_core::toml::LmbDoc;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// The settings before and after, whole. What counts is the difference.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    from: String,
    to: String,
}

impl Queue {
    pub fn between(from: &LmbDoc, to: &LmbDoc) -> Self {
        Self { from: from.to_toml(), to: to.to_toml() }
    }

    /// Makes in another document the same changes.
    pub fn onto(&self, doc: &mut LmbDoc) {
        let (from, to) = (LmbDoc::parse(&self.from), LmbDoc::parse(&self.to));
        let mut sections: Vec<&str> = self.from.lines().chain(self.to.lines()).map(str::trim)
            .filter(|l| !l.starts_with("[["))
            .filter_map(|l| l.strip_prefix('[')?.strip_suffix(']'))
            .collect();
        sections.sort_unstable();
        sections.dedup();
        for section in sections {
            let keys = from.section(section).chain(to.section(section)).map(|(k, _)| k.to_owned());
            for key in keys.collect::<std::collections::BTreeSet<_>>() {
                match (from.get(section, &key), to.get(section, &key)) {
                    (a, b) if a == b => {}
                    (_, Some(value)) => doc.set(section, &key, value.clone()),
                    (_, None) => drop(doc.remove(section, &key)),
                }
            }
        }
    }
}

fn file(state: &Path, root: &Path) -> PathBuf {
    state.join("fila").join(format!("{}.json", guard::key(root)))
}

pub fn read(state: &Path, root: &Path) -> Option<Queue> {
    serde_json::from_slice(&fs::read(file(state, root)).ok()?).ok()
}

fn clear(state: &Path, root: &Path) -> Result<()> {
    match fs::remove_file(file(state, root)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e).context("A fila de mudanças não pôde ser limpa"),
        _ => Ok(()),
    }
}

/// Keeps every edit for when the game closes.
pub fn keep(state: &Path, settings: &mut Settings) -> Result<()> {
    let root = settings.root.clone();
    let before = read(state, &root).map_or_else(|| settings.on_disk().to_toml(), |q| q.from);
    let queue = Queue { from: before, to: settings.doc().to_toml() };
    let path = file(state, &root);
    fs::create_dir_all(path.parent().expect("inside the state folder"))?;
    let part = path.with_extension("part");
    fs::write(&part, serde_json::to_vec(&queue)?)
        .and_then(|()| fs::rename(&part, &path))
        .context("As mudanças não puderam ser guardadas")?;
    settings.hold();
    Ok(())
}

/// Saves the edits together with whatever was waiting, over what the file has now.
pub fn save(state: &Path, settings: &mut Settings, permit: &Permit, summary: &str) -> Result<Option<String>> {
    let root = settings.root.clone();
    let Some(waiting) = read(state, &root) else { return settings.save(permit, summary) };
    let all = Queue { to: settings.doc().to_toml(), ..waiting };
    let mut fresh = Settings::load(&root)?;
    fresh.lay(&all);
    let id = if fresh.dirty() { fresh.save(permit, summary)? } else { None };
    fresh.keep_left(settings.take_left());
    clear(state, &root)?;
    *settings = fresh;
    Ok(id)
}

/// Puts in the file what was waiting, if anything was. Returns the settings as they became.
pub fn flush(state: &Path, root: &Path, permit: &Permit) -> Result<Option<(Settings, Option<String>)>> {
    let Some(waiting) = read(state, root) else { return Ok(None) };
    let mut settings = Settings::load(root)?;
    settings.lay(&waiting);
    let id = if settings.dirty() { settings.save(permit, "Shinka: mudanças guardadas durante a partida")? } else { None };
    clear(state, root)?;
    Ok(Some((settings, id)))
}

/// Where the engine looks for changes during a match.
pub fn live_file(state: &Path) -> PathBuf {
    state.join("ao-vivo.txt")
}
fn answer_file(state: &Path) -> PathBuf {
    state.join("ao-vivo.txt.done")
}

/// Leftovers of another match must not reach the next one.
pub fn clean(state: &Path) {
    for path in [live_file(state), answer_file(state)] {
        let _ = fs::remove_file(path);
    }
}

/// What can be asked of an open game, in its own words.
pub fn live_lines(changes: &[Change]) -> Vec<String> {
    changes
        .iter()
        .map(|c| (&ROWS[c.row], &c.to))
        .filter(|(row, _)| row.control != Control::Preset && row.live())
        .map(|(row, to)| {
            let (section, key) = row.location();
            format!("{section}.{key} = {to}")
        })
        .collect()
}

/// Hands the changes to the open game and waits for its answer. Returns how many it took at once: none
/// when this engine does not listen. They are in the queue anyway.
pub fn send(state: &Path, lines: &[String], patience: Duration) -> usize {
    if lines.is_empty() {
        return 0;
    }
    let (ask, answer) = (live_file(state), answer_file(state));
    clean(state);
    let part = state.join("ao-vivo.part");
    let text = format!("@persist = false\n@settle_timeout_ms = 4000\n{}\n", lines.join("\n"));
    if fs::write(&part, text).and_then(|()| fs::rename(&part, &ask)).is_err() {
        return 0;
    }
    let end = Instant::now() + patience;
    loop {
        if let Some(taken) = fs::read(&answer).ok().and_then(|b| took(&b)) {
            clean(state);
            return taken;
        }
        if Instant::now() >= end {
            clean(state);
            return 0;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn took(answer: &[u8]) -> Option<usize> {
    let answer: serde_json::Value = serde_json::from_slice(answer).ok()?;
    let results = answer.get("results")?.as_array()?;
    Some(results.iter().filter(|r| matches!(r["status"].as_str(), Some("now" | "reset"))).count())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::catalog::index;

    fn setup(text: &str) -> (tempfile::TempDir, tempfile::TempDir) {
        let (root, state) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::write(root.path().join("lmb.toml"), text).unwrap();
        (root, state)
    }

    #[test]
    fn what_waits_goes_in_later_and_keeps_what_the_game_wrote_meanwhile() {
        let (root, state) = setup("[graphics]\nvram_limit = \"80\"\nvignette = true\n\n[future]\nkept = \"sim\"\n");
        let path = root.path().join("lmb.toml");
        let before = fs::read_to_string(&path).unwrap();
        let (overlay, vignette) = (index("perf_overlay").unwrap(), index("vignette").unwrap());
        let mut s = Settings::load(root.path()).unwrap();
        let other = ROWS[overlay].choices().into_iter().find(|c| *c != s.value(overlay)).unwrap();
        assert!(s.set(overlay, &other));
        keep(state.path(), &mut s).unwrap();
        assert!(!s.dirty(), "it is saved as far as the person is concerned");
        assert_eq!(s.waiting(), 1);
        assert_eq!(fs::read_to_string(&path).unwrap(), before, "the file belongs to the game");

        fs::write(&path, before.replace("vignette = true", "vignette = false")).unwrap();
        let permit = guard::permit_in(state.path(), root.path(), true).unwrap();
        let (after, _) = flush(state.path(), root.path(), &permit).unwrap().unwrap();
        assert_eq!((after.value(overlay).as_str(), after.value(vignette).as_str()), (other.as_str(), "off"));
        assert!(fs::read_to_string(&path).unwrap().contains("kept = \"sim\""));
        assert!(flush(state.path(), root.path(), &permit).unwrap().is_none(), "only once");
    }

    #[test]
    fn a_second_save_adds_to_the_first() {
        let (root, state) = setup("[graphics]\nvignette = true\n");
        let (overlay, vignette) = (index("perf_overlay").unwrap(), index("vignette").unwrap());
        let mut s = Settings::load(root.path()).unwrap();
        let other = ROWS[overlay].choices().into_iter().find(|c| *c != s.value(overlay)).unwrap();
        s.set(overlay, &other);
        keep(state.path(), &mut s).unwrap();
        s.set(vignette, "off");
        assert!(s.dirty());
        let permit = guard::permit_in(state.path(), root.path(), true).unwrap();
        save(state.path(), &mut s, &permit, "teste").unwrap();
        let read_back = Settings::load(root.path()).unwrap();
        assert_eq!((read_back.value(overlay).as_str(), read_back.value(vignette).as_str()), (other.as_str(), "off"));
        assert!(read(state.path(), root.path()).is_none());
    }

    #[test]
    fn the_open_game_takes_what_it_can_and_silence_is_not_an_error() {
        let state = tempfile::tempdir().unwrap();
        let lines = vec!["graphics.vignette = off".to_owned(), "graphics.movies = all".to_owned()];
        assert_eq!(send(state.path(), &lines, Duration::from_millis(120)), 0);
        assert_eq!(fs::read_dir(state.path()).unwrap().count(), 0, "nothing is left for the next match");

        let dir = state.path().to_owned();
        let game = std::thread::spawn(move || {
            while !live_file(&dir).exists() {
                std::thread::sleep(Duration::from_millis(5));
            }
            let asked = fs::read_to_string(live_file(&dir)).unwrap();
            fs::write(answer_file(&dir), r#"{"results":[{"status":"now"},{"status":"start"}]}"#).unwrap();
            asked
        });
        assert_eq!(send(state.path(), &lines, Duration::from_secs(10)), 1);
        assert!(game.join().unwrap().contains("graphics.vignette = off"));
    }

    #[test]
    fn only_what_changes_live_is_sent() {
        let change = |key: &str| Change { row: index(key).unwrap(), from: String::new(), to: "off".into() };
        assert_eq!(live_lines(&[change("vignette")]), ["graphics.vignette = off"]);
        let fixed: Vec<Change> = (0..ROWS.len()).filter(|r| !ROWS[*r].live()).map(|row| Change { row, from: String::new(), to: "off".into() }).collect();
        assert!(!fixed.is_empty() && live_lines(&fixed).is_empty());
    }
}
