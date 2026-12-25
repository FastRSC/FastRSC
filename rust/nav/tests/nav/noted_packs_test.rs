//! `NotedPacksTest`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use fastrsc_account_data::container::{Bank, BankSlot, Inventory, InventorySlot, MutableBank, NoteForm};
use fastrsc_account_data::eligibility::Held;
use fastrsc_game_data::data::item_id;
use fastrsc_nav::eligibility::melee_weapons;
use fastrsc_nav::engine::{fare_float, with_fares};
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Manifest, Requirement};
use fastrsc_nav::packs;

use crate::plan_accounts::pack_of as pack;
use crate::real_defs;

const IRON: i32 = item_id::IRON_ORE;

fn notes(slot: i32, amount: i32) -> InventorySlot {
    InventorySlot::new(slot, IRON, amount, false, true)
}

fn bank(id: i32, amount: i32) -> Arc<dyn Bank> {
    let mut m = MutableBank::new();
    if amount > 0 {
        m.set_slot(0, BankSlot::new(0, id, amount));
    }
    m.snapshot()
}

#[test]
fn a_stop_banks_the_notes_and_draws_the_item() {
    let defs = real_defs::server_data();
    let stop = Manifest {
        withdraw: BTreeMap::from([(IRON, 14)]),
        deposit: BTreeMap::new(),
        equip: BTreeSet::new(),
        notes: BTreeMap::from([(IRON, 0)]),
    };
    let leaving = packs::apply(Held::from(pack(&[notes(0, 300)])), &stop, defs);
    assert_eq!(14, leaving.count(IRON), "{:?}", leaving.slots());
    assert_eq!(14, leaving.count_form(NoteForm::UNNOTED, IRON));
    assert_eq!(0, leaving.count_form(NoteForm::NOTED, IRON));
    assert_eq!(14, leaving.used_slots());
}

#[test]
fn a_grant_lands_as_the_item_beside_the_notes() {
    let defs = real_defs::server_data();
    let both = pack(&[InventorySlot::unnoted(0, IRON, 1, false), notes(1, 300)]);
    let granted = packs::adjust(Held::from(both), &[(IRON, 2)], &[], defs);
    assert_eq!(3, granted.count_form(NoteForm::UNNOTED, IRON), "{:?}", granted.slots());
    assert_eq!(300, granted.count_form(NoteForm::NOTED, IRON));
    assert_eq!(4, granted.used_slots(), "three of the item and one noted stack: {:?}", granted.slots());
}

#[test]
fn notes_spent_stay_one_stack() {
    let defs = real_defs::server_data();
    let spent = packs::consume(Held::from(pack(&[notes(0, 300)])), &[(IRON, 100)], defs);
    assert_eq!(200, spent.count_form(NoteForm::BOTH, IRON));
    assert_eq!(200, spent.count_form(NoteForm::NOTED, IRON));
    assert_eq!(0, spent.count(IRON), "the item itself: none");
    assert_eq!(1, spent.used_slots(), "{:?}", spent.slots());
}

#[test]
fn a_fare_is_its_own_band_beside_a_noted_one() {
    let cargo =
        LoadoutSpec::of_requirements(vec![Requirement::Item(Item::noted(IRON, 300, 300, i64::MAX, false, true))]);
    let folded = with_fares(&cargo, &[(IRON, 5)]);
    assert_eq!(
        &[
            Requirement::Item(Item::noted(IRON, 300, 300, i64::MAX, false, true)),
            Requirement::Item(Item::new(IRON, 5, 5, 5, false)),
        ][..],
        folded.requirements(),
        "a fare is paid in the item, never in notes"
    );
}

#[test]
fn the_fare_float_counts_noted_fare_stock() {
    let defs = real_defs::server_data();
    let rope = item_id::ROPE;
    let noted: Arc<dyn Inventory> = pack(&[InventorySlot::new(0, rope, 3, false, true)]);
    let floated = fare_float(Held::from(pack(&[])), &*noted, &*bank(rope, 0), &[rope], defs);
    assert_eq!(3, floated.count(rope), "three ropes the stop can draw");
}

#[test]
fn a_noted_weapon_is_no_melee_weapon() {
    let defs = real_defs::server_data();
    let sword = item_id::BRONZE_SHORT_SWORD;
    assert!(!melee_weapons::carried(&*pack(&[InventorySlot::new(0, sword, 5, false, true)]), defs));
    assert!(melee_weapons::carried(&*pack(&[InventorySlot::unnoted(0, sword, 1, false)]), defs));
}
