//! `DangerTimeFloorTest`.

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::geometry::{Dest, Point};
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::probe::nav_probe;
use fastrsc_nav::travel_time::TravelTime;

use crate::real_defs;

/// Lumbridge, Varrock, Falador, Catherby and Ardougne, and one leg across the map, walked by an account fresh enough
/// that most of the map charges it.
const LEGS: [[i32; 4]; 7] = [
    [120, 650, 135, 505],
    [120, 650, 300, 550],
    [135, 505, 300, 550],
    [300, 550, 440, 500],
    [440, 500, 550, 580],
    [120, 650, 550, 580],
    [97, 100, 597, 859],
];

fn estimate(facts: &dyn AccountFacts, leg: &[i32; 4], policy: &NavPolicy) -> TravelTime {
    real_defs::pathfinder()
        .nav()
        .estimate(facts, Point::of(leg[0], leg[1]), &Dest::from(Point::of(leg[2], leg[3])), policy)
        .expect("an estimate")
}

/// Under danger a route never reports less time than the shortest walk.
#[test]
fn danger_never_reports_less_time_than_the_shortest_walk() {
    let env = real_defs::server_data();
    for leg in &LEGS {
        let facts = nav_probe::on_foot_facts(env, leg[0], leg[1]);
        let off = estimate(&facts, leg, &NavPolicy::default_policy().with_danger(DangerAvoidance::OFF));
        let on = estimate(&facts, leg, NavPolicy::default_policy());
        assert!(off.raw() > 0 && on.raw() > 0, "both reachable: {leg:?} off={off:?} on={on:?}");
        assert!(on.raw() >= off.raw(), "{leg:?}: danger ON reports {on:?}, OFF {off:?}");
    }
}

/// A walk danger does not touch reports the same time either way.
#[test]
fn an_untouched_walk_reports_the_same_time_either_way() {
    let env = real_defs::server_data();
    let leg = &LEGS[0];
    let facts = nav_probe::on_foot_facts(env, leg[0], leg[1]);
    assert_eq!(
        estimate(&facts, leg, &NavPolicy::default_policy().with_danger(DangerAvoidance::OFF)),
        estimate(&facts, leg, NavPolicy::default_policy()),
        "{leg:?}"
    );
}
