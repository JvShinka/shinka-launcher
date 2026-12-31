//! The report of the Diagnóstico page, as a file the user can read, keep or send to someone. It leaves
//! this PC only if the user sends it, so names and folders of the user are taken out first.
use super::{
    components::{CATALOG, FileState, Seen},
    perf::{Finding, Summary},
    preflight::{Area, Cleaner, Report},
    tech::Tech,
};
use anyhow::Result;
use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

pub struct Dossier<'a> {
    pub report: Option<&'a Report>,
    pub techs: &'a [Tech],
    pub files: &'a [Seen],
    pub findings: &'a [Finding],
    pub matches: &'a [Summary],
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\n', '\r'], " ")
}

pub fn state(s: &FileState) -> String {
    match s {
        FileState::Absent => "Ausente".into(),
        FileState::Intact => "Original do fabricante".into(),
        FileState::Other => "Outra versão, assinatura válida".into(),
        FileState::Altered(why) => format!("Alterado: {why}"),
    }
}

pub fn markdown(d: &Dossier) -> String {
    let mut o = format!("# Diagnóstico do Shinka {}\n\nFeito neste PC, sem enviar nada para a internet. Não garante FPS nem compatibilidade com outros PCs.\n", super::VERSION);
    if let Some(r) = d.report {
        let _ = writeln!(o, "\n## Verificação do PC\n\nFeita em {}. Resultado geral: {}.\n\n| Área | Item | Resultado | Encontrado | Observação |\n|---|---|---|---|---|", r.when, r.worst().title());
        for area in Area::ALL {
            for i in r.items.iter().filter(|i| i.area == area) {
                let _ = writeln!(o, "| {} | {} | {} | {} | {} |", area.title(), cell(&i.name), i.verdict.title(), cell(&i.found), cell(&i.note));
            }
        }
    }
    if !d.techs.is_empty() {
        let _ = writeln!(o, "\n## Tecnologias gráficas\n\n| Tecnologia | Fabricante | Situação | Arquivos | O que o jogo informou | Observação |\n|---|---|---|---|---|---|");
        for t in d.techs {
            let _ = writeln!(o, "| {} | {} | {} | {} | {} | {} |", t.name, t.vendor, t.status.title(), cell(&t.files), cell(&t.reported), cell(&t.why));
        }
    }
    if !d.files.is_empty() {
        let _ = writeln!(o, "\n## Componentes\n\n| Componente | Versão esperada | Situação | Licença | Página oficial |\n|---|---|---|---|---|");
        for (c, seen) in CATALOG.components.iter().filter_map(|c| Some((c, d.files.iter().find(|s| s.id == c.id)?))) {
            let _ = writeln!(o, "| {} | {} | {} | {} | {} |", c.name, c.version, cell(&state(&seen.state())), c.licence, c.source);
        }
    }
    if !d.findings.is_empty() {
        let _ = writeln!(o, "\n## Última partida\n");
        for f in d.findings {
            let _ = writeln!(o, "- **{}** ({}). {}", f.title, f.sure.title().to_lowercase(), f.evidence);
        }
    }
    if !d.matches.is_empty() {
        let _ = writeln!(o, "\n## Partidas guardadas\n\nFPS renderizados, só em jogo livre.\n\n| Início | Minutos | FPS médio | Menor | Maior | Quadro mais longo (ms) | Pico de VRAM (MB) | Configuração |\n|---|---:|---:|---:|---:|---:|---:|---|");
        for s in d.matches.iter().rev().take(20) {
            let _ = writeln!(o, "| {} | {:.0} | {:.1} | {:.1} | {:.1} | {:.0} | {} | {} |", s.began, s.minutes, s.fps, s.low, s.high, s.longest, s.vram_peak, cell(&s.setup));
        }
    }
    o
}

pub fn write(state: &Path, root: &Path, game: Option<&Path>, d: &Dossier) -> Result<PathBuf> {
    let folder = state.join("relatorios");
    fs::create_dir_all(&folder)?;
    let path = folder.join(format!("diagnostico-{}.md", super::perf::now() as u64));
    fs::write(&path, Cleaner::new(root, game, Some(&root.join("data"))).clean(&markdown(d)))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::preflight::{Item, Verdict};

    #[test]
    fn the_file_has_every_part_and_no_name_of_the_user() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("Shinka | teste");
        let secret = root.join("ShinkaJogo.exe");
        let report = Report {
            when: "29/12/2026".into(),
            key: "nunca escrita".into(),
            items: vec![Item { area: Area::Programs, name: "ShinkaJogo.exe".into(), verdict: Verdict::Unchecked, found: format!("{} não abriu", secret.display()), note: String::new(), link: None }],
        };
        let files: Vec<Seen> = CATALOG.components.iter().map(|c| Seen { id: &c.id, files: vec![FileState::Intact] }).collect();
        let m = Summary { fps: 33.0, began: "ontem".into(), ..Default::default() };
        let path = write(d.path(), &root, None, &Dossier { report: Some(&report), techs: &[], files: &files, findings: &[], matches: &[m] }).unwrap();
        let text = fs::read_to_string(path).unwrap();
        for part in ["Verificação do PC", "Componentes", "Partidas guardadas", "DLSS Super Resolution", "33.0"] {
            assert!(text.contains(part), "{part}");
        }
        assert!(!text.contains("nunca escrita") && !text.contains(&*d.path().to_string_lossy()), "{text}");
        if let Ok(user) = std::env::var("USERNAME") {
            assert!(user.len() < 3 || !text.to_lowercase().contains(&user.to_lowercase()));
        }
    }
}
