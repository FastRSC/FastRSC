//! `RoutePacksTest`, but `eitherGloveGateIsCrossedCarryingBoth`, which walks `Pathfinder.findPath`: it waits for that
//! port.

use std::collections::{BTreeSet, HashMap};

use fastrsc_account_data::container::{InventorySlot, MutableBank, MutableInventory, bank};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::Quests;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Dest, Point};
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step, bank_stop_manifest};
use fastrsc_nav::transports::npc_routes::NpcRoutes;
use fastrsc_nav::transports::spec::transport_def::TransportDef;

use crate::plan_accounts::{bank as bank_of, stats};
use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const LUMBRIDGE: Point = Point::of(122, 647);

fn on_foot() -> NavPolicy {
    NavPolicy::new(DangerAvoidance::OFF, false, false, HashMap::new(), false)
}

fn planned(r: PlanResult<'_>) -> Route<'_> {
    match r {
        PlanResult::Planned(route) => route,
        other => panic!("{}", describe_result(&other)),
    }
}

/// Each step holds the pack the route projects onto it.
#[test]
fn each_step_holds_its_projected_pack() {
    let env = real_defs::server_data();
    let pf = real_defs::pathfinder();
    // The paid ship out of Port Sarim: its landing is the goal.
    let ship = pf
        .transports()
        .iter()
        .find(|t| t.cost_override_key() == NpcRoutes::SHIP_PORT_SARIM_TO_KARAMJA.name())
        .expect("the ship");
    let karamja = ship.destination_from(ship.entries()[0]);
    let mut pack = MutableInventory::new();
    pack.set_slot(0, InventorySlot::unnoted(0, item_id::LOBSTER, 1, false));
    let fighter = Snapshot::new(
        env,
        pack.snapshot(),
        bank_of(&[(item_id::COINS, 200), (item_id::DRAGON_SWORD, 1)]),
        stats(99),
        Quests::empty(),
        LUMBRIDGE,
    );
    let kit = LoadoutSpec::new(
        vec![Requirement::Item(Item::new(item_id::DRAGON_SWORD, 1, 1, 1, true))],
        false,
        true,
        0,
        false,
    );
    let request =
        PlanRequest { account: &fighter, from: LUMBRIDGE, dest: Dest::from(karamja), loadout: kit, policy: on_foot() };
    let route = planned(pf.nav().plan(&request).expect("a plan"));
    let steps = &route.steps;
    let stop = steps.iter().position(|s| matches!(s, Step::BankStop { .. }));
    let sail = steps.iter().rposition(|s| matches!(s, Step::Hop { transport, .. } if transport == ship.name()));
    let (Some(stop), Some(sail)) = (stop, sail) else {
        panic!("banks, then sails: {}", describe(&route));
    };
    assert!(sail > stop, "banks, then sails: {}", describe(&route));
    let Step::Hop { fare, pack: sail_pack, .. } = &steps[sail] else { unreachable!() };
    let fare = fare.get(&item_id::COINS).copied().unwrap_or(0);
    assert!(fare > 0, "the ship charges a fare: {}", describe(&route));

    for (i, s) in steps.iter().enumerate() {
        let p = s.pack();
        assert_eq!(1, p.count(item_id::LOBSTER), "the lobster rides step {i}");
        if i <= stop {
            assert_eq!(0, p.count(item_id::DRAGON_SWORD), "no sword before the stop fetches it, step {i}");
            assert_eq!(0, p.count(item_id::COINS), "no coins before the stop fetches them, step {i}");
        } else if i <= sail {
            assert!(
                p.is_equipped(item_id::DRAGON_SWORD),
                "the sword is worn from the stop on, step {i}: {:?}",
                p.slots()
            );
            assert!(p.count(item_id::COINS) >= fare, "the fare is aboard until the ship takes it, step {i}");
        } else {
            assert!(p.is_equipped(item_id::DRAGON_SWORD), "still worn, step {i}");
            assert_eq!(
                sail_pack.count(item_id::COINS) - fare,
                p.count(item_id::COINS),
                "the ship took its fare, step {i}"
            );
        }
    }
    let Step::BankStop { pack, leaving, .. } = &steps[stop] else { unreachable!() };
    let manifest = bank_stop_manifest(pack, leaving);
    assert_eq!(
        1,
        manifest.withdraw.get(&item_id::DRAGON_SWORD).copied().unwrap_or(0),
        "the stop fetches the sword: {manifest:?}"
    );
    assert!(
        manifest.withdraw.get(&item_id::COINS).copied().unwrap_or(0) >= fare,
        "the stop fetches the fare: {manifest:?}"
    );
    assert!(manifest.equip.contains(&item_id::DRAGON_SWORD), "and puts the sword on: {manifest:?}");
    assert!(manifest.deposit.is_empty(), "the kit tolerates the lobster, so nothing is deposited: {manifest:?}");
}

/// A hop's pack wears the crossing's gate, and keeps it on.
#[test]
fn hop_pack_wears_its_gate() {
    let env = real_defs::server_data();
    let entry = Point::of(659, 3302);
    let mut pack = MutableInventory::new();
    pack.set_slot(0, InventorySlot::unnoted(0, item_id::GLARIALS_AMULET, 1, false));
    let diver = Snapshot::new(env, pack.snapshot(), MutableBank::new().snapshot(), stats(99), Quests::empty(), entry);
    let request = PlanRequest {
        account: &diver,
        from: entry,
        dest: Dest::from(Point::of(659, 3303)),
        loadout: LoadoutSpec::any(),
        policy: on_foot(),
    };
    let route = planned(real_defs::pathfinder().nav().plan(&request).expect("a plan"));
    let Step::Hop { wears, pack, .. } = &route.steps[0] else {
        panic!("the doors first: {}", describe(&route));
    };
    assert!(wears.contains(&item_id::GLARIALS_AMULET), "the doors want the amulet on: {}", describe(&route));
    assert!(pack.is_equipped(item_id::GLARIALS_AMULET), "so the hop's pack wears it: {:?}", pack.slots());
    let last = route.steps.last().unwrap().pack();
    assert!(last.is_equipped(item_id::GLARIALS_AMULET), "and it stays on at arrival: {:?}", last.slots());
}

/// A gate either of two gloves meets asks for one, the one already worn.
#[test]
fn either_glove_gate_names_one_glove() {
    let env = real_defs::server_data();
    for ice_on in [false, true] {
        let mut pack = MutableInventory::new();
        pack.set_slot(0, InventorySlot::unnoted(0, item_id::LEATHER_GLOVES, 1, false));
        pack.set_slot(1, InventorySlot::unnoted(1, item_id::ICE_GLOVES, 1, ice_on));
        let at = Point::of(363, 3325);
        let account = Snapshot::new(env, pack.snapshot(), bank::empty(), stats(99), Quests::empty(), at);
        let request = PlanRequest {
            account: &account,
            from: at,
            dest: Dest::from(Point::of(363, 3326)),
            loadout: LoadoutSpec::any(),
            policy: on_foot(),
        };
        let route = planned(real_defs::pathfinder().nav().plan(&request).expect("a plan"));
        let Step::Hop { wears, .. } = &route.steps[0] else {
            panic!("the gate first: {}", describe(&route));
        };
        let expected = if ice_on { item_id::ICE_GLOVES } else { item_id::LEATHER_GLOVES };
        assert_eq!(&BTreeSet::from([expected]), wears, "ice gloves on: {ice_on}");
    }
}
