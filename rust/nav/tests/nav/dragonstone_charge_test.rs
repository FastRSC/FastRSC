//! `DragonstoneChargeTest`: a rub of the dragonstone amulet spends one of its charges, which the account holds as
//! four an amulet less the rubs `charged_ds_amulet` counts: a route never rubs more than that, and the amulet stays in
//! the pack.

use std::collections::{BTreeMap, HashMap, HashSet};

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_nav::charge::Charge;
use fastrsc_nav::engine::Waypoint;
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::planner::inputs_probe_bot::InputsProbeBot;
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};

use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const AMULET: i32 = item_id::CHARGED_DRAGONSTONE_AMULET;
const LUMBRIDGE: Point = Point::of(120, 648);

fn karamja() -> Dest {
    Dest::Area(Area::Rect(Rect::of(358, 694, 362, 698)))
}

fn rubs() -> NavPolicy {
    NavPolicy::new(NavPolicy::default_policy().danger, false, true, HashMap::new(), false)
}

fn charge() -> i32 {
    Charge::DRAGONSTONE_AMULET.id()
}

fn probe(items: &[(i32, i32)], bank: &[(i32, i32)], cache: CacheValues) -> InputsProbeBot<'static> {
    InputsProbeBot::new(
        real_defs::server_data(),
        &HashMap::new(),
        &items.iter().copied().collect(),
        &HashSet::new(),
        &bank.iter().copied().collect(),
        &HashMap::new(),
        cache,
    )
}

fn used(rubs: i32) -> CacheValues {
    CacheValues::new(HashMap::new(), HashMap::from([(Charge::DRAGONSTONE_AMULET.uses_key().to_string(), rubs)]))
}

fn account(amulets: i32, rubs: i32, banked: i32) -> InputsProbeBot<'static> {
    probe(&[(AMULET, amulets)], &[(AMULET, banked)], used(rubs))
}

fn account_untracked(amulets: i32) -> InputsProbeBot<'static> {
    probe(&[(AMULET, amulets)], &[], CacheValues::empty().clone())
}

fn planned<'r>(account: &'r dyn AccountFacts) -> Route<'r> {
    let request =
        PlanRequest { account, from: LUMBRIDGE, dest: karamja(), loadout: LoadoutSpec::any(), policy: rubs() };
    match real_defs::pathfinder().nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("{}", describe_result(&other)),
    }
}

#[test]
fn a_rub_is_one_charge_and_the_amulet_stays() {
    let a = account(1, 3, 0);
    let route = planned(&a);
    let fare = route
        .steps
        .iter()
        .find_map(|s| match s {
            Step::Hop { transport, fare, .. } if transport.starts_with("DRAGONSTONE_AMULET_") => Some(fare.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("the last charge rubs to Karamja: {}", describe(&route)));
    assert_eq!(BTreeMap::from([(charge(), 1)]), fare, "{}", describe(&route));
    assert_eq!(BTreeMap::from([(charge(), 1)]), route.debits, "{}", describe(&route));
    assert_eq!(1, route.steps.last().unwrap().pack().count(AMULET), "the pack keeps the amulet: {}", describe(&route));
}

#[test]
fn a_route_never_rubs_more_than_the_charges_held() {
    assert!(two_rubs(&account(1, 3, 0)).is_none(), "one amulet on its last rub");
    assert!(two_rubs(&account(1, 2, 0)).is_some(), "one amulet with two rubs left");
    assert!(two_rubs(&account(1, 0, 0)).is_some(), "a fresh amulet");
    assert!(two_rubs(&account_untracked(1)).is_some(), "an untracked key is a fresh amulet");
    assert!(two_rubs(&account(2, 3, 0)).is_some(), "the other amulet's four");
    assert!(two_rubs(&account(1, 3, 1)).is_none(), "a banked amulet's four are no use until a stop draws it");
    let a = account(2, 3, 0);
    let r = two_rubs(&a).expect("two rubs");
    assert_eq!(BTreeMap::from([(charge(), 2)]), r.debits, "{}", describe(&r));
}

/// The planner budgets charges as the route walker does, from the pack: an amulet whose charges the cache says are
/// spent pays no rub though another is banked, so the way to Karamja is the ship, its fare drawn.
#[test]
fn a_banked_amulet_pays_no_rub_the_carried_one_cannot() {
    let a = probe(&[(AMULET, 1)], &[(AMULET, 1), (item_id::COINS, 100)], used(4));
    let route = planned(&a);
    for s in &route.steps {
        if let Step::Hop { transport, .. } = s {
            assert!(!transport.starts_with("DRAGONSTONE_AMULET_"), "no rub: {}", describe(&route));
        }
    }
    assert!(!route.debits.contains_key(&charge()), "{}", describe(&route));
}

fn two_rubs(account: &dyn AccountFacts) -> Option<Route<'_>> {
    let pf = real_defs::pathfinder();
    let mut way = vec![Waypoint::Walk(LUMBRIDGE)];
    let draynor = rub("DRAGONSTONE_AMULET_DRAYNOR", &mut way, LUMBRIDGE);
    let karamja_tile = rub("DRAGONSTONE_AMULET_KARAMJA", &mut way, draynor);
    let request =
        PlanRequest { account, from: LUMBRIDGE, dest: karamja(), loadout: LoadoutSpec::any(), policy: rubs() };
    pf.nav().assemble(&request, &way, 0, Area::Point(karamja_tile)).expect("overrides read")
}

fn rub(name: &str, way: &mut Vec<Waypoint>, from: Point) -> Point {
    let pf = real_defs::pathfinder();
    for (i, t) in pf.transports().iter().enumerate() {
        if t.name() == name {
            let to = t.destination_from(from);
            way.push(Waypoint::Take { transport: i as i32, entry: from, landing: to });
            way.push(Waypoint::Walk(to));
            return to;
        }
    }
    panic!("no {name}");
}
