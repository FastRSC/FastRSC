//! `Packs`: views of a pack as a bank stop, a wear or a fare leaves it, read through without copying it.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use fastrsc_account_data::container::{DelegatingInventory, Inventory, InventoryDelegation, NoteForm};
use fastrsc_account_data::eligibility::Held;
use fastrsc_game_data::server_data::ServerData;

use crate::loadout_spec::{Manifest, Pack};

/// `pack` as `manifest` leaves it; `pack` itself when the manifest does nothing.
pub fn apply<'a>(pack: Pack<'a>, manifest: &Manifest, defs: &'a ServerData) -> Pack<'a> {
    if manifest.is_empty() {
        return pack;
    }
    let lower: HashMap<i32, i64> = manifest.deposit.iter().map(|(&k, &v)| (k, v)).collect();
    let raise: HashMap<i32, i64> = manifest.withdraw.iter().map(|(&k, &v)| (k, v)).collect();
    let notes: HashMap<i32, i64> = manifest.notes.iter().map(|(&k, &v)| (k, v)).collect();
    let mut moved: BTreeSet<i32> = lower.keys().copied().collect();
    moved.extend(raise.keys().copied());
    moved.extend(notes.keys().copied());
    let equips = manifest.equip.clone();
    shared(DelegatingInventory::new(defs, Applied { pack, lower, raise, notes, moved, equips }))
}

/// `pack` with every item of `wears` it holds put on; `pack` itself when it already wears them.
pub fn wear<'a>(pack: Pack<'a>, wears: &BTreeSet<i32>, defs: &'a ServerData) -> Pack<'a> {
    for &id in wears {
        if pack.count(id) > 0 && pack.equipped_count(id) == 0 {
            return shared(DelegatingInventory::new(defs, Worn { pack, wears: wears.clone() }));
        }
    }
    pack
}

/// `pack` less `fare`.
pub fn consume<'a>(pack: Pack<'a>, fare: &[(i32, i64)], defs: &'a ServerData) -> Pack<'a> {
    adjust(pack, &[], fare, defs)
}

/// `pack` with `grants` added and `debits` taken; ids below 0 are left out.
pub fn adjust<'a>(pack: Pack<'a>, grants: &[(i32, i64)], debits: &[(i32, i64)], defs: &'a ServerData) -> Pack<'a> {
    let g = grants.iter().filter(|(id, _)| *id >= 0);
    let d = debits.iter().filter(|(id, _)| *id >= 0);
    if g.clone().next().is_none() && d.clone().next().is_none() {
        return pack;
    }
    let mut net: HashMap<i32, i64> = HashMap::new();
    for &(id, count) in g {
        *net.entry(id).or_insert(0) += count;
    }
    for &(id, count) in d {
        *net.entry(id).or_insert(0) -= count;
    }
    let ids = net.keys().copied().collect();
    shared(DelegatingInventory::new(defs, Adjusted { pack, net, ids }))
}

fn shared<'a, D: InventoryDelegation + 'a>(view: DelegatingInventory<'a, D>) -> Pack<'a> {
    let arc: Arc<dyn Inventory + 'a> = Arc::new(view);
    Held::Shared(arc)
}

struct Applied<'a> {
    pack: Pack<'a>,
    lower: HashMap<i32, i64>,
    raise: HashMap<i32, i64>,
    notes: HashMap<i32, i64>,
    moved: BTreeSet<i32>,
    equips: BTreeSet<i32>,
}

impl InventoryDelegation for Applied<'_> {
    fn delegate(&self) -> &dyn Inventory {
        &*self.pack
    }

    fn adjustment(&self, item_id: i32) -> i64 {
        // Deposit and withdraw targets count the item itself, notes targets its notes.
        let noted = self.pack.count_form(NoteForm::NOTED, item_id);
        let count = self.pack.count_form(NoteForm::UNNOTED, item_id);
        let mut adj = 0;
        if let Some(&lo) = self.lower.get(&item_id)
            && count > lo
        {
            adj = lo - count;
        }
        if let Some(&hi) = self.raise.get(&item_id)
            && count < hi
        {
            adj = hi - count;
        }
        if let Some(&n) = self.notes.get(&item_id) {
            adj += n - noted;
        }
        adj
    }

    fn noted_of(&self, item_id: i32) -> i64 {
        if let Some(&n) = self.notes.get(&item_id) {
            return n;
        }
        let noted = if self.moved.contains(&item_id) { self.pack.count_form(NoteForm::NOTED, item_id) } else { 0 };
        if noted > 0 { noted } else { -1 }
    }

    fn adjusted_ids(&self) -> &BTreeSet<i32> {
        &self.moved
    }

    fn adjusts(&self) -> bool {
        !self.moved.is_empty()
    }

    fn worn_ids(&self) -> &BTreeSet<i32> {
        &self.equips
    }
}

struct Worn<'a> {
    pack: Pack<'a>,
    wears: BTreeSet<i32>,
}

impl InventoryDelegation for Worn<'_> {
    fn delegate(&self) -> &dyn Inventory {
        &*self.pack
    }

    fn adjustment(&self, _item_id: i32) -> i64 {
        0
    }

    fn adjusts(&self) -> bool {
        false
    }

    fn worn_ids(&self) -> &BTreeSet<i32> {
        &self.wears
    }
}

struct Adjusted<'a> {
    pack: Pack<'a>,
    net: HashMap<i32, i64>,
    ids: BTreeSet<i32>,
}

impl InventoryDelegation for Adjusted<'_> {
    fn delegate(&self) -> &dyn Inventory {
        &*self.pack
    }

    fn adjustment(&self, item_id: i32) -> i64 {
        self.net.get(&item_id).copied().unwrap_or(0)
    }

    fn noted_of(&self, item_id: i32) -> i64 {
        let noted = if self.ids.contains(&item_id) { self.pack.count_form(NoteForm::NOTED, item_id) } else { 0 };
        // A grant or a debit moves the item itself; its notes go only once it is gone.
        if noted > 0 {
            noted.min(0.max(self.pack.count_form(NoteForm::BOTH, item_id) + self.adjustment(item_id)))
        } else {
            -1
        }
    }

    fn adjusted_ids(&self) -> &BTreeSet<i32> {
        &self.ids
    }

    fn adjusts(&self) -> bool {
        true
    }
}
