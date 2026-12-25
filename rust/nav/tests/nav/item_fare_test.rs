//! `ItemFareTest`.

use fastrsc_account_data::container::{BankSlot, Inventory, InventorySlot, MutableInventory, bank};
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};

use crate::plan_accounts::{quests_done, stats};
use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const STORE: Point = Point::of(166, 3523);
const JAKUT: Point = Point::of(113, 3546);
const AL_KHARID_BANK: Point = Point::of(90, 694);
const PORT_SARIM: Point = Point::of(268, 650);
const KARAMJA: Point = Point::of(330, 713);

fn staff() -> LoadoutSpec {
    LoadoutSpec::new(vec![Requirement::Item(Item::new(item_id::DRAMEN_STAFF, 1, 1, 1, false))], false, false, 0, false)
}

/// `carried` and `banked` in order, as the Java test's maps give them.
fn account(at: Point, carried: &[(i32, i32)], banked: &[(i32, i32)]) -> Snapshot<'static> {
    let env = real_defs::server_data();
    let mut slots = Vec::new();
    for &(item, n) in carried {
        if env.is_stackable(item) {
            slots.push(InventorySlot::unnoted(slots.len() as i32, item, n, false));
        } else {
            for _ in 0..n {
                slots.push(InventorySlot::unnoted(slots.len() as i32, item, 1, false));
            }
        }
    }
    let mut inv = MutableInventory::new();
    for s in &slots {
        inv.set_slot(s.slot, *s);
    }
    let mut bank_slots = Vec::new();
    for &(item, n) in banked {
        if n > 0 {
            bank_slots.push(BankSlot::new(bank_slots.len() as i32, item, n));
        }
    }
    Snapshot::new(env, inv.snapshot(), bank::of(&bank_slots), stats(70), quests_done(), at)
}

fn with_diamonds(at: Point, carried: i32, banked: i32, staff: bool) -> Snapshot<'static> {
    let mut pack = Vec::new();
    if staff {
        pack.push((item_id::DRAMEN_STAFF, 1));
    }
    pack.push((item_id::DIAMOND, carried));
    account(at, &pack, &[(item_id::DIAMOND, banked)])
}

fn plan<'r>(a: &'r Snapshot<'r>, to: Point, loadout: LoadoutSpec) -> PlanResult<'r> {
    let request = PlanRequest {
        account: a,
        from: a.pos(),
        dest: Dest::Area(Area::Rect(Rect::of(to.x, to.y, to.x, to.y))),
        loadout,
        policy: NavPolicy::default_policy().clone(),
    };
    real_defs::pathfinder().nav().plan(&request).expect("a plan")
}

fn planned(r: PlanResult<'_>) -> Route<'_> {
    match r {
        PlanResult::Planned(route) => route,
        other => panic!("{}", describe_result(&other)),
    }
}

fn arrival<'s>(route: &'s Route<'_>) -> &'s dyn Inventory {
    match route.steps.last() {
        Some(Step::Arrive { pack, .. }) => &**pack,
        _ => panic!("a route ends arriving"),
    }
}

fn withdrawn(route: &Route<'_>, item: i32) -> i64 {
    let mut n = 0;
    for s in &route.steps {
        if let Step::BankStop { pack, leaving, .. } = s {
            n += 0.max(leaving.count(item) - pack.count(item));
        }
    }
    n
}

fn assert_withdrawn_then_paid(route: &Route<'_>, item: i32, fare: i64) {
    let mut stop = None;
    let mut paid = None;
    for (i, s) in route.steps.iter().enumerate() {
        if stop.is_none()
            && let Step::BankStop { pack, leaving, .. } = s
            && leaving.count(item) > pack.count(item)
        {
            stop = Some(i);
        }
        if paid.is_none()
            && let Step::Hop { fare: f, pack, .. } = s
            && f.get(&item).copied().unwrap_or(0) > 0
        {
            paid = Some(i);
            assert!(pack.count(item) >= f[&item], "the hop's own pack pays: {}", describe(route));
        }
    }
    assert!(
        matches!((stop, paid), (Some(s), Some(p)) if p > s),
        "a stop withdraws the fare, then a hop pays it: {}",
        describe(route)
    );
    assert_eq!(fare, withdrawn(route, item), "the stop draws the fare, no more: {}", describe(route));
    assert_eq!(Some(&fare), route.debits.get(&item), "{}", describe(route));
}

/// A loadout naming no diamond plans the market door off one banked: withdraw 1, cross, arrive with 0.
#[test]
fn an_empty_loadout_withdraws_the_diamond_and_arrives_with_none() {
    let a = with_diamonds(STORE, 0, 1, false);
    let route = planned(plan(&a, JAKUT, LoadoutSpec::empty()));
    assert_withdrawn_then_paid(&route, item_id::DIAMOND, 1);
    assert_eq!(0, arrival(&route).count(item_id::DIAMOND), "the fare is spent, not carried: {}", describe(&route));
}

/// A coin fare goes through the same code: an empty loadout withdraws the ship's 30 and arrives with 0.
#[test]
fn a_coin_fare_is_the_same_shape() {
    let a = account(PORT_SARIM, &[], &[(item_id::COINS, 30)]);
    let route = planned(plan(&a, KARAMJA, LoadoutSpec::empty()));
    assert_withdrawn_then_paid(&route, item_id::COINS, 30);
    assert_eq!(0, arrival(&route).count(item_id::COINS), "{}", describe(&route));
}

/// No diamond carried or banked is an honest no route into the market.
#[test]
fn no_fare_anywhere_is_no_route() {
    let a = with_diamonds(STORE, 0, 0, false);
    assert!(matches!(plan(&a, JAKUT, LoadoutSpec::empty()), PlanResult::NoRoute { .. }));
    let b = with_diamonds(STORE, 0, 0, true);
    assert!(matches!(plan(&b, JAKUT, staff()), PlanResult::NoRoute { .. }));
}

/// Two entries need two banked diamonds: one plans the first leg only, two plan the round trip.
#[test]
fn the_round_trip_needs_a_second_diamond() {
    for banked in [1, 2] {
        let a = with_diamonds(STORE, 0, banked, true);
        let into = planned(plan(&a, JAKUT, staff()));
        assert_withdrawn_then_paid(&into, item_id::DIAMOND, 1);
        assert_eq!(0, arrival(&into).count(item_id::DIAMOND));

        let b = with_diamonds(JAKUT, 0, banked - 1, true);
        let out = planned(plan(&b, AL_KHARID_BANK, staff()));
        assert!(out.debits.is_empty(), "the ladder out costs nothing: {}", describe(&out));
        assert_eq!(0, withdrawn(&out, item_id::DIAMOND), "{}", describe(&out));

        let c = with_diamonds(AL_KHARID_BANK, 0, banked - 1, true);
        let again = plan(&c, JAKUT, staff());
        if banked == 1 {
            assert!(matches!(again, PlanResult::NoRoute { .. }), "the only diamond was spent going in");
        } else {
            let second = planned(again);
            assert_withdrawn_then_paid(&second, item_id::DIAMOND, 1);
            assert_eq!(0, arrival(&second).count(item_id::DIAMOND));
        }
    }
}
