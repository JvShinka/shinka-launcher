//! Shinka Launcher. Runs beside the original launcher and shares only the installation's files.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod app;
mod core;
mod ui;
mod leap;
mod opening;
mod window;

use crate::{
    app::{Act, App, Page},
    core::{features, guard, install, launch, machine, optimizer, play, prefs, settings::Settings},
};
use anyhow::{Context, Result, bail};
use larp_ui::primitives::OutputSpec;
use std::{path::Path, process::ExitCode, sync::Arc};

const HELP: &str = "ShinkaLauncher                      abre a janela
ShinkaLauncher --status PASTA       estado da instalação (só leitura)
ShinkaLauncher --launch-plan PASTA  como o jogo seria iniciado (só leitura)
ShinkaLauncher --analyze PASTA      proposta do otimizador (só leitura)
ShinkaLauncher --parity ARQUIVO     grava a matriz de paridade
ShinkaLauncher --shots PASTA LxA [ESCALA]  imagens de cada página, sem janela (escala do Windows: 1, 1.25, 1.5)
ShinkaLauncher --window-shot PNG LxA  quadro real da janela com D3D12
ShinkaLauncher --opening PASTA      quadros das três animações de abertura
ShinkaLauncher --pace LxA           ritmo real da janela em uso";

fn status(root: &Path) -> Result<()> {
    let root = install::validate(root)?;
    let seen = install::inspect(&root);
    println!("{}\n{}\n{seen:#?}", root.display(), seen.state_text());
    let tools = prefs::Prefs::load(&prefs::state_dir()?).tools;
    println!("Diretório de ferramentas: {}", tools.map_or("não configurado (opcional)".into(), |p| p.display().to_string()));
    println!("Atividade: {:?}", guard::activity(&root));
    println!("Diferenças ao carregar: {:?}", Settings::load(&root)?.dirty());
    Ok(())
}

fn launch_plan(root: &Path) -> Result<()> {
    let root = install::validate(root)?;
    let plan = launch::resolve(&root, &larp_launcher::discover::hardware())?;
    println!("Executável: {}\nPasta de trabalho: {}\nJogo de origem: {}", plan.exe.display(), plan.folder.display(), plan.game_dir.display());
    println!("Argumentos: {}", if plan.args.is_empty() { "nenhum".into() } else { plan.args.join(" ") });
    println!("Variáveis:");
    for (key, value) in &plan.vars {
        println!("  {key}={value}");
    }
    for note in &plan.notes {
        println!("Aviso: {note}");
    }
    Ok(())
}

fn analyze(root: &Path) -> Result<()> {
    let root = install::validate(root)?;
    let (settings, pc) = (Settings::load(&root)?, machine::detect(Some(&root)));
    for (name, value) in pc.facts() {
        println!("{name}: {value}");
    }
    for profile in optimizer::Profile::all() {
        let plan = optimizer::plan(profile, settings.doc(), &pc);
        println!("\n== {}", profile.title());
        for p in &plan.proposals {
            let row = &core::catalog::ROWS[p.row];
            let mark = if p.selected { 'x' } else { ' ' };
            println!("[{mark}] {}: {} -> {} ({})", row.key(), p.from, p.to, p.certainty.title());
        }
        for note in plan.notes.iter().chain(&plan.unsupported) {
            println!("    {note}");
        }
    }
    Ok(())
}

fn size(text: &str) -> Result<(u32, u32)> {
    let (w, h) = text.split_once('x').context("Tamanho: LARGURAxALTURA")?;
    let size = (w.parse()?, h.parse()?);
    if !(640..=3840).contains(&size.0) || !(400..=2160).contains(&size.1) {
        bail!("Tamanho fora de 640x400 a 3840x2160");
    }
    Ok(size)
}

/// The first start, with answers that only exist in memory.
fn first_shots(app: &mut App, save: &dyn Fn(&mut App, &str) -> Result<()>) -> Result<()> {
    use app::first::{FirstAct, Game, Stage, Trouble};
    let set = |app: &mut App, change: &dyn Fn(&mut app::first::First)| app.first.as_mut().into_iter().for_each(change);
    app.source = None;
    app.near.clear();
    app.prefs.installs.clear();
    app.games = Some(Vec::new());
    set(app, &|f| f.game = None);
    save(app, "01-não achou")?;
    app.source = Some("D:\\Jogos\\GTA VI".into());
    set(app, &|f| f.game = Some(Err("Não encontrei o game_scarlett_master.exe nesta pasta. Escolha a pasta do jogo, a que tem esse arquivo e os .rpf.".into())));
    save(app, "02-pasta errada")?;
    app.games = Some(vec![core::games::Seen { path: "D:\\Jogos\\GTA VI".into(), problem: None }]);
    set(app, &|f| f.game = Some(Ok(Game { need: 72 << 30, free: Some(310 << 30) })));
    save(app, "03-achou")?;
    app.games.iter_mut().for_each(|g| g.push(core::games::Seen { path: "E:\\Outra cópia".into(), problem: None }));
    save(app, "03b-achou dois")?;
    app.act(Act::First(FirstAct::To(Stage::Saves)));
    set(app, &|f| f.found = Some(Vec::new()));
    save(app, "04-sem saves")?;
    let found: Vec<_> = ["Tequila", "Frontier", "Suspect Native", "Darner", "Vodka", "Hustler"]
        .into_iter()
        .enumerate()
        .map(|(i, port)| core::ports::Found { path: format!("C:\\Exemplo\\{port}\\data\\7952987A\\saves").into(), port: port.into(), games: 3 - i.min(2), modified: 1_798_000_000 - i as u64 * 90_000 })
        .collect();
    set(app, &|f| (f.found, f.saves) = (Some(found.clone()), Some(found[0].clone())));
    save(app, "05-saves")?;
    app.act(Act::First(FirstAct::To(Stage::Setup)));
    set(app, &|f| f.shaders = None);
    save(app, "05b-procurando shaders")?;
    set(app, &|f| f.shaders = Some(Vec::new()));
    save(app, "05c-sem shaders")?;
    let ready = Some(core::reuse::Fit::Ready);
    set(app, &|f| {
        f.shaders = Some(vec![core::reuse::Found { path: "E:\\Jogos\\Tequila".into(), port: "Tequila".into(), classic: ready, native: ready, bytes: 5 << 30, here: false }]);
        f.place = Some(("E:\\Shaders".into(), Some(120 << 30)));
    });
    save(app, "05d-com shaders")?;
    set(app, &|f| f.place = None);
    app.act(Act::First(FirstAct::To(Stage::Graphics)));
    save(app, "06-gráficos")?;
    let old = true;
    let trouble = |name: &str, detail: &str, get, needed, old| Trouble { name: name.into(), detail: detail.into(), id: None, page: None, needed, get, old, skip: false };
    let part = |id| core::fetch::offer(id).map(|o| core::setup::Get::Component(o.id));
    let driver = core::drivers::Latest { maker: 0x10de, version: Some("999.99".into()), url: String::new(), bytes: 900 << 20, newer: Some(true) };
    set(app, &|f| {
        (f.stage, f.troubles) = (Stage::Making, vec![
            trouble("Microsoft Visual C++ Runtime 14.50", "Está faltando.", part("vcruntime"), true, false),
            trouble("DLSS completo, com Frame Generation", "", part("nvidia"), false, false),
            trouble("Desbloqueio do Frame Generation", "", Some(core::setup::Get::Sm86), false, false),
            trouble("Driver de vídeo", "580.88", Some(core::setup::Get::Driver(driver.clone())), false, old),
        ]);
    });
    save(app, "07-faltando")?;
    set(app, &|f| f.troubles = vec![trouble("Driver de vídeo", "580.88", Some(core::setup::Get::Driver(driver.clone())), false, old)]);
    save(app, "08-aviso")?;
    app.show_preparing("Preparando texturas", "data/levels/gta6/exemplo.ttpf", 37, 100);
    save(app, "09-preparando")
}

fn shots(out: &Path, (w, h): (u32, u32), dpi: f32) -> Result<()> {
    if !(1.0..=3.0).contains(&dpi) {
        bail!("Escala fora de 1 a 3");
    }
    std::fs::create_dir_all(out)?;
    let mut app = App::new(prefs::state_dir()?, Arc::new(|| {}));
    app.system_motion(true);
    app.start();
    app.settle();
    let asked = app.dialog.take();
    app.hush_update();
    let spec = OutputSpec::new(w, h, 1);
    let save = |app: &mut App, name: &str| -> Result<()> {
        app.settle();
        app.frame(spec, dpi);
        app.frame(spec, dpi);
        larp_ui::soft::write_png(&app.software(), &out.join(format!("{name}.png")))?;
        Ok(())
    };
    if asked == Some(app::Dialog::Records) {
        app.dialog = asked;
        save(&mut app, "00-pergunta dos dados")?;
        app.act(Act::Close);
    }
    let sample = |parcel| core::update::Update::New { version: "9.9.9".into(), page: "https://github.com/JvShinka/shinka-launcher/releases".into(), parcel };
    let found = app.update.replace(sample(Some(core::update::Parcel::sample())));
    app.dialog = Some(app::Dialog::Update);
    save(&mut app, "00-atualização")?;
    app.show_download();
    save(&mut app, "00-atualizando")?;
    app.show_nothing();
    app.update = found;
    app.dialog = Some(app::Dialog::Native { plain: "O Resizable BAR está desligado, e o render nativo precisa dele. Ligue na BIOS.", why: "GeForce RTX 3060 (LUID 0000000000011012) runs without Resizable BAR, and the Native version needs it.".into() });
    save(&mut app, "00-nativo recusado")?;
    app.act(Act::Close);
    app.dialog = Some(app::Dialog::Send("C:\\Exemplo\\Shinka\\launcher\\relatorios\\diagnostico-1.md".into()));
    save(&mut app, "00-enviar dados")?;
    app.act(Act::Close);
    if app.first.is_some() {
        return first_shots(&mut app, &save);
    }
    for (i, page) in Page::all().into_iter().enumerate() {
        app.go(page);
        save(&mut app, &format!("{:02}-{}", i + 1, page.rail().to_lowercase()))?;
    }
    for topic in core::catalog::Topic::ALL {
        app.act(Act::Topic(topic));
        save(&mut app, &format!("30-gráficos {}", topic.title().to_lowercase()))?;
    }
    for tab in app::lab::Tab::ALL {
        app.act(Act::Lab(app::lab::LabAct::Tab(tab)));
        save(&mut app, &format!("50-diagnóstico {}", tab.title().to_lowercase()))?;
        app.input(app::Input::Key(app::Key::End));
        save(&mut app, &format!("51-diagnóstico {} fim", tab.title().to_lowercase()))?;
    }
    app.go(Page::Install);
    app.frame(spec, dpi);
    app.input(app::Input::Key(app::Key::End));
    save(&mut app, "29-privacidade")?;
    app.act(Act::Topic(core::catalog::Topic::Nvidia));
    app.act(Act::Menu(core::catalog::index("fg_backend").context("opção")?));
    save(&mut app, "31-lista explicada")?;
    app.act(Act::Topic(core::catalog::Topic::General));
    let row = core::catalog::index("profile").context("opção")?;
    app.act(Act::Menu(row));
    save(&mut app, "33-predefinições")?;
    app.act(Act::Pick(row, "high_end_pc".into()));
    save(&mut app, "34-dica do DLSS 5")?;
    app.act(Act::Close);
    save(&mut app, "35-predefinição escolhida")?;
    app.act(Act::Dlss);
    save(&mut app, "36b-como baixar o DLSS")?;
    app.act(Act::Close);
    app.act(Act::Discard);
    app.go(Page::Home);
    app.act(Act::Menu(row));
    save(&mut app, "26-predefinições no início")?;
    app.act(Act::Close);
    app.pointer.focus = Some(Act::FreeMemory);
    app.pointer.ring = true;
    save(&mut app, "27-memória em foco")?;
    app.pointer.ring = false;
    app.pointer.focus = None;
    app.freed = Some((2_150, std::time::Instant::now() + std::time::Duration::from_secs(60)));
    save(&mut app, "28-memória liberada")?;
    app.freed = None;
    app.act(Act::Health);
    save(&mut app, "32-conferência")?;
    app.act(Act::Close);
    app.query = "sombra".into();
    save(&mut app, "20-busca")?;
    // States that need a click. Nothing is written: refusals come from the protected installation.
    app.act(Act::Topic(core::catalog::Topic::Nvidia));
    let row = core::catalog::index("upscaler_mode").context("opção")?;
    app.act(Act::Menu(row));
    save(&mut app, "21-lista aberta")?;
    app.act(Act::Pick(row, "perf".into()));
    app.pointer.ring = true;
    app.pointer.focus = Some(Act::Save);
    save(&mut app, "22-mudança pendente")?;
    if !app.writable() {
        app.act(Act::Save);
        save(&mut app, "23-gravação recusada")?;
    }
    app.act(Act::Close);
    app.go(Page::Home);
    for page in [Page::Optimize, Page::Install] {
        app.go(page);
        app.act(Act::Fold);
        save(&mut app, &format!("24-{} avançado", page.rail().to_lowercase()))?;
    }
    app.go(Page::Home);
    if app.writable() {
        app.act(Act::ForbidWrites);
        save(&mut app, "25-gravação desativada")?;
        app.act(Act::AllowWrites);
    }
    for (i, (name, ..)) in ui::skin::THEMES.iter().enumerate().skip(1) {
        app.act(Act::Style(ui::skin::Style::Theme(i)));
        app.go(if i % 2 == 0 { Page::Home } else { Page::Style });
        save(&mut app, &format!("40-tema {}", name.to_lowercase()))?;
    }
    app.act(Act::OriginalLook);
    app.go(Page::Style);
    app.frame(spec, dpi);
    app.input(app::Input::Key(app::Key::End));
    save(&mut app, "41-personalização fim")?;
    app.system_motion(false);
    for _ in 0..4 {
        app.input(app::Input::Move(300.0, 400.0));
        app.input(app::Input::Wheel(1.0));
    }
    app.system_motion(true);
    save(&mut app, "43-animação ao abrir")?;
    app.go(Page::Optimize);
    app.frame(spec, dpi);
    app.input(app::Input::Key(app::Key::End));
    save(&mut app, "42-otimizar fim")?;
    app.input(app::Input::Key(app::Key::Home));
    app.input(app::Input::Move(300.0, 500.0));
    for part in ["44-otimizar testes", "45-otimizar nitidez"] {
        for _ in 0..6 {
            app.input(app::Input::Wheel(-1.0));
        }
        save(&mut app, part)?;
    }
    Ok(())
}

fn run(args: &[String]) -> Result<ExitCode> {
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => window::run()?,
        // The shared launch service asks this program for the hardware in a process of its own.
        ["--hardware-json"] => println!("{}", serde_json::to_string(&larp_launcher::discover::hardware())?),
        ["--play", root] => {
            let code = play::supervise(Path::new(root))?;
            println!("Código de saída: {code}");
            std::process::exit(code);
        }
        ["--status", root] => status(Path::new(root))?,
        ["--launch-plan", root] => launch_plan(Path::new(root))?,
        ["--analyze", root] => analyze(Path::new(root))?,
        ["--parity", file] => std::fs::write(file, features::parity_markdown())?,
        ["--shots", dir, at] => shots(Path::new(dir), size(at)?, 1.0)?,
        ["--shots", dir, at, dpi] => shots(Path::new(dir), size(at)?, dpi.parse()?)?,
        ["--window-shot", file, at] | ["--window-shot", file, at, _] => {
            let (w, h) = size(at)?;
            let page = args.get(3).and_then(|p| Page::all().into_iter().find(|x| x.rail().eq_ignore_ascii_case(p)));
            println!("{}", window::capture(Path::new(file), (w as i32, h as i32), page)?);
        }
        ["--opening", dir] => opening::shots(Path::new(dir))?,
        ["--pace", at] => println!("{}", window::pace(size(at)?)?),
        _ => {
            println!("{HELP}");
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Erro: {e:#}");
            if let Ok(dir) = prefs::state_dir() {
                prefs::note(&dir, &format!("Erro: {e:#}"));
            }
            if args.is_empty() {
                use windows::{Win32::UI::WindowsAndMessaging::*, core::{HSTRING, w}};
                let text = HSTRING::from(format!("O Shinka não conseguiu abrir.\n\n{e:#}"));
                unsafe { MessageBoxW(None, &text, w!("Shinka Launcher"), MB_OK | MB_ICONERROR) };
            }
            ExitCode::FAILURE
        }
    }
}
