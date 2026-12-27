//! The reach a handler tests a mob from.

/// The widest radius of a rule of a projectile's line the server tests: a ranged attack's 5 (Player.java:3917-3921);
/// a spell's is 4 (SpellHandler.java:1378), a trade's 4 (PlayerTradeHandler.java:98). A host names no wider one
/// (`ffi::rule`): a line's goals cost the square of its radius.
pub const LINE_REACH: u32 = 5;

/// How a handler tests its mob from a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Within 1, and the reach a walk-to-mob action tests (plane (true, false)).
    Melee,
    /// Within the radius, and a projectile's line (plane (false, true)) from the tile to the mob.
    Range(u32),
    /// Within the radius on each axis, and a projectile's line each way.
    Trade(u32),
}

impl Rule {
    /// How far from its mob a tile the rule takes may lie, in tiles either way.
    pub fn radius(self) -> u32 {
        match self {
            Rule::Melee => 1,
            Rule::Range(r) | Rule::Trade(r) => r,
        }
    }
}
