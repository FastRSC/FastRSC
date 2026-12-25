//! `OneWayRegionEdgesTest`: the one-way ways out of a region are planned, gated as the server gates them.

use std::collections::HashMap;
use std::sync::Arc;

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::container::{MutableInventory, bank};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::{MutableQuests, QuestId};
use fastrsc_account_data::stats::{MutableStats, Skill};
use fastrsc_game_data::geometry::Point;
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};
use fastrsc_nav::transports::all_transports;
use fastrsc_nav::transports::npc_routes::NpcRoutes;
use fastrsc_nav::transports::scenery_crossings::SceneryCrossings;
use fastrsc_nav::transports::spec::transport_def::TransportDef;

use crate::real_defs;
use crate::route_steps::describe_result;

fn policy() -> NavPolicy {
    NavPolicy::new(DangerAvoidance::OFF, false, false, HashMap::new(), false)
}

/// The tutorial boatman rows a bot off the island to Lumbridge.
#[test]
fn the_boatman_leaves_tutorial_island() {
    let boat_room = Point::of(227, 754);
    let account = account(boat_room, 1, MutableQuests::new(), CacheValues::empty().clone());
    let route = planned(&account, boat_room, Point::of(120, 648));
    let hops = hops(&route);
    assert!(
        hops.iter().any(|h| h == NpcRoutes::BOAT_TUTORIAL_ISLAND_TO_LUMBRIDGE.name()),
        "the only way off the island is the boat: {hops:?}"
    );
}

/// Mid-quest, the east winch lowers a roped, permitted bot into the big cave.
#[test]
fn the_east_winch_reaches_the_big_cave() {
    let shaft = Point::of(25, 515);
    let account = digsite_account(shaft, true);
    let route = planned(&account, shaft, Point::of(19, 3337));
    let hops = hops(&route);
    let key = all_transports::placement_key(
        SceneryCrossings::DIG_SITE_WINCH_ROPE_CLIMB_DOWN_EAST_SHAFT_BEFORE_STAGE_6.name(),
        Point::of(26, 515),
    );
    assert!(hops.contains(&key), "the rope down the east shaft is the way in: {hops:?}");
}

/// Without the rope tied to the east bucket the big cave stays shut.
#[test]
fn the_big_cave_wants_the_rope() {
    let shaft = Point::of(25, 515);
    let account = digsite_account(shaft, false);
    let request = PlanRequest {
        account: &account,
        from: shaft,
        dest: Point::of(19, 3337).into(),
        loadout: LoadoutSpec::any(),
        policy: policy(),
    };
    let r = real_defs::pathfinder().nav().plan(&request).expect("a plan");
    assert!(
        matches!(r, PlanResult::NoRoute { .. }),
        "the winch arm is gated on the rope, exactly as the server's is: {}",
        describe_result(&r)
    );
}

fn digsite_account(at: Point, rope_tied: bool) -> Snapshot<'static> {
    let mut quests = MutableQuests::new();
    quests.set_stage(QuestId::DIGSITE.id(), 5);
    // The east winch wants the workman's permission, the rope tied to its bucket, and Agility 10:
    // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/members/digsite/DigsiteWinch.java#L65
    let cache = CacheValues::new(
        HashMap::from([("digsite_winshaft".to_string(), true), ("winch_rope_2".to_string(), rope_tied)]),
        HashMap::new(),
    );
    account(at, 10, quests, cache)
}

fn account(at: Point, agility: i32, mut quests: MutableQuests, cache: CacheValues) -> Snapshot<'static> {
    let mut stats = MutableStats::new();
    for sk in Skill::VALUES {
        stats.set_skill(sk as i32, 1, 1, 0);
    }
    stats.set_skill(Skill::HITS as i32, 10, 10, 0);
    stats.set_skill(Skill::AGILITY as i32, agility, agility, 0);
    Snapshot::with_cache_values(
        real_defs::server_data(),
        MutableInventory::new().snapshot(),
        bank::empty(),
        stats.snapshot(),
        quests.snapshot(),
        at,
        Arc::new(cache),
    )
}

fn planned<'r>(account: &'r Snapshot<'static>, from: Point, to: Point) -> Route<'r> {
    let request = PlanRequest { account, from, dest: to.into(), loadout: LoadoutSpec::any(), policy: policy() };
    match real_defs::pathfinder().nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("no route {from:?} -> {to:?}: {}", describe_result(&other)),
    }
}

fn hops(r: &Route<'_>) -> Vec<String> {
    r.steps
        .iter()
        .filter_map(|s| match s {
            Step::Hop { transport, .. } => Some(transport.to_string()),
            _ => None,
        })
        .collect()
}
