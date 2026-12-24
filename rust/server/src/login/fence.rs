//! The account fence (`fastrsc.server.login.Fence`).

use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};
use crate::persist::RowRef;
use fastrsc_world::LongMap;
use std::collections::BTreeMap;

/// Where a fenced account's player is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Answered and loaded, its join held.
    Loaded,
    /// In the world.
    InWorld,
    /// Out of the world, its final save not yet answered.
    Departing,
}

impl Hold {
    /// `Enum.name`.
    pub fn name(self) -> &'static str {
        match self {
            Hold::Loaded => "LOADED",
            Hold::InWorld => "IN_WORLD",
            Hold::Departing => "DEPARTING",
        }
    }
}

/// One fenced account.
#[derive(Clone, Debug)]
pub struct Entry {
    pub player: PlayerId,
    /// The username hash the account was fenced under, whatever the player is named by its release.
    pub hash: i64,
    pub hold: Hold,
    /// The final row once taken; none before, or while it could not be built.
    pub row: Option<RowRef>,
    /// Whether the store has a try of the final save it has not answered.
    pub asked: bool,
}

/// The account fence (docs/item-integrity.md §15.4): every account this world holds, by username hash, from the
/// login's answer to its release. A login of a fenced account is refused "already logged in" (4). A departing
/// player's fence owns its final save: the row every try writes, and whether the store has that try now. It is
/// released only when the final save is answered committed or refused as its session lost, or when an admission is
/// not made. Game thread.
#[derive(Default)]
pub struct Fence {
    /// Each entry under the number it was made with: both tables name an entry by it, as the Java's hold one object.
    entries: BTreeMap<u64, Entry>,
    made: u64,
    by_hash: LongMap<u64>,
    by_player: BTreeMap<PlayerId, u64>,
}

impl Fence {
    pub fn new() -> Fence {
        Fence::default()
    }

    fn hashed(&self, username_hash: i64) -> Option<&Entry> {
        self.by_hash.get(username_hash).map(|n| &self.entries[n])
    }

    /// Whether the account of `username_hash` is held here.
    pub fn holds(&self, username_hash: i64) -> bool {
        self.by_hash.get(username_hash).is_some()
    }

    /// The player that holds the account of `username_hash` here; none for none.
    pub fn player(&self, username_hash: i64) -> Option<PlayerId> {
        self.hashed(username_hash).map(|e| e.player)
    }

    /// `p`'s entry; none when it is not fenced.
    pub fn of(&self, p: PlayerId) -> Option<&Entry> {
        self.by_player.get(&p).map(|n| &self.entries[n])
    }

    /// `p` answered and loaded: its account fenced.
    pub fn loaded(&mut self, world: &GameWorld, p: PlayerId) -> Result<(), Fault> {
        let player = world.player(p);
        let hash = player.username_hash;
        if let Some(was) = self.hashed(hash) {
            return Err(Fault::illegal_state(format!("{} is fenced already, as {}", player.username, was.hold.name())));
        }
        self.made += 1;
        self.entries.insert(self.made, Entry { player: p, hash, hold: Hold::Loaded, row: None, asked: false });
        self.by_hash.put(hash, self.made);
        self.by_player.insert(p, self.made);
        Ok(())
    }

    /// `p` is in the world.
    pub fn admitted(&mut self, world: &GameWorld, p: PlayerId) -> Result<(), Fault> {
        self.entry(world, p)?.hold = Hold::InWorld;
        Ok(())
    }

    /// `p` left the world: its final save the fence's.
    pub fn departing(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        self.entry(world, p)?.hold = Hold::Departing;
        world.player_mut(p).departing = true;
        Ok(())
    }

    pub fn row(&self, p: PlayerId) -> Option<&RowRef> {
        self.of(p).and_then(|e| e.row.as_ref())
    }

    pub fn set_row(&mut self, world: &GameWorld, p: PlayerId, row: Option<RowRef>) -> Result<(), Fault> {
        self.entry(world, p)?.row = row;
        Ok(())
    }

    pub fn set_asked(&mut self, p: PlayerId, asked: bool) {
        if let Some(n) = self.by_player.get(&p) {
            self.entries.get_mut(n).expect("an entry a table names").asked = asked;
        }
    }

    /// The account is free here.
    pub fn release(&mut self, world: &mut GameWorld, p: PlayerId) {
        if let Some(n) = self.by_player.remove(&p) {
            let hash = self.entries[&n].hash;
            if self.by_hash.get(hash) == Some(&n) {
                self.by_hash.remove(hash);
            }
            self.entries.remove(&n);
        }
        world.player_mut(p).departing = false;
    }

    fn entry(&mut self, world: &GameWorld, p: PlayerId) -> Result<&mut Entry, Fault> {
        match self.by_player.get(&p) {
            Some(n) => Ok(self.entries.get_mut(n).expect("an entry a table names")),
            None => Err(Fault::illegal_state(format!("{} is not fenced", world.player(p).username))),
        }
    }

    /// The departing players, by username.
    pub fn departing_players(&self, world: &GameWorld) -> Vec<PlayerId> {
        self.players(world, |e| e.hold == Hold::Departing)
    }

    /// The departing players whose final save the store does not have now, by username.
    pub fn departing_unasked(&self, world: &GameWorld) -> Vec<PlayerId> {
        self.players(world, |e| e.hold == Hold::Departing && !e.asked)
    }

    /// Where the fence's two tables disagree: empty while each entry is in both, under the hash it was fenced under.
    pub fn disagreements(&self, world: &GameWorld) -> Vec<String> {
        let mut out = Vec::new();
        if self.by_hash.size() != self.by_player.len() {
            out.push(format!("{} accounts fenced by hash, {} by player", self.by_hash.size(), self.by_player.len()));
        }
        for n in self.by_player.values() {
            let e = &self.entries[n];
            if self.by_hash.get(e.hash) != Some(n) {
                out.push(format!("{} fenced by player, not by its hash", world.player(e.player).username));
            }
        }
        out
    }

    /// Every entry a player is fenced by, for the membership check.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.by_player.values().map(|n| &self.entries[n])
    }

    fn players(&self, world: &GameWorld, which: impl Fn(&Entry) -> bool) -> Vec<PlayerId> {
        let mut out: Vec<PlayerId> = self.entries().filter(|e| which(e)).map(|e| e.player).collect();
        out.sort_by(|a, b| {
            fastrsc_java::string::compare_to(&world.player(*a).username, &world.player(*b).username).cmp(&0)
        });
        out
    }
}
