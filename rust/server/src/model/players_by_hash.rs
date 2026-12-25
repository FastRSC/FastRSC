//! A world list's players by username hash.

use super::PlayerId;
use std::collections::HashMap;

/// A world list's players by username hash: what a scan of the list for the first player with a hash finds. The
/// login's online test refuses a second player with a hash already in the list, so each hash maps to its one player;
/// should two ever share one, lookups scan the list as before until one of them leaves. Game thread.
#[derive(Default)]
pub struct PlayersByHash {
    first: HashMap<i64, PlayerId>,
    /// Players added while another with their hash was in the list, and not yet removed.
    shared: i32,
}

impl PlayersByHash {
    /// `p`, of `hash`, was appended to the list.
    pub fn added(&mut self, hash: i64, p: PlayerId) {
        if let std::collections::hash_map::Entry::Vacant(e) = self.first.entry(hash) {
            e.insert(p);
        } else {
            self.shared += 1;
        }
    }

    /// `p`, of `hash`, was taken out of `list`, the world list as it now stands with each player's hash.
    pub fn removed(&mut self, hash: i64, p: PlayerId, list: &[(i64, PlayerId)]) {
        if self.first.get(&hash) == Some(&p) {
            self.first.remove(&hash);
            if self.shared > 0
                && let Some(next) = scan(hash, list)
            {
                self.first.insert(hash, next);
                self.shared -= 1;
            }
        } else if self.shared > 0 {
            self.shared -= 1;
        }
    }

    /// The first player in `list`, the world list with each player's hash, with this hash, or none. The list is
    /// made only while a hash is shared.
    pub fn get(&self, hash: i64, list: impl FnOnce() -> Vec<(i64, PlayerId)>) -> Option<PlayerId> {
        if self.shared == 0 { self.first.get(&hash).copied() } else { scan(hash, &list()) }
    }

    /// The first player with this hash in `by_index`, the same players by server index, or none: the one player of
    /// the hash while no hash is shared, when the list is not made.
    pub fn first_by_index(&self, hash: i64, by_index: impl FnOnce() -> Vec<(i64, PlayerId)>) -> Option<PlayerId> {
        if self.shared == 0 { self.first.get(&hash).copied() } else { scan(hash, &by_index()) }
    }
}

fn scan(hash: i64, list: &[(i64, PlayerId)]) -> Option<PlayerId> {
    list.iter().find(|(h, _)| *h == hash).map(|(_, p)| *p)
}
