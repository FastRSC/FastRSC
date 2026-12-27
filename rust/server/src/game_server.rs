//! One world's server: the boot, the tick in its phase order, the pre-login pass between ticks, and what a test
//! host asks of it. Game thread.
//!
//! The phases a player takes part in are named shells here, each where the reference runs it (Server.java:939-1036
//! at the reference; upstream Server.java:704-758): the player model, the logins, the store, the market, the view
//! and combat fill them.

use crate::countdown::Countdown;
use crate::digest;
use crate::fault::{Fault, Kind};
use crate::handoff::Handoff;
use crate::login::logins::{Cx, Join};
use crate::login::pre_login::SessionIdTimers;
use crate::login::world_entry::{self, Peer, Seams};
use crate::login::{Logins, PreLogin, admission, presence, sessions};
use crate::model::PlayerId;
use crate::model::game_world::{Departure, Log};
use crate::model::{GameWorld, NpcId};
use crate::net::packet_filter::{Lists, PacketFilter};
use crate::net::{NetEvent, Wakes};
use crate::npc::npc_stat_restore::NpcStatRestore;
use crate::npc::{npc_ai, npc_stat_restore};
use crate::persist::CharacterStore;
use crate::persist::character_store::{AccountState, Rename, Renamed, Renaming};
use crate::persist::login_history::End;
use crate::player::packets::{self, Packets};
use crate::player::player_events;
use crate::plugin_census::Instance;
use crate::protocol::client_profile::Family;
use crate::protocol::codecs::{self, Framing};
use crate::protocol::outbound::Outbound;
use crate::rng::{Row, Streams, purpose};
use crate::settings::Settings;
use crate::social::staff_order::{AccountChanged, CharacterEdit, RenameParked};
use crate::tick::tick_event::Timing;
use crate::tick::{GameClock, TickSink, WallClock};
use fastrsc_world::WorldImage;
use fastrsc_world::config::ServerConfig;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

/// 2026-01-01T00:00:00Z (AuditLog.java:99).
const NUMBER_EPOCH_MS: i64 = 1_767_225_600_000;
/// `PacketFilter.sweep` runs every this many ticks.
const FILTER_SWEEP_TICKS: i64 = 100;
/// The chunks the inbound log's game thread and writer share: 64 of 256 KB, 16 MB, about two minutes at Kimchi's rate.
pub const INBOUND_CHUNKS: usize = 64;
/// The most of every player's packets a crash report holds.
pub const EVERYONES_PACKETS: usize = 20_000;

/// `GameServer.items`: a crash report's list of items, the empty slots left out.
fn items<'a>(items: impl Iterator<Item = Option<&'a crate::model::player::item::ItemRef>>) -> String {
    let shown: Vec<String> = items
        .flatten()
        .map(|it| {
            format!(
                "{}x{}{}{}",
                it.id(),
                it.amount(),
                if it.noted() { " noted" } else { "" },
                if it.wielded() { " worn" } else { "" }
            )
        })
        .collect();
    format!("[{}]", shown.join(", "))
}

/// What a boot takes from its host besides the world's data: the entropy, the clock and the seams.
pub struct Host {
    /// 16 bytes of the host's entropy: the streams' key for a world with no `boot_seed`.
    pub secret: [u8; 16],
    /// The host's clock.
    pub wall: Box<dyn WallClock>,
    pub log: Box<dyn Log>,
    /// The data root's `ipbans.txt` and `ipmutes.txt`, which the packet filter loads and rewrites.
    pub sanction_lists: Box<dyn Lists>,
    /// The login pair of the data root.
    pub keys: fastrsc_prelogin::rsa::RsaKeys,
    /// Whether a wall time, in milliseconds, is in June in the zone the server's calendar reads in.
    pub june: Box<dyn Fn(i64) -> bool>,
    /// A wall time, in milliseconds, as an abuse report's chat lines are stamped in the host's zone
    /// (`Snapshots.chatlog`'s `ZoneId.systemDefault()`): "[HH:mm:ss dd-MM-yy] ".
    pub stamp: Box<dyn Fn(i64) -> String>,
    /// The zone the server's calendar reads in.
    pub zone: crate::calendar::Zone,
    /// Where the session ids go off lockstep with a `session_id_sender_timer`; none sends them from the game
    /// thread.
    pub session_id_timers: Option<Box<dyn SessionIdTimers>>,
    /// The world's characters; none keeps them in memory, for a world with no database.
    pub store: Option<Arc<dyn CharacterStore>>,
    /// The data root's jag words (`JagWords.load`), which a 115 client's chat is decoded with.
    pub jag_words: crate::protocol::JagWords,
}

/// The deployment's socials made of the store's accounts: its backbone, its clans on a world that has them, and the
/// world's realm.
pub type SharedSocials = Box<
    dyn FnOnce(
        Vec<crate::social::backbone::Account>,
    ) -> Result<
        (Box<dyn crate::social::backbone::Backbone>, Option<Box<dyn crate::social::clan_book::ClanBook>>, String),
        Fault,
    >,
>;

pub struct GameServer {
    pub config: Arc<ServerConfig>,
    pub settings: Settings,
    pub world: GameWorld,
    pub pre_login: PreLogin,
    /// Each census instance with the place its `plugin-order` draw gave it, 0 for one with no trigger.
    pub plugins: Vec<(Instance, i32)>,
    /// The world's update countdown; its host gives it the process's ([`Countdown::new`]) before the first tick.
    pub countdown: Countdown,
    /// [`Host::stamp`].
    stamp: Box<dyn Fn(i64) -> String>,
    /// Where each tick's timings go; none reads no clock for them.
    pub tick_sink: Option<Box<dyn TickSink>>,
    /// Bytes handed to the players' connections so far, for the tick's timings.
    flushed: i64,
    /// The transport's wakes, held while a tick's bytes are handed to one connection after another.
    pub wakes: Option<Box<dyn Wakes>>,
    pub logins: Logins,
    /// The joins taken between ticks for the tick about to run.
    joins: Vec<Join>,
    /// The tick's attaches, taken with its joins (D-attach).
    attaches: Vec<crate::login::logins::Attach>,
    /// The world on the hosted engine's links (docs/hosted-engine.md), as its host attached it; none for a host
    /// without them. A deliberate deviation (design §2, D-hosted-engine).
    pub engine: Option<std::sync::Arc<dyn crate::net::hosted_engine::HostedEngine>>,
    /// `GameServer.ownTaps`: the world's owner taps for the map links (docs/2026-11-24-world-map.md §7.5), as its host
    /// made them; none for a host without a map hub. A deliberate deviation (design §2, D-map-link).
    #[cfg(feature = "host")]
    pub own_taps: Option<crate::feed::own_taps::OwnTaps>,
    /// The world's NPCs it may hide from a player, by index, and the tick they were found at.
    hideable: (i64, Vec<NpcId>),
    /// The connections of logged-out players with the tick each closes at.
    logout_closes: VecDeque<(i64, u32)>,
    /// `Market.addCollectableItemsNotificationTask`: the players whose notice the market's next pass owes.
    /// The players' views, written in the tick's update phase.
    /// The world holds it too, for content's `GameStateUpdater` (`World.view_updater`).
    pub view: Rc<std::cell::RefCell<crate::view::ViewUpdater>>,
    /// What the packet handlers read of the settings and the data root.
    pub packets: Rc<Packets>,
    last_digest: Vec<u8>,
    last_rows: Vec<Row>,
    /// The lines the game log's writer has for the world's log, which the game thread writes between ticks.
    writer_lines: Arc<std::sync::Mutex<Vec<String>>>,
    /// The staff edits kept for a later boundary, each with the game time it first came, in the order they came.
    edits_waiting: Vec<(CharacterEdit, i64)>,
    /// The store's auction house, which answers a staff delete on a world without one (`WorldStore.staffRefused`).
    auction_store: Option<Arc<dyn crate::market::auction_store::AuctionStore>>,
    /// The renames parked with this world's claims whose players had not joined at their arrival.
    renames_before_join: Vec<RenameParked>,
    /// Each rename this world asked the store again, with the epoch it had been parked here at.
    renames_asked: HashMap<Rename, i64>,
    /// The renames the store parked straight back here, asked again once `renames_bounced_at` has passed.
    renames_bounced: Vec<RenameParked>,
    renames_bounced_at: i64,
    /// The latest account change this world took of each account another world or a tool changed, by name
    /// lowered.
    accounts_seen: HashMap<String, AccountState>,
    /// A kick for each session a claim here took before its player joined, by username hash: the session's epoch.
    kicks_before_join: HashMap<i64, i64>,
    /// `WorldHost.fenced` and what a host does once its world is fenced; none for a world on its own, never fenced.
    fenced_by: Option<(Fenced, Box<dyn Fn() + Send>)>,
    /// Whether the world was found fenced: it ticks no more.
    fenced: bool,
    /// What a live world's host does with a panic in one player's turn ([`GameServer::catch_player_panics`]); none
    /// for a world whose every panic stops it.
    player_panics: Option<Box<dyn PlayerPanics>>,
    /// What the world failed fast for ([`GameServer::fail_fast`]); none while it has not.
    fatal: Option<String>,
    /// What the world's host does once it fails fast ([`GameServer::fails_fast_by`]); none for a world on its own.
    fails_fast: Option<Box<dyn FailsFast>>,
    /// Whether each tick's end checks the membership (`checkMembership`, GameServer.java:2902): on every world but one
    /// a test turns it off for.
    pub check_membership: bool,
    /// What the membership checks found, for a test to look at (`membershipFailures`).
    pub membership_failures: Vec<String>,
    /// The changed containers already alerted, live.
    alerted_changed: std::collections::HashSet<String>,
}

/// What a world's host does once the world fails fast (`GameServer.failFast`, GameServer.java:3745-3754): the crash
/// report of `why`, `thrown` what the bug threw and `involved` the players its report holds, then the world's stop
/// with the saves on a thread of its own and the process's exit with its fatal status.
pub trait FailsFast {
    fn failed(&self, server: &GameServer, why: &str, thrown: Option<&Fault>, involved: &[PlayerId]);
}

/// What a live world's host does with a panic that unwinds out of one player's turn: its packets, the plugins and
/// scripts run for it and its own events ([`GameServer::catch_player_panics`]).
pub trait PlayerPanics {
    /// The panic `panic` unwound out of `p`'s turn, the server as the unwind left it: true once its report is
    /// written and its alert raised, the world to play on without `p`; false for the world to stop as it does for
    /// any other panic, nothing reported here.
    fn caught(&self, server: &GameServer, p: PlayerId, panic: &(dyn std::any::Any + Send)) -> bool;
}

/// `WorldHost.fenced`: whether the world may no longer write.
pub type Fenced = Arc<dyn Fn() -> bool + Send + Sync>;

/// `WorldHost.PlayersPerIp`: the players logged in from each host, as `max_players_per_ip` counts them against its
/// limit (LoginRequest.java:248-252, IP_IN_USE, 6): upstream counts one server's, which a world on its own keeps; a
/// deployment's host counts its realm's worlds (docs/backbone.md).
pub trait PlayersPerIp {
    /// This world's players from `host` changed by `delta`. Its game thread.
    fn changed(&mut self, host: &str, delta: i32);

    /// The players from `host` the limit counts. Its game thread.
    fn count(&self, host: &str) -> i32;

    /// The world has stopped: its players no longer count.
    fn close(&mut self);
}

/// A lab call's refusal, `{"refused"}` with why (GameServer.java:3447-3449).
fn lab_refusal(why: &str) -> String {
    let mut out = String::from("{\"refused\":");
    crate::player::lab_character::quote(&mut out, why);
    out.push('}');
    out
}

/// How long a staff edit waits for its player to join or its auction house operation to end, in game time
/// (GameServer.java:2673).
const EDIT_WAIT_MS: i64 = 30_000;

/// How long a rename the store parked straight back here waits before it is asked again, in game time
/// (GameServer.java:2678).
pub const RENAME_BOUNCE_PAUSE_MS: i64 = 5_000;

/// The hour `ms` is in: the wall time at tick 0 of a lockstep world with no clock origin.
fn aligned_hour(ms: i64) -> i64 {
    ms - ms.rem_euclid(3_600_000)
}

impl GameServer {
    /// The world as `Server.start` leaves it, before its first tick: populated, its plugins' order drawn, its boot
    /// digest computed.
    pub fn boot(
        config: Arc<ServerConfig>,
        settings: Settings,
        image: Arc<WorldImage>,
        census: Vec<Instance>,
        host: Host,
    ) -> Result<GameServer, Fault> {
        let streams = match settings.boot_seed {
            Some(seed) => Streams::seeded(seed),
            None => Streams::secret(host.secret),
        };
        let origin = settings.clock_origin.unwrap_or_else(|| aligned_hour(host.wall.millis()));
        let mut world = GameWorld::new(config.clone(), image, streams, origin, settings.duration_tick);
        world.log_to(host.log);
        world.zone = host.zone;
        world.respawn_population = settings.respawn_population;
        world.rock_respawn_percent = settings.rock_respawn_percent;
        world.item_respawn_percent = settings.item_respawn_percent;
        if settings.clock_origin.is_none() && !settings.lockstep {
            world.clock = GameClock::live(config.game.game_tick, host.wall);
        }
        world.not_built = settings.not_built;
        world.staff_switches = settings.staff_commands.clone();
        world.lockstep = settings.lockstep;
        if !settings.digest {
            world.streams.untracked();
            world.scenery.off();
        }
        world.populate()?;
        let plugin_order = world.streams.stream(purpose::PLUGIN_ORDER, 0);
        let mut plugins = Vec::with_capacity(census.len());
        for i in census {
            // An instance with no trigger has no place in any trigger's order, and draws nothing.
            let place =
                if i.triggers.is_empty() { 0 } else { 1 + world.streams.next_int_below(plugin_order, i32::MAX)? };
            plugins.push((i, place));
        }
        if settings.npc_sleep {
            npc_ai::sleep_far_from_players(&mut world)?;
        }
        world.stat_restore = Some(NpcStatRestore::new(world.npcs.len(), world.game_time()));
        world.events.check_stops(settings.test_capability);
        world.check_npc_lookups = settings.test_capability;
        world.hit_debug = settings.test_capability;
        let mut filter = PacketFilter::new(config.clone());
        filter.load(&world, host.sanction_lists);
        // Upstream decides the month once, as it loads the config (ServerConfiguration.java:756).
        let pride_month = config.events.pride_month && (host.june)(world.wall_time());
        world.pride_month = pride_month;
        let config_frame =
            crate::protocol::server_configs::frame(&config, pride_month, &host.keys.exponent, &host.keys.modulus);
        let pre_login = PreLogin::new(&world, config_frame, filter, host.session_id_timers);
        let store = host.store.unwrap_or_else(|| Arc::new(crate::persist::memory::MemoryStore::new()));
        let handoff = Handoff::Waiting { contain: |s: &mut GameServer, e, who, what| s.world.contain(e, who, what) };
        world.sql = crate::sql_lane::SqlLane::new(store.clone(), handoff.waits());
        world.packet_filter = Some(pre_login.shared_filter());
        // GameServer.java:369: the cache write is the logins'.
        world.cache_writes = true;
        let keys = Arc::new(host.keys);
        // The plugin seam without content: the core's triggers and the engine's own plugin classes (Packets.java:89-131).
        world.content = std::rc::Rc::new(crate::action::CoreTriggers {
            natives: crate::player::commands::natives(settings.test_capability),
        });
        let packets = Packets {
            security_change_millis: i64::from(settings.security_change_seconds) * 1000,
            password_changes: settings.password_changes,
            test_capability: settings.test_capability,
            keys: keys.clone(),
            jag_words: host.jag_words,
            relabel_misses: Default::default(),
        };
        let mut logins = Logins::new(
            &world,
            store,
            handoff,
            keys,
            settings.auto_create,
            settings.auto_create_group,
            settings.auto_create_x,
            settings.auto_create_y,
        );
        logins.password_logins = settings.password_logins;
        logins.token_joins_per_tick = settings.token_joins_per_tick;
        logins.sessions_per_character = settings.sessions_per_character;
        // `logins.unbuildable` (GameServer.java:416): the world's fail-fast, which under the test capability throws.
        logins.fails_fast = !settings.test_capability;
        logins.account_recovery = settings.account_recovery;
        // The socials: this world's own (design §8), its accounts the store's.
        match logins.store().accounts().join() {
            Ok(stored) => world.social.backbone = Box::new(crate::social::backbone::LocalBackbone::new(stored)),
            Err(e) => return Err(Fault::illegal_state(format!("the store's accounts: {e}"))),
        }
        world.social.check_index = settings.test_capability;
        // GameServer.java:428 and Death's `Duel.dropOnDeath`: what a death hands on to the packets' side.
        let packets = Rc::new(packets);
        let with = packets.clone();
        let at = with.clone();
        world.deaths.duel_drop = Some(Rc::new(move |world, p| {
            crate::player::duels::drop_on_death(world, p, &mut packets::Cx { packets: &at, seams: &mut AtDeath })
        }));
        world.deaths.tutorial_skip = Some(Rc::new(move |world, p| {
            crate::player::new_player::skip_tutorial(world, p, &mut packets::Cx { packets: &with, seams: &mut AtDeath })
        }));
        // GameServer.java:197-199: the world's metrics, its number and realm the host's defaults (WorldHost.java:113-121).
        world.metrics = Arc::new(crate::ops::world_metrics::WorldMetrics::new(
            config.game.world_number,
            "world",
            &config.game.server_name,
        ));
        // AuditLog.java:190: the numbers start from the boot's distance to 2026-01-01T00:00:00Z, so a later boot's
        // are all higher.
        let now =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        world.audit_numbers = (now - NUMBER_EPOCH_MS).max(0) << 20;
        if config.custom.spawn_auction_npcs {
            let auctions = Arc::new(crate::market::memory::MemoryAuctions::new(Default::default()));
            let waits = settings.lockstep || settings.test_capability;
            match crate::market::Market::new(auctions, waits) {
                Ok(mut market) => {
                    market.staff_delete = settings.staff_commands.auction_delete();
                    market.max_listings = settings.auction_max_listings;
                    market.max_listings_per_item = settings.auction_max_listings_per_item;
                    world.market = Some(Box::new(market));
                }
                Err(e) => return Err(Fault::illegal_state(format!("the store's auctions: {e}"))),
            }
        }
        let mut view = crate::view::ViewUpdater::new(&world);
        view.check_packed(settings.test_capability);
        let view = Rc::new(std::cell::RefCell::new(view));
        world.view_updater = Some(view.clone());
        // One countdown, the server's and its world's, which tells the server's players.
        world.countdown.tell_players();
        let countdown = world.countdown.clone();
        world.unregister_player = std::rc::Rc::new(unregister_at_once);
        world.name_changed = std::rc::Rc::new(name_changed);
        // GameServer.java:368.
        world.queue_save = std::rc::Rc::new(|world, p| {
            crate::login::saves::queue_save(world, p, false);
            Ok(())
        });
        let mut server = GameServer {
            view,
            packets,
            config,
            settings,
            world,
            pre_login,
            plugins,
            countdown,
            stamp: host.stamp,
            tick_sink: None,
            flushed: 0,
            wakes: None,
            logins,
            joins: Vec::new(),
            attaches: Vec::new(),
            engine: None,
            #[cfg(feature = "host")]
            own_taps: None,
            hideable: (-1, Vec::new()),
            logout_closes: VecDeque::new(),
            last_digest: Vec::new(),
            last_rows: Vec::new(),
            writer_lines: Arc::default(),
            edits_waiting: Vec::new(),
            auction_store: None,
            renames_before_join: Vec::new(),
            renames_asked: HashMap::new(),
            renames_bounced: Vec::new(),
            renames_bounced_at: 0,
            accounts_seen: HashMap::new(),
            kicks_before_join: HashMap::new(),
            fenced_by: None,
            fenced: false,
            player_panics: None,
            fatal: None,
            fails_fast: None,
            check_membership: true,
            membership_failures: Vec::new(),
            alerted_changed: std::collections::HashSet::new(),
        };
        server.compute_digest();
        Ok(server)
    }

    /// The store the daemon attached after the boot, read in the order the Java boot reads it: its game log
    /// (GameServer.java:284-285), the auction house on a world that has one, kept in `auctions`
    /// (GameServer.java:329), the clans kept in `clans` (GameServer.java:357-359), and the socials' accounts
    /// (GameServer.java:361).
    pub fn stores_at(
        &mut self,
        auctions: Option<Arc<dyn crate::market::auction_store::AuctionStore>>,
        clans: Option<Box<dyn crate::persist::clan_tables::ClanTables>>,
    ) -> Result<(), crate::persist::errors::StoreError> {
        self.stores_with(auctions, clans, None)
    }

    /// [`GameServer::stores_at`] with the deployment's socials (`WorldHost.backbone`, GameServer.java:378): made from
    /// the store's accounts where a world on its own makes its own backbone of them.
    pub fn stores_with(
        &mut self,
        auctions: Option<Arc<dyn crate::market::auction_store::AuctionStore>>,
        clans: Option<Box<dyn crate::persist::clan_tables::ClanTables>>,
        shared: Option<SharedSocials>,
    ) -> Result<(), crate::persist::errors::StoreError> {
        if let Some(sink) = self.logins.store().game_logs() {
            let lines = self.writer_lines.clone();
            let writer = crate::persist::game_log_writer::GameLogWriter::new(
                Some(sink),
                self.settings.game_logs.clone(),
                Arc::new(move |line: &str| {
                    lines.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(line.to_string());
                }),
            );
            self.world.social.game_logs = Some(Box::new(writer));
        }
        self.auction_store = auctions.clone();
        // The login history (GameServer.java:286-287).
        if let Some(sink) = self.logins.store().login_history() {
            let lines = self.writer_lines.clone();
            let writer = crate::persist::login_history::Writer::new(
                sink,
                history_snapshot(&self.world),
                Arc::new(move |line: &str| {
                    lines.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(line.to_string());
                }),
            );
            self.world.login_history = crate::persist::login_history::LoginHistory::new(Box::new(writer));
        }
        if let (Some(auctions), true) = (auctions, self.config.custom.spawn_auction_npcs) {
            let waits = self.settings.lockstep || self.settings.test_capability;
            let mut market = crate::market::Market::new(auctions, waits)?;
            market.staff_delete = self.settings.staff_commands.auction_delete();
            market.max_listings = self.settings.auction_max_listings;
            market.max_listings_per_item = self.settings.auction_max_listings_per_item;
            self.world.market = Some(Box::new(market));
        }
        if let Some(clans) = clans {
            let lines = self.writer_lines.clone();
            let log = Arc::new(move |line: &str| {
                lines.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(line.to_string());
            });
            crate::player::clans::keep_in(&mut self.world, clans, log)?;
        }
        self.world.sql.store_at(self.logins.store().clone());
        let stored = self.logins.store().accounts().join()?;
        match shared {
            None => self.world.social.backbone = Box::new(crate::social::backbone::LocalBackbone::new(stored)),
            Some(make) => {
                let (backbone, book, realm) =
                    make(stored).map_err(|e| crate::persist::errors::StoreError::IllegalState(e.to_string()))?;
                self.backbone_at(backbone, book, &realm);
            }
        }
        // GameServer.java:376-377, :1378-1387: the store's staff index, none from a store that keeps none, and the
        // deployment's staff rules.
        self.world.staff_index = match self.logins.store().staff_index().join() {
            Ok(entries) => crate::persist::staff_index::StaffIndex::new(entries),
            Err(crate::persist::errors::StoreError::Unreachable(_)) => Default::default(),
            Err(e) => return Err(e),
        };
        self.world.staff_rules = self.logins.store().staff_rules().join()?;
        Ok(())
    }

    /// The live handoff (GameServer.java:266-274): off lockstep and test mode the store's answers and the logins' CPU
    /// work come back through the world's inbox, RSA run by `workers` and bcrypt by `hashing`, the realm's own threads
    /// and bound, and the game thread never waits for them. The host gives it right after the boot, before anything
    /// takes a copy of the handoff.
    pub fn go_live(
        &mut self,
        inbox: crate::handoff::Queue<GameServer>,
        workers: crate::handoff::Workers,
        hashing: crate::login::hashing::Hashing,
    ) {
        self.logins.handoff_to(Handoff::Queued { inbox, workers }, Some(hashing));
        self.world.sql.go_live();
    }

    /// From now on a panic that unwinds out of one player's turn is handed to `panics`, and the world plays on
    /// without that player where it says so: the player logged out unsaved, as one whose session another world holds
    /// is ([`GameServer::session_lost`]), so nothing the panic left half changed is written. Only a live world's
    /// ([`GameServer::go_live`]); lockstep and the test capability keep every panic a stop.
    /// A deliberate deviation (design §2, D-fail-fast).
    pub fn catch_player_panics(&mut self, panics: Box<dyn PlayerPanics>) {
        if matches!(self.logins.handoff(), Handoff::Queued { .. }) {
            self.player_panics = Some(panics);
        }
    }

    /// The game thread's part of a stop ([`stop_world`]): each player's logout confirm written to its connection,
    /// which closes behind it. What the stop still runs into that is not built ends it there, as an exception on
    /// the Java game thread ends its stop: the line says what.
    pub fn stop(&mut self, save: bool) {
        let players = self.world.roster.by_index().to_vec();
        let pre_login = &mut self.pre_login;
        let restarting = self.countdown.restarting();
        let (world, logins) = (&mut self.world, &mut self.logins);
        let fatal = self.fatal.is_some();
        let stopped = stop_world(world, logins, &players, save, fatal, restarting, &ServerRows, &mut |world, p| {
            if let Some(&ordinal) = pre_login.session_of.get(&p)
                && let Some(s) = pre_login.session_mut(ordinal)
            {
                s.connection.write(world.player_mut(p).out.take());
                s.connection.close_after_writes();
            }
            // Every other session of the character (D-attach).
            let attached: Vec<(u32, Vec<u8>)> =
                world.player_mut(p).attached.iter_mut().map(|a| (a.session, a.out.take())).collect();
            for (ordinal, bytes) in attached {
                if let Some(s) = pre_login.session_mut(ordinal) {
                    s.connection.write(bytes);
                    s.connection.close_after_writes();
                }
            }
        });
        if let Err(e) = stopped {
            self.world.log(&format!("the stop ended early: {e}"));
        }
    }

    /// The game thread's part of the stop of a world a panic stopped (D-fail-fast): failed fast for `why`, so it
    /// starts no auction house operation, then stopped with the saves as a world failing fast is
    /// (GameServer.java:3747-3752), its audit log closed with its line of a clean stop (GameServer.java:4160-4164)
    /// and what its stores keep open closed.
    pub fn stop_failed(&mut self, why: &str) {
        if self.fatal.is_none() {
            self.fatal = Some(why.to_string());
        }
        self.logins.stopped = true;
        self.stop(true);
        self.world.audit.close();
        self.close_stores();
    }

    /// What a stop closes once the game thread has run its part and the ports are closed (GameServer.java:3323):
    /// the inbound log's writer, then the game log's, each writing what it still holds (GameServer.java:4137-4140).
    pub fn close_stores(&mut self) {
        if let Some(inbound) = &self.world.inbound {
            inbound.close();
        }
        if let Some(logs) = self.world.social.game_logs.as_mut() {
            logs.close();
        }
        // GameServer.java:4165: the world's players no longer count in its realm's.
        if let Some(count) = &self.logins.players_on_ip {
            count.borrow_mut().close();
        }
        self.world.login_history.close();
        // GameServer.java:4145-4148: the host untaps them from its map links.
        #[cfg(feature = "host")]
        if let Some(taps) = self.own_taps.as_mut() {
            taps.close();
        }
    }

    /// `WorldHost.fenced` (GameServer.java:1437-1453), for a host to give right after the boot: whether this world
    /// may no longer write, another boot holding its number or it declared down while it could not reach the
    /// deployment, read at the head of each tick; and `stop`, run once when it first is, the host's stop of the world
    /// without saving anyone then its process's exit with `FENCED_STATUS`, on a thread of its own.
    pub fn fenced_by(&mut self, fenced: Fenced, stop: Box<dyn Fn() + Send>) {
        self.fenced_by = Some((fenced, stop));
    }

    /// What the world's host does once the world fails fast ([`GameServer::fail_fast`]), for a host to give right
    /// after the boot (`GameServer.exit`, GameServer.java:3951).
    pub fn fails_fast_by(&mut self, host: Box<dyn FailsFast>) {
        self.fails_fast = Some(host);
    }

    /// Whether the world failed fast.
    pub fn failed_fast(&self) -> bool {
        self.fatal.is_some()
    }

    /// `GameServer.failFast` (GameServer.java:3735-3755): a programming bug found in memory (a save row that cannot
    /// be built, the world's structures disagreeing on who is in it). Under the test capability the tick stops at
    /// once; live, the world fails fast with a controlled stop. It ticks no more and takes no more packets or
    /// logins; every player is written but the ones the logins hold unwritable and those whose saves go with
    /// theirs, so nothing passed between them is written on one side alone; an alert names the bug; and the process
    /// exits with its fatal status for its supervisor to start the realm again,
    /// a deliberate deviation (design §2, D-fail-fast).
    pub fn fail_fast(&mut self, why: String, thrown: Option<Fault>, involved: &[PlayerId]) -> Result<(), Fault> {
        if self.settings.test_capability {
            return Err(Fault::illegal_state(why));
        }
        if self.fatal.is_some() {
            return Ok(());
        }
        self.logins.stopped = true;
        let line = match &thrown {
            Some(e) => format!("ALERT stopping the world for a programming bug: {why}: {e}"),
            None => format!("ALERT stopping the world for a programming bug: {why}"),
        };
        self.world.log_line(&line);
        self.fatal = Some(why.clone());
        if let Some(host) = self.fails_fast.take() {
            host.failed(self, &why, thrown.as_ref(), involved);
            self.fails_fast = Some(host);
        }
        Ok(())
    }

    /// The world fails fast on each player whose save row the logins could not build (`logins.unbuildable`,
    /// GameServer.java:416), its report holding it and everyone whose saves go with its.
    fn unbuildable_rows(&mut self) -> Result<(), Fault> {
        for (p, e) in self.logins.take_unbuildable() {
            let why = format!("the save row of {} cannot be built", self.world.player(p).username);
            let involved = self.logins.goes_with(&self.world, p);
            self.fail_fast(why, Some(e), &involved)?;
        }
        Ok(())
    }

    /// `WorldHost.playersPerIp` (GameServer.java:528-530), for a host to give right after the boot: the count
    /// `max_players_per_ip` reads, which the filter tells each change of the world's own players from a host. A
    /// world on its own counts its own filter's.
    pub fn players_per_ip_at(&mut self, count: Box<dyn PlayersPerIp>) {
        let count = Rc::new(std::cell::RefCell::new(count));
        let changed = count.clone();
        self.pre_login.filter().logged_in_counted =
            Box::new(move |host: &str, delta: i32| changed.borrow_mut().changed(host, delta));
        self.logins.players_on_ip = Some(count);
    }

    /// `WorldHost.ipSanctions` (GameServer.java:457-479), for a host to give right after the boot: the
    /// deployment's IP bans and mutes as its store holds them, in place of the data root's two files, and `shared`
    /// told of every change from here on. The world's filter is made anew with them, as the boot makes it for a
    /// deployment's world, the address setting the host gave it kept.
    pub fn ip_sanctions_at(
        &mut self,
        bans: crate::net::packet_filter::Held,
        mutes: crate::net::packet_filter::Held,
        shared: Box<dyn crate::net::packet_filter::Shared>,
    ) {
        let mut filter = PacketFilter::new(self.config.clone());
        {
            let mut old = self.pre_login.filter();
            filter.public_only = old.public_only;
            filter.login_reads_per_second = old.login_reads_per_second;
            filter.logged_in_counted = std::mem::replace(&mut old.logged_in_counted, Box::new(|_, _| {}));
        }
        filter.write = Some(sql_write(self.logins.handoff().clone(), self.world.log_handle()));
        filter.load_shared(&self.world, bans, mutes, shared);
        *self.pre_login.filter() = filter;
    }

    /// `WorldHost.wordLists` (GameServer.java:229-233, :485-499), for a host to give right after the boot: the
    /// deployment's chat filter lists as its store holds them, in place of the data root's files the boot read
    /// ([`GameServer::word_lists`]), and `shared` told of every sync from here on.
    pub fn word_lists_at(
        &mut self,
        lists: std::collections::BTreeMap<crate::player::word_filter::Kind, crate::player::word_filter::Stored>,
        shared: Box<dyn crate::player::word_filter::Shared>,
    ) {
        let mut filter = std::mem::take(&mut self.world.social.word_filter);
        filter.write = Some(sql_write_answered(self.logins.handoff().clone(), self.world.log_handle()));
        filter.load_shared(lists, self.config.game.world_number, shared, &|line| self.world.log(line));
        self.world.social.word_filter = filter;
    }

    /// The world's sleep words from its data root and its `sleepword_` keys (GameServer.java:316-318), refused
    /// where a word's picture would have to be painted as this server does not ([`crate::player::captcha::sleep_words`]).
    #[cfg(feature = "host")]
    pub fn sleep_words_at(&mut self, data_root: &std::path::Path) -> Result<(), String> {
        use crate::player::{captcha, sleep::Sleep};
        let (sleepwords, test) = (self.settings.sleepwords.clone(), self.settings.test_capability);
        sleepwords.check(data_root, test).map_err(|e| e.message)?;
        let mut lines = Vec::new();
        let words = captcha::sleep_words(&self.world, data_root, &sleepwords, &mut |line| lines.push(line))
            .map_err(|e| e.message)?;
        for line in lines {
            self.world.log(&line);
        }
        self.world.sleep = Some(std::rc::Rc::new(Sleep::new(&sleepwords, words)));
        Ok(())
    }

    /// The data root's word lists (Server.java:314), read as the boot reads them.
    pub fn word_lists(&mut self, files: Box<dyn crate::player::word_filter::Files>) {
        let mut filter = crate::player::word_filter::WordFilter::new(files);
        filter.load(&|line| self.world.log(line));
        self.world.social.word_filter = filter;
    }

    /// What the network read, in arrival order; then, as the game thread's loop does once its inbox is empty,
    /// [`GameServer::between_ticks`].
    pub fn received(&mut self, e: NetEvent) -> Result<(), Fault> {
        self.pre_login.on(&mut self.world, e)
    }

    /// Runs `f` on the logins with the rest of the server they work on, then [`GameServer::yield_to_logins`].
    pub fn logins_continue(
        &mut self,
        f: impl FnOnce(&mut Logins, &mut Cx<'_>) -> Result<(), Fault>,
    ) -> Result<(), Fault> {
        let mut cx = Cx { world: &mut self.world, pre: &mut self.pre_login, countdown: &self.countdown };
        let out = f(&mut self.logins, &mut cx);
        self.unbuildable_rows()?;
        self.yield_to_logins()?;
        self.sessions_lost()?;
        out
    }

    /// Each player the logins found another world holds the session of, by a save before its logout's, let go in the
    /// order found (`Logins.onSessionLost`, GameServer.java:298). The logins call that back in place; here it runs
    /// once their work returns.
    fn sessions_lost(&mut self) -> Result<(), Fault> {
        for p in self.logins.take_lost() {
            self.session_lost(p)?;
        }
        Ok(())
    }

    /// `GameServer.sessionLost` of a save before the logout's (GameServer.java:2756-2779): the player logged out at
    /// once, forced, and leaving without the logout's save, so it runs no tick more here, where whatever it did would
    /// be lost or held twice. One that is no longer in the world, or let go already, is left as it is.
    fn session_lost(&mut self, p: PlayerId) -> Result<(), Fault> {
        self.leave_unsaved(p, End::SessionLost)
    }

    /// [`GameServer::session_lost`]'s logout, its session ending as `end`.
    fn leave_unsaved(&mut self, p: PlayerId, end: End) -> Result<(), Fault> {
        let player = self.world.player_mut(p);
        if !player.membership.in_world() || player.session_lost {
            return Ok(());
        }
        player.session_lost = true;
        player.unregister_forced(Some(end));
        if player.logout_queued {
            return Ok(());
        }
        match self.process_logout(p) {
            Ok(()) => Ok(()),
            Err(e) if e.is_runtime() => {
                // `PlayerTick.guard`'s catch: logged, the player's failed ticks counted, nothing cleared.
                let why = e.to_string();
                if e.kind == Kind::Unsupported {
                    let who = crate::not_built::who(&self.world, Some(crate::model::MobRef::Player(p)));
                    self.world.contain(e, &who, "its logout processing")?;
                }
                let player = self.world.player_mut(p);
                player.failed_ticks += 1;
                let line = format!(
                    "Exception during logout processing for player {} ({} tick(s) in a row), skipping them for this \
                     tick: {why}",
                    player.username, player.failed_ticks
                );
                self.world.engine_exception(&line);
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    /// Each map control's player the logins asked to leave for a direct login, taken over in the order asked
    /// (`Logins.yieldToLogin`, GameServer.java:688). The logins call that back in place, between two of their
    /// requests; here it runs once their work returns, before anything else of the game thread.
    fn yield_to_logins(&mut self) -> Result<(), Fault> {
        for p in self.logins.take_yields() {
            self.take_over_from_map(p, false)?;
        }
        Ok(())
    }

    /// The pre-login pass, each packet for the login handler handed to the logins as the pass reaches it, then
    /// [`GameServer::yield_to_logins`].
    fn pre_login_run(&mut self, logins: bool) -> Result<(), Fault> {
        let (executor, countdown) = (&mut self.logins, &self.countdown);
        let out = self.pre_login.run(&mut self.world, logins, &mut |pre, world, session| {
            executor.submit(&mut Cx { world, pre, countdown }, session)
        });
        self.yield_to_logins()?;
        out
    }

    /// The pass between ticks: the admissions and the packets that log nobody in.
    pub fn between_ticks(&mut self) -> Result<(), Fault> {
        if self.pre_login.pending() {
            self.pre_login_run(false)?;
        }
        Ok(())
    }

    /// One tick, in the reference's phase order (Server.java:939-1036 at the reference; upstream
    /// Server.java:704-758).
    pub fn tick(&mut self) -> Result<(), Fault> {
        if self.fatal.is_some() {
            return Ok(());
        }
        // A fenced world may write nothing more (design §8): it stops, saving nobody.
        if let Some((fenced, stop)) = &self.fenced_by
            && fenced()
        {
            if !self.fenced {
                self.fenced = true;
                self.world.log_line(
                    "fenced: another boot holds this world, or it was declared down; stopping without saving anyone",
                );
                // Then the process exits, its other worlds stopping with their saves, for its supervisor to boot the
                // realm again: only a new instance can take the world's number back, and a process that lost it may
                // have lost the others' too.
                stop();
            }
            return Ok(());
        }
        let mut timing = self.tick_sink.as_mut().map(|s| {
            s.begin();
            Timing::start(s.nanos())
        });
        self.custom_walk_polls()?;
        self.sql_between_ticks()?;
        self.backbone_tick_boundary()?;
        self.word_filter_boundary();
        self.market_process()?;
        self.pre_login_run(true)?;
        if self.world.tick() % FILTER_SWEEP_TICKS == 0 {
            self.pre_login.filter().sweep(&self.world);
        }
        self.account_changes()?;
        self.logins_between_ticks()?;
        self.take_joins();
        self.attaches = self.logins.take_attaches();
        self.pre_login.tick_start(&mut self.world)?;
        self.fence(false);
        self.split(&mut timing, |e| &mut e.between);
        if self.settings.npc_sleep {
            self.sleep_pass()?;
        }
        npc_stat_restore::process(&mut self.world);
        self.logout_closes();
        self.world.run_non_player_events()?;
        self.closes_due();
        self.departures()?;
        self.joins()?;
        self.attaches()?;
        self.split(&mut timing, |e| &mut e.events);
        npc_ai::process(&mut self.world)?;
        self.split(&mut timing, |e| &mut e.npc_ai);
        self.player_ticks()?;
        self.split(&mut timing, |e| &mut e.player_ticks);
        self.pidless_catching()?;
        self.shop_cycle()?;
        self.global_messages()?;
        self.split(&mut timing, |e| &mut e.global);
        self.logouts()?;
        self.split(&mut timing, |e| &mut e.logouts);
        if self.settings.npc_sleep {
            self.wake_near()?;
        }
        if let Some(b) = &self.world.bot_transport {
            b.tick_started();
        }
        if let Some(w) = &self.wakes {
            w.hold();
        }
        let flushed_before = self.flushed;
        let updated = self.updates();
        if let Some(w) = &self.wakes {
            w.wake_held();
        }
        if let Some(b) = self.world.bot_transport.take() {
            let mut hooks = EngineHooks {
                world: &mut self.world,
                pre: &mut self.pre_login,
                logins: &self.logins,
                hideable: &mut self.hideable,
                world_number: self.config.game.world_number,
                failed: None,
            };
            b.flush_point(&mut hooks);
            let failed = hooks.failed;
            self.world.bot_transport = Some(b);
            failed.map_or(Ok(()), Err)?;
        }
        updated?;
        self.split(&mut timing, |e| &mut e.updates);
        let scenery = self.view.borrow_mut().scenery_counts();
        if let Some(t) = timing.as_mut() {
            t.event.flushed = self.flushed - flushed_before;
            [t.event.scenery_settled, t.event.scenery_cell, t.event.scenery_regions, t.event.scenery_objects] = scenery;
        }
        self.engine_feed();
        self.feed_sample();
        self.cleanup_flags();
        // The owner taps' seeds read the views every player's update left; their copies change no byte sent
        // (GameServer.java:1636-1640).
        #[cfg(feature = "host")]
        self.own_taps_tick()?;
        self.world.events.cleanup();
        self.combat_vacuum()?;
        // The hosted engine's frames, the tick's last writes: a deliberate deviation (design §2, D-hosted-engine).
        self.engine_tick_end()?;
        self.fence(true);
        self.inbound_tick_end();
        self.unbuildable_rows()?;
        self.check_membership()?;
        self.compute_digest();
        if let (Some(mut t), Some(sink)) = (timing, self.tick_sink.as_mut()) {
            t.event.cleanup = t.split(sink.nanos());
            t.event.tick = self.world.tick();
            t.event.players = self.world.roster.players().len() as i32;
            t.event.npcs = self.world.npc_count as i32;
            sink.tick(&t.event);
        }
        self.world.social.backbone.tick_end();
        self.countdown_after_tick();
        self.world.advance_tick();
        self.logins_tick_done();
        Ok(())
    }

    fn split(&self, timing: &mut Option<Timing>, phase: fn(&mut crate::tick::TickEvent) -> &mut i64) {
        if let (Some(t), Some(sink)) = (timing.as_mut(), &self.tick_sink) {
            let d = t.split(sink.nanos());
            *phase(&mut t.event) = d;
        }
    }

    /// A live tick: one that throws is logged and the next one follows, the tick count advanced regardless, as
    /// upstream's tick catches what it throws and advances (Server.java:757-770). What it threw, for its host.
    pub fn live_tick(&mut self) -> Option<Fault> {
        self.live_tick_reporting(&mut |_, _| {})
    }

    /// [`GameServer::live_tick`], what the tick threw handed to `report` before the tick count moves on, as its crash
    /// report is written (GameServer.java:3612-3617).
    pub fn live_tick_reporting(&mut self, report: &mut dyn FnMut(&mut GameServer, &Fault)) -> Option<Fault> {
        let before = self.world.tick();
        let thrown = self.tick().err();
        if let Some(t) = &thrown {
            self.world.log_line(&format!("exception in server tick: {t}"));
            report(self, t);
        }
        // A fenced world runs no tick, and counts none.
        if self.world.tick() == before && !self.fenced {
            self.world.advance_tick();
            self.logins_tick_done();
        }
        thrown
    }

    /// `Server.run`'s passes between ticks with `want_custom_walking_speed`: one every 10 ms of the tick, each
    /// player's walk then the NPCs' (Server.java:782-791).
    fn custom_walk_polls(&mut self) -> Result<(), Fault> {
        if !self.config.game.want_custom_walk_speed {
            return Ok(());
        }
        let mut poll = (self.config.game.game_tick - 1) / 10;
        while poll > 0 {
            match npc_ai::custom_walk(&mut self.world) {
                Ok(()) => {}
                Err(e) if e.kind == Kind::Unsupported => self.world.contain(e, "the world", "a walking poll")?,
                Err(e) if e.is_runtime() => self.world.log(&format!("Exception in Server run(): {e}")),
                Err(e) => return Err(e),
            }
            poll -= 1;
        }
        Ok(())
    }

    /// The store's answers and content's work on the SQL lane, run on the game thread (`SqlLane.runBetweenTicks`),
    /// then the game log writer's lines.
    fn sql_between_ticks(&mut self) -> Result<(), Fault> {
        crate::sql_lane::run_between_ticks(&mut self.world)?;
        let lines = std::mem::take(&mut *self.writer_lines.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        for line in lines {
            self.world.log_line(&line);
        }
        Ok(())
    }

    /// The backbone's tick boundary (`Backbone.tickBoundary`): what the deployment's other worlds sent since the
    /// last, applied in the bus's order, each as it comes; a world on its own has none. The clans' view settles
    /// after it, then the backbone sends what changed in this world's players that no notice carried. An arrival
    /// whose path is not built is contained alone, and the boundary goes on with the next.
    fn backbone_tick_boundary(&mut self) -> Result<(), Fault> {
        self.world.social.clans.book_mut().begin();
        while let Some(a) = crate::social::backbone::with_local(&mut self.world, |b, local| b.boundary_next(local)) {
            match self.arrival(a) {
                Err(e) if e.kind == Kind::Unsupported => self.world.contain(e, "the world", "a backbone arrival")?,
                done => done?,
            }
        }
        if let Some(refused) = self.world.social.clans.book_mut().settle() {
            crate::player::clans::reconciled(&mut self.world, &refused)?;
        }
        crate::social::backbone::with_local(&mut self.world, |b, local| b.boundary_end(local))
    }

    /// One thing another world sent, as Java's backbone hands it to the receiver GameServer.java:378-389 and
    /// :709-710 give it.
    fn arrival(&mut self, a: crate::social::backbone::Arrival) -> Result<(), Fault> {
        use crate::social::backbone::Arrival;
        use crate::social::clan_book::ClanEvent;
        match a {
            Arrival::Everyone(n) => crate::player::friends::everyone(&mut self.world, &n),
            Arrival::One { to, notice, .. } => crate::player::friends::one(&mut self.world, to, &notice),
            Arrival::Staff(o) => self.staff_order(o),
            Arrival::Auction(n) => {
                if self.world.market.is_some() {
                    crate::market::received(&mut self.world, n)?;
                }
                Ok(())
            }
            Arrival::MapSession(s) => self.map_session(s),
            Arrival::MapYield(name) => self.map_yield(&name),
            Arrival::Clan { kind, from, instance, body } => {
                for e in self.world.social.clans.book_mut().received(kind, from, instance, &body)? {
                    match e {
                        ClanEvent::Arrived(effect) => crate::player::clans::arrived(&mut self.world, &effect)?,
                        ClanEvent::Invited { inviter, inviter_group, invited } => {
                            crate::player::clans::invited_from(&mut self.world, &inviter, inviter_group, &invited)?
                        }
                        ClanEvent::Noted { to, line } => crate::player::clans::noted(&mut self.world, &to, &line)?,
                    }
                }
                Ok(())
            }
            Arrival::ClanElsewhere { username, online } => {
                crate::player::clans::elsewhere(&mut self.world, &username, online)
            }
            Arrival::Social { hash, at, session, change } => {
                crate::player::friends::social(&mut self.world, hash, at, session, &change)
            }
            Arrival::SocialsLost => {
                crate::player::friends::socials_lost(&mut self.world);
                Ok(())
            }
            Arrival::Fault(e) => Err(e),
        }
    }

    /// `GameServer.staffOrder` (GameServer.java:2312-2350): a staff order from another world or an account tool, at
    /// this world's tick boundary.
    pub fn staff_order(&mut self, o: crate::social::staff_order::StaffOrder) -> Result<(), Fault> {
        use crate::social::staff_order::StaffOrder;
        match o {
            StaffOrder::AccountChanged(a) => self.account_changed_elsewhere(a),
            StaffOrder::RenameParked(r) => self.rename_parked(r),
            StaffOrder::Told(t) => {
                let hash = crate::protocol::names::username_to_hash(&t.username);
                if let Some(p) = self.world.online_player(hash)
                    && !self.world.player(p).mob.removed
                {
                    for line in &t.lines {
                        self.world.player_mut(p).send(&Outbound::ServerMessage(
                            crate::protocol::outbound::ServerMessage { icon: 0, r#type: 0, message: line.clone() },
                        ))?;
                    }
                }
                Ok(())
            }
            StaffOrder::CharacterMade(m) => {
                // This realm's character is the one its name finds; another realm's only stands for an identity the
                // index has no character of yet (docs/account-changes.md §4.8).
                let index = &mut self.world.staff_index;
                if index.by_id(m.id).is_none()
                    && (m.realm == self.logins.realm || index.lower_equals(&m.username).is_none())
                {
                    index.put(crate::persist::staff_index::Entry {
                        id: m.id,
                        username: m.username,
                        group_id: m.group_id,
                        banned: 0,
                        login_ip: Some(m.login_ip),
                        creation_ip: Some(m.creation_ip),
                        login_date: m.login_date,
                        total_level: m.total_level,
                        mute_expires: None,
                        global_mute: None,
                    });
                }
                Ok(())
            }
            StaffOrder::IpSanctioned(i) => self.ip_sanctioned_elsewhere(i),
            StaffOrder::IpSanctionsCleared(c) => {
                self.pre_login.filter().cleared_elsewhere(&c);
                Ok(())
            }
            StaffOrder::IpSanctionsReloaded(r) => {
                self.pre_login.filter().reloaded_elsewhere(&r);
                Ok(())
            }
            StaffOrder::FilterWordsChanged(f) => {
                let now = self.world.wall_time();
                self.world.social.word_filter.changed_elsewhere(f, now);
                Ok(())
            }
            StaffOrder::CharacterEdit(e) => self.character_edit(e),
            StaffOrder::AuctionDelete(d) => {
                if self.world.market.is_some() {
                    crate::market::staff_delete(
                        &mut self.world,
                        &d.request_id,
                        d.issuer_group,
                        &d.issuer_name,
                        d.auction,
                        d.version,
                    )
                } else {
                    if let Some(auctions) = &self.auction_store {
                        drop(auctions.staff_refused(&d.request_id, "This world has no auction house"));
                    }
                    Ok(())
                }
            }
        }
    }

    /// `GameServer.accountChangedElsewhere` (GameServer.java:2445-2488): an account change another world or a tool
    /// made, at this world's boundary: its player here takes the state into its play, as upstream's world sets its
    /// own player's group and mute keys (Player.java:1985-1988, :1358-1366), unless a change of its own play is still
    /// being written, after which the latest state applies; a kick of the session this world holds unregisters it;
    /// and for an account not online here, the staff index takes the account's fields.
    fn account_changed_elsewhere(&mut self, a: AccountChanged) -> Result<(), Fault> {
        let s = a.state.clone();
        if let Some(previous) = &a.previous_name {
            self.accounts_seen.remove(&fastrsc_java::string::to_lower_case(previous));
        }
        self.accounts_seen.insert(fastrsc_java::string::to_lower_case(&s.username), s.clone());
        if let Some(previous) = &a.previous_name
            && a.world != self.config.game.world_number
        {
            // UsernameChange.doChangeUsername's socials (UsernameChange.java:46-73), for this world's players, on
            // every world but the one that renamed, which has made them.
            let released = s.former_name == format!("${previous}");
            crate::player::friends::renamed(&mut self.world, previous, &s.username, released)?;
        }
        let hash = crate::protocol::names::username_to_hash(&s.username);
        if let Some(p) = self.world.online_player(hash) {
            if a.kick && a.log_out {
                self.log_out_then_close(p)?;
            } else if a.kick {
                let end = if a.unregister_later { End::Kicked } else { self.kick_end(Some(&s)) };
                self.world.player_mut(p).unregister_with(crate::model::player::player::Force::Forced, Some(end), None);
                if a.unregister_later {
                    self.manual_unregister(hash);
                }
            }
            crate::account_play::taken(self, p, s);
            for line in &a.lines {
                self.world.player_mut(p).send(&Outbound::ServerMessage(crate::protocol::outbound::ServerMessage {
                    icon: 0,
                    r#type: 0,
                    message: line.clone(),
                }))?;
            }
            return Ok(());
        }
        if a.kick {
            // A kick of the session this world's claim holds, its player not yet joined: the join meets it.
            self.kicks_before_join.insert(hash, a.held_epoch);
        }
        let name = a.previous_name.as_deref().unwrap_or(&s.username);
        let Some(id) = self.world.staff_index.lower_equals(name).map(|e| e.id) else { return Ok(()) };
        if a.previous_name.is_some() {
            self.world.staff_index.renamed(id, &s.username);
        }
        let e = self.world.staff_index.by_id_mut(id).expect("the entry just found");
        e.group_id = s.rank;
        e.banned = s.banned;
        e.mute_expires = s.flags.mute_expires;
        e.global_mute = s.flags.global_mute;
        Ok(())
    }

    /// `GameServer.renameParked` (GameServer.java:2501-2531): a rename another world parked with this one, which held
    /// the session (docs/account-changes.md §4.9): its player here at that epoch is told the lines and renamed after
    /// its final save, as upstream renames its own player (Moderator.java:605-617, PlayerService.java:102-105). A
    /// claim here at that epoch whose player has not joined yet keeps it until the join. A session that moved on
    /// since, the player gone, relogged or hopped, has the rename asked again, which parks it where the session is
    /// now, or makes it if no world holds it; the world making it moves its own players' lists, as the issuer's world
    /// does for a rename it makes. One the store parks straight back at the epoch this world asked about, which
    /// nothing here holds (a session whose claim's answer was lost, until the store releases it, or a player's logout
    /// still being written), is asked again after [`RENAME_BOUNCE_PAUSE_MS`], not at every delivery.
    fn rename_parked(&mut self, r: RenameParked) -> Result<(), Fault> {
        let hash = crate::protocol::names::username_to_hash(&r.rename.old_name);
        let p = self.world.online_player(hash);
        let epoch = self.logins.store().epoch_of(hash);
        if epoch == r.held_epoch && p.is_none() {
            self.renames_asked.remove(&r.rename);
            self.renames_before_join.push(r);
            return Ok(());
        }
        let Some(p) = p.filter(|&p| epoch == r.held_epoch && !self.world.player(p).mob.removed) else {
            if self.renames_asked.get(&r.rename) == Some(&r.held_epoch) {
                if self.renames_bounced.is_empty() {
                    self.renames_bounced_at = self.world.game_time() + RENAME_BOUNCE_PAUSE_MS;
                }
                self.renames_bounced.push(r);
                return Ok(());
            }
            return self.ask_again(r);
        };
        self.renames_asked.remove(&r.rename);
        for line in &r.lines {
            self.world.player_mut(p).send(&Outbound::ServerMessage(crate::protocol::outbound::ServerMessage {
                icon: 0,
                r#type: 0,
                message: line.clone(),
            }))?;
        }
        // Made against the character this world holds, whatever the issuer named.
        let mine = Rename { character_id: self.world.player(p).database_id(), ..r.rename };
        let (store, handoff, issuer) = (self.logins.store().clone(), self.logins.handoff().clone(), r.issuer);
        let rename: crate::model::player::player::UsernameChange =
            Rc::new(move |world: &mut GameWorld| renamed_at_logout(world, &store, &handoff, p, &mine, &issuer));
        self.world.player_mut(p).username_change_pending = Some(rename);
        Ok(())
    }

    /// `GameServer.renamesAfterJoins` (GameServer.java:2534-2545): the renames parked with a claim here whose player
    /// had not joined, each looked at again at every boundary; those the store parked straight back, asked again
    /// once their pause has passed.
    fn renames_after_joins(&mut self) -> Result<(), Fault> {
        if !self.renames_before_join.is_empty() {
            for r in std::mem::take(&mut self.renames_before_join) {
                self.rename_parked(r)?;
            }
        }
        if !self.renames_bounced.is_empty() && self.world.game_time() >= self.renames_bounced_at {
            for r in std::mem::take(&mut self.renames_bounced) {
                self.ask_again(r)?;
            }
        }
        Ok(())
    }

    /// `GameServer.askAgain` (GameServer.java:2548-2557): `r` asked of the store again, which parks it where the
    /// session is now or makes it; the epoch it was at kept.
    fn ask_again(&mut self, r: RenameParked) -> Result<(), Fault> {
        self.renames_asked.insert(r.rename.clone(), r.held_epoch);
        let work =
            self.logins.store().rename(r.rename.clone(), Renaming::park(r.lines.clone(), r.issuer.clone()), None);
        let handoff = self.logins.handoff().clone();
        let (rename, issuer) = (r.rename, r.issuer);
        let old_name = rename.old_name.clone();
        // The rename logs its own failure.
        rename_answered(self, server_world, server_itself, &handoff, old_name, work, move |server, o| {
            if o != Renamed::Parked {
                server.renames_asked.remove(&rename);
            }
            renamed_here(&mut server.world, &rename, o, &issuer)
        })
    }

    /// `GameServer.takeOverFromMap` (GameServer.java:2636-2641): `p`, a session the map started, logged out for a
    /// direct login of its character, here or with `elsewhere` on another world: its controls told, then its logout
    /// as its own and a lost connection would make it. A deliberate deviation (design §2, D-map-control).
    fn take_over_from_map(&mut self, p: PlayerId, elsewhere: bool) -> Result<(), Fault> {
        if let Some(b) = &self.world.bot_transport {
            b.taken_over(self.world.player(p).username_hash, elsewhere);
        }
        self.log_out_then_close(p)
    }

    /// `GameServer.mapYield` (GameServer.java:2644-2650): another world's direct login of `name`: its player here
    /// logged out, should the map have started its session.
    fn map_yield(&mut self, name: &str) -> Result<(), Fault> {
        if let Some(p) = self.world.online_player(crate::protocol::names::username_to_hash(name))
            && self.world.player(p).map_controlled
        {
            let line =
                format!("a login of {} on another world takes it over from the map", self.world.player(p).username);
            self.world.log_line(&line);
            self.take_over_from_map(p, true)?;
        }
        Ok(())
    }

    /// `GameServer.manualUnregister` (GameServer.java:2656-2668): upstream's "Manual Unregister Player" event after a
    /// `::kick` (Moderator.java:1057-1068): a second on, the player of `hash`, should it still be here, unregistered
    /// at once.
    fn manual_unregister(&mut self, hash: i64) {
        let ticks = (1000.0 / f64::from(self.world.game_tick)).ceil() as i64;
        let event = crate::event::world_event::WorldEvent::of("Manual Unregister Player", ticks, move |world| {
            if let Some(forced) = world.online_player(hash) {
                let unregister = world.unregister_player.clone();
                unregister(world, forced)?;
            }
            Ok(())
        });
        self.world.add_event(event);
    }

    /// `GameServer.kickEnd` (GameServer.java:2689-2692): the login history's end of an account change's kick: a ban
    /// while the account's state holds one, else a kick.
    fn kick_end(&self, s: Option<&AccountState>) -> End {
        if s.is_some_and(|s| s.banned == -1 || s.banned > self.world.wall_time()) { End::Banned } else { End::Kicked }
    }

    /// `GameServer.staffOrder`'s IP ban or mute made elsewhere (GameServer.java:2333-2341).
    fn ip_sanctioned_elsewhere(&mut self, i: crate::social::staff_order::IpSanctioned) -> Result<(), Fault> {
        let world_number = self.config.game.world_number;
        if self.pre_login.filter().sanctioned_elsewhere(&i) && i.mute && i.until == 0 && i.world != world_number {
            // ::ipmute's lift of the mutes of the IP's players online (SuperModerator.java:666-668, narrowed to the
            // IP by U109), which the world that lifted it made at the command.
            let players = self.world.roster.players().to_vec();
            for p in held_online(&self.world, &i.host, &players) {
                crate::account_play::lift(self, p);
            }
        }
        Ok(())
    }

    /// The map sessions' receiver: the map links of the world's bot transport (GameServer.java:722); a world without
    /// one keeps the backbone's receiver, which does nothing (SharedBackbone.java:81).
    fn map_session(&mut self, s: crate::social::map_session::MapSession) -> Result<(), Fault> {
        if let Some(b) = &self.world.bot_transport {
            b.map_session(s);
        }
        Ok(())
    }

    /// Lockstep (`SharedBackbone.flush`): what changed in this world's players this tick sent, then everything posted
    /// written, the clans' writes after what was posted before them. A host that steps worlds calls it after every
    /// world's tick and before any world reads.
    pub fn backbone_flush(&mut self) -> Result<(), Fault> {
        let first = crate::social::backbone::with_local(&mut self.world, |b, local| b.flush(local));
        first.join().map_err(|e| Fault::illegal_state(e.to_string()))?;
        self.world.social.clans.book_mut().drain()?;
        self.world.social.backbone.flush_after_clans().join().map_err(|e| Fault::illegal_state(e.to_string()))
    }

    /// Lockstep: everything on the bus for this world has arrived, to apply at the next boundary.
    pub fn backbone_catch_up(&mut self) -> Result<(), Fault> {
        self.world.social.backbone.catch_up().join().map_err(|e| Fault::illegal_state(e.to_string()))
    }

    /// The deployment's socials in place of the world's own (`WorldHost.backbone`, GameServer.java:378-390): its
    /// backbone, the store's accounts already in it, and its clans on a world that has them; the test capability
    /// checks the backbone's marks.
    pub fn backbone_at(
        &mut self,
        mut backbone: Box<dyn crate::social::backbone::Backbone>,
        clans: Option<Box<dyn crate::social::clan_book::ClanBook>>,
        realm: &str,
    ) {
        let lines = self.writer_lines.clone();
        let log: std::sync::Arc<dyn Fn(&str) + Send + Sync> = std::sync::Arc::new(move |line: &str| {
            lines.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(line.to_string());
        });
        backbone.log(log.clone());
        backbone.check_marks(self.settings.test_capability);
        self.world.social.backbone = backbone;
        self.logins.realm = realm.to_string();
        if let Some(mut clans) = clans {
            clans.log(log);
            crate::player::clans::wire(&mut self.world, Some(clans));
        }
    }

    /// `WordFilter.boundary`: the word lists' changes held early past their wait.
    fn word_filter_boundary(&mut self) {
        let now = self.world.wall_time();
        let mut filter = std::mem::take(&mut self.world.social.word_filter);
        filter.boundary(now, &|line| self.world.log(line));
        self.world.social.word_filter = filter;
    }

    /// The auction house's pass (`Market.process`), on a world that has one, after the store's answers that have
    /// come: the Java game thread runs those from its inbox between ticks, in the order they completed; here they
    /// run at the head of the tick, in the order they were asked for.
    fn market_process(&mut self) -> Result<(), Fault> {
        let mut rows = OperationRows(&self.logins);
        crate::market::answers(&mut self.world, &mut rows)?;
        crate::market::process(&mut self.world, &mut rows)
    }

    /// `GameServer.accountChanges` (GameServer.java:2431-2437): the play's account state compared with what this
    /// world last knew stored, at each tick boundary: what a command, the engine or a setting changed in play (a
    /// group, a mute key) is an account change, written at once and told to every other world, where upstream
    /// writes it at the player's next save (PlayerService.java:82-108, docs/account-changes.md §4.2):
    /// a deliberate deviation (design §2, D-account-state-at-once). The play already holds it, as upstream's does; the
    /// store's answer changes nothing it sees. Then the renames and the staff edits that waited.
    fn account_changes(&mut self) -> Result<(), Fault> {
        for p in self.world.roster.players().to_vec() {
            crate::account_play::change(self, p);
        }
        self.renames_after_joins()?;
        self.edits_after_joins()
    }

    /// `GameServer.characterEdit` (GameServer.java:1763-1807): the website's staff edit of a character this world
    /// was posted as holding (docs/staff-edits.md §4), made to its player while that player holds the session at
    /// the edit's epoch: once, whatever the deliveries, its mark riding every save of the player until one commits,
    /// and a durable save asked at once. A claim here at that epoch whose player has not joined, or a player whose
    /// auction house operation is in flight, keeps it for a later boundary. With no player of that session here, or
    /// one leaving, whose final row is taken or about to be, the edit is answered missed, and the website picks
    /// again where the character is. What the engine throws making it stops the world: the edit's rules and the
    /// engine disagree, a programming bug.
    pub fn character_edit(&mut self, e: CharacterEdit) -> Result<(), Fault> {
        let hash = crate::protocol::names::username_to_hash(&e.username);
        let p = self.world.online_player(hash);
        let store = self.logins.store().clone();
        let epoch = store.epoch_of(hash);
        if epoch == e.epoch && p.is_none_or(|p| self.world.player(p).auction.is_some()) {
            if !self.edits_waiting.iter().any(|(w, _)| *w == e) {
                self.edits_waiting.push((e, self.world.game_time()));
            }
            return Ok(());
        }
        self.edits_waiting.retain(|(w, _)| *w != e);
        let here = p.filter(|p| {
            let player = self.world.player(*p);
            epoch == e.epoch
                && !player.mob.removed
                && !player.unregistering
                && !player.departing
                && player.membership.in_world()
                && player.database_id() == e.character_id
        });
        let Some(p) = here else {
            drop(store.staff_edit_not_made(&e.request_id, e.attempt, None));
            return Ok(());
        };
        // Delivered again, or posted again at a later attempt: made once. A refusal is answered again at this
        // attempt; an edit made is marked by the save that stores it, whatever the attempt.
        if let Some(refused) = self.world.player(p).staff_edits_made.get(&e.request_id) {
            if !refused.is_empty() {
                drop(store.staff_edit_not_made(&e.request_id, e.attempt, Some(refused)));
            }
            return Ok(());
        }
        let made = self.live_edit(p, &e)?;
        let refused = made.as_ref().err().cloned().unwrap_or_default();
        self.world.player_mut(p).staff_edits_made.insert(e.request_id.clone(), refused);
        match made {
            Err(refused) => drop(store.staff_edit_not_made(&e.request_id, e.attempt, Some(&refused))),
            Ok(m) => {
                self.world.player_mut(p).staff_edits.push(crate::persist::StaffEditDone {
                    request_id: e.request_id,
                    attempt: e.attempt,
                    before: m.before,
                    after: m.after,
                    line: m.line,
                });
                autosave(&mut self.world, p);
            }
        }
        Ok(())
    }

    /// `LiveEdits.apply` with what the tick's handlers reach.
    fn live_edit(&mut self, p: PlayerId, e: &CharacterEdit) -> Result<crate::staff::live_edits::Tried, Fault> {
        let mut seams = Entry {
            view: &self.view,
            logins: &mut self.logins,
            pre: &mut self.pre_login,
            countdown: &self.countdown,
            stamp: &*self.stamp,
        };
        let mut cx = packets::Cx { packets: &self.packets, seams: &mut seams };
        crate::staff::live_edits::apply(&mut self.world, p, e, &mut cx)
    }

    /// `GameServer.editsAfterJoins` (GameServer.java:1810-1822): the staff edits kept for a later boundary, each
    /// looked at again at every one; missed once kept past [`EDIT_WAIT_MS`].
    fn edits_after_joins(&mut self) -> Result<(), Fault> {
        if self.edits_waiting.is_empty() {
            return Ok(());
        }
        for (e, since) in self.edits_waiting.clone() {
            if self.world.game_time() - since > EDIT_WAIT_MS {
                self.edits_waiting.retain(|(w, _)| *w != e);
                drop(self.logins.store().staff_edit_not_made(&e.request_id, e.attempt, None));
            } else {
                self.character_edit(e)?;
            }
        }
        Ok(())
    }

    /// The executor's pass: the saves, then the logins and registrations (`Logins.runBetweenTicks`).
    fn logins_between_ticks(&mut self) -> Result<(), Fault> {
        self.logins_continue(|logins, cx| logins.run_between_ticks(cx))
    }

    /// The logins that join this tick, taken before the session ids of the tick start.
    fn take_joins(&mut self) {
        self.joins = self.logins.take_joins(&self.world);
    }

    /// The outbound fences a test host reads, before the tick and after it. Not built.
    fn fence(&mut self, _end: bool) {}

    /// The players of the world list where they stand, in the order they joined.
    fn player_positions(&self) -> (Vec<i32>, Vec<i32>) {
        let players = self.world.roster.players();
        (
            players.iter().map(|&p| self.world.player(p).mob.x).collect(),
            players.iter().map(|&p| self.world.player(p).mob.y).collect(),
        )
    }

    /// With `npc_sleep`: the players' positions, then [`npc_ai::sleep_pass`].
    fn sleep_pass(&mut self) -> Result<(), Fault> {
        let (xs, ys) = self.player_positions();
        npc_ai::sleep_pass(&mut self.world, &xs, &ys)
    }

    /// The connections of logged-out players whose close is due.
    fn logout_closes(&mut self) {
        while self.logout_closes.front().is_some_and(|(tick, _)| *tick <= self.world.tick()) {
            let (_, ordinal) = self.logout_closes.pop_front().expect("peeked");
            if let Some(s) = self.pre_login.session_mut(ordinal) {
                s.connection.close();
            }
        }
    }

    /// The connections of each player whose "Close after a logout request" came due in the events just run: every
    /// session of the character not closed yet (D-attach).
    fn closes_due(&mut self) {
        for p in std::mem::take(&mut self.world.closes_due) {
            for s in sessions::sessions(&self.world, &self.pre_login, p) {
                if let Some(s) = self.pre_login.session_mut(s)
                    && !s.closed
                {
                    s.connection.close();
                }
            }
            self.world.release_player(p);
        }
    }

    /// `GameServer.logOutThenClose` (docs/bot-transport.md §3.12): a logout the player's own user asked for elsewhere
    /// (a revoked link's sign-out, a map control's right gone), never a kick, so no way out of a fight. An ordinary
    /// logout request, as the client's logout sends (LogoutRequest.java:12-23), which logs the player out at the next
    /// logout phase if it may log out (Player.java:818-835); then, two ticks on, every session of the character
    /// closed, as a client going away closes it, whose unregister waits out any fight or duel
    /// (RSCConnectionHandler.java:137-151, UnregisterRequest.java:50-69). Between ticks.
    /// A deliberate deviation (design §2, D-self-service-logout).
    pub fn log_out_then_close(&mut self, p: PlayerId) -> Result<(), Fault> {
        let player = self.world.player(p);
        if !player.logged_in || player.unregistering {
            return Ok(());
        }
        let mut seams = Entry {
            view: &self.view,
            logins: &mut self.logins,
            pre: &mut self.pre_login,
            countdown: &self.countdown,
            stamp: &*self.stamp,
        };
        packets::logout_request(&mut self.world, p, &mut packets::Cx { packets: &self.packets, seams: &mut seams })?;
        // The event keeps the player as Java's keeps its `Player`: held until its close has run.
        self.world.hold_player(p);
        let close = crate::event::game_event::GameEvent::new(
            None,
            "Close after a logout request",
            crate::event::game_event::Dedup::AllowMultiple,
            2,
            Box::new(CloseAfterLogout(p)),
        );
        self.world.add_event(close);
        Ok(())
    }

    /// The connection of the session of `hash`'s character, a player in the world and not leaving, its session open:
    /// the bot transport's `Hooks.online`. None for none.
    pub fn online_session(&self, hash: i64) -> Option<u32> {
        let p = self.world.online_player(hash)?;
        let player = self.world.player(p);
        if !player.logged_in || player.unregistering {
            return None;
        }
        let &s = self.pre_login.session_of.get(&p)?;
        self.pre_login.session(s).filter(|s| !s.closed).map(|_| s)
    }

    /// The bot transport's `Hooks.logOut`: the player of connection `ordinal` logged out as
    /// [`GameServer::log_out_then_close`] does, or the connection closed at once without one.
    pub fn log_out_session(&mut self, ordinal: u32) -> Result<(), Fault> {
        match self.pre_login.session(ordinal).map(|s| s.player) {
            Some(Some(p)) => self.log_out_then_close(p),
            Some(None) => {
                if let Some(s) = self.pre_login.session_mut(ordinal) {
                    s.connection.close();
                }
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// The tick's joins, each a player entering the world.
    fn joins(&mut self) -> Result<(), Fault> {
        for j in std::mem::take(&mut self.joins) {
            self.join(j)?;
            // A session found lost while the admission published the player: it leaves once it is wholly in the world,
            // so nothing of the admission runs after its departure (GameServer.java:2765-2769, :2131-2133).
            self.sessions_lost()?;
        }
        Ok(())
    }

    /// One held join: the player admitted to the world in one step, or not at all (docs/item-integrity.md §15.4).
    /// Every read of the join that can throw on what the character holds is made first, on the plain data: one that
    /// throws publishes nothing, the claim let go unsaved and the connection closed; any other throw takes the
    /// player out at once with a final save of what it is then. Both are a deliberate deviation (design §2, U161).
    /// A login whose connection closed before its join is an admission not made.
    fn join(&mut self, j: Join) -> Result<(), Fault> {
        let p = j.player;
        let host = match self.pre_login.session(j.session) {
            Some(s) if !s.closed => s.connection.host_address(),
            _ => {
                self.not_admitted(&j, None, "its connection closed first");
                return Ok(());
            }
        };
        let valid = player_events::validate(self.world.player(p))
            .and_then(|()| world_entry::validate(&self.world, self.world.player(p)));
        if let Err(e) = valid {
            if !e.is_runtime() {
                return Err(e);
            }
            self.not_admitted(&j, Some(&host), &format!("its join could not be made: {e}"));
            if let Some(s) = self.pre_login.session_mut(j.session) {
                s.connection.close();
            }
            return self.join_failed(p, e);
        }
        if let Err(e) = self.publish(&j, &host) {
            if !e.is_runtime() {
                return Err(e);
            }
            // Whatever else throws, the player leaves at once through the departure, with a final save of what it
            // is now: its join may have changed it.
            let wall = self.world.wall_time();
            let player = self.world.player_mut(p);
            player.out.drop_frame();
            player.out.discard();
            player.logout_ms = wall;
            // GameServer.java:2113-2115: what the login history keeps, and the CLOSED code a seat's close reads.
            player.set_logout_end(Some(crate::persist::login_history::End::Error));
            player.logout_detail = Some("the join failed".to_string());
            let hash = player.username_hash;
            self.pre_login.filter().remove_logged_in_player(&host, hash);
            self.pre_login.filter().remove_player_connection(j.session);
            if let Some(s) = self.pre_login.session_mut(j.session) {
                s.connection.close();
            }
            self.logins_continue(|logins, cx| logins.depart_at_once(cx, p))?;
            return self.join_failed(p, e);
        }
        crate::player::friends::joined(&mut self.world, p)
    }

    fn join_failed(&mut self, p: PlayerId, e: Fault) -> Result<(), Fault> {
        let name = self.world.player_name(p);
        let line = format!("Exception during the login of player {name}, closing its session: {e}");
        if e.kind == Kind::Unsupported {
            self.world.contain(e, &format!("player {name}"), "its login")?;
        }
        self.world.metrics.engine_exception();
        self.world.log_line(&line);
        Ok(())
    }

    /// A login answered as a success whose admission is not made: its membership gone and its events with it, its
    /// host's count of players down, its claim let go unsaved; it never joins,
    /// a deliberate deviation (design §2, D-closed-before-join).
    fn not_admitted(&mut self, j: &Join, host: Option<&str>, why: &str) {
        let p = j.player;
        self.world.player_mut(p).membership.ended();
        self.world.stop_player_events(p);
        let hash = self.world.player(p).username_hash;
        crate::player::friends::not_joining(&mut self.world, hash);
        let host = match host {
            Some(h) => Some(h.to_string()),
            None => self.pre_login.session(j.session).map(|s| s.connection.host_address()),
        };
        if let Some(host) = host {
            self.pre_login.filter().remove_logged_in_player(&host, hash);
        }
        self.kicks_before_join.remove(&hash);
        self.world.log_line(&format!("login name={} not joined: {why}", self.world.player(p).username));
        self.logins.not_admitted(&mut self.world, p);
    }

    /// `loadingComplete` (LoginPacketHandler.java:546-566 for a custom client, :208-231 for a 235 one, :290-313 for
    /// 196 to 203) and `World.registerPlayer` (World.java:672-699), in their order: the player in the world list and
    /// its region, then a custom client's server configs open world entry. An authentic client's ciphers are set
    /// first, both from its login block's keys, and it gets no configs.
    fn publish(&mut self, j: &Join, host: &str) -> Result<(), Fault> {
        let p = j.player;
        let index = self.world.roster_put(p)?;
        self.world.player_mut(p).membership.admitted()?;
        self.logins.fence.admitted(&self.world, p)?;
        presence::entered(&mut self.world, p)?;
        // A change of the account committed after its claim read it, which this world took while the player was not
        // yet here: the join takes the later of the two (docs/account-changes.md §4.6).
        let later =
            self.accounts_seen.get(&fastrsc_java::string::to_lower_case(&self.world.player(p).username)).cloned();
        if let Some(later) = &later {
            crate::account_play::taken(self, p, later.clone());
        }
        let hash = self.world.player(p).username_hash;
        if let Some(kicked) = self.kicks_before_join.remove(&hash)
            && kicked == self.logins.store().epoch_of(hash)
        {
            let end = self.kick_end(later.as_ref());
            self.world.player_mut(p).unregister_with(crate::model::player::player::Force::Forced, Some(end), None);
        }
        let online = self.world.roster.players().len();
        self.world.metrics.joined(self.world.player(p).profile.family);
        self.world.inbound_player(p);
        let image = self.world.image.clone();
        let wall = self.world.wall_time();
        let operator_local = self.world.public_clients_only && !fastrsc_addresses::client_addresses::is_public(host);
        let local = if operator_local { " operator-local" } else { "" };
        let s = self.pre_login.session_mut(j.session).ok_or_else(Fault::null_pointer)?;
        let bot = s.connection.bot_channel();
        let player = self.world.player_mut(p);
        let family = player.profile.family;
        let line = format!(
            "login name={} ip={host}{local} client={} version={} index={index} online={online}",
            player.username,
            fastrsc_java::string::to_lower_case(family.name()),
            player.client_version
        );
        // The login path that ran decides (LoginPacketHandler.java:145, :557): an ISAAC family's keys seed both
        // ciphers, a family below 178 frames by its version (:377-395, :445-462), and the custom one's player is
        // sent the server configs. A bot channel carries no ISAAC: an ISAAC family's opcodes go in the clear
        // (D-bot-transport).
        let framing = if bot { codecs::channel_framing(family) } else { codecs::framing(family) };
        match framing {
            Framing::Isaac => {
                let keys = player.isaac_keys.ok_or_else(Fault::null_pointer)?;
                s.connection.authentic(
                    fastrsc_prelogin::isaac::Isaac::new(&keys),
                    fastrsc_prelogin::families::check(player.client_version),
                );
                player.out.authentic(fastrsc_prelogin::isaac::Isaac::new(&keys), family);
            }
            Framing::Custom => {}
            Framing::Clear => {
                s.connection.plain(fastrsc_prelogin::frame_reader::Framing::Clear);
                player.out.plain(framing, codecs::generator(family, Some(image)));
            }
            Framing::U16 => {
                s.connection.plain(fastrsc_prelogin::frame_reader::Framing::U16);
                player.out.plain(framing, codecs::generator(family, Some(image)));
            }
        }
        // A hosted bot's outbox writes typed records for its engine, those of what its bot cares about, and it is sent
        // neither the server configs nor a view: a deliberate deviation (design §2, D-hosted-engine).
        let hosted = s.connection.hosted();
        if !hosted {
            player.out.bound(player.profile.max_packet_length);
        }
        if hosted {
            player.out.plain(
                Framing::Custom,
                crate::protocol::hosted_generator::HostedGenerator::of(s.connection.interests()),
            );
            player.hosted = true;
            // A trusted seat's engine makes its views; a hosted-family channel's player has the whole view kept, as a
            // socket's.
            player.view_npcs_only = s.connection.trusted() && !s.connection.views_checked();
            player.view_out =
                crate::login::sessions::view_out(!s.connection.trusted(), player.profile.max_packet_length);
            #[cfg(feature = "host")]
            if let Some(memory) = s.connection.hosted_memory() {
                player.hosted_memory = Some(memory);
            }
        }
        s.player = Some(p);
        s.connection.closes_with(player.closed_code.clone());
        s.connection.joined(true);
        s.connection.named(&player.username);
        self.pre_login.session_of.insert(p, j.session);
        self.world.log_line(&line);
        if self.world.login_history.keeps() {
            let at = self.world.wall_time();
            let session = self.world.login_history.next(at);
            let player = self.world.player_mut(p);
            player.history = Some(session);
            let opened = crate::persist::login_history::Opened {
                session,
                character_id: player.database_id(),
                username: player.username.clone(),
                client: j.client.clone().ok_or_else(Fault::null_pointer)?,
                reconnect: j.reconnect,
                response: player.login_response,
                row: Some(j.row.clone()),
            };
            self.world.login_history.add(crate::persist::login_history::Event::Opened(opened));
        }
        if framing == Framing::Custom && !hosted {
            let frame = self.pre_login.config_frame().to_vec();
            self.world.player_mut(p).out.raw(&frame);
        }
        admission::first_login(&mut self.world, p);
        let player = self.world.player_mut(p);
        player.mob.busy = false;
        // registerPlayer writes the login on the account: the clock's seconds (Query.java:15), the wall time, and
        // the client's IP (World.java:678, PlayerOnlineFlagQuery.java:16-21).
        player.login_stamp = wall / 1000;
        player.login_ip = Some(host.to_string());
        // Past the logins' test an address not public under public_clients_only is an operator-local account's: its
        // address is written on the account nowhere, so no match, sanction or webclient-only test sees it
        // (GameServer.java:2278-2281), a deliberate deviation (design §2, D-public-clients).
        player.operator_local = operator_local;
        player.linked = bot;
        let hash = player.username_hash;
        if let Some(b) = &self.world.bot_transport {
            // A takeover's map controls control the session that follows:
            // a deliberate deviation (design §2, D-map-control).
            b.joined(hash);
        }
        let mut cx = Cx { world: &mut self.world, pre: &mut self.pre_login, countdown: &self.countdown };
        self.logins.stamp_login(&mut cx, p)?;
        self.world.regions.moved_player(&mut self.world.players, p);
        self.world.player_mut(p).announced = true;
        presence::logged_in(&mut self.world, p)?;
        player_events::registered(&mut self.world, p)?;
        let mut entry = Entry {
            view: &self.view,
            logins: &mut self.logins,
            pre: &mut self.pre_login,
            countdown: &self.countdown,
            stamp: &*self.stamp,
        };
        world_entry::send(&mut self.world, p, &mut entry)?;
        player_events::joined(&mut self.world, p)?;
        // A login only, never a bot channel's reattach: the crossing the save caught the player part-way through.
        self.world.crossing_at_login(p)?;
        admission::released_name_explanation(&mut self.world, p)?;
        let recorded = self.world.player(p).recorded_ip().to_string();
        admission::ip_mute(&mut self.world, &self.pre_login.filter(), p, &recorded);
        Ok(())
    }

    /// A bot channel's or a hosted seat's player, held after its link was lost, taken up by an open on another link
    /// (docs/bot-transport.md §3.10): the windows a fresh login cannot show ended as the game ends them for a player
    /// who walks away, what was waiting for the old client dropped, then the full login state as a join sends it, the
    /// views emptied so the next update sends everything in range as new, and a sleeping player its sleep screen
    /// again. False for a player leaving or gone. A deliberate deviation (design §2, D-bot-reattach).
    pub fn reattach(&mut self, ordinal: u32) -> Result<bool, Fault> {
        let Some(s) = self.pre_login.session(ordinal) else { return Ok(false) };
        let (Some(p), false) = (s.player, s.closed) else { return Ok(false) };
        let hosted = s.connection.hosted();
        let host = s.connection.host_address();
        let player = self.world.player(p);
        if !player.logged_in || player.unregistering || player.logout_queued || player.saving {
            return Ok(false);
        }
        if !player.attached.is_empty() {
            // Beside another session, the windows the others show stay open: this session alone is sent the state
            // anew (D-attach).
            self.refresh(p, ordinal)?;
            let player = self.world.player(p);
            let line = format!(
                "reattach name={} ip={host} index={} sessions={}",
                player.username,
                player.index,
                player.attached.len() + 1
            );
            self.world.log_line(&line);
            return Ok(true);
        }
        let duel_recipient = player.duel.recipient;
        if player.trade.recipient.is_some() || player.trade.active {
            self.world.trade_reset_all(p)?;
        }
        let player = self.world.player(p);
        let dueling = player.duel.dueling(duel_recipient.map(|r| &self.world.player(r).duel));
        if !dueling && (player.duel.recipient.is_some() || player.duel.active) {
            self.world.duel_reset_all(p)?;
        }
        if self.world.player(p).menu_handler.is_some() {
            crate::action::actions::reset_menu_handler(&mut self.world, p)?;
        }
        if self.world.player(p).accessing_bank {
            crate::action::actions::reset_bank(&mut self.world, p)?;
        }
        if self.world.player(p).shop.is_some() {
            crate::action::actions::reset_shop(&mut self.world, p)?;
        }
        let player = self.world.player_mut(p);
        player.out.drop_frame();
        player.out.discard();
        self.world.reset_view(p);
        // A hosted seat is sent no server configs (D-hosted-engine).
        if self.world.player(p).profile.family == Family::Custom && !hosted {
            let frame = self.pre_login.config_frame().to_vec();
            self.world.player_mut(p).out.raw(&frame);
        }
        let mut entry = Entry {
            view: &self.view,
            logins: &mut self.logins,
            pre: &mut self.pre_login,
            countdown: &self.countdown,
            stamp: &*self.stamp,
        };
        world_entry::send_reattached(&mut self.world, p, &mut entry)?;
        if self.world.player(p).sleeping {
            crate::player::sleep::resend(&mut self.world, p)?;
        }
        let now = self.world.game_time();
        let player = self.world.player_mut(p);
        player.last_client_activity = now;
        let line = format!("reattach name={} ip={host} index={}", player.username, player.index);
        self.world.log_line(&line);
        Ok(true)
    }

    /// The sessions answered as attaching ([`Logins::take_attaches`]), after the joins, in the order their logins
    /// were answered: a deliberate deviation (design §2, D-attach).
    fn attaches(&mut self) -> Result<(), Fault> {
        for a in std::mem::take(&mut self.attaches) {
            self.attach(a)?;
        }
        Ok(())
    }

    /// A login answered as attaching, at the tick's start: its connection framed for its family, as a join's is, and
    /// sent, alone, what a client holds of the character (the world info, then [`client_state`]'s panels and open
    /// screens); its view begins empty, so the update phase sends it everything in range. Beside a session that
    /// stands, it is attached, with a view of its own but for a seat; where every session had closed, it is the
    /// player's first again, the player's view emptied and its wait to leave ended. A connection closed meanwhile is
    /// nothing; a player gone meanwhile closes it. D-attach.
    fn attach(&mut self, a: crate::login::logins::Attach) -> Result<(), Fault> {
        let (ordinal, p) = (a.session, a.player);
        match self.pre_login.session(ordinal) {
            Some(s) if !s.closed => {}
            _ => return Ok(()),
        }
        let before = sessions::session_count(&self.world, &self.pre_login, p);
        if before < 0 {
            let line = format!("attach name={} not made: its player left first", self.world.player(p).username);
            self.world.log_line(&line);
            if let Some(s) = self.pre_login.session_mut(ordinal) {
                s.connection.close();
            }
            return Ok(());
        }
        let family = self.world.player(p).profile.family;
        let image = self.world.image.clone();
        let config_frame = self.pre_login.config_frame().to_vec();
        let s = self.pre_login.session_mut(ordinal).ok_or_else(Fault::null_pointer)?;
        let c = &s.connection;
        let mut out = crate::protocol::outbox::Outbox::new();
        let framing = if c.bot_channel() { codecs::channel_framing(family) } else { codecs::framing(family) };
        let hosted = c.hosted();
        let linked = c.bot_channel();
        let host = c.host_address();
        if hosted {
            out.plain(Framing::Custom, crate::protocol::hosted_generator::HostedGenerator::of(c.interests()));
        } else {
            match framing {
                Framing::Isaac => {
                    let keys = a.login.r.isaac_keys.ok_or_else(Fault::null_pointer)?;
                    c.authentic(
                        fastrsc_prelogin::isaac::Isaac::new(&keys),
                        fastrsc_prelogin::families::check(a.login.r.client_version),
                    );
                    out.authentic(fastrsc_prelogin::isaac::Isaac::new(&keys), family);
                }
                Framing::Custom => {}
                Framing::Clear => {
                    c.plain(fastrsc_prelogin::frame_reader::Framing::Clear);
                    out.plain(framing, codecs::generator(family, Some(image)));
                }
                Framing::U16 => {
                    c.plain(fastrsc_prelogin::frame_reader::Framing::U16);
                    out.plain(framing, codecs::generator(family, Some(image)));
                }
            }
            out.bound(self.world.player(p).profile.max_packet_length);
        }
        c.joined(true);
        c.named(&self.world.player(p).username);
        c.closes_with(self.world.player(p).closed_code.clone());
        s.player = Some(p);
        if framing == Framing::Custom && !hosted {
            out.raw(&config_frame);
        }
        let player = self.world.player_mut(p);
        out.told_on_tutorial = player.out.told_on_tutorial;
        out.told_on_black_hole = player.out.told_on_black_hole;
        if before == 0 {
            out.recorder = player.out.recorder.take();
            player.out = out;
            self.pre_login.session_of.insert(p, ordinal);
            self.world.reset_view(p);
            if let Some(e) = self.world.player_mut(p).connection_restored() {
                self.world.stop_event(e);
                self.world.events.release(e);
            }
            sessions::first_session(&mut self.world, &self.pre_login, p, ordinal);
            self.send_state(p, None)?;
        } else {
            let view = if hosted {
                None
            } else {
                let mut view = crate::view::player_view::PlayerView::new();
                self.world.reset_view_of(&mut view);
                Some(view)
            };
            self.world.player_mut(p).attached.push(crate::model::player::player::Attached {
                session: ordinal,
                out,
                view,
            });
            let memory = sessions::hosted_memory(&self.world, &self.pre_login, p);
            self.world.player_mut(p).hosted_memory = memory;
            self.send_state(p, Some(ordinal))?;
        }
        let now = self.world.game_time();
        self.world.player_mut(p).last_client_activity = now;
        self.world.inbound_session(p, true, i64::from(ordinal));
        let player = self.world.player_mut(p);
        let line = format!(
            "attach name={} ip={host} index={} sessions={}{}",
            player.username,
            player.index,
            before + 1,
            if hosted {
                " hosted"
            } else if linked {
                " linked"
            } else {
                ""
            }
        );
        self.world.log_line(&line);
        Ok(())
    }

    /// What a client holds of `p`, to one session's outbox alone (`attached`'s, else the player's own): the world
    /// info, then its panels and open screens, the sleep screen with the picture of the word the character sleeps
    /// on, none drawn anew. D-attach.
    fn send_state(&mut self, p: PlayerId, attached: Option<u32>) -> Result<(), Fault> {
        let info = Outbound::WorldInfo(world_entry::world_info(self.world.player(p)));
        let state = {
            let mut entry = Entry {
                view: &self.view,
                logins: &mut self.logins,
                pre: &mut self.pre_login,
                countdown: &self.countdown,
                stamp: &*self.stamp,
            };
            crate::player::client_state::apply(&self.world, p, &mut entry)?
        };
        let player = self.world.player_mut(p);
        let picture = player.sleep_picture.clone();
        let out = match attached {
            None => &mut player.out,
            Some(s) => &mut player.attached.iter_mut().find(|a| a.session == s).ok_or_else(Fault::null_pointer)?.out,
        };
        out.send(&info)?;
        for o in state {
            match (&o, &picture) {
                (Outbound::Built(b), Some(picture)) if b.opcode == crate::player::client_state::SLEEP_SCREEN => {
                    out.send_later(b.opcode, Box::new(picture.clone()))?;
                }
                _ => out.send(&o)?,
            }
        }
        Ok(())
    }

    /// `ordinal`, one of `p`'s sessions beside another, taken up again by its link (a bot channel's or a seat's
    /// reattach): what waited for it dropped, its view emptied, and the state sent to it alone, as an attach sends
    /// it. D-attach.
    fn refresh(&mut self, p: PlayerId, ordinal: u32) -> Result<(), Fault> {
        let first = self.pre_login.session_of.get(&p) == Some(&ordinal);
        let hosted = self.pre_login.session(ordinal).is_some_and(|s| s.connection.hosted());
        let config_frame = self.pre_login.config_frame().to_vec();
        let custom = self.world.player(p).profile.family == Family::Custom;
        let player = self.world.player_mut(p);
        let out = if first {
            &mut player.out
        } else {
            let a = player.attached.iter_mut().find(|a| a.session == ordinal).ok_or_else(Fault::null_pointer)?;
            &mut a.out
        };
        out.drop_frame();
        out.discard();
        if custom && !hosted {
            out.raw(&config_frame);
        }
        if first {
            self.world.reset_view(p);
        } else if let Some(i) = self.world.player(p).attached.iter().position(|a| a.session == ordinal)
            && let Some(mut view) = self.world.player_mut(p).attached[i].view.take()
        {
            self.world.reset_view_of(&mut view);
            self.world.player_mut(p).attached[i].view = Some(view);
        }
        self.send_state(p, if first { None } else { Some(ordinal) })?;
        let now = self.world.game_time();
        self.world.player_mut(p).last_client_activity = now;
        Ok(())
    }

    /// Each player's tick, in PID order with `shuffle_pid_order`, else in index order; the order is shuffled at
    /// each interval whether or not anyone is in it (reference Server.java:957-969).
    fn player_ticks(&mut self) -> Result<(), Fault> {
        if self.world.shuffle_pid_order {
            // GameServer.java:1539-1544, `for (int pid : world.pid.order())`, reads each slot of the order and of the
            // roster as the pass reaches it: a shuffle in a player's turn orders the rest of the pass, which can reach
            // a player again or not at all.
            for i in 0..self.world.pid.order().len() {
                let pid = self.world.pid.order()[i];
                if let Some(p) = self.world.roster.slot(pid) {
                    self.player_tick(p)?;
                }
            }
            let interval = i64::from(self.world.shuffle_pid_order_interval);
            if interval == 0 {
                return Err(Fault::new(Kind::Runtime, "java.lang.ArithmeticException", Some("/ by zero".to_string())));
            }
            if self.world.tick() % interval == 0 {
                self.world.pid.shuffle(&mut self.world.streams);
            }
        } else {
            for p in self.world.roster.by_index().to_vec() {
                self.player_tick(p)?;
            }
        }
        Ok(())
    }

    /// `PlayerTick.process`: the player's turn. On a world that catches them
    /// ([`GameServer::catch_player_panics`]), a panic that unwinds out of it is the player's alone where nothing of
    /// it is mid-way into another player's hands ([`hands_over`]).
    fn player_tick(&mut self, p: PlayerId) -> Result<(), Fault> {
        let started = crate::recorded::start();
        let player = if started == 0 { 0 } else { self.world.player(p).database_id() };
        let turn = if self.player_panics.is_none() {
            self.player_turn(p)
        } else {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.player_turn(p))) {
                Ok(turn) => turn,
                Err(panic) => self.player_panicked(p, panic),
            }
        };
        crate::recorded::player_turn(self.world.config.game.world_number, player, started);
        turn
    }

    /// A panic out of `p`'s turn: the world plays on without `p`, logged out unsaved, where the host says so, else
    /// the panic unwinds on to stop the world. A panic in a hand-over always does: the other side may hold what `p`
    /// gave, and `p`'s last save still holds it too.
    fn player_panicked(&mut self, p: PlayerId, panic: Box<dyn std::any::Any + Send>) -> Result<(), Fault> {
        if hands_over(&self.world, p) {
            std::panic::resume_unwind(panic);
        }
        let panics = self.player_panics.take().expect("caught only with a host's");
        let plays_on = panics.caught(self, p, &*panic);
        self.player_panics = Some(panics);
        if !plays_on {
            std::panic::resume_unwind(panic);
        }
        // A save its turn asked for before the panic would write what the panic left half changed.
        self.world.saves.retain(|s| s.player != p);
        self.leave_unsaved(p, End::Error)
    }

    /// `PlayerTick.process`: the player's turn, and what it throws counted against the player as a failed tick, the
    /// rest of the tick going on with the next player; the third failed tick in a row also drops the connection,
    /// a deliberate deviation (design §2, U8).
    fn player_turn(&mut self, p: PlayerId) -> Result<(), Fault> {
        let ticked = {
            let mut seams = Entry {
                view: &self.view,
                logins: &mut self.logins,
                pre: &mut self.pre_login,
                countdown: &self.countdown,
                stamp: &*self.stamp,
            };
            let mut cx = packets::Cx { packets: &self.packets, seams: &mut seams };
            crate::player::player_tick::process_tick(&mut self.world, p, &mut cx)
        };
        self.drop_hosted(p);
        self.guard(p, "tick processing", ticked, true)
    }

    /// `PlayerTick.dropHosted`: the hosted seat of `p` its turn closed, its engine told why (EngineFrames' `CLOSED_*`).
    /// D-hosted-engine.
    fn drop_hosted(&mut self, p: PlayerId) {
        let code = std::mem::take(&mut self.world.player_mut(p).drop_hosted);
        if code == 0 {
            return;
        }
        if let Some(o) = sessions::hosted_session(&self.world, &self.pre_login, p)
            && let Some(s) = self.pre_login.session_mut(o)
        {
            s.connection.closing_for(code);
            s.connection.close();
        }
    }

    /// `PlayerTick.guard` (PlayerTick.java:66-95): what `work` threw counted against the player as a failed tick,
    /// the rest of the tick going on with the next player. Only the tick's own processing clears the count.
    fn guard(&mut self, p: PlayerId, stage: &str, work: Result<(), Fault>, clears: bool) -> Result<(), Fault> {
        match work {
            Ok(()) => {
                if clears {
                    self.world.player_mut(p).failed_ticks = 0;
                }
            }
            Err(e) if e.is_runtime() => {
                // A refusal of the port and a packet the parser threw on are named by their message alone.
                let why = if e.kind == Kind::Unsupported
                    || e.exception == crate::protocol::malformed_packet::MALFORMED_PACKET
                {
                    e.message.clone().unwrap_or_else(|| "null".to_string())
                } else {
                    e.to_string()
                };
                if e.kind == Kind::Unsupported {
                    let who = crate::not_built::who(&self.world, Some(crate::model::MobRef::Player(p)));
                    self.world.contain(e, &who, &format!("its {stage}"))?;
                }
                let player = self.world.player_mut(p);
                player.failed_ticks += 1;
                let failed = player.failed_ticks;
                let line = format!(
                    "Exception during {stage} for player {} ({failed} tick(s) in a row), skipping them for this \
                     tick: {why}",
                    player.username
                );
                self.world.engine_exception(&line);
                if failed >= 3 {
                    let player = self.world.player_mut(p);
                    player.unregister_with(
                        crate::model::player::player::Force::WaitUntilCombatEnds,
                        Some(crate::persist::login_history::End::Error),
                        Some("three failed ticks".to_string()),
                    );
                    if !player.connection_closed {
                        player.connection_closed = true;
                        // Every session of the character (D-attach).
                        for o in sessions::sessions(&self.world, &self.pre_login, p) {
                            if let Some(s) = self.pre_login.session_mut(o) {
                                s.connection.close();
                            }
                        }
                    }
                }
            }
            Err(e) => return Err(e),
        }
        Ok(())
    }

    /// With `pidless_catching` (GameServer.java:1139-1148, GameStateUpdater.java:1400-1412): once every player has
    /// moved, a PvP attack's walk-to tried again, so the later player in PID order can still catch the earlier
    /// one.
    fn pidless_catching(&mut self) -> Result<(), Fault> {
        if self.world.pidless_catching {
            for p in self.world.roster.by_index().to_vec() {
                let pvp = self.world.player(p).walk_to_action.as_ref().is_some_and(|a| a.is_pvp_attack());
                if pvp && crate::action::walk_to_action::should_execute(&mut self.world, p)? {
                    let ran = crate::action::walk_to_action::execute(&mut self.world, p);
                    self.guard(p, "pidless catching", ran, false)?;
                }
            }
        }
        Ok(())
    }

    /// Phase 5b, Jagex's shop cycle after every player's actions, a deliberate deviation (design §2, U243). A runtime
    /// exception in it is logged and the tick goes on.
    fn shop_cycle(&mut self) -> Result<(), Fault> {
        match self.world.shop_cycle() {
            Err(e) if e.is_runtime() => {
                self.world.log(&format!("Exception in the shop cycle: {e}"));
                Ok(())
            }
            r => r,
        }
    }

    /// `World.processGlobalMessageQueue`: the global chat lines queued, to every player in world-list order.
    fn global_messages(&mut self) -> Result<(), Fault> {
        if self.world.social.global_chat.is_empty() {
            return Ok(());
        }
        let players = self.world.roster.by_index().to_vec();
        if let Err(e) = crate::player::global_chat::process(&mut self.world, &players) {
            self.world.contain(e, "the world", "the global messages")?;
        }
        Ok(())
    }

    /// Phase 7, the logouts, each player's guarded as upstream's are (Server.java:731-733).
    fn logouts(&mut self) -> Result<(), Fault> {
        self.departures()?;
        for p in self.world.roster.by_index().to_vec() {
            match self.process_logout(p) {
                Ok(()) => {}
                Err(e) if e.is_runtime() => {
                    let why = e.to_string();
                    if e.kind == Kind::Unsupported {
                        let who = crate::not_built::who(&self.world, Some(crate::model::MobRef::Player(p)));
                        self.world.contain(e, &who, "its logout processing")?;
                    }
                    let player = self.world.player_mut(p);
                    player.failed_ticks += 1;
                    let line = format!(
                        "Exception during logout processing for player {} ({} tick(s) in a row), skipping them for \
                         this tick: {why}",
                        player.username, player.failed_ticks
                    );
                    self.world.engine_exception(&line);
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// `Player.processLogout`, then `World.unregisterPlayer` for a player that logs out this tick.
    fn process_logout(&mut self, p: PlayerId) -> Result<(), Fault> {
        let left = depart(&mut self.world, p);
        self.departures()?;
        left
    }

    /// The server's half of each logout the world made ([`depart`]), in the order they were made: the connections
    /// sent what the logout took and closed (GameServer.java:1902-1922). Nothing between a logout and this reads what
    /// it does: the packet filter's counts, the connections and their closes are the tick boundary's and the update
    /// phase's.
    fn departures(&mut self) -> Result<(), Fault> {
        for d in std::mem::take(&mut self.world.departures) {
            let p = d.player;
            let player = self.world.player(p);
            let hash = player.username_hash;
            let ip = player.login_ip.clone();
            // World.unregisterPlayer: the IP's count of players down, and the connection's packet times dropped
            // (World.java:893, :907).
            if let Some(ip) = &ip {
                self.pre_login.filter().remove_logged_in_player(ip, hash);
            }
            if let Some(&ordinal) = self.pre_login.session_of.get(&p) {
                self.pre_login.filter().remove_player_connection(ordinal);
                if let Some(s) = self.pre_login.session_mut(ordinal) {
                    s.connection.write(d.bytes);
                    s.connection.close_after_writes();
                }
                // The "Free channel memory" event, a DelayedEvent of 2500 ms (World.java:895-916, DelayedEvent.java:16),
                // closes the channel then (Player.java:811-816), dropping what a client further behind has still to
                // take.
                let ticks = (2500.0 / f64::from(self.config.game.game_tick)).ceil() as i64;
                let freed = self.world.tick() + ticks;
                self.logout_closes.push_back((freed, ordinal));
                // Every other session of the character is sent its confirm and closed as the first,
                // a deliberate deviation (design §2, D-attach).
                for (session, bytes) in d.attached {
                    self.pre_login.filter().remove_player_connection(session);
                    if let Some(s) = self.pre_login.session_mut(session) {
                        s.connection.write(bytes);
                        s.connection.close_after_writes();
                    }
                    self.logout_closes.push_back((freed, session));
                }
            }
            if d.unsaved {
                self.logins_continue(|logins, cx| {
                    crate::login::saves::departure(cx, p)?;
                    logins.left_unsaved(cx.world, p);
                    Ok(())
                })?;
            }
        }
        Ok(())
    }

    /// With `npc_sleep`: the sleepers near a player wake before the views are written.
    fn wake_near(&mut self) -> Result<(), Fault> {
        let (xs, ys) = self.player_positions();
        npc_ai::wake_near(&mut self.world, &xs, &ys)
    }

    /// Phase 8, the update packets, in world-list order (reference Server.java:986-993): each player's view, its
    /// time-outs, then its bytes handed to its connection.
    fn updates(&mut self) -> Result<(), Fault> {
        let view = self.view.clone();
        view.borrow_mut().start_updates(&mut self.world);
        for p in self.world.roster.by_index_now() {
            // A closed channel takes no more packets (Player.java:2547-2549).
            if self.world.player(p).logout_queued {
                continue;
            }
            // The time-outs run for every player, a deliberate deviation (design §2, U122).
            let logins = &mut self.logins;
            let sent = view.borrow_mut().send_update_packets(&mut self.world, p);
            let updated = sent.and_then(|()| {
                player_events::update_timeouts(&mut self.world, p, &mut |world, p| {
                    // `GameServer.periodicSave`: one save of a player at a time.
                    if !world.player(p).saving {
                        world.player_mut(p).saving = true;
                        logins.queue_periodic_save(world, p);
                    }
                    Ok(())
                })
            });
            if let Err(e) = updated {
                if !e.is_runtime() {
                    return Err(e);
                }
                if e.kind == Kind::Unsupported {
                    let who = crate::not_built::who(&self.world, Some(crate::model::MobRef::Player(p)));
                    self.world.contain(e.clone(), &who, "the view update")?;
                }
                // One player's failure is its own: logged, the player forced out, the packet being built lost, the
                // rest of the tick run (GameStateUpdater.java:88-91).
                self.world.engine_exception(&format!("Exception during GameStateUpdater sendUpdatePackets: {e}"));
                let player = self.world.player_mut(p);
                player.out.drop_frame();
                for a in &mut player.attached {
                    a.out.drop_frame();
                }
                player.unregister_with(
                    crate::model::player::player::Force::Forced,
                    Some(crate::persist::login_history::End::Error),
                    Some("the view update failed".to_string()),
                );
            }
            self.flush(p)?;
        }
        Ok(())
    }

    /// The tick's bytes for `p` handed to its connection; in lockstep a bundle that carries a view update ends with
    /// the tick's end.
    fn flush(&mut self, p: PlayerId) -> Result<(), Fault> {
        self.oversized(p)?;
        let first = self.pre_login.session_of.get(&p).copied();
        let player = self.world.player_mut(p);
        if let Some((bytes, sent)) = Self::flushed(&mut player.out, self.settings.lockstep)?
            && let Some(s) = first.and_then(|o| self.pre_login.session_mut(o))
        {
            let length = bytes.len();
            self.flushed += length as i64;
            s.connection.write_lent(bytes, length, sent);
        }
        // Each session attached beside the first, its own outbox to its own connection (D-attach).
        for i in 0..self.world.player(p).attached.len() {
            let a = &mut self.world.player_mut(p).attached[i];
            let session = a.session;
            if let Some((bytes, sent)) = Self::flushed(&mut a.out, self.settings.lockstep)?
                && let Some(s) = self.pre_login.session_mut(session)
            {
                let length = bytes.len();
                self.flushed += length as i64;
                s.connection.write_lent(bytes, length, sent);
            }
        }
        Ok(())
    }

    /// A frame past `p`'s client buffer, in its outbox, an attached one's or its view outbox, dropped unsent: a
    /// programming bug, as every writer keeps within it, a deliberate deviation (design §2, U258).
    fn oversized(&mut self, p: PlayerId) -> Result<(), Fault> {
        let player = self.world.player_mut(p);
        let mut why = player.out.take_oversized();
        for a in &mut player.attached {
            why = why.or(a.out.take_oversized());
        }
        if let Some(o) = &mut player.view_out {
            why = why.or(o.take_oversized());
        }
        if let Some(why) = why {
            let why = format!("{why}, for {}", self.world.player(p).username);
            self.fail_fast(why, None, &[p])?;
        }
        Ok(())
    }

    /// One outbox's bytes for the tick, none where it is empty: its buffer lent, and where it goes back once written
    /// (`Outbox.lend`, GameServer.java:2068-2078).
    #[allow(clippy::type_complexity)]
    fn flushed(
        out: &mut crate::protocol::outbox::Outbox,
        lockstep: bool,
    ) -> Result<Option<(Vec<u8>, Box<dyn FnOnce(Vec<u8>) + Send>)>, Fault> {
        if out.is_empty() {
            return Ok(None);
        }
        if out.sent_view_update() && lockstep {
            out.send(&crate::protocol::outbound::Outbound::TickEnd(crate::protocol::outbound::TickEnd {}))?;
        }
        let back = out.give_back();
        Ok(Some((out.lend(), Box::new(back))))
    }

    /// With a hosted engine's link served, the world feed's samples are written for it too
    /// ([`crate::feed::EngineWire`]): by a recorder of the world's own, made at the first link; a link waiting for a
    /// snapshot makes the next sample a full one. The recorder only reads the world.
    /// A deliberate deviation (design §2, D-hosted-engine).
    fn engine_feed(&mut self) {
        let Some(engine) = self.engine.clone() else { return };
        if !engine.served() {
            return;
        }
        match self.world.feed.take() {
            None => {
                let recorder = crate::feed::FeedRecorder::for_engine(&mut self.world, crate::feed::EngineWire::new());
                self.world.feed = Some(Box::new(recorder));
            }
            Some(mut feed) => {
                if feed.engine_wire().is_none() {
                    feed.engine(crate::feed::EngineWire::new());
                }
                self.world.feed = Some(feed);
            }
        }
        let feed = self.world.feed.as_mut().expect("made above");
        if let Some(wire) = feed.engine_wire_mut() {
            wire.chat(engine.wants_chat());
        }
        if engine.wants_snapshot() {
            feed.want_full();
        }
    }

    /// Phase 9's world feed: what changed copied before the update flags reset, the players in the order they joined.
    fn feed_sample(&mut self) {
        let Some(mut feed) = self.world.feed.take() else { return };
        let tick = self.world.tick();
        let sampled = feed.begin(&mut self.world, tick);
        for &p in self.world.roster.players() {
            if sampled {
                feed.player(&self.world, p);
            } else {
                feed.skipped(&self.world, p);
            }
        }
        if sampled {
            for i in 0..self.world.npc_count {
                feed.npc(&self.world, i, self.world.npcs[i]);
            }
            feed.end(&mut self.world);
        }
        self.world.feed = Some(feed);
    }

    /// The hosted engine's tick end: each link sent the world's frame, its WORLD section the feed's.
    fn engine_tick_end(&mut self) -> Result<(), Fault> {
        let Some(engine) = self.engine.clone() else { return Ok(()) };
        let mut feed = self.world.feed.take();
        let tick = self.world.tick() as i32;
        let failed = {
            let mut hooks = EngineHooks {
                world: &mut self.world,
                pre: &mut self.pre_login,
                logins: &self.logins,
                hideable: &mut self.hideable,
                world_number: self.config.game.world_number,
                failed: None,
            };
            engine.tick_end(tick, feed.as_mut().and_then(|f| f.engine_wire_mut()), &mut hooks);
            hooks.failed
        };
        self.world.feed = feed;
        failed.map_or(Ok(()), Err)
    }

    /// `ownTaps.tick()`: the world list by index, and each seed's panels as `ClientState` reads them
    /// (GameServer.java:716-717).
    #[cfg(feature = "host")]
    pub fn own_taps_tick(&mut self) -> Result<(), Fault> {
        let Some(mut taps) = self.own_taps.take() else { return Ok(()) };
        let roster = self.world.roster.by_index_now();
        let ticked = {
            let mut entry = Entry {
                view: &self.view,
                logins: &mut self.logins,
                pre: &mut self.pre_login,
                countdown: &self.countdown,
                stamp: &*self.stamp,
            };
            taps.tick(&mut self.world, &roster, &mut |world, p| {
                crate::player::client_state::apply(world, p, &mut entry)
            })
        };
        self.own_taps = Some(taps);
        ticked
    }

    /// What `p`'s client holds for its panels and screens, as the packets that told it (`ClientState.apply`).
    pub fn client_state(&mut self, p: PlayerId) -> Result<Vec<Outbound>, Fault> {
        let mut entry = Entry {
            view: &self.view,
            logins: &mut self.logins,
            pre: &mut self.pre_login,
            countdown: &self.countdown,
            stamp: &*self.stamp,
        };
        crate::player::client_state::apply(&self.world, p, &mut entry)
    }

    /// The flags an update tells of once, cleared after the updates (GameStateUpdater.java:1272-1291).
    fn cleanup_flags(&mut self) {
        for p in self.world.roster.by_index_now() {
            let p = self.world.player_mut(p);
            p.mob.has_moved = false;
            p.mob.sprite_changed = false;
            p.appearance_changed = false;
            p.mob.teleporting = false;
            p.mob.chat = None;
            p.mob.plugin_chat = false;
            p.mob.projectile = None;
            p.mob.damage_update = crate::model::mob::NO_DAMAGE;
            p.action_bubble = -1;
            p.hp_update = -1;
        }
        for i in 0..self.world.npc_count {
            if let Some(id) = self.world.npcs[i] {
                let m = &mut self.world.npc_mut(id).mob;
                m.has_moved = false;
                m.sprite_changed = false;
                m.teleporting = false;
                m.damage_update = crate::model::mob::NO_DAMAGE;
                m.chat = None;
                m.plugin_chat = false;
                m.projectile = None;
            }
        }
    }

    /// An NPC whose fight's event has stopped under it: its death if its hits are gone, then the fight's reset.
    fn combat_vacuum(&mut self) -> Result<(), Fault> {
        for i in 0..self.world.npc_count {
            let Some(id): Option<NpcId> = self.world.npcs[i] else { continue };
            crate::combat::vacuum(&mut self.world, id)?;
        }
        Ok(())
    }

    /// The inbound log at a tick's end: a new segment's players named in it, and its writer handed what has waited
    /// (GameServer.java:3880-3892).
    fn inbound_tick_end(&mut self) {
        let Some(log) = &self.world.inbound else { return };
        if log.writer().is_some_and(|w| w.roster_wanted()) {
            for p in self.world.roster.by_index().to_vec() {
                self.world.inbound_player(p);
            }
        }
        let wall = self.world.wall_time();
        if let Some(log) = &self.world.inbound {
            log.tick_end(wall);
        }
    }

    /// A crash report's `state.txt` (GameServer.java:3761-3787): the world, its fence, and `involved` (every player
    /// for none: then no player's own lines) with their regions.
    pub fn crash_state(&self, involved: Option<&[PlayerId]>) -> String {
        use crate::login::fence::Hold;
        let mut b = format!(
            "world {} at tick {}: {} in the world\n",
            self.config.game.server_name,
            self.world.tick(),
            self.world.roster.players().len()
        );
        let holds: Vec<String> = [Hold::Loaded, Hold::InWorld, Hold::Departing]
            .iter()
            .filter_map(|h| {
                let n = self.logins.fence.entries().filter(|e| e.hold == *h).count();
                (n > 0).then(|| format!("{}={n}", h.name()))
            })
            .collect();
        b.push_str(&format!("fenced: {{{}}}\n", holds.join(", ")));
        let Some(involved) = involved else { return b };
        let mut regions = std::collections::BTreeSet::new();
        for &p in involved {
            b.push('\n');
            b.push_str(&self.player_state(p));
            let region = self.world.player(p).region;
            if region >= 0 {
                regions.insert(region);
            }
        }
        for r in regions {
            b.push_str(&format!("\nregion {r}:"));
            let mut at = self.world.regions.first_player(r);
            while let Some(q) = at {
                let q = self.world.player(q);
                b.push_str(&format!(" {}@{},{}", q.username, q.mob.x, q.mob.y));
                at = q.region_next;
            }
            b.push('\n');
        }
        b
    }

    /// One player's lines of `state.txt` (GameServer.java:3789-3820).
    fn player_state(&self, id: PlayerId) -> String {
        use crate::model::player::player_cache::CacheValue;
        let p = self.world.player(id);
        let e = self.logins.fence.of(id);
        let name =
            |q: Option<PlayerId>| q.map_or_else(|| "none".to_string(), |q| self.world.player(q).username.clone());
        let mut b = format!("player {} (character {})\n", p.username, p.database_id());
        b.push_str(&format!(
            "  membership {}, fence {}{}{}\n",
            p.membership.state().name(),
            e.map_or("none", |e| e.hold.name()),
            if e.is_some_and(|e| e.asked) { ", final save with the store" } else { "" },
            if e.is_some_and(|e| e.row.is_some()) { ", final row taken" } else { "" }
        ));
        b.push_str(&format!(
            "  index {}, at {},{}, region {}, loggedIn {}, removed {}, departing {}, logoutQueued {}, sessionLost {}, \
             saving {}\n",
            p.index,
            p.mob.x,
            p.mob.y,
            p.region,
            p.logged_in,
            p.mob.removed,
            p.departing,
            p.logout_queued,
            p.session_lost,
            p.saving
        ));
        b.push_str(&format!("  inventory {}\n", items(p.inventory.iter().map(Some))));
        b.push_str(&format!("  equipment {}\n", items(p.equipment.iter().map(Option::as_ref))));
        b.push_str(&format!("  bank {}\n", items(p.bank.iter().map(Some))));
        b.push_str(&format!(
            "  trade with {}{}, duel with {}{}\n",
            name(p.trade.recipient),
            if p.trade.active { " (open)" } else { "" },
            name(p.duel.recipient),
            if p.duel.active { " (open)" } else { "" }
        ));
        b.push_str("  saves go with ");
        for q in self.logins.goes_with(&self.world, id) {
            if q != id {
                b.push_str(&self.world.player(q).username);
                b.push(' ');
            }
        }
        b.push_str("\n  events");
        for ev in self.world.events.player_events(id) {
            if let Some(ev) = self.world.events.get(ev) {
                b.push_str(&format!(" {}{};", ev.name(), if ev.running() { "" } else { " (stopped)" }));
            }
        }
        let cache: Vec<String> = p
            .cache
            .iter()
            .map(|(k, v)| {
                let v = match v {
                    CacheValue::Int(i) => i.to_string(),
                    CacheValue::Long(l) => l.to_string(),
                    CacheValue::Bool(x) => x.to_string(),
                    CacheValue::Str(s) | CacheValue::Other(s) => s.clone(),
                    CacheValue::Null => "null".to_string(),
                };
                format!("{k}={v}")
            })
            .collect();
        b.push_str(&format!("\n  cache {{{}}}\n", cache.join(", ")));
        b
    }

    /// A crash report's `inbound.txt` (GameServer.java:3835-3868): the ring's packets of `involved`, or the last
    /// [`EVERYONES_PACKETS`] of everyone's for none, each as its sender's family parses it.
    pub fn crash_inbound(&self, involved: Option<&[PlayerId]>) -> String {
        use crate::ops::inbound_records::{self, Rec};
        let Some(log) = &self.world.inbound else { return "no packets kept\n".to_string() };
        let mut by: std::collections::HashMap<i64, PlayerId> = std::collections::HashMap::new();
        for &p in involved.unwrap_or(self.world.roster.players()) {
            by.insert(self.world.player(p).database_id(), p);
        }
        let mut families: std::collections::HashMap<i64, i32> = std::collections::HashMap::new();
        let mut names: std::collections::HashMap<i64, String> = std::collections::HashMap::new();
        let mut kept: VecDeque<Rec> = VecDeque::new();
        let ring = log.ring_bytes();
        let read = inbound_records::read(&mut &ring[..], &mut |r| match r {
            Rec::Player { database_id, family, name, .. } => {
                families.insert(database_id, family);
                names.insert(database_id, name);
            }
            Rec::Packet { database_id, .. } if involved.is_none() || by.contains_key(&database_id) => {
                kept.push_back(r);
                // Every player's packets are the last ones only, so the report stays small and quick to write.
                if involved.is_none() && kept.len() > EVERYONES_PACKETS {
                    kept.pop_front();
                }
            }
            _ => {}
        });
        if let Err(e) = read {
            return format!("the ring could not be read: {e}\n");
        }
        let mut b = format!("{} packets from the ring of {} MB", kept.len(), log.capacity() / (1024 * 1024));
        if involved.is_none() {
            b.push_str(&format!(", every player's, the last {EVERYONES_PACKETS} at most"));
        } else {
            b.push_str(", of the players involved");
        }
        match log.writer() {
            None => b.push_str("; no log on disk"),
            Some(w) => b.push_str(&format!(
                "; on disk, {} and the segments before it in {}",
                w.segment().unwrap_or_else(|| "null".to_string()),
                w.dir()
            )),
        }
        b.push('\n');
        let config = self.inbound_config();
        for k in kept {
            let Rec::Packet { tick, database_id, opcode, flags, length, payload, .. } = k else { continue };
            let (family, name) = match by.get(&database_id) {
                Some(&p) => {
                    let p = self.world.player(p);
                    (p.profile.family.ordinal() as i32, p.username.clone())
                }
                None => (
                    families.get(&database_id).copied().unwrap_or(-1),
                    names.get(&database_id).cloned().unwrap_or_else(|| format!("#{database_id}")),
                ),
            };
            b.push_str(&format!(
                "{tick} {name} {}\n",
                inbound_records::show(opcode, flags, length, &payload, family, config)
            ));
        }
        b
    }

    /// The world's flags a reader of its inbound log parses some opcodes by (GameServer.java:3871-3876).
    pub fn inbound_config(&self) -> i32 {
        use crate::ops::inbound_records::{BANK_NOTES, DROP_X, EQUIPMENT_TAB};
        (if self.config.bank.want_bank_notes { BANK_NOTES } else { 0 })
            | (if self.config.custom.want_drop_x { DROP_X } else { 0 })
            | (if self.config.custom.want_equipment_tab { EQUIPMENT_TAB } else { 0 })
    }

    /// `GameServer.checkMembership` (GameServer.java:2867-2895): at each tick's end, whether every structure of the
    /// world agrees on who is in it. Where they disagree the world fails fast, its report holding every player its
    /// fence holds out of the world. A departing player's containers changed since its final row are a write lost,
    /// alerted once each, which under the test capability fails the tick as well.
    fn check_membership(&mut self) -> Result<(), Fault> {
        if !self.check_membership {
            return Ok(());
        }
        let mut changed = Vec::new();
        let mut wrong = self.membership_disagreements_into(&mut changed);
        if !changed.is_empty() {
            if self.settings.test_capability {
                wrong.append(&mut changed);
            } else {
                for c in changed {
                    if self.alerted_changed.insert(c.clone()) {
                        self.world.log_line(&format!("ALERT {c}: the write is lost"));
                        self.membership_failures.push(c);
                    }
                }
            }
        }
        if wrong.is_empty() {
            return Ok(());
        }
        self.membership_failures.extend(wrong.iter().cloned());
        let named: Vec<PlayerId> = self
            .logins
            .fence
            .entries()
            .filter(|e| e.hold != crate::login::fence::Hold::InWorld)
            .map(|e| e.player)
            .collect();
        let why = format!("the world's structures disagree on who is in it: [{}]", wrong.join(", "));
        self.fail_fast(why, None, &named)
    }

    /// What every structure of the world says of who is in it, where they disagree: empty when they agree
    /// (`GameServer.membershipDisagreements`, GameServer.java:2905-2911).
    pub fn membership_disagreements(&self) -> Vec<String> {
        let mut changed = Vec::new();
        let mut wrong = self.membership_disagreements_into(&mut changed);
        wrong.append(&mut changed);
        wrong
    }

    /// [`GameServer::membership_disagreements`], a departing player's containers changed since its final row in
    /// `changed` (GameServer.java:2914-2961). The roster keeps no connection or peer of a player: the logins and the
    /// socials do, so its own tables are what it checks.
    fn membership_disagreements_into(&self, changed: &mut Vec<String>) -> Vec<String> {
        use crate::login::fence::Hold;
        let world = &self.world;
        let mut wrong = world.roster.disagreements(&world.players);
        wrong.extend(self.logins.orphaned_finals(world));
        let players = world.roster.players();
        let index = &world.social.friend_index;
        if index.count() as usize != players.len() {
            wrong.push(format!("{} in the friend index, {} in the world list", index.count(), players.len()));
        }
        for &p in players {
            if !index.holds_at(p, world.player(p).index) {
                wrong.push(format!("{} not in the friend index at its index", world.player(p).username));
            }
        }
        for e in self.logins.fence.entries() {
            let p = e.player;
            let player = world.player(p);
            let name = &player.username;
            let state = player.membership.state().name();
            let listed = world.roster.has(&world.players, p);
            match e.hold {
                Hold::Loaded => {
                    if listed || player.membership.state() != crate::model::player::membership::State::Loaded {
                        let also = if listed { ", in the world list" } else { "" };
                        wrong.push(format!("{name} fenced as loaded, {state}{also}"));
                    }
                }
                Hold::InWorld => {
                    if !listed || !player.membership.in_world() {
                        let also = if listed { "" } else { ", not in the world list" };
                        wrong.push(format!("{name} fenced in the world, {state}{also}"));
                    }
                }
                Hold::Departing => {
                    if listed || player.membership.live() || !player.mob.removed || player.region >= 0 {
                        let also = if listed { ", in the world list" } else { "" };
                        let region = if player.region >= 0 { ", in a region" } else { "" };
                        wrong.push(format!("{name} departing, {state}{also}{region}"));
                    }
                    if let Some(row) = &e.row
                        && !Logins::holds_as_row(world, p, row)
                    {
                        changed.push(format!("{name} departing, its containers changed since its final row"));
                    }
                    if world.events.player_events(p).into_iter().any(|id| world.events.running(id)) {
                        wrong.push(format!("{name} departing, with an event running"));
                    }
                    if player.trade.active || player.duel.active {
                        wrong.push(format!("{name} departing, in a trade or a duel"));
                    }
                }
            }
        }
        for &p in players {
            if self.logins.fence.of(p).is_none() {
                wrong.push(format!("{} in the world, its account not fenced", world.player(p).username));
            }
        }
        wrong
    }

    fn compute_digest(&mut self) {
        if !self.settings.digest {
            return;
        }
        let rows = self.world.streams.drawn(true);
        let hashes = digest::compute(&self.world, &rows);
        self.last_digest = digest::encode(self.world.tick(), self.world.wall_time(), &hashes, &rows);
        self.last_rows = rows;
    }

    /// The daily shutdown's event, made after a tick whenever the store holds none.
    fn countdown_after_tick(&mut self) {
        let countdown = self.countdown.clone();
        countdown.after_tick(&mut self.world);
    }

    /// The logins' tick end: the per-tick login cap starts over.
    fn logins_tick_done(&mut self) {
        self.logins.tick_done();
        let taken = std::mem::take(&mut self.world.taken_back);
        self.pre_login.players_taken_back(&taken);
    }

    fn require_digest(&self) -> Result<(), String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        if !self.settings.digest {
            return Err("this world keeps no digest: digest=false".to_string());
        }
        Ok(())
    }

    /// The digest of the last finished tick, or of the world as it booted when none has run.
    pub fn digest(&self) -> Result<Vec<u8>, String> {
        self.require_digest()?;
        Ok(self.last_digest.clone())
    }

    /// The world's state as JSON, with the rows of the last digest.
    pub fn dump(&self) -> Result<String, String> {
        self.require_digest()?;
        Ok(digest::dump(&self.world, &self.last_rows))
    }

    /// The quest points `stages`, by quest id, give in this world, as a save stores them
    /// ([`crate::login::saves::quest_points`]).
    pub fn quest_points(&self, stages: &std::collections::BTreeMap<i32, i32>) -> i32 {
        crate::login::saves::quest_points(&self.world, &|q| stages.get(&q).copied())
    }

    /// The character `username` plays here as the lab's panel reads it
    /// ([`crate::player::lab_character::state`]); none for none.
    pub fn lab_character(&self, username: &str) -> Result<Option<String>, String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        match self.world.online_player(crate::protocol::names::username_to_hash(username)) {
            Some(p) => crate::player::lab_character::state(&self.world, p).map(Some).map_err(|e| e.to_string()),
            None => Ok(None),
        }
    }

    /// `GameServer.labEdit` (GameServer.java:2486-2503): the lab's edit of the character `username` plays here, a
    /// staff edit's JSON object, made as the owner's from the website is. `{"line"}`, or `{"refused"}` with why.
    pub fn lab_edit(&mut self, username: &str, edit: &str) -> Result<String, String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        let refusal = |why: &str| {
            let mut out = String::from("{\"refused\":");
            crate::player::lab_character::quote(&mut out, why);
            out.push('}');
            out
        };
        let Some(p) = self.world.online_player(crate::protocol::names::username_to_hash(username)) else {
            return Ok(refusal(&format!("no {username} in the world")));
        };
        let e = match crate::player::lab_character::edit(edit) {
            Ok(e) => e,
            Err(bad) if crate::staff::staff_edit::is_illegal_argument(&bad) => {
                return Ok(refusal(&bad.message.unwrap_or_else(|| "null".to_string())));
            }
            Err(bug) => return Err(bug.to_string()),
        };
        let player = self.world.player(p);
        let order = CharacterEdit {
            request_id: "lab".to_string(),
            attempt: 0,
            world: self.config.game.world_number,
            epoch: 0,
            character_id: player.database_id(),
            username: player.username.clone(),
            issuer_name: "Lab".to_string(),
            issuer_group: crate::staff::staff_rules::OWNER,
            own: false,
            edit: e,
        };
        Ok(match self.live_edit(p, &order).map_err(|e| e.to_string())? {
            Err(refused) => refusal(&refused),
            Ok(m) => {
                let mut out = String::from("{\"line\":");
                crate::player::lab_character::quote(&mut out, &m.line);
                out.push('}');
                out
            }
        })
    }

    /// `GameServer.labKill`: the lab's kill of the character `username` plays here, as `::kill` kills
    /// (Admins.java:1440-1442): the damage of the hits left shown, hits to 0, then the engine's death with no
    /// opponent, as poison's. `{}`, or `{"refused"}` with why.
    pub fn lab_kill(&mut self, username: &str) -> Result<String, String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        let Some(p) = self.world.online_player(crate::protocol::names::username_to_hash(username)) else {
            let mut out = String::from("{\"refused\":");
            crate::player::lab_character::quote(&mut out, &format!("no {username} in the world"));
            out.push('}');
            return Ok(out);
        };
        let hits = crate::login::skill_table::HITS;
        self.world.player_mut(p).mob.damage_update = self.world.player(p).level[hits];
        crate::player::experience::set_level(&mut self.world, p, hits, 0, true).map_err(|e| e.to_string())?;
        crate::combat::kill(&mut self.world, crate::model::MobRef::Player(p), None).map_err(|e| e.to_string())?;
        Ok("{}".to_string())
    }

    /// `GameServer.labShow` (GameServer.java:3284-3323): what the lab's calls made at this tick boundary shown to
    /// every player's client now, as the next tick's update phase would show it: each player's view update as it
    /// stands, then everything its outbox holds written to its connection. A player whose logout is queued takes
    /// nothing, as in the phase. The write ends no tick, so no lockstep 248 closes it. The hosted engine's links are
    /// sent a TICK of the tick just ended, with the world section of a sample taken now where the engine's recorder is
    /// the world's only one, so that what the calls made of the world (an NPC spawned) is in its mirror too: a
    /// deliberate deviation (design §2, D-hosted-engine).
    pub fn lab_show(&mut self) -> Result<(), String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        let view = self.view.clone();
        view.borrow_mut().start_updates(&mut self.world);
        for p in self.world.roster.by_index_now() {
            if self.world.player(p).logout_queued {
                continue;
            }
            view.borrow_mut().send_update_packets(&mut self.world, p).map_err(|e| e.to_string())?;
            let bytes = self.world.player_mut(p).out.take();
            if let Some(s) = self.pre_login.session_of.get(&p).copied().and_then(|o| self.pre_login.session_mut(o)) {
                s.connection.write(bytes);
            }
        }
        let tick = self.world.tick();
        if tick <= 0 {
            return Ok(());
        }
        let Some(engine) = self.engine.clone() else { return Ok(()) };
        let mut feed = self.world.feed.take();
        let mut sampled = false;
        if let Some(f) = feed.as_mut().filter(|f| f.engine_only)
            && f.begin(&mut self.world, tick - 1)
        {
            for &p in self.world.roster.players() {
                f.player(&self.world, p);
            }
            for i in 0..self.world.npc_count {
                f.npc(&self.world, i, self.world.npcs[i]);
            }
            f.end(&mut self.world);
            sampled = true;
        }
        let failed = {
            let mut hooks = EngineHooks {
                world: &mut self.world,
                pre: &mut self.pre_login,
                logins: &self.logins,
                hideable: &mut self.hideable,
                world_number: self.config.game.world_number,
                failed: None,
            };
            let wire = if sampled { feed.as_mut().and_then(|f| f.engine_wire_mut()) } else { None };
            engine.tick_end(tick as i32 - 1, wire, &mut hooks);
            hooks.failed
        };
        self.world.feed = feed;
        failed.map_or(Ok(()), |e| Err(e.to_string()))
    }

    /// `GameServer.labSpawnNpc` (GameServer.java:3346-3368): the lab's NPC `id` spawned at a tile, as `::spawnnpc`
    /// spawns one at its issuer's (Admins.java:2920-2930): wandering within `radius` of it, never respawning, removed
    /// after `minutes`. `{}`, or `{"refused"}` with why.
    pub fn lab_spawn_npc(&mut self, id: i32, x: i32, y: i32, radius: i32, minutes: i32) -> Result<String, String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        if self.world.image.definitions.npc(id).is_none() {
            return Ok(lab_refusal(&format!("no NPC {id}")));
        }
        if radius < 0 || minutes < 0 {
            return Ok(lab_refusal("a spawn's radius and minutes are 0 or more"));
        }
        let loc = fastrsc_world::spawn::NpcLoc {
            id,
            start_x: x,
            start_y: y,
            min_x: x.wrapping_sub(radius),
            max_x: x.wrapping_add(radius),
            min_y: y.wrapping_sub(radius),
            max_y: y.wrapping_add(radius),
        };
        let n = self.world.new_npc(loc);
        self.world.npc_mut(n).should_respawn = false;
        self.world.add_npc(n).map_err(|e| e.to_string())?;
        // A DelayedEvent's milliseconds, as ticks rounded up (DelayedEvent.java:15-17).
        let ticks = (f64::from(minutes) * 60_000.0 / f64::from(self.world.game_tick)).ceil() as i64;
        // The event keeps the NPC until it has run.
        self.world.hold_mob(Some(crate::model::MobRef::Npc(n)));
        self.world.add_event(crate::event::WorldEvent::of("Spawn NPC Command", ticks, move |w: &mut GameWorld| {
            let removed = w.remove_npc(n);
            w.release_mob(Some(crate::model::MobRef::Npc(n)));
            removed
        }));
        Ok("{}".to_string())
    }

    /// `GameServer.labKillNpc` (GameServer.java:3370-3387): the lab's kill of the NPC at `index`, as a death to a
    /// killer that is no player's (Npc.java:309-315): cured, its death listeners dropped, and removed, its respawn's
    /// countdown started where it respawns; nothing dropped and no one's kill. `{}`, or `{"refused"}` with why.
    pub fn lab_kill_npc(&mut self, index: i32) -> Result<String, String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        let alive = self.lab_npc(index).filter(|&n| {
            let npc = self.world.npc(n);
            !npc.mob.killed && !npc.mob.removed && !npc.unregistering
        });
        let Some(n) = alive else {
            return Ok(lab_refusal(&format!("no NPC {index} alive")));
        };
        crate::combat::poison::cure(&mut self.world, crate::model::MobRef::Npc(n));
        self.world.npc_mut(n).death_listeners.clear();
        self.world.remove_npc(n).map_err(|e| e.to_string())?;
        Ok("{}".to_string())
    }

    /// `GameServer.labRespawnNpc` (GameServer.java:3389-3399): the lab's respawn of the NPC at `index` now, its
    /// "Respawn NPC" event (Npc.java:840-860) run at this tick boundary instead of at its turn. `{}`, or
    /// `{"refused"}` with why.
    pub fn lab_respawn_npc(&mut self, index: i32) -> Result<String, String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        let respawned = match self.lab_npc(index) {
            Some(n) => self.world.respawn_now(n).map_err(|e| e.to_string())?,
            None => false,
        };
        Ok(if respawned { "{}".to_string() } else { lab_refusal(&format!("no NPC {index} waiting to respawn")) })
    }

    /// `GameServer.labRespawns` (GameServer.java:3401-3420): the NPCs waiting to respawn, as JSON:
    /// `[{"index","id","x","y","ticks"}]`, at their spawns' tiles.
    pub fn lab_respawns(&self) -> Result<String, String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        let mut o = String::from("[");
        for i in 0..self.world.npc_count {
            let Some(n) = self.world.npcs[i] else { continue };
            let ticks = self.world.respawn_ticks(n);
            if ticks < 0 {
                continue;
            }
            if o.len() > 1 {
                o.push(',');
            }
            let npc = self.world.npc(n);
            o.push_str(&format!(
                "{{\"index\":{},\"id\":{},\"x\":{},\"y\":{},\"ticks\":{ticks}}}",
                npc.index, npc.id, npc.loc.start_x, npc.loc.start_y
            ));
        }
        o.push(']');
        Ok(o)
    }

    /// `GameServer.labLooks` (GameServer.java:3422-3440): each player's look as the world feed shows it now
    /// ([`crate::feed::FeedRecorder::shown`]), as JSON: `[{"index","look","worn"}]`, `look` the appearance token and
    /// `worn` the worn-items token or null.
    pub fn lab_looks(&self) -> Result<String, String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        let mut o = String::from("[");
        for p in self.world.roster.by_index_now() {
            let (look, worn) = crate::feed::FeedRecorder::shown(&self.world, p).map_err(|e| e.to_string())?;
            if o.len() > 1 {
                o.push(',');
            }
            o.push_str(&format!("{{\"index\":{},\"look\":", self.world.player(p).index));
            crate::player::lab_character::quote(&mut o, &look);
            o.push_str(",\"worn\":");
            match worn {
                Some(w) => crate::player::lab_character::quote(&mut o, &w),
                None => o.push_str("null"),
            }
            o.push('}');
        }
        o.push(']');
        Ok(o)
    }

    /// The NPC at `index` of the world list, none for an index it does not hold (GameServer.java:3442-3445).
    fn lab_npc(&self, index: i32) -> Option<NpcId> {
        let n = usize::try_from(index).ok().filter(|&i| i < self.world.npc_count).and_then(|i| self.world.npcs[i])?;
        (self.world.npc(n).index == index).then_some(n)
    }

    /// The saved characters' digests (record/replay §10.6, SAVED), after saving everyone online: per stored
    /// character in username order, its name and one value per category, 0 for a category it has none of.
    pub fn saved_digests(&mut self) -> Result<Vec<(String, [u64; digest::CATEGORIES])>, String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        let online = self.world.roster.by_index().to_vec();
        self.logins.save_now(&mut self.world, &online).map_err(|e| e.to_string())?;
        // The game log rows asked for so far written too, which the writer would drain within its second, so the
        // deployment's rows a harness digests after SAVED are the same on every run.
        if let Some(logs) = self.world.social.game_logs.as_mut() {
            logs.flush();
        }
        let mut out = Vec::new();
        for mut p in self.logins.offline_players(&self.world).map_err(|e| e.to_string())? {
            for k in 0..crate::model::player::player::BANK_PRESETS {
                p.preset_inventory[k].fill(None);
                p.preset_equipment[k].fill(None);
            }
            let name = p.username.clone();
            // Held by nobody: taken back at the next tick's end.
            let id = self.world.make_player(p);
            let h = digest::saved(&self.world, id);
            out.push((name, h));
        }
        Ok(out)
    }

    /// [`GameServer::saved_digests`] as `GameServer.saved` writes it:
    /// `{"<username>":{"mask":m,"hashes":["<16 hex>",…]},…}`.
    pub fn saved(&mut self) -> Result<String, String> {
        let mut out = String::from("{");
        for (name, h) in self.saved_digests()? {
            let mask = h.iter().enumerate().filter(|(_, v)| **v != 0).fold(0u32, |m, (c, _)| m | 1 << c);
            let hashes: Vec<String> = h.iter().filter(|v| **v != 0).map(|v| format!("\"{v:016x}\"")).collect();
            if out.len() > 1 {
                out.push(',');
            }
            out.push_str(&format!("\"{name}\":{{\"mask\":{mask},\"hashes\":[{}]}}", hashes.join(",")));
        }
        out.push('}');
        Ok(out)
    }

    /// [`GameServer::saved_digests`] as a host answers `SAVED` (record/replay §10.8): a uvarint count, then per
    /// character its name, its category mask and one u64 per category in the mask.
    pub fn saved_bytes(&mut self) -> Result<Vec<u8>, String> {
        let all = self.saved_digests()?;
        let mut out = Vec::new();
        digest::uvarint(&mut out, all.len() as u64);
        for (name, h) in all {
            digest::uvarint(&mut out, name.len() as u64);
            out.extend_from_slice(name.as_bytes());
            let mask = h.iter().enumerate().filter(|(_, v)| **v != 0).fold(0u64, |m, (c, _)| m | 1 << c);
            digest::uvarint(&mut out, mask);
            for v in h.iter().filter(|v| **v != 0) {
                out.extend_from_slice(&v.to_be_bytes());
            }
        }
        Ok(out)
    }

    /// Seeds the streams anew, and the PID order from them.
    pub fn seed(&mut self, seed: i64) -> Result<(), String> {
        if !self.settings.test_capability {
            return Err("needs test_capability".to_string());
        }
        self.world.streams.seed(seed);
        self.world.pid.init(&mut self.world.streams);
        Ok(())
    }
}

/// `GameServer.heldOnline` (GameServer.java:2296-2304): the players online whose address a lifted IP mute of `hold`,
/// its key, held: an IPv6 one's whole /56, each player counted by its /64,
/// a deliberate deviation (design §2, D-ipv6-sanction-prefix).
pub fn held_online(world: &GameWorld, hold: &str, players: &[PlayerId]) -> Vec<PlayerId> {
    players
        .iter()
        .copied()
        .filter(|&p| {
            world
                .player(p)
                .login_ip
                .as_deref()
                .is_some_and(|ip| fastrsc_addresses::client_addresses::same_hold(hold, ip))
        })
        .collect()
}

/// `GameServer.renamedAtLogout` (GameServer.java:2564-2574): `UsernameChange.doChangeUsername`
/// (UsernameChange.java:34-82) for a rename parked here: nothing until the player's save is its logout's; then the
/// store, the change made at this world's time, and once it is made the socials of this world's players and its
/// indexes. A player that hopped meanwhile has it parked where it plays now.
fn renamed_at_logout(
    world: &mut GameWorld,
    store: &Arc<dyn CharacterStore>,
    handoff: &Handoff<GameServer>,
    p: PlayerId,
    r: &Rename,
    issuer: &str,
) -> Result<(), Fault> {
    if !world.player(p).unregistering {
        world.log(&format!("{} name change attempted to process while still online, aborted.", r.old_name));
        return Ok(());
    }
    world.log(&format!("Processing name change for {} to {}", r.old_name, r.new_name));
    let now = Rename { time_sec: world.wall_time() / 1000, ..r.clone() };
    let work = store.rename(now.clone(), Renaming::at_logout(store.epoch_of(world.player(p).username_hash)), None);
    let (old_name, issuer) = (now.old_name.clone(), issuer.to_string());
    rename_answered(world, world_itself, server_world, handoff, old_name, work, move |world, o| {
        renamed_here(world, &now, o, &issuer)
    })
}

/// `GameServer.renamedHere` (GameServer.java:2583-2600): what this world does once a rename parked with it is made:
/// `UsernameChange.doChangeUsername`'s socials of its players and its staff index (UsernameChange.java:46-73), which
/// no notification does on the world that made it, and its line to the staff member who asked (:79-81), on whichever
/// world holds them now, upstream's world telling its own command user:
/// a deliberate deviation (design §2, D-account-target-elsewhere). A rename not made is logged; one parked again is the
/// new holder's to make.
fn renamed_here(world: &mut GameWorld, r: &Rename, o: Renamed, issuer: &str) -> Result<(), Fault> {
    match o {
        Renamed::Made => {
            name_changed(world, &r.old_name, &r.new_name, &r.former_name, r.change_type == 3)?;
            if let Some(id) = world.staff_index.lower_equals(&r.old_name).map(|e| e.id) {
                world.staff_index.renamed(id, &r.new_name);
            }
            if !issuer.is_empty() {
                let lines = vec![format!("@red@{}@whi@ was successfully renamed to @cya@{}", r.old_name, r.new_name)];
                let told = crate::social::staff_order::Told { username: issuer.to_string(), lines };
                world.social.backbone.staff_everywhere(crate::social::staff_order::StaffOrder::Told(told))?;
            }
        }
        Renamed::Parked => {}
        _ => world.log(&format!("{} was not renamed to {}: {}", r.old_name, r.new_name, o.name())),
    }
    Ok(())
}

/// `GameWorld.nameChanged` as the server sets it (GameServer.java:403-407): a rename's part beyond the store, the
/// socials of the players online here, and the account index.
pub fn name_changed(
    world: &mut GameWorld,
    former_name: &str,
    new_name: &str,
    kept_former_name: &str,
    released: bool,
) -> Result<(), Fault> {
    crate::player::friends::renamed(world, former_name, new_name, released)?;
    let was = world.social.backbone.account(former_name);
    let now = crate::social::backbone::Account {
        username: new_name.to_string(),
        former_name: kept_former_name.to_string(),
        group_id: was.map_or(10, |a| a.group_id),
    };
    world.social.backbone.renamed(former_name, now);
    Ok(())
}

/// `SqlLane.rename` (SqlLane.java:236-268) past the store's call: `then` on the game thread with what became of the
/// rename, waited for here where the game thread waits for its work (lockstep, test mode), else once the answer has
/// come through the world's inbox. A failure other than a refusal as not built is logged, and `then` does not run: a
/// player's logout goes on whatever became of its rename. `then` runs on `W`, which `world_of` and `lift` reach
/// from the world and the server.
fn rename_answered<W: 'static>(
    w: &mut W,
    world_of: fn(&mut W) -> &mut GameWorld,
    lift: fn(&mut GameServer) -> &mut W,
    handoff: &Handoff<GameServer>,
    old_name: String,
    work: crate::persist::Completion<Renamed>,
    then: impl FnOnce(&mut W, Renamed) -> Result<(), Fault> + Send + 'static,
) -> Result<(), Fault> {
    match handoff {
        Handoff::Waiting { .. } => match work.join() {
            Ok(o) => then(w, o),
            Err(e @ crate::persist::StoreError::Unreachable(_)) => Err(e.into()),
            Err(e) => {
                world_of(w).log_line(&format!("could not rename {old_name}: {e}"));
                Ok(())
            }
        },
        Handoff::Queued { inbox, .. } => {
            let inbox = inbox.clone();
            work.when_complete(move |done| {
                inbox(Box::new(move |server: &mut GameServer| match done {
                    Ok(o) => {
                        if let Err(e) = then(lift(server), o) {
                            server.world.log_line(&format!("a rename's continuation failed: {e}"));
                        }
                    }
                    Err(e) => server.world.log_line(&format!("could not rename {old_name}: {e}")),
                }))
            });
            Ok(())
        }
    }
}

/// `SqlLane.write` (SqlLane.java:167-177) of a filter's change: the store's write joined here where the game thread
/// waits for its work (lockstep, test mode), else its answer taken through the world's inbox; a failure logged.
fn sql_write(
    handoff: Handoff<GameServer>,
    log: Rc<dyn crate::model::game_world::Log>,
) -> crate::net::packet_filter::Write {
    Box::new(move |f, what| {
        let what = what.to_string();
        match &handoff {
            Handoff::Waiting { .. } => {
                if let Err(e) = f.join() {
                    log.line(&format!("could not write {what}: {e}"));
                }
            }
            Handoff::Queued { inbox, .. } => {
                let inbox = inbox.clone();
                f.when_complete(move |done| {
                    inbox(Box::new(move |server: &mut GameServer| {
                        if let Err(e) = done {
                            server.world.log_line(&format!("could not write {what}: {e}"));
                        }
                    }))
                });
            }
        }
    })
}

/// `SqlLane.writeAnswered` (SqlLane.java:274-286) of a chat filter list's sync, its answer as GameServer.java:494-499
/// takes it: a failure logged and the sync's change put back from this world's copy of the store's list.
fn sql_write_answered(
    handoff: Handoff<GameServer>,
    log: Rc<dyn crate::model::game_world::Log>,
) -> crate::player::word_filter::WriteAnswered {
    Box::new(move |f, unsynced| match &handoff {
        Handoff::Waiting { .. } => match f.join() {
            Ok(()) => false,
            Err(e) => {
                log.line(&format!("could not write a chat filter list's change: {e}"));
                true
            }
        },
        Handoff::Queued { inbox, .. } => {
            let inbox = inbox.clone();
            f.when_complete(move |done| {
                inbox(Box::new(move |server: &mut GameServer| {
                    if let Err(e) = done {
                        server.world.log_line(&format!("could not write a chat filter list's change: {e}"));
                        unsynced(server);
                    }
                }))
            });
            false
        }
    })
}

fn world_itself(world: &mut GameWorld) -> &mut GameWorld {
    world
}

fn server_world(server: &mut GameServer) -> &mut GameWorld {
    &mut server.world
}

/// Whether something of `p`'s may be mid-way into another player's hands: a trade or a duel open, a joint save of a
/// hand-over not yet committed (D-handovers-saved-together), an auction in flight, or an item that left it for the
/// ground since its last save the store wrote, which another player may take and be saved with once `p` is gone.
fn hands_over(world: &GameWorld, p: PlayerId) -> bool {
    let player = world.player(p);
    player.trade.active
        || player.duel.active
        || player.joint.is_some()
        || player.auction.is_some()
        || player.left_pass > player.committed_pass
}

fn server_itself(server: &mut GameServer) -> &mut GameServer {
    server
}

/// What a death reaches of the packets' seams, where the tick's entry (the view, the logins) is out of reach: a
/// save asked for is queued at once in the world's save requests, and the log's rows are the world's own.
struct AtDeath;

/// The world's half of `GameServer.processLogout` (GameServer.java:1896-1930): `Player.processLogout`, and for a
/// player that logs out now, its logout time and what its connections are to be sent, taken at once, handed to the
/// server as a [`Departure`], and its logout save queued at once (:1926-1927), so that a save asked of it later,
/// within the same event loop of a hook's logout, finds it saving and comes after it. A player whose session
/// another world holds leaves unsaved, its account free here.
pub fn depart(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if !crate::player::logout::process_logout(world, p)? {
        return Ok(());
    }
    let wall = world.wall_time();
    let player = world.player_mut(p);
    player.logout_ms = wall;
    let bytes = player.out.take();
    let attached = player.attached.iter_mut().map(|a| (a.session, a.out.take())).collect();
    let lost = player.session_lost;
    world.departures.push(Departure { player: p, bytes, attached, unsaved: lost });
    if lost {
        // Another world holds the session: the player leaves unsaved, its account free here, as the server hands the
        // departure on (GameServer.java:1923-1926).
        crate::login::saves::history_closed(world, p, None);
    } else {
        world.player_mut(p).saving = true;
        crate::login::saves::queue_save(world, p, true);
    }
    Ok(())
}

/// `World.unregisterPlayer` as the server sets it (GameServer.java:322-331): a player still in the world's list and
/// neither removed nor logging out is logged out at once ([`unregister_taken`], then [`depart`]).
pub fn unregister_at_once(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if unregister_taken(world, p) { depart(world, p) } else { Ok(()) }
}

/// The test of [`unregister_at_once`] and its request taken (GameServer.java:323-329): whether `p` is in the world's
/// list, at its index, and neither removed nor logging out; if so, its request is taken, its end the kick's or the
/// ban's that asked for it, else a kick, and it is unregistering.
pub fn unregister_taken(world: &mut GameWorld, p: PlayerId) -> bool {
    if !world.roster.has(&world.players, p) {
        return false;
    }
    let player = world.player_mut(p);
    if player.mob.removed || player.logout_queued {
        return false;
    }
    player.request_taken();
    if player.logout_end().is_none() {
        player.set_logout_end(Some(End::Kicked));
    }
    player.unregistering = true;
    true
}

/// `GameServer.autosave`: a save of `p` at the logins' next pass, or once more after the one being written.
fn autosave(world: &mut GameWorld, p: PlayerId) {
    let player = world.player_mut(p);
    player.durable_save = true;
    if player.saving {
        player.save_again = true;
        return;
    }
    player.saving = true;
    crate::login::saves::queue_save(world, p, false);
}

/// What the auction house reaches of the logins during a stop's last pass.
pub trait StopRows {
    fn of<'a>(&'a self, logins: &'a Logins) -> Box<dyn crate::market::Rows + 'a>;
}

struct ServerRows;

impl StopRows for ServerRows {
    fn of<'a>(&'a self, logins: &'a Logins) -> Box<dyn crate::market::Rows + 'a> {
        Box::new(OperationRows(logins))
    }
}

/// How long a stop waits for the auction house's operations in flight (GameServer.java:56).
const STOP_AUCTION_WAIT_MS: i64 = 10_000;

/// The game thread's part of a stop (`GameServer.stop`, GameServer.java:3266-3303), in its order: `Server.stop`'s
/// `unloadPlayers` first (Server.java:590, World.java:432-437), everyone still in the world logged out, its confirm
/// handed to `sent` to write and close its connection behind; then the clans, the auction house's last pass and its
/// wait for what is in flight, then the final save of everyone still online, as the shutdown's forced unregisters
/// save each (World.java:439-462), and of those that left the world with their final save not yet answered, their
/// rows as they left. Without `save`, a fenced world's stop, nothing is written. A world failing fast (`fatal`)
/// starts no auction house operation: one could write a player held unwritable.
///
/// `players` are the world's in index order; `restarting` is whether the countdown that ran out was a restart's, the
/// end the login history keeps of each session; `rows` is what the auction house reaches of the logins.
#[allow(clippy::too_many_arguments)]
pub fn stop_world(
    world: &mut GameWorld,
    logins: &mut Logins,
    players: &[PlayerId],
    save: bool,
    fatal: bool,
    restarting: bool,
    rows: &dyn StopRows,
    sent: &mut dyn FnMut(&mut GameWorld, PlayerId),
) -> Result<(), Fault> {
    let players = if save { players } else { &[] };
    for &p in players {
        if !world.player(p).logout_queued {
            let wall = world.wall_time();
            let player = world.player_mut(p);
            player.set_logout_end(Some(if restarting { End::ServerRestart } else { End::ServerStop }));
            player.logout_detail = None;
            player.logout_ms = wall;
            crate::player::logout::logout_now(world, p)?;
            sent(world, p);
        }
    }
    if save {
        crate::player::clans::shutdown(world);
    }
    if save && world.market.is_some() {
        let mut rows = rows.of(logins);
        if !fatal {
            crate::market::process(world, rows.as_mut())?;
        }
        crate::market::settle_for_stop(world, rows.as_mut(), STOP_AUCTION_WAIT_MS)?;
    }
    let mut last: Vec<PlayerId> = Vec::new();
    if save {
        last.extend_from_slice(players);
        last.extend(logins.fence.departing_players(world));
    }
    logins.save_at_stop(world, &last);
    Ok(())
}

/// What the auction house's operations reach of the logins (`Market.Rows`, GameServer.java:329).
struct OperationRows<'a>(&'a Logins);

impl crate::market::Rows for OperationRows<'_> {
    fn operation_row(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        inventory: &[crate::market::auction_rows::Slot],
        bank: &[crate::market::auction_rows::Slot],
    ) -> Result<crate::persist::character_store::ToSave, Fault> {
        self.0.operation_row(world, p, inventory, bank)
    }

    fn save(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        autosave(world, p);
        Ok(())
    }
}

impl Seams for AtDeath {}

impl packets::Seams for AtDeath {
    fn as_entry(&mut self) -> &mut dyn Seams {
        self
    }

    fn save(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        autosave(world, p);
        Ok(())
    }

    /// `GameServer.autosaveTogether`.
    fn save_together(&mut self, world: &mut GameWorld, a: PlayerId, b: PlayerId) -> Result<(), Fault> {
        world.together(a, b);
        self.save(world, a)?;
        self.save(world, b)
    }

    fn generic_logged(&mut self, world: &mut GameWorld, p: PlayerId, line: &str) -> Result<(), Fault> {
        world.game_log(crate::persist::game_log_row::Table::GenericLogs, Some(p), None, &[line]);
        Ok(())
    }
}

/// What world entry reaches that a world on its own answers itself; the rest refuse as not built.
struct Entry<'a> {
    view: &'a std::cell::RefCell<crate::view::ViewUpdater>,
    logins: &'a mut Logins,
    pre: &'a mut PreLogin,
    countdown: &'a Countdown,
    stamp: &'a dyn Fn(i64) -> String,
}

/// What the packet handlers reach of the server.
impl packets::Seams for Entry<'_> {
    fn as_entry(&mut self) -> &mut dyn Seams {
        self
    }

    fn login_attempt(&mut self, world: &mut GameWorld, ip: &str) -> Result<(), Fault> {
        let mut cx = Cx { world, pre: self.pre, countdown: self.countdown };
        self.logins.login_attempt(&mut cx, ip);
        Ok(())
    }

    fn change_password(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        old: &str,
        new: &str,
    ) -> Result<crate::model::mob::Attribute, Fault> {
        let request: crate::model::mob::Attribute = self.logins.change_password(world, p, old, new);
        Ok(request)
    }

    fn change_recovery(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        questions: &[String],
        answers: &[String],
    ) -> Result<crate::model::mob::Attribute, Fault> {
        let request: crate::model::mob::Attribute = self.logins.change_recovery(world, p, questions, answers);
        Ok(request)
    }

    fn cancel_recovery_change(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        let mut cx = Cx { world, pre: self.pre, countdown: self.countdown };
        self.logins.cancel_recovery_change(&mut cx, p)
    }

    fn recovery_screen(&mut self, world: &mut GameWorld, p: PlayerId, screen: packets::Screen) -> Result<(), Fault> {
        let mut cx = Cx { world, pre: self.pre, countdown: self.countdown };
        self.logins.recovery_screen(&mut cx, p, screen)
    }

    fn details_screen(&mut self, world: &mut GameWorld, p: PlayerId, screen: packets::Screen) -> Result<(), Fault> {
        let mut cx = Cx { world, pre: self.pre, countdown: self.countdown };
        self.logins.details_screen(&mut cx, p, screen)
    }

    fn set_details(&mut self, world: &mut GameWorld, p: PlayerId, details: &[String]) -> Result<(), Fault> {
        let mut cx = Cx { world, pre: self.pre, countdown: self.countdown };
        self.logins.set_details(&mut cx, p, details)
    }

    /// Packets.java:513-517: the reported player's tile, -1 while offline, and its lines of the last minute
    /// (GameReport.java:22-50, :53-68).
    fn report_logged(
        &mut self,
        world: &mut GameWorld,
        reporter: PlayerId,
        reported: Option<PlayerId>,
        name: &str,
        reason: i32,
        suggests_or_mutes: bool,
    ) -> Result<(), Fault> {
        use crate::persist::game_log_row::{Table, Value};
        let chatlog = world.snapshots.chatlog(name, world.wall_time(), self.stamp);
        let by = world.player(reporter);
        let (reported_x, reported_y) = reported.map_or((-1, -1), |r| (world.player(r).mob.x, world.player(r).mob.y));
        let values = vec![
            Value::Text(by.username.clone()),
            Value::Text(name.to_string()),
            Value::Int(reason),
            Value::Text(chatlog),
            Value::Int(by.mob.x),
            Value::Int(by.mob.y),
            Value::Int(reported_x),
            Value::Int(reported_y),
            Value::Bool(suggests_or_mutes),
            Value::Bool(by.is_mod()),
        ];
        world.game_log_row(Table::GameReports, Some(reporter), reported, values);
        Ok(())
    }

    /// `Player.save()`: none while one is already queued (reference Player.java:2759-2769). Asked for by a trade, a
    /// duel, the bank or the auction house, so the save that takes it, this one or the one already queued, is
    /// durable.
    fn save(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        let player = world.player_mut(p);
        player.durable_save = true;
        if player.saving {
            player.save_again = true;
            return Ok(());
        }
        player.saving = true;
        self.logins.queue_save(world, p, false);
        Ok(())
    }

    fn time_until_shutdown(&mut self, world: &GameWorld) -> i64 {
        self.countdown.time_until_shutdown(world)
    }

    /// `GameServer.autosaveTogether`: `Player.save()` of both at a trade's or a duel's end, which commit together
    /// (`Logins.together`).
    fn save_together(&mut self, world: &mut GameWorld, a: PlayerId, b: PlayerId) -> Result<(), Fault> {
        world.together(a, b);
        packets::Seams::save(self, world, a)?;
        packets::Seams::save(self, world, b)
    }

    /// TradeLog.java:21-51: the two names, each offer, and each side's address as its login recorded it.
    fn trade_logged(
        &mut self,
        world: &mut GameWorld,
        p: PlayerId,
        other: PlayerId,
        mine: &str,
        theirs: &str,
    ) -> Result<(), Fault> {
        use crate::persist::game_log_row::{Table, Value};
        let text = |s: &str| Value::Text(s.to_string());
        let ip = |q: PlayerId| world.player(q).login_ip.as_deref().map_or(Value::Null, text);
        let values = vec![
            text(&world.player(p).username),
            text(&world.player(other).username),
            text(mine),
            text(theirs),
            ip(p),
            ip(other),
        ];
        world.game_log_row(Table::TradeLogs, Some(p), Some(other), values);
        Ok(())
    }

    fn generic_logged(&mut self, world: &mut GameWorld, p: PlayerId, line: &str) -> Result<(), Fault> {
        world.game_log(crate::persist::game_log_row::Table::GenericLogs, Some(p), None, &[line]);
        Ok(())
    }

    fn owned_scripts(&mut self, world: &GameWorld, p: PlayerId) -> i32 {
        world.content.owned_scripts(p)
    }
}

impl Seams for Entry<'_> {
    /// `server.getGameEventHandler().hasEventOf(HolidayDropEvent.class)` (ContentModule.java:60): an event content
    /// made of that class in the store.
    fn holiday_drop_occurring(&mut self, world: &GameWorld) -> bool {
        world.events.tracked().into_iter().any(|id| {
            world.events.get(id).is_some_and(|e| e.name() == "fastrsc.content.api.event.custom.HolidayDropEvent")
        })
    }

    fn collectable_items_notice(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        crate::market::add_collectable_items_notification_task(world, p)
    }

    /// `ViewUpdater.startUpdates` and `sendUpdatePackets` (WorldEntry.java:151-152): the join's first view.
    fn send_update_packets(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        let mut view = self.view.borrow_mut();
        view.start_updates(world);
        view.send_update_packets(world, p)
    }

    /// `Backbone.online`, as a friend's list reads it.
    fn online(&mut self, world: &GameWorld, viewer: PlayerId, hash: i64) -> Result<Option<Peer>, Fault> {
        Ok(crate::player::friends::entry_peer(world, viewer, hash))
    }

    fn socials_changed(&mut self, world: &mut GameWorld, hash: i64) -> Result<(), Fault> {
        crate::login::world_entry::OfWorld.socials_changed(world, hash)
    }

    fn privacy_changed(&mut self, world: &mut GameWorld, p: PlayerId, i: usize, value: i32) -> Result<(), Fault> {
        crate::login::world_entry::OfWorld.privacy_changed(world, p, i, value)
    }

    fn private_block_changed(&mut self, world: &mut GameWorld, p: PlayerId, index: i32) -> Result<(), Fault> {
        crate::login::world_entry::OfWorld.private_block_changed(world, p, index)
    }
}

/// `ItemId.COINS`.
const COINS: i32 = 10;

/// What the login history keeps of a character as a row holds it, on the history's thread (`historySnapshot`,
/// GameServer.java:1349-1372): the tile, the combat level and the total of the max levels, the coins carried and
/// banked, the wealth at the items' default prices (worn, carried and banked, a noted item at its item's), and
/// `total_played` (game ms). No combat level where it is not modelled.
fn history_snapshot(world: &crate::model::GameWorld) -> crate::persist::login_history::SnapshotOf {
    let image = world.image.clone();
    let divided = world.config.retro.divided_good_evil;
    let mask = world.config.game.combat_level_non_melee_mask;
    Arc::new(move |row: &crate::persist::RowRef| {
        let s = &row.max_level;
        let combat = if divided {
            None
        } else {
            // The reads of `combatLevel`, in its order: an array too short throws at the first index past its end.
            if let Some(k) = [0usize, 2, 1, 3, 5, 6, 4].into_iter().find(|k| *k >= s.len()) {
                return Err(format!(
                    "java.lang.ArrayIndexOutOfBoundsException: Index {k} out of bounds for length {}",
                    s.len()
                ));
            }
            Some(crate::view::combat_level_masked(s, mask))
        };
        let (mut coins, mut wealth) = (0i64, 0i64);
        for slots in [&row.inventory, &row.equipment, &row.bank] {
            for slot in slots {
                if slot.id == COINS {
                    coins = coins.wrapping_add(i64::from(slot.amount));
                }
                if let Some(d) = image.definitions.item(slot.id) {
                    wealth = wealth.wrapping_add(i64::from(d.default_price).wrapping_mul(i64::from(slot.amount)));
                }
            }
        }
        let played = match row.cache.get(&crate::persist::JavaKey("total_played".to_string())) {
            Some(crate::model::player::CacheValue::Long(l)) => Some(*l),
            _ => None,
        };
        Ok(Some(crate::persist::login_history::Snapshot {
            x: row.x,
            y: row.y,
            combat,
            total: crate::persist::login_history::total(s),
            coins: Some(coins),
            wealth: Some(wealth),
            played_ms: played,
        }))
    })
}

/// What the hosted engine's links ask of the game as a tick ends (`EngineWorld.Hooks`, GameServer's), each seat by its
/// connection's accept ordinal. A deliberate deviation (design §2, D-hosted-engine).
struct EngineHooks<'a> {
    world: &'a mut GameWorld,
    pre: &'a mut PreLogin,
    logins: &'a Logins,
    hideable: &'a mut (i64, Vec<NpcId>),
    world_number: i32,
    /// What a hook threw, for the tick.
    failed: Option<Fault>,
}

impl EngineHooks<'_> {
    fn player(&self, seat: u32) -> Option<PlayerId> {
        self.pre.session(seat).and_then(|s| s.player)
    }

    /// The world's NPCs it may hide from a player (`ViewUpdater.mayHide`), by index, this tick.
    fn hideable(&mut self) -> &[NpcId] {
        let tick = self.world.tick();
        if self.hideable.0 != tick {
            self.hideable.0 = tick;
            self.hideable.1.clear();
            for i in 0..self.world.npc_count {
                if let Some(n) = self.world.npcs[i]
                    && !self.world.npc(n).mob.removed
                    && crate::view::view_updater::may_hide(self.world.npc(n).id)
                {
                    self.hideable.1.push(n);
                }
            }
            let world = &*self.world;
            self.hideable.1.sort_by_key(|&n| world.npc(n).index);
        }
        &self.hideable.1
    }
}

impl crate::net::hosted_engine::TickHooks for EngineHooks<'_> {
    fn free_slots(&mut self) -> i64 {
        self.logins.free_slots(self.world)
    }

    fn self_of(&mut self, seat: u32, out: &mut [i32; 4]) -> bool {
        let Some(p) = self.player(seat) else { return false };
        let player = self.world.player(p);
        if !player.logged_in {
            return false;
        }
        *out = [
            player.index,
            player.mob.x,
            player.mob.y,
            if player.walk_queue.is_empty() { 0 } else { crate::net::engine_frames::WALKING },
        ];
        true
    }

    /// The NPCs the world keeps from the seat's player's view though in range, by index, ascending; one it does not
    /// add, but keeps where the view holds it, has the top bit (`ViewUpdater.npcHidden`).
    fn hidden_npcs(&mut self, seat: u32, out: &mut Vec<i32>) {
        let Some(p) = self.player(seat) else { return };
        let hideable = self.hideable().to_vec();
        for n in hideable {
            let h = crate::view::view_updater::npc_hidden(self.world, n, p);
            if h != crate::view::view_updater::SHOWN {
                let flag = if h == crate::view::view_updater::NOT_ADDED { 0x8000 } else { 0 };
                out.push(self.world.npc(n).index | flag);
            }
        }
    }

    fn check_view(&mut self, seat: u32, records: &mut crate::net::engine_frames::Out) {
        let Some(p) = self.player(seat) else { return };
        // Only a seat that is its player's first session has the player's view (D-attach).
        if self.world.player(p).view_npcs_only || self.pre.session_of.get(&p) != Some(&seat) {
            return;
        }
        if self.world.player(p).view_checked {
            let mut view = std::mem::take(&mut self.world.player_mut(p).view);
            let checked = view.check(self.world, records, crate::protocol::hosted_generator::VIEW_CHECK);
            self.world.player_mut(p).view = view;
            if let Err(e) = checked {
                self.failed.get_or_insert(e);
            }
        }
        self.world.player_mut(p).view_checked = true;
    }

    fn interests(&mut self, seat: u32, interests: i32) {
        let Some(p) = self.player(seat) else { return };
        let hosted = self.pre.session(seat).is_some_and(|s| s.connection.hosted());
        let player = self.world.player_mut(p);
        if let Some(o) = sessions::outbox_of(player, self.pre, p, seat)
            && hosted
        {
            o.plain(Framing::Custom, crate::protocol::hosted_generator::HostedGenerator::of(interests));
        }
    }

    fn load_memory(&mut self, seat: u32, done: Box<dyn FnOnce(Option<crate::persist::hosted_memory::Loaded>) + Send>) {
        let Some(p) = self.player(seat) else {
            done(None);
            return;
        };
        let (id, name) = (self.world.player(p).database_id(), self.world.player(p).username.clone());
        self.logins.hosted_memory(self.world, id, self.world_number, name, done);
    }
}

/// The "Close after a logout request" event of [`GameServer::log_out_then_close`]: once, two ticks on.
struct CloseAfterLogout(PlayerId);

impl crate::event::game_event::Body for CloseAfterLogout {
    fn run(&mut self, id: crate::event::EventId, world: &mut GameWorld) -> Result<(), Fault> {
        world.closes_due.push(self.0);
        world.stop_event(id);
        Ok(())
    }
}
