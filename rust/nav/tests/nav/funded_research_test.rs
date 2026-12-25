//! `FundedResearchTest`.

use std::collections::HashMap;
use std::sync::Arc;

use fastrsc_account_data::container::{Bank, BankSlot, Inventory, InventorySlot, MutableInventory, bank, inventory};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::eligibility::{AccountFacts, AccountView, Held};
use fastrsc_account_data::quest::Quests;
use fastrsc_account_data::stats::{MutableStats, Skill};
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Dest, Point};
use fastrsc_nav::eligibility::route_context::RouteContext;
use fastrsc_nav::loadout_spec::LoadoutSpec;
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};
use fastrsc_nav::transports::spec::transport_def::TransportDef;
use fastrsc_nav::transports::webs::Webs;

use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const WEST_OF_PORT_SARIM: Point = Point::of(329, 623);
const KARAMJA_GATE: Point = Point::of(428, 682);

fn avoid_danger() -> NavPolicy {
    NavPolicy::new(DangerAvoidance::ON, false, false, HashMap::new(), false)
}

fn ignore_danger() -> NavPolicy {
    NavPolicy::new(DangerAvoidance::OFF, false, false, HashMap::new(), false)
}

fn level_three(pack: Arc<dyn Inventory>, bank: Arc<dyn Bank>, at: Point) -> Snapshot<'static> {
    let mut stats = MutableStats::new();
    for sk in Skill::VALUES {
        stats.set_skill(sk as i32, 1, 1, 0);
    }
    stats.set_skill(Skill::HITS as i32, 10, 10, 0);
    Snapshot::new(real_defs::server_data(), pack, bank, stats.snapshot(), Quests::empty(), at)
}

fn coins_and_knife() -> Arc<dyn Bank> {
    bank::of(&[BankSlot::new(0, item_id::COINS, 100), BankSlot::new(1, item_id::KNIFE, 1)])
}

fn planned<'r>(account: &'r dyn AccountFacts, from: Point, loadout: LoadoutSpec, policy: &NavPolicy) -> Route<'r> {
    let request = PlanRequest { account, from, dest: Dest::from(KARAMJA_GATE), loadout, policy: policy.clone() };
    match real_defs::pathfinder().nav().plan(&request).expect("a plan") {
        PlanResult::Planned(route) => route,
        other => panic!("no route: {}", describe_result(&other)),
    }
}

fn arrival<'r, 's>(r: &'s Route<'r>) -> &'s dyn Inventory {
    match r.steps.last() {
        Some(Step::Arrive { pack, .. }) => &**pack,
        _ => panic!("a route ends arriving: {}", describe(r)),
    }
}

fn hops(r: &Route<'_>) -> Vec<String> {
    r.steps
        .iter()
        .filter_map(|s| match s {
            Step::Hop { transport, .. } => Some(transport.clone()),
            _ => None,
        })
        .collect()
}

fn is_web_cut(hop: &str) -> bool {
    let constant = hop.split(['#', '@']).next().unwrap_or(hop);
    Webs::VALUES.iter().any(|w| w.name() == constant)
}

fn cuts_webs(r: &Route<'_>) -> bool {
    hops(r).iter().any(|h| is_web_cut(h))
}

fn sheds_knife_after_webs(r: &Route<'_>) -> bool {
    let mut last_web = None;
    for (i, s) in r.steps.iter().enumerate() {
        if let Step::Hop { transport, .. } = s
            && is_web_cut(transport)
        {
            last_web = Some(i);
        }
    }
    let start = last_web.map_or(0, |i| i + 1);
    r.steps[start..].iter().any(|s| matches!(s, Step::BankStop { leaving, .. } if leaving.count(item_id::KNIFE) == 0))
}

fn every_hop_is_open_with_its_pack(route: &Route<'_>, account: &dyn AccountFacts) {
    let pf = real_defs::pathfinder();
    let policy = avoid_danger();
    for s in &route.steps {
        let Step::Hop { transport, pack, .. } = s else {
            continue;
        };
        let t = pf.transports().iter().find(|x| x.name() == transport).expect("a registry transport");
        let view = AccountView::new(account, Some(Held::Borrowed(&**pack)), None, None, None);
        let ctx = RouteContext::new(&view, &policy, real_defs::server_data());
        assert!(t.prereq().test(&ctx), "{transport} is closed to the pack the route walks it with: {:?}", pack.slots());
    }
}

/// The lightest banked chain under danger avoidance is the one the loadout refuses.
#[test]
fn the_danger_weighted_chain_carries_the_knife_to_arrival() {
    let account = level_three(inventory::empty(), coins_and_knife(), WEST_OF_PORT_SARIM);
    let tolerant = planned(&account, WEST_OF_PORT_SARIM, LoadoutSpec::any(), &avoid_danger());
    assert!(
        cuts_webs(&tolerant),
        "the premise: avoiding the jungle, the banked chain cuts wilderness webs: {:?}",
        hops(&tolerant)
    );
    assert!(arrival(&tolerant).count(item_id::KNIFE) > 0, "and the knife the webs wanted is still aboard on arrival");
}

/// A strict arrival plans, and a knife it cuts webs with is shed before arrival.
#[test]
fn a_strict_arrival_sheds_the_knife_or_never_draws_it() {
    let account = level_three(inventory::empty(), coins_and_knife(), WEST_OF_PORT_SARIM);
    for policy in [avoid_danger(), ignore_danger()] {
        let strict = planned(&account, WEST_OF_PORT_SARIM, LoadoutSpec::empty(), &policy);
        assert_eq!(0, arrival(&strict).used_slots(), "arrives holding nothing: {}", describe(&strict));
        every_hop_is_open_with_its_pack(&strict, &account);
        assert!(
            !cuts_webs(&strict) || sheds_knife_after_webs(&strict),
            "a knife drawn for the webs is banked past them: {}",
            describe(&strict)
        );
    }
}

/// The knife-and-lever trip replans to itself once its first stop is done.
#[test]
fn the_lever_trip_is_closed_under_its_own_first_stop() {
    let account = level_three(inventory::empty(), coins_and_knife(), WEST_OF_PORT_SARIM);
    let first = planned(&account, WEST_OF_PORT_SARIM, LoadoutSpec::empty(), &avoid_danger());
    if !cuts_webs(&first) {
        return;
    }
    let (bank_at, leaving) = first
        .steps
        .iter()
        .find_map(|s| match s {
            Step::BankStop { bank, leaving, .. } => Some((*bank, leaving)),
            _ => None,
        })
        .expect("a bank stop");
    let mut drawn = MutableInventory::new();
    for (slot, s) in leaving.slots().iter().enumerate() {
        let slot = slot as i32;
        drawn.set_slot(slot, InventorySlot::unnoted(slot, s.item, s.amount, false));
    }
    let mut left = Vec::new();
    for b in coins_and_knife().slots() {
        let rest = b.amount as i64 - leaving.count(b.item);
        if rest > 0 {
            left.push(BankSlot::new(left.len() as i32, b.item, rest as i32));
        }
    }
    let at_booth = level_three(drawn.snapshot(), bank::of(&left), bank_at);
    let again = planned(&at_booth, bank_at, LoadoutSpec::empty(), &avoid_danger());
    assert_eq!(hops(&first), hops(&again), "the replan at the booth: {}", describe(&again));
    assert_eq!(0, arrival(&again).used_slots(), "arrives holding nothing: {}", describe(&again));
}

/// A carried credential the chain's gates read is never banked at the withdraw stop.
#[test]
fn a_carried_credential_the_chain_reads_is_not_shed_at_the_stop() {
    let edgeville_bank = Point::of(219, 449);
    let account = level_three(
        crate::plan_accounts::pack(&[(item_id::KNIFE, 1)]),
        bank::of(&[BankSlot::new(0, item_id::COINS, 100)]),
        edgeville_bank,
    );
    let strict = planned(&account, edgeville_bank, LoadoutSpec::empty(), &avoid_danger());
    every_hop_is_open_with_its_pack(&strict, &account);
    assert_eq!(0, arrival(&strict).used_slots(), "arrives holding nothing: {}", describe(&strict));
}
