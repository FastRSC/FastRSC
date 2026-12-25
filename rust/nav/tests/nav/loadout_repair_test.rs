//! `LoadoutRepairTest`.

use std::collections::HashMap;
use std::sync::Arc;

use fastrsc_account_data::container::{
    Bank, BankSlot, Inventory, InventorySlot, MutableInventory, NoteForm, bank, inventory,
};
use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::Quests;
use fastrsc_account_data::stats::{MutableStats, Skill};
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Dest, Point};
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Manifest, Requirement};
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step, bank_stop_manifest};
use fastrsc_nav::transports::spec::transport_def::TransportDef;
use fastrsc_nav::transports::teleport_spell_routes::TeleportSpellRoutes;
use fastrsc_nav::transports::webs::Webs;

use crate::plan_accounts::stats;
use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const MUDSKIPPER_POINT: Point = Point::of(280, 700);
const VARROCK: Point = Point::of(120, 504);
const WEB_FROM: Point = Point::of(602, 547);
const MAGE_ARENA: Point = Point::of(454, 3378);

fn spells(on: bool) -> NavPolicy {
    NavPolicy::new(DangerAvoidance::OFF, on, false, HashMap::new(), false)
}

fn item(id: i32, min: i64, target: i64, max: i64) -> Requirement {
    Requirement::Item(Item::new(id, min, target, max, false))
}

fn noted(id: i32, min: i64, target: i64, max: i64) -> Requirement {
    Requirement::Item(Item::noted(id, min, target, max, false, true))
}

fn spec(reqs: Vec<Requirement>, anything: bool) -> LoadoutSpec {
    LoadoutSpec::new(reqs, false, anything, 0, false)
}

/// The mage at Mudskipper Point carrying the Varrock teleport's runes, and the loadout that keeps them.
fn mage() -> (Snapshot<'static>, LoadoutSpec) {
    let env = real_defs::server_data();
    let pf = real_defs::pathfinder();
    let teleport = pf
        .transports()
        .iter()
        .find(|t| t.name() == TeleportSpellRoutes::VARROCK_TELEPORT.name())
        .expect("the teleport");
    let mut s = MutableStats::new();
    for sk in Skill::VALUES {
        s.set_skill(sk as i32, 1, 1, 0);
    }
    s.set_skill(Skill::MAGIC as i32, 99, 99, 0);
    let stats = s.snapshot();
    let bare =
        Snapshot::new(env, inventory::empty(), bank::empty(), Arc::clone(&stats), Quests::empty(), MUDSKIPPER_POINT);
    let mut pack = MutableInventory::new();
    let mut bands = Vec::new();
    for (slot, c) in teleport.consumes(&bare).iter().enumerate() {
        let slot = slot as i32;
        pack.set_slot(slot, InventorySlot::new(slot, c.id, c.count as i32, false, false));
        bands.push(item(c.id, c.count, c.count, c.count));
    }
    let mage = Snapshot::new(env, pack.snapshot(), bank::empty(), stats, Quests::empty(), MUDSKIPPER_POINT);
    (mage, LoadoutSpec::of_requirements(bands))
}

fn planned(r: PlanResult<'_>) -> Route<'_> {
    match r {
        PlanResult::Planned(route) => route,
        other => panic!("{}", describe_result(&other)),
    }
}

fn plan_to<'r>(account: &'r Snapshot<'r>, to: Point, loadout: LoadoutSpec, policy: NavPolicy) -> PlanResult<'r> {
    let request = PlanRequest { account, from: account.pos(), dest: Dest::from(to), loadout, policy };
    real_defs::pathfinder().nav().plan(&request).expect("a plan")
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

/// Each bank stop of `route` with its manifest and the pack it leaves with.
fn stops<'s, 'r>(route: &'s Route<'r>) -> Vec<(Manifest, &'s dyn Inventory, &'s dyn Inventory)> {
    route
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::BankStop { pack, leaving, .. } => Some((bank_stop_manifest(pack, leaving), &**pack, &**leaving)),
            _ => None,
        })
        .collect()
}

fn at_the_webs(pack: Arc<dyn Inventory>, bank: Arc<dyn Bank>) -> Snapshot<'static> {
    Snapshot::new(real_defs::server_data(), pack, bank, stats(99), Quests::empty(), WEB_FROM)
}

fn noted_knives(n: i32) -> Arc<dyn Inventory> {
    let mut pack = MutableInventory::new();
    pack.set_slot(0, InventorySlot::new(0, item_id::KNIFE, n, false, true));
    pack.snapshot()
}

fn coins_and(rest: &[(i32, i32)]) -> Arc<dyn Bank> {
    let mut slots = vec![BankSlot::new(0, item_id::COINS, 1000)];
    for &(id, n) in rest {
        slots.push(BankSlot::new(slots.len() as i32, id, n));
    }
    bank::of(&slots)
}

/// The stop that draws the knife on a route that cuts the webs: its manifest and the pack it leaves with.
fn knife_stop(route: &Route<'_>) -> (Manifest, i64, i64) {
    let (m, _, leaving) = stops(route)
        .into_iter()
        .find(|(m, _, _)| m.withdraw.contains_key(&item_id::KNIFE))
        .unwrap_or_else(|| panic!("no stop draws the knife: {}", describe(route)));
    (m, leaving.count(item_id::KNIFE), leaving.count_form(NoteForm::NOTED, item_id::KNIFE))
}

/// With any loadout the teleport is the chosen chain: the breach is real.
#[test]
fn the_teleport_is_the_direct_chain() {
    let (mage, _) = mage();
    let r = planned(plan_to(&mage, VARROCK, LoadoutSpec::any(), spells(true)));
    assert_eq!(vec![TeleportSpellRoutes::VARROCK_TELEPORT.name().to_string()], hops(&r));
}

/// A fare that breaches the band with nothing banked takes the walk-around.
#[test]
fn a_breaching_fare_is_repaired_by_closing_the_hop() {
    let (mage, keep_the_runes) = mage();
    let walk = planned(plan_to(&mage, VARROCK, LoadoutSpec::any(), spells(false)));
    let repaired = planned(plan_to(&mage, VARROCK, keep_the_runes, spells(true)));
    assert!(hops(&repaired).is_empty(), "the repaired chain must not cast");
    assert!(repaired.debits.is_empty(), "the repaired chain consumes nothing: {:?}", repaired.debits);
    assert_eq!(walk.total_cost_deci, repaired.total_cost_deci, "the repair is the walk the closed teleport was hiding");
}

/// A fare the loadout never names is still drawn, because the hop consumes it.
#[test]
fn an_unnamed_fare_is_drawn_because_the_hop_consumes_it() {
    let west = Point::of(81, 658);
    let east = Point::of(101, 645);
    let banked = bank::of(&[BankSlot::new(0, item_id::COINS, 1000), BankSlot::new(1, item_id::LOBSTER, 5)]);
    let broke = Snapshot::new(real_defs::server_data(), inventory::empty(), banked, stats(1), Quests::empty(), west);
    // Names the lobster alone, so coins are surplus on arrival: the fare may still be carried to the gate and spent
    // there.
    let strict = spec(vec![item(item_id::LOBSTER, 1, 1, 1)], false);
    let route = planned(plan_to(&broke, east, strict, spells(false)));
    assert!(
        hops(&route).iter().any(|h| h.to_lowercase().contains("toll")),
        "crosses the toll rather than walking the long way round it: {:?}",
        hops(&route)
    );
    assert!(
        route.debits.contains_key(&item_id::COINS),
        "the fare is drawn from the bank and spent on the way: {:?}",
        route.debits
    );
}

/// A banked axe is withdrawn to cut the webs a melee weapon opens.
#[test]
fn a_banked_axe_is_granted_for_a_web_cut() {
    let account = at_the_webs(inventory::empty(), coins_and(&[(item_id::IRON_AXE, 1)]));
    let route = planned(plan_to(&account, MAGE_ARENA, LoadoutSpec::any(), spells(false)));
    assert!(hops(&route).iter().any(|h| is_web_cut(h)), "the route cuts through the webs: {:?}", hops(&route));
    assert!(
        stops(&route).iter().any(|(m, _, _)| m.withdraw.contains_key(&item_id::IRON_AXE)),
        "and fetches the axe from the bank to do it: {}",
        describe(&route)
    );
}

/// A knife held only as notes is banked and drawn back out to cut the webs.
#[test]
fn a_noted_knife_is_converted_for_a_web_cut() {
    let account = at_the_webs(noted_knives(1), coins_and(&[]));
    let route = planned(plan_to(&account, MAGE_ARENA, LoadoutSpec::any(), spells(false)));
    assert!(hops(&route).iter().any(|h| is_web_cut(h)), "the route cuts through the webs: {:?}", hops(&route));
    let (m, knives, _) = knife_stop(&route);
    assert_eq!(Some(&0), m.notes.get(&item_id::KNIFE), "it banks the notes: {m:?}");
    assert_eq!(1, knives, "and leaves with the knife itself: {m:?}");
}

/// Noted cargo stays aboard; only the notes the bank cannot cover are converted.
#[test]
fn noted_cargo_stays_aboard_unless_the_bank_falls_short() {
    let cargo = || spec(vec![noted(item_id::KNIFE, 0, 50, 50)], true);
    let a = at_the_webs(noted_knives(50), coins_and(&[(item_id::KNIFE, 3)]));
    let route = planned(plan_to(&a, MAGE_ARENA, cargo(), spells(false)));
    assert!(hops(&route).iter().any(|h| is_web_cut(h)), "cuts the webs: {:?}", hops(&route));
    let (m, knives, notes) = knife_stop(&route);
    assert!(!m.notes.contains_key(&item_id::KNIFE), "no note banked: {m:?}");
    assert_eq!(50, notes, "{m:?}");
    assert_eq!(1, knives, "{m:?}");

    let b = at_the_webs(noted_knives(50), coins_and(&[]));
    let route = planned(plan_to(&b, MAGE_ARENA, cargo(), spells(false)));
    assert!(hops(&route).iter().any(|h| is_web_cut(h)), "cuts the webs: {:?}", hops(&route));
    let (m, knives, notes) = knife_stop(&route);
    assert_eq!(Some(&49), m.notes.get(&item_id::KNIFE), "{m:?}");
    assert_eq!(49, notes, "{m:?}");
    assert_eq!(1, knives, "{m:?}");
}

/// A merged stop keeps the grant's notes conversion, or plans nothing.
#[test]
fn a_merged_stop_keeps_the_notes_conversion() {
    let shark = spec(vec![item(item_id::SHARK, 1, 1, 1)], true);
    let a = at_the_webs(noted_knives(50), coins_and(&[(item_id::SHARK, 5)]));
    let PlanResult::Planned(route) = plan_to(&a, MAGE_ARENA, shark, spells(false)) else {
        return;
    };
    let (m, knives, notes) = knife_stop(&route);
    assert_eq!(Some(&49), m.notes.get(&item_id::KNIFE), "{m:?}");
    assert_eq!(1, knives, "{m:?}");
    assert_eq!(49, notes, "{m:?}");
}

/// The arrival keeps every note its band needs, whatever a stop converts on the way.
#[test]
fn the_arrival_keeps_the_notes_its_band_needs() {
    let a = at_the_webs(noted_knives(50), coins_and(&[]));
    assert_arrives_with_fifty_notes(plan_to(
        &a,
        MAGE_ARENA,
        spec(vec![noted(item_id::KNIFE, 50, 50, 50)], true),
        spells(false),
    ));
    let b = at_the_webs(noted_knives(50), coins_and(&[(item_id::SHARK, 5)]));
    let fifty_and_a_shark = spec(vec![noted(item_id::KNIFE, 50, 50, 50), item(item_id::SHARK, 1, 1, 1)], true);
    assert_arrives_with_fifty_notes(plan_to(&b, MAGE_ARENA, fifty_and_a_shark, spells(false)));
}

fn assert_arrives_with_fifty_notes(r: PlanResult<'_>) {
    if let PlanResult::Planned(route) = r {
        let Some(Step::Arrive { pack, .. }) = route.steps.last() else {
            panic!("{}", describe(&route));
        };
        let manifests: Vec<Manifest> = stops(&route).into_iter().map(|s| s.0).collect();
        assert_eq!(
            50,
            pack.count_form(NoteForm::NOTED, item_id::KNIFE),
            "arrives with the cargo: {:?} stops {manifests:?}",
            pack.slots()
        );
    }
}

/// The withdraw stop sheds the unnamed bar.
#[test]
fn the_withdraw_stop_sheds_the_unnamed_bar() {
    let account =
        at_the_webs(crate::plan_accounts::pack(&[(item_id::BRONZE_BAR, 1)]), coins_and(&[(item_id::IRON_AXE, 1)]));
    let route = planned(plan_to(&account, MAGE_ARENA, spec(Vec::new(), false), spells(false)));
    let (m, pack, leaving) = stops(&route)
        .into_iter()
        .find(|(m, _, _)| m.withdraw.contains_key(&item_id::IRON_AXE))
        .unwrap_or_else(|| panic!("no withdraw stop: {}", describe(&route)));
    assert!(pack.empty_slots() > 1, "the premise: room to spare: {m:?}");
    assert!(m.deposit.contains_key(&item_id::BRONZE_BAR), "the bar is shed: {m:?}");
    assert_eq!(0, leaving.count(item_id::BRONZE_BAR), "{m:?}");
}
