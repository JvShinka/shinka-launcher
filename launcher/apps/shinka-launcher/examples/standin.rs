//! Takes the game's place in tests: records how it was started, waits for a signal and leaves with 7.
use std::{collections::BTreeMap, fs, thread::sleep, time::Duration};

fn main() {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap();
    let vars: BTreeMap<String, String> = std::env::vars()
        .filter(|(k, _)| {
            ["LARP_", "VISE_", "MIMALLOC_"]
                .iter()
                .any(|p| k.starts_with(p))
        })
        .collect();
    let seen = serde_json::json!({
        "exe": exe,
        "folder": std::env::current_dir().unwrap(),
        "args": std::env::args().skip(1).collect::<Vec<_>>(),
        "vars": vars,
    });
    fs::write(dir.join("standin.tmp"), seen.to_string()).unwrap();
    fs::rename(dir.join("standin.tmp"), dir.join("standin.json")).unwrap();
    for _ in 0..600 {
        if dir.join("continuar").exists() {
            break;
        }
        sleep(Duration::from_millis(50));
    }
    std::process::exit(7);
}
