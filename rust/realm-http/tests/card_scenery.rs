//! `CardSceneryTest`, translated: the 3D cards' live scenery, from the world's rows whole as the website reads them
//! (`SiteWorlds`): what the public is sent of it, nothing the feed flags in the wilderness nor in the hidden area.

use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::Node;
use fastrsc_map::row::{COLUMNS, FLAGS};
use fastrsc_realm_http::realm_card3d;
use fastrsc_world3d_bake::realm_scene::Change;

/// The feed's `WorldFeed.objectKey`.
fn key(x: i32, z: i32, dir: i32) -> i64 {
    ((i64::from(x) & 0x1FFF) << 16) | ((i64::from(z) & 0x1FFF) << 3) | i64::from(dir & 7)
}

fn row(id: i32, x: i32, z: i32, name: Option<&str>, dir: i32, wild: bool) -> String {
    let name = name.map_or("null".to_string(), |n| format!("\"{n}\""));
    let flags = if wild { format!("{},1", ",null".repeat(FLAGS - 6)) } else { String::new() };
    format!("[{},{id},{x},{z},{name},{dir}{flags}]", key(x, z, dir))
}

struct Test {
    world: FeedWorld,
    tick: i64,
}

impl Test {
    fn apply(&mut self, frame: &str, read_ms: i64) {
        let _ = self.world.apply_json(&Node::parse(frame).expect("JSON"), read_ms);
    }

    fn tick(&mut self, body: &str) {
        self.tick += 1;
        let frame = format!("{{\"e\":\"tick\",\"d\":{{\"tick\":{},{body}}}}}", self.tick);
        self.apply(&frame, self.tick * 640);
    }
}

#[test]
fn the_cards_draw_the_scenery_the_public_is_sent() {
    let mut t = Test { world: FeedWorld::walking(1), tick: 0 };
    let columns = format!("[{}]", COLUMNS.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(","));
    t.apply(
        &format!(
            "{{\"e\":\"hello\",\"d\":{{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":{columns}}}}}"
        ),
        0,
    );
    t.tick(&format!(
        "\"full\":true,\"players\":{{\"u\":[]}},\"npcs\":{{\"u\":[]}},\"ground\":{{\"u\":[]}},\"objects\":{{\"u\":[{}]}},\
         \"walls\":{{\"u\":[{},{}]}}",
        [
            row(97, 125, 650, Some("fire"), 0, false),
            row(97, 221, 301, Some("fire"), 0, true),
            row(-1, 130, 652, None, 2, false),
            row(-1, 222, 302, None, 4, true),
            row(97, 300, 428, Some("fire"), 0, false),
        ]
        .join(","),
        row(1, 134, 654, Some("Doorframe"), 1, false),
        row(1, 230, 310, Some("Doorframe"), 0, true),
    ));
    let sorted = |mut v: Vec<Change>| {
        v.sort_by_key(|c| (c.boundary, c.id, c.x, c.y, c.direction));
        v
    };
    let expected = sorted(vec![
        Change { boundary: false, id: 97, x: 125, y: 650, direction: 0 },
        Change { boundary: false, id: -1, x: 130, y: 652, direction: 2 },
        Change { boundary: true, id: 1, x: 134, y: 654, direction: 1 },
    ]);
    assert_eq!(expected, sorted(realm_card3d::scenery(&t.world)), "the 3D cards draw what the public is sent");

    t.tick(&format!(
        "\"objects\":{{\"p\":[[{},{FLAGS},1]],\"r\":[{},{}]}},\"walls\":{{\"r\":[{},{}]}}",
        key(130, 652, 2),
        key(125, 650, 0),
        key(221, 301, 0),
        key(134, 654, 1),
        key(230, 310, 0)
    ));
    assert_eq!(Vec::<Change>::new(), realm_card3d::scenery(&t.world), "the 3D cards as the world booted");
}
