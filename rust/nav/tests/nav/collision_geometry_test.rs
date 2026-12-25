//! `CollisionGeometryTest` (nav's transport tests).

use std::collections::HashSet;

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::world::overlays;
use fastrsc_nav::transport;

use crate::real_defs;

#[test]
fn enumerate_entries_rect_matches_engage_tiles_around() {
    let map = real_defs::collision_map();
    let mut checked = 0;
    for y in (600..650).step_by(3) {
        for x in (110..160).step_by(3) {
            for w in 1..=2 {
                for h in 1..=2 {
                    let rect = Rect::of(x, y, x + w - 1, y + h - 1);
                    let expected = map.engage_tiles_around_in(rect, &overlays::NONE);
                    let actual = transport::enumerate_entries_rect(map, x, y, w, h);
                    assert_eq!(expected, actual, "entry mismatch for {rect}");
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 100, "expected a meaningful sweep, only checked {checked}");
}

#[test]
fn enumerate_entries_is_the_one_by_one_rect() {
    let map = real_defs::collision_map();
    for y in (600..650).step_by(5) {
        for x in (110..160).step_by(5) {
            // As sets: the single-anchor form lists the anchor first.
            assert_eq!(
                transport::enumerate_entries_rect(map, x, y, 1, 1).into_iter().collect::<HashSet<Point>>(),
                transport::enumerate_entries(map, x, y).into_iter().collect::<HashSet<Point>>(),
                "1x1 entries differ at ({x},{y})"
            );
        }
    }
}
