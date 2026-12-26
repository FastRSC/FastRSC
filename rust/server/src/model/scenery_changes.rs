//! Scenery and boundaries into and out of the world.

use super::regions::{self, Regions};
use super::{Collision, GameWorld, ObjectId, SceneryLedger, WorldObject};
use crate::fault::{Fault, Kind};
use fastrsc_world::defs::Definitions;
use fastrsc_world::map::world_area;
use fastrsc_world::spawn::SceneryLoc;

/// `Constants.objectsProjectileClipAllowed` (constants/Constants.java:93-96).
const CLIP_ALLOWED: [&str; 23] = [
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

/// `CollisionFlag`: walls by side, and the full blocks.
const WALL_NORTH: i32 = 1;
const WALL_EAST: i32 = 2;
const WALL_SOUTH: i32 = 4;
const WALL_WEST: i32 = 8;
const FULL_BLOCK_A: i32 = 16;
const FULL_BLOCK_B: i32 = 32;
const FULL_BLOCK_C: i32 = 64;

/// `World.registerGameObject` and `unregisterGameObject` (World.java:498-582, :783-847): an object into or out of
/// its region and the digest's ledger, and its collision onto or off the tiles. The view sees an object leave
/// through its `removed` flag. Every object ever registered lives in the arena here; a region's objects change only
/// through [`SceneryChanges::boot`], [`SceneryChanges::register`] and [`SceneryChanges::unregister`].
#[derive(Default)]
pub struct SceneryChanges {
    arena: Vec<WorldObject>,
    /// The spawns booted, none until [`SceneryChanges::boot`].
    booted: Option<Vec<SceneryLoc>>,
    /// The tiles of the spawns booted, by [`tile`]: an object registered on none is temporary,
    /// a deliberate deviation (design §2, U257).
    booted_tiles: std::collections::HashSet<i64>,
    /// The objects registered or unregistered since the world feed last took them, in that order, an object once
    /// for each; none while the world has no feed. Game thread.
    pub journal: Option<Vec<ObjectId>>,
}

/// The world's parts a scenery change writes.
pub(super) struct Parts<'a> {
    pub changes: &'a mut SceneryChanges,
    pub regions: &'a mut Regions,
    pub ledger: &'a mut SceneryLedger,
    pub collision: &'a mut Collision,
    pub definitions: &'a Definitions,
}

/// `RegionManager.getTile` returned null, and upstream dereferenced it.
pub fn outside_world(x: i32, y: i32) -> Fault {
    Fault::new(Kind::Runtime, "fastrsc.server.model.GameWorld$OutsideWorld", Some(format!("no tile at {x},{y}")))
}

/// A spawn's tile and kind, a boundary's with its side.
fn tile(o: &SceneryLoc) -> i64 {
    i64::from(o.x) << 32
        | i64::from(o.y & 0xFFFF) << 8
        | i64::from(o.r#type) << 3
        | if o.r#type == 1 { i64::from(o.direction & 7) } else { 0 }
}

fn null_pointer() -> Fault {
    Fault::new(Kind::Runtime, "java.lang.NullPointerException", None)
}

impl SceneryChanges {
    pub fn get(&self, id: ObjectId) -> &WorldObject {
        &self.arena[id.0 as usize]
    }

    pub fn get_mut(&mut self, id: ObjectId) -> &mut WorldObject {
        &mut self.arena[id.0 as usize]
    }

    /// The spawns the world booted with, in their order; empty for a world not populated.
    pub fn booted(&self) -> &[SceneryLoc] {
        self.booted.as_deref().unwrap_or(&[])
    }

    /// `Region.getGameObject(location)`: the first object on the tile in registration order, of either kind.
    pub fn at(&self, regions: &Regions, x: i32, y: i32) -> Option<ObjectId> {
        regions.objects(regions::region_of(x, y)).iter().copied().find(|&id| {
            let o = self.get(id);
            !o.removed() && o.x() == x && o.y() == y
        })
    }

    /// `Region.getGameObject(location, entity)` (Region.java:194-210): the first scenery on the tile, no boundary.
    pub fn scenery_at(&self, regions: &Regions, x: i32, y: i32) -> Option<ObjectId> {
        self.at_kind(regions, x, y, 0, 0)
    }

    /// The first boundary on the tile's side `direction`, in registration order.
    pub fn boundary_at(&self, regions: &Regions, x: i32, y: i32, direction: i32) -> Option<ObjectId> {
        self.at_kind(regions, x, y, 1, direction)
    }

    fn at_kind(&self, regions: &Regions, x: i32, y: i32, r#type: i32, direction: i32) -> Option<ObjectId> {
        regions.objects(regions::region_of(x, y)).iter().copied().find(|&id| {
            let o = self.get(id);
            !o.removed()
                && o.x() == x
                && o.y() == y
                && o.r#type() == r#type
                && (r#type == 0 || o.direction() == direction)
        })
    }

    fn make(&mut self, loc: SceneryLoc) -> ObjectId {
        self.arena.push(WorldObject::new(loc));
        ObjectId(self.arena.len() as u32 - 1)
    }
}

impl Parts<'_> {
    /// The spawns as the world's population registers them (WorldPopulator.java:84-87), in order, into the digest's
    /// ledger and their regions, with no collision written ([`GameWorld::populate`], the landscape's) and no
    /// journal: the boot the world feed counts changes against.
    pub fn boot(&mut self, spawns: &[SceneryLoc]) -> Result<(), Fault> {
        if self.changes.booted.is_some() {
            return Err(Fault::illegal_state("the world's scenery is booted already"));
        }
        self.changes.booted = Some(spawns.to_vec());
        for o in spawns {
            self.changes.booted_tiles.insert(tile(o));
            self.ledger.registered(o);
            let id = self.changes.make(*o);
            self.regions.add_object(id, self.changes.get(id));
        }
        Ok(())
    }

    /// `registerGameObject`: an object of the same kind on the tile (a wall: and side) goes first.
    pub fn register(&mut self, loc: SceneryLoc) -> Result<ObjectId, Fault> {
        let scenery = self.changes.at_kind(self.regions, loc.x, loc.y, 0, 0);
        let wall = self.changes.at_kind(self.regions, loc.x, loc.y, 1, loc.direction);
        if let Some(scenery) = scenery
            && loc.r#type == 0
        {
            self.unregister(scenery)?;
        }
        if let Some(wall) = wall
            && loc.r#type == 1
        {
            self.unregister(wall)?;
        }
        let id = self.changes.make(loc);
        let temporary = !self.changes.booted_tiles.contains(&tile(&loc));
        self.changes.get_mut(id).temporary = temporary;
        self.regions.add_object(id, self.changes.get(id));
        self.ledger.registered(&loc);
        if let Some(journal) = &mut self.changes.journal {
            journal.push(id);
        }
        if loc.id == 1147 {
            return Ok(id);
        }
        self.collide(id, true)?;
        Ok(id)
    }

    /// Each scenery and boundary in the world, in its region's registration order, writes its collision again as its
    /// registration did, onto tiles a reload has taken back to the map's ([`GameWorld::reload_landscape`]).
    pub fn collide_all(&mut self) -> Result<(), Fault> {
        for r in 0..world_area::REGIONS {
            for id in self.regions.objects(r).to_vec() {
                let o = self.changes.get(id);
                if !o.removed() && o.id() != 1147 {
                    self.collide(id, true)?;
                }
            }
        }
        Ok(())
    }

    /// `unregisterGameObject`.
    pub fn unregister(&mut self, id: ObjectId) -> Result<(), Fault> {
        self.changes.get_mut(id).removed = true;
        let loc = self.changes.get(id).loc;
        self.regions.remove_object(id, self.changes.get(id));
        self.ledger.unregistered(&loc);
        if let Some(journal) = &mut self.changes.journal {
            journal.push(id);
        }
        self.collide(id, false)
    }

    fn collide(&mut self, id: ObjectId, add: bool) -> Result<(), Fault> {
        let o = self.changes.get(id).clone();
        let dir = o.direction();
        let x = o.x();
        let y = o.y();
        if o.r#type() == 0 {
            let d = self.definitions.scenery(o.id()).ok_or_else(null_pointer)?;
            if d.r#type != 1 && d.r#type != 2 {
                return Ok(());
            }
            let width = if dir == 0 || dir == 4 { d.width } else { d.height };
            let height = if dir == 0 || dir == 4 { d.height } else { d.width };
            let kind = d.r#type;
            let clip = self.clip_allowed(&o)?;
            for tx in x..x + width {
                for ty in y..y + height {
                    if clip {
                        self.projectiles(tx, ty, dir, 0, kind, -1, add);
                    }
                    if kind == 1 {
                        self.wall(tx, ty, FULL_BLOCK_C, add)?;
                    } else if dir == 0 {
                        self.wall(tx, ty, WALL_EAST, add)?;
                        self.wall(tx - 1, ty, WALL_WEST, add)?;
                    } else if dir == 2 {
                        self.wall(tx, ty, WALL_SOUTH, add)?;
                        self.wall(tx, ty + 1, WALL_NORTH, add)?;
                    } else if dir == 4 {
                        self.wall(tx, ty, WALL_WEST, add)?;
                        self.wall(tx + 1, ty, WALL_EAST, add)?;
                    } else if dir == 6 {
                        self.wall(tx, ty, WALL_NORTH, add)?;
                        self.wall(tx, ty - 1, WALL_SOUTH, add)?;
                    }
                }
            }
        } else {
            let d = self.definitions.boundary(o.id()).ok_or_else(null_pointer)?;
            let door_type = d.door_type;
            if door_type != 1 {
                return Ok(());
            }
            if self.clip_allowed(&o)? {
                self.projectiles(x, y, dir, 1, -1, door_type, add);
            }
            if dir == 0 {
                self.wall(x, y, WALL_NORTH, add)?;
                self.wall(x, y - 1, WALL_SOUTH, add)?;
            } else if dir == 1 {
                self.wall(x, y, WALL_EAST, add)?;
                self.wall(x - 1, y, WALL_WEST, add)?;
            } else if dir == 2 {
                self.wall(x, y, FULL_BLOCK_A, add)?;
            } else if dir == 3 {
                self.wall(x, y, FULL_BLOCK_B, add)?;
            }
        }
        Ok(())
    }

    /// Set or clear bits. Registering skips a neighbour outside the world (`getTile` null, World.java: 539-552);
    /// unregistering does not check, and upstream's dereference throws there.
    fn wall(&mut self, x: i32, y: i32, bits: i32, add: bool) -> Result<(), Fault> {
        if !world_area::within_world(x, y) {
            if add {
                return Ok(());
            }
            return Err(outside_world(x, y));
        }
        if add {
            self.collision.set(x, y, bits);
        } else {
            self.collision.keep(x, y, 0xFFFF - bits);
        }
        Ok(())
    }

    /// `isProjectileClipAllowed` (World.java:584-602).
    fn clip_allowed(&self, o: &WorldObject) -> Result<bool, Fault> {
        if o.r#type() == 0 {
            let d = self.definitions.scenery(o.id()).ok_or_else(null_pointer)?;
            let name = d.name.as_deref().ok_or_else(null_pointer)?;
            let lower = fastrsc_java::string::to_lower_case(name);
            if !fastrsc_java::string::equals_ignore_case(name, "tree")
                && d.height == 1
                && d.width == 1
                && lower != "chest"
            {
                return Ok(true);
            }
            return Ok(CLIP_ALLOWED.contains(&lower.as_str()));
        }
        let d = self.definitions.boundary(o.id()).ok_or_else(null_pointer)?;
        let name = d.name.as_deref().ok_or_else(null_pointer)?;
        Ok(CLIP_ALLOWED.contains(&fastrsc_java::string::to_lower_case(name).as_str()))
    }

    /// `handleProjectileClipAllowance` and `resetProjectileAllowance` (World.java:604-651).
    #[allow(clippy::too_many_arguments)]
    fn projectiles(&mut self, x: i32, y: i32, dir: i32, r#type: i32, object_type: i32, door_type: i32, add: bool) {
        let c = &mut *self.collision;
        if add {
            c.allow_projectiles(x, y);
        } else {
            c.restore_projectiles(x, y);
        }
        if (r#type == 0 && object_type == 1) || (r#type == 1 && door_type != 1) {
            return;
        }
        let mut nx = x;
        let mut ny = y;
        if dir == 0 {
            nx = x - 1;
        } else if dir == 2 {
            ny = y + 1;
        } else if dir == 4 {
            nx = x + 1;
        } else if dir == 6 {
            ny = y - 1;
        } else {
            // Resetting with no side resets the object's own tile again (World.java:630-650).
            if !add {
                c.restore_projectiles(x, y);
            }
            return;
        }
        if !world_area::within_world(nx, ny) {
            if !add {
                c.restore_projectiles(x, y);
            }
            return;
        }
        if add {
            c.allow_projectiles(nx, ny);
        } else {
            c.restore_projectiles(nx, ny);
        }
    }
}

impl GameWorld {
    pub(super) fn scenery_parts(&mut self) -> Parts<'_> {
        Parts {
            changes: &mut self.scenery_changes,
            regions: &mut self.regions,
            ledger: &mut self.scenery,
            collision: &mut self.collision,
            definitions: &self.image.definitions,
        }
    }

    /// [`SceneryChanges`]' `register`.
    pub fn register_scenery(&mut self, loc: SceneryLoc) -> Result<ObjectId, Fault> {
        self.scenery_parts().register(loc)
    }

    /// [`SceneryChanges`]' `unregister`.
    pub fn unregister_scenery(&mut self, id: ObjectId) -> Result<(), Fault> {
        self.scenery_parts().unregister(id)
    }
}
