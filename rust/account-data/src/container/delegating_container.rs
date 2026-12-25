use std::collections::{BTreeSet, HashSet};

use super::{Container, ItemCount, NO_IDS, Slot};

/// A container that reads through to [`DelegatingContainer::delegate`] with a per-item adjustment applied, without
/// changing it. Every read reflects the adjustment, slots and indices included.
///
/// The Java abstract class: its hooks are this trait's required methods and its overridable ones the provided
/// methods; its `Container` reads are the `delegating_*` methods, which an implementation's [`Container`] answers
/// with. `delegating_slots` and `delegating_item_ids` answer `None` for the delegate's own.
pub trait DelegatingContainer<S: Slot>: Container<S> {
    type Delegate<'s>: Container<S> + ?Sized
    where
        Self: 's;

    /// The container read through.
    fn delegate(&self) -> &Self::Delegate<'_>;

    /// The signed change to `item_id`'s amount: negative spends, positive grants.
    fn adjustment(&self, item_id: i32) -> i64;

    /// Every id [`DelegatingContainer::adjustment`] may be non-zero for. Ids the delegate does not hold must be here
    /// for their grants to show in [`Container::slots`] and [`Container::item_ids`]. Its order is the order granted
    /// ids the delegate does not hold are appended in.
    fn adjusted_ids(&self) -> &BTreeSet<i32> {
        &NO_IDS
    }

    /// Whether any id is adjusted; override when that is cheaper to answer than building the set.
    fn adjusts(&self) -> bool {
        !self.adjusted_ids().is_empty()
    }

    /// The delegate's whole amount of `item_id`, which the adjustment applies to.
    fn delegate_total(&self, item_id: i32) -> i64 {
        ItemCount::count(self.delegate(), item_id)
    }

    /// The view's whole amount of `item_id`: the delegate's, adjusted, and never below zero.
    fn total(&self, item_id: i32) -> i64 {
        let base = self.delegate_total(item_id);
        let adj = self.adjustment(item_id);
        if adj == 0 { base } else { 0.max(base.wrapping_add(adj)) }
    }

    /// [`DelegatingContainer::place`] for an adjusted id, whose slots are all rebuilt from its first slot or none.
    fn place_adjusted(&self, out: &mut Vec<S>, template: Option<&S>, item_id: i32, total: i64) {
        self.place(out, template, item_id, total);
    }

    /// `slot` moved to index `idx` with `amount`.
    fn with_amount(&self, slot: &S, idx: i32, amount: i32) -> S;

    /// A new slot for an id the delegate does not hold.
    fn granted(&self, idx: i32, item_id: i32, amount: i32) -> S;

    /// Appends to `out` the slots that `total` of `item_id` occupies, built from `template`, or with
    /// [`DelegatingContainer::granted`] when there is none.
    fn place(&self, out: &mut Vec<S>, template: Option<&S>, item_id: i32, total: i64);

    fn delegating_capacity(&self) -> i32 {
        self.delegate().capacity()
    }

    fn delegating_count(&self, item_id: i32) -> i64 {
        self.total(item_id)
    }

    fn delegating_item_ids(&self) -> Option<BTreeSet<i32>> {
        let adjusted = self.adjusted_ids();
        if adjusted.is_empty() {
            return None;
        }

        let mut out: BTreeSet<i32> = Container::item_ids(self.delegate()).clone();
        out.extend(adjusted.iter().copied());
        out.retain(|&id| self.total(id) > 0);
        Some(out)
    }

    fn delegating_index_of(&self, item_id: i32) -> i32 {
        if !self.adjusts() {
            return self.delegate().index_of(item_id);
        }

        self.slots().iter().position(|s| s.id() == item_id).map_or(-1, |i| i as i32)
    }

    fn delegating_slots(&self) -> Option<Vec<S>> {
        let adjusted = self.adjusted_ids();
        if adjusted.is_empty() {
            return None;
        }

        let mut out: Vec<S> = Vec::with_capacity(self.delegate().used_slots().max(0) as usize + adjusted.len());
        let mut placed: HashSet<i32> = HashSet::with_capacity(adjusted.len());
        for slot in self.delegate().slots() {
            let id = slot.id();
            let want = if adjusted.contains(&id) { self.total(id) } else { i64::from(slot.amount()) };
            if adjusted.contains(&id) && !placed.insert(id) {
                continue;
            }
            if want <= 0 {
                continue;
            }
            if adjusted.contains(&id) {
                self.place_adjusted(&mut out, Some(slot), id, want);
            } else {
                self.place(&mut out, Some(slot), id, want);
            }
        }

        for &id in adjusted {
            if placed.contains(&id) {
                continue;
            }
            let total = self.total(id);
            if total > 0 {
                self.place_adjusted(&mut out, None, id, total);
            }
        }

        Some(out)
    }
}
