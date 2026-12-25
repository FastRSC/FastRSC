//! `openrsc.bot.api.container`: banks and inventories. [`Container`] is `Container.java`; each other file is the
//! Java file of its name.
//!
//! A frozen container is shared as an `Arc`: [`MutableInventory::snapshot`], [`inventory::of`] and their bank
//! counterparts hand out `Arc<dyn Inventory>` and `Arc<dyn Bank>`, as the Java hands out the interface.

pub mod bank;
mod bank_slot;
mod delegating_container;
mod delegating_inventory;
mod empty_containers;
mod holdings;
mod immutable_container;
pub mod inventory;
mod inventory_slot;
mod item_count;
mod mutable_bank;
mod mutable_container;
mod mutable_inventory;
mod note_form;
mod slot;

use std::collections::{BTreeSet, HashMap};

use fastrsc_game_data::server_data::ServerData;

pub use bank::{Bank, FrozenBank};
pub use bank_slot::BankSlot;
pub use delegating_container::DelegatingContainer;
pub use delegating_inventory::{DelegatingInventory, InventoryDelegation};
pub use holdings::Holdings;
pub use immutable_container::ImmutableContainer;
pub use inventory::{FrozenInventory, Inventory};
pub use inventory_slot::InventorySlot;
pub use item_count::{ItemCount, to_int};
pub use mutable_bank::{BankKind, MutableBank};
pub use mutable_container::{ContainerKind, MutableContainer};
pub use mutable_inventory::{InventoryKind, MutableInventory};
pub use note_form::NoteForm;
pub use slot::Slot;

/// The empty id set the hooks of a view answer by default.
pub(crate) static NO_IDS: BTreeSet<i32> = BTreeSet::new();

/// The slots of a bank or an inventory. Item ids are the server's raw catalog ids.
///
/// The instances [`MutableContainer::snapshot`] and the `of` factories build are immutable, so they may be read from
/// any thread and kept. A [`DelegatingInventory`] view is only as stable as the container it reads through. Two
/// containers are equal when their capacities and slot lists are, whichever implementation backs them.
///
/// An [`Inventory`]'s per-item queries leave bank notes out unless a [`NoteForm`] asks for them.
pub trait Container<S: Slot>: ItemCount {
    /// The number of slots, occupied or not; [`Container::used_slots`] is how many are occupied.
    fn capacity(&self) -> i32;

    /// The occupied slots, in index order, with no gaps: each entry's [`Slot::slot`] is its position. An
    /// [`Inventory`] whose worn items sit off the pack lists those too, so this can hold more entries than
    /// [`Container::used_slots`].
    fn slots(&self) -> &[S];

    /// The lowest slot index holding `item_id`, or `-1`.
    fn index_of(&self, item_id: i32) -> i32;

    /// The distinct ids held, read-only; in ascending order, which no reader may rely on.
    fn item_ids(&self) -> &BTreeSet<i32>;

    /// The occupied slots that count against [`Container::capacity`].
    fn used_slots(&self) -> i32 {
        self.slots().len() as i32
    }

    /// Free slots; never negative, even when more slots are used than the capacity allows.
    fn empty_slots(&self) -> i32 {
        0.max(self.capacity().wrapping_sub(self.used_slots()))
    }

    fn is_empty(&self) -> bool {
        self.slots().is_empty()
    }

    fn is_full(&self) -> bool {
        self.used_slots() >= self.capacity()
    }

    /// The slot at `idx`, or none when it is out of range.
    fn slot(&self, idx: i32) -> Option<&S> {
        usize::try_from(idx).ok().and_then(|i| self.slots().get(i))
    }

    /// Whether `count` more of `item_id` fit in the free slots.
    fn has_space_for(&self, defs: &ServerData, item_id: i32, count: i64) -> bool {
        self.new_slots_for(defs, item_id, count) <= i64::from(self.empty_slots())
    }

    /// The slots that adding `count` of `item_id` would newly occupy. Here every id stacks, as in a bank: none when the
    /// id is already held, else one. [`Inventory`] counts a slot per unit of an item that does not stack.
    fn new_slots_for(&self, defs: &ServerData, item_id: i32, count: i64) -> i64 {
        let _ = defs;
        if count <= 0 {
            return 0;
        }
        if self.has(item_id) { 0 } else { 1 }
    }

    /// The slots that adding all of `basket` (item id to amount) at once would newly occupy.
    fn new_slots_for_basket(&self, defs: &ServerData, basket: &HashMap<i32, i64>) -> i64 {
        let mut slots = 0i64;
        for (&id, &count) in basket {
            slots = slots.wrapping_add(self.new_slots_for(defs, id, count));
        }
        slots
    }

    /// The amount held summed over `ids`; an id listed twice is counted twice.
    fn count_any(&self, ids: &[i32]) -> i64 {
        let mut total = 0i64;
        for &id in ids {
            total = total.wrapping_add(self.count(id));
        }
        total
    }

    /// The lowest-index slot holding any of `ids`, or none.
    fn first_of(&self, ids: &[i32]) -> Option<&S> {
        let mut at = i32::MAX;
        for &id in ids {
            let i = self.index_of(id);
            if i >= 0 && i < at {
                at = i;
            }
        }
        if at == i32::MAX { None } else { self.slot(at) }
    }
}

/// `equals` of two containers: their capacities and slot lists.
pub(crate) fn equal<S: Slot>(a: &(impl Container<S> + ?Sized), b: &(impl Container<S> + ?Sized)) -> bool {
    a.capacity() == b.capacity() && a.slots() == b.slots()
}

/// `hashCode` of a container: `31 * capacity + slots.hashCode()`, as Rust hashes them.
pub(crate) fn hash<S: Slot, H: std::hash::Hasher>(c: &(impl Container<S> + ?Sized), state: &mut H) {
    use std::hash::Hash;
    c.capacity().hash(state);
    c.slots().hash(state);
}
