//! `Inventory.java`: the trait, its constants and factories, and `Inventory.Frozen` as [`FrozenInventory`].

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use fastrsc_game_data::server_data::ServerData;

use super::{Container, ImmutableContainer, InventorySlot, ItemCount, MutableInventory, NoteForm, Slot};

/// The pack slots of every inventory.
///
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/container/Inventory.java#L30">Inventory.MAX_SIZE</a>
pub const CAPACITY: i32 = 30;

/// `Inventory.empty()`.
pub fn empty() -> Arc<dyn Inventory> {
    super::empty_containers::INVENTORY.clone()
}

pub fn of(slots: &[InventorySlot]) -> Arc<dyn Inventory> {
    of_worn_off_pack(slots, false)
}

/// A frozen inventory of `slots`, which must be in slot order.
pub fn of_worn_off_pack(slots: &[InventorySlot], worn_off_pack: bool) -> Arc<dyn Inventory> {
    if slots.is_empty() {
        return if worn_off_pack { super::empty_containers::INVENTORY_WORN_OFF_PACK.clone() } else { empty() };
    }
    let mut m = MutableInventory::with_worn_off_pack(worn_off_pack);
    m.set_all(slots);
    m.snapshot()
}

/// What an account carries, worn items included as slots flagged [`InventorySlot::equipped`]. On a world with an
/// equipment tab the worn items are listed too but take no pack slot ([`Inventory::worn_off_pack`]), so count room
/// with [`Container::used_slots`], not `slots().len()`.
///
/// A bank note shares its item's id and differs only by the slot's [`InventorySlot::noted`] flag. Every per-item query
/// without a [`NoteForm`] counts the item itself ([`NoteForm::UNNOTED`]); [`NoteForm::BOTH`] counts notes too.
///
/// An implementation answers [`ItemCount::count`], [`ItemCount::has`] and [`Container::index_of`] in
/// [`NoteForm::UNNOTED`], and [`Container::used_slots`] and [`Container::new_slots_for`] with this module's
/// [`used_slots`] and [`new_slots_for`]: the Java's `Inventory` overrides those `Container` defaults.
pub trait Inventory: Container<InventorySlot> {
    /// Whether worn slots take no pack slot, as on a world with an equipment tab. When false, a worn item keeps its
    /// pack slot.
    fn worn_off_pack(&self) -> bool {
        false
    }

    fn takes_pack_slot(&self, slot: &InventorySlot) -> bool {
        !(slot.equipped && self.worn_off_pack())
    }

    /// How much of `item_id` is held in `form`, worn copies included.
    fn count_form(&self, form: NoteForm, item_id: i32) -> i64;

    fn has_form(&self, form: NoteForm, item_id: i32) -> bool {
        self.count_form(form, item_id) > 0
    }

    fn count_any_form(&self, form: NoteForm, ids: &[i32]) -> i64 {
        let mut total = 0i64;
        for &id in ids {
            total = total.wrapping_add(self.count_form(form, id));
        }
        total
    }

    /// The lowest slot index holding `item_id` in `form`, or `-1`.
    fn index_of_form(&self, form: NoteForm, item_id: i32) -> i32;

    /// The lowest-index slot holding any of `ids` in `form`, or none.
    fn first_of_form(&self, form: NoteForm, ids: &[i32]) -> Option<&InventorySlot> {
        let mut at = i32::MAX;
        for &id in ids {
            let i = self.index_of_form(form, id);
            if i >= 0 && i < at {
                at = i;
            }
        }
        if at == i32::MAX { None } else { self.slot(at) }
    }

    /// The first slot holding `item_id` in `form` that is not worn, or none.
    fn first_loose_form(&self, form: NoteForm, item_id: i32) -> Option<&InventorySlot> {
        self.slots().iter().find(|s| s.item == item_id && form.admits_slot(s) && !s.equipped)
    }

    fn first_loose(&self, item_id: i32) -> Option<&InventorySlot> {
        self.first_loose_form(NoteForm::UNNOTED, item_id)
    }

    /// How much of `item_id` in `form` takes pack slots: worn copies off the pack excluded.
    fn pack_count_form(&self, form: NoteForm, item_id: i32) -> i64 {
        if self.worn_off_pack() { self.unequipped_count_form(form, item_id) } else { self.count_form(form, item_id) }
    }

    fn pack_count(&self, item_id: i32) -> i64 {
        self.pack_count_form(NoteForm::UNNOTED, item_id)
    }

    /// How much of `item_id` is worn; a worn copy is never a note.
    fn equipped_count(&self, item_id: i32) -> i64;

    /// The slots receiving `plan` (item id to amount) in a trade would newly occupy. An item that rides as notes
    /// (`ServerData::rides_as_notes`) takes one slot, or none when its notes are already held; the rest are counted
    /// as [`Container::new_slots_for_basket`] does.
    fn trade_slots_for(&self, defs: &ServerData, plan: &HashMap<i32, i64>) -> i64 {
        let mut slots = 0i64;
        let mut plain: Option<HashMap<i32, i64>> = None;
        for (&id, &amount) in plan {
            if amount <= 0 {
                continue;
            }
            if defs.rides_as_notes(id) {
                slots += if self.has_form(NoteForm::NOTED, id) { 0 } else { 1 };
            } else {
                plain.get_or_insert_with(HashMap::new).insert(id, amount);
            }
        }
        match plain {
            None => slots,
            Some(plain) => slots.wrapping_add(self.new_slots_for_basket(defs, &plain)),
        }
    }

    /// How much of `item_id` in `form` is held but not worn.
    fn unequipped_count_form(&self, form: NoteForm, item_id: i32) -> i64 {
        let worn = if form == NoteForm::NOTED { 0 } else { self.equipped_count(item_id) };
        0.max(self.count_form(form, item_id).wrapping_sub(worn))
    }

    fn unequipped_count(&self, item_id: i32) -> i64 {
        self.unequipped_count_form(NoteForm::UNNOTED, item_id)
    }

    fn is_equipped(&self, item_id: i32) -> bool {
        self.equipped_count(item_id) > 0
    }
}

/// `Inventory.usedSlots()`, the default every implementation's [`Container::used_slots`] answers with.
pub fn used_slots(inv: &(impl Inventory + ?Sized)) -> i32 {
    let all = inv.slots();
    if !inv.worn_off_pack() {
        return all.len() as i32;
    }
    all.iter().filter(|s| !s.equipped).count() as i32
}

/// `Inventory.newSlotsFor(ServerData, int, long)`, the default every implementation's [`Container::new_slots_for`]
/// answers with.
pub fn new_slots_for(inv: &(impl Inventory + ?Sized), defs: &ServerData, item_id: i32, count: i64) -> i64 {
    if count <= 0 {
        return 0;
    }
    if !defs.is_stackable(item_id) {
        return count;
    }
    if inv.pack_count(item_id) > 0 { 0 } else { 1 }
}

impl PartialEq for dyn Inventory + '_ {
    fn eq(&self, other: &Self) -> bool {
        super::equal(self, other)
    }
}

impl Eq for dyn Inventory + '_ {}

/// `Inventory.Frozen`.
#[derive(Clone, Debug)]
pub struct FrozenInventory {
    base: ImmutableContainer<InventorySlot>,
    equipped_totals: HashMap<i32, i64>,
    noted_totals: HashMap<i32, i64>,
    worn_off_pack: bool,
    pack_slots: i32,
}

impl FrozenInventory {
    pub(crate) fn new(
        capacity: i32,
        slots: &[InventorySlot],
        totals: &HashMap<i32, i64>,
        first_idx: &HashMap<i32, i32>,
        worn_off_pack: bool,
    ) -> FrozenInventory {
        let base = ImmutableContainer::new(capacity, slots, totals, first_idx);
        let mut worn = HashMap::new();
        let mut notes = HashMap::new();
        let mut off_pack = 0i32;
        for s in slots {
            if s.noted {
                let n: &mut i64 = notes.entry(s.item).or_default();
                *n = n.wrapping_add(i64::from(s.amount));
            }
            if s.equipped {
                off_pack += 1;
                let n: &mut i64 = worn.entry(s.item).or_default();
                *n = n.wrapping_add(i64::from(s.amount));
            }
        }
        FrozenInventory {
            base,
            equipped_totals: worn,
            noted_totals: notes,
            worn_off_pack,
            pack_slots: slots.len() as i32 - if worn_off_pack { off_pack } else { 0 },
        }
    }

    fn noted_total(&self, item_id: i32) -> i64 {
        self.noted_totals.get(&item_id).copied().unwrap_or(0)
    }
}

impl ItemCount for FrozenInventory {
    fn count(&self, item_id: i32) -> i64 {
        self.count_form(NoteForm::UNNOTED, item_id)
    }

    fn has(&self, item_id: i32) -> bool {
        self.has_form(NoteForm::UNNOTED, item_id)
    }
}

impl Container<InventorySlot> for FrozenInventory {
    fn capacity(&self) -> i32 {
        self.base.capacity()
    }

    fn slots(&self) -> &[InventorySlot] {
        self.base.slots()
    }

    fn index_of(&self, item_id: i32) -> i32 {
        self.index_of_form(NoteForm::UNNOTED, item_id)
    }

    fn item_ids(&self) -> &BTreeSet<i32> {
        self.base.item_ids()
    }

    fn used_slots(&self) -> i32 {
        self.pack_slots
    }

    fn slot(&self, idx: i32) -> Option<&InventorySlot> {
        self.base.slot(idx)
    }

    fn new_slots_for(&self, defs: &ServerData, item_id: i32, count: i64) -> i64 {
        new_slots_for(self, defs, item_id, count)
    }
}

impl Inventory for FrozenInventory {
    fn worn_off_pack(&self) -> bool {
        self.worn_off_pack
    }

    fn count_form(&self, form: NoteForm, item_id: i32) -> i64 {
        match form {
            NoteForm::BOTH => self.base.count(item_id),
            NoteForm::NOTED => self.noted_total(item_id),
            NoteForm::UNNOTED => self.base.count(item_id).wrapping_sub(self.noted_total(item_id)),
        }
    }

    fn index_of_form(&self, form: NoteForm, item_id: i32) -> i32 {
        let first = self.base.index_of(item_id);
        if form == NoteForm::BOTH || first < 0 {
            return first;
        }
        if self.noted_total(item_id) == 0 {
            return if form == NoteForm::NOTED { -1 } else { first };
        }
        let all = self.slots();
        for (i, s) in all.iter().enumerate().skip(first as usize) {
            if s.item() == item_id && form.admits_slot(s) {
                return i as i32;
            }
        }
        -1
    }

    fn equipped_count(&self, item_id: i32) -> i64 {
        self.equipped_totals.get(&item_id).copied().unwrap_or(0)
    }
}

impl PartialEq for FrozenInventory {
    fn eq(&self, other: &Self) -> bool {
        super::equal(self, other)
    }
}

impl Eq for FrozenInventory {}

impl std::hash::Hash for FrozenInventory {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        super::hash(self, state);
    }
}
