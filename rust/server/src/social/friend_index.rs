//! `fastrsc.server.social.FriendIndex`: who in a world list has whom as a friend: for each hash, the players of the
//! list whose friends hold it, in the list's order (server index). A login, a logout and a privacy change reach
//! only players who list their subject (Social.java:126-128, PlayerSaveRequest.java:75-79,
//! PlayerSettings.java:57-63), so walking these is walking the list and skipping the rest. Each player is held at
//! its server index from its entry to its leaving, and every change to its friends in between is told. Game thread.

use crate::fault::Fault;
use crate::model::PlayerId;
use std::collections::HashMap;

/// The players who list a hash, by server index.
#[derive(Clone, Debug, Default)]
pub struct Listers {
    players: Vec<(PlayerId, i32)>,
}

impl Listers {
    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }

    pub fn get(&self, i: usize) -> PlayerId {
        self.players[i].0
    }

    fn add(&mut self, p: PlayerId, index: i32) {
        let mut at = self.players.len();
        while at > 0 && self.players[at - 1].1 > index {
            at -= 1;
        }
        self.players.insert(at, (p, index));
    }

    fn remove(&mut self, p: PlayerId) -> bool {
        match self.players.iter().position(|(q, _)| *q == p) {
            Some(i) => {
                self.players.remove(i);
                true
            }
            None => false,
        }
    }
}

#[derive(Default)]
pub struct FriendIndex {
    /// No iteration reads this map's order.
    by_friend: HashMap<i64, Listers>,
    /// The world list as the index holds it, by server index.
    members: Vec<Option<PlayerId>>,
    count: i32,
}

impl FriendIndex {
    /// `p` joined the list at `index`, with these friends.
    pub fn entered(&mut self, p: PlayerId, index: i32, friends: impl Iterator<Item = i64>) -> Result<(), Fault> {
        if index < 0 {
            return Err(Fault::illegal_argument("no index"));
        }
        let at = index as usize;
        if at >= self.members.len() {
            self.members.resize(at + 1, None);
        }
        if self.members[at].is_some() {
            return Err(Fault::illegal_state(format!("index {index} is held")));
        }
        self.members[at] = Some(p);
        self.count += 1;
        for h in friends {
            self.by_friend.entry(h).or_default().add(p, index);
        }
        Ok(())
    }

    /// `p` at `index` left the list, with these friends; nothing for a player the index does not hold. The index
    /// is let go whatever a friend's entry does, so the next player given it can enter.
    pub fn left(&mut self, p: PlayerId, index: i32, friends: impl Iterator<Item = i64>) -> Result<(), Fault> {
        if !self.holds_at(p, index) {
            return Ok(());
        }
        let mut first = None;
        for h in friends {
            if let Err(e) = self.drop(p, h)
                && first.is_none()
            {
                first = Some(e);
            }
        }
        self.members[index as usize] = None;
        self.count -= 1;
        first.map_or(Ok(()), Err)
    }

    /// Whether the index holds `p` at `index`.
    pub fn holds_at(&self, p: PlayerId, index: i32) -> bool {
        index >= 0 && self.members.get(index as usize).is_some_and(|m| *m == Some(p))
    }

    /// `p` at `index` gained `hash` as a friend, which it did not have; nothing for one not held.
    pub fn added(&mut self, p: PlayerId, index: i32, hash: i64) {
        if self.holds_at(p, index) {
            self.by_friend.entry(hash).or_default().add(p, index);
        }
    }

    /// `p` at `index` lost `hash` as a friend, which it had; nothing for one not held.
    pub fn removed(&mut self, p: PlayerId, index: i32, hash: i64) -> Result<(), Fault> {
        if self.holds_at(p, index) {
            self.drop(p, hash)?;
        }
        Ok(())
    }

    /// The players of the list who have `hash` as a friend, by server index.
    pub fn of(&self, hash: i64) -> Listers {
        self.by_friend.get(&hash).cloned().unwrap_or_default()
    }

    /// How many players the list holds.
    pub fn count(&self) -> i32 {
        self.count
    }

    fn drop(&mut self, p: PlayerId, hash: i64) -> Result<(), Fault> {
        let Some(l) = self.by_friend.get_mut(&hash).filter(|l| l.players.iter().any(|(q, _)| *q == p)) else {
            return Err(Fault::illegal_state(format!("the friend {hash} was never indexed")));
        };
        l.remove(p);
        if l.is_empty() {
            self.by_friend.remove(&hash);
        }
        Ok(())
    }
}
