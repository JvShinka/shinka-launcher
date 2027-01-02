//! Everything that is not presentation: settings model, services and safety rules.
/// The version people see. Written only in Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod chipset;
pub mod boost;
pub mod catalog;
pub mod components;
pub mod content;
pub mod cover;
pub mod crowd;
pub mod rays;
pub mod dossier;
pub mod drivers;
pub mod features;
pub mod fetch;
#[cfg(test)]
pub mod fixture;
pub mod games;
pub mod guard;
pub mod health;
pub mod install;
pub mod launch;
pub mod launching;
pub mod machine;
pub mod memory;
pub mod native;
pub mod native_mods;
pub mod nvidia;
pub mod optimizer;
pub mod own;
pub mod pe;
pub mod perf;
pub mod play;
pub mod ports;
pub mod prefs;
pub mod power;
pub mod preflight;
pub mod presets;
pub mod queue;
pub mod reuse;
pub mod settings;
pub mod setup;
pub mod svpi;
pub mod shaders;
pub mod speed;
pub mod tech;
pub mod text_pt;
pub mod update;
#[cfg(test)]
mod version_tests;
#[cfg(test)]
mod words_tests;
