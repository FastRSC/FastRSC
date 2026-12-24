//! `WorldPopulator.populateWorld` (`database/WorldPopulator.java:45-186`) over a loaded landscape: each location
//! registered as `World.registerGameObject` registers it, its collision written to the tiles, through shared regions
//! where upstream's region is collapsed.

use fastrsc_java::string;

use super::tile_store::{self, TileStore};
use super::world_area;
use crate::config::ServerConfig;
use crate::defs::{BoundaryDef, Definitions, ItemDef, NpcDef, SceneryDef};
use crate::error::WorldError;
use crate::spawn::{ItemLoc, Locs, NpcLoc, SceneryIds, SceneryLoc, Spawns};

/// `Constants.objectsProjectileClipAllowed` (`constants/Constants.java:93-96`).
const PROJECTILE_CLIP_ALLOWED: [&str; 24] = [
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
    "fence",
    "wooden gate",
    "metal gate",
    "chair",
];
/// An object id upstream registers without collision (`World.java:501-503`).
const NO_COLLISION_ID: i32 = 1147;
/// `World`'s NPC list capacity (`World.java:126`).
const NPC_CAPACITY: usize = 4000;
const RAT_LVL8: i32 = 19;
const RAT_WITCHES_POTION: i32 = 29;
const RAT_LVL13: i32 = 47;
const RAT_WMAZEKEY: i32 = 177;

/// `Formulae.P2P_LOCS`: members areas, each repeated on every plane (`util/rsc/Formulae.java:83-89`).
const P2P_LOCS: [[i32; 4]; 7] = [
    [436, 432, 719, 906],
    [48, 96, 335, 142],
    [343, 567, 457, 432],
    [203, 3206, 233, 3265],
    [397, 525, 441, 579],
    [431, 0, 1007, 1007],
    [335, 734, 437, 894],
];

pub(crate) struct Population<'a> {
    config: &'a ServerConfig,
    defs: &'a Definitions,
    tiles: &'a mut TileStore,
    broken_npcs: Vec<String>,
    /// Registered objects in order; a replaced one is set to `None`.
    registered: Vec<Option<SceneryLoc>>,
    scenery_at: fastrsc_java::HashMap<i32, usize>,
    boundary_at: fastrsc_java::HashMap<i64, usize>,
    scenery_ids: fastrsc_java::HashMap<i32, i32>,
    /// `clip_allowed`'s answers by definition, scenery's and boundaries': 0 not yet asked, 1 no, 2 yes.
    scenery_clip: Vec<u8>,
    boundary_clip: Vec<u8>,
}

pub(crate) struct Populated {
    pub(crate) spawns: Spawns,
    pub(crate) broken_npcs: Vec<String>,
}

/// `Formulae.isP2P(false, x, y)` (`Formulae.java:528-571`). The third area's y range is empty, so it never matches.
pub fn is_p2p(x: i32, y: i32) -> bool {
    for a in P2P_LOCS {
        for ele in 0..4 {
            if x >= a[0] && x <= a[2] && y >= a[1] + ele * 944 && y <= a[3] + ele * 944 {
                return true;
            }
        }
    }
    false
}

/// `String.contains` on a description upstream never checks for null.
fn text<'a>(value: &'a Option<String>, what: &str) -> Result<&'a str, WorldError> {
    value.as_deref().ok_or_else(|| WorldError::null_pointer(format!("{what} is null")))
}

impl Population<'_> {
    pub(crate) fn populate(
        config: &ServerConfig,
        defs: &Definitions,
        tiles: &mut TileStore,
        locs: &Locs,
    ) -> Result<Populated, WorldError> {
        let mut p = Population {
            config,
            defs,
            tiles,
            broken_npcs: Vec::new(),
            registered: Vec::new(),
            scenery_at: fastrsc_java::HashMap::new(),
            boundary_at: fastrsc_java::HashMap::new(),
            scenery_ids: fastrsc_java::HashMap::new(),
            scenery_clip: Vec::new(),
            boundary_clip: Vec::new(),
        };
        let spawns = p.run(locs)?;
        Ok(Populated { spawns, broken_npcs: p.broken_npcs })
    }

    fn run(&mut self, locs: &Locs) -> Result<Spawns, WorldError> {
        let member = self.config.game.member_world;
        for loc in &locs.scenery {
            // The members check reads the scenery definition of the id, boundaries included
            // (WorldPopulator.java:79-83).
            if is_p2p(loc.x, loc.y)
                && !member
                && !text(&self.scenery_def(loc.id)?.description, "the scenery's description")?
                    .contains("members server")
            {
                continue;
            }
            self.register(loc)?;
            if loc.r#type == 0 {
                self.scenery_ids.put(world_area::pack(loc.x, loc.y), loc.id);
            }
        }
        let scenery: Vec<SceneryLoc> = self.registered.iter().flatten().copied().collect();

        let mut npcs: Vec<NpcLoc> = Vec::new();
        for n in &locs.npcs {
            if is_p2p(n.start_x, n.start_y) && !member {
                continue;
            }
            let def = self.npc_def(n.id)?;
            if def.members && def.attackable && !member {
                continue;
            }
            if self.config.events.mice_to_meet_you_event
                && self.config.events.want_mice_to_meet_you_no_rats
                && (n.id == RAT_LVL8 || n.id == RAT_WITCHES_POTION || n.id == RAT_LVL13 || n.id == RAT_WMAZEKEY)
            {
                continue;
            }
            let start = self.tiles.cell_or_throw(n.start_x, n.start_y)?;
            if n.start_x < n.min_x
                || n.start_x > n.max_x
                || n.start_y < n.min_y
                || n.start_y > n.max_y
                || (self.tiles.overlay[start] as i32 & 64) != 0
            {
                self.broken_npcs.push(format!(
                    "Broken Npc: <id>{}</id><startX>{}</startX><startY>{}</startY>",
                    n.id, n.start_x, n.start_y
                ));
            }
            if npcs.len() >= NPC_CAPACITY {
                return Err(WorldError::illegal_state(format!(
                    "Attempt to add entity would exceed capacity of {NPC_CAPACITY}"
                )));
            }
            npcs.push(*n);
        }

        let restrict_item_id = self.config.game.restrict_item_id;
        let mut items: Vec<ItemLoc> = Vec::new();
        for i in &locs.items {
            if !member && self.item_def(i.id)?.is_members_only {
                continue;
            }
            if is_p2p(i.x, i.y) && !member {
                continue;
            }
            if restrict_item_id <= -1 || i.id <= restrict_item_id {
                self.tiles.region(i.x, i.y);
                items.push(*i);
            }
        }

        Ok(Spawns {
            scenery_locs: locs.scenery.clone(),
            scenery,
            scenery_ids: SceneryIds::of(&self.scenery_ids),
            npc_locs: locs.npcs.clone(),
            npcs,
            item_locs: locs.items.clone(),
            ground_items: items,
        })
    }

    fn scenery_def(&self, id: i32) -> Result<&SceneryDef, WorldError> {
        self.defs.scenery(id).ok_or_else(|| WorldError::illegal_state(format!("no scenery definition {id}")))
    }

    fn boundary_def(&self, id: i32) -> Result<&BoundaryDef, WorldError> {
        self.defs.boundary(id).ok_or_else(|| WorldError::illegal_state(format!("no boundary definition {id}")))
    }

    fn npc_def(&self, id: i32) -> Result<&NpcDef, WorldError> {
        self.defs
            .npc(id)
            .ok_or_else(|| WorldError::illegal_state(format!("NPC definition is invalid for NPC ID: {id}")))
    }

    fn item_def(&self, id: i32) -> Result<&ItemDef, WorldError> {
        self.defs.item(id).ok_or_else(|| WorldError::illegal_state(format!("no item definition {id}")))
    }

    fn or_at(&mut self, x: i32, y: i32, bits: i32) -> Result<(), WorldError> {
        let c = self.tiles.cell_or_throw(x, y)?;
        self.tiles.or_mask(c, bits);
        Ok(())
    }

    fn and_at(&mut self, x: i32, y: i32, bits: i32) -> Result<(), WorldError> {
        let c = self.tiles.cell_or_throw(x, y)?;
        self.tiles.and_mask(c, bits);
        Ok(())
    }

    /// `World.registerGameObject` (`World.java:489-570`).
    fn register(&mut self, o: &SceneryLoc) -> Result<(), WorldError> {
        let x0 = o.x;
        let y0 = o.y;
        self.tiles.region(x0, y0);
        let tile = world_area::pack(x0, y0);
        let wall_key = (tile as i64) << 32 | (o.direction as i64 & 0xFFFF_FFFF);
        if o.r#type == 0 {
            if let Some(&colliding) = self.scenery_at.get(&tile) {
                self.unregister(colliding)?;
            }
        } else if let Some(&colliding) = self.boundary_at.get(&wall_key) {
            self.unregister(colliding)?;
        }
        let index = self.registered.len();
        self.registered.push(Some(*o));
        if o.r#type == 0 {
            self.scenery_at.put(tile, index);
        } else {
            self.boundary_at.put(wall_key, index);
        }

        let dir = o.direction;
        if o.id == NO_COLLISION_ID {
            return Ok(());
        }
        if o.r#type == 0 {
            let def = self.scenery_def(o.id)?;
            let def_type = def.r#type;
            if def_type != 1 && def_type != 2 {
                return Ok(());
            }
            let (width, height) = if dir == 0 || dir == 4 { (def.width, def.height) } else { (def.height, def.width) };
            let clip = self.projectile_clip_allowed(o)?;
            let mut x = x0;
            while x < x0.wrapping_add(width) {
                let mut y = y0;
                while y < y0.wrapping_add(height) {
                    if clip {
                        self.allow_projectile(x, y, dir, 0, def_type, -1)?;
                    }
                    if def_type == 1 {
                        self.or_at(x, y, 0x40)?;
                    } else if dir == 0 {
                        self.or_at(x, y, 2)?;
                        self.or_if_tile(x - 1, y, 8);
                    } else if dir == 2 {
                        self.or_at(x, y, 4)?;
                        self.or_if_tile(x, y + 1, 1);
                    } else if dir == 4 {
                        self.or_at(x, y, 8)?;
                        self.or_if_tile(x + 1, y, 2);
                    } else if dir == 6 {
                        self.or_at(x, y, 1)?;
                        self.or_if_tile(x, y - 1, 4);
                    }
                    y += 1;
                }
                x += 1;
            }
        } else {
            let door_type = self.boundary_def(o.id)?.door_type;
            if door_type != 1 {
                return Ok(());
            }
            if self.projectile_clip_allowed(o)? {
                self.allow_projectile(x0, y0, dir, 1, -1, door_type)?;
            }
            if dir == 0 {
                self.or_at(x0, y0, 1)?;
                self.or_if_tile(x0, y0 - 1, 4);
            } else if dir == 1 {
                self.or_at(x0, y0, 2)?;
                self.or_if_tile(x0 - 1, y0, 8);
            } else if dir == 2 {
                self.or_at(x0, y0, 0x10)?;
            } else if dir == 3 {
                self.or_at(x0, y0, 0x20)?;
            }
        }
        Ok(())
    }

    fn or_if_tile(&mut self, x: i32, y: i32, bits: i32) {
        let c = self.tiles.cell(x, y);
        if c >= 0 {
            self.tiles.or_mask(c as usize, bits);
        }
    }

    /// `World.unregisterGameObject` (`World.java:771-831`). It clears the bits it would have set whatever set them,
    /// the landscape's included, does not skip id 1147, and reads neighbours with no null check.
    fn unregister(&mut self, index: usize) -> Result<(), WorldError> {
        let o = self.registered[index].take().expect("an object standing");
        let x0 = o.x;
        let y0 = o.y;
        let dir = o.direction;
        if o.r#type == 0 {
            let def = self.scenery_def(o.id)?;
            let def_type = def.r#type;
            if def_type != 1 && def_type != 2 {
                return Ok(());
            }
            let (width, height) = if dir == 0 || dir == 4 { (def.width, def.height) } else { (def.height, def.width) };
            let clip = self.projectile_clip_allowed(&o)?;
            let mut x = x0;
            while x < x0.wrapping_add(width) {
                let mut y = y0;
                while y < y0.wrapping_add(height) {
                    if clip {
                        self.reset_projectile(x, y, dir, 0, def_type, -1)?;
                    }
                    if def_type == 1 {
                        self.and_at(x, y, 0xffbf)?;
                    } else if dir == 0 {
                        self.and_at(x, y, 0xfffd)?;
                        self.and_at(x - 1, y, 65535 - 8)?;
                    } else if dir == 2 {
                        self.and_at(x, y, 0xfffb)?;
                        self.and_at(x, y + 1, 65535 - 1)?;
                    } else if dir == 4 {
                        self.and_at(x, y, 0xfff7)?;
                        self.and_at(x + 1, y, 65535 - 2)?;
                    } else if dir == 6 {
                        self.and_at(x, y, 0xfffe)?;
                        self.and_at(x, y - 1, 65535 - 4)?;
                    }
                    y += 1;
                }
                x += 1;
            }
        } else {
            let door_type = self.boundary_def(o.id)?.door_type;
            if door_type != 1 {
                return Ok(());
            }
            if self.projectile_clip_allowed(&o)? {
                self.reset_projectile(x0, y0, dir, 1, -1, door_type)?;
            }
            if dir == 0 {
                self.and_at(x0, y0, 0xfffe)?;
                self.and_at(x0, y0 - 1, 65535 - 4)?;
            } else if dir == 1 {
                self.and_at(x0, y0, 0xfffd)?;
                self.and_at(x0 - 1, y0, 65535 - 8)?;
            } else if dir == 2 {
                self.and_at(x0, y0, 0xffef)?;
            } else if dir == 3 {
                self.and_at(x0, y0, 0xffdf)?;
            }
        }
        Ok(())
    }

    /// `clip_allowed`, which reads only the type and the definition, once a definition.
    fn projectile_clip_allowed(&mut self, o: &SceneryLoc) -> Result<bool, WorldError> {
        if o.id < 0 || (o.r#type != 0 && o.r#type != 1) {
            return self.clip_allowed(o);
        }
        let id = o.id as usize;
        let known = if o.r#type == 0 { &mut self.scenery_clip } else { &mut self.boundary_clip };
        if id >= known.len() {
            known.resize((id + 1).max(known.len() * 2), 0);
        }
        if known[id] == 0 {
            let answer = if self.clip_allowed(o)? { 2 } else { 1 };
            let known = if o.r#type == 0 { &mut self.scenery_clip } else { &mut self.boundary_clip };
            known[id] = answer;
        }
        let known = if o.r#type == 0 { &self.scenery_clip } else { &self.boundary_clip };
        Ok(known[id] == 2)
    }

    /// `World.isProjectileClipAllowed` (`World.java:573-593`): a scenery that is one tile, not a tree or a chest, or
    /// any object named in the list.
    fn clip_allowed(&self, o: &SceneryLoc) -> Result<bool, WorldError> {
        for s in PROJECTILE_CLIP_ALLOWED {
            if o.r#type == 0 {
                let def = self.scenery_def(o.id)?;
                let name = text(&def.name, "the scenery's name")?;
                if !string::equals_ignore_case(name, "tree")
                    && def.height == 1
                    && def.width == 1
                    && !string::equals_ignore_case(&string::to_lower_case(name), "chest")
                {
                    return Ok(true);
                }
                if string::equals_ignore_case(&string::to_lower_case(name), s) {
                    return Ok(true);
                }
            } else if o.r#type == 1 {
                let name = text(&self.boundary_def(o.id)?.name, "the boundary's name")?;
                if string::equals_ignore_case(&string::to_lower_case(name), s) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// The neighbour a projectile's allowance reaches, by scenery directions; -1 for none.
    fn neighbour(&mut self, x: i32, y: i32, dir: i32) -> i32 {
        if dir == 0 {
            self.tiles.cell(x - 1, y)
        } else if dir == 2 {
            self.tiles.cell(x, y + 1)
        } else if dir == 4 {
            self.tiles.cell(x + 1, y)
        } else if dir == 6 {
            self.tiles.cell(x, y - 1)
        } else {
            -1
        }
    }

    /// `World.handleProjectileClipAllowance` (`World.java:595-615`). A boundary takes the neighbour by scenery
    /// directions, so one facing north (0) opens the tile to its west.
    fn allow_projectile(
        &mut self,
        x: i32,
        y: i32,
        dir: i32,
        r#type: i32,
        object_type: i32,
        door_type: i32,
    ) -> Result<(), WorldError> {
        let here = self.tiles.cell_or_throw(x, y)?;
        self.tiles.set_flag(here, tile_store::PROJECTILE_ALLOWED, true);
        if (r#type == 0 && object_type == 1) || (r#type == 1 && door_type != 1) {
            return Ok(());
        }
        let c = self.neighbour(x, y, dir);
        if c >= 0 {
            self.tiles.set_flag(c as usize, tile_store::PROJECTILE_ALLOWED, true);
        }
        Ok(())
    }

    /// `World.resetProjectileAllowance` (`World.java:617-640`).
    fn reset_projectile(
        &mut self,
        x: i32,
        y: i32,
        dir: i32,
        r#type: i32,
        object_type: i32,
        door_type: i32,
    ) -> Result<(), WorldError> {
        let mut c = self.tiles.cell_or_throw(x, y)?;
        let original = self.tiles.flag(c, tile_store::ORIGINAL_PROJECTILE_ALLOWED);
        self.tiles.set_flag(c, tile_store::PROJECTILE_ALLOWED, original);
        if (r#type == 0 && object_type == 1) || (r#type == 1 && door_type != 1) {
            return Ok(());
        }
        let n = self.neighbour(x, y, dir);
        if n >= 0 {
            c = n as usize;
        }
        let original = self.tiles.flag(c, tile_store::ORIGINAL_PROJECTILE_ALLOWED);
        self.tiles.set_flag(c, tile_store::PROJECTILE_ALLOWED, original);
        Ok(())
    }
}
