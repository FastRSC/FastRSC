//! [`RealmScene`]: a realm's sectors as the client draws them, and its definitions its own.

use std::cell::RefCell;
use std::rc::Rc;

use fastrsc_client_render::defs::{Config, EntityHandler, NpcDef};
use fastrsc_client_render::image::IntImage;
use fastrsc_client_render::render::world_renderer::{SENTINEL, WorldRenderer};
use fastrsc_client_render::three::buildings::Buildings;
use fastrsc_game_data::defs::boundary_locs;
use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_world3d_bake::landscape_sector_provider::{LandscapeSectorProvider, Shared};
use fastrsc_world3d_bake::realm_scene::{self, Change, RealmScene};

const W: i32 = 320;
const H: i32 = 240;
/// By Lumbridge.
const X: i32 = 128;
const Z: i32 = 640;
/// 45 degrees down; 12 tiles high.
const PITCH: i32 = 896;
const SCALE: i32 = H * 256 / (12 * 128);

fn defs() -> Rc<EntityHandler> {
    let cache = ServerConf::client_cache().expect("the client cache");
    Rc::new(WorldRenderer::defs_for(&cache.display().to_string()))
}

fn conf() -> ServerConf {
    ServerConf::resolve().expect("the server conf")
}

#[test]
fn worlds_with_other_flags_have_definitions_of_their_own() {
    let mut pride = Config::new("unread");
    pride.flags.push("S_PRIDE_MONTH".to_string());
    let june = EntityHandler::new(pride, false);
    let plain = EntityHandler::new(Config::new("unread"), false);
    // The make-over mage's cape: the rainbow one in June where the server says so.
    assert_eq!(509, mage(&june).sprite(11));
    assert_eq!(68, mage(&plain).sprite(11));
    assert_eq!(509, mage(&june).sprite(11), "made after it, the other world's left it as it was");
}

#[test]
fn the_sectors_shown_are_drawn_whole_with_what_is_added_on_them() {
    let defs = defs();
    let man = man(&defs);
    let mut scene = RealmScene::new(defs, &conf(), WorldProfile::authentic(), W, H).expect("the scene");
    assert!(!scene.holds(X, Z), "nothing before the first show");
    scene.show(0, X, Z);
    assert!(scene.holds(X - 48, Z - 48) && scene.holds(X + 48, Z + 48), "the sectors round it");
    assert!(!scene.holds(X + 96, Z), "two sectors on");
    let x = X * 128 + 64;
    let z = Z * 128 + 64;
    let y = scene.ground_y(x, z);
    let empty = scene.render(x, y, z, PITCH, 0, 8000, SCALE, SENTINEL);
    let mut undrawn = 0;
    for py in 0..H as usize {
        for px in 0..W as usize {
            if (empty.get_rgb(px, py) & 0xFFFFFF) as i32 == SENTINEL {
                undrawn += 1;
            }
        }
    }
    assert_eq!(0, undrawn, "pixels nothing drew");

    scene.show(0, X, Z);
    scene.add_npc_on_tile(X, Z, 0, man);
    let crowd = scene.render(x, y, z, PITCH, 0, 8000, SCALE, SENTINEL);
    assert!(differ(&empty, &crowd, W / 2 - 10, H / 2 - 40, 20, 40), "the man stands at the middle");

    scene.show(0, X, Z);
    let again = scene.render(x, y, z, PITCH, 0, 8000, SCALE, SENTINEL);
    assert!(!differ(&empty, &again, 0, 0, W, H), "show drops what was added");
}

#[test]
fn a_building_with_someone_indoors_is_drawn_open() {
    let defs = defs();
    let man = man(&defs);
    let conf = conf();
    let indoors = indoor_tile_near(&defs, &conf);
    let mut scene = RealmScene::new(defs, &conf, WorldProfile::authentic(), W, H).expect("the scene");
    let x = indoors[0] * 128 + 64;
    let z = indoors[1] * 128 + 64;
    scene.show(0, indoors[0], indoors[1]);
    let y = scene.ground_y(x, z);
    let roofed = scene.render(x, y, z, PITCH, 0, 8000, SCALE, SENTINEL);

    scene.show(0, indoors[0], indoors[1]);
    scene.add_npc_on_tile(indoors[0], indoors[1], 0, man);
    let open = scene.render(x, y, z, PITCH, 0, 8000, SCALE, SENTINEL);
    let mut beyond_the_man = 0;
    for py in 0..H {
        for px in 0..W {
            let is_man = (px - W / 2).abs() <= 24 && (H / 2 - 60..=H / 2 + 10).contains(&py);
            if !is_man && roofed.get_rgb(px as usize, py as usize) != open.get_rgb(px as usize, py as usize) {
                beyond_the_man += 1;
            }
        }
    }
    assert!(beyond_the_man > 500, "the roof over him gone: {beyond_the_man} pixels changed");

    scene.show(0, indoors[0], indoors[1]);
    let again = scene.render(x, y, z, PITCH, 0, 8000, SCALE, SENTINEL);
    assert!(!differ(&roofed, &again, 0, 0, W, H), "the roof back once he is gone");
}

#[test]
fn without_custom_sprites_the_crowd_is_drawn_from_the_authentic_archive() {
    let cache = ServerConf::client_cache().expect("the client cache");
    let mut authentic = WorldRenderer::cache_config(&cache.display().to_string());
    authentic.s_want_custom_sprites = false;
    let plain = Rc::new(EntityHandler::new(authentic, false));
    let man = man(&plain);
    let mut scene = RealmScene::new(plain, &conf(), WorldProfile::authentic(), W, H).expect("the scene");
    let x = X * 128 + 64;
    let z = Z * 128 + 64;
    scene.show(0, X, Z);
    let y = scene.ground_y(x, z);
    let empty = scene.render(x, y, z, PITCH, 0, 8000, SCALE, SENTINEL);
    scene.show(0, X, Z);
    scene.add_npc_on_tile(X, Z, 0, man);
    scene.add_player_on_tile(X + 1, Z, 0, [1, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0], 0, 0, 0, 0);
    let crowd = scene.render(x, y, z, PITCH, 0, 8000, SCALE, SENTINEL);
    assert!(differ(&empty, &crowd, W / 2 - 10, H / 2 - 40, 20, 40), "the man stands at the middle");
    assert!(differ(&empty, &crowd, W / 2 + 10, H / 2 - 40, 20, 40), "the player beside him");
}

/// BoundaryId.java:9-10 and SceneryId.java:105 at 273e630b6.
const DOORFRAME: i32 = 1;
const DOOR: i32 = 2;
const FIRE: i32 = 97;
const ROCK: i32 = 98;
const TABLE: i32 = 3;
const COINS: i32 = 10;

#[test]
fn the_locs_stand_as_the_changes_say() {
    let conf = conf();
    let mut doors = Vec::new();
    for p in WorldProfile::authentic().boundary_locs(&conf) {
        for b in boundary_locs::load(&p).expect("the boundaries") {
            if b.id == DOOR && b.pos.y < 944 {
                doors.push(b);
            }
        }
    }
    doors.sort_by_key(|b| (b.pos.x - X).abs() + (b.pos.y - Z).abs());
    let mut scene = RealmScene::new(defs(), &conf, WorldProfile::authentic(), W, H).expect("the scene");
    // Most doors are under their building's roof: the first one seen from above.
    for door in doors {
        let dx = door.pos.x;
        let dz = door.pos.y;
        scene.show(0, dx, dz);
        scene.change(&[]);
        let x = dx * 128 + 64;
        let z = dz * 128 + 64;
        let y = scene.ground_y(x, z);
        let render = |scene: &mut RealmScene| scene.render(x, y, z, PITCH, 0, 8000, SCALE, SENTINEL);
        let closed = render(&mut scene);
        let opened = Change { boundary: true, id: DOORFRAME, x: dx, y: dz, direction: door.direction };
        scene.change(&[opened]);
        let open = render(&mut scene);
        if !differ(&closed, &open, W / 2 - 30, H / 2 - 40, 60, 60) {
            continue;
        }

        let fire = Change { boundary: false, id: FIRE, x: dx + 2, y: dz + 2, direction: 0 };
        scene.change(&[fire]);
        let lit = render(&mut scene);
        assert!(differ(&closed, &lit, 0, 0, W, H), "a fire lit");
        scene.change(&[
            Change { boundary: false, id: -1, x: dx + 2, y: dz + 2, direction: 0 },
            fire,
            Change { boundary: false, id: ROCK, x: dx + 2, y: dz + 2, direction: 0 },
        ]);
        assert!(
            !differ(&lit, &render(&mut scene), 0, 0, W, H),
            "on a tile, an object over a removal, and the first object listed"
        );

        scene.change(&[Change { boundary: true, id: DOOR, x: dx, y: dz, direction: door.direction }]);
        assert!(!differ(&closed, &render(&mut scene), 0, 0, W, H), "the locs' own door named: as the locs have it");

        scene.change(&[opened, fire]);
        scene.change(&[]);
        let back = render(&mut scene);
        assert!(!differ(&closed, &back, 0, 0, W, H), "as the locs have it again");

        scene.change(&[Change { boundary: true, id: -1, x: dx, y: dz, direction: door.direction }]);
        let gone = render(&mut scene);
        assert!(differ(&closed, &gone, W / 2 - 30, H / 2 - 40, 60, 60), "the door gone");
        scene.change(&[]);
        assert!(!differ(&closed, &render(&mut scene), 0, 0, W, H), "the door back");

        let under: [Vec<Change>; 3] =
            [vec![], vec![Change { boundary: false, id: TABLE, x: dx + 2, y: dz + 2, direction: 0 }], vec![]];
        let mut coins = Vec::new();
        for u in &under {
            scene.show(0, dx, dz);
            scene.change(u);
            scene.add_item(dx + 2, dz + 2, COINS);
            coins.push(render(&mut scene));
        }
        assert!(!differ(&coins[0], &coins[2], 0, 0, W, H), "coins on the ground again once the table is gone");
        return;
    }
    panic!("no door near seen open");
}

#[test]
fn three_sectors_a_side_hold_the_two_the_client_does() {
    let defs = defs();
    let conf = conf();
    let landscape = Rc::new(LandscapeSource::resolve(&conf, WorldProfile::authentic()).expect("the landscape"));
    let provider = Rc::new(RefCell::new(LandscapeSectorProvider::new(landscape)));
    let mut two = WorldRenderer::with_defs(defs.clone(), W, H, 2);
    let mut three = WorldRenderer::with_defs(defs, W, H, 3);
    for r in [&mut two, &mut three] {
        r.set_sector_provider(Box::new(Shared(provider.clone())));
        r.load_region(51 * 48 + 23, 51 * 48 + 23, 0);
    }
    let mut differing = 0;
    for tz in 0..95 {
        for tx in 0..95 {
            let ux = tx * 128 + 64;
            let uz = tz * 128 + 64;
            if two.elevation(ux, uz) != three.elevation(ux, uz) {
                differing += 1;
            }
        }
    }
    assert_eq!(0, differing, "tiles of other heights");
    let mut beyond = 0;
    for tz in 0..143 {
        for tx in 96..143 {
            if three.elevation(tx * 128 + 64, tz * 128 + 64) != 0 {
                beyond += 1;
            }
        }
    }
    assert!(beyond > 0, "the third sector's land");
}

/// A tile indoors by Lumbridge, in a building the scene shown there holds whole.
fn indoor_tile_near(defs: &Rc<EntityHandler>, conf: &ServerConf) -> [i32; 2] {
    let landscape = Rc::new(LandscapeSource::resolve(conf, WorldProfile::authentic()).expect("the landscape"));
    let mut r = WorldRenderer::with_defs(defs.clone(), W, H, realm_scene::SPAN);
    r.set_sector_provider(Box::new(Shared(Rc::new(RefCell::new(LandscapeSectorProvider::new(landscape))))));
    let ox = (X / 48 - 1) * 48;
    let oz = (Z / 48 - 1) * 48;
    r.load_region((ox / 48 + 49) * 48 + 23, (oz / 48 + 38) * 48 + 23, 0);
    let b = Buildings::new(r.world(), 0);
    for d in 0..48i32 {
        for dz in -d..=d {
            for dx in -d..=d {
                if dx.abs().max(dz.abs()) == d && b.indoors_at(X - ox + dx, Z - oz + dz) >= 0 {
                    return [X + dx, Z + dz];
                }
            }
        }
    }
    panic!("nobody's indoors by Lumbridge");
}

fn mage(h: &EntityHandler) -> &NpcDef {
    (0..h.npc_count())
        .map(|id| h.npc_def(id))
        .find(|d| d.name.as_deref() == Some("Make over mage"))
        .expect("no make-over mage")
}

fn man(defs: &EntityHandler) -> i32 {
    (0..defs.npc_count()).find(|&id| defs.npc_def(id).name.as_deref() == Some("Man")).expect("no man")
}

fn differ(a: &IntImage, b: &IntImage, x0: i32, y0: i32, w: i32, h: i32) -> bool {
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            if a.get_rgb(x as usize, y as usize) != b.get_rgb(x as usize, y as usize) {
                return true;
            }
        }
    }
    false
}
