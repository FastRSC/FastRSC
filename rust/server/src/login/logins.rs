//! The login executor (LoginExecutor.java): its passes take the saves, then the logins and registrations, each batch
//! in a seeded order; a successful login is loaded and its join held for the tick that starts next. The game thread
//! runs every pass and every decision; the store, bcrypt and RSA work go through the hand-off. In lockstep and test
//! mode the pass waits for each, so loads and saves land at the tick boundary (reference
//! LoginExecutor.runBetweenTicks). Live, its requests go one at a time, each once the one before it is answered, as
//! upstream's one login thread takes them (LoginExecutor.java:84), and the store and the hashing run off the game
//! thread meanwhile.
//!
//! Not built, each refusing where it is reached: the saves of players linked by a hand-over (joints), an auction house
//! operation or a staff edit. A login's read is asked at its turn, never ahead of it.

use super::authentic_register_request::AuthenticRegisterRequest;
use super::fence::Fence;
use super::generic_request::{GenericRequest, Kind as GenericKind};
use super::login_request::LoginRequest;
use super::passwords;
use super::pre_login::PreLogin;
use super::register_request::{self, RegisterRequest};
use super::skill_table::SkillTable;
use crate::countdown::Countdown;
use crate::fault::{Fault, Kind};
use crate::game_server::GameServer;
use crate::handoff::Handoff;
use crate::model::player::Player;
use crate::model::player::item::Item;
use crate::model::player::player::UserFlags;
use crate::model::player::player::{BANK_PRESETS, EQUIPMENT_SLOTS, INVENTORY_SIZE};
use crate::model::player::player_cache::CacheValue;
use crate::model::{GameWorld, PlayerId};
use crate::net::Frame;
use crate::net::packet_filter::NO_ACCOUNT;
use crate::persist::character_row::{CharacterRow, RowRef, Slot};
use crate::persist::character_store::{CharacterStore, ForLogin, LoginData};
use crate::persist::completion::Completion;
use crate::persist::errors::StoreError;
use crate::persist::new_character::NewCharacter;
use crate::player::{look, xp};
use crate::protocol::client_profile::{ClientProfile, Family, VersionGate};
use crate::rng::purpose;
use fastrsc_addresses::client_addresses::{self, ClientAddresses, Standing};
use fastrsc_prelogin::frame_reader::Client;
use fastrsc_prelogin::rsa::RsaKeys;
use fastrsc_prelogin::usernames::{sanitize, username_to_hash};
use fastrsc_prelogin::{codes, login as blocks};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// `LoginResponse` codes (LoginResponse.java).
pub const INVALID_CREDENTIALS: i32 = 3;
pub const ACCOUNT_LOGGEDIN: i32 = 4;
pub const CLIENT_UPDATED: i32 = 5;
pub const IP_IN_USE: i32 = 6;
pub const SERVER_REJECT: i32 = 8;
pub const LOGIN_ATTEMPTS_EXCEEDED: i32 = 7;
pub const ACCOUNT_TEMP_DISABLED: i32 = 11;
pub const ACCOUNT_PERM_DISABLED: i32 = 12;
pub const WORLD_IS_FULL: i32 = 14;
pub const LOGINSERVER_OFFLINE: i32 = 16;
pub const WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS: i32 = 24;
pub const RECONNECT_SUCCESSFUL: i32 = 1;
const USER: i32 = 10;
/// `RegisterLoginResponse.UNSUCCESSFUL`, also what a login of 93 to 204 is sent for a code it does not know.
pub const REGISTER_UNSUCCESSFUL: i32 = 100;
/// `RegisterLoginResponse.USERNAME_TAKEN_DISALLOWED`.
pub const USERNAME_TAKEN_DISALLOWED: i32 = 13;
/// `RegisterLoginResponse.REGISTER_SUCCESSFUL`, which no login is answered.
pub const REGISTER_SUCCESSFUL: i32 = 2;
/// `validateLogin`'s database failure, `LOGIN_UNSUCCESSFUL` (LoginRequest.java:281-284): what a login whose
/// character cannot be loaded is answered.
pub const LOGIN_UNSUCCESSFUL: i32 = 0;
/// `OpcodeIn.LOGIN`, `REGISTER_ACCOUNT` and `RELOGIN`'s opcodes (ReverseOpcodeLookup.java:13-19).
const LOGIN: i32 = 0;
const REGISTER_ACCOUNT: i32 = 2;
const RELOGIN: i32 = 19;
/// `OpcodeIn.FORGOT_PASSWORD` and `RECOVERY_ATTEMPT` before a login (ReverseOpcodeLookup.java:16-17).
const FORGOT_PASSWORD: i32 = 4;
const RECOVERY_ATTEMPT: i32 = 8;
/// By group id (LoginResponse.java:53).
pub const LOGIN_SUCCESSFUL: [i32; 12] = [87, 86, 83, 82, 89, 89, 88, 88, 85, 84, 64, 89];
/// `PreferredLanguage`'s locale names (PreferredLanguage.java:6-15).
const LOCALES: [&str; 9] = [
    "None",
    "en_UK_male",
    "en_UK_female",
    "en_UK_female_no_misgender",
    "en_UK_gender_neutral",
    "en_UK_male_proper",
    "en_UK_female_proper",
    "en_UK_female_no_misgender_proper",
    "en_UK_gender_neutral_proper",
];
const OWNER: i32 = 0;
const ADMIN: i32 = 1;
/// A privacy setting's cache key per setting (PlayerSettings.java:23-26).
const BLOCK_ALL_CACHES: [&str; 4] =
    ["setting_block_all_chat", "setting_block_all_private", "setting_block_all_trade", "setting_block_all_duel"];
/// `UsernameChangeType`: not renamed, inappropriate, released (UsernameChangeType.java:7-13).
pub const NOT_RENAMED: i32 = -1;
pub const INAPPROPRIATE: i32 = 1;
pub const RELEASED: i32 = 3;
/// How long a client waits for its login's answer: its socket's read timeout (Client_Base PacketHandler.java:150).
const CLIENT_TIMEOUT_MS: i32 = 30_000;
/// How far back the registration throttle counts: upstream's timeout of 1 "minutes"
/// (CharacterCreateRequest.java:181, :283) is made seconds (GameDatabase.java:404), and the query multiplies it by
/// 60 again (MySqlGameDatabase.java:485).
const REGISTRATION_WINDOW_SEC: i64 = 60 * 60;
const BCRYPT_WORK_FACTOR: i32 = 10;

/// A login that succeeded: the player to bring into the world, and the connection it came on.
pub struct Join {
    pub session: u32,
    pub player: PlayerId,
    pub row: RowRef,
    /// The login history's facts of the connection and the client, where the history is kept.
    pub client: Option<crate::persist::login_history::Client>,
    pub reconnect: bool,
}

/// A session attaching to its character's player at the next tick: its connection's session, the player, the login.
/// D-attach.
pub struct Attach {
    pub session: u32,
    pub player: PlayerId,
    pub login: Box<Login>,
}

/// `validate`'s mark for a login that attaches to its character's player here, no answer of the client's.
const ATTACH: i32 = -1;

/// What a pass works on beside the logins' own state: the world, the connections with the packet filter, and the
/// world's countdown.
pub struct Cx<'a> {
    pub world: &'a mut GameWorld,
    pub pre: &'a mut PreLogin,
    pub countdown: &'a Countdown,
}

/// A login with its connection's address as it was handed over, which outlives the connection.
pub struct Login {
    pub r: LoginRequest,
    pub host: String,
    /// Whether its connection came over WebSocket.
    pub web_socket: bool,
    /// Whether its connection is a bot channel's ([`crate::net::Connection::bot_channel`]).
    pub bot_channel: bool,
    /// Whether its connection is a trusted hosted seat's ([`crate::net::Connection::trusted`]); a hosted-family
    /// channel's login is a bot channel's (D-hosted-family).
    pub hosted: bool,
    /// Whether its connection is a browser link's channel ([`crate::net::Connection::browser_channel`]).
    pub browser: bool,
    /// Whether its connection is a map control's ([`crate::net::Connection::map_channel`]).
    pub map: bool,
    /// A direct login back in the lane after waiting on a map control's player of its character: its wait.
    retrying: Option<Yield>,
}

/// How long a direct login waits for a map control's player to leave before it is answered as already logged in
/// (`Logins.YIELD_MS`).
pub const YIELD_MS: i64 = 10_000;

const YIELD_NANOS: i64 = YIELD_MS * 1_000_000;

/// A direct login's wait for a map control's player of its character to leave, here (`world` 0) or on another world:
/// tried again each pass until the character is free, then answered as it would have been (Logins.java:166-182).
/// A deliberate deviation (design §2, D-map-control).
struct Yield {
    since: i64,
    hash: i64,
    world: i32,
    asked: bool,
    late: bool,
}

/// A request of the executor's queue: a login or a registration.
pub enum Executor {
    Login(Box<Login>),
    Register(Box<RegisterRequest>, String),
    /// An authentic client's registration, and its connection's host.
    AuthenticRegister(Box<AuthenticRegisterRequest>, String),
    /// A generic request, which joins the lane alone ([`Logins::run_between_ticks`]).
    Generic(GenericRequest),
}

impl Executor {
    fn order_key(&self) -> String {
        match self {
            Executor::Login(l) => l.r.order_key(),
            Executor::Register(r, _) => r.order_key().to_string(),
            Executor::AuthenticRegister(r, _) => r.order_key().to_string(),
            Executor::Generic(g) => g.order_key().to_string(),
        }
    }

    fn arrival(&self) -> i64 {
        match self {
            Executor::Login(l) => l.r.arrival,
            Executor::Register(r, _) => r.arrival,
            Executor::AuthenticRegister(r, _) => r.arrival,
            Executor::Generic(g) => g.arrival,
        }
    }

    fn session(&self) -> u32 {
        match self {
            Executor::Login(l) => l.r.session,
            Executor::Register(r, _) => r.session,
            Executor::AuthenticRegister(r, _) => r.session,
            // A generic request never waits past a pass's cap, where this is read.
            Executor::Generic(g) => match g.kind {
                GenericKind::RecoveryAttempt { session, .. } => session,
                _ => u32::MAX,
            },
        }
    }
}

/// A save asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Save {
    pub player: PlayerId,
    pub logout: bool,
    pub arrival: i64,
    pub periodic: bool,
    /// Asked for by a hand-over's link alone, which writes the row and does nothing else to the player, a
    /// deliberate deviation (design §2, D-handovers-saved-together).
    pub linked: bool,
}

/// A login's read of its account and, for an account found, its password checked against it off the game thread,
/// or, `held_back`, left unchecked for the guesses that refused it.
struct Read {
    account: Option<ForLogin>,
    matches: bool,
    held_back: bool,
}

/// A test's fault at a named step of a player's lifecycle ([`Logins::lifecycle_fault`]).
pub type LifecycleFault = Box<dyn FnMut(&str) -> Result<(), Fault>>;

pub struct Logins {
    pub(super) store: Arc<dyn CharacterStore>,
    pub(super) handoff: Handoff<GameServer>,
    /// Where a live world's bcrypt checks and hashes run ([`GameServer::go_live`]); none while the game thread waits.
    hashing: Option<super::hashing::Hashing>,
    pub(super) skills: SkillTable,
    prayer_count: usize,
    auto_create: bool,
    auto_group: i32,
    auto_x: i32,
    auto_y: i32,
    pub(super) keys: Arc<RsaKeys>,
    /// Which addresses may log in and register (`ClientAddresses.standing`); any unless set.
    pub addresses: ClientAddresses,
    /// `password_logins`: whether a login may open an account by its game password. Off, a login opens one only on
    /// a bot channel (D-bot-transport), and anything else is answered as a wrong password,
    /// a deliberate deviation (design §2, D-password-logins). On unless set, as upstream.
    pub password_logins: bool,
    /// `account_recovery`: whether accounts keep recovery questions and contact details. Off, none is kept,
    /// a deliberate deviation (design §2, D-security-details-unkept), and no password is recovered,
    /// a deliberate deviation (design §2, D-no-recovery). On unless set, as upstream.
    pub account_recovery: bool,
    queued: Vec<Executor>,
    /// The generic requests asked for since the last pass (LoginExecutor.java:51-52).
    pub(super) generic: Vec<GenericRequest>,
    /// Each recovery attempt's connection, by its arrival, as the request holds its session.
    pub(super) recovery_peers: HashMap<i64, super::recovery::Peer>,
    /// Each security request asked for and not yet processed, by its arrival, as its asker holds it: the attribute
    /// whose `processed` the security settings' handler reads (`Packets.securityChangeAllowed`).
    pub(super) security_asked: HashMap<i64, std::rc::Rc<std::cell::RefCell<GenericRequest>>>,
    /// The logins and registrations past a pass's cap, oldest first, which the next passes take first.
    waiting: VecDeque<Executor>,
    held: Vec<Join>,
    /// Every account this world holds, from its login's answer to its release (docs/item-integrity.md §15.4).
    pub fence: Fence,
    /// The logins admitted under the cap, waiting for the one in flight, which `in_flight` marks.
    lane: VecDeque<Executor>,
    /// The direct logins waiting on a map control's player of their character (D-map-control).
    yielding: Vec<(Box<Login>, Yield)>,
    /// The map controls' players asked to leave for a direct login here, for the server to log out
    /// ([`Logins::take_yields`]): `Logins.yieldToLogin`.
    yields: Vec<PlayerId>,
    /// The players whose save, before their logout's, the store refused as another world holds their session, for the
    /// server to let go ([`Logins::take_lost`]): `Logins.onSessionLost`'s `sessionLost.accept(p, false)`.
    pub(super) lost: Vec<PlayerId>,
    in_flight: bool,
    draining: bool,
    /// Each store call's sequence number; by username hash, the last save's.
    pub(super) store_calls: i64,
    pub(super) last_save: HashMap<i64, i64>,
    /// By username hash, the last store call that wrote the account, or was answered after writing it: a read asked
    /// before it may not see what it wrote.
    pub(super) touched: HashMap<i64, i64>,
    processed_this_tick: i32,
    /// `token_joins_per_tick`: the logins a token alone opens (a bot channel's, a hosted seat's: no bcrypt runs for
    /// them) a tick admits, in a count of their own beside `max_logins_per_server_per_tick`, which then holds the
    /// password logins alone (docs/bot-transport.md §5.1), a deliberate deviation (design §2, D-bot-logins). It
    /// counts what their joins cost the game thread, in hosted seats' joins ([`Logins::token_join_cost`]).
    pub token_joins_per_tick: i32,
    /// What the token logins admitted this tick cost, in seats' joins.
    token_joins_this_tick: i32,
    /// `sessions_per_character`: how many sessions one character may have on the world at once, its first among
    /// them; 1 attaches none. A deliberate deviation (design §2, D-attach).
    pub sessions_per_character: i32,
    /// The sessions answered as attaching and not yet made, in the order answered (D-attach).
    attaching: Vec<Attach>,
    /// Saves the store refused for a reason other than an outage or a lost session, each to be asked again.
    pub(super) failed: Vec<Save>,
    /// The players whose save is failing, until one goes through.
    pub(super) failing: Vec<PlayerId>,
    pub(super) retry_failed_at: i64,
    /// The players whose save row could not be built, a programming bug: none of them is written again.
    pub(super) unwritable: Vec<PlayerId>,
    /// Whether a save row that cannot be built fails the world fast (`Logins.unbuildable`, GameServer.java:416): each
    /// such player kept for the server ([`Logins::take_unbuildable`]). Off, under the test capability, the pass
    /// throws it at once, as the world's fail-fast does there (GameServer.java:3736-3738).
    pub fails_fast: bool,
    /// The players whose save row could not be built since the server last took them, each with why.
    pub(super) unbuildable: Vec<(PlayerId, Fault)>,
    /// Whether the world has failed fast (`Logins.stopped`, GameServer.java:415): no more requests are run, no login
    /// answered.
    pub stopped: bool,
    /// A test's fault at a step of a player's lifecycle (`Logins.lifecycleFault`): a save's row (`save:row <name>`),
    /// a final row (`depart:snapshot <name>`), a stop's row (`save:stop <name>`).
    pub lifecycle_fault: LifecycleFault,
    /// The deployment's accounts' former names by lower-cased name, for a world on its own: what its own saves and
    /// registrations told it.
    former_names: HashMap<String, String>,
    /// Commits the store has yet to find durable, each to count as its player's at the pass that finds it so.
    pub(super) made_durable: Vec<(PlayerId, i64, Completion<()>, Vec<crate::persist::StaffEditDone>)>,
    pub(super) unreached: super::saves::Unreached,
    /// The saves `settle_linked` asks for, for the pass to take after its shuffle.
    pub(super) settling: Vec<Save>,
    /// Each player whose joint's saves the store has and has not yet answered, by that joint: it still goes with
    /// them.
    pub(super) joint_asked: HashMap<PlayerId, super::joint::JointId>,
    /// The groups of saves asked of the store so far: each group's number is its own.
    pub(super) group_count: i32,
    /// The realm the world is of (`WorldHost.realm`): its deployment's, "" for a world on its own.
    pub realm: String,
    /// `playersOnIp`: the count `max_players_per_ip` reads, a deployment's realm's (`WorldHost.playersPerIp`); none
    /// counts the world's own filter's.
    pub(crate) players_on_ip: Option<std::rc::Rc<std::cell::RefCell<Box<dyn crate::game_server::PlayersPerIp>>>>,
}

impl Logins {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        world: &GameWorld,
        store: Arc<dyn CharacterStore>,
        handoff: Handoff<GameServer>,
        keys: Arc<RsaKeys>,
        auto_create: bool,
        auto_group: i32,
        auto_x: i32,
        auto_y: i32,
    ) -> Logins {
        Logins {
            store,
            handoff,
            hashing: None,
            skills: SkillTable::of(&world.config),
            prayer_count: world.image.definitions.prayers.len(),
            auto_create,
            auto_group,
            auto_x,
            auto_y,
            keys,
            addresses: ClientAddresses::none(),
            password_logins: true,
            account_recovery: true,
            queued: Vec::new(),
            generic: Vec::new(),
            recovery_peers: HashMap::new(),
            security_asked: HashMap::new(),
            waiting: VecDeque::new(),
            held: Vec::new(),
            fence: Fence::new(),
            made_durable: Vec::new(),
            unreached: super::saves::Unreached::default(),
            settling: Vec::new(),
            joint_asked: HashMap::new(),
            group_count: 0,
            realm: String::new(),
            players_on_ip: None,
            lane: VecDeque::new(),
            yielding: Vec::new(),
            yields: Vec::new(),
            lost: Vec::new(),
            in_flight: false,
            draining: false,
            store_calls: 0,
            last_save: HashMap::new(),
            touched: HashMap::new(),
            processed_this_tick: 0,
            token_joins_per_tick: crate::settings::TOKEN_JOINS_PER_TICK,
            token_joins_this_tick: 0,
            sessions_per_character: 1,
            attaching: Vec::new(),
            failed: Vec::new(),
            failing: Vec::new(),
            retry_failed_at: 0,
            unwritable: Vec::new(),
            fails_fast: false,
            unbuildable: Vec::new(),
            stopped: false,
            lifecycle_fault: Box::new(|_| Ok(())),
            former_names: HashMap::new(),
        }
    }

    /// The world's store, which its host hands over once it is open.
    pub fn store_at(&mut self, store: Arc<dyn CharacterStore>) {
        self.store = store;
    }

    /// How the store's answers come back to the game thread.
    pub(crate) fn handoff(&self) -> &Handoff<GameServer> {
        &self.handoff
    }

    /// The live handoff in place of the boot's waiting one ([`GameServer::go_live`]).
    pub(crate) fn handoff_to(&mut self, handoff: Handoff<GameServer>, hashing: Option<super::hashing::Hashing>) {
        self.handoff = handoff;
        self.hashing = hashing;
    }

    pub fn store(&self) -> &Arc<dyn CharacterStore> {
        &self.store
    }

    /// Runs `k` on the game thread with the store's answer: here and now where the game thread waits for its work
    /// (lockstep, test mode), else once the answer has come through the world's inbox.
    pub(super) fn then<T: Send + 'static>(
        &mut self,
        cx: &mut Cx<'_>,
        work: Completion<T>,
        k: impl FnOnce(&mut Logins, &mut Cx<'_>, Result<T, StoreError>) -> Result<(), Fault> + Send + 'static,
    ) -> Result<(), Fault> {
        match &self.handoff {
            Handoff::Waiting { .. } => {
                let done = work.join();
                k(self, cx, done)
            }
            Handoff::Queued { inbox, .. } => {
                let inbox = inbox.clone();
                let cell = Arc::new(Mutex::new(Some(work)));
                let taken = cell.clone();
                let held = cell.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                held.as_ref().expect("put above").when_done(move || {
                    inbox(Box::new(move |server: &mut GameServer| {
                        let work = taken.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
                        let done = work.expect("taken once").join();
                        if let Err(e) = server.logins_continue(|logins, cx| k(logins, cx, done)) {
                            server.world.log_line(&format!("a login's continuation failed: {e}"));
                        }
                    }));
                });
                Ok(())
            }
        }
    }

    /// Runs CPU work (bcrypt, RSA) and then `k` on the game thread with its value: here and now where the game
    /// thread waits, else on a worker and through the world's inbox.
    pub(super) fn compute<T: Send + 'static>(
        &mut self,
        cx: &mut Cx<'_>,
        work: impl FnOnce() -> Result<T, Fault> + Send + 'static,
        k: impl FnOnce(&mut Logins, &mut Cx<'_>, Result<T, Fault>) -> Result<(), Fault> + Send + 'static,
    ) -> Result<(), Fault> {
        match &self.handoff {
            Handoff::Waiting { .. } => {
                let done = work();
                k(self, cx, done)
            }
            Handoff::Queued { inbox, .. } => {
                let inbox = inbox.clone();
                self.handoff.compute(work).when_complete(move |done| {
                    inbox(Box::new(move |server: &mut GameServer| {
                        if let Err(e) = server.logins_continue(|logins, cx| k(logins, cx, done)) {
                            server.world.log_line(&format!("a login's continuation failed: {e}"));
                        }
                    }));
                });
                Ok(())
            }
        }
    }

    /// [`Self::compute`] for a bcrypt check or hash; live, on the realm's bcrypt threads, held to the realm's bound:
    /// refused at once with [`super::hashing::busy`] while it is full.
    pub(super) fn hash<T: Send + 'static>(
        &mut self,
        cx: &mut Cx<'_>,
        work: impl FnOnce() -> Result<T, Fault> + Send + 'static,
        k: impl FnOnce(&mut Logins, &mut Cx<'_>, Result<T, Fault>) -> Result<(), Fault> + Send + 'static,
    ) -> Result<(), Fault> {
        let (Handoff::Queued { inbox, .. }, Some(hashing)) = (&self.handoff, &self.hashing) else {
            return self.compute(cx, work, k);
        };
        let Some(held) = hashing.bound.take() else { return k(self, cx, Err(super::hashing::busy())) };
        let inbox = inbox.clone();
        let (pending, completer) = crate::handoff::Pending::new();
        (hashing.threads)(Box::new(move || {
            let _held = held;
            completer.complete(work());
        }));
        pending.when_complete(move |done| {
            inbox(Box::new(move |server: &mut GameServer| {
                if let Err(e) = server.logins_continue(|logins, cx| k(logins, cx, done)) {
                    server.world.log_line(&format!("a login's continuation failed: {e}"));
                }
            }));
        });
        Ok(())
    }

    pub(super) fn write(cx: &mut Cx<'_>, session: u32, bytes: Vec<u8>) {
        if let Some(s) = cx.pre.session_mut(session) {
            s.connection.write(bytes);
        }
    }

    pub(super) fn close(cx: &mut Cx<'_>, session: u32) {
        if let Some(s) = cx.pre.session_mut(session) {
            s.connection.close();
        }
    }

    /// Whether the connection's read side has ended; one the pre-login pass has let go of has.
    pub fn closed(cx: &mut Cx<'_>, session: u32) -> bool {
        cx.pre.session_mut(session).is_none_or(|s| s.closed)
    }

    /// The login history's facts of the connection `r` came on and of its client, served as `profile` at `version`
    /// (Logins.java:3318-3332); a profile of none for a version of no family.
    fn client(
        &self,
        cx: &mut Cx<'_>,
        r: &LoginRequest,
        profile: Option<&ClientProfile>,
        version: i32,
    ) -> crate::persist::login_history::Client {
        use crate::persist::login_history::cut;
        let c = cx.pre.session(r.session).map(|s| &s.connection);
        let host = c.map(|c| c.host_address());
        let h = c.and_then(|c| c.handshake());
        let text = |t: Option<&String>| t.map(|t| cut(t).to_string());
        crate::persist::login_history::Client {
            ip: host.map(|h| self.recorded(&h)),
            port: c.map_or(0, |c| i32::from(c.client_port())),
            web_socket: c.is_some_and(|c| c.web_socket()),
            tls: h.as_ref().map(|h| h.tls),
            user_agent: text(h.as_ref().and_then(|h| h.user_agent.as_ref())),
            origin: text(h.as_ref().and_then(|h| h.origin.as_ref())),
            forwarded_for: text(h.as_ref().and_then(|h| h.forwarded_for.as_ref())),
            family: profile.map(|p| fastrsc_java::string::to_lower_case(p.family.name())),
            version,
            android: r.limits.as_ref().is_some_and(|l| l.android_client),
            uid: r.uid,
            hash: r.limits.as_ref().map(|l| cut(&l.map_hash).to_string()),
        }
    }

    /// A refused login, for the login history (Logins.java:3338-3343): the name as typed, the character the login
    /// read where it read one, answered `response` (before a client's translation of it).
    fn refused(&self, cx: &mut Cx<'_>, r: &LoginRequest, response: i32, row: Option<&RowRef>) {
        crate::player::friends::not_joining(cx.world, username_to_hash(&sanitize(&r.username)));
        if !cx.world.login_history.keeps() {
            return;
        }
        let profile = r.profile(cx.pre.session(r.session).is_some_and(|s| s.connection.web_socket()));
        let client = self.client(cx, r, profile.as_ref(), r.client_version);
        let refused = crate::persist::login_history::Refused {
            at_ms: cx.world.wall_time(),
            name: crate::persist::login_history::cut(&sanitize(&r.username)).to_string(),
            character_id: row.map_or(0, |row| row.id),
            client,
            reconnect: r.reconnecting,
            response,
        };
        cx.world.login_history.add(crate::persist::login_history::Event::Refused(refused));
    }

    /// The pre-login pass handed over a login or registration packet (LoginPacketHandler.java:103, :578). A login's
    /// password block is decrypted off the game thread live, as upstream decodes it on the IO thread
    /// (LoginPacketHandler.java:196-233); the request joins the executor's queue once it is read.
    pub fn submit(&mut self, cx: &mut Cx<'_>, session: u32) -> Result<(), Fault> {
        let Some(s) = cx.pre.session_mut(session) else { return Ok(()) };
        let Some(f) = s.login_frame.take() else { return Ok(()) };
        cx.world.arrivals += 1;
        let arrival = cx.world.arrivals;
        let custom = s.connection.client() == Client::Custom;
        let bot = s.connection.bot_channel();
        let hosted = s.connection.trusted();
        let channel = (s.connection.browser_channel(), s.connection.map_channel());
        let host = s.connection.host_address();
        let session_id = s.session_id;
        let web_socket = s.connection.web_socket();
        // A packet whose RSA block would be decrypted past the host's read rate is not read: the connection closes
        // unanswered, a deliberate deviation (design §2, D-login-read-rate). A bot channel's login is the
        // transport's own frame, a token and no RSA block. An authentic recovery attempt's blocks are decrypted
        // only with account_recovery on.
        let decrypts = !bot
            && (f.opcode == LOGIN
                || !custom
                    && (f.opcode == RELOGIN
                        || f.opcode == REGISTER_ACCOUNT
                        || f.opcode == RECOVERY_ATTEMPT && self.account_recovery));
        if decrypts && !cx.pre.filter().login_read_allowed(&*cx.world, &host) {
            cx.world.log_line(&format!("login reads from {host} past login_reads_per_second: closing the connection"));
            Self::close(cx, session);
            return Ok(());
        }
        if bot {
            return self.submit_bot(cx, session, f, arrival, host, (hosted, channel.0, channel.1));
        }
        // A connection the decoder has not marked custom takes the authentic paths (LoginPacketHandler.java:84-92).
        if !custom {
            return self.submit_authentic(cx, session, f, arrival, host, session_id, web_socket);
        }
        if f.opcode == REGISTER_ACCOUNT {
            // A custom client's registration goes to the executor only while the IP's login rate allows; else it is
            // dropped unanswered (LoginPacketHandler.java:739-742).
            if cx.pre.filter().should_allow_login(&*cx.world, &host, true) {
                self.queued
                    .push(Executor::Register(Box::new(RegisterRequest::parse(session, &f.payload, arrival)), host));
            }
            return Ok(());
        }
        if f.opcode == FORGOT_PASSWORD {
            return self.forgot_password(cx, session, &f.payload);
        }
        if f.opcode == RECOVERY_ATTEMPT {
            return self.custom_recovery_attempt(cx, session, &f.payload, arrival);
        }
        if f.opcode != LOGIN {
            // RELOGIN returns at once for a custom client, and an opcode ReverseOpcodeLookup does not name is no
            // request at all (LoginPacketHandler.java:79-81, :467-470).
            return Ok(());
        }
        let keys = self.keys.clone();
        let payload = f.payload;
        self.compute(
            cx,
            move || Ok(LoginRequest::parse(session, &payload, &keys, arrival)),
            move |logins, cx, read| {
                match read {
                    Err(e) => cx.world.log_line(&format!("could not read a login: {e}")),
                    Ok(None) => {
                        // A read that threw: the connection is closed, nothing sent.
                        cx.world.log_line(&format!("could not read the login from {host}: closing the connection"));
                        Self::close(cx, session);
                    }
                    Ok(Some(r)) if !r.profile(web_socket).is_some_and(|p| p.custom_client()) => {
                        // Any other version on the custom login's framing has no protocol a client speaks: refused
                        // as a client to update, a deliberate deviation (design §2, U63).
                        cx.world.log_line(&format!(
                            "a custom client's login of version {} has no protocol: refused",
                            r.client_version
                        ));
                        Self::write(cx, session, vec![CLIENT_UPDATED as u8]);
                        Self::close(cx, session);
                        logins.refused(cx, &r, CLIENT_UPDATED, None);
                    }
                    Ok(Some(r)) => logins.queued.push(Executor::Login(Box::new(Login {
                        r,
                        host,
                        web_socket,
                        bot_channel: false,
                        hosted,
                        browser: false,
                        map: false,
                        retrying: None,
                    }))),
                }
                Ok(())
            },
        )
    }

    /// A bot channel's login: the transport's own frame, the custom login's plain layout whatever the family, its
    /// version the channel's and its password the link's session token (docs/bot-transport.md §12.3). A version of
    /// no family is refused as a client to update. Any other frame closes the channel.
    /// A deliberate deviation (design §2, D-bot-transport).
    fn submit_bot(
        &mut self,
        cx: &mut Cx<'_>,
        session: u32,
        f: Frame,
        arrival: i64,
        host: String,
        (hosted, browser, map): (bool, bool, bool),
    ) -> Result<(), Fault> {
        let r = if f.opcode == LOGIN { LoginRequest::parse(session, &f.payload, &self.keys, arrival) } else { None };
        match r {
            None => Self::close(cx, session),
            Some(r) if r.profile(false).is_none() => {
                Self::write(cx, session, vec![CLIENT_UPDATED as u8]);
                Self::close(cx, session);
                self.refused(cx, &r, CLIENT_UPDATED, None);
            }
            Some(r) => self.queued.push(Executor::Login(Box::new(Login {
                r,
                host,
                web_socket: false,
                bot_channel: true,
                hosted,
                browser,
                map,
                retrying: None,
            }))),
        }
        Ok(())
    }

    /// An authentic client's login (LoginPacketHandler.java:103-466), read off the game thread as the custom
    /// login's password block is: past 204 the RSA and XTEA blocks, from 178 to 204 the one RSA block, from 93 to
    /// 177 the three blocks held to the session id, below 93 the plain text. What the handler reads past the end of
    /// a block throws, and the connection's exception handler closes it (RSCConnectionHandler.java:202-221). Below
    /// 178 the handler writes its `00` (93 to 177) or `00 00` (below 93) once the packet is read, before the
    /// request is queued (LoginPacketHandler.java:361, :429); a block of 93 to 177 that failed is answered 100 and
    /// closed there (:398-401).
    #[allow(clippy::too_many_arguments)]
    fn submit_authentic(
        &mut self,
        cx: &mut Cx<'_>,
        session: u32,
        f: Frame,
        arrival: i64,
        host: String,
        session_id: i32,
        web_socket: bool,
    ) -> Result<(), Fault> {
        if f.opcode != LOGIN && f.opcode != RELOGIN {
            return match f.opcode {
                FORGOT_PASSWORD => self.authentic_forgot_password(cx, session, &f.payload),
                RECOVERY_ATTEMPT => self.authentic_recovery_attempt(cx, session, f.payload, arrival),
                REGISTER_ACCOUNT => self.authentic_registration(cx, session, f, arrival, host, session_id),
                _ => Ok(()),
            };
        }
        let relogin = f.opcode == RELOGIN;
        let keys = self.keys.clone();
        let length = f.length;
        self.compute(
            cx,
            move || Ok(authentic_login(session, &f, &keys, relogin, arrival, session_id)),
            move |logins, cx, read| {
                match read {
                    Err(e) | Ok(Err(e)) => {
                        cx.world.log_line(&format!("Exception caught in RSCConnectionHandler Network I/O: {e}"));
                        Self::close(cx, session);
                    }
                    Ok(Ok(None)) => {
                        // A layout no branch takes: below 93 and under 30 bytes, which upstream leaves unanswered
                        // (:403).
                        cx.world.log_line(&format!("an authentic client's login of {length} bytes matches no layout"));
                    }
                    Ok(Ok(Some(a))) => {
                        if !a.before.is_empty() {
                            Self::write(cx, session, a.before);
                        }
                        if a.refused {
                            // A block that could not be read is refused before any version is looked at, a version
                            // of no family's as any other.
                            Self::write(cx, session, vec![REGISTER_UNSUCCESSFUL as u8]);
                            Self::close(cx, session);
                        } else if a.request.profile(web_socket).is_none_or(|p| p.custom_client()) {
                            // Any other version on the authentic framing has no protocol a client speaks: refused
                            // as a client to update, a deliberate deviation (design §2, U63).
                            cx.world.log_line(&format!(
                                "an authentic client's login of version {} has no protocol: refused",
                                a.request.client_version
                            ));
                            Self::write(cx, session, vec![CLIENT_UPDATED as u8]);
                            Self::close(cx, session);
                            logins.refused(cx, &a.request, CLIENT_UPDATED, None);
                        } else {
                            logins.queued.push(Executor::Login(Box::new(Login {
                                r: a.request,
                                host,
                                web_socket,
                                bot_channel: false,
                                hosted: false,
                                browser: false,
                                map: false,
                                retrying: None,
                            })));
                        }
                    }
                }
                Ok(())
            },
        )
    }

    /// An authentic client's registration (LoginPacketHandler.java:578-728, Logins.java:427-450), read off the game
    /// thread as its login is. Once the packet is read the handler writes its layout's first bytes; the request joins
    /// the executor's queue while the IP's login rate allows and no password block failed. One not queued is answered
    /// UNSUCCESSFUL and closed in the RSA layouts (:668-671, :722-725) and left as it is in the packets of 80 and 32
    /// bytes (:600-603, :614-617). A read that throws closes the connection unanswered (RSCConnectionHandler.java:
    /// 202-221).
    fn authentic_registration(
        &mut self,
        cx: &mut Cx<'_>,
        session: u32,
        f: Frame,
        arrival: i64,
        host: String,
        session_id: i32,
    ) -> Result<(), Fault> {
        cx.world.log_line(&format!("Registration attempt from: {host}"));
        let keys = self.keys.clone();
        self.compute(
            cx,
            move || {
                AuthenticRegisterRequest::parse(
                    session,
                    &f.payload,
                    f.length,
                    &|b| keys.decrypt(b),
                    session_id,
                    arrival,
                )
                .map_err(super::recovery::read_failure)
            },
            move |logins, cx, read| {
                match read {
                    Err(e) => {
                        cx.world.log_line(&format!("Exception caught in RSCConnectionHandler Network I/O: {e}"));
                        Self::close(cx, session);
                    }
                    Ok(None) => {
                        // A version from 178 to 203: `00`, UNSUCCESSFUL and the close, as an RSA layout not queued
                        // is, under either setting of want_packet_register,
                        // a deliberate deviation (design §2, U65).
                        Self::write(cx, session, vec![0]);
                        Self::register_answer(cx, session, REGISTER_UNSUCCESSFUL, true);
                    }
                    Ok(Some(read)) => {
                        Self::write(cx, session, read.before.to_vec());
                        if cx.pre.filter().should_allow_login(&*cx.world, &host, true) && !read.errored {
                            logins.queued.push(Executor::AuthenticRegister(Box::new(read.request), host));
                        } else if read.blocks {
                            Self::register_answer(cx, session, REGISTER_UNSUCCESSFUL, true);
                        }
                    }
                }
                Ok(())
            },
        )
    }

    /// `Collections.shuffle` on `login-order`: no draw for fewer than two.
    pub(super) fn shuffle<T>(world: &mut GameWorld, batch: &mut [T]) -> Result<(), Fault> {
        if batch.len() < 2 {
            return Ok(());
        }
        let order = world.streams.stream(purpose::LOGIN_ORDER, 0);
        for i in (2..=batch.len()).rev() {
            let j = world.streams.next_int_below(order, i as i32)? as usize;
            batch.swap(i - 1, j);
        }
        Ok(())
    }

    /// `System.nanoTime`, the host's monotonic clock, which a direct login's wait on a map control's player reads.
    fn nanos(cx: &Cx<'_>) -> Result<i64, Fault> {
        cx.world
            .nano_clock
            .map(|clock| clock())
            .ok_or_else(|| Fault::not_built("System.nanoTime: the world has no clock"))
    }

    /// The direct logins waiting on a map control's player, back in the lane (Logins.java:713-735): each whose
    /// character has left this world, each waiting on another world's, and each past [`YIELD_MS`], whose turn answers
    /// it as already logged in should the character still be held. One whose connection has closed is dropped.
    /// A deliberate deviation (design §2, D-map-control).
    fn retry_yielding(&mut self, cx: &mut Cx<'_>) -> Result<(), Fault> {
        let now = Self::nanos(cx)?;
        for (mut l, mut y) in std::mem::take(&mut self.yielding) {
            if Self::closed(cx, l.r.session) {
                continue;
            }
            y.late = now - y.since >= YIELD_NANOS;
            if !y.late && y.world == 0 && self.fence.holds(y.hash) {
                self.yielding.push((l, y));
                continue;
            }
            l.retrying = Some(y);
            self.lane.push_back(Executor::Login(l));
        }
        Ok(())
    }

    /// `l`, a direct login whose credentials match, meets its character held by a map control's player, here
    /// (`world` 0, `p`) or on another world (Logins.java:737-765): that player asked once to leave, and the login
    /// tried again each pass until it has; one past [`YIELD_MS`] is answered as already logged in.
    /// A deliberate deviation (design §2, D-map-control).
    fn yield_to(
        &mut self,
        cx: &mut Cx<'_>,
        mut l: Login,
        username: &str,
        world: i32,
        p: Option<PlayerId>,
    ) -> Result<(), Fault> {
        let mut y = match l.retrying.take() {
            Some(y) => y,
            None => Yield { since: Self::nanos(cx)?, hash: 0, world: 0, asked: false, late: false },
        };
        if y.late {
            self.answer(cx, &l, ACCOUNT_LOGGEDIN, None, NOT_RENAMED)?;
            return self.done(cx, 0);
        }
        y.hash = username_to_hash(username);
        if !y.asked || y.world != world {
            y.asked = true;
            y.world = world;
            let on = if world == 0 { String::new() } else { format!(" on world {world}") };
            cx.world.log_line(&format!("a login of {username} takes it over from the map{on}"));
            if world == 0 {
                self.yields.push(p.ok_or_else(Fault::null_pointer)?);
            } else {
                cx.world.social.backbone.map_yield(world, username);
            }
        }
        self.yielding.push((Box::new(l), y));
        self.done(cx, 0)
    }

    /// The map controls' players asked to leave for a direct login since the last call, in the order asked, each for
    /// the server to log out as `GameServer.takeOverFromMap` does: `Logins.yieldToLogin`.
    pub fn take_yields(&mut self) -> Vec<PlayerId> {
        std::mem::take(&mut self.yields)
    }

    /// The players whose session another world holds, found by a save before their logout's since the last call, in
    /// the order found, each for the server to log out unsaved as `GameServer.sessionLost` does.
    pub fn take_lost(&mut self) -> Vec<PlayerId> {
        std::mem::take(&mut self.lost)
    }

    /// The players whose save row could not be built since the last call, each with why, in the order found, for
    /// the server to fail fast on (`Logins.unbuildable`, GameServer.java:416).
    pub fn take_unbuildable(&mut self) -> Vec<(PlayerId, Fault)> {
        std::mem::take(&mut self.unbuildable)
    }

    /// Whether `l`, a direct login, takes its character over from `holder`: a map control's player, the login's
    /// credentials matching and its account not banned (Logins.java:767-775). A map login never takes anything over.
    fn beats_map(cx: &Cx<'_>, l: &Login, holder: PlayerId, matches: bool, data: Option<&LoginData>) -> bool {
        cx.world.player(holder).map_controlled
            && !Self::map_login(l)
            && matches
            && !data.is_some_and(|d| banned(cx.world, d.banned) != 0)
    }

    /// A pass (`Logins.runBetweenTicks`): the saves, then the logins and registrations, each
    /// batch sorted by username then arrival and shuffled on `login-order` (no draw for fewer than two). A request
    /// past `max_logins_per_server_per_tick` in the tick waits for the next pass, ahead of that pass's own, as the
    /// conf's comment on the key says (preservation.conf:30), a deliberate deviation (design §2, U28); one whose
    /// connection has closed meanwhile is dropped. At most the requests the cap admits in 30 s wait, the clients'
    /// socket timeout: a request past them could not be reached in time, and is dropped.
    pub fn run_between_ticks(&mut self, cx: &mut Cx<'_>) -> Result<(), Fault> {
        // Saves first, then logins, each batch shuffled.
        self.save_pass(cx)?;
        // The lane takes a pass's requests only once it holds nothing of an earlier pass: the passes run one after
        // another, each processing what it admits before the next begins. Those past the cap wait for the next too,
        // a deliberate deviation (design §2, U28).
        let idle = !self.in_flight && self.lane.is_empty();
        // Then the generic requests, all of them: their sort key is "", so arrival alone orders them before the
        // shuffle (Logins.java:653-661).
        let asked = std::mem::take(&mut cx.world.bank_pins.asked);
        self.generic.extend(asked);
        if idle && !self.generic.is_empty() {
            let mut batch = std::mem::take(&mut self.generic);
            batch.sort_by(|a, b| super::laned::order(a.order_key(), a.arrival, b.order_key(), b.arrival));
            Self::shuffle(cx.world, &mut batch)?;
            self.lane.extend(batch.into_iter().map(Executor::Generic));
        }
        if idle && (!self.queued.is_empty() || !self.waiting.is_empty()) {
            let mut batch = std::mem::take(&mut self.queued);
            batch.sort_by(|a, b| {
                fastrsc_java::string::compare_to(&a.order_key(), &b.order_key())
                    .cmp(&0)
                    .then(a.arrival().cmp(&b.arrival()))
            });
            Self::shuffle(cx.world, &mut batch)?;
            let cap = cx.world.config.game.max_logins_per_server_per_tick;
            let waited = self.waiting.len();
            let mut due: Vec<Executor> = self.waiting.drain(..).collect();
            due.extend(batch);
            let ticks = (f64::from(CLIENT_TIMEOUT_MS) / f64::from(cx.world.game_tick)).ceil() as i64;
            let bound = i64::from(cap) * ticks;
            let token_bound = i64::from(self.token_joins_per_tick) * ticks;
            let mut passwords_waiting = 0i64;
            let mut tokens_waiting = 0i64;
            for (i, r) in due.into_iter().enumerate() {
                if i < waited && Self::closed(cx, r.session()) {
                    continue;
                }
                // A login a token alone opens is admitted in a count of its own, the password logins' cap theirs
                // alone: both in the one shuffled order, a deliberate deviation (design §2, D-bot-logins). A hosted
                // seat's waits whatever the wait: it has no socket to time out (D-hosted-engine).
                let (cost, hosted) = match &r {
                    Executor::Login(l) if l.bot_channel => (Self::token_join_cost(l), l.hosted),
                    Executor::Login(l) => (0, l.hosted),
                    Executor::Register(..) | Executor::AuthenticRegister(..) | Executor::Generic(_) => (0, false),
                };
                let token = cost > 0;
                let admitted = if token {
                    self.token_joins_this_tick == 0 || self.token_joins_this_tick + cost <= self.token_joins_per_tick
                } else {
                    self.processed_this_tick < cap
                };
                if admitted {
                    self.lane.push_back(r);
                    if token {
                        self.token_joins_this_tick += cost;
                    } else {
                        self.processed_this_tick += 1;
                    }
                } else if token && (hosted || tokens_waiting < token_bound) {
                    self.waiting.push_back(r);
                    tokens_waiting += 1;
                } else if !token && passwords_waiting < bound {
                    self.waiting.push_back(r);
                    passwords_waiting += 1;
                }
            }
        }
        if idle && !self.yielding.is_empty() {
            self.retry_yielding(cx)?;
        }
        crate::player::friends::sweep_keeping(cx.world);
        self.drain_lane(cx)?;
        let queue = self.queued.len() + self.lane.len() + usize::from(self.in_flight);
        cx.world.metrics.login_queue(queue as i32);
        cx.world.audit.flush();
        Ok(())
    }

    pub(super) fn touch(&mut self, hash: i64) {
        self.store_calls += 1;
        self.touched.insert(hash, self.store_calls);
    }

    /// Starts the lane's requests one at a time: the next once the one before has been answered.
    fn drain_lane(&mut self, cx: &mut Cx<'_>) -> Result<(), Fault> {
        if self.draining || self.stopped {
            return Ok(());
        }
        self.draining = true;
        let mut out = Ok(());
        while !self.in_flight {
            let Some(r) = self.lane.pop_front() else { break };
            self.in_flight = true;
            let started = match r {
                Executor::Login(l) if l.retrying.is_some() => self.process(cx, *l),
                Executor::Login(l) => self.start(cx, *l),
                Executor::Register(r, host) => {
                    // A registration may write the account it names; a login's writes touch it where they are
                    // asked.
                    let writes = username_to_hash(&sanitize(&r.username));
                    if writes != 0 {
                        self.touch(writes);
                    }
                    self.register(cx, *r, host, writes)
                }
                Executor::AuthenticRegister(r, host) => {
                    let writes = username_to_hash(&sanitize(&r.username));
                    if writes != 0 {
                        self.touch(writes);
                    }
                    self.register_authentic(cx, *r, host, writes)
                }
                Executor::Generic(g) => {
                    // A generic request may write the account it names.
                    let writes = match (&g.kind, g.player) {
                        (GenericKind::RecoveryAttempt { username, .. }, _) => username_to_hash(&sanitize(username)),
                        (_, Some(p)) => cx.world.player(p).username_hash,
                        (_, None) => 0,
                    };
                    if writes != 0 {
                        self.touch(writes);
                    }
                    match g.kind {
                        GenericKind::PasswordChange { .. } => self.change_password_request(cx, g, writes),
                        GenericKind::RecoveryChange { .. } => self.change_recovery_request(cx, g, writes),
                        GenericKind::BankPinVerify { .. } => self.verify_bank_pin(cx, g, writes),
                        GenericKind::BankPinChange { .. } => self.change_bank_pin(cx, g, writes),
                        GenericKind::RecoveryAttempt { .. } => self.recovery_attempt(cx, g, writes),
                    }
                }
            };
            if let Err(e) = started {
                self.in_flight = false;
                out = Err(e);
                break;
            }
        }
        self.draining = false;
        out
    }

    /// A lane request is answered: the next one starts.
    pub(super) fn done(&mut self, cx: &mut Cx<'_>, writes: i64) -> Result<(), Fault> {
        if writes != 0 {
            self.touch(writes);
        }
        self.in_flight = false;
        self.drain_lane(cx)
    }

    /// A tick has run: the per-tick login cap starts over (Server.java:764).
    pub fn tick_done(&mut self) {
        self.processed_this_tick = 0;
        self.token_joins_this_tick = 0;
    }

    /// The joins held for the tick about to start. The reference holds each tick's joins in a TreeMap by lower-cased
    /// username and queues them in that order, so the server indices go out by name, not by the login batch's
    /// shuffled order (reference LockstepGate.java:437, :455-474). Live, upstream queues each "Login Player" event
    /// as its login is answered (LoginRequest.java:144), so the joins go in that order.
    pub fn take_joins(&mut self, world: &GameWorld) -> Vec<Join> {
        let mut out = std::mem::take(&mut self.held);
        if self.handoff.waits() {
            out.sort_by_cached_key(|j| {
                LowerName(fastrsc_java::string::to_lower_case(&world.player(j.player).username))
            });
        }
        out
    }

    /// `LoginRequest.processInternal`: validate, answer, and on success load and hold the join. The stored row is
    /// read first, then every test but the password's on the game thread, then the password off it.
    fn start(&mut self, cx: &mut Cx<'_>, l: Login) -> Result<(), Fault> {
        // A world whose countdown has run out takes no login (LoginRequest.java:168-170).
        if cx.countdown.shutting_down() || cx.countdown.restarting() {
            self.answer(cx, &l, WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS, None, NOT_RENAMED)?;
            return self.done(cx, 0);
        }
        // validateLogin's first test, before the account is read (LoginRequest.java:172-174), once per request. A
        // login a token alone opens is not counted in it nor held to it, its count a tick's (token_joins_per_tick):
        // a deliberate deviation (design §2, D-bot-logins).
        if !Self::token_only(cx, &l) && !cx.pre.filter().should_allow_login(&*cx.world, &l.host, false) {
            self.answer(cx, &l, LOGIN_ATTEMPTS_EXCEEDED, None, NOT_RENAMED)?;
            return self.done(cx, 0);
        }
        if self.address_refused(cx, l.hosted, &l.host, &l.r.username, "login") {
            self.answer(cx, &l, SERVER_REJECT, None, NOT_RENAMED)?;
            return self.done(cx, 0);
        }
        self.process(cx, l)
    }

    /// Whether the `what` (a login, a registration) of `username` from `host` is refused under
    /// `public_clients_only`: its address is not public and the account is not one of `operator_local_accounts`.
    /// Upstream takes any address, a deliberate deviation (design §2, D-public-clients). A hosted seat (`hosted`) has
    /// no peer: its hosted token, which its realm's process minted for a bot its user wants run, opens it, and its
    /// address is its user's as the website recorded it, so it is never refused for its address, which is recorded
    /// only where public, an operator-local session's otherwise: a deliberate deviation (design §2, D-hosted-engine).
    fn address_refused(&self, cx: &mut Cx<'_>, hosted: bool, host: &str, username: &str, what: &str) -> bool {
        if hosted {
            return false;
        }
        if self.addresses.standing(host, username) != Standing::Refused {
            return false;
        }
        cx.world.log_line(&format!(
            "refusing the {what} of {} from {host}: not a public address, nor an account of operator_local_accounts \
             (public_clients_only)",
            sanitize(username)
        ));
        true
    }

    /// `ip`, an admin's login's, the packet filter's admin host from now on (LoginRequest.java:275-278). A hosted
    /// seat's address is its user's, no host it connected from, and seats with none known share 0.0.0.0: a seat makes
    /// no admin host, a deliberate deviation (design §2, D-hosted-engine).
    fn admin_host(cx: &mut Cx<'_>, l: &Login, ip: &str) {
        if !l.hosted {
            cx.pre.filter().add_admin_host(ip);
        }
    }

    /// Whether the `what` (a registration, an auto-create) of `username` from `host` is refused under
    /// `public_clients_only`: its address is not public, whatever the name.
    /// A deliberate deviation (design §2, D-public-clients).
    fn making_refused(&self, cx: &mut Cx<'_>, host: &str, username: &str, what: &str) -> bool {
        if !self.addresses.public_only || client_addresses::is_public(host) {
            return false;
        }
        cx.world.log_line(&format!(
            "refusing the {what} of {} from {host}: not a public address (public_clients_only)",
            sanitize(username)
        ));
        true
    }

    /// The address a row of `host`'s session is stored with: `host`, or under `public_clients_only` for one not
    /// public, an operator-local session's, 0.0.0.0, which names no host:
    /// a deliberate deviation (design §2, D-public-clients).
    pub(super) fn recorded(&self, host: &str) -> String {
        if self.addresses.public_only && !client_addresses::is_public(host) {
            "0.0.0.0".to_string()
        } else {
            host.to_string()
        }
    }

    /// A bot channel's login, which a login token alone opens: no password is checked for it, so no bcrypt runs for
    /// it, no former name's password is tried and no guess is counted; and no account is made for it.
    /// A deliberate deviation (design §2, D-bot-transport).
    fn token_only(_cx: &mut Cx<'_>, l: &Login) -> bool {
        l.bot_channel
    }

    /// What a token login's join costs the game thread, in hosted seats' joins: a seat's 1 (about 0.4 ms), a bot
    /// channel's 4, for the login state and the first view it is sent (about 1.5 ms). D-bot-logins.
    fn token_join_cost(l: &Login) -> i32 {
        if l.hosted { 1 } else { 4 }
    }

    /// A map control's login (docs/2026-11-24-world-map.md §7.8), which the map link's right opens: it reads no token
    /// and no password, counts no guess and makes no account; its account found is its to open.
    /// A deliberate deviation (design §2, D-map-control).
    fn map_login(l: &Login) -> bool {
        l.map
    }

    /// Whether the login's player is held to `max_players_per_ip` and counted in it: a socket's, a browser channel's
    /// and a map control's, not a bot channel's (D-bot-per-ip, D-browser-link, D-map-control).
    fn counts_on_ip(_cx: &mut Cx<'_>, l: &Login) -> bool {
        !l.bot_channel || l.browser || l.map
    }

    /// A login no game password opens: a bot channel's, or any under `password_logins` off, where no password and
    /// no former name's password is checked, and no account is made by one; a guess is still counted, as for a
    /// wrong password, a deliberate deviation (design §2, D-password-logins).
    fn no_password(&self, cx: &mut Cx<'_>, l: &Login) -> bool {
        Self::token_only(cx, l) || !self.password_logins
    }

    /// The account and its login data in one store call, and the password checked right after them off the game
    /// thread, before any other test (LoginRequest.java:186-199): the game thread takes the login back once for
    /// all three. A bot channel's password, its link's session token, is looked up as a token in the same read: a
    /// live token of the account here matches. A socket's password is the password's to match as ever, a token's
    /// shape too: a token logs in in a link's HELLO alone (docs/bot-transport.md §12.3).
    fn process(&mut self, cx: &mut Cx<'_>, l: Login) -> Result<(), Fault> {
        let username = sanitize(&l.r.username);
        self.store_calls += 1;
        let asked = self.store_calls;
        if Self::map_login(&l) {
            let work = self.store.load_for_login(&username, None);
            return self.then(cx, work, move |logins, cx, read| match read {
                Err(e) => logins.unsuccessful(cx, l, e.into()),
                Ok(read) => {
                    let matches = read.is_some();
                    logins.taken(cx, l, username, Read { account: read, matches, held_back: false }, asked)
                }
            });
        }
        let no_password = self.no_password(cx, &l);
        // The guesses as the read is asked, which hold the password check back (D-guesses-first).
        let guesses = cx.pre.filter().guesses(&*cx.world, &l.host, username_to_hash(&username));
        let token = if Self::token_only(cx, &l) { super::session_tokens::lookup(&l.r.password) } else { None };
        // A hosted seat's token is a hosted bot's, which nothing else opens:
        // a deliberate deviation (design §2, D-hosted-engine).
        let work = self.store.load_for_login_hosted(&username, token.as_ref().map(|t| &t[..]), l.hosted);
        self.then(cx, work, move |logins, cx, read| {
            let read = match read {
                Err(e) => return logins.unsuccessful(cx, l, e.into()),
                Ok(read) => read,
            };
            let Some(account) = read else {
                return logins.taken(cx, l, username, Read { account: None, matches: false, held_back: false }, asked);
            };
            if account.token {
                return logins.taken(
                    cx,
                    l,
                    username,
                    Read { account: Some(account), matches: true, held_back: false },
                    asked,
                );
            }
            if no_password {
                return logins.taken(
                    cx,
                    l,
                    username,
                    Read { account: Some(account), matches: false, held_back: false },
                    asked,
                );
            }
            if guesses.refuse(admin_group(&account.row), Some(&account.row.last_ip)) {
                return logins.taken(
                    cx,
                    l,
                    username,
                    Read { account: Some(account), matches: false, held_back: true },
                    asked,
                );
            }
            let plain = l.r.password.clone();
            let (salt, stored) = (account.data.salt.clone(), account.data.password.clone());
            logins.hash(
                cx,
                move || passwords::check_password(Some(&plain), Some(&salt), Some(&stored)),
                move |logins, cx, matches| match matches {
                    Err(e) => logins.unsuccessful(cx, l, e),
                    Ok(matches) => {
                        logins.taken(cx, l, username, Read { account: Some(account), matches, held_back: false }, asked)
                    }
                },
            )
        })
    }

    /// The login's read in hand, asked as store call `asked`.
    fn taken(&mut self, cx: &mut Cx<'_>, l: Login, username: String, got: Read, asked: i64) -> Result<(), Fault> {
        if let Some(account) = got.account {
            if got.held_back {
                return self.held_back(cx, l, username, account.row, account.data, asked);
            }
            return self.checked(
                cx,
                l,
                username,
                Some(account.row),
                Some(account.data),
                NOT_RENAMED,
                got.matches,
                asked,
            );
        }
        // No account by the name: one whose name was taken from it (LoginRequest.java:178-185).
        let work = self.store.involuntary_change(&username);
        self.then(cx, work, move |logins, cx, change| match change {
            Err(e) => logins.unsuccessful(cx, l, e.into()),
            Ok(None) => logins.loaded(cx, l, username, None, NOT_RENAMED, asked),
            Ok(Some(change)) => {
                let work = logins.store.load(&change.username);
                logins.then(cx, work, move |logins, cx, row| match row {
                    Err(e) => logins.unsuccessful(cx, l, e.into()),
                    Ok(row) => logins.loaded(cx, l, change.username, row, change.change_type, asked),
                })
            }
        })
    }

    /// The reference's auto-create for no account found by either name (reference LoginRequest.java:217-223).
    fn loaded(
        &mut self,
        cx: &mut Cx<'_>,
        l: Login,
        username: String,
        found: Option<RowRef>,
        change_type: i32,
        asked: i64,
    ) -> Result<(), Fault> {
        if found.is_some() || !self.auto_create || self.no_password(cx, &l) {
            return self.with_login_data(cx, l, username, found, change_type, asked);
        }
        if self.making_refused(cx, &l.host, &username, "auto-create") {
            return self.with_login_data(cx, l, username, found, change_type, asked);
        }
        let now_sec = cx.world.wall_time() / 1000;
        let hash = username_to_hash(&username);
        self.touch(hash);
        // The creation IP is the login's (reference LoginRequest.java:219, GameDatabase.java:410-420); the last IP
        // stays the players table's login_ip default (core.sql:281), as the reference's auto-create sets the group,
        // the tile and the login date only (reference MySqlGameDatabase.java:481-492).
        let made = self.recorded(&l.host);
        let creation_ip = made.clone();
        let work = self.store.create(NewCharacter {
            username: username.clone(),
            password: l.r.password.clone(),
            creation_ip: made,
            last_ip: "0.0.0.0".to_string(),
            group_id: self.auto_group,
            x: self.auto_x,
            y: self.auto_y,
            created_at: now_sec,
            last_login: now_sec,
            level: self.skills.min_levels.clone(),
            xp: self.skills.new_xp(),
        });
        self.then(cx, work, move |logins, cx, row| {
            logins.touch(hash);
            match row {
                Err(e) => logins.unsuccessful(cx, l, e.into()),
                Ok(row) => {
                    logins.account_written(&row.username, "");
                    let made = crate::persist::character_store::Account {
                        username: row.username.clone(),
                        former_name: String::new(),
                        group_id: row.group_id,
                    };
                    cx.world.social.backbone.put(made);
                    logins.character_made(cx.world, &row, &creation_ip);
                    logins.with_login_data(cx, l, username, Some(row), change_type, asked)
                }
            }
        })
    }

    /// `Logins.characterMade` as the server sets it (GameServer.java:395-400): the staff index's entry of a
    /// character made here, and the other worlds told of it.
    fn character_made(&self, world: &mut GameWorld, row: &crate::persist::CharacterRow, ip: &str) {
        let total_level = row.max_level.iter().sum();
        world.staff_index.put(crate::persist::staff_index::Entry {
            id: row.id,
            username: row.username.clone(),
            group_id: row.group_id,
            banned: 0,
            login_ip: Some(row.last_ip.clone()),
            creation_ip: Some(ip.to_string()),
            login_date: row.last_login,
            total_level,
            mute_expires: None,
            global_mute: None,
        });
        world.social.backbone.staff_elsewhere(crate::social::staff_order::StaffOrder::CharacterMade(
            crate::social::staff_order::CharacterMade {
                id: row.id,
                username: row.username.clone(),
                group_id: row.group_id,
                login_ip: row.last_ip.clone(),
                creation_ip: ip.to_string(),
                login_date: row.last_login,
                total_level,
                realm: self.realm.clone(),
            },
        ));
    }

    /// `playersOnIp`: the players logged in from `ip` that `max_players_per_ip` counts.
    fn players_on_ip(&self, cx: &mut Cx<'_>, ip: &str) -> i32 {
        match &self.players_on_ip {
            Some(count) => count.borrow().count(ip),
            None => cx.pre.filter().players_count(ip) as i32,
        }
    }

    /// An account made or saved, which the account index follows.
    pub(super) fn account_written(&mut self, username: &str, former_name: &str) {
        self.former_names.insert(fastrsc_java::string::to_lower_case(username), former_name.to_string());
    }

    /// `getPlayerLoginData`: the legacy salt and the ban that the login's tests read beside the row. An account
    /// found by the name asked for has its password checked at once, off the game thread live as upstream's runs
    /// off it: a wrong one may be the password of the account whose name was released to this one, which the login
    /// then is (LoginRequest.java:186-199).
    fn with_login_data(
        &mut self,
        cx: &mut Cx<'_>,
        l: Login,
        username: String,
        found: Option<RowRef>,
        change_type: i32,
        asked: i64,
    ) -> Result<(), Fault> {
        let Some(row) = found else {
            return self.validate(cx, l, username, None, None, change_type, false, asked);
        };
        let work = self.store.login_data(&username);
        self.then(cx, work, move |logins, cx, data| {
            let data = match data {
                Err(e) => return logins.unsuccessful(cx, l, e.into()),
                Ok(data) => data,
            };
            // The password of the account found, checked off the game thread live, against the login data read
            // with it.
            if logins.no_password(cx, &l) {
                return logins.checked(cx, l, username, Some(row), data, change_type, false, asked);
            }
            if logins.guesses_refuse(cx, &l, &username, Some(&row)) {
                return logins.validate(cx, l, username, Some(row), data, change_type, false, asked);
            }
            let plain = l.r.password.clone();
            let salt = data.as_ref().map_or(String::new(), |d| d.salt.clone());
            let stored = data.as_ref().map_or_else(|| row.password.clone(), |d| d.password.clone());
            logins.hash(
                cx,
                move || passwords::check_password(Some(&plain), Some(&salt), Some(&stored)),
                move |logins, cx, matches| match matches {
                    Err(e) => logins.unsuccessful(cx, l, e),
                    Ok(matches) => logins.checked(cx, l, username, Some(row), data, change_type, matches, asked),
                },
            )
        })
    }

    /// The password checked: the login's other tests, or a wrong one maybe the password of the account whose name
    /// was released to this one (LoginRequest.java:186-199).
    #[allow(clippy::too_many_arguments)]
    fn checked(
        &mut self,
        cx: &mut Cx<'_>,
        l: Login,
        username: String,
        found: Option<RowRef>,
        data: Option<LoginData>,
        change_type: i32,
        matches: bool,
        asked: i64,
    ) -> Result<(), Fault> {
        if matches || change_type != NOT_RENAMED || self.no_password(cx, &l) {
            self.validate(cx, l, username, found, data, change_type, matches, asked)
        } else {
            self.released(cx, l, username, found, data, asked)
        }
    }

    /// `getPlayerLoginDataByFormerName("$" + username)` and its password (LoginRequest.java:189-198).
    fn released(
        &mut self,
        cx: &mut Cx<'_>,
        l: Login,
        username: String,
        found: Option<RowRef>,
        data: Option<LoginData>,
        asked: i64,
    ) -> Result<(), Fault> {
        if self.guesses_refuse(cx, &l, &username, found.as_ref()) {
            return self.validate(cx, l, username, found, data, NOT_RENAMED, false, asked);
        }
        let work = self.store.login_data_by_former_name(&format!("${username}"));
        self.then(cx, work, move |logins, cx, former| {
            let former = match former {
                Err(e) => return logins.unsuccessful(cx, l, e.into()),
                Ok(None) => return logins.validate(cx, l, username, found, data, NOT_RENAMED, false, asked),
                Ok(Some(former)) => former,
            };
            let plain = l.r.password.clone();
            let d = former.data.clone();
            logins.hash(
                cx,
                move || passwords::check_password(Some(&plain), Some(&d.salt), Some(&d.password)),
                move |logins, cx, matches| match matches {
                    Err(e) => logins.unsuccessful(cx, l, e),
                    Ok(false) => logins.validate(cx, l, username, found, data, NOT_RENAMED, false, asked),
                    Ok(true) => {
                        let now = former.username.clone();
                        let work = logins.store.load(&now);
                        logins.then(cx, work, move |logins, cx, row| match row {
                            Err(e) => logins.unsuccessful(cx, l, e.into()),
                            Ok(row) => logins.validate(cx, l, now, row, Some(former.data), RELEASED, true, asked),
                        })
                    }
                },
            )
        })
    }

    /// A login read with its password left unchecked, the guesses refusing it as it was read: refused as
    /// [`Self::validate`] refuses it while they still do, else read and checked again as a login asked now.
    fn held_back(
        &mut self,
        cx: &mut Cx<'_>,
        l: Login,
        username: String,
        row: RowRef,
        data: LoginData,
        asked: i64,
    ) -> Result<(), Fault> {
        if self.guesses_refuse(cx, &l, &username, Some(&row)) {
            self.validate(cx, l, username, Some(row), Some(data), NOT_RENAMED, false, asked)
        } else {
            self.process(cx, l)
        }
    }

    /// Whether the guesses refuse `l`, a password login of `found` by `username` or of no account: `validate`'s
    /// first test. A password login they refuse has no password checked, neither its account's nor a former
    /// name's, which the account a former name leads to, an admin's, would pass.
    /// A deliberate deviation (design §2, D-guesses-first).
    fn guesses_refuse(&mut self, cx: &mut Cx<'_>, l: &Login, username: &str, found: Option<&RowRef>) -> bool {
        let account = if found.is_some() { username_to_hash(username) } else { NO_ACCOUNT };
        !Self::token_only(cx, l)
            && cx
                .pre
                .filter()
                .guesses(&*cx.world, &l.host, account)
                .refuse(found.is_some_and(|r| admin_group(r)), found.map(|r| r.last_ip.as_str()))
    }

    /// `LoginRequest.validateLogin` (LoginRequest.java:172-316): the tests in its order, the account's ban (12 for
    /// good, 11 while one runs, LoginRequest.java:254-263) after the players per IP, the password's last, as
    /// checked already. `username` is the account's, which a former name may have led to; the request's name is
    /// still the one the host counts (LoginRequest.java:182, :196, :289), which the player's logout never takes
    /// back. A save of the account asked for after the row was read means the row may be older than what is
    /// stored: the login starts over.
    #[allow(clippy::too_many_arguments)]
    fn validate(
        &mut self,
        cx: &mut Cx<'_>,
        l: Login,
        username: String,
        found: Option<RowRef>,
        data: Option<LoginData>,
        change_type: i32,
        matches: bool,
        asked: i64,
    ) -> Result<(), Fault> {
        let hash = username_to_hash(&username);
        if self.last_save.get(&hash).copied().unwrap_or(0) > asked {
            return self.process(cx, l);
        }
        // The account found stands by its own name, which a former name may have led to, as the early test stood by
        // the name typed: a deliberate deviation (design §2, D-public-clients).
        if found.is_some() && self.address_refused(cx, l.hosted, &l.host, &username, "login") {
            self.answer(cx, &l, SERVER_REJECT, None, NOT_RENAMED)?;
            return self.done(cx, 0);
        }
        let ip = l.host.clone();
        let group = found.as_ref().map_or(USER, |r| r.group_id);
        let config = cx.world.config.clone();
        let admin = cx.pre.filter().is_host_admin(&ip) || group == OWNER || group == ADMIN;
        let token_only = Self::token_only(cx, &l);
        let profile = l.r.profile(l.web_socket).ok_or_else(Fault::null_pointer)?;
        let until_shutdown = cx.countdown.time_until_shutdown(cx.world);
        let online = cx.world.roster.players().len() as i32;
        let mut refusal = 0;
        // A host's password guesses hold its password logins alone: a deliberate deviation (design §2, D-bot-logins).
        // An account's hold them too (D-account-guesses).
        if self.guesses_refuse(cx, &l, &username, found.as_ref()) {
            refusal = LOGIN_ATTEMPTS_EXCEEDED;
        } else if cx.pre.filter().is_host_ip_banned(&*cx.world, &ip) && !admin {
            refusal = ACCOUNT_TEMP_DISABLED;
        } else if l.r.client_version != config.game.client_version
            && !admin
            && (if profile.enforce_client_version == VersionGate::Custom {
                config.game.enforce_custom_client_version
            } else {
                config.custom.want_custom_sprites
            })
        {
            refusal = CLIENT_UPDATED;
        } else if until_shutdown > 0 && until_shutdown < 30000 && !admin {
            // The last 30 s of a countdown (LoginRequest.java:230-233).
            refusal = WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS;
        } else if found.is_none() {
            if !token_only {
                cx.pre.filter().add_password_attempt(&*cx.world, &ip);
            }
            refusal = INVALID_CREDENTIALS;
        } else if self.attachable(cx, &l, &username, matches, data.as_ref()) {
            // A login of a character in the world here attaches a session to it, which neither the world's size,
            // the host's players nor the claim count again: a deliberate deviation (design §2, D-attach).
            refusal = ATTACH;
        } else if online >= config.game.max_players && !admin {
            refusal = WORLD_IS_FULL;
        } else if cx.world.online_player(hash).is_some() || self.fence.holds(hash) {
            // Deliberate deviations (design §2, U1, U2): a login pending its join refuses a second one, and the
            // account a former name leads to is the one tested. A player out of the world with its final save not
            // yet answered is still logged in, as upstream's stays in the world list until its save succeeds
            // (PlayerSaveRequest.java:43-46, :60-68).
            refusal = ACCOUNT_LOGGEDIN;
        } else if !admin
            && ip != "127.0.0.1"
            && Self::counts_on_ip(cx, &l)
            && self.players_on_ip(cx, &ip) >= cx.world.max_players_per_ip
        {
            // A bot channel's player is held to the transport's cap of bot players a host, not to
            // max_players_per_ip, and is not counted in it: a deliberate deviation (design §2, D-bot-per-ip).
            // A browser channel's is a player's, as a socket's is: a deliberate deviation (design §2, D-browser-link).
            let using = self.players_on_ip(cx, &ip);
            cx.world.log_line(&format!(
                "{ip} is using {using} out of {} allowed sessions, rejecting additional connection.",
                cx.world.max_players_per_ip
            ));
            refusal = IP_IN_USE;
        } else if let Some(d) = &data
            && banned(cx.world, d.banned) != 0
        {
            refusal = banned(cx.world, d.banned);
        }
        if refusal == ATTACH {
            if admin {
                Self::admin_host(cx, &l, &ip);
            }
            let row = found.expect("tested above");
            let Some(block) = &l.r.rev235 else { return self.attach(cx, l, row) };
            // A 235 client's nonces are held to its account's as any login's (LoginRequest.java:270-273).
            let work = self.store.insert_login_attempt(
                row.id,
                &self.recorded(&ip),
                cx.world.wall_time() / 1000,
                l.r.client_version,
                Some(&block.nonce_string()),
            );
            return self.then(cx, work, move |logins, cx, inserted| match inserted {
                Err(e) => logins.unsuccessful(cx, l, e.into()),
                Ok(false) => {
                    logins.answer(cx, &l, INVALID_CREDENTIALS, Some(row), NOT_RENAMED)?;
                    logins.done(cx, 0)
                }
                Ok(true) => logins.attach(cx, l, row),
            });
        }
        if refusal == ACCOUNT_LOGGEDIN
            && let Some(holder) = self.fence.player(hash)
            && Self::beats_map(cx, &l, holder, matches, data.as_ref())
        {
            return self.yield_to(cx, l, &username, 0, Some(holder));
        }
        if refusal != 0 {
            self.answer(cx, &l, refusal, None, NOT_RENAMED)?;
            return self.done(cx, 0);
        }
        let row = found.expect("tested above");
        if !matches {
            if !token_only {
                cx.pre.filter().add_password_attempt(&*cx.world, &ip);
                cx.pre.filter().add_account_guess(&*cx.world, hash);
            }
            self.answer(cx, &l, INVALID_CREDENTIALS, Some(row), NOT_RENAMED)?;
            self.done(cx, 0)
        } else if let Some(block) = &l.r.rev235 {
            // The login's row with a 235 client's nonces (LoginRequest.java:270-273): nonces a login has used before
            // break the table's unique key, and the login is refused as a wrong password is, though no guess is
            // counted. Every other client's row carries none and never fails.
            let work = self.store.insert_login_attempt(
                row.id,
                &self.recorded(&ip),
                cx.world.wall_time() / 1000,
                l.r.client_version,
                Some(&block.nonce_string()),
            );
            self.then(cx, work, move |logins, cx, inserted| match inserted {
                Err(e) => logins.unsuccessful(cx, l, e.into()),
                Ok(false) => {
                    logins.answer(cx, &l, INVALID_CREDENTIALS, Some(row), NOT_RENAMED)?;
                    logins.done(cx, 0)
                }
                Ok(true) => {
                    if admin {
                        cx.pre.filter().add_admin_host(&ip);
                    }
                    logins.claim(cx, l, row, change_type)
                }
            })
        } else {
            // Only once the password is known: an admin's host from then on (LoginRequest.java:275-278).
            if admin {
                Self::admin_host(cx, &l, &ip);
            }
            self.claim(cx, l, row, change_type)
        }
    }

    /// The hosted memory of character `id` on world `world_number`, as kept, to `done` on the game thread; none where
    /// it could not be read, which is logged (`EngineWorld.Hooks.loadMemory`). D-hosted-engine.
    pub fn hosted_memory(
        &self,
        world: &mut GameWorld,
        id: i64,
        world_number: i32,
        name: String,
        done: Box<dyn FnOnce(Option<crate::persist::hosted_memory::Loaded>) + Send>,
    ) {
        let work = self.store.hosted_memory(id, world_number);
        let answer =
            move |world: &GameWorld, read: Result<Option<crate::persist::hosted_memory::Loaded>, StoreError>| match read
            {
                Ok(m) => done(m),
                Err(e) => {
                    world.log_line(&format!("the hosted memory of {name} was not read: {e}"));
                    done(None);
                }
            };
        match &self.handoff {
            Handoff::Waiting { .. } => answer(world, work.join()),
            Handoff::Queued { inbox, .. } => {
                let inbox = inbox.clone();
                let cell = Arc::new(Mutex::new(Some(work)));
                let taken = cell.clone();
                let held = cell.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                held.as_ref().expect("put above").when_done(move || {
                    inbox(Box::new(move |server: &mut GameServer| {
                        let work = taken.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
                        answer(&server.world, work.expect("taken once").join());
                    }));
                });
            }
        }
    }

    /// The slots of `world` a login may take now: those its players and the joins held for it leave, within its
    /// `max_players`, past which a login is refused as a full world.
    pub fn free_slots(&self, world: &GameWorld) -> i64 {
        let players = world.roster.players().len() as i64;
        let listed = crate::model::pid_order::SLOTS as i64 - players - self.held.len() as i64;
        listed.min(i64::from(world.config.game.max_players) - players)
    }

    /// The sessions answered as attaching since the last call, in the order answered, for the tick about to start.
    /// D-attach.
    pub fn take_attaches(&mut self) -> Vec<Attach> {
        std::mem::take(&mut self.attaching)
    }

    /// Whether `l`, whose credentials match, attaches to its character's player here: one the world holds in it and
    /// lets a session attach to, the login's client and the player's both of the custom protocol (a session is
    /// served by the player's profile; another family's login is refused as already logged in), under
    /// `sessions_per_character` with the attaches answered and not yet made, its account not banned. D-attach.
    fn attachable(&self, cx: &mut Cx<'_>, l: &Login, username: &str, matches: bool, data: Option<&LoginData>) -> bool {
        if self.sessions_per_character <= 1 || !matches || Self::map_login(l) {
            return false;
        }
        let Some(holder) = self.fence.player(username_to_hash(username)) else { return false };
        if !cx.world.player(holder).profile.custom_client()
            || !l.r.profile(l.web_socket).is_some_and(|p| p.custom_client())
        {
            return false;
        }
        let mut n = super::sessions::session_count(cx.world, cx.pre, holder);
        if n < 0 {
            return false;
        }
        n += self.attaching.iter().filter(|a| a.player == holder).count() as i32;
        if n >= self.sessions_per_character {
            cx.world.log_line(&format!(
                "a login of {username} past its {} sessions, refused as already logged in",
                self.sessions_per_character
            ));
            return false;
        }
        !data.is_some_and(|d| banned(cx.world, d.banned) != 0)
    }

    /// `l` answered as the login its account's group is answered, and its session attached to the character's
    /// player at the next tick's start ([`Logins::take_attaches`]): no player made, no claim, no slot. D-attach.
    fn attach(&mut self, cx: &mut Cx<'_>, l: Login, row: RowRef) -> Result<(), Fault> {
        let holder = self.fence.player(username_to_hash(&row.username));
        let Some(holder) = holder.filter(|&h| super::sessions::session_count(cx.world, cx.pre, h) >= 0) else {
            // Left meanwhile: the login is answered as the character's state now answers it.
            self.answer(cx, &l, ACCOUNT_LOGGEDIN, None, NOT_RENAMED)?;
            return self.done(cx, 0);
        };
        let response =
            usize::try_from(row.group_id).ok().and_then(|g| LOGIN_SUCCESSFUL.get(g).copied()).ok_or_else(|| {
                Fault::index_out_of_bounds(format!(
                    "Index {} out of bounds for length {}",
                    row.group_id,
                    LOGIN_SUCCESSFUL.len()
                ))
            })?;
        let r = &l.r;
        let code = if r.client_version > 204 {
            response
        } else if r.client_version < 93 {
            codes::retro(response)
        } else {
            codes::legacy(response)
        };
        Self::write(cx, r.session, vec![code as u8]);
        cx.world.metrics.login_answered(response, true);
        self.attaching.push(Attach { session: r.session, player: holder, login: Box::new(l) });
        self.done(cx, 0)
    }

    /// A slot in the world list, then the session claim (design §8), the login's last tests: the character as it
    /// stood when the claim took hold, or already logged in while a claim of the identity is held, here or on
    /// another world.
    fn claim(&mut self, cx: &mut Cx<'_>, l: Login, row: RowRef, change_type: i32) -> Result<(), Fault> {
        if cx.world.roster.players().len() + self.held.len() >= crate::model::pid_order::SLOTS {
            // The world list and the joins held for it fill the slots: a login past them is refused as a full
            // world, a deliberate deviation (design §2, U233).
            self.answer(cx, &l, WORLD_IS_FULL, None, NOT_RENAMED)?;
            return self.done(cx, 0);
        }
        let hash = username_to_hash(&row.username);
        self.touch(hash);
        let map = Self::map_login(&l);
        let username = row.username.clone();
        crate::player::friends::keep(cx.world, hash);
        let work = self.store.claim(&row, map);
        self.then(cx, work, move |logins, cx, claimed| {
            logins.touch(hash);
            match claimed {
                // Another world holds the character for a map login: a map login is answered as already logged in, a
                // direct one takes it over once that world has logged it out.
                // A deliberate deviation (design §2, D-map-control).
                Err(StoreError::HeldByMap { .. }) if map => {
                    logins.answer(cx, &l, ACCOUNT_LOGGEDIN, None, NOT_RENAMED)?;
                }
                Err(StoreError::HeldByMap { world }) => return logins.yield_to(cx, l, &username, world, None),
                Err(StoreError::OnlineLimitReached(_)) => {
                    // The user has their online limit's characters logged in in this realm: answered as the players
                    // per IP are, a deliberate deviation (design §2, D-online-limit).
                    logins.answer(cx, &l, IP_IN_USE, None, NOT_RENAMED)?;
                }
                Err(StoreError::SessionTokenRefused(_)) => {
                    // Its token revoked between the read and the claim: the wrong password a read after it answers.
                    logins.answer(cx, &l, INVALID_CREDENTIALS, None, NOT_RENAMED)?;
                }
                Err(e) => return logins.unsuccessful(cx, l, e.into()),
                Ok(None) => logins.answer(cx, &l, ACCOUNT_LOGGEDIN, None, NOT_RENAMED)?,
                Ok(Some(claimed)) if banned(cx.world, claimed.account_banned) != 0 => {
                    // A ban committed between the login's read and its claim, which held the session while the
                    // claim waited: refused as the read's ban is (docs/account-changes.md §4.4), the claim let go.
                    let refusal = banned(cx.world, claimed.account_banned);
                    drop(logins.store.release(claimed.id));
                    logins.answer(cx, &l, refusal, None, NOT_RENAMED)?;
                }
                Ok(Some(claimed)) if l.r.reconnecting && l.r.client_version <= 204 => {
                    // A reconnect of 204 or below is answered as one, before the host counts the player
                    // (LoginRequest.java:286-290).
                    logins.answer(cx, &l, RECONNECT_SUCCESSFUL, Some(claimed), change_type)?;
                }
                Ok(Some(claimed)) => {
                    // The account's name, which the logout takes off, not the name typed,
                    // a deliberate deviation (design §2, U29).
                    if Self::counts_on_ip(cx, &l) {
                        cx.pre.filter().add_logged_in_player(&l.host, username_to_hash(&claimed.username));
                    }
                    let code = usize::try_from(claimed.group_id)
                        .ok()
                        .and_then(|g| LOGIN_SUCCESSFUL.get(g).copied())
                        .ok_or_else(|| {
                            Fault::index_out_of_bounds(format!(
                                "Index {} out of bounds for length {}",
                                claimed.group_id,
                                LOGIN_SUCCESSFUL.len()
                            ))
                        })?;
                    logins.answer(cx, &l, code, Some(claimed), change_type)?;
                }
            }
            logins.done(cx, 0)
        })
    }

    /// `validateLogin`'s database failure: `LOGIN_UNSUCCESSFUL`, 0 (LoginRequest.java:281-284).
    fn unsuccessful(&mut self, cx: &mut Cx<'_>, l: Login, e: Fault) -> Result<(), Fault> {
        if super::hashing::is_busy(&e) {
            self.answer(cx, &l, LOGINSERVER_OFFLINE, None, NOT_RENAMED)?;
            return self.done(cx, 0);
        }
        if e.kind == Kind::Unsupported {
            cx.world.contain(e.clone(), "the world", "work off the game thread")?;
        }
        cx.world.log_line(&format!("Database Exception during validateLogin: {e}"));
        self.answer(cx, &l, 0, None, NOT_RENAMED)?;
        self.done(cx, 0)
    }

    /// The answer, and for a success the player loaded and its join held for the next tick. A client of 204 or
    /// below is sent the code `translateNewToOld` makes of it (LoginRequest.java:133-135), and loaded on 0, 1 or
    /// any code with 0x40, the translated 100 among them (LoginRequest.java:293-296); its connection is closed past
    /// 1 but for 25 from 178 on (LoginPacketHandler.java:280-286), on any but 0 and 1 below (:370-373, :438-441).
    /// Every other client is closed and not loaded without 0x40 (LoginPacketHandler.java:198-205, :545-548). The
    /// 100 a database failure translates to has no row here to load, where upstream loads the player anyway on its
    /// closed connection (LoginRequest.java:138-140).
    fn answer(
        &mut self,
        cx: &mut Cx<'_>,
        l: &Login,
        mut response: i32,
        mut row: Option<RowRef>,
        change_type: i32,
    ) -> Result<(), Fault> {
        let r = &l.r;
        let legacy = r.client_version <= 204;
        let translate = |response: i32| {
            if !legacy {
                response
            } else if r.client_version < 93 {
                codes::retro(response)
            } else {
                codes::legacy(response)
            }
        };
        let loads_on = |code: i32| (code & 0x40) != 0 || legacy && (code == 0 || code == 1);
        let mut code = translate(response);
        let mut loads = loads_on(code);
        if loads
            && let Some(held) = &row
            && self.fence.holds(username_to_hash(&held.username))
        {
            // Its account held here already, by a login answered since this one was validated: refused as the
            // validation would refuse it now, its claim the other's.
            cx.world.log_line(&format!("ALERT {} answered while its account is held here: refused", held.username));
            response = 4;
            row = None;
            code = translate(response);
            loads = loads_on(code);
        }
        if loads
            && self.stopped
            && let Some(held) = &row
        {
            // The world failed fast while this login was claimed: let go, as a world stopping takes no player
            // (Logins.java:3454-3462).
            cx.pre.filter().remove_logged_in_player(&l.host, username_to_hash(&held.username));
            drop(self.store.release(held.id));
            response = WORLD_DOES_NOT_ACCEPT_NEW_PLAYERS;
            row = None;
            code = translate(response);
            loads = loads_on(code);
        }
        // The player is made of its row before the answer goes: one whose row the load or the join cannot read is
        // refused here, alone, a deliberate deviation (design §2, D-unloadable-character-refused).
        let mut p = None;
        let mut unloadable = None;
        let read = row.clone();
        if loads && let Some(read) = &row {
            match self.load(cx, l, read) {
                Ok(player) => p = Some(player),
                Err(e) if e.is_runtime() => {
                    // A login whose character cannot be loaded: its claim let go unsaved, nothing of it read having
                    // changed, and its host's count of logged-in players down again.
                    cx.world.log_line(&format!("ALERT could not load {}, its login refused: {e}", read.username));
                    cx.world.metrics.engine_exception();
                    cx.pre.filter().remove_logged_in_player(&l.host, username_to_hash(&read.username));
                    drop(self.store.release(read.id));
                    unloadable = Some((e, read.username.clone()));
                    response = LOGIN_UNSUCCESSFUL;
                    row = None;
                    code = translate(response);
                    loads = loads_on(code);
                }
                Err(e) => return Err(e),
            }
        }
        Self::write(cx, r.session, vec![code as u8]);
        cx.world.metrics.login_answered(response, loads);
        let closes = if !legacy {
            !loads
        } else if r.client_version > 177 {
            code > 1 && code != 25
        } else {
            code != 0 && code != 1
        };
        if closes {
            Self::close(cx, r.session);
        }
        // A refusal carries no row, so nothing loads where its translated code counts as a success,
        // a deliberate deviation (design §2, U3).
        let refusal_row = if unloadable.is_some() { read } else { row.clone() };
        let (Some(mut p), Some(row), true) = (p, row, loads) else {
            self.refused(cx, r, response, refusal_row.as_ref());
            if let Some((e, name)) = unloadable
                && e.kind == Kind::Unsupported
            {
                cx.world.contain(e, &format!("player {name}"), "its login")?;
            }
            return Ok(());
        };
        p.login_response = code;
        p.client_limits = r.limits.clone();
        p.map_controlled = cx.pre.session(r.session).is_some_and(|s| s.connection.map_channel());
        p.isaac_keys = r.isaac_keys;
        p.session_id = r.session_id;
        let id = cx.world.make_player(p);
        cx.world.hold_player(id);
        if cx.world.player(id).privacy[1] != 0 {
            super::presence::private_block_loaded(cx.world, id)?;
        }
        crate::player::player_events::logged_in(cx.world, id)?;
        let p = cx.world.player_mut(id);
        p.logged_in = true;
        p.username_change_type = change_type;
        self.fence.loaded(cx.world, id)?;
        let client = if cx.world.login_history.keeps() {
            let p = cx.world.player(id);
            let (profile, version) = (p.profile.clone(), p.client_version);
            Some(self.client(cx, r, Some(&profile), version))
        } else {
            None
        };
        self.held.push(Join { session: r.session, player: id, row, client, reconnect: r.reconnecting });
        Ok(())
    }

    /// The login's player as its row makes it, and every read of the row that the load, its events and its join
    /// make which throws on what the row holds, made now: what throws here is the row's, refused before the answer
    /// goes.
    fn load(&mut self, cx: &mut Cx<'_>, l: &Login, row: &CharacterRow) -> Result<Player, Fault> {
        // The items the load and the join read the definitions of: the inventory's, and on a world with the
        // equipment tab the equipment's.
        let tab = cx.world.config.custom.want_equipment_tab;
        let read: &[&Vec<Slot>] = if tab { &[&row.inventory, &row.equipment] } else { &[&row.inventory] };
        for slots in read {
            for sl in slots.iter() {
                if cx.world.image.definitions.item(sl.id).is_none() {
                    return Err(Fault::illegal_state(format!("item {} has no definition", sl.id)));
                }
            }
        }
        let mut p = self.from_row(cx.world, row, true)?;
        let version = player_version(l.r.client_version, &p);
        p.profile = std::rc::Rc::new(l.r.profile_as(version, l.web_socket).ok_or_else(Fault::null_pointer)?);
        p.client_version = version;
        crate::player::player_events::validate_login(&p)?;
        // The world's reads of a join that throw on what the character holds (`GameServer.validateJoin`).
        crate::player::player_events::validate(&p)?;
        super::world_entry::validate(cx.world, &p)?;
        Ok(p)
    }

    /// `PlayerService.loadPlayerInventory`, `loadPlayerEquipment` and `loadPlayerBank` (PlayerService.java:225-291):
    /// a wielded item shows on the player, from the inventory on a world without the equipment tab
    /// (Inventory.java:45-60), from the tab on one with it.
    fn load_items(&self, world: &GameWorld, p: &mut Player, row: &CharacterRow) -> Result<(), Fault> {
        let config = &world.config;
        let defs = &world.image.definitions;
        let tab = config.custom.want_equipment_tab;
        for s in &row.inventory {
            let wielded = !tab && s.wielded && defs.item(s.id).is_some_and(|d| d.is_wearable);
            p.inventory.push(Item::new(s.id, s.amount, s.noted, wielded));
        }
        if tab {
            for s in &row.equipment {
                let d = defs.item(s.id).ok_or_else(Fault::null_pointer)?;
                if d.is_wearable {
                    let slot =
                        usize::try_from(d.worn_item_index).ok().filter(|i| *i < EQUIPMENT_SLOTS).ok_or_else(|| {
                            Fault::index_out_of_bounds(format!(
                                "Index {} out of bounds for length {EQUIPMENT_SLOTS}",
                                d.worn_item_index
                            ))
                        })?;
                    p.equipment[slot] = Some(Item::new(s.id, s.amount, s.noted, false));
                }
            }
        }
        self.look_rules(world).wear(&mut p.worn_items, &row.inventory, &row.equipment)?;
        for s in &row.bank {
            p.bank.push(Item::new(s.id, s.amount, false, false));
        }
        if config.custom.want_bank_presets
            && let Some(presets) = &row.presets
        {
            // `PlayerService.loadPlayerBankPresets` (PlayerService.java:312-330) through
            // `BankPreset.loadFromByteData` (BankPreset.java:52-95), as upstream's MySQL store reads the rows back
            // (MySqlGameDatabase.java:746-788): an item with no definition left empty; an amount kept only for a
            // stack or a note in the inventory and a stack in the equipment, else 1; worn pieces never noted.
            for (k, preset) in presets.iter().take(BANK_PRESETS).enumerate() {
                for s in &preset.inventory {
                    if let Some(d) = defs.item(s.id)
                        && s.slot >= 0
                        && (s.slot as usize) < INVENTORY_SIZE
                    {
                        let amount = if d.is_stackable || s.noted { s.amount } else { 1 };
                        p.preset_inventory[k][s.slot as usize] = Some(Item::new(s.id, amount, s.noted, false));
                    }
                }
                for s in &preset.equipment {
                    if let Some(d) = defs.item(s.id)
                        && s.slot >= 0
                        && (s.slot as usize) < EQUIPMENT_SLOTS
                    {
                        let amount = if d.is_stackable { s.amount } else { 1 };
                        p.preset_equipment[k][s.slot as usize] = Some(Item::new(s.id, amount, false, false));
                    }
                }
            }
        }
        Ok(())
    }

    /// What this world's stored characters show (`Look`).
    pub fn look_rules<'a>(&self, world: &'a GameWorld) -> look::Rules<'a> {
        look::Rules {
            definitions: &world.image.definitions,
            equipment_tab: world.config.custom.want_equipment_tab,
            custom_sprites: world.config.custom.want_custom_sprites,
        }
    }

    /// `PlayerService.loadPlayer` for a login: a player as its stored row makes it, its session's timers at the
    /// current game time. Without `login`, `loadSaved` (reference PlayerService.java:88-104): the rows alone,
    /// without the language the login writes into the cache.
    pub fn from_row(&self, world: &GameWorld, row: &CharacterRow, login: bool) -> Result<Player, Fault> {
        let config = &world.config;
        let mut p =
            Player::new(row.username.clone(), username_to_hash(&row.username), self.skills.count(), self.prayer_count);
        p.set_database_id(row.id);
        p.password = Some(row.password.clone());
        p.created_at = row.created_at;
        p.last_login = row.last_login;
        p.last_ip = row.last_ip.clone();
        // PlayerService.java:171: the account's former name, which the deployment's account index holds for every
        // identity.
        p.former_name =
            self.former_names.get(&fastrsc_java::string::to_lower_case(&row.username)).cloned().unwrap_or_default();
        let now = world.game_time();
        p.session_start = now;
        p.last_exchange_time = now;
        p.last_client_activity = now;
        p.last_save_time = now;
        p.last_timed_event = now;
        p.last_moved = now;
        p.mob.x = row.x;
        p.mob.y = row.y;
        let n = p.level.len().min(row.level.len());
        p.level[..n].copy_from_slice(&row.level[..n]);
        let n = p.max_level.len().min(row.max_level.len());
        p.max_level[..n].copy_from_slice(&row.max_level[..n]);
        let uncapped = xp::uncapped(config);
        for i in 0..p.xp.len().min(row.xp.len()) {
            p.xp[i] = xp::loaded(uncapped, row.xp[i]);
        }
        p.group_id = row.group_id;
        p.fatigue = row.fatigue;
        p.combat_style = row.combat_style;
        p.quest_points = row.quest_points;
        let a = &row.appearance;
        p.hair_colour = a.hair_colour;
        p.top_colour = a.top_colour;
        p.trouser_colour = a.trouser_colour;
        p.skin_colour = a.skin_colour;
        p.head_sprite = a.head_sprite;
        p.body_sprite = a.body_sprite;
        p.male = a.male;
        // PlayerService.loadPlayerData: the kill and death counts (PlayerService.java:186-188).
        p.pk_kills = row.counts.pk_kills;
        p.pk_deaths = row.counts.pk_deaths;
        p.npc_kills = row.counts.npc_kills;
        // PlayerService.loadPlayerData's settings (PlayerService.java:196-203), before the cache is loaded: each
        // privacy setting stored as setPrivacySetting takes it, so block private reaches the friends of a player
        // still loading.
        let settings = &row.settings;
        let privacy = [settings.block_chat, settings.block_private, settings.block_trade, settings.block_duel];
        for (i, &setting) in privacy.iter().enumerate() {
            if p.privacy[i] == setting {
                continue;
            }
            p.privacy[i] = setting;
            p.cache.put(BLOCK_ALL_CACHES[i], CacheValue::Bool(setting == 2));
            // Block private loaded at a login tells the player's friends; upstream's Entity index is 0 until the
            // player is registered, and a player not yet in the world has no friend it is shown to here.
        }
        p.game_settings[0] = settings.camera_auto;
        p.game_settings[1] = settings.one_mouse;
        p.game_settings[2] = settings.sound_off;
        p.cache.put_all(row.cache.iter().map(|(k, v)| (k.0.clone(), v.clone())));
        p.flags = user_flags(&row.user_flags);
        // PlayerService.loadPlayerLanguage (PlayerService.java:493-499): the stored locale when it is a known one,
        // else "None", written back into the cache either way (Player.java:4297-4300).
        if login {
            p.preferred_language = match p.cache.get("preferredLanguage") {
                Some(CacheValue::Str(l)) if LOCALES.contains(&l.as_str()) => l.clone(),
                _ => "None".to_string(),
            };
            p.cache.put("preferredLanguage", CacheValue::Str(p.preferred_language.clone()));
        }
        for &(id, stage) in &row.quests {
            p.set_quest_stage(id, stage)?;
        }
        for &(id, count) in &row.kills {
            p.put_kills(id, count);
        }
        // PlayerService.loadPlayerData's capped_experience (PlayerService.java:385, Skills.java:409-414).
        if let Some(caps) = &row.exp_caps {
            let n = p.exp_caps.len().min(caps.len());
            p.exp_caps[..n].copy_from_slice(&caps[..n]);
        }
        // The account's state as the load read it, which the play is compared with (docs/account-changes.md §4.5).
        p.account_rank = row.group_id;
        p.account_flags = user_flags(&row.user_flags);
        p.account_version = row.account_version;
        // PlayerService.loadPlayerLastRecoveryChangeRequest (PlayerService.java:388-395); none kept with
        // account_recovery off.
        p.last_recovery_change_request = if self.account_recovery { row.recovery_change_set } else { 0 };
        // PlayerService.loadPlayerLastSpellCast: the stored timer, else the load's own time (reference
        // PlayerService.java:376-382).
        p.last_spell_cast = match p.cache.get("last_spell_cast") {
            Some(CacheValue::Long(l)) => *l,
            _ => world.wall_time(),
        };
        look::base(&mut p.worn_items, p.head_sprite, p.body_sprite);
        p.appearance_changed = true;
        self.load_items(world, &mut p, row)?;
        // PlayerData's iron man columns are read only on worlds with the iron man NPCs; an account with no iron man
        // row there, never saved on such a world, reads 0 for each (MySqlGameDatabase.java:593-597).
        if config.custom.spawn_iron_man_npcs {
            p.iron_man = row.iron_man.map_or(0, |im| im.mode);
            p.iron_man_restriction = row.iron_man.map_or(0, |im| im.restriction);
            p.iron_man_hc_death = row.iron_man.map_or(0, |im| im.hc_death);
        }
        p.unlocked_skin_colours = super::world_entry::unlocked_skin_colours(&p);
        // Social.addFriends and addIgnore: the stored lists, then the global friend on a world that has one
        // (Social.java:102-119).
        for f in &row.friends {
            p.friends.insert(f.hash, f.name.clone());
            match &f.former_name {
                Some(former) => p.friend_former_names.insert(f.hash, former.clone()),
                None => return Err(Fault::not_built("Logins: a stored friend with no former name")),
            };
        }
        if config.custom.want_global_friend {
            p.friends.insert(i64::MIN, "Global$".to_string());
        }
        for g in &row.ignores {
            p.ignores.push(g.hash);
            p.ignore_former_hashes.insert(g.hash, g.former_hash);
        }
        // Where the bus keeps the changes to the socials, the login's as the bus orders them, at the place its claim read
        // them at: a deliberate deviation (design §2, D-socials-every-realm).
        if login
            && world.social.backbone.read_through().is_some()
            && let crate::persist::socials::SocialsAt::At(at) = row.socials
        {
            p.ordered =
                Some(Box::new(crate::social::Ordered { socials: crate::persist::socials::Socials::of(row), at }));
        }
        Ok(p)
    }

    /// `CharacterCreateRequest.processInternal` for a custom client (CharacterCreateRequest.java:133-220): each test
    /// answers with its code and closes the connection, a success with 0 and leaves it open. The registration
    /// throttle counts the accounts made from the IP in the last hour of wall time, as the reference stamps
    /// creation; 127.0.0.1 is never throttled unless localhost is restricted.
    fn register(&mut self, cx: &mut Cx<'_>, r: RegisterRequest, ip: String, writes: i64) -> Result<(), Fault> {
        let config = cx.world.config.clone();
        let username = r.username.clone();
        let chars = fastrsc_java::string::length(&username);
        let password_chars = fastrsc_java::string::length(&r.password);
        let mut refusal = -1;
        if !config.custom.want_packet_register {
            refusal = REGISTER_UNSUCCESSFUL;
        } else if !(2..=12).contains(&chars) {
            refusal = 7;
        } else if register_request::disallowed(
            &username,
            config.client.char_name_can_contain_mod,
            config.client.char_name_can_equal_global,
        ) || super::admin_only_names::holds(&username)
            || self.addresses.is_operator_local(&username)
        {
            // A name only an Admin gives is answered as one not allowed,
            // a deliberate deviation (design §2, D-admin-only-names); so is one of operator_local_accounts,
            // a deliberate deviation (design §2, D-public-clients).
            refusal = 8;
        } else if !(4..=20).contains(&password_chars) {
            refusal = 8;
        } else if config.client.want_email
            && !fastrsc_java::regex::matches(&r.email, "[A-Z0-9a-z._%+-]+@[A-Za-z0-9.-]+\\.[A-Za-z]{2,4}")
                .map_err(|e| Fault::new(Kind::Error, "java.lang.StackOverflowError", Some(e.to_string())))?
        {
            refusal = 6;
        }
        if refusal < 0 && self.making_refused(cx, &ip, &username, "registration") {
            // The code a restricted localhost is answered (below).
            refusal = 5;
        }
        if refusal >= 0 {
            Self::register_answer(cx, r.session, refusal, true);
            return self.done(cx, writes);
        }
        if config.game.want_registration_limit {
            let localhost = ip == "127.0.0.1";
            if config.game.is_localhost_restricted && localhost {
                Self::register_answer(cx, r.session, 5, true);
                return self.done(cx, writes);
            }
            if !localhost {
                let work = self.store.registered_since(&ip, cx.world.wall_time() / 1000 - REGISTRATION_WINDOW_SEC);
                return self.then(cx, work, move |logins, cx, count| match count {
                    Err(e) => logins.registration_failed(cx, &r, e.into(), writes),
                    Ok(count) if count >= cx.world.config.game.registration_limit_count => {
                        Self::register_answer(cx, r.session, 5, true);
                        logins.done(cx, writes)
                    }
                    Ok(_) => logins.create(cx, r, ip, writes),
                });
            }
        }
        self.create(cx, r, ip, writes)
    }

    /// The name's test, then the account: its password hashed with a salt four draws on (bcrypt-salt, the name's
    /// hash). `createPlayer` with the password hashed (CharacterCreateRequest.java:201-203, :295-297), the hashing
    /// off the game thread live.
    fn create(&mut self, cx: &mut Cx<'_>, r: RegisterRequest, ip: String, writes: i64) -> Result<(), Fault> {
        let work = self.store.load(&r.username);
        self.then(cx, work, move |logins, cx, found| {
            match found {
                Err(e) => return logins.registration_failed(cx, &r, e.into(), writes),
                Ok(Some(_)) => {
                    Self::register_answer(cx, r.session, 2, true);
                    return logins.done(cx, writes);
                }
                Ok(None) => {}
            }
            let (username, password) = (r.username.clone(), r.password.clone());
            logins.make_account(cx, username, password, ip, move |logins, cx, made| match made {
                Err(e) => logins.registration_failed(cx, &r, e, writes),
                Ok(()) => {
                    Self::register_answer(cx, r.session, 0, false);
                    logins.done(cx, writes)
                }
            })
        })
    }

    /// `createPlayer` with the password hashed (CharacterCreateRequest.java:201-203, :295-297; Logins.java:4155-4173):
    /// bcrypt with a salt four draws on (bcrypt-salt, the name's hash), the hashing off the game thread live; the
    /// account index and the staff index told before `then` runs, or `then` with the failure and nothing told.
    fn make_account(
        &mut self,
        cx: &mut Cx<'_>,
        username: String,
        password: String,
        ip: String,
        then: impl FnOnce(&mut Logins, &mut Cx<'_>, Result<(), Fault>) -> Result<(), Fault> + Send + 'static,
    ) -> Result<(), Fault> {
        let stream = cx.world.streams.stream(purpose::BCRYPT_SALT, username_to_hash(&username));
        let salt = super::bcrypt::gensalt(BCRYPT_WORK_FACTOR, &mut cx.world.streams, stream)?;
        self.hash(
            cx,
            move || super::bcrypt::hashpw(&password, &salt),
            move |logins, cx, hash| {
                let hash = match hash {
                    Err(e) => return then(logins, cx, Err(e)),
                    Ok(hash) => hash,
                };
                // The players table's defaults: group 10 at (216, 451), never logged in (core.sqlite:234-275).
                let made = logins.recorded(&ip);
                let creation_ip = made.clone();
                let work = logins.store.create(NewCharacter {
                    username: username.clone(),
                    password: hash,
                    creation_ip: made,
                    last_ip: "0.0.0.0".to_string(),
                    group_id: 10,
                    x: 216,
                    y: 451,
                    created_at: cx.world.wall_time() / 1000,
                    last_login: 0,
                    level: logins.skills.min_levels.clone(),
                    xp: logins.skills.new_xp(),
                });
                logins.then(cx, work, move |logins, cx, row| match row {
                    Err(e) => then(logins, cx, Err(e.into())),
                    Ok(row) => {
                        logins.account_written(&username, "");
                        let made = crate::persist::character_store::Account {
                            username: username.clone(),
                            former_name: String::new(),
                            group_id: 10,
                        };
                        cx.world.social.backbone.put(made);
                        logins.character_made(cx.world, &row, &creation_ip);
                        then(logins, cx, Ok(()))
                    }
                })
            },
        )
    }

    /// `CharacterCreateRequest.processInternal` for an authentic client (CharacterCreateRequest.java:133-149,
    /// Logins.java:4186-4256): refused UNSUCCESSFUL while `want_packet_register` is off, else `validateRegister`
    /// (:222-315), its tests in its order after the account's read, whose failure is UNSUCCESSFUL as any later
    /// database failure is (:306-309): the host's password guesses, its ban, a client to update, a full world, a name
    /// taken, a player of the name in the world, the host's players against the world's limit as
    /// `::setmaxplayersperip` leaves it (:264), a name not allowed, the registrations from the host in the last hour,
    /// then the account. The account's own ban (:268-276) is never met, a name with an account being taken already
    /// (:255).
    fn register_authentic(
        &mut self,
        cx: &mut Cx<'_>,
        r: AuthenticRegisterRequest,
        ip: String,
        writes: i64,
    ) -> Result<(), Fault> {
        if !cx.world.config.custom.want_packet_register {
            Self::register_answer(cx, r.session, REGISTER_UNSUCCESSFUL, true);
            return self.done(cx, writes);
        }
        if r.username.is_empty() || r.password.is_empty() {
            // A name whose hash is 0 and a blank password are refused UNSUCCESSFUL before any test,
            // a deliberate deviation (design §2, U163).
            Self::authentic_register_answer(cx, &r, REGISTER_UNSUCCESSFUL);
            return self.done(cx, writes);
        }
        if self.making_refused(cx, &ip, &r.username, "registration") {
            // The code a restricted localhost is answered (below).
            Self::authentic_register_answer(cx, &r, IP_IN_USE);
            return self.done(cx, writes);
        }
        let admin = cx.pre.filter().is_host_admin(&ip);
        let localhost = ip == "127.0.0.1";
        let work = self.store.load(&r.username);
        self.then(cx, work, move |logins, cx, found| {
            let found = match found {
                Err(e) => return logins.authentic_registration_failed(cx, &r, e.into(), writes),
                Ok(found) => found,
            };
            let config = cx.world.config.clone();
            let username = r.username.clone();
            let mut refusal = -1;
            if cx.pre.filter().guesses_exceeded(&*cx.world, &ip, admin) {
                refusal = LOGIN_ATTEMPTS_EXCEEDED;
            } else if cx.pre.filter().is_host_ip_banned(&*cx.world, &ip) && !admin {
                refusal = ACCOUNT_TEMP_DISABLED;
            } else if r.version != config.game.client_version
                && !admin
                && (if r.version > 10000 {
                    config.game.enforce_custom_client_version
                } else {
                    config.custom.want_custom_sprites
                })
            {
                refusal = CLIENT_UPDATED;
            } else if cx.world.roster.players().len() as i32 >= config.game.max_players && !admin {
                refusal = WORLD_IS_FULL;
            } else if found.is_some() {
                refusal = INVALID_CREDENTIALS;
            } else if cx.world.online_player(username_to_hash(&username)).is_some() {
                refusal = ACCOUNT_LOGGEDIN;
            } else if config.game.is_localhost_restricted && localhost
                || !localhost && logins.players_on_ip(cx, &ip) >= cx.world.max_players_per_ip && !admin
            {
                refusal = IP_IN_USE;
            } else if register_request::disallowed(
                &username,
                config.client.char_name_can_contain_mod,
                config.client.char_name_can_equal_global,
            ) || super::admin_only_names::holds(&username)
                || logins.addresses.is_operator_local(&username)
            {
                // As the custom client's registration, a deliberate deviation (design §2, D-admin-only-names), and
                // a deliberate deviation (design §2, D-public-clients) for a name of operator_local_accounts.
                refusal = USERNAME_TAKEN_DISALLOWED;
            } else if config.game.want_registration_limit && config.game.is_localhost_restricted && localhost {
                refusal = LOGIN_ATTEMPTS_EXCEEDED;
            }
            if refusal >= 0 {
                Self::authentic_register_answer(cx, &r, refusal);
                return logins.done(cx, writes);
            }
            if config.game.want_registration_limit && !localhost {
                let work = logins.store.registered_since(&ip, cx.world.wall_time() / 1000 - REGISTRATION_WINDOW_SEC);
                return logins.then(cx, work, move |logins, cx, count| match count {
                    Err(e) => logins.authentic_registration_failed(cx, &r, e.into(), writes),
                    Ok(count) if count >= cx.world.config.game.registration_limit_count => {
                        // The closest code these clients know (CharacterCreateRequest.java:288).
                        Self::authentic_register_answer(cx, &r, LOGIN_ATTEMPTS_EXCEEDED);
                        logins.done(cx, writes)
                    }
                    Ok(_) => logins.create_authentic(cx, r, ip, writes),
                });
            }
            logins.create_authentic(cx, r, ip, writes)
        })
    }

    fn create_authentic(
        &mut self,
        cx: &mut Cx<'_>,
        r: AuthenticRegisterRequest,
        ip: String,
        writes: i64,
    ) -> Result<(), Fault> {
        let (username, password) = (r.username.clone(), r.password.clone());
        self.make_account(cx, username, password, ip, move |logins, cx, made| match made {
            Err(e) => logins.authentic_registration_failed(cx, &r, e, writes),
            Ok(()) => {
                Self::authentic_register_answer(cx, &r, REGISTER_SUCCESSFUL);
                logins.done(cx, writes)
            }
        })
    }

    /// `validateRegister`'s catch (CharacterCreateRequest.java:306-309).
    fn authentic_registration_failed(
        &mut self,
        cx: &mut Cx<'_>,
        r: &AuthenticRegisterRequest,
        e: Fault,
        writes: i64,
    ) -> Result<(), Fault> {
        cx.world.log_line(&format!("Database Exception during validateRegister: {e}"));
        Self::authentic_register_answer(cx, r, REGISTER_UNSUCCESSFUL);
        self.done(cx, writes)
    }

    /// `validateRegister`'s code as the client is sent it (CharacterCreateRequest.java:142-148): past 204 as it is,
    /// else what `translateNewToOld` makes of it when registering; the connection closed unless the byte sent is
    /// REGISTER_SUCCESSFUL, so a client below 93, whose success is sent as 0, is closed on it too.
    fn authentic_register_answer(cx: &mut Cx<'_>, r: &AuthenticRegisterRequest, response: i32) {
        let code = register_code(response, r.version);
        Self::register_answer(cx, r.session, code, code != REGISTER_SUCCESSFUL);
    }

    /// `CharacterCreateRequest.processInternal`'s catch: 5, and the connection closed
    /// (CharacterCreateRequest.java:214-218).
    fn registration_failed(
        &mut self,
        cx: &mut Cx<'_>,
        r: &RegisterRequest,
        e: Fault,
        writes: i64,
    ) -> Result<(), Fault> {
        cx.world.log_line(&format!("Error while registering {}: {e}", r.username));
        Self::register_answer(cx, r.session, 5, true);
        self.done(cx, writes)
    }

    fn register_answer(cx: &mut Cx<'_>, session: u32, code: i32, close: bool) {
        Self::write(cx, session, vec![code as u8]);
        if close {
            Self::close(cx, session);
        }
    }
}

/// `translateNewToOld(response, version, true)` for a version of 204 or below (RegisterLoginResponse.java:29-119,
/// Logins.java:4290-4298), the response itself past it: from 93 a success stays 2 (:37-39) and a name not allowed,
/// which the switch does not name, is 100; below 93 a success is 0, a taken name 3, a player of the name or the
/// host's players 4, a full world 2.
pub fn register_code(response: i32, version: i32) -> i32 {
    if version > 204 {
        return response;
    }
    if version < 93 {
        return codes::retro(response);
    }
    if response == REGISTER_SUCCESSFUL { REGISTER_SUCCESSFUL } else { codes::legacy(response) }
}

/// A username lower-cased, in `String.compareTo`'s order.
#[derive(PartialEq, Eq)]
struct LowerName(String);

impl Ord for LowerName {
    fn cmp(&self, other: &LowerName) -> std::cmp::Ordering {
        fastrsc_java::string::compare_to(&self.0, &other.0).cmp(&0)
    }
}

impl PartialOrd for LowerName {
    fn partial_cmp(&self, other: &LowerName) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// The store's flags as the model reads them.
pub(super) fn user_flags(f: &crate::persist::character_store::UserFlags) -> UserFlags {
    UserFlags {
        mute_expires: f.mute_expires,
        global_mute: f.global_mute,
        shadow_mute: f.shadow_mute,
        map_hidden: f.map_hidden,
    }
}

/// The refusal of a ban, 0 for none in force (LoginRequest.java:254-263): upstream's wall clock is the wall time
/// here, as the reference reads `getServer().now()` (LoginRequest.java:259).
fn admin_group(row: &CharacterRow) -> bool {
    row.group_id == OWNER || row.group_id == ADMIN
}

fn banned(world: &GameWorld, until: i64) -> i32 {
    if until == -1 {
        return ACCOUNT_PERM_DISABLED;
    }
    if (until.wrapping_sub(world.wall_time())) as f64 >= 1.0 { ACCOUNT_TEMP_DISABLED } else { 0 }
}

/// The login's version with the player loaded (`Logins.playerVersion`): below 61, the version
/// `::setversion` stored, when it is 14 to 60 (RegularPlayer.java:1292-1297). A stored version of no family, which
/// only an imported character holds, is ignored and the login's version kept,
/// a deliberate deviation (design §2, U116).
pub fn player_version(version: i32, p: &Player) -> i32 {
    if version >= 61 {
        return version;
    }
    match p.cache.get("client_version") {
        Some(CacheValue::Int(v)) if *v >= 14 && *v < 61 && Family::of(*v).is_some() => *v,
        _ => version,
    }
}

/// An authentic login as its layout reads it: the request, what the handler writes before the request runs, and
/// whether it refused the packet there.
struct Authentic {
    request: LoginRequest,
    before: Vec<u8>,
    refused: bool,
}

/// The login a packet of an authentic layout carries, by its version (LoginPacketHandler.java:145, :234, :316,
/// :403); a failure for a read past a block's end.
fn authentic_login(
    session: u32,
    f: &Frame,
    keys: &RsaKeys,
    relogin: bool,
    arrival: i64,
    session_id: i32,
) -> Result<Option<Authentic>, Fault> {
    let decrypt = |b: &[u8]| keys.decrypt(b);
    let thrown = |e: String| Fault::new(Kind::Runtime, "java.lang.RuntimeException", Some(e));
    if let Some(modern) = blocks::rev235(&f.payload, f.length, &decrypt).map_err(thrown)? {
        let request = LoginRequest::of235(session, relogin, modern, arrival);
        return Ok(Some(Authentic { request, before: Vec::new(), refused: false }));
    }
    if let Some(legacy) = blocks::rev203(&f.payload, f.length, &decrypt).map_err(thrown)? {
        let request = LoginRequest::of_legacy(session, relogin, &legacy, arrival);
        return Ok(Some(Authentic { request, before: Vec::new(), refused: false }));
    }
    if let Some(block) = blocks::rev177(&f.payload, f.length, &decrypt, session_id).map_err(thrown)? {
        let refused = block.errored;
        let request = LoginRequest::of177(session, relogin, &block, arrival);
        return Ok(Some(Authentic { request, before: vec![0], refused }));
    }
    if let Some(retro) = blocks::rev69(&f.payload, f.length).map_err(thrown)? {
        let request = LoginRequest::of_retro(session, relogin, retro.version, retro.username, retro.password, arrival);
        return Ok(Some(Authentic { request, before: vec![0, 0], refused: false }));
    }
    Ok(None)
}

/// `Boolean.TRUE.equals(p.attributes.get("bankpin"))`.
fn bank_pin_entered(world: &GameWorld, p: PlayerId) -> bool {
    world.player(p).mob.attributes.get(&"bankpin".to_string()).and_then(|a| a.downcast_ref::<bool>()).copied()
        == Some(true)
}

fn set_bank_pin_entered(world: &mut GameWorld, p: PlayerId) {
    world.player_mut(p).mob.attributes.put("bankpin".to_string(), std::rc::Rc::new(true));
}

/// `String.valueOf(p.cache.get("bank_pin"))`.
fn stored_bank_pin(world: &GameWorld, p: PlayerId) -> String {
    match world.player(p).cache.get("bank_pin") {
        None | Some(CacheValue::Null) => "null".to_string(),
        Some(CacheValue::Int(i)) => i.to_string(),
        Some(CacheValue::Long(l)) => l.to_string(),
        Some(CacheValue::Bool(b)) => b.to_string(),
        Some(CacheValue::Str(s) | CacheValue::Other(s)) => s.clone(),
    }
}

/// A game message of type 0, `new ServerMessage(0, 0, text)`.
fn game_message(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    crate::player::items::message(world, p, text)
}

/// A QUEST line, `new ServerMessage(0, 3, text)`.
fn quest(world: &mut GameWorld, p: PlayerId, text: &str) -> Result<(), Fault> {
    crate::player::items::quest_message(world, p, text)
}

impl Logins {
    /// `BankPinVerifyRequest.processInternal` (BankPinVerifyRequest.java:43-77, Logins.java:2342-2390): nothing for a
    /// player already through; with a PIN kept, the bcrypt check off the game thread live, then "Bank pin incorrect"
    /// or the attribute set with its line; with none, the attribute set. First of all the IP's login rate
    /// (`RSCPacketFilter.shouldAllowLogin`), which counts the request. The check takes the account's legacy salt.
    fn verify_bank_pin(&mut self, cx: &mut Cx<'_>, r: GenericRequest, writes: i64) -> Result<(), Fault> {
        let p = r.player.ok_or_else(Fault::null_pointer)?;
        let ip = cx.world.player(p).login_ip.clone().unwrap_or_default();
        if !cx.pre.filter().should_allow_login(&*cx.world, &ip, false) {
            game_message(cx.world, p, "Bank pin not able to be verified due to previous requests. Please try again.")?;
            return self.generic_processed(cx, r, writes);
        }
        if bank_pin_entered(cx.world, p) {
            return self.generic_processed(cx, r, writes);
        }
        // The account's legacy salt is read first (BankPinVerifyRequest.java:54-56); a failure is the catch's line.
        let username = cx.world.player(p).username.clone();
        let work = self.store.login_data(&username);
        self.then(cx, work, move |logins, cx, data| match data {
            Ok(Some(data)) => logins.check_bank_pin(cx, r, data.salt, writes),
            failed => {
                game_message(cx.world, p, "There was an error while attempting to verify your bank pin.")?;
                let why = match failed {
                    Err(e) => e.to_string(),
                    _ => "no account".to_string(),
                };
                cx.world.log_line(&format!("could not verify {username}'s bank pin: {why}"));
                logins.generic_processed(cx, r, writes)
            }
        })
    }

    fn check_bank_pin(&mut self, cx: &mut Cx<'_>, r: GenericRequest, legacy: String, writes: i64) -> Result<(), Fault> {
        let p = r.player.ok_or_else(Fault::null_pointer)?;
        if !cx.world.player(p).cache.contains_key("bank_pin") {
            set_bank_pin_entered(cx.world, p);
            return self.generic_processed(cx, r, writes);
        }
        let stored = stored_bank_pin(cx.world, p);
        let GenericKind::BankPinVerify { pin } = &r.kind else {
            return Err(Fault::illegal_state("not a bank PIN check"));
        };
        let pin = pin.clone();
        self.hash(
            cx,
            move || passwords::check_password(Some(&pin), Some(&legacy), Some(&stored)),
            move |logins, cx, matches| {
                let name = cx.world.player(p).username.clone();
                match matches {
                    Err(e) => {
                        game_message(cx.world, p, "There was an error while attempting to verify your bank pin.")?;
                        cx.world.log_line(&format!("could not verify {name}'s bank pin: {e}"));
                    }
                    Ok(false) => {
                        game_message(cx.world, p, "Bank pin incorrect")?;
                        cx.world.log_line(&format!("Bank pin guess fail for {name}"));
                    }
                    Ok(true) => {
                        game_message(cx.world, p, "You have correctly entered your bank pin")?;
                        set_bank_pin_entered(cx.world, p);
                    }
                }
                logins.generic_processed(cx, r, writes)
            },
        )
    }

    /// `BankPinChangeRequest.processInternal` (BankPinChangeRequest.java:44-121, Logins.java:2395-2444), its tests in
    /// order, each a QUEST line: neither PIN (a suspicious player), a PIN already set, none to remove, none to
    /// change; then the old PIN's bcrypt check, then the new one hashed with a salt drawn as a registration's is
    /// (`bcrypt-salt`, the player's hash), stored, or the PIN removed; the attribute set.
    fn change_bank_pin(&mut self, cx: &mut Cx<'_>, r: GenericRequest, writes: i64) -> Result<(), Fault> {
        let p = r.player.ok_or_else(Fault::null_pointer)?;
        let GenericKind::BankPinChange { old_pin, new_pin } = r.kind.clone() else {
            return Err(Fault::illegal_state("not a bank PIN change"));
        };
        let ip = cx.world.player(p).login_ip.clone().unwrap_or_default();
        if !cx.pre.filter().should_allow_login(&*cx.world, &ip, false) {
            quest(cx.world, p, "Bank pin not able to be reset due to previous requests. Please try again.")?;
            return self.generic_processed(cx, r, writes);
        }
        let has = cx.world.player(p).cache.contains_key("bank_pin");
        let refusal = if new_pin.is_none() && old_pin.is_none() {
            let name = cx.world.player(p).username.clone();
            cx.world.log(&format!(
                "player {name} suspicious for no new or old bank pin set when attempting to change bank pin"
            ));
            return self.generic_processed(cx, r, writes);
        } else if has && old_pin.is_none() {
            Some("You already have a bank pin")
        } else if !has && new_pin.is_none() {
            Some("You do not have a bank pin to remove")
        } else if !has && old_pin.is_some() {
            Some("You do not have a bank pin to change")
        } else {
            None
        };
        if let Some(refusal) = refusal {
            quest(cx.world, p, refusal)?;
            return self.generic_processed(cx, r, writes);
        }
        // The account's legacy salt, which the check and the hash take (BankPinChangeRequest.java:87-100).
        let username = cx.world.player(p).username.clone();
        let work = self.store.login_data(&username);
        self.then(cx, work, move |logins, cx, data| {
            let legacy = match data {
                Err(e) => return logins.change_failed(cx, r, &e.to_string(), writes),
                Ok(None) => {
                    let e = format!("java.lang.IllegalStateException: no account {username}");
                    return logins.change_failed(cx, r, &e, writes);
                }
                Ok(Some(data)) => data.salt,
            };
            let Some(old_pin) = old_pin else { return logins.set_bank_pin(cx, r, legacy, writes) };
            let stored = stored_bank_pin(cx.world, p);
            let check = legacy.clone();
            logins.hash(
                cx,
                move || passwords::check_password(Some(&old_pin), Some(&check), Some(&stored)),
                move |logins, cx, matches| match matches {
                    Err(e) => logins.change_failed(cx, r, &e.to_string(), writes),
                    Ok(false) => {
                        quest(cx.world, p, "Can not change bank pin: Invalid old bank pin")?;
                        let name = cx.world.player(p).username.clone();
                        cx.world.log_line(&format!("Bank pin guess fail for {name}"));
                        logins.generic_processed(cx, r, writes)
                    }
                    Ok(true) => logins.set_bank_pin(cx, r, legacy, writes),
                },
            )
        })
    }

    fn set_bank_pin(&mut self, cx: &mut Cx<'_>, r: GenericRequest, legacy: String, writes: i64) -> Result<(), Fault> {
        let p = r.player.ok_or_else(Fault::null_pointer)?;
        let GenericKind::BankPinChange { old_pin, new_pin } = r.kind.clone() else {
            return Err(Fault::illegal_state("not a bank PIN change"));
        };
        let Some(new_pin) = new_pin else {
            quest(cx.world, p, "Your bank pin has been removed")?;
            cx.world.player_mut(p).cache.remove("bank_pin");
            set_bank_pin_entered(cx.world, p);
            return self.generic_processed(cx, r, writes);
        };
        let hash = cx.world.player(p).username_hash;
        let stream = cx.world.streams.stream(purpose::BCRYPT_SALT, hash);
        let salt = super::bcrypt::gensalt(BCRYPT_WORK_FACTOR, &mut cx.world.streams, stream)?;
        self.hash(
            cx,
            move || passwords::hash_password(Some(&new_pin), Some(&legacy), &salt),
            move |logins, cx, hash| {
                let hash = match hash {
                    Err(e) => return logins.change_failed(cx, r, &e.to_string(), writes),
                    Ok(hash) => hash,
                };
                quest(cx.world, p, if old_pin.is_none() { "Bank pin set" } else { "Bank pin changed" })?;
                cx.world.player_mut(p).cache.put("bank_pin", hash.map_or(CacheValue::Null, CacheValue::Str));
                set_bank_pin_entered(cx.world, p);
                logins.generic_processed(cx, r, writes)
            },
        )
    }

    /// `BankPinChangeRequest`'s catch: its line, nothing changed (BankPinChangeRequest.java:114-120).
    fn change_failed(&mut self, cx: &mut Cx<'_>, r: GenericRequest, e: &str, writes: i64) -> Result<(), Fault> {
        let p = r.player.ok_or_else(Fault::null_pointer)?;
        quest(cx.world, p, "There was an error while attempting to change your bank pin")?;
        let name = cx.world.player(p).username.clone();
        cx.world.log_line(&format!("Skipping bank pin change for Player {name}: {e}"));
        self.generic_processed(cx, r, writes)
    }

    /// The request has run: its asker sees it processed, its player let go, and the lane's next request starts.
    fn generic_processed(&mut self, cx: &mut Cx<'_>, mut r: GenericRequest, writes: i64) -> Result<(), Fault> {
        r.mark_processed();
        cx.world.bank_pins.mark_processed(r.arrival);
        if let Some(p) = r.player {
            cx.world.release_player(p);
        }
        self.done(cx, writes)
    }
}
