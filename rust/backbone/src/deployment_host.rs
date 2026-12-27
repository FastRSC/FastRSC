//! `fastrsc.backbone.DeploymentHost`: a world of a deployment (design §8): its characters in the deployment's
//! Postgres ([`PgCharacterStore`]), its socials across every world ([`SharedBackbone`]), and its fencing, all through
//! its [`Node`].
//!
//! The Rust engine has no `WorldHost` to ask: a host gives a booted world its store and socials on the world's thread
//! ([`DeploymentHost::attach`]), as Java's boot asks its host for them, in the same order.

#[cfg(feature = "host")]
use crate::hosted_desired::{self, HostedDesired};
use crate::social::shared_backbone::SharedBackbone;
use crate::social::shared_clans::SharedClans;
use crate::store::ip_sanctions::IpSanctions;
use crate::store::word_lists::WordLists;
use crate::store::{PgCharacterStore, RealmDefaults};
use crate::world_node::Node;
use fastrsc_server::fault::Fault;
use fastrsc_server::game_server::GameServer;
use fastrsc_server::login::skill_table::SkillTable;
#[cfg(feature = "host")]
use fastrsc_server::net::engine_links::{self, Closer, EngineLinks};
use fastrsc_server::net::packet_filter;
use fastrsc_server::persist::{CharacterStore, Completion};
use fastrsc_server::player::word_filter::{self, Kind};
use fastrsc_server::social::backbone::Backbone;
use fastrsc_server::social::clan_book::ClanBook;
use fastrsc_server::social::staff_order::{IpSanctioned, StaffOrder};
use std::sync::Arc;
#[cfg(feature = "host")]
use std::sync::Weak;

pub struct DeploymentHost {
    node: Node,
    lanes: usize,
    lazy_autosaves: bool,
    store: Option<Arc<PgCharacterStore>>,
    ip_sanctions: Option<Arc<IpSanctions>>,
    word_lists: Option<Arc<WordLists>>,
}

impl DeploymentHost {
    /// `lanes` how many of the world's transactions of writes run at once; `lazy_autosaves` whether a transaction of
    /// autosaves alone commits without waiting for the log's flush.
    pub fn new(node: Node, lanes: usize, lazy_autosaves: bool) -> DeploymentHost {
        DeploymentHost { node, lanes, lazy_autosaves, store: None, ip_sanctions: None, word_lists: None }
    }

    pub fn node(&self) -> &Node {
        &self.node
    }

    pub fn store(&self) -> Option<&Arc<PgCharacterStore>> {
        self.store.as_ref()
    }

    /// The character a registration on `server`'s world makes, on the tile its first login lands on (as
    /// `GameServer.firstLogin` puts it: tutorial island, or where players respawn with arrive_lumbridge,
    /// LoginPacketHandler.java:95-100), where the site shows it until then.
    pub fn defaults(server: &GameServer) -> RealmDefaults {
        let config = &server.config;
        let skills = SkillTable::of(config);
        let lumbridge = config.retro.arrive_lumbridge;
        RealmDefaults {
            x: if lumbridge { config.custom.respawn_location_x } else { 216 },
            y: if lumbridge { config.custom.respawn_location_y } else { 744 },
            xp: skills.new_xp(),
            level: skills.min_levels,
        }
    }

    /// The world's store and socials, on its game thread, as Java's boot asks its host for them: the store
    /// (`store`), which writes the realm's new character as a registration here makes it and makes it for every
    /// account without one here, before any login; the wall clock the partitions' upkeep keeps `game_log`'s days by;
    /// then the auction house, and the deployment's backbone made of the store's accounts, with the deployment's
    /// clans on a world that has them (`backbone`). `wall_ms` is the world's wall clock, readable from any thread.
    ///
    /// Then the deployment's IP bans and mutes and its chat filter lists, each with the data root's files taken into
    /// them once (`ipSanctions`, `wordLists`; GameServer.java:457-499), and the realm's count of players a host
    /// (`playersPerIp`, GameServer.java:528).
    pub fn attach(
        &mut self,
        server: &mut GameServer,
        data_root: &std::path::Path,
        wall_ms: Arc<dyn Fn() -> i64 + Send + Sync>,
    ) -> Result<(), String> {
        let clans = server.config.custom.want_clans;
        let store = Arc::new(
            PgCharacterStore::new(self.node.clone(), Some(Self::defaults(server)), self.lanes)
                .map_err(|e| e.to_string())?,
        );
        store.lazy_autosaves(self.lazy_autosaves);
        self.node.wall_clock(wall_ms.clone());
        self.store = Some(store.clone());
        server.logins.store_at(store.clone());
        let node = self.node.clone();
        let realm = node.realm.clone();
        let epochs = store.clone();
        let hooked = store.clone();
        let shared: fastrsc_server::game_server::SharedSocials = Box::new(move |accounts| {
            // The engine marks every change to its players' socials (`GameWorld.socialsChanged`).
            let backbone =
                SharedBackbone::new(&node, accounts, Box::new(move |hash| epochs.epoch_of(hash)), clans, true)?;
            hooked.on_epoch_moved(backbone.epoch_moved_hook());
            let book: Option<Box<dyn ClanBook>> = if clans {
                let (online, world_of) = (backbone.remote(), backbone.remote());
                let book = SharedClans::new(
                    node.endpoint.clone(),
                    node.db().clone(),
                    std::rc::Rc::new(move |name: &str| online.borrow().online_elsewhere(name)),
                    std::rc::Rc::new(move |name: &str| world_of.borrow().clan_world_of(name)),
                )
                .map_err(|e| Fault::illegal_state(e.to_string()))?;
                Some(Box::new(book))
            } else {
                None
            };
            Ok((Box::new(backbone) as Box<dyn Backbone>, book, realm))
        });
        server.stores_with(Some(store), None, Some(shared)).map_err(|e| e.to_string())?;
        let (db, endpoint, number) = (self.node.db().clone(), self.node.endpoint.clone(), self.node.number);
        let listed =
            self.ip_sanctions.get_or_insert_with(|| Arc::new(IpSanctions::new(db.clone(), endpoint.clone(), number)));
        listed.import_files(data_root, &|line| server.world.log(line)).map_err(|e| e.to_string())?;
        let bans = listed.held(false, wall_ms()).map_err(|e| e.to_string())?;
        let mutes = listed.held(true, wall_ms()).map_err(|e| e.to_string())?;
        server.ip_sanctions_at(bans, mutes, Box::new(SharedSanctions(listed.clone())));
        let words = self.word_lists.get_or_insert_with(|| Arc::new(WordLists::new(db, endpoint, number)));
        words.import_files(data_root, &|line| server.world.log(line)).map_err(|e| e.to_string())?;
        let mut lists = std::collections::BTreeMap::new();
        for kind in Kind::VALUES {
            lists.insert(kind, words.held(kind).map_err(|e| e.to_string())?);
        }
        server.word_lists_at(lists, Box::new(SharedWords(words.clone())));
        // The realm's count across its worlds in this process (`max_players_per_ip` is per realm,
        // docs/backbone.md; GameServer.java:528).
        let limit = server.config.game.max_players_per_ip;
        let joined = self.node.deployment.players_per_ip(&self.node.realm).join(limit)?;
        server.players_per_ip_at(Box::new(joined));
        Ok(())
    }

    #[cfg(feature = "host")]
    /// `engineHub`: the realm's hosted bots kept on `links` by a [`HostedDesired`], started at the hub's first link
    /// (DeploymentHost.java:79-81).
    pub fn engine_hub(&self, links: &Arc<EngineLinks>, log: Arc<dyn Fn(&str) + Send + Sync>) {
        let db = self.node.db().clone();
        let realm = self.node.realm_id;
        let hub = Arc::downgrade(links);
        links.wanted_by(Arc::new(move || {
            match HostedDesired::start(db.clone(), realm, Arc::new(LinksHub(hub.clone())), log.clone()) {
                Ok(d) => Some(Box::new(Desired(d)) as Box<dyn Closer>),
                Err(e) => {
                    // Java's start only starts its two threads.
                    log(&format!("hosted bots: the reader could not start: {e}"));
                    None
                }
            }
        }));
    }

    #[cfg(feature = "host")]
    /// `hostedOwners`: what watches the realm's hosted bots for their owners' pages on the process's map links
    /// (DeploymentHost.java:83-86); none where its reader could not start, which is logged.
    pub fn hosted_owners(
        &self,
        log: Arc<dyn Fn(&str) + Send + Sync>,
    ) -> Option<Arc<dyn fastrsc_server::net::map_links::Owners>> {
        match crate::hosted_owners::HostedOwners::start(self.node.db().clone(), self.node.realm_id, log.clone()) {
            Ok(o) => Some(Arc::new(o)),
            Err(e) => {
                // Java's start only starts its thread.
                log(&format!("hosted owners: the reader could not start: {e}"));
                None
            }
        }
    }

    /// `linkEndpoint`: the world's endpoint published as `<name>:<port>`, the port it listens on, so that the website
    /// reaches it with or without a proxy routing its path (`map.link_ports`).
    pub fn link_endpoint(&self, name: &str, port: u16) -> Result<(), String> {
        self.node
            .deployment
            .link(self.node.number, self.node.instance, &format!("{name}:{port}"))
            .map_err(|e| e.to_string())
    }

    pub fn fenced(&self) -> bool {
        self.node.fenced()
    }

    pub fn realm(&self) -> &str {
        &self.node.realm
    }

    /// `worldNumber`: the node's, whatever the conf says.
    pub fn world_number(&self) -> i32 {
        self.node.number
    }

    /// The store's writes, after the world's final saves.
    pub fn close(&mut self) {
        if let Some(store) = self.store.take() {
            store.close();
        }
        if let Some(l) = self.ip_sanctions.take() {
            l.close();
        }
        if let Some(w) = self.word_lists.take() {
            w.close();
        }
    }
}

#[cfg(feature = "host")]
/// The hub as the reader sees it. Held weakly: the hub holds its keeper, which holds this.
struct LinksHub(Weak<EngineLinks>);

#[cfg(feature = "host")]
impl hosted_desired::Hub for LinksHub {
    fn world_numbers(&self) -> Vec<i32> {
        self.0.upgrade().map_or_else(Vec::new, |l| l.world_numbers())
    }

    fn want(&self, world: i32, bots: &[hosted_desired::Wanted]) {
        let Some(links) = self.0.upgrade() else { return };
        let bots: Vec<engine_links::Wanted> = bots
            .iter()
            .map(|b| engine_links::Wanted {
                id: b.id,
                user: b.user.clone(),
                character: b.character.clone(),
                token: b.token.clone(),
                program: b.program.clone(),
                ir: b.ir.to_string(),
                mine: b.mine.clone(),
                address: b.address.clone(),
            })
            .collect();
        links.want(world, &bots);
    }

    fn served(&self, world: i32) -> bool {
        self.0.upgrade().is_some_and(|l| l.served(world))
    }

    fn idle_ms(&self, world: i32) -> i64 {
        self.0.upgrade().and_then(|l| l.idle_ms(world)).unwrap_or(hosted_desired::IDLE_MS)
    }

    fn statuses(&self, to: Arc<dyn Fn(hosted_desired::Status) + Send + Sync>) {
        let Some(links) = self.0.upgrade() else { return };
        links.statuses(Arc::new(move |s: engine_links::Status| {
            to(hosted_desired::Status {
                world: s.world,
                id: s.id,
                state: s.state,
                end: s.end,
                code: s.code,
                why: s.why,
                notes: s.notes,
            })
        }));
    }
}

#[cfg(feature = "host")]
/// The keeper the hub closes with itself.
struct Desired(HostedDesired);

#[cfg(feature = "host")]
impl Closer for Desired {
    fn close(&self) {
        self.0.close();
    }
}

/// The deployment's IP bans and mutes as the world's filter shares them (GameServer.java:463-483).
struct SharedSanctions(Arc<IpSanctions>);

impl packet_filter::Shared for SharedSanctions {
    fn changed(&mut self, o: IpSanctioned) -> Completion<()> {
        self.0.change(o)
    }

    fn told(&mut self, o: StaffOrder) -> Completion<()> {
        match o {
            StaffOrder::IpSanctionsCleared(c) => self.0.cleared(c.mute),
            StaffOrder::IpSanctionsReloaded(r) => self.0.reloaded(r.mute),
            other => panic!("not an IP sanctions order: {other:?}"),
        }
    }

    fn stored(&mut self, mute: bool, host: &str, then: Box<dyn FnOnce(i64) + Send>) {
        // A read that fails runs nothing: the engine's callback has no failure to take, where Java's future fails
        // the staff command's reach (PacketFilter.java:584).
        self.0.stored(mute, host).when_complete(move |stored| {
            if let Ok(stored) = stored {
                then(stored);
            }
        });
    }
}

/// The deployment's chat filter lists as the world's filter syncs them (GameServer.java:494).
struct SharedWords(Arc<WordLists>);

impl word_filter::Shared for SharedWords {
    fn synced(&mut self, kind: Kind, removed: Vec<String>, added: Vec<String>, issuer: Option<&str>) -> Completion<()> {
        self.0.change(kind, removed, added, issuer.map(str::to_string))
    }
}
