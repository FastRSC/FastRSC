//! The object preview table: one row for every object with a model, each naming a view and a turn.

use std::collections::HashMap;

use fastrsc_client_render::render::object_sprite_renderer::ObjectSpriteRenderer;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_map::json::Node;
use fastrsc_world3d_bake::object_previews;

const VIEWS: [&str; 3] = ["front", "above", "top"];

#[test]
fn every_object_with_a_model_has_one_row_naming_a_view_and_a_turn() {
    let cache = ServerConf::client_cache().expect("the client cache");
    let mut renderer = ObjectSpriteRenderer::new(&cache.display().to_string());
    let mut problems = Vec::new();
    let table = Node::parse(object_previews::table_json()).expect("json");
    let mut rows: HashMap<i32, &Node> = HashMap::new();
    for row in table.elements() {
        if rows.insert(row.path("id").as_int_or(-1), row).is_some() {
            problems.push(format!("two rows for {}", row.path("id").to_json()));
        }
    }
    for id in object_previews::objects_with_models(&mut renderer) {
        let name = renderer.defs().object_def(id).name.clone().unwrap_or_default();
        let Some(row) = rows.remove(&id) else {
            problems.push(format!("{id} {name}: no row"));
            continue;
        };
        if name != row.path("name").as_string_or("") {
            problems.push(format!("{id}: named {}, but the object is {name}", row.path("name").to_json()));
        } else if !VIEWS.contains(&row.path("view").as_string_or("").as_str()) {
            problems.push(format!("{id} {name}: view {}", row.path("view").to_json()));
        } else if !(0..=7).contains(&row.path("turn").as_int_or(-1)) {
            problems.push(format!("{id} {name}: turn {}", row.path("turn").to_json()));
        }
    }
    for id in rows.keys() {
        problems.push(format!("{id}: a row, but no object with a model"));
    }
    assert_eq!(Vec::<String>::new(), problems);
}
