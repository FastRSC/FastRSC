//! `ShantayFareRoomTest`: the pass is bought from a shop, which caps a buy of an item that does not stack at the free
//! slots before it takes the coins: the buy needs a slot free beside the coins that pay for it.
//!
//! See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/net/rsc/handlers/InterfaceShopHandler.java#L139>.

use std::collections::BTreeMap;

use fastrsc_account_data::container::{BankSlot, Inventory, InventorySlot, MutableInventory, bank};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::Quests;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_nav::eligibility::eligibility_inputs::{Fact, Kind};
use fastrsc_nav::eligibility::route_context::RouteContext;
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};
use fastrsc_nav::transports::shantay_pass_transport;

use crate::plan_accounts::stats;
use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const NORTH: Point = Point::of(62, 727);
const COINS: i32 = item_id::COINS;
const PASS: i32 = item_id::SHANTAY_DESERT_PASS;
const LOGS: i32 = item_id::LOGS;

fn account(slots: &[InventorySlot]) -> Snapshot<'static> {
    let mut inv = MutableInventory::new();
    for s in slots {
        inv.set_slot(s.slot, *s);
    }
    let bank = bank::of(&[BankSlot::new(0, COINS, 5000)]);
    Snapshot::new(real_defs::server_data(), inv.snapshot(), bank, stats(70), Quests::empty(), NORTH)
}

fn slots(logs: i32, coins: i32, pass: bool) -> Vec<InventorySlot> {
    let mut slots = Vec::new();
    for _ in 0..logs {
        slots.push(InventorySlot::unnoted(slots.len() as i32, LOGS, 1, false));
    }
    if coins > 0 {
        slots.push(InventorySlot::unnoted(slots.len() as i32, COINS, coins, false));
    }
    if pass {
        slots.push(InventorySlot::unnoted(slots.len() as i32, PASS, 1, false));
    }
    slots
}

fn spec(items: &[(i32, i64, i64, i64)]) -> LoadoutSpec {
    LoadoutSpec::new(
        items.iter().map(|&(id, min, target, max)| Requirement::Item(Item::new(id, min, target, max, false))).collect(),
        false,
        false,
        0,
        false,
    )
}

fn logs(n: i64) -> LoadoutSpec {
    spec(&[(LOGS, n, n, n)])
}

fn logs_and_coins(n: i64) -> LoadoutSpec {
    spec(&[(LOGS, n, n, n), (COINS, 0, 100, 1000)])
}

fn logs_band(min: i64, target: i64, max: i64) -> LoadoutSpec {
    spec(&[(LOGS, min, target, max), (COINS, 0, 100, 1000)])
}

fn plan<'r>(a: &'r Snapshot<'r>, loadout: LoadoutSpec) -> PlanResult<'r> {
    let request = PlanRequest {
        account: a,
        from: NORTH,
        dest: Dest::Area(Area::Rect(Rect::of(64, 760, 64, 760))),
        loadout,
        policy: NavPolicy::default_policy().clone(),
    };
    real_defs::pathfinder().nav().plan(&request).expect("a plan")
}

fn planned<'r>(a: &'r Snapshot<'r>, loadout: LoadoutSpec) -> Route<'r> {
    match plan(a, loadout) {
        PlanResult::Planned(route) => route,
        other => panic!("no route: {}", describe_result(&other)),
    }
}

fn no_route(a: &Snapshot<'_>, loadout: LoadoutSpec) {
    let r = plan(a, loadout);
    assert!(matches!(r, PlanResult::NoRoute { .. }), "{}", describe_result(&r));
}

/// The hop of `route` over `transport`: its fare and its pack.
fn hop<'s>(route: &'s Route<'_>, transport: &str) -> Option<(&'s BTreeMap<i32, i64>, &'s dyn Inventory)> {
    route.steps.iter().find_map(|s| match s {
        Step::Hop { transport: t, fare, pack, .. } if t == transport => Some((fare, &**pack)),
        _ => None,
    })
}

fn buy<'s>(route: &'s Route<'_>) -> Option<(&'s BTreeMap<i32, i64>, &'s dyn Inventory)> {
    hop(route, "SHANTAY_PASS_INTO_DESERT#buy")
}

fn buy_pack<'s>(route: &'s Route<'_>) -> &'s dyn Inventory {
    buy(route).unwrap_or_else(|| panic!("the buy arm: {}", describe(route))).1
}

fn arrival<'s>(route: &'s Route<'_>) -> &'s dyn Inventory {
    match route.steps.last() {
        Some(Step::Arrive { pack, .. }) => &**pack,
        _ => panic!("a route ends arriving"),
    }
}

/// The first bank stop: its index, the pack at it and the pack it leaves.
fn first_stop<'s>(route: &'s Route<'_>) -> (usize, &'s dyn Inventory, &'s dyn Inventory) {
    route
        .steps
        .iter()
        .enumerate()
        .find_map(|(i, s)| match s {
            Step::BankStop { pack, leaving, .. } => Some((i, &**pack, &**leaving)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a stop makes the room: {}", describe(route)))
}

#[test]
fn a_stop_draws_the_exact_fare_into_a_free_slot_and_the_trip_arrives_with_it_free() {
    let a = account(&slots(28, 0, false));
    let route = planned(&a, logs(28));
    let (fare, pack) = buy(&route).unwrap_or_else(|| panic!("the buy arm: {}", describe(&route)));
    assert_eq!(&BTreeMap::from([(COINS, 6)]), fare, "{}", describe(&route));
    assert_eq!(6, pack.count(COINS), "{}", describe(&route));
    assert_eq!(1, pack.empty_slots(), "a slot for the pass beside the coins: {}", describe(&route));
    let (_, at, leaving) = first_stop(&route);
    assert_eq!(6, leaving.count(COINS) - at.count(COINS), "drawn: {}", describe(&route));
    let arrive = arrival(&route);
    assert_eq!(28, arrive.count(LOGS), "{}", describe(&route));
    assert_eq!(0, arrive.count(COINS), "{}", describe(&route));
    assert_eq!(2, arrive.empty_slots(), "{}", describe(&route));
}

#[test]
fn twenty_nine_named_with_the_coins_in_the_bank_cannot_hold_coins_and_pass() {
    no_route(&account(&slots(29, 0, false)), logs(29));
}

#[test]
fn a_full_pack_of_unnamed_items_is_banked_down_to_make_room() {
    let a = account(&slots(30, 0, false));
    let route = planned(&a, logs(5));
    assert!(buy_pack(&route).empty_slots() >= 1, "{}", describe(&route));
    assert_eq!(5, arrival(&route).count(LOGS), "{}", describe(&route));
}

#[test]
fn a_loadout_that_fills_the_pack_has_no_room_for_the_pass() {
    no_route(&account(&slots(30, 0, false)), logs(30));
}

#[test]
fn with_the_coins_named_the_pass_needs_one_slot_beyond_them() {
    let a = account(&slots(28, 100, false));
    let route = planned(&a, logs_and_coins(28));
    buy_pack(&route);
    assert_eq!(94, arrival(&route).count(COINS), "{}", describe(&route));
    assert_eq!(1, arrival(&route).empty_slots(), "{}", describe(&route));

    no_route(&account(&slots(29, 100, false)), logs_and_coins(29));
}

#[test]
fn a_pass_aboard_takes_the_gate_alone_and_spends_it() {
    let a = account(&slots(28, 0, true));
    let route = planned(&a, logs(28));
    assert!(buy(&route).is_none(), "no pass bought with one aboard: {}", describe(&route));
    let (fare, _) =
        hop(&route, "SHANTAY_PASS_INTO_DESERT#pass").unwrap_or_else(|| panic!("the gate alone: {}", describe(&route)));
    assert_eq!(&BTreeMap::from([(PASS, 1)]), fare, "{}", describe(&route));
    assert_eq!(0, arrival(&route).count(PASS), "{}", describe(&route));
}

#[test]
fn the_buy_arm_is_funded_from_coins_and_the_pass_arm_spends_a_carried_pass() {
    let arms = shantay_pass_transport::for_world(real_defs::server_data(), "SHANTAY_PASS_INTO_DESERT");
    assert_eq!(
        vec![Some("buy".to_string()), Some("pass".to_string())],
        arms.iter().map(|t| t.arm()).collect::<Vec<_>>()
    );
    for f in arms[0].prereq().facts() {
        assert!(!(f.item_id == PASS && f.kind != Kind::ROOM_FOR), "the buy reads no carried pass: {f:?}");
    }
    assert_eq!(&[Fact::carried_at_least(PASS, 1)][..], arms[1].prereq().facts());
    let fares = arms[1].fares();
    assert!(fares.iter().all(|f| f.spent.id == PASS && f.spent.count == 1), "{fares:?}");
}

#[test]
fn room_for_reads_the_pack_as_the_server_does() {
    let env = real_defs::server_data();
    let full = account(&slots(29, 100, false));
    let roomy = account(&slots(28, 100, false));
    let policy = NavPolicy::default_policy();
    let ctx = |a| RouteContext::new(a, policy, env);
    assert!(env.item(PASS).unwrap().stackable);
    assert!(!Fact::room_for(PASS, 1).test(&ctx(&full)));
    assert!(Fact::room_for(COINS, 1000).test(&ctx(&full)), "merges into the stack");
    assert!(Fact::room_for(PASS, 1).test(&ctx(&roomy)));
    assert!(!Fact::room_for(LOGS, 2).test(&ctx(&roomy)), "a non-stackable, one slot each");
    assert!(Fact::room_for(PASS, 1).test_banked(&ctx(&full)), "a stop can bank what is in the way");
    assert!(Fact::room_for(PASS, 1).reads_pack());
}

#[test]
fn the_displacement_makes_the_passes_slot_as_well_as_the_coins() {
    let a = account(&slots(30, 0, false));
    let route = planned(&a, LoadoutSpec::any());
    let pack = buy_pack(&route);
    assert_eq!(6, pack.count(COINS), "{}", describe(&route));
    assert_eq!(1, pack.empty_slots(), "{}", describe(&route));
    assert_eq!(28, arrival(&route).count(LOGS), "{}", describe(&route));
}

#[test]
fn a_full_pack_carrying_its_coins_banks_its_surplus_then_buys() {
    let a = account(&slots(29, 100, false));
    let route = planned(&a, spec(&[(LOGS, 28, 28, 29), (COINS, 0, 100, 1000)]));
    let buy_at = route
        .steps
        .iter()
        .position(|s| matches!(s, Step::Hop { transport, .. } if transport == "SHANTAY_PASS_INTO_DESERT#buy"))
        .unwrap_or_else(|| panic!("the buy arm: {}", describe(&route)));
    let (stop_at, _, leaving) = first_stop(&route);
    assert!(stop_at < buy_at, "{}", describe(&route));
    assert_eq!(28, leaving.count(LOGS), "the surplus log banked: {}", describe(&route));
    assert_eq!(106, leaving.count(COINS), "the coins' target held past the fare: {}", describe(&route));
    assert_eq!(1, buy_pack(&route).empty_slots(), "{}", describe(&route));
    assert_eq!(100, arrival(&route).count(COINS), "{}", describe(&route));
}

#[test]
fn a_full_any_pack_banks_an_unnamed_slot_for_the_pass() {
    let a = account(&slots(29, 100, false));
    let route = planned(&a, LoadoutSpec::any());
    let pack = buy_pack(&route);
    assert_eq!(1, pack.empty_slots(), "{}", describe(&route));
    assert_eq!(100, pack.count(COINS), "the coins carried stay: {}", describe(&route));
    assert_eq!(28, arrival(&route).count(LOGS), "one log banked: {}", describe(&route));
}

#[test]
fn a_withdraw_stop_makes_its_room_out_of_what_the_loadout_does_not_need() {
    let env = real_defs::server_data();
    assert!(env.item(item_id::GOLD_BAR).unwrap().base_price > env.item(LOGS).unwrap().base_price);
    let mut s = Vec::new();
    for _ in 0..27 {
        s.push(InventorySlot::unnoted(s.len() as i32, LOGS, 1, false));
    }
    for _ in 0..3 {
        s.push(InventorySlot::unnoted(s.len() as i32, item_id::GOLD_BAR, 1, false));
    }
    let a = account(&s);
    let route = planned(&a, logs(27));
    let pack = buy_pack(&route);
    assert_eq!(6, pack.count(COINS), "{}", describe(&route));
    assert_eq!(27, pack.count(LOGS), "{}", describe(&route));
    assert!(pack.empty_slots() >= 1, "{}", describe(&route));
    assert_eq!(27, arrival(&route).count(LOGS), "{}", describe(&route));
    assert_eq!(0, arrival(&route).count(item_id::GOLD_BAR), "{}", describe(&route));
}

#[test]
fn a_target_gives_way_to_the_pass_and_a_min_does_not() {
    let a = account(&slots(29, 100, false));
    no_route(&a, logs_band(29, 29, 29));
    let given = planned(&a, logs_band(20, 29, 29));
    assert_eq!(1, buy_pack(&given).empty_slots(), "{}", describe(&given));
    assert_eq!(28, arrival(&given).count(LOGS), "the target gave a log: {}", describe(&given));

    let route = planned(&a, logs_band(20, 28, 29));
    buy_pack(&route);
    assert_eq!(28, arrival(&route).count(LOGS), "the one above the target banked: {}", describe(&route));
}

fn with_amulet(worn: bool) -> Vec<InventorySlot> {
    let mut s = Vec::new();
    for _ in 0..28 {
        s.push(InventorySlot::unnoted(s.len() as i32, LOGS, 1, false));
    }
    s.push(InventorySlot::unnoted(s.len() as i32, COINS, 100, false));
    s.push(InventorySlot::unnoted(s.len() as i32, item_id::AMULET_OF_ACCURACY, 1, worn));
    s
}

#[test]
fn a_worn_slot_above_its_target_goes_with_the_stops_settle() {
    let amulet = item_id::AMULET_OF_ACCURACY;
    for worn in [true, false] {
        let a = account(&with_amulet(worn));
        let route = planned(&a, spec(&[(LOGS, 28, 28, 28), (COINS, 0, 100, 1000), (amulet, 0, 0, 1)]));
        assert!(buy(&route).is_some(), "worn {worn}: {}", describe(&route));
        assert_eq!(0, arrival(&route).count(amulet), "worn {worn}, banked: {}", describe(&route));
        assert_eq!(28, arrival(&route).count(LOGS), "worn {worn}: {}", describe(&route));
    }
}

#[test]
fn the_fare_is_never_banked_for_room_though_above_its_target() {
    let bar = item_id::GOLD_BAR;
    let env = real_defs::server_data();
    assert!(
        env.item(bar).unwrap().base_price as i64 > 100 * env.item(COINS).unwrap().base_price as i64,
        "the premise: the coins are cheaper"
    );
    let mut s = Vec::new();
    for _ in 0..28 {
        s.push(InventorySlot::unnoted(s.len() as i32, LOGS, 1, false));
    }
    s.push(InventorySlot::unnoted(s.len() as i32, COINS, 100, false));
    s.push(InventorySlot::unnoted(s.len() as i32, bar, 1, false));
    let a = account(&s);
    let route = planned(&a, spec(&[(LOGS, 28, 28, 28), (COINS, 0, 0, 1000), (bar, 0, 0, 1)]));
    let pack = buy_pack(&route);
    assert!(pack.count(COINS) >= 6, "the fare kept: {}", describe(&route));
    assert_eq!(0, pack.count(bar), "the bar banked: {}", describe(&route));

    no_route(&account(&slots(29, 100, false)), spec(&[(LOGS, 29, 29, 29), (COINS, 0, 0, 1000)]));
}
