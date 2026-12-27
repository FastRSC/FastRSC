//! `fastrsc.server.social.Backbone` and `LocalBackbone`: what a world's socials read and reach beyond themselves:
//! the accounts that exist, who is online where, the private message count, and the players of every world. Design
//! §8 makes socials deployment-wide; [`LocalBackbone`] is the single-world implementation, which does what upstream
//! does within its one world. A cross-world implementation keeps the same contract:
//!
//! - [`Backbone::account`] and [`online`] answer at once, from an in-memory view the game thread may read while it
//!   ticks: upstream asks its database and its own world list in the same tick (FriendHandler.java:40, :65).
//! - [`publish`] and [`send`] hand a [`Notice`] to the worlds it concerns. On another world it applies at that
//!   world's next tick boundary (design §8); on this world it applies at once, as upstream writes to the other
//!   player there and then.
//! - Every value a notice carries is data, so it can cross a process.

use super::map_session::MapSession;
use super::notice::Notice;
use super::peer::{Peer, Presence, World};
use super::staff_order::StaffOrder;
use crate::fault::Fault;
use crate::market::auction_news::AuctionNews;
use crate::model::{GameWorld, PlayerId};
use crate::persist::Completion;
pub use crate::persist::character_store::Account;
use std::collections::HashMap;
use std::rc::Rc;

/// What the deployment's other worlds sent, one thing at a time, as this world applies it at its tick boundary
/// (`Backbone.tickBoundary`): what Java's backbone hands its receivers there, in the order it hands them.
#[derive(Clone, Debug, PartialEq)]
pub enum Arrival {
    /// `Notice.Receiver.everyone`.
    Everyone(Notice),
    /// `Notice.Receiver.one`: the player with the hash; sent by world `from`, at `at` on the bus.
    One { to: i64, notice: Notice, from: i32, at: i64 },
    /// `staffReceiver`.
    Staff(StaffOrder),
    /// `auctionReceiver`.
    Auction(AuctionNews),
    /// `mapSessionReceiver`.
    MapSession(MapSession),
    /// `mapYieldReceiver`: a deliberate deviation (design §2, D-map-control).
    MapYield(String),
    /// A clan message, in the bus's order, for the world's clan book ([`super::clan_book::ClanBook::received`]).
    Clan { kind: i32, from: i32, instance: i64, body: Vec<u8> },
    /// `ClanBook.Listener.elsewhere`: the member came online, or went offline, on another clan world.
    ClanElsewhere { username: String, online: bool },
    /// A change to the name's socials, at `at` on the bus; `session`, the number of this world's session that made it,
    /// none for another world's: every world reads each, the one that sent it too.
    /// A deliberate deviation (design §2, D-socials-every-realm).
    Social { hash: i64, at: i64, session: Option<i64>, change: super::notice::SocialChange },
    /// The bus lost messages this world had yet to read: its players' socials may miss changes their saves would
    /// then store as the bus's. A deliberate deviation (design §2, D-socials-every-realm).
    SocialsLost,
    /// What Java's backbone throws on the game thread, at the boundary or at the call that met it: the world's to
    /// fail on.
    Fault(Fault),
}

/// This world's players as its backbone reads them (`local`, `localPlayers`): each as [`local_presence`] has it.
pub trait LocalPlayers {
    /// This world's player with the hash (`World.getPlayer(long)`), none for none.
    fn peer(&self, username_hash: i64) -> Option<Presence>;
    /// Every player of this world, in world-list order.
    fn players(&self) -> Vec<Presence>;
    /// How many players this world has.
    fn count(&self) -> usize {
        self.players().len()
    }
}

/// `Friends.peer`: this world's player `p` as another world reads it, its friends in its list's order and its
/// ignores in theirs.
pub fn local_presence(world: &GameWorld, p: PlayerId) -> Presence {
    let player = world.player(p);
    Presence {
        username_hash: player.username_hash,
        username: player.username.clone(),
        former_name: player.former_name.clone(),
        block_private: player.privacy_setting(1, player.profile.custom_privacy_options),
        friends: player.friends.keys().copied().collect(),
        ignores: player.ignores.iter().copied().collect(),
        is_mod: player.is_mod(),
        has_elevated_privileges: player.has_elevated_privileges(),
        icon: crate::view::icon(world, player),
        index: player.index,
        world: World { number: 0, name: String::new() },
    }
}

/// The world's players read through `world`, which is the backbone's own while it reads them: the backbone is
/// taken out of the world for the read ([`with_local`]).
struct WorldPlayers<'a>(&'a GameWorld);

impl LocalPlayers for WorldPlayers<'_> {
    fn peer(&self, username_hash: i64) -> Option<Presence> {
        self.0.online_player(username_hash).map(|p| local_presence(self.0, p))
    }

    fn players(&self) -> Vec<Presence> {
        self.0.roster.players().iter().map(|&p| local_presence(self.0, p)).collect()
    }

    fn count(&self) -> usize {
        self.0.roster.players().len()
    }
}

/// Holds the world's place while its backbone reads the world's players.
struct Detached;

impl Backbone for Detached {
    fn account(&self, _username: &str) -> Option<Account> {
        None
    }
    fn put(&mut self, _a: Account) {}
    fn renamed(&mut self, _former_name: &str, _now: Account) {}
    fn next_private_message(&mut self) -> i32 {
        0
    }
}

/// `f` on the world's backbone with this world's players: the backbone is out of the world while `f` runs, which
/// reads the players only.
pub fn with_local<T>(world: &mut GameWorld, f: impl FnOnce(&mut dyn Backbone, &dyn LocalPlayers) -> T) -> T {
    let mut b = std::mem::replace(&mut world.social.backbone, Box::new(Detached));
    let out = f(&mut *b, &WorldPlayers(world));
    world.social.backbone = b;
    out
}

/// What a backbone keeps and reaches besides this world's own players, which the world reads itself ([`online`],
/// [`publish`], [`send`]). Each default is one world's: it reaches no other.
pub trait Backbone {
    /// `getProperUsernameCapitalization` (MySqlQueries.java:95): the account whose username equals `username`
    /// ignoring case, as its last save left it; none for none.
    fn account(&self, username: &str) -> Option<Account>;

    /// An account made, or saved with its group, on this world: the account index follows the store.
    fn put(&mut self, a: Account);

    /// An account renamed on this world: the index forgets the old name and has the account under its new one.
    fn renamed(&mut self, former_name: &str, now: Account);

    /// `Server.incrementPrivateMessagesSent` (Server.java:1285-1287): one more, and the count after it.
    fn next_private_message(&mut self) -> i32;

    /// The player online with this hash on another world of the deployment: the one in this world's realm, else
    /// another realm's.
    fn online_elsewhere(&self, _username_hash: i64) -> Option<Rc<Presence>> {
        None
    }

    /// Every session of the name online on the deployment's other worlds, one a realm; `here` whether this world
    /// has a player of the name, which then stands for this world's realm.
    fn sessions_elsewhere(&self, _username_hash: i64, _here: bool) -> Vec<Rc<Presence>> {
        Vec::new()
    }

    /// Hands `n` to every other world, which applies it to its players at its next tick boundary. `subject` is this
    /// world's player the notice is about, as it stands, none when none is here: its presence goes first.
    fn publish_elsewhere(&mut self, _n: &Notice, _subject: Option<Presence>) {}

    /// Hands `n` to the world `session` is on, for that player; `subject` as for [`Backbone::publish_elsewhere`].
    fn send_elsewhere(&mut self, _session: &Presence, _n: &Notice, _subject: Option<Presence>) {}

    /// Hands the change this world's session `session` made to the name's socials to every world, this one too, each
    /// reading it at its place on the bus and the name's other sessions making it; never here. Whether it went: one
    /// world's backbone has no bus. `subject` as for [`Backbone::publish_elsewhere`].
    /// A deliberate deviation (design §2, D-socials-every-realm).
    fn twins(
        &mut self,
        _username_hash: i64,
        _session: i64,
        _change: &super::notice::SocialChange,
        _subject: Option<Presence>,
    ) -> bool {
        false
    }

    /// The place on the bus up to which this world has read every message, where the bus keeps its messages for a login
    /// to read the changes to a name's socials since its stored ones; none without such a bus. A player's lists hold
    /// exactly the changes of its name up to it but those its session sent that have yet to come back.
    /// A deliberate deviation (design §2, D-socials-every-realm).
    fn read_through(&self) -> Option<i64> {
        None
    }

    /// Applies `n` on every other world its channel reaches, at that world's next tick boundary, and never here: a
    /// global chat line, which its own world queues itself.
    fn elsewhere(&mut self, _n: Notice) {}

    /// Hands `o` to the other worlds it concerns, which apply it at their next tick boundary; never here.
    fn staff_elsewhere(&mut self, _o: StaffOrder) {}

    /// Hands `o` to every world, this one among them, each applying it at its next tick boundary. One world's
    /// backbone has no boundary of its own to apply it at.
    fn staff_everywhere(&mut self, _o: StaffOrder) -> Result<(), Fault> {
        Err(Fault::not_built("Backbone.staffEverywhere: one world's backbone applies no staff orders"))
    }

    /// This world's player with that hash changed what another world reads of it: its friends, its ignores, a
    /// privacy setting or its group. A backbone that replicates players sends their presence again at its next
    /// boundary.
    fn socials_changed(&mut self, _username_hash: i64) {}

    /// `Backbone.tickBoundary`, one arrival at a time: the next thing another world sent for this world, none when
    /// the boundary is done. The first call of a boundary takes what arrived; after the last arrival the backbone
    /// sends what changed in this world's players that no notice carried.
    fn boundary_next(&mut self, _local: &dyn LocalPlayers) -> Option<Arrival> {
        None
    }

    /// The boundary's end, after the clans settled: what changed in this world's players that no notice carried,
    /// sent.
    fn boundary_end(&mut self, _local: &dyn LocalPlayers) -> Result<(), Fault> {
        Ok(())
    }

    /// The tick's end: what the backbone held of the tick's changes to this world's players goes to the bus.
    fn tick_end(&mut self) {}

    /// Lockstep, before the clans' writes: what changed in this world's players this tick sent, and everything
    /// posted written (`SharedBackbone.flush`'s first part).
    fn flush(&mut self, _local: &dyn LocalPlayers) -> Completion<()> {
        Completion::done(())
    }

    /// Lockstep, after the clans' writes: what they posted written.
    fn flush_after_clans(&mut self) -> Completion<()> {
        Completion::done(())
    }

    /// Lockstep: everything on the bus for this world has arrived, to apply at the next boundary.
    fn catch_up(&mut self) -> Completion<()> {
        Completion::done(())
    }

    /// Whether each marked boundary is checked against a comparison of every player: the test capability.
    fn check_marks(&mut self, _check: bool) {}

    /// The world's log, for the failures of the bus's writer and reader, the clan writer and the heartbeat.
    fn log(&mut self, _log: std::sync::Arc<dyn Fn(&str) + Send + Sync>) {}

    /// Hands the name of a character world `world` holds for a map login to that world.
    /// A deliberate deviation (design §2, D-map-control).
    fn map_yield(&mut self, _world: i32, _name: &str) {}

    /// An account change's state into the account index, when it is later than the last this world took of the
    /// account; whether it was. A world on its own takes every one.
    fn changed(&mut self, a: &super::staff_order::AccountChanged) -> bool {
        self.put(Account {
            username: a.state.username.clone(),
            former_name: a.state.former_name.clone(),
            group_id: a.state.rank,
        });
        true
    }
}

/// The backbone of one world, upstream's own scope: the accounts its store holds, its own players as the only ones
/// online, and every notice applied to them at once. Game thread only.
#[derive(Default)]
pub struct LocalBackbone {
    /// The players table as an index, by lower-cased username: what `LOWER(username) = LOWER(?)` matches.
    accounts: HashMap<String, Account>,
    private_messages_sent: i32,
}

impl LocalBackbone {
    /// `stored`: every account the store holds at boot.
    pub fn new(stored: Vec<Account>) -> LocalBackbone {
        let mut b = LocalBackbone::default();
        for a in stored {
            b.put(a);
        }
        b
    }
}

fn key(username: &str) -> String {
    fastrsc_java::string::to_lower_case(username)
}

impl Backbone for LocalBackbone {
    fn account(&self, username: &str) -> Option<Account> {
        self.accounts.get(&key(username)).cloned()
    }

    fn put(&mut self, a: Account) {
        self.accounts.insert(key(&a.username), a);
    }

    fn renamed(&mut self, former_name: &str, now: Account) {
        self.accounts.remove(&key(former_name));
        self.put(now);
    }

    fn next_private_message(&mut self) -> i32 {
        self.private_messages_sent = self.private_messages_sent.wrapping_add(1);
        self.private_messages_sent
    }
}

/// `Backbone.online`: `World.getPlayer(usernameHash)` across the deployment: the player online with this hash, or
/// none. A name may be online once in each realm: the session given is this world's player, else the one in this
/// world's realm, else another realm's, the one a friend's status shows.
/// A deliberate deviation (design §2, D-pm-every-realm).
pub fn online(world: &GameWorld, username_hash: i64) -> Option<Peer> {
    match world.online_player(username_hash) {
        Some(p) => Some(Peer::Here(p)),
        None => world.social.backbone.online_elsewhere(username_hash).map(Peer::Elsewhere),
    }
}

/// `Backbone.sessions`: every session of the name online in the deployment, one a realm, [`online`]'s first; empty
/// when it is offline.
pub fn sessions(world: &GameWorld, username_hash: i64) -> Vec<Peer> {
    let mut out: Vec<Peer> = world.online_player(username_hash).map(Peer::Here).into_iter().collect();
    let here = !out.is_empty();
    out.extend(world.social.backbone.sessions_elsewhere(username_hash, here).into_iter().map(Peer::Elsewhere));
    out
}
