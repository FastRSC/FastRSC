//! The tiles while a world loads: upstream's `RegionManager` of `Region`s, each holding a `TileValue` per tile, held
//! as flat cell arrays instead.
//!
//! A region exists once something asks for it (`RegionManager.java:185-196`), with every tile fully blocked and
//! nothing else set (`TileValue.java`). A region collapsed by `Region.checkRegionValues` answers every one of its
//! tiles with the same `TileValue` (`Region.java:250-283`); here it answers with its first cell, so a write to any of
//! its tiles changes all of them, as upstream's does.

use super::world_area;
use crate::error::WorldError;

/// `CollisionFlag.FULL_BLOCK`: a new tile's traversal mask.
pub const FULL_BLOCK: i8 = 0x70;
pub const PROJECTILE_ALLOWED: i32 = 1;
pub const ORIGINAL_PROJECTILE_ALLOWED: i32 = 2;

pub struct TileStore {
    pub(crate) region_cell: Vec<i32>,
    pub(crate) collapsed: Vec<bool>,
    pub(crate) mask: Vec<i8>,
    pub(crate) flags: Vec<i8>,
    pub(crate) overlay: Vec<i8>,
    pub(crate) elevation: Vec<i8>,
    pub(crate) horizontal_wall: Vec<i8>,
    pub(crate) vertical_wall: Vec<i8>,
    pub(crate) diagonal_wall: Vec<i16>,
    pub(crate) cells: i32,
}

impl Default for TileStore {
    fn default() -> Self {
        TileStore::new()
    }
}

impl TileStore {
    pub fn new() -> TileStore {
        TileStore {
            region_cell: vec![-1; world_area::REGIONS as usize],
            collapsed: vec![false; world_area::REGIONS as usize],
            mask: Vec::new(),
            flags: Vec::new(),
            overlay: Vec::new(),
            elevation: Vec::new(),
            horizontal_wall: Vec::new(),
            vertical_wall: Vec::new(),
            diagonal_wall: Vec::new(),
            cells: 0,
        }
    }

    /// `RegionManager.getRegion`: the region of a tile, made if it does not exist yet. Outside the world upstream
    /// makes a region no tile reads; here nothing is made, and -1 comes back.
    pub fn region(&mut self, x: i32, y: i32) -> i32 {
        if !world_area::within_world(x, y) {
            return -1;
        }
        let r = world_area::region(x, y);
        if self.region_cell[r as usize] < 0 {
            self.create(r);
        }
        r
    }

    /// `RegionManager.getTile`: the cell holding a tile's values, or -1 outside the world, where upstream answers
    /// null.
    pub fn cell(&mut self, x: i32, y: i32) -> i32 {
        if !world_area::within_world(x, y) {
            return -1;
        }
        let r = self.region(x, y) as usize;
        if self.collapsed[r] { self.region_cell[r] } else { self.region_cell[r] + world_area::local(x, y) }
    }

    /// [`TileStore::cell`] where upstream dereferences the tile without a null check.
    pub fn cell_or_throw(&mut self, x: i32, y: i32) -> Result<usize, WorldError> {
        let c = self.cell(x, y);
        if c < 0 {
            return Err(WorldError::illegal_state(format!("upstream dereferences the null tile at {x},{y}")));
        }
        Ok(c as usize)
    }

    fn create(&mut self, region: i32) {
        let base = self.cells;
        let need = base + world_area::TILES_PER_REGION;
        if need as usize > self.mask.len() {
            // Every region at once: the loader makes nearly all of them, and copies of a growing store cost more.
            let size = (world_area::REGIONS * world_area::TILES_PER_REGION) as usize;
            self.mask.resize(size, 0);
            self.flags.resize(size, 0);
            self.overlay.resize(size, 0);
            self.elevation.resize(size, 0);
            self.horizontal_wall.resize(size, 0);
            self.vertical_wall.resize(size, 0);
            self.diagonal_wall.resize(size, 0);
        }
        self.mask[base as usize..need as usize].fill(FULL_BLOCK);
        self.cells = need;
        self.region_cell[region as usize] = base;
    }

    /// `Region.checkRegionValues` (`Region.java:270-283`): a region whose tiles are all equal in every field keeps
    /// only the first. Upstream only ever runs it once per region, on regions not yet collapsed.
    pub fn check_region_values(&mut self, region: i32) {
        let base = self.region_cell[region as usize] as usize;
        for i in 1..world_area::TILES_PER_REGION as usize {
            let c = base + i;
            if self.mask[c] != self.mask[base]
                || self.flags[c] != self.flags[base]
                || self.overlay[c] != self.overlay[base]
                || self.elevation[c] != self.elevation[base]
                || self.horizontal_wall[c] != self.horizontal_wall[base]
                || self.vertical_wall[c] != self.vertical_wall[base]
                || self.diagonal_wall[c] != self.diagonal_wall[base]
            {
                return;
            }
        }
        self.collapsed[region as usize] = true;
    }

    pub fn or_mask(&mut self, cell: usize, bits: i32) {
        self.mask[cell] = (self.mask[cell] as i32 | bits) as i8;
    }

    /// `traversalMask &= bits`, as upstream's compound assignment narrows it back to a byte.
    pub fn and_mask(&mut self, cell: usize, bits: i32) {
        self.mask[cell] = (self.mask[cell] as i32 & bits) as i8;
    }

    pub fn set_flag(&mut self, cell: usize, flag: i32, on: bool) {
        let flags = self.flags[cell] as i32;
        self.flags[cell] = (if on { flags | flag } else { flags & !flag }) as i8;
    }

    pub fn flag(&self, cell: usize, flag: i32) -> bool {
        (self.flags[cell] as i32 & flag) != 0
    }
}
