//! `ItemSpritesTest`: every item each realm's server defines has a sprite in a realm bake's item atlas, which the bot
//! lab draws every item from: the atlas baked as a bake bakes it, from the client's cache in the checkout, and the
//! items as the server loads them for each realm (the lab's `realms.json`, which `BotDefsTest` keeps).

use std::collections::BTreeSet;
use std::path::Path;

use fastrsc_client_render::render::world_renderer::WorldRenderer;
use fastrsc_map::json::Node;
use fastrsc_world3d_bake::item_atlas;

const CACHE: &str = "../../clients/openrsc/Client_Base/Cache";
const REALMS: &str = "../../web/frontend/src/lab/bots/gamedata/realms.json";

fn read(path: &Path) -> Node {
    Node::parse_bytes(&std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).expect("json")
}

#[test]
fn every_item_of_both_realms_has_a_sprite() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("item-sprites-test");
    std::fs::create_dir_all(&dir).expect("a directory");
    let cache = here.join(CACHE);
    item_atlas::export(&WorldRenderer::defs_for(&cache.display().to_string()), &dir, &mut |_| {}).expect("the bake");
    let framed: BTreeSet<i32> =
        read(&dir.join("item-atlas.json")).path("frames").elements().map(|f| f.path("id").as_int_or(-1)).collect();
    let items = read(&here.join(REALMS));
    let items = items.path("items");
    let radium: BTreeSet<i32> = (0..items.path("radium").size() as i32).collect();
    let mut kimchi = radium.clone();
    for row in items.path("kimchi").elements() {
        kimchi.insert(row.elements().next().expect("an id").as_int_or(-1));
    }
    assert_eq!(BTreeSet::<i32>::new(), &radium - &framed, "Radium's items without a sprite");
    assert_eq!(BTreeSet::<i32>::new(), &kimchi - &framed, "Kimchi's items without a sprite");
}
