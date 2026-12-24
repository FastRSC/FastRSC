//! A player's inventory or bank.

use super::item::ItemRef;
use crate::fault::Fault;
use std::cell::Cell;
use std::rc::Rc;

/// What a list counts, which the items it holds reach through [`super::Item`]'s setters.
#[derive(Debug, Default)]
pub struct Counts {
    writes: Cell<i64>,
    /// It holds an item another list held at once, whose writes the item may count in that list only.
    shared: Cell<bool>,
}

impl Counts {
    pub(super) fn wrote(&self) {
        self.writes.set(self.writes.get() + 1);
    }
}

/// A player's inventory or bank: a list of items that counts every change to what it holds, so a reader that copied
/// it can tell it is unchanged without reading an item. Every structural change goes through [`ItemList::set`],
/// [`ItemList::add`], [`ItemList::remove`] and [`ItemList::clear`], which count it, as `AbstractList` takes its
/// sub-lists, iterators, sorts and bulk operations through them. An item's own fields change only through
/// [`super::Item`]'s setters, which count the change in the one list that holds the item. An item taken by a list
/// while another holds it leaves the setter one list to count in, so both lists count themselves changed at every
/// read until they are emptied. Game thread, or the thread that loads the player before its join.
///
/// A slot holds an item: upstream's list could hold null, and never does.
#[derive(Debug, Default)]
pub struct ItemList {
    items: Vec<ItemRef>,
    counts: Rc<Counts>,
}

fn out_of_bounds(index: usize, length: usize) -> Fault {
    Fault::new(
        crate::fault::Kind::Runtime,
        "java.lang.IndexOutOfBoundsException",
        Some(format!("Index {index} out of bounds for length {length}")),
    )
}

impl ItemList {
    pub fn new() -> ItemList {
        ItemList::default()
    }

    /// How many changes the list and its items have had: equal at two reads, nothing in it changed between them.
    pub fn writes(&self) -> i64 {
        if self.counts.shared.get() {
            self.counts.wrote();
        }
        self.counts.writes.get()
    }

    pub fn get(&self, index: usize) -> Result<&ItemRef, Fault> {
        self.items.get(index).ok_or_else(|| out_of_bounds(index, self.items.len()))
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The items in slot order.
    pub fn iter(&self) -> std::slice::Iter<'_, ItemRef> {
        self.items.iter()
    }

    pub fn set(&mut self, index: usize, item: ItemRef) -> Result<ItemRef, Fault> {
        if index >= self.items.len() {
            return Err(out_of_bounds(index, self.items.len()));
        }
        self.take(&item);
        let old = std::mem::replace(&mut self.items[index], item);
        self.release(&old);
        self.counts.wrote();
        Ok(old)
    }

    /// `add(index, item)`.
    pub fn add(&mut self, index: usize, item: ItemRef) -> Result<(), Fault> {
        if index > self.items.len() {
            return Err(out_of_bounds(index, self.items.len() + 1));
        }
        self.take(&item);
        self.items.insert(index, item);
        self.counts.wrote();
        Ok(())
    }

    /// `add(item)`: at the end.
    pub fn push(&mut self, item: ItemRef) {
        let end = self.items.len();
        self.add(end, item).expect("the end is in bounds");
    }

    /// `remove(index)`.
    pub fn remove(&mut self, index: usize) -> Result<ItemRef, Fault> {
        if index >= self.items.len() {
            return Err(out_of_bounds(index, self.items.len()));
        }
        let old = self.items.remove(index);
        self.release(&old);
        self.counts.wrote();
        Ok(old)
    }

    pub fn clear(&mut self) {
        if self.items.is_empty() {
            return;
        }
        // Each release reads the size as it stood before the list was emptied.
        for item in &self.items {
            Self::let_go(item);
        }
        self.items.clear();
        self.counts.shared.set(false);
        self.counts.wrote();
    }

    /// `indexOf`: the first slot holding this very item (`Item` has no `equals` of its own).
    pub fn index_of(&self, item: &ItemRef) -> Option<usize> {
        self.items.iter().position(|i| Rc::ptr_eq(i, item))
    }

    /// `remove(Object)`: this very item out of its first slot; whether it was there.
    pub fn remove_item(&mut self, item: &ItemRef) -> bool {
        match self.index_of(item) {
            Some(at) => {
                self.remove(at).expect("in bounds");
                true
            }
            None => false,
        }
    }

    /// `List.sort`: a stable sort of a copy, then every slot set from it in order (`ArrayList`'s own sort is not
    /// `AbstractList`'s, which this list has).
    pub fn sort_by(&mut self, mut compare: impl FnMut(&ItemRef, &ItemRef) -> std::cmp::Ordering) {
        let mut sorted = self.items.clone();
        sorted.sort_by(|a, b| compare(a, b));
        for (i, item) in sorted.into_iter().enumerate() {
            self.set(i, item).expect("in bounds");
        }
    }

    fn take(&self, item: &ItemRef) {
        let mut list = item.list.borrow_mut();
        if item.held.get() > 0 && !list.as_ref().is_some_and(|l| Rc::ptr_eq(l, &self.counts)) {
            self.counts.shared.set(true);
            if let Some(other) = list.as_ref() {
                other.shared.set(true);
            }
        }
        *list = Some(self.counts.clone());
        item.held.set(item.held.get() + 1);
    }

    fn let_go(item: &ItemRef) {
        item.held.set(item.held.get() - 1);
        if item.held.get() == 0 {
            *item.list.borrow_mut() = None;
        }
    }

    fn release(&self, item: &ItemRef) {
        Self::let_go(item);
        if self.items.is_empty() {
            self.counts.shared.set(false);
        }
    }
}
