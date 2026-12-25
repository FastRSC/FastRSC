//! `WallOverlay`.

use std::sync::Arc;

use super::chunk_box::ChunkBox;
use super::chunk_box_overlay::ChunkBoxOverlay;
use super::collision_map::{
    FULL_BLOCK_A, FULL_BLOCK_B, FULL_BLOCK_C, PROJECTILE_PASS, WALL_EAST, WALL_NORTH, WALL_SOUTH, WALL_WEST,
};
use super::local_overlay::LocalOverlay;
use crate::log;

const LOGGER: &str = "openrsc.gamedata.world.WallOverlay";

/// The live overlay: the collision of the locs the server has streamed into one [`ChunkBox`], changed as locs are
/// reported added and removed. Each add or remove sets or clears the bits the server's `World` sets or clears for that
/// loc (World.java:489 and World.java:771 at df86308af). A stamp outside the box is dropped, with a warning logged the
/// first time.
///
/// [`WallOverlay::snapshot`] gives other readers an immutable copy.
#[derive(Debug)]
pub struct WallOverlay {
    tiles: Option<Vec<u8>>,
    chunk_box: ChunkBox,
    /// The last [`WallOverlay::snapshot`], while nothing has changed since.
    snap: Option<Arc<ChunkBoxOverlay>>,
    warned_out_of_box: bool,
}

impl WallOverlay {
    pub fn new() -> WallOverlay {
        WallOverlay { tiles: None, chunk_box: ChunkBox::NONE, snap: None, warned_out_of_box: false }
    }

    fn chunk_box(&self) -> &ChunkBox {
        &self.chunk_box
    }

    /// A boundary at `(x, y)`: dir 0 walls the tile's north edge, 1 its east edge, 2 and 3 are the two diagonals; any
    /// other dir is ignored. On the server only a boundary of door type 1 collides; this stamps whatever it is given
    /// (World.java:546 at df86308af).
    pub fn add_boundary(&mut self, x: i32, y: i32, dir: i32) {
        match dir {
            0 => {
                self.or(x, y, WALL_NORTH);
                self.or(x, y - 1, WALL_SOUTH);
            }
            1 => {
                self.or(x, y, WALL_EAST);
                self.or(x - 1, y, WALL_WEST);
            }
            2 => self.or(x, y, FULL_BLOCK_A),
            3 => self.or(x, y, FULL_BLOCK_B),
            _ => {}
        }
    }

    pub fn remove_boundary(&mut self, x: i32, y: i32, dir: i32) {
        match dir {
            0 => {
                self.and_not(x, y, WALL_NORTH);
                self.and_not(x, y - 1, WALL_SOUTH);
            }
            1 => {
                self.and_not(x, y, WALL_EAST);
                self.and_not(x - 1, y, WALL_WEST);
            }
            2 => self.and_not(x, y, FULL_BLOCK_A),
            3 => self.and_not(x, y, FULL_BLOCK_B),
            _ => {}
        }
    }

    /// A def-type 1 (solid) scenery: [`FULL_BLOCK_C`] over its footprint, `def_w` by `def_h` tiles from the origin,
    /// turned when `dir` is not 0 or 4.
    pub fn add_scenery_full_block(&mut self, origin_x: i32, origin_y: i32, dir: i32, def_w: i32, def_h: i32) {
        self.apply_full_block(origin_x, origin_y, dir, def_w, def_h, true);
    }

    /// Marks a projectile-clip scenery's tiles [`PROJECTILE_PASS`]: its footprint and, unless `full_block`, the one
    /// neighbour `dir` faces (World.java:593 at df86308af).
    pub fn add_projectile_pass(&mut self, x: i32, y: i32, dir: i32, def_w: i32, def_h: i32, full_block: bool) {
        self.apply_projectile_pass(x, y, dir, def_w, def_h, full_block, true);
    }

    pub fn remove_projectile_pass(&mut self, x: i32, y: i32, dir: i32, def_w: i32, def_h: i32, full_block: bool) {
        self.apply_projectile_pass(x, y, dir, def_w, def_h, full_block, false);
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_projectile_pass(
        &mut self,
        origin_x: i32,
        origin_y: i32,
        dir: i32,
        def_w: i32,
        def_h: i32,
        full_block: bool,
        stamp: bool,
    ) {
        let (w, h) = turned(dir, def_w, def_h);
        for x in origin_x..origin_x + w {
            for y in origin_y..origin_y + h {
                self.edge(x, y, PROJECTILE_PASS, stamp);
                if full_block {
                    continue;
                }
                match dir {
                    0 => self.edge(x - 1, y, PROJECTILE_PASS, stamp),
                    2 => self.edge(x, y + 1, PROJECTILE_PASS, stamp),
                    4 => self.edge(x + 1, y, PROJECTILE_PASS, stamp),
                    6 => self.edge(x, y - 1, PROJECTILE_PASS, stamp),
                    _ => {}
                }
            }
        }
    }

    pub fn remove_scenery_full_block(&mut self, origin_x: i32, origin_y: i32, dir: i32, def_w: i32, def_h: i32) {
        self.apply_full_block(origin_x, origin_y, dir, def_w, def_h, false);
    }

    /// A def-type 2 (wall) scenery such as a gate: the edge `dir` names on every footprint tile, and the matching edge
    /// on the tile across it.
    pub fn add_scenery(&mut self, origin_x: i32, origin_y: i32, dir: i32, def_w: i32, def_h: i32) {
        self.apply_scenery(origin_x, origin_y, dir, def_w, def_h, true);
    }

    pub fn remove_scenery(&mut self, origin_x: i32, origin_y: i32, dir: i32, def_w: i32, def_h: i32) {
        self.apply_scenery(origin_x, origin_y, dir, def_w, def_h, false);
    }

    /// Drops every stamp in chunk `(chunk_x, chunk_z)` and makes it not live until the box is rebuilt.
    pub fn clear_chunk(&mut self, chunk_x: i32, chunk_z: i32) {
        let slot = self.chunk_box().slot_of_chunk(chunk_x, chunk_z);
        if slot < 0 {
            return;
        }
        self.snap = None;
        if let Some(tiles) = &mut self.tiles {
            tiles[(slot << 6) as usize..((slot << 6) + 64) as usize].fill(0);
        }
        self.chunk_box = self.chunk_box.without_chunk(chunk_x, chunk_z);
    }

    /// Adopts `next` as the box. Stamps in chunks both boxes store are kept; the rest are forgotten, since the server
    /// no longer streams them.
    pub fn move_to(&mut self, next: ChunkBox) {
        if next == *self.chunk_box() {
            self.chunk_box = next;
            return;
        }
        self.snap = None;
        let was = self.chunk_box();
        if next.origin_cx() == was.origin_cx() && next.origin_cy() == was.origin_cy() && next.side() == was.side() {
            self.chunk_box = next;
            return;
        }
        let side = next.side();
        let mut carried: Option<Vec<u8>> = None;
        if let Some(tiles) = &self.tiles {
            for dy in 0..side {
                for dx in 0..side {
                    let old = was.slot_of_chunk(next.origin_cx() + dx, next.origin_cy() + dy);
                    if old < 0 {
                        continue;
                    }
                    let o_base = (old << 6) as usize;
                    if tiles[o_base..o_base + 64].iter().all(|&b| b == 0) {
                        continue;
                    }
                    let to = ((dy * side + dx) << 6) as usize;
                    carried.get_or_insert_with(|| vec![0; (side * side * 64) as usize])[to..to + 64]
                        .copy_from_slice(&tiles[o_base..o_base + 64]);
                }
            }
        }
        self.tiles = carried;
        self.chunk_box = next;
    }

    /// An immutable copy of the overlay now, the same one while nothing changes.
    pub fn snapshot(&mut self) -> Arc<ChunkBoxOverlay> {
        if self.chunk_box().is_empty() {
            return Arc::new(ChunkBoxOverlay::empty());
        }
        if let Some(s) = &self.snap {
            return Arc::clone(s);
        }
        let s = Arc::new(ChunkBoxOverlay::of(self.chunk_box().clone(), self.tiles.clone()));
        self.snap = Some(Arc::clone(&s));
        s
    }

    fn apply_full_block(&mut self, dx: i32, dy: i32, dir: i32, def_w: i32, def_h: i32, stamp: bool) {
        let (w, h) = turned(dir, def_w, def_h);
        for x in dx..dx + w {
            for y in dy..dy + h {
                self.edge(x, y, FULL_BLOCK_C, stamp);
            }
        }
    }

    fn apply_scenery(&mut self, dx: i32, dy: i32, dir: i32, def_w: i32, def_h: i32, stamp: bool) {
        let (w, h) = turned(dir, def_w, def_h);
        for x in dx..dx + w {
            for y in dy..dy + h {
                match dir {
                    0 => {
                        self.edge(x, y, WALL_EAST, stamp);
                        self.edge(x - 1, y, WALL_WEST, stamp);
                    }
                    2 => {
                        self.edge(x, y, WALL_SOUTH, stamp);
                        self.edge(x, y + 1, WALL_NORTH, stamp);
                    }
                    4 => {
                        self.edge(x, y, WALL_WEST, stamp);
                        self.edge(x + 1, y, WALL_EAST, stamp);
                    }
                    6 => {
                        self.edge(x, y, WALL_NORTH, stamp);
                        self.edge(x, y - 1, WALL_SOUTH, stamp);
                    }
                    _ => {}
                }
            }
        }
    }

    fn edge(&mut self, x: i32, y: i32, mask: i32, stamp: bool) {
        if stamp {
            self.or(x, y, mask);
        } else {
            self.and_not(x, y, mask);
        }
    }

    fn or(&mut self, x: i32, y: i32, mask: i32) {
        let slot = self.chunk_box().slot_of(x, y);
        if slot < 0 {
            self.note_out_of_box(x, y);
            return;
        }
        let side = self.chunk_box().side();
        let tiles = self.tiles.get_or_insert_with(|| vec![0; (side * side * 64) as usize]);
        let i = flat_index(slot, x, y);
        let stamped = tiles[i] | (mask & 0xFF) as u8;
        if stamped != tiles[i] {
            tiles[i] = stamped;
            self.snap = None;
        }
    }

    fn and_not(&mut self, x: i32, y: i32, mask: i32) {
        let slot = self.chunk_box().slot_of(x, y);
        let Some(tiles) = &mut self.tiles else { return };
        if slot < 0 {
            return;
        }
        let i = flat_index(slot, x, y);
        let cleared = (i32::from(tiles[i]) & !mask) as u8;
        if cleared != tiles[i] {
            tiles[i] = cleared;
            self.snap = None;
        }
    }

    fn note_out_of_box(&mut self, x: i32, y: i32) {
        if !self.warned_out_of_box {
            self.warned_out_of_box = true;
            let b = self.chunk_box();
            let (cx, cy, side) = (b.origin_cx() + b.side() / 2, b.origin_cy() + b.side() / 2, b.side());
            log::warn(LOGGER, || {
                format!(
                    "wall overlay: stamp at ({x},{y}) fell outside the streamed box (centre chunk {cx},{cy}, side \
                     {side}) \u{2014} dropped. The box should cover everything the server streams; if this fires, the \
                     box is not following the bot."
                )
            });
        }
    }
}

impl Default for WallOverlay {
    fn default() -> WallOverlay {
        WallOverlay::new()
    }
}

impl LocalOverlay for WallOverlay {
    fn flags(&self, x: i32, y: i32) -> i32 {
        let slot = self.chunk_box().slot_of(x, y);
        match &self.tiles {
            Some(tiles) if slot >= 0 => i32::from(tiles[flat_index(slot, x, y)]),
            _ => 0,
        }
    }

    fn is_live(&self, x: i32, y: i32) -> bool {
        self.chunk_box().is_live(x, y)
    }
}

/// The footprint `def_w` by `def_h`, turned when `dir` is not 0 or 4.
fn turned(dir: i32, def_w: i32, def_h: i32) -> (i32, i32) {
    if dir != 0 && dir != 4 { (def_h, def_w) } else { (def_w, def_h) }
}

fn flat_index(slot: i32, x: i32, y: i32) -> usize {
    ((slot << 6) | ((y & 7) << 3) | (x & 7)) as usize
}
