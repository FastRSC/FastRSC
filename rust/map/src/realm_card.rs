//! A realm's card, as the game process draws it and the website's pages link it: its size and its frame clock, every
//! realm's frames beginning together.

pub const WIDTH: i32 = 1200;
pub const HEIGHT: i32 = 630;
pub const FRAME_MS: i64 = 5000;

/// The frame of wall-clock `now_ms`, every realm's.
pub fn frame(now_ms: i64) -> i64 {
    now_ms.div_euclid(FRAME_MS)
}
