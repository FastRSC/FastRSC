//! The players a client has been told of.

use crate::fault::Fault;
use crate::model::PlayerId;

/// The most any view holds, a custom client's, its count sent in 8 bits; positions are kept in a byte. An authentic
/// client's holds fewer (`ClientProfile::max_players_in_view`), a deliberate deviation (design §2, U45).
pub const CAPACITY: usize = 255;

/// A known appearance id for an entry whose appearance was never sent.
pub const UNKNOWN: i64 = i64::MIN;

/// The players a client has been told of, `localPlayers`, a `LinkedHashSet<Player>` (Player.java:125): one
/// entry per player, by identity, in the order each was added, a removed one gone from its place and one added again
/// at the end. Membership is looked up by the player's index, which is fixed from its world entry; at most
/// [`CAPACITY`] entries. Game thread.
///
/// Each entry also holds upstream's `knownPlayersAppearanceIDs` for its player (Player.java:123): that map gains a
/// key only for a local player (Player.java:669-681, GameStateUpdater.java:663) and loses it as the player leaves the
/// local set (GameStateUpdater.java:405-407), and no two players online share a username, so its keys are the
/// entries' and an entry added is one the map does not know.
#[derive(Default)]
pub struct LocalPlayers {
    order: Vec<Option<PlayerId>>,
    /// Each entry's player index, as it was when added.
    index_of: Vec<i32>,
    /// Each entry's appearance id as last sent, or [`UNKNOWN`].
    known: Vec<i64>,
    /// By player index: the entry's position plus one, or 0 for none.
    at: Vec<u8>,
    dropped: bool,
}

impl LocalPlayers {
    pub fn new() -> LocalPlayers {
        LocalPlayers::default()
    }

    pub fn size(&self) -> usize {
        self.order.len()
    }

    /// The entry at `i`; none for one [dropped](LocalPlayers::drop) since the last [`LocalPlayers::compact`].
    pub fn get(&self, i: usize) -> Option<PlayerId> {
        self.order[i]
    }

    /// Whether `p`, whose index is `k`, is here.
    pub fn contains(&self, p: PlayerId, k: i32) -> bool {
        self.position_of(p, k).is_some()
    }

    /// Whether an entry has index `k`, whoever's.
    pub fn holds(&self, k: i32) -> bool {
        k >= 0 && self.at.get(k as usize).is_some_and(|&at| at != 0)
    }

    /// The position of `p`'s entry, whose index is `k`; none for none.
    pub fn position_of(&self, p: PlayerId, k: i32) -> Option<usize> {
        if k < 0 || k as usize >= self.at.len() {
            return None;
        }
        let i = usize::from(self.at[k as usize]).checked_sub(1)?;
        (self.order[i] == Some(p)).then_some(i)
    }

    /// The player index of the entry at `i`, as it was when added.
    pub fn index_at(&self, i: usize) -> i32 {
        self.index_of[i]
    }

    /// Adds `p`, which is not here and whose index is `k`, at the end, its appearance not known. `name` gives its
    /// username, for the fault, read only then.
    pub fn add(&mut self, p: PlayerId, k: i32, name: impl FnOnce() -> String) -> Result<(), Fault> {
        if k < 0 {
            return Err(Fault::illegal_argument(format!("{} has no index", name())));
        }
        if self.order.len() == CAPACITY {
            return Err(Fault::illegal_state(format!("more than {CAPACITY} players in view")));
        }
        let k = k as usize;
        if k >= self.at.len() {
            self.at.resize((self.at.len() * 2).max(k + 1).max(64), 0);
        }
        if self.at[k] != 0 {
            // Two players hold an index only while one has logged out, and the view drops it before it adds again.
            return Err(Fault::illegal_state(format!("{} shares index {k} with another in view", name())));
        }
        self.order.push(Some(p));
        self.index_of.push(k as i32);
        self.known.push(UNKNOWN);
        self.at[k] = self.order.len() as u8;
        Ok(())
    }

    /// `Player.requiresAppearanceUpdateFor` for the entry at `i` (Player.java:669-681): whether its appearance id is
    /// not the one last sent, which it then becomes.
    pub fn appearance_changed(&mut self, i: usize, appearance_id: i32) -> bool {
        let was = self.known[i];
        self.known[i] = i64::from(appearance_id);
        was == UNKNOWN || was != i64::from(appearance_id)
    }

    /// The appearance id last sent for the entry at `i`, or the unknown one.
    pub fn known_at(&self, i: usize) -> i64 {
        self.known[i]
    }

    /// The appearance id last sent for the player here whose index is `k`: `known`, as [`LocalPlayers::known_at`]
    /// gave it.
    pub fn known(&mut self, k: i32, known: i64) {
        let i = usize::from(self.at[k as usize]) - 1;
        self.known[i] = known;
    }

    /// The appearance id last sent for the entry at `i`: `known`, as [`LocalPlayers::known_at`] gave it.
    pub fn set_known_at(&mut self, i: usize, known: i64) {
        self.known[i] = known;
    }

    /// Removes the entry at `i` from the set, its known appearance with it, at once; its place stays empty, and the
    /// others where they are, until [`LocalPlayers::compact`].
    pub fn drop(&mut self, i: usize) {
        self.at[self.index_of[i] as usize] = 0;
        self.order[i] = None;
        self.dropped = true;
    }

    /// Closes up the places [`LocalPlayers::drop`] left, the entries' order kept.
    pub fn compact(&mut self) {
        if !self.dropped {
            return;
        }
        let mut w = 0;
        for r in 0..self.order.len() {
            let Some(p) = self.order[r] else { continue };
            if w != r {
                self.order[w] = Some(p);
                self.index_of[w] = self.index_of[r];
                self.known[w] = self.known[r];
                self.at[self.index_of[w] as usize] = (w + 1) as u8;
            }
            w += 1;
        }
        self.order.truncate(w);
        self.index_of.truncate(w);
        self.known.truncate(w);
        self.dropped = false;
    }

    /// The entries in their order, the places drops left passed over.
    pub fn iter(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.order.iter().flatten().copied()
    }
}
