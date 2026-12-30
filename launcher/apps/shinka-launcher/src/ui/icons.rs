//! Line icons on a 24 unit grid. `M` starts a stroke, `Z` closes it, `O` is a circle, `F` a dot.
use super::canvas::Canvas;
use larp_ui::{primitives::Rect, theme::Rgba};

pub const CUBE: &str = "M 12 3 20 7.5 20 16.5 12 21 4 16.5 4 7.5 Z M 4 7.5 12 12 20 7.5 M 12 12 12 21";
pub const TIMER: &str = "O 12 13.5 7 M 12 13.5 12 9.5 M 9.5 3.5 14.5 3.5 M 12 3.5 12 6.5";
pub const HOME: &str = "M 4 11 12 4 20 11 M 6 9.5 6 20 18 20 18 9.5 M 10 20 10 14 14 14 14 20";
pub const WRENCH: &str = "M 20 7.5 16.5 11 13 7.5 16.5 4 13.5 4 10.5 7 10.5 10 4 16.5 4 18.5 5.5 20 7.5 20 14 13.5 17 13.5 20 10.5 Z";
pub const IMAGE: &str = "M 4 5 20 5 20 19 4 19 Z M 4 16 9 11 13 15 16 12 20 16 O 15.5 9 1.5";
pub const SCREEN: &str = "M 3 5 21 5 21 16 3 16 Z M 12 16 12 20 M 8 20 16 20";
pub const PAD: &str = "M 7 8 17 8 20 11 21 17 18.5 18 16 15 8 15 5.5 18 3 17 4 11 Z M 8.5 10 8.5 13 M 7 11.5 10 11.5 F 15.5 11.5 1.1";
pub const LAYERS: &str = "M 12 4 21 9 12 14 3 9 Z M 3 14 12 19 21 14";
pub const FLASK: &str = "M 9 4 15 4 M 10 4 10 10 5 19 6 20 18 20 19 19 14 10 14 4 M 7.5 15 16.5 15";
pub const START: &str = "O 12 12 9 M 10 8.5 16 12 10 15.5 Z";
pub const GEAR: &str = "O 12 12 3 O 12 12 6.6 M 12 2.5 12 5.4 M 12 18.6 12 21.5 M 2.5 12 5.4 12 M 18.6 12 21.5 12 M 5.3 5.3 7.3 7.3 M 16.7 16.7 18.7 18.7 M 18.7 5.3 16.7 7.3 M 7.3 16.7 5.3 18.7";
pub const CHIP: &str = "M 7 7 17 7 17 17 7 17 Z M 10 10 14 10 14 14 10 14 Z M 9 4 9 7 M 12 4 12 7 M 15 4 15 7 M 9 17 9 20 M 12 17 12 20 M 15 17 15 20 M 4 9 7 9 M 4 12 7 12 M 4 15 7 15 M 17 9 20 9 M 17 12 20 12 M 17 15 20 15";
pub const MODS: &str = "M 4 4 10 4 10 10 4 10 Z M 4 14 10 14 10 20 4 20 Z M 14 14 20 14 20 20 14 20 Z M 17 4 17 10 M 14 7 20 7";
pub const DISK: &str = "M 4 4 16 4 20 8 20 20 4 20 Z M 8 4 8 9 15 9 15 4 M 8 20 8 14 16 14 16 20";
pub const FOLDER: &str = "M 3 6 9 6 11 8 21 8 21 19 3 19 Z";
pub const REFRESH: &str = "M 19.5 10 18 7 15 5 11.5 4.6 8 5.7 5.5 8.2 M 19.8 5 19.5 10 14.8 9.6 M 4.5 14 6 17 9 19 12.5 19.4 16 18.3 18.5 15.8 M 4.2 19 4.5 14 9.2 14.4";
pub const INFO: &str = "O 12 12 9 M 12 11 12 16.5 F 12 7.8 1.2";
pub const WARN: &str = "M 12 4 21 20 3 20 Z M 12 10 12 14.5 F 12 17.2 1.1";
pub const SEARCH: &str = "O 10.5 10.5 6.5 M 15.3 15.3 20 20";
pub const ARROW: &str = "M 4 12 20 12 M 14 6 20 12 14 18";
pub const CHECK: &str = "O 12 12 9 M 8 12.3 11 15 16 9.5";
pub const GPU: &str = "M 3 4 3 20 M 3 6 21 6 21 16 3 16 M 6 16 6 19 14 19 14 16 O 14.5 11 3 F 14.5 11 1 M 7 9 7 13";
pub const RAM: &str = "M 3 7 21 7 21 15 3 15 Z M 7 10 7 12 M 10.3 10 10.3 12 M 13.6 10 13.6 12 M 17 10 17 12 M 5 15 5 18 M 9 15 9 18 M 13 15 13 18 M 17 15 17 18";
pub const SHIELD: &str = "M 12 3 20 6 20 12 17 18 12 21 7 18 4 12 4 6 Z M 8.5 12 11 14.5 15.5 9.5";
pub const SLIDERS: &str = "M 4 6 13 6 M 17 6 20 6 O 15 6 2 M 4 12 6 12 M 10 12 20 12 O 8 12 2 M 4 18 12 18 M 16 18 20 18 O 14 18 2";
pub const BRUSH: &str = "M 20 4 10.5 13.5 M 20 4 21 5 12 15 M 10.5 13.5 12 15 M 10.5 13.5 7 14 5.5 17.5 3 20 9 20 11.5 18 12 15";
pub const BOLT: &str = "M 13.5 3 5.5 13.5 11.5 13.5 10.5 21 18.5 10.5 12.5 10.5 Z";
pub const MINIMIZE: &str = "M 5 12 19 12";
pub const MAXIMIZE: &str = "M 6 6 18 6 18 18 6 18 Z";
pub const RESTORE: &str = "M 5 9 15 9 15 19 5 19 Z M 9 9 9 5 19 5 19 15 15 15";
pub const CLOSE: &str = "M 6 6 18 18 M 18 6 6 18";

/// Draws `path` in a `size` box at (`x`, `y`).
pub fn draw(c: &mut Canvas, path: &str, x: f32, y: f32, size: f32, color: Rgba) {
    let k = size / 24.0;
    stroke(c, path, [x, y], [k, k], (size * 0.07).clamp(1.2, 2.4), color);
}

pub fn stroke(c: &mut Canvas, path: &str, at: [f32; 2], k: [f32; 2], width: f32, color: Rgba) {
    let point = |p: [f32; 2]| [at[0] + p[0] * k[0], at[1] + p[1] * k[1]];
    let mut words = path.split_ascii_whitespace();
    let number = |w: Option<&str>| w.and_then(|w| w.parse::<f32>().ok()).unwrap_or(0.0);
    let (mut first, mut last) = ([0.0; 2], None);
    while let Some(word) = words.next() {
        match word {
            "M" => last = None,
            "Z" => {
                if let Some(p) = last.take() {
                    c.line(p, first, width, color);
                }
            }
            "O" | "F" => {
                let (x, y, r) = (number(words.next()), number(words.next()), number(words.next()));
                let (p, r) = (point([x, y]), r * k[0]);
                if word == "F" {
                    c.fill(Rect::new(p[0] - r, p[1] - r, r * 2.0, r * 2.0), color, r);
                } else {
                    let r = r + width * 0.5;
                    c.outline(Rect::new(p[0] - r, p[1] - r, r * 2.0, r * 2.0), color, width, r);
                }
                last = None;
            }
            x => {
                let p = point([number(Some(x)), number(words.next())]);
                match last {
                    Some(from) => c.line(from, p, width, color),
                    None => first = p,
                }
                last = Some(p);
            }
        }
    }
}

/// "SHINKA // LAUNCHER" in its own chamfered letters. Returns the width.
pub fn wordmark(c: &mut Canvas, x: f32, y: f32, cap: f32, color: Rgba, slash: Rgba) -> f32 {
    let k = [cap / 10.0 * 0.86, cap / 10.0];
    let mut at = x;
    for letter in "SHINKA // LAUNCHER".chars() {
        let (path, w) = match letter {
            'S' => ("M 10 0 2 0 0 2 0 3.5 1.5 5 8.5 5 10 6.5 10 8 8 10 0 10", 10.0),
            'H' => ("M 0 0 0 10 M 10 0 10 10 M 0 5 10 5", 10.0),
            'I' => ("M 0 0 0 10", 0.0),
            'N' => ("M 0 10 0 0 1.5 0 8.5 10 10 10 10 0", 10.0),
            'K' => ("M 0 0 0 10 M 9.5 0 4 5 0 5 M 4 5 9.5 10", 9.5),
            'A' => ("M 0 10 0 3 3 0 7 0 10 3 10 10 M 0 6.5 10 6.5", 10.0),
            'L' => ("M 0 0 0 8 2 10 9 10", 9.0),
            'U' => ("M 0 0 0 8 2 10 8 10 10 8 10 0", 10.0),
            'C' => ("M 10 0 2 0 0 2 0 8 2 10 10 10", 10.0),
            'E' => ("M 10 0 0 0 0 10 10 10 M 0 5 8.5 5", 10.0),
            'R' => ("M 0 10 0 0 8 0 10 2 10 4 8.5 5.5 0 5.5 M 6 5.5 10 10", 10.0),
            '/' => ("M 0 10 5 0", 3.0),
            _ => ("", 2.0),
        };
        stroke(c, path, [at, y], k, cap * 0.145, if letter == '/' { slash } else { color });
        at += (w + 4.2) * k[0];
    }
    at - x
}
