//! Ray tracing choices that are not settings of the game: the engines read them when they start.
//! They live in `[overrides]` of lmb.toml, so the usual copy and undo cover them.
use larp_settings::lmb_config::LmbConfig;

pub struct Ray {
    pub key: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    /// What is written and what the person reads. The first is what each engine does by itself, and is never written.
    pub options: &'static [(&'static str, &'static str)],
    /// The classic engine does nothing with it.
    pub native_only: bool,
}

pub const OCCLUSION: &str = "LARP_STANDALONE_RTAO";

pub static RAYS: &[Ray] = &[
    Ray { key: "LARP_DLSS_RR_PRESET", label: "Modelo do Ray Reconstruction", about: "Qual IA da NVIDIA limpa o ray tracing. O D é o usado nos testes do Shinka. Só vale com Ray Reconstruction ligado.", options: &[("d", "D"), ("e", "E"), ("f", "F")], native_only: false },
    Ray { key: OCCLUSION, label: "Cantos escuros com ray tracing", about: "Calcula por raios a sombra leve de cantos e frestas. Em teste. Com Path tracing ligado, não muda nada.", options: &[("0", "Desligado"), ("1", "Ligado")], native_only: true },
    Ray { key: "LARP_STEADY_INDIRECT_LIGHT", label: "Luz indireta estável", about: "Evita que a luz rebatida apareça e suma em manchas. Custa alguns quadros por segundo.", options: &[("1", "Ligado"), ("0", "Desligado")], native_only: true },
];

fn name<'a>(cfg: &'a LmbConfig, ray: &Ray) -> Option<&'a String> {
    cfg.overrides.keys().find(|k| k.trim().eq_ignore_ascii_case(ray.key))
}

/// What is in use. Anything else written by hand shows as the engine's own.
pub fn value(cfg: &LmbConfig, ray: &Ray) -> &'static str {
    let said = name(cfg, ray).and_then(|k| cfg.overrides.get(k)).map(|v| match v.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" => "1".to_owned(),
        "off" | "false" | "no" => "0".to_owned(),
        other => other.to_owned(),
    });
    ray.options.iter().map(|o| o.0).find(|o| said.as_deref() == Some(*o)).unwrap_or(ray.options[0].0)
}

pub fn set(cfg: &mut LmbConfig, ray: &Ray, value: &str) {
    if let Some(old) = name(cfg, ray).cloned() {
        cfg.overrides.remove(&old);
    }
    if value != ray.options[0].0 && ray.options.iter().any(|o| o.0 == value) {
        cfg.overrides.insert(ray.key.into(), value.into());
    }
}

/// Whether the switch of this key is on.
pub fn is_on(cfg: &LmbConfig, key: &str) -> bool {
    RAYS.iter().find(|r| r.key == key).is_some_and(|r| value(cfg, r) == "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_kept_and_the_engines_own_leaves_nothing() {
        let docs = include_str!("../../../../../docs/environment-variables.md");
        for ray in RAYS {
            assert!(docs.contains(&format!("| `{}` |", ray.key)), "{}", ray.key);
            let mut cfg = LmbConfig::default();
            for (raw, _) in ray.options.iter().rev() {
                set(&mut cfg, ray, raw);
                assert_eq!(value(&cfg, ray), *raw);
            }
            assert!(cfg.overrides.is_empty());
            set(&mut cfg, ray, "outro");
            assert!(cfg.overrides.is_empty(), "a choice that is not offered");
            cfg.overrides.insert(ray.key.to_lowercase(), format!(" {} ", ray.options[1].0.to_uppercase()));
            assert_eq!(value(&cfg, ray), ray.options[1].0);
        }
        let mut cfg = LmbConfig::default();
        assert!(is_on(&cfg, "LARP_STEADY_INDIRECT_LIGHT") && !is_on(&cfg, OCCLUSION));
        cfg.overrides.insert("larp_steady_indirect_light".into(), "off".into());
        assert!(!is_on(&cfg, "LARP_STEADY_INDIRECT_LIGHT"));
    }
}
