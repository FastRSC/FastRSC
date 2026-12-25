//! `ChunkBoxOverlay`.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use super::chunk_box::ChunkBox;
use super::collision_map::{CollisionMap, PROJECTILE_PASS};
use super::local_overlay::LocalOverlay;

/// A frozen copy of a `WallOverlay`: its stamps and its box at one moment. Immutable apart from a cache filled on
/// demand, so it may be shared across threads.
#[derive(Debug)]
pub struct ChunkBoxOverlay {
    chunk_box: ChunkBox,
    tiles: Option<Vec<u8>>,
    /// Per box slot: 0 not yet asked, 1 the chunk reads as the map, 2 it does not. Two readers racing compute the same
    /// answer.
    agreement: OnceLock<Vec<AtomicU8>>,
}

impl ChunkBoxOverlay {
    /// No box: every tile reads 0 and none is live (`EMPTY`).
    pub fn empty() -> ChunkBoxOverlay {
        ChunkBoxOverlay { chunk_box: ChunkBox::NONE, tiles: None, agreement: OnceLock::new() }
    }

    /// The overlay of `tiles`, 64 a box slot, over `chunk_box`; [`ChunkBoxOverlay::empty`] for an empty box.
    pub fn of(chunk_box: ChunkBox, tiles: Option<Vec<u8>>) -> ChunkBoxOverlay {
        if chunk_box.is_empty() {
            return ChunkBoxOverlay::empty();
        }
        ChunkBoxOverlay { chunk_box, tiles, agreement: OnceLock::new() }
    }

    fn chunk_agrees(&self, map: &CollisionMap, cx: i32, cy: i32) -> bool {
        let slot = self.chunk_box.slot_of_chunk(cx, cy);
        if slot < 0 {
            return true;
        }
        let known = self.agreement.get_or_init(|| {
            let n = (self.chunk_box.side() * self.chunk_box.side()) as usize;
            (0..n).map(|_| AtomicU8::new(0)).collect()
        });
        let was = known[slot as usize].load(Ordering::Relaxed);
        if was != 0 {
            return was == 1;
        }
        let mut agrees = true;
        'rows: for ty in cy << 3..(cy << 3) + 8 {
            for tx in cx << 3..(cx << 3) + 8 {
                // Step tests never read PROJECTILE_PASS, and the map's own planes never carry it.
                if (map.flags_through(tx, ty, Some(self)) & !PROJECTILE_PASS) != map.flags(tx, ty) {
                    agrees = false;
                    break 'rows;
                }
            }
        }
        known[slot as usize].store(if agrees { 1 } else { 2 }, Ordering::Relaxed);
        agrees
    }
}

impl LocalOverlay for ChunkBoxOverlay {
    fn flags(&self, x: i32, y: i32) -> i32 {
        let slot = self.chunk_box.slot_of(x, y);
        match &self.tiles {
            Some(tiles) if slot >= 0 => i32::from(tiles[((slot << 6) | ((y & 7) << 3) | (x & 7)) as usize]),
            _ => 0,
        }
    }

    fn is_live(&self, x: i32, y: i32) -> bool {
        self.chunk_box.is_live(x, y)
    }

    fn agrees_around(&self, map: &CollisionMap, x: i32, y: i32) -> bool {
        for cy in (y - 1) >> 3..=(y + 1) >> 3 {
            for cx in (x - 1) >> 3..=(x + 1) >> 3 {
                if !self.chunk_agrees(map, cx, cy) {
                    return false;
                }
            }
        }
        true
    }
}
