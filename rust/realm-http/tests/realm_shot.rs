//! `RealmShotTest`, translated: a realm card's shot (`RealmShot`), the world it shows (`WorldsEndpoint.busiest`) and
//! the players inside its box (`WorldsEndpoint.inBox`).

use std::collections::HashSet;

use fastrsc_game_data::world::collision_map::{FLOOR_HEIGHT, WIDTH};
use fastrsc_java::SplittableRandom;
use fastrsc_map::view_scope::hidden_tile;
use fastrsc_realm_http::card3d::card_camera::CROWD_REACH;
use fastrsc_realm_http::realm_shot::{self, APART, Choice, HALF, Hotspot, Land, REACH, RealmShot, around, fallback};
use fastrsc_realm_http::worlds_endpoint::{busiest, in_box};

/// `n` players about `x, z`, a few tiles apart.
fn crowd(x: i64, z: i64, n: i64) -> Vec<i64> {
    let mut out = Vec::new();
    for i in 0..n {
        out.push(x + i % 5);
        out.push(z + i % 3);
    }
    out
}

fn tiles(crowds: &[Vec<i64>]) -> Vec<i64> {
    crowds.concat()
}

fn hotspots(at: &[i64], max: i32) -> Vec<Hotspot> {
    realm_shot::hotspots(at, 944, REACH, max, APART)
}

fn middle(b: [i64; 4]) -> (i64, i64) {
    ((b[0] + b[2]) / 2, (b[1] + b[3]) / 2)
}

#[test]
fn the_busiest_places_each_player_scored_by_those_the_camera_shows_round_it_the_best_first_none_close_to_another() {
    let at = tiles(&[crowd(120, 640, 30), crowd(300, 500, 10), crowd(125, 650, 8), crowd(600, 200, 2)]);
    let spots = hotspots(&at, 3);
    assert_eq!(3, spots.len());
    assert_eq!(38, spots[0].players, "the two crowds by Lumbridge one place");
    assert!((spots[0].x - 122).abs() <= 2 && (spots[0].z - 643).abs() <= 3, "{:?}", spots[0]);
    assert_eq!(vec![10, 2], spots[1..3].iter().map(|s| s.players).collect::<Vec<_>>());
    assert_eq!(640, hotspots(&[120, 640 + 944], 4)[0].z, "an upper floor folded onto the ground");
    assert!(hotspots(&[], 4).is_empty());
}

#[test]
fn two_groups_apart_the_place_is_the_busier_one_not_the_ground_between() {
    let at = tiles(&[crowd(200, 600, 20), crowd(236, 600, 15)]);
    let first = hotspots(&at, 4)[0];
    assert_eq!(20, first.players, "the busier group alone: {first:?}");
    assert!((first.x - 202).abs() <= 1 && (first.z - 601).abs() <= 1, "on it: {first:?}");
}

#[test]
fn a_crowd_at_the_wilderness_line_is_a_place_outside_it() {
    let edge = hotspots(&tiles(&[crowd(215, 431, 30)]), 4)[0];
    assert!(edge.z >= 431 && !hidden_tile(edge.x, edge.z), "south of the line: {edge:?}");
    // Either side of the hidden area's corner, their middle inside it: the place is a player's own tile.
    let corner = hotspots(&tiles(&[crowd(338, 424, 12), crowd(330, 432, 12)]), 4)[0];
    assert!(!hidden_tile(corner.x, corner.z), "{corner:?}");
    assert_eq!(24, corner.players, "both groups in view");
}

#[test]
fn a_box_covers_what_the_camera_shows_at_its_farthest_centred_on_its_place() {
    let b = around(400, 500);
    assert_eq!(800, b[0] + b[2]);
    assert_eq!(1000, b[1] + b[3]);
    assert_eq!(2 * i64::from(*HALF), b[2] - b[0]);
    assert!(*HALF >= CROWD_REACH, "all the camera gathers its crowd from");
    assert!(REACH < *HALF);
}

#[test]
fn while_no_one_is_about_the_realms_own_view() {
    let shot = RealmShot::of("kimchi");
    let b = shot.bounds(100, &[]);
    assert_eq!(fallback("kimchi"), b);
    // Shares of the floor across Leaflet's lng, which runs against x.
    assert_eq!(fastrsc_java::number::round(f64::from(WIDTH) * 0.28 - 0.5), middle(b).0);
    assert_eq!(fastrsc_java::number::round(f64::from(FLOOR_HEIGHT) * 0.58 - 0.5), middle(b).1);
    assert_ne!(fallback("radium")[0], b[0], "each realm its own");
}

#[test]
fn while_no_one_is_about_a_spot_of_land_at_random_each_shot() {
    let mut land = vec![false; (WIDTH * FLOOR_HEIGHT) as usize];
    // One island, 500 by 400 tiles, the rest sea.
    for z in 300..700 {
        for x in 250..750 {
            land[(z * WIDTH + x) as usize] = true;
        }
    }
    let size = land.len();
    let shot = RealmShot::new("kimchi", Some(Land::new(land).unwrap()), SplittableRandom::new(7));
    let mut seen = HashSet::new();
    for n in 0..6 {
        let b = shot.bounds(n, &[]);
        let (x, z) = middle(b);
        assert!((250..750).contains(&x) && (300..700).contains(&z), "on the island: {x}, {z}");
        assert_eq!(b, shot.bounds(n, &[]), "held through its shot");
        seen.insert((x, z));
    }
    assert!(seen.len() > 1, "another spot each shot: {seen:?}");
    let none = RealmShot::new("kimchi", Some(Land::new(vec![false; size]).unwrap()), SplittableRandom::new(7));
    assert_eq!(fallback("kimchi"), none.bounds(0, &[]), "no land: the realm's own view");
}

#[test]
fn the_land_is_what_is_not_the_images_commonest_colour() {
    // As the bake draws it: three pixels a tile, x from the right, z from the top; the corner land, most of it sea.
    let px = 3usize;
    let (w, h) = (WIDTH as usize * px, FLOOR_HEIGHT as usize * px);
    let mut pixels = vec![0x0050_91FFu32; w * h];
    for y in 0..10 * px {
        for x in 0..10 * px {
            pixels[y * w + x] = 0x0012_9000;
        }
    }
    let png = fastrsc_imageio::png(&fastrsc_imageio::Image {
        width: w,
        height: h,
        raster: fastrsc_imageio::Raster::IntRgb(&pixels),
    });
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("realm-shot-land");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("0.public.png");
    std::fs::write(&file, png).unwrap();
    let land = Land::of(&file).expect("the land");
    assert!(land.at(i64::from(WIDTH) - 1, 0), "the image's top left corner");
    assert!(!land.at(i64::from(WIDTH) - 1, i64::from(FLOOR_HEIGHT) - 1), "not its foot");
    assert!(!land.at(500, 500), "the sea");
}

#[test]
fn a_crowd_underground_is_a_place_on_the_undergrounds_floor() {
    let mut at = vec![0i64; 40];
    for i in (0..at.len()).step_by(2) {
        at[i] = 400;
        at[i + 1] = 3 * 944 + 300;
    }
    let spots = hotspots(&at, 4);
    assert_eq!(1, spots.len());
    assert_eq!(3 * 944 + 300, spots[0].z, "its z the underground's, not folded onto the ground");
    let b = around(400, 3 * 944 + 300);
    assert!(b[1] >= 3 * 944 && b[3] < 4 * 944, "its box on that floor: {b:?}");
}

#[test]
fn a_box_near_the_worlds_edge_is_moved_inside_it() {
    let corner = around(0, 0);
    assert_eq!(0, corner[0]);
    assert_eq!(0, corner[1]);
    let far = around(i64::from(WIDTH) - 1, i64::from(FLOOR_HEIGHT) - 1);
    assert_eq!(i64::from(WIDTH) - 1, far[2]);
    assert_eq!(i64::from(FLOOR_HEIGHT) - 1, far[3]);
    assert_eq!(2 * i64::from(*HALF), far[2] - far[0], "the same size");
}

#[test]
fn the_shots_take_the_places_in_turn_each_held_through_its_shot() {
    let at = tiles(&[crowd(120, 640, 30), crowd(300, 500, 10), crowd(600, 200, 5)]);
    let shot = RealmShot::of("kimchi");
    let mut seen = HashSet::new();
    for n in 0..3 {
        let b = shot.bounds(n, &at);
        seen.insert(middle(b));
        assert_eq!(b, shot.bounds(n, &[10, 10]), "the same shot, the same place, whoever moved");
    }
    assert_eq!(3, seen.len(), "each place in three shots: {seen:?}");
}

#[test]
fn each_shot_opens_where_the_players_are_then() {
    let shot = RealmShot::of("kimchi");
    let crowds = tiles(&[crowd(120, 640, 30), crowd(300, 500, 10)]);
    shot.bounds(0, &crowds);
    assert_eq!(
        around(302, 501),
        shot.bounds(1, &tiles(&[crowd(300, 500, 4)])),
        "the crowd by Lumbridge gone: the place still about, not its empty box"
    );
    assert_eq!(fallback("kimchi"), shot.bounds(2, &[]), "no one about: the realm's own view");
    assert_eq!(
        around(122, 641),
        shot.bounds(3, &tiles(&[crowd(120, 640, 4)])),
        "and the next shot, as soon as someone is about"
    );
}

#[test]
fn the_next_place_is_never_the_one_just_shown() {
    let at = tiles(&[crowd(120, 640, 30), crowd(300, 500, 10), crowd(600, 200, 5)]);
    let spots = hotspots(&at, 4);
    let (a, b, c) = (spots[0], spots[1], spots[2]);
    let shot = RealmShot::of("kimchi");
    shot.take(0, Choice { spot: Some(a), bounds: around(a.x, a.z) });
    assert_eq!(Some(b), shot.choices(1, &at)[0].spot, "its turn");
    shot.take(0, Choice { spot: Some(Hotspot { x: b.x + 10, z: b.z + 5, players: 12 }), bounds: around(0, 0) });
    let after = shot.choices(1, &at);
    assert_eq!(Some(c), after[0].spot, "the place just shown, a few tiles on: the one after it");
    assert_eq!(Some(b), after[2].spot, "and it last");
    shot.take(0, Choice { spot: Some(a), bounds: around(a.x, a.z) });
    assert_eq!(Some(a), shot.choices(1, &tiles(&[crowd(120, 640, 30)]))[0].spot, "the only place, again");
    assert_eq!(None, shot.choices(1, &[])[0].spot, "no one: the fallback");
}

#[test]
fn the_shown_world_is_kept_until_another_is_clearly_busier_or_it_empties() {
    let worlds = [1001, 1002, 1003];
    assert_eq!(Some(1002), busiest(&worlds, &[1990, 2000, 2000], None), "the busiest, the first on a tie");
    assert_eq!(Some(1001), busiest(&worlds, &[1990, 2000, 2010], Some(1001)), "kept within the margin");
    assert_eq!(Some(1003), busiest(&worlds, &[1800, 1900, 2000], Some(1001)), "a tenth more takes it");
    assert_eq!(Some(1002), busiest(&worlds, &[0, 1, 0], Some(1001)), "an empty world keeps nothing");
    assert_eq!(Some(1002), busiest(&[1002, 1003], &[5, 5], Some(1001)), "nor one no longer live");
    assert_eq!(None, busiest(&[], &[], Some(1001)));
}

#[test]
fn only_the_positions_inside_the_box_both_corners_in() {
    let at = [100, 600, 120, 630, 140, 660, 141, 630, 120, 599, 3000, 3000];
    assert_eq!(vec![100, 600, 120, 630, 140, 660], in_box(&at, [100, 600, 140, 660]));
}
