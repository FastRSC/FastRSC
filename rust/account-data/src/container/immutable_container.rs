use std::collections::{BTreeSet, HashMap};

use super::Slot;

/// The frozen [`super::Container`]: a copy of the contents and of the per-item totals and first indices. The frozen
/// inventory and bank are built on it.
#[derive(Clone, Debug)]
pub struct ImmutableContainer<S> {
    capacity: i32,
    slots: Vec<S>,
    totals: HashMap<i32, i64>,
    first_idx: HashMap<i32, i32>,
    item_ids: BTreeSet<i32>,
}

impl<S: Slot> ImmutableContainer<S> {
    pub(crate) fn new(
        capacity: i32,
        slots: &[S],
        totals: &HashMap<i32, i64>,
        first_idx: &HashMap<i32, i32>,
    ) -> ImmutableContainer<S> {
        if totals.is_empty() {
            return ImmutableContainer {
                capacity,
                slots: slots.to_vec(),
                totals: HashMap::new(),
                first_idx: HashMap::new(),
                item_ids: BTreeSet::new(),
            };
        }
        ImmutableContainer {
            capacity,
            slots: slots.to_vec(),
            totals: totals.clone(),
            first_idx: first_idx.clone(),
            item_ids: totals.keys().copied().collect(),
        }
    }

    pub fn capacity(&self) -> i32 {
        self.capacity
    }

    pub fn used_slots(&self) -> i32 {
        self.slots.len() as i32
    }

    pub fn slots(&self) -> &[S] {
        &self.slots
    }

    pub fn slot(&self, idx: i32) -> Option<&S> {
        usize::try_from(idx).ok().and_then(|i| self.slots.get(i))
    }

    pub fn count(&self, item_id: i32) -> i64 {
        self.totals.get(&item_id).copied().unwrap_or(0)
    }

    pub fn index_of(&self, item_id: i32) -> i32 {
        self.first_idx.get(&item_id).copied().unwrap_or(-1)
    }

    pub fn item_ids(&self) -> &BTreeSet<i32> {
        &self.item_ids
    }
}
