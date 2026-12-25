use std::collections::{BTreeSet, HashSet};
use std::sync::OnceLock;

use fastrsc_game_data::server_data::ServerData;

use super::{Container, DelegatingContainer, Inventory, InventorySlot, ItemCount, NO_IDS, NoteForm, inventory};

/// The Java subclass's half of a [`DelegatingInventory`]: the delegate and the adjustment, and optionally the ids
/// worn ([`InventoryDelegation::worn_ids`]) and an id's notes ([`InventoryDelegation::noted_of`]).
pub trait InventoryDelegation: Send + Sync {
    /// The inventory read through.
    fn delegate(&self) -> &dyn Inventory;

    /// The signed change to `item_id`'s amount: negative spends, positive grants.
    fn adjustment(&self, item_id: i32) -> i64;

    /// Every id [`InventoryDelegation::adjustment`] may be non-zero for; see
    /// [`DelegatingContainer::adjusted_ids`].
    fn adjusted_ids(&self) -> &BTreeSet<i32> {
        &NO_IDS
    }

    /// Whether any id is adjusted; override when that is cheaper to answer than building the set.
    fn adjusts(&self) -> bool {
        !self.adjusted_ids().is_empty()
    }

    /// Ids this view wears that the delegate may not. The first slot of each reads as worn, and
    /// [`Inventory::equipped_count`] counts one of it, or the whole stack of a stackable. With worn slots off the
    /// pack, what such a wear displaces (`ServerData::displaces`) reads as unworn.
    fn worn_ids(&self) -> &BTreeSet<i32> {
        &NO_IDS
    }

    /// How much of `item_id` this view holds as notes, or `-1` to keep the delegate's layout. An id answered for
    /// reads as unnoted slots for the rest of its amount and one noted stack.
    fn noted_of(&self, item_id: i32) -> i64 {
        let _ = item_id;
        -1
    }
}

/// An [`Inventory`] that reads through to another with a per-item adjustment, without changing it. Its
/// [`InventoryDelegation`] supplies the delegate and the adjustment, and may also put items on the body or decide an
/// id's notes; otherwise worn and noted state is the delegate's. An item that does not stack takes one slot per unit.
///
/// Worn slots sit off the pack when the delegate's do or the world has an equipment tab.
///
/// The slots and ids are built on their first read and kept, so the delegation must answer the same on every read.
pub struct DelegatingInventory<'a, D> {
    server_data: &'a ServerData,
    delegation: D,
    slots: OnceLock<Option<Vec<InventorySlot>>>,
    item_ids: OnceLock<Option<BTreeSet<i32>>>,
}

impl<'a, D: InventoryDelegation> DelegatingInventory<'a, D> {
    pub fn new(server_data: &'a ServerData, delegation: D) -> DelegatingInventory<'a, D> {
        DelegatingInventory { server_data, delegation, slots: OnceLock::new(), item_ids: OnceLock::new() }
    }

    pub fn server_data(&self) -> &'a ServerData {
        self.server_data
    }

    pub fn delegation(&self) -> &D {
        &self.delegation
    }

    fn worn_ids(&self) -> &BTreeSet<i32> {
        self.delegation.worn_ids()
    }

    fn noted(&self, item_id: i32) -> i64 {
        let own = self.delegation.noted_of(item_id);
        if own >= 0 {
            return own;
        }
        let base = self.delegate().count_form(NoteForm::NOTED, item_id);
        if base <= 0 || !self.adjusted_ids().contains(&item_id) {
            return base;
        }
        let mut n = 0i64;
        for s in self.slots() {
            if s.noted && s.item == item_id {
                n = n.wrapping_add(i64::from(s.amount));
            }
        }
        n
    }

    fn stripped_by_a_wear(&self, item_id: i32) -> bool {
        let worn = self.worn_ids();
        if worn.is_empty() || worn.contains(&item_id) || !self.worn_off_pack() {
            return false;
        }
        for &put in worn {
            if self.total(put) > 0 && self.server_data.displaces(put, item_id) {
                return true;
            }
        }
        false
    }

    /// `DelegatingInventory.slots()`: `None` for the delegate's own.
    fn build_slots(&self) -> Option<Vec<InventorySlot>> {
        let base_owned = self.delegating_slots();
        let worn = self.worn_ids();
        if worn.is_empty() {
            return base_owned;
        }
        let base: &[InventorySlot] = match &base_owned {
            Some(v) => v,
            None => self.delegate().slots(),
        };
        let mut done: HashSet<i32> = HashSet::new();
        for s in base {
            if s.equipped {
                done.insert(s.item);
            }
        }
        let mut out: Option<Vec<InventorySlot>> = None;
        for (i, s) in base.iter().enumerate() {
            let id = s.item;
            if !worn.contains(&id) || !done.insert(id) {
                continue;
            }
            out.get_or_insert_with(|| base.to_vec())[i] = InventorySlot::new(s.slot, s.item, s.amount, true, s.noted);
        }
        if let Some(out) = &mut out
            && self.worn_off_pack()
        {
            for s in out.iter_mut() {
                if s.equipped && self.stripped_by_a_wear(s.item) {
                    *s = InventorySlot::new(s.slot, s.item, s.amount, false, s.noted);
                }
            }
        }
        match out {
            None => base_owned,
            Some(out) => Some(out),
        }
    }

    fn place_form(&self, out: &mut Vec<InventorySlot>, template: Option<&InventorySlot>, item_id: i32, total: i64) {
        let worn = if self.worn_off_pack() { total.min(self.delegate().equipped_count(item_id)) } else { 0 };
        if worn <= 0 && (template.is_none_or(|t| !t.equipped) || !self.worn_off_pack()) {
            self.place(out, template, item_id, total);
            return;
        }
        let noted = template.is_some_and(|t| t.noted);
        if total - worn > 0 {
            self.place(out, Some(&InventorySlot::new(0, item_id, 1, false, noted)), item_id, total - worn);
        }
        if worn > 0 {
            self.place(out, Some(&InventorySlot::new(0, item_id, 1, true, false)), item_id, worn);
        }
    }
}

impl<D: InventoryDelegation> DelegatingContainer<InventorySlot> for DelegatingInventory<'_, D> {
    type Delegate<'s>
        = dyn Inventory + 's
    where
        Self: 's;

    fn delegate(&self) -> &(dyn Inventory + '_) {
        self.delegation.delegate()
    }

    fn adjustment(&self, item_id: i32) -> i64 {
        self.delegation.adjustment(item_id)
    }

    fn adjusted_ids(&self) -> &BTreeSet<i32> {
        self.delegation.adjusted_ids()
    }

    fn adjusts(&self) -> bool {
        self.delegation.adjusts()
    }

    fn delegate_total(&self, item_id: i32) -> i64 {
        self.delegate().count_form(NoteForm::BOTH, item_id)
    }

    fn place_adjusted(&self, out: &mut Vec<InventorySlot>, template: Option<&InventorySlot>, item_id: i32, total: i64) {
        let noted = self.delegation.noted_of(item_id);
        if noted < 0 {
            self.place_form(out, template, item_id, total);
            return;
        }
        let mut plain = template.filter(|t| !t.noted).copied();
        if plain.is_none() {
            plain = self.delegate().slots().iter().find(|s| s.item == item_id && !s.noted).copied();
        }
        if total - noted > 0 {
            self.place_form(out, plain.as_ref(), item_id, total - noted);
        }
        if noted > 0 {
            out.push(InventorySlot::new(out.len() as i32, item_id, noted.min(i64::from(i32::MAX)) as i32, false, true));
        }
    }

    fn with_amount(&self, slot: &InventorySlot, idx: i32, amount: i32) -> InventorySlot {
        InventorySlot::new(idx, slot.item, amount, slot.equipped, slot.noted)
    }

    fn granted(&self, idx: i32, item_id: i32, amount: i32) -> InventorySlot {
        InventorySlot::new(idx, item_id, amount, false, false)
    }

    fn place(&self, out: &mut Vec<InventorySlot>, template: Option<&InventorySlot>, item_id: i32, total: i64) {
        if self.server_data.is_stackable(item_id) || template.is_some_and(|t| t.noted) {
            let amount = total.min(i64::from(i32::MAX)) as i32;
            let idx = out.len() as i32;
            out.push(match template {
                None => self.granted(idx, item_id, amount),
                Some(t) => self.with_amount(t, idx, amount),
            });
            return;
        }
        let mut c = 0i64;
        while c < total {
            let idx = out.len() as i32;
            out.push(match template {
                None => self.granted(idx, item_id, 1),
                Some(t) => self.with_amount(t, idx, 1),
            });
            c += 1;
        }
    }
}

impl<D: InventoryDelegation> ItemCount for DelegatingInventory<'_, D> {
    fn count(&self, item_id: i32) -> i64 {
        self.count_form(NoteForm::UNNOTED, item_id)
    }

    fn has(&self, item_id: i32) -> bool {
        self.has_form(NoteForm::UNNOTED, item_id)
    }
}

impl<D: InventoryDelegation> Container<InventorySlot> for DelegatingInventory<'_, D> {
    fn capacity(&self) -> i32 {
        self.delegating_capacity()
    }

    fn slots(&self) -> &[InventorySlot] {
        match self.slots.get_or_init(|| self.build_slots()) {
            Some(own) => own,
            None => self.delegate().slots(),
        }
    }

    fn index_of(&self, item_id: i32) -> i32 {
        self.index_of_form(NoteForm::UNNOTED, item_id)
    }

    fn item_ids(&self) -> &BTreeSet<i32> {
        match self.item_ids.get_or_init(|| self.delegating_item_ids()) {
            Some(own) => own,
            None => self.delegate().item_ids(),
        }
    }

    fn used_slots(&self) -> i32 {
        inventory::used_slots(self)
    }

    fn new_slots_for(&self, defs: &ServerData, item_id: i32, count: i64) -> i64 {
        inventory::new_slots_for(self, defs, item_id, count)
    }
}

impl<D: InventoryDelegation> Inventory for DelegatingInventory<'_, D> {
    fn worn_off_pack(&self) -> bool {
        self.delegate().worn_off_pack() || self.server_data.world().rules().equipment_tab
    }

    fn count_form(&self, form: NoteForm, item_id: i32) -> i64 {
        match form {
            NoteForm::BOTH => self.total(item_id),
            NoteForm::NOTED => self.noted(item_id),
            NoteForm::UNNOTED => self.total(item_id).wrapping_sub(self.noted(item_id)),
        }
    }

    fn index_of_form(&self, form: NoteForm, item_id: i32) -> i32 {
        if !self.adjusts() {
            return self.delegate().index_of_form(form, item_id);
        }
        self.slots().iter().position(|s| s.item == item_id && form.admits_slot(s)).map_or(-1, |i| i as i32)
    }

    fn equipped_count(&self, item_id: i32) -> i64 {
        let base = self.delegate().equipped_count(item_id);
        let total = self.total(item_id);
        if base > 0 {
            return if self.stripped_by_a_wear(item_id) { 0 } else { base.min(total) };
        }
        if total <= 0 || !self.worn_ids().contains(&item_id) {
            return 0;
        }
        if self.server_data.is_stackable(item_id) { total } else { 1 }
    }
}

impl<D: InventoryDelegation> PartialEq for DelegatingInventory<'_, D> {
    fn eq(&self, other: &Self) -> bool {
        super::equal(self, other)
    }
}

impl<D: InventoryDelegation> Eq for DelegatingInventory<'_, D> {}

impl<D: InventoryDelegation> std::hash::Hash for DelegatingInventory<'_, D> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        super::hash(self, state);
    }
}
