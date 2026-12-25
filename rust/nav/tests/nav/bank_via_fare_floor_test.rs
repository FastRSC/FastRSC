//! `BankViaFareFloorTest`.

use fastrsc_account_data::container::{BankSlot, InventorySlot, MutableInventory, bank};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::route::{PlanRequest, PlanResult, Step};

use crate::plan_accounts::{quests_done, stats};
use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const PORT_SARIM: Point = Point::of(268, 650);
const KARAMJA: (i32, i32, i32, i32) = (330, 713, 330, 713);
const KARAMJA_DOCK: Point = Point::of(325, 713);
const PORT_SARIM_DOCK: (i32, i32, i32, i32) = (268, 648, 268, 648);

fn account(at: Point, carried: i32, banked: i32) -> Snapshot<'static> {
    let env = real_defs::server_data();
    let mut inv = MutableInventory::new();
    inv.set_slot(0, InventorySlot::unnoted(0, item_id::COINS, carried, false));
    let slots = if banked > 0 { vec![BankSlot::new(0, item_id::COINS, banked)] } else { Vec::new() };
    Snapshot::new(env, inv.snapshot(), bank::of(&slots), stats(70), quests_done(), at)
}

fn coins(min: i64, target: i64, max: i64) -> LoadoutSpec {
    LoadoutSpec::new(
        vec![Requirement::Item(Item::new(item_id::COINS, min, target, max, false))],
        false,
        false,
        0,
        false,
    )
}

fn plan<'r>(a: &'r Snapshot<'r>, from: Point, to: (i32, i32, i32, i32), loadout: LoadoutSpec) -> PlanResult<'r> {
    let request = PlanRequest {
        account: a,
        from,
        dest: Dest::Area(Area::Rect(Rect::of(to.0, to.1, to.2, to.3))),
        loadout,
        policy: NavPolicy::default_policy().clone(),
    };
    real_defs::pathfinder().nav().plan(&request).expect("a plan")
}

fn arrived_coins(steps: &[Step<'_>]) -> i64 {
    match steps.last() {
        Some(Step::Arrive { pack, .. }) => pack.count(item_id::COINS),
        _ => panic!("a route ends arriving"),
    }
}

/// A route never arrives below a floor its fares spent into, whatever shape it takes.
#[test]
fn every_shape_arrives_within_the_floor() {
    for carried in [100, 110, 129, 130, 200] {
        for banked in [0, 5000] {
            let a = account(PORT_SARIM, carried, banked);
            match plan(&a, PORT_SARIM, KARAMJA, coins(100, 100, 1000)) {
                PlanResult::Planned(route) => {
                    let arrived = arrived_coins(&route.steps);
                    assert!(
                        (100..=1000).contains(&arrived),
                        "{carried} carried, {banked} banked: arrives with {arrived} \u{2014} {}",
                        describe(&route)
                    );
                }
                r => {
                    assert!(banked == 0 && carried < 130, "{carried} carried, {banked} banked: {}", describe_result(&r))
                }
            }
        }
    }
}

/// A fare paid before the stop never leaves the stop's targets short.
#[test]
fn a_fare_before_the_stop_counts_against_its_targets() {
    for carried in [361, 389, 390, 400] {
        let a = account(KARAMJA_DOCK, carried, 0);
        match plan(&a, KARAMJA_DOCK, PORT_SARIM_DOCK, coins(360, 360, 360)) {
            PlanResult::Planned(route) => {
                let arrived = arrived_coins(&route.steps);
                assert!(arrived == 360, "{carried} carried: arrives with {arrived} \u{2014} {}", describe(&route));
            }
            r => assert!(carried < 390, "{carried} carried: {}", describe_result(&r)),
        }
    }
}

/// A stop never plans a withdrawal the bank cannot cover once the fares before it are paid.
#[test]
fn a_fare_before_a_withdraw_stop_is_drawn_from_what_the_bank_holds() {
    for (carried, banked) in [(50, 50), (50, 79), (50, 80), (50, 500)] {
        let a = account(KARAMJA_DOCK, carried, banked);
        match plan(&a, KARAMJA_DOCK, PORT_SARIM_DOCK, coins(100, 100, 1000)) {
            PlanResult::Planned(route) => {
                let owned = (carried + banked) as i64;
                for step in &route.steps {
                    if let Step::BankStop { pack, leaving, .. } = step {
                        let drawn = leaving.count(item_id::COINS) - pack.count(item_id::COINS);
                        let spent_before = carried as i64 - pack.count(item_id::COINS);
                        assert!(
                            drawn <= banked as i64,
                            "{carried}/{banked}: draws {drawn} of {banked} banked \u{2014} {}",
                            describe(&route)
                        );
                        assert!(spent_before >= 0, "{}", describe(&route));
                    }
                }
                let arrived = arrived_coins(&route.steps);
                let spent = route.debits.get(&item_id::COINS).copied().unwrap_or(0);
                assert!(
                    arrived >= 100 && arrived <= owned - spent,
                    "{carried}/{banked}: arrives {arrived} \u{2014} {}",
                    describe(&route)
                );
            }
            r => assert!(carried + banked < 130, "{carried}/{banked}: {}", describe_result(&r)),
        }
    }
}
