use std::collections::HashMap;
use std::sync::Arc;

use super::{ContainerKind, FrozenInventory, Inventory, InventorySlot, MutableContainer, inventory};

/// An inventory being written slot by slot; read it through [`MutableContainer::snapshot`].
pub type MutableInventory = MutableContainer<InventoryKind>;

/// What a [`MutableInventory`]'s snapshots answer for [`Inventory::worn_off_pack`].
pub struct InventoryKind {
    worn_off_pack: bool,
}

impl MutableContainer<InventoryKind> {
    pub fn new() -> MutableInventory {
        MutableInventory::with_worn_off_pack(false)
    }

    /// An empty inventory whose snapshots answer `worn_off_pack`; see [`Inventory::worn_off_pack`].
    pub fn with_worn_off_pack(worn_off_pack: bool) -> MutableInventory {
        MutableContainer::with_kind(InventoryKind { worn_off_pack }, inventory::CAPACITY)
    }
}

impl Default for MutableContainer<InventoryKind> {
    fn default() -> Self {
        MutableInventory::new()
    }
}

impl ContainerKind for InventoryKind {
    type Slot = InventorySlot;
    type Snapshot = dyn Inventory;

    fn new_snapshot(
        &self,
        capacity: i32,
        slots: &[InventorySlot],
        totals: &HashMap<i32, i64>,
        first_idx: &HashMap<i32, i32>,
    ) -> Arc<dyn Inventory> {
        Arc::new(FrozenInventory::new(capacity, slots, totals, first_idx, self.worn_off_pack))
    }

    fn reindex(&self, slot: &InventorySlot, idx: i32) -> InventorySlot {
        InventorySlot::new(idx, slot.item, slot.amount, slot.equipped, slot.noted)
    }
}
