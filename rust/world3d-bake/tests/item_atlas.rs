//! [`item_atlas`]: every item a world's server defines, up to its `restrict_item_id`, has a frame in the atlas baked
//! from the client's cache.

use std::collections::BTreeSet;

use fastrsc_client_render::render::world_renderer::WorldRenderer;
use fastrsc_game_data::defs::ItemDefs;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_rules::UNRESTRICTED;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_map::json::Node;
use fastrsc_world3d_bake::item_atlas;

#[test]
fn every_item_of_the_world_has_a_sprite() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("item-atlas-test");
    std::fs::create_dir_all(&dir).expect("a directory");
    let cache = ServerConf::client_cache().expect("the client cache");
    item_atlas::export(&WorldRenderer::defs_for(&cache.display().to_string()), &dir, &mut |_| {}).expect("the bake");
    let atlas = Node::parse_bytes(&std::fs::read(dir.join("item-atlas.json")).expect("the atlas")).expect("json");
    let framed: BTreeSet<i32> = atlas.path("frames").elements().map(|f| f.path("id").as_int_or(-1)).collect();

    for world in ["uranium", "rsccoleslaw"] {
        let conf = ServerConf::resolve().expect("the server conf");
        let max = WorldProfile::from_conf(&conf, world).expect("the world").rules().max_item_id;
        let items = ItemDefs::load(&conf.defs().join("ItemDefs.json"), Some(&conf.defs().join("ItemDefsCustom.json")))
            .expect("the item defs");
        let mut missing = BTreeSet::new();
        let mut id = 0;
        while id < items.size() && (max == UNRESTRICTED || id <= max) {
            if let Some(item) = items.get(id)
                && !framed.contains(&id)
            {
                missing.insert(format!("{id} {}", item.name.as_deref().unwrap_or("null")));
            }
            id += 1;
        }
        assert_eq!(BTreeSet::<String>::new(), missing, "{world}'s items without a sprite");
    }
}
