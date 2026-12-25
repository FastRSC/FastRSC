//! `RouteKeeperNodesTest`: the keeper pops a crossed hop, and plans again after a relocation or a stall.
//!
//! Java asks each tick with a fresh `account.at(pos)`; here the views are made before the keeper, as the routes it
//! keeps may borrow from them.

use fastrsc_account_data::container::{MutableInventory, bank};
use fastrsc_account_data::eligibility::{AccountFacts, AccountView, Snapshot};
use fastrsc_account_data::quest::{MutableQuests, QuestId};
use fastrsc_account_data::stats::MutableStats;
use fastrsc_game_data::geometry::Point;
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::NavPolicy;
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};
use fastrsc_nav::walk::route_keeper::RouteKeeper;

use crate::real_defs;
use crate::route_steps::describe_result;

const EAST: Point = Point::of(96, 649);
const ENTRY: Point = Point::of(92, 649);

// Where the border guard puts a player who has finished Prince Ali Rescue: two tiles, through the fence.
// https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/npcs/alkharid/BorderGuard.java#L27
const LANDING: Point = Point::of(90, 649);
const WEST: Point = Point::of(85, 668);

// Built once: a trip key compares the inventory by identity, so a new snapshot is a new trip.
fn account() -> Snapshot<'static> {
    let mut quests = MutableQuests::new();
    quests.set_stage(QuestId::PRINCE_ALI_RESCUE.id(), -1);
    Snapshot::new(
        real_defs::server_data(),
        MutableInventory::new().snapshot(),
        bank::empty(),
        MutableStats::new().snapshot(),
        quests.snapshot(),
        EAST,
    )
}

fn request<'r>(view: &'r AccountView<'r>, pos: Point) -> PlanRequest<'r> {
    PlanRequest {
        account: view,
        from: pos,
        dest: WEST.into(),
        loadout: LoadoutSpec::any(),
        policy: NavPolicy::default_policy().clone(),
    }
}

fn route<'r>(keeper: &mut RouteKeeper<'_, '_, 'r>, view: &'r AccountView<'r>, pos: Point) -> Route<'r> {
    match keeper.plan(&request(view, pos)).expect("a plan") {
        PlanResult::Planned(r) => r,
        other => panic!("plans from {pos}: {}", describe_result(&other)),
    }
}

fn place<'a, 'r>(route: &'a Route<'r>) -> &'a Step<'r> {
    route.steps.iter().find(|s| !matches!(s, Step::Cross { .. })).expect("a route ends in its arrival")
}

fn arrives_or_banks(s: &Step<'_>) -> bool {
    matches!(s, Step::Arrive { .. } | Step::BankStop { .. })
}

#[test]
fn a_crossed_hop_is_popped() {
    let account = account();
    let (east, entry, landing) = (account.at(EAST.x, EAST.y), account.at(ENTRY.x, ENTRY.y), account.at(90, 649));
    let mut keeper = RouteKeeper::new(real_defs::pathfinder().nav());
    let first = route(&mut keeper, &east, EAST);
    let Step::Hop { entry: gate_entry, landing: gate_landing, .. } = place(&first) else {
        panic!("the premise: from {EAST} the trip takes a transport first");
    };
    assert_eq!(ENTRY, *gate_entry, "and it is the gate, entered from the east");
    assert_eq!(LANDING, *gate_landing, "landing where the guard puts us");

    route(&mut keeper, &entry, ENTRY);
    let plans = keeper.plans();

    let crossed = route(&mut keeper, &landing, LANDING);
    assert_eq!(plans, keeper.plans(), "a finished node needs no new plan");
    assert!(arrives_or_banks(place(&crossed)), "the gate is behind us");
    for s in &crossed.steps {
        assert!(
            !matches!(s, Step::Hop { entry, .. } if *entry == ENTRY),
            "the route no longer names the crossing we just made"
        );
    }
}

#[test]
fn a_relocation_that_finishes_nothing_plans_again() {
    let account = account();
    let (east, entry, elsewhere_at) = (account.at(EAST.x, EAST.y), account.at(ENTRY.x, ENTRY.y), account.at(90, 648));
    let mut keeper = RouteKeeper::new(real_defs::pathfinder().nav());
    route(&mut keeper, &east, EAST);
    route(&mut keeper, &entry, ENTRY);
    let plans = keeper.plans();
    let elsewhere = route(&mut keeper, &elsewhere_at, Point::of(90, 648));
    assert_eq!(plans + 1, keeper.plans(), "the walk to the gate grew by more than a tick's walk");
    assert!(arrives_or_banks(place(&elsewhere)), "and the fresh plan walks on from the west side");
}

#[test]
fn a_stalled_walk_plans_again() {
    let account = account();
    let east = account.at(EAST.x, EAST.y);
    let mut keeper = RouteKeeper::new(real_defs::pathfinder().nav());
    route(&mut keeper, &east, EAST);
    let plans = keeper.plans();
    for _ in 0..60 {
        route(&mut keeper, &east, EAST);
    }
    assert_eq!(plans + 1, keeper.plans(), "one fresh plan after the stall, not one a tick and not none");
}

#[test]
fn a_walk_that_progresses_is_kept() {
    let account = account();
    let views: Vec<AccountView<'_>> = (92..=99).map(|x| account.at(x, 649)).collect();
    let mut keeper = RouteKeeper::new(real_defs::pathfinder().nav());
    route(&mut keeper, &views[7], Point::of(99, 649));
    let plans = keeper.plans();
    for x in (92..=98).rev() {
        route(&mut keeper, &views[(x - 92) as usize], Point::of(x, 649));
    }
    assert_eq!(plans, keeper.plans(), "no re-plan while the walk closes on the gate");
}
