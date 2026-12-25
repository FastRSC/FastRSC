use std::collections::HashMap;
use std::sync::Arc;

use super::{Bank, BankSlot, ContainerKind, FrozenBank, MutableContainer, Slot, bank};

/// A bank being written slot by slot; read it through [`MutableContainer::snapshot`].
pub type MutableBank = MutableContainer<BankKind>;

pub struct BankKind;

impl MutableContainer<BankKind> {
    pub fn new() -> MutableBank {
        MutableContainer::with_kind(BankKind, bank::CAPACITY)
    }

    /// Sets the bank size, for a world whose bank is not [`bank::CAPACITY`] slots.
    pub fn set_capacity(&mut self, capacity: i32) {
        self.set_capacity_internal(capacity);
    }

    /// Applies an add the server made without sending an update, the way it adds: onto the first stack of the item
    /// that is not full, with what passes `i32::MAX` going to a new stack at the end, else as a new stack at the end.
    /// A non-positive `amount` does nothing, and so does a new stack in a bank already holding
    /// [`MutableContainer::capacity`] slots; an overflow stack is added past it.
    ///
    /// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/container/Bank.java#L44">Bank.add</a>
    pub fn added(&mut self, item_id: i32, amount: i32) {
        if amount <= 0 {
            return;
        }
        let snapshot = self.snapshot();
        let slots = snapshot.slots();
        let size = slots.len() as i32;
        for s in slots {
            if s.item() != item_id || s.amount() == i32::MAX {
                continue;
            }
            let room = i32::MAX.wrapping_sub(s.amount());
            self.set_slot(s.slot(), BankSlot::new(s.slot(), item_id, s.amount().wrapping_add(room.min(amount))));
            if amount > room {
                self.set_slot(size, BankSlot::new(size, item_id, amount - room));
            }
            return;
        }
        // https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/container/Bank.java#L77
        if size >= self.capacity() {
            return;
        }
        self.set_slot(size, BankSlot::new(size, item_id, amount));
    }
}

impl Default for MutableContainer<BankKind> {
    fn default() -> Self {
        MutableBank::new()
    }
}

impl ContainerKind for BankKind {
    type Slot = BankSlot;
    type Snapshot = dyn Bank;

    fn new_snapshot(
        &self,
        capacity: i32,
        slots: &[BankSlot],
        totals: &HashMap<i32, i64>,
        first_idx: &HashMap<i32, i32>,
    ) -> Arc<dyn Bank> {
        Arc::new(FrozenBank::new(capacity, slots, totals, first_idx))
    }

    fn reindex(&self, slot: &BankSlot, idx: i32) -> BankSlot {
        BankSlot::new(idx, slot.item, slot.amount)
    }
}
