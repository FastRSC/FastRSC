//! `fastrsc.backbone.social.SharedBackbone`: the deployment-wide backbone (design §8): socials across every world,
//! over the bus. Game thread only.
//!
//! - At once, from memory. [`Backbone::account`] reads an index of every identity of the deployment, its group this
//!   realm's; `online` reads this world's own players first, then the presence other worlds replicate.
//! - Here at once, elsewhere at a tick boundary. A notice applies to this world's players when it is published or
//!   sent, as upstream's does; other worlds apply it at their next tick boundary, in the bus's order.
//! - Presence first. Before a notice about a player leaves, that player's presence goes, so the world that applies
//!   the notice reads the player as it was when the notice was made. At each tick boundary every player of this world
//!   whose socials changed sends its presence again: each one marked changed, or, on a world that marks none, every
//!   player compared.
//! - Epochs. Presence carries the session's epoch: after a hop, the old world's late retire cannot remove the new
//!   world's presence.
//! - A world that goes down takes its players' presence with it, and each reads as logged out to every other world.
//! - Global chat is every world's: a line goes to every other world (`elsewhere`), whose global chat queues it at its
//!   next tick boundary.
//! - Clans are every clan world's (`SharedClans`): a world whose conf has clans follows them, and its players'
//!   presence says so, so a member online there shows online to its clan everywhere.
//! - A name online in two realms has a session, and a presence, in each, its epoch that realm's:
//!   a deliberate deviation (design §2, D-session-per-realm). `online` gives the one a friend's status shows: this world's player,
//!   else the one in this world's realm, else another realm's (D-pm-every-realm). A notice about the player from
//!   another world applies here only while its session is that one, and a logout only where it was, so a status
//!   moves from one realm's world to the other's and never reads offline between. A private message or a friend
//!   update for the name reaches each of its sessions once; a change to its socials reaches its sessions in the other
//!   realms (`twins`, D-socials-every-realm).
//!
//! The engine applies what arrives: [`Backbone::boundary_next`] gives it one [`Arrival`] at a time, each in the order
//! Java's backbone hands its receivers them, and reads this world's players through [`LocalPlayers`].

use super::wire::{self, Presence as WirePresence};
use crate::bus::{Delivery, EVERY_WORLD, Endpoint, Log, Message, Snapshot};
use crate::world_node::Node;
use fastrsc_server::fault::Fault;
use fastrsc_server::market::auction_news::AuctionNews;
use fastrsc_server::persist::Completion;
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::social::backbone::{Account, Arrival, Backbone, LocalPlayers};
use fastrsc_server::social::notice::Notice;
use fastrsc_server::social::peer::{Presence, World};
use fastrsc_server::social::staff_order::{AccountChanged, StaffOrder};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

/// A player of another world, as its presence last read: the wire's, and the engine's peer of it.
#[derive(Clone, Debug)]
struct RemotePeer {
    presence: WirePresence,
    peer: Rc<Presence>,
}

impl RemotePeer {
    fn new(p: WirePresence) -> RemotePeer {
        let peer = Rc::new(Presence {
            username_hash: p.hash,
            username: p.username.clone(),
            former_name: p.former_name.clone(),
            block_private: p.block_private,
            friends: p.friends.clone(),
            ignores: p.ignores.clone(),
            is_mod: p.r#mod,
            has_elevated_privileges: p.elevated,
            icon: p.icon,
            index: p.index,
            world: World { number: p.world, name: p.world_name.clone() },
        });
        RemotePeer { presence: p, peer }
    }

    fn same(&self, o: &RemotePeer) -> bool {
        Rc::ptr_eq(&self.peer, &o.peer)
    }
}

/// Players of other worlds, by hash, then by realm id: one session a realm. Shared with the world's clans, which ask
/// whether a member is online on another clan world.
#[derive(Default)]
pub struct Remote {
    by_hash: HashMap<i64, BTreeMap<i32, RemotePeer>>,
}

impl Remote {
    /// The name's session on another world that has clans, the first realm's; none for none.
    fn clan_peer(&self, hash: i64) -> Option<RemotePeer> {
        self.by_hash.get(&hash)?.values().find(|r| r.presence.clans).cloned()
    }

    /// Whether a player of this name is online on another world that has clans.
    pub fn online_elsewhere(&self, username: &str) -> bool {
        self.clan_peer(username_to_hash(username)).is_some()
    }

    /// The number of the other clan world a player of this name is online on, 0 for none.
    pub fn clan_world_of(&self, username: &str) -> i32 {
        self.clan_peer(username_to_hash(username)).map_or(0, |r| r.presence.world)
    }
}

/// The engine's view of what a world's players' presence was last sent as, and whether it has clans.
pub struct SharedBackbone {
    node: Node,
    endpoint: Arc<dyn Endpoint>,
    realm: String,
    /// This world's realm's id, which scopes its players' presence.
    realm_id: i32,
    world: World,
    accounts: HashMap<String, Account>,
    /// The version of each account an account change's notification brought, by the account's id.
    versions: HashMap<i64, i64>,
    epoch_of: Box<dyn Fn(i64) -> i64>,
    /// Whether the world marks every change to what its players' presence carries (`socials_changed`); the
    /// boundary then sends only theirs, and those whose session epoch moved.
    marked: bool,
    /// Whether each marked boundary is checked against a comparison of every player: the test capability.
    check_marks: bool,
    /// The players marked since the last boundary, in the order marked.
    changed: HashSet<i64>,
    changed_order: Vec<i64>,
    /// Hashes whose session epoch moved, from the store's threads.
    epochs_moved: Arc<Mutex<VecDeque<i64>>>,
    log: Log,
    /// The message kinds passed over as unknown, each logged once.
    unknown_kinds: HashSet<i32>,
    remote: Rc<RefCell<Remote>>,
    /// The realm of each world a presence came from, by number.
    realm_of_world: HashMap<i32, i32>,
    /// This world's players' presence as last sent, by hash.
    sent: BTreeMap<i64, WirePresence>,
    /// The friend and ignore lists as each peer last listed them, unsorted: an unchanged list is not sorted again.
    listed: HashMap<i64, (Vec<i64>, Vec<i64>)>,
    private_messages_sent: i32,
    dropped: i64,
    /// Whether this world has clans (`want_clans`).
    clans_here: bool,
    /// The boundary under way: what arrived, still to apply, and what the last one applied brought.
    boundary: Option<VecDeque<Delivery>>,
    out: VecDeque<Arrival>,
    /// The place on the bus of the last message this world has applied, on a bus that keeps its messages; none on
    /// another (D-socials-every-realm).
    through: Option<i64>,
}

fn lower(name: &str) -> String {
    fastrsc_java::string::to_lower_case(name)
}

impl SharedBackbone {
    /// `stored` every account of the deployment, as the store reads them for this realm, read after the node joined
    /// the bus; `epoch_of` the session epoch this world holds for a player's hash; `clans_here` whether this world
    /// has clans: it then loads and follows the deployment's (its book is [`super::shared_clans`]'s, which reads
    /// [`SharedBackbone::remote`]); `marked` whether the world tells `socials_changed` of every change to its players'
    /// friends, ignores, privacy settings and group, and [`SharedBackbone::epoch_moved`] of every change to a session
    /// epoch.
    pub fn new(
        node: &Node,
        stored: Vec<Account>,
        epoch_of: Box<dyn Fn(i64) -> i64>,
        clans_here: bool,
        marked: bool,
    ) -> Result<SharedBackbone, Fault> {
        let endpoint = node.endpoint.clone();
        let mut b = SharedBackbone {
            node: node.clone(),
            endpoint: endpoint.clone(),
            realm: node.realm.clone(),
            realm_id: i32::from(node.realm_id),
            world: World { number: node.number, name: node.name.clone() },
            accounts: HashMap::new(),
            versions: HashMap::new(),
            epoch_of,
            marked,
            check_marks: false,
            changed: HashSet::new(),
            changed_order: Vec::new(),
            epochs_moved: Arc::default(),
            log: Arc::new(|line| eprintln!("{line}")),
            unknown_kinds: HashSet::new(),
            remote: Rc::default(),
            realm_of_world: HashMap::new(),
            sent: BTreeMap::new(),
            listed: HashMap::new(),
            private_messages_sent: 0,
            dropped: 0,
            through: (endpoint.read_through() >= 0).then(|| endpoint.joined().head),
            clans_here,
            boundary: None,
            out: VecDeque::new(),
        };
        for a in stored {
            b.put(a);
        }
        for m in &endpoint.joined().state {
            if m.kind == wire::PRESENCE {
                b.present(wire::read_presence(&m.body)?);
            }
        }
        Ok(b)
    }

    /// The players of other worlds, which the world's clans read.
    pub fn remote(&self) -> Rc<RefCell<Remote>> {
        self.remote.clone()
    }

    /// What tells this backbone a session epoch moved, from any thread (`epochMoved`).
    pub fn epoch_moved_hook(&self) -> Arc<dyn Fn(i64) + Send + Sync> {
        let q = self.epochs_moved.clone();
        Arc::new(move |hash| q.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push_back(hash))
    }

    /// Notices that arrived for a player no longer online anywhere this world can see.
    pub fn dropped(&self) -> i64 {
        self.dropped
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    fn remote_of(&self, hash: i64, realm: i32) -> Option<RemotePeer> {
        self.remote.borrow().by_hash.get(&hash)?.get(&realm).cloned()
    }

    fn clan_peer(&self, hash: i64) -> Option<RemotePeer> {
        self.remote.borrow().clan_peer(hash)
    }

    /// The name's presence elsewhere changed from `before`, its clan world's peer then: its clan, everywhere, hears
    /// when it comes online or goes offline on a clan world.
    fn remote_changed(&mut self, hash: i64, before: Option<RemotePeer>) {
        let after = self.clan_peer(hash);
        if self.clans_here && before.is_some() != after.is_some() {
            let online = after.is_some();
            let username = after.or(before).map(|r| r.presence.username).unwrap_or_default();
            self.out.push_back(Arrival::ClanElsewhere { username, online });
        }
    }

    fn put_remote(&mut self, r: RemotePeer) {
        let (hash, realm, world) = (r.presence.hash, r.presence.realm, r.presence.world);
        self.remote.borrow_mut().by_hash.entry(hash).or_default().insert(realm, r);
        self.realm_of_world.insert(world, realm);
    }

    fn remove_remote(&mut self, hash: i64, realm: i32) {
        let mut remote = self.remote.borrow_mut();
        if let Some(of) = remote.by_hash.get_mut(&hash) {
            of.remove(&realm);
            if of.is_empty() {
                remote.by_hash.remove(&hash);
            }
        }
    }

    /// The name's session in this world's realm: this world's player, else another world's.
    fn own_realm(&self, hash: i64, local: &dyn LocalPlayers) -> Option<Shown> {
        if local.peer(hash).is_some() {
            return Some(Shown::Here);
        }
        self.remote_of(hash, self.realm_id).map(Shown::Remote)
    }

    /// `online`: this world's player, else the one in this world's realm, else another realm's.
    fn online(&self, hash: i64, local: &dyn LocalPlayers) -> Option<Shown> {
        if let Some(s) = self.own_realm(hash, local) {
            return Some(s);
        }
        let remote = self.remote.borrow();
        remote.by_hash.get(&hash).and_then(|of| of.values().next().cloned()).map(Shown::Remote)
    }

    /// Lockstep: everything on the bus for this world has arrived, to apply at the next boundary.
    pub fn catch_up_now(&self) -> Completion<()> {
        self.endpoint.catch_up()
    }

    fn post(&self, m: Message) {
        self.endpoint.post(m);
    }

    fn sweep(&mut self, local: &dyn LocalPlayers) -> Result<(), Fault> {
        if !self.marked {
            return self.sweep_all(&local.players());
        }
        let moved: Vec<i64> =
            self.epochs_moved.lock().unwrap_or_else(std::sync::PoisonError::into_inner).drain(..).collect();
        for h in moved {
            self.socials_changed(h);
        }
        if !self.changed_order.is_empty() {
            // Only a changed player's presence can differ from what was sent; theirs go in world-list order.
            let mut due: Vec<Presence> = self.changed_order.iter().filter_map(|&h| local.peer(h)).collect();
            self.changed.clear();
            self.changed_order.clear();
            due.sort_by_key(|p| p.index);
            for p in due {
                self.refresh(p.username_hash, Some(&p))?;
            }
        }
        // Each player's presence is sent at its login and retired at its logout; any more than the players here are
        // presences of players gone, retired as the full sweep retires them.
        // Nothing here changes the world's players: each read of them finds the same.
        if self.sent.len() > local.count() {
            self.sweep_all(&local.players())?;
        }
        if self.check_marks {
            for p in &local.players() {
                if self.stale(p) {
                    return Err(Fault::illegal_state(format!(
                        "the presence of {} changed unmarked: a comparison of every player would send it again",
                        p.username
                    )));
                }
            }
        }
        Ok(())
    }

    /// Whether `p`'s presence differs from what was last sent for it, as `refresh` would find, without sending. The
    /// epoch is left out: the store moves it on its own threads and queues the move for the next boundary.
    fn stale(&self, p: &Presence) -> bool {
        let hash = p.username_hash;
        let Some(was) = self.sent.get(&hash) else {
            return true;
        };
        let now = self.presence_of(p, was.epoch, sorted(&p.friends), sorted(&p.ignores));
        !now.same_as(Some(was))
    }

    fn presence_of(&self, p: &Presence, epoch: i64, friends: Vec<i64>, ignores: Vec<i64>) -> WirePresence {
        WirePresence {
            hash: p.username_hash,
            epoch,
            world: self.world.number,
            instance: self.endpoint.instance(),
            world_name: self.world.name.clone(),
            username: p.username.clone(),
            former_name: p.former_name.clone(),
            block_private: p.block_private,
            r#mod: p.is_mod,
            elevated: p.has_elevated_privileges,
            icon: p.icon,
            index: p.index,
            friends,
            ignores,
            clans: self.clans_here,
            realm: self.realm_id,
        }
    }

    /// Every player's presence compared, and every one sent for a player no longer here retired, in hash order.
    fn sweep_all(&mut self, players: &[Presence]) -> Result<(), Fault> {
        let mut here = HashSet::new();
        for p in players {
            here.insert(p.username_hash);
            self.refresh(p.username_hash, Some(p))?;
        }
        let gone: Vec<i64> = self.sent.keys().copied().filter(|h| !here.contains(h)).collect();
        for hash in gone {
            self.refresh(hash, None)?;
        }
        Ok(())
    }

    /// One delivery, as Java's `tickBoundary` applies it, its arrivals queued in order.
    fn delivered(&mut self, d: Delivery, local: &dyn LocalPlayers) -> Result<(), Fault> {
        match d {
            Delivery::Received(m) => {
                if self.through.is_some() {
                    self.through = Some(m.id);
                }
                self.received(m, local)
            }
            Delivery::WorldDown { world, instance } => {
                self.world_down(world, instance, local);
                Ok(())
            }
            Delivery::Resync(s) => {
                if self.through.is_some() {
                    // Every change to a name's socials between the last message applied and the snapshot's head is
                    // lost to this world.
                    self.through = Some(s.head);
                    self.out.push_back(Arrival::SocialsLost);
                }
                self.resync(&s, local)
            }
        }
    }

    fn received(&mut self, m: Message, local: &dyn LocalPlayers) -> Result<(), Fault> {
        match m.kind {
            wire::PRESENCE => {
                let key = m.key.as_ref().ok_or_else(Fault::null_pointer)?;
                if key.retire {
                    let hash = key.key;
                    if let Some(r) = self.remote_of(hash, key.scope)
                        && r.presence.epoch <= key.epoch
                    {
                        let clan = self.clan_peer(hash);
                        self.remove_remote(hash, key.scope);
                        self.remote_changed(hash, clan);
                    }
                } else {
                    self.present(wire::read_presence(&m.body)?);
                }
            }
            wire::NOTICE_ALL => {
                if let Some(n) = self.arrived(wire::read_notice(&m.body)?, m.from, local) {
                    self.out.push_back(Arrival::Everyone(n));
                }
            }
            wire::NOTICE_ONE => {
                if let Some(n) = self.arrived(wire::read_notice(&m.body)?, m.from, local) {
                    let to = wire::notice_to(&m.body)?;
                    self.out.push_back(Arrival::One { to, notice: n, from: m.from, at: m.id });
                }
            }
            wire::ACCOUNT => {
                // An account made elsewhere: registered on another world, imported, or made by the tools.
                let a = wire::read_account(&m.body)?;
                self.put(Account { username: a.username, former_name: a.former_name, group_id: a.group_id });
            }
            wire::STAFF => {
                let s = match wire::read_staff(&m.body) {
                    Ok(s) => s,
                    // An order a newer server has and this one does not.
                    Err(e) if wire::unknown(&e) => {
                        self.pass_over(&m);
                        return Ok(());
                    }
                    Err(e) => return Err(e),
                };
                self.staff_received(s);
            }
            wire::AUCTION => {
                let n = match wire::read_auction(&m.body) {
                    Ok(n) => n,
                    Err(e) if wire::unknown(&e) => {
                        self.pass_over(&m);
                        return Ok(());
                    }
                    Err(e) => return Err(e),
                };
                let realm = match &n {
                    AuctionNews::Rows { realm, .. } | AuctionNews::Sold { realm, .. } => realm,
                };
                if *realm == self.realm {
                    self.out.push_back(Arrival::Auction(n));
                }
            }
            wire::MAP_SESSION => match wire::read_map_session(&m.body) {
                Ok(s) => self.out.push_back(Arrival::MapSession(s)),
                Err(e) if e.exception == "java.io.UncheckedIOException" => self.pass_over(&m),
                Err(e) => return Err(e),
            },
            wire::SOCIALS => match wire::read_socials(&m.body) {
                Ok((hash, session, change)) => {
                    let here = m.from == self.world.number && m.instance == self.endpoint.instance();
                    self.out.push_back(Arrival::Social { hash, at: m.id, session: here.then_some(session), change });
                }
                Err(e) if e.exception == "java.io.UncheckedIOException" => self.pass_over(&m),
                Err(e) => return Err(e),
            },
            wire::MAP_YIELD => match wire::read_map_yield(&m.body) {
                Ok(name) => self.out.push_back(Arrival::MapYield(name)),
                Err(e) if e.exception == "java.io.UncheckedIOException" => self.pass_over(&m),
                Err(e) => return Err(e),
            },
            wire::CLAN | wire::CLAN_INVITE | wire::CLAN_NOTE => {
                if self.clans_here {
                    self.out.push_back(Arrival::Clan {
                        kind: m.kind,
                        from: m.from,
                        instance: m.instance,
                        body: m.body,
                    });
                }
            }
            _ => self.pass_over(&m),
        }
        Ok(())
    }

    fn staff_received(&mut self, s: wire::Staff) {
        match s.order {
            StaffOrder::AccountChanged(a) => {
                if self.changed(&a) {
                    // A kick and the target's lines are this world's only while its player holds the session the
                    // change read. A name online in two realms has a session on a world of each: the other's is
                    // kicked with the change's kick, told nothing.
                    let epoch = (self.epoch_of)(username_to_hash(&a.state.username));
                    let number = self.world.number;
                    let held = a.held_world == number && a.held_epoch == epoch;
                    let also = a.also_kicked.iter().find(|h| h.world == number && h.epoch == epoch).cloned();
                    let order = if held {
                        a
                    } else if let Some(also) = also {
                        a.kicked_at(also)
                    } else {
                        AccountChanged {
                            state: a.state.clone(),
                            previous_name: a.previous_name.clone(),
                            held_world: 0,
                            held_epoch: 0,
                            kick: false,
                            lines: Vec::new(),
                            world: a.world,
                            unregister_later: false,
                            log_out: false,
                            also_kicked: Vec::new(),
                        }
                    };
                    self.out.push_back(Arrival::Staff(StaffOrder::AccountChanged(order)));
                }
            }
            StaffOrder::RenameParked(r) => {
                if r.held_world == self.world.number {
                    self.out.push_back(Arrival::Staff(StaffOrder::RenameParked(r)));
                }
            }
            StaffOrder::CharacterEdit(e) => {
                if e.world == self.world.number {
                    self.out.push_back(Arrival::Staff(StaffOrder::CharacterEdit(e)));
                }
            }
            StaffOrder::AuctionDelete(d) => {
                if d.world == self.world.number {
                    self.out.push_back(Arrival::Staff(StaffOrder::AuctionDelete(d)));
                }
            }
            order => {
                if s.realm.is_empty() || s.realm == self.realm || matches!(order, StaffOrder::CharacterMade(_)) {
                    self.out.push_back(Arrival::Staff(order));
                }
            }
        }
    }

    /// A message of a kind this server does not have, which a world on a newer server sends: passed over and logged
    /// once a kind, so worlds of two versions run side by side through an upgrade.
    fn pass_over(&mut self, m: &Message) {
        if self.unknown_kinds.insert(m.kind) {
            (self.log)(&format!(
                "the bus: a message of kind {} from world {} is not one this jar knows: passed over, as every later one of the kind will be",
                m.kind, m.from
            ));
        }
    }

    fn present(&mut self, p: WirePresence) {
        let had = self.remote_of(p.hash, p.realm);
        if had.is_none_or(|h| h.presence.epoch <= p.epoch) {
            let hash = p.hash;
            let clan = self.clan_peer(hash);
            self.put_remote(RemotePeer::new(p));
            self.remote_changed(hash, clan);
        }
    }

    /// A notice from world `from` as this world applies it, or none. A notice about a player applies only while the
    /// session `online` gives is the one on that world, else that one's own notice tells the change: a login, a
    /// privacy change, a friend update (`D-pm-every-realm`). A logout applies where the session was the one shown:
    /// from a world of this realm, or while the name has no session in this realm. A login whose subject is online
    /// nowhere this world can see is dropped. A block-private change spares the player at the changer's index only on
    /// the changer's own world (PlayerSettings.java:57-63); no player here is that one. A global line from a world of
    /// another realm is marked so: its sender's name here is another session.
    fn arrived(&mut self, n: Notice, from: i32, local: &dyn LocalPlayers) -> Option<Notice> {
        let from_realm = self.realm_of_world.get(&from).copied().unwrap_or(self.realm_id);
        match n {
            Notice::LoggedIn { username_hash } if self.online(username_hash, local).is_none() => {
                self.dropped += 1;
                None
            }
            Notice::LoggedIn { username_hash } => self.shown_from(username_hash, from, local).then_some(n),
            Notice::LoggedOut { username_hash, .. } => {
                self.shown_after_logout(username_hash, from_realm, local).then_some(n)
            }
            Notice::PrivateBlockChanged { username_hash, username, former_name, .. } => self
                .shown_from(username_hash, from, local)
                .then_some(Notice::PrivateBlockChanged { username_hash, username, former_name, index: -1 }),
            Notice::FriendUpdate { about, .. } => self.shown_from(about, from, local).then_some(n),
            Notice::GlobalMessage {
                channel,
                from: sender,
                from_name,
                from_group,
                from_preferred_icon,
                message,
                ..
            } if from_realm != self.realm_id => Some(Notice::GlobalMessage {
                channel,
                from: sender,
                from_name,
                from_group,
                from_preferred_icon,
                message,
                other_realm: true,
            }),
            n => Some(n),
        }
    }

    /// Whether the session `online` gives for the name is world `from`'s, or the name is offline.
    fn shown_from(&self, hash: i64, from: i32, local: &dyn LocalPlayers) -> bool {
        match self.online(hash, local) {
            None => true,
            Some(Shown::Remote(r)) => r.presence.world == from,
            Some(Shown::Here) => false,
        }
    }

    /// Whether a logout of the name's session in realm `realm` changes what its friends here are shown.
    fn shown_after_logout(&self, hash: i64, realm: i32, local: &dyn LocalPlayers) -> bool {
        realm == self.realm_id || self.own_realm(hash, local).is_none()
    }

    /// Every player of the instance goes, and reads as logged out here where it was the one shown, in hash order.
    fn world_down(&mut self, number: i32, instance: i64, local: &dyn LocalPlayers) {
        let mut gone: Vec<RemotePeer> = self
            .remote
            .borrow()
            .by_hash
            .values()
            .flat_map(|of| of.values())
            .filter(|r| r.presence.world == number && r.presence.instance == instance)
            .cloned()
            .collect();
        gone.sort_by_key(|r| r.presence.hash);
        for r in gone {
            let hash = r.presence.hash;
            let clan = self.clan_peer(hash);
            self.remove_remote(hash, r.presence.realm);
            if self.shown_after_logout(hash, r.presence.realm, local) {
                self.out.push_back(Arrival::Everyone(Notice::LoggedOut {
                    username_hash: hash,
                    username: r.presence.username.clone(),
                    former_name: r.presence.former_name.clone(),
                }));
            }
            self.remote_changed(hash, clan);
        }
    }

    /// Starts over from a snapshot: who is gone reads as logged out, who is new as logged in, each in hash order,
    /// each where it changes what is shown, as `arrived` applies them.
    fn resync(&mut self, s: &Snapshot, local: &dyn LocalPlayers) -> Result<(), Fault> {
        let before: BTreeMap<i64, BTreeMap<i32, RemotePeer>> =
            self.remote.borrow().by_hash.iter().map(|(h, of)| (*h, of.clone())).collect();
        let clans_before: HashMap<i64, Option<RemotePeer>> = before.keys().map(|&h| (h, self.clan_peer(h))).collect();
        self.remote.borrow_mut().by_hash.clear();
        for m in &s.state {
            if m.kind == wire::PRESENCE {
                let p = wire::read_presence(&m.body)?;
                let had = self.remote_of(p.hash, p.realm);
                if had.is_none_or(|h| h.presence.epoch <= p.epoch) {
                    self.put_remote(RemotePeer::new(p));
                }
            }
        }
        let all: BTreeSet<i64> = before.keys().copied().chain(self.remote.borrow().by_hash.keys().copied()).collect();
        for h in all {
            let was = clans_before.get(&h).cloned().flatten();
            self.remote_changed(h, was);
        }
        for (hash, of) in &before {
            for r in of.values() {
                if self.remote_of(*hash, r.presence.realm).is_none()
                    && self.shown_after_logout(*hash, r.presence.realm, local)
                {
                    self.out.push_back(Arrival::Everyone(Notice::LoggedOut {
                        username_hash: r.presence.hash,
                        username: r.presence.username.clone(),
                        former_name: r.presence.former_name.clone(),
                    }));
                }
            }
        }
        let now: BTreeMap<i64, BTreeMap<i32, RemotePeer>> =
            self.remote.borrow().by_hash.iter().map(|(h, of)| (*h, of.clone())).collect();
        for (hash, of) in now {
            let had = before.get(&hash);
            for r in of.values() {
                let new = had.is_none_or(|had| !had.contains_key(&r.presence.realm));
                let shown = matches!(self.online(hash, local), Some(Shown::Remote(ref o)) if o.same(r));
                if new && shown {
                    self.out.push_back(Arrival::Everyone(Notice::LoggedIn { username_hash: r.presence.hash }));
                }
            }
        }
        Ok(())
    }

    /// Sends the presence of `p`, this world's player with that hash, if it changed since last sent; with no such
    /// player, retires what was sent.
    fn refresh(&mut self, hash: i64, p: Option<&Presence>) -> Result<(), Fault> {
        let Some(p) = p else {
            self.listed.remove(&hash);
            if let Some(was) = self.sent.remove(&hash) {
                self.post(Message::of(EVERY_WORLD, wire::PRESENCE, Vec::new()).keyed(
                    hash,
                    self.realm_id,
                    was.epoch,
                    true,
                ));
            }
            return Ok(());
        };
        let was = self.sent.get(&hash).map(|w| w.epoch);
        // A player still here whose session the store no longer holds is logging out: its final save committed
        // before the answer reached this thread. It keeps the epoch it was sent with, so its logout's retire, at that
        // epoch, takes its presence off every other world, which pass over a presence or a retire at an earlier epoch
        // than theirs.
        let mut epoch = (self.epoch_of)(hash);
        if epoch == 0
            && let Some(was) = was
        {
            epoch = was;
        }
        let same_lists =
            was.is_some() && self.listed.get(&hash).is_some_and(|(f, g)| *f == p.friends && *g == p.ignores);
        let now = match (same_lists, self.sent.get(&hash)) {
            (true, Some(was)) => self.presence_of(p, epoch, was.friends.clone(), was.ignores.clone()),
            _ => {
                self.listed.insert(hash, (p.friends.clone(), p.ignores.clone()));
                self.presence_of(p, epoch, sorted(&p.friends), sorted(&p.ignores))
            }
        };
        if now.same_as(self.sent.get(&hash)) {
            return Ok(());
        }
        let body = wire::presence(&now)?;
        let key_epoch = now.epoch;
        // Sent again within its session, it changes only what every other world keeps of this world's player: two in
        // a row leave a world with the later, so the bus may write the later alone (`Endpoint::hold`). The first of a
        // session goes as it is: it can bring the player online elsewhere.
        let again = was == Some(key_epoch);
        self.sent.insert(hash, now);
        let m = Message::of(EVERY_WORLD, wire::PRESENCE, body).keyed(hash, self.realm_id, key_epoch, false);
        if again {
            self.endpoint.hold(m)
        } else {
            self.post(m);
        }
        Ok(())
    }

    fn deliver(&self, session: &Presence, n: &Notice) -> Result<(), Fault> {
        self.post(Message::of(session.world.number, wire::NOTICE_ONE, wire::notice(session.username_hash, n)?));
        Ok(())
    }

    /// What Java throws on the game thread, which stops the world: a fault the engine raises at its next call.
    fn fail(&mut self, e: Fault) {
        self.out.push_back(Arrival::Fault(e));
    }
}

/// Who `online` gives: this world's player, or another world's.
enum Shown {
    Here,
    Remote(RemotePeer),
}

fn sorted(v: &[i64]) -> Vec<i64> {
    let mut v = v.to_vec();
    v.sort_unstable();
    v
}

impl Backbone for SharedBackbone {
    fn account(&self, username: &str) -> Option<Account> {
        self.accounts.get(&lower(username)).cloned()
    }

    /// An account made, or saved with its group, on this world: the index follows the store.
    fn put(&mut self, a: Account) {
        self.accounts.insert(lower(&a.username), a);
    }

    /// A rename made on this world: this world's index forgets the old name and takes the new one, the retirement
    /// first, as a change of case alone is one key of an index. The other worlds take it from the rename's own
    /// notification, which the store posts as the rename commits.
    fn renamed(&mut self, former_name: &str, now: Account) {
        self.accounts.remove(&lower(former_name));
        self.put(now);
    }

    /// This world's own count, the 24 bits a 235 client is sent beside the world's number (Payload235Generator.java:
    /// 523-531), which together tell its messages apart across the deployment.
    fn next_private_message(&mut self) -> i32 {
        self.private_messages_sent = self.private_messages_sent.wrapping_add(1);
        self.private_messages_sent
    }

    fn online_elsewhere(&self, username_hash: i64) -> Option<Rc<Presence>> {
        let remote = self.remote.borrow();
        let of = remote.by_hash.get(&username_hash)?;
        of.get(&self.realm_id).or_else(|| of.values().next()).map(|r| r.peer.clone())
    }

    fn sessions_elsewhere(&self, username_hash: i64, here: bool) -> Vec<Rc<Presence>> {
        let remote = self.remote.borrow();
        let Some(of) = remote.by_hash.get(&username_hash) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(of.len());
        if !here && let Some(own) = of.get(&self.realm_id) {
            out.push(own.peer.clone());
        }
        for (realm, r) in of {
            if *realm != self.realm_id {
                out.push(r.peer.clone());
            }
        }
        out
    }

    fn publish_elsewhere(&mut self, n: &Notice, subject: Option<Presence>) {
        let posted = self
            .refresh(n.subject(), subject.as_ref())
            .and_then(|()| Ok(Message::of(EVERY_WORLD, wire::NOTICE_ALL, wire::notice(0, n)?)));
        match posted {
            Ok(m) => self.post(m),
            Err(e) => self.fail(e),
        }
    }

    fn send_elsewhere(&mut self, session: &Presence, n: &Notice, subject: Option<Presence>) {
        let sent = self.refresh(n.subject(), subject.as_ref()).and_then(|()| self.deliver(session, n));
        if let Err(e) = sent {
            self.fail(e);
        }
    }

    fn twins(
        &mut self,
        username_hash: i64,
        session: i64,
        change: &fastrsc_server::social::notice::SocialChange,
        subject: Option<Presence>,
    ) -> bool {
        if let Err(e) = self.refresh(username_hash, subject.as_ref()) {
            self.fail(e);
            return false;
        }
        match wire::socials(username_hash, session, change) {
            Ok(m) => {
                self.endpoint.post_ahead_of_held(m);
                true
            }
            Err(e) => {
                self.fail(e);
                false
            }
        }
    }

    fn read_through(&self) -> Option<i64> {
        self.through
    }

    /// The tick's held presences, to the bus.
    fn tick_end(&mut self) {
        self.endpoint.release();
    }

    /// A global chat line, to every other world, where it applies at that world's next tick boundary.
    fn elsewhere(&mut self, n: Notice) {
        match wire::notice(0, &n) {
            Ok(body) => self.post(Message::of(EVERY_WORLD, wire::NOTICE_ALL, body)),
            Err(e) => self.fail(e),
        }
    }

    /// To every other world, not only the one this world sees a player on: a player whose login another world has
    /// taken since its last boundary is not in this world's view yet. A character made goes under its realm, which
    /// every world takes it with (docs/account-changes.md §4.8); a rename is the identity's, whose characters every
    /// realm's staff index names, and an IP ban or mute and a chat filter list the deployment's
    /// (`StaffOrder.IpSanctioned`, `FilterWordsChanged`).
    fn staff_elsewhere(&mut self, o: StaffOrder) {
        let to = match &o {
            StaffOrder::CharacterMade(m) => m.realm.clone(),
            StaffOrder::CharacterEdit(_) | StaffOrder::AuctionDelete(_) => {
                self.fail(Fault::illegal_argument("a staff edit is the website's to post"));
                return;
            }
            _ => String::new(),
        };
        match wire::staff(&wire::Staff { realm: to, order: o }) {
            Ok(body) => self.post(Message::of(EVERY_WORLD, wire::STAFF, body)),
            Err(e) => self.fail(e),
        }
    }

    /// `o` to every world of the deployment, this one among them, whatever their realm.
    fn staff_everywhere(&mut self, o: StaffOrder) -> Result<(), Fault> {
        let body = wire::staff(&wire::Staff { realm: String::new(), order: o })?;
        self.post(Message::of(crate::bus::ALL_WORLDS, wire::STAFF, body));
        Ok(())
    }

    fn socials_changed(&mut self, username_hash: i64) {
        if self.changed.insert(username_hash) {
            self.changed_order.push(username_hash);
        }
    }

    fn boundary_next(&mut self, local: &dyn LocalPlayers) -> Option<Arrival> {
        loop {
            if let Some(a) = self.out.pop_front() {
                return Some(a);
            }
            let queue = self.boundary.get_or_insert_with(|| self.endpoint.arrived().into());
            let Some(d) = queue.pop_front() else {
                self.boundary = None;
                return None;
            };
            if let Err(e) = self.delivered(d, local) {
                self.boundary = None;
                return Some(Arrival::Fault(e));
            }
        }
    }

    fn boundary_end(&mut self, local: &dyn LocalPlayers) -> Result<(), Fault> {
        self.sweep(local)?;
        self.endpoint.release();
        Ok(())
    }

    /// Lockstep: sends what changed in this world's players this tick, then writes everything posted. A host that
    /// steps worlds calls it after every world's tick and before any world reads, so a change made in a tick reaches
    /// every world at its next boundary, as a notice does. What was posted before the clans' writes goes first, as
    /// each world's posts keep their order.
    fn flush(&mut self, local: &dyn LocalPlayers) -> Completion<()> {
        if let Err(e) = self.sweep(local) {
            return Completion::failed(fastrsc_server::persist::StoreError::IllegalState(e.to_string()));
        }
        if !self.clans_here {
            return self.endpoint.flush();
        }
        match self.endpoint.flush().join() {
            Ok(()) => Completion::done(()),
            Err(e) => Completion::failed(e),
        }
    }

    fn flush_after_clans(&mut self) -> Completion<()> {
        if self.clans_here { self.endpoint.flush() } else { Completion::done(()) }
    }

    fn catch_up(&mut self) -> Completion<()> {
        self.endpoint.catch_up()
    }

    fn check_marks(&mut self, check: bool) {
        self.check_marks = check;
    }

    /// The world's log, for the failures of the bus's writer and reader, the clan writer and the heartbeat.
    fn log(&mut self, log: Log) {
        self.log = log.clone();
        self.node.set_log(log.clone());
        self.endpoint.log(log);
    }

    /// A deliberate deviation (design §2, D-map-control).
    fn map_yield(&mut self, world: i32, name: &str) {
        match wire::map_yield(world, name) {
            Ok(m) => self.post(m),
            Err(e) => self.fail(e),
        }
    }

    /// An account change's state into the index, when it is later than the last such state this world took of the
    /// account: its name, a former name retired first, its former name and its rank.
    fn changed(&mut self, a: &AccountChanged) -> bool {
        let s = &a.state;
        if self.versions.get(&s.id).is_some_and(|&had| had >= s.version) {
            return false;
        }
        self.versions.insert(s.id, s.version);
        if let Some(previous) = &a.previous_name {
            self.accounts.remove(&lower(previous));
        }
        self.put(Account { username: s.username.clone(), former_name: s.former_name.clone(), group_id: s.rank });
        true
    }
}
