//! `BankStopCostTest`.

use std::collections::HashMap;

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::data::location::Location;
use fastrsc_game_data::geometry::{Area, Dest, Point};
use fastrsc_nav::bank_site;
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::route::{PlanRequest, PlanResult, Route};
use fastrsc_nav::transports::banks;

use crate::plan_accounts::{account, bank, pack, stats};
use crate::real_defs;
use crate::route_steps::{arrival_of, describe_result, stop_of};

const LUMBRIDGE: Point = Point::of(122, 647);

fn on_foot() -> NavPolicy {
    NavPolicy::new(DangerAvoidance::OFF, false, false, HashMap::new(), false)
}

fn sword() -> LoadoutSpec {
    LoadoutSpec::new(
        vec![Requirement::Item(Item::new(item_id::BRONZE_LONG_SWORD, 1, 1, 1, false))],
        false,
        true,
        0,
        false,
    )
}

fn banking(item: i32, at: Point) -> Snapshot<'static> {
    let env = real_defs::server_data();
    account(env, pack(&[]), bank(&[(item, 1)]), stats(99), fastrsc_account_data::quest::Quests::empty(), at)
}

fn try_plan(
    account: &dyn AccountFacts,
    goal: Dest,
    kit: LoadoutSpec,
    policy: NavPolicy,
) -> Result<PlanResult<'_>, String> {
    real_defs::pathfinder().nav().plan(&PlanRequest { account, from: account.pos(), dest: goal, loadout: kit, policy })
}

fn plan(account: &dyn AccountFacts, goal: Dest, kit: LoadoutSpec, policy: NavPolicy) -> Route<'_> {
    match try_plan(account, goal, kit, policy).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("plans: {}", describe_result(&other)),
    }
}

fn with_override(policy: &NavPolicy, key: &str, value: i32) -> NavPolicy {
    let mut overrides = policy.cost_overrides.clone();
    overrides.insert(key.to_string(), value);
    NavPolicy { cost_overrides: overrides, ..policy.clone() }
}

#[test]
fn a_planned_stop_costs_its_banks_price_and_a_policy_reprices_it_by_name() {
    let fighter = banking(item_id::BRONZE_LONG_SWORD, LUMBRIDGE);
    let draynor = banks::of(Location::BankDraynor).unwrap();
    let here = Dest::from(LUMBRIDGE);

    let base = plan(&fighter, here.clone(), sword(), on_foot());
    assert_eq!(draynor.tile, stop_of(&base), "Draynor is the nearest bank");

    let dearer = plan(&fighter, here.clone(), sword(), on_foot().cost_bank(draynor, draynor.cost + 30).unwrap());
    assert_eq!(draynor.tile, stop_of(&dearer), "three ticks more still leaves Draynor nearest");
    assert_eq!(base.total_cost_deci + 30, dearer.total_cost_deci, "the raise is the whole difference");

    let wire = plan(&fighter, here.clone(), sword(), with_override(&on_foot(), &draynor.name, draynor.cost + 30));
    assert_eq!(dearer.total_cost_deci, wire.total_cost_deci, "a name on the wire is the same override");

    let shunned = plan(&fighter, here, sword(), on_foot().cost_bank(draynor, 100_000).unwrap());
    assert_ne!(draynor.tile, stop_of(&shunned), "a busy enough Draynor sends the stop elsewhere");
}

#[test]
fn a_walk_to_any_bank_for_the_kit_pays_each_banks_stop() {
    let env = real_defs::server_data();
    let fighter = banking(item_id::BRONZE_LONG_SWORD, LUMBRIDGE);
    let draynor = banks::of(Location::BankDraynor).unwrap();

    let base = plan(&fighter, banks::any(env), sword(), on_foot());
    assert_eq!(draynor.tile, stop_of(&base), "Draynor is the nearest bank");

    let dearer = plan(&fighter, banks::any(env), sword(), on_foot().cost_bank(draynor, draynor.cost + 30).unwrap());
    assert_eq!(draynor.tile, stop_of(&dearer), "three ticks more still leaves Draynor nearest");
    assert_eq!(base.total_cost_deci + 30, dearer.total_cost_deci, "the raise is the whole difference");

    let shunned = plan(&fighter, banks::any(env), sword(), on_foot().cost_bank(draynor, 100_000).unwrap());
    assert_ne!(Area::Point(draynor.tile), arrival_of(&shunned), "a busy enough Draynor sends the walk to another bank");
    assert_eq!(arrival_of(&shunned), Area::Point(stop_of(&shunned)), "and it banks where it arrives");
}

#[test]
fn an_estimate_through_a_bank_stop_costs_that_banks_price() {
    let env = real_defs::server_data();
    let pf = real_defs::pathfinder();
    let inside = Point::of(202, 484);
    let outside = Point::of(202, 486);
    let keyless = banking(item_id::BRASS_KEY, outside);
    let base = pf.nav().estimate(&keyless, outside, &Dest::from(inside), &on_foot()).unwrap().raw();
    let mut dearer = on_foot();
    for b in banks::on(env).iter() {
        dearer = dearer.cost_bank(b, b.cost + 30).unwrap();
    }
    let raised = pf.nav().estimate(&keyless, outside, &Dest::from(inside), &dearer).unwrap().raw();
    let holder = account(
        env,
        pack(&[(item_id::BRASS_KEY, 1)]),
        bank(&[]),
        stats(99),
        fastrsc_account_data::quest::Quests::empty(),
        outside,
    );
    let direct = pf.nav().estimate(&holder, outside, &Dest::from(inside), &on_foot()).unwrap().raw();
    assert!(direct >= 0 && base > direct, "the key in the bank is a trip to fetch it: {base} vs {direct}");
    assert_eq!(base + 30, raised, "every stop three ticks dearer: the trip is three ticks longer");
}

#[test]
fn a_bank_stop_takes_a_price_never_a_prohibit() {
    let draynor = banks::of(Location::BankDraynor).unwrap();
    assert!(on_foot().cost_bank(draynor, -1).is_err());
    assert!(on_foot().cost_bank(draynor, NavPolicy::PROHIBITIVE).is_err());
    assert!(on_foot().cost_bank(draynor, bank_site::MAX_COST + 1).is_err());
    let fighter = banking(item_id::BRONZE_LONG_SWORD, LUMBRIDGE);
    let here = Dest::from(LUMBRIDGE);
    for (key, value) in
        [(draynor.name.as_str(), NavPolicy::PROHIBITIVE), (draynor.name.as_str(), i32::MAX - 1), ("Draynor bnak", 200)]
    {
        assert!(
            try_plan(&fighter, here.clone(), sword(), with_override(&on_foot(), key, value)).is_err(),
            "{key} at {value} is refused"
        );
    }
}
