use super::{Bank, Inventory, ItemCount, NoteForm, empty_containers};

/// An account's inventory and bank from the same moment, counted together. A form-less query counts the item itself
/// ([`NoteForm::UNNOTED`]); with a [`NoteForm`], the inventory counts that form and the bank, which holds no notes,
/// counts in full except for [`NoteForm::NOTED`].
#[derive(Clone, Copy)]
pub struct Holdings<'a> {
    inventory: &'a dyn Inventory,
    bank: &'a dyn Bank,
}

impl<'a> Holdings<'a> {
    pub fn new(inventory: &'a dyn Inventory, bank: &'a dyn Bank) -> Holdings<'a> {
        Holdings { inventory, bank }
    }

    /// `Holdings.EMPTY`: [`super::inventory::empty`] and [`super::bank::empty`].
    pub fn empty() -> Holdings<'static> {
        Holdings { inventory: &**empty_containers::INVENTORY, bank: &**empty_containers::BANK }
    }

    pub fn inventory(&self) -> &'a dyn Inventory {
        self.inventory
    }

    pub fn bank(&self) -> &'a dyn Bank {
        self.bank
    }

    pub fn count_form(&self, form: NoteForm, item_id: i32) -> i64 {
        let carried = self.inventory.count_form(form, item_id);
        if form == NoteForm::NOTED { carried } else { carried.wrapping_add(self.bank.count(item_id)) }
    }

    pub fn has_form(&self, form: NoteForm, item_id: i32) -> bool {
        self.inventory.has_form(form, item_id) || (form != NoteForm::NOTED && self.bank.has(item_id))
    }

    pub fn has_form_amount(&self, form: NoteForm, item_id: i32, amount: i64) -> bool {
        if amount <= 0 {
            return true;
        }
        let carried = self.inventory.count_form(form, item_id);
        carried >= amount || (form != NoteForm::NOTED && carried.wrapping_add(self.bank.count(item_id)) >= amount)
    }
}

impl ItemCount for Holdings<'_> {
    fn count(&self, item_id: i32) -> i64 {
        self.count_form(NoteForm::UNNOTED, item_id)
    }

    fn has(&self, item_id: i32) -> bool {
        self.has_form(NoteForm::UNNOTED, item_id)
    }

    fn has_amount(&self, item_id: i32, amount: i64) -> bool {
        self.has_form_amount(NoteForm::UNNOTED, item_id, amount)
    }
}

impl PartialEq for Holdings<'_> {
    fn eq(&self, other: &Self) -> bool {
        *self.inventory == *other.inventory && *self.bank == *other.bank
    }
}

impl Eq for Holdings<'_> {}

impl std::fmt::Debug for Holdings<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Holdings")
            .field("inventory", &self.inventory.slots())
            .field("bank", &self.bank.slots())
            .finish()
    }
}
