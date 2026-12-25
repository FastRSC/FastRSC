//! `ChargeTest`: what a pack holds of a charge: four rubs an amulet, less the rubs the cache counts on the one in use.

use std::collections::HashMap;
use std::panic;
use std::sync::Arc;

use fastrsc_account_data::cache::CacheValues;
use fastrsc_account_data::container::{Inventory, InventorySlot, MutableInventory};
use fastrsc_game_data::data::item_id;
use fastrsc_nav::charge::Charge;
use fastrsc_nav::transport::Consumed;

const DS: Charge = Charge::DRAGONSTONE_AMULET;
const AMULET: i32 = item_id::CHARGED_DRAGONSTONE_AMULET;

#[test]
fn a_charge_is_named_by_a_negative_id_that_no_item_has() {
    assert_eq!(-1, DS.id());
    assert_eq!(Some(DS), Charge::of(-1));
    assert_eq!(None, Charge::of(AMULET));
    assert_eq!(None, Charge::of(0));
    assert_eq!(None, Charge::of(-1 - Charge::VALUES.len() as i32));
    assert_eq!("charged_ds_amulet", DS.uses_key());
    assert_eq!(4, DS.per_item());
    assert_eq!(item_id::CHARGED_DRAGONSTONE_AMULET, DS.item());
}

#[test]
fn four_an_amulet_less_the_rubs_on_the_one_in_use() {
    assert_eq!(0, DS.held(&*pack(0, false), &rubs(None)), "none without the amulet");
    assert_eq!(0, DS.held(&*pack(0, false), &rubs(Some(2))), "none without the amulet, whatever the cache says");
    assert_eq!(4, DS.held(&*pack(1, false), &rubs(None)), "an untracked key is a fresh amulet");
    assert_eq!(4, DS.held(&*pack(1, false), &rubs(Some(0))));
    assert_eq!(1, DS.held(&*pack(1, false), &rubs(Some(3))));
    assert_eq!(1, DS.held(&*pack(1, true), &rubs(Some(3))), "worn counts");
    assert_eq!(5, DS.held(&*pack(2, false), &rubs(Some(3))), "(4 - 3) + 4 for the other");
    assert_eq!(10, DS.held(&*pack(3, false), &rubs(Some(2))));
}

#[test]
fn a_cache_value_out_of_range_is_held_to_the_amulet() {
    assert_eq!(4, DS.held(&*pack(1, false), &rubs(Some(-5))));
    assert_eq!(0, DS.held(&*pack(1, false), &rubs(Some(9))));
}

#[test]
fn held_reads_an_item_id_as_its_count_and_a_charge_as_what_the_pack_holds() {
    let p = pack(2, false);
    assert_eq!(2, Charge::held_of(AMULET, &*p, &rubs(Some(3))), "an item: its count");
    assert_eq!(5, Charge::held_of(DS.id(), &*p, &rubs(Some(3))), "a charge: what the pack's amulets hold");
    let thrown = panic::catch_unwind(panic::AssertUnwindSafe(|| Charge::held_of(-99, &*p, &rubs(Some(0)))));
    assert!(thrown.is_err(), "no charge has id -99");
}

#[test]
fn a_consumed_names_its_charge_or_its_item() {
    let rub = Consumed::of_charge(DS, 1);
    assert_eq!(-1, rub.id);
    assert_eq!(Some(DS), rub.charge());
    assert_eq!(None, rub.item());
    let coins = Consumed::new(item_id::COINS, 10);
    assert_eq!(Some(item_id::COINS), coins.item());
    assert_eq!(None, coins.charge());
    assert_eq!("Charged dragonstone amulet charge", Charge::name_of(-1));
}

fn rubs(n: Option<i32>) -> CacheValues {
    match n {
        None => CacheValues::empty().clone(),
        Some(n) => CacheValues::new(HashMap::new(), HashMap::from([(DS.uses_key().to_string(), n)])),
    }
}

fn pack(amulets: i32, worn_first: bool) -> Arc<dyn Inventory> {
    let mut slots: Vec<InventorySlot> = Vec::new();
    for i in 0..amulets {
        slots.push(InventorySlot::unnoted(slots.len() as i32, AMULET, 1, worn_first && i == 0));
    }
    slots.push(InventorySlot::unnoted(slots.len() as i32, item_id::LOGS, 1, false));
    let mut inv = MutableInventory::new();
    inv.set_all(&slots);
    inv.snapshot()
}
