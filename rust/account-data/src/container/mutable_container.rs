use std::collections::HashMap;
use std::sync::Arc;

use super::Slot;

/// The Java subclass's half of a [`MutableContainer`]: its abstract methods.
pub trait ContainerKind {
    type Slot: Slot;
    type Snapshot: ?Sized;

    fn new_snapshot(
        &self,
        capacity: i32,
        slots: &[Self::Slot],
        totals: &HashMap<i32, i64>,
        first_idx: &HashMap<i32, i32>,
    ) -> Arc<Self::Snapshot>;

    /// A copy of `slot` whose [`Slot::slot`] is `idx`.
    fn reindex(&self, slot: &Self::Slot, idx: i32) -> Self::Slot;
}

/// The writable side of a container: a list with no gaps, where a removal moves the later slots down. Not
/// thread-safe; other threads read it through [`MutableContainer::snapshot`].
pub struct MutableContainer<K: ContainerKind> {
    kind: K,
    capacity: i32,
    slots: Vec<K::Slot>,
    totals: HashMap<i32, i64>,
    first_idx: HashMap<i32, i32>,
    snapshot: Option<Arc<K::Snapshot>>,
}

impl<K: ContainerKind> MutableContainer<K> {
    pub(crate) fn with_kind(kind: K, capacity: i32) -> MutableContainer<K> {
        MutableContainer {
            kind,
            capacity,
            slots: Vec::with_capacity(usize::try_from(capacity).unwrap_or(0)),
            totals: HashMap::new(),
            first_idx: HashMap::new(),
            snapshot: None,
        }
    }

    /// The current contents, frozen. The same instance is returned until the next change.
    pub fn snapshot(&mut self) -> Arc<K::Snapshot> {
        if let Some(cached) = &self.snapshot {
            return cached.clone();
        }
        let cached = self.kind.new_snapshot(self.capacity, &self.slots, &self.totals, &self.first_idx);
        self.snapshot = Some(cached.clone());
        cached
    }

    pub fn capacity(&self) -> i32 {
        self.capacity
    }

    pub fn set_all(&mut self, contents: &[K::Slot]) {
        self.snapshot = None;
        self.slots.clear();
        self.totals.clear();
        self.first_idx.clear();
        for (i, slot) in contents.iter().enumerate() {
            self.set_slot(i as i32, *slot);
        }
    }

    /// Writes `slot` at `idx`, re-indexed to it if needed. An `idx` equal to the size appends; a negative one or one
    /// past the size is ignored.
    pub fn set_slot(&mut self, idx: i32, slot: K::Slot) {
        if idx < 0 || idx as usize > self.slots.len() {
            return;
        }

        self.snapshot = None;
        let seated = self.seat(slot, idx);
        if idx as usize == self.slots.len() {
            self.slots.push(seated);
        } else {
            let prev = std::mem::replace(&mut self.slots[idx as usize], seated);
            self.debit(&prev);
            self.untrack_index(prev.item(), idx);
        }

        self.credit(&seated);
        self.track_index(seated.item(), idx);
    }

    /// Removes the slot at `idx` and moves every later slot down one. Out of range is ignored.
    pub fn remove_slot(&mut self, idx: i32) {
        if idx < 0 || idx as usize >= self.slots.len() {
            return;
        }

        self.snapshot = None;
        let removed = self.slots.remove(idx as usize);
        self.debit(&removed);
        for i in idx as usize..self.slots.len() {
            self.slots[i] = self.kind.reindex(&self.slots[i], i as i32);
        }
        self.shift_indexes_down(idx, removed.item());
    }

    pub(crate) fn set_capacity_internal(&mut self, capacity: i32) {
        if self.capacity == capacity {
            return;
        }

        self.capacity = capacity;
        self.snapshot = None;
    }

    fn seat(&self, slot: K::Slot, idx: i32) -> K::Slot {
        if slot.slot() == idx { slot } else { self.kind.reindex(&slot, idx) }
    }

    fn credit(&mut self, slot: &K::Slot) {
        let n = self.totals.entry(slot.item()).or_insert(0);
        *n = n.wrapping_add(i64::from(slot.amount()));
    }

    /// fastutil's `mergeLong` puts the negated amount for an id it does not hold, which the removal then drops.
    fn debit(&mut self, slot: &K::Slot) {
        let n = self.totals.entry(slot.item()).or_insert(0);
        *n = n.wrapping_sub(i64::from(slot.amount()));
        if *n <= 0 {
            self.totals.remove(&slot.item());
        }
    }

    fn first(&self, item_id: i32) -> i32 {
        self.first_idx.get(&item_id).copied().unwrap_or(-1)
    }

    fn track_index(&mut self, item_id: i32, idx: i32) {
        let first = self.first(item_id);
        if first == -1 || idx < first {
            self.first_idx.insert(item_id, idx);
        }
    }

    fn untrack_index(&mut self, item_id: i32, idx: i32) {
        if self.first(item_id) != idx {
            return;
        }

        self.find_first_from(item_id, idx);
    }

    fn shift_indexes_down(&mut self, idx: i32, removed: i32) {
        for v in self.first_idx.values_mut() {
            if *v > idx {
                *v -= 1;
            }
        }

        if self.first(removed) == idx {
            self.find_first_from(removed, idx);
        }
    }

    fn find_first_from(&mut self, item_id: i32, idx: i32) {
        for i in idx as usize..self.slots.len() {
            if self.slots[i].item() == item_id {
                self.first_idx.insert(item_id, i as i32);
                return;
            }
        }

        self.first_idx.remove(&item_id);
    }
}
