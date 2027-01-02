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

/// The switches shown with the rest of ray tracing.
pub const RAYS: &str = "Ajuste fino do ray tracing";

pub static BOOSTS: &[Boost] = &[
    Boost { key: "LARP_GI_RESPONSE", on: "fast", label: "Luz que reage mais rápido", about: "A luz que rebate nas paredes muda mais depressa. Pode cintilar em lugares escuros.", group: RAYS },
    Boost { key: "LARP_RR_SPECULAR_MOTION", on: "1", label: "Menos borrão nos reflexos", about: "Tenta deixar os reflexos da lataria e dos vidros nítidos com o carro andando.", group: RAYS },
    Boost { key: "LARP_RR_TOKSVIG", on: "0", label: "Reflexos mais nítidos", about: "Tira o amaciado das superfícies lisas. Pode cintilar ao andar.", group: RAYS },
    Boost { key: "LARP_STREAM_OUTPUT_MIPS", on: "1", label: "Texturas na resolução da tela", about: "Com DLSS, escolhe as texturas pelo tamanho do monitor. Ruas e prédios ficam nítidos mais longe e usam mais memória da placa.", group: "Texturas" },
    Boost { key: "LARP_STREAM_SPEED_RULE", on: "off", label: "Nitidez em alta velocidade", about: "Não reduz as texturas quando o carro corre. O que está perto pode demorar a aparecer.", group: "Texturas" },
    Boost { key: "LARP_CT_PRIO", on: "1", label: "Tarefas na ordem do jogo", about: "O processador cuida primeiro da simulação e depois da imagem.", group: "Processador: ritmo" },
    Boost { key: "LARP_COPY_MEMO", on: "1", label: "Não repetir buscas", about: "Guarda resultados que se repetem no mesmo desenho.", group: "Processador: ritmo" },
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
        let of = |on| Boost { key: "LARP_FAST_SIM", on, label: "", about: "", group: "" };
        let mut cfg = LmbConfig::default();
        flip(&mut cfg, &of("jobs"));
        flip(&mut cfg, &of("trial"));
        assert!(is_on(&cfg, &of("trial")) && !is_on(&cfg, &of("jobs")) && cfg.overrides.len() == 1);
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
