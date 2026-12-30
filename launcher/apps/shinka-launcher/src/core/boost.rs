//! Switches the runtime documents and leaves off (docs/environment-variables.md).
//! They live in `[overrides]` of lmb.toml, so the usual copy and undo cover them.
use larp_settings::lmb_config::LmbConfig;

pub struct Boost {
    pub key: &'static str,
    pub on: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    /// The heading it opens or continues. Neighbors share it.
    pub group: &'static str,
}

pub static BOOSTS: &[Boost] = &[
    Boost { key: "LARP_GI_RESPONSE", on: "fast", label: "Testar luz do 1.0", about: "A luz que rebate nas paredes e no chão reage bem mais rápido, com os valores do motor 0.8.1. O motor novo prefere uma luz mais lenta e estável; ligado, pode cintilar em lugares escuros. Não muda resolução, texturas nem sombras. Vale ao abrir o jogo.", group: "Luz" },
    Boost { key: "LARP_RR_SPECULAR_MOTION", on: "1", label: "Reflexo que acompanha o carro", about: "Diz à reconstrução de raios da NVIDIA para onde cada reflexo se moveu, em vez de só a que distância ele está. Tenta tirar o borrão dos reflexos na lataria e nos vidros com o carro andando. Regra trazida do projeto VODKA.", group: "Reflexos" },
    Boost { key: "LARP_RR_TOKSVIG", on: "0", label: "Reflexo liso como no 0.8.1", about: "O motor novo amacia um pouco o reflexo de superfícies lisas para cintilar menos. Ligado, tira esse amaciado, como era no motor 0.8.1. Pode cintilar ao andar. Vale ao abrir o jogo.", group: "Reflexos" },
    Boost { key: "LARP_STREAM_OUTPUT_MIPS", on: "1", label: "Texturas para a tela inteira", about: "Com o DLSS, o jogo escolhe as texturas pelo tamanho menor em que desenha, como se tudo estivesse mais longe. Ligado, escolhe pela resolução do monitor: ruas e prédios ficam nítidos até mais longe, com mais memória da placa.", group: "Nitidez das texturas" },
    Boost { key: "LARP_STREAM_SPEED_RULE", on: "off", label: "Nitidez total em alta velocidade", about: "O jogo segura as texturas quando o carro corre. O Shinka já alivia esse limite quando há espaço; ligado, o limite some sempre. Pode atrasar o que está perto se o carregamento não acompanhar.", group: "Nitidez das texturas" },
    Boost { key: "LARP_FAST_SIM", on: "jobs", label: "Mesmas contas, menos trabalho", about: "O processador reaproveita posições que não mudaram e divide melhor as tarefas. O mundo deveria sair igual, mas em 29/12 um carro apareceu afundado no asfalto numa partida com este grupo ligado, e o FPS não melhorou. Melhor deixar desligado. Vale ao abrir o jogo.", group: "Contas do mundo" },
    Boost { key: "LARP_FAST_SIM", on: "all", label: "Atualizar menos o que está longe", about: "Faz o de cima e também atualiza menos vezes por segundo pessoas, carros e objetos distantes, parados ou fora da tela. Pode dar movimento menos suave e objetos fora do lugar; o FPS não melhorou no teste. Melhor deixar desligado. Vale ao abrir o jogo.", group: "Contas do mundo" },
    Boost { key: "LARP_FAST_SIM", on: "trial", label: "Prova dentro da partida", about: "Troca sozinho, a cada 6 segundos e meio, entre desligado e os dois modos de cima, e anota o tempo de quadro de cada um. Serve só para medir; pode mostrar os mesmos defeitos dos dois modos.", group: "Contas do mundo" },
    Boost { key: "LARP_SENDPREP", on: "1", label: "Placa começa antes", about: "Entrega a primeira metade do trabalho à placa enquanto o processador prepara a segunda. Tenta diminuir o tempo parado da placa. O projeto original testou e recusou, por perda de desempenho ou conflitos.", group: "Ritmo do processador" },
    Boost { key: "LARP_CT_PRIO", on: "1", label: "Prioridade do próprio jogo", about: "O processador atende as tarefas na ordem que o jogo pede: primeiro a simulação, depois a imagem. O projeto marca como experimental.", group: "Ritmo do processador" },
    Boost { key: "LARP_OPT_FENCE_WAIT", on: "1", label: "Espera mais leve", about: "Enquanto o jogo espera a placa, o núcleo fica livre para outra tarefa em vez de girar à toa. O projeto original testou e recusou, por perda de desempenho ou conflitos.", group: "Ritmo do processador" },
    Boost { key: "LARP_COPY_MEMO", on: "1", label: "Lembrar buscas repetidas", about: "Guarda buscas que se repetem dentro do mesmo desenho, para o processador não refazer.", group: "Ritmo do processador" },
];

fn name<'a>(cfg: &'a LmbConfig, b: &Boost) -> Option<&'a String> {
    cfg.overrides.keys().find(|k| k.trim().eq_ignore_ascii_case(b.key))
}

pub fn is_on(cfg: &LmbConfig, b: &Boost) -> bool {
    name(cfg, b).and_then(|k| cfg.overrides.get(k)).is_some_and(|v| v.trim() == b.on)
}

pub fn flip(cfg: &mut LmbConfig, b: &Boost) {
    let on = is_on(cfg, b);
    if let Some(old) = name(cfg, b).cloned() {
        cfg.overrides.remove(&old);
    }
    if !on {
        cfg.overrides.insert(b.key.into(), b.on.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_of_one_key_replace_each_other() {
        let of = |on| BOOSTS.iter().find(|b| b.key == "LARP_FAST_SIM" && b.on == on).unwrap();
        let mut cfg = LmbConfig::default();
        flip(&mut cfg, of("jobs"));
        flip(&mut cfg, of("trial"));
        assert!(is_on(&cfg, of("trial")) && !is_on(&cfg, of("jobs")) && cfg.overrides.len() == 1);
    }

    #[test]
    fn a_switch_is_documented_and_turns_on_and_off() {
        let docs = include_str!("../../../../../docs/environment-variables.md");
        for b in BOOSTS {
            assert!(docs.contains(&format!("| `{}` |", b.key)), "{}", b.key);
            let mut cfg = LmbConfig::default();
            flip(&mut cfg, b);
            assert!(is_on(&cfg, b));
            flip(&mut cfg, b);
            assert!(!is_on(&cfg, b) && cfg.overrides.is_empty());
        }
    }
}
