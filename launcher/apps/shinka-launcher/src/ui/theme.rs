//! Shinka design tokens that never change: text, champagne gold for advice, clay for trouble, type.
//! The colors and corners the user can choose are in `skin`.
use larp_ui::theme::Rgba;

pub const TEXT: Rgba = Rgba::hex(0xF6F4EE);
pub const SOFT: Rgba = Rgba::hex(0xB9C6CC);
pub const MUTED: Rgba = Rgba::hex(0x96A8B0);
pub const FAINT: Rgba = Rgba::hex(0x5E7078);

pub const GOLD: Rgba = Rgba::hex(0xE0B75E);
pub const GOLD_HI: Rgba = Rgba::hex(0xF7DD98);
pub const GOLD_DIM: Rgba = Rgba::hex(0x3A3120);
pub const CLAY: Rgba = Rgba::hex(0xF0917E);
pub const CLAY_DIM: Rgba = Rgba::hex(0x3D2422);
pub const ON_COLOR: Rgba = Rgba::hex(0x06170F);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub size: f32,
    pub line: f32,
    pub bold: bool,
}
const fn ty(size: f32, line: f32, bold: bool) -> Type {
    Type { size, line, bold }
}
pub const DISPLAY: Type = ty(38.0, 46.0, true);
pub const TITLE: Type = ty(26.0, 34.0, true);
pub const HEAD: Type = ty(18.0, 26.0, true);
pub const LEAD: Type = ty(16.0, 24.0, false);
pub const LABEL: Type = ty(15.0, 22.0, true);
pub const BODY: Type = ty(15.0, 22.0, false);
pub const NAV: Type = ty(14.0, 20.0, false);
pub const NAV_B: Type = ty(14.0, 20.0, true);
pub const SMALL: Type = ty(13.0, 18.0, false);
pub const SMALL_B: Type = ty(13.0, 18.0, true);

