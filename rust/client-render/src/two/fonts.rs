//! `orsc.graphics.two.Fonts`: the client's bitmap fonts, read once from a cache's library archive for every surface.

use std::sync::OnceLock;

/// The client's fonts, by its library archive's names (mudclient.java:889-896).
const FONTS: [&str; 8] = ["h11p.jf", "h12b.jf", "h12p.jf", "h13b.jf", "h14b.jf", "h16b.jf", "h20b.jf", "h24b.jf"];

static FONT_DATA: OnceLock<Vec<Option<Vec<u8>>>> = OnceLock::new();

/// `Fonts.inputFilterChars`.
pub const INPUT_FILTER_CHARS: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!\"\u{a3}$%^&*()-_=+[{]};:'@#~,<.>/?\\| ";

/// `Fonts.load`: the fonts of library archive `library`, unless already read; every cache has the same.
pub fn load(library: &[u8]) {
    FONT_DATA.get_or_init(|| FONTS.iter().map(|f| crate::data::load_data(f, 0, library)).collect());
}

/// `Fonts.loaded`.
pub fn loaded() -> bool {
    FONT_DATA.get().is_some()
}

/// Font `font`'s bytes, `fontData[font]`.
pub fn font_data(font: usize) -> Option<&'static [u8]> {
    FONT_DATA.get()?.get(font)?.as_deref()
}

/// `Fonts.inputFilterCharFontAddr[code]`: where character `code`'s glyph header is in a font, the space's for one
/// the fonts lack.
pub fn char_font_addr(code: u32) -> i32 {
    let index = INPUT_FILTER_CHARS.chars().position(|c| c as u32 == code).unwrap_or(74);
    index as i32 * 9
}
