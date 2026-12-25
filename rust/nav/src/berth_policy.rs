//! `BerthPolicy`.

use std::collections::BTreeSet;

/// Which NPCs a route follower keeps its distance from (`walk::yield`). Only NPCs aggressive to the account are ever
/// berthed; this narrows that set, so an NPC the account means to reach can be.
///
/// ```text
/// BerthPolicy::all()                         // every aggressive NPC (the default)
/// BerthPolicy::all().except_id(quarry_id)    // all but NPCs of the quarry's kind
/// BerthPolicy::all().except_idx(index)       // all but this one NPC
/// ```
///
/// An NPC is named when its definition id is in `ids` or its server index is in `indexes`; naming one inverts
/// `berth_by_default` for it. Java's sets are unordered; nothing reads their order.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BerthPolicy {
    pub berth_by_default: bool,
    pub ids: BTreeSet<i32>,
    pub indexes: BTreeSet<i32>,
}

impl BerthPolicy {
    /// Java's canonical constructor; `None` sets are empty.
    pub fn new(berth_by_default: bool, ids: Option<BTreeSet<i32>>, indexes: Option<BTreeSet<i32>>) -> BerthPolicy {
        BerthPolicy { berth_by_default, ids: ids.unwrap_or_default(), indexes: indexes.unwrap_or_default() }
    }

    pub fn all() -> BerthPolicy {
        BerthPolicy::new(true, None, None)
    }

    pub fn none() -> BerthPolicy {
        BerthPolicy::new(false, None, None)
    }

    /// With NPCs of definition `npc_id` named.
    pub fn except_id(&self, npc_id: i32) -> BerthPolicy {
        self.named(npc_id, true)
    }

    /// With the NPC at `npc_server_index` named.
    pub fn except_idx(&self, npc_server_index: i32) -> BerthPolicy {
        self.named(npc_server_index, false)
    }

    fn named(&self, value: i32, by_id: bool) -> BerthPolicy {
        let mut next = self.clone();
        if by_id {
            next.ids.insert(value);
        } else {
            next.indexes.insert(value);
        }
        next
    }

    pub fn berths(&self, npc_id: i32, npc_server_index: i32) -> bool {
        let named = self.ids.contains(&npc_id) || self.indexes.contains(&npc_server_index);
        self.berth_by_default != named
    }

    /// False only when no NPC is berthed at all: [`BerthPolicy::none`] with nothing named.
    pub fn berths_anything(&self) -> bool {
        self.berth_by_default || !self.ids.is_empty() || !self.indexes.is_empty()
    }
}
