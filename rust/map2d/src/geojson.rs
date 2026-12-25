//! `MapGeoJsonExporter`: a floor's doors, transports and NPC spawns as a GeoJSON FeatureCollection, in floor-local
//! tile coordinates.

use std::collections::{HashMap, HashSet};

use fastrsc_game_data::defs::{DoorDefs, NpcDefs, ObjectDefs, boundary_locs, npc_locs, scenery_locs};
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{FLOOR_HEIGHT, WIDTH};
use fastrsc_map::json::Value;
use fastrsc_nav::probe::transport_labels;
use fastrsc_nav::transport::{self, Transport};

/// The floor's features: each door, boundary or scenery, a `LineString` along the edge it walls (`kind` `door`), but
/// those a transport stands for; each transport's entry on the floor, a `Point` at the tile's centre (`kind`
/// `transport`, with its landing and requirement); each NPC spawn (`kind` `npcSpawn`), a `Point` at its start tile's
/// centre and, when it wanders, a `Polygon` over its whole box, its `serverIndex` its position in `npc_locs`. A spawn
/// of a negative id never enters the world and is left out. `defs` names the items a requirement asks for.
#[allow(clippy::too_many_arguments)]
pub fn build_floor(
    floor: i32,
    boundary_locs: &[boundary_locs::Loc],
    door_defs: &DoorDefs,
    scenery_locs: &[scenery_locs::Loc],
    object_defs: &ObjectDefs,
    transports: Option<&[&dyn Transport]>,
    npc_locs: &[npc_locs::Spawn],
    npc_defs: Option<&NpcDefs>,
    defs: Option<&ServerData>,
) -> Value {
    let mut features = Vec::new();
    let boundary_anchors = boundary_edges(transports);
    let scenery_anchors = anchor_set(transports);
    append_boundary_doors(&mut features, boundary_locs, door_defs, floor, &boundary_anchors);
    append_scenery_doors(&mut features, scenery_locs, object_defs, floor, &scenery_anchors);
    append_transports(&mut features, transports, floor, defs);
    append_npc_spawns(&mut features, npc_locs, npc_defs, floor);
    Value::object(vec![
        ("type", Value::str("FeatureCollection")),
        ("floor", Value::Int(i64::from(floor))),
        ("features", Value::Array(features)),
    ])
}

fn int(v: i32) -> Value {
    Value::Int(i64::from(v))
}

fn append_npc_spawns(features: &mut Vec<Value>, npc_locs: &[npc_locs::Spawn], npc_defs: Option<&NpcDefs>, floor: i32) {
    let floor_base = floor * FLOOR_HEIGHT;
    let floor_end = floor_base + FLOOR_HEIGHT;
    for (i, s) in npc_locs.iter().enumerate() {
        if s.id < 0 {
            continue;
        }
        let abs_z = s.start.z;
        if abs_z < floor_base || abs_z >= floor_end {
            continue;
        }
        let z_local = abs_z - floor_base;
        let mut point_props = npc_spawn_props(s, i as i32, npc_defs);
        let (min, max) = (s.min, s.max);
        if max.x > min.x || max.z > min.z {
            let za = min.z - floor_base;
            let zb = max.z - floor_base + 1;
            let x0 = min.x;
            let x1 = max.x + 1;
            let ring = [(x0, za), (x1, za), (x1, zb), (x0, zb), (x0, za)];
            let coords = ring.iter().map(|&(x, z)| point(f64::from(x), f64::from(z))).collect();
            features.push(feature(
                "Polygon",
                Value::Array(vec![Value::Array(coords)]),
                npc_spawn_props(s, i as i32, npc_defs),
            ));
            if let Value::Object(p) = &mut point_props {
                p.push(("box".to_string(), Value::Array(vec![int(x0), int(za), int(x1), int(zb)])));
            }
        }
        features.push(feature("Point", point(f64::from(s.start.x) + 0.5, f64::from(z_local) + 0.5), point_props));
    }
}

fn npc_spawn_props(s: &npc_locs::Spawn, server_index: i32, npc_defs: Option<&NpcDefs>) -> Value {
    let mut props = vec![("kind", Value::str("npcSpawn")), ("serverIndex", int(server_index)), ("id", int(s.id))];
    let d = npc_defs.and_then(|defs| defs.get(s.id));
    let name = d.and_then(|d| d.name.as_deref()).filter(|n| !n.is_empty());
    props.push(("name", Value::str(name.map_or_else(|| format!("npc {}", s.id), str::to_string))));
    if let Some(defs) = npc_defs {
        props.push(("aggressive", Value::Bool(defs.is_aggressive(s.id))));
    }
    if let Some(d) = d {
        props.push(("combatLevel", int(d.combat_level)));
        props.push(("hits", int(d.hits)));
        props.push(("attack", int(d.attack)));
        props.push(("strength", int(d.strength)));
        props.push(("defense", int(d.defense)));
        props.push(("attackable", Value::Bool(d.attackable)));
        props.push(("ranged", Value::Bool(d.ranged)));
        props.push(("members", Value::Bool(d.members)));
        props.push(("respawnTime", int(d.respawn_time)));
        if let Some(desc) = d.description.as_deref().filter(|t| !t.is_empty()) {
            props.push(("description", Value::str(desc)));
        }
    }
    Value::object(props)
}

fn append_boundary_doors(
    features: &mut Vec<Value>,
    locs: &[boundary_locs::Loc],
    defs: &DoorDefs,
    floor: i32,
    boundary_anchors: &HashMap<(i32, i32), HashSet<i32>>,
) {
    let floor_base = floor * FLOOR_HEIGHT;
    let floor_end = floor_base + FLOOR_HEIGHT;
    for loc in locs {
        let abs_z = loc.pos.y;
        if abs_z < floor_base || abs_z >= floor_end {
            continue;
        }
        let Some(name) = defs.name(loc.id) else { continue };
        let n = name.to_lowercase();
        if !(n.contains("door") || n.contains("doorframe") || n == "odd looking wall") {
            continue;
        }
        let dir = loc.direction;
        if let Some(claimed) = boundary_anchors.get(&(loc.pos.x, abs_z))
            && (claimed.contains(&dir) || claimed.contains(&-1))
        {
            continue;
        }
        let (x, z) = (f64::from(loc.pos.x), f64::from(abs_z - floor_base));
        // Dir 0 walls the north edge, 1 the east, 2 FULL_BLOCK_A and 3 FULL_BLOCK_B, drawn as the walls draw them
        // (World.java:554 at df86308af).
        let line = match dir {
            0 => [(x, z), (x + 1.0, z)],
            1 => [(x, z), (x, z + 1.0)],
            2 => [(x + 1.0, z), (x, z + 1.0)],
            3 => [(x + 1.0, z + 1.0), (x, z)],
            _ => continue,
        };
        features.push(line_feature(&line, door_props(loc.id, dir, defs.is_openable(loc.id), "boundary")));
    }
}

fn append_scenery_doors(
    features: &mut Vec<Value>,
    locs: &[scenery_locs::Loc],
    defs: &ObjectDefs,
    floor: i32,
    scenery_anchors: &HashSet<(i32, i32)>,
) {
    let floor_base = floor * FLOOR_HEIGHT;
    let floor_end = floor_base + FLOOR_HEIGHT;
    for loc in locs {
        let abs_z = loc.pos.y;
        if abs_z < floor_base || abs_z >= floor_end {
            continue;
        }
        let Some(def) = defs.get(loc.id) else { continue };
        if def.typ != 2 && def.typ != 3 {
            continue;
        }
        let def_name = def.name.as_deref().unwrap_or("").to_lowercase();
        if !(def_name.contains("door") || def_name.contains("gate")) {
            continue;
        }
        let dir = loc.direction;
        // The footprint turns with dir, and a scenery door walls the same edge of each of its tiles
        // (World.java:511 at df86308af).
        let (w, h) = if dir != 0 && dir != 4 { (def.height, def.width) } else { (def.width, def.height) };
        let (dx, dy) = (loc.pos.x, abs_z);
        if scenery_anchors.contains(&(dx, dy)) {
            continue;
        }
        for fx in dx..dx.wrapping_add(w) {
            for fy in dy..dy.wrapping_add(h) {
                if !(floor_base..floor_end).contains(&fy) || !(0..WIDTH).contains(&fx) {
                    continue;
                }
                let (x, z) = (f64::from(fx), f64::from(fy - floor_base));
                // Dir 0 walls the east edge, 2 the south, 4 the west and 6 the north (World.java:525 at df86308af).
                let line = match dir {
                    0 => [(x, z), (x, z + 1.0)],
                    2 => [(x, z + 1.0), (x + 1.0, z + 1.0)],
                    4 => [(x + 1.0, z), (x + 1.0, z + 1.0)],
                    6 => [(x, z), (x + 1.0, z)],
                    _ => continue,
                };
                features.push(line_feature(&line, door_props(loc.id, dir, true, "scenery")));
            }
        }
    }
}

fn append_transports(
    features: &mut Vec<Value>,
    transports: Option<&[&dyn Transport]>,
    floor: i32,
    defs: Option<&ServerData>,
) {
    let Some(transports) = transports else { return };
    let floor_base = floor * FLOOR_HEIGHT;
    let floor_end = floor_base + FLOOR_HEIGHT;
    for (tid, &t) in transports.iter().enumerate() {
        let entries = t.entries();
        if entries.is_empty() {
            continue;
        }
        let anchor =
            t.scenery_anchor().filter(|a| a.y >= floor_base && a.y < floor_end).map(|a| (a.x, a.y - floor_base));
        let wall = t.boundary();
        let b = wall.as_ref().filter(|w| w.y >= floor_base && w.y < floor_end).map(|w| (w.x, w.y - floor_base, w.dir));
        for e in entries {
            if e.y < floor_base || e.y >= floor_end {
                continue;
            }
            let dest = t.destination_from(e);
            let dest_floor = dest.y / FLOOR_HEIGHT;
            let mut props = vec![
                ("kind", Value::str("transport")),
                ("tid", int(tid as i32)),
                ("name", Value::str(t.name())),
                ("label", Value::str(label(t, defs))),
            ];
            if t.landing_depends_on_entry() {
                props.push(("perEntry", Value::Bool(true)));
            }
            props.push(("cost", int(t.cost())));
            props.push(("dx", int(dest.x)));
            props.push(("dz", int(dest.y - dest_floor * FLOOR_HEIGHT)));
            props.push(("dfloor", int(dest_floor)));
            if let Some((ax, az)) = anchor {
                props.push(("ax", int(ax)));
                props.push(("az", int(az)));
            }
            if let Some((bx, bz, bdir)) = b {
                props.push(("bx", int(bx)));
                props.push(("bz", int(bz)));
                props.push(("bdir", int(bdir)));
            }
            let req = match defs {
                None => t.note(),
                Some(d) => transport::requirement_text(t, d.item_defs()),
            };
            if let Some(req) = req {
                props.push(("req", Value::str(req)));
            }
            features.push(feature(
                "Point",
                point(f64::from(e.x) + 0.5, f64::from(e.y - floor_base) + 0.5),
                Value::object(props),
            ));
        }
    }
}

/// `TransportLabels.of(t, defs)`; with no `defs`, only a transport with no engagement has one: Java's label of any
/// other reads the null defs and throws.
fn label(t: &dyn Transport, defs: Option<&ServerData>) -> String {
    match defs {
        Some(d) => transport_labels::of(t, d),
        None if t.engage_spec().is_none() => t.name().to_string(),
        None => panic!("a label for {} reads the defs, and none were given", t.name()),
    }
}

/// Each tile a transport's wall object stands on, with the edges it takes there.
fn boundary_edges(transports: Option<&[&dyn Transport]>) -> HashMap<(i32, i32), HashSet<i32>> {
    let mut out: HashMap<(i32, i32), HashSet<i32>> = HashMap::new();
    for t in transports.unwrap_or(&[]) {
        if let Some(b) = t.boundary() {
            out.entry((b.x, b.y)).or_default().insert(b.dir);
        }
    }
    out
}

/// Each transport's scenery anchor.
fn anchor_set(transports: Option<&[&dyn Transport]>) -> HashSet<(i32, i32)> {
    transports.unwrap_or(&[]).iter().filter_map(|t| t.scenery_anchor()).map(|a| (a.x, a.y)).collect()
}

fn door_props(id: i32, dir: i32, openable: bool, source: &str) -> Value {
    Value::object(vec![
        ("kind", Value::str("door")),
        ("id", int(id)),
        ("dir", int(dir)),
        ("openable", Value::Bool(openable)),
        ("source", Value::str(source)),
    ])
}

fn point(x: f64, z: f64) -> Value {
    Value::Array(vec![Value::Double(x), Value::Double(z)])
}

fn line_feature(line: &[(f64, f64)], props: Value) -> Value {
    feature("LineString", Value::Array(line.iter().map(|&(x, z)| point(x, z)).collect()), props)
}

fn feature(kind: &str, coordinates: Value, props: Value) -> Value {
    Value::object(vec![
        ("type", Value::str("Feature")),
        ("geometry", Value::object(vec![("type", Value::str(kind)), ("coordinates", coordinates)])),
        ("properties", props),
    ])
}
