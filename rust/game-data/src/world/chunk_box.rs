//! `ChunkBox`.

use std::fmt;

/// The 8x8-tile chunks around a player whose locs the server is streaming now. The server sends a loc while its chunk
/// is within `view_distance` chunks of the player's chunk on both axes, so the live chunks are a square of side
/// `2r + 1` centred on the player's chunk. In a live chunk the locs received are all there are; outside one, the
/// stream says nothing (Point.java:219 and GameStateUpdater.java:1065 at df86308af).
///
/// The box is stored one chunk wider than the live square on every side. That outer ring is never live, but holds a
/// stamp for a chunk just outside the square, as when locs arrive before the move that brings them into view.
/// Immutable.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ChunkBox {
    origin_cx: i32,
    origin_cy: i32,
    side: i32,
    live_radius: i32,
    live_bits: Vec<i64>,
}

impl ChunkBox {
    /// No box: nothing stored and nothing live.
    pub const NONE: ChunkBox = ChunkBox { origin_cx: 0, origin_cy: 0, side: 0, live_radius: -1, live_bits: Vec::new() };

    /// The box for a player on tile `(x, y)`, live `grid_radius` chunks each way.
    pub fn around(x: i32, y: i32, grid_radius: i32) -> ChunkBox {
        let store_radius = grid_radius + 1;
        let side = 2 * store_radius + 1;
        let mut live = vec![0i64; ((side * side + 63) >> 6) as usize];
        for dy in 1..=2 * grid_radius + 1 {
            for dx in 1..=2 * grid_radius + 1 {
                let slot = dy * side + dx;
                live[(slot >> 6) as usize] |= 1i64 << (slot & 63);
            }
        }
        ChunkBox {
            origin_cx: (x >> 3) - store_radius,
            origin_cy: (y >> 3) - store_radius,
            side,
            live_radius: grid_radius,
            live_bits: live,
        }
    }

    /// Whether [`ChunkBox::around`] would build this box's geometry for a player in chunk `(cx, cy)`.
    pub fn centred_on(&self, cx: i32, cy: i32, grid_radius: i32) -> bool {
        self.side > 0
            && self.live_radius == grid_radius
            && self.origin_cx + grid_radius + 1 == cx
            && self.origin_cy + grid_radius + 1 == cy
    }

    fn bit(&self, slot: i32) -> bool {
        self.live_bits[(slot >> 6) as usize] & (1i64 << (slot & 63)) != 0
    }

    fn with_bits(&self, live_bits: Vec<i64>) -> ChunkBox {
        ChunkBox { live_bits, ..self.clone() }
    }

    /// This box with chunk `(cx, cy)` no longer live; a copy of it when it was not live.
    pub fn without_chunk(&self, cx: i32, cy: i32) -> ChunkBox {
        let slot = self.slot_of_chunk(cx, cy);
        if slot < 0 || !self.bit(slot) {
            return self.clone();
        }
        let mut live = self.live_bits.clone();
        live[(slot >> 6) as usize] &= !(1i64 << (slot & 63));
        self.with_bits(live)
    }

    /// This box's geometry with no chunk live.
    pub fn dormant(&self) -> ChunkBox {
        if self.side == 0 { self.clone() } else { self.with_bits(vec![0; self.live_bits.len()]) }
    }

    /// This box less every live chunk outside `previous`'s live square, for when the locs of the chunks that just came
    /// into view may not all have arrived; a copy of it when none entered.
    pub fn without_entering(&self, previous: &ChunkBox) -> ChunkBox {
        let mut live: Option<Vec<i64>> = None;
        for dy in 0..self.side {
            for dx in 0..self.side {
                let slot = dy * self.side + dx;
                if !self.bit(slot) || previous.in_live_radius(self.origin_cx + dx, self.origin_cy + dy) {
                    continue;
                }
                live.get_or_insert_with(|| self.live_bits.clone())[(slot >> 6) as usize] &= !(1i64 << (slot & 63));
            }
        }
        match live {
            None => self.clone(),
            Some(live) => self.with_bits(live),
        }
    }

    pub fn is_live(&self, x: i32, y: i32) -> bool {
        self.is_live_chunk(x >> 3, y >> 3)
    }

    pub fn is_live_chunk(&self, cx: i32, cy: i32) -> bool {
        let slot = self.slot_of_chunk(cx, cy);
        slot >= 0 && self.bit(slot)
    }

    /// Whether chunk `(cx, cy)` lies in the live square, live or since cleared.
    pub fn in_live_radius(&self, cx: i32, cy: i32) -> bool {
        if self.side == 0 {
            return false;
        }
        let dx = cx - self.origin_cx;
        let dy = cy - self.origin_cy;
        dx >= 1 && dy >= 1 && dx <= 2 * self.live_radius + 1 && dy <= 2 * self.live_radius + 1
    }

    /// The box slot of tile `(x, y)`'s chunk, row-major from the origin; -1 outside the box.
    pub fn slot_of(&self, x: i32, y: i32) -> i32 {
        self.slot_of_chunk(x >> 3, y >> 3)
    }

    /// The box slot of chunk `(cx, cy)`; -1 outside the box.
    pub fn slot_of_chunk(&self, cx: i32, cy: i32) -> i32 {
        let dx = cx - self.origin_cx;
        let dy = cy - self.origin_cy;
        if dx < 0 || dy < 0 || dx >= self.side || dy >= self.side { -1 } else { dy * self.side + dx }
    }

    pub fn origin_cx(&self) -> i32 {
        self.origin_cx
    }

    pub fn origin_cy(&self) -> i32 {
        self.origin_cy
    }

    /// The stored side in chunks, `2 * grid_radius + 3`; 0 for [`ChunkBox::NONE`].
    pub fn side(&self) -> i32 {
        self.side
    }

    pub fn is_empty(&self) -> bool {
        self.side == 0
    }
}

impl fmt::Display for ChunkBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.side == 0 {
            write!(f, "ChunkBox[none]")
        } else {
            write!(f, "ChunkBox[{},{} side {}]", self.origin_cx, self.origin_cy, self.side)
        }
    }
}
