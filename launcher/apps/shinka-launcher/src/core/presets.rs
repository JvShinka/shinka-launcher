//! Shinka's own graphics presets, from the best image to the most frames. Each one starts from a preset
//! of the project and changes what is listed here. None of them was measured in the game.
use super::catalog::{Control, ROWS, index};
use larp_launcher::preset_library::settings_fingerprint;
use larp_settings::lmb_config::LmbConfig;
use larp_settings_core::{
    presets::{BUILTIN_PRESETS, apply_preset},
    toml::{LmbDoc, LmbValue, parse_tolerant_bool},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Preset {
    HighEnd,
    Ps5Pro,
    Original,
    SeriesX,
    SeriesS,
    Performance,
    Basic,
}

type Values = &'static [(&'static str, &'static str)];

/// What every preset shares. The version of LarpMoreBetter that did not flicker here (0.8.1) ran without
/// either: the parallel queue races with the picture, and the shading of whole blocks blurs it.
/// Ray Reconstruction cleans the light in every one of them: without it the lighter ones shimmer. Cards that cannot run it are left without.
const ALL: Values = &[("async_compute_enabled", "off"), ("vrs_enabled", "off"), ("ray_reconstruction", "on")];
/// Experiments that change the picture. The preset that repeats the 0.8.1 runs without them.
const IMAGE_TRIALS: [&str; 4] = ["LARP_GI_RESPONSE", "LARP_RR_TOKSVIG", "LARP_RR_SPECULAR_MOTION", "LARP_STREAM_OUTPUT_MIPS"];

/// Everything at the top. What is lower has a known defect at Ultra: trees and sand flicker, and the
/// engine refuses trees, distant stand-ins and light through leaves above the game's own value.
/// For see-through shadows "high" is the full resolution and "ultra" is half of it. Ray traced sun
/// shadows stay at the project's "low": above it hair turns white, and one match had a player without a shadow.
const HIGH_END: Values = &[
    ("upscaler_mode", "native"),
    ("rr_mode", "native"),
    ("rt_ultra", "rr"),
    ("rt_gi_ultra", "on"),
    ("global_illumination_quality", "ultra"),
    ("ambient_lighting_quality", "ultra"),
    ("world_height_shadow_quality", "3"),
    ("water_quality", "ultra"),
    ("water_reflection_res_x", "2048"),
    ("water_reflection_res_y", "1024"),
    ("water_reflection_ssr", "on"),
    ("volumetrics_raymarch_quality", "ultra"),
    ("particle_lighting_quality", "ultra"),
    ("lens_flares_screen_res_div_exponent", "0"),
    ("grass_lod", "2"),
    ("view_distance", "1.5"),
    // The project's 4 hides more small objects, not fewer.
    ("small_cull_threshold", "default"),
];
const PS5_PRO: Values = &[
    ("upscaler_mode", "ultra-quality"),
    ("rr_mode", "quality"),
    ("rt_ultra", "rr"),
    ("sharpening", "0.2"),
    ("local_shadow_quality", "high"),
    ("timecycle_quality", "high"),
    // Texture distances stay as the game sets them: twice as far keeps textures coming and going.
];
/// The project's own values are the ones the 0.8.1 was played with. Only the scale differs.
const ORIGINAL: Values = &[("upscaler_mode", "ultra-quality")];
const SERIES_X: Values = &[("sharpening", "0.2")];
/// The balanced scale was blurred and shimmered at 1080p, where the card waits for the processor anyway: on a RTX 5070 the quality scale costs
/// no frames there. Ray Reconstruction takes about a tenth of them and the light shimmers a quarter less.
const SERIES_S: Values = &[("upscaler_mode", "quality"), ("sharpening", "0.2"), ("latency_mode", "reflex_boost")];
/// Smaller textures fit in 8 GB. The project's fixed budget left the game without pause or saves here.
/// Ray traced light stays as the game sets it: lowering it left buildings black in one match.
const PERFORMANCE: Values = &[
    ("upscaler_mode", "perf"),
    ("latency_mode", "reflex_boost"),
    ("sharpening", "0.3"),
    ("stream_budget", "0"),
    ("vram_limit", "off"),
    ("low_memory", "auto"),
    ("texture_detail", "1 level down"),
    ("directional_shadow_quality", "medium"),
    ("local_shadow_quality", "medium"),
    ("soft_shadows", "medium"),
    ("reflection_quality", "medium"),
    ("volumetrics_quality", "medium"),
    ("water_quality", "medium"),
    ("shadow_grass_shadows", "low"),
    ("particle_quality", "medium"),
    ("hair_simulation_quality", "medium"),
    ("vehicle_hd_count", "1"),
];
const BASIC: Values = &[
    ("upscaler_mode", "perf"),
    ("latency_mode", "reflex_boost"),
    ("sharpening", "0.3"),
    ("texture_detail", "1 level down"),
    ("view_distance", "0.75"),
    ("grass_lod", "0.5"),
    ("heatwave", "off"),
    ("directional_shadow_quality", "low"),
    ("local_shadow_quality", "low"),
    ("soft_shadows", "low"),
    ("reflection_quality", "low"),
    ("mirror_quality", "low"),
    ("volumetrics_quality", "low"),
    ("volumetrics_lighting_quality", "low"),
    ("volumetrics_raymarch_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_quality", "low"),
    ("water_lighting_quality", "low"),
    ("water_simulation_quality", "low"),
    ("water_surface_wave_sim_quality", "low"),
    ("water_tessellation_quality", "low"),
    ("water_reflection_res_x", "512"),
    ("water_reflection_res_y", "256"),
    ("lighting_quality", "low"),
    ("particle_quality", "low"),
    ("particle_lighting_quality", "low"),
    ("subsurface_scatter_quality", "low"),
    ("tessellation", "low"),
    ("pom_quality", "low"),
    ("decal_quality", "low"),
    ("deepsurface_quality", "low"),
    ("fur_display_quality", "low"),
    ("hair_simulation_quality", "low"),
    ("hair_gpu_memory_budget", "low"),
    ("vehicle_hd_count", "1"),
    ("ssro_sample_count", "1"),
    ("directional_screen_space_shadow_quality", "1"),
    ("shadow_alpha_shadow_quality", "low"),
    ("shadow_alpha_tinted_shadows", "off"),
    ("shadow_grass_shadows", "low"),
    ("shadow_long_shadows", "off"),
    ("shadow_particle_shadows", "off"),
];

impl Preset {
    /// Best image first.
    pub const ALL: [Self; 7] = [Self::HighEnd, Self::Ps5Pro, Self::Original, Self::SeriesX, Self::SeriesS, Self::Performance, Self::Basic];
    /// The ones chosen by how strong the PC is, from the heaviest.
    pub const BY_POWER: [Self; 6] = [Self::HighEnd, Self::Ps5Pro, Self::SeriesX, Self::SeriesS, Self::Performance, Self::Basic];

    /// The name in `meta.profile`. They are the ones the runtime knows.
    pub fn id(self) -> &'static str {
        match self {
            Self::HighEnd => "high_end_pc",
            Self::Ps5Pro => "ps5_pro",
            Self::Original => "original_081",
            Self::SeriesX => "series_x",
            Self::SeriesS => "series_s",
            Self::Performance => "low_spec_8gb",
            Self::Basic => "low-end",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id().eq_ignore_ascii_case(id))
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::HighEnd => "PC de ponta",
            Self::Ps5Pro => "PS5 Pro",
            Self::Original => "Imagem estável",
            Self::SeriesX => "Series X",
            Self::SeriesS => "Series S",
            Self::Performance => "Desempenho",
            Self::Basic => "PC básico",
        }
    }
    /// One line for the list.
    pub fn about(self) -> &'static str {
        match self {
            Self::HighEnd => "Tudo no ultra, em resolução nativa. O mais bonito e o mais pesado.",
            Self::Ps5Pro => "Qualidade alta em tudo, com reflexos limpos. Upscaling em Ultra qualidade.",
            Self::Original => "Sem opções experimentais. Para quem vê a imagem piscar.",
            Self::SeriesX => "Meio-termo entre imagem e quadros. Upscaling em Qualidade.",
            Self::SeriesS => "Mais leve que o Series X e com a imagem limpa. Upscaling em Qualidade.",
            Self::Performance => "Para placas de 8 GB ou para ganhar quadros. Upscaling em Desempenho.",
            Self::Basic => "Tudo no mínimo, para ter bastante FPS.",
        }
    }
    fn base(self) -> &'static str {
        match self {
            Self::Basic => "series_s",
            Self::Original => "ps5_pro",
            other => other.id(),
        }
    }
    fn values(self) -> Values {
        match self {
            Self::HighEnd => HIGH_END,
            Self::Ps5Pro => PS5_PRO,
            Self::Original => ORIGINAL,
            Self::SeriesX => SERIES_X,
            Self::SeriesS => SERIES_S,
            Self::Performance => PERFORMANCE,
            Self::Basic => BASIC,
        }
    }

    /// The document with this preset in it. Personal choices, like controls and screen, stay.
    pub fn target(self, doc: &LmbDoc) -> LmbDoc {
        let base = BUILTIN_PRESETS.iter().find(|p| p.name == self.base()).expect("built-in preset");
        let mut out = doc.clone();
        apply_preset(&mut out, base);
        for (key, raw) in ALL.iter().chain(self.values()) {
            let row = &ROWS[index(key).expect("known setting")];
            let (section, key) = row.location();
            let switch = row.control == Control::Toggle || row.choices() == ["default", "off", "on"];
            if *raw == "default" {
                out.remove(section, key);
            } else if switch {
                out.set(section, key, LmbValue::Bool(parse_tolerant_bool(raw).unwrap_or_default()));
            } else {
                out.set(section, key, *raw);
            }
        }
        out
    }

    /// Whether the document is this preset and, for the 0.8.1 one, runs no experiment on the picture.
    pub fn matches(self, doc: &LmbDoc) -> bool {
        self.fits(doc) && (self != Self::Original || IMAGE_TRIALS.iter().all(|k| doc.get("overrides", k).is_none()))
    }
    /// Whether every setting of the image has the value of this preset.
    pub fn fits(self, doc: &LmbDoc) -> bool {
        let target = self.target(doc);
        ROWS.iter().filter(|r| r.quality() && !r.inert()).all(|r| r.value(doc) == r.value(&target))
    }

    pub fn apply(self, cfg: &mut LmbConfig) {
        cfg.edit_document(|doc| *doc = self.target(doc));
        self.sign(cfg);
    }

    /// Writes the name of the preset, the way the shared launcher does.
    pub fn sign(self, cfg: &mut LmbConfig) {
        cfg.edit_document(|doc| {
            if self == Self::Original {
                IMAGE_TRIALS.iter().for_each(|k| drop(doc.remove("overrides", k)));
                doc.remove_empty_section("overrides");
            }
            doc.set("meta", "profile", self.id());
            doc.set("meta", "launcher_preset", self.id());
            let mark = settings_fingerprint(doc);
            doc.set("meta", "launcher_preset_settings", mark.as_str());
        });
    }
}

pub const CUSTOM: &str = "custom";

/// The name for a value of `meta.profile`, also for the ones Shinka no longer offers.
pub fn label(id: &str) -> &'static str {
    Preset::from_id(id).map_or("Personalizado", Preset::title)
}

/// The preset a document really has. A name whose settings were changed does not count.
pub fn active(doc: &LmbDoc) -> &'static str {
    doc.get("meta", "profile")
        .and_then(LmbValue::as_str)
        .and_then(Preset::from_id)
        .filter(|p| p.matches(doc))
        .map_or(CUSTOM, Preset::id)
}

/// Brings back from `personal` everything the presets own, and its name. The rest of `doc` stays.
pub fn bring_back(doc: &mut LmbDoc, personal: &LmbDoc) {
    let mut sections: Vec<&str> = ROWS.iter().map(|r| r.location().0).chain(["meta", "raw_block", "overrides"]).collect();
    sections.sort_unstable();
    sections.dedup();
    let mut keys: Vec<(&str, String)> = ["profile", "launcher_preset", "launcher_preset_settings"].map(|k| ("meta", k.to_owned())).into();
    for preset in Preset::ALL {
        let target = preset.target(personal);
        for section in &sections {
            let both = personal.section(section).chain(target.section(section));
            keys.extend(both.filter(|(k, _)| personal.get(section, k) != target.get(section, k)).map(|(k, _)| (*section, k.to_owned())));
        }
    }
    keys.extend(IMAGE_TRIALS.map(|k| ("overrides", k.to_owned())));
    for (section, key) in keys {
        match personal.get(section, &key) {
            Some(value) => doc.set(section, &key, value.clone()),
            None => drop(doc.remove(section, &key)),
        }
    }
    // A preset may have opened a section that the personal file never had.
    for section in sections {
        if personal.section(section).next().is_none() {
            doc.remove_empty_section(section);
        }
    }
}

pub fn unsign(cfg: &mut LmbConfig) {
    cfg.edit_document(|doc| {
        doc.set("meta", "profile", CUSTOM);
        doc.remove("meta", "launcher_preset");
        doc.remove("meta", "launcher_preset_settings");
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_launcher::preset_library::{PresetStamp, preset_stamp};

    fn applied(p: Preset) -> LmbDoc {
        let mut cfg = LmbConfig::parse("[controls]\nsensitivity = 0.75\n[display]\nresolution = \"2560x1440\"\n[overrides]\nLARP_COPY_MEMO = \"1\"\n").unwrap();
        p.apply(&mut cfg);
        // As it comes back from the disk.
        LmbDoc::parse(&cfg.document().to_toml())
    }
    fn get(doc: &LmbDoc, key: &str) -> String {
        ROWS[index(key).unwrap()].value(doc)
    }

    #[test]
    fn the_list_goes_from_the_best_image_to_the_most_frames() {
        let row = &ROWS[index("profile").unwrap()];
        let shown: Vec<String> = row.choices().iter().map(|c| row.show(c)).collect();
        assert_eq!(shown, ["PC de ponta", "PS5 Pro", "Imagem estável", "Series X", "Series S", "Desempenho", "PC básico"]);
        // DLSS draws less and less of the picture.
        let scale = index("upscaler_mode").map(|i| ROWS[i].choices()).unwrap();
        let place = |p| scale.iter().position(|m| *m == get(&applied(p), "upscaler_mode")).unwrap();
        assert!(Preset::ALL.windows(2).all(|w| place(w[0]) <= place(w[1])));
    }

    #[test]
    fn every_value_is_known_kept_and_recognized() {
        for p in Preset::ALL {
            let doc = applied(p);
            for (key, raw) in ALL.iter().chain(p.values()) {
                assert!(ROWS[index(key).unwrap()].accepts(raw), "{key} = {raw}");
                let (now, wanted) = (get(&doc, key), *raw);
                assert!(now == wanted || now.parse::<f64>().is_ok_and(|n| wanted.parse() == Ok(n)), "{p:?}: {key} = {now}");
            }
            assert_eq!(active(&doc), p.id());
            assert_eq!(preset_stamp(&doc), PresetStamp::Current);
            assert_eq!((get(&doc, "resolution").as_str(), get(&doc, "dlss_nr").as_str()), ("2560x1440", "off"));
            assert_eq!((get(&doc, "stream_budget").as_str(), get(&doc, "async_compute_enabled").as_str()), ("0", "off"));
            assert_eq!(get(&doc, "vrs_enabled"), "off");
            assert_eq!(doc.get("overrides", "LARP_COPY_MEMO").and_then(LmbValue::as_str), Some("1"));
        }
    }

    #[test]
    fn the_top_preset_is_at_the_maximum_except_where_that_breaks_the_image() {
        let doc = applied(Preset::HighEnd);
        let lower: Vec<&str> = ROWS
            .iter()
            .filter(|r| r.quality() && !r.inert() && r.choices().iter().any(|c| c == "ultra"))
            .filter(|r| !r.value(&doc).starts_with("ultra"))
            .map(|r| r.key())
            .collect();
        let mut known = ["deepsurface_quality", "shadow_alpha_shadow_quality", "tree_quality", "imposter_quality", "alpha_transmission", "rt_local_shadows", "rt_directional_shadows"];
        let mut lower = lower;
        lower.sort_unstable();
        known.sort_unstable();
        assert_eq!(lower, known);
        assert_eq!(get(&doc, "tree_tessellation"), "off");
    }

    #[test]
    fn the_081_preset_drops_the_experiments_and_they_come_back_with_the_personal_settings() {
        let mine = "[graphics]\nupscaler_mode = \"perf\"\n[overrides]\nLARP_COPY_MEMO = \"1\"\nLARP_GI_RESPONSE = \"fast\"\n";
        let mut cfg = LmbConfig::parse(mine).unwrap();
        let personal = cfg.document();
        Preset::Original.apply(&mut cfg);
        let mut doc = LmbDoc::parse(&cfg.document().to_toml());
        assert_eq!(active(&doc), "original_081");
        assert!(doc.get("overrides", "LARP_GI_RESPONSE").is_none() && doc.get("overrides", "LARP_COPY_MEMO").is_some());
        // The values read from the 0.8.1 installation that did not flicker.
        for (key, value) in [("upscaler_mode", "ultra-quality"), ("rr_mode", "default"), ("rt_ultra", "crisp"), ("rt_gi_ultra", "off"), ("local_shadow_quality", "medium"), ("timecycle_quality", "medium"), ("max_tex_upgrades_per_frame", "20"), ("tex_lod_scale_lod", "default"), ("rt_directional_shadows", "low"), ("bvh_quality", "ultra")] {
            assert_eq!(get(&doc, key), value, "{key}");
        }
        doc.set("overrides", "LARP_GI_RESPONSE", "fast");
        assert_eq!(active(&doc), CUSTOM);
        bring_back(&mut doc, &personal);
        assert_eq!(doc, personal);
    }

    #[test]
    fn a_name_without_its_settings_is_a_custom_choice() {
        let mut doc = applied(Preset::Ps5Pro);
        doc.set("graphics", "water_quality", "low");
        assert_eq!(active(&doc), CUSTOM);
        for old in ["performance", "restore", "custom", "outra"] {
            doc.set("meta", "profile", old);
            assert_eq!((active(&doc), label(old)), (CUSTOM, "Personalizado"));
        }
    }
}
