//! An item a player carries, wears or banks.

use super::item_list::Counts;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// An item object, as upstream's references share it: an inventory slot, a trade offer and a waiting drop may all
/// name one item, and two handles are the same item exactly when [`Rc::ptr_eq`] says so.
pub type ItemRef = Rc<Item>;

/// An item a player carries, wears or banks: catalog id, amount, noted, wielded. Its fields are read in place and
/// written only through the setters, which count the change in the [`super::ItemList`] that holds it.
#[derive(Debug)]
pub struct Item {
    /// Changed in place only by an admin's `::swapitem` (`ItemStatus.setCatalogId`, ItemStatus.java:22-24).
    id: Cell<i32>,
    amount: Cell<i32>,
    noted: Cell<bool>,
    wielded: Cell<bool>,
    /// The inventory or bank that holds it, its last taker while more than one does; none while none does.
    pub(super) list: RefCell<Option<Rc<Counts>>>,
    /// The slots of lists that hold it.
    pub(super) held: Cell<i32>,
}

impl Item {
    pub fn new(id: i32, amount: i32, noted: bool, wielded: bool) -> ItemRef {
        Rc::new(Item {
            id: Cell::new(id),
            amount: Cell::new(amount),
            noted: Cell::new(noted),
            wielded: Cell::new(wielded),
            list: RefCell::new(None),
            held: Cell::new(0),
        })
    }

    pub fn id(&self) -> i32 {
        self.id.get()
    }

    pub fn amount(&self) -> i32 {
        self.amount.get()
    }

    pub fn noted(&self) -> bool {
        self.noted.get()
    }

    pub fn wielded(&self) -> bool {
        self.wielded.get()
    }

    pub fn set_id(&self, id: i32) {
        self.id.set(id);
        self.wrote();
    }

    pub fn set_amount(&self, amount: i32) {
        self.amount.set(amount);
        self.wrote();
    }

    pub fn set_noted(&self, noted: bool) {
        self.noted.set(noted);
        self.wrote();
    }

    pub fn set_wielded(&self, wielded: bool) {
        self.wielded.set(wielded);
        self.wrote();
    }

    fn wrote(&self) {
        if let Some(list) = self.list.borrow().as_ref() {
            list.wrote();
        }
    }
}
