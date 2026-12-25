//! `MapController`: serves what the 2D map draws of the application's own world rather than of its bake
//! ([`super::BakedWorld`]), under `/api/map`: the floors' dimensions, and each floor's features as GeoJSON with the
//! transports among them that [`MapNav::transports`] gives, each built once and kept. The pathfinder's own layers are
//! [`super::nav_layers_controller`]'s.

use std::sync::{Arc, Mutex};

use fastrsc_game_data::world::collision_map::{FLOOR_COUNT, FLOOR_HEIGHT, WIDTH};
use fastrsc_http::{Body, Entity, Failure, Reply, Request, Response, Site};
use fastrsc_nav::transport::Transport;
use sha2::{Digest, Sha256};

use super::MapNav;
use super::baked_files;

/// A floor's GeoJSON as sent, plain and gzipped, and its tag.
struct Floor {
    json: Vec<u8>,
    gzipped: Vec<u8>,
    etag: String,
}

pub struct MapController {
    nav: Arc<dyn MapNav>,
    floor_cache: Mutex<Vec<Option<Arc<Floor>>>>,
}

pub fn register(site: &mut Site, nav: Arc<dyn MapNav>) -> Result<(), String> {
    let c = Arc::new(MapController { nav, floor_cache: Mutex::new(vec![None; FLOOR_COUNT as usize]) });
    site.route(&["GET"], &["/api/map/floors"], |_: &mut Request, _: &mut Response| Ok(floors()))?;
    site.route(&["GET"], &["/api/map/floor/{floor}.geojson"], move |req: &mut Request, _: &mut Response| c.floor(req))
}

/// `{"floors": [0, …], "width": …, "floorHeight": …}`.
fn floors() -> Reply {
    let floors: Vec<String> = (0..FLOOR_COUNT).map(|f| f.to_string()).collect();
    Reply::Body(Body::Json(format!(
        "{{\"floors\":[{}],\"width\":{WIDTH},\"floorHeight\":{FLOOR_HEIGHT}}}",
        floors.join(",")
    )))
}

/// The `@PathVariable int`: a value that is no int is a 400 (`MethodArgumentTypeMismatchException`).
pub(crate) fn floor_var(req: &Request) -> Result<i32, Failure> {
    let v = req.var("floor").unwrap_or_default();
    fastrsc_java::number::parse_int(fastrsc_java::string::trim(v), 10).map_err(|_| Failure::status(400))
}

impl MapController {
    fn floor(&self, req: &mut Request) -> Result<Reply, Failure> {
        let floor = floor_var(req)?;
        let asked = req.header("If-None-Match").map(str::to_string);
        if !(0..FLOOR_COUNT).contains(&floor) {
            return Ok(Reply::Entity(Entity::new(404)));
        }
        let cached = self.floor_cache.lock().unwrap()[floor as usize].clone();
        let f = match cached {
            Some(f) => f,
            None => {
                let f = Arc::new(self.build(floor));
                self.floor_cache.lock().unwrap()[floor as usize] = Some(Arc::clone(&f));
                f
            }
        };
        let gzip = baked_files::takes_gzip(req.headers("Accept-Encoding")).map_err(|_| Failure::Thrown(500))?;
        let etag = format!("\"{}{}\"", f.etag, if gzip { "-gz" } else { "" });
        let ok = |status: u16| {
            Entity::new(status)
                .header("Cache-Control", "no-cache")
                .header("ETag", &etag)
                .header("Vary", "Accept-Encoding")
        };
        if baked_files::matches(asked.as_deref(), &f.etag) {
            return Ok(Reply::Entity(ok(304)));
        }
        let mut e = ok(200);
        if gzip {
            e = e.header("Content-Encoding", "gzip");
        }
        let body = if gzip { f.gzipped.clone() } else { f.json.clone() };
        Ok(Reply::Entity(e.header("Content-Type", "application/geo+json").body(Body::Bytes(body))))
    }

    fn build(&self, floor: i32) -> Floor {
        let env = self.nav.server_data();
        let transports = self.nav.transports();
        let list: Vec<&dyn Transport> = transports.iter().map(|t| t.as_ref()).collect();
        let fc = fastrsc_map2d::geojson::build_floor(
            floor,
            env.boundary_locs(),
            env.door_defs(),
            env.scenery_locs(),
            env.object_defs(),
            Some(&list),
            env.npc_locs(),
            Some(env.npc_defs()),
            Some(env),
        );
        let json = fc.to_json().into_bytes();
        let gzipped = fastrsc_java::zip::gzip(6, &json);
        let digest = Sha256::digest(&json);
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        Floor { json, gzipped, etag: hex[..16].to_string() }
    }
}
