//! `NoteFormTest`. Its `ItemRef` assertions read the same id as the int ones beside them, so each pair is one
//! assertion here.

use std::sync::Arc;

use fastrsc_account_data::container::{
    BankSlot, Holdings, Inventory, InventorySlot, ItemCount, MutableBank, NoteForm, bank, inventory,
};
use fastrsc_game_data::data::item_id;

const SHARK: i32 = item_id::SHARK;
const LOBSTER: i32 = item_id::LOBSTER;
const SWORD: i32 = item_id::BRONZE_SHORT_SWORD;

fn plain(slot: i32, id: i32, amount: i32) -> InventorySlot {
    InventorySlot::unnoted(slot, id, amount, false)
}

fn notes(slot: i32, id: i32, amount: i32) -> InventorySlot {
    InventorySlot::new(slot, id, amount, false, true)
}

fn mixed() -> Arc<dyn Inventory> {
    inventory::of(&[plain(0, SHARK, 1), notes(1, SHARK, 50)])
}

fn notes_only() -> Arc<dyn Inventory> {
    inventory::of(&[notes(0, SHARK, 50)])
}

fn slot_of(s: Option<&InventorySlot>) -> i32 {
    s.expect("a slot").slot
}

#[test]
fn count_is_the_item_itself_and_a_form_names_the_rest() {
    let mixed = mixed();
    let notes_only = notes_only();
    assert_eq!(1, mixed.count(SHARK));
    assert_eq!(1, mixed.count_form(NoteForm::UNNOTED, SHARK));
    assert_eq!(50, mixed.count_form(NoteForm::NOTED, SHARK));
    assert_eq!(51, mixed.count_form(NoteForm::BOTH, SHARK));

    assert_eq!(0, notes_only.count(SHARK));
    assert_eq!(50, notes_only.count_form(NoteForm::BOTH, SHARK));
}

#[test]
fn has_is_the_item_itself_and_a_form_names_the_rest() {
    let mixed = mixed();
    let notes_only = notes_only();
    assert!(mixed.has(SHARK));
    assert!(mixed.has_form(NoteForm::UNNOTED, SHARK));
    assert!(mixed.has_form(NoteForm::NOTED, SHARK));
    assert!(!mixed.has_amount(SHARK, 2), "one shark to eat, not two");

    assert!(!notes_only.has(SHARK), "notes are nothing to eat");
    assert!(!notes_only.has_form(NoteForm::UNNOTED, SHARK));
    assert!(notes_only.has_form(NoteForm::NOTED, SHARK));
    assert!(notes_only.has_form(NoteForm::BOTH, SHARK));
}

#[test]
fn count_any_takes_a_form_too() {
    let pack = inventory::of(&[plain(0, LOBSTER, 1), notes(1, SHARK, 50), plain(2, SHARK, 1)]);
    assert_eq!(2, pack.count_any(&[SHARK, LOBSTER]));
    assert_eq!(50, pack.count_any_form(NoteForm::NOTED, &[SHARK, LOBSTER]));
    assert_eq!(52, pack.count_any_form(NoteForm::BOTH, &[SHARK, LOBSTER]));
}

#[test]
fn first_of_and_index_of_answer_the_form_asked() {
    let mixed = mixed();
    let notes_only = notes_only();
    assert_eq!(0, slot_of(mixed.first_of(&[SHARK])));
    assert_eq!(1, slot_of(mixed.first_of_form(NoteForm::NOTED, &[SHARK])));
    assert_eq!(0, slot_of(mixed.first_of_form(NoteForm::BOTH, &[SHARK])));

    let notes_first = inventory::of(&[notes(0, SHARK, 50), plain(1, SHARK, 1)]);
    assert_eq!(1, slot_of(notes_first.first_of(&[SHARK])), "the shark to eat, past the notes");
    assert_eq!(1, notes_first.index_of(SHARK));
    assert_eq!(0, notes_first.index_of_form(NoteForm::BOTH, SHARK));
    assert_eq!(0, slot_of(notes_first.first_of_form(NoteForm::NOTED, &[SHARK])));
    assert_eq!(0, slot_of(notes_first.first_of_form(NoteForm::BOTH, &[SHARK])));

    assert!(notes_only.first_of(&[SHARK]).is_none());
    assert_eq!(-1, notes_only.index_of(SHARK));
    assert_eq!(0, slot_of(notes_only.first_of_form(NoteForm::NOTED, &[SHARK])));
    assert_eq!(0, slot_of(notes_only.first_of_form(NoteForm::BOTH, &[SHARK])));
    assert!(mixed.first_of_form(NoteForm::NOTED, &[LOBSTER]).is_none());
}

#[test]
fn worn_kit_is_its_own_axis() {
    let pack = inventory::of_worn_off_pack(
        &[InventorySlot::unnoted(0, SWORD, 1, true), notes(1, SWORD, 4), plain(2, SWORD, 1)],
        true,
    );
    assert_eq!(2, pack.count(SWORD), "the worn sword and the loose one");
    assert_eq!(1, pack.unequipped_count(SWORD));
    assert_eq!(5, pack.unequipped_count_form(NoteForm::BOTH, SWORD), "the loose one and the notes: givable");
    assert_eq!(4, pack.unequipped_count_form(NoteForm::NOTED, SWORD));
    assert_eq!(1, pack.pack_count(SWORD), "the worn one is off the pack");
    assert_eq!(5, pack.pack_count_form(NoteForm::BOTH, SWORD));
    assert_eq!(2, slot_of(pack.first_loose(SWORD)));
    assert_eq!(1, slot_of(pack.first_loose_form(NoteForm::NOTED, SWORD)));
    assert_eq!(1, slot_of(pack.first_loose_form(NoteForm::BOTH, SWORD)));
}

#[test]
fn owned_follows_the_packs_rule_and_the_bank_counts_in_full() {
    let mixed = mixed();
    let mut bank = MutableBank::new();
    bank.set_slot(0, BankSlot::new(0, SHARK, 100));
    let banked = bank.snapshot();
    let owned = Holdings::new(&*mixed, &*banked);
    assert_eq!(101, owned.count(SHARK), "the shark itself, aboard and banked");
    assert_eq!(50, owned.count_form(NoteForm::NOTED, SHARK), "the bank holds no notes");
    assert_eq!(151, owned.count_form(NoteForm::BOTH, SHARK), "stock: the notes too");
    assert!(owned.has_amount(SHARK, 101));
    assert!(!owned.has_amount(SHARK, 102));
    assert!(owned.has_form_amount(NoteForm::BOTH, SHARK, 151));
    assert!(!owned.has_form_amount(NoteForm::NOTED, SHARK, 51));

    let notes_only = notes_only();
    let empty_bank = bank::empty();
    let notes_only = Holdings::new(&*notes_only, &*empty_bank);
    assert!(!notes_only.has(SHARK), "notes are nothing to use, anywhere");
    assert!(notes_only.has_form(NoteForm::BOTH, SHARK));
}

#[test]
fn without_notes_every_form_agrees() {
    let pack = inventory::of(&[
        plain(0, SHARK, 1),
        InventorySlot::unnoted(1, SWORD, 1, true),
        plain(2, LOBSTER, 1),
        plain(3, SHARK, 1),
        plain(4, item_id::COINS, 500),
    ]);
    for &id in pack.item_ids() {
        assert_eq!(pack.count_form(NoteForm::BOTH, id), pack.count(id));
        assert_eq!(pack.count_form(NoteForm::UNNOTED, id), pack.count(id));
        assert_eq!(0, pack.count_form(NoteForm::NOTED, id));
        assert_eq!(pack.index_of_form(NoteForm::BOTH, id), pack.index_of(id));
        assert_eq!(pack.first_of_form(NoteForm::BOTH, &[id]), pack.first_of(&[id]));
        assert_eq!(pack.unequipped_count_form(NoteForm::BOTH, id), pack.unequipped_count(id));
        assert_eq!(pack.pack_count_form(NoteForm::BOTH, id), pack.pack_count(id));
        assert!(pack.first_of_form(NoteForm::NOTED, &[id]).is_none());
    }
    assert_eq!(2, pack.count(SHARK));
}
