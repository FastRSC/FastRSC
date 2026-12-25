//! `NotCarryingGateTest`: a crossing refused while the pack carries an item: a stop on the way banks the item.

use std::collections::HashMap;

use fastrsc_account_data::container::{BankSlot, InventorySlot, MutableInventory, NoteForm, bank};
use fastrsc_account_data::eligibility::account_facts::Snapshot;
use fastrsc_account_data::quest::Quests;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect};
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Requirement};
use fastrsc_nav::nav_policy::{DangerAvoidance, NavPolicy};
use fastrsc_nav::route::{PlanRequest, PlanResult, Route, Step};

use crate::plan_accounts::stats;
use crate::real_defs;
use crate::route_steps::{describe, describe_result};

const FALADOR_EAST_BANK: Point = Point::of(285, 570);
const RUM: i32 = item_id::KARAMJA_RUM;
const PORT_SARIM_DOCK: Point = Point::of(264, 660);
const ENTRANA: Point = Point::of(404, 532);
const SWORD: i32 = item_id::ADAMANTITE_2_HANDED_SWORD;

fn planned(r: PlanResult<'_>) -> Route<'_> {
    match r {
        PlanResult::Planned(route) => route,
        other => panic!("{}", describe_result(&other)),
    }
}

#[test]
fn a_stop_banks_the_rum_the_teleport_refuses_and_casts_it() {
    let mut inv = MutableInventory::new();
    inv.set_slot(0, InventorySlot::unnoted(0, RUM, 1, false));
    for i in 1..4 {
        inv.set_slot(i, InventorySlot::unnoted(i, item_id::LOGS, 1, false));
    }
    let bank = bank::of(&[
        BankSlot::new(0, item_id::LAW_RUNE, 100),
        BankSlot::new(1, item_id::AIR_RUNE, 100),
        BankSlot::new(2, item_id::FIRE_RUNE, 100),
    ]);
    let account =
        Snapshot::new(real_defs::server_data(), inv.snapshot(), bank, stats(70), Quests::empty(), FALADOR_EAST_BANK);
    let logs = LoadoutSpec::of_requirements(vec![Requirement::Item(Item::new(item_id::LOGS, 0, 3, 3, false))]);
    let spells = NavPolicy::new(DangerAvoidance::ON, true, false, HashMap::new(), false);
    let request = PlanRequest {
        account: &account,
        from: FALADOR_EAST_BANK,
        dest: Dest::Area(Area::Rect(Rect::of(109, 525, 109, 525))),
        loadout: logs,
        policy: spells,
    };
    let route = planned(real_defs::pathfinder().nav().plan(&request).expect("a plan"));
    let mut cast = None;
    let mut stop = None;
    for s in &route.steps {
        if let Step::BankStop { leaving, .. } = s
            && cast.is_none()
        {
            stop = Some(leaving);
        }
        if let Step::Hop { transport, pack, .. } = s
            && transport == "VARROCK_TELEPORT"
        {
            cast = Some(pack);
        }
    }
    let cast = cast.unwrap_or_else(|| panic!("the teleport: {}", describe(&route)));
    let stop = stop.unwrap_or_else(|| panic!("a stop before it: {}", describe(&route)));
    assert_eq!(0, stop.count(RUM), "the rum banked: {}", describe(&route));
    assert_eq!(1, cast.count(item_id::LAW_RUNE), "{}", describe(&route));
    match route.steps.last() {
        Some(Step::Arrive { pack, .. }) => assert_eq!(3, pack.count(item_id::LOGS)),
        _ => panic!("a route ends arriving"),
    }
}

#[test]
fn the_notes_of_a_weapon_the_monks_refuse_are_banked_before_the_boat() {
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    assert!(coleslaw.rides_as_notes(SWORD), "the premise: the sword comes out of a bank as notes");
    let mut inv = MutableInventory::with_worn_off_pack(coleslaw.world().rules().equipment_tab);
    inv.set_slot(0, InventorySlot::new(0, SWORD, 3, false, true));
    inv.set_slot(1, InventorySlot::unnoted(1, item_id::SHARK, 1, false));
    let account = Snapshot::new(coleslaw, inv.snapshot(), bank::of(&[]), stats(70), Quests::empty(), PORT_SARIM_DOCK);
    let calm = NavPolicy::new(DangerAvoidance::OFF, false, false, HashMap::new(), false);
    let request = PlanRequest {
        account: &account,
        from: PORT_SARIM_DOCK,
        dest: Dest::from(ENTRANA),
        loadout: LoadoutSpec::any(),
        policy: calm,
    };
    let route = planned(real_defs::pathfinder_of(real_defs::COLESLAW).nav().plan(&request).expect("a plan"));
    let stop = route
        .steps
        .iter()
        .rev()
        .find_map(|s| match s {
            Step::BankStop { leaving, .. } => Some(leaving),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a stop banks the notes: {}", describe(&route)));
    assert_eq!(0, stop.count_form(NoteForm::BOTH, SWORD), "{}", describe(&route));
    assert_eq!(1, stop.count(item_id::SHARK), "the shark rides along: {}", describe(&route));
}
