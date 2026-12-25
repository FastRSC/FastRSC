//! `EveryPlacementTest`.

use std::collections::BTreeSet;
use std::panic;

use fastrsc_game_data::geometry::Point;
use fastrsc_nav::transports::all_transports;
use fastrsc_nav::transports::spec::every_placement::{EveryPlacement, Placed, every_scenery};
use fastrsc_nav::transports::spec::rows::{self, from, to};
use fastrsc_nav::transports::spec::scenery_crossing::scenery;
use fastrsc_nav::transports::spec::transport_spec::TransportSpec;

use crate::real_defs;

const BARREL: i32 = 1070;

fn barrels() -> EveryPlacement {
    every_scenery(BARREL, |p: &Placed| vec![scenery(BARREL, p.at(), to(550, 711), 30, &[rows::click_at_tile(p.at())])])
}

#[test]
fn every_placement_is_a_row_and_named_by_its_tile() {
    let env = real_defs::server_data();
    let every = barrels();
    let arms = all_transports::named_by_placement("BARREL", every.expand(env, "BARREL"));
    let mut names: BTreeSet<String> = BTreeSet::new();
    for t in &arms {
        names.insert(t.name().to_string());
        assert_eq!(t.scenery_anchor(), Some(t.entries()[0]), "fired from its own barrel: {}", t.name());
    }
    // Uranium places 14
    assert_eq!(14, names.len(), "one transport per barrel: {names:?}");
    assert!(names.contains("BARREL@250_755"), "{names:?}");
}

#[test]
fn an_excepted_placement_is_left_to_its_stated_row() {
    let env = real_defs::server_data();
    let every = barrels().except(&[Point::of(250, 755), Point::of(254, 758)]);
    for t in every.expand(env, "BARREL") {
        let anchor = t.scenery_anchor().expect("a barrel's anchor");
        assert!(anchor != Point::of(250, 755) && anchor != Point::of(254, 758), "an excepted barrel: {anchor}");
    }
    assert_eq!(12, every.expand(env, "BARREL").len());
}

#[test]
fn a_row_that_clicks_another_tile_throws() {
    let env = real_defs::server_data();
    // With no click_at the object is taken to stand on the entry tile, (1,1), not on the placement.
    let stray = every_scenery(BARREL, |_p: &Placed| vec![scenery(BARREL, from(1, 1), to(550, 711), 30, &[])]);
    let Err(thrown) = panic::catch_unwind(panic::AssertUnwindSafe(|| stray.expand(env, "STRAY"))) else {
        panic!("a row that engages another tile panics");
    };
    let message = thrown
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| thrown.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_default();
    assert!(message.starts_with("STRAY: the row for 1070 @"), "{message}");
}
