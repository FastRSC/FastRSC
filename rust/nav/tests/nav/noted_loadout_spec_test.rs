//! `NotedLoadoutSpecTest`: an item's bank notes as a band of their own, and stops that turn one form into the other.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use fastrsc_account_data::container::{
    Bank, BankSlot, Inventory, InventorySlot, MutableBank, MutableInventory, NoteForm,
};
use fastrsc_account_data::eligibility::Held;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Pack, Pool, Requirement, Settle};
use fastrsc_nav::route;

use crate::real_defs;

const IRON: i32 = item_id::IRON_ORE;
const COAL: i32 = item_id::COAL;
const SHARK: i32 = item_id::SHARK;

fn defs() -> &'static ServerData {
    real_defs::server_data()
}

/// Rows are `[id, amount, noted]`, noted 1 for a stack of bank notes.
fn pack(slots: &[[i32; 3]]) -> Pack<'static> {
    let mut m = MutableInventory::new();
    for (i, r) in slots.iter().enumerate() {
        m.set_slot(i as i32, InventorySlot::new(i as i32, r[0], r[1], false, r[2] == 1));
    }
    let arc: Arc<dyn Inventory> = m.snapshot();
    Held::Shared(arc)
}

fn bank(slots: &[[i32; 3]]) -> Arc<dyn Bank> {
    let mut m = MutableBank::new();
    for (i, r) in slots.iter().enumerate() {
        m.set_slot(i as i32, BankSlot::new(i as i32, r[0], r[1]));
    }
    m.snapshot()
}

fn plain(id: i32, amount: i32) -> [i32; 3] {
    [id, amount, 0]
}

fn notes(id: i32, amount: i32) -> [i32; 3] {
    [id, amount, 1]
}

fn plain_band(min: i64, target: i64, max: i64) -> Requirement {
    Requirement::Item(Item::new(IRON, min, target, max, false))
}

fn noted_band(min: i64, target: i64) -> Requirement {
    Requirement::Item(Item::noted(IRON, min, target, i64::MAX, false, true))
}

fn settle(spec: &LoadoutSpec, p: Pack<'static>, b: &Arc<dyn Bank>) -> Settle<'static> {
    spec.settle_at(p, &**b, defs())
}

fn map(rows: &[(i32, i64)]) -> BTreeMap<i32, i64> {
    rows.iter().copied().collect()
}

#[test]
fn under_anything_only_the_notes_a_band_draws_come_back_out() {
    let spec = LoadoutSpec::new(vec![plain_band(1, 1, 1)], false, true, 0, false);
    let s = settle(&spec, pack(&[notes(IRON, 50)]), &bank(&[]));
    assert!(s.satisfiable, "{}", s.manifest);
    assert_eq!(1, s.projected.count_form(NoteForm::UNNOTED, IRON), "{}", s.manifest);
    assert_eq!(49, s.projected.count_form(NoteForm::NOTED, IRON), "the rest stay aboard as notes");
    let strict = settle(&LoadoutSpec::of(vec![plain_band(1, 1, 1)]), pack(&[notes(IRON, 50)]), &bank(&[]));
    assert_eq!(0, strict.projected.count_form(NoteForm::NOTED, IRON), "notes no band names bank");
}

#[test]
fn a_noted_band_leaves_a_plain_bands_min_in_the_bank() {
    let spec = LoadoutSpec::of(vec![
        Requirement::Item(Item::noted(COAL, 0, 200, i64::MAX, false, true)),
        Requirement::Item(Item::new(COAL, 2, 2, 2, false)),
    ]);
    let s = settle(&spec, pack(&[]), &bank(&[plain(COAL, 100)]));
    assert!(s.satisfiable, "{}", s.manifest);
    assert_eq!(2, s.projected.count_form(NoteForm::UNNOTED, COAL));
    assert_eq!(98, s.projected.count_form(NoteForm::NOTED, COAL));
}

#[test]
fn a_plain_and_a_noted_band_draw_on_one_bank_stock() {
    let spec = LoadoutSpec::of(vec![
        Requirement::Item(Item::new(COAL, 0, 2, 3, false)),
        Requirement::Item(Item::noted(COAL, 0, 200, i64::MAX, false, true)),
    ]);
    let s = settle(&spec, pack(&[]), &bank(&[plain(COAL, 2)]));
    assert_eq!(2, s.projected.count_form(NoteForm::BOTH, COAL), "two coal banked, two drawn: {}", s.manifest);
}

#[test]
fn a_plain_band_never_counts_a_note_and_a_noted_band_never_counts_the_item() {
    let work = LoadoutSpec::of(vec![plain_band(1, 14, 14)]);
    assert!(!work.satisfied_by(&*pack(&[notes(IRON, 300)])));
    assert!(work.satisfied_by(&*pack(&[plain(IRON, 1)])));
    assert!(!work.mins_met_by(&*pack(&[notes(IRON, 300)])));
    let cargo = LoadoutSpec::of(vec![noted_band(300, 300)]);
    assert!(cargo.satisfied_by(&*pack(&[notes(IRON, 300)])));
    assert!(!cargo.satisfied_by(&*pack(&[plain(IRON, 1)])));
}

#[test]
fn notes_aboard_ride_a_catch_all() {
    assert!(LoadoutSpec::any().satisfied_by(&*pack(&[notes(IRON, 300)])));
}

#[test]
fn a_donor_withdraws_its_whole_cargo_as_one_noted_stack() {
    let s = settle(&LoadoutSpec::of(vec![noted_band(300, 300)]), pack(&[]), &bank(&[plain(IRON, 500)]));
    assert!(s.satisfiable);
    assert_eq!(map(&[(IRON, 300)]), s.manifest.notes);
    assert!(s.manifest.withdraw.is_empty(), "{}", s.manifest);
    assert_eq!(1, s.projected.used_slots());
    assert_eq!(300, s.projected.count_form(NoteForm::NOTED, IRON));
    assert_eq!(0, s.projected.count_form(NoteForm::UNNOTED, IRON));
}

#[test]
fn a_noted_cargo_fits_a_pack_with_one_slot_free() {
    let full = vec![plain(SHARK, 1); 29];
    let cargo = LoadoutSpec::of(vec![noted_band(300, 300), Requirement::Item(Item::new(SHARK, 0, 29, 29, false))]);
    let s = settle(&cargo, pack(&full), &bank(&[plain(IRON, 500)]));
    assert!(s.satisfiable, "29 sharks and 300 ore in 30 slots");
    assert_eq!(30, s.projected.used_slots());
}

#[test]
fn the_item_itself_aboard_a_noted_band_is_banked_and_comes_back_out_as_notes() {
    let s = settle(
        &LoadoutSpec::of(vec![noted_band(300, 300)]),
        pack(&[plain(IRON, 1), plain(IRON, 1), plain(IRON, 1)]),
        &bank(&[plain(IRON, 297)]),
    );
    assert!(s.satisfiable, "the three aboard make up the 300");
    assert_eq!(map(&[(IRON, 0)]), s.manifest.deposit);
    assert_eq!(map(&[(IRON, 300)]), s.manifest.notes);
    assert_eq!(1, s.projected.used_slots());
}

#[test]
fn a_receiver_banks_its_delivered_notes_and_draws_a_load_in_the_same_stop() {
    let work = LoadoutSpec::of(vec![plain_band(1, 14, 14)]);
    let s = settle(&work, pack(&[notes(IRON, 300)]), &bank(&[]));
    assert!(s.satisfiable, "{}", s.manifest);
    assert_eq!(map(&[(IRON, 14)]), s.manifest.withdraw);
    assert_eq!(map(&[(IRON, 0)]), s.manifest.notes);
    assert_eq!(14, s.projected.count_form(NoteForm::UNNOTED, IRON));
    assert_eq!(0, s.projected.count_form(NoteForm::NOTED, IRON));
    assert_eq!(14, s.projected.used_slots());
    assert!(work.satisfied_by(&*s.projected));
}

#[test]
fn a_station_holding_only_notes_is_out_of_work_and_one_stop_loads_both_inputs() {
    let copper = item_id::COPPER_ORE;
    let tin = item_id::TIN_ORE;
    let bar = item_id::BRONZE_BAR;
    let station = LoadoutSpec::of(vec![
        Requirement::Item(Item::new(copper, 1, 14, 14, false)),
        Requirement::Item(Item::new(tin, 1, 14, 14, false)),
        Requirement::Pool(Pool::new(vec![bar], 0, 0, 2)),
    ]);
    let delivered = pack(&[notes(copper, 300), notes(tin, 300), plain(bar, 1), plain(bar, 1)]);
    assert_eq!(300, delivered.count_form(NoteForm::BOTH, copper));
    assert_eq!(0, delivered.count(copper));
    assert!(!station.mins_met_by(&*delivered));
    assert!(!station.satisfied_by(&*delivered));
    let s = settle(&station, delivered, &bank(&[]));
    assert!(s.satisfiable, "{}", s.manifest);
    assert_eq!(map(&[(copper, 14), (tin, 14)]), s.manifest.withdraw);
    assert_eq!(map(&[(copper, 0), (tin, 0)]), s.manifest.notes);
    assert_eq!(map(&[(bar, 0)]), s.manifest.deposit, "the product banks too");
    assert!(station.satisfied_by(&*s.projected));
    assert_eq!(28, s.projected.used_slots());
}

#[test]
fn a_pool_banks_its_delivered_notes_and_draws_its_load_in_the_same_stop() {
    let food = LoadoutSpec::of(vec![Requirement::Pool(Pool::new(
        vec![SHARK, item_id::CAKE, item_id::PARTIAL_CAKE, item_id::SLICE_OF_CAKE],
        2,
        10,
        10,
    ))]);
    let delivered = pack(&[notes(SHARK, 300)]);
    assert!(!food.mins_met_by(&*delivered));
    let s = settle(&food, delivered, &bank(&[]));
    assert!(s.satisfiable, "{}", s.manifest);
    assert_eq!(map(&[(SHARK, 10)]), s.manifest.withdraw);
    assert_eq!(map(&[(SHARK, 0)]), s.manifest.notes);
    assert_eq!(10, s.projected.count_form(NoteForm::UNNOTED, SHARK));
    assert!(food.satisfied_by(&*s.projected));
    let cakes = settle(&food, pack(&[notes(item_id::CAKE, 5)]), &bank(&[plain(SHARK, 3)]));
    assert!(cakes.satisfiable, "{}", cakes.manifest);
    assert_eq!(map(&[(SHARK, 3), (item_id::CAKE, 5)]), cakes.manifest.withdraw);
    assert_eq!(map(&[(item_id::CAKE, 0)]), cakes.manifest.notes);
}

#[test]
fn a_pool_keeps_the_item_itself_beside_a_noted_band_of_it() {
    let spec = LoadoutSpec::of(vec![
        Requirement::Item(Item::noted(SHARK, 0, 0, i64::MAX, false, true)),
        Requirement::Pool(Pool::new(vec![SHARK, item_id::CAKE], 0, 5, 5)),
    ]);
    let held = pack(&[plain(SHARK, 1), plain(SHARK, 1), plain(SHARK, 1)]);
    assert!(spec.satisfied_by(&*held));
    let s = settle(&spec, held, &bank(&[]));
    assert!(s.manifest.is_empty(), "{}", s.manifest);
    assert_eq!(3, s.projected.count_form(NoteForm::UNNOTED, SHARK));
}

#[test]
fn an_overfull_pack_yields_held_copies_never_a_noted_band() {
    let spec = LoadoutSpec::of(vec![Requirement::Item(Item::new(SHARK, 0, 30, 30, false)), noted_band(100, 300)]);
    let s = settle(&spec, pack(&vec![plain(SHARK, 1); 30]), &bank(&[plain(SHARK, 5), plain(IRON, 300)]));
    assert!(s.satisfiable, "{}", s.manifest);
    assert_eq!(map(&[(SHARK, 29)]), s.manifest.deposit);
    assert_eq!(map(&[(IRON, 300)]), s.manifest.notes);
    assert_eq!(30, s.projected.used_slots());
}

#[test]
fn notes_no_band_names_are_surplus_and_bank() {
    let coal_only = LoadoutSpec::of(vec![Requirement::Item(Item::new(COAL, 1, 5, 5, false))]);
    let held = pack(&[notes(IRON, 300), plain(COAL, 1)]);
    assert!(!coal_only.satisfied_by(&*held), "an unclaimed slot is a stop");
    let s = settle(&coal_only, held, &bank(&[plain(COAL, 10)]));
    assert_eq!(map(&[(IRON, 0)]), s.manifest.notes);
    assert_eq!(0, s.projected.count_form(NoteForm::BOTH, IRON));
}

#[test]
fn a_stop_without_notes_names_none() {
    let s = settle(&LoadoutSpec::of(vec![plain_band(1, 14, 14)]), pack(&[]), &bank(&[plain(IRON, 20)]));
    assert!(s.manifest.notes.is_empty());
    assert_eq!(map(&[(IRON, 14)]), s.manifest.withdraw);
    assert!(!s.manifest.to_string().contains("notes"), "the stop reads as it always did");
}

#[test]
fn a_noted_band_is_its_own_band() {
    let plain_item = Requirement::Item(Item::new(IRON, 1, 14, i64::MAX, false));
    assert_ne!(noted_band(1, 14), plain_item);
    assert_ne!(LoadoutSpec::of(vec![noted_band(1, 14)]).fingerprint(), LoadoutSpec::of(vec![plain_item]).fingerprint());
    assert_eq!(2, LoadoutSpec::of(vec![noted_band(1, 14), plain_band(1, 14, 14)]).requirements().len());
}

#[test]
fn a_pack_states_its_notes_as_noted_bands() {
    let described = LoadoutSpec::of_pack(&*pack(&[notes(IRON, 300), plain(IRON, 2)]));
    assert!(described.satisfied_by(&*pack(&[notes(IRON, 300), plain(IRON, 2)])));
    assert_eq!(2, described.requirements().len());
}

#[test]
fn the_bank_stop_manifest_splits_the_forms() {
    let arriving = pack(&[notes(IRON, 300)]);
    let leaving = settle(&LoadoutSpec::of(vec![plain_band(1, 14, 14)]), arriving.clone(), &bank(&[])).projected;
    let m = route::bank_stop_manifest(&arriving, &leaving);
    assert_eq!(map(&[(IRON, 14)]), m.withdraw);
    assert_eq!(map(&[(IRON, 0)]), m.notes);
    assert!(m.deposit.is_empty());
    assert!(m.equip == BTreeSet::new());
}

#[test]
fn a_min_held_as_notes_stays_the_min() {
    let load = LoadoutSpec::of(vec![Requirement::Item(Item::new(IRON, 14, 14, 28, false))]);
    let reachable = load.reachable(&*pack(&[notes(IRON, 300)]), &*bank(&[]), defs());
    let Requirement::Item(it) = &reachable.requirements()[0] else { panic!() };
    assert_eq!(14, it.min, "{reachable}");
}
