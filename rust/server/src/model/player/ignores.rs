//! A player's ignore list.

use std::cell::RefCell;

/// `Social.ignoreList`: the hashes in the order added, a name twice when ignored twice; whether it holds a hash is
/// answered from a sorted copy made once a change, as every chat line a player is shown asks it. Game thread.
#[derive(Clone, Debug, Default)]
pub struct Ignores {
    list: Vec<i64>,
    /// The hashes sorted; none since a change.
    sorted: RefCell<Option<Vec<i64>>>,
}

impl Ignores {
    pub fn new() -> Ignores {
        Ignores { list: Vec::new(), sorted: RefCell::new(Some(Vec::new())) }
    }

    /// Whether `hash` is ignored.
    pub fn contains(&self, hash: i64) -> bool {
        let mut sorted = self.sorted.borrow_mut();
        let s = sorted.get_or_insert_with(|| {
            let mut s = self.list.clone();
            s.sort_unstable();
            s
        });
        s.binary_search(&hash).is_ok()
    }

    pub fn get(&self, index: usize) -> i64 {
        self.list[index]
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The hashes in the order added.
    pub fn iter(&self) -> std::slice::Iter<'_, i64> {
        self.list.iter()
    }

    pub fn set(&mut self, index: usize, hash: i64) -> i64 {
        *self.sorted.get_mut() = None;
        std::mem::replace(&mut self.list[index], hash)
    }

    pub fn add(&mut self, index: usize, hash: i64) {
        *self.sorted.get_mut() = None;
        self.list.insert(index, hash);
    }

    /// `add(hash)`: at the end.
    pub fn push(&mut self, hash: i64) {
        let end = self.list.len();
        self.add(end, hash);
    }

    pub fn remove(&mut self, index: usize) -> i64 {
        *self.sorted.get_mut() = None;
        self.list.remove(index)
    }

    /// `remove(Object)`: the first of the hash; whether one was there.
    pub fn remove_hash(&mut self, hash: i64) -> bool {
        match self.list.iter().position(|&h| h == hash) {
            Some(at) => {
                self.remove(at);
                true
            }
            None => false,
        }
    }
}
