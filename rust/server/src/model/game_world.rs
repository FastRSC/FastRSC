//! One world's state.

use super::arena::Arena;
use super::player::party::PartyRef;
use super::regions;
use super::{
    Collision, GroundItem, GroundItems, ItemId, MobRef, Npc, NpcId, PidOrder, Player, PlayerId, Regions,
    SceneryChanges, SceneryLedger, Shop, Snapshots,
};
use crate::content::{Content, NoContent};
use crate::event::{EventId, EventStore, WorldEvent};
use crate::fault::Fault;
use crate::login::SkillTable;
use crate::not_built;
use crate::npc::jagex_respawns;
use crate::npc::npc_ai::NpcAi;
use crate::npc::npc_stat_restore::NpcStatRestore;
use crate::rng::Streams;
use crate::roster::Roster;
use crate::settings;
use crate::tick::GameClock;
use fastrsc_world::WorldImage;
use fastrsc_world::config::ServerConfig;
use fastrsc_world::defs::NpcDef;
use fastrsc_world::map::{Landscape, world_area};
use fastrsc_world::spawn::{ItemLoc, NpcLoc, SpawnChanges, SpawnTiles, StillSpawns, Wander2001};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// `World`'s NPC list capacity (`World.java:126`).
pub const NPC_CAPACITY: usize = 4000;

/// Jagex's tick, 640 ms: a world whose durations are on it takes Jagex's NPC (U242) and ground-item (U239) respawn
/// ticks.
pub const JAGEX_TICK: i32 = 640;

/// Where a world's log lines go: the server's log.
pub trait Log {
    fn line(&self, text: &str);
}

/// A log that keeps nothing: a world on its own in a test.
pub struct NoLog;

impl Log for NoLog {
    fn line(&self, _text: &str) {}
}

/// One world's state, owned by its game thread: the NPCs by index, the regions, the ground items, the scenery
/// ledger, the PID order and the streams. Built from a shared, read-only [`WorldImage`].
pub struct GameWorld {
    pub config: Arc<ServerConfig>,
    /// The world's skills, which an NPC keeps too.
    pub skills: SkillTable,
    pub image: Arc<WorldImage>,
    pub streams: Streams,
    /// Every NPC made, registered or not, by its [`NpcId`].
    pub npc_arena: Vec<Npc>,
    /// The world's list: the NPC at each server index.
    pub npcs: Vec<Option<NpcId>>,
    pub npc_count: usize,
    /// Every player object the world has: a loaded one, the world list's, and one gone that something still holds.
    pub players: Arena<Player>,
    /// The world list's tables, upstream's `World.getPlayers` as the server's roster keeps it.
    pub roster: Roster,
    pub regions: Regions,
    /// Bumped before view updates are sent and before game logic runs between two of them: what a view generator
    /// encoded for one viewer stands for the next while it does not move.
    pub view_epoch: i32,
    pub ground: GroundItems,
    pub scenery: SceneryLedger,
    /// The world's collision, over the image's landscape.
    pub collision: Collision,
    /// Scenery and boundaries registered and unregistered after boot.
    pub scenery_changes: SceneryChanges,
    /// The save passes begun (docs/item-integrity.md §14): what a ground item's `left_at` is stamped with.
    pub save_pass: i64,
    /// The joints of the players' saves (`Player.joint`, `Logins.linked`).
    pub joints: crate::login::joint::Joints,
    /// `AuditLog.numbers`: the last number given of this world's own, a pairing's or a cluster's. The server starts
    /// them from the boot's clock, so a later boot's are all higher (AuditLog.java:190).
    pub audit_numbers: i64,
    /// The world's audit log: what passed between characters, the saves, and where the world asks for it every
    /// container change. It records only, a deliberate deviation (design §2, D-audit-log); the server opens the
    /// world's own, and until then it writes nothing (GameWorld.java:89-93).
    pub audit: crate::audit::audit_log::AuditLog,
    /// A live world's inbound log; none for none (GameWorld.java:321-322).
    pub inbound: Option<crate::ops::inbound_log::InboundLog>,
    /// Every party, in the order made.
    pub parties: Vec<PartyRef>,
    /// Every shop, in the order registered (`World.shops`).
    pub shops: Vec<Shop>,
    /// The shops whose restock cycles the world runs, in the order registered.
    pub(super) cycled_shops: Vec<usize>,
    /// Who said what in the last minute.
    pub snapshots: Snapshots,
    /// `World.getMarket`: the auction house on a world with `spawn_auction_npcs`, else none (World.java:150).
    pub market: Option<Box<crate::market::Market>>,
    /// The world's socials: the accounts, the friend index, the word lists, the clans and the global chat.
    pub social: crate::social::Social,
    pub pid: PidOrder,
    /// `SHUFFLE_PID_ORDER`, `SHUFFLE_PID_ORDER_INTERVAL` and `PIDLESS_CATCHING` as they stand: fields of upstream's
    /// config that its commands set in play (Event.java:222-232, :1416-1437; Admins.java:368-376), so content sets
    /// its own; the config's until then.
    pub shuffle_pid_order: bool,
    pub shuffle_pid_order_interval: i32,
    pub pidless_catching: bool,
    /// What a refusal of the port ([`crate::not_built`]) does here, set by the server from `not_built`; a world on
    /// its own in a test stops.
    pub not_built: not_built::Mode,
    /// What the metrics endpoint shows of the world; its server's once booted (GameWorld.java:332-333).
    pub metrics: std::sync::Arc<crate::ops::world_metrics::WorldMetrics>,
    /// Where the world's events for its operators go: none unless the conf wants Discord's webhooks
    /// (`Server.getDiscordService`).
    pub ops_events: std::sync::Arc<dyn crate::ops::ops_event::EventSink>,
    /// `MAX_CONNECTIONS_PER_IP` and `MAX_CONNECTIONS_PER_SECOND` as they stand: the config's until `::smcpi` or
    /// `::smcps` sets them (Admins.java:405-427).
    pub max_connections_per_ip: i32,
    pub max_connections_per_second: i32,
    /// `MAX_PLAYERS_PER_IP` as it stands: the config's until `::smppi` sets it (Admins.java:367-427).
    pub max_players_per_ip: i32,
    /// `SHOW_TUTORIAL_SKIP_OPTION` as it stands: the config's until `::toggletutorialskip` sets it
    /// (Moderator.java:162-222).
    pub show_tutorial_skip_option: bool,
    /// Tick events, upstream's `GameEventHandler`: the world's in the event phase, a player's in its tick.
    pub events: EventStore,
    /// The wall clock at tick 0 in lockstep or with a set clock origin (reference Server.java:1575-1577).
    pub clock_origin: i64,
    /// The world's game clock and wall clock ([`GameWorld::game_time`], [`GameWorld::wall_time`]): both stepped
    /// until the server puts a live world's wall clock on the host's at its boot.
    pub clock: GameClock,
    pub game_tick: i32,
    /// The tick length game-time durations keep their tick count at (reference `ServerConfiguration.java:41-60`).
    pub duration_tick: i32,
    tick: i64,
    /// The ticks the live driver skipped, which never ran.
    skipped: i64,
    /// Each NPC waiting to respawn, by its "Respawn NPC" event.
    respawns: HashMap<NpcId, EventId>,
    /// `respawn_population` (Settings), the server's, ground items' (U239) and NPCs' (U242); the default with no
    /// server.
    pub respawn_population: i32,
    /// `rock_respawn_percent` (Settings), the server's; 100 with no server.
    pub rock_respawn_percent: i32,
    /// `item_respawn_percent` (Settings), set by the server.
    pub item_respawn_percent: i32,
    /// The players in the world's list (`World.getPlayers`): how many.
    pub player_count: i32,
    /// Under the test capability, each [`GameWorld::first_npc`] from the regions is checked against the scan of
    /// every NPC.
    pub check_npc_lookups: bool,
    /// `PRIDE_MONTH` as the boot decided it (ServerConfiguration.java:756): the key, and the month of wall time at
    /// boot being June; what the client's config frame and content's configuration both read.
    pub pride_month: bool,
    /// The NPC phase's state.
    pub npc_ai: NpcAi,
    /// Each NPC's stat restoration; the server's, none for a world on its own.
    pub stat_restore: Option<NpcStatRestore>,
    /// How many walk-to actions were made: the next one's identity.
    pub walk_to_actions: u64,
    /// Each combat event a mob still has, by its event: the fight's two mobs ([`crate::combat::Fight`]).
    pub fights: HashMap<EventId, crate::combat::Fight>,
    /// The test capability's hit and cast lines (`Combat.hitDebug`), the server's to set.
    pub hit_debug: bool,
    /// `Combat.shatter`, which whoever builds the world may set: none is `Crowns.shatter`.
    pub shatter: Option<Shatter>,
    /// `NpcDeath.Players.give`, likewise: none is `Items.inventoryAdd`, sent.
    pub give: Option<Give>,
    /// What a player's death hands on ([`crate::player::death::Deaths`]), the server's to set.
    pub deaths: crate::player::death::Deaths,
    /// `GameWorld.loginHistory`: the world's login history, which keeps nothing unless its host gives it a writer.
    pub login_history: crate::persist::login_history::LoginHistory,
    /// The login executor's save requests (LoginExecutor.java:50), each queued as it is asked, wherever that is
    /// ([`crate::login::saves::queue_save`]): the logins' next pass takes them.
    pub saves: Vec<crate::login::logins::Save>,
    /// `GameWorld.queueSave`: `LoginExecutor.add(new PlayerSaveRequest(server, player, false))` (Player.java:2715),
    /// set by the server; a world alone in a test has none.
    pub queue_save: QueueSave,
    /// `GameWorld.saveMaxSkill`: a maximum level's change (player, skill, level) for the store at once, as
    /// `Skills.setLevelTo` and `setExperience` write it (Skills.java:132-151, :368-381): the logins hand each to
    /// the store at their next pass, ahead of any save.
    pub max_skills_asked: Vec<(PlayerId, i32, i32)>,
    /// `GameWorld.saveCache`: a player's cache for the store alone, as `PlayerService.savePlayerCache` writes it
    /// (PlayerService.java:440): the logins hand each to the store at their next pass, ahead of any save.
    pub caches_asked: Vec<PlayerId>,
    /// Whether a server takes [`Self::caches_asked`] (`GameWorld.saveCache`, set at boot): a world alone in a test
    /// has no cache write.
    pub cache_writes: bool,
    /// The content, handed the world at each dispatch ([`GameWorld::dispatch`]).
    pub content: std::rc::Rc<dyn Content>,
    /// The world's sleep and its words ([`crate::player::sleep`]), the server's to set; none for a world on its own.
    pub sleep: Option<std::rc::Rc<crate::player::sleep::Sleep>>,
    /// The players the arena took back since the server last forgot them ([`GameWorld::sweep`]).
    pub taken_back: Vec<PlayerId>,
    /// `GameWorld.staffIndex`: what staff commands read of a character that may be offline.
    pub staff_index: crate::persist::staff_index::StaffIndex,
    /// `GameWorld.staffRules`: the deployment's staff rules, upstream's split unless the store keeps others.
    pub staff_rules: crate::staff::StaffRules,
    /// `GameWorld.staffSwitches`: the staff commands and items the deployment turns off.
    pub staff_switches: crate::staff::StaffCommands,
    /// `Settings.lockstep`, which content's configuration reads (`ServerConfiguration.LOCKSTEP`).
    pub lockstep: bool,
    /// `GameWorld.countdown`: the system update's countdown, the server's ([`crate::game_server::GameServer`]
    /// hands the world its own); else one of this world alone.
    pub countdown: crate::countdown::Countdown,
    /// The landscape of the world's data root read again, as `::reloadworld`'s `WorldLoader.loadWorld` reads it
    /// (`WorldMap.landscape`), the reading's failure as its text; none for a world with no data root of its own.
    pub map_reader: Option<MapReader>,
    /// `System.nanoTime`: the host's monotonic clock; none for a world with no clock of its own.
    pub nano_clock: Option<fn() -> i64>,
    /// `Tls.reloadNow` of the world's WebSocket certificate: its end of validity in ms; none for a world with no
    /// host.
    pub tls_reload: Option<Box<dyn Fn() -> Result<i64, TlsReload>>>,
    /// `new File(path).exists()` on the host's file system; none for a world with no host.
    pub file_exists: Option<fn(&str) -> bool>,
    /// `GameWorld.sql`: the store's lane for content's work and the staff commands' reads and writes.
    pub sql: crate::sql_lane::SqlLane,
    /// `GameWorld.packetFilter`: the server's packet filter, which its pre-login pass holds too; none for a world on
    /// its own.
    pub packet_filter: Option<std::rc::Rc<std::cell::RefCell<crate::net::packet_filter::PacketFilter>>>,
    /// The server's view of every player, which content's `GameStateUpdater` reaches between the update phases;
    /// none for a world on its own.
    pub view_updater: Option<std::rc::Rc<std::cell::RefCell<crate::view::ViewUpdater>>>,
    /// `GameWorld.lastTickNanos`: how long the last live tick ran, which `::serverstats` shows (GameServer.java:3622
    /// sets Java's); 0 before one ran.
    pub last_tick_nanos: i64,
    /// The process's threads, memory and CPU time as `::serverstats` shows them in place of the JVM's; none for a
    /// world with no host.
    pub process_figures: Option<fn() -> crate::ops::process_figures::ProcessFigures>,
    /// `GameWorld.startedNanos`: the boot's monotonic clock (`Server.serverStartedTime`, Server.java:574), which only
    /// a live world's uptime reads.
    pub started_nanos: i64,
    /// The bank PIN requests content asked the logins for ([`crate::login::bank_pins`]).
    pub bank_pins: crate::login::bank_pins::Requests,
    /// `Logins.arrivals` (Logins.java:201): every request asked of the login executor counted in the order asked,
    /// the logins and registrations, the saves, and the generic requests, content's bank PIN requests and the
    /// security settings' alike, so that a batch's ties fall in that order.
    pub arrivals: i64,
    /// The host's time zone ([`crate::calendar`]); UTC unless the host gives its own.
    pub zone: crate::calendar::Zone,
    /// `public_clients_only` (GameServer.java:500): an address not public relates no characters.
    pub public_clients_only: bool,
    /// `GameServer.botTransport`: the world as its bot transport serves it, its host's; none for a world without
    /// one.
    pub bot_transport: Option<Box<dyn crate::net::BotWorld>>,
    /// The players whose connections a logout their own user asked for elsewhere closes now, its event having come
    /// due ([`crate::game_server::GameServer::log_out_then_close`]); the server's to close between its events.
    pub closes_due: Vec<crate::model::PlayerId>,
    /// `GameWorld.feed`: the world feed's recorder, on the game thread; none for a world without a feed. Whoever
    /// drives it takes it out for the call and puts it back.
    pub feed: Option<Box<crate::feed::FeedRecorder>>,
    /// `GameWorld.unregisterPlayer`, `World.unregisterPlayer` as content calls it (World.java:863-880): the logout at
    /// once of a player still in the world and not yet logging out, set by the server
    /// ([`crate::game_server::GameServer`]); a world alone in a test has one that refuses as unreachable.
    pub unregister_player: UnregisterPlayer,
    /// `GameWorld.nameChanged` (GameWorld.java:191-198): a rename's part beyond the store, the socials of the
    /// players online here and the account index, set by the server ([`crate::game_server::name_changed`]); a world
    /// alone in a test has one that refuses as unreachable.
    pub name_changed: NameChanged,
    /// The logouts made in the world whose connections and saves are the server's: its logout phase's and the
    /// [`GameWorld::unregister_player`] hook's, each handed on after the call that made it.
    pub departures: Vec<Departure>,
    log: std::rc::Rc<dyn Log>,
}

/// The hook of [`GameWorld::queue_save`].
pub type QueueSave = std::rc::Rc<dyn Fn(&mut GameWorld, PlayerId) -> Result<(), Fault>>;

/// The hook of [`GameWorld::unregister_player`].
pub type UnregisterPlayer = std::rc::Rc<dyn Fn(&mut GameWorld, PlayerId) -> Result<(), Fault>>;

/// `GameWorld.NameChange.renamed(formerName, newName, keptFormerName, released)`.
pub type NameChanged = std::rc::Rc<dyn Fn(&mut GameWorld, &str, &str, &str, bool) -> Result<(), Fault>>;

/// A player logged out of the world (`GameServer.processLogout`, GameServer.java:1896-1930): what its connections
/// are sent, taken as the logout took them, and whether another world holds its session.
#[derive(Debug)]
pub struct Departure {
    pub player: PlayerId,
    /// The first session's bytes: the logout confirm and what came before it unflushed.
    pub bytes: Vec<u8>,
    /// Each session attached beside the first, by its session, with its own bytes.
    pub attached: Vec<(u32, Vec<u8>)>,
    /// Another world holds its session: it leaves the world unsaved once its connections are seen to, its account free
    /// here (GameServer.java:1923-1926).
    pub unsaved: bool,
}

/// An item of the id shattered on the player.
pub type Shatter = std::rc::Rc<dyn Fn(&mut GameWorld, PlayerId, i32) -> Result<(), Fault>>;
/// An amount of the id, noted or not, given to the player; whether it was taken.
pub type Give = std::rc::Rc<dyn Fn(&mut GameWorld, PlayerId, i32, i32, bool) -> Result<bool, Fault>>;

impl GameWorld {
    pub fn new(
        config: Arc<ServerConfig>,
        image: Arc<WorldImage>,
        streams: Streams,
        clock_origin: i64,
        duration_tick: i32,
    ) -> GameWorld {
        let game_tick = config.game.game_tick;
        GameWorld {
            skills: SkillTable::of(&config),
            collision: Collision::new(image.clone()),
            image,
            streams,
            npc_arena: Vec::new(),
            npcs: vec![None; NPC_CAPACITY],
            npc_count: 0,
            players: Arena::default(),
            taken_back: Vec::new(),
            roster: Roster::default(),
            save_pass: 0,
            joints: Default::default(),
            audit_numbers: 0,
            audit: crate::audit::audit_log::AuditLog::default(),
            inbound: None,
            parties: Vec::new(),
            shops: Vec::new(),
            cycled_shops: Vec::new(),
            snapshots: Snapshots::default(),
            market: None,
            social: crate::social::Social::default(),
            regions: Regions::default(),
            view_epoch: 0,
            ground: GroundItems::default(),
            scenery: SceneryLedger::default(),
            scenery_changes: SceneryChanges::default(),
            pid: PidOrder::default(),
            shuffle_pid_order: config.game.shuffle_pid_order,
            shuffle_pid_order_interval: config.game.shuffle_pid_order_interval,
            pidless_catching: config.game.pidless_catching,
            not_built: not_built::Mode::Stop,
            metrics: std::sync::Arc::new(crate::ops::world_metrics::WorldMetrics::new(0, "world", "")),
            ops_events: std::sync::Arc::new(crate::ops::ops_event::NoEvents),
            max_connections_per_ip: config.game.max_connections_per_ip,
            max_connections_per_second: config.game.max_connections_per_second,
            max_players_per_ip: config.game.max_players_per_ip,
            show_tutorial_skip_option: config.custom.show_tutorial_skip_option,
            events: EventStore::default(),
            clock_origin,
            clock: GameClock::stepped(clock_origin, game_tick),
            game_tick,
            duration_tick,
            tick: 0,
            skipped: 0,
            respawns: HashMap::new(),
            respawn_population: settings::JAGEX_RESPAWN_POPULATION,
            rock_respawn_percent: 100,
            item_respawn_percent: 100,
            player_count: 0,
            check_npc_lookups: false,
            pride_month: false,
            npc_ai: NpcAi::new(&config),
            stat_restore: None,
            walk_to_actions: 0,
            fights: HashMap::new(),
            hit_debug: false,
            shatter: None,
            deaths: Default::default(),
            login_history: crate::persist::login_history::LoginHistory::none(),
            saves: Vec::new(),
            queue_save: std::rc::Rc::new(|_, _| {
                Err(not_built::unreachable("the server sets the save at boot; only a world alone in a test has none"))
            }),
            max_skills_asked: Vec::new(),
            caches_asked: Vec::new(),
            cache_writes: false,
            give: None,
            content: std::rc::Rc::new(NoContent),
            sleep: None,
            staff_index: Default::default(),
            staff_rules: Default::default(),
            staff_switches: Default::default(),
            lockstep: false,
            countdown: crate::countdown::Countdown::alone(),
            map_reader: None,
            nano_clock: None,
            tls_reload: None,
            file_exists: None,
            sql: crate::sql_lane::SqlLane::none(),
            packet_filter: None,
            view_updater: None,
            started_nanos: 0,
            last_tick_nanos: 0,
            process_figures: None,
            bank_pins: Default::default(),
            arrivals: 0,
            zone: Default::default(),
            public_clients_only: false,
            bot_transport: None,
            closes_due: Vec::new(),
            feed: None,
            unregister_player: std::rc::Rc::new(|_, _| {
                Err(not_built::unreachable(
                    "the server sets World.unregisterPlayer at boot; only a world alone in a test has none",
                ))
            }),
            name_changed: std::rc::Rc::new(|_, _, _, _, _| {
                Err(not_built::unreachable("the server sets the rename at boot; only a world alone in a test has none"))
            }),
            departures: Vec::new(),
            log: std::rc::Rc::new(NoLog),
            config,
        }
    }

    /// Where the world's lines go from now on.
    pub fn log_to(&mut self, log: Box<dyn Log>) {
        self.log = std::rc::Rc::from(log);
    }

    /// Where the world's lines go, for what writes them off the world on its game thread.
    pub fn log_handle(&self) -> std::rc::Rc<dyn Log> {
        self.log.clone()
    }

    pub fn landscape(&self) -> &Landscape {
        &self.image.landscape
    }

    pub fn npc(&self, id: NpcId) -> &Npc {
        &self.npc_arena[id.0 as usize]
    }

    pub fn npc_mut(&mut self, id: NpcId) -> &mut Npc {
        &mut self.npc_arena[id.0 as usize]
    }

    /// The NPC's definition, the image's for its id; an NPC is made only of a type the image defines.
    pub fn npc_def(&self, id: NpcId) -> &NpcDef {
        self.image.definitions.npc(self.npc(id).id).expect("an NPC of a type the image defines")
    }

    /// A new player object, loaded and in no structure of the world, held by nobody yet ([`super::arena`]).
    pub fn make_player(&mut self, player: Player) -> PlayerId {
        let id = PlayerId(self.players.make(player));
        let p = self.players.get(id.0);
        p.source.of(id);
        p.source.stored(p.database_id());
        id
    }

    /// A hold on the player object ([`super::arena`]): whoever keeps its handle past the tick.
    pub fn hold_player(&mut self, id: PlayerId) {
        self.players.hold(id.0);
    }

    /// Whether the player's object is still here: a handle kept with no hold may outlive it.
    pub fn has_player(&self, id: PlayerId) -> bool {
        self.players.has(id.0)
    }

    /// How many holds keep the player's object.
    pub fn player_holds(&self, id: PlayerId) -> u32 {
        self.players.holds(id.0)
    }

    /// A hold let go.
    pub fn release_player(&mut self, id: PlayerId) {
        self.players.release(id.0);
    }

    pub fn player(&self, id: PlayerId) -> &Player {
        self.players.get(id.0)
    }

    pub fn player_mut(&mut self, id: PlayerId) -> &mut Player {
        self.players.get_mut(id.0)
    }

    /// A player's name, for a log line.
    pub fn player_name(&self, p: PlayerId) -> String {
        self.player(p).username.clone()
    }

    /// Whether the player's session is still in the world, the test an event of its own passes to be taken
    /// ([`EventStore::add`]).
    pub fn membership_live(&self, p: PlayerId) -> bool {
        self.player(p).membership.live()
    }

    /// `Mob.getCurrentPoisonPower` (`Poison.currentPower`): the running poison event's power, 0 for none.
    pub fn current_poison_power(&self, m: &super::mob::Mob) -> i32 {
        m.poison_event.and_then(|e| self.events.get(e)).and_then(|e| e.poison_power()).unwrap_or(0)
    }

    /// A mob's server index (`Entity.getIndex`): a player's, -1 out of the world; an NPC's.
    pub fn mob_index(&self, m: MobRef) -> i32 {
        match m {
            MobRef::Player(p) => self.player(p).index,
            MobRef::Npc(n) => self.npc(n).index,
        }
    }

    /// The world list's lowest free index taken by `p`, in every table of the list (`World.registerPlayer`'s
    /// `EntityList.add`, World.java:672-676); the admission around it is the server's.
    pub fn roster_put(&mut self, p: PlayerId) -> Result<usize, Fault> {
        let index = self.roster.free_slot()?;
        self.roster.put(&mut self.players, p, index)?;
        self.player_count = self.roster.players().len() as i32;
        Ok(index)
    }

    /// `p` out of every table of the world list.
    pub fn roster_take(&mut self, p: PlayerId) {
        self.roster.take(&mut self.players, p);
        self.player_count = self.roster.players().len() as i32;
    }

    /// `World.getPlayer(usernameHash)`: the first player of the world list with the hash, or none.
    pub fn online_player(&self, hash: i64) -> Option<PlayerId> {
        self.roster.online(&self.players, hash)
    }

    /// The first player with the hash by server index, or none.
    pub fn first_online_by_index(&self, hash: i64) -> Option<PlayerId> {
        self.roster.first_by_index(&self.players, hash)
    }

    /// The first player of the world list whose name is `name` ignoring case, by server index, or none.
    pub fn online_by_name(&self, name: &str) -> Option<PlayerId> {
        self.roster
            .by_index_now()
            .into_iter()
            .find(|p| fastrsc_java::string::equals_ignore_case(&self.player(*p).username, name))
    }

    /// `Mob.resetRange` of an NPC (Mob.java:878-883): its shooting stops.
    pub fn reset_range_npc(&mut self, n: NpcId) {
        if let Some(e) = self.npc_mut(n).range_event_npc.take() {
            self.stop_event(e);
            self.events.release(e);
        }
    }

    /// `new GroundItem(...)` then `World.registerItem` (GroundItem.java:56-74, :96-101; World.java:641-658): the
    /// item lies in its region from its making, unless `restrict_item_id` keeps it out, and is taken away after
    /// `removal_ticks`: a `SingleEvent` of that many GAME_TICKs, 200 by default, 300 for a player's drop
    /// (DropObject.java:86). A Transfer Ironman's item is marked so.
    #[allow(clippy::too_many_arguments)]
    pub fn drop_item(
        &mut self,
        id: i32,
        amount: i32,
        noted: bool,
        owner: Option<PlayerId>,
        x: i32,
        y: i32,
        npc_drop: bool,
        removal_ticks: i64,
    ) -> ItemId {
        let g = self.place_item(id, amount, noted, owner, x, y);
        self.ground.get_mut(g).npc_drop = npc_drop;
        self.register_item(g, removal_ticks);
        g
    }

    /// `new GroundItem(world, id, x, y, amount, owner, noted)` alone (GroundItem.java:56-74, :96-101): in its
    /// region from its making unless `restrict_item_id` keeps it out, a Transfer Ironman's marked.
    pub fn place_item(&mut self, id: i32, amount: i32, noted: bool, owner: Option<PlayerId>, x: i32, y: i32) -> ItemId {
        let owner = owner.map(|p| self.player(p));
        let hash = owner.map_or(0, |p| p.username_hash);
        let transfer = owner.is_some_and(|p| p.iron_man == 4);
        let g = self.ground.make(GroundItem::new(id, amount, noted, hash, self.game_time(), x, y, None));
        self.ground.get_mut(g).transfer_ironman = transfer;
        if self.restrict_allows(id) {
            self.ground.add(g);
            self.regions.add_item(&mut self.ground, g);
        }
        g
    }

    /// The world as `Server.start` leaves it, in its order (reference `Server.java:479-514`): the first PID order,
    /// then the spawns. The scenery and ground items stand as the population left them; each NPC is placed at its
    /// start tile, in index order.
    pub fn populate(&mut self) -> Result<(), Fault> {
        self.pid.init(&mut self.streams);
        let image = self.image.clone();
        self.scenery_parts().boot(&image.spawns.scenery)?;
        let spawns = &image.spawns.npcs;
        for (i, spawn) in spawns.iter().enumerate() {
            // A spawn whose type is not Jagex's keeps its index as Jagex's type on Jagex's tile; one Jagex's lacked
            // keeps its index and never enters the world, as a dead NPC whose respawn never comes,
            // a deliberate deviation (design §2, U249).
            let typed = SpawnChanges::retype(spawn);
            // A spawn whose start is not Jagex's spawn tile starts, and respawns, on Jagex's, its box moved with it,
            // a deliberate deviation (design §2, U248).
            let moved = SpawnTiles::r#move(&typed);
            let still = StillSpawns::still(spawn);
            let loc = if still {
                // A spawn whose NPC Jagex's recordings show never stepping stands on its start, its box that tile
                // alone, a deliberate deviation (design §2, U245).
                StillSpawns::pin(&moved)
            } else {
                // A spawn on the tile of a 2001 spawn of its type roams Jagex's square of its type's radius, as does
                // a spawn of a 2001 type off such a tile, around its own start, as the recordings show,
                // a deliberate deviation (design §2, U241, U247); a spawn of a
                // type 2001 lacked whose NPCs keep a hard-edged range in the recordings roams its start plus or
                // minus the radius that range fits, a deliberate deviation (design §2, U250).
                Wander2001::r#box(&moved)
            };
            let id = self.make_npc(i as i32, loc);
            // Whether the square replaced the spawn's own box: the square has a radius.
            self.npc_mut(id).wander2001 = !still && Wander2001::square_radius(&moved) >= 0;
            self.npcs[i] = Some(id);
            if SpawnChanges::none(spawn) {
                let n = self.npc_mut(id);
                n.mob.killed = true;
                n.mob.removed = true;
                n.respawning = true;
                continue;
            }
            self.regions.moved(&mut self.npc_arena, id);
        }
        // Jagex's spawns the data lacks, after every one of the data's so that no index moves,
        // a deliberate deviation (design §2, U249).
        let added = SpawnChanges::added();
        for (k, spawn) in added.iter().enumerate() {
            let loc = Wander2001::r#box(spawn);
            let id = self.make_npc((spawns.len() + k) as i32, loc);
            self.npc_mut(id).wander2001 = Wander2001::square_radius(spawn) >= 0;
            self.npcs[spawns.len() + k] = Some(id);
            self.regions.moved(&mut self.npc_arena, id);
        }
        self.npc_count = spawns.len() + added.len();
        for item in &image.spawns.ground_items {
            self.spawn_item(*item);
        }
        Ok(())
    }

    fn make_npc(&mut self, index: i32, loc: NpcLoc) -> NpcId {
        let def = self.image.definitions.npc(loc.id).expect("a spawn of a type the image defines");
        self.npc_arena.push(Npc::new(index, loc, def, &self.skills.min_levels));
        NpcId(self.npc_arena.len() as u32 - 1)
    }

    /// `new GroundItem(world, loc)` (GroundItem.java:76-82): no owner, no removal event (World.java:645-650).
    fn spawn_item(&mut self, loc: ItemLoc) {
        let g =
            self.ground.make(GroundItem::new(loc.id, loc.amount, false, 0, self.game_time(), loc.x, loc.y, Some(loc)));
        self.ground.add(g);
        self.regions.add_item(&mut self.ground, g);
    }

    /// `World.getNpc(id, minX, maxX, minY, maxY)` (World.java:212-221): the first NPC by index
    /// (EntityList.java:101-107) of that id within the box, not removed and not respawning, or none. A box within
    /// the world and over at most four regions is answered from their lists: a registered NPC that is not removed
    /// stands in its tile's region, every move going through [`Regions::moved`], and the regions may also hold an
    /// NPC made and never registered, which the index's slot tells apart.
    pub fn first_npc(&self, id: i32, min_x: i32, max_x: i32, min_y: i32, max_y: i32) -> Option<NpcId> {
        if min_x >= 0
            && min_y >= 0
            && max_x < world_area::WIDTH
            && max_y < world_area::HEIGHT
            && min_x <= max_x
            && min_y <= max_y
        {
            let size = world_area::REGION_SIZE;
            let (rx0, rx1, ry0, ry1) = (min_x / size, max_x / size, min_y / size, max_y / size);
            if (rx1 - rx0 + 1) * (ry1 - ry0 + 1) <= 4 {
                let mut first: Option<NpcId> = None;
                for rx in rx0..=rx1 {
                    for ry in ry0..=ry1 {
                        let mut at = self.regions.first_npc(regions::region_at(rx, ry));
                        while let Some(nid) = at {
                            let n = self.npc(nid);
                            if n.id == id
                                && n.mob.x >= min_x
                                && n.mob.x <= max_x
                                && n.mob.y >= min_y
                                && n.mob.y <= max_y
                                && !n.mob.removed
                                && !n.respawning
                                && n.index >= 0
                                && (n.index as usize) < self.npc_count
                                && self.npcs[n.index as usize] == Some(nid)
                                && first.is_none_or(|f| n.index < self.npc(f).index)
                            {
                                first = Some(nid);
                            }
                            at = n.region_next();
                        }
                    }
                }
                if self.check_npc_lookups {
                    let scan = self.scan_npc(id, min_x, max_x, min_y, max_y);
                    assert!(
                        first == scan,
                        "the regions' first NPC {id} in {min_x}..{max_x}, {min_y}..{max_y} is {first:?}, the scan's {scan:?}"
                    );
                }
                return first;
            }
        }
        self.scan_npc(id, min_x, max_x, min_y, max_y)
    }

    fn scan_npc(&self, id: i32, min_x: i32, max_x: i32, min_y: i32, max_y: i32) -> Option<NpcId> {
        self.npcs[..self.npc_count].iter().flatten().copied().find(|&nid| {
            let n = self.npc(nid);
            n.id == id
                && n.mob.x >= min_x
                && n.mob.x <= max_x
                && n.mob.y >= min_y
                && n.mob.y <= max_y
                && !n.mob.removed
                && !n.respawning
        })
    }

    /// Upstream's `World.unregisterNpc`: out of the list and its region, removed (World.java:853-858). The list's
    /// `remove` sets its index to -1 (EntityList.java:116-120), which whatever still holds it reads: the player it
    /// was fighting, as its opponent, until the "Remove Combat Event" clears that.
    pub fn unregister_npc(&mut self, id: NpcId) -> Result<(), Fault> {
        self.regions.remove(&mut self.npc_arena, id);
        let n = self.npc_mut(id);
        n.mob.removed = true;
        let index = n.index;
        if index < 0 {
            return Err(Fault::index_out_of_bounds(format!("Index {index} out of bounds for length {NPC_CAPACITY}")));
        }
        self.npcs[index as usize] = None;
        self.npc_mut(id).index = -1;
        Ok(())
    }

    /// The ticks before `n`'s "Respawn NPC" event runs; -1 for an NPC not waiting to respawn.
    pub fn respawn_ticks(&self, n: NpcId) -> i64 {
        self.respawns.get(&n).and_then(|e| self.events.ticks_before_run(*e)).unwrap_or(-1)
    }

    /// `n`'s "Respawn NPC" event run now, out of its turn, and stopped; false for an NPC not waiting to respawn.
    pub fn respawn_now(&mut self, n: NpcId) -> Result<bool, Fault> {
        let Some(&e) = self.respawns.get(&n) else { return Ok(false) };
        self.stop_event(e);
        self.respawn(n)?;
        Ok(true)
    }

    /// `Mob.resetCombatEvent` (Mob.java:824-828).
    pub fn reset_combat(&mut self, m: MobRef) -> Result<(), Fault> {
        crate::combat::reset_combat_event(self, m)
    }

    /// `Npc.remove` (Npc.java:817-863): killed, its combat ended on an event, then either out of its region until
    /// the "Respawn NPC" event puts it back at its start, or unregistered at its next turn in the NPC phase. A
    /// second call on a respawning NPC finds it removed and schedules nothing more.
    pub fn remove_npc(&mut self, id: NpcId) -> Result<(), Fault> {
        self.npc_mut(id).mob.killed = true;
        if self.config.game.based_config_data > 18 {
            // "Remove Combat Event": the combat reset on the next event pass (Npc.java:825-833).
            self.add_event(WorldEvent::of("Remove Combat Event", 0, move |w: &mut GameWorld| {
                w.reset_combat(MobRef::Npc(id))
            }));
        } else {
            self.reset_combat(MobRef::Npc(id))?;
        }
        self.set_last_opponent(MobRef::Npc(id), None);
        let respawn_time = self.npc_def(id).respawn_time;
        let n = self.npc(id);
        if !n.mob.removed && n.should_respawn && respawn_time > 0 {
            let npc_id = n.id;
            self.regions.remove(&mut self.npc_arena, id);
            let n = self.npc_mut(id);
            n.mob.removed = true;
            n.respawning = true;
            let multiplier = self.config.game.npc_respawn_multiplier;
            let ms = self.scaled_game_ms((f64::from(respawn_time) * multiplier * 1000.0) as i64);
            // A DelayedEvent's milliseconds, as ticks rounded up.
            let mut ticks = i64::from((ms as f64 / f64::from(self.game_tick)).ceil() as i32);
            // On a world at Jagex's tick a type the recordings give Jagex's ticks stays away that many, cut by the
            // world's players at the kill, then npc_respawn_multiplier of that rounded down, at least a tick,
            // a deliberate deviation (design §2, U242). The event's ticks are the ticks from the removal's update to
            // the return's.
            let jagex = if self.duration_tick == JAGEX_TICK { jagex_respawns::base(npc_id, respawn_time) } else { -1 };
            if jagex > 0 {
                let cut = jagex_respawns::by_population(jagex, self.player_count, self.respawn_population);
                ticks = 1.max((f64::from(cut) * multiplier) as i64);
            }
            let back = self.events.make(WorldEvent::of("Respawn NPC", ticks, move |w: &mut GameWorld| w.respawn(id)));
            if let Some(old) = self.respawns.insert(id, back) {
                self.events.release(old);
            }
            self.add_made_event(back);
        } else if !n.should_respawn {
            self.npc_mut(id).unregistering = true;
        }
        Ok(())
    }

    /// The "Respawn NPC" event (Npc.java:840-860): back in the world at its start tile as a teleport, facing north,
    /// its combat timer four ticks back so an aggressive NPC waits a tick, its stats full and its damagers
    /// forgotten. It goes back into the region it died in first, which the teleport leaves, so it ends last in its
    /// start region.
    fn respawn(&mut self, id: NpcId) -> Result<(), Fault> {
        if let Some(e) = self.respawns.remove(&id) {
            self.events.release(e);
        }
        let now = self.game_time();
        let game_tick = i64::from(self.game_tick);
        let n = self.npc_mut(id);
        n.mob.killed = false;
        n.mob.removed = false;
        n.mob.x = n.loc.start_x;
        n.mob.y = n.loc.start_y;
        n.mob.teleporting = true;
        self.regions.moved(&mut self.npc_arena, id);
        let n = self.npc_mut(id);
        n.mob.face(n.loc.start_x, n.loc.start_y - 1);
        n.mob.combat_timer = now - game_tick * 4;
        n.respawning = false;
        // Skills.normalize over every skill (Npc.java:852, Skills.java:356-366): one the definition does not set
        // falls to 0.
        n.level.copy_from_slice(&n.max_level);
        // tryResyncHitEvent on a respawn (Npc.java:854). An NPC unregistered while it waited has no index, and the
        // restoration's arrays throw at -1: the respawn ends there, its damagers kept.
        let index = n.index;
        if let Some(restore) = &mut self.stat_restore {
            if index < 0 {
                return Err(Fault::index_out_of_bounds(format!(
                    "Index {index} out of bounds for length {NPC_CAPACITY}"
                )));
            }
            restore.respawned(&self.npc_arena[id.0 as usize], now);
        }
        let n = self.npc_mut(id);
        n.mage_damagers.clear();
        n.range_damagers.clear();
        n.combat_damagers.clear();
        Ok(())
    }

    /// `AuditLog.number()`: the next number of this world's own.
    pub fn audit_number(&mut self) -> i64 {
        self.audit_numbers += 1;
        self.audit_numbers
    }

    /// `AuditLog.number(GroundItem)`: the ground item's number, given at its first asking.
    pub fn audit_number_of(&mut self, g: ItemId) -> i64 {
        if self.ground.get(g).number == 0 {
            let number = self.audit_number();
            self.ground.get_mut(g).number = number;
        }
        self.ground.get(g).number
    }

    /// `AuditLog.side` of `p` at the current save pass: one side of a hand-over, `amount` what its container gained.
    #[allow(clippy::too_many_arguments)]
    pub fn audit_side(
        &mut self,
        p: PlayerId,
        container: u8,
        item: i32,
        noted: bool,
        amount: i64,
        cause: impl Into<crate::audit::audit_log::Cause>,
        pair: i64,
    ) {
        let pass = self.save_pass;
        self.audit.side(self.players.get(p.0), pass, container, item, noted, amount, cause, pair);
    }

    /// `Packets.inbound`: `f` into the world's inbound log, where it keeps one (Packets.java:359-364).
    pub fn inbound_packet(&mut self, p: PlayerId, f: &crate::net::Frame, flags: i32) {
        if self.inbound.is_none() {
            return;
        }
        let (tick, wall) = (self.tick, self.wall_time());
        let player = self.players.get(p.0);
        let (index, id) = (player.index, player.database_id());
        if let Some(log) = &mut self.inbound {
            log.packet(tick, wall, index, id, f.opcode, flags, &f.payload, i64::from(f.length));
        }
    }

    /// `InboundLog.player` of `p` at its index, where the world keeps an inbound log.
    pub fn inbound_player(&mut self, p: PlayerId) {
        if self.inbound.is_none() {
            return;
        }
        let (tick, wall) = (self.tick, self.wall_time());
        let player = self.players.get(p.0);
        let (index, id, family) = (player.index, player.database_id(), player.profile.family.ordinal() as i32);
        let name = player.username.clone();
        if let Some(log) = &mut self.inbound {
            log.player(tick, wall, index, id, &name, family);
        }
    }

    /// `InboundLog.session` of `p`'s session `ordinal`, attached beside another or let go of while another stays.
    pub fn inbound_session(&mut self, p: PlayerId, attached: bool, ordinal: i64) {
        if self.inbound.is_none() {
            return;
        }
        let (tick, wall) = (self.tick, self.wall_time());
        let player = self.players.get(p.0);
        let (index, id) = (player.index, player.database_id());
        if let Some(log) = &mut self.inbound {
            log.session(tick, wall, index, id, attached, ordinal);
        }
    }

    /// `AuditLog.moved` of `p` at the current save pass: a container of its changed by `amount`.
    pub fn audit_moved(&mut self, p: PlayerId, container: u8, item: i32, noted: bool, amount: i64) {
        if !self.audit.movements() {
            return;
        }
        let pass = self.save_pass;
        self.audit.moved(self.players.get(p.0), pass, container, item, noted, amount);
    }

    /// `g` left `from`'s pack, for `cause` as the audit log names it: whoever else takes it before `from` is saved
    /// without it is linked to it (GameWorld.java:95-104).
    pub fn left(&mut self, g: ItemId, from: PlayerId, cause: &'static str) -> ItemId {
        let source = self.player(from).source.clone();
        let pass = self.save_pass;
        self.player_mut(from).left_pass = pass;
        let item = self.ground.get_mut(g);
        item.from = Some(source);
        item.left_at = pass;
        let (id, noted, amount) = (item.id, item.noted, item.amount);
        let pair = self.audit_number_of(g);
        self.audit_side(from, crate::audit::audit_log::INVENTORY, id, noted, -i64::from(amount), cause, pair);
        g
    }

    /// `taker` took `g`: linked to the player it left, unless that player is saved without it since or gone with its
    /// final save answered. One out of the world whose final save is not yet answered (`departing`) is linked too,
    /// so the take is stored no sooner than its final row. A player gone from the world is never the taker.
    pub fn took(&mut self, taker: PlayerId, g: ItemId) {
        let item = self.ground.get(g);
        let Some(source) = item.from.clone() else { return };
        let (id, noted, amount, left_at) = (item.id, item.noted, item.amount, item.left_at);
        let from = source.player();
        if let Some(from) = from
            && from != taker
        {
            let giver = self.player(from);
            if (!giver.mob.removed || giver.departing) && giver.committed_pass < left_at {
                self.link(taker, from);
            }
        }
        let pair = self.audit_number_of(g);
        self.audit_side(
            taker,
            crate::audit::audit_log::INVENTORY,
            id,
            noted,
            i64::from(amount),
            crate::audit::audit_log::TAKE,
            pair,
        );
        if from != Some(taker) {
            self.handed_over(
                source.database_id(),
                taker,
                id,
                noted,
                i64::from(amount),
                crate::audit::audit_log::TAKE,
                pair,
            );
        }
    }

    /// `taker` holds what the character `giver` gave: the store keeps a row of it with `taker`'s next save, in that
    /// save's transaction, so the row is stored exactly when the gain is.
    /// A deliberate deviation (design §2, D-handover-rows).
    #[allow(clippy::too_many_arguments)]
    pub fn handed_over(
        &mut self,
        giver: i64,
        taker: PlayerId,
        item: i32,
        noted: bool,
        amount: i64,
        cause: &str,
        pair: i64,
    ) {
        let (pass, time_ms) = (self.save_pass, self.wall_time());
        let player = self.player_mut(taker);
        let taker = player.database_id();
        player.handovers.push(crate::persist::handover::Handover {
            pass,
            pair,
            giver,
            taker,
            item,
            noted,
            amount,
            cause: cause.to_string(),
            time_ms,
        });
    }

    /// `giver` handed `taker` the item: both sides' lines in the audit log under `pair`, and the store's row
    /// (GameWorld.java:139-145).
    #[allow(clippy::too_many_arguments)]
    pub fn passed(
        &mut self,
        giver: PlayerId,
        taker: PlayerId,
        item: i32,
        noted: bool,
        amount: i64,
        cause: &str,
        pair: i64,
    ) {
        self.audit_side(
            giver,
            crate::audit::audit_log::INVENTORY,
            item,
            noted,
            amount.wrapping_neg(),
            cause.to_string(),
            pair,
        );
        self.audit_side(taker, crate::audit::audit_log::INVENTORY, item, noted, amount, cause.to_string(), pair);
        let giver = self.player(giver).database_id();
        self.handed_over(giver, taker, item, noted, amount, cause, pair);
    }

    /// `new GroundItem(world, loc)` made after boot (GroundItem.java:76-82): nobody's, in its region from its making
    /// unless `restrict_item_id` keeps it out (:96-101). Taken, it respawns as the boot's spawns do.
    pub fn place_spawn(&mut self, loc: ItemLoc) -> ItemId {
        let g =
            self.ground.make(GroundItem::new(loc.id, loc.amount, false, 0, self.game_time(), loc.x, loc.y, Some(loc)));
        if self.restrict_allows(loc.id) {
            self.ground.add(g);
            self.regions.add_item(&mut self.ground, g);
        }
        g
    }

    /// `World.registerItem(i, delay)` for a drop (World.java:645-658): a `SingleEvent` takes it away. The event
    /// holds the item until it has run.
    pub fn register_item(&mut self, g: ItemId, removal_ticks: i64) {
        self.ground.hold(g);
        self.add_event(WorldEvent::of("Register Item", removal_ticks, move |w: &mut GameWorld| {
            w.unregister_item(g);
            w.ground.release(g);
            Ok(())
        }));
    }

    /// `World.unregisterItem`, `GroundItem.remove` (GroundItem.java:132-145): a world spawn taken the first time
    /// comes back as a new item after its respawn time, in seconds of wall time, which no tick length scales.
    pub fn unregister_item(&mut self, g: ItemId) {
        let item = self.ground.get(g);
        if !self.restrict_allows(item.id) {
            return;
        }
        if !item.removed {
            if let Some(loc) = item.loc
                && loc.respawn_time > 0
            {
                let ticks = self.item_respawn_ticks(&loc);
                self.add_event(WorldEvent::of("Respawn Ground Item", ticks, move |w: &mut GameWorld| {
                    w.spawn_item(loc);
                    Ok(())
                }));
            }
            self.ground.remove(g);
            self.regions.remove_item(&mut self.ground, g);
        }
        self.ground.get_mut(g).removed = true;
    }

    /// The ticks a taken world spawn stays gone, from the tick it is gone to the tick it shows again. On a world
    /// whose durations are on Jagex's 640 ms tick, a spawn of Jagex's 2001 map stays gone its class in fifths of a
    /// tick, cut by the world's players at the take, class × (N − players) / (5 × N) rounded down once, the players
    /// counted up to N / 2, N the world's respawn_population, a deliberate deviation (design §2, U239). Every other
    /// spawn and world keeps the GroundItems.json seconds as a DelayedEvent's ms, rounded up to whole ticks.
    /// Either is then item_respawn_percent of itself, rounded down, the 2001 class's at least a tick.
    pub fn item_respawn_ticks(&self, loc: &ItemLoc) -> i64 {
        let raw = if self.duration_tick == JAGEX_TICK {
            jagex_item_respawns().get(&spawn_key(loc.x, loc.y, loc.id))
        } else {
            None
        };
        if let Some(&raw) = raw {
            let n = i64::from(self.respawn_population);
            let ticks = if n == 0 {
                i64::from(raw / 5)
            } else {
                i64::from(raw) * (n - i64::from(self.player_count).min(n / 2)) / (5 * n)
            };
            return 1.max(ticks * i64::from(self.item_respawn_percent) / 100);
        }
        (f64::from(loc.respawn_time) * 1000.0 * f64::from(self.item_respawn_percent)
            / 100.0
            / f64::from(self.game_tick))
        .ceil() as i64
    }

    /// `restrict_item_id`: a non-negative value keeps items above it out of the world (GroundItem.java:96-101).
    fn restrict_allows(&self, id: i32) -> bool {
        let restrict = self.config.game.restrict_item_id;
        restrict <= -1 || id <= restrict
    }

    /// `new Npc(world, loc)` (Npc.java:108-141): placed as a teleport, its stats from the definition, out of the
    /// world's list until [`GameWorld::add_npc`]. Its index is `Entity.index`'s default, 0 (Entity.java:20), and it
    /// is already in its region (`setLocation` through `updateRegion`, Npc.java:129, Entity.java:127-130, :42-52):
    /// one never registered stays there, and every view in range shows it, teleporting (no tick's cleanup reaches
    /// it, GameStateUpdater.java:1285-1291), so it is sent as removed and added again each tick (:210-224,
    /// :236-270).
    pub fn new_npc(&mut self, loc: NpcLoc) -> NpcId {
        let id = self.make_npc(0, loc);
        self.regions.moved(&mut self.npc_arena, id);
        id
    }

    /// `new Npc(world, loc)` then `World.registerNpc`.
    pub fn register_npc(&mut self, loc: NpcLoc) -> Result<NpcId, Fault> {
        let id = self.new_npc(loc);
        self.add_npc(id)
    }

    /// `World.registerNpc` (World.java:660-670): the lowest free index (`EntityList.add`). Its region is the one its
    /// construction put it in.
    pub fn add_npc(&mut self, id: NpcId) -> Result<NpcId, Fault> {
        let Some(index) = self.npcs.iter().position(Option::is_none) else {
            return Err(Fault::illegal_state(format!("Attempt to add entity would exceed capacity of {NPC_CAPACITY}")));
        };
        self.npc_mut(id).index = index as i32;
        self.npcs[index] = Some(id);
        self.npc_count = self.npc_count.max(index + 1);
        let n = self.npc(id);
        if n.region() < 0 && !n.mob.removed {
            self.regions.moved(&mut self.npc_arena, id);
        }
        // What an NPC registered after boot also needs: its stat restoration (Npc.java:140).
        let now = self.game_time();
        if let Some(restore) = &mut self.stat_restore {
            restore.spawned(index, now);
        }
        Ok(id)
    }

    /// Whether a player stands on the tile, as an NPC's path sees it (`Region.getPlayer`).
    pub fn player_at(&self, x: i32, y: i32) -> bool {
        self.regions.player_at(&self.players, x, y).is_some()
    }

    pub fn log(&self, line: &str) {
        self.log.line(&format!("[{}] tick {}: {}", self.config.game.server_name, self.tick, line));
    }

    /// A line as it is, with no tick before it: the server log's own (`ServerLog.line`).
    pub fn log_line(&self, line: &str) {
        self.log.line(line);
    }

    /// A line of an exception the engine caught and went on from.
    pub fn engine_exception(&self, line: &str) {
        self.metrics.engine_exception();
        self.log(line);
    }

    pub fn tick(&self) -> i64 {
        self.tick
    }

    /// The tick's end: the count moves on, and the arenas take back what nothing holds ([`super::arena`]).
    pub fn advance_tick(&mut self) {
        self.tick += 1;
        if let Some(b) = &self.bot_transport {
            b.at_tick(self.tick);
        }
        self.sweep();
    }

    /// [`Arena::sweep`] of the players and the ground items, once the events their makers let go of have let go of
    /// what they held, and the events out of the store of the players they were made for. What the sleep and the content keep of a player taken
    /// back, which Java's player object holds and the collector takes with it, goes with it here; the server forgets
    /// its own from [`GameWorld::taken_back`].
    pub fn sweep(&mut self) {
        self.makers_gone();
        for p in self.events.let_go() {
            self.release_player(p);
        }
        let from = self.taken_back.len();
        let taken = &mut self.taken_back;
        self.players.sweep_with(|s| taken.push(PlayerId(s)));
        self.ground.sweep();
        for &p in &self.taken_back[from..] {
            if let Some(sleep) = &self.sleep {
                sleep.forget(p);
            }
            self.content.taken_back(p);
        }
    }

    /// The live driver's skip: the tick count past ticks that never run, and the game time with it.
    pub fn skip_ticks(&mut self, ticks: i64) {
        self.tick += ticks;
        self.skipped += ticks;
    }

    /// The ticks that have run: the tick count less the ticks skipped.
    pub fn ticks_run(&self) -> i64 {
        self.tick - self.skipped
    }

    /// The game time, for time elapsed within this world: a tick's length a tick from `GameClock.GAME_EPOCH`
    /// (reference Server.java:1481-1485 under lockstep).
    pub fn game_time(&self) -> i64 {
        self.clock.game(self.tick)
    }

    /// The wall time, epoch ms, for what time it is and for every time stored, sent, or read after a session ends.
    pub fn wall_time(&self) -> i64 {
        self.clock.wall(self.tick)
    }

    /// A duration in game ms, as many ticks long as at [`GameWorld::duration_tick`] (`ServerConfiguration`'s
    /// scaling).
    pub fn scaled_game_ms(&self, ms: i64) -> i64 {
        ms * i64::from(self.game_tick) / i64::from(self.duration_tick)
    }

    /// `::reloadworld`'s `WorldLoader.loadWorld`, built with its collision kept, a
    /// deliberate deviation (design §2, U120): every tile back to `map_only`, the map's, then every scenery and
    /// boundary in the world writing its collision as its registration does. No player or NPC
    /// is moved.
    pub fn reload_landscape(&mut self, map_only: Arc<Landscape>) -> Result<(), Fault> {
        self.collision.rebase(map_only);
        self.scenery_parts().collide_all()
    }

    /// `TileValue.traversalMask`; a tile outside the world is upstream's null tile.
    pub fn traversal_mask(&self, x: i32, y: i32) -> Result<i32, Fault> {
        if !world_area::within_world(x, y) {
            return Err(super::scenery_changes::outside_world(x, y));
        }
        Ok(self.collision.traversal_mask(x, y))
    }
}

fn spawn_key(x: i32, y: i32, id: i32) -> i64 {
    (i64::from(x) << 40) | (i64::from(y) << 20) | i64::from(id)
}

/// Each 2001 spawn's class by its tile and item (jagex-ground-item-respawns.tsv, beside the Java class).
fn jagex_item_respawns() -> &'static HashMap<i64, i32> {
    static TABLE: OnceLock<HashMap<i64, i32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../server/src/main/resources/fastrsc/server/model/jagex-ground-item-respawns.tsv"
        ));
        let mut m = HashMap::new();
        for line in text.split('\n') {
            if fastrsc_java::string::is_blank(line) || line.starts_with('#') {
                continue;
            }
            let c: Vec<&str> = line.split('\t').collect();
            let int = |s: &str| s.parse::<i32>().expect("a number in the respawn table");
            m.insert(spawn_key(int(c[0]), int(c[1]), int(c[2])), int(c[3]));
        }
        m
    })
}

impl crate::net::packet_filter::World for GameWorld {
    fn game_time(&self) -> i64 {
        GameWorld::game_time(self)
    }

    fn wall_time(&self) -> i64 {
        GameWorld::wall_time(self)
    }

    fn line(&self, s: &str) {
        self.log_line(s);
    }

    fn max_connections_per_ip(&self) -> i32 {
        self.max_connections_per_ip
    }

    fn max_connections_per_second(&self) -> i32 {
        self.max_connections_per_second
    }
}

/// Why a reload of the world's WebSocket certificate failed, as `Tls.reloadNow` throws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TlsReload {
    /// No WebSocket port of the world's own listens (`clock.tls` null).
    NotListening,
    /// `CertificateExpiredException`.
    Expired(String),
    /// `CertificateNotYetValidException`.
    NotYetValid(String),
    /// Any other: an `IOException` or a `GeneralSecurityException`.
    Failed(String),
}

/// A reading of the world's map files ([`GameWorld::map_reader`]).
pub type MapReader = Box<dyn Fn(&GameWorld) -> Result<Landscape, String>>;
