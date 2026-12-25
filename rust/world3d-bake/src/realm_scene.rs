//! `RealmScene`: a realm's world for the live view's pictures: a window of [`SPAN`] by [`SPAN`] sectors loaded around a
//! spot, with the realm's scenery and boundaries placed as the client places them, the changes the server has made to
//! them applied over it, and the players, npcs, items and projectiles of one picture drawn on it.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::io;
use std::rc::Rc;

use fastrsc_client_render::defs::EntityHandler;
use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::render::overhead::Overhead;
use fastrsc_client_render::render::world_renderer::WorldRenderer;
use fastrsc_client_render::three::buildings::Buildings;
use fastrsc_client_render::three::scene::ModelRef;
use fastrsc_game_data::defs::{boundary_locs, scenery_locs};
use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_java::map::LinkedHashMap;

use crate::landscape_sector_provider::{LandscapeSectorProvider, Shared};

pub const SPAN: i32 = 3;
const SECTOR: i32 = 48;
const TILE: i32 = 128;
const FLOOR_HEIGHT: i32 = 944;

/// `Change`: a scenery or boundary the server has put (`id` 0 or more) or taken away (`id` below 0) at a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub boundary: bool,
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub direction: i32,
}

struct Lift {
    lx: i32,
    lz: i32,
    before: Option<i32>,
}

struct Placed {
    id: i32,
    direction: i32,
    model: ModelRef,
}

pub struct RealmScene {
    renderer: WorldRenderer,
    scenery: Vec<scenery_locs::Loc>,
    boundaries: Vec<boundary_locs::Loc>,
    booted: HashMap<i64, Placed>,
    added: Vec<ModelRef>,
    hidden: Vec<ModelRef>,
    lifted: Vec<Lift>,
    changes: Vec<Change>,
    occupied: BTreeSet<i32>,
    buildings: Option<Buildings>,
    floor: i32,
    origin_x: i32,
    origin_z: i32,
}

impl RealmScene {
    pub fn new(
        defs: Rc<EntityHandler>,
        conf: &ServerConf,
        world: &WorldProfile,
        width: i32,
        height: i32,
    ) -> io::Result<RealmScene> {
        let mut scenery = Vec::new();
        for p in world.scenery_locs(conf) {
            scenery.extend(scenery_locs::load(&p)?);
        }
        let mut boundaries = Vec::new();
        for p in world.boundary_locs(conf) {
            boundaries.extend(boundary_locs::load(&p)?);
        }
        let landscape: Rc<LandscapeSource> = Rc::new(world.open_landscape(conf)?);
        let mut renderer = WorldRenderer::with_defs(defs, width, height, SPAN);
        let provider = LandscapeSectorProvider::new(landscape);
        let provider = Rc::new(RefCell::new(provider));
        provider.borrow_mut().set_stripping(false);
        renderer.set_sector_provider(Box::new(Shared(provider)));
        renderer.load_models();
        Ok(RealmScene {
            renderer,
            scenery,
            boundaries,
            booted: HashMap::new(),
            added: Vec::new(),
            hidden: Vec::new(),
            lifted: Vec::new(),
            changes: Vec::new(),
            occupied: BTreeSet::new(),
            buildings: None,
            floor: -1,
            origin_x: 0,
            origin_z: 0,
        })
    }

    /// `show`: the window holding server tile `x, z` of `floor` loaded, unless it is already; the picture's entities
    /// cleared either way.
    pub fn show(&mut self, floor: i32, x: i32, z: i32) {
        let ox = (x.div_euclid(SECTOR) - 1) * SECTOR;
        let oz = (z.div_euclid(SECTOR) - 1) * SECTOR;
        self.renderer.clear_entities();
        self.occupied.clear();
        if floor == self.floor && ox == self.origin_x && oz == self.origin_z {
            return;
        }
        // Held only once whole: a show that panics leaves none held, and the next loads again.
        self.floor = -1;
        self.buildings = None;
        self.booted.clear();
        self.added.clear();
        self.hidden.clear();
        self.lifted.clear();
        self.changes.clear();
        // The client numbers the sector at the server's tile 0, 0 as 48 across and 37 down, and loads from the sector
        // before the one nearest the tile it is given.
        self.renderer.load_region((ox / SECTOR + 49) * SECTOR + 23, (oz / SECTOR + 38) * SECTOR + 23, floor);
        for i in 0..self.scenery.len() {
            let loc = self.scenery[i];
            let y = loc.pos.y;
            if y.div_euclid(FLOOR_HEIGHT) != floor {
                continue;
            }
            let lx = loc.pos.x - ox;
            let lz = y.rem_euclid(FLOOR_HEIGHT) - oz;
            if in_window(lx, lz) {
                self.renderer.world().register_object_dir(lx, lz, loc.direction);
                self.renderer.world().add_game_object_update_collision_map(lx, lz, loc.id, false);
                let m = self.renderer.place_object_client(loc.id, lx, lz, loc.direction);
                self.put(key(false, lx, lz, 0), loc.id, loc.direction, m);
            }
        }
        for i in 0..self.boundaries.len() {
            let loc = self.boundaries[i];
            let y = loc.pos.y;
            if y.div_euclid(FLOOR_HEIGHT) != floor {
                continue;
            }
            let lx = loc.pos.x - ox;
            let lz = y.rem_euclid(FLOOR_HEIGHT) - oz;
            if in_window(lx, lz) {
                let m = self.renderer.place_boundary_client(loc.id, lx, lz, loc.direction);
                self.put(key(true, lx, lz, loc.direction), loc.id, loc.direction, m);
            }
        }
        self.buildings = Some(Buildings::new(self.renderer.world(), floor));
        self.floor = floor;
        self.origin_x = ox;
        self.origin_z = oz;
    }

    /// `change`: the server's changes, all of them, in place of those applied before.
    pub fn change(&mut self, now: &[Change]) {
        if now == self.changes.as_slice() {
            return;
        }
        for m in self.added.drain(..) {
            self.renderer.remove_model(&m);
        }
        for m in self.hidden.drain(..) {
            self.renderer.add_model(&m);
        }
        for l in self.lifted.drain(..).rev() {
            self.renderer.set_item_lift(l.lx, l.lz, l.before);
        }
        self.changes = now.to_vec();
        if self.floor < 0 {
            return;
        }
        let mut overrides: LinkedHashMap<i64, Change> = LinkedHashMap::new();
        for c in &self.changes {
            let lx = c.x - self.origin_x;
            let lz = c.y.rem_euclid(FLOOR_HEIGHT) - self.origin_z;
            if c.y.div_euclid(FLOOR_HEIGHT) != self.floor || !in_window(lx, lz) {
                continue;
            }
            let k = key(c.boundary, lx, lz, if c.boundary { c.direction } else { 0 });
            let replace = match overrides.peek(&k) {
                None => true,
                Some(held) => held.id < 0 && c.id >= 0,
            };
            if replace {
                overrides.put(k, *c);
            }
        }
        let entries: Vec<(i64, Change)> = overrides.iter().map(|(&k, &c)| (k, c)).collect();
        for (k, c) in entries {
            let dir = c.direction & 7;
            let b = self.booted.get(&k);
            let unchanged = match b {
                Some(b) => b.id == c.id && (c.boundary || (b.direction & 7) == dir),
                None => c.id < 0,
            };
            if unchanged {
                continue;
            }
            if let Some(b) = b {
                let model = b.model.clone();
                self.renderer.remove_model(&model);
                self.hidden.push(model);
            }
            let lx = c.x - self.origin_x;
            let lz = c.y.rem_euclid(FLOOR_HEIGHT) - self.origin_z;
            if c.id >= 0 {
                if !c.boundary {
                    self.lifted.push(Lift { lx, lz, before: self.renderer.item_lift(lx, lz) });
                }
                let m = if c.boundary {
                    self.renderer.place_boundary_client(c.id, lx, lz, dir)
                } else {
                    self.renderer.place_object_client(c.id, lx, lz, dir)
                };
                if let Some(m) = m {
                    self.added.push(m);
                }
                if !c.boundary {
                    let lift = self.renderer.defs().object_def(c.id).ground_item_var;
                    self.renderer.set_item_lift(lx, lz, Some(lift));
                }
            } else if !c.boundary {
                self.lifted.push(Lift { lx, lz, before: self.renderer.item_lift(lx, lz) });
                self.renderer.set_item_lift(lx, lz, None);
            }
        }
    }

    fn put(&mut self, key: i64, id: i32, direction: i32, model: Option<ModelRef>) {
        if let Some(model) = model {
            self.booted.entry(key).or_insert(Placed { id, direction, model });
        }
    }

    /// `holds`: whether server tile `x, z` lies in the window shown.
    pub fn holds(&self, x: i32, z: i32) -> bool {
        self.floor >= 0 && in_window(x - self.origin_x, z - self.origin_z)
    }

    /// `groundY`: the ground's height at server world units `x, z`; 0 outside the window.
    pub fn ground_y(&self, x: i32, z: i32) -> i32 {
        let lx = x - self.origin_x * TILE;
        let lz = z - self.origin_z * TILE;
        if self.holds(x.div_euclid(TILE), z.div_euclid(TILE)) { self.renderer.elevation(lx, lz) } else { 0 }
    }

    pub fn add_player_on_tile(
        &mut self,
        x: i32,
        z: i32,
        dir: i32,
        layers: [i32; 12],
        hair: i32,
        top: i32,
        bottom: i32,
        skin: i32,
    ) {
        self.add_player(
            x * TILE + TILE / 2,
            z * TILE + TILE / 2,
            dir,
            0,
            layers,
            hair,
            top,
            bottom,
            skin,
            Overhead::none(),
        );
    }

    pub fn add_player(
        &mut self,
        x: i32,
        z: i32,
        dir: i32,
        step_frame: i32,
        layers: [i32; 12],
        hair: i32,
        top: i32,
        bottom: i32,
        skin: i32,
        over: Overhead,
    ) {
        let tx = x.div_euclid(TILE);
        let tz = z.div_euclid(TILE);
        if self.holds(tx, tz) {
            self.renderer.add_player(
                x - self.origin_x * TILE,
                z - self.origin_z * TILE,
                dir,
                step_frame,
                layers,
                hair,
                top,
                bottom,
                skin,
                over,
            );
            self.occupy(tx - self.origin_x, tz - self.origin_z);
        }
    }

    pub fn add_npc_on_tile(&mut self, x: i32, z: i32, dir: i32, id: i32) {
        self.add_npc(x * TILE + TILE / 2, z * TILE + TILE / 2, dir, 0, id, Overhead::none());
    }

    /// `addNpc`: `getNpcDef` gives Ana for an id it lacks, so every id is drawn.
    pub fn add_npc(&mut self, x: i32, z: i32, dir: i32, step_frame: i32, id: i32, over: Overhead) {
        let tx = x.div_euclid(TILE);
        let tz = z.div_euclid(TILE);
        if self.holds(tx, tz) {
            self.renderer.add_npc(x - self.origin_x * TILE, z - self.origin_z * TILE, dir, step_frame, id, over);
            self.occupy(tx - self.origin_x, tz - self.origin_z);
        }
    }

    pub fn add_projectile(
        &mut self,
        from_x: i32,
        from_z: i32,
        to_x: i32,
        to_z: i32,
        caster_npc_id: i32,
        sprite: i32,
        range: i32,
    ) {
        if self.holds(from_x.div_euclid(TILE), from_z.div_euclid(TILE))
            && self.holds(to_x.div_euclid(TILE), to_z.div_euclid(TILE))
        {
            self.renderer.add_projectile(
                from_x - self.origin_x * TILE,
                from_z - self.origin_z * TILE,
                to_x - self.origin_x * TILE,
                to_z - self.origin_z * TILE,
                caster_npc_id,
                sprite,
                range,
            );
        }
    }

    pub fn add_teleport_bubble(&mut self, x: i32, z: i32, kind: i32, time: i32) {
        if self.holds(x, z) {
            self.renderer.add_teleport_bubble(x - self.origin_x, z - self.origin_z, kind, time);
        }
    }

    pub fn set_frame_counter(&mut self, frame_counter: i32) {
        self.renderer.set_frame_counter(frame_counter);
    }

    pub fn add_item(&mut self, x: i32, z: i32, id: i32) {
        if self.holds(x, z) {
            self.renderer.add_item(x - self.origin_x, z - self.origin_z, id);
        }
    }

    /// `render`: the picture, orthographic at `scale`, the buildings the picture's players and npcs stand in opened.
    pub fn render(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        pitch1024: i32,
        yaw1024: i32,
        distance: i32,
        scale: i32,
        background: i32,
    ) -> IntImage {
        self.renderer.set_orthographic(scale);
        self.renderer.set_background(background);
        if let Some(buildings) = self.buildings.as_mut() {
            for &b in &self.occupied {
                buildings.open(b);
            }
        }
        let img = self.renderer.render_looking_at(
            x - self.origin_x * TILE,
            y,
            z - self.origin_z * TILE,
            pitch1024,
            yaw1024,
            distance,
        );
        if let Some(buildings) = self.buildings.as_mut() {
            buildings.close_all();
        }
        img
    }

    fn occupy(&mut self, lx: i32, lz: i32) {
        let b = self.buildings.as_ref().map_or(-1, |bs| bs.indoors_at(lx, lz));
        if b >= 0 {
            self.occupied.insert(b);
        }
    }
}

fn key(boundary: bool, lx: i32, lz: i32, direction: i32) -> i64 {
    (i64::from(boundary) << 40) | (i64::from(lx) << 24) | (i64::from(lz) << 8) | i64::from(direction & 0xFF)
}

fn in_window(lx: i32, lz: i32) -> bool {
    (0..SPAN * SECTOR).contains(&lx) && (0..SPAN * SECTOR).contains(&lz)
}
