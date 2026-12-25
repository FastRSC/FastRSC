use super::Slot;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BankSlot {
    pub slot: i32,
    pub item: i32,
    pub amount: i32,
}

impl BankSlot {
    pub const fn new(slot: i32, item: i32, amount: i32) -> BankSlot {
        BankSlot { slot, item, amount }
    }
}

impl Slot for BankSlot {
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
