//! `CardEventsTest`, translated: the cards' skulls, projectiles and teleport bubbles as the public's game client has
//! them: a player's skull over its head; a projectile from where its caster's walk has brought it to where its victim's
//! has, for its 40 frames from when the frame of its tick was read, a caster's new one replacing it, and none from or at
//! a mob the public did not hold since its tick; a teleport bubble for its 51 frames. Nothing in the hidden area or the
//! wilderness: no player or NPC there, no projectile from or at one, no bubble there or giving one away, and a card of
//! the hidden area with such a crowd is the card of the land alone.

#[path = "../../world/tests/common/mod.rs"]
mod common;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use fastrsc_client_render::render::mob_gait::FRAME_MS;
use fastrsc_map::feed_world::{FeedWorld, OPTED_OUT, TILE_UNITS};
use fastrsc_map::json::Node;
use fastrsc_map::row::COLUMNS;
use fastrsc_map::view_scope::hidden_tile;
use fastrsc_realm_http::card3d::card_angle;
use fastrsc_realm_http::card3d::card_camera::CardCamera;
use fastrsc_realm_http::card3d::card_render::{Bubble, CardRender, Inputs, Mob, Shot};
use fastrsc_realm_http::realm_card3d;

const LOOK: &str = "1,2,3,0,0,0,0,0,0,0,0,0|2,8,14,0";
const TILE: i32 = TILE_UNITS;
const READ: i64 = 1_000_000;
const FRAME: i64 = FRAME_MS;

fn player(key: i32, x: i32, z: i32, skull: i64, flags: i64) -> String {
    let skull = if skull == 0 { "null".to_string() } else { skull.to_string() };
    format!("[{key},0,{x},{z},\"P{key}\",4,null,99,99,90,\"{LOOK}\",{skull},null,null,null,null,null,null,{flags}]")
}

fn npc(key: i32, x: i32, z: i32, flags: i64) -> String {
    format!("[{key},95,{x},{z},\"Man\",4,null,7,7,2,null,null,null,null,null,null,null,null,{flags}]")
}

fn centre(tile: i32) -> i32 {
    tile * TILE + TILE / 2
}

struct Test {
    world: FeedWorld,
}

impl Test {
    fn apply(&mut self, read_ms: i64, frame: &str) {
        let _ = self.world.apply_json(&Node::parse(frame).expect("JSON"), read_ms);
    }

    fn start(players: &str, npcs: &str) -> Test {
        let mut t = Test { world: FeedWorld::walking(1) };
        let columns = format!("[{}]", COLUMNS.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(","));
        t.apply(
            READ,
            &format!(
                "{{\"e\":\"hello\",\"d\":{{\"world\":1,\"realm\":\"r\",\"name\":\"W1\",\"interval\":1,\"columns\":{columns}}}}}"
            ),
        );
        t.apply(
            READ,
            &format!(
                "{{\"e\":\"tick\",\"d\":{{\"tick\":100,\"full\":true,\"players\":{{\"u\":[{players}]}},\"npcs\":{{\"u\":[{npcs}]}}}}}}"
            ),
        );
        t
    }

    fn events(&mut self, read_ms: i64, tick: i64, body: &str) {
        self.apply(read_ms, &format!("{{\"e\":\"tick\",\"d\":{{\"tick\":{tick},{body}}}}}"));
    }
}

fn shot(from_x: i32, from_z: i32, to_x: i32, to_z: i32, caster_npc_id: i32, sprite: i32, range: i32) -> Shot {
    Shot { from_x, from_z, to_x, to_z, caster_npc_id, sprite, range }
}

#[test]
fn a_skull_a_projectile_and_a_teleport_bubble_show_as_long_as_the_client_shows_them() {
    let mut t =
        Test::start(&format!("{},{}", player(0, 130, 652, 1, 0), player(1, 134, 652, 0, 0)), &npc(0, 140, 652, 0));
    t.events(
        READ + 640,
        101,
        "\"projectiles\":[[\"players\",0,\"npcs\",0,2],[\"npcs\",0,\"players\",1,1]],\"bubbles\":[[132,652,0,0,132,652]]",
    );

    let mobs: Vec<Mob> = realm_card3d::mobs(&t.world, READ + 700);
    assert_eq!(1, mobs.iter().find(|m| m.unit_x == centre(130)).unwrap().over.skull, "the skulled player's skull");
    assert_eq!(0, mobs.iter().find(|m| m.unit_x == centre(134)).unwrap().over.skull);

    let at = READ + 640 + 10 * FRAME;
    assert_eq!(
        vec![
            shot(centre(130), centre(652), centre(140), centre(652), 0, 2, 30),
            shot(centre(140), centre(652), centre(134), centre(652), 95, 1, 30),
        ],
        realm_card3d::shots(&t.world, at),
        "10 frames into their 40, from caster to victim; an NPC's from its own height"
    );
    assert_eq!(vec![Bubble { x: 132, z: 652, kind: 0, time: 10 }], realm_card3d::bubbles(&t.world, at));

    assert_eq!(1, realm_card3d::shots(&t.world, READ + 640 + 39 * FRAME)[0].range, "its last frame");
    assert_eq!(Vec::<Shot>::new(), realm_card3d::shots(&t.world, READ + 640 + 40 * FRAME), "landed");
    assert_eq!(50, realm_card3d::bubbles(&t.world, READ + 640 + 50 * FRAME)[0].time, "its last frame");
    assert_eq!(Vec::<Bubble>::new(), realm_card3d::bubbles(&t.world, READ + 640 + 51 * FRAME), "gone");
}

#[test]
fn a_casters_new_projectile_replaces_the_one_in_flight() {
    let mut t =
        Test::start(&format!("{},{}", player(0, 130, 652, 0, 0), player(1, 134, 652, 0, 0)), &npc(0, 140, 652, 0));
    t.events(READ + 640, 101, "\"projectiles\":[[\"players\",0,\"npcs\",0,2]]");
    t.events(READ + 1280, 102, "\"projectiles\":[[\"players\",0,\"players\",1,3]]");
    assert_eq!(
        vec![shot(centre(130), centre(652), centre(134), centre(652), 0, 3, 38)],
        realm_card3d::shots(&t.world, READ + 1280 + 2 * FRAME),
        "only the newer"
    );
}

#[test]
fn no_projectile_from_or_at_a_mob_the_public_did_not_hold_since_its_tick() {
    let mut t = Test::start(&player(0, 130, 652, 0, 0), &npc(0, 140, 652, 0));
    t.events(
        READ + 20,
        101,
        &format!("\"projectiles\":[[\"players\",0,\"npcs\",0,2]],\"players\":{{\"p\":[[0,18,{OPTED_OUT}]]}}"),
    );
    assert_eq!(Vec::<Shot>::new(), realm_card3d::shots(&t.world, READ + 40), "its caster hidden");
    t.events(READ + 40, 102, "\"players\":{\"p\":[[0,18,0]]}");
    assert_eq!(Vec::<Shot>::new(), realm_card3d::shots(&t.world, READ + 60), "its caster shown again only after it");
}

#[test]
fn nothing_in_the_hidden_area_or_the_wilderness_is_drawn() {
    assert!(hidden_tile(205, 430));
    assert!(hidden_tile(203, 428));
    let mut t = Test::start(
        &[player(0, 130, 652, 0, 0), player(1, 205, 430, 1, 0), player(2, 220, 300, 1, 1), player(3, 136, 652, 0, 0)]
            .join(","),
        &format!("{},{}", npc(0, 140, 652, 0), npc(1, 203, 428, 0)),
    );
    t.events(
        READ + 640,
        101,
        "\"projectiles\":[[\"players\",0,\"npcs\",0,2],[\"players\",3,\"npcs\",1,2],[\"npcs\",1,\"players\",0,1],\
         [\"players\",1,\"npcs\",0,1],[\"players\",2,\"players\",0,1]],\
         \"bubbles\":[[131,652,0,0,131,652],[204,429,0,0,204,429],[132,652,1,1,220,300]]",
    );
    let at = READ + 640 + 5 * FRAME;
    let mobs = realm_card3d::mobs(&t.world, at);
    assert_eq!(3, mobs.len(), "the players and the NPC outside: {mobs:?}");
    assert!(mobs.iter().all(|m| m.unit_z == centre(652)), "neither of the hidden area: {mobs:?}");
    assert_eq!(
        vec![shot(centre(130), centre(652), centre(140), centre(652), 0, 2, 35)],
        realm_card3d::shots(&t.world, at),
        "only the projectile between the two outside"
    );
    assert_eq!(
        vec![Bubble { x: 131, z: 652, kind: 0, time: 5 }],
        realm_card3d::bubbles(&t.world, at),
        "not the bubble in the hidden area, nor the one giving away a player in the wilderness"
    );

    let Some(root) = common::data_root() else { return };
    let cache = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/openrsc/Client_Base/Cache"));
    let input = Inputs::of(Some(&root), Some(Path::new("rsccoleslaw.conf")), Some(&cache)).expect("the inputs");
    let defs = Rc::new(input.defs().expect("the definitions"));
    let mut r = CardRender::new(&input, defs, 320, 320).expect("the renderer");
    let stand = r.stand_at(0, 204, 429);
    let cam = CardCamera::new(204.5, 429.5, 0, stand, 6.0);
    let angle = card_angle::ALL[0].clone();
    let crowd = r.draw(
        &cam,
        &angle,
        &mobs,
        &realm_card3d::scenery(&t.world),
        &realm_card3d::shots(&t.world, at),
        &realm_card3d::bubbles(&t.world, at),
        46,
    );
    let land = r.draw_still(&cam, &angle, &[], &[], 46);
    let mut differ = 0;
    for y in 0..320 {
        for x in 0..320 {
            if crowd.get_rgb(x, y) != land.get_rgb(x, y) {
                differ += 1;
            }
        }
    }
    assert_eq!(0, differ, "a card of the hidden area draws none of the crowd there");
}
