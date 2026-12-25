//! `OldBridgeArrowFareTest`: the old bridge's fare is three arrows of one kind, drawn exactly, and none of the chain
//! that lights them arrives.

use std::collections::{BTreeMap, HashMap, HashSet};

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::QuestId;
use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_nav::eligibility::route_context::RouteContext;
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};
use fastrsc_nav::transport::{self, Consumed, Transport};
use fastrsc_nav::transports::underground_pass_old_bridge_transport::{
    self as old_bridge, UndergroundPassOldBridgeTransport,
};

use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const ARDOUGNE: Point = Point::of(613, 593);

const PAST_BRIDGE: Point = Point::of(709, 3420);

fn kit() -> LoadoutSpec {
    LoadoutSpec::of(vec![
        Requirement::Item(Item::new(item_id::SHORTBOW, 1, 1, 1, false)),
        Requirement::Item(Item::new(item_id::ROPE, 1, 1, 1, false)),
    ])
}

#[test]
fn exactly_three_banked_arrows_are_drawn_and_none_of_the_chain_arrives() {
    plan(&HashMap::new(), &HashMap::from([(item_id::BRONZE_ARROWS, 10)]), |r| {
        let route = planned(r);
        let mut stop = None;
        let mut crossing = None;
        let mut arrive = None;
        for s in &route.steps {
            match s {
                Step::BankStop { leaving, .. } if crossing.is_none() => stop = Some(leaving),
                Step::Hop { transport, entry, fare, .. } if transport.starts_with("UNDERGROUND_PASS_OLD_BRIDGE") => {
                    crossing = Some((*entry, fare))
                }
                Step::Arrive { pack, .. } => arrive = Some(pack),
                _ => {}
            }
        }
        let stop = stop.unwrap_or_else(|| panic!("a bank stop before the bridge: {}", describe(route)));
        assert_eq!(
            old_bridge::LIT_ARROWS as i64,
            stop.count(item_id::BRONZE_ARROWS),
            "it draws exactly three of the ten: {}",
            describe(route)
        );
        let (entry, fare) = crossing.unwrap_or_else(|| panic!("the crossing: {}", describe(route)));
        assert_eq!(Point::of(702, 3421), entry, "from Koftik's floor, where the cloth and fire are");
        assert_eq!(&BTreeMap::from([(item_id::BRONZE_ARROWS, 3)]), fare, "three arrows are the fare");
        let arrive = arrive.unwrap_or_else(|| panic!("it arrives: {}", describe(route)));
        for id in [item_id::BRONZE_ARROWS, item_id::LIT_ARROW, item_id::ARROW, item_id::DAMP_CLOTH] {
            assert_eq!(0, arrive.count(id), "with none of the chain: {}", item_id::name_of(id));
        }
    });
}

#[test]
fn two_arrows_are_no_fare() {
    plan(&HashMap::new(), &HashMap::from([(item_id::BRONZE_ARROWS, 2)]), |r| {
        assert!(
            !matches!(r, PlanResult::Planned(_)),
            "two banked: the crossing makes three, so nothing crosses: {}",
            describe_result(r)
        );
    });
}

#[test]
fn no_arrows_anywhere_is_an_honest_no_route() {
    plan(&HashMap::new(), &HashMap::new(), |r| {
        assert!(
            !matches!(r, PlanResult::Planned(_)),
            "no arrow carried or banked: nothing crosses: {}",
            describe_result(r)
        );
    });
}

/// The gate opens on three arrows of one kind, and the fare is three of the first such kind.
#[test]
fn the_gate_and_the_fare_agree_on_three_of_one_kind() {
    let bronze = item_id::BRONZE_ARROWS;
    let iron = item_id::IRON_ARROWS;
    assert_crossing(&[(bronze, 2), (iron, 2)], None);
    assert_crossing(&[(bronze, 1)], None);
    assert_crossing(&[(iron, 3)], Some(iron));
    assert_crossing(&[(bronze, 2), (iron, 3)], Some(iron));
    assert_crossing(&[(bronze, 3), (iron, 50)], Some(bronze));
    assert_crossing(&[(bronze, 10)], Some(bronze));
}

/// Past three of one kind carried, a kind carried with three owned beats an earlier kind owned, so the stop tops up
/// what is carried.
#[test]
fn a_kind_carried_with_three_owned_beats_an_earlier_kind_banked() {
    let bronze = item_id::BRONZE_ARROWS;
    let iron = item_id::IRON_ARROWS;
    let banked = HashMap::from([(iron, 50), (bronze, 50)]);
    assert_eq!(vec![Consumed::new(iron, 3)], bridge().consumes(&holder(&HashMap::from([(iron, 1)]), &banked)));
    assert_eq!(
        vec![Consumed::new(bronze, 3)],
        bridge().consumes(&holder(&HashMap::from([(iron, 1), (bronze, 3)]), &banked)),
        "three carried come first"
    );
    assert_eq!(
        vec![Consumed::new(bronze, 3)],
        bridge().consumes(&holder(&HashMap::new(), &banked)),
        "none carried: the first kind owned"
    );
    assert_eq!(
        vec![Consumed::new(bronze, 3)],
        bridge().consumes(&holder(&HashMap::from([(iron, 1)]), &HashMap::from([(bronze, 50)]))),
        "the iron carried is not three owned"
    );

    plan(&HashMap::from([(iron, 1)]), &banked, |r| {
        let route = planned(r);
        let (fare, pack) = route
            .steps
            .iter()
            .find_map(|s| match s {
                Step::Hop { transport, fare, pack, .. } if transport.starts_with("UNDERGROUND_PASS_OLD_BRIDGE") => {
                    Some((fare, pack))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("the crossing: {}", describe(route)));
        assert_eq!(&BTreeMap::from([(iron, 3)]), fare, "{}", describe(route));
        assert_eq!(3, pack.count(iron), "the stop drew two iron: {}", describe(route));
        assert_eq!(0, pack.count(bronze), "and no bronze: {}", describe(route));
    });
}

#[test]
fn the_fare_is_owned_as_three_of_one_kind_or_a_chain_under_way() {
    let bronze = item_id::BRONZE_ARROWS;
    let iron = item_id::IRON_ARROWS;
    assert!(!old_bridge::fare_owned(&holder(&HashMap::from([(bronze, 2)]), &HashMap::from([(iron, 2)]))));
    assert!(old_bridge::fare_owned(&holder(&HashMap::from([(bronze, 2)]), &HashMap::from([(bronze, 1)]))));
    assert!(old_bridge::fare_owned(&holder(&HashMap::from([(item_id::LIT_ARROW, 1)]), &HashMap::new())));
    assert!(old_bridge::fare_owned(&holder(&HashMap::from([(item_id::DAMP_CLOTH, 1)]), &HashMap::new())));
}

fn assert_crossing(arrows: &[(i32, i32)], paid: Option<i32>) {
    let mut pack: HashMap<i32, i32> = arrows.iter().copied().collect();
    pack.insert(item_id::SHORTBOW, 1);
    let bot = holder(&pack, &HashMap::new());
    let bridge = bridge();
    let open = bridge.prereq().test(&RouteContext::new(&bot, NavPolicy::default_policy(), real_defs::server_data()));
    assert_eq!(paid.is_some(), open, "the gate for {arrows:?}");
    if let Some(paid) = paid {
        assert_eq!(
            vec![Consumed::new(paid, old_bridge::LIT_ARROWS as i64)],
            bridge.consumes(&bot),
            "the fare for {arrows:?}"
        );
    }
}

fn bridge() -> &'static dyn Transport {
    real_defs::pathfinder()
        .transports()
        .iter()
        .map(|t| t.as_ref())
        .find(|t| transport::downcast::<UndergroundPassOldBridgeTransport>(*t).is_some())
        .expect("the bridge")
}

fn holder(pack: &HashMap<i32, i32>, bank: &HashMap<i32, i32>) -> InputsProbeBot<'static> {
    let quests = HashMap::from([(QuestId::BIOHAZARD.id(), -1), (QuestId::UNDERGROUND_PASS.id(), 2)]);
    InputsProbeBot::new(
        real_defs::server_data(),
        &HashMap::from([(Skill::RANGED, 40)]),
        pack,
        &HashSet::new(),
        bank,
        &quests,
        CacheValues::empty().clone(),
    )
}

fn planned<'a, 'r>(r: &'a PlanResult<'r>) -> &'a Route<'r> {
    match r {
        PlanResult::Planned(route) => route,
        other => panic!("{}", describe_result(other)),
    }
}

/// Plans from Ardougne past the bridge carrying `carried` and the kit, and hands the result to `check`.
fn plan(carried: &HashMap<i32, i32>, bank: &HashMap<i32, i32>, check: impl FnOnce(&PlanResult<'_>)) {
    let env = real_defs::server_data();
    let mut quests: HashMap<i32, i32> = QuestId::VALUES.iter().map(|q| (q.id(), 0)).collect();
    quests.insert(QuestId::BIOHAZARD.id(), -1);
    quests.insert(QuestId::UNDERGROUND_PASS.id(), 2); // the stage the crossing asks for
    let mut pack = carried.clone();
    pack.insert(item_id::SHORTBOW, 1);
    pack.insert(item_id::ROPE, 1);
    let holdings =
        InputsProbeBot::new(env, &HashMap::new(), &pack, &HashSet::new(), bank, &quests, CacheValues::empty().clone());
    let bot = Snapshot::new(
        env,
        holdings.shared_inventory(),
        holdings.shared_bank(),
        holdings.shared_stats(),
        holdings.shared_quests(),
        ARDOUGNE,
    );
    let request = PlanRequest {
        account: &bot,
        from: ARDOUGNE,
        dest: PAST_BRIDGE.into(),
        loadout: kit(),
        policy: NavPolicy::default_policy().clone(),
    };
    check(&real_defs::pathfinder().nav().plan(&request).expect("a plan"));
}
