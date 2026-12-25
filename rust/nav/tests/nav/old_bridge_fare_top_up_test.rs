//! `OldBridgeFareTopUpTest`: a stop that tops up the loadout keeps the carried fare.

use std::collections::{BTreeMap, HashMap, HashSet};

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::quest::QuestId;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::route::{PlanRequest, PlanResult, Step};

use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const ARDOUGNE: Point = Point::of(613, 593);

const PAST_BRIDGE: Point = Point::of(709, 3420);

const ARROWS: i32 = item_id::BRONZE_ARROWS;
const SHARK: i32 = item_id::SHARK;

/// Names neither the arrows nor the bucket, and wants more sharks than are carried.
fn kit() -> LoadoutSpec {
    LoadoutSpec::new(
        vec![
            Requirement::Item(Item::new(item_id::SHORTBOW, 1, 1, 1, false)),
            Requirement::Item(Item::new(item_id::ROPE, 1, 1, 1, false)),
            Requirement::Item(Item::new(item_id::SHARK, 1, 24, 24, false)),
        ],
        false,
        false,
        0,
        false,
    )
}

#[test]
fn a_stop_that_tops_up_the_loadout_keeps_the_carried_fare() {
    let mut quests: HashMap<i32, i32> = QuestId::VALUES.iter().map(|q| (q.id(), 0)).collect();
    quests.insert(QuestId::BIOHAZARD.id(), -1);
    quests.insert(QuestId::UNDERGROUND_PASS.id(), 2);
    let pack =
        HashMap::from([(item_id::SHORTBOW, 1), (item_id::ROPE, 1), (ARROWS, 3), (SHARK, 5), (item_id::BUCKET, 1)]);
    // Fare items of other transports: owned, never needed here.
    let bank = HashMap::from([(SHARK, 30), (item_id::LAW_RUNE, 10), (item_id::FIRE_RUNE, 10), (item_id::AIR_RUNE, 10)]);
    let bot = InputsProbeBot::new(
        real_defs::server_data(),
        &HashMap::new(),
        &pack,
        &HashSet::new(),
        &bank,
        &quests,
        CacheValues::empty().clone(),
    );
    let request = PlanRequest {
        account: &bot,
        from: ARDOUGNE,
        dest: PAST_BRIDGE.into(),
        loadout: kit(),
        policy: NavPolicy::default_policy().clone(),
    };
    let route = match real_defs::pathfinder().nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("{}", describe_result(&other)),
    };
    let mut stop = None;
    let mut crossing = None;
    for s in &route.steps {
        match s {
            Step::BankStop { leaving, .. } if crossing.is_none() => stop = Some(leaving),
            Step::Hop { transport, fare, .. } if transport.starts_with("UNDERGROUND_PASS_OLD_BRIDGE") => {
                crossing = Some(fare)
            }
            _ => {}
        }
    }
    let (Some(stop), Some(fare)) = (stop, crossing) else {
        panic!("{}", describe(&route));
    };
    assert_eq!(24, stop.count(SHARK), "the stop tops the sharks to target: {}", describe(&route));
    assert_eq!(3, stop.count(ARROWS), "and keeps exactly the fare: {}", describe(&route));
    assert_eq!(0, stop.count(item_id::BUCKET), "and banks what the loadout does not name");
    assert_eq!(&BTreeMap::from([(ARROWS, 3)]), fare);
}
