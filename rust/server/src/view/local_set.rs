//! The scenery, the boundaries or the ground items a client has been told of.

use crate::fault::Fault;
use std::collections::HashMap;
use std::hash::Hash;

const MIN_ORDER: usize = 16;

/// The scenery, the boundaries or the ground items a client has been told of, upstream's `localObjects`,
/// `localWallObjects` and `localGroundItems`, each a `LinkedHashSet` (Player.java:127-129): one entry per entity, in
/// the order each was added, a removed one gone from its place and one added again at the end. `GameObject` overrides
/// `equals` but not `hashCode` (GameObject.java:167-176), and `GroundItem` neither, its `equals(Entity)` an overload
/// (GroundItem.java:85-93), so the set finds an entity by its identity: membership here is by the entity's handle,
/// each entry's position in the order kept by it. Game thread.
pub struct LocalSet<T> {
    order: Vec<Option<T>>,
    /// Each entry's position in `order`.
    at: HashMap<T, usize>,
    dropped: bool,
    /// Beside each entry of `order`, the tag it was [added](LocalSet::add_tagged) with; empty until one is.
    tags: Vec<i32>,
}

impl<T: Copy + Eq + Hash + std::fmt::Debug> Default for LocalSet<T> {
    fn default() -> LocalSet<T> {
        LocalSet { order: Vec::new(), at: HashMap::new(), dropped: false, tags: Vec::new() }
    }
}

impl<T: Copy + Eq + Hash + std::fmt::Debug> LocalSet<T> {
    pub fn new() -> LocalSet<T> {
        LocalSet::default()
    }

    /// The places the order has, the entries and those [removed](LocalSet::remove) since the last
    /// [`LocalSet::compact`].
    pub fn size(&self) -> usize {
        self.order.len()
    }

    /// The entries, without the places removals left.
    pub fn count(&self) -> usize {
        self.at.len()
    }

    /// The entry at `i`; none for one [removed](LocalSet::remove) since the last [`LocalSet::compact`].
    pub fn get(&self, i: usize) -> Option<T> {
        self.order[i]
    }

    pub fn contains(&self, o: T) -> bool {
        self.at.contains_key(&o)
    }

    /// The position of `o`'s entry; none for none.
    pub fn position_of(&self, o: T) -> Option<usize> {
        self.at.get(&o).copied()
    }

    /// Room for `more` [adds](LocalSet::add) without growing.
    pub fn reserve(&mut self, more: usize) {
        self.at.reserve(more);
        self.order.reserve(more);
    }

    /// The tag the entry at `i` was [added](LocalSet::add_tagged) with.
    pub fn tag(&self, i: usize) -> i32 {
        self.tags[i]
    }

    /// [`LocalSet::add`], with `tag` kept beside the entry: a set's entries are added all with tags or all without.
    pub fn add_tagged(&mut self, o: T, tag: i32) -> Result<(), Fault> {
        self.add(o)?;
        self.tags.resize(self.order.len(), 0);
        let last = self.order.len() - 1;
        self.tags[last] = tag;
        Ok(())
    }

    /// Adds `o`, which is not here, at the end, after any places [`LocalSet::remove`] left.
    pub fn add(&mut self, o: T) -> Result<(), Fault> {
        if self.at.contains_key(&o) {
            return Err(Fault::illegal_state(format!("{o:?} is in view already")));
        }
        self.at.insert(o, self.order.len());
        self.order.push(Some(o));
        Ok(())
    }

    /// Removes the entry at `i` at once; its place stays empty, and the others where they are, until
    /// [`LocalSet::compact`].
    pub fn remove(&mut self, i: usize) -> Result<T, Fault> {
        let Some(o) = self.order[i].take() else {
            return Err(Fault::illegal_state(format!("no entry at {i}")));
        };
        self.at.remove(&o);
        self.dropped = true;
        Ok(o)
    }

    /// [`LocalSet::compact`] once the places [`LocalSet::remove`] left outnumber the entries, or 32: each entry moved
    /// costs a lookup, so a pass's few removals leave their places, which the walks pass over and positions do not
    /// depend on.
    pub fn tidy(&mut self) {
        let entries = self.at.len();
        if self.order.len() - entries > entries.max(32) {
            self.compact();
        }
    }

    /// Closes up the places [`LocalSet::remove`] left, the entries' order kept; then gives back what a view that held
    /// many more entries than it does now grew to.
    pub fn compact(&mut self) {
        if !self.dropped {
            return;
        }
        let tagged = !self.tags.is_empty();
        let mut w = 0;
        for r in 0..self.order.len() {
            let Some(o) = self.order[r] else { continue };
            if w != r {
                self.at.insert(o, w);
                self.order[w] = Some(o);
                if tagged {
                    self.tags[w] = self.tags[r];
                }
            }
            w += 1;
        }
        self.order.truncate(w);
        if tagged {
            self.tags.truncate(w);
        }
        self.dropped = false;
        if self.order.capacity() > MIN_ORDER && w * 4 < self.order.capacity() {
            self.order.shrink_to(MIN_ORDER.max(w * 2));
            self.tags.shrink_to(MIN_ORDER.max(w * 2));
            self.at.shrink_to(MIN_ORDER.max(w * 2));
        }
    }

    /// The entries in their order, the places removals left passed over.
    pub fn iter(&self) -> impl Iterator<Item = T> + '_ {
        self.order.iter().flatten().copied()
    }
}
