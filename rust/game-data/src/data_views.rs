//! `DataViews`: the server data as the pages read it, as JSON values written as Jackson writes the Java's records.

use std::io;

use fastrsc_map::json::Value;

use crate::defs::{ItemDefs, NpcDefs, boundary_locs, npc_locs, scenery_locs};
use crate::error;
use crate::server_conf::ServerConf;
use crate::server_properties::ServerProperties;
use crate::world_profile::WorldProfile;

/// WorldLoader.java:531 at df86308af.
const FLOOR_HEIGHT: i32 = 944;

fn int(v: i32) -> Value {
    Value::Int(i64::from(v))
}

fn opt_str(s: Option<&str>) -> Value {
    s.map_or(Value::Null, Value::str)
}

/// Each spawn by its index in the server's order, with its NPC's name.
pub fn spawns(locs: &[npc_locs::Spawn], defs: Option<&NpcDefs>) -> Vec<Value> {
    locs.iter()
        .enumerate()
        .map(|(i, s)| {
            Value::object(vec![
                ("serverIndex", int(i as i32)),
                ("id", int(s.id)),
                ("name", opt_str(defs.and_then(|d| d.name_of(s.id)))),
                ("x", int(s.start.x)),
                ("z", int(s.start.z)),
                ("minX", int(s.min.x)),
                ("minZ", int(s.min.z)),
                ("maxX", int(s.max.x)),
                ("maxZ", int(s.max.z)),
            ])
        })
        .collect()
}

/// Every NPC def, its respawn time scaled to seconds.
pub fn npc_defs(defs: &NpcDefs, respawn_scale: f64) -> Vec<Value> {
    (0..defs.size())
        .filter_map(|id| defs.get(id).map(|d| (id, d)))
        .map(|(id, d)| {
            Value::object(vec![
                ("id", int(d.id)),
                ("name", opt_str(d.name.as_deref())),
                ("description", opt_str(d.description.as_deref())),
                ("combatLevel", int(d.combat_level)),
                ("hits", int(d.hits)),
                ("attack", int(d.attack)),
                ("strength", int(d.strength)),
                ("defense", int(d.defense)),
                ("maxHit", int(d.max_hit())),
                ("attackable", Value::Bool(d.attackable)),
                ("aggressive", Value::Bool(defs.is_aggressive(id))),
                ("ranged", Value::Bool(d.ranged)),
                ("members", Value::Bool(d.members)),
                ("respawnSeconds", int(respawn_seconds(d.respawn_time, respawn_scale))),
            ])
        })
        .collect()
}

pub fn respawn_seconds(respawn_time: i32, respawn_scale: f64) -> i32 {
    if respawn_time <= 0 {
        return 0;
    }
    (fastrsc_java::number::round(f64::from(respawn_time) * respawn_scale) as i32).max(1)
}

/// The world conf's `npc_respawn_multiplier`; 1 for no conf or no such key.
pub fn npc_respawn_scale(conf: &ServerConf, world: &WorldProfile) -> io::Result<f64> {
    let file = conf.server_dir()?.join(format!("{}.conf", world.name()));
    if !file.exists() {
        return Ok(1.0);
    }
    match ServerProperties::load(&file)?.string("npc_respawn_multiplier") {
        None => Ok(1.0),
        Some(v) => fastrsc_java::decimal::parse_double(v).map_err(|_| error(format!("For input string: \"{v}\""))),
    }
}

pub fn scenery(locs: &[scenery_locs::Loc]) -> Vec<Value> {
    locs.iter()
        .map(|loc| {
            let y = loc.pos.y;
            Value::object(vec![
                ("id", int(loc.id)),
                ("dir", int(loc.direction)),
                ("x", int(loc.pos.x)),
                ("z", int(y % FLOOR_HEIGHT)),
                ("floor", int(y / FLOOR_HEIGHT)),
            ])
        })
        .collect()
}

pub fn boundaries(locs: &[boundary_locs::Loc]) -> Value {
    let out = locs
        .iter()
        .map(|b| {
            let y = b.pos.y;
            Value::object(vec![
                ("id", int(b.id)),
                ("x", int(b.pos.x)),
                ("z", int(y % FLOOR_HEIGHT)),
                ("floor", int(y / FLOOR_HEIGHT)),
                ("dir", int(b.direction)),
            ])
        })
        .collect();
    Value::object(vec![("boundaries", Value::Array(out))])
}

/// Each appearance sprite's item names, the sprites in the order first worn, as a JSON object.
pub fn wearables(defs: Option<&ItemDefs>) -> Value {
    let mut out: Vec<(String, Vec<Option<String>>)> = Vec::new();
    if let Some(defs) = defs {
        for id in 0..defs.size() {
            let Some(e) = defs.get(id).filter(|e| e.wearable && e.appearance_id > 0) else { continue };
            let key = e.appearance_id.to_string();
            let at = match out.iter().position(|(k, _)| *k == key) {
                Some(at) => at,
                None => {
                    out.push((key, Vec::new()));
                    out.len() - 1
                }
            };
            if !out[at].1.contains(&e.name) {
                out[at].1.push(e.name.clone());
            }
        }
    }
    Value::Object(
        out.into_iter()
            .map(|(k, names)| (k, Value::Array(names.iter().map(|n| opt_str(n.as_deref())).collect())))
            .collect(),
    )
}
