use super::Slot;

/// An inventory slot. `equipped` marks a worn item; `noted` marks a bank note of `item`, which carries the item's own
/// id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InventorySlot {
    pub slot: i32,
    pub item: i32,
    pub amount: i32,
    pub equipped: bool,
    pub noted: bool,
}

impl InventorySlot {
    pub const fn new(slot: i32, item: i32, amount: i32, equipped: bool, noted: bool) -> InventorySlot {
        InventorySlot { slot, item, amount, equipped, noted }
    }

    /// The four-argument constructor: not a note.
    pub const fn unnoted(slot: i32, item: i32, amount: i32, equipped: bool) -> InventorySlot {
        InventorySlot::new(slot, item, amount, equipped, false)
    }

    pub fn equipped(&self) -> bool {
        self.equipped
    }

    pub fn noted(&self) -> bool {
        self.noted
    }
}

impl Slot for InventorySlot {
    fn slot(&self) -> i32 {
        self.slot
    }

    fn item(&self) -> i32 {
        self.item
    }

    fn amount(&self) -> i32 {
        self.amount
    }
}
