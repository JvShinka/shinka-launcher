//! The words of docs/GLOSSARIO.md. These fail when a name from inside the project reaches the screen.
use super::{
    catalog::{ROWS, Section},
    text_pt,
};

const INSIDE: [&str; 11] = ["HUD", "Overlay", "overlay", "Runtime", "runtime", "Native Setup", "lmb.toml", "High-End", "znver5", "Unlocker", "bin/"];

#[test]
fn no_setting_shows_a_name_from_inside_the_project() {
    let mut seen = 0;
    for row in ROWS.iter().filter(|r| !r.inert()) {
        let mut texts = vec![row.label.to_owned(), row.about.to_owned(), row.group.to_owned(), row.section.title().to_owned()];
        for raw in row.choices() {
            let shown = row.show(&raw);
            // An option without a name of its own would show the key of the file.
            assert!(!shown.contains('_'), "{}: {shown}", row.key());
            texts.push(shown);
            texts.extend(text_pt::choice(row.key(), &raw).map(str::to_owned));
        }
        for text in texts {
            seen += 1;
            assert!(!INSIDE.iter().any(|w| text.contains(w)), "{}: {text}", row.key());
            assert!(!text.contains("  ") && text.trim() == text && !text.is_empty(), "{}: {text:?}", row.key());
        }
    }
    assert!(seen > 500 && !Section::Overlay.title().is_empty());
}

#[test]
fn no_page_shows_a_name_from_inside_the_project() {
    let pages = [
        ("app.rs", include_str!("../app.rs")),
        ("first.rs", include_str!("../first.rs")),
        ("lab.rs", include_str!("../lab.rs")),
        ("ui/first.rs", include_str!("../ui/first.rs")),
        ("ui/home.rs", include_str!("../ui/home.rs")),
        ("ui/lab.rs", include_str!("../ui/lab.rs")),
        ("ui/setup.rs", include_str!("../ui/setup.rs")),
        ("ui/pages.rs", include_str!("../ui/pages.rs")),
        ("ui/style.rs", include_str!("../ui/style.rs")),
    ];
    for (file, code) in pages {
        for (n, line) in code.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
            for word in ["Native Setup", "High-End", "HUD", "Runtime\"", "Nome original", "MFG Unlocker", "znver5", "moonshot"] {
                assert!(!line.contains(word), "{file}:{}: {word}", n + 1);
            }
        }
    }
}
