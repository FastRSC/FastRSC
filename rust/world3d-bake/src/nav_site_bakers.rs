//! The route planner's layers of a static site (`NavSnapshotBaker`, `DangerBaker`, `ComponentsBaker`,
//! `TransportsBaker`): the world's snapshot the pages' planner rebuilds it from, and per floor its danger, walking
//! components and transports. Java's `main`s of each, which resolve a world from the environment, are not here: the
//! site's bake ([`fastrsc_map_bake`]'s `bake_site`) is their one caller.

use std::io;
use std::path::Path;
use std::time::Instant;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::server_data_snapshot;
use fastrsc_game_data::world::collision_map::{FLOOR_COUNT, FLOOR_HEIGHT};
use fastrsc_game_data::world::component_tiles;
use fastrsc_map::json::Value;
use fastrsc_nav::cache::NavCaches;
use fastrsc_nav::pathfinder::Pathfinder;
use fastrsc_nav::probe::nav_danger_export::{FloorTiles, NavDangerExport};
use fastrsc_nav::probe::transport_labels;
use fastrsc_nav::transport::{self, Transport};

use crate::bake_json::{self, int, ints, text};

/// The snapshot's path, relative to the site root.
pub const SNAPSHOT: &str = "api/nav/world.snap.gz";

/// `NavSnapshotBaker.export`: writes the snapshot of `data`, a world of `conf`.
pub fn export_snapshot(conf: &ServerConf, data: &ServerData, site_root: &Path) -> io::Result<()> {
    let t0 = Instant::now();
    let bytes = server_data_snapshot::write(conf, data)?;
    let out = site_root.join(SNAPSHOT);
    std::fs::create_dir_all(out.parent().expect("a folder"))?;
    std::fs::write(&out, fastrsc_java::zip::gzip(6, &bytes))?;
    println!(
        "nav snapshot ({}): {} KB, {} KB gzipped, in {} ms -> {}",
        data.world().name(),
        bytes.len() >> 10,
        std::fs::metadata(&out)?.len() >> 10,
        t0.elapsed().as_millis(),
        out.display()
    );
    Ok(())
}

/// `DangerBaker.export`: each floor's `api/map/floor/<n>.danger.json`, for an account of combat level 0.
pub fn export_danger(data: &ServerData, site_root: &Path) -> io::Result<()> {
    let t0 = Instant::now();
    let pf = Pathfinder::load(data, NavCaches::none()).map_err(io::Error::other)?;
    let danger = NavDangerExport::build(&pf, 0).map_err(io::Error::other)?;
    let dir = site_root.join("api/map/floor");
    std::fs::create_dir_all(&dir)?;
    let mut tiles = 0;
    for floor in 0..FLOOR_COUNT {
        let t = danger.tiles(floor);
        tiles += t.v.len();
        bake_json::write(&dir.join(format!("{floor}.danger.json")), &floor_tiles(&t))?;
    }
    println!("danger zones: {tiles} tiles in {} ms -> {}", t0.elapsed().as_millis(), dir.display());
    Ok(())
}

fn floor_tiles(t: &FloorTiles) -> Value {
    Value::object(vec![
        ("floor", int(t.floor)),
        ("combatLevel", int(t.combat_level)),
        ("ceiling", int(t.ceiling)),
        ("x", ints(&t.x)),
        ("z", ints(&t.z)),
        ("v", ints(&t.v)),
    ])
}

/// `ComponentsBaker.export`: each floor's `api/map/floor/<n>.components.bin` ([`component_tiles::encode`]).
pub fn export_components(data: &ServerData, site_root: &Path) -> io::Result<()> {
    let t0 = Instant::now();
    let dir = site_root.join("api/map/floor");
    std::fs::create_dir_all(&dir)?;
    let map = data.collision_map();
    for floor in 0..FLOOR_COUNT {
        std::fs::write(dir.join(format!("{floor}.components.bin")), component_tiles::encode(map, floor))?;
    }
    println!("walking components: {} in {} ms -> {}", map.component_count(), t0.elapsed().as_millis(), dir.display());
    Ok(())
}

/// One transport on one floor, in floor-local tiles. `anchor` (its scenery) and `boundary` (its wall object, `dir`
/// negative when any edge matches) are none unless one stands on this floor. The landing `dx, dz` on `dfloor` is the
/// one from the first entry here; `per_entry` says the landing differs by entry tile, as a ladder's does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FloorTransport {
    pub name: String,
    pub label: String,
    pub req: Option<String>,
    pub anchor: Option<(i32, i32)>,
    pub boundary: Option<(i32, i32, i32)>,
    pub entries: Vec<(i32, i32)>,
    pub dx: i32,
    pub dz: i32,
    pub dfloor: i32,
    pub per_entry: bool,
}

/// `TransportsBaker.export`: each floor's `api/map/floor/<n>.transports.json`.
pub fn export_transports(data: &ServerData, site_root: &Path) -> io::Result<()> {
    let t0 = Instant::now();
    let pf = Pathfinder::load(data, NavCaches::none()).map_err(io::Error::other)?;
    let transports = pf.transports();
    let dir = site_root.join("api/map/floor");
    std::fs::create_dir_all(&dir)?;
    let mut written = 0;
    for floor in 0..FLOOR_COUNT {
        let out = floor_transports(transports.iter().map(|t| t.as_ref()), floor, data);
        written += out.len();
        let file = Value::object(vec![
            ("world", Value::str(data.world().name())),
            ("transports", Value::Array(out.iter().map(floor_transport).collect())),
        ]);
        bake_json::write(&dir.join(format!("{floor}.transports.json")), &file)?;
    }
    println!("transports: {written} placed in {} ms -> {}", t0.elapsed().as_millis(), dir.display());
    Ok(())
}

fn tile(t: Option<(i32, i32)>) -> Value {
    t.map_or(Value::Null, |(x, z)| Value::object(vec![("x", int(x)), ("z", int(z))]))
}

fn floor_transport(t: &FloorTransport) -> Value {
    Value::object(vec![
        ("name", Value::str(&t.name)),
        ("label", Value::str(&t.label)),
        ("req", text(t.req.as_deref())),
        ("anchor", tile(t.anchor)),
        (
            "boundary",
            t.boundary.map_or(Value::Null, |(x, z, dir)| {
                Value::object(vec![("x", int(x)), ("z", int(z)), ("dir", int(dir))])
            }),
        ),
        ("entries", Value::Array(t.entries.iter().map(|&e| tile(Some(e))).collect())),
        ("dx", int(t.dx)),
        ("dz", int(t.dz)),
        ("dfloor", int(t.dfloor)),
        ("perEntry", Value::Bool(t.per_entry)),
    ])
}

/// The transports with an entry on `floor`, in registry order, each with its entries there.
pub fn floor_transports<'t>(
    transports: impl Iterator<Item = &'t dyn Transport>,
    floor: i32,
    defs: &ServerData,
) -> Vec<FloorTransport> {
    let base = floor * FLOOR_HEIGHT;
    let end = base + FLOOR_HEIGHT;
    let mut out: Vec<FloorTransport> = Vec::new();
    for t in transports {
        let entries = t.entries();
        let mut g: Option<FloorTransport> = None;
        for e in entries {
            if e.y < base || e.y >= end {
                continue;
            }
            let g = g.get_or_insert_with(|| {
                let dest = t.destination_from(e);
                let dfloor = dest.y / FLOOR_HEIGHT;
                let b = t.boundary();
                let wall_tile = b.as_ref().and_then(|b| on_floor(Some(Point::of(b.x, b.y)), base));
                FloorTransport {
                    name: t.name().to_string(),
                    label: transport_labels::of(t, defs),
                    req: transport::requirement_text(t, defs.item_defs()),
                    anchor: on_floor(t.scenery_anchor(), base),
                    boundary: wall_tile.map(|(x, z)| (x, z, b.as_ref().expect("a wall").dir)),
                    entries: Vec::new(),
                    dx: dest.x,
                    dz: dest.y - dfloor * FLOOR_HEIGHT,
                    dfloor,
                    per_entry: t.landing_depends_on_entry(),
                }
            });
            g.entries.push((e.x, e.y - base));
        }
        out.extend(g);
    }
    out
}

fn on_floor(p: Option<Point>, base: i32) -> Option<(i32, i32)> {
    p.filter(|p| p.y >= base && p.y < base + FLOOR_HEIGHT).map(|p| (p.x, p.y - base))
}
