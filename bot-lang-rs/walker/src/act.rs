//! What is done to a ground item, and the chunks whose locs the server shows a bot.

/// The traversal mask's bits (CollisionFlag): a wall on a side of the tile, and the full blocks.
pub const WALL_NORTH: u8 = 1;
pub const WALL_EAST: u8 = 1 << 1;
pub const WALL_SOUTH: u8 = 1 << 2;
pub const WALL_WEST: u8 = 1 << 3;
pub const FULL_BLOCK_A: u8 = 1 << 4;
pub const FULL_BLOCK_B: u8 = 1 << 5;
pub const FULL_BLOCK_C: u8 = 1 << 6;

/// What is done to a ground item, by the reach its handler sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundAct {
    /// A take; `widened` where scenery stands on the item's tile or an NPC there blocks the player.
    Take { widened: bool },
    /// An item used on it.
    Use,
    /// A tinderbox used on it.
    Tinderbox,
}

impl GroundAct {
    pub fn radius(self) -> u32 {
        match self {
            GroundAct::Take { widened } => widened as u32,
            GroundAct::Use => 1,
            GroundAct::Tinderbox => 0,
        }
    }
}

/// The 8-tile chunks each way from the bot's whose locs the server shows it, so that a loc it does not show there is
/// gone (`WorldProfile.liveViewGridRadius`: `view_distance: 2`, uranium.conf:104, rsccoleslaw.conf:106).
pub const LIVE_CHUNKS: i32 = 2;
/// A chunk's side, in tiles.
pub const CHUNK: i32 = 8;

/// The farthest, in tiles each way, a tile of the live chunks lies from the bot.
pub const LIVE_REACH: u32 = ((LIVE_CHUNKS + 1) * CHUNK - 1) as u32;

/// Whether a bot at `(bx, by)` is shown the locs at `(x, y)`: the tile's chunk is within `LIVE_CHUNKS` of the bot's.
pub fn in_live_chunks(bx: u32, by: u32, x: u32, y: u32) -> bool {
    let chunk = |v: u32| v as i32 / CHUNK;
    (chunk(x) - chunk(bx)).abs() <= LIVE_CHUNKS && (chunk(y) - chunk(by)).abs() <= LIVE_CHUNKS
}

/// The most tiles a scenery's footprint spans either way, of every def (the ruler checks the realms').
pub const SCENERY_EXTENT: u32 = 6;

/// How far round a ground item, each way, its goal tiles read the mask: the tiles a take steps over (`at_ground`).
pub const TAKE_READS: i32 = 2;

/// How far from a scenery or ground item target its goal tiles read the mask, in its anchor's tiles each way (the
/// lab's facts.ts `LOC_REACH`): a scenery's footprint, or `TAKE_READS` round an item (`at_scenery`, `at_ground`), and
/// the locs that stamp onto them, whose footprint and the tile beside it reach `SCENERY_EXTENT` from their anchor.
pub const LOC_REACH: u32 = SCENERY_EXTENT + TAKE_READS as u32;

/// The Ernest the Chicken basement maze's lever doors: id, wall x, y, direction (BoundaryLocs).
pub const MAZE_DOORS: [(u16, u16, u16, u8); 9] = [
    (25, 225, 3376, 1),
    (26, 228, 3376, 1),
    (30, 226, 3378, 0),
    (31, 229, 3378, 0),
    (27, 225, 3379, 1),
    (28, 228, 3379, 1),
    (32, 223, 3381, 0),
    (33, 226, 3381, 0),
    (29, 228, 3382, 1),
];
