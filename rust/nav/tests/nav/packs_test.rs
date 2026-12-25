//! `PacksTest`: a stop, a fare and a wear read through the pack they change.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use fastrsc_account_data::container::{Inventory, InventorySlot, MutableInventory};
use fastrsc_account_data::eligibility::Held;
use fastrsc_game_data::data::item_id;
use fastrsc_nav::loadout_spec::{Manifest, Pack};
use fastrsc_nav::packs;

use crate::real_defs;

const LOBSTER: i32 = item_id::LOBSTER;
const COINS: i32 = item_id::COINS;
const SWORD: i32 = item_id::DRAGON_SWORD;
const AMULET: i32 = item_id::GLARIALS_AMULET;

fn pack(slots: &[InventorySlot]) -> Pack<'static> {
    let mut m = MutableInventory::new();
    for s in slots {
        m.set_slot(s.slot, *s);
    }
    let arc: Arc<dyn Inventory> = m.snapshot();
    Held::Shared(arc)
}

fn slot(i: i32, item: i32, amount: i32, equipped: bool) -> InventorySlot {
    InventorySlot::unnoted(i, item, amount, equipped)
}

fn same(a: &Pack<'_>, b: &Pack<'_>) -> bool {
    std::ptr::addr_eq(&**a as *const dyn Inventory, &**b as *const dyn Inventory)
}

#[test]
fn a_stop_moves_to_targets_and_puts_on() {
    let env = real_defs::server_data();
    let arriving = pack(&[slot(0, LOBSTER, 1, false), slot(1, COINS, 50, false)]);
    let stop = Manifest {
        withdraw: BTreeMap::from([(COINS, 200), (SWORD, 1)]),
        deposit: BTreeMap::from([(LOBSTER, 0)]),
        equip: BTreeSet::from([SWORD]),
        notes: BTreeMap::new(),
    };
    let leaving = packs::apply(arriving.clone(), &stop, env);
    assert_eq!(200, leaving.count(COINS), "coins raised to their target");
    assert_eq!(1, leaving.count(SWORD), "the sword granted");
    assert_eq!(0, leaving.count(LOBSTER), "the lobster deposited");
    assert!(leaving.is_equipped(SWORD), "and the sword worn: {:?}", leaving.slots());
    assert!(!leaving.is_equipped(COINS));
    assert_eq!(2, leaving.used_slots(), "one stack, one sword: {:?}", leaving.slots());
    assert_eq!(1, leaving.slots().iter().filter(|s| s.equipped).count());
    assert!(same(&arriving, &packs::apply(arriving.clone(), &Manifest::default(), env)), "nothing moved: the pack");
}

#[test]
fn a_fare_shrinks_a_stack_and_drops_an_exhausted_one() {
    let env = real_defs::server_data();
    let boarding = pack(&[slot(0, COINS, 30, false), slot(1, LOBSTER, 1, false)]);
    let sailed = packs::consume(boarding.clone(), &[(COINS, 30)], env);
    assert_eq!(0, sailed.count(COINS));
    assert_eq!(1, sailed.used_slots(), "the coin slot is gone: {:?}", sailed.slots());
    assert_eq!(LOBSTER, sailed.slots()[0].item);
    let partly = packs::consume(boarding.clone(), &[(COINS, 10)], env);
    assert_eq!(20, partly.count(COINS));
    assert_eq!(2, partly.used_slots());
    assert!(same(&boarding, &packs::consume(boarding.clone(), &[], env)), "no fare: the pack");
}

#[test]
fn a_gate_goes_on_the_body_once_and_stays_on() {
    let env = real_defs::server_data();
    let carrying = pack(&[slot(0, AMULET, 1, false), slot(1, LOBSTER, 1, false)]);
    let wearing = packs::wear(carrying.clone(), &BTreeSet::from([AMULET]), env);
    assert!(wearing.is_equipped(AMULET));
    assert_eq!(1, wearing.equipped_count(AMULET));
    assert!(wearing.slots()[0].equipped, "the amulet's slot reads worn");
    assert!(!wearing.slots()[1].equipped);
    assert!(same(&wearing, &packs::wear(wearing.clone(), &BTreeSet::from([AMULET]), env)), "already on: the pack");
    assert!(same(&carrying, &packs::wear(carrying.clone(), &BTreeSet::from([SWORD]), env)), "not carried: the pack");
    let after = packs::consume(wearing.clone(), &[(LOBSTER, 1)], env);
    assert!(after.is_equipped(AMULET), "the fare after the hop leaves it on");
    assert_eq!(1, after.used_slots());
}

#[test]
fn a_deposit_takes_a_worn_item_off_the_body() {
    let env = real_defs::server_data();
    let armed = pack(&[slot(0, SWORD, 1, true), slot(1, COINS, 10, false)]);
    let shed = Manifest { deposit: BTreeMap::from([(SWORD, 0)]), ..Manifest::default() };
    let bare = packs::apply(armed, &shed, env);
    assert_eq!(0, bare.count(SWORD));
    assert!(!bare.is_equipped(SWORD));
    assert_eq!(0, bare.equipped_count(SWORD));
    assert_eq!(1, bare.used_slots());
}

/// Java also holds the two packs' hash codes equal; a pack here has no hash of its own to compare.
#[test]
fn views_compare_by_content() {
    let env = real_defs::server_data();
    let carrying = pack(&[slot(0, AMULET, 1, false), slot(1, LOBSTER, 1, false)]);
    let worn = packs::wear(carrying.clone(), &BTreeSet::from([AMULET]), env);
    let frozen = pack(&[slot(0, AMULET, 1, true), slot(1, LOBSTER, 1, false)]);
    assert!(*frozen == *worn);
    assert!(*worn == *frozen);
    assert!(*carrying != *worn);
    let again =
        packs::wear(pack(&[slot(0, AMULET, 1, false), slot(1, LOBSTER, 1, false)]), &BTreeSet::from([AMULET]), env);
    assert!(*worn == *again, "the same fold over an equal pack is the same step");
    let paid = packs::consume(worn, &[(LOBSTER, 1)], env);
    assert!(*pack(&[slot(0, AMULET, 1, true)]) == *paid);
}
