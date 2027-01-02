//! How full the streets are. Only the native engine can change it, and it reads the two values when it starts.
//! They live in `[overrides]` of lmb.toml, so the usual copy and undo cover them.
use larp_settings::lmb_config::LmbConfig;

pub struct Crowd {
    /// The name in lmb.toml.
    pub key: &'static str,
    /// The name in the settings of the native engine.
    pub native: &'static str,
    pub label: &'static str,
    pub about: &'static str,
}

pub static CROWDS: &[Crowd] = &[
    Crowd { key: "LARP_CROWD_DENSITY", native: "crowd_density", label: "Pedestres", about: "Quantas pessoas aparecem nas ruas. Menos pessoas dão menos trabalho ao processador." },
    Crowd { key: "LARP_TRAFFIC_DENSITY", native: "traffic_density", label: "Carros", about: "Quantos carros andam e ficam estacionados. Menos carros dão menos trabalho ao processador." },
];

/// The amount the game itself wants. Choosing it leaves nothing written.
pub const NORMAL: &str = "100%";
/// All of them are among the native engine's own choices. None empties the streets.
pub const AMOUNTS: [&str; 4] = ["25%", "50%", "75%", NORMAL];

fn name<'a>(cfg: &'a LmbConfig, crowd: &Crowd) -> Option<&'a String> {
    cfg.overrides.keys().find(|k| k.trim().eq_ignore_ascii_case(crowd.key))
}

/// What was asked for. Anything else written by hand counts as the normal amount.
pub fn amount(cfg: &LmbConfig, crowd: &Crowd) -> &'static str {
    let said = name(cfg, crowd).and_then(|k| cfg.overrides.get(k)).map(|v| v.trim());
    AMOUNTS.into_iter().find(|a| said == Some(*a)).unwrap_or(NORMAL)
}

pub fn set(cfg: &mut LmbConfig, crowd: &Crowd, amount: &str) {
    if let Some(old) = name(cfg, crowd).cloned() {
        cfg.overrides.remove(&old);
    }
    if amount != NORMAL && AMOUNTS.contains(&amount) {
        cfg.overrides.insert(crowd.key.into(), amount.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_is_kept_and_the_normal_one_leaves_nothing() {
        let docs = include_str!("../../../../../docs/environment-variables.md");
        for crowd in CROWDS {
            assert!(docs.contains(&format!("| `{}` |", crowd.key)), "{}", crowd.key);
            let mut cfg = LmbConfig::default();
            assert_eq!(amount(&cfg, crowd), NORMAL);
            for asked in AMOUNTS {
                set(&mut cfg, crowd, asked);
                assert_eq!(amount(&cfg, crowd), asked);
            }
            assert!(cfg.overrides.is_empty());
            set(&mut cfg, crowd, "0%");
            assert!(cfg.overrides.is_empty(), "an amount that is not offered");
            cfg.overrides.insert(crowd.key.to_lowercase(), "50%".into());
            assert_eq!(amount(&cfg, crowd), "50%");
            set(&mut cfg, crowd, "25%");
            assert_eq!((amount(&cfg, crowd), cfg.overrides.len()), ("25%", 1));
        }
    }
}
