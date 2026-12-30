//! Everything that is not presentation: settings model, services and safety rules.
/// The version people see. Cargo's has a third number.
pub const VERSION: &str = "1.4.1";

pub mod chipset;
pub mod boost;
pub mod catalog;
pub mod components;
pub mod cover;
pub mod dossier;
pub mod features;
pub mod fetch;
#[cfg(test)]
pub mod fixture;
pub mod guard;
pub mod health;
pub mod install;
pub mod launch;
pub mod machine;
pub mod memory;
pub mod native;
pub mod optimizer;
pub mod own;
pub mod pe;
pub mod perf;
pub mod play;
pub mod ports;
pub mod prefs;
pub mod preflight;
pub mod presets;
pub mod settings;
pub mod shaders;
pub mod tech;
pub mod text_pt;
pub mod tools;
pub mod update;
