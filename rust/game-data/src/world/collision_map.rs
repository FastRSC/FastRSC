//! `CollisionMap`: the collision of the whole world, built from a landscape and the static locs: each tile's flag byte
//! as the server's `TileValue.traversalMask` holds it, and its projectile clip. The walk, reach and line-of-sight tests
//! below are the server's own rules over those flags; each names the server method it mirrors (WorldLoader.java:337,
//! World.java:489 and PathValidation.java:523 at df86308af).
//!
//! Tiles are absolute and indexed `y * WIDTH + x`. The four floors share one plane: floor `n` is
//! `y = n * FLOOR_HEIGHT + floor_local_y`, and a wall along each seam keeps a walk on its floor. In RSC east is toward
//! lower x and north toward lower y. [`WALL_NORTH`] on a tile walls its north edge, [`WALL_EAST`] its east edge and so
//! on; every edge is stamped on both tiles that share it. Generic free doors ([`DoorDefs::is_generic_free_door`],
//! [`ObjectDefs::is_generic_free_door`]) are never stamped, so the map reads them open.
//!
//! A method taking an `Option<&dyn LocalOverlay>` reads the map through it ([`CollisionMap::flags_through`]); none reads
//! the map as built. A method taking [`Overlays`] (its name ending `_in`) reads its walk layer to walk or stand and its
//! line-of-sight layer for reach and line of sight. Where the Java also has a form without the overlay, the overlay's
//! form ends `_through`. Immutable once built, so safe to share across threads.

use std::io;
use std::time::Instant;

use super::local_overlay::LocalOverlay;
use super::overlays::Overlays;
use super::static_loc_index::StaticLocIndex;
use crate::defs::{DoorDefs, ObjectDef, ObjectDefs, TileDefs, boundary_locs, scenery_locs};
use crate::geometry::targetable::Kind;
use crate::geometry::{Area, Dest, Point, Rect, Targetable};
use crate::landscape::LandscapeSource;
use crate::log;

const LOG: &str = "openrsc.gamedata.world.CollisionMap";

/// How far a trade request reaches, in tiles on each axis (PlayerTradeHandler.java:98 and Entity.java:62 at
/// df86308af).
pub const TRADE_RANGE: i32 = 4;

/// Tiles a mob blocks this tick. The step tests consult it where the server's step test consults mob blocking: at the
/// destination and, for a diagonal, at both flanks, never at the mover's own tile (PathValidation.java:625 at
/// df86308af).
pub trait TileOccupancy {
    fn blocked_at(&self, x: i32, y: i32) -> bool;
}

impl<F: Fn(i32, i32) -> bool> TileOccupancy for F {
    fn blocked_at(&self, x: i32, y: i32) -> bool {
        self(x, y)
    }
}

/// A wall on the tile's north edge. The flag bits are the server's `CollisionFlag` bits (CollisionFlag.java:4 at
/// df86308af).
pub const WALL_NORTH: i32 = 1;
pub const WALL_EAST: i32 = 1 << 1;
pub const WALL_SOUTH: i32 = 1 << 2;
pub const WALL_WEST: i32 = 1 << 3;
/// A diagonal wall: a dir-2 boundary, or a landscape diagonal of 12001..23999.
pub const FULL_BLOCK_A: i32 = 1 << 4;
/// The other diagonal wall: a dir-3 boundary, or a landscape diagonal of 1..11999.
pub const FULL_BLOCK_B: i32 = 1 << 5;
/// A solid block: def-type 1 scenery, a blocking ground overlay, or no landscape at all.
pub const FULL_BLOCK_C: i32 = 1 << 6;
pub const FULL_BLOCK: i32 = FULL_BLOCK_A | FULL_BLOCK_B | FULL_BLOCK_C;
/// Set only by an overlay: a projectile passes over the tile, as over a
/// [`projectile_allowed`](CollisionMap::projectile_allowed) one, because of a projectile-clip scenery the server
/// spawned there.
pub const PROJECTILE_PASS: i32 = 1 << 7;

/// The server's `Constants.objectsProjectileClipAllowed`, compared ignoring case (Constants.java:93 at df86308af).
const PROJECTILE_CLIP_ALLOWED_NAMES: [&str; 23] = [
    "gravestone",
    "sign",
    "broken pillar",
    "bone",
    "animalskull",
    "skull",
    "egg",
    "eggs",
    "ladder",
    "torch",
    "rock",
    "treestump",
    "railing",
    "railings",
    "gate",
    "fence",
    "table",
    "smashed chair",
    "smashed table",
    "longtable",
    "wooden gate",
    "metal gate",
    "chair",
];

/// Landscape wall values (def id + 1) a projectile passes over (WorldLoader.java:26 at df86308af).
const PROJECTILE_CLIP_ALLOWED_WALL_IDS: [i32; 8] = [5, 6, 14, 42, 63, 128, 229, 230];

/// The server's region and landscape sector edge (Constants.java:77 at df86308af).
pub const REGION_SIZE: i32 = 48;
/// The landscape sections the server loads on each floor: x 48..68, y 37..56 (WorldLoader.java:527 at df86308af).
pub const LOAD_REGION_X_FROM: i32 = 48;
pub const LOAD_REGION_X_TO: i32 = 68;
pub const LOAD_REGION_Y_FROM: i32 = 37;
pub const LOAD_REGION_Y_TO: i32 = 56;
pub const REGIONS_X: i32 = LOAD_REGION_X_TO - LOAD_REGION_X_FROM + 1;
pub const FLOOR_COUNT: i32 = 4;
/// The y distance between floors. A floor's last section row runs 16 tiles past it, into the next floor's rows, on
/// the server too (WorldLoader.java:528 at df86308af).
pub const FLOOR_HEIGHT: i32 = 944;
pub const WIDTH: i32 = REGIONS_X * REGION_SIZE;
pub const HEIGHT: i32 = FLOOR_COUNT * FLOOR_HEIGHT;
const TILES: usize = (WIDTH * HEIGHT) as usize;

/// The radius a melee-shaped mob action reaches: talk, command, use on an NPC, and an attack at the
/// `pvm_catching_distance` and `pvp_catching_distance` uranium.conf sets (NpcTalkTo.java:41 and uranium.conf:88 at
/// df86308af).
pub const MOB_REACH_RADIUS: i32 = 1;

/// How far a spell reaches a mob, in tiles of truncated pythagoras (SpellHandler.java:1378 at df86308af).
pub const SPELL_RANGE: i32 = 4;

pub struct CollisionMap {
    flags: Vec<u8>,
    /// The part of `flags` the static locs contributed: what a live view replaces. Terrain, landscape walls and seams
    /// are not in it; the server never streams them.
    object_flags: Vec<u8>,
    projectile_allowed: Vec<bool>,
    components: Vec<u16>,
    /// Per tile, the `can_step` answer for each of the 8 neighbours with no overlay and no mob, bit `step_bit(dx, dy)`.
    static_steps: Vec<u8>,
    component_count: i32,
    static_loc_index: StaticLocIndex,
    object_defs: ObjectDefs,
    ground_texture: Vec<u8>,
    ground_overlay: Vec<u8>,
    roof_texture: Vec<u8>,
}

/// A map's planes, each [`WIDTH`] x [`HEIGHT`], row by row: what [`CollisionMap::restore`] rebuilds a map from
/// (`CollisionMap.Planes`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planes {
    pub flags: Vec<u8>,
    pub object_flags: Vec<u8>,
    pub projectile_allowed: Vec<bool>,
    pub components: Vec<u16>,
    pub component_count: i32,
    pub static_steps: Vec<u8>,
    pub ground_texture: Vec<u8>,
    pub ground_overlay: Vec<u8>,
    pub roof_texture: Vec<u8>,
}

/// A map's planes as it holds them, borrowed: [`CollisionMap::planes`].
#[derive(Clone, Copy, Debug)]
pub struct PlanesRef<'a> {
    pub flags: &'a [u8],
    pub object_flags: &'a [u8],
    pub projectile_allowed: &'a [bool],
    pub components: &'a [u16],
    pub component_count: i32,
    pub static_steps: &'a [u8],
    pub ground_texture: &'a [u8],
    pub ground_overlay: &'a [u8],
    pub roof_texture: &'a [u8],
}

impl CollisionMap {
    /// This map's planes: the live arrays, not copies.
    pub fn planes(&self) -> PlanesRef<'_> {
        PlanesRef {
            flags: &self.flags,
            object_flags: &self.object_flags,
            projectile_allowed: &self.projectile_allowed,
            components: &self.components,
            component_count: self.component_count,
            static_steps: &self.static_steps,
            ground_texture: &self.ground_texture,
            ground_overlay: &self.ground_overlay,
            roof_texture: &self.roof_texture,
        }
    }

    /// A map rebuilt from the `planes` of one ([`CollisionMap::planes`]) and the static locs it was built with, which
    /// its loc index is built from again. An error when a plane is not [`WIDTH`] x [`HEIGHT`], as Java throws.
    pub fn restore(
        planes: Planes,
        scenery: &[scenery_locs::Loc],
        object_defs: &ObjectDefs,
        boundaries: &[boundary_locs::Loc],
        door_defs: &DoorDefs,
    ) -> Result<CollisionMap, String> {
        let p = planes;
        if p.flags.len() != TILES
            || p.object_flags.len() != TILES
            || p.projectile_allowed.len() != TILES
            || p.components.len() != TILES
            || p.static_steps.len() != TILES
            || p.ground_texture.len() != TILES
            || p.ground_overlay.len() != TILES
            || p.roof_texture.len() != TILES
        {
            return Err(format!("planes are not {WIDTH}x{HEIGHT}"));
        }
        Ok(CollisionMap {
            flags: p.flags,
            object_flags: p.object_flags,
            projectile_allowed: p.projectile_allowed,
            components: p.components,
            static_steps: p.static_steps,
            component_count: p.component_count,
            static_loc_index: StaticLocIndex::build(scenery, object_defs, boundaries, door_defs),
            object_defs: object_defs.clone(),
            ground_texture: p.ground_texture,
            ground_overlay: p.ground_overlay,
            roof_texture: p.roof_texture,
        })
    }

    /// The landscape's sectors, then the static locs' collision and projectile clip. A tile with no sector stays fully
    /// blocked, as on the server.
    pub fn new(
        landscape: &LandscapeSource,
        door_defs: &DoorDefs,
        tile_defs: &TileDefs,
        scenery: &[scenery_locs::Loc],
        object_defs: &ObjectDefs,
        boundaries: &[boundary_locs::Loc],
    ) -> io::Result<CollisionMap> {
        let mut m = CollisionMap {
            flags: vec![FULL_BLOCK_C as u8; TILES],
            object_flags: vec![0; TILES],
            projectile_allowed: vec![false; TILES],
            components: vec![0; TILES],
            static_steps: vec![0; TILES],
            component_count: 0,
            static_loc_index: StaticLocIndex::default(),
            object_defs: object_defs.clone(),
            ground_texture: vec![0; TILES],
            ground_overlay: vec![0; TILES],
            roof_texture: vec![0; TILES],
        };
        for floor in 0..FLOOR_COUNT {
            for rx in LOAD_REGION_X_FROM..=LOAD_REGION_X_TO {
                for ry in LOAD_REGION_Y_FROM..=LOAD_REGION_Y_TO {
                    let Some(s) = landscape.sector(floor, rx, ry)? else { continue };
                    let base_x = (rx - LOAD_REGION_X_FROM) * REGION_SIZE;
                    let base_y = (ry - LOAD_REGION_Y_FROM) * REGION_SIZE + floor * FLOOR_HEIGHT;
                    for x in 0..REGION_SIZE {
                        for y in 0..REGION_SIZE {
                            let (bx, by) = (base_x + x, base_y + y);
                            if !in_bounds(bx, by) {
                                continue;
                            }
                            let idx = (x * REGION_SIZE + y) as usize;
                            m.stamp_tile(
                                bx,
                                by,
                                Tile {
                                    texture: s.ground_texture[idx],
                                    overlay: s.ground_overlay[idx],
                                    roof: s.roof_texture[idx],
                                    horizontal_wall: i32::from(s.horizontal_wall[idx]),
                                    vertical_wall: i32::from(s.vertical_wall[idx]),
                                    diagonal_walls: s.diagonal_walls[idx],
                                },
                                door_defs,
                                tile_defs,
                            );
                        }
                    }
                }
            }
        }
        m.static_loc_index = StaticLocIndex::build(scenery, object_defs, boundaries, door_defs);
        let (flags, object_flags) = (&mut m.flags, &mut m.object_flags);
        m.static_loc_index.for_each_contribution(|x, y, mask| {
            let idx = (y * WIDTH + x) as usize;
            flags[idx] |= mask as u8;
            object_flags[idx] |= mask as u8;
        });
        log::info(LOG, || {
            format!(
                "stamped {}/{} scenery and {}/{} boundary locs into collision map",
                m.static_loc_index.stamped_scenery_count(),
                m.static_loc_index.scenery_count(),
                m.static_loc_index.stamped_boundary_count(),
                m.static_loc_index.boundary_count()
            )
        });
        let clip = m.apply_scenery_projectile_clip(scenery, object_defs);
        log::info(LOG, || format!("stamped {clip} scenery projectile-clip tiles into collision map"));
        let clip = m.apply_boundary_projectile_clip(boundaries, door_defs);
        log::info(LOG, || format!("stamped {clip} boundary projectile-clip tiles into collision map"));
        m.seal_floor_seams();
        let steps_start = Instant::now();
        m.build_static_steps();
        log::info(LOG, || format!("baked static steps in {}ms", steps_start.elapsed().as_millis()));
        m.compute_components();
        Ok(m)
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        in_bounds(x, y)
    }

    pub fn width(&self) -> i32 {
        WIDTH
    }

    pub fn height(&self) -> i32 {
        HEIGHT
    }

    /// The tile's flag byte as built; [`FULL_BLOCK`] off the map.
    pub fn flags(&self, x: i32, y: i32) -> i32 {
        if !in_bounds(x, y) {
            return FULL_BLOCK;
        }
        i32::from(self.flags[(y * WIDTH + x) as usize])
    }

    /// The tile's flag byte read through `overlay`. In a chunk the overlay [is live](LocalOverlay::is_live) for, the
    /// stream replaces the static locs' collision, so a loc the server removed reads gone; elsewhere the overlay only
    /// adds. Terrain, landscape walls and floor seams stand either way. No overlay reads the map as built.
    pub fn flags_through(&self, x: i32, y: i32, overlay: Option<&dyn LocalOverlay>) -> i32 {
        let f = self.flags(x, y);
        let Some(overlay) = overlay else { return f };
        if overlay.is_live(x, y) {
            return (f & !self.object_flags(x, y)) | overlay.flags(x, y);
        }
        f | overlay.flags(x, y)
    }

    /// The part of [`flags`](Self::flags) the static locs contributed; 0 off the map.
    pub fn object_flags(&self, x: i32, y: i32) -> i32 {
        if !in_bounds(x, y) {
            return 0;
        }
        i32::from(self.object_flags[(y * WIDTH + x) as usize])
    }

    pub fn fully_blocked(&self, x: i32, y: i32) -> bool {
        self.flags(x, y) & FULL_BLOCK != 0
    }

    pub fn fully_blocked_through(&self, x: i32, y: i32, overlay: Option<&dyn LocalOverlay>) -> bool {
        self.flags_through(x, y, overlay) & FULL_BLOCK != 0
    }

    /// Whether a projectile passes over the tile, though it may block walking: the server's
    /// `TileValue.projectileAllowed` as the world loads (TileValue.java:12 at df86308af). False off the map.
    pub fn projectile_allowed(&self, x: i32, y: i32) -> bool {
        in_bounds(x, y) && self.projectile_allowed[(y * WIDTH + x) as usize]
    }

    pub fn check_adjacent(&self, fx: i32, fy: i32, tx: i32, ty: i32) -> bool {
        self.check_adjacent_through(fx, fy, tx, ty, None, None)
    }

    /// Whether a mob may walk from `(fx, fy)` to the neighbouring `(tx, ty)`: the server's per-step walk test
    /// (PathValidation.java:523 at df86308af). False for a tile that is not a neighbour, or off the map; `mob` none
    /// for no mob blocking.
    pub fn check_adjacent_through(
        &self,
        fx: i32,
        fy: i32,
        tx: i32,
        ty: i32,
        overlay: Option<&dyn LocalOverlay>,
        mob: Option<&dyn TileOccupancy>,
    ) -> bool {
        if !in_bounds(tx, ty) || self.fully_blocked_through(tx, ty, overlay) {
            return false;
        }
        let dx = tx.wrapping_sub(fx);
        let dy = ty.wrapping_sub(fy);
        let from = self.flags_through(fx, fy, overlay);
        if dy == 0 || dx == 0 {
            if mob.is_some_and(|m| m.blocked_at(tx, ty)) {
                return false;
            }
            if dy == 0 {
                if dx == 1 {
                    return from & WALL_WEST == 0;
                }
                if dx == -1 {
                    return from & WALL_EAST == 0;
                }
                return false;
            }
            if dy == 1 {
                return from & WALL_SOUTH == 0;
            }
            if dy == -1 {
                return from & WALL_NORTH == 0;
            }
            return false;
        }
        if !(-1..=1).contains(&dx) || !(-1..=1).contains(&dy) {
            return false;
        }
        self.can_step_diagonal(fx, fy, tx, ty, from, overlay, mob)
    }

    /// Whether `(fx, fy)` to `(tx, ty)` is one step, taken in one tick: [`check_adjacent`](Self::check_adjacent)
    /// allows it and, for a diagonal, both flanks are open or both shut. With one flank open the server's path builder
    /// walks that flank first, so the diagonal takes two steps (Path.java:102 at df86308af).
    pub fn can_step_through(
        &self,
        fx: i32,
        fy: i32,
        tx: i32,
        ty: i32,
        overlay: Option<&dyn LocalOverlay>,
        mob: Option<&dyn TileOccupancy>,
    ) -> bool {
        let dx = tx.wrapping_sub(fx);
        let dy = ty.wrapping_sub(fy);
        if mob.is_none()
            && in_bounds(fx, fy)
            && (dx | dy) != 0
            && (-1..=1).contains(&dx)
            && (-1..=1).contains(&dy)
            && overlay.is_none_or(|o| o.agrees_around(self, fx, fy))
        {
            // Nothing here differs from the map as built, so the precomputed answer holds.
            return self.static_steps[(fy * WIDTH + fx) as usize] & (1 << step_bit(dx, dy)) != 0;
        }
        self.can_step_by_rule(fx, fy, tx, ty, overlay, mob)
    }

    fn can_step_by_rule(
        &self,
        fx: i32,
        fy: i32,
        tx: i32,
        ty: i32,
        overlay: Option<&dyn LocalOverlay>,
        mob: Option<&dyn TileOccupancy>,
    ) -> bool {
        if !self.check_adjacent_through(fx, fy, tx, ty, overlay, mob) {
            return false;
        }
        if fx == tx || fy == ty {
            return true;
        }
        let flank_x = self.check_adjacent_through(fx, fy, tx, fy, overlay, mob);
        let flank_y = self.check_adjacent_through(fx, fy, fx, ty, overlay, mob);
        flank_x == flank_y
    }

    /// The [`can_step`](Self::can_step) answers with no overlay and no mob: one byte per tile, indexed
    /// `y * WIDTH + x`, with bit `(dy + 1) * 3 + dx + 1`, less one past the centre, set when the step `(dx, dy)` is
    /// legal.
    pub fn static_steps(&self) -> &[u8] {
        &self.static_steps
    }

    fn build_static_steps(&mut self) {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let mut bits = 0u8;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if (dx | dy) != 0 && self.can_step_by_rule(x, y, x + dx, y + dy, None, None) {
                            bits |= 1 << step_bit(dx, dy);
                        }
                    }
                }
                self.static_steps[(y * WIDTH + x) as usize] = bits;
            }
        }
    }

    pub fn can_step(&self, fx: i32, fy: i32, tx: i32, ty: i32) -> bool {
        self.can_step_through(fx, fy, tx, ty, None, None)
    }

    /// Whether a melee-shaped action from `(fx, fy)` lands on a mob at `(tx, ty)`: within [`MOB_REACH_RADIUS`] and a
    /// clear adjacent line. A diagonal passes one flank blocked by solid scenery, but not two. `(fx, fy)` is the tile
    /// the server tests: the player's next tile while walking (WalkToMobAction.java:36 at df86308af).
    pub fn can_reach_mob(&self, fx: i32, fy: i32, tx: i32, ty: i32, overlay: Option<&dyn LocalOverlay>) -> bool {
        Point::pythagoras(fx, fy, tx, ty) <= MOB_REACH_RADIUS
            && self.check_adjacent_distance(fx, fy, tx, ty, true, false, overlay)
    }

    /// Whether a stopped player on `(px, py)` reaches block scenery covering the inclusive rect: standing in it, or on
    /// a neighbour whose walls toward it are clear. Walls only, no full blocks. An empty rect (`min_x > max_x`) is
    /// reached from nowhere (Mob.java:238 and Mob.java:257 at df86308af).
    #[allow(clippy::too_many_arguments, clippy::int_plus_one)] // Mob.canReach's clauses as the server writes them.
    pub fn can_reach_scenery(
        &self,
        px: i32,
        py: i32,
        min_x: i32,
        max_x: i32,
        min_y: i32,
        max_y: i32,
        overlay: Option<&dyn LocalOverlay>,
    ) -> bool {
        if px >= min_x && px <= max_x && py >= min_y && py <= max_y {
            return true;
        }
        if min_x <= px - 1
            && max_x >= px - 1
            && min_y <= py
            && max_y >= py
            && self.flags_through(px - 1, py, overlay) & WALL_WEST == 0
        {
            return true;
        }
        if px + 1 >= min_x
            && px + 1 <= max_x
            && min_y <= py
            && max_y >= py
            && self.flags_through(px + 1, py, overlay) & WALL_EAST == 0
        {
            return true;
        }
        if min_x <= px
            && max_x >= px
            && py - 1 >= min_y
            && max_y >= py - 1
            && self.flags_through(px, py - 1, overlay) & WALL_SOUTH == 0
        {
            return true;
        }
        if min_x <= px
            && px <= max_x
            && min_y <= py + 1
            && max_y >= py + 1
            && self.flags_through(px, py + 1, overlay) & WALL_NORTH == 0
        {
            return true;
        }
        if min_x <= px - 1
            && max_x >= px - 1
            && min_y <= py - 1
            && max_y >= py - 1
            && self.flags_through(px - 1, py - 1, overlay) & (WALL_SOUTH | WALL_WEST) == 0
        {
            return true;
        }
        if px + 1 >= min_x
            && px + 1 <= max_x
            && py - 1 >= min_y
            && max_y >= py - 1
            && self.flags_through(px + 1, py - 1, overlay) & (WALL_SOUTH | WALL_EAST) == 0
        {
            return true;
        }
        if min_x <= px - 1
            && max_x >= px - 1
            && min_y <= py + 1
            && max_y >= py + 1
            && self.flags_through(px - 1, py + 1, overlay) & (WALL_NORTH | WALL_WEST) == 0
        {
            return true;
        }
        if px + 1 >= min_x
            && px + 1 <= max_x
            && py + 1 >= min_y
            && max_y >= py + 1
            && self.flags_through(px + 1, py + 1, overlay) & (WALL_NORTH | WALL_EAST) == 0
        {
            return true;
        }
        false
    }

    /// Whether a projectile's line from one tile to another is clear, stepping toward the target one tile at a time.
    /// Unlike walking, a [`projectile_allowed`](Self::projectile_allowed) or [`PROJECTILE_PASS`] tile never blocks. A
    /// closed door does, so pass the door-honest layer. True for one tile (PathValidation.java:35 at df86308af).
    pub fn check_path(
        &self,
        from_x: i32,
        from_y: i32,
        to_x: i32,
        to_y: i32,
        overlay: Option<&dyn LocalOverlay>,
    ) -> bool {
        let (mut cur_x, mut cur_y) = (from_x, from_y);
        let mut diff_x = to_x - from_x;
        let mut diff_y = to_y - from_y;
        let max = diff_x.abs().max(diff_y.abs());
        for _ in 0..max {
            if diff_x > 0 {
                diff_x -= 1;
            } else if diff_x < 0 {
                diff_x += 1;
            }
            if diff_y > 0 {
                diff_y -= 1;
            } else if diff_y < 0 {
                diff_y += 1;
            }
            let next_x = to_x - diff_x;
            let next_y = to_y - diff_y;
            if !self.check_adjacent_distance(cur_x, cur_y, next_x, next_y, false, true, overlay) {
                return false;
            }
            cur_x = next_x;
            cur_y = next_y;
        }
        true
    }

    /// The tile's walking component as built: tiles sharing an id connect by walking alone. Ids run from 1; 0 is a
    /// fully blocked tile or off the map.
    pub fn component_id(&self, x: i32, y: i32) -> i32 {
        if !in_bounds(x, y) {
            return 0;
        }
        i32::from(self.components[(y * WIDTH + x) as usize])
    }

    pub fn component_count(&self) -> i32 {
        self.component_count
    }

    pub fn static_loc_index(&self) -> &StaticLocIndex {
        &self.static_loc_index
    }

    /// The scenery def for `id`, or none when the id is unknown.
    pub fn object_def(&self, id: i32) -> Option<&ObjectDef> {
        self.object_defs.get(id)
    }

    /// Whether the server accepts an action on `t` from `(fx, fy)`. The server has no one reach: each target kind has
    /// its own test, and this dispatches to the one `t`'s kind uses.
    pub fn can_engage(&self, fx: i32, fy: i32, t: &dyn Targetable, overlay: Option<&dyn LocalOverlay>) -> bool {
        match t.kind() {
            Kind::Npc | Kind::Player => self.can_reach_mob(fx, fy, t.x(), t.z(), overlay),
            Kind::PlayerTrade => self.within_trade_range(fx, fy, t.x(), t.z(), overlay),
            Kind::PlayerUse => {
                self.can_reach_mob(fx, fy, t.x(), t.z(), overlay)
                    && self.can_reach_player(fx, fy, t.x(), t.z(), overlay)
            }
            Kind::NpcSpawn => self.reaches_mob_in_place(fx, fy, t.x(), t.z(), overlay),
            Kind::Scenery => self.at_scenery(fx, fy, t.id(), t.x(), t.z(), t.dir(), overlay),
            Kind::Boundary => CollisionMap::at_boundary(fx, fy, t.x(), t.z(), t.dir()),
            Kind::Ground => self.can_take_ground_item(fx, fy, t.x(), t.z(), overlay),
        }
    }

    /// Whether a trade request between the two tiles carries: within [`TRADE_RANGE`] tiles on each axis and a clear
    /// [`check_path`](Self::check_path) line both ways, since each player's side tests from its own tile
    /// (PlayerTradeHandler.java:98 and Entity.java:62 at df86308af).
    pub fn within_trade_range(&self, fx: i32, fy: i32, tx: i32, ty: i32, overlay: Option<&dyn LocalOverlay>) -> bool {
        Point::chebyshev(fx, fy, tx, ty) <= TRADE_RANGE
            && self.check_path(fx, fy, tx, ty, overlay)
            && self.check_path(tx, ty, fx, fy, overlay)
    }

    /// [`can_reach_mob`](Self::can_reach_mob), less the diagonals with exactly one open flank: from one of those the
    /// server's path builder steps onto the open flank first, so the action lands from there (Path.java:127 at
    /// df86308af).
    pub fn reaches_mob_in_place(&self, fx: i32, fy: i32, tx: i32, ty: i32, overlay: Option<&dyn LocalOverlay>) -> bool {
        if !self.can_reach_mob(fx, fy, tx, ty, overlay) {
            return false;
        }
        let dx = tx - fx;
        let dy = ty - fy;
        if dx == 0 || dy == 0 {
            return true;
        }
        self.check_adjacent_through(fx, fy, tx, fy, overlay, None)
            == self.check_adjacent_through(fx, fy, fx, ty, overlay, None)
    }

    /// Whether a stopped player on `(px, py)` reaches scenery `id` placed at `(x, z)` facing `dir`. Wall-type scenery
    /// (def type 2 or 3) is reached from any tile of its boundary, with no collision read; other scenery by
    /// [`can_reach_scenery`](Self::can_reach_scenery), and runecraft altars from further out. An unknown id is a 1x1
    /// block (Mob.java:197 at df86308af).
    #[allow(clippy::too_many_arguments)]
    pub fn at_scenery(
        &self,
        px: i32,
        py: i32,
        id: i32,
        x: i32,
        z: i32,
        dir: i32,
        overlay: Option<&dyn LocalOverlay>,
    ) -> bool {
        let def = self.object_def(id);
        let b = scenery_bounds(def, x, z, dir);
        if is_wall_scenery(def) {
            return b.contains(px, py);
        }
        self.can_reach_scenery(px, py, b.min_x, b.max_x, b.min_y, b.max_y, overlay) || close_spec_object(px, py, id, b)
    }

    /// Whether a player on `(px, py)` reaches a boundary at `(x, z)`: from either tile of its edge, or the 3x3 around
    /// it for a diagonal, with no collision read (GameObject.java:86 at df86308af).
    pub fn at_boundary(px: i32, py: i32, x: i32, z: i32, dir: i32) -> bool {
        boundary_bounds(x, z, dir).contains(px, py)
    }

    /// Whether a take from `(px, py)` picks up an item on `(tx, ty)`: from the item's tile, or a neighbour when static
    /// scenery has its origin there; from the same server region; and with the item reachable. A player in combat or a
    /// blocking NPC on the item's tile also widens the server's reach; neither is modelled (GroundItemTake.java:51 at
    /// df86308af).
    pub fn can_take_ground_item(&self, px: i32, py: i32, tx: i32, ty: i32, overlay: Option<&dyn LocalOverlay>) -> bool {
        let radius = if self.static_loc_index.has_scenery_at(tx, ty) { 1 } else { 0 };
        Point::pythagoras(px, py, tx, ty) <= radius
            && CollisionMap::same_server_region(px, py, tx, ty)
            && self.can_reach_ground_item(px, py, tx, ty, overlay)
    }

    /// Whether two tiles lie in one of the server's 48x48 regions, as a ground-item action looks the item up in the
    /// player's own region (RegionManager.java:198 at df86308af).
    pub fn same_server_region(ax: i32, ay: i32, bx: i32, by: i32) -> bool {
        ax / REGION_SIZE == bx / REGION_SIZE && ay / REGION_SIZE == by / REGION_SIZE
    }

    /// Every tile a player can stand on from which [`can_engage`](Self::can_engage) accepts `t`, except the tile an
    /// NPC or player target stands on.
    pub fn engage_tiles(&self, t: &dyn Targetable, overlay: Option<&dyn LocalOverlay>) -> Vec<Point> {
        let window = match t.kind() {
            Kind::Scenery => {
                let b = scenery_bounds(self.object_def(t.id()), t.x(), t.z(), t.dir());
                let m = close_spec_reach(t.id());
                Bounds { min_x: b.min_x - m, min_y: b.min_y - m, max_x: b.max_x + m, max_y: b.max_y + m }
            }
            Kind::Boundary => boundary_bounds(t.x(), t.z(), t.dir()),
            Kind::Npc | Kind::Player | Kind::PlayerUse | Kind::NpcSpawn | Kind::Ground => {
                Bounds { min_x: t.x() - 1, min_y: t.z() - 1, max_x: t.x() + 1, max_y: t.z() + 1 }
            }
            Kind::PlayerTrade => Bounds {
                min_x: t.x() - TRADE_RANGE,
                min_y: t.z() - TRADE_RANGE,
                max_x: t.x() + TRADE_RANGE,
                max_y: t.z() + TRADE_RANGE,
            },
        };
        let mob = matches!(t.kind(), Kind::Npc | Kind::Player | Kind::PlayerUse);
        let mut out = Vec::new();
        for y in window.min_y..=window.max_y {
            for x in window.min_x..=window.max_x {
                if mob && x == t.x() && y == t.z() {
                    continue;
                }
                if in_bounds(x, y) && !self.fully_blocked_through(x, y, overlay) && self.can_engage(x, y, t, overlay) {
                    out.push(Point::of(x, y));
                }
            }
        }
        out
    }

    /// Every tile a player can stand on from which [`can_reach_scenery`](Self::can_reach_scenery) reaches `footprint`.
    pub fn engage_tiles_around(&self, footprint: Rect, overlay: Option<&dyn LocalOverlay>) -> Vec<Point> {
        let mut out = Vec::new();
        for ny in footprint.min_y - 1..=footprint.max_y + 1 {
            for nx in footprint.min_x - 1..=footprint.max_x + 1 {
                if in_bounds(nx, ny)
                    && !self.fully_blocked_through(nx, ny, overlay)
                    && self.can_reach_scenery(
                        nx,
                        ny,
                        footprint.min_x,
                        footprint.max_x,
                        footprint.min_y,
                        footprint.max_y,
                        overlay,
                    )
                {
                    out.push(Point::of(nx, ny));
                }
            }
        }
        out
    }

    /// Whether a ranged attack or spell at `(tx, ty)` is taken from `(fx, fy)`: within `range` tiles of truncated
    /// pythagoras, and a clear [`check_path`](Self::check_path) line.
    pub fn resolves_from(
        &self,
        fx: i32,
        fy: i32,
        tx: i32,
        ty: i32,
        range: i32,
        overlay: Option<&dyn LocalOverlay>,
    ) -> bool {
        Point::pythagoras(fx, fy, tx, ty) <= range && self.check_path(fx, fy, tx, ty, overlay)
    }

    /// Every tile a player can stand on that [`resolves_from`](Self::resolves_from) accepts for `(tx, ty)`.
    pub fn range_tiles(&self, tx: i32, ty: i32, range: i32, overlay: Option<&dyn LocalOverlay>) -> Vec<Point> {
        let mut out = Vec::new();
        for y in ty - range..=ty + range {
            for x in tx - range..=tx + range {
                if in_bounds(x, y)
                    && !self.fully_blocked_through(x, y, overlay)
                    && self.resolves_from(x, y, tx, ty, range, overlay)
                {
                    out.push(Point::of(x, y));
                }
            }
        }
        out
    }

    /// The [`engage_tiles`](Self::engage_tiles) tile fewest steps from `(fx, fy)`, walking on the walk layer, or none
    /// when none is reachable within 24 tiles of the start and those tiles.
    pub fn closest_engage_tile(&self, fx: i32, fy: i32, t: &dyn Targetable, o: &dyn Overlays) -> Option<Point> {
        let goals = self.engage_tiles(t, o.los_overlay());
        let walk = o.walk_overlay();
        if goals.is_empty() {
            return None;
        }
        let (mut g_min_x, mut g_max_x, mut g_min_y, mut g_max_y) = (fx, fx, fy, fy);
        for g in &goals {
            g_min_x = g_min_x.min(g.x);
            g_max_x = g_max_x.max(g.x);
            g_min_y = g_min_y.min(g.y);
            g_max_y = g_max_y.max(g.y);
        }
        let x_min = g_min_x - 24;
        let x_max = g_max_x + 24;
        let y_min = g_min_y - 24;
        let y_max = g_max_y + 24;
        let width = x_max - x_min + 1;
        let height = y_max - y_min + 1;
        if i64::from(width) * i64::from(height) > 4 * 64 * 64 {
            return None;
        }
        let cells = (width * height) as usize;
        let mut goal = vec![false; cells];
        for g in &goals {
            if g.x >= x_min && g.x <= x_max && g.y >= y_min && g.y <= y_max {
                goal[((g.y - y_min) * width + (g.x - x_min)) as usize] = true;
            }
        }
        let start = ((fy - y_min) * width + (fx - x_min)) as usize;
        if goal[start] {
            return Some(Point::of(fx, fy));
        }
        let mut seen = vec![false; cells];
        let mut queue = vec![0usize; cells];
        let (mut qh, mut qt) = (0, 0);
        seen[start] = true;
        queue[qt] = start;
        qt += 1;
        while qh < qt {
            let cur = queue[qh] as i32;
            qh += 1;
            let cx = x_min + cur % width;
            let cy = y_min + cur / width;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if nx < x_min || ny < y_min || nx > x_max || ny > y_max {
                        continue;
                    }
                    let n_idx = ((ny - y_min) * width + (nx - x_min)) as usize;
                    if seen[n_idx] || !self.can_step_through(cx, cy, nx, ny, walk, None) {
                        continue;
                    }
                    if goal[n_idx] {
                        return Some(Point::of(nx, ny));
                    }
                    seen[n_idx] = true;
                    queue[qt] = n_idx;
                    qt += 1;
                }
            }
        }
        None
    }

    fn can_reach_ground_item(&self, px: i32, py: i32, ex: i32, ey: i32, overlay: Option<&dyn LocalOverlay>) -> bool {
        self.can_reach_entity(px, py, ex, ey, true, overlay)
    }

    pub fn can_reach_player(&self, px: i32, py: i32, ex: i32, ey: i32, overlay: Option<&dyn LocalOverlay>) -> bool {
        self.can_reach_entity(px, py, ex, ey, false, overlay)
    }

    /// `Mob.canReach(Entity)`: walks `Mob.nextStep` greedily to the target, clause for clause, including the second
    /// refusal's `myYBlocked` where `newYBlocked` would read more naturally (Mob.java:282 at df86308af).
    fn can_reach_entity(
        &self,
        px: i32,
        py: i32,
        ex: i32,
        ey: i32,
        ground_item: bool,
        overlay: Option<&dyn LocalOverlay>,
    ) -> bool {
        let (mut x, mut y) = (px, py);
        while x != ex || y != ey {
            let (mut new_x, mut new_y) = (x, y);
            let (mut my_x_blocked, mut my_y_blocked) = (false, false);
            let (mut new_x_blocked, mut new_y_blocked) = (false, false);
            if x > ex {
                my_x_blocked = self.entity_step_blocked(x - 1, y, WALL_WEST, ex, ey, ground_item, overlay);
                new_x = x - 1;
            } else if x < ex {
                my_x_blocked = self.entity_step_blocked(x + 1, y, WALL_EAST, ex, ey, ground_item, overlay);
                new_x = x + 1;
            }
            if y > ey {
                my_y_blocked = self.entity_step_blocked(x, y - 1, WALL_SOUTH, ex, ey, ground_item, overlay);
                new_y = y - 1;
            } else if y < ey {
                my_y_blocked = self.entity_step_blocked(x, y + 1, WALL_NORTH, ex, ey, ground_item, overlay);
                new_y = y + 1;
            }
            if (my_x_blocked && my_y_blocked) || (my_x_blocked && y == new_y) || (my_y_blocked && x == new_x) {
                return false;
            }
            if new_x > x {
                new_x_blocked = self.entity_step_blocked(new_x, new_y, WALL_EAST, ex, ey, ground_item, overlay);
            } else if new_x < x {
                new_x_blocked = self.entity_step_blocked(new_x, new_y, WALL_WEST, ex, ey, ground_item, overlay);
            }
            if new_y > y {
                new_y_blocked = self.entity_step_blocked(new_x, new_y, WALL_NORTH, ex, ey, ground_item, overlay);
            } else if new_y < y {
                new_y_blocked = self.entity_step_blocked(new_x, new_y, WALL_SOUTH, ex, ey, ground_item, overlay);
            }
            if (new_x_blocked && new_y_blocked) || (new_x_blocked && y == new_y) || (my_y_blocked && x == new_x) {
                return false;
            }
            if (my_x_blocked && new_x_blocked) || (my_y_blocked && new_y_blocked) {
                return false;
            }
            x = new_x;
            y = new_y;
        }
        true
    }

    /// `Mob.isBlocking`: only a ground item exempts the full block of its own tile (Mob.java:351 at df86308af).
    #[allow(clippy::too_many_arguments)]
    fn entity_step_blocked(
        &self,
        x: i32,
        y: i32,
        bit: i32,
        ex: i32,
        ey: i32,
        ground_item: bool,
        overlay: Option<&dyn LocalOverlay>,
    ) -> bool {
        let v = self.flags_through(x, y, overlay);
        v & bit != 0
            || v & (FULL_BLOCK_A | FULL_BLOCK_B) != 0
            || (v & FULL_BLOCK_C != 0 && !(ground_item && x == ex && y == ey))
    }

    /// The landscape's ground texture byte for the tile; 0 off the map.
    pub fn ground_texture(&self, x: i32, abs_y: i32) -> i32 {
        if !in_bounds(x, abs_y) {
            return 0;
        }
        i32::from(self.ground_texture[(abs_y * WIDTH + x) as usize])
    }

    /// Whether the tile lies in one of the landscape's sectors. A tile of none has no ground, and only a sector's
    /// overlay or a loc ever fully blocks one that has.
    pub fn in_sector(&self, x: i32, abs_y: i32) -> bool {
        if !in_bounds(x, abs_y) {
            return false;
        }
        let idx = (abs_y * WIDTH + x) as usize;
        self.ground_overlay[idx] != 0
            || self.ground_texture[idx] != 0
            || (self.flags[idx] & !self.object_flags[idx] & FULL_BLOCK_C as u8) == 0
    }

    /// The tile's ground overlay, a 1-based tile def id, 0 for none or off the map; 250 reads as 2.
    pub fn ground_overlay(&self, x: i32, abs_y: i32) -> i32 {
        if !in_bounds(x, abs_y) {
            return 0;
        }
        i32::from(self.ground_overlay[(abs_y * WIDTH + x) as usize])
    }

    pub fn roof_texture(&self, x: i32, abs_y: i32) -> i32 {
        if !in_bounds(x, abs_y) {
            return 0;
        }
        i32::from(self.roof_texture[(abs_y * WIDTH + x) as usize])
    }

    /// One tile of `WorldLoader.loadSection`, except that a generic free door is not stamped (WorldLoader.java:362 at
    /// df86308af).
    fn stamp_tile(&mut self, bx: i32, by: i32, t: Tile, door_defs: &DoorDefs, tile_defs: &TileDefs) {
        let raw_overlay = t.overlay;
        // WorldLoader.java:380 at df86308af.
        let overlay = if raw_overlay == 250 { 2 } else { raw_overlay };
        let idx = (by * WIDTH + bx) as usize;
        self.flags[idx] = 0;
        self.ground_texture[idx] = t.texture;
        self.ground_overlay[idx] = overlay;
        self.roof_texture[idx] = t.roof;
        if overlay > 0 && tile_defs.object_type(i32::from(overlay) - 1) != 0 {
            self.or(bx, by, FULL_BLOCK_C);
        }
        if t.vertical_wall > 0 && door_defs.collides(t.vertical_wall - 1) {
            if !door_defs.is_generic_free_door(t.vertical_wall - 1) {
                self.or(bx, by, WALL_NORTH);
                if by > 0 {
                    self.or(bx, by - 1, WALL_SOUTH);
                }
            }
            if is_landscape_wall_projectile_pass(t.vertical_wall) {
                self.set_projectile_allowed(bx, by);
                self.set_projectile_allowed(bx, by - 1);
            }
        }
        if t.horizontal_wall > 0 && door_defs.collides(t.horizontal_wall - 1) {
            if !door_defs.is_generic_free_door(t.horizontal_wall - 1) {
                self.or(bx, by, WALL_EAST);
                if bx > 0 {
                    self.or(bx - 1, by, WALL_WEST);
                }
            }
            if is_landscape_wall_projectile_pass(t.horizontal_wall) {
                self.set_projectile_allowed(bx, by);
                self.set_projectile_allowed(bx - 1, by);
            }
        }
        let dw = t.diagonal_walls & 0xFFFF;
        if dw > 0 && dw < 12000 && door_defs.collides(dw - 1) {
            if !door_defs.is_generic_free_door(dw - 1) {
                self.or(bx, by, FULL_BLOCK_B);
            }
            if is_landscape_wall_projectile_pass(t.diagonal_walls & 0xFF) {
                self.set_projectile_allowed(bx, by);
            }
        }
        if dw > 12000 && dw < 24000 && door_defs.collides(dw - 12001) {
            if !door_defs.is_generic_free_door(dw - 12001) {
                self.or(bx, by, FULL_BLOCK_A);
            }
            if is_landscape_wall_projectile_pass(t.diagonal_walls & 0xFF) {
                self.set_projectile_allowed(bx, by);
            }
        }
        // The server tests the overlay it stored before turning 250 into 2 (WorldLoader.java:442 at df86308af).
        if raw_overlay == 2 || raw_overlay == 11 {
            self.set_projectile_allowed(bx, by);
        }
    }

    /// A floor's last sector row runs 16 tiles into the next floor's rows, so without a wall a walk could cross
    /// between floors.
    fn seal_floor_seams(&mut self) {
        for floor in 1..FLOOR_COUNT {
            let seam_y = floor * FLOOR_HEIGHT;
            for x in 0..WIDTH {
                self.or(x, seam_y, WALL_NORTH);
                self.or(x, seam_y - 1, WALL_SOUTH);
            }
        }
    }

    fn compute_components(&mut self) {
        let mut label: i32 = 0;
        let mut queue: Vec<i32> = Vec::with_capacity(1 << 16);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let idx = y * WIDTH + x;
                if self.components[idx as usize] != 0 {
                    continue;
                }
                if i32::from(self.flags[idx as usize]) & FULL_BLOCK != 0 {
                    continue;
                }
                label += 1;
                assert!(label <= 0xFFFF, "too many components for u16 storage");
                queue.clear();
                queue.push(idx);
                self.components[idx as usize] = label as u16;
                let mut head = 0;
                while head < queue.len() {
                    let cur = queue[head];
                    head += 1;
                    let cx = cur % WIDTH;
                    let cy = cur / WIDTH;
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let (nx, ny) = (cx + dx, cy + dy);
                            if !in_bounds(nx, ny) {
                                continue;
                            }
                            let nidx = ny * WIDTH + nx;
                            if self.components[nidx as usize] != 0 {
                                continue;
                            }
                            if !self.check_adjacent_through(cx, cy, nx, ny, None, None) {
                                continue;
                            }
                            self.components[nidx as usize] = label as u16;
                            queue.push(nidx);
                        }
                    }
                }
            }
        }
        self.component_count = label;
        log::info(LOG, || format!("collision-map: labelled {label} walking components"));
    }

    /// The projectile clip `World.registerGameObject` sets for static scenery (World.java:520 at df86308af).
    fn apply_scenery_projectile_clip(&mut self, scenery: &[scenery_locs::Loc], defs: &ObjectDefs) -> i32 {
        let mut stamped = 0;
        for loc in scenery {
            let Some(def) = defs.get(loc.id) else { continue };
            let object_type = def.typ;
            if (object_type != 1 && object_type != 2) || !is_scenery_projectile_clip_allowed(def) {
                continue;
            }
            let dir = loc.direction;
            let (w, h) = if dir != 0 && dir != 4 { (def.height, def.width) } else { (def.width, def.height) };
            let (dx, dy) = (loc.pos.x, loc.pos.y);
            for x in dx..dx.wrapping_add(w) {
                for y in dy..dy.wrapping_add(h) {
                    stamped += i32::from(self.set_projectile_allowed(x, y));
                    if object_type == 1 {
                        continue;
                    }
                    stamped += i32::from(self.set_projectile_allowed_toward(x, y, dir));
                }
            }
        }
        stamped
    }

    /// The projectile clip `World.registerGameObject` sets for a listed boundary of door type 1: its tile and the
    /// neighbour its direction names as a scenery direction (World.java:593 at df86308af).
    fn apply_boundary_projectile_clip(&mut self, boundaries: &[boundary_locs::Loc], door_defs: &DoorDefs) -> i32 {
        let mut stamped = 0;
        for b in boundaries {
            if door_defs.door_type(b.id) != 1 || !is_name_projectile_clip_allowed(door_defs.name(b.id)) {
                continue;
            }
            let (x, y) = (b.pos.x, b.pos.y);
            stamped += i32::from(self.set_projectile_allowed(x, y));
            stamped += i32::from(self.set_projectile_allowed_toward(x, y, b.direction));
        }
        stamped
    }

    /// The neighbour scenery direction `dir` names: 0 west, 2 north (y + 1), 4 east, 6 south.
    fn set_projectile_allowed_toward(&mut self, x: i32, y: i32, dir: i32) -> bool {
        match dir {
            0 => self.set_projectile_allowed(x - 1, y),
            2 => self.set_projectile_allowed(x, y + 1),
            4 => self.set_projectile_allowed(x + 1, y),
            6 => self.set_projectile_allowed(x, y - 1),
            _ => false,
        }
    }

    fn set_projectile_allowed(&mut self, x: i32, y: i32) -> bool {
        if !in_bounds(x, y) {
            return false;
        }
        let idx = (y * WIDTH + x) as usize;
        if self.projectile_allowed[idx] {
            return false;
        }
        self.projectile_allowed[idx] = true;
        true
    }

    fn or(&mut self, x: i32, y: i32, mask: i32) {
        self.flags[(y * WIDTH + x) as usize] |= mask as u8;
    }

    fn dest_blocked(&self, x: i32, y: i32, wall_bits: i32, overlay: Option<&dyn LocalOverlay>) -> bool {
        let v = self.flags_through(x, y, overlay);
        v & wall_bits != 0 || v & FULL_BLOCK != 0
    }

    /// The diagonal arm of `PathValidation.checkAdjacent` (PathValidation.java:523 at df86308af).
    #[allow(clippy::too_many_arguments)]
    fn can_step_diagonal(
        &self,
        fx: i32,
        fy: i32,
        tx: i32,
        ty: i32,
        from: i32,
        overlay: Option<&dyn LocalOverlay>,
        mob: Option<&dyn TileOccupancy>,
    ) -> bool {
        let (my_x, mut new_x) = if tx < fx {
            (from & WALL_EAST != 0, self.dest_blocked(fx - 1, fy, WALL_WEST, overlay) || occupied(mob, fx - 1, fy))
        } else {
            (from & WALL_WEST != 0, self.dest_blocked(fx + 1, fy, WALL_EAST, overlay) || occupied(mob, fx + 1, fy))
        };
        let (my_y, mut new_y) = if ty < fy {
            (from & WALL_NORTH != 0, self.dest_blocked(fx, fy - 1, WALL_SOUTH, overlay) || occupied(mob, fx, fy - 1))
        } else {
            (from & WALL_SOUTH != 0, self.dest_blocked(fx, fy + 1, WALL_NORTH, overlay) || occupied(mob, fx, fy + 1))
        };
        if my_x && my_y {
            return false;
        }
        if new_x && new_y {
            return false;
        }
        if (my_x && new_x) || (my_y && new_y) {
            return false;
        }
        new_x =
            self.dest_blocked(tx, ty, if tx > fx { WALL_EAST } else { WALL_WEST }, overlay) || occupied(mob, tx, ty);
        new_y =
            self.dest_blocked(tx, ty, if ty > fy { WALL_NORTH } else { WALL_SOUTH }, overlay) || occupied(mob, tx, ty);
        if new_x && new_y {
            return false;
        }
        if my_x && new_x {
            return false;
        }
        if my_y && new_y {
            return false;
        }
        let corner_bits =
            (if tx > fx { WALL_EAST } else { WALL_WEST }) | (if ty > fy { WALL_NORTH } else { WALL_SOUTH });
        if self.dest_blocked(tx, ty, corner_bits, overlay) {
            return false;
        }
        !self.diagonal_pass_through_blocked(fx, fy, tx, ty, overlay)
    }

    /// `PathValidation.checkDiagonalPassThroughCollisions`, reading the tiles the server reads: its north-west case
    /// reads `(x + 1, y + 1)` where the corner would be `(x + 1, y - 1)` (PathValidation.java:389 at df86308af).
    fn diagonal_pass_through_blocked(
        &self,
        x: i32,
        y: i32,
        xn: i32,
        yn: i32,
        overlay: Option<&dyn LocalOverlay>,
    ) -> bool {
        let f = |x: i32, y: i32| self.flags_through(x, y, overlay);
        if xn == x - 1 && yn == y - 1 {
            if f(x - 1, y) & (FULL_BLOCK_A | FULL_BLOCK_C) != 0 {
                if f(x, y - 1) & WALL_EAST != 0 {
                    return true;
                }
                if f(x - 1, y - 1) & WALL_WEST != 0 {
                    return true;
                }
            }
            if f(x, y - 1) & (FULL_BLOCK_A | FULL_BLOCK_C) != 0 {
                if f(x - 1, y) & WALL_NORTH != 0 {
                    return true;
                }
                return f(x - 1, y - 1) & WALL_SOUTH != 0;
            }
            return false;
        }
        if xn == x + 1 && yn == y - 1 {
            if f(x + 1, y) & (FULL_BLOCK_B | FULL_BLOCK_C) != 0 {
                if f(x, y - 1) & WALL_WEST != 0 {
                    return true;
                }
                if f(x + 1, y + 1) & WALL_EAST != 0 {
                    return true;
                }
            }
            if f(x, y - 1) & (FULL_BLOCK_B | FULL_BLOCK_C) != 0 {
                if f(x + 1, y) & WALL_NORTH != 0 {
                    return true;
                }
                return f(x + 1, y - 1) & WALL_SOUTH != 0;
            }
            return false;
        }
        if xn == x - 1 && yn == y + 1 {
            if f(x - 1, y) & (FULL_BLOCK_B | FULL_BLOCK_C) != 0 {
                if f(x, y + 1) & WALL_EAST != 0 {
                    return true;
                }
                if f(x - 1, y + 1) & WALL_WEST != 0 {
                    return true;
                }
            }
            if f(x, y + 1) & (FULL_BLOCK_B | FULL_BLOCK_C) != 0 {
                if f(x - 1, y) & WALL_SOUTH != 0 {
                    return true;
                }
                return f(x - 1, y + 1) & WALL_NORTH != 0;
            }
            return false;
        }
        if xn == x + 1 && yn == y + 1 {
            if f(x + 1, y) & (FULL_BLOCK_A | FULL_BLOCK_C) != 0 {
                if f(x, y + 1) & WALL_WEST != 0 {
                    return true;
                }
                if f(x + 1, y + 1) & WALL_EAST != 0 {
                    return true;
                }
            }
            if f(x, y + 1) & (FULL_BLOCK_A | FULL_BLOCK_C) != 0 {
                if f(x + 1, y) & WALL_SOUTH != 0 {
                    return true;
                }
                return f(x + 1, y + 1) & WALL_NORTH != 0;
            }
            return false;
        }
        false
    }

    /// The server's reach and line-of-sight step from `(start_x, start_y)` to the neighbouring `(dest_x, dest_y)`:
    /// unlike the walk step ([`check_adjacent`](Self::check_adjacent)), a tile a projectile passes lets it through
    /// unless `ignore_projectile_allowed`, and without `want_diag_check` a diagonal tests only diagonal walls and full
    /// blocks. The server asks it as (true, false) for a walk-to-mob action and following, (false, true) for a
    /// projectile's path and a ranged or magic attack, and (true, true) for a pickpocket's follow radius
    /// (PathValidation.java:118, WalkToMobAction.java:44 and NpcCommand.java:38 at df86308af).
    #[allow(clippy::too_many_arguments)]
    pub fn check_adjacent_distance(
        &self,
        start_x: i32,
        start_y: i32,
        dest_x: i32,
        dest_y: i32,
        ignore_projectile_allowed: bool,
        want_diag_check: bool,
        overlay: Option<&dyn LocalOverlay>,
    ) -> bool {
        let ipa = ignore_projectile_allowed;
        let (mut cx, mut cy) = (start_x, start_y);
        let (mut my_x, mut my_y, mut new_x, mut new_y) = (false, false, false, false);
        if start_x > dest_x {
            my_x = self.check_blocking_distance(start_x, start_y, WALL_EAST, true, ipa, overlay);
            new_x = self.check_blocking_distance(start_x - 1, start_y, WALL_WEST, false, ipa, overlay);
            cx = start_x - 1;
        } else if start_x < dest_x {
            my_x = self.check_blocking_distance(start_x, start_y, WALL_WEST, true, ipa, overlay);
            new_x = self.check_blocking_distance(start_x + 1, start_y, WALL_EAST, false, ipa, overlay);
            cx = start_x + 1;
        }
        if start_y > dest_y {
            my_y = self.check_blocking_distance(start_x, start_y, WALL_NORTH, true, ipa, overlay);
            new_y = self.check_blocking_distance(start_x, start_y - 1, WALL_SOUTH, false, ipa, overlay);
            cy = start_y - 1;
        } else if start_y < dest_y {
            my_y = self.check_blocking_distance(start_x, start_y, WALL_SOUTH, true, ipa, overlay);
            new_y = self.check_blocking_distance(start_x, start_y + 1, WALL_NORTH, false, ipa, overlay);
            cy = start_y + 1;
        }
        if my_x && my_y {
            return false;
        }
        if my_x && start_y == dest_y {
            return false;
        }
        if my_y && start_x == dest_x {
            return false;
        }
        if new_x && new_y {
            return false;
        }
        if cx > start_x {
            new_x = self.check_blocking_distance(cx, cy, WALL_EAST, false, ipa, overlay);
        } else if cx < start_x {
            new_x = self.check_blocking_distance(cx, cy, WALL_WEST, false, ipa, overlay);
        }
        if cy > start_y {
            new_y = self.check_blocking_distance(cx, cy, WALL_NORTH, false, ipa, overlay);
        } else if cy < start_y {
            new_y = self.check_blocking_distance(cx, cy, WALL_SOUTH, false, ipa, overlay);
        }
        if new_x && new_y {
            return false;
        }
        if new_x && start_y == cy {
            return false;
        }
        if new_y && start_x == cx {
            return false;
        }
        if my_x && new_x {
            return false;
        }
        if my_y && new_y {
            return false;
        }
        let diag = |bits: i32| if want_diag_check { bits } else { -1 };
        let mut diagonal_blocked = false;
        if start_x + 1 == dest_x && start_y + 1 == dest_y {
            diagonal_blocked = self.check_blocking_distance(
                start_x + 1,
                start_y + 1,
                diag(WALL_NORTH | WALL_EAST),
                false,
                ipa,
                overlay,
            );
        } else if start_x + 1 == dest_x && start_y - 1 == dest_y {
            diagonal_blocked = self.check_blocking_distance(
                start_x + 1,
                start_y - 1,
                diag(WALL_SOUTH | WALL_EAST),
                false,
                ipa,
                overlay,
            );
        } else if start_x - 1 == dest_x && start_y + 1 == dest_y {
            diagonal_blocked = self.check_blocking_distance(
                start_x - 1,
                start_y + 1,
                diag(WALL_NORTH | WALL_WEST),
                false,
                ipa,
                overlay,
            );
        } else if start_x - 1 == dest_x && start_y - 1 == dest_y {
            diagonal_blocked = self.check_blocking_distance(
                start_x - 1,
                start_y - 1,
                diag(WALL_SOUTH | WALL_WEST),
                false,
                ipa,
                overlay,
            );
        }
        if diagonal_blocked {
            return false;
        }
        let x_diff = dest_x - start_x;
        let y_diff = dest_y - start_y;
        if x_diff.abs() == 1
            && y_diff.abs() == 1
            && (self.check_blocking_distance(start_x + x_diff, start_y, -2, false, ipa, overlay)
                || self.check_blocking_distance(start_x, start_y + y_diff, -2, false, ipa, overlay))
        {
            return false;
        }
        true
    }

    /// PathValidation.java:251 at df86308af.
    fn check_blocking_distance(
        &self,
        x: i32,
        y: i32,
        bit: i32,
        is_current_tile: bool,
        ignore_projectile_allowed: bool,
        overlay: Option<&dyn LocalOverlay>,
    ) -> bool {
        let f = self.flags_through(x, y, overlay);
        if !ignore_projectile_allowed && (self.projectile_allowed(x, y) || f & PROJECTILE_PASS != 0) {
            return false;
        }
        is_blocking_mask(f, bit, is_current_tile)
    }

    pub fn can_step_in(
        &self,
        fx: i32,
        fy: i32,
        tx: i32,
        ty: i32,
        o: &dyn Overlays,
        mob: Option<&dyn TileOccupancy>,
    ) -> bool {
        self.can_step_through(fx, fy, tx, ty, o.walk_overlay(), mob)
    }

    pub fn fully_blocked_in(&self, x: i32, y: i32, o: &dyn Overlays) -> bool {
        self.fully_blocked_through(x, y, o.walk_overlay())
    }

    pub fn can_reach_mob_in(&self, fx: i32, fy: i32, tx: i32, ty: i32, o: &dyn Overlays) -> bool {
        self.can_reach_mob(fx, fy, tx, ty, o.los_overlay())
    }

    pub fn can_engage_in(&self, fx: i32, fy: i32, t: &dyn Targetable, o: &dyn Overlays) -> bool {
        self.can_engage(fx, fy, t, o.los_overlay())
    }

    pub fn check_path_in(&self, from_x: i32, from_y: i32, to_x: i32, to_y: i32, o: &dyn Overlays) -> bool {
        self.check_path(from_x, from_y, to_x, to_y, o.los_overlay())
    }

    pub fn engage_tiles_in(&self, t: &dyn Targetable, o: &dyn Overlays) -> Vec<Point> {
        self.engage_tiles(t, o.los_overlay())
    }

    pub fn engage_tiles_around_in(&self, footprint: Rect, o: &dyn Overlays) -> Vec<Point> {
        self.engage_tiles_around(footprint, o.los_overlay())
    }

    /// `dest`, unless it is a [`Point`] or a [`Rect`] of at most 64 tiles every one of which is fully blocked as
    /// built, such as a scenery's own footprint: then the [`engage_tiles_around`](Self::engage_tiles_around) ring as
    /// one [`Dest::any_of`], or none when that ring is empty.
    pub fn blocked_goal_ring(&self, dest: &Dest, o: &dyn Overlays) -> Option<Dest> {
        let rect = match dest {
            Dest::Area(Area::Rect(r)) => Some(*r),
            Dest::Area(Area::Point(p)) => Some(Rect::of_points(*p, *p)),
            _ => None,
        };
        let Some(rect) = rect.filter(|&r| self.every_tile_blocked(r)) else { return Some(dest.clone()) };
        let ring = self.engage_tiles_around_in(rect, o);
        if ring.is_empty() {
            return None;
        }
        Some(Dest::any_of(&ring.into_iter().map(Area::Point).collect::<Vec<_>>()))
    }

    fn every_tile_blocked(&self, r: Rect) -> bool {
        if i64::from(r.max_x - r.min_x + 1) * i64::from(r.max_y - r.min_y + 1) > 64 {
            return false;
        }
        for y in r.min_y..=r.max_y {
            for x in r.min_x..=r.max_x {
                if in_bounds(x, y) && !self.fully_blocked(x, y) {
                    return false;
                }
            }
        }
        true
    }

    pub fn resolves_from_in(&self, fx: i32, fy: i32, tx: i32, ty: i32, range: i32, o: &dyn Overlays) -> bool {
        self.resolves_from(fx, fy, tx, ty, range, o.los_overlay())
    }

    pub fn range_tiles_in(&self, tx: i32, ty: i32, range: i32, o: &dyn Overlays) -> Vec<Point> {
        self.range_tiles(tx, ty, range, o.los_overlay())
    }
}

/// One landscape tile's values, as the sector holds them.
struct Tile {
    texture: u8,
    overlay: u8,
    roof: u8,
    horizontal_wall: i32,
    vertical_wall: i32,
    diagonal_walls: i32,
}

#[derive(Clone, Copy)]
struct Bounds {
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
}

impl Bounds {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }
}

pub(crate) fn in_bounds(x: i32, y: i32) -> bool {
    (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y)
}

fn step_bit(dx: i32, dy: i32) -> i32 {
    let d = (dy + 1) * 3 + dx + 1;
    if d < 4 { d } else { d - 1 }
}

fn is_wall_scenery(def: Option<&ObjectDef>) -> bool {
    def.is_some_and(|d| d.typ == 2 || d.typ == 3)
}

/// The server's boundary of a scenery placement, unclamped: a zero-size def gives an empty box (GameObject.java:48 at
/// df86308af).
fn scenery_bounds(def: Option<&ObjectDef>, x: i32, z: i32, dir: i32) -> Bounds {
    let (mut w, mut h) = match def {
        None => (1, 1),
        Some(d) if dir != 0 && dir != 4 => (d.height, d.width),
        Some(d) => (d.width, d.height),
    };
    let mut min_x = x;
    let mut min_y = z;
    if is_wall_scenery(def) {
        if dir == 0 {
            w += 1;
            min_x -= 1;
        }
        if dir == 2 {
            h += 1;
        }
        if dir == 6 {
            min_y -= 1;
            h += 1;
        }
        if dir == 4 {
            w += 1;
        }
    }
    Bounds { min_x, min_y, max_x: x + w - 1, max_y: z + h - 1 }
}

fn boundary_bounds(x: i32, z: i32, dir: i32) -> Bounds {
    match dir {
        0 => Bounds { min_x: x, min_y: z - 1, max_x: x, max_y: z },
        1 => Bounds { min_x: x - 1, min_y: z, max_x: x, max_y: z },
        2 | 3 => Bounds { min_x: x - 1, min_y: z - 1, max_x: x + 1, max_y: z + 1 },
        _ => Bounds { min_x: x, min_y: z, max_x: x, max_y: z },
    }
}

/// The server's further reach for runecraft altars. Its 1228..1232 clause sits in the else of the 1227 test and never
/// matches, so it is left out (Mob.java:216 at df86308af).
fn close_spec_object(px: i32, py: i32, id: i32, b: Bounds) -> bool {
    let low_x_diff = (px - b.min_x).abs();
    let high_x_diff = (px - b.max_x).abs();
    let low_y_diff = (py - b.min_y).abs();
    let high_y_diff = (py - b.max_y).abs();
    if (1190..=1225).contains(&id) {
        return (low_x_diff <= 2 || high_x_diff <= 2) && (low_y_diff <= 2 || high_y_diff <= 2);
    }
    if id == 1227 {
        return (low_x_diff <= 2 || high_x_diff <= 2) && high_y_diff <= 3;
    }
    false
}

fn close_spec_reach(id: i32) -> i32 {
    if (1190..=1232).contains(&id) { 3 } else { 1 }
}

fn is_landscape_wall_projectile_pass(raw_wall_id: i32) -> bool {
    PROJECTILE_CLIP_ALLOWED_WALL_IDS.contains(&raw_wall_id)
}

/// Whether the server gives a scenery def's tiles projectile clip: any 1x1 def but a tree or a chest, and any def
/// whose name is on the server's list (World.java:572 at df86308af).
pub fn is_scenery_projectile_clip_allowed(def: &ObjectDef) -> bool {
    let name = def.name.as_deref().unwrap_or("");
    let eq = fastrsc_java::string::equals_ignore_case;
    if !eq(name, "tree") && def.width == 1 && def.height == 1 && !eq(name, "chest") {
        return true;
    }
    is_name_projectile_clip_allowed(Some(name))
}

fn is_name_projectile_clip_allowed(name: Option<&str>) -> bool {
    name.is_some_and(|n| PROJECTILE_CLIP_ALLOWED_NAMES.contains(&n.to_lowercase().as_str()))
}

fn occupied(mob: Option<&dyn TileOccupancy>, x: i32, y: i32) -> bool {
    mob.is_some_and(|m| m.blocked_at(x, y))
}

/// `PathValidation.isBlocking`: bit -1 tests full blocks only, -2 only the diagonal ones (PathValidation.java:267 at
/// df86308af).
fn is_blocking_mask(object_value: i32, bit: i32, is_current_tile: bool) -> bool {
    if bit > -1 && object_value & bit != 0 {
        return true;
    }
    if !is_current_tile && object_value & FULL_BLOCK_A != 0 {
        return true;
    }
    if !is_current_tile && object_value & FULL_BLOCK_B != 0 {
        return true;
    }
    bit > -2 && !is_current_tile && object_value & FULL_BLOCK_C != 0
}
