//! `NavLayersController`: serves the navigation's per-floor layers under `/api/map`: the collision map's walking
//! components and the danger the lowest-level account meets. Each is computed at its first ask and kept; the danger
//! loads [`MapNav::pathfinder`].

use std::sync::{Arc, Mutex, OnceLock};

use fastrsc_game_data::world::collision_map::FLOOR_COUNT;
use fastrsc_game_data::world::component_tiles;
use fastrsc_http::{Body, Entity, Failure, Reply, Request, Response, Site};
use fastrsc_nav::probe::nav_danger_export::{FloorTiles, NavDangerExport};

use super::MapNav;
use super::danger_renderer;
use super::map_controller::floor_var;

pub struct NavLayersController {
    nav: Arc<dyn MapNav>,
    components_cache: Mutex<Vec<Option<Arc<Vec<u8>>>>>,
    danger_png_cache: Mutex<Vec<Option<Arc<Vec<u8>>>>>,
    danger_tiles_cache: Mutex<Vec<Option<Arc<FloorTiles>>>>,
    danger: OnceLock<NavDangerExport<'static>>,
}

/// An answer of the controller's: what its `ResponseEntity` holds.
pub enum Layer {
    NotFound,
    Bytes(&'static str, Arc<Vec<u8>>),
    Tiles(Arc<FloorTiles>),
}

pub fn register(site: &mut Site, nav: Arc<dyn MapNav>) -> Result<(), String> {
    let c = Arc::new(NavLayersController::new(nav));
    let reply = |l: Result<Layer, Failure>| l.map(Layer::reply);
    let a = Arc::clone(&c);
    site.route(&["GET"], &["/api/map/floor/{floor}.components.bin"], move |req: &mut Request, _: &mut Response| {
        reply(Ok(a.floor_components(floor_var(req)?)))
    })?;
    let a = Arc::clone(&c);
    site.route(&["GET"], &["/api/map/floor/{floor}.danger.png"], move |req: &mut Request, _: &mut Response| {
        reply(a.floor_danger_png(floor_var(req)?))
    })?;
    site.route(&["GET"], &["/api/map/floor/{floor}.danger.json"], move |req: &mut Request, _: &mut Response| {
        reply(c.floor_danger_tiles(floor_var(req)?))
    })
}

impl Layer {
    fn reply(self) -> Reply {
        match self {
            Layer::NotFound => Reply::Entity(Entity::new(404)),
            Layer::Bytes(t, b) => {
                Reply::Entity(Entity::new(200).header("Content-Type", t).body(Body::Bytes(b.as_ref().clone())))
            }
            Layer::Tiles(t) => Reply::Entity(Entity::new(200).body(Body::Json(tiles_json(&t)))),
        }
    }
}

/// `NavDangerExport.FloorTiles` as Jackson writes the record.
pub fn tiles_json(t: &FloorTiles) -> String {
    let ints = |v: &[i32]| v.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    format!(
        "{{\"floor\":{},\"combatLevel\":{},\"ceiling\":{},\"x\":[{}],\"z\":[{}],\"v\":[{}]}}",
        t.floor,
        t.combat_level,
        t.ceiling,
        ints(&t.x),
        ints(&t.z),
        ints(&t.v)
    )
}

fn cached<T>(
    cache: &Mutex<Vec<Option<Arc<T>>>>,
    floor: i32,
    make: impl FnOnce() -> Result<T, Failure>,
) -> Result<Arc<T>, Failure> {
    if let Some(v) = cache.lock().unwrap()[floor as usize].clone() {
        return Ok(v);
    }
    let v = Arc::new(make()?);
    cache.lock().unwrap()[floor as usize] = Some(Arc::clone(&v));
    Ok(v)
}

impl NavLayersController {
    pub fn new(nav: Arc<dyn MapNav>) -> NavLayersController {
        let empty = || Mutex::new(vec![None; FLOOR_COUNT as usize]);
        NavLayersController {
            nav,
            components_cache: empty(),
            danger_png_cache: empty(),
            danger_tiles_cache: Mutex::new(vec![None; FLOOR_COUNT as usize]),
            danger: OnceLock::new(),
        }
    }

    pub fn floor_components(&self, floor: i32) -> Layer {
        if !(0..FLOOR_COUNT).contains(&floor) {
            return Layer::NotFound;
        }
        let bin = cached(&self.components_cache, floor, || {
            Ok(component_tiles::encode(self.nav.server_data().collision_map(), floor))
        })
        .expect("encoding fails nothing");
        Layer::Bytes("application/octet-stream", bin)
    }

    pub fn floor_danger_png(&self, floor: i32) -> Result<Layer, Failure> {
        if !(0..FLOOR_COUNT).contains(&floor) {
            return Ok(Layer::NotFound);
        }
        let png = cached(&self.danger_png_cache, floor, || Ok(danger_renderer::render_png(floor, self.danger()?)))?;
        Ok(Layer::Bytes("image/png", png))
    }

    pub fn floor_danger_tiles(&self, floor: i32) -> Result<Layer, Failure> {
        if !(0..FLOOR_COUNT).contains(&floor) {
            return Ok(Layer::NotFound);
        }
        Ok(Layer::Tiles(cached(&self.danger_tiles_cache, floor, || Ok(self.danger()?.tiles(floor)))?))
    }

    /// The danger map of a level-0 account, as every viewer is shown it; a planner that fails to resolve fails the
    /// request, as the Java's exception does.
    fn danger(&self) -> Result<&NavDangerExport<'static>, Failure> {
        if let Some(d) = self.danger.get() {
            return Ok(d);
        }
        static BUILDING: Mutex<()> = Mutex::new(());
        let _held = BUILDING.lock().unwrap();
        if let Some(d) = self.danger.get() {
            return Ok(d);
        }
        let d = NavDangerExport::build(self.nav.pathfinder(), 0).map_err(|_| Failure::Thrown(500))?;
        Ok(self.danger.get_or_init(|| d))
    }
}
