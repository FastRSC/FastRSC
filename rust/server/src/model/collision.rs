//! A world's collision over the realm's shared landscape.

use fastrsc_world::WorldImage;
use fastrsc_world::map::{Landscape, world_area};
use std::sync::Arc;

/// `TileValue`'s mask in a region upstream makes on demand: fully blocked (world/map/TileStore.java).
const FRESH_MASK: i32 = 0x70;

struct Copied {
    mask: Vec<i32>,
    projectile: Vec<bool>,
    original_projectile: Vec<bool>,
}

/// A world's collision over the realm's shared [`Landscape`]: the two `TileValue` fields that change after boot,
/// `traversalMask` and `projectileAllowed` (world-image.md, Overlays). A region is copied the first time it is
/// written: one cell for a region upstream collapsed to a shared tile, so a write to any of its tiles changes all of
/// them as upstream's does; a cell per tile otherwise; and for a region the image never made, a fresh one, fully
/// blocked.
pub struct Collision {
    image: Arc<WorldImage>,
    /// The landscape a reload put in the image's place ([`Collision::rebase`]).
    rebased: Option<Arc<Landscape>>,
    regions: Vec<Option<Copied>>,
}

impl Collision {
    pub fn new(image: Arc<WorldImage>) -> Collision {
        Collision { image, rebased: None, regions: (0..world_area::REGIONS).map(|_| None).collect() }
    }

    fn base(&self) -> &Landscape {
        self.rebased.as_deref().unwrap_or(&self.image.landscape)
    }

    /// Every tile back to `landscape`'s, this world's writes dropped.
    pub fn rebase(&mut self, landscape: Arc<Landscape>) {
        self.rebased = Some(landscape);
        for r in &mut self.regions {
            *r = None;
        }
    }

    fn cell(copied: &Copied, x: i32, y: i32) -> usize {
        if copied.mask.len() == 1 { 0 } else { world_area::local(x, y) as usize }
    }

    fn copy(&mut self, r: usize, x: i32, y: i32) -> &mut Copied {
        if self.regions[r].is_none() {
            let base = self.base();
            let made = base.exists(r as i32);
            let n = if made && base.shared(r as i32) { 1 } else { world_area::TILES_PER_REGION as usize };
            let mut m = vec![0; n];
            let mut p = vec![false; n];
            let mut o = vec![false; n];
            let x0 = x - x % world_area::REGION_SIZE;
            let y0 = y - y % world_area::REGION_SIZE;
            for lx in 0..world_area::REGION_SIZE {
                for ly in 0..world_area::REGION_SIZE {
                    let c = if n == 1 { 0 } else { (lx * world_area::REGION_SIZE + ly) as usize };
                    if !made {
                        m[c] = FRESH_MASK;
                    } else {
                        m[c] = base.traversal_mask(x0 + lx, y0 + ly);
                        p[c] = base.projectile_allowed(x0 + lx, y0 + ly);
                        o[c] = base.original_projectile_allowed(x0 + lx, y0 + ly);
                    }
                }
            }
            self.regions[r] = Some(Copied { mask: m, projectile: p, original_projectile: o });
        }
        self.regions[r].as_mut().expect("copied above")
    }

    pub fn traversal_mask(&self, x: i32, y: i32) -> i32 {
        match &self.regions[world_area::region(x, y) as usize] {
            None => self.base().traversal_mask(x, y),
            Some(c) => c.mask[Self::cell(c, x, y)],
        }
    }

    pub fn projectile_allowed(&self, x: i32, y: i32) -> bool {
        match &self.regions[world_area::region(x, y) as usize] {
            None => self.base().projectile_allowed(x, y),
            Some(c) => c.projectile[Self::cell(c, x, y)],
        }
    }

    /// [`Collision::projectile_allowed`] of any tile, as a caller that does not test for the world first finds it:
    /// the tables are indexed by the tile's region, in Java's arithmetic, and by its place in a copied region, so a
    /// tile whose region is past them, or whose place in a copied region's cells is, is an index out of bounds; one
    /// outside the world in a region not copied is the landscape's own refusal; and one outside the world whose
    /// region and place fall inside the tables reads the tile they belong to.
    pub fn projectile_allowed_anywhere(&self, x: i32, y: i32) -> Result<bool, crate::fault::Fault> {
        use crate::fault::Fault;
        let size = world_area::REGION_SIZE;
        let r = (x / size).wrapping_mul(world_area::REGIONS_Y).wrapping_add(y / size);
        if !(0..world_area::REGIONS).contains(&r) {
            return Err(Fault::index_out_of_bounds(format!(
                "Index {r} out of bounds for length {}",
                world_area::REGIONS
            )));
        }
        match &self.regions[r as usize] {
            None => {
                if !world_area::within_world(x, y) {
                    return Err(Fault::new(
                        crate::fault::Kind::Runtime,
                        "java.lang.IndexOutOfBoundsException",
                        Some(format!("outside the world: {x},{y}")),
                    ));
                }
                Ok(self.base().projectile_allowed(x, y))
            }
            Some(c) => {
                let cell = if c.mask.len() == 1 { 0 } else { (x % size) * size + y % size };
                if cell < 0 || cell as usize >= c.projectile.len() {
                    return Err(Fault::index_out_of_bounds(format!(
                        "Index {cell} out of bounds for length {}",
                        c.projectile.len()
                    )));
                }
                Ok(c.projectile[cell as usize])
            }
        }
    }

    /// `traversalMask |= bits`.
    pub fn set(&mut self, x: i32, y: i32, bits: i32) {
        let c = self.copy(world_area::region(x, y) as usize, x, y);
        let cell = Self::cell(c, x, y);
        c.mask[cell] |= bits;
    }

    /// `traversalMask &= keep`.
    pub fn keep(&mut self, x: i32, y: i32, keep: i32) {
        let c = self.copy(world_area::region(x, y) as usize, x, y);
        let cell = Self::cell(c, x, y);
        c.mask[cell] &= keep;
    }

    /// `projectileAllowed = true`.
    pub fn allow_projectiles(&mut self, x: i32, y: i32) {
        let c = self.copy(world_area::region(x, y) as usize, x, y);
        let cell = Self::cell(c, x, y);
        c.projectile[cell] = true;
    }

    /// `projectileAllowed = originalProjectileAllowed`.
    pub fn restore_projectiles(&mut self, x: i32, y: i32) {
        let c = self.copy(world_area::region(x, y) as usize, x, y);
        let cell = Self::cell(c, x, y);
        c.projectile[cell] = c.original_projectile[cell];
    }
}
