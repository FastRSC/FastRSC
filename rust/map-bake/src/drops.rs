//! `AuxDataBaker.writeDrops`: `world/npc-drops.json`, the world's drop tables with each dropped item's base price
//! added under `values`. The tables are the Java's resources, `npc-drops.<world>.json`.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use fastrsc_game_data::defs::ItemDefs;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_map::json::Node;

fn resource(world: &str) -> Option<&'static str> {
    match world {
        "uranium" => Some(include_str!(
            "../../../rsc-map-renderer/world3d-bake/src/main/resources/openrsc/maprender/bake/npc-drops.uranium.json"
        )),
        "rsccabbage" => Some(include_str!(
            "../../../rsc-map-renderer/world3d-bake/src/main/resources/openrsc/maprender/bake/npc-drops.rsccabbage.json"
        )),
        _ => None,
    }
}

pub fn write_drops(
    world: &WorldProfile,
    item_defs: &ItemDefs,
    world_dir: &Path,
    log: &mut dyn FnMut(&str),
) -> io::Result<()> {
    let name = format!("npc-drops.{}.json", world.name());
    let Some(text) = resource(world.name()) else {
        log(&format!("npc-drops.json SKIPPED (no {name})"));
        return Ok(());
    };
    let drops = Node::parse(text).map_err(|e| io::Error::other(format!("{name}: {e:?}")))?;
    let Node::Object(mut props) = drops else {
        return Err(io::Error::other(format!("{name} is no JSON object")));
    };
    let mut items = BTreeSet::new();
    for section in ["npcs", "tables"] {
        let Some((_, lists)) = props.iter().find(|(k, _)| k == section) else { continue };
        for list in lists.elements() {
            for e in list.elements() {
                if e.has("item") {
                    items.insert(e.path("item").as_int().map_err(|e| io::Error::other(format!("{name}: {}", e.0)))?);
                }
            }
        }
    }
    let mut values = Vec::new();
    for &id in &items {
        if let Some(def) = item_defs.get(id) {
            values.push((id.to_string(), Node::Int(def.base_price)));
        }
    }
    let npcs = props.iter().find(|(k, _)| k == "npcs").map_or(0, |(_, n)| n.size());
    match props.iter_mut().find(|(k, _)| k == "values") {
        Some((_, v)) => *v = Node::Object(values),
        None => props.push(("values".to_string(), Node::Object(values))),
    }
    std::fs::write(world_dir.join("npc-drops.json"), Node::Object(props).to_json())?;
    log(&format!("npc-drops.json: {npcs} npcs, {} items", items.len()));
    Ok(())
}
