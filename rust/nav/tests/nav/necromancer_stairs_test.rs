//! `NecromancerStairsTest`.

use std::sync::OnceLock;

use fastrsc_game_data::geometry::Point;
use fastrsc_nav::transport::Transport;
use fastrsc_nav::transports::{climbs, ladder_specials};

use crate::real_defs;

const STAIRS_UP_X: i32 = 558;

const STAIRS_UP_Y: i32 = 645;
const STAIRS_DOWN_X: i32 = 558;

const STAIRS_DOWN_Y: i32 = 1589;

const GROUND_NECROMANCER_Y: i32 = 649;
const UPSTAIRS_NECROMANCER_Y: i32 = 1592;

fn transports() -> &'static [Box<dyn Transport>] {
    static TRANSPORTS: OnceLock<Vec<Box<dyn Transport>>> = OnceLock::new();
    TRANSPORTS.get_or_init(|| {
        let env = real_defs::server_data();
        let mut all = climbs::all(env);
        all.extend(ladder_specials::all(env));
        all
    })
}

#[test]
fn the_ground_floor_staircase_leads_up_to_the_necromancer() {
    let up = nearest(STAIRS_UP_X, STAIRS_UP_Y, 0);
    assert!(up.is_some(), "no transport with an entry beside the stairs at (558,645)");
    let up = up.unwrap();

    let dest = destination(up);
    assert_eq!(1, dest.y / 944, "{} must land on floor 1, got y={}", up.name(), dest.y);
    assert!(
        (dest.y - UPSTAIRS_NECROMANCER_Y).abs() <= 12,
        "{} must land within reach of the upstairs necromancer @(558,1592), got y={}",
        up.name(),
        dest.y
    );
}

#[test]
fn the_first_floor_staircase_leads_back_down() {
    let down = nearest(STAIRS_DOWN_X, STAIRS_DOWN_Y, 1);
    assert!(down.is_some(), "no transport with an entry beside the stairs at (558,1589)");
    let down = down.unwrap();

    let dest = destination(down);
    assert_eq!(0, dest.y / 944, "{} must land on the ground floor, got y={}", down.name(), dest.y);
    assert!(
        (dest.y - GROUND_NECROMANCER_Y).abs() <= 12,
        "{} must land within reach of the ground necromancer @(559,649), got y={}",
        down.name(),
        dest.y
    );
}

#[test]
fn the_floors_are_connected_in_both_directions() {
    assert!(nearest(STAIRS_UP_X, STAIRS_UP_Y, 0).is_some(), "up");
    assert!(nearest(STAIRS_DOWN_X, STAIRS_DOWN_Y, 1).is_some(), "down");
}

fn nearest(x: i32, y: i32, floor: i32) -> Option<&'static dyn Transport> {
    for t in transports() {
        for e in t.entries() {
            if e.y / 944 != floor {
                continue;
            }
            if (e.x - x).abs() <= 1 && (e.y - y).abs() <= 1 {
                return Some(t.as_ref());
            }
        }
    }
    None
}

fn destination(t: &dyn Transport) -> Point {
    let entry = t.entries()[0];
    t.destination_from(entry)
}
