//! `DerivedArms` (nav's transport tests): a constant's transports in a world, by name.

use std::collections::BTreeMap;

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::transports::all_transports;
use fastrsc_nav::transports::spec::transport_def::TransportDef;

/// Java's `List<Point>.toString()`: `[(x, y), (x, y)]`.
pub fn points(ps: &[Point]) -> String {
    let parts: Vec<String> = ps.iter().map(Point::to_string).collect();
    format!("[{}]", parts.join(", "))
}

/// Each transport's name, mapped to its entries and the landing from the first: `[e] -> d`.
pub fn arms(constant: &dyn TransportDef, env: &ServerData) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for t in constant.expand(env) {
        let entries = t.entries();
        let e = entries[0];
        out.insert(t.name().to_string(), format!("{} -> {}", points(&entries), t.destination_from(e)));
    }
    out
}

/// As [`arms`], for the placement on `tile` only.
pub fn arms_at(constant: &dyn TransportDef, env: &ServerData, tile: Point) -> BTreeMap<String, String> {
    let placement = all_transports::placement_key(constant.name(), tile);
    arms(constant, env)
        .into_iter()
        .filter(|(name, _)| *name == placement || name.starts_with(&format!("{placement}#")))
        .collect()
}

pub fn placed(env: &ServerData, id: i32, x: i32, z: i32) -> bool {
    env.scenery_locs().iter().any(|l| l.id == id && l.pos.x == x && l.pos.y == z)
}
