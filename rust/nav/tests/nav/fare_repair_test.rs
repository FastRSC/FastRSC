//! `FareRepairTest`.

use std::collections::HashMap;

use fastrsc_account_data::container::{bank, inventory};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::Quests;
use fastrsc_game_data::geometry::{Dest, Point};
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};
use fastrsc_nav::transport_ref::Arm;

use crate::plan_accounts::stats;
use crate::real_defs;
use crate::route_steps::describe_result;

const LUMBRIDGE: Point = Point::of(122, 647);
const WEST_ARDOUGNE: Point = Point::of(624, 576);
const FENCED: [&str; 10] = [
    "DRAGONSTONE_AMULET_EDGEVILLE",
    "YOUNG_TO_VILLAGE@160_453",
    "VILLAGE_TO_KHAZARD",
    "DRAGONSTONE_AMULET_DRAYNOR",
    "DRAGONSTONE_AMULET_AL_KHARID",
    "GLIDER_AL_KHARID_TO_GRAND_TREE",
    "STRONGHOLD_TO_KHAZARD",
    "ARDOUGNE_WALL_GATEWAY@622_588",
    "PLAGUE_CITY_DUG_UP_SOIL_447",
    "PLAGUE_CITY_SEWER_PIPE_TO_WEST_ARDOUGNE_FREE",
];

fn fresh() -> Snapshot<'static> {
    let env = real_defs::server_data();
    Snapshot::new(env, inventory::empty(), bank::empty(), stats(1), Quests::empty(), LUMBRIDGE)
}

fn planned<'r>(fresh: &'r Snapshot<'r>, policy: &NavPolicy) -> Route<'r> {
    let request = PlanRequest {
        account: fresh,
        from: LUMBRIDGE,
        dest: Dest::from(WEST_ARDOUGNE),
        loadout: LoadoutSpec::any(),
        policy: policy.clone(),
    };
    match real_defs::pathfinder().nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("no route: {}", describe_result(&other)),
    }
}

/// A chain two fares deep is repaired to the lightest chain the pack can pay.
#[test]
fn repair_is_exact_past_two_unpaid_fares() {
    let pf = real_defs::pathfinder();
    let fresh = fresh();
    let mut fenced = NavPolicy::new(DangerAvoidance::OFF, false, true, HashMap::new(), false).with_all_eligible();
    for name in FENCED {
        fenced = fenced.prohibit(&Arm { key: name.to_string() });
    }
    let got = planned(&fresh, &fenced);

    // An empty pack pays for nothing, so the chains it can take are the fare-free ones: the lightest, planned with
    // every consuming transport prohibited, is the answer.
    let mut fare_free = fenced.clone();
    for t in pf.transports().iter() {
        if !t.consumes(&fresh).is_empty() {
            fare_free = fare_free.prohibit(&Arm { key: t.name().to_string() });
        }
    }
    let want = planned(&fresh, &fare_free);

    for s in &got.steps {
        if let Step::Hop { transport, fare, .. } = s {
            assert!(fare.is_empty(), "an empty pack pays no fare: {transport}");
        }
    }
    assert_eq!(want.total_cost_deci, got.total_cost_deci, "the repair found a payable chain, but not the lightest one");
}
