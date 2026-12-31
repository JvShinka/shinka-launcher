//! The project's checks, which are written in English for its own log, said in plain Portuguese.
use larp_launcher::{
    frontier::{Guardrail, GuardrailSeverity},
    preflight::{HealthReport, HealthSeverity},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Problem,
    Warning,
    Tip,
    Fine,
}

pub struct Line {
    /// Which check this is, to know how to solve it.
    pub id: String,
    pub level: Level,
    pub title: String,
    pub detail: String,
}

pub const DEVELOPER_ON: &str = "Modo de desenvolvedor do Windows ligado";

/// Every check, the most serious first, each one once. The shared check is silent when Developer Mode is on
/// or cannot be read, so `developer` says it here.
pub fn lines(report: &HealthReport, guardrails: &[Guardrail], developer: Option<bool>) -> Vec<Line> {
    // (A check made just before the mode was turned on does not speak against it.)
    let checks = report.checks.iter().filter(|k| developer != Some(true) || k.id != "windows.developer_mode").map(|k| {
        let level = match k.severity {
            HealthSeverity::Critical => Level::Problem,
            HealthSeverity::Warning => Level::Warning,
            HealthSeverity::Tip => Level::Tip,
            HealthSeverity::Ok => Level::Fine,
        };
        (level, &k.id, &k.title)
    });
    let rails = guardrails.iter().map(|g| {
        let level = match g.severity {
            GuardrailSeverity::Info => Level::Tip,
            GuardrailSeverity::Warning => Level::Warning,
            GuardrailSeverity::Conflict => Level::Problem,
        };
        (level, &g.id, &g.title)
    });
    let mut seen = Vec::new();
    let mut out: Vec<Line> = checks
        .chain(rails)
        .filter(|(_, id, ..)| !seen.contains(id) && { seen.push(*id); true })
        .map(|(level, id, title)| {
            let (title, detail) = plain(id, level, title).map_or_else(|| unknown(id, level), |(t, d)| (t.into(), d.into()));
            Line { id: id.clone(), level, title, detail }
        })
        .collect();
    match developer {
        Some(true) => out.push(Line { id: String::new(), level: Level::Fine, title: DEVELOPER_ON.into(), detail: "O jogo pode poupar trabalho do processador.".into() }),
        Some(false) => {}
        None => out.push(Line { id: String::new(), level: Level::Tip, title: "Modo de desenvolvedor não pôde ser lido".into(), detail: "O Windows não respondeu. Isso não impede de jogar.".into() }),
    }
    out.sort_by_key(|l| l.level);
    out
}

/// A check that has no text here yet. Its own words are in English and stay in the engine's log.
fn unknown(id: &str, level: Level) -> (String, String) {
    let title = if level == Level::Fine { "Outra verificação do motor passou" } else { "Outro aviso do motor" };
    (title.into(), format!("Código {id}. O texto completo, em inglês, está em logs, no arquivo system.log."))
}

fn plain(id: &str, level: Level, original: &str) -> Option<(&'static str, &'static str)> {
    let fine = level == Level::Fine;
    Some(match id {
        "driver.nvidia" if fine => ("Driver da NVIDIA aceito", "A versão instalada funciona com o jogo."),
        "driver.nvidia" => ("Driver da NVIDIA antigo", "Atualize pelo aplicativo ou pelo site da NVIDIA."),
        "nvidia.shader_heap" if fine => ("Espaço de shaders da NVIDIA certo", "Nada a mudar."),
        "nvidia.shader_heap" if original.contains("small") => ("Espaço de shaders da NVIDIA pequeno", "Pode causar erros da placa durante o jogo. O indicado é 2048 MB ou mais."),
        "system.pagefile" if fine => ("Memória virtual suficiente", "O Windows tem espaço de sobra para o jogo."),
        "system.pagefile" => ("Memória virtual baixa", "Aumente o arquivo de paginação do Windows, ou reinicie se já aumentou. O indicado é 24 GB somados com a RAM."),
        "windows.hags" => ("Agendamento da GPU desligado", "A geração de quadros precisa dele. Fica em Configurações do Windows, Tela, Elementos gráficos."),
        "windows.developer_mode" if level == Level::Tip => ("Modo de desenvolvedor do Windows desligado", "Opcional. Ligado, tira um pouco de trabalho do processador."),
        "windows.developer_mode" => ("Modo de desenvolvedor do Windows desligado", "É indicado quando a geração de quadros está ligada."),
        "system.ram_xmp" => ("Memória RAM na velocidade básica", "O perfil XMP ou EXPO parece desligado na BIOS."),
        "windows.power_plan" => ("Windows em modo de economia", "Isso tira quadros. Use Equilibrado ou Alto desempenho."),
        "config.ignored_env_ini" => ("O arquivo env.ini não é usado", "O jogo não lê esse arquivo. As configurações são as que você escolhe aqui no Shinka."),
        "game.files" if fine => ("Arquivos do jogo no lugar", "A pasta de origem tem tudo o que o jogo precisa."),
        "game.files" => ("Faltam arquivos do jogo de origem", "Sem eles o jogo fecha logo depois de abrir. Confira ou reinstale a sua cópia do jogo."),
        "game.build" => ("Versão do jogo diferente da esperada", "Os dados do jogo não são os da versão que o motor conhece. Ele pode não abrir."),
        "game.appdata" => ("Falta um arquivo de dados do jogo", "Confira ou reinstale a sua cópia do jogo."),
        "nvidia.shader_heap" => ("Espaço de shaders da NVIDIA não foi lido", "O driver não respondeu. Isso não impede de jogar."),
        "overlay.stale_mfg_unlocker" => ("Sobrou um arquivo de liberação de quadros", "Ele pode ser carregado mesmo com a opção desligada. Retire da pasta se você não o colocou de propósito."),
        "overlay.stale_dxgi_proxy" => ("Há um dxgi.dll extra na pasta bin", "Pode ser resto de outra instalação. Retire se você não o colocou de propósito."),
        "native.cpu" if fine => ("Processador compatível", "Tem as instruções que o motor usa."),
        "native.cpu" => ("Processador sem instruções necessárias", "O motor precisa de AVX2, FMA e BMI2."),
        "native.d3d12" if fine => ("Direct3D 12 disponível", "Abriu nesta placa."),
        "native.d3d12" => ("Direct3D 12 com problema", "Veja a página Diagnóstico para saber o que falta."),
        "native.bindless" if fine => ("Recursos da placa suficientes", "Ela tem o que o motor usa para desenhar."),
        "native.bindless" => ("A placa não informa todos os recursos", "O motor usa Shader Model 6.6 e barreiras avançadas. Atualize o driver e o Windows."),
        "native.driver" if fine => ("Driver de vídeo aceito", "A versão atende ao mínimo do motor."),
        "native.driver" => ("Confira o driver de vídeo", "A versão está abaixo da indicada ou não pôde ser comparada."),
        "native.rebar" if fine => ("Envio direto para a placa ativo", "O ReBAR está funcionando."),
        "native.rebar" => ("Envio direto para a placa inativo", "Opcional. O ReBAR depende da placa-mãe, e o Shinka não o altera."),
        "native.bypassio" if fine => ("Leitura rápida do disco disponível", "O Windows confirmou o BypassIO."),
        "native.bypassio" => ("Leitura rápida do disco não confirmada", "Opcional. O jogo lê pelo caminho comum."),
        "native.dstorage" | "native.dstoragecore" if fine => ("DirectStorage no lugar", "A biblioteca da Microsoft foi encontrada."),
        "native.dstorage" | "native.dstoragecore" => ("DirectStorage incompleto", "Veja a aba Componentes, em Diagnóstico."),
        "native.fs.install" | "native.fs.source" if fine => ("Formato do disco adequado", "O disco usa NTFS."),
        "native.fs.install" | "native.fs.source" => ("Formato do disco não indicado", "Prefira um disco em NTFS."),
        "native.disk.install" | "native.disk.source" if fine => ("Disco adequado", "O espaço e o tipo do disco atendem ao motor."),
        "native.disk.install" | "native.disk.source" => ("Confira o disco", "Falta espaço, ou o disco não é um SSD NVMe. Veja a página Diagnóstico."),
        "native.pack_gpu" if fine => ("Texturas prontas para esta placa", "Nada a mudar."),
        "native.pack_gpu" => ("Texturas feitas para outra placa", "Funcionam, mas o ideal é preparar o jogo de novo neste PC."),
        "rt_gi_ultra" => ("Iluminação ultra pode passar da memória da placa", "A Luz indireta ultra está ligada (o ajuste Ultra liga) e esta placa tem menos de 12 GB."),
        "shader_replace.missing" => ("Substituição de shaders sem arquivos", "Volte a opção para Automático, na página Inicialização."),
        "graphics.tree_tessellation" => ("Tesselação das árvores ligada", "Custa muitos quadros. Desligue em Gráficos, Cenário."),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_launcher::preflight::HealthCheck;

    #[test]
    fn the_worst_comes_first_and_nothing_is_said_in_english() {
        let check = |id: &str, severity| HealthCheck { id: id.into(), title: "English".into(), severity, detail: "text".into(), action: None };
        let report = HealthReport {
            checks: vec![
                check("driver.nvidia", HealthSeverity::Ok),
                check("windows.hags", HealthSeverity::Critical),
                check("windows.hags", HealthSeverity::Critical),
                check("something.new", HealthSeverity::Tip),
            ],
            system_log: String::new(),
        };
        let said = |on| lines(&report, &[], on).into_iter().map(|l| (l.level, l.title)).filter(|l| l.1.contains("desenvolvedor")).collect::<Vec<_>>();
        assert_eq!(said(Some(true)), [(Level::Fine, DEVELOPER_ON.to_owned())]);
        assert_eq!(said(None)[0].0, Level::Tip);
        assert!(said(Some(false)).is_empty(), "the shared check says it");
        let lines = lines(&report, &[], Some(false));
        assert_eq!(lines.iter().map(|l| l.title.as_str()).collect::<Vec<_>>(), ["Agendamento da GPU desligado", "Outro aviso do motor", "Driver da NVIDIA aceito"]);
        assert!(lines[1].detail.contains("something.new"));
    }
}
