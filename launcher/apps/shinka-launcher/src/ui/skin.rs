//! What the user can change in Shinka's own appearance, and the colors that follow from it.
//! Every color is worked out from a hue with a fixed brightness, so any choice stays readable.
use larp_ui::theme::Rgba;
use serde::{Deserialize, Deserializer, Serialize};
use std::cell::Cell;

/// The color of buttons, lights and the mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accent {
    #[default]
    Emerald,
    Silver,
    /// Degrees on the color wheel.
    Hue(u16),
}

/// A list of choices with a name each, stored by the name of the variant.
macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $first:ident $first_title:literal $(, $item:ident $title:literal)* }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name { #[default] $first $(, $item)* }
        impl $name {
            #[allow(dead_code)] // Lists with a natural order spell it out on the page.
            pub const ALL: &[Self] = &[Self::$first $(, Self::$item)*];
            pub fn title(self) -> &'static str {
                match self { Self::$first => $first_title $(, Self::$item => $title)* }
            }
        }
    };
}

choices!(/// The color of the surfaces.
    Base { Petrol "Petróleo", Black "Preto", Graphite "Grafite", Night "Azul-noite", Violet "Violeta", Wine "Vinho", Forest "Floresta" });
choices!(/// What is drawn behind the panels.
    Pattern { Contour "Relevo", Dots "Pontos", Grid "Grade", Slashes "Riscos", Plain "Liso" });
choices!(/// Strength of the light in the background.
    Light { Normal "Normal", Soft "Suave", Strong "Forte" });
choices!(/// How round the corners are.
    Corners { Smooth "Suaves", Sharp "Retos", Round "Redondos" });
choices!(/// Size of the whole interface.
    Size { Normal "Normal", Small "Menor", Large "Maior", Huge "Bem maior" });
choices!(/// Speed of the animations. Turning them off is a preference of its own.
    Pace { Normal "Normais", Fast "Rápidas", Slow "Lentas" });
choices!(/// Brightness of the home picture.
    Dim { Normal "Normal", Bright "Clara", Dark "Escura" });

impl Light {
    pub fn factor(self) -> f32 {
        match self {
            Self::Soft => 0.5,
            Self::Normal => 1.0,
            Self::Strong => 1.6,
        }
    }
}
impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Self::Small => 1.0,
            Self::Normal => 1.15,
            Self::Large => 1.3,
            Self::Huge => 1.45,
        }
    }
}
impl Pace {
    pub fn factor(self) -> f32 {
        match self {
            Self::Fast => 1.7,
            Self::Normal => 1.0,
            Self::Slow => 0.5,
        }
    }
}
impl Dim {
    pub fn factor(self) -> f32 {
        match self {
            Self::Bright => 1.3,
            Self::Normal => 1.0,
            Self::Dark => 0.6,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    #[serde(deserialize_with = "or_default")]
    pub accent: Accent,
    #[serde(deserialize_with = "or_default")]
    pub base: Base,
    #[serde(deserialize_with = "or_default")]
    pub pattern: Pattern,
    #[serde(deserialize_with = "or_default")]
    pub light: Light,
    #[serde(deserialize_with = "or_default")]
    pub corners: Corners,
    #[serde(deserialize_with = "or_default")]
    pub size: Size,
    #[serde(deserialize_with = "or_default")]
    pub pace: Pace,
    #[serde(deserialize_with = "or_default")]
    pub dim: Dim,
}

/// The first theme of the list. Whoever already chose a look keeps it: it is saved in full.
impl Default for Look {
    fn default() -> Self {
        let (_, accent, base, pattern) = THEMES[0];
        Self {
            accent,
            base,
            pattern,
            light: Light::default(),
            corners: Corners::default(),
            size: Size::default(),
            pace: Pace::default(),
            dim: Dim::default(),
        }
    }
}

/// A value from another version must not throw away the rest of the preferences.
pub fn or_default<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

/// One change to the look, as the page asks for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Theme(usize),
    Accent(Accent),
    Base(Base),
    Pattern(Pattern),
    Light(Light),
    Corners(Corners),
    Size(Size),
    Pace(Pace),
    Dim(Dim),
}

/// Ready combinations, the one Shinka starts with first. They change colors and background, never sizes or animations.
pub const THEMES: &[(&str, Accent, Base, Pattern)] = &[
    ("Oceano", Accent::Hue(192), Base::Night, Pattern::Contour),
    ("Shinka", Accent::Emerald, Base::Petrol, Pattern::Contour),
    ("Vice", Accent::Hue(325), Base::Violet, Pattern::Slashes),
    ("Pôr do sol", Accent::Hue(22), Base::Wine, Pattern::Contour),
    ("Meia-noite", Accent::Hue(222), Base::Black, Pattern::Dots),
    ("Neon", Accent::Hue(278), Base::Black, Pattern::Grid),
    ("Selva", Accent::Hue(88), Base::Forest, Pattern::Contour),
    ("Carvão", Accent::Silver, Base::Graphite, Pattern::Plain),
];

pub const COLORS: &[(&str, Accent)] = &[
    ("Esmeralda", Accent::Emerald),
    ("Ciano", Accent::Hue(188)),
    ("Azul", Accent::Hue(216)),
    ("Violeta", Accent::Hue(262)),
    ("Magenta", Accent::Hue(305)),
    ("Rosa", Accent::Hue(335)),
    ("Vermelho", Accent::Hue(2)),
    ("Laranja", Accent::Hue(24)),
    ("Amarelo", Accent::Hue(50)),
    ("Limão", Accent::Hue(88)),
    ("Prata", Accent::Silver),
];

impl Look {
    pub fn with(mut self, style: Style) -> Self {
        match style {
            Style::Theme(i) => {
                if let Some(&(_, accent, base, pattern)) = THEMES.get(i) {
                    (self.accent, self.base, self.pattern) = (accent, base, pattern);
                }
            }
            Style::Accent(v) => self.accent = v,
            Style::Base(v) => self.base = v,
            Style::Pattern(v) => self.pattern = v,
            Style::Light(v) => self.light = v,
            Style::Corners(v) => self.corners = v,
            Style::Size(v) => self.size = v,
            Style::Pace(v) => self.pace = v,
            Style::Dim(v) => self.dim = v,
        }
        self
    }
    pub fn theme(self) -> Option<usize> {
        THEMES.iter().position(|t| (t.1, t.2, t.3) == (self.accent, self.base, self.pattern))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub ink: Rgba,
    pub panel: Rgba,
    pub raised: Rgba,
    pub hover: Rgba,
    pub line: Rgba,
    pub edge: Rgba,
    pub accent: Rgba,
    pub bright: Rgba,
    pub deep: Rgba,
    /// Factor over the designed corner radius.
    corner: f32,
}

const ORIGINAL: Palette = Palette {
    ink: Rgba::hex(0x081218),
    panel: Rgba::hex(0x111D25),
    raised: Rgba::hex(0x1A2933),
    hover: Rgba::hex(0x22363F),
    line: Rgba::hex(0x263841),
    edge: Rgba::hex(0x40585F),
    accent: Rgba::hex(0x35D58C),
    bright: Rgba::hex(0x86F2BD),
    deep: Rgba::hex(0x143A30),
    corner: 1.0,
};

thread_local! {
    static NOW: Cell<Palette> = const { Cell::new(ORIGINAL) };
}

/// Uses this look for everything this thread draws from now on.
pub fn wear(look: &Look) {
    NOW.set(palette(look));
}
pub fn now() -> Palette {
    NOW.get()
}

pub fn ink() -> Rgba {
    now().ink
}
pub fn panel() -> Rgba {
    now().panel
}
pub fn raised() -> Rgba {
    now().raised
}
pub fn hover() -> Rgba {
    now().hover
}
pub fn line() -> Rgba {
    now().line
}
pub fn edge() -> Rgba {
    now().edge
}
pub fn accent() -> Rgba {
    now().accent
}
pub fn bright() -> Rgba {
    now().bright
}
pub fn deep() -> Rgba {
    now().deep
}
pub fn r_small() -> f32 {
    7.0 * now().corner
}
pub fn r_card() -> f32 {
    10.0 * now().corner
}
pub fn r_panel() -> f32 {
    16.0 * now().corner
}

pub fn palette(look: &Look) -> Palette {
    let mut p = surfaces(look.base);
    (p.accent, p.bright, p.deep) = accents(look.accent);
    p.corner = match look.corners {
        Corners::Sharp => 0.25,
        Corners::Smooth => 1.0,
        Corners::Round => 1.5,
    };
    p
}

fn surfaces(base: Base) -> Palette {
    // Hue, saturation and brightness of each family. The steps between surfaces are the original's.
    let (h, s, k) = match base {
        Base::Petrol => return ORIGINAL,
        Base::Black => (210.0, 0.10, 0.62),
        Base::Graphite => (215.0, 0.05, 1.0),
        Base::Night => (224.0, 0.42, 1.0),
        Base::Violet => (268.0, 0.36, 1.0),
        Base::Wine => (345.0, 0.34, 0.95),
        Base::Forest => (140.0, 0.26, 0.95),
    };
    let at = |l: f32| hsl(h, s, l * k);
    Palette {
        ink: hsl(h, s, if base == Base::Black { 0.012 } else { 0.06 * k }),
        panel: at(0.105),
        raised: at(0.15),
        hover: at(0.19),
        line: at(0.20),
        edge: hsl(h, s * 0.6, 0.31),
        ..ORIGINAL
    }
}

/// The color itself, a lighter one for text and a dark one for surfaces.
pub fn accents(accent: Accent) -> (Rgba, Rgba, Rgba) {
    let (h, s) = match accent {
        Accent::Emerald => return (ORIGINAL.accent, ORIGINAL.bright, ORIGINAL.deep),
        Accent::Silver => (210.0, 0.10),
        Accent::Hue(h) => (f32::from(h % 360), 0.90),
    };
    // Yellow is bright and blue is dark at the same lightness: keep each hue near its own nature.
    let own = hsl(h, s, 0.58).relative_luminance().clamp(0.29, 0.56);
    (lit(h, s, own), lit(h, s, 0.70), lit(h, s * 0.6, 0.032))
}

/// The color of this hue with this relative luminance.
fn lit(h: f32, s: f32, luminance: f64) -> Rgba {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..14 {
        let mid = (low + high) * 0.5;
        if hsl(h, s, mid).relative_luminance() < luminance { low = mid } else { high = mid }
    }
    hsl(h, s, high)
}

pub fn hsl(h: f32, s: f32, l: f32) -> Rgba {
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8
    };
    Rgba { r: f(0.0), g: f(8.0), b: f(4.0), a: 255 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{CLAY, GOLD, GOLD_DIM, GOLD_HI, MUTED, ON_COLOR, SOFT, TEXT};
    use larp_ui::theme::contrast_ratio;

    #[test]
    fn text_is_readable_with_every_color_and_background() {
        let mut accents: Vec<Accent> = (0..360).step_by(10).map(Accent::Hue).collect();
        accents.extend(COLORS.iter().chain(&[]).map(|c| c.1));
        for &base in Base::ALL {
            for &accent in &accents {
                let p = palette(&Look { accent, base, ..Default::default() });
                let check = |fg: Rgba, bg: Rgba, least: f64| {
                    let c = contrast_ratio(fg, bg);
                    assert!(c >= least, "{accent:?} {base:?}: {fg:?} on {bg:?} is {c:.2}");
                };
                for bg in [p.ink, p.panel, p.raised, p.hover, p.deep, GOLD_DIM] {
                    for fg in [TEXT, SOFT, p.bright, GOLD_HI, CLAY] {
                        check(fg, bg, 4.5);
                    }
                }
                for bg in [p.ink, p.panel, p.raised] {
                    for fg in [MUTED, p.accent, GOLD] {
                        check(fg, bg, 4.5);
                    }
                }
                for bg in [p.accent, p.bright] {
                    check(ON_COLOR, bg, 5.5);
                }
            }
        }
    }

    #[test]
    fn a_strange_value_loses_only_itself() {
        let look: Look = serde_json::from_str(r#"{"accent":{"Hue":216},"base":"Neve","size":"Large","corners":7}"#).unwrap();
        assert_eq!(look, Look { accent: Accent::Hue(216), base: Base::default(), size: Size::Large, ..Default::default() });
        let same: Look = serde_json::from_str(&serde_json::to_string(&look).unwrap()).unwrap();
        assert_eq!(same, look);
    }

    #[test]
    fn themes_keep_sizes_and_are_recognised() {
        let mine = Look { size: Size::Huge, pace: Pace::Slow, ..Default::default() };
        for i in 0..THEMES.len() {
            let look = mine.with(Style::Theme(i));
            assert_eq!((look.theme(), look.size, look.pace), (Some(i), Size::Huge, Pace::Slow));
        }
        assert_eq!((Look::default().theme(), THEMES[0].0), (Some(0), "Oceano"), "o tema de quem nunca escolheu");
        assert_eq!(palette(&Look::default().with(Style::Theme(1))), ORIGINAL);
    }

    #[test]
    fn a_look_chosen_before_stays() {
        // What versions up to 1.4 saved for whoever kept the first theme.
        let look: Look = serde_json::from_str(r#"{"accent":"Emerald","base":"Petrol","pattern":"Contour"}"#).unwrap();
        assert_eq!(look.theme().map(|i| THEMES[i].0), Some("Shinka"));
    }
}
