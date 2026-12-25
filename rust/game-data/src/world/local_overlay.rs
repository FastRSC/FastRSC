//! `LocalOverlay`: collision the server has streamed for locs, read on top of a [`CollisionMap`]'s planes; see
//! [`CollisionMap::flags_through`] for how the two combine.

use super::CollisionMap;

pub trait LocalOverlay {
    /// The flags the stream put at `(x, y)`, in [`CollisionMap`]'s bit layout, or 0. Read once per tile a search
    /// expands, so an implementation must not allocate.
    fn flags(&self, x: i32, y: i32) -> i32;

    /// Whether the server is streaming the chunk holding `(x, y)`, so its locs there are complete.
    fn is_live(&self, x: i32, y: i32) -> bool;

    /// Whether every tile within one step of `(x, y)` reads through this overlay exactly as `map` has it, so a step
    /// test from there may use the map's precomputed answer: `ChunkBoxOverlay.agreesAround`, the one overlay
    /// [`CollisionMap::can_step_through`] asks it of. Any other overlay never agrees.
    fn agrees_around(&self, map: &CollisionMap, x: i32, y: i32) -> bool {
        let _ = (map, x, y);
        false
    }
}
