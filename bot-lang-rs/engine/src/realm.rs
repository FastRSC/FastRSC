//! A realm's data, loaded once and every world's of the realm: the walker of its map and the map as its hosts read it,
//! its defs, what stands in it, and the lookups over them its bots' hosts read.

use crate::data::{Defs, Placement, footprint};
use crate::pvp::{Components, Lines};
use crate::tables::Fixed;
use std::collections::HashMap;
use std::sync::OnceLock;
use crate::walker::live::{Blocking, NpcFact, Npcs};
use crate::walker::{Doors, Map, Walk};

pub struct Realm<'w> {
    /// The walker of its map, and the map as it reads it.
    pub walk: Box<dyn Walk + 'w>,
    pub map: Map,
    /// Shared by the realms of a process whose defs are the same.
    pub defs: std::sync::Arc<Defs>,
    pub place: Placement,
    /// The map's scenery and walls by cell and tile, as every world's tables read them.
    pub fixed: Fixed,
    /// Scenery by its anchor tile; boundaries by tile and direction.
    scenery_at: HashMap<u32, u32>,
    wall_at: HashMap<u64, u32>,
    /// What the walker opens on its way, and the NPCs' facts it walks round or attacks to pass.
    pub doors: Doors,
    pub npcs: Npcs,
    /// The map's components, and the Wilderness's lines of fire, made at the first ask unless made before (`warm`), as
    /// an engine does at its start.
    pub components: Components,
    lines: OnceLock<Lines>,
}

impl<'w> Realm<'w> {
    pub fn new(mut walk: Box<dyn Walk + 'w>, defs: impl Into<std::sync::Arc<Defs>>, place: Placement) -> Realm<'w> {
        let defs = defs.into();
        let world = walk.map();
        let mut scenery_at = HashMap::new();
        for (i, s) in place.scenery.iter().enumerate() {
            scenery_at.insert(world.tile(s.x as u32, s.y as u32), i as u32);
        }
        let mut wall_at = HashMap::new();
        for (i, s) in place.walls.iter().enumerate() {
            wall_at.insert(wall_key(s.x, s.y, s.dir), i as u32);
        }
        let doors = Doors { walls: place.doors.clone(), gates: place.gates.clone() };
        let facts: Vec<Option<NpcFact>> = place
            .npcs
            .iter()
            .map(|f| f.map(|f| NpcFact { attackable: f.attackable, aggressive: f.aggressive, level: f.level }))
            .collect();
        let npcs = Npcs::new(facts, Blocking::of_mode(place.rules.npc_blocking));
        let fixed = Fixed::new(world.width, world.height, &place);
        walk.rules(&doors, &npcs);
        let components = Components::new(&*walk);
        Realm {
            walk,
            map: world,
            defs,
            place,
            fixed,
            scenery_at,
            wall_at,
            doors,
            npcs,
            components,
            lines: OnceLock::new(),
        }
    }

    /// The Wilderness's lines of fire (`pvp::Lines`).
    #[inline]
    pub fn lines(&self) -> &Lines {
        self.lines.get_or_init(|| Lines::new(&*self.walk, &self.map))
    }

    /// Its tables made now, not at a bot's first ask: under a second on one core.
    pub fn warm(&self) {
        self.lines();
    }

    /// The scenery anchored on (x, y), by its index in the placement's.
    #[inline]
    pub fn scenery_on(&self, x: u16, y: u16) -> Option<u32> {
        self.scenery_at.get(&self.map.tile(x as u32, y as u32)).copied()
    }

    /// The boundary on (x, y) of the direction, by its index in the placement's.
    #[inline]
    pub fn wall_on(&self, x: u16, y: u16, dir: u8) -> Option<u32> {
        self.wall_at.get(&wall_key(x, y, dir)).copied()
    }

    /// A scenery's tiles, turned as it stands: x, y, width, height.
    #[inline]
    pub fn footprint(&self, i: u32) -> (u16, u16, u16, u16) {
        footprint(&self.place, i)
    }

    /// The realm's name, as `bot.realm` answers it.
    pub fn name(&self) -> &'static str {
        if self.defs.kimchi { "kimchi" } else { "radium" }
    }

    /// The realm's id in bot_lang's `Set::Realm`, as `bot.realm` answers it: `name`'s.
    pub fn id(&self) -> u16 {
        self.defs.kimchi as u16
    }
}

#[inline]
fn wall_key(x: u16, y: u16, dir: u8) -> u64 {
    (x as u64) << 24 | (y as u64) << 8 | dir as u64
}

#[inline]
pub fn chebyshev(ax: u16, ay: u16, bx: u16, by: u16) -> u32 {
    (ax as i32 - bx as i32).unsigned_abs().max((ay as i32 - by as i32).unsigned_abs())
}

/// The tiles from which a click on a thing reaches it, those a step may end on: round a scenery's footprint; either
/// side of a boundary; beside an NPC or on its tile; a ground item's tile.
#[inline]
pub fn reach_tiles(world: &Map, out: &mut Vec<u32>, x: u16, y: u16, w: u16, h: u16, ring: bool) {
    out.clear();
    let (x0, y0) = (x as i32 - ring as i32, y as i32 - ring as i32);
    let (x1, y1) = (x as i32 + w as i32 - 1 + ring as i32, y as i32 + h as i32 - 1 + ring as i32);
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let inside = tx >= x as i32 && tx < x as i32 + w as i32 && ty >= y as i32 && ty < y as i32 + h as i32;
            if (ring && inside && (w > 1 || h > 1)) || tx < 0 || ty < 0 {
                continue;
            }
            if (tx as u32) < world.width && (ty as u32) < world.height {
                let t = world.tile(tx as u32, ty as u32);
                if world.standable(t) {
                    out.push(t);
                }
            }
        }
    }
}

/// A boundary's reach: its tile and the one across it.
#[inline]
pub fn wall_reach(world: &Map, out: &mut Vec<u32>, x: u16, y: u16, dir: u8) {
    match dir {
        0 => reach_tiles(world, out, x, y.saturating_sub(1), 1, 2, false),
        1 => reach_tiles(world, out, x.saturating_sub(1), y, 2, 1, false),
        _ => reach_tiles(world, out, x, y, 1, 1, true),
    }
}
