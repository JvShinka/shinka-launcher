//! The `lmb.toml` being edited. Reading never writes; saving goes through the shared journaled store,
//! which copies the previous file to `settings-backup` before replacing it.
use super::{
    catalog::{Control, ROWS, Section},
    guard::{self, Permit},
    queue::Queue,
    presets::{self, Preset},
};
use anyhow::{Context, Result, ensure};
use larp_launcher::store;
use larp_settings::lmb_config::LmbConfig;
use larp_settings_core::toml::LmbDoc;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Settings {
    pub root: PathBuf,
    disk: Option<String>,
    /// What the file has. Differs from `saved` while changes wait for the game to close.
    file: LmbDoc,
    saved_cfg: LmbConfig,
    saved: LmbDoc,
    cfg: LmbConfig,
    doc: LmbDoc,
    /// The presets the saved and the edited settings really have.
    saved_preset: &'static str,
    preset: &'static str,
    /// The custom settings that a preset replaced, until the launcher keeps them.
    left: Option<LmbDoc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub row: usize,
    pub from: String,
    pub to: String,
}

/// Every `[section] key = value` in a document. Empty sections do not count.
fn lines(doc: &LmbDoc) -> Vec<String> {
    let (text, mut section, mut out) = (doc.to_toml(), String::new(), Vec::new());
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with('[') {
            section = line.to_owned();
        } else {
            out.push(format!("{section} {line}"));
        }
    }
    out.sort();
    out
}

fn stamp(root: &Path) -> Result<Option<String>> {
    match fs::read(root.join("lmb.toml")) {
        Ok(bytes) => Ok(Some(larp_settings::digest(&bytes))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).context("Não foi possível ler o arquivo de configurações (lmb.toml)"),
    }
}

impl Settings {
    pub fn load(root: &Path) -> Result<Self> {
        let disk = stamp(root)?;
        let cfg = store::load_lmb(root).context("O arquivo de configurações (lmb.toml) não pôde ser lido")?;
        let doc = cfg.document();
        let preset = presets::active(&doc);
        Ok(Self {
            root: root.to_owned(),
            disk,
            file: doc.clone(),
            saved_cfg: cfg.clone(),
            saved: doc.clone(),
            cfg,
            doc,
            saved_preset: preset,
            preset,
            left: None,
        })
    }

    pub fn doc(&self) -> &LmbDoc {
        &self.doc
    }
    pub fn cfg(&self) -> &LmbConfig {
        &self.cfg
    }
    pub fn value(&self, row: usize) -> String {
        if ROWS[row].control == Control::Preset { self.preset.into() } else { ROWS[row].value(&self.doc) }
    }
    pub fn saved_value(&self, row: usize) -> String {
        if ROWS[row].control == Control::Preset { self.saved_preset.into() } else { ROWS[row].value(&self.saved) }
    }
    pub fn dirty(&self) -> bool {
        self.doc != self.saved
    }

    /// Changes one setting. Touching anything in the image leaves the preset for a custom choice.
    pub fn set(&mut self, row: usize, raw: &str) -> bool {
        if self.value(row).eq_ignore_ascii_case(raw) {
            return true;
        }
        let r = &ROWS[row];
        if r.control == Control::Preset {
            // "Personalizado" is what the settings become, not something to apply.
            return raw == presets::CUSTOM || Preset::from_id(raw).map(|p| self.choose(p)).is_some();
        }
        let ok = r.set(&mut self.cfg, raw);
        if ok && (r.quality() || r.section == Section::Graphics) {
            presets::unsign(&mut self.cfg);
            self.preset = presets::CUSTOM;
        }
        self.doc = self.cfg.document();
        // Returning to the saved value must also return to the saved document.
        if ok && self.changes().iter().all(|c| ROWS[c.row].control == Control::Preset) && !self.other_edits() {
            self.revert();
        }
        ok
    }

    pub fn choose(&mut self, preset: Preset) {
        self.leave();
        self.edit(|cfg| preset.apply(cfg));
        self.preset = preset.id();
        self.settle();
    }

    /// Remembers the custom settings, because a preset is about to replace them.
    pub fn leave(&mut self) {
        if self.preset == presets::CUSTOM {
            self.left = Some(self.doc.clone());
        }
    }
    pub fn left(&self) -> Option<&LmbDoc> {
        self.left.as_ref()
    }
    pub fn take_left(&mut self) -> Option<LmbDoc> {
        self.left.take()
    }

    /// Leaves the preset for the custom settings it replaced.
    pub fn choose_personal(&mut self, personal: &LmbDoc) {
        self.edit(|cfg| cfg.edit_document(|doc| presets::bring_back(doc, personal)));
        self.preset = presets::CUSTOM;
        self.settle();
    }

    /// Returning to the saved values also returns to the saved document.
    fn settle(&mut self) {
        if self.changes().is_empty() && !self.other_edits() {
            self.revert();
        }
    }

    /// Gives the settings the name of a preset if they are exactly that preset.
    pub fn name(&mut self, preset: Preset) {
        if preset.matches(&self.doc) {
            self.edit(|cfg| preset.sign(cfg));
            self.preset = preset.id();
        }
    }

    pub fn edit(&mut self, change: impl FnOnce(&mut LmbConfig)) {
        change(&mut self.cfg);
        self.doc = self.cfg.document();
    }

    pub fn on_disk(&self) -> &LmbDoc {
        &self.file
    }

    /// Makes the changes that were kept elsewhere, as edits.
    pub fn lay(&mut self, queue: &Queue) {
        self.edit(|cfg| cfg.edit_document(|doc| queue.onto(doc)));
        self.preset = presets::active(&self.doc);
    }

    /// Takes the edits as saved, although the file only gets them later.
    pub fn hold(&mut self) {
        self.saved_cfg = self.cfg.clone();
        self.saved = self.doc.clone();
        self.saved_preset = self.preset;
    }

    /// How many settings wait for the game to close.
    pub fn waiting(&self) -> usize {
        if self.file == self.saved {
            return 0;
        }
        ROWS.iter().filter(|r| r.control != Control::Preset && r.value(&self.file) != r.value(&self.saved)).count().max(1)
    }

    /// The edits nobody saved yet.
    pub fn loose(&self) -> Option<Queue> {
        self.dirty().then(|| Queue::between(&self.saved, &self.doc))
    }

    pub fn keep_left(&mut self, left: Option<LmbDoc>) {
        self.left = left;
    }

    fn other_edits(&self) -> bool {
        let rest = |doc: &LmbDoc| {
            let mut doc = doc.clone();
            for (section, key) in ROWS.iter().map(|r| r.location()) {
                doc.remove(section, key);
            }
            // They only follow the name of the preset.
            for key in ["launcher_preset", "launcher_preset_settings"] {
                doc.remove("meta", key);
            }
            lines(&doc)
        };
        rest(&self.doc) != rest(&self.saved)
    }

    pub fn discard(&mut self) {
        self.left = None;
        self.revert();
    }

    fn revert(&mut self) {
        self.cfg = self.saved_cfg.clone();
        self.doc = self.saved.clone();
        self.preset = self.saved_preset;
    }

    pub fn changes(&self) -> Vec<Change> {
        (0..ROWS.len())
            .filter_map(|row| {
                let (from, to) = (self.saved_value(row), self.value(row));
                (from != to).then_some(Change { row, from, to })
            })
            .collect()
    }

    /// Saves, reads the file back and compares it. Returns the id of the backup.
    pub fn save(&mut self, _permit: &Permit, summary: &str) -> Result<Option<String>> {
        let (root, expected) = (self.root.clone(), self.disk.clone());
        let id = store::save_lmb_checked(&root, &self.cfg, summary, None, || {
            ensure!(
                stamp(&root)? == expected,
                "O arquivo de configurações mudou fora do Shinka. Recarregue as configurações antes de salvar."
            );
            Ok(())
        })?;
        let read = Self::load(&root)?;
        ensure!(
            read.doc == self.doc,
            "O arquivo gravado não corresponde ao que foi pedido. A cópia anterior está em settings-backup."
        );
        *self = Self { left: self.left.take(), ..read };
        Ok(id)
    }

    pub fn restore(&mut self, _permit: &Permit, id: &str) -> Result<()> {
        guard_known(&self.root, id)?;
        store::restore(&self.root, id, false)?;
        *self = Self::load(&self.root)?;
        Ok(())
    }
}

fn guard_known(root: &Path, id: &str) -> Result<()> {
    ensure!(store::snapshots(root)?.iter().any(|s| s == id), "Esta cópia não existe mais");
    Ok(())
}

pub fn restore_with_guard(settings: &mut Settings, writable: bool, id: &str) -> Result<()> {
    let permit = guard::permit(&settings.root, writable)?;
    settings.restore(&permit, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::catalog::index;

    const SAMPLE: &str = r#"[meta]
console = "series-x"
launcher_preset = "series_x"
profile = "series_x"
schema_version = 1
setup_done = true

[graphics]
fg_multiplier = "2x"
stream_budget = 0
upscaler = "dlss"
upscaler_mode = "quality"
chave_futura = "manter"

[overrides]
LARP_STREAM_METRICS = "1"

[secao_futura]
valor = 42
"#;

    fn root(text: &str) -> (tempfile::TempDir, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("lmb.toml"), text).unwrap();
        (dir, tempfile::tempdir().unwrap())
    }

    /// The real file when `SHINKA_TEST_TOML` names one, else the sample.
    fn text() -> String {
        std::env::var_os("SHINKA_TEST_TOML")
            .map(|p| fs::read_to_string(p).unwrap())
            .unwrap_or_else(|| SAMPLE.into())
    }

    #[test]
    fn opening_and_saving_without_changes_keeps_every_key() {
        for text in [SAMPLE.to_owned(), text()] {
            let (dir, state) = root(&text);
            let before = LmbDoc::parse(&text);
            let mut s = Settings::load(dir.path()).unwrap();
            assert!(!s.dirty());
            assert_eq!(fs::read_to_string(dir.path().join("lmb.toml")).unwrap(), text);
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "reading must not write");
            let permit = guard::permit_in(state.path(), dir.path(), true).unwrap();
            s.save(&permit, "sem mudanças").unwrap();
            let after = LmbDoc::parse(&fs::read_to_string(dir.path().join("lmb.toml")).unwrap());
            assert_eq!(lines(&before), lines(&after));
            assert!(!lines(&after).is_empty());
        }
    }

    #[test]
    fn a_known_change_is_saved_alone_and_the_backup_restores_the_original() {
        let text = text();
        let (dir, state) = root(&text);
        let path = dir.path().join("lmb.toml");
        let mut s = Settings::load(dir.path()).unwrap();
        let row = index("vram_limit").unwrap();
        assert!(s.set(row, "90"));
        assert_eq!(s.changes().len(), 1);
        let permit = guard::permit_in(state.path(), dir.path(), true).unwrap();
        let id = s.save(&permit, "teste").unwrap().expect("backup id");
        assert!(!s.dirty());

        let mut expected = LmbDoc::parse(&text);
        expected.set("graphics", "vram_limit", "90");
        // Changed by hand, so it is no longer a preset.
        expected.set("meta", "profile", presets::CUSTOM);
        expected.remove("meta", "launcher_preset");
        expected.remove("meta", "launcher_preset_settings");
        let written = LmbDoc::parse(&fs::read_to_string(&path).unwrap());
        let others = |doc| lines(doc).into_iter().filter(|l| !l.contains("vram_limit")).collect::<Vec<_>>();
        assert_eq!(others(&written), others(&expected));
        assert_eq!(lines(&written).len(), lines(&expected).len());
        assert_eq!(Settings::load(dir.path()).unwrap().value(row), "90");

        s.restore(&permit, &id).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), text, "byte-identical restore");
    }

    #[test]
    fn a_file_changed_elsewhere_is_never_overwritten() {
        let (dir, state) = root(SAMPLE);
        let path = dir.path().join("lmb.toml");
        let mut s = Settings::load(dir.path()).unwrap();
        s.set(index("vsync").unwrap(), "on");
        let other = SAMPLE.replace("quality", "balanced");
        fs::write(&path, &other).unwrap();
        let permit = guard::permit_in(state.path(), dir.path(), true).unwrap();
        assert!(s.save(&permit, "x").unwrap_err().to_string().contains("fora do Shinka"));
        assert_eq!(fs::read_to_string(&path).unwrap(), other);
    }

    #[test]
    fn returning_to_the_saved_value_leaves_nothing_to_save() {
        let (dir, _state) = root(SAMPLE);
        let mut s = Settings::load(dir.path()).unwrap();
        for (key, raw) in [("vsync", "on"), ("grass_lod", "2"), ("frame_rate", "60")] {
            let row = index(key).unwrap();
            let before = s.value(row);
            assert!(s.set(row, raw) && s.dirty(), "{key}");
            assert!(s.set(row, &before) && !s.dirty(), "{key}");
        }
        assert!(!s.set(index("upscaler").unwrap(), "inventado"));
        assert!(!s.dirty());
    }

    #[test]
    fn a_missing_file_uses_defaults_and_is_not_created() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load(dir.path()).unwrap();
        assert!(!s.dirty());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
