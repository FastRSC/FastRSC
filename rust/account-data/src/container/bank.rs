//! `Bank.java`: the trait, its constant and factories, and `Bank.Frozen` as [`FrozenBank`].

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use super::{BankSlot, Container, ImmutableContainer, ItemCount, MutableBank};

/// The bank size of a members world without custom banks, used when the world's own is not known.
///
/// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/world/World.java#L147">World.World</a>
pub const CAPACITY: i32 = 192;

/// The shared empty bank at [`CAPACITY`].
pub fn empty() -> Arc<dyn Bank> {
    super::empty_containers::BANK.clone()
}

pub fn of(slots: &[BankSlot]) -> Arc<dyn Bank> {
    of_capacity(CAPACITY, slots)
}

/// A frozen bank of `slots`, which must be in slot order.
pub fn of_capacity(capacity: i32, slots: &[BankSlot]) -> Arc<dyn Bank> {
    if slots.is_empty() && capacity == CAPACITY {
        return empty();
    }
    let mut m = MutableBank::new();
    m.set_capacity(capacity);
    m.set_all(slots);
    m.snapshot()
}

/// A bank's contents. A bank slot holds one id in any amount and has no worn or noted form.
pub trait Bank: Container<BankSlot> {}

impl PartialEq for dyn Bank + '_ {
    fn eq(&self, other: &Self) -> bool {
        super::equal(self, other)
    }
}

impl Eq for dyn Bank + '_ {}

/// `Bank.Frozen`.
#[derive(Clone, Debug)]
pub struct FrozenBank {
    base: ImmutableContainer<BankSlot>,
}

impl FrozenBank {
    pub(crate) fn new(
        capacity: i32,
        slots: &[BankSlot],
        totals: &HashMap<i32, i64>,
        first_idx: &HashMap<i32, i32>,
    ) -> FrozenBank {
        FrozenBank { base: ImmutableContainer::new(capacity, slots, totals, first_idx) }
    }
}

impl ItemCount for FrozenBank {
    fn count(&self, item_id: i32) -> i64 {
        self.base.count(item_id)
    }

    fn has(&self, item_id: i32) -> bool {
        self.count(item_id) > 0
    }
}

impl Container<BankSlot> for FrozenBank {
    fn capacity(&self) -> i32 {
        self.base.capacity()
    }

    fn slots(&self) -> &[BankSlot] {
        self.base.slots()
    }

    fn index_of(&self, item_id: i32) -> i32 {
        self.base.index_of(item_id)
    }

    fn item_ids(&self) -> &BTreeSet<i32> {
        self.base.item_ids()
    }

    fn used_slots(&self) -> i32 {
        self.base.used_slots()
    }

    fn slot(&self, idx: i32) -> Option<&BankSlot> {
        self.base.slot(idx)
    }
}

impl Bank for FrozenBank {}

impl PartialEq for FrozenBank {
    fn eq(&self, other: &Self) -> bool {
        super::equal(self, other)
    }
}

impl Eq for FrozenBank {}

impl std::hash::Hash for FrozenBank {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        super::hash(self, state);
    }
}
