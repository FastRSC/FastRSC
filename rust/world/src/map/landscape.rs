//! A realm's tiles as upstream leaves them once a world has booted: the landscape, with scenery and boundaries
//! applied to the collision (`io/WorldLoader.java:452-556`, `database/WorldPopulator.java:45-186`). Immutable; a
//! world's changes belong in an overlay of its own.
//!
//! Layout: per region (see [`world_area`]), the index of its first cell, or -1 for a region upstream never made. A
//! region upstream collapsed to one shared `TileValue` is *shared*: all its tiles answer from that one cell, and so a
//! write to any one of its tiles, which upstream makes to the shared object, changes every tile of the region. Any
//! other region has a cell per tile, at `(x % 48) * 48 + y % 48`.
//!
//! Per cell, the fields of upstream's `TileValue`:
//!
//! - `traversalMask`: the collision bits of `util/rsc/CollisionFlag.java`. Changes at run time.
//! - `projectileAllowed`, which changes at run time, and `originalProjectileAllowed`, which a removed object restores
//!   it to.
//! - The terrain, fixed once loaded: ground overlay, elevation, and the three wall ids.
//!
//! A region upstream never made reads as one that was just made: fully blocked, everything else zero.

use super::tile_store::{self, TileStore};
use super::world_area;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landscape {
    region_cell: Vec<i32>,
    shared: Vec<bool>,
    mask: Vec<i8>,
    flags: Vec<i8>,
    overlay: Vec<i8>,
    elevation: Vec<i8>,
    horizontal_wall: Vec<i8>,
    vertical_wall: Vec<i8>,
    diagonal_wall: Vec<i16>,
}

impl Landscape {
    /// The tiles of `store`, with a shared region's unused cells dropped.
    pub fn freeze(store: &TileStore) -> Landscape {
        let regions = world_area::REGIONS as usize;
        let per_region = world_area::TILES_PER_REGION as usize;
        let mut cells = 0;
        for r in 0..regions {
            if store.region_cell[r] >= 0 {
                cells += if store.collapsed[r] { 1 } else { per_region };
            }
        }
        let mut l = Landscape {
            region_cell: vec![0; regions],
            shared: store.collapsed.clone(),
            mask: Vec::with_capacity(cells),
            flags: Vec::with_capacity(cells),
            overlay: Vec::with_capacity(cells),
            elevation: Vec::with_capacity(cells),
            horizontal_wall: Vec::with_capacity(cells),
            vertical_wall: Vec::with_capacity(cells),
            diagonal_wall: Vec::with_capacity(cells),
        };
        let mut at = 0;
        for r in 0..regions {
            let from = store.region_cell[r];
            if from < 0 {
                l.region_cell[r] = -1;
                continue;
            }
            let n = if store.collapsed[r] { 1 } else { per_region };
            l.region_cell[r] = at as i32;
            let range = from as usize..from as usize + n;
            l.mask.extend_from_slice(&store.mask[range.clone()]);
            l.flags.extend_from_slice(&store.flags[range.clone()]);
            l.overlay.extend_from_slice(&store.overlay[range.clone()]);
            l.elevation.extend_from_slice(&store.elevation[range.clone()]);
            l.horizontal_wall.extend_from_slice(&store.horizontal_wall[range.clone()]);
            l.vertical_wall.extend_from_slice(&store.vertical_wall[range.clone()]);
            l.diagonal_wall.extend_from_slice(&store.diagonal_wall[range]);
            at += n;
        }
        l
    }

    /// Whether upstream made this region at boot.
    pub fn exists(&self, region: i32) -> bool {
        self.region_cell[region as usize] >= 0
    }

    /// Whether every tile of this region is one shared cell.
    pub fn shared(&self, region: i32) -> bool {
        self.shared[region as usize]
    }

    /// The cell holding a tile's values, or `None` when its region was never made. A tile outside the world is the
    /// caller's bug.
    pub fn cell(&self, x: i32, y: i32) -> Option<usize> {
        assert!(world_area::within_world(x, y), "outside the world: {x},{y}");
        let r = world_area::region(x, y) as usize;
        let base = self.region_cell[r];
        if base < 0 {
            return None;
        }
        Some(if self.shared[r] { base as usize } else { (base + world_area::local(x, y)) as usize })
    }

    pub fn traversal_mask(&self, x: i32, y: i32) -> i32 {
        self.cell(x, y).map_or(tile_store::FULL_BLOCK as i32, |c| self.mask[c] as i32 & 0xFF)
    }

    pub fn projectile_allowed(&self, x: i32, y: i32) -> bool {
        self.cell(x, y).is_some_and(|c| (self.flags[c] as i32 & tile_store::PROJECTILE_ALLOWED) != 0)
    }

    pub fn original_projectile_allowed(&self, x: i32, y: i32) -> bool {
        self.cell(x, y).is_some_and(|c| (self.flags[c] as i32 & tile_store::ORIGINAL_PROJECTILE_ALLOWED) != 0)
    }

    /// `TileValue.overlay`, a signed byte as upstream keeps it.
    pub fn overlay(&self, x: i32, y: i32) -> i8 {
        self.cell(x, y).map_or(0, |c| self.overlay[c])
    }

    pub fn elevation(&self, x: i32, y: i32) -> i8 {
        self.cell(x, y).map_or(0, |c| self.elevation[c])
    }

    pub fn horizontal_wall(&self, x: i32, y: i32) -> i8 {
        self.cell(x, y).map_or(0, |c| self.horizontal_wall[c])
    }

    pub fn vertical_wall(&self, x: i32, y: i32) -> i8 {
        self.cell(x, y).map_or(0, |c| self.vertical_wall[c])
    }

    pub fn diagonal_wall(&self, x: i32, y: i32) -> i16 {
        self.cell(x, y).map_or(0, |c| self.diagonal_wall[c])
    }

    pub fn cells(&self) -> usize {
        self.mask.len()
    }

    /// Bytes held by the arrays.
    pub fn bytes(&self) -> i64 {
        4 * self.region_cell.len() as i64
            + self.shared.len() as i64
            + 6 * self.mask.len() as i64
            + 2 * self.diagonal_wall.len() as i64
    }
}
