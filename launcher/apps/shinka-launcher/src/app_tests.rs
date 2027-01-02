//! Drives the real interface: frames are drawn and controls are used through their targets.
use super::*;
use crate::core::{fixture, install::Problem};
use std::fs;

/// The window as it opens.
const SPEC: OutputSpec = OutputSpec::new(1564, 980, 1);

struct Bench {
    app: App,
    root: PathBuf,
    _dir: tempfile::TempDir,
}

fn bench(writable: bool) -> Bench {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("instalação de teste");
    fs::create_dir_all(&root).unwrap();
    fixture::prepared(&root);
    let real = std::env::var_os("SHINKA_TEST_TOML").and_then(|p| fs::read_to_string(p).ok());
    let text = real.unwrap_or_else(|| {
        "[meta]\nprofile = \"series_x\"\nfuture_key = 7\n\n[graphics]\nvram_limit = \"80\"\n\n[future]\nkept = \"sim\"\n".into()
    });
    fs::write(root.join("lmb.toml"), text).unwrap();
    let mut app = App::new(dir.path().join("estado"), Arc::new(|| {}));
    app.system_motion(true);
    app.prefs.records = Some(true);
    app.act(Act::Use(root.clone()));
    if !writable {
        app.act(Act::ForbidWrites);
    }
    app.settle();
    // Tests must not depend on what this computer happens to be.
    app.machine = Some(Machine::sample());
    app.replan();
    app.frame(SPEC, 1.0);
    Bench { app, root: install::validate(&root).unwrap(), _dir: dir }
}

impl App {
    /// Opens the page and the category that hold a setting.
    fn show(&mut self, row: usize) {
        self.go(Page::Settings(ROWS[row].section));
        self.topic = ROWS[row].topic;
    }
}

impl Bench {
    /// Settings the optimizer has something to say about, whatever file the tests run with.
    fn limited(mut self) -> Self {
        let writable = self.app.writable();
        fs::write(self.root.join("lmb.toml"), "[graphics]\nvram_limit = \"80\"\n").unwrap();
        self.app.act(Act::Refresh);
        self.app.settle();
        self.app.machine = Some(Machine::sample());
        self.app.replan();
        assert_eq!(self.app.writable(), writable);
        self
    }
    fn toml(&self) -> String {
        fs::read_to_string(self.root.join("lmb.toml")).unwrap()
    }
    fn draw(&mut self) {
        self.app.settle();
        self.app.frame(SPEC, 1.0);
        self.app.frame(SPEC, 1.0);
    }
    fn click(&mut self, act: Act) -> Option<Effect> {
        self.draw();
        let t = self.app.targets().iter().rev().find(|t| t.act == act).cloned();
        let t = t.unwrap_or_else(|| panic!("{act:?} is not on screen"));
        // Like a person would, scroll to what is further down.
        self.app.reveal(&t);
        self.app.frame(SPEC, 1.0);
        let t = self.app.targets().iter().rev().find(|t| t.act == act).cloned().unwrap();
        let (x, y) = (t.rect.x + t.rect.w * 0.5, t.rect.y + t.rect.h * 0.5);
        assert!(t.clip.contains(x, y), "{act:?} is outside the visible area");
        self.app.input(Input::Move(x, y));
        self.app.input(Input::Down(x, y));
        let effect = self.app.input(Input::Up(x, y));
        self.draw();
        effect
    }
    fn say(&mut self, text: &str) {
        for c in text.chars() {
            self.app.input(Input::Char(c));
        }
        self.draw();
    }
}

#[test]
fn every_page_draws_within_limits_and_offers_its_controls() {
    let mut b = bench(true);
    for (w, h, dpi) in [(1024, 680, 1.0), (1280, 800, 1.0), (2560, 1440, 1.0), (2560, 1440, 1.5)] {
        for page in Page::all() {
            b.app.go(page);
            b.app.settle();
            b.app.frame(OutputSpec::new(w, h, 1), dpi);
            assert!(b.app.packet().validate(OutputSpec::new(w, h, 1)).is_ok(), "{page:?} at {w}x{h}");
            for t in b.app.targets() {
                assert!(t.rect.x >= 0.0 && t.rect.right() <= w as f32 + 1.0, "{page:?} {:?} at {w}x{h}", t.act);
            }
        }
    }
    let places = |s: Section| if s == Section::Graphics { Topic::ALL.map(Act::Topic).to_vec() } else { vec![Act::Go(Page::Settings(s))] };
    let all: Vec<usize> = Section::ALL.into_iter().flat_map(places).flat_map(|act| {
        b.app.act(act);
        listed(&b.app)
    }).collect();
    assert_eq!(all.len(), ROWS.iter().filter(|r| !r.inert()).count());
    for act in Section::ALL.into_iter().flat_map(places) {
        b.app.act(act);
        b.draw();
        for row in listed(&b.app) {
            let usable = b.app.targets().iter().any(|t| {
                row_of(&t.act) == Some(row) && !matches!(t.act, Act::Inspect(_) | Act::Reset(_))
            });
            assert!(usable, "{} has no control", ROWS[row].key());
        }
    }
}

#[test]
fn a_protected_installation_is_never_written() {
    let mut b = bench(false).limited();
    let (before, files) = (b.toml(), fixture::listing(&b.root));
    let row = index("perf_overlay").unwrap();
    let other = ROWS[row].choices().into_iter().find(|c| *c != b.app.value(row)).unwrap();
    b.app.show(row);
    b.app.act(Act::Pick(row, other));
    b.click(Act::Save);
    assert_eq!(b.app.dialog, Some(Dialog::Blocked(vec![Block::Protected])));
    b.click(Act::Close);
    b.app.act(Act::Discard);
    b.app.go(Page::Optimize);
    b.click(Act::Apply);
    assert!(matches!(b.app.dialog, Some(Dialog::Blocked(_))));
    b.app.dialog = None;
    b.app.go(Page::Home);
    assert_eq!(b.click(Act::Play), None);
    assert!(matches!(&b.app.dialog, Some(Dialog::Confirm { act: Act::AllowWrites, .. })));
    b.app.dialog = None;
    b.app.act(Act::BackupSaves);
    b.app.act(Act::Report);
    b.app.settle();
    assert_eq!(b.toml(), before);
    fixture::assert_unchanged(&b.root, &files);
}

#[test]
fn an_edit_is_saved_reset_and_restored_from_the_interface() {
    let mut b = bench(true);
    let before = b.toml();
    let row = index("aniso_16").unwrap();
    b.app.show(row);
    let first = b.app.value(row);
    b.app.act(Act::Search);
    b.say("aniso");
    b.click(Act::Toggle(row));
    assert_ne!(b.app.value(row), first);
    b.click(Act::Save);
    assert!(!b.app.settings.as_ref().unwrap().dirty());
    assert_ne!(b.toml(), before);
    assert_eq!(b.app.snapshots.len(), 1);

    b.app.act(Act::Reset(row));
    assert_eq!(b.app.value(row), ROWS[row].default());
    b.app.act(Act::Discard);

    b.app.go(Page::Install);
    b.click(Act::Fold);
    let id = b.app.snapshots[0].id.clone();
    b.click(Act::Restore(id.clone()));
    b.click(Act::ConfirmRestore(id));
    assert_eq!(b.toml(), before);
    assert_eq!(b.app.value(row), first);
}

#[test]
fn the_optimizer_applies_what_is_ticked_and_can_undo_it() {
    let mut b = bench(true).limited();
    let before = b.toml();
    b.click(Act::Go(Page::Optimize));
    let plan = b.app.plan.clone().unwrap();
    let ticked = plan.proposals.iter().filter(|p| p.selected).count();
    assert!(ticked > 0, "the sample PC gets at least one suggestion");
    assert_eq!(b.toml(), before, "opening the page writes nothing");
    b.click(Act::Apply);
    let done = b.app.applied.clone().expect("applied");
    assert_eq!(done.count, ticked);
    for p in plan.proposals {
        let expected = if p.selected { &p.to } else { &p.from };
        assert_eq!(b.app.value(p.row), *expected, "{}", ROWS[p.row].key());
    }
    let id = done.backup.expect("backup");
    b.click(Act::Restore(id.clone()));
    b.click(Act::ConfirmRestore(id));
    assert_eq!(b.toml(), before);
}

#[test]
fn the_keyboard_reaches_every_control_and_keeps_it_visible() {
    let mut b = bench(true);
    b.app.go(Page::Settings(Section::Graphics));
    b.draw();
    let stops = b.app.targets().iter().filter(|t| t.focus).count();
    let mut seen: Vec<Act> = Vec::new();
    for _ in 0..stops {
        b.app.input(Input::Key(Key::Tab));
        b.app.frame(SPEC, 1.0);
        let act = b.app.pointer.focus.clone().unwrap();
        let t = b.app.targets().iter().find(|t| t.act == act).unwrap();
        assert!(t.rect.y >= t.clip.y - 1.0 && t.rect.bottom() <= t.clip.bottom() + 1.0, "{act:?} is hidden");
        assert!(!seen.contains(&act), "{act:?} repeats");
        seen.push(act);
    }
    assert_eq!(seen.len(), stops);

    // Search, move to the first result, change it, and leave.
    let row = index("aniso_16").unwrap();
    let first = b.app.value(row);
    b.app.input(Input::Search);
    b.say("aniso");
    b.app.input(Input::Key(Key::Down));
    b.app.pointer.focus = Some(Act::Toggle(row));
    b.app.input(Input::Key(Key::Space));
    assert_ne!(b.app.value(row), first);
    b.app.input(Input::Key(Key::Escape));
    assert!(b.app.query.is_empty());
}

#[test]
fn menus_open_by_keyboard_choose_and_close() {
    let mut b = bench(true);
    let row = (0..ROWS.len())
        .find(|&r| ROWS[r].control == Control::Choice && ROWS[r].choices().len() > 4)
        .unwrap();
    b.app.show(row);
    b.draw();
    b.app.pointer.focus = Some(Act::Menu(row));
    b.app.input(Input::Key(Key::Enter));
    b.draw();
    assert_eq!(b.app.menu, Some(row));
    let before = b.app.value(row);
    b.app.input(Input::Key(Key::Down));
    b.app.input(Input::Key(Key::Enter));
    b.draw();
    assert_eq!(b.app.menu, None);
    assert_ne!(b.app.value(row), before);
    b.app.act(Act::Menu(row));
    b.draw();
    b.app.input(Input::Key(Key::Escape));
    assert_eq!(b.app.menu, None);
}

#[test]
fn sliders_and_numbers_stay_inside_their_limits() {
    let mut b = bench(true);
    for row in 0..ROWS.len() {
        if let Control::Slider { min, max, .. } = ROWS[row].control {
            b.app.show(row);
            b.app.inspected = None;
            b.draw();
            b.app.pointer.focus = Some(Act::Slide(row));
            for (key, end) in [(Key::Right, max), (Key::Left, min)] {
                for _ in 0..400 {
                    b.app.input(Input::Key(key));
                }
                let v: i64 = b.app.value(row).parse().unwrap();
                assert!(v == end || (ROWS[row].key() == "first_person_fov" && v == 0), "{} {v} {end}", ROWS[row].key());
            }
        }
    }
    let row = (0..ROWS.len()).find(|&r| matches!(ROWS[r].control, Control::Number { .. })).unwrap();
    let before = b.app.value(row);
    b.app.show(row);
    b.app.act(Act::Edit(row));
    b.say("999999");
    b.app.input(Input::Key(Key::Enter));
    let after = b.app.value(row);
    assert!(after == before || ROWS[row].accepts(&after));
}

#[test]
fn a_mod_is_switched_off_and_on_and_a_clean_session_is_saved() {
    let mut b = bench(true);
    fs::create_dir_all(b.root.join("bin/plugins")).unwrap();
    fs::write(b.root.join("bin/plugins/teste.asi"), b"nao executar").unwrap();
    b.app.go(Page::Mods);
    b.draw();
    let found = b.app.mods.as_ref().unwrap().mods.clone();
    let entry = found.iter().find(|m| m.name.contains("teste")).expect("the test mod is listed");
    assert!(entry.enabled);
    b.click(Act::ToggleMod(entry.id.clone()));
    let off = b.app.mods.as_ref().unwrap().mods.iter().find(|m| m.name.contains("teste")).unwrap().clone();
    assert!(!off.enabled && !b.root.join("bin/plugins/teste.asi").exists());
    b.click(Act::ToggleMod(off.id));
    assert!(b.root.join("bin/plugins/teste.asi").exists());

    b.click(Act::CleanLaunch);
    b.click(Act::Save);
    assert!(store::load_lmb(&b.root).unwrap().mods.clean_launch);
}

#[test]
fn closing_with_pending_changes_asks_first() {
    let mut b = bench(true);
    assert_eq!(b.app.close(), Some(Effect::Quit));
    b.app.act(Act::CleanLaunch);
    assert_eq!(b.app.close(), None);
    assert_eq!(b.click(Act::Quit), Some(Effect::Quit));
}

#[test]
fn the_game_never_starts_from_an_unprepared_installation() {
    let mut b = bench(true);
    assert!(matches!(b.app.act(Act::Play), Some(Effect::Launch(root, _)) if root == b.root));
    fs::remove_file(b.root.join("shinka_h.dll")).unwrap();
    b.app.act(Act::Refresh);
    b.app.settle();
    assert_eq!(b.app.act(Act::Play), None);
    assert!(b.app.toast.as_ref().unwrap().text.contains("shinka_h.dll"));
    assert!(!b.app.game);
}

#[test]
fn a_refused_folder_explains_itself_and_offers_the_right_one() {
    let mut b = bench(false);
    let (parent, root) = (b.root.parent().unwrap().to_owned(), b.root.clone());
    b.app.act(Act::Use(parent.clone()));
    let refused = b.app.refused.clone().unwrap();
    assert_eq!((refused.problem, refused.nearby.clone()), (Problem::Unrelated, vec![root.clone()]));
    assert_eq!((b.app.page, b.app.root.as_ref()), (Page::Install, Some(&root)));
    let log = fs::read_to_string(b.app.state.join("shinka.log")).unwrap();
    assert!(log.contains(&format!("Pasta recusada: {}", parent.display())), "{log}");
    b.click(Act::Use(root));
    assert_eq!(b.app.refused, None);
    let gone = b.root.join("shinka_runtime.dll");
    fs::remove_file(&gone).unwrap();
    b.app.act(Act::Refresh);
    b.draw();
    assert!(b.app.install.as_ref().unwrap().state_text().contains("Arquivos obrigatórios ausentes: shinka_runtime.dll"));
    b.app.go(Page::Home);
    b.draw();
    assert!(!b.app.targets().iter().any(|t| t.act == Act::Play));
}

/// Answers the question on screen, which must be the expected one.
fn confirm(b: &mut Bench, title: &str) {
    let Some(Dialog::Confirm { title: asked, act, .. }) = b.app.dialog.clone() else { panic!("no question") };
    assert_eq!(asked, title);
    b.click(act);
    assert!(b.app.dialog.is_none());
}

#[test]
fn mods_come_in_and_go_without_another_launcher_in_both_engines() {
    for native in [false, true] {
        let mut b = bench(true);
        if native {
            fs::create_dir_all(b.root.join("nativo")).unwrap();
            fs::write(b.root.join("nativo/ShinkaNativo.exe"), b"x").unwrap();
        }
        b.app.prefs.native = native;
        b.app.go(Page::Mods);
        b.draw();
        assert_eq!(b.click(Act::PickMod(false)), Some(Effect::PickMod(false)));
        assert_eq!(b.app.targets().iter().any(|t| t.act == Act::GetVise), !native, "the VISE is for the normal engine");
        let from = b.root.with_file_name("Teste.asi");
        fs::write(&from, crate::core::native_mods::tests::library()).unwrap();
        b.app.act(Act::BringMod(from.clone()));
        b.draw();
        assert!(b.app.mods.as_ref().unwrap().mods.is_empty(), "nothing comes in before the answer");
        confirm(&mut b, "Instalar este mod?");
        let installed = b.root.join(if native { "nativo/mods/Teste.asi" } else { "bin/plugins/Teste.asi" });
        assert!(installed.is_file() && from.is_file());
        let id = |b: &Bench| b.app.mods.as_ref().unwrap().mods[0].id.clone();
        let one = id(&b);
        b.click(Act::ToggleMod(one));
        assert!(!installed.exists() && !b.app.mods.as_ref().unwrap().mods[0].enabled);
        let one = id(&b);
        b.click(Act::DropMod(one));
        confirm(&mut b, "Excluir este mod?");
        assert!(b.app.mods.as_ref().unwrap().mods.is_empty());
    }
}

#[test]
fn saved_games_are_imported_and_restored_only_after_an_answer() {
    let mut b = bench(true);
    b.app.prefs.native = false;
    let title = crate::core::native::TITLE;
    let file = format!("data/{title}/saves/0009000000000001/jogo/a.bin");
    let put = |root: &Path, text: &str| {
        fs::create_dir_all(root.join(&file).parent().unwrap()).unwrap();
        fs::write(root.join(&file), text).unwrap();
    };
    put(&b.root, "meu");
    b.app.go(Page::Saves);
    b.click(Act::BackupSaves);
    let copy = b.app.saves.as_ref().unwrap()[0].clone();
    assert_eq!(b.click(Act::PickGames(true)), Some(Effect::PickGames(true)));
    let port = b.root.with_file_name("Outro");
    put(&port, "de fora");
    b.app.act(Act::BringGames(port));
    b.draw();
    assert_eq!(fs::read_to_string(b.root.join(&file)).unwrap(), "meu");
    confirm(&mut b, "Trazer estes jogos salvos?");
    assert_eq!(fs::read_to_string(b.root.join(&file)).unwrap(), "de fora");
    b.click(Act::RestoreGames(copy));
    confirm(&mut b, "Voltar a esta cópia?");
    assert_eq!(fs::read_to_string(b.root.join(&file)).unwrap(), "meu");
    assert_eq!(b.app.saves.as_ref().unwrap().len(), 3, "every change kept a copy");
}

#[test]
fn every_page_of_a_protected_installation_leaves_it_untouched() {
    let mut b = bench(false);
    let files = fixture::listing(&b.root);
    for page in Page::all() {
        b.app.go(page);
        b.draw();
    }
    b.app.go(Page::Home);
    b.draw();
    assert!(b.app.health.as_ref().is_some_and(|h| h.as_ref().is_ok_and(|h| !h.checks.is_empty())));
    fixture::assert_unchanged(&b.root, &files);
    // With permission the full check runs and leaves its log.
    b.app.act(Act::AllowWrites);
    b.app.act(Act::Refresh);
    b.draw();
    assert!(b.root.join("logs/system.log").is_file());
}

#[test]
fn a_new_installation_can_be_changed_at_once() {
    let mut b = bench(true);
    assert!(b.app.writable() && b.app.blocks().is_empty());
    b.app.act(Act::Profile(Profile::Preset(Preset::Ps5Pro)));
    b.app.go(Page::Optimize);
    b.click(Act::Apply);
    assert_eq!(b.app.dialog, None);
    assert!(b.app.applied.as_ref().is_some_and(|a| a.count > 0 && a.backup.is_some()));
    // The user can still turn the protection on, and off again with one click.
    b.app.go(Page::Install);
    b.click(Act::ForbidWrites);
    assert_eq!(b.app.blocks(), [Block::Protected]);
    b.click(Act::AllowWrites);
    assert!(b.app.writable());
}

#[test]
fn the_card_on_the_home_page_turns_writing_on_and_off() {
    let mut b = bench(true);
    b.app.go(Page::Home);
    b.click(Act::ForbidWrites);
    assert_eq!(b.app.blocks(), [Block::Protected]);
    b.click(Act::AllowWrites);
    assert!(b.app.writable() && b.app.blocks().is_empty());
}

#[test]
fn the_card_on_the_home_page_changes_the_preset_and_brings_the_custom_one_back() {
    let mut b = bench(true);
    let row = |key| index(key).unwrap();
    let (preset, water, blur) = (row("profile"), row("water_quality"), row("motion_blur"));
    // Its own settings, in an old order and with a value for the image that no preset has.
    b.app.go(Page::Settings(Section::Graphics));
    for (r, v) in [(water, "low"), (blur, "off"), (row("view_distance"), "1.25"), (row("upscaler_mode"), "native")] {
        assert!(ROWS[r].accepts(v), "{v}");
        b.app.act(Act::Pick(r, v.into()));
    }
    b.app.act(Act::Save);
    b.draw();
    let mine = b.toml();
    assert!(mine.contains("profile = \"custom\""));
    b.app.go(Page::Home);
    let pick = |b: &mut Bench, id: &str| {
        b.click(Act::Menu(preset));
        b.click(Act::Pick(preset, id.into()));
        b.app.act(Act::Close);
        assert_eq!(b.app.value(preset), id);
        assert!(!b.app.settings.as_ref().unwrap().dirty() && !b.app.quick);
        assert!(b.toml().contains(&format!("profile = \"{id}\"")));
    };
    // Through every preset, one after the other, and back.
    for p in Preset::ALL {
        pick(&mut b, p.id());
    }
    pick(&mut b, "custom");
    assert_eq!(LmbDoc::parse(&b.toml()), LmbDoc::parse(&mine));
    // Also after the launcher was closed, keeping what is not in the image.
    pick(&mut b, "ps5_pro");
    let state = b._dir.path().join("estado");
    b.app = App::new(state, Arc::new(|| {}));
    b.app.system_motion(true);
    b.app.start();
    b.draw();
    b.app.go(Page::Home);
    b.app.act(Act::Pick(row("perf_overlay"), "off".into()));
    b.app.act(Act::Save);
    b.draw();
    pick(&mut b, "custom");
    assert_eq!(b.app.value(row("perf_overlay")), "off");
    assert_eq!(["water_quality", "motion_blur", "view_distance", "upscaler_mode"].map(|k| b.app.value(row(k))), ["low", "off", "1.25", "native"]);
}

#[test]
fn the_memory_card_gives_memory_back_and_says_how_much() {
    let mut b = bench(true);
    b.app.go(Page::Home);
    b.draw();
    assert!(b.app.targets().iter().any(|t| t.act == Act::FreeMemory));
    // The work itself has its own tests: here it would touch every program that is open.
    b.app.finish(Done::Freed(memory::Freed { programs: 12, gained_mib: 2_150 }));
    assert_eq!(b.app.freed.map(|f| f.0), Some(2_150));
    assert!(b.app.next_timer().is_some());
    b.draw();
    b.app.freed = Some((2_150, Instant::now()));
    assert!(b.app.poll() && b.app.freed.is_none());
    let m = b.app.machine.as_ref().unwrap();
    assert!(m.ram_free_mib > 0 && m.ram_free_mib <= m.ram_total_mib);
}

#[test]
fn the_memory_help_at_the_start_is_on_until_the_user_turns_it_off() {
    let mut b = bench(true);
    b.app.go(Page::Style);
    for off in [true, false, true] {
        b.click(Act::MemoryOnPlay);
        assert_eq!(b.app.prefs.keep_memory, off);
        assert_eq!(Prefs::load(&b._dir.path().join("estado")).keep_memory, off);
    }
    // It has no notice of its own and never replaces what the card says.
    b.app.finish(Done::HandedBack(80));
    assert!(b.app.freed.is_none());
}

#[test]
fn the_preset_card_never_saves_other_pending_changes_or_a_protected_folder() {
    let mut b = bench(true);
    let (preset, overlay) = (index("profile").unwrap(), index("perf_overlay").unwrap());
    b.app.act(Act::Pick(overlay, "off".into()));
    assert!(b.app.settings.as_ref().unwrap().dirty());
    b.app.go(Page::Home);
    let before = b.toml();
    b.click(Act::Menu(preset));
    b.click(Act::Pick(preset, "ps5_pro".into()));
    assert!(b.app.settings.as_ref().unwrap().dirty());
    assert_eq!(b.toml(), before);
    b.app.act(Act::Discard);
    b.click(Act::ForbidWrites);
    let now = b.app.value(preset);
    b.click(Act::Menu(preset));
    b.click(Act::Pick(preset, "series_s".into()));
    assert_eq!((b.app.dialog.clone(), b.app.value(preset)), (Some(Dialog::Blocked(vec![Block::Protected])), now));
    assert_eq!(b.toml(), before);
}

#[test]
fn the_own_folder_is_offered_and_its_failure_is_explained() {
    let mut b = bench(true);
    let own = b._dir.path().join("Shinka");
    fixture::package(&own);
    b.app.own = own::examine(&own);
    b.app.go(Page::Install);
    b.draw();
    // Without a game folder there is nothing to prepare.
    assert!(!b.app.targets().iter().any(|t| t.act == Act::Prepare));
    assert!(prefs::same(&b.app.donor().unwrap(), &b.root));
    let source = b._dir.path().join("jogo");
    fs::create_dir_all(&source).unwrap();
    b.app.act(Act::UseSource(source));
    b.click(Act::Bring(Part::Saves));
    assert_eq!(b.app.bring, Bring { textures: true, settings: true, saves: false });
    b.click(Act::Prepare);
    assert!(b.app.prepare_error.as_ref().unwrap().contains("não tem os arquivos do jogo"), "{:?}", b.app.prepare_error);
    assert!(b.app.preparing.is_none() && b.app.close() == Some(Effect::Quit));
}

#[test]
fn a_new_engine_shows_the_button_that_prepares_the_folder() {
    let mut b = bench(true);
    fixture::package(&b.root);
    let source = b._dir.path().join("jogo");
    fs::write(b.root.join("shinka-game-dir.txt"), source.display().to_string()).unwrap();
    let offered = |b: &Bench| b.app.targets().iter().any(|t| t.act == Act::Prepare);
    for outdated in [false, true] {
        b.app.own = Some(own::Own { root: b.root.clone(), missing: Vec::new(), prepared: true, outdated, newer: None });
        for page in [Page::Home, Page::Install] {
            b.app.go(page);
            b.draw();
            assert_eq!(offered(&b), outdated, "{page:?}");
        }
        b.app.go(Page::Home);
        b.draw();
        assert_ne!(b.app.targets().iter().any(|t| t.act == Act::Play), outdated);
    }
    assert_eq!(b.app.game_source(), Some(source.clone()));
    assert_eq!(b.app.act(Act::Play), None);
    assert_eq!(b.app.page, Page::Install);
    // Without its textures the folder still knows the game, so the button is not dead.
    b.app.own = Some(own::Own { root: b.root.clone(), missing: Vec::new(), prepared: false, outdated: false, newer: None });
    b.app.go(Page::Install);
    b.draw();
    assert!(offered(&b) && b.app.game_source() == Some(source));
}

#[test]
fn the_window_never_changes_the_size_of_the_interface() {
    let mut b = bench(true);
    let sizes = [(1200, 780), (1564, 980), (1920, 1040), (2560, 1392)];
    let seen = sizes.map(|(w, h)| {
        b.app.frame(OutputSpec::new(w, h, 1), 1.0);
        b.app.layout.scale
    });
    assert_eq!(seen, [1.15; 4]);
    // The smallest window still shows a whole page.
    b.app.frame(OutputSpec::new(1024, 680, 1), 1.0);
    assert_eq!(b.app.layout.scale, 1.0);
}

#[test]
fn choosing_a_preset_fills_the_settings_and_touching_one_makes_it_custom() {
    let mut b = bench(true);
    let (preset, water, blur) = (index("profile").unwrap(), index("water_quality").unwrap(), index("motion_blur").unwrap());
    b.app.show(preset);
    b.click(Act::Menu(preset));
    b.click(Act::Pick(preset, "ps5_pro".into()));
    assert_eq!((b.app.value(preset).as_str(), &b.app.dialog), ("ps5_pro", &None));
    b.click(Act::Save);
    assert!(b.toml().contains("profile = \"ps5_pro\""));
    // One change, of any kind in the image, and the name goes away. Undoing it brings the name back.
    for (row, one, two) in [(water, "low", "high"), (blur, "off", "on")] {
        let before = b.app.value(row);
        let other = if before == one { two } else { one };
        b.app.act(Act::Pick(row, other.into()));
        assert_eq!(b.app.value(preset), "custom");
        b.app.act(Act::Pick(row, before));
        assert_eq!(b.app.value(preset), "ps5_pro");
        assert!(!b.app.settings.as_ref().unwrap().dirty());
    }
    b.app.act(Act::Pick(water, "low".into()));
    b.click(Act::Save);
    assert!(b.toml().contains("profile = \"custom\"") && !b.toml().contains("launcher_preset"));
    // What is not in the image leaves the preset alone.
    b.app.act(Act::Pick(preset, "series_x".into()));
    b.app.act(Act::Pick(index("perf_overlay").unwrap(), "medium".into()));
    assert_eq!(b.app.value(preset), "series_x");
}

#[test]
fn the_top_preset_comes_with_the_tip_about_dlss_5() {
    let mut b = bench(true);
    let (preset, nr) = (index("profile").unwrap(), index("dlss_nr").unwrap());
    b.app.show(preset);
    b.app.act(Act::Pick(preset, "high_end_pc".into()));
    assert_eq!((&b.app.dialog, b.app.value(nr).as_str()), (&Some(Dialog::Neural { ready: false }), "off"));
    b.click(Act::Neural);
    assert_eq!((&b.app.dialog, b.app.value(nr).as_str()), (&None, "on"));
    b.app.act(Act::Discard);
    // The same on the page that shows every change first, now with the file in place.
    fs::create_dir_all(b.root.join("bin/dlssnr/fp8")).unwrap();
    fs::write(b.root.join("bin/dlssnr/fp8/nvngx_dlssnr.dll"), b"x").unwrap();
    b.app.go(Page::Optimize);
    let top = Act::Profile(Profile::Preset(Preset::HighEnd));
    b.click(top.clone());
    assert_eq!(b.app.dialog, Some(Dialog::Neural { ready: true }));
    b.click(Act::Neural);
    assert!(b.app.plan.as_ref().unwrap().proposals.iter().any(|p| p.row == nr && p.selected));
    b.click(top);
    b.click(Act::Close);
    b.click(Act::Apply);
    assert_eq!((b.app.value(preset).as_str(), b.app.value(nr).as_str()), ("high_end_pc", "off"));
}

#[test]
fn looking_for_updates_never_mentions_the_original_launcher() {
    let mut b = bench(true);
    b.app.go(Page::Home);
    // The lookup itself goes to the network and is tested with a fake one in core::update.
    assert_eq!(crate::core::update::HOME, "JvShinka/shinka-launcher");
    let page = "https://github.com/alguem/shinka/releases/tag/v1.5.0".to_owned();
    b.app.update = Some(Update::New { version: "1.5.0".into(), page: page.clone(), parcel: None });
    assert_eq!(b.click(Act::Web(page.clone())), Some(Effect::Web(page)));
}

#[test]
fn a_newer_version_is_asked_about_once_nothing_else_is_going_on() {
    let mut b = bench(true);
    b.app.go(Page::Home);
    let found = || Update::New { version: "9.9.9".into(), page: "https://github.com/JvShinka/shinka-launcher/releases/tag/v9.9.9".into(), parcel: None };
    // Nobody asked: no news and no internet stay silent.
    b.app.toast = None;
    b.app.finish(Done::Update(Ok(Update::Latest), true));
    b.app.finish(Done::Update(Err("sem internet".into()), true));
    b.app.poll();
    assert!(b.app.toast.is_none() && b.app.dialog.is_none());
    // Another question comes first.
    b.app.dialog = Some(Dialog::Records);
    b.app.finish(Done::Update(Ok(found()), true));
    b.app.poll();
    assert_eq!(b.app.dialog, Some(Dialog::Records));
    b.app.act(Act::Records(false));
    b.app.poll();
    assert_eq!(b.app.dialog, Some(Dialog::Update));
    b.click(Act::Close);
    b.app.poll();
    assert_eq!(b.app.dialog, None, "the answer stands until the next time");
    assert!(b.app.targets().iter().any(|t| matches!(t.act, Act::Web(_))), "the home page still says it");
    // The person who looks for it gets an answer either way.
    b.app.finish(Done::Update(Ok(Update::Latest), false));
    assert!(b.app.toast.is_some());
    assert!(!b.app.prefs.no_update_check);
    b.app.act(Act::AutoUpdates);
    assert!(Prefs::load(&b.app.state).no_update_check);
}

#[test]
fn a_native_engine_that_does_not_open_says_why_and_offers_the_normal_one() {
    let mut b = bench(true);
    b.app.act(Act::Native);
    fs::create_dir_all(&b.app.state).unwrap();
    fs::write(play::log_path(&b.app.state), "Motor: render nativo\nO render nativo não abriu: Card lacks mesh shaders\n").unwrap();
    b.app.finish(Done::Game(Ok(3)));
    b.app.settle();
    assert!(matches!(&b.app.dialog, Some(Dialog::Native { why, .. }) if why == "Card lacks mesh shaders"), "{:?}", b.app.dialog);
    b.app.frame(SPEC, 1.0);
    assert!(b.app.targets().iter().any(|t| t.act == Act::PlayNormal) && b.app.targets().iter().any(|t| t.act == Act::Report));
}

#[test]
fn a_package_waiting_in_the_folder_is_offered_and_installed() {
    let mut b = bench(true);
    let write = |root: &Path, build: u64, updates: &Path, program: &str| {
        fs::write(root.join("ShinkaLauncher.exe"), program).unwrap();
        let text = serde_json::json!({"version": "1.4.0", "build": build, "updates": updates,
            "files": {"ShinkaLauncher.exe": crate::core::fixture::sha(program.as_bytes())}});
        fs::write(root.join(own::PACKAGE), text.to_string()).unwrap();
    };
    let next = tempfile::tempdir().unwrap();
    write(&b.root, 1, next.path(), "antigo");
    write(next.path(), 2, next.path(), "novo");
    b.app.own = own::examine(&b.root);
    let before = b.toml();
    b.app.go(Page::Home);
    b.app.act(Act::CheckUpdates);
    b.app.settle();
    assert_eq!(b.app.update, Some(Update::Ready("1.4.0".into())));
    b.click(Act::Update);
    b.app.settle();
    let program = b.app.restart.take().expect("opens again");
    assert_eq!((fs::read_to_string(program).unwrap(), b.toml()), ("novo".into(), before));
}

#[test]
fn shaders_ask_first_and_the_home_page_switches_the_native_engine() {
    let mut b = bench(true);
    fs::write(b.root.join(own::PACKAGE), "{}").unwrap();
    for name in ["cache/shaders/shaders.index", "cache/shaders/shaders.data", "nativo/ShinkaNativo.exe"] {
        fs::create_dir_all(b.root.join(name).parent().unwrap()).unwrap();
        fs::write(b.root.join(name), "x").unwrap();
    }
    b.app.reload();
    b.app.settle();
    b.app.go(Page::Home);
    b.click(Act::Native);
    assert!(b.app.prefs.native);
    b.click(Act::Go(Page::Shaders));
    b.click(Act::DeleteShaders);
    b.app.settle();
    assert!(b.root.join("cache/shaders/shaders.data").is_file(), "only after the answer");
    b.click(Act::ClearShaders(false));
    b.app.settle();
    assert!(!b.root.join("cache/shaders").exists());
    assert_eq!(b.click(Act::PickShaders), Some(Effect::PickShaders));
}

#[test]
fn every_page_is_at_most_two_clicks_away_in_any_window() {
    let mut b = bench(true);
    let reach = |app: &App| -> Vec<Page> {
        app.targets().iter().filter_map(|t| if let Act::Go(p) = t.act { Some(p) } else { None }).collect()
    };
    for spec in [OutputSpec::new(840, 620, 1), SPEC] {
        let mut seen = Vec::new();
        for place in Place::ALL {
            b.app.go(Page::Home);
            b.app.frame(spec, 1.0);
            assert!(reach(&b.app).contains(&place.pages()[0]), "{place:?}");
            b.app.go(place.pages()[0]);
            b.app.frame(spec, 1.0);
            seen.extend(reach(&b.app));
        }
        assert!(Page::all().iter().all(|p| seen.contains(p)), "{seen:?}");
    }
    let pages: usize = Place::ALL.iter().map(|p| p.pages().len()).sum();
    assert_eq!(pages, Page::all().len());
}

#[test]
fn the_advanced_part_stays_closed_until_asked() {
    let mut b = bench(true);
    b.app.go(Page::Optimize);
    b.draw();
    let more = |b: &Bench| b.app.targets().iter().filter(|t| t.act == Act::Analyze).count();
    let closed = more(&b);
    b.click(Act::Fold);
    b.draw();
    assert!(more(&b) > closed);
    b.app.go(Page::Home);
    b.app.go(Page::Optimize);
    b.draw();
    assert_eq!(more(&b), closed);
}

#[test]
fn the_engine_switches_live_under_experimental_and_in_the_search() {
    let mut b = bench(true);
    let boosts = |b: &Bench| b.app.targets().iter().filter(|t| matches!(t.act, Act::Boost(_))).count();
    b.app.go(Page::Optimize);
    b.click(Act::Fold);
    b.draw();
    assert_eq!(boosts(&b), 0);
    b.app.go(Page::Settings(Section::Experimental));
    b.draw();
    assert!(boosts(&b) > 0);
    b.app.go(Page::Home);
    b.app.query = "reage mais".into();
    b.draw();
    assert_eq!(boosts(&b), 1);
}

#[test]
fn the_keyboard_walks_the_home_page_even_where_an_action_repeats() {
    let mut b = bench(true);
    b.app.go(Page::Home);
    b.draw();
    let stops = b.app.targets().iter().filter(|t| t.focus).count();
    let mut seen = Vec::new();
    for _ in 0..stops {
        b.app.input(Input::Key(Key::Tab));
        b.app.frame(SPEC, 1.0);
        seen.push((b.app.pointer.focus.clone().unwrap(), b.app.pointer.nth));
    }
    let repeated = seen.iter().filter(|(a, _)| *a == Act::Go(Page::Optimize)).count();
    assert!(repeated >= 2, "the page and its button");
    seen.iter().enumerate().for_each(|(i, s)| assert!(!seen[..i].contains(s), "{s:?} twice"));
    assert_eq!(seen.len(), stops);
    assert!(!seen.iter().any(|(a, _)| matches!(a, Act::CloseWindow | Act::Maximize | Act::Minimize)));
}

#[test]
fn the_window_buttons_work_and_the_rest_of_the_header_moves_the_window() {
    let mut b = bench(true);
    assert_eq!(b.click(Act::Minimize), Some(Effect::Minimize));
    assert_eq!(b.click(Act::Maximize), Some(Effect::Maximize));
    let (high, controls) = b.app.strip();
    let free = |x: f32, y: f32| y < high && !controls.iter().any(|(r, _)| r.contains(x, y));
    assert!(free(500.0, 20.0) && !free(1400.0, 116.0), "empty header, then the search field");
    assert_eq!(controls.iter().filter(|(_, max)| *max).count(), 1);
    b.app.act(Act::CleanLaunch);
    assert_eq!(b.click(Act::CloseWindow), None, "asks about the pending change");
    assert_eq!(b.click(Act::Quit), Some(Effect::Quit));
}

#[test]
fn the_home_picture_is_changed_kept_and_given_back() {
    let mut b = bench(true);
    b.app.go(Page::Home);
    b.draw();
    let original = b.app.backdrop.clone();
    let file = b.root.with_file_name("capa.png");
    let mut image = Image::new(400, 200);
    image.rgba.fill(255);
    larp_ui::soft::write_png(&image, &file).unwrap();
    b.app.act(Act::UseCover(file.clone()));
    b.draw();
    assert_ne!(b.app.backdrop.rgba, original.rgba);
    assert_eq!(Prefs::load(&b.app.state).cover, Some(file.clone()));
    // A file that is not a picture changes nothing.
    b.app.act(Act::UseCover(b.root.join("lmb.toml")));
    assert_eq!(b.app.prefs.cover, Some(file));
    b.app.go(Page::Style);
    b.click(Act::BundledCover);
    b.app.go(Page::Home);
    b.draw();
    assert_eq!((b.app.backdrop.rgba == original.rgba, b.app.prefs.cover.clone()), (true, None));
}

#[test]
fn an_idle_window_asks_for_no_more_frames() {
    let mut b = bench(true);
    b.app.system_motion(false);
    for page in [Page::Home, Page::Settings(Section::Graphics)] {
        b.app.go(page);
        b.app.toast = None;
        // Counted in frames: a busy computer draws them slowly, but not more of them.
        let mut frames = 0;
        while b.app.frame(SPEC, 1.0) {
            frames += 1;
            assert!(frames < 400, "{page:?} never rests");
            std::thread::sleep(Duration::from_millis(4));
        }
        println!("{page:?}: {frames} quadros");
        let rev = b.app.backdrop_rev;
        assert!(!b.app.frame(SPEC, 1.0));
        assert_eq!(b.app.backdrop_rev, rev, "the picture is painted once");
    }
}

/// The box must come in and leave in small steps, turn back without a jump, and never answer while it leaves.
#[test]
fn boxes_open_and_close_smoothly() {
    let mut b = bench(true);
    let row = (0..ROWS.len()).find(|&r| ROWS[r].control == Control::Choice && ROWS[r].choices().len() > 4).unwrap();
    b.app.show(row);
    b.draw();
    b.app.system_motion(false);
    let shots = std::env::var_os("SHINKA_TEST_FRAMES").map(PathBuf::from);
    let lowest = |app: &App| app.packet().quads().iter().map(|q| q.opacity).min().unwrap();
    let run = |b: &mut Bench, name: &str| {
        let (mut seen, mut slowest) = (Vec::new(), Duration::ZERO);
        loop {
            let start = Instant::now();
            let more = b.app.frame(SPEC, 1.0);
            slowest = slowest.max(start.elapsed());
            seen.push(lowest(&b.app));
            if let Some(dir) = &shots
                && [2, 6, 12].contains(&seen.len())
            {
                larp_ui::soft::write_png(&b.app.software(), &dir.join(format!("{name}-{}.png", seen.len()))).unwrap();
            }
            if !more {
                break;
            }
            assert!(seen.len() < 400, "{name} never rests");
            std::thread::sleep(Duration::from_millis(5));
        }
        println!("{name}: {} quadros, pior {slowest:?}, {seen:?}", seen.len());
        seen
    };
    run(&mut b, "repouso");
    let confirm = Act::Restore(String::new());
    for (name, open) in [("lista", Act::Menu(row)), ("aviso", confirm)] {
        b.app.act(open);
        let seen = run(&mut b, name);
        assert!(seen[0] < 80 && *seen.last().unwrap() == 255, "{name} fades in");
        assert!(b.app.targets().iter().any(|t| t.layer > 0));
        b.app.act(Act::Close);
        b.app.frame(SPEC, 1.0);
        assert!(lowest(&b.app) > 0 && b.app.targets().iter().all(|t| t.layer == 0), "{name} no longer answers");
        run(&mut b, "fechar");
        assert_eq!(lowest(&b.app), 255, "{name} is gone");
    }
}

#[test]
fn the_look_changes_at_once_is_kept_and_goes_back() {
    use crate::ui::skin::{Accent, Base, Look, Size, Style};
    let mut b = bench(true);
    let toml = b.toml();
    let pixel = |b: &Bench| b.app.backdrop.rgba.clone();
    b.app.go(Page::Style);
    b.draw();
    let before = pixel(&b);
    b.click(Act::Style(Style::Accent(Accent::Hue(216))));
    b.click(Act::Style(Style::Base(Base::Black)));
    b.click(Act::Style(Style::Size(Size::Large)));
    b.draw();
    assert_ne!(pixel(&b), before, "the background follows the choice");
    let kept = Prefs::load(&b.app.state);
    assert_eq!(kept.look, Look { accent: Accent::Hue(216), base: Base::Black, size: Size::Large, ..Default::default() });
    // A new window starts with it, and the installation was never touched.
    let mut again = App::new(b.app.state.clone(), Arc::new(|| {}));
    again.frame(SPEC, 1.0);
    assert_eq!(again.prefs.look, kept.look);
    assert_eq!(b.toml(), toml);
    b.app.act(Act::Style(Style::Size(Size::Normal)));
    b.click(Act::OriginalLook);
    b.draw();
    assert_eq!((b.app.prefs.look, pixel(&b) == before), (Look::default(), true));
}

#[test]
fn every_look_draws_every_page_within_limits() {
    use crate::ui::skin::{Size, Style, THEMES};
    let mut b = bench(true);
    for size in [Size::Small, Size::Huge] {
        b.app.act(Act::Style(Style::Size(size)));
        for (i, page) in Page::all().into_iter().enumerate() {
            b.app.act(Act::Style(Style::Theme(i % THEMES.len())));
            b.app.go(page);
            for (w, h) in [(1360, 840), (960, 640)] {
                b.app.frame(OutputSpec::new(w, h, 1), 1.0);
                b.app.frame(OutputSpec::new(w, h, 1), 1.0);
                for t in b.app.targets().iter().filter(|t| t.focus && t.layer == 0) {
                    assert!(t.rect.x >= -1.0 && t.rect.right() <= w as f32 + 1.0, "{page:?} {size:?} {w}: {:?}", t.act);
                }
            }
        }
    }
}

#[test]
fn a_dismissed_suggestion_is_not_announced_again_until_asked() {
    let mut b = bench(true).limited();
    crate::core::nvidia::tests::place(&b.root);
    b.app.check_activity();
    b.app.settle();
    b.app.go(Page::Home);
    assert!(b.app.suggested() > 0);
    b.click(Act::Ignore);
    assert_eq!(b.app.suggested(), 0);
    b.draw();
    assert!(!b.app.targets().iter().any(|t| t.act == Act::Ignore));
    // It survives a new reading of the computer, and stays available on its page.
    b.app.replan();
    assert_eq!((b.app.suggested(), b.app.plan.as_ref().unwrap().proposals.is_empty()), (0, false));
    assert!(!Prefs::load(&b.app.state).ignored.is_empty());
    b.app.go(Page::Optimize);
    b.click(Act::Unignore);
    assert!(b.app.suggested() > 0);
    b.app.act(Act::Quiet);
    assert_eq!(b.app.suggested(), 0);
}

#[test]
fn fewer_people_is_saved_and_the_normal_amount_leaves_nothing() {
    let mut b = bench(true);
    for (amount, written) in [("50%", true), ("100%", false)] {
        b.app.go(Page::Settings(Section::Experimental));
        b.click(Act::Crowd(0, amount.into()));
        b.click(Act::Save);
        b.app.settle();
        assert_eq!(b.toml().contains("LARP_CROWD_DENSITY"), written, "{}", b.toml());
    }
}

#[test]
fn a_performance_switch_is_saved_and_can_be_undone() {
    let mut b = bench(true);
    b.app.act(Act::Topic(Topic::Rays));
    b.app.query = "luz que reage".into();
    b.click(Act::Boost(0));
    b.click(Act::Save);
    b.app.settle();
    assert!(b.toml().contains("LARP_GI_RESPONSE"), "{}", b.toml());
    b.app.act(Act::Topic(Topic::Rays));
    b.app.query = "luz que reage".into();
    b.click(Act::Boost(0));
    b.click(Act::Save);
    b.app.settle();
    assert!(!b.toml().contains("LARP_GI_RESPONSE"), "{}", b.toml());
}

#[test]
fn a_ray_tracing_choice_is_saved_and_the_engines_own_leaves_nothing() {
    let mut b = bench(true);
    for (value, written) in [("e", true), ("d", false)] {
        b.app.act(Act::Topic(Topic::Rays));
        b.app.query = "modelo do ray".into();
        b.click(Act::Ray(0, value.into()));
        b.click(Act::Save);
        b.app.settle();
        assert_eq!(b.toml().contains("LARP_DLSS_RR_PRESET"), written, "{}", b.toml());
    }
}

#[test]
fn the_opening_is_chosen_played_and_switched_off() {
    use crate::ui::opening::Way;
    let mut b = bench(true);
    b.app.go(Page::Style);
    for way in Way::ALL {
        b.click(Act::OpeningWay(way));
        assert_eq!(Prefs::load(&b.app.state).opening, way);
    }
    assert_eq!(b.app.act(Act::PlayOpening), None, "reduced motion always wins");
    b.app.system_motion(false);
    assert_eq!(b.app.act(Act::PlayOpening), Some(Effect::Opening));
    b.app.system_motion(true);
    b.click(Act::Opening);
    b.app.system_motion(false);
    assert!(Prefs::load(&b.app.state).no_opening && !b.app.opens());
    b.draw();
    assert!(!b.app.targets().iter().any(|t| t.act == Act::PlayOpening));
    // Choosing one turns it on again.
    b.app.act(Act::OpeningWay(Way::Slash));
    assert!(b.app.opens());
}

#[test]
fn a_background_painted_ahead_is_the_one_the_page_would_paint() {
    let mut b = bench(true);
    b.app.go(Page::Home);
    b.draw();
    let home = b.app.backdrop.rgba.clone();
    let (ahead, rev) = b.app.prepare_other().map(|(i, r)| (i.rgba.clone(), r)).expect("nothing is ready yet");
    assert!(b.app.prepare_other().is_none(), "once is enough");
    b.app.go(Page::Mods);
    b.draw();
    assert!(b.app.backdrop_rev == rev && b.app.backdrop.rgba == ahead);
    b.app.go(Page::Home);
    b.draw();
    assert!(b.app.backdrop.rgba == home);
    // A new color leaves nothing old behind.
    b.app.act(Act::Style(crate::ui::skin::Style::Theme(2)));
    b.app.go(Page::Mods);
    b.draw();
    assert!(b.app.backdrop.rgba != ahead);
}

/// A finished check, without looking at the computer the tests run on.
fn checked(b: &mut Bench, facts: &crate::core::preflight::Facts) {
    use crate::core::preflight::{Report, evaluate, key};
    let hw = b.app.machine.as_ref().unwrap().hw.clone();
    b.app.lab.report = Some(Report { when: "hoje".into(), key: key(&hw, &b.root), items: evaluate(facts) });
}

#[test]
fn a_blocked_pc_is_said_before_the_game_starts_and_the_user_decides() {
    use crate::core::preflight::tests::rtx5070;
    let mut b = bench(true);
    b.app.go(Page::Home);
    checked(&mut b, &rtx5070());
    assert!(matches!(b.app.act(Act::Play), Some(Effect::Launch(..))), "{:?}", b.app.dialog);
    let mut broken = rtx5070();
    broken.native.as_mut().unwrap().cpu.avx2 = false;
    checked(&mut b, &broken);
    assert_eq!(b.app.act(Act::Play), None);
    assert!(matches!(&b.app.dialog, Some(Dialog::Confirm { act: Act::Lab(LabAct::PlayAnyway), .. })), "{:?}", b.app.dialog);
    assert!(matches!(b.click(Act::Lab(LabAct::PlayAnyway)), Some(Effect::Launch(..))));
    assert!(b.app.dialog.is_none());
}

#[test]
fn the_diagnosis_draws_every_tab_in_every_size() {
    use crate::core::{components::{CATALOG, FileState, Seen}, preflight::{card, tests::rtx5070}, tech::{self, Asked, Session}};
    let mut b = bench(true);
    b.app.go(Page::Lab);
    b.app.settle();
    let facts = rtx5070();
    checked(&mut b, &facts);
    b.app.lab.files = CATALOG.components.iter().enumerate().map(|(i, c)| Seen {
        id: &c.id,
        files: vec![[FileState::Intact, FileState::Absent, FileState::Other, FileState::Altered("a assinatura não confere".into())][i % 4].clone()],
    }).collect();
    b.app.lab.undo = CATALOG.components.iter().map(|c| c.id.as_str()).collect();
    b.app.lab.techs = tech::matrix(card(&facts).as_ref(), &b.app.lab.files, &Asked::default(), &Session::default());
    for tab in lab::Tab::ALL {
        for (w, h, dpi) in [(840, 620, 1.0), (1024, 680, 1.0), (1564, 980, 1.0), (2560, 1440, 1.0), (2560, 1440, 1.5)] {
            b.app.act(Act::Lab(LabAct::Tab(tab)));
            b.app.frame(OutputSpec::new(w, h, 1), dpi);
            assert_eq!(b.app.lab.tab, tab);
            assert!(b.app.packet().validate(OutputSpec::new(w, h, 1)).is_ok(), "{tab:?} at {w}x{h}");
            for t in b.app.targets().iter().filter(|t| t.layer == 0) {
                assert!(t.rect.x >= -1.0 && t.rect.right() <= w as f32 + 1.0, "{tab:?} {:?} at {w}x{h}", t.act);
            }
            if w >= 1024 {
                for other in lab::Tab::ALL {
                    assert!(b.app.targets().iter().any(|t| t.act == Act::Lab(LabAct::Tab(other))), "{other:?} at {w}");
                }
            }
        }
    }
}

#[test]
fn without_the_files_of_nvidia_dlss_is_explained_and_never_shown_as_ready() {
    let mut b = bench(true).limited();
    fs::write(b.root.join("lmb.toml"), "[graphics]\nupscaler = \"dlss\"\n").unwrap();
    b.app.act(Act::Refresh);
    b.app.settle();
    b.app.machine = Some(Machine::sample());
    let (upscaler, rr) = (index("upscaler").unwrap(), index("ray_reconstruction").unwrap());
    let label = |app: &App| app.options(upscaler).into_iter().find(|(v, _)| v == "dlss").unwrap().1;
    assert!(b.app.lacks_dlss() && label(&b.app).contains("falta baixar"));
    // The home page says it, with the way out.
    b.app.go(Page::Home);
    b.click(Act::Dlss);
    assert_eq!(b.app.dialog, Some(Dialog::Dlss));
    b.draw();
    assert!(b.app.targets().iter().any(|t| t.act == Act::Lab(LabAct::FetchNow("nvidia".into()))), "one click downloads it");
    b.click(Act::Lab(LabAct::PickPackage("nvidia".into())));
    // What was saved stays, and choosing it again explains instead of pretending.
    assert_eq!(b.app.value(upscaler), "dlss");
    b.app.act(Act::Pick(upscaler, "fsr".into()));
    b.app.act(Act::Pick(upscaler, "dlss".into()));
    assert_eq!((b.app.value(upscaler).as_str(), &b.app.dialog), ("fsr", &Some(Dialog::Dlss)));
    b.app.act(Act::Close);
    // On another card the choice is what it always was.
    let mut amd = Machine::sample();
    (amd.hw.vendor, amd.hw.gpu, amd.hw.gpu_arch) = (Some(0x1002), Some("AMD Radeon RX 7800 XT".into()), Some("rdna3".into()));
    b.app.machine = Some(amd);
    assert!(!b.app.lacks_dlss() && !label(&b.app).contains("falta baixar"));
    b.app.machine = Some(Machine::sample());
    // Placed by hand, they are found when the window is used again.
    crate::core::nvidia::tests::place(&b.root);
    b.app.check_activity();
    b.app.settle();
    assert!(!b.app.lacks_dlss() && !label(&b.app).contains("falta baixar"));
    b.app.act(Act::Pick(upscaler, "dlss".into()));
    b.app.act(Act::Pick(rr, "on".into()));
    assert_eq!((b.app.value(upscaler).as_str(), &b.app.dialog), ("dlss", &None));
}

#[test]
fn instalacao_lists_what_is_missing_and_says_it_before_installing() {
    let mut b = bench(true);
    b.app.settle();
    b.app.machine = Some(Machine::sample());
    b.app.act(Act::Lab(LabAct::Tab(lab::Tab::Setup)));
    b.app.settle();
    assert!(b.app.lab.parts.iter().any(|p| p.id == "nvidia" && p.due()));
    b.draw();
    b.click(Act::Lab(LabAct::Install(None)));
    let Some(Dialog::Confirm { body, act, .. }) = &b.app.dialog else { panic!("{:?}", b.app.dialog) };
    assert!(body.contains("NVIDIA") && body.contains("fontes oficiais") && body.contains("você aceita"), "{body}");
    assert_eq!(*act, Act::Lab(LabAct::InstallNow(None)));
}

#[test]
fn saving_during_the_match_waits_for_it_to_end_without_a_warning() {
    let mut b = bench(true);
    b.app.settle();
    let row = index("upscaler_mode").unwrap();
    let to = if b.app.value(row) == "perf" { "quality" } else { "perf" };
    let file = b.root.join("lmb.toml");
    let before = fs::read(&file).ok();
    // Opened by this launcher, which is told when it closes.
    (b.app.activity, b.app.game) = (vec![Block::Game(1)], true);
    b.app.set(row, to);
    b.app.act(Act::Save);
    b.app.settle();
    assert_eq!(b.app.dialog, None);
    assert_eq!((b.app.value(row).as_str(), b.app.waiting), (to, 1));
    assert_eq!(fs::read(&file).ok(), before, "nothing is written while the game is open");
    (b.app.activity, b.app.game) = (Vec::new(), false);
    b.app.deliver();
    b.app.settle();
    assert_eq!((b.app.value(row).as_str(), b.app.waiting), (to, 0));
    assert!(fs::read_to_string(&file).unwrap().contains(to));
}

#[test]
fn a_component_changes_only_after_its_facts_are_shown_and_a_folder_is_chosen() {
    let mut b = bench(true);
    b.app.go(Page::Lab);
    b.app.settle();
    let before = fixture::listing(&b.root);
    b.app.act(Act::Lab(LabAct::Tab(lab::Tab::Components)));
    b.click(Act::Lab(LabAct::Repair("fsr".into())));
    let Some(Dialog::Confirm { title, body, .. }) = &b.app.dialog else { panic!("{:?}", b.app.dialog) };
    let c = crate::core::components::find("fsr").unwrap();
    assert!(title.contains(&c.version) && body.contains(&c.licence) && body.contains(&c.vendor) && body.contains("MB"), "{title} {body}");
    assert_eq!(b.click(Act::Lab(LabAct::PickPackage("fsr".into()))), Some(Effect::PickPackage("fsr".into())));
    // A folder without the package leaves everything as it was.
    let empty = tempfile::tempdir().unwrap();
    b.app.act(Act::Lab(LabAct::UsePackage("fsr".into(), empty.path().to_owned())));
    b.app.settle();
    assert!(b.app.toast.as_ref().is_some_and(|t| t.tone == Tone::Bad));
    fixture::assert_unchanged(&b.root, &before);
    // A protected installation is refused before anything is asked.
    let mut b = bench(false);
    b.app.act(Act::Lab(LabAct::Repair("fsr".into())));
    assert!(matches!(b.app.dialog, Some(Dialog::Blocked(_))));
}

#[test]
fn a_match_is_read_compared_and_reported() {
    use crate::core::perf::tests::log;
    let mut b = bench(true);
    fs::create_dir_all(b.root.join("logs")).unwrap();
    let path = b.root.join("logs").join("play.log.err");
    fs::write(&path, log(0.0)).unwrap();
    b.app.match_ended();
    b.app.settle();
    assert_eq!(b.app.lab.matches.len(), 1);
    b.app.match_ended();
    b.app.settle();
    assert_eq!(b.app.lab.matches.len(), 1, "the same match is kept once");
    assert!(b.app.lab.sampler_is_off() && !b.app.prefs.measure, "nothing extra runs unless asked");
    b.app.act(Act::Lab(LabAct::Tab(lab::Tab::Speed)));
    b.app.settle();
    b.click(Act::Lab(LabAct::Measure));
    assert!(Prefs::load(&b.app.state).measure);
    b.click(Act::Lab(LabAct::Export));
    let text = fs::read_to_string(b.app.lab.exported.as_ref().expect("a report")).unwrap();
    assert!(text.contains("Partidas guardadas") && !text.contains(&*b.root.to_string_lossy()), "{text}");
}

/// Every file below the state folder, with its size.
fn state_files(app: &App) -> Vec<(String, u64)> {
    let mut out: Vec<_> = fs::read_dir(&app.state).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.metadata().unwrap().len())).collect();
    out.sort();
    out
}

#[test]
fn nothing_is_recorded_before_the_answer_nor_after_a_no() {
    use crate::core::perf::tests::log;
    let mut b = bench(true);
    fs::create_dir_all(b.root.join("logs")).unwrap();
    fs::write(b.root.join("logs").join("play.log.err"), log(0.0)).unwrap();
    // As if nobody had answered, with the detailed measurement of an older version still on.
    b.app.prefs.records = None;
    b.app.prefs.measure = true;
    b.app.store_prefs();
    b.app.start();
    b.app.settle();
    assert_eq!(b.app.dialog, Some(Dialog::Records), "pergunta uma vez");
    b.draw();
    let asked = |app: &App, on: bool| app.targets().iter().any(|t| t.act == Act::Records(on));
    assert!(asked(&b.app, true) && asked(&b.app, false));
    // Leaving without an answer is not a yes, and the question comes back.
    b.app.act(Act::Close);
    assert_eq!((b.app.dialog.clone(), b.app.prefs.records), (None, None));
    b.app.start();
    b.app.settle();
    for answered in [false, true] {
        if answered {
            b.draw();
            b.click(Act::Records(false));
            assert_eq!(Prefs::load(&b.app.state).records, Some(false));
        }
        let before = state_files(&b.app);
        b.app.log("uma linha");
        b.app.say(Tone::Info, "um aviso");
        crate::core::prefs::note(&b.app.state, "um erro");
        b.app.match_began();
        assert!(b.app.lab.sampler_is_off(), "sem contadores do Windows");
        b.app.match_ended();
        b.app.settle();
        assert!(b.app.lab.matches.is_empty());
        assert_eq!(state_files(&b.app), before, "respondido: {answered}");
    }
    b.app.start();
    b.app.settle();
    assert_eq!(b.app.dialog, None, "a resposta fica guardada");

    // The page says why it is empty and turns it on. Turning it off stops a measurement in progress.
    b.app.act(Act::Lab(LabAct::Tab(lab::Tab::Speed)));
    b.app.settle();
    b.click(Act::Records(true));
    b.app.match_began();
    assert!(!b.app.lab.sampler_is_off());
    b.app.act(Act::Records(false));
    assert!(b.app.lab.sampler_is_off());
    b.app.act(Act::Records(true));
    b.app.match_ended();
    b.app.settle();
    assert_eq!(b.app.lab.matches.len(), 1);
}

#[test]
fn a_report_goes_to_the_developer_only_by_the_persons_hand() {
    let mut b = bench(true);
    b.app.act(Act::Lab(LabAct::Send));
    let Some(Dialog::Send(path)) = b.app.dialog.clone() else { panic!("{:?}", b.app.dialog) };
    assert!(path.is_file());
    b.draw();
    let page = crate::core::components::issue_page(&b.app.repository());
    // The address carries nothing about the person: the file is attached by hand.
    assert!(page.ends_with("/issues/new"));
    assert_eq!(b.click(Act::Web(page.clone())), Some(Effect::Web(page)));
}

#[test]
fn every_page_comes_to_rest() {
    let mut b = bench(true);
    for page in Page::all() {
        b.app.go(page);
        for _ in 0..30 {
            b.app.frame(SPEC, 1.0);
        }
        assert!(!b.app.motion.moving, "{page:?} nunca para de se mover");
    }
}

/// A package that was never prepared, a game and another port with saves.
fn newcomer() -> (Bench, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let (root, game, port) = (dir.path().join("Shinka"), dir.path().join("jogo"), dir.path().join("app.tequila.launcher"));
    fixture::package(&root);
    fixture::source(&game);
    let slot = port.join("data/1A2B3C4D/saves/0009000000000001/00000000-0000-0000-0000-00001a2b3c4d/SARC0000~a");
    fs::create_dir_all(&slot).unwrap();
    fs::write(slot.join("f"), "progresso").unwrap();
    let mut app = App::new(dir.path().join("estado"), Arc::new(|| {}));
    app.system_motion(true);
    app.own = own::examine(&root);
    app.machine = Some(Machine::sample());
    app.begin_first();
    (Bench { app, root, _dir: dir }, game, port)
}

#[test]
fn the_first_start_asks_four_things_and_nothing_else() {
    use first::{FirstAct, FirstDone, Stage};
    let (mut b, game, port) = newcomer();
    b.draw();
    assert!(b.app.targets().iter().all(|t| !matches!(t.act, Act::Go(_) | Act::Search)), "só as perguntas");
    assert!(!b.app.targets().iter().any(|t| t.act == Act::First(FirstAct::To(Stage::Saves))), "sem jogo não continua");
    // A wrong folder is refused in place, with the reason.
    b.app.act(Act::UseSource(b.root.clone()));
    b.draw();
    assert!(matches!(&b.app.first.as_ref().unwrap().game, Some(Err(_))) && !b.app.first_ready());
    b.app.act(Act::UseSource(game));
    b.app.settle();
    assert!(b.app.first_ready(), "{:?}", b.app.first.as_ref().unwrap().game);
    b.click(Act::First(FirstAct::To(Stage::Saves)));
    // The disks are looked at only when the person asks.
    assert!(!b.app.busy("first-saves") && b.app.first.as_ref().unwrap().found.is_none());
    b.draw();
    assert!(b.app.targets().iter().any(|t| t.act == Act::First(FirstAct::FindSaves)));
    b.app.first_done(FirstDone::Found(Vec::new()));
    assert_eq!(b.click(Act::First(FirstAct::PickSaves)), Some(Effect::PickSaves));
    b.app.act(Act::First(FirstAct::UseSaves(b.root.clone())));
    b.draw();
    assert!(b.app.first.as_ref().unwrap().saves_error.is_some());
    b.app.act(Act::First(FirstAct::UseSaves(port)));
    b.draw();
    assert_eq!(b.app.first.as_ref().unwrap().saves.as_ref().unwrap().port, "Tequila");
    b.click(Act::First(FirstAct::Saves(None)));
    assert!(b.app.first.as_ref().unwrap().saves.is_none());
    // Room, engine, where the shaders go, and the ones already in this PC.
    let old = b.root.with_file_name("outro");
    fs::create_dir_all(old.join("cache/pipelines")).unwrap();
    fs::write(old.join("cache/pipelines/created-pipelines.bin"), b"VICPSOS1lista").unwrap();
    b.app.places = Some(vec![(b.root.parent().unwrap().to_owned(), 1)]);
    b.click(Act::First(FirstAct::To(Stage::Setup)));
    b.draw();
    // As it is until the search ends.
    let found = b.app.first.as_mut().unwrap().shaders.take();
    b.app.frame(SPEC, 1.0);
    assert!(!b.app.targets().iter().any(|t| t.act == Act::First(FirstAct::To(Stage::Graphics))), "espera a procura");
    b.app.first.as_mut().unwrap().shaders = found;
    b.draw();
    let plan = |b: &Bench| b.app.first.as_ref().unwrap().plan(false);
    assert_eq!((plan(&b).from, plan(&b).place), (Some(old), None));
    b.click(Act::First(FirstAct::Reuse(false)));
    assert!(plan(&b).from.is_none() && plan(&b).fresh);
    b.click(Act::First(FirstAct::Reuse(true)));
    assert_eq!(b.click(Act::First(FirstAct::PickPlace)), Some(Effect::PickPlace));
    b.app.act(Act::First(FirstAct::Place(Some(b.root.join("tools")))));
    b.app.settle();
    assert!(b.app.first.as_ref().unwrap().place_error.is_some() && plan(&b).place.is_none());
    let disk = b.root.with_file_name("disco");
    fs::create_dir_all(&disk).unwrap();
    b.app.act(Act::First(FirstAct::Place(Some(disk.clone()))));
    b.app.settle();
    assert_eq!(plan(&b).place, Some(disk));
    b.draw();
    b.click(Act::First(FirstAct::Place(None)));
    assert_eq!(plan(&b).place, None);
    b.app.act(Act::First(FirstAct::Native(true)));
    assert!(b.app.prefs.native);
    b.app.act(Act::First(FirstAct::Native(false)));
    b.draw();
    b.click(Act::First(FirstAct::To(Stage::Graphics)));
    assert_eq!(b.app.first.as_ref().unwrap().preset, Preset::SeriesX, "a sugestão para 12 GB");
    b.click(Act::First(FirstAct::Preset(Preset::Ps5Pro)));
    // The stand-in package lacks the makers' libraries: it says so instead of failing later.
    b.click(Act::First(FirstAct::Settings));
    b.app.settle();
    b.draw();
    assert!(b.app.first.as_ref().unwrap().stay);
    b.click(Act::First(FirstAct::To(Stage::Graphics)));
    b.draw();
    b.click(Act::First(FirstAct::Play));
    b.app.settle();
    b.draw();
    assert!(!b.app.first.as_ref().unwrap().stay);
    let f = b.app.first.as_ref().unwrap();
    assert_eq!((f.stage, f.preset), (Stage::Making, Preset::Ps5Pro));
    assert!(f.troubles.iter().any(|t| t.needed && t.chosen()), "{:?}", f.troubles);
    assert!(b.app.preparing.is_none());
    b.app.act(Act::First(FirstAct::Anyway));
    assert!(b.app.preparing.is_none(), "sem as bibliotecas não prepara");
    assert!(b.app.targets().iter().any(|t| t.act == Act::First(FirstAct::Fetch)));
    b.click(Act::First(FirstAct::To(Stage::Graphics)));
    assert_eq!(b.app.first.as_ref().unwrap().stage, Stage::Graphics);
}

#[test]
fn the_first_start_finds_the_game_by_itself_or_says_it_did_not() {
    use first::{FirstAct, Stage};
    let (mut b, game, _) = newcomer();
    b.app.settle();
    b.draw();
    assert_eq!((b.app.games.clone(), b.app.source.clone()), (Some(Vec::new()), None));
    assert!(b.app.targets().iter().any(|t| t.act == Act::PickSource) && !b.app.first_ready());
    // The person extracts the game and asks again.
    b.app.places = Some(vec![(game.parent().unwrap().to_owned(), 2)]);
    b.click(Act::FindGame);
    b.app.settle();
    assert_eq!(b.app.source.as_ref(), Some(&game));
    assert!(b.app.first_ready());
    b.click(Act::First(FirstAct::To(Stage::Saves)));
    // A second copy is offered, never chosen in place of the person.
    let other = game.with_file_name("outra cópia");
    fixture::source(&other);
    b.app.act(Act::First(FirstAct::To(Stage::Game)));
    b.app.act(Act::FindGame);
    b.app.settle();
    assert_eq!(b.app.source.as_ref(), Some(&game));
    b.click(Act::UseSource(other.clone()));
    b.app.settle();
    assert_eq!(b.app.source, Some(other));
    // Leaving the questions is not a dead end.
    b.app.act(Act::First(FirstAct::Skip));
    b.app.act(Act::Go(Page::Home));
    b.click(Act::Begin);
    assert!(b.app.first.is_some());
}

#[test]
fn a_game_that_is_gone_is_said_before_starting_and_looked_for() {
    let mut b = bench(true);
    let game = b.root.with_file_name("jogo");
    fixture::source(&game);
    fixture::prepared_with(&b.root, b"executavel", Some(&game));
    b.app.act(Act::Refresh);
    b.app.settle();
    assert_eq!(b.app.lost, None);
    fs::rename(&game, b.root.with_file_name("mudou")).unwrap();
    b.app.act(Act::Refresh);
    b.app.settle();
    assert_eq!(b.app.lost, Some(game));
    b.app.act(Act::Go(Page::Home));
    b.draw();
    assert!(!b.app.targets().iter().any(|t| t.act == Act::Play), "sem o jogo não há o que iniciar");
    assert!(b.app.targets().iter().any(|t| t.act == Act::PickSource));
    assert!(b.app.act(Act::Play).is_none());
    assert!(b.app.toast.as_ref().unwrap().text.contains("game_scarlett_master.exe"));
    b.click(Act::FindGame);
    b.app.settle();
    assert!(b.app.toast.as_ref().unwrap().text.starts_with("Não encontrei"));
    // A folder that is not Shinka's own is never prepared from here.
    b.app.places = Some(vec![(b.root.parent().unwrap().to_owned(), 1)]);
    b.click(Act::FindGame);
    b.app.settle();
    assert!(b.app.preparing.is_none() && b.app.toast.as_ref().unwrap().text.contains("mudou"));
}

#[test]
fn a_game_that_moved_is_found_and_shinkas_own_folder_follows_it() {
    let (mut b, game, _) = newcomer();
    fixture::prepared_with(&b.root, b"executavel", Some(&game));
    b.app.first = None;
    b.app.root = Some(b.root.clone());
    b.app.own = Some(own::Own { root: b.root.clone(), missing: Vec::new(), prepared: true, outdated: false, newer: None });
    let moved = game.with_file_name("mudou");
    fs::rename(&game, &moved).unwrap();
    b.app.act(Act::Refresh);
    b.app.settle();
    assert_eq!(b.app.lost, Some(game));
    b.app.places = Some(vec![(moved.parent().unwrap().to_owned(), 2)]);
    // The own folder is adjusted by itself, whatever page is open.
    b.app.act(Act::Go(Page::Install));
    b.app.act(Act::FindGame);
    b.app.settle();
    assert_eq!(b.app.source, Some(moved));
    assert!(b.app.preparing.is_some() || b.app.prepare_error.is_some(), "começou a preparar");
}

#[test]
fn the_first_steps_fit_every_window_and_leave_once_prepared() {
    use first::{FirstAct, Game, Stage};
    let (mut b, game, _) = newcomer();
    b.app.source = Some(game);
    b.app.first.as_mut().unwrap().game = Some(Ok(Game { need: 1, free: Some(2) }));
    for (w, h, dpi) in [(1024, 680, 1.0), (1564, 980, 1.0), (2560, 1440, 1.5)] {
        for stage in [Stage::Game, Stage::Saves, Stage::Setup, Stage::Graphics, Stage::Making] {
            b.app.first.as_mut().unwrap().stage = stage;
            b.app.frame(OutputSpec::new(w, h, 1), dpi);
            assert!(b.app.packet().validate(OutputSpec::new(w, h, 1)).is_ok(), "{stage:?} at {w}x{h}");
            for t in b.app.targets() {
                assert!(t.rect.x >= 0.0 && t.rect.right() <= w as f32 + 1.0 && t.rect.bottom() <= h as f32, "{stage:?} {:?} at {w}x{h}", t.act);
            }
        }
    }
    // A finished preparation opens the folder and asks for the match by itself.
    fixture::prepared(&b.root);
    b.app.prepared(Ok(()));
    assert!(b.app.first.is_none());
    b.app.settle();
    let said = b.app.pending.take().is_some() || b.app.toast.is_some() || b.app.dialog.is_some();
    assert!(said && !b.app.autoplay);
    // A prepared package never sees the questions again.
    b.app.begin_first();
    assert!(b.app.first.is_none());
    assert!(b.app.act(Act::First(FirstAct::Play)).is_none());
}

#[test]
fn the_first_steps_can_end_in_the_settings_instead_of_the_game() {
    use first::{FirstAct, Stage};
    let (mut b, game, _) = newcomer();
    b.app.source = Some(game);
    b.app.first.as_mut().unwrap().stage = Stage::Making;
    b.app.show_preparing("Preparando texturas", "1 de 2", 1, 2);
    b.draw();
    // Changed while it prepares.
    b.click(Act::First(FirstAct::Stay(true)));
    fixture::prepared(&b.root);
    b.app.prepared(Ok(()));
    b.app.settle();
    assert!(b.app.first.is_none() && !b.app.autoplay && b.app.pending.is_none());
    assert_eq!(b.app.page, Page::Settings(Section::Graphics));
}

#[test]
fn developer_mode_turned_on_with_the_window_open_is_noticed() {
    let mut b = bench(true);
    let titles = |app: &App| app.health_lines().unwrap().unwrap().into_iter().map(|l| l.title).filter(|t| t.contains("desenvolvedor")).collect::<Vec<_>>();
    for (now, title) in [(false, "Modo de desenvolvedor do Windows desligado"), (true, health::DEVELOPER_ON), (false, "Modo de desenvolvedor do Windows desligado")] {
        b.app.machine.as_mut().unwrap().hw.developer_mode = Some(!now);
        b.app.developer_mode_is(Some(now));
        b.app.settle();
        assert_eq!(titles(&b.app), [title]);
    }
    // No answer from Windows changes nothing.
    b.app.developer_mode_is(None);
    assert!(b.app.health.is_some());
}

#[test]
fn a_warning_about_a_setting_is_solved_by_its_button() {
    let mut b = bench(true);
    let row = index("rt_gi_ultra").unwrap();
    b.app.act(Act::Fix(Fix::Set("rt_gi_ultra", "on")));
    b.draw();
    assert_eq!((b.app.value(row).as_str(), b.app.settings.as_ref().unwrap().dirty()), ("on", false));
    b.app.act(Act::Fix(Fix::Set("rt_gi_ultra", "off")));
    b.draw();
    assert_eq!((b.app.value(row).as_str(), b.app.settings.as_ref().unwrap().dirty()), ("off", false));
}

/// Matches as they are kept, `ms` per frame, all in the same scenes.
fn played(ids: std::ops::Range<u64>, ms: f32) -> Vec<crate::core::perf::Summary> {
    use crate::core::perf::{Band, Summary};
    ids.map(|id| Summary { id, setup: "a".into(), free: 20, vram_peak: 6_000, vram_budget: 11_200, bands: [(4_000, Band { readings: 20, ms_sum: ms * 20.0 })].into(), ..Default::default() }).collect()
}

#[test]
fn svpi_changes_only_what_is_ticked_measures_and_gives_back() {
    use crate::{app::lab::{LabAct, Tab}, core::svpi::{Effect as Measured, Mode}};
    let mut b = bench(true).limited();
    let before = b.toml();
    b.app.act(Act::Lab(LabAct::Tab(Tab::Visual)));
    b.draw();
    assert!(b.app.lab.visual.is_empty() && b.app.prefs.visual == Mode::Off, "começa desligado");
    b.app.lab.matches = played(10..13, 33.0);
    b.click(Act::Lab(LabAct::Mode(Mode::Smart)));
    assert_eq!(b.app.lab.visual.iter().map(|p| (ROWS[p.row].key(), p.to.as_str())).collect::<Vec<_>>(), [("vram_limit", "off")]);
    assert_eq!(b.toml(), before, "escolher o modo não grava");
    b.click(Act::Lab(LabAct::Tick(0)));
    assert!(!b.app.targets().iter().any(|t| t.act == Act::Lab(LabAct::Improve)), "sem nada marcado não há o que aplicar");
    b.click(Act::Lab(LabAct::Tick(0)));
    b.click(Act::Lab(LabAct::Improve));
    assert_eq!(b.app.value(index("vram_limit").unwrap()), "off");
    let at = b.app.trial().expect("em uso").at;
    assert_eq!(b.app.visual_effect(), Some(Measured::Waiting { before: 3, after: 0 }));
    b.app.lab.matches.extend(played(at + 1..at + 4, 25.0));
    assert!(matches!(b.app.visual_effect(), Some(Measured::Faster { .. })));

    // The state lives in the preferences: closing in the middle loses nothing.
    let kept = crate::core::prefs::Prefs::load(&b.app.state);
    assert_eq!(kept.trial, b.app.prefs.trial);

    // Another driver: the numbers from before say nothing any more, and undoing still works.
    b.app.machine.as_mut().unwrap().hw.driver_version = Some("999.99".into());
    assert_eq!(b.app.visual_effect(), Some(Measured::OtherPc));
    b.click(Act::Lab(LabAct::Undone));
    assert_eq!(b.app.value(index("vram_limit").unwrap()), "80");
    assert!(b.app.trial().is_none() && b.app.prefs.trial.is_none());
}

#[test]
fn svpi_that_cannot_write_changes_nothing_and_a_damaged_state_starts_over() {
    use crate::{app::lab::LabAct, core::svpi::Mode};
    let mut b = bench(false).limited();
    let before = b.toml();
    b.app.act(Act::Lab(LabAct::Mode(Mode::Smart)));
    b.app.act(Act::Lab(LabAct::Improve));
    b.app.settle();
    assert!(matches!(b.app.dialog, Some(Dialog::Blocked(_))) && b.app.prefs.trial.is_none());
    assert_eq!(b.toml(), before);
    let file = b.app.state.join("shinka.json");
    let text = fs::read_to_string(&file).unwrap();
    let mut kept: serde_json::Value = serde_json::from_str(&text).unwrap();
    kept["trial"] = "quebrado".into();
    kept["visual"] = 12.into();
    fs::write(&file, kept.to_string()).unwrap();
    let prefs = crate::core::prefs::Prefs::load(&b.app.state);
    assert!(prefs.trial.is_none() && prefs.visual == Mode::Off);
    assert_eq!(prefs.selected, b.app.prefs.selected, "o resto continua");
}

#[test]
fn the_start_shows_its_real_step_and_can_be_cancelled_only_before_the_game() {
    use crate::core::launching::{Phase, Watch};
    let mut b = bench(true);
    b.app.game = true;
    b.app.start = Some(Watch::fixed(Phase::Validating));
    b.click(Act::StopStart);
    assert!(b.app.state.join("inicio-cancelar.txt").exists());
    assert_eq!(b.app.act(Act::Play), None, "nunca dois inícios");
    // The second click of a double click is not a wish to cancel. A click after it is.
    std::fs::remove_file(b.app.state.join("inicio-cancelar.txt")).unwrap();
    b.app.start = Some(Watch::begin(&b.app.state, &b.app.state, true, std::sync::Arc::new(|| {})));
    b.click(Act::StopStart);
    assert!(!b.app.state.join("inicio-cancelar.txt").exists());
    std::thread::sleep(std::time::Duration::from_millis(850));
    b.click(Act::StopStart);
    assert!(b.app.state.join("inicio-cancelar.txt").exists());
    for phase in [Phase::Launching, Phase::CompilingShaders { done: 5, total: 90 }, Phase::WaitingForWindow, Phase::Running] {
        b.app.start = Some(Watch::fixed(phase));
        b.draw();
        assert!(!b.app.targets().iter().any(|t| matches!(t.act, Act::StopStart | Act::Play)), "{phase:?}");
    }
    // A game that leaves before its window is told as what it is, and the button comes back.
    b.app.start = Some(Watch::fixed(Phase::Launching));
    b.app.finish(Done::Game(Ok(3)));
    b.draw();
    assert!(!b.app.game && b.app.phase() == Phase::Idle);
    assert!(b.app.targets().iter().any(|t| t.act == Act::Play));
}
