//! The viewer's NPC portrait table: a row for every NPC the atlas has a frame of, each naming a frame it has.

use std::collections::HashMap;

use fastrsc_client_render::defs::{EntityHandler, NpcDef};
use fastrsc_client_render::render::world_renderer::WorldRenderer;
use fastrsc_client_render::two::graphics_controller::GraphicsController;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_map::json::Node;
use fastrsc_world3d_bake::npc_atlas;

const TABLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rsc-map-renderer/viewer/src/npc-portraits.json");
const CROPS: [&str; 2] = ["whole", "bust"];

#[test]
fn every_npc_with_a_sprite_has_one_row_naming_a_frame_the_atlas_has() {
    let cache = ServerConf::client_cache().expect("the client cache");
    let defs = WorldRenderer::defs_for(&cache.display().to_string());
    let mut surface = npc_atlas::surface(&defs);
    let mut problems = Vec::new();
    let table = Node::parse_bytes(&std::fs::read(TABLE).expect("the table")).expect("json");
    let mut rows: HashMap<i32, &Node> = HashMap::new();
    for row in table.elements() {
        if rows.insert(row.path("id").as_int_or(-1), row).is_some() {
            problems.push(format!("two rows for {}", row.path("id").to_json()));
        }
    }
    for id in 0..defs.npc_count() {
        let def = defs.npc_def(id);
        let name = def.name.clone().unwrap_or_default();
        let Some(row) = rows.remove(&id) else {
            if has_any_frame(&mut surface, &defs, def) {
                problems.push(format!("{id} {name}: no row"));
            }
            continue;
        };
        let o = row.path("o").as_int_or(-1);
        let f = row.path("f").as_int_or(-1);
        if name != row.path("name").as_string_or("") {
            problems.push(format!("{id}: named {}, but the NPC is {name}", row.path("name").to_json()));
        } else if !CROPS.contains(&row.path("crop").as_string_or("").as_str()) {
            problems.push(format!("{id} {name}: crop {}", row.path("crop").to_json()));
        } else if !(0..=9).contains(&o)
            || !(0..=2).contains(&f)
            || npc_atlas::compose(&mut surface, &defs, def, o, f).is_none()
        {
            problems.push(format!("{id} {name}: no frame {f} of order {o}"));
        }
    }
    for id in rows.keys() {
        problems.push(format!("{id}: a row, but no NPC"));
    }
    assert_eq!(Vec::<String>::new(), problems);
}

fn has_any_frame(surface: &mut GraphicsController, defs: &EntityHandler, def: &NpcDef) -> bool {
    (0..10).any(|o| (0..3).any(|f| npc_atlas::compose(surface, defs, def, o, f).is_some()))
}
