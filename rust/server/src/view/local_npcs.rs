//! The NPCs a client has been told of.

use crate::fault::Fault;
use crate::model::NpcId;

/// The NPCs a client has been told of, upstream's `localNpcs`, a `LinkedHashSet<Npc>` (Player.java:126): one entry per
/// NPC, in the order each was added, a removed one gone from its place and one added again at the end. Mob's `equals`
/// compares UUIDs but its `hashCode` is the identity hash (Mob.java:1265-1278), so membership is by identity, here
/// the NPC's handle. Game thread.
#[derive(Default)]
pub struct LocalNpcs {
    order: Vec<Option<NpcId>>,
    /// Each entry's NPC index, as it was when added.
    index_of: Vec<i32>,
    dropped: bool,
    /// By NPC handle, a bit set for each entry: membership in one load.
    keys: Vec<u64>,
}

impl LocalNpcs {
    pub fn new() -> LocalNpcs {
        LocalNpcs::default()
    }

    pub fn size(&self) -> usize {
        self.order.len()
    }

    /// The entry at `i`; none for one [removed](LocalNpcs::remove) since the last [`LocalNpcs::compact`].
    pub fn get(&self, i: usize) -> Option<NpcId> {
        self.order[i]
    }

    /// The NPC index of the entry at `i`, as it was when added.
    pub fn index_at(&self, i: usize) -> i32 {
        self.index_of[i]
    }

    pub fn contains(&self, n: NpcId) -> bool {
        self.keys.get((n.0 >> 6) as usize).is_some_and(|w| w & (1 << (n.0 & 63)) != 0)
    }

    /// Sets `n`'s bit; false when it was set.
    fn insert(&mut self, n: NpcId) -> bool {
        let w = (n.0 >> 6) as usize;
        if w >= self.keys.len() {
            self.keys.resize(w + 1, 0);
        }
        let bit = 1 << (n.0 & 63);
        let was = self.keys[w] & bit != 0;
        self.keys[w] |= bit;
        !was
    }

    /// Adds `n`, which is not here and whose index is `index`, at the end.
    pub fn add(&mut self, n: NpcId, index: i32) -> Result<(), Fault> {
        self.compact();
        if self.order.len() == 255 {
            return Err(Fault::illegal_state("more than 255 NPCs in view"));
        }
        if !self.insert(n) {
            return Err(Fault::illegal_state(format!("NPC {index} is in view already")));
        }
        self.index_of.push(index);
        self.order.push(Some(n));
        Ok(())
    }

    /// Removes the entry at `i` at once; its place stays empty, and the others where they are, until
    /// [`LocalNpcs::compact`]. A second removal of it fails as the set's iterator fails a second `remove`.
    pub fn remove(&mut self, i: usize) -> Result<(), Fault> {
        let Some(n) = self.order[i].take() else {
            return Err(Fault::illegal_state("no entry to remove"));
        };
        self.keys[(n.0 >> 6) as usize] &= !(1 << (n.0 & 63));
        self.dropped = true;
        Ok(())
    }

    /// Closes up the places [`LocalNpcs::remove`] left, the entries' order kept.
    pub fn compact(&mut self) {
        if !self.dropped {
            return;
        }
        let mut w = 0;
        for r in 0..self.order.len() {
            let Some(n) = self.order[r] else { continue };
            if w != r {
                self.order[w] = Some(n);
                self.index_of[w] = self.index_of[r];
            }
            w += 1;
        }
        self.order.truncate(w);
        self.index_of.truncate(w);
        self.dropped = false;
    }

    /// The entries in their order, the places removals left passed over.
    pub fn iter(&self) -> impl Iterator<Item = NpcId> + '_ {
        self.order.iter().flatten().copied()
    }
}
