//! `StaticLocIndex`: the static locs a map was stamped from, by handle (their order in the locs files), with each
//! one's contributions and the 8x8 chunk of its anchor tile.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::collision_map::{HEIGHT, WIDTH, in_bounds};
use super::loc_stamps::{self, Result};
use crate::defs::{DoorDefs, ObjectDefs, boundary_locs, scenery_locs};
use crate::geometry::Rect;

pub const CHUNKS_X: i32 = WIDTH >> 3;
pub const CHUNKS_Y: i32 = HEIGHT >> 3;
pub const CHUNK_COUNT: i32 = CHUNKS_X * CHUNKS_Y;

#[derive(Default)]
pub struct StaticLocIndex {
    sc_x: Vec<i32>,
    sc_y: Vec<i32>,
    sc_id: Vec<i32>,
    sc_dir: Vec<i32>,
    sc_w: Vec<i8>,
    sc_h: Vec<i8>,
    max_footprint: i32,
    sc_stamped: Vec<bool>,
    sc_contrib: Vec<Option<Vec<i32>>>,
    bd_x: Vec<i32>,
    bd_y: Vec<i32>,
    bd_id: Vec<i32>,
    bd_dir: Vec<i32>,
    bd_stamped: Vec<bool>,
    bd_contrib: Vec<Option<Vec<i32>>>,
    sc_origin_by_chunk: Vec<Option<Vec<i32>>>,
    bd_origin_by_chunk: Vec<Option<Vec<i32>>>,
    scenery_by_id: OnceLock<HashMap<i32, Vec<i32>>>,
    boundary_by_id: OnceLock<HashMap<i32, Vec<i32>>>,
}

pub fn pack(x: i32, y: i32, mask: i32) -> i32 {
    ((y * WIDTH + x) << 8) | (mask & 0xFF)
}

pub fn contrib_x(packed: i32) -> i32 {
    ((packed as u32 >> 8) % WIDTH as u32) as i32
}

pub fn contrib_y(packed: i32) -> i32 {
    ((packed as u32 >> 8) / WIDTH as u32) as i32
}

pub fn contrib_mask(packed: i32) -> i32 {
    packed & 0xFF
}

pub fn chunk_of(x: i32, y: i32) -> i32 {
    (y >> 3) * CHUNKS_X + (x >> 3)
}

impl StaticLocIndex {
    pub fn build(
        scenery: &[scenery_locs::Loc],
        object_defs: &ObjectDefs,
        boundaries: &[boundary_locs::Loc],
        door_defs: &DoorDefs,
    ) -> StaticLocIndex {
        let mut b = StaticLocIndex::default();
        let mut sc_by_chunk: HashMap<i32, Vec<i32>> = HashMap::new();
        let mut bd_by_chunk: HashMap<i32, Vec<i32>> = HashMap::new();
        for loc in scenery {
            let (ox, oy) = (loc.pos.x, loc.pos.y);
            if !in_bounds(ox, oy) {
                continue;
            }
            let mut contrib = Vec::new();
            let r = loc_stamps::enumerate_scenery(loc, object_defs, false, &mut |x, y, mask| {
                contrib.push(pack(x, y, mask))
            });
            let handle = b.sc_x.len() as i32;
            b.sc_x.push(ox);
            b.sc_y.push(oy);
            b.sc_id.push(loc.id);
            b.sc_dir.push(loc.direction);
            let def = object_defs.get(loc.id);
            let fp = Rect::footprint(
                ox,
                oy,
                def.map_or(1, |d| d.width.max(1)),
                def.map_or(1, |d| d.height.max(1)),
                loc.direction,
            );
            b.sc_w.push((fp.max_x - fp.min_x + 1) as i8);
            b.sc_h.push((fp.max_y - fp.min_y + 1) as i8);
            b.sc_stamped.push(r == Result::Stamped);
            b.sc_contrib.push((r == Result::Stamped).then_some(contrib));
            sc_by_chunk.entry(chunk_of(ox, oy)).or_default().push(handle);
        }
        for loc in boundaries {
            let (ox, oy) = (loc.pos.x, loc.pos.y);
            if !in_bounds(ox, oy) {
                continue;
            }
            let mut contrib = Vec::new();
            let r =
                loc_stamps::enumerate_boundary(loc, door_defs, false, &mut |x, y, mask| contrib.push(pack(x, y, mask)));
            let handle = b.bd_x.len() as i32;
            b.bd_x.push(ox);
            b.bd_y.push(oy);
            b.bd_id.push(loc.id);
            b.bd_dir.push(loc.direction);
            b.bd_stamped.push(r == Result::Stamped);
            b.bd_contrib.push((r == Result::Stamped).then_some(contrib));
            bd_by_chunk.entry(chunk_of(ox, oy)).or_default().push(handle);
        }
        b.max_footprint = b.sc_w.iter().zip(&b.sc_h).fold(1, |m, (&w, &h)| m.max(i32::from(w)).max(i32::from(h)));
        b.sc_origin_by_chunk = freeze(sc_by_chunk);
        b.bd_origin_by_chunk = freeze(bd_by_chunk);
        b
    }

    pub fn scenery_count(&self) -> i32 {
        self.sc_x.len() as i32
    }

    pub fn stamped_scenery_count(&self) -> i32 {
        self.sc_stamped.iter().filter(|&&s| s).count() as i32
    }

    pub fn scenery_x(&self, handle: i32) -> i32 {
        self.sc_x[handle as usize]
    }

    pub fn scenery_y(&self, handle: i32) -> i32 {
        self.sc_y[handle as usize]
    }

    pub fn scenery_id(&self, handle: i32) -> i32 {
        self.sc_id[handle as usize]
    }

    pub fn scenery_dir(&self, handle: i32) -> i32 {
        self.sc_dir[handle as usize]
    }

    pub fn scenery_stamped(&self, handle: i32) -> bool {
        self.sc_stamped[handle as usize]
    }

    pub fn scenery_origins_in_chunk(&self, cx: i32, cy: i32) -> &[i32] {
        chunk_list(&self.sc_origin_by_chunk, cx, cy)
    }

    pub fn has_scenery_in_chunk(&self, cx: i32, cy: i32) -> bool {
        !chunk_list(&self.sc_origin_by_chunk, cx, cy).is_empty()
    }

    pub fn has_boundary_in_chunk(&self, cx: i32, cy: i32) -> bool {
        !chunk_list(&self.bd_origin_by_chunk, cx, cy).is_empty()
    }

    fn origins_at(x: i32, y: i32, by_chunk: &[Option<Vec<i32>>]) -> &[i32] {
        if !in_bounds(x, y) {
            return &[];
        }
        by_chunk[chunk_of(x, y) as usize].as_deref().unwrap_or(&[])
    }

    /// The scenery anchored at the tile, in handle order.
    pub fn scenery_at_all(&self, x: i32, y: i32) -> impl Iterator<Item = i32> + '_ {
        Self::origins_at(x, y, &self.sc_origin_by_chunk)
            .iter()
            .copied()
            .filter(move |&h| self.sc_x[h as usize] == x && self.sc_y[h as usize] == y)
    }

    pub fn has_scenery_at(&self, x: i32, y: i32) -> bool {
        self.scenery_at_all(x, y).next().is_some()
    }

    /// The last scenery anchored at the tile, the one standing there; -1 for none.
    pub fn scenery_at(&self, x: i32, y: i32) -> i32 {
        self.scenery_at_all(x, y).last().unwrap_or(-1)
    }

    pub fn scenery_stands(&self, handle: i32) -> bool {
        self.scenery_at(self.scenery_x(handle), self.scenery_y(handle)) == handle
    }

    /// The standing scenery whose footprint covers the tile: the one anchored there, else the last of those covering
    /// it; -1 for none.
    pub fn scenery_covering(&self, x: i32, y: i32) -> i32 {
        let anchored = self.scenery_at(x, y);
        if anchored >= 0 {
            return anchored;
        }
        let mut found = -1;
        for cy in (y - self.max_footprint + 1) >> 3..=y >> 3 {
            for cx in (x - self.max_footprint + 1) >> 3..=x >> 3 {
                for &h in chunk_list(&self.sc_origin_by_chunk, cx, cy) {
                    let i = h as usize;
                    let (ox, oy) = (self.sc_x[i], self.sc_y[i]);
                    if x >= ox
                        && y >= oy
                        && x < ox + i32::from(self.sc_w[i])
                        && y < oy + i32::from(self.sc_h[i])
                        && self.scenery_stands(h)
                    {
                        found = found.max(h);
                    }
                }
            }
        }
        found
    }

    pub fn scenery_with_id(&self, id: i32) -> &[i32] {
        self.scenery_by_id.get_or_init(|| by_id(&self.sc_id)).get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn boundaries_with_id(&self, id: i32) -> &[i32] {
        self.boundary_by_id.get_or_init(|| by_id(&self.bd_id)).get(&id).map_or(&[], Vec::as_slice)
    }

    pub fn boundary_count(&self) -> i32 {
        self.bd_x.len() as i32
    }

    pub fn stamped_boundary_count(&self) -> i32 {
        self.bd_stamped.iter().filter(|&&s| s).count() as i32
    }

    pub fn boundary_x(&self, handle: i32) -> i32 {
        self.bd_x[handle as usize]
    }

    pub fn boundary_y(&self, handle: i32) -> i32 {
        self.bd_y[handle as usize]
    }

    pub fn boundary_id(&self, handle: i32) -> i32 {
        self.bd_id[handle as usize]
    }

    pub fn boundary_dir(&self, handle: i32) -> i32 {
        self.bd_dir[handle as usize]
    }

    pub fn boundary_origins_in_chunk(&self, cx: i32, cy: i32) -> &[i32] {
        chunk_list(&self.bd_origin_by_chunk, cx, cy)
    }

    /// The boundaries of the tile and direction, in handle order.
    pub fn boundaries_at(&self, x: i32, y: i32, dir: i32) -> impl Iterator<Item = i32> + '_ {
        Self::origins_at(x, y, &self.bd_origin_by_chunk).iter().copied().filter(move |&h| {
            let i = h as usize;
            self.bd_x[i] == x && self.bd_y[i] == y && self.bd_dir[i] == dir
        })
    }

    /// The last boundary of the tile and direction; -1 for none.
    pub fn boundary_at(&self, x: i32, y: i32, dir: i32) -> i32 {
        self.boundaries_at(x, y, dir).last().unwrap_or(-1)
    }

    pub fn boundary_stands(&self, handle: i32) -> bool {
        self.boundary_at(self.boundary_x(handle), self.boundary_y(handle), self.boundary_dir(handle)) == handle
    }

    /// Every contribution, the scenery's in handle order, then the boundaries'.
    pub fn for_each_contribution(&self, mut out: impl FnMut(i32, i32, i32)) {
        for c in self.sc_contrib.iter().chain(&self.bd_contrib).flatten() {
            for &p in c {
                out(contrib_x(p), contrib_y(p), contrib_mask(p));
            }
        }
    }
}

fn chunk_list(by_chunk: &[Option<Vec<i32>>], cx: i32, cy: i32) -> &[i32] {
    if !(0..CHUNKS_X).contains(&cx) || !(0..CHUNKS_Y).contains(&cy) {
        return &[];
    }
    by_chunk[(cy * CHUNKS_X + cx) as usize].as_deref().unwrap_or(&[])
}

fn freeze(map: HashMap<i32, Vec<i32>>) -> Vec<Option<Vec<i32>>> {
    let mut out = vec![None; CHUNK_COUNT as usize];
    for (chunk, handles) in map {
        out[chunk as usize] = Some(handles);
    }
    out
}

fn by_id(ids: &[i32]) -> HashMap<i32, Vec<i32>> {
    let mut m: HashMap<i32, Vec<i32>> = HashMap::new();
    for (h, &id) in ids.iter().enumerate() {
        m.entry(id).or_default().push(h as i32);
    }
    m
}
