//! The world list's tables.

use crate::fault::Fault;
use crate::model::arena::Arena;
use crate::model::pid_order::SLOTS;
use crate::model::{Player, PlayerId, PlayersByHash};

/// The world list's tables: the players in join order, by server index and by username hash. Only admission puts a
/// player in them and only departure takes it out, all of them at once (docs/item-integrity.md §15.4). Each table's
/// player is held by the roster ([`crate::model::arena`]). A player's connection and its peer, which upstream's
/// roster keeps beside these, are the login's and the socials'. Game thread.
pub struct Roster {
    /// `World.getPlayers()`'s backing list: the players in join order.
    players: Vec<PlayerId>,
    /// Players by server index; an index is the lowest free one (EntityList.java:45-59).
    slots: Vec<Option<PlayerId>>,
    /// `players` by username hash.
    by_hash: PlayersByHash,
    by_index: Vec<PlayerId>,
    stale: bool,
}

impl Default for Roster {
    fn default() -> Roster {
        Roster {
            players: Vec::new(),
            slots: vec![None; SLOTS],
            by_hash: PlayersByHash::default(),
            by_index: Vec::new(),
            stale: true,
        }
    }
}

impl Roster {
    /// The players in join order.
    pub fn players(&self) -> &[PlayerId] {
        &self.players
    }

    /// The player at a server index, none for a free one or an index the list does not have.
    pub fn slot(&self, index: i32) -> Option<PlayerId> {
        usize::try_from(index).ok().and_then(|i| self.slots.get(i).copied().flatten())
    }

    /// The lowest free server index; a full list is upstream's `ArrayIndexOutOfBoundsException`.
    pub fn free_slot(&self) -> Result<usize, Fault> {
        self.slots
            .iter()
            .position(Option::is_none)
            .ok_or_else(|| Fault::index_out_of_bounds(format!("Index {SLOTS} out of bounds for length {SLOTS}")))
    }

    /// Whether `p` is in the tables.
    pub fn has(&self, arena: &Arena<Player>, p: PlayerId) -> bool {
        arena.try_get(p.0).is_some_and(|player| self.slot(player.index) == Some(p))
    }

    /// `p` in every table at `index`.
    pub fn put(&mut self, arena: &mut Arena<Player>, p: PlayerId, index: usize) -> Result<(), Fault> {
        if let Some(holder) = self.slots[index] {
            return Err(Fault::illegal_state(format!("slot {index} holds {}", arena.get(holder.0).username)));
        }
        arena.hold(p.0);
        let player = arena.get_mut(p.0);
        player.index = index as i32;
        self.slots[index] = Some(p);
        self.players.push(p);
        self.by_hash.added(player.username_hash, p);
        self.stale = true;
        Ok(())
    }

    /// `p` out of every table it is in; nothing for one it is not. Its index -1 (EntityList.java:117-121).
    pub fn take(&mut self, arena: &mut Arena<Player>, p: PlayerId) {
        if self.has(arena, p) {
            let player = arena.get(p.0);
            let hash = player.username_hash;
            self.slots[player.index as usize] = None;
            self.players.retain(|&x| x != p);
            let list = self.hashed(arena, &self.players);
            self.by_hash.removed(hash, p, &list);
            self.stale = true;
            arena.get_mut(p.0).index = -1;
            arena.release(p.0);
        } else if arena.has(p.0) {
            arena.get_mut(p.0).index = -1;
        }
    }

    fn hashed(&self, arena: &Arena<Player>, list: &[PlayerId]) -> Vec<(i64, PlayerId)> {
        list.iter().map(|&p| (arena.get(p.0).username_hash, p)).collect()
    }

    /// `World.getPlayers()`: the players in the world list, by server index, as a list that stays as it was made when
    /// the world list changes; made again only after a player joined or left.
    pub fn by_index(&mut self) -> &[PlayerId] {
        if self.stale {
            self.by_index = self.slots.iter().flatten().copied().collect();
            self.stale = false;
        }
        &self.by_index
    }

    /// The player phase's walk under `shuffle_pid_order` (reference Server.java:962-971): the players of the slots
    /// `order` names, in its order.
    pub fn in_pid_order(&self, order: &[i32]) -> Vec<PlayerId> {
        order.iter().filter_map(|&pid| self.slots[pid as usize]).collect()
    }

    /// [`Roster::by_index`] for a reader that cannot write: the list made now.
    pub fn by_index_now(&self) -> Vec<PlayerId> {
        self.slots.iter().flatten().copied().collect()
    }

    /// `World.getPlayer(hash)`: the first player of the world list, in join order, with this hash.
    pub fn online(&self, arena: &Arena<Player>, hash: i64) -> Option<PlayerId> {
        self.by_hash.get(hash, &self.hashed(arena, &self.players))
    }

    /// The first player with this hash by server index.
    pub fn first_by_index(&self, arena: &Arena<Player>, hash: i64) -> Option<PlayerId> {
        self.by_hash.first_by_index(hash, &self.hashed(arena, &self.by_index_now()))
    }

    /// What every table and each player's membership say of each player they hold: empty when they agree that a
    /// player is in the world exactly when it is in all of them, its membership in the world and not removed.
    pub fn disagreements(&self, arena: &Arena<Player>) -> Vec<String> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        if !self.players.iter().all(|p| seen.insert(*p)) {
            out.push("a player twice in the world list".to_string());
        }
        let mut in_slots = 0;
        for (i, slot) in self.slots.iter().enumerate() {
            let Some(id) = slot else { continue };
            in_slots += 1;
            let p = arena.get(id.0);
            if p.index != i as i32 {
                out.push(format!("{} in slot {i} with index {}", p.username, p.index));
            }
            if !seen.contains(id) {
                out.push(format!("{} in slot {i}, not in the list", p.username));
            }
        }
        if in_slots != self.players.len() {
            out.push(format!("{} in the list, {in_slots} in slots", self.players.len()));
        }
        for id in &self.players {
            let p = arena.get(id.0);
            if !p.membership.in_world() {
                out.push(format!("{} in the world list as {}", p.username, p.membership.state().name()));
            }
            if p.mob.removed {
                out.push(format!("{} in the world list, removed", p.username));
            }
            if self.online(arena, p.username_hash).is_none() {
                out.push(format!("{} not found by its hash", p.username));
            }
        }
        out
    }
}
