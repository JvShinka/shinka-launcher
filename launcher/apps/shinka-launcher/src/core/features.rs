//! Original launcher features and their state in Shinka. The parity matrix is generated from this
//! table and from the settings catalog, so nothing can disappear without showing here.
use super::catalog::{Control, ROWS, Section};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Tested,
    Untested,
    Planned,
    Blocked,
}

impl State {
    pub fn title(self) -> &'static str {
        match self {
            Self::Tested => "implementado e testado",
            Self::Untested => "implementado, aguardando teste",
            Self::Planned => "planejado",
            Self::Blocked => "bloqueado",
        }
    }
}

pub struct Feature {
    pub area: &'static str,
    pub name: &'static str,
    pub module: &'static str,
    pub state: State,
    pub test: &'static str,
    pub note: &'static str,
}

const fn f(area: &'static str, name: &'static str, module: &'static str, state: State, test: &'static str, note: &'static str) -> Feature {
    Feature { area, name, module, state, test, note }
}

use State::*;

pub static FEATURES: &[Feature] = &[
    f("Início", "Estado da instalação e versão do runtime", "gui.rs, discover.rs", Tested, "install::tests; instalação real só lida", "Reconhece a instalação preparada pelos arquivos dela, sem exigir outro launcher."),
    f("Início", "Iniciar o jogo (Play)", "launch.rs", Tested, "launch::tests; sessão real em 2026-12-28, saída 0", "Abre o jogo direto, em um processo próprio do Shinka."),
    f("Início", "Escolher predefinição", "preset_library.rs", Tested, "optimizer::tests", "Pela página Otimizar e pela linha Predefinição gráfica."),
    f("Diagnóstico", "Verificação do PC antes de preparar e jogar", "próprio do Shinka", Tested, "preflight::tests, app::tests", "Só lê. Avisa e deixa você decidir."),
    f("Diagnóstico", "Situação de cada tecnologia gráfica", "próprio do Shinka", Tested, "tech::tests, com linhas reais do registro do jogo", "Arquivo presente não conta como funcionando."),
    f("Diagnóstico", "Conferir, trazer e desfazer componentes oficiais", "próprio do Shinka", Tested, "components::tests, em pastas simuladas", "Não baixa nada sozinho."),
    f("Diagnóstico", "Laboratório de desempenho e comparação de partidas", "próprio do Shinka", Tested, "perf::tests, com um registro simulado", "A medição detalhada fica desligada até você ligar."),
    f("Diagnóstico", "Relatório sem dados pessoais", "próprio do Shinka", Tested, "dossier::tests", ""),
    f("Início", "Importar e exportar predefinição", "preset_library.rs", Planned, "", ""),
    f("Início", "Avisos de conflito (guardrails)", "frontier.rs", Untested, "Falta caso real de cada conflito", "Mostrados em Diagnóstico."),
    f("Início", "Correção automática dos conflitos", "frontier.rs", Planned, "", ""),
    f("Início", "Memória de vídeo estimada", "frontier.rs", Planned, "", ""),
    f("Configurações", "Busca", "gui.rs", Tested, "catalog::tests::search_ignores_accents_and_finds_original_names", "Também aceita o nome original e a chave."),
    f("Configurações", "Restaurar uma opção ao padrão", "gui.rs", Tested, "app::tests", ""),
    f("Configurações", "Esquema de teclado e mouse aplica atalhos", "lmb_config.rs", Untested, "Falta conferir no jogo", ""),
    f("Configurações", "Editar atalhos individuais", "F10 no jogo", Planned, "", "É feito no jogo."),
    f("Configurações", "Conquistas: avisos, som, volume, posição, segredos", "gui/achievements_view.rs", Planned, "", "As chaves são preservadas ao salvar."),
    f("Configurações", "Abrir lmb.toml", "gui.rs", Untested, "", ""),
    f("Cópias", "Cópia antes de cada gravação", "store.rs", Tested, "settings::tests", "Mesmo formato e pasta do original."),
    f("Cópias", "Listar e restaurar", "store.rs", Tested, "settings::tests; app::tests", ""),
    f("Cópias", "Restaurar o último arquivo bom", "store.rs", Planned, "", ""),
    f("Jogos salvos", "Listar cópias", "saves.rs", Untested, "Falta teste com saves reais copiados", ""),
    f("Jogos salvos", "Fazer cópia agora", "saves.rs", Untested, "Falta teste com saves reais copiados", ""),
    f("Jogos salvos", "Restaurar e importar saves", "saves.rs", Tested, "content::tests, em pastas simuladas", "Nos dois motores. Sempre faz uma cópia antes."),
    f("Mods", "Listar mods e conflitos", "mods/inventory.rs", Tested, "app::tests", ""),
    f("Mods", "Ligar e desligar mod", "mods/inventory.rs", Tested, "app::tests", ""),
    f("Mods", "Sessão limpa (sem mods)", "lmb_config.rs", Tested, "app::tests", ""),
    f("Mods", "Importar arquivo, pasta ou ZIP e excluir", "mods/router.rs; próprio do Shinka no nativo", Tested, "native_mods::tests, app::tests", "Falta conferir no jogo."),
    f("Mods", "VISE: instalar, atualizar, desfazer, menu", "mods/vise.rs", Untested, "Falta conferir no jogo", "Só no motor normal."),
    f("Ferramentas", "Diagnóstico do sistema", "preflight.rs", Tested, "Executado neste PC", "Textos dos testes ainda em inglês."),
    f("Ferramentas", "Relatório de erros em ZIP", "report.rs", Untested, "Falta teste com logs reais", ""),
    f("Ferramentas", "Abrir pasta de logs", "gui.rs", Untested, "", ""),
    f("Ferramentas", "Cache de shaders: tamanho, limpar, mover, pasta", "frontier.rs", Planned, "", ""),
    f("Ferramentas", "Heap de shaders da NVIDIA (Admin)", "nv_heap.rs", Blocked, "", "Altera o perfil do driver: depende de autorização sua."),
    f("Ferramentas", "Arquivo de paginação (Admin)", "pagefile.rs", Blocked, "", "Altera o Windows: depende de autorização sua."),
    f("Ferramentas", "Páginas grandes de memória (Admin)", "large_pages.rs", Blocked, "", "Altera o Windows: depende de autorização sua."),
    f("Ferramentas", "Atalho no Steam e na área de trabalho", "steam_shortcut.rs", Planned, "", ""),
    f("Ferramentas", "MFG Unlocker e SM86: instalar e remover", "mfg_unlocker.rs, sm86_fg.rs", Planned, "", "As opções do lmb.toml já são editáveis."),
    f("Ferramentas", "Permitir executável próprio", "gui.rs", Planned, "", "A chave é preservada ao salvar."),
    f("Ferramentas", "Lista de conquistas, importar e zerar", "achievements.rs", Planned, "", ""),
    f("Preparação", "Estado da preparação", "native_setup/ready.rs", Tested, "install::tests", ""),
    f("Preparação", "Executar, pausar e retomar a preparação", "native_setup.rs", Untested, "own::tests com ferramentas substitutas; falta teste com o jogo", "Na pasta própria do Shinka, com as DLLs e ferramentas dele."),
    f("Atualizações", "Procurar nova versão do Shinka", "updater.rs", Tested, "update::tests com respostas simuladas; falta um repositório real", "Só consulta a internet quando você pede."),
    f("Atualizações", "Baixar, aplicar e desfazer", "updater.rs", Planned, "", "Substitui arquivos da instalação: exige testes próprios."),
    f("Recuperação", "Tela de falha com correções", "gui/launching.rs", Planned, "", "O código de saída e o log já são mostrados."),
    f("Entrada", "Navegar pelo teclado", "gui.rs", Tested, "app::tests", ""),
    f("Entrada", "Navegar pelo controle", "window.rs", Planned, "", ""),
];

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

pub fn parity_markdown() -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let raw = ROWS.iter().filter(|r| r.raw()).count();
    let _ = writeln!(
        out,
        "# Matriz de paridade do Shinka Launcher\n\nGerada por `ShinkaLauncher.exe --parity` a partir do registro que o runtime usa (`larp-settings-core/src/registry.rs`) e da tabela `core/features.rs`. Base: launcher 0.9.1, commit `8e9044a`.\n\n- Opções nomeadas: {}\n- Parâmetros do motor: {raw}\n- Funções: {}\n",
        ROWS.len() - raw,
        FEATURES.len()
    );
    let _ = writeln!(out, "## Resumo das funções\n\n| Estado | Funções |\n|---|---:|");
    for state in [Tested, Untested, Planned, Blocked] {
        let n = FEATURES.iter().filter(|f| f.state == state).count();
        let _ = writeln!(out, "| {} | {n} |", state.title());
    }
    let _ = writeln!(out, "\n## Funções\n\n| Recurso | Categoria original | Módulo original | Estado no Shinka | Teste de paridade | Observações |\n|---|---|---|---|---|---|");
    for f in FEATURES {
        let _ = writeln!(
            out,
            "| {} | {} | `{}` | {} | {} | {} |",
            cell(f.name), f.area, f.module, f.state.title(),
            if f.test.is_empty() { "—" } else { f.test },
            if f.note.is_empty() { "—" } else { f.note }
        );
    }
    let _ = writeln!(
        out,
        "\n## Opções\n\nTodas usam a mesma regra. **Ao carregar:** o valor vem de `lmb.toml`; se a chave falta, vale o padrão, sem gravar nada. **Ao salvar:** só a chave alterada muda, com cópia anterior em `settings-backup`; o arquivo é lido de novo e comparado. **Validação:** valores fora da coluna de limites são recusados. **Teste:** `catalog::tests::every_choice_is_accepted_and_survives_a_round_trip` e `settings::tests`.\n"
    );
    for section in Section::ALL {
        let _ = writeln!(
            out,
            "### {} (original: {})\n\n| Recurso | Parâmetro | Controle | Padrão | Validação e limites | Quando vale | Estado | Observações |\n|---|---|---|---|---|---|---|---|",
            section.title(), section.original()
        );
        for r in ROWS.iter().filter(|r| r.section == section) {
            let (table, key) = r.location();
            let note = match r.control {
                Control::Preset => "Aplica a predefinição inteira pela página Otimizar",
                Control::Monitor => "Lista os monitores detectados",
                _ if r.key() == "preset" => "Trocar substitui os atalhos",
                _ => "—",
            };
            let _ = writeln!(
                out,
                "| {} ({}) | `[{table}] {key}` | {} | `{}` | {} | {} | {} | {note} |",
                cell(r.label), cell(r.source.label()), r.control.name(), r.default(), cell(&r.limits()), r.applies(), Tested.title()
            );
        }
        let _ = writeln!(out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_lists_every_option_and_explains_what_is_blocked() {
        let text = parity_markdown();
        for r in ROWS.iter() {
            let (s, k) = r.location();
            assert!(text.contains(&format!("`[{s}] {k}`")), "{s}.{k}");
        }
        for f in FEATURES {
            assert!(f.state != Blocked || !f.note.is_empty(), "{}", f.name);
            assert!(f.state != Tested || !f.test.is_empty(), "{}", f.name);
        }
    }
}
