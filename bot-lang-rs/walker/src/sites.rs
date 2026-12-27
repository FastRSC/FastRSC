//! A scenery or a wall a player acts on where the world places it, by its place.

/// No walk of `REACH` steps or fewer.
pub const FAR: u8 = u8::MAX;

/// A site: a scenery by its place, id and direction, an op on it and a spell cast on it reached from the same tiles; or
/// a wall (`wall`) by its place and direction, its id the one asked of (`Sites::get`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Site {
    pub x: u16,
    pub y: u16,
    pub id: u16,
    pub dir: u8,
    pub wall: bool,
}

impl Site {
    /// Its key among a realm's sites: its place and direction, and a scenery's id.
    pub fn key(&self) -> u64 {
        let place = (self.x as u64) << 40 | (self.y as u64) << 24 | self.dir as u64;
        if self.wall { 1 << 63 | place } else { place | (self.id as u64) << 8 }
    }
}
