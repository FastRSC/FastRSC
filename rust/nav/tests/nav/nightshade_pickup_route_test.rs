//! `NightshadePickupRouteTest`: a walk into the Ogre Enclave takes its nightshade off a Skavid cave's spawn on the
//! way, when none is owned.

use fastrsc_account_data::container::{BankSlot, InventorySlot, MutableInventory, bank};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::{MutableQuests, QuestId};
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};
use fastrsc_nav::transport::{Transport, downcast};
use fastrsc_nav::transport_ref::{Arm, TransportRef};
use fastrsc_nav::transports::nightshade_pickup_transport::{self, NightshadePickupTransport};
use fastrsc_nav::transports::special_crossings::SpecialCrossings;

use crate::plan_accounts::stats;
use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const BY_THE_GUARD: Point = Point::of(661, 789);
const GUARD: &str = "WATCHTOWER_ENCLAVE_NIGHTSHADE_AFTER_QUEST";

fn north() -> String {
    SpecialCrossings::NIGHTSHADE_PICKUP_NORTH_CAVE.key()
}

fn south() -> String {
    SpecialCrossings::NIGHTSHADE_PICKUP_SOUTH_CAVE.key()
}

fn camp() -> LoadoutSpec {
    LoadoutSpec::new(
        vec![
            Requirement::Item(Item::new(item_id::SKAVID_MAP, 0, 0, 1, false)),
            Requirement::Item(Item::new(item_id::LIT_BLACK_CANDLE, 0, 0, 1, false)),
            Requirement::Item(Item::new(item_id::SHARK, 0, 10, 20, false)),
        ],
        false,
        false,
        0,
        false,
    )
}

fn cave_kit() -> Vec<BankSlot> {
    vec![BankSlot::new(0, item_id::SKAVID_MAP, 1), BankSlot::new(1, item_id::LIT_BLACK_CANDLE, 1)]
}

fn account(at: Point, slots: &[InventorySlot], banked: &[BankSlot]) -> Snapshot<'static> {
    let mut inv = MutableInventory::new();
    for s in slots {
        inv.set_slot(s.slot, *s);
    }
    let mut quests = MutableQuests::new();
    quests.set_stage(QuestId::WATCHTOWER.id(), -1);
    Snapshot::new(
        real_defs::server_data_of(real_defs::COLESLAW),
        inv.snapshot(),
        bank::of(banked),
        stats(70),
        quests.snapshot(),
        at,
    )
}

fn planned<'r>(a: &'r Snapshot<'r>, from: Point, policy: &NavPolicy) -> Route<'r> {
    let request = PlanRequest {
        account: a,
        from,
        dest: Dest::Area(Area::Rect(Rect::of(645, 3615, 645, 3615))),
        loadout: camp(),
        policy: policy.clone(),
    };
    match real_defs::pathfinder_of(real_defs::COLESLAW).nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("no route: {}", describe_result(&other)),
    }
}

fn hops(route: &Route<'_>) -> Vec<String> {
    route
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Hop { transport, .. } => Some(transport.clone()),
            _ => None,
        })
        .collect()
}

fn pickups() -> Vec<&'static NightshadePickupTransport> {
    real_defs::pathfinder_of(real_defs::COLESLAW)
        .transports()
        .iter()
        .filter_map(|t| downcast::<NightshadePickupTransport>(&**t))
        .collect()
}

#[test]
fn with_no_nightshade_owned_a_stop_draws_the_cave_kit_and_the_spawn_is_the_way_in() {
    let a = account(BY_THE_GUARD, &[], &cave_kit());
    let route = planned(&a, BY_THE_GUARD, NavPolicy::default_policy());
    let hops = hops(&route);
    assert!(hops.contains(&north()) || hops.contains(&south()), "{}", describe(&route));
    assert!(hops.iter().all(|h| h != GUARD), "{}", describe(&route));
    let leaving = route
        .steps
        .iter()
        .find_map(|s| match s {
            Step::BankStop { leaving, .. } => Some(leaving),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a stop draws the map and the light: {}", describe(&route)));
    assert_eq!(1, leaving.count(item_id::SKAVID_MAP), "{}", describe(&route));
    assert_eq!(1, leaving.count(item_id::LIT_BLACK_CANDLE), "{}", describe(&route));
}

#[test]
fn a_banked_nightshade_is_drawn_for_the_guard_instead() {
    let mut bank = cave_kit();
    bank.push(BankSlot::new(bank.len() as i32, item_id::NIGHTSHADE, 3));
    let a = account(BY_THE_GUARD, &[], &bank);
    let route = planned(&a, BY_THE_GUARD, NavPolicy::default_policy());
    assert!(hops(&route).iter().any(|h| h == GUARD), "{}", describe(&route));
    assert!(hops(&route).iter().all(|h| *h != north() && *h != south()), "{}", describe(&route));
}

#[test]
fn each_spawn_is_priced_as_its_wait_and_the_way_on_to_the_guard() {
    for t in pickups() {
        let a = account(t.spawn(), &[InventorySlot::unnoted(0, item_id::NIGHTSHADE, 1, false)], &[]);
        let onward = planned(&a, t.spawn(), NavPolicy::default_policy());
        assert!(hops(&onward).iter().any(|h| h == GUARD), "{}", describe(&onward));
        let wait = nightshade_pickup_transport::RESPAWN_COST / 2;
        assert!(
            (t.cost() - wait - onward.total_cost_deci).abs() <= 50,
            "{} costs {}, its wait {wait} and the way on {}",
            t.name(),
            t.cost(),
            onward.total_cost_deci
        );
    }
}

#[test]
fn a_queue_at_the_nearer_spawn_sends_the_route_to_the_other() {
    let bot = account(BY_THE_GUARD, &[], &cave_kit());
    let alone = hops(&planned(&bot, BY_THE_GUARD, NavPolicy::default_policy()));
    let nearer = if alone.contains(&north()) { north() } else { south() };
    let other = if nearer == north() { south() } else { north() };
    let base = pickups().into_iter().find(|t| t.name() == nearer).expect("the nearer pickup").cost();
    let queued = NavPolicy::default_policy()
        .cost(&Arm { key: nearer.clone() } as &dyn TransportRef, base + 3 * nightshade_pickup_transport::RESPAWN_COST);
    assert!(hops(&planned(&bot, BY_THE_GUARD, &queued)).contains(&other));
}

#[test]
fn a_world_whose_guard_is_occupied_after_the_quest_has_no_pickup() {
    assert!(real_defs::pathfinder().transports().iter().all(|t| downcast::<NightshadePickupTransport>(&**t).is_none()));
}
