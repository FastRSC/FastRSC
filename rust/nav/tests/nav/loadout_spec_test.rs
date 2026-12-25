//! `LoadoutSpecTest`: bands, their claims, and the stops worked out against them.
//!
//! Java's first case holds that bands over equal ids are equal however their `ItemRef`s are made; an id here is the
//! item, so it keeps only the inequalities.

use std::collections::BTreeSet;
use std::sync::Arc;

use fastrsc_account_data::container::{Bank, BankSlot, Inventory, InventorySlot, MutableBank, MutableInventory};
use fastrsc_account_data::eligibility::Held;
use fastrsc_game_data::data::item_id;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_nav::loadout_spec::{Item, LoadoutSpec, Pack, Pool, Requirement, Settle};

use crate::real_defs;

const CAKE: i32 = item_id::CAKE;
const TWO_THIRDS: i32 = item_id::PARTIAL_CAKE;
const COINS: i32 = item_id::COINS;
const BONES: i32 = item_id::BONES;
const FEATHER: i32 = item_id::FEATHER;
const SHARK: i32 = item_id::SHARK;

fn defs() -> &'static ServerData {
    real_defs::server_data()
}

/// Rows are `[id, amount]`, or `[id, amount, 1]` for a worn item.
pub fn pack(slots: &[&[i32]]) -> Pack<'static> {
    pack_on(false, slots)
}

pub fn pack_on(tab: bool, slots: &[&[i32]]) -> Pack<'static> {
    let mut m = MutableInventory::with_worn_off_pack(tab);
    for (i, row) in slots.iter().enumerate() {
        m.set_slot(i as i32, InventorySlot::unnoted(i as i32, row[0], row[1], row.len() > 2 && row[2] == 1));
    }
    let arc: Arc<dyn Inventory> = m.snapshot();
    Held::Shared(arc)
}

pub fn bank(slots: &[&[i32]]) -> Arc<dyn Bank> {
    let mut m = MutableBank::new();
    for (i, row) in slots.iter().enumerate() {
        m.set_slot(i as i32, BankSlot::new(i as i32, row[0], row[1]));
    }
    m.snapshot()
}

pub fn item(id: i32, min: i64, target: i64, max: i64, worn: bool) -> Requirement {
    Requirement::Item(Item::new(id, min, target, max, worn))
}

pub fn pool(items: &[i32], min: i32, target: i32, max: i32) -> Requirement {
    Requirement::Pool(Pool::new(items.to_vec(), min, target, max))
}

fn settle(spec: &LoadoutSpec, pack: Pack<'static>, bank: &Arc<dyn Bank>) -> Settle<'static> {
    spec.settle_at(pack, &**bank, defs())
}

fn withdraw(s: &Settle<'_>, id: i32) -> Option<i64> {
    s.manifest.withdraw.get(&id).copied()
}

fn deposit(s: &Settle<'_>, id: i32) -> Option<i64> {
    s.manifest.deposit.get(&id).copied()
}

fn min_of(r: &Requirement) -> i64 {
    match r {
        Requirement::Item(i) => i.min,
        Requirement::Pool(p) => p.min as i64,
    }
}

#[test]
fn bands_equal_by_item_id_so_a_step_planned_again_is_the_same_step() {
    let last_tick = LoadoutSpec::of(vec![item(CAKE, 1, 2, 3, true), pool(&[COINS, FEATHER], 0, 1, 5)]);
    let this_tick = LoadoutSpec::of(vec![item(CAKE, 1, 2, 3, true), pool(&[COINS, FEATHER], 0, 1, 5)]);
    assert_eq!(last_tick, this_tick);
    assert_ne!(
        last_tick,
        LoadoutSpec::of(vec![item(CAKE, 1, 2, 4, true), pool(&[COINS, FEATHER], 0, 1, 5)]),
        "another max"
    );
    assert_ne!(
        last_tick,
        LoadoutSpec::of(vec![item(CAKE, 1, 2, 3, true), pool(&[FEATHER, COINS], 0, 1, 5)]),
        "another preference"
    );
    assert_ne!(
        last_tick,
        LoadoutSpec::of(vec![item(CAKE, 1, 2, 3, false), pool(&[COINS, FEATHER], 0, 1, 5)]),
        "not worn"
    );
}

#[test]
fn a_full_pack_is_unsatisfied_under_bank_when_full_even_when_every_band_is_happy() {
    let mut thirty: Vec<&[i32]> = vec![&[COINS, 500]];
    for _ in 1..30 {
        thirty.push(&[BONES, 1]);
    }
    let full = pack(&thirty);
    let bands = vec![item(COINS, 0, 500, i64::MAX, false), pool(&[BONES], 0, 0, 29)];
    assert!(LoadoutSpec::new(bands.clone(), false, false, 0, false).satisfied_by(&*full));
    assert!(!LoadoutSpec::new(bands.clone(), true, false, 0, false).satisfied_by(&*full));
    assert!(LoadoutSpec::new(bands, true, false, 0, false).satisfied_by(&*pack(&thirty[..29])));
}

#[test]
fn an_unreachable_item_min_relaxes_to_what_own_stock_holds() {
    let spec = LoadoutSpec::of(vec![item(SHARK, 5, 10, 10, false)]);
    let r = spec.reachable(&*pack(&[&[SHARK, 1]]), &*bank(&[&[SHARK, 2]]), defs());
    assert_eq!(3, min_of(&r.requirements()[0]), "one carried and two banked is every shark that exists");
    let Requirement::Item(it) = &r.requirements()[0] else { panic!() };
    assert_eq!(10, it.target, "the target is untouched");
}

#[test]
fn a_reachable_min_is_left_alone_and_the_spec_is_identical() {
    let spec = LoadoutSpec::of(vec![item(SHARK, 2, 10, 10, false)]);
    assert_eq!(spec, spec.reachable(&*pack(&[&[SHARK, 1]]), &*bank(&[&[SHARK, 9]]), defs()));
}

#[test]
fn an_unfillable_min_no_longer_makes_the_settle_unsatisfiable() {
    let declared = LoadoutSpec::of(vec![item(SHARK, 2, 5, 5, false)]);
    let empty = pack(&[]);
    let dry = bank(&[]);
    assert!(!settle(&declared, empty.clone(), &dry).satisfiable);
    assert!(settle(&declared.reachable(&*empty, &*dry, defs()), empty.clone(), &dry).satisfiable);
}

#[test]
fn a_pooled_min_relaxes_in_slots_because_that_is_what_a_pool_bands() {
    let spec = LoadoutSpec::of(vec![pool(&[SHARK, item_id::SWORDFISH], 4, 10, 10)]);
    let r = spec.reachable(&*pack(&[&[SHARK, 1]]), &*bank(&[&[item_id::SWORDFISH, 2]]), defs());
    assert_eq!(3, min_of(&r.requirements()[0]));
}

fn cakes(min: i32, target: i32, max: i32) -> Requirement {
    pool(&[CAKE, TWO_THIRDS, item_id::SLICE_OF_CAKE], min, target, max)
}

#[test]
fn partials_satisfy_the_pool() {
    let spec = LoadoutSpec::of(vec![cakes(2, 12, 12)]);
    assert!(spec.satisfied_by(&*pack(&[
        &[CAKE, 1],
        &[CAKE, 1],
        &[CAKE, 1],
        &[CAKE, 1],
        &[TWO_THIRDS, 1],
        &[TWO_THIRDS, 1]
    ])));
}

#[test]
fn below_min_forces() {
    assert!(!LoadoutSpec::of(vec![cakes(2, 12, 12)]).satisfied_by(&*pack(&[&[CAKE, 1]])));
}

#[test]
fn an_incidental_stop_upgrades_toward_twelve_fulls() {
    let spec = LoadoutSpec::of(vec![cakes(2, 12, 12)]);
    let held = pack(&[&[CAKE, 1], &[CAKE, 1], &[CAKE, 1], &[CAKE, 1], &[TWO_THIRDS, 1], &[TWO_THIRDS, 1]]);
    let s = settle(&spec, held, &bank(&[&[CAKE, 100]]));
    assert!(s.satisfiable);
    assert_eq!(Some(12), withdraw(&s, CAKE), "raise to the absolute target of 12 fulls");
    assert_eq!(Some(0), deposit(&s, TWO_THIRDS), "displaced partials lower to 0");
    assert_eq!(12, s.projected.used_slots());
    assert_eq!(12, s.projected.count(CAKE));
    assert!(spec.satisfied_by(&*s.projected));
}

#[test]
fn deficit_below_min_that_the_bank_cannot_cover_is_unsatisfiable() {
    let spec = LoadoutSpec::of(vec![cakes(2, 12, 12)]);
    assert!(!settle(&spec, pack(&[&[CAKE, 1]]), &bank(&[])).satisfiable);
}

const WORN_KIT: [i32; 5] = [
    item_id::STEEL_LONG_SWORD,
    item_id::STEEL_KITE_SHIELD,
    item_id::MEDIUM_BRONZE_HELMET,
    item_id::STEEL_PLATE_MAIL_BODY,
    item_id::STEEL_PLATE_MAIL_LEGS,
];

fn wearing_kit(tab: bool) -> Pack<'static> {
    let rows: Vec<[i32; 3]> = WORN_KIT.iter().map(|&id| [id, 1, 1]).collect();
    let refs: Vec<&[i32]> = rows.iter().map(|r| &r[..]).collect();
    pack_on(tab, &refs)
}

fn kit_and_sharks() -> LoadoutSpec {
    let mut reqs: Vec<Requirement> = WORN_KIT.iter().map(|&id| item(id, 1, 1, 1, true)).collect();
    reqs.push(item(SHARK, 0, 30, 30, false));
    LoadoutSpec::of(reqs)
}

#[test]
fn worn_kit_takes_pack_slots_only_without_an_equipment_tab() {
    let uranium = settle(&kit_and_sharks(), wearing_kit(false), &bank(&[&[SHARK, 100]]));
    assert!(uranium.satisfiable);
    assert_eq!(Some(25), withdraw(&uranium, SHARK), "30 less the five worn slots");
    assert_eq!(30, uranium.projected.used_slots());
    let coleslaw = settle(&kit_and_sharks(), wearing_kit(true), &bank(&[&[SHARK, 100]]));
    assert!(coleslaw.satisfiable);
    assert_eq!(Some(30), withdraw(&coleslaw, SHARK), "worn gear takes none of the 30");
    assert_eq!(30, coleslaw.projected.used_slots(), "the pack full");
    assert_eq!(5, coleslaw.projected.slots().len() as i32 - coleslaw.projected.used_slots(), "the kit still on");
    assert!(coleslaw.manifest.deposit.is_empty(), "nothing of the kit is banked for room");
}

#[test]
fn banked_kit_takes_no_pack_slots_with_an_equipment_tab_but_one_to_pass_through() {
    let mut reqs: Vec<Requirement> = WORN_KIT.iter().map(|&id| item(id, 1, 1, 1, true)).collect();
    reqs.push(item(SHARK, 29, 30, 30, false));
    let spec = LoadoutSpec::of(reqs);
    let mut rows: Vec<[i32; 2]> = WORN_KIT.iter().map(|&id| [id, 1]).collect();
    rows.push([SHARK, 100]);
    let refs: Vec<&[i32]> = rows.iter().map(|r| &r[..]).collect();
    let banked = bank(&refs);
    let coleslaw = settle(&spec, pack_on(true, &[]), &banked);
    assert!(coleslaw.satisfiable, "the kit goes on and leaves the pack");
    assert_eq!(Some(29), withdraw(&coleslaw, SHARK), "one slot left to wear through");
    assert_eq!(WORN_KIT.len(), coleslaw.manifest.equip.len());
    assert_eq!(29, coleslaw.projected.used_slots());
    let uranium = settle(&spec, pack_on(false, &[]), &banked);
    assert!(!uranium.satisfiable, "without a tab the kit keeps its five slots");
}

#[test]
fn two_put_ons_from_the_bank_keep_a_slot_even_when_one_displaces() {
    let held = pack_on(true, &[&[item_id::STEEL_LONG_SWORD, 1, 1], &[item_id::STEEL_KITE_SHIELD, 1, 1]]);
    let spec = LoadoutSpec::new(
        vec![
            item(item_id::RUNE_2_HANDED_SWORD, 1, 1, 1, true),
            item(item_id::RED_CAPE, 1, 1, 1, true),
            item(SHARK, 1, 30, 30, false),
        ],
        false,
        true,
        0,
        false,
    );
    let s = settle(&spec, held, &bank(&[&[item_id::RUNE_2_HANDED_SWORD, 1], &[item_id::RED_CAPE, 1], &[SHARK, 100]]));
    assert!(s.satisfiable);
    assert_eq!(Some(27), withdraw(&s, SHARK), "the sword and shield, and a slot for whichever piece goes on second");
}

#[test]
fn a_put_on_copy_is_never_trimmed_for_room_it_does_not_take() {
    let spec = LoadoutSpec::new(
        vec![item(SHARK, 29, 30, 30, false), item(item_id::RING_OF_LIFE, 0, 1, 1, true)],
        false,
        true,
        0,
        false,
    );
    let s = settle(&spec, pack_on(true, &[]), &bank(&[&[SHARK, 100], &[item_id::RING_OF_LIFE, 1]]));
    assert!(s.satisfiable);
    assert_eq!(BTreeSet::from([item_id::RING_OF_LIFE]), s.manifest.equip, "the ring frees nothing by staying");
    assert_eq!(Some(29), withdraw(&s, SHARK));
}

#[test]
fn a_wear_leaves_room_for_what_it_displaces() {
    let held = pack_on(true, &[&[item_id::STEEL_LONG_SWORD, 1, 1], &[item_id::STEEL_KITE_SHIELD, 1, 1]]);
    let spec = LoadoutSpec::new(
        vec![item(item_id::RUNE_2_HANDED_SWORD, 1, 1, 1, true), item(SHARK, 1, 30, 30, false)],
        false,
        true,
        0,
        false,
    );
    let s = settle(&spec, held, &bank(&[&[item_id::RUNE_2_HANDED_SWORD, 1], &[SHARK, 100]]));
    assert!(s.satisfiable);
    assert_eq!(BTreeSet::from([item_id::RUNE_2_HANDED_SWORD]), s.manifest.equip);
    assert_eq!(Some(1), withdraw(&s, item_id::RUNE_2_HANDED_SWORD));
    assert_eq!(Some(28), withdraw(&s, SHARK), "28 sharks and the two-hander, then the sword and shield in its place");
}

fn refs(rows: &[Vec<i32>]) -> Vec<&[i32]> {
    rows.iter().map(|r| &r[..]).collect()
}

fn bones(n: usize) -> Vec<Vec<i32>> {
    vec![vec![BONES, 1]; n]
}

fn count(s: &Settle<'_>, id: i32) -> i64 {
    s.projected.count(id)
}

#[test]
fn a_catch_all_keeps_worn_gear_off_the_pack_at_any_fill() {
    let mut rows = bones(30);
    rows.push(vec![item_id::STEEL_KITE_SHIELD, 1, 1]);
    let full = pack_on(true, &refs(&rows));
    assert!(full.is_full());
    let spec = LoadoutSpec::new(vec![], true, true, 0, false);
    let s = settle(&spec, full, &bank(&[&[BONES, 5]]));
    assert_eq!(Some(0), deposit(&s, BONES), "the haul is banked");
    assert!(
        !s.manifest.deposit.contains_key(&item_id::STEEL_KITE_SHIELD),
        "the worn shield stays on: {:?}",
        s.manifest
    );
}

#[test]
fn a_catch_all_till_a_bank_accepts_its_surplus_and_deposits_it_at_the_stop() {
    let sharks = vec![item(SHARK, 1, 20, 30, false)];
    let held = pack(&[&[SHARK, 1], &[SHARK, 1], &[SHARK, 1], &[item_id::RUNE_KITE_SHIELD, 1]]);
    let banked = bank(&[&[SHARK, 100]]);
    let keeps = LoadoutSpec::new(sharks.clone(), true, true, 0, false);
    let banks = LoadoutSpec::new(sharks, true, true, 0, true);
    assert!(banks.satisfied_by(&*held), "the shield alone asks for no stop");
    let kept = settle(&keeps, held.clone(), &banked);
    assert!(!kept.manifest.deposit.contains_key(&item_id::RUNE_KITE_SHIELD), "a catch-all keeps it beside the sharks");
    assert_eq!(20, count(&kept, SHARK));
    let stop = settle(&banks, held, &banked);
    assert_eq!(Some(0), deposit(&stop, item_id::RUNE_KITE_SHIELD), "the stop banks it");
    assert_eq!(20, count(&stop, SHARK));
    assert_ne!(keeps.fingerprint(), banks.fingerprint());
}

#[test]
fn a_target_the_pack_cannot_hold_is_topped_up_as_far_as_it_fits() {
    let spec = LoadoutSpec::of(vec![item(BONES, 0, 26, 26, false), item(SHARK, 1, 8, 20, false)]);
    let s = settle(&spec, pack(&refs(&bones(26))), &bank(&[&[SHARK, 100]]));
    assert!(s.satisfiable, "the min of one shark fits; the target is what room allows");
    assert_eq!(4, count(&s, SHARK));
    assert_eq!(30, s.projected.used_slots());
    assert!(spec.satisfied_by(&*s.projected));
}

#[test]
fn under_bank_when_full_the_top_up_stops_one_slot_short_of_full() {
    let spec =
        LoadoutSpec::new(vec![item(BONES, 0, 26, 26, false), item(SHARK, 1, 8, 20, false)], true, false, 0, false);
    let s = settle(&spec, pack(&refs(&bones(26))), &bank(&[&[SHARK, 100]]));
    assert!(s.satisfiable);
    assert_eq!(3, count(&s, SHARK), "a full pack is itself the next trip");
}

#[test]
fn once_the_withdrawals_are_at_their_floor_held_surplus_above_the_min_deposits() {
    let kit = [
        item_id::RUNE_PLATE_MAIL_BODY,
        item_id::RUNE_PLATE_MAIL_LEGS,
        item_id::LARGE_RUNE_HELMET,
        item_id::RUNE_KITE_SHIELD,
        item_id::DRAGON_SWORD,
        item_id::RED_CAPE,
        item_id::GLARIALS_AMULET,
        item_id::ROPE,
        item_id::SLEEPING_BAG,
        item_id::STAFF_OF_AIR,
        item_id::CHARGED_DRAGONSTONE_AMULET,
        item_id::AIR_RUNE,
        item_id::CHAOS_RUNE,
    ];
    let mut bands = Vec::new();
    let mut banked = Vec::new();
    for &k in &kit {
        bands.push(item(k, 1, 1, 1, false));
        banked.push(vec![k, 1]);
    }
    bands.push(item(SHARK, 2, 17, 17, false));
    bands.push(item(item_id::WATER_SKIN_MOSTLY_FULL, 0, 1, 1, false));
    banked.push(vec![SHARK, 40]);
    let mut held = vec![vec![SHARK, 1]; 19];
    held.push(vec![item_id::WATER_SKIN_MOSTLY_FULL, 1]);
    for b in [
        item_id::BUCKET,
        item_id::SHEARS,
        item_id::NET,
        item_id::LOBSTER_POT,
        item_id::BIG_NET,
        item_id::AMULET_MOULD,
        item_id::AN_OLD_KEY,
        item_id::FULL_WATER_SKIN,
        item_id::CANNON_AMMO_MOULD,
    ] {
        held.push(vec![b, 1]);
    }
    let spec = LoadoutSpec::new(bands, false, false, 0, false);
    let s = settle(&spec, pack(&refs(&held)), &bank(&refs(&banked)));
    assert!(s.satisfiable, "three sharks back onto their stack make room for the kit");
    assert_eq!(16, count(&s, SHARK));
    assert_eq!(30, s.projected.used_slots());
}

#[test]
fn held_surplus_never_includes_a_worn_band() {
    let spec = LoadoutSpec::of(vec![
        item(item_id::DRAGON_SWORD, 0, 1, 1, true),
        item(BONES, 29, 29, 29, false),
        item(CAKE, 1, 1, 1, false),
    ]);
    let mut held = vec![vec![item_id::DRAGON_SWORD, 1, 1]];
    held.extend(bones(29));
    let s = settle(&spec, pack(&refs(&held)), &bank(&[&[item_id::DRAGON_SWORD, 1], &[CAKE, 5]]));
    assert!(!s.satisfiable, "only the wielded sword could give, and it may not");
    assert_eq!(1, count(&s, item_id::DRAGON_SWORD));
}

#[test]
fn an_overflow_the_mins_cause_is_still_unsatisfiable() {
    let spec = LoadoutSpec::of(vec![item(BONES, 26, 26, 26, false), item(SHARK, 5, 8, 20, false)]);
    assert!(!settle(&spec, pack(&refs(&bones(26))), &bank(&[&[SHARK, 100]])).satisfiable);
}

fn food(min: i32, target: i32, max: i32) -> Requirement {
    pool(&[SHARK, CAKE, TWO_THIRDS, item_id::SLICE_OF_CAKE], min, target, max)
}

#[test]
fn a_food_pool_target_the_pack_cannot_hold_is_topped_up_as_far_as_it_fits() {
    let mut bands = Vec::new();
    let mut held = Vec::new();
    for k in [
        item_id::ROPE,
        item_id::GLARIALS_AMULET,
        item_id::SLEEPING_BAG,
        item_id::DRAGON_SWORD,
        item_id::RUNE_PLATE_MAIL_BODY,
        item_id::RUNE_PLATE_MAIL_LEGS,
        item_id::LARGE_RUNE_HELMET,
        item_id::CAPE_OF_LEGENDS,
        item_id::RUNE_KITE_SHIELD,
        item_id::STAFF_OF_AIR,
        item_id::CHARGED_DRAGONSTONE_AMULET,
    ] {
        bands.push(item(k, 1, 1, 1, false));
        held.push(vec![k, 1]);
    }
    bands.push(food(2, 17, 17));
    bands.push(item(COINS, 0, 300, 25_000, false));
    bands.push(item(item_id::AIR_RUNE, 2, 1020, i64::MAX, false));
    bands.push(item(item_id::CHAOS_RUNE, 1, 510, i64::MAX, false));
    held.push(vec![COINS, 300]);
    held.push(vec![item_id::AIR_RUNE, 9544]);
    held.push(vec![item_id::CHAOS_RUNE, 4721]);
    held.push(vec![SHARK, 1]);
    let spec = LoadoutSpec::new(bands, true, false, 0, false);
    let s = settle(&spec, pack(&refs(&held)), &bank(&[&[SHARK, 1407]]));
    assert!(s.satisfiable, "the food min fits; the target is what room allows");
    assert_eq!(15, count(&s, SHARK));
    assert_eq!(29, s.projected.used_slots(), "one short of full, under bankWhenFull");
}

#[test]
fn a_pool_yields_its_worst_ranked_withdrawals_first() {
    let spec = LoadoutSpec::of(vec![item(BONES, 0, 24, 24, false), food(2, 10, 10)]);
    let s = settle(&spec, pack(&refs(&bones(24))), &bank(&[&[SHARK, 4], &[CAKE, 10]]));
    assert!(s.satisfiable);
    assert_eq!(4, count(&s, SHARK), "every shark the bank has rides");
    assert_eq!(2, count(&s, CAKE), "the cake gives way, down to the room left");
    assert_eq!(30, s.projected.used_slots());
}

#[test]
fn a_pools_held_surplus_deposits_worst_rank_first() {
    let spec = LoadoutSpec::of(vec![item(BONES, 14, 14, 14, false), food(2, 17, 17)]);
    let mut held = vec![vec![SHARK, 1]; 16];
    held.push(vec![CAKE, 1]);
    let s = settle(&spec, pack(&refs(&held)), &bank(&[&[BONES, 14], &[CAKE, 5]]));
    assert!(s.satisfiable, "the held cake goes back onto its stack to make room for the bones");
    assert_eq!(16, count(&s, SHARK));
    assert_eq!(0, count(&s, CAKE));
    assert_eq!(30, s.projected.used_slots());
}

#[test]
fn an_overflow_a_pools_min_causes_is_still_unsatisfiable() {
    let spec = LoadoutSpec::of(vec![item(BONES, 26, 26, 26, false), food(5, 8, 20)]);
    assert!(!settle(&spec, pack(&refs(&bones(26))), &bank(&[&[SHARK, 100]])).satisfiable);
}

#[test]
fn the_last_declared_band_yields_first_and_a_new_stack_yields_whole() {
    let spec = LoadoutSpec::of(vec![
        item(BONES, 0, 29, 29, false),
        item(CAKE, 0, 2, 2, false),
        item(FEATHER, 0, 10, 10, false),
    ]);
    let s = settle(&spec, pack(&refs(&bones(29))), &bank(&[&[CAKE, 5], &[FEATHER, 50]]));
    assert!(s.satisfiable);
    assert_eq!(0, count(&s, FEATHER), "declared last: its new stack is the first to go");
    assert_eq!(1, count(&s, CAKE), "then one cake, which is all the room left");
    assert_eq!(29, count(&s, BONES), "never out of what the pack holds");
}

#[test]
fn a_tolerance_pool_never_withdraws_and_always_deposits() {
    let spec = LoadoutSpec::of(vec![item(CAKE, 0, 2, 2, false), pool(&[BONES, FEATHER], 0, 0, 5)]);
    let held = pack(&[&[CAKE, 1], &[BONES, 1], &[BONES, 1], &[FEATHER, 30]]);
    assert!(spec.satisfied_by(&*held), "loot within max is tolerated");
    let s = settle(&spec, held, &bank(&[&[BONES, 50], &[CAKE, 10]]));
    assert!(s.satisfiable);
    assert!(!s.manifest.withdraw.contains_key(&BONES), "target 0 never withdraws");
    assert_eq!(Some(0), deposit(&s, BONES));
    assert_eq!(Some(0), deposit(&s, FEATHER));
    assert_eq!(Some(2), withdraw(&s, CAKE), "the Item still tops up, to its absolute target");
}

#[test]
fn pool_overflow_violates() {
    let spec = LoadoutSpec::new(vec![pool(&[BONES], 0, 0, 2)], false, true, 0, false);
    assert!(
        !spec.satisfied_by(&*pack(&[&[BONES, 1], &[BONES, 1], &[BONES, 1]])),
        "the catch-all must not absorb pool members"
    );
}

#[test]
fn eating_within_the_band_never_replans_but_breaching_min_does() {
    let spec = LoadoutSpec::of(vec![item(CAKE, 2, 12, 12, false)]);
    assert!(spec.satisfied_by(&*pack(&refs(&vec![vec![CAKE, 1]; 11]))));
    assert!(!spec.satisfied_by(&*pack(&[&[CAKE, 1]])));
}

#[test]
fn unclaimed_slots_violate_unless_a_wildcard_scopes_them() {
    let held = pack(&[&[CAKE, 1], &[BONES, 1]]);
    assert!(!LoadoutSpec::of(vec![item(CAKE, 1, 1, 1, false)]).satisfied_by(&*held));
    assert!(LoadoutSpec::new(vec![item(CAKE, 1, 1, 1, false)], false, true, 0, false).satisfied_by(&*held));
}

#[test]
fn worn_items_surface_only_through_the_manifest() {
    let armour = item_id::LEATHER_ARMOUR;
    let spec = LoadoutSpec::of(vec![item(armour, 1, 1, 1, true)]);
    assert!(spec.satisfied_by(&*pack(&[&[armour, 1]])), "acceptance ignores worn");
    let carried = settle(&spec, pack(&[&[armour, 1]]), &bank(&[]));
    assert!(carried.manifest.equip.contains(&armour), "carried-but-unworn: equip instruction");
    let worn = settle(&spec, pack(&[&[armour, 1, 1]]), &bank(&[]));
    assert!(worn.manifest.equip.is_empty(), "already worn: nothing to do");
}

#[test]
fn a_stackable_item_occupies_one_slot_and_withdraws_toward_target() {
    let spec = LoadoutSpec::of(vec![item(COINS, 100, 500, 1000, false)]);
    let s = settle(&spec, pack(&[&[COINS, 60]]), &bank(&[&[COINS, 10_000]]));
    assert!(s.satisfiable);
    assert_eq!(Some(500), withdraw(&s, COINS));
    assert_eq!(1, s.projected.used_slots());
    assert_eq!(500, count(&s, COINS));
}

#[test]
fn anything_still_withdraws_a_band_folded_into_it() {
    let folded = LoadoutSpec::new(vec![item(item_id::KNIFE, 1, 1, 1, false)], false, true, 0, false);
    let s = settle(&folded, pack(&[&[CAKE, 1]]), &bank(&[&[item_id::KNIFE, 5]]));
    assert!(s.satisfiable, "one free slot, one knife to fetch");
    assert_eq!(Some(1), withdraw(&s, item_id::KNIFE));
    assert_eq!(1, count(&s, CAKE), "there was room, so the catch-all kept what was aboard");
}

#[test]
fn a_declared_band_outranks_the_anything_catch_all_in_a_full_pack() {
    let folded = LoadoutSpec::new(vec![item(item_id::KNIFE, 1, 1, 1, false)], false, true, 0, false);
    let s = settle(&folded, pack(&refs(&vec![vec![CAKE, 1]; 30])), &bank(&[&[item_id::KNIFE, 5]]));
    assert!(s.satisfiable, "a band's withdrawal is never blocked by surplus the spec merely permits");
    assert_eq!(Some(1), withdraw(&s, item_id::KNIFE));
    assert_eq!(Some(29), deposit(&s, CAKE), "exactly one slot yields");
    assert_eq!(29, count(&s, CAKE));
}

#[test]
fn a_declared_band_outranks_the_remaining_pool_in_a_full_pack() {
    let maple = item_id::MAPLE_LOGS;
    let spec = LoadoutSpec::of(vec![
        pool(&[item_id::LOGS, maple], 0, 0, fastrsc_nav::loadout_spec::REMAINING),
        item(item_id::RUNE_AXE, 1, 1, 1, false),
        item(item_id::SLEEPING_BAG, 1, 1, 1, false),
        item(item_id::KNIFE, 1, 1, 1, false),
    ]);
    let mut full = vec![vec![maple, 1]; 28];
    full.push(vec![item_id::RUNE_AXE, 1]);
    full.push(vec![item_id::SLEEPING_BAG, 1]);
    let s = settle(&spec, pack(&refs(&full)), &bank(&[&[item_id::KNIFE, 9]]));
    assert!(s.satisfiable, "the ride-along yields");
    assert_eq!(Some(1), withdraw(&s, item_id::KNIFE));
    assert_eq!(Some(27), deposit(&s, maple), "exactly one log yields");
    assert_eq!(27, count(&s, maple));
}

#[test]
fn the_remaining_pool_keeps_its_whole_haul_when_it_fits() {
    let maple = item_id::MAPLE_LOGS;
    let spec = LoadoutSpec::of(vec![
        pool(&[item_id::LOGS, maple], 0, 0, fastrsc_nav::loadout_spec::REMAINING),
        item(item_id::KNIFE, 1, 1, 1, false),
    ]);
    let s = settle(&spec, pack(&refs(&vec![vec![maple, 1]; 20])), &bank(&[&[item_id::KNIFE, 9]]));
    assert!(s.satisfiable);
    assert_eq!(Some(1), withdraw(&s, item_id::KNIFE));
    assert_eq!(None, deposit(&s, maple), "a ride-along that fits is never banked by a stop made for something else");
    assert_eq!(20, count(&s, maple));
}

#[test]
fn fingerprint_is_content_identity() {
    let a = LoadoutSpec::of(vec![item(CAKE, 2, 12, 12, false), item(COINS, 0, 50, 50, false)]);
    let b = LoadoutSpec::of(vec![item(CAKE, 2, 12, 12, false), item(COINS, 0, 50, 50, false)]);
    assert_eq!(a.fingerprint(), b.fingerprint());
    let c = LoadoutSpec::of(vec![item(CAKE, 2, 12, 13, false), item(COINS, 0, 50, 50, false)]);
    assert_ne!(a.fingerprint(), c.fingerprint(), "a band edge differs");
    let d = LoadoutSpec::of(vec![item(COINS, 0, 50, 50, false), item(CAKE, 2, 12, 12, false)]);
    assert_ne!(a.fingerprint(), d.fingerprint(), "declaration order is semantic");
}

#[test]
fn fingerprint_separates_anything_from_the_same_bands() {
    let bands = LoadoutSpec::of(vec![item(CAKE, 2, 12, 12, false)]);
    let tolerant = LoadoutSpec::new(bands.requirements().to_vec(), false, true, 0, false);
    assert_ne!(bands.fingerprint(), tolerant.fingerprint());
}

#[test]
fn a_catch_all_tolerates_an_item_without_making_it_kit() {
    let kit = LoadoutSpec::new(vec![item(CAKE, 1, 10, 10, false)], false, true, 0, false);
    assert!(kit.claims(BONES));
    assert!(!kit.named(BONES));
    assert!(kit.named(CAKE));
    assert!(kit.claims(CAKE));
    let strict = LoadoutSpec::of(vec![item(CAKE, 1, 10, 10, false)]);
    assert!(!strict.claims(BONES));
    assert!(!strict.named(BONES));
}

fn fares(rows: &[(i32, i64)]) -> std::collections::HashMap<i32, i64> {
    rows.iter().copied().collect()
}

#[test]
fn a_hops_kit_floors_what_the_rest_of_the_trip_needs() {
    let aboard = pack(&[&[COINS, 4_500], &[FEATHER, 20]]);
    let trip = LoadoutSpec::of(vec![item(COINS, 4_160, 4_160, 6_719, false)]);
    let step = LoadoutSpec::of_step(&*aboard, &BTreeSet::new(), &*aboard, &trip, &fares(&[(COINS, 10)]), defs());
    assert_eq!(item(COINS, 4_170, 4_500, i64::MAX, false), step.requirements()[0]);
    assert_eq!(item(FEATHER, 0, 20, i64::MAX, false), step.requirements()[1]);
    assert!(step.satisfied_by(&*aboard), "a step never owes a trip");
    assert_eq!(0, min_of(&LoadoutSpec::of_pack(&*aboard).requirements()[0]), "the bare pack floors nothing");
}

#[test]
fn a_hops_floor_follows_the_pack_down() {
    let planned = pack(&[&[COINS, 4_500]]);
    let trip = LoadoutSpec::of(vec![item(COINS, 4_160, 4_160, 6_719, false)]);
    let paid = pack(&[&[COINS, 4_165]]);
    let step = LoadoutSpec::of_step(&*planned, &BTreeSet::new(), &*paid, &trip, &fares(&[(COINS, 10)]), defs());
    assert_eq!(4_165, min_of(&step.requirements()[0]));
    assert!(step.satisfied_by(&*paid));
}

fn worn(spec: &LoadoutSpec, id: i32) -> bool {
    for r in spec.requirements() {
        if let Requirement::Item(it) = r
            && it.item == id
        {
            return it.worn;
        }
    }
    panic!("the spec does not name {id}");
}

#[test]
fn a_hops_seat_wears_the_body_as_it_stands_and_its_gate() {
    let helmet = item_id::LARGE_RUNE_HELMET;
    let amulet = item_id::GLARIALS_AMULET;
    let cape = item_id::RED_CAPE;
    let planned = pack(&[&[helmet, 1], &[amulet, 1], &[cape, 1, 1]]);
    let held = pack(&[&[helmet, 1, 1], &[amulet, 1], &[cape, 1]]);
    let step =
        LoadoutSpec::of_step(&*planned, &BTreeSet::from([amulet]), &*held, &LoadoutSpec::empty(), &fares(&[]), defs());
    assert!(worn(&step, helmet), "on the body now: the step's seat never takes it off");
    assert!(worn(&step, amulet), "the crossing's gate: the step's seat puts it on");
    assert!(!worn(&step, cape), "the host took it off: the step's seat never puts it back");
    assert!(step.satisfied_by(&*held));
}

#[test]
fn the_gate_wins_the_slot_it_displaces() {
    let kit_amulet = item_id::DIAMOND_AMULET_OF_POWER;
    let glarial = item_id::GLARIALS_AMULET;
    let helmet = item_id::LARGE_RUNE_HELMET;
    let body = pack(&[&[kit_amulet, 1, 1], &[glarial, 1], &[helmet, 1, 1]]);
    for d in [real_defs::server_data_of(real_defs::COLESLAW), defs()] {
        assert!(d.displaces(glarial, kit_amulet), "the premise: one neck");
        let step =
            LoadoutSpec::of_step(&*body, &BTreeSet::from([glarial]), &*body, &LoadoutSpec::empty(), &fares(&[]), d);
        assert!(worn(&step, glarial));
        assert!(!worn(&step, kit_amulet));
        assert!(worn(&step, helmet));
    }
}

#[test]
fn a_hop_with_nothing_floored_is_the_bare_pack() {
    let aboard = pack(&[&[CAKE, 3], &[BONES, 2]]);
    let trip = LoadoutSpec::of(vec![pool(&[CAKE, TWO_THIRDS], 2, 3, 3)]);
    assert_eq!(
        LoadoutSpec::of_pack(&*aboard),
        LoadoutSpec::of_step(&*aboard, &BTreeSet::new(), &*aboard, &trip, &fares(&[]), defs())
    );
}

fn shark_or_cake(min: i32, target: i32, max: i32) -> Requirement {
    pool(&[SHARK, CAKE], min, target, max)
}

fn sharks(n: usize) -> Vec<Vec<i32>> {
    vec![vec![SHARK, 1]; n]
}

#[test]
fn two_bands_of_one_item_are_carried_together() {
    let spec = LoadoutSpec::of(vec![item(SHARK, 2, 2, 2, false), item(SHARK, 2, 2, 2, false)]);
    assert!(spec.satisfied_by(&*pack(&refs(&sharks(4)))));
    assert!(!spec.satisfied_by(&*pack(&refs(&sharks(3)))));
    assert!(!spec.satisfied_by(&*pack(&refs(&sharks(5)))));
    assert_eq!(Some(4), withdraw(&settle(&spec, pack(&[]), &bank(&[&[SHARK, 100]])), SHARK));
}

#[test]
fn a_band_beside_a_pool_over_its_item_each_takes_its_own() {
    let spec = LoadoutSpec::of(vec![item(SHARK, 2, 2, 2, false), shark_or_cake(2, 2, 2)]);
    assert!(spec.satisfied_by(&*pack(&[&[SHARK, 1], &[CAKE, 1], &[SHARK, 1], &[CAKE, 1]])));
    assert!(spec.satisfied_by(&*pack(&refs(&sharks(4)))));
    assert!(!spec.satisfied_by(&*pack(&refs(&sharks(3)))));
    assert!(!spec.satisfied_by(&*pack(&[&[SHARK, 1], &[CAKE, 1], &[CAKE, 1], &[CAKE, 1]])));
    assert!(spec.mins_met_by(&*pack(&[&[CAKE, 1], &[SHARK, 1], &[CAKE, 1], &[SHARK, 1]])));
    let s = settle(&spec, pack(&[]), &bank(&[&[SHARK, 3], &[CAKE, 10]]));
    assert!(s.satisfiable);
    assert_eq!(Some(3), withdraw(&s, SHARK));
    assert_eq!(Some(1), withdraw(&s, CAKE));
    assert!(spec.satisfied_by(&*s.projected));
}

#[test]
fn what_a_band_cannot_take_past_its_ceiling_is_left_for_a_pool_naming_it() {
    let power = item_id::DIAMOND_AMULET_OF_POWER;
    let spec = LoadoutSpec::of(vec![item(power, 1, 1, 1, true), pool(&[power], 0, 0, 29)]);
    assert!(spec.satisfied_by(&*pack(&[&[power, 1, 1], &[power, 1], &[power, 1]])));
    let s = settle(&spec, pack(&[&[power, 1, 1], &[power, 1], &[power, 1]]), &bank(&[]));
    assert_eq!(1, count(&s, power), "the reload banks the two made, keeps the worn one");
}

#[test]
fn the_catch_all_keeps_only_what_no_band_names() {
    let spec = LoadoutSpec::new(vec![item(SHARK, 0, 1, 2, false)], false, true, 0, false);
    assert!(!spec.satisfied_by(&*pack(&refs(&sharks(3)))));
    assert!(spec.satisfied_by(&*pack(&[&[SHARK, 1], &[BONES, 1]])));
    assert_eq!(1, count(&settle(&spec, pack(&refs(&sharks(3))), &bank(&[])), SHARK));
}

#[test]
fn tolerates_agrees_with_acceptance_on_a_stack_an_item_and_a_pool_both_name() {
    let spec = LoadoutSpec::of(vec![item(COINS, 0, 10, 10, false), pool(&[COINS, FEATHER], 0, 1, 1)]);
    assert!(spec.tolerates(COINS, 10, defs()));
    assert!(spec.satisfied_by(&*pack(&[&[COINS, 10]])));
    assert!(!spec.tolerates(COINS, 11, defs()));
    assert!(!spec.satisfied_by(&*pack(&[&[COINS, 11]])));
}

#[test]
fn an_item_beside_a_pool_takes_its_target_when_the_pool_has_other_food() {
    let spec = LoadoutSpec::of(vec![item(SHARK, 0, 4, 4, false), shark_or_cake(2, 2, 2)]);
    let s = settle(&spec, pack(&[]), &bank(&[&[SHARK, 4], &[CAKE, 5]]));
    assert!(s.satisfiable);
    assert_eq!(Some(4), withdraw(&s, SHARK));
    assert_eq!(Some(2), withdraw(&s, CAKE));
}

#[test]
fn a_pack_is_accepted_when_any_split_between_the_bands_fits() {
    let spec = LoadoutSpec::of(vec![item(SHARK, 0, 4, 4, false), shark_or_cake(2, 2, 2)]);
    let mut rows = sharks(4);
    rows.extend(vec![vec![CAKE, 1]; 2]);
    assert!(spec.satisfied_by(&*pack(&refs(&rows))));
    let mut over = sharks(5);
    over.extend(vec![vec![CAKE, 1]; 2]);
    assert!(!spec.satisfied_by(&*pack(&refs(&over))));
}

#[test]
fn mins_are_met_when_any_split_between_the_pools_meets_them() {
    let spec = LoadoutSpec::of(vec![shark_or_cake(2, 2, 2), pool(&[SHARK], 2, 2, 2)]);
    let p = pack(&[&[SHARK, 1], &[SHARK, 1], &[CAKE, 1], &[CAKE, 1]]);
    assert!(spec.mins_met_by(&*p));
    assert!(spec.satisfied_by(&*p));
}

#[test]
fn a_worn_band_trimmed_to_none_is_not_put_on() {
    let spec = LoadoutSpec::of(vec![item(BONES, 0, 30, 30, false), item(item_id::STEEL_KITE_SHIELD, 0, 1, 1, true)]);
    let s = settle(&spec, pack(&refs(&bones(30))), &bank(&[&[item_id::STEEL_KITE_SHIELD, 1]]));
    assert!(s.manifest.equip.is_empty(), "no room for the shield: {:?}", s.manifest);
}

#[test]
fn under_bank_when_full_what_no_band_names_yields_to_a_band() {
    let spec = LoadoutSpec::new(vec![item(item_id::KNIFE, 0, 1, 1, false)], true, true, 0, false);
    let s = settle(&spec, pack(&refs(&vec![vec![CAKE, 1]; 29])), &bank(&[&[item_id::KNIFE, 5]]));
    assert_eq!(1, count(&s, item_id::KNIFE), "the knife over a cake: {:?}", s.manifest);
    assert!(spec.satisfied_by(&*s.projected));
}

#[test]
fn a_withdrawal_the_trim_cut_frees_no_bank_stack() {
    let spec = LoadoutSpec::of(vec![
        item(BONES, 0, 30, 30, false),
        item(item_id::KNIFE, 1, 1, 1, false),
        item(SHARK, 0, 5, 5, false),
    ]);
    let full = fastrsc_account_data::container::bank::of_capacity(
        2,
        &[BankSlot::new(0, SHARK, 5), BankSlot::new(1, item_id::KNIFE, 2)],
    );
    let s = settle(&spec, pack(&refs(&bones(30))), &full);
    assert!(!s.satisfiable, "no stack empties for the bone the knife displaces: {:?}", s.manifest);
}

#[test]
fn a_wears_displaced_room_comes_before_the_catch_all() {
    let coleslaw = real_defs::server_data_of(real_defs::COLESLAW);
    let held = [
        InventorySlot::new(0, item_id::DRAGON_SWORD, 1, true, false),
        InventorySlot::new(1, item_id::STEEL_KITE_SHIELD, 1, true, false),
        InventorySlot::new(2, CAKE, 1, false, false),
        InventorySlot::new(3, CAKE, 1, false, false),
    ];
    let spec = LoadoutSpec::new(
        vec![item(item_id::RUNE_2_HANDED_SWORD, 1, 1, 1, true), item(SHARK, 1, 27, 27, false)],
        false,
        true,
        0,
        false,
    );
    let arc: Arc<dyn Inventory> = fastrsc_account_data::container::inventory::of_worn_off_pack(&held, true);
    let b = bank(&[&[item_id::RUNE_2_HANDED_SWORD, 1], &[SHARK, 100]]);
    let s = spec.settle_at(Held::Shared(arc), &*b, coleslaw);
    assert_eq!(27, count(&s, SHARK), "the band's sharks over the second cake: {:?}", s.manifest);
    assert_eq!(1, count(&s, CAKE));
}

#[test]
fn under_bank_when_full_held_surplus_yields_to_leave_a_slot() {
    let mut held = vec![vec![item_id::KNIFE, 1]];
    held.extend(vec![vec![CAKE, 1]; 29]);
    let spec =
        LoadoutSpec::new(vec![item(item_id::KNIFE, 0, 1, 1, false), pool(&[CAKE], 0, 29, 29)], true, false, 0, false);
    let s = settle(&spec, pack(&refs(&held)), &bank(&[&[CAKE, 5]]));
    assert!(s.satisfiable);
    assert_eq!(29, s.projected.used_slots(), "a cake banked: {:?}", s.manifest);
    assert!(spec.satisfied_by(&*s.projected));
}

#[test]
fn reachable_lowers_the_mins_against_one_shared_stock() {
    let spec = LoadoutSpec::of(vec![item(SHARK, 2, 2, 2, false), pool(&[SHARK], 2, 2, 2)]);
    let b = bank(&[&[SHARK, 3]]);
    let reached = spec.reachable(&*pack(&[]), &*b, defs());
    let s = settle(&reached, pack(&[]), &b);
    assert!(s.satisfiable, "three sharks for two floors of two: the pool's lowered to one");
    assert_eq!(Some(3), withdraw(&s, SHARK));
}

#[test]
fn a_pool_member_another_item_claims_is_not_the_pools_spare() {
    let spec = LoadoutSpec::of(vec![item(SHARK, 0, 5, 5, false), item(CAKE, 0, 5, 5, false), shark_or_cake(3, 3, 3)]);
    let s = settle(&spec, pack(&[]), &bank(&[&[SHARK, 5], &[CAKE, 3]]));
    assert!(s.satisfiable, "the pool keeps its three");
    assert!(spec.satisfied_by(&*s.projected));
}

#[test]
fn reachable_does_not_count_a_stack_an_items_floor_draws_from() {
    let spec = LoadoutSpec::of(vec![item(COINS, 5, 5, 5, false), pool(&[COINS], 1, 1, 1)]);
    let b = bank(&[&[COINS, 50]]);
    let reached = spec.reachable(&*pack(&[]), &*b, defs());
    assert!(settle(&reached, pack(&[]), &b).satisfiable, "the pool's floor lowered");
}

#[test]
fn tolerates_follows_a_pool_floor_that_takes_a_stack_the_item_leaves_untouched() {
    let spec = LoadoutSpec::of(vec![item(COINS, 0, 0, 10, false), pool(&[COINS, FEATHER], 1, 1, 1)]);
    assert!(spec.satisfied_by(&*pack(&[&[COINS, 50]])));
    assert!(spec.tolerates(COINS, 50, defs()));
}

fn shark_fill(min: i64, target: i64, max: i64) -> Requirement {
    Requirement::Item(Item::full(SHARK, min, target, max, false, false, true))
}

fn log_band(n: i64) -> Requirement {
    item(item_id::LOGS, n, n, n, false)
}

fn logs_and_sharks(logs: i32, sharks: i32) -> Arc<dyn Bank> {
    bank(&[&[SHARK, sharks], &[item_id::LOGS, logs]])
}

#[test]
fn a_fill_band_takes_the_room_the_other_bands_leave() {
    let spec = LoadoutSpec::of(vec![log_band(5), shark_fill(1, 3, 28)]);
    let s = settle(&spec, pack(&[]), &logs_and_sharks(5, 50));
    assert!(s.satisfiable, "{:?}", s.manifest);
    assert_eq!(25, count(&s, SHARK), "30 slots less the five logs, not the nominal 3");
}

#[test]
fn a_fill_band_keeps_what_it_holds_and_tops_up_to_the_room() {
    let spec = LoadoutSpec::of(vec![log_band(5), shark_fill(1, 3, 28)]);
    let mut held = vec![vec![item_id::LOGS, 1]; 5];
    held.extend(sharks(8));
    let s = settle(&spec, pack(&refs(&held)), &bank(&[&[SHARK, 50]]));
    assert_eq!(25, count(&s, SHARK));
    assert!(!s.manifest.deposit.contains_key(&SHARK), "the eight aboard stay");
}

#[test]
fn a_fill_band_stops_at_its_max_and_at_the_bank() {
    let ten = LoadoutSpec::of(vec![log_band(5), shark_fill(1, 3, 10)]);
    assert_eq!(10, count(&settle(&ten, pack(&[]), &logs_and_sharks(5, 50)), SHARK));
    let wide = LoadoutSpec::of(vec![log_band(5), shark_fill(1, 3, 28)]);
    assert_eq!(7, count(&settle(&wide, pack(&[]), &logs_and_sharks(5, 7)), SHARK));
}

#[test]
fn a_fill_band_gives_way_to_the_room_kept_and_to_bank_when_full() {
    let spec = LoadoutSpec::of(vec![log_band(5), shark_fill(1, 3, 28)]);
    let b = logs_and_sharks(5, 50);
    assert_eq!(22, spec.settle_at_keeping(pack(&[]), &*b, defs(), 3).projected.count(SHARK), "three slots kept");
    let full = LoadoutSpec::new(spec.requirements().to_vec(), true, false, 0, false);
    let s = settle(&full, pack(&[]), &b);
    assert_eq!(24, count(&s, SHARK), "a full pack is not accepted under bankWhenFull");
    assert!(full.satisfied_by(&*s.projected));
}

#[test]
fn a_fill_band_whose_min_does_not_fit_is_unsatisfiable() {
    let spec = LoadoutSpec::of(vec![log_band(28), shark_fill(3, 3, 28)]);
    assert!(!settle(&spec, pack(&[]), &logs_and_sharks(28, 50)).satisfiable);
}

#[test]
fn a_fill_pool_fills_by_preference_to_the_room_left() {
    let spec = LoadoutSpec::of(vec![log_band(5), Requirement::Pool(Pool::full(vec![SHARK, CAKE], 1, 3, 28, true))]);
    let s = settle(&spec, pack(&[]), &bank(&[&[SHARK, 10], &[CAKE, 50], &[item_id::LOGS, 5]]));
    assert_eq!(10, count(&s, SHARK));
    assert_eq!(15, count(&s, CAKE));
}

#[test]
fn a_fill_bands_target_is_no_part_of_the_fingerprint() {
    assert_eq!(
        LoadoutSpec::of(vec![log_band(5), shark_fill(1, 3, 28)]).fingerprint(),
        LoadoutSpec::of(vec![log_band(5), shark_fill(1, 20, 28)]).fingerprint()
    );
    assert_ne!(
        LoadoutSpec::of(vec![log_band(5), shark_fill(1, 3, 28)]).fingerprint(),
        LoadoutSpec::of(vec![log_band(5), item(SHARK, 1, 3, 28, false)]).fingerprint()
    );
}

#[test]
fn only_one_band_takes_the_room_the_rest_leave() {
    let two = std::panic::catch_unwind(|| {
        LoadoutSpec::of(vec![shark_fill(1, 3, 28), pool(&[CAKE], 0, 0, fastrsc_nav::loadout_spec::REMAINING)])
    });
    assert!(two.is_err());
}

fn sharks_and_room_for_bones() -> LoadoutSpec {
    LoadoutSpec::of(vec![item(SHARK, 0, 5, 5, false), pool(&[BONES], 0, 0, fastrsc_nav::loadout_spec::ROOM)])
}

fn joined(a: Vec<Vec<i32>>, b: Vec<Vec<i32>>) -> Vec<Vec<i32>> {
    a.into_iter().chain(b).collect()
}

#[test]
fn a_room_pool_grows_while_the_pack_has_a_slot_free() {
    let spec = sharks_and_room_for_bones();
    assert!(spec.satisfied_by(&*pack(&refs(&joined(sharks(5), bones(24))))), "one slot free");
    assert!(!spec.satisfied_by(&*pack(&refs(&joined(sharks(5), bones(25))))), "a full pack holding bones");
    assert!(spec.tolerates(BONES, 25, defs()), "no fixed ceiling on the count itself");
}

#[test]
fn a_full_pack_is_refused_only_when_the_room_pool_holds_more_than_its_target() {
    let spec =
        LoadoutSpec::of(vec![item(SHARK, 0, 30, 30, false), pool(&[BONES], 0, 0, fastrsc_nav::loadout_spec::ROOM)]);
    assert!(spec.satisfied_by(&*pack(&refs(&sharks(30)))));
}

#[test]
fn a_stop_settles_a_room_pool_to_its_target() {
    let s = settle(&sharks_and_room_for_bones(), pack(&refs(&joined(sharks(5), bones(25)))), &bank(&[]));
    assert!(s.satisfiable, "{:?}", s.manifest);
    assert_eq!(0, count(&s, BONES));
    assert_eq!(5, count(&s, SHARK));
}

#[test]
fn a_fill_band_keeps_its_own_copies_from_a_pool_that_also_names_them() {
    let spec = LoadoutSpec::new(
        vec![shark_fill(1, 25, 30), pool(&[BONES, SHARK], 0, 0, fastrsc_nav::loadout_spec::ROOM)],
        true,
        false,
        0,
        false,
    );
    let s = settle(&spec, pack(&refs(&joined(sharks(20), bones(9)))), &bank(&[&[SHARK, 5]]));
    assert!(s.satisfiable, "{:?}", s.manifest);
    assert_eq!(25, count(&s, SHARK), "the twenty aboard kept, five drawn");
    assert_eq!(0, count(&s, BONES), "the loot banked to its target");
}

#[test]
fn a_fill_band_leaves_a_pool_naming_its_item_what_the_pools_min_needs() {
    let spec = LoadoutSpec::of(vec![shark_fill(3, 3, 3), pool(&[SHARK], 2, 2, 2)]);
    let s = settle(&spec, pack(&refs(&sharks(5))), &bank(&[]));
    assert!(s.satisfiable, "{:?}", s.manifest);
    assert_eq!(5, count(&s, SHARK));
    assert!(spec.satisfied_by(&*s.projected));
}
