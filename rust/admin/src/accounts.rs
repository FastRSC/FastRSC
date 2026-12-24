//! `fastrsc.backbone.admin.Accounts`: what an operator does to accounts outside the game, for the command line
//! (`AccountsCli`) and the admin API (`AdminApi`) alike: an account made, a password set, a group, a ban, a mute, a
//! rename, a lookup, a name's availability, and a website export imported under the importer's rules.
//!
//! Safe while worlds run. The group, a ban and a mute are the whole account's, in every realm
//! (docs/account-changes.md §4.1, §8): each is an account change (`AccountRows.change`), made whoever is online, the
//! account's row locked, its version moved on, its staff row written, and every running world told as it commits, from
//! world 0; the world holding the player takes the change into its play, and a ban's logs the player out, as `::ban`
//! does (GameDatabase.java:467-469). A password is set whoever is online, as only a login reads it. A rename of a player
//! online is parked with the world holding it, which makes it after the player's final save, as `::rename` renames a
//! player online (Moderator.java:603-618); one whose session a world that is down or stale holds is refused
//! ([`Refusal::Online`]). Players listing the account follow a rename in memory on every world. A rename runs in one
//! transaction that holds the session rows locked from the test to the commit, as a login's claim locks them, and moves
//! the free sessions' epochs on, so a login that read the character before it reads it again at its claim
//! (docs/account-changes.md §4.8).
//!
//! The rules are upstream's: a name passes registration's (CharacterCreateRequest.java:153-164, :317-394) under every
//! realm's conf, upstream's reserved names refused; a password is 4 to 20 characters (:166) and hashed as a login checks
//! it (`Passwords`); a group follows `::setgroup`'s limits (Event.java:986-1055) with the operator in the Owner's place;
//! a ban and a mute are `::ban`'s and `::mute`'s values (MySqlGameDatabase.java:225-268, :2663-2722); a rename is
//! `::rename`'s (`renamePlayer`, MySqlGameDatabase.java:179-221).
//!
//! A refusal ([`Refused`]) and every other throwable of the Java class's are an [`Error`]; one made inside a
//! transaction comes out of [`tx`] and [`snapshot`] as it was made.

use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock, Weak};
use std::time::Duration;

use base64::Engine;
use fastrsc_backbone::bus::{EVERY_WORLD, Message};
use fastrsc_backbone::database::Database;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::social::wire;
use fastrsc_backbone::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_backbone::store::cache_keys::CacheKeys;
use fastrsc_backbone::store::{account_rows, pg_character_store, session_token_rows};
use fastrsc_importer::import_policy::{self, Candidate};
use fastrsc_importer::import_report::{Entry, Outcome};
use fastrsc_importer::importer::{self, ImportError, Importer};
use fastrsc_importer::website_export::{self, ExportError, TrustedKey};
use fastrsc_server::fault::{Fault, Kind as FaultKind};
use fastrsc_server::login::{admin_only_names, passwords};
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::StoreError;
use fastrsc_server::persist::character_store::{
    AccountChange, AccountState, Changed, Flag, FlagChange, FlagMode, Rename as StoreRename,
};
use fastrsc_server::protocol::names::username_to_hash;
use fastrsc_server::social::map_session::{self, MapSession as MapSessionNews};
use fastrsc_server::social::staff_order::RenameParked;
use fastrsc_server::staff::staff_rules::{Capability, StaffRules, USER};
use sha2::{Digest, Sha256};

use crate::hosted_bots::HostedBots;
use crate::ip_bans::IpBans;
use crate::json::{self, Value};
use crate::launchers::Launchers;
use crate::login_history_reads::LoginHistoryReads;
use crate::script_files::ScriptFiles;
use crate::staff_actor::StaffActor;
use crate::staff_reads::{self, StaffReads};
use crate::staff_rule_rows;
use crate::users::Users;

/// `Accounts.Refusal`: why a change was refused, which the API answers with a status and the command line with its
/// exit code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// No account has the name.
    NotFound,
    /// A world that is down or whose heartbeat is stale holds the session of the account a rename would change.
    Online,
    /// The name is held.
    Taken,
    /// Against the rules: a name, a password, a group, an argument.
    Rules,
    /// The source character was imported before.
    Repeat,
    /// An export that does not verify or read.
    BadExport,
    /// Not a staff member's name and password, or no live session: told apart from no other refusal, so it names no
    /// account.
    Denied,
    /// A staff member's session below the capability a read needs (`StaffRules`).
    Forbidden,
    /// A user who owns no account yet: their first is made before the rest of their own routes answer.
    FirstCharacter,
    /// A sanction in force outlasts the one asked for, which is asked for again to overwrite it.
    InForce,
    /// A change that needs a provider's sign-in more recent than `Users.STEP_UP_MS`, which the session's is not.
    StepUp,
}

impl Refusal {
    /// `name()`: the Java constant's name.
    pub fn name(self) -> &'static str {
        match self {
            Refusal::NotFound => "NOT_FOUND",
            Refusal::Online => "ONLINE",
            Refusal::Taken => "TAKEN",
            Refusal::Rules => "RULES",
            Refusal::Repeat => "REPEAT",
            Refusal::BadExport => "BAD_EXPORT",
            Refusal::Denied => "DENIED",
            Refusal::Forbidden => "FORBIDDEN",
            Refusal::FirstCharacter => "FIRST_CHARACTER",
            Refusal::InForce => "IN_FORCE",
            Refusal::StepUp => "STEP_UP",
        }
    }
}

/// `Accounts.Refused`: a change refused, with what to tell the operator. `at_ms` is `Users.TooSoon`'s: when the
/// refused change may be asked for again (epoch ms); none for every other refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    kind: Refusal,
    message: String,
    at_ms: Option<i64>,
}

impl Refused {
    pub fn new(kind: Refusal, message: impl Into<String>) -> Refused {
        Refused { kind, message: message.into(), at_ms: None }
    }

    /// `Users.TooSoon`: refused ([`Refusal::Forbidden`]) until `at_ms`.
    pub fn too_soon(message: impl Into<String>, at_ms: i64) -> Refused {
        Refused { kind: Refusal::Forbidden, message: message.into(), at_ms: Some(at_ms) }
    }

    pub fn kind(&self) -> Refusal {
        self.kind
    }

    /// `getMessage()`.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// `TooSoon.atMs()`, none for a refusal that is no `TooSoon`.
    pub fn at_ms(&self) -> Option<i64> {
        self.at_ms
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// What a method of the admin module throws: a refusal; a `SQLException` inside a transaction, which [`tx`] runs
/// again where the database's rules say; a `DatabaseException` or a pool's timeout from the store; or any other
/// throwable, by its class's name and message (an `IllegalArgumentException`, `Json.Malformed`, an
/// `UTFDataFormatException`, an `IllegalStateException`).
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    Refused(Refused),
    Sql(SqlError),
    Store(StoreError),
    Thrown(Fault),
    /// `HostedRefused`: a change of a user's script files or hosted bots refused.
    Hosted(crate::hosted_refused::HostedRefused),
}

impl Error {
    /// The refusal this is, none for another throwable.
    pub fn refused(&self) -> Option<&Refused> {
        match self {
            Error::Refused(r) => Some(r),
            _ => None,
        }
    }

    /// The SQL state of a database failure, inside a transaction or out of the store.
    pub fn sql_state(&self) -> Option<&str> {
        match self {
            Error::Sql(e) => e.state.as_deref(),
            Error::Store(e) => e.state(),
            _ => None,
        }
    }

    /// This error as a store callback's failure: a `SQLException` as one, which the transaction may run again for,
    /// and a store's error as it is; any other kept in `kept`, which [`recover`] takes back once the transaction has
    /// failed with it.
    pub fn into_failure(self, kept: &mut Option<Error>) -> Failure {
        match self {
            Error::Sql(e) => Failure::Sql(e),
            Error::Store(e) => Failure::Thrown(e),
            other => {
                *kept = Some(other);
                Failure::Thrown(StoreError::IllegalState(KEPT.to_string()))
            }
        }
    }
}

/// The store error a failure kept by [`Error::into_failure`] stands in as.
const KEPT: &str = "an admin error, kept beside the transaction";

/// The error a transaction failed with: the one `kept` holds where it stands in for it ([`Error::into_failure`]).
pub fn recover(f: StoreError, kept: &mut Option<Error>) -> Error {
    match kept.take() {
        Some(e) if f == StoreError::IllegalState(KEPT.to_string()) => e,
        _ => Error::Store(f),
    }
}

/// A refusal as an error.
pub fn refuse<T>(kind: Refusal, message: impl Into<String>) -> Result<T, Error> {
    Err(Error::Refused(Refused::new(kind, message)))
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Refused(r) => write!(f, "{r}"),
            Error::Sql(e) => write!(f, "{}", e.message),
            Error::Store(e) => write!(f, "{e}"),
            Error::Thrown(t) => write!(f, "{t}"),
            Error::Hosted(h) => write!(f, "{h}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<Refused> for Error {
    fn from(r: Refused) -> Error {
        Error::Refused(r)
    }
}

impl From<SqlError> for Error {
    fn from(e: SqlError) -> Error {
        Error::Sql(e)
    }
}

impl From<StoreError> for Error {
    fn from(e: StoreError) -> Error {
        Error::Store(e)
    }
}

impl From<Fault> for Error {
    fn from(e: Fault) -> Error {
        Error::Thrown(e)
    }
}

impl From<Failure> for Error {
    fn from(f: Failure) -> Error {
        match f {
            Failure::Sql(e) => Error::Sql(e),
            Failure::Thrown(e) => Error::Store(e),
        }
    }
}

/// `db.tx(work)`: `work` in one transaction, run again on a deadlock, a serialization failure or a connection lost
/// before the commit; whatever else it fails with comes out as it was made.
pub fn tx<T>(db: &Database, mut work: impl FnMut(&mut Conn) -> Result<T, Error>) -> Result<T, Error> {
    let mut kept = None;
    let out = db.tx(|c| {
        kept = None;
        work(c).map_err(|e| e.into_failure(&mut kept))
    });
    out.map_err(|f| recover(f, &mut kept))
}

/// `db.snapshot(work)`: [`tx`] in a read-only repeatable-read transaction.
pub fn snapshot<T>(db: &Database, mut work: impl FnMut(&mut Conn) -> Result<T, Error>) -> Result<T, Error> {
    let mut kept = None;
    let out = db.snapshot(|c| {
        kept = None;
        work(c).map_err(|e| e.into_failure(&mut kept))
    });
    out.map_err(|f| recover(f, &mut kept))
}

/// The wall clock, or a live world's wall time: epoch milliseconds.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// `Accounts.RealmRules`: what the accounts layer reads of a realm's conf: its name flags
/// (`char_name_can_contain_mod`, `char_name_can_equal_global`) and how its combat level counts ranged, magic and
/// prayer (`combat_level_non_melee_mask`), -1 where the conf divides good and evil skills, which no combat level is
/// modelled for; its experience rates (`combat_exp_rate`, `skilling_exp_rate`); its game tick (`game_tick`, ms); how
/// many skills its characters have (`SkillTable.of(conf).count()`); and how many players a world of it takes
/// (`max_players`); and whether its characters may be iron men, by the tutorial's Iron Man (`spawn_iron_man_npcs`,
/// IronMan.java:74) or the character design screen (`character_creation_mode` 1,
/// PlayerAppearanceUpdater.java:115-117), either of which offers all three modes; and whether its worlds take the
/// authentic clients, which a conf with `want_custom_sprites` refuses (LoginRequest.java:224-226); and whether it has
/// the auction house (`spawn_auction_npcs`, docs/auction-house.md).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RealmRules {
    pub can_contain_mod: bool,
    pub can_equal_global: bool,
    pub combat_mask: i32,
    pub combat_xp_rate: f64,
    pub skilling_xp_rate: f64,
    pub tick_ms: i32,
    pub skills: i32,
    pub max_players: i32,
    pub iron_man: bool,
    pub authentic_clients: bool,
    pub auction_house: bool,
}

impl RealmRules {
    /// Upstream's defaults (ServerConfiguration.java:528-529): neither name flag; every skill in the combat level; 1x;
    /// a 640 ms tick (ServerConfiguration.java:408); the authentic eighteen skills; 2,000 players
    /// (ServerConfiguration.java:435); no iron men (ServerConfiguration.java:468, 578); no custom sprites, so the
    /// authentic clients; no auction house (ServerConfiguration.java:577).
    pub const DEFAULT: RealmRules = RealmRules {
        can_contain_mod: false,
        can_equal_global: false,
        combat_mask: 7,
        combat_xp_rate: 1.0,
        skilling_xp_rate: 1.0,
        tick_ms: 640,
        skills: 18,
        max_players: 2000,
        iron_man: false,
        authentic_clients: true,
        auction_house: false,
    };
}

/// `Accounts.viewable`: whether a staff member of group `staff` may view as a user of group `rank`: a player always,
/// else a group below their own, as a staff command refuses its target (Moderator.java:1240-1245, Event.java:1037).
pub fn viewable(staff: i32, rank: i32) -> bool {
    rank == USER || staff < rank
}

/// `Accounts.bannedAt`: whether a user whose `banned_until_ms` is `until` is banned at `now`, as a game login refuses
/// one (LoginRequest.java:254-263): for good, or until a time to come.
pub fn banned_at(until: i64, now: i64) -> bool {
    until == -1 || until > now
}

/// `Accounts.passwordRule`: registration's password length (CharacterCreateRequest.java:166), and no space at either
/// end, which no login keeps: every family's login reads its password trimmed.
pub fn password_rule(password: Option<&str>) -> Option<String> {
    let Some(password) = password else {
        return Some("a password is 4 to 20 characters".to_string());
    };
    let length = fastrsc_java::string::length(password);
    if !(4..=20).contains(&length) {
        return Some("a password is 4 to 20 characters".to_string());
    }
    if fastrsc_java::string::strip(password) != password {
        return Some("a password has no space at either end".to_string());
    }
    None
}

/// `Accounts.NameCheck`: whether a name can be taken, and why not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameCheck {
    pub name: String,
    pub available: bool,
    pub reason: Option<String>,
}

/// `Accounts.Account`: an account as the operator sees it: its group, ban and mutes its user's (`user_id`), in every
/// realm, the ban's end `banned_until` (0 none, -1 for good, else epoch milliseconds) and the mute keys' values (0 for
/// none, -1 for good).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub id: i64,
    pub username: String,
    pub former_name: String,
    pub created_at: i64,
    pub creation_ip: String,
    pub sessions: Vec<Session>,
    pub group: i32,
    pub group_name: String,
    pub banned_until: i64,
    pub mute_expires: i64,
    pub global_mute: i64,
    pub characters: Vec<Character>,
    pub former_names: Vec<FormerName>,
    pub imports: Vec<Import>,
    pub user_id: i64,
}

/// `Accounts.Session`: a world holding one of the account's sessions, one a realm; `live` while that world is up with
/// a fresh heartbeat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub world: i32,
    pub world_name: String,
    pub live: bool,
}

/// `Accounts.Character`: a character, one per realm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Character {
    pub realm: String,
    pub id: i64,
    pub last_login: i64,
    pub last_ip: String,
}

/// `Accounts.Ban`: a ban's end: epoch milliseconds, -1 for good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ban {
    pub until: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormerName {
    pub name: String,
    pub change_type: i32,
    pub changed_at: i64,
    pub changed_by: String,
    pub reason: String,
}

/// `Accounts.Import`; `realm` none where the import's realm is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub id: i64,
    pub source_server: String,
    pub source_account: i64,
    pub source_username: String,
    pub realm: Option<String>,
}

/// `Accounts.GroupChange`: a group set: the group before and after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupChange {
    pub username: String,
    pub before: i32,
    pub after: i32,
}

/// `Accounts.Mute`: a mute set: its end, epoch milliseconds, -1 for good, 0 lifted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mute {
    pub until: i64,
    pub global_only: bool,
}

/// `Accounts.Rename`: a rename: the names, the change type (UsernameChangeType.java:6-13), what the account keeps as
/// its former name, and whether it waits for the player's logout on the world holding it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rename {
    pub from: String,
    pub to: String,
    pub change_type: i32,
    pub former_name: String,
    pub at_logout: bool,
}

const VOLUNTARY: i32 = 0;
const INAPPROPRIATE: i32 = 1;
const CAPITALIZATION: i32 = 2;
const OWNER: i32 = 0;

/// `ImportPolicy.GROUPS.getOrDefault(rank, "unknown")`.
pub fn group_name(rank: i32) -> String {
    import_policy::groups(rank).unwrap_or("unknown").to_string()
}

fn illegal_state(message: impl Into<String>) -> Error {
    Error::Thrown(Fault::illegal_state(message))
}

/// `Accounts`: the operator's account tools over the deployment's store and bus.
pub struct Accounts {
    deployment: Deployment,
    db: Database,
    keys: CacheKeys,
    realms: Vec<(String, RealmRules)>,
    importer: ImporterOf,
    trusted: Trusted,
    scratch: PathBuf,
    clock: Clock,
    login_history: LoginHistoryReads,
    staff_reads: Arc<StaffReads>,
    launchers: Launchers,
    users: Users,
    ip_bans: IpBans,
    scripts: ScriptFiles,
    hosted: HostedBots,
    /// `public_clients_only`, as [`Accounts::address_rules`] set it: off, upstream's, until then.
    public_only: AtomicBool,
    /// The names of `operator_local_accounts`, as [`Accounts::address_rules`] set them: none until then.
    operator_local: RwLock<NameRule>,
}

/// A rule over accounts' names: whether it holds for one.
pub type NameRule = Arc<dyn Fn(&str) -> bool + Send + Sync>;

impl Accounts {
    /// `realms`: every realm of the deployment, with its conf's name flags: a name passes every realm's rules.
    /// `importer`: the importer an export goes through, made when an export comes. `trusted`: the keys a website
    /// export must be signed by. `scratch`: where an export's database is written while it is read. `clock`: epoch
    /// milliseconds: the wall clock, a live world's wall time.
    pub fn new(
        deployment: Deployment,
        realms: Vec<(String, RealmRules)>,
        importer: ImporterOf,
        trusted: Trusted,
        scratch: PathBuf,
        clock: Clock,
    ) -> Arc<Accounts> {
        let db = deployment.db().clone();
        Arc::new_cyclic(|me: &Weak<Accounts>| Accounts {
            keys: CacheKeys::new(db.clone()),
            login_history: LoginHistoryReads::new(db.clone()),
            launchers: Launchers::new(me.clone(), db.clone(), clock.clone()),
            users: Users::new(me.clone(), db.clone(), clock.clone()),
            ip_bans: IpBans::new(me.clone(), db.clone(), clock.clone()),
            scripts: ScriptFiles::new(db.clone()),
            hosted: HostedBots::new(db.clone(), deployment.expiry()),
            staff_reads: Arc::new(StaffReads::new(
                deployment.clone(),
                me.clone(),
                db.clone(),
                staff_reads::LOG_TIMEOUT,
                clock.clone(),
            )),
            deployment,
            db,
            realms,
            importer,
            trusted,
            scratch,
            clock,
            public_only: AtomicBool::new(false),
            operator_local: RwLock::new(Arc::new(|_: &str| false)),
        })
    }

    /// The realm's rules, its conf's ([`RealmRules`]); upstream's defaults for a realm the deployment does not name.
    pub fn rules(&self, realm: &str) -> RealmRules {
        self.realms.iter().find(|(r, _)| r == realm).map_or(RealmRules::DEFAULT, |(_, rules)| *rules)
    }

    /// The deployment's address rules, its worlds' (`public_clients_only`, `operator_local_accounts`): which addresses
    /// relate users and take IP bans and mutes (`ClientAddresses.relatable`), as on the worlds, and which names a user
    /// may not take, as a world's registration may not.
    /// A deliberate deviation (design §2, D-public-clients).
    pub fn address_rules(&self, public_only: bool, operator_local: NameRule) {
        self.public_only.store(public_only, Ordering::SeqCst);
        *self.operator_local.write().unwrap_or_else(|e| e.into_inner()) = operator_local;
    }

    /// `public_clients_only` on, whatever the worlds' confs say: the website's own (`map.public_clients_only`).
    pub fn public_clients_only(&self) {
        self.public_only.store(true, Ordering::SeqCst);
    }

    /// `public_clients_only` ([`Accounts::address_rules`]).
    pub fn public_only(&self) -> bool {
        self.public_only.load(Ordering::SeqCst)
    }

    /// Whether `name` is one of `operator_local_accounts`, which the operator's tools alone make.
    pub fn operator_local(&self, name: &str) -> bool {
        let test = self.operator_local.read().unwrap_or_else(|e| e.into_inner()).clone();
        test(name)
    }

    /// The launcher's and runners' sessions (docs/launcher.md §4).
    pub fn launchers(&self) -> &Launchers {
        &self.launchers
    }

    /// The users who own the accounts (`Users`).
    pub fn users(&self) -> &Users {
        &self.users
    }

    /// The deployment's IP bans and IP mutes for the staff pages (`IpBans`).
    pub fn ip_bans(&self) -> &IpBans {
        &self.ip_bans
    }

    /// The users' bot script files (docs/hosted-engine.md §12.1).
    pub fn scripts(&self) -> &ScriptFiles {
        &self.scripts
    }

    /// The users' hosted bots (docs/hosted-engine.md §12.2).
    pub fn hosted(&self) -> &HostedBots {
        &self.hosted
    }

    /// The deployment's session expiry: a world whose heartbeat is older holds no live session.
    pub fn expiry(&self) -> Duration {
        self.deployment.expiry()
    }

    /// The login history's reads, which [`StaffReads`] alone calls: what a group may see of them is its to decide.
    pub fn login_history(&self) -> &LoginHistoryReads {
        &self.login_history
    }

    /// The deployment's cache key dictionary as the tools hold it.
    pub fn keys(&self) -> &CacheKeys {
        &self.keys
    }

    /// The staff reads on the deployment's own pool, as the admin API serves the login history; a host serving the log
    /// search makes its own on a pool of its own ([`StaffReads`]).
    pub fn staff_reads(&self) -> Arc<StaffReads> {
        self.staff_reads.clone()
    }

    /// The deployment these accounts are, whose store and bus the admin module's other changes go through.
    pub fn deployment(&self) -> &Deployment {
        &self.deployment
    }

    /// The clock the accounts read: epoch milliseconds.
    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    fn expiry_seconds(&self) -> P {
        P::Double(self.deployment.expiry().as_millis() as f64 / 1000.0)
    }

    // ---- reads ----

    pub fn lookup(&self, name: &str) -> Result<Account, Error> {
        snapshot(&self.db, |c| self.lookup_in(c, name))
    }

    /// `lookup(Connection, String)`: [`Accounts::lookup`] inside `c`'s transaction.
    pub fn lookup_in(&self, c: &mut Conn, name: &str) -> Result<Account, Error> {
        let Some(i) = row(c, name)? else {
            return Err(not_found(name));
        };
        let mut sessions = Vec::new();
        for rs in c.query(
            "SELECT s.world, coalesce(w.name, ''), w.up AND w.instance = s.instance AND w.heartbeat > now() - make_interval(secs => ?) FROM game_sessions s LEFT JOIN worlds w ON w.number = s.world WHERE s.account_id = ? AND s.world IS NOT NULL ORDER BY s.realm",
            &[self.expiry_seconds(), P::Long(i.id)],
        )? {
            sessions.push(Session { world: get::int(&rs, 1)?, world_name: get::string(&rs, 2)?, live: get::bool(&rs, 3)? });
        }
        let (mute_expires, global_mute) = {
            let rows =
                c.query("SELECT mute_until_ms, global_mute_until_ms FROM users WHERE id = ?", &[P::Long(i.user)])?;
            let rs = rows.first().ok_or_else(|| {
                SqlError::new(Some("24000"), "ResultSet not positioned properly, perhaps you need to call next.")
            })?;
            (get::long(rs, 1)?, get::long(rs, 2)?)
        };
        let mut characters = Vec::new();
        for rs in c.query(
            "SELECT r.name, ch.id, ch.last_login_ws, ch.last_ip FROM characters ch JOIN realms r ON r.id = ch.realm WHERE ch.account_id = ? ORDER BY r.name",
            &[P::Long(i.id)],
        )? {
            characters.push(Character {
                realm: get::string(&rs, 1)?,
                id: get::long(&rs, 2)?,
                last_login: get::long(&rs, 3)?,
                last_ip: get::string(&rs, 4)?,
            });
        }
        let mut former_names = Vec::new();
        for rs in c.query(
            "SELECT former_name, change_type, changed_ws, changed_by, reason FROM account_former_names WHERE account_id = ? ORDER BY ord",
            &[P::Long(i.id)],
        )? {
            former_names.push(FormerName {
                name: get::string(&rs, 1)?,
                change_type: get::int(&rs, 2)?,
                changed_at: get::long(&rs, 3)?,
                changed_by: get::string(&rs, 4)?,
                reason: get::string(&rs, 5)?,
            });
        }
        let mut imports = Vec::new();
        for rs in c.query(
            "SELECT i.id, i.source_server, i.source_account, i.source_username, r.name FROM imports i LEFT JOIN realms r ON r.id = i.realm WHERE i.account_id = ? AND i.outcome = 'imported' ORDER BY i.id",
            &[P::Long(i.id)],
        )? {
            imports.push(Import {
                id: get::long(&rs, 1)?,
                source_server: get::string(&rs, 2)?,
                source_account: get::long(&rs, 3)?,
                source_username: get::string(&rs, 4)?,
                realm: get::opt_string(&rs, 5)?,
            });
        }
        Ok(Account {
            id: i.id,
            username: i.username,
            former_name: i.former_name,
            created_at: i.created_at,
            creation_ip: i.creation_ip,
            sessions,
            group: i.rank,
            group_name: group_name(i.rank),
            banned_until: i.banned,
            mute_expires,
            global_mute,
            characters,
            former_names,
            imports,
            user_id: i.user,
        })
    }

    // ---- changes ----

    /// The game password of the account's user, which every account of the user logs in with, hashed as a password
    /// change hashes it under the user's legacy salt, whoever is online: only a login reads it, and no world writes it
    /// back (docs/account-changes.md §4.8). An account change of each of the user's accounts.
    pub fn set_password(&self, name: &str, password: &str) -> Result<(), Error> {
        if let Some(bad) = password_rule(Some(password)) {
            return refuse(Refusal::Rules, bad);
        }
        let Some(found) = snapshot(&self.db, |c| Ok(row(c, name)?))? else {
            return Err(not_found(name));
        };
        let hash = password_hash(&found.username, password, &found.salt)?;
        let mut after = Vec::new();
        tx(&self.db, |c| {
            after.clear();
            let i = row(c, name)?;
            let Some(i) = i.filter(|i| i.id == found.id && i.user == found.user && i.salt == found.salt) else {
                return refuse(Refusal::Rules, format!("{name} changed while its password was being set: try again"));
            };
            let detail = format!("{{\"account\": {}}}", json::write(&Value::from(i.username.as_str())));
            account_rows::change_user(
                c,
                i.user,
                Some(&hash),
                Some(&i.salt),
                None,
                Some("operator"),
                None,
                "password",
                &detail,
                &mut |c, m| self.within(c, &mut after, m),
            )?;
            Ok(())
        })?;
        self.flush(after)
    }

    /// `::setgroup`'s change (Event.java:986-1055) of the account's rank, in every realm: the group by id or by name
    /// ignoring case, one of upstream's (Group.java:20-30), and the issuer's limits with the operator as the Owner, so
    /// a group must be below the issuer's and the account's group below it too (:1034), tested on the locked row: no
    /// one is made an Owner, and no Owner's group changed, unless `owner` says the operator means it. A player online
    /// takes it where it plays.
    pub fn set_group(&self, name: &str, group: &str, owner: bool) -> Result<GroupChange, Error> {
        let to = group_of(group)?;
        self.change(
            |c| {
                let a = lock(c, name)?;
                if !owner && (to <= OWNER || a.rank <= OWNER) {
                    return refuse(
                        Refusal::Rules,
                        if to <= OWNER {
                            "no one is made an Owner without --owner (::setgroup allows it no one)".to_string()
                        } else {
                            format!(
                                "{} is an Owner: their group changes only with --owner (::setgroup allows it no one)",
                                a.username
                            )
                        },
                    );
                }
                Ok(Some(a))
            },
            account_change(name, Some(to), None, Vec::new(), false, Some("operator"), "setgroup"),
            |a, s| GroupChange { username: s.username.clone(), before: a.map_or(0, |a| a.rank), after: s.rank },
        )
    }

    /// A ban of the account, in every realm: `::ban`'s ends (Moderator.java, banPlayer: -1 for good, else now plus
    /// the minutes), which a login reads as 12 or 11 (LoginRequest.java:254-263). A player online is kicked where its
    /// session is held, as upstream's world kicks its own (GameDatabase.java:467-469).
    pub fn ban(&self, name: &str, minutes: i64, by: Option<&str>) -> Result<Ban, Error> {
        if minutes != -1 && minutes <= 0 {
            return refuse(Refusal::Rules, "a ban is -1 minutes (for good) or more than 0; unban lifts one");
        }
        let until = if minutes == -1 { -1 } else { self.now().wrapping_add(minutes.wrapping_mul(60_000)) };
        self.change(
            |_| Ok(None),
            account_change(name, None, Some(until), Vec::new(), true, by, "ban"),
            |_, s| Ban { until: s.banned },
        )
    }

    /// The account's ban lifted: 1 when it had one, else 0. A player online plays on.
    pub fn unban(&self, name: &str) -> Result<i32, Error> {
        self.change(
            |c| Ok(Some(lock(c, name)?)),
            account_change(name, None, Some(0), Vec::new(), false, Some("operator"), "unban"),
            |a, _| if a.is_some_and(|a| a.banned == 0) { 0 } else { 1 },
        )
    }

    /// The account change `change` in one transaction after `check`, which may lock the account's row and refuse on
    /// what it holds; every running world told as it commits. `result` reads `check`'s row and the state after.
    fn change<T>(
        &self,
        mut check: impl FnMut(&mut Conn) -> Result<Option<Locked>, Error>,
        change: AccountChange,
        result: impl Fn(Option<&Locked>, &AccountState) -> T,
    ) -> Result<T, Error> {
        let mut after = Vec::new();
        let t = tx(&self.db, |c| {
            after.clear();
            let before = check(c)?;
            let o = account_rows::change(c, &change, 0, &mut |c, m| self.within(c, &mut after, m), None)?;
            let s = match (o.changed, o.state) {
                (Changed::Made, Some(s)) => s,
                _ => return Err(not_found(&change.username)),
            };
            Ok(result(before.as_ref(), &s))
        })?;
        self.flush(after)?;
        Ok(t)
    }

    /// `m` on the bus inside `c`'s transaction when the bus is the database's, else after it commits.
    pub fn within(&self, c: &mut Conn, after: &mut Vec<Message>, m: Message) -> Result<(), Failure> {
        if !self.deployment.bus().announce_within(c, &m)? {
            after.push(m);
        }
        Ok(())
    }

    /// An offline mute (PlayerModerator.java:293-371) of the account, in every realm: `mute_expires` and `global_mute`
    /// (a regular mute covers global chat too, :303-309), or `global_mute` alone, the user's: -1 for good, 0 lifts it,
    /// else now plus the minutes (GameDatabase.java:1108-1127). A player online takes it where it plays.
    pub fn mute(&self, name: &str, minutes: i64, global_only: bool) -> Result<Mute, Error> {
        if minutes < -1 {
            return refuse(Refusal::Rules, "a mute is -1 minutes (for good), 0 (lifted) or more");
        }
        let until =
            if minutes == -1 || minutes == 0 { minutes } else { self.now().wrapping_add(minutes.wrapping_mul(60_000)) };
        let flags: &[Flag] = if global_only { &[Flag::GlobalMute] } else { &[Flag::MuteExpires, Flag::GlobalMute] };
        let keys = flags
            .iter()
            .map(|f| FlagChange {
                flag: *f,
                value: CacheValue::Long(until),
                mode: FlagMode::Set,
                expected: CacheValue::Null,
            })
            .collect();
        self.change(
            |_| Ok(None),
            account_change(name, None, None, keys, false, Some("operator"), "mute"),
            |_, _| Mute { until, global_only },
        )
    }

    /// The account's session rows locked, one a character, made first where missing, in realm order: the world
    /// holding one, a world whose heartbeat is stale or that is down before a live one, the first realm's of each;
    /// none when every one is free.
    fn lock_sessions(&self, c: &mut Conn, account: i64) -> Result<Option<Held>, Error> {
        c.update(
            "INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE account_id = ? ORDER BY realm ON CONFLICT DO NOTHING",
            &[P::Long(account)],
        )?;
        let mut out: Option<Held> = None;
        for rs in c.query(
            "SELECT s.world, coalesce(w.name, ''), coalesce(w.up AND w.instance = s.instance AND w.heartbeat > now() - make_interval(secs => ?), false), a.username, s.epoch FROM game_sessions s JOIN accounts a ON a.id = s.account_id LEFT JOIN worlds w ON w.number = s.world WHERE s.account_id = ? ORDER BY s.realm FOR UPDATE OF s",
            &[self.expiry_seconds(), P::Long(account)],
        )? {
            let Some(world) = get::opt_int(&rs, 1)? else {
                continue;
            };
            let h = Held {
                world,
                world_name: get::string(&rs, 2)?,
                live: get::bool(&rs, 3)?,
                epoch: get::long(&rs, 5)?,
            };
            if out.as_ref().is_none_or(|o| o.live && !h.live) {
                out = Some(h);
            }
        }
        Ok(out)
    }

    /// The account messages for the running worlds' account indexes: inside `c`'s transaction on a bus in the
    /// database, else into `after`, for [`Accounts::flush`] once it commits.
    fn announce(&self, c: &mut Conn, after: &mut Vec<Message>, a: &wire::Account) -> Result<(), Error> {
        let body = wire::account(a)?;
        let m = Message::of(EVERY_WORLD, wire::ACCOUNT, body);
        if !self.deployment.bus().announce_within(c, &m)? {
            after.push(m);
        }
        Ok(())
    }

    pub fn flush(&self, after: Vec<Message>) -> Result<(), Error> {
        for m in after {
            self.deployment.bus().announce(m)?;
        }
        Ok(())
    }

    // ---- the world map's sessions ----

    /// A website login by the provider login `login` of the user `user`, which the caller has just proved (an OAuth
    /// grant) (docs/2026-11-24-world-map.md §3.2, §6.13, §6.15): of any user, a banned one's too (its session a
    /// player's, with no staff capability: a ban refuses the game's login alone), of a staff member's rank unless the
    /// policy takes every user's. It starts the user's session, naming the login, so unlinking it ends the session: a
    /// new random token, of which the `website_sessions` row keeps only the SHA-256, and a staff row ([`MAP_SESSION`],
    /// `{"event": "login", "session": <id>, "peer": <the viewer's address>}`). Refused ([`Refusal::Denied`]) for a
    /// login that is not the user's, and for a user who is not staff while the policy takes staff alone.
    pub fn user_login(
        &self,
        user: i64,
        login: i64,
        peer: Option<&str>,
        user_agent: Option<&str>,
        policy: &MapPolicy,
    ) -> Result<MapSession, Error> {
        let where_ = map_field("peer", peer)?;
        let agent = agent(user_agent);
        let staff = snapshot(&self.db, |c| {
            let rows = c.query(
                "SELECT u.rank FROM users u JOIN user_logins l ON l.user_id = u.id WHERE u.id = ? AND l.id = ?",
                &[P::Long(user), P::Long(login)],
            )?;
            match rows.first() {
                Some(rs) => {
                    let rank = get::int(rs, 1)?;
                    Ok(Some(staff_rule_rows::read_in(c)?.staff(rank)))
                }
                None => Ok(None),
            }
        })?;
        let Some(staff) = staff.filter(|s| policy.players || *s) else {
            return refuse(Refusal::Denied, "no such login");
        };
        self.start(user, login, staff, &where_, &agent, policy)
    }

    /// An ordinary website session of user `user`, minted by the operator (the admin API's `POST
    /// /v1/users/{user}/sessions`) while the policy has [`MapPolicy::operator_sessions`] on: no login of the user's
    /// signs it in, it shows on their Sessions card as the operator's ([`OPERATOR_VIA`]) under `label`, they can revoke
    /// it as any other, and it holds for `lifetime_ms` (whole hours, 1 h to [`OPERATOR_SESSION_MAX`]) whatever its use,
    /// the website's own idle and longest lengths applying too, and only while the policy keeps operator sessions on
    /// (`MapRow::ended`). A staff row (`operator_session`) names the user, the session and its label, never its token.
    /// Its token, the cookie's value, is in the answer alone. Refused with operator sessions off and for a user banned
    /// ([`Refusal::Forbidden`]), and for a lifetime or a label out of range ([`Refusal::Rules`]).
    pub fn operator_session(
        &self,
        user: i64,
        lifetime_ms: i64,
        label: Option<&str>,
        policy: &MapPolicy,
    ) -> Result<MapSession, Error> {
        if !policy.operator_sessions {
            return refuse(Refusal::Forbidden, "operator sessions are off (site.operator_sessions)");
        }
        if lifetime_ms < 3_600_000
            || lifetime_ms > OPERATOR_SESSION_MAX.as_millis() as i64
            || lifetime_ms % 3_600_000 != 0
        {
            return refuse(Refusal::Rules, format!("hours is 1 to {}", OPERATOR_SESSION_MAX.as_secs() / 3600));
        }
        let named = fastrsc_java::string::strip(label.unwrap_or("")).to_string();
        if named.is_empty()
            || fastrsc_java::string::length(&named) > MAX_OPERATOR_LABEL
            || named.chars().any(char::is_control)
        {
            return refuse(Refusal::Rules, format!("label is 1 to {MAX_OPERATOR_LABEL} characters"));
        }
        let id = session_id(16)?;
        let token = token()?;
        let now = self.now();
        let until = now + lifetime_ms;
        tx(&self.db, |c| {
            let rows = c.query("SELECT rank, banned_until_ms FROM users WHERE id = ? FOR UPDATE", &[P::Long(user)])?;
            let Some(rs) = rows.first() else {
                return refuse(Refusal::NotFound, format!("no user #{user}"));
            };
            if banned_at(get::long(rs, 2)?, now) {
                return refuse(Refusal::Forbidden, format!("user #{user} is banned"));
            }
            let rank = get::int(rs, 1)?;
            let group_staff = staff_rule_rows::read_in(c)?.staff(rank);
            c.update(
                "INSERT INTO website_sessions (id, token_sha256, user_id, login_id, staff, created_ms, last_seen_ms, expires_ms, peer, user_agent, operator_until_ms, label) VALUES (?, ?, ?, NULL, ?, ?, ?, ?, '', '', ?, ?)",
                &[
                    P::str(&id),
                    P::Bytes(Some(sha256(&token))),
                    P::Long(user),
                    P::Bool(group_staff),
                    P::Long(now),
                    P::Long(now),
                    P::Long(until),
                    P::Long(until),
                    P::str(&named),
                ],
            )?;
            let d = Value::map()
                .with("event", "login")
                .with("session", id.as_str())
                .with("until_ms", until.to_string())
                .with("label", named.as_str());
            account_rows::staff_row_of_user(
                c,
                0,
                None,
                Some("operator"),
                None,
                None,
                Some(user),
                Some("operator_session"),
                &json::write(&d),
            )?;
            Ok(())
        })?;
        let s = snapshot(&self.db, |c| {
            let r = map_row(c, "s.id = ?", &[P::str(&id)], false)?;
            self.session(r.as_ref(), until, now)
        })?;
        Ok(MapSession { token: Some(token), ..s })
    }

    /// The operator's end of user `user`'s operator session `session` (the admin API's `DELETE
    /// /v1/users/{user}/sessions/{id}`), as its user's revoke on the Sessions card ends it
    /// ([`Accounts::end_session_of`]): false for no such operator session of theirs.
    pub fn end_operator_session(&self, user: i64, session: &str) -> Result<bool, Error> {
        let operator = snapshot(&self.db, |c| {
            Ok(map_row(c, "s.id = ?", &[P::str(session)], false)?.is_some_and(|r| r.operator()))
        })?;
        Ok(operator && self.end_session_of(user, session, Some("revoked by the operator"))?)
    }

    /// A website session of user `user` for the staff member `staff` to use the website as that user signs in to it
    /// (docs/staff-pages.md, View as): an ordinary session of the user's in all but three things. No login of the
    /// user's signs it in; it holds for [`VIEW_AS`] whatever its use, and ends sooner when the staff member's user no
    /// longer may start one (its group, a ban, the user's group at or above theirs) or is deleted; and it is no proof of
    /// a sign-in (`Users.STEP_UP_MS`), so nothing that needs one is done under it. A staff row ([`VIEW_AS_ACTION`])
    /// names the staff member, the user, the session, until when and the staff member's address; its end another. Its
    /// token is in the answer alone. Refused ([`Refusal::Forbidden`]) below `Capability::ViewAs`, under a View as
    /// session, for the staff member's own user, a user whose group is not below theirs (a player's always is), and a
    /// user who is not staff while the policy takes staff's logins alone.
    pub fn view_as(
        &self,
        staff: &StaffActor,
        user: i64,
        user_agent: Option<&str>,
        policy: &MapPolicy,
    ) -> Result<MapSession, Error> {
        let where_ = map_field("peer", Some(staff.peer()))?;
        let agent = agent(user_agent);
        if staff.provider() == VIEW_AS_VIA {
            return refuse(Refusal::Forbidden, "not under View as");
        }
        let id = session_id(16)?;
        let token = token()?;
        let now = self.now();
        let until = now + VIEW_AS.as_millis() as i64;
        tx(&self.db, |c| {
            let rules = staff_rule_rows::read_in(c)?;
            if !rules.allows(staff.group(), Capability::ViewAs) {
                return refuse(
                    Refusal::Forbidden,
                    format!("{}'s group ({}) may not {}", staff.name(), staff.group(), Capability::ViewAs.key()),
                );
            }
            let rows = c.query("SELECT rank, handle FROM users WHERE id = ? FOR UPDATE", &[P::Long(user)])?;
            let Some(rs) = rows.first() else {
                return refuse(Refusal::NotFound, "no such user");
            };
            let rank = get::int(rs, 1)?;
            let handle = get::string(rs, 2)?;
            if user == staff.user_id() {
                return refuse(Refusal::Forbidden, "not as yourself");
            }
            if !viewable(staff.group(), rank) {
                return refuse(
                    Refusal::Forbidden,
                    format!("user {handle}'s group ({rank}) is not below {}'s ({})", staff.name(), staff.group()),
                );
            }
            let group_staff = rules.staff(rank);
            if !group_staff && !policy.players {
                return refuse(Refusal::Forbidden, "the website takes staff's logins alone");
            }
            c.update(
                "INSERT INTO website_sessions (id, token_sha256, user_id, login_id, staff, created_ms, last_seen_ms, expires_ms, peer, user_agent, operator_until_ms, viewed_by) VALUES (?, ?, ?, NULL, ?, ?, ?, ?, ?, ?, ?, ?)",
                &[
                    P::str(&id),
                    P::Bytes(Some(sha256(&token))),
                    P::Long(user),
                    P::Bool(group_staff),
                    P::Long(now),
                    P::Long(now),
                    P::Long(until),
                    P::str(&where_),
                    P::str(&agent),
                    P::Long(until),
                    P::Long(staff.user_id()),
                ],
            )?;
            let d = Value::map()
                .with("event", "start")
                .with("session", id.as_str())
                .with("as", handle.as_str())
                .with("until_ms", until)
                .with("by_session", staff.session())
                .with("peer", where_.as_str());
            account_rows::staff_row_of_user(
                c,
                0,
                None,
                Some(staff.name()),
                None,
                Some(staff.user_id()),
                Some(user),
                Some(VIEW_AS_ACTION),
                &json::write(&d),
            )?;
            Ok(())
        })?;
        let s = snapshot(&self.db, |c| {
            let r = map_row(c, "s.id = ?", &[P::str(&id)], false)?;
            self.session(r.as_ref(), until, now)
        })?;
        Ok(MapSession { token: Some(token), ..s })
    }

    fn start(
        &self,
        user: i64,
        login: i64,
        group_staff: bool,
        where_: &str,
        agent: &str,
        policy: &MapPolicy,
    ) -> Result<MapSession, Error> {
        let id = session_id(16)?;
        let token = token()?;
        let now = self.now();
        let expires = (now + policy.idle.as_millis() as i64).min(now + policy.max.as_millis() as i64);
        let mut after = Vec::new();
        tx(&self.db, |c| {
            after.clear();
            // A renewal never moves expires_ms past the login plus the longest length, so it alone finds every lapsed
            // row.
            let lapsed = map_rows(c, "s.expires_ms <= ?", &[P::Long(now)], true)?;
            for r in &lapsed {
                let why = r.ended(now, policy);
                self.end_row(c, r, why.unwrap_or("expired"), &mut after)?;
            }
            c.update(
                "INSERT INTO website_sessions (id, token_sha256, user_id, login_id, staff, created_ms, last_seen_ms, expires_ms, peer, user_agent) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                &[
                    P::str(&id),
                    P::Bytes(Some(sha256(&token))),
                    P::Long(user),
                    P::Long(login),
                    P::Bool(group_staff),
                    P::Long(now),
                    P::Long(now),
                    P::Long(expires),
                    P::str(where_),
                    P::str(agent),
                ],
            )?;
            c.update("UPDATE user_logins SET last_used_ms = ? WHERE id = ?", &[P::Long(now), P::Long(login)])?;
            Ok(())
        })?;
        self.flush(after)?;
        let s = tx(&self.db, |c| {
            let r = map_row(c, "s.id = ?", &[P::str(&id)], false)?;
            let Some(row) = r.as_ref() else {
                return Err(Error::Thrown(Fault::null_pointer()));
            };
            session_row(c, row, &map_detail("login", &id, "peer", where_))?;
            self.session(r.as_ref(), expires, now)
        })?;
        Ok(MapSession { token: Some(token), ..s })
    }

    /// The live session whose token is `token`, renewed: its expiry moved to `idle` from now, never past `max` from
    /// its login. None for a token no session has, and for a session that expired or no longer holds, which is ended
    /// (its row deleted, and an end staff row written): see `MapRow::ended`. A ban ends nothing: it answers the
    /// session as staff's no more.
    pub fn map_resolve(&self, token: Option<&str>, policy: &MapPolicy) -> Result<Option<MapSession>, Error> {
        let Some(token) = token.filter(|t| map_token(t)) else {
            return Ok(None);
        };
        let digest = sha256(token);
        let mut after = Vec::new();
        let resolved = tx(&self.db, |c| {
            after.clear();
            let Some(r) = map_row(c, "s.token_sha256 = ?", &[P::Bytes(Some(digest.clone()))], true)? else {
                return Ok(None);
            };
            let now = self.now();
            if let Some(ended) = r.ended(now, policy) {
                self.end_row(c, &r, ended, &mut after)?;
                return Ok(None);
            }
            let mut expires = r.expires_ms;
            if now - r.last_seen_ms >= MAP_RENEW_MS {
                expires = (now + policy.idle.as_millis() as i64).min(r.created_ms + policy.max.as_millis() as i64);
                if r.operator_until != 0 {
                    expires = expires.min(r.operator_until);
                }
                c.update(
                    "UPDATE website_sessions SET last_seen_ms = ?, expires_ms = ? WHERE id = ?",
                    &[P::Long(now), P::Long(expires), P::str(&r.id)],
                )?;
            }
            Ok(Some(self.session(Some(&r), expires, now)?))
        })?;
        self.flush(after)?;
        Ok(resolved)
    }

    /// `session(r, null, expires, now)`: a null row's a `NullPointerException`.
    fn session(&self, r: Option<&MapRow>, expires: i64, now: i64) -> Result<MapSession, Error> {
        let Some(r) = r else {
            return Err(Error::Thrown(Fault::null_pointer()));
        };
        Ok(MapSession::new(
            r.id.clone(),
            None,
            expires,
            r.username.clone(),
            r.rank,
            group_name(r.rank),
            r.staff(now),
            r.characters.clone(),
            r.capabilities.clone(),
            r.user,
            r.provider.clone(),
            banned_at(r.banned, now),
        ))
    }

    /// The session [`Accounts::user_login`] started, as its user stands now, read without renewing or ending it.
    pub fn map_session(&self, session: &str, policy: &MapPolicy) -> Result<MapSessionState, Error> {
        snapshot(&self.db, |c| {
            let Some(r) = map_row(c, "s.id = ?", &[P::str(session)], false)? else {
                return refuse(Refusal::NotFound, format!("no map session {session}"));
            };
            let now = self.now();
            Ok(MapSessionState {
                id: session.to_string(),
                username: r.username.clone(),
                group: r.rank,
                group_name: group_name(r.rank),
                staff: r.staff(now),
                valid: r.ended(now, policy).is_none(),
            })
        })
    }

    /// The staff member whose website session's token is `token`, the browser's credential, as its user stands now,
    /// for a request from `peer`: refused alike ([`Refusal::Denied`]) for a token no session has and a session that
    /// no longer holds (`MapRow::ended`), which is left for its next resolve to end. A session's id, which staff rows
    /// name, is no credential and makes no actor. Any user's live session is an actor; what it may read is
    /// `StaffReads`' rules' to say. A banned user's actor holds a player's group, whatever its own: a ban leaves its
    /// session, and takes every staff capability.
    pub fn staff_actor(
        &self,
        token: Option<&str>,
        peer: Option<&str>,
        policy: &MapPolicy,
    ) -> Result<StaffActor, Error> {
        let where_ = map_field("peer", peer)?;
        let Some(token) = token.filter(|t| map_token(t)) else {
            return refuse(Refusal::Denied, "no live world map session");
        };
        let digest = sha256(token);
        snapshot(&self.db, |c| {
            let r = map_row(c, "s.token_sha256 = ?", &[P::Bytes(Some(digest.clone()))], false)?;
            self.actor(r, &where_, policy)
        })
    }

    /// [`Accounts::staff_actor`] by the session's id, for the admin API alone, whose caller the shared secret has
    /// proved and which names whom it reads for (`AdminApi.ACTING_SESSION`): the id is no credential of its own.
    pub fn staff_actor_by_session(
        &self,
        session: Option<&str>,
        peer: Option<&str>,
        policy: &MapPolicy,
    ) -> Result<StaffActor, Error> {
        let where_ = map_field("peer", peer)?;
        let Some(session) = session.filter(|s| !fastrsc_java::string::is_blank(s)) else {
            return refuse(Refusal::Denied, "no live world map session");
        };
        let id = fastrsc_java::string::strip(session).to_string();
        snapshot(&self.db, |c| {
            let r = map_row(c, "s.id = ?", &[P::str(&id)], false)?;
            self.actor(r, &where_, policy)
        })
    }

    fn actor(&self, r: Option<MapRow>, where_: &str, policy: &MapPolicy) -> Result<StaffActor, Error> {
        let now = self.now();
        let Some(r) = r.filter(|r| r.ended(now, policy).is_none()) else {
            return refuse(Refusal::Denied, "no live world map session");
        };
        let group = if banned_at(r.banned, now) { USER } else { r.rank };
        Ok(StaffActor::new(r.user, &r.username, group, &r.id, where_, &r.provider, r.created_ms))
    }

    /// The end of a session [`Accounts::user_login`] started: its row deleted, and a staff row written
    /// ([`MAP_SESSION`], `{"event": "end", "session": <id>, "reason": <why>}`). A session ended before is no longer
    /// found.
    pub fn map_logout(&self, session: &str, reason: Option<&str>) -> Result<(), Error> {
        let why = map_field("reason", reason)?;
        let mut after = Vec::new();
        tx(&self.db, |c| {
            after.clear();
            let Some(r) = map_row(c, "s.id = ?", &[P::str(session)], true)? else {
                return refuse(Refusal::NotFound, format!("no map session {session}"));
            };
            self.end_row(c, &r, &why, &mut after)
        })?;
        self.flush(after)
    }

    /// [`Accounts::map_logout`] of the session whose token is `token`, which needs no resolve first, and the
    /// characters the browser tokens it minted logged in logged out where they play ([`Accounts::log_out`]), as
    /// [`Accounts::end_session_of`] does; the browser tokens of the user's other sessions are left open. False when no
    /// session has the token.
    pub fn map_logout_by_token(&self, token: Option<&str>, reason: Option<&str>) -> Result<bool, Error> {
        let why = map_field("reason", reason)?;
        let Some(token) = token.filter(|t| map_token(t)) else {
            return Ok(false);
        };
        let digest = sha256(token);
        let mut out = Vec::new();
        let mut after = Vec::new();
        let ended = tx(&self.db, |c| {
            out.clear();
            after.clear();
            let Some(r) = map_row(c, "s.token_sha256 = ?", &[P::Bytes(Some(digest.clone()))], true)? else {
                return Ok(false);
            };
            out.extend(session_token_rows::opened_by(c, "t.website_session = ?", &[P::str(&r.id)])?);
            self.end_row(c, &r, &why, &mut after)?;
            Ok(true)
        })?;
        self.flush(after)?;
        self.launchers.log_out(&out, "logout")?;
        Ok(ended)
    }

    /// A login token of each account named, minted by the operator for bots that open their channels with one
    /// (docs/bot-transport.md §4), each opening logins in every realm for `valid_ms` from now and as long again after
    /// each use; by name as given, in order, a name given twice keeping its first place and its last token. Refused,
    /// with nothing minted, when a name is no account.
    pub fn mint_login_tokens(&self, names: &[String], valid_ms: i64) -> Result<Vec<(String, String)>, Error> {
        tx(&self.db, |c| {
            let mut out: Vec<(String, String)> = Vec::new();
            for name in names {
                let rows =
                    c.query("SELECT id, user_id FROM accounts WHERE lower(username) = lower(?)", &[P::str(name)])?;
                let Some(r) = rows.first() else {
                    return refuse(Refusal::NotFound, format!("no account {name}"));
                };
                let token = session_token_rows::mint_for(c, get::long(r, 2)?, get::long(r, 1)?, valid_ms, valid_ms)?;
                match out.iter_mut().find(|(n, _)| n == name) {
                    Some(slot) => slot.1 = token,
                    None => out.push((name.clone(), token)),
                }
            }
            Ok(out)
        })
    }

    /// Every website session of the user `user` ended, as [`Accounts::map_logout`] ends one, and every login token of
    /// the user revoked, the launcher's and runners' sessions among them; the characters those tokens logged in are
    /// logged out where they play ([`Accounts::log_out`]; docs/launcher.md §5.3). How many website sessions.
    pub fn logout_user(&self, user: i64, reason: Option<&str>) -> Result<i32, Error> {
        let why = map_field("reason", reason)?;
        let mut kicked = Vec::new();
        let mut after = Vec::new();
        let n = tx(&self.db, |c| {
            kicked.clear();
            after.clear();
            let rows = map_rows(c, "s.user_id = ?", &[P::Long(user)], true)?;
            kicked.extend(session_token_rows::opened_by(c, "t.user_id = ?", &[P::Long(user)])?);
            for r in &rows {
                self.end_row(c, r, &why, &mut after)?;
            }
            session_token_rows::revoke_all(c, user)?;
            Ok(rows.len() as i32)
        })?;
        self.flush(after)?;
        self.launchers.log_out(&kicked, "log out everywhere")?;
        Ok(n)
    }

    /// The website session `session` of user `user` ended, as [`Accounts::map_logout`] ends one, and the characters
    /// the browser tokens it minted logged in logged out where they play ([`Accounts::log_out`]); false for none of
    /// theirs, a View as session among them (staff's).
    pub fn end_session_of(&self, user: i64, session: &str, reason: Option<&str>) -> Result<bool, Error> {
        let why = map_field("reason", reason)?;
        let mut kicked = Vec::new();
        let mut after = Vec::new();
        let ended = tx(&self.db, |c| {
            kicked.clear();
            after.clear();
            let Some(r) =
                map_row(c, "s.id = ?", &[P::str(session)], true)?.filter(|r| r.user == user && r.viewer.is_none())
            else {
                return Ok(false);
            };
            kicked.extend(session_token_rows::opened_by(c, "t.website_session = ?", &[P::str(session)])?);
            self.end_row(c, &r, &why, &mut after)?;
            Ok(true)
        })?;
        self.flush(after)?;
        self.launchers.log_out(&kicked, "session revoked")?;
        Ok(ended)
    }

    /// The account's player kicked where its session is held, as `::kick` kicks (once it can leave), `by` the staff
    /// row's issuer; offline, nothing but the row. Refused for no such account ([`Refusal::NotFound`]).
    pub fn kick(&self, name: &str, by: Option<&str>) -> Result<i32, Error> {
        self.change(
            |c| Ok(Some(lock(c, name)?)),
            account_change(name, None, None, Vec::new(), true, by, "kick"),
            |_, _| 1,
        )
    }

    /// The account's player logged out where its session is held, by its own user's asking elsewhere
    /// (`AccountRows.LOG_OUT`): an ordinary logout request, then its connection closed, so a fight or a duel holds it
    /// as it would hold a client that went away; `by` the row's issuer. Offline, nothing but the row. Refused for no
    /// such account ([`Refusal::NotFound`]).
    /// A deliberate deviation (design §2, D-self-service-logout).
    pub fn log_out(&self, name: &str, by: Option<&str>) -> Result<i32, Error> {
        self.change(
            |c| Ok(Some(lock(c, name)?)),
            account_change(name, None, None, Vec::new(), true, by, account_rows::LOG_OUT),
            |_, _| 1,
        )
    }

    /// Every website session of the user `user` signed in with the login `login` ended; the bus's news of each in
    /// `c`'s transaction, else into `after`, for [`Accounts::flush`] once it commits.
    pub fn end_login_sessions(
        &self,
        c: &mut Conn,
        user: i64,
        login: i64,
        reason: &str,
        after: &mut Vec<Message>,
    ) -> Result<(), Error> {
        for r in map_rows(c, "s.user_id = ? AND s.login_id = ?", &[P::Long(user), P::Long(login)], true)? {
            self.end_row(c, &r, reason, after)?;
        }
        Ok(())
    }

    /// The website session `session`'s scope changed as the website found it at `at_ms` (its group, reads or
    /// characters): the JVMs end the map links its tokens signed in, so their pages ask for tokens as it stands now.
    /// A deliberate deviation (design §2, D-map-link).
    pub fn map_session_rescoped(&self, session: &str, at_ms: i64) -> Result<(), Error> {
        let m = wire::map_session(&MapSessionNews { key: map_session::key(session), ended: false, at_ms })?;
        Ok(self.deployment.bus().announce(m)?)
    }

    /// The user's website sessions that hold now, newest first; a View as session is staff's, and not among them.
    pub fn sessions_of(&self, user: i64, policy: &MapPolicy) -> Result<Vec<UserSession>, Error> {
        let now = self.now();
        snapshot(&self.db, |c| {
            let mut out = Vec::new();
            for r in map_rows(c, "s.user_id = ? AND s.viewed_by IS NULL", &[P::Long(user)], false)? {
                if r.ended(now, policy).is_none() {
                    out.push(UserSession {
                        id: r.id,
                        created_ms: r.created_ms,
                        last_seen_ms: r.last_seen_ms,
                        expires_ms: r.expires_ms,
                        peer: r.peer,
                        user_agent: r.user_agent,
                        via: r.provider,
                        label: r.label,
                    });
                }
            }
            out.sort_by_key(|s| std::cmp::Reverse(s.created_ms));
            Ok(out)
        })
    }

    /// A session's end: its row deleted, its staff row, and the bus's news of it for the JVMs' map links, which end
    /// its links at once (docs/2026-11-24-world-map.md §7.2), in `c`'s transaction, else into `after`.
    /// A deliberate deviation (design §2, D-map-link).
    fn end_row(&self, c: &mut Conn, r: &MapRow, reason: &str, after: &mut Vec<Message>) -> Result<(), Error> {
        c.update("DELETE FROM website_sessions WHERE id = ?", &[P::str(&r.id)])?;
        if let Some(v) = &r.viewer {
            // A View as session's end is the staff member's, as its start is.
            let d = Value::map()
                .with("event", "end")
                .with("session", r.id.as_str())
                .with("reason", reason)
                .with("peer", r.peer.as_str());
            account_rows::staff_row_of_user(
                c,
                0,
                None,
                Some(&v.name),
                None,
                Some(v.user),
                Some(r.user),
                Some(VIEW_AS_ACTION),
                &json::write(&d),
            )?;
        } else {
            session_row(c, r, &map_detail("end", &r.id, "reason", reason))?;
        }
        let m = wire::map_session(&MapSessionNews { key: map_session::key(&r.id), ended: true, at_ms: self.now() })?;
        Ok(self.within(c, after, m)?)
    }

    /// `banned(until)`: a ban a login is refused for (LoginRequest.java:254-263): for good, or until a time to come.
    pub fn banned(&self, until: i64) -> bool {
        banned_at(until, self.now())
    }

    /// Whether a user whose `banned_until_ms` is `until` is banned now, as [`Accounts::staff_actor`] reads it.
    pub fn banned_now(&self, until: i64) -> bool {
        banned_at(until, self.now())
    }
}

/// `new CharacterStore.AccountChange(name, rank, banned, flags, kick, issuer, action, null, null)`.
fn account_change(
    name: &str,
    rank: Option<i32>,
    banned: Option<i64>,
    flags: Vec<FlagChange>,
    kick: bool,
    issuer: Option<&str>,
    action: &str,
) -> AccountChange {
    AccountChange {
        username: name.to_string(),
        rank,
        banned,
        flags,
        kick,
        issuer: issuer.map(str::to_string),
        action: action.to_string(),
        password_of: None,
        command: None,
    }
}

/// The account's row as it stood, locked `FOR UPDATE`.
struct Locked {
    username: String,
    rank: i32,
    banned: i64,
}

/// The account's user's row locked first, as every change of a user's state locks it (`AccountRows.change`), so the
/// test is made on what the change finds.
fn lock(c: &mut Conn, name: &str) -> Result<Locked, Error> {
    let rows = c.query(
        "SELECT a.username, u.rank, u.banned_until_ms FROM accounts a JOIN users u ON u.id = a.user_id WHERE lower(a.username) = lower(?) FOR UPDATE OF u",
        &[P::str(name)],
    )?;
    let Some(rs) = rows.first() else {
        return Err(not_found(name));
    };
    Ok(Locked { username: get::string(rs, 1)?, rank: get::int(rs, 2)?, banned: get::long(rs, 3)? })
}

// ---- the account's rows ----

struct Row {
    id: i64,
    username: String,
    former_name: String,
    salt: String,
    created_at: i64,
    creation_ip: String,
    rank: i32,
    banned: i64,
    user: i64,
}

struct Held {
    world: i32,
    world_name: String,
    live: bool,
    epoch: i64,
}

/// A free session moved on, as [`move_epoch`]; one a world holds keeps its epoch, or that world's saves are refused.
fn move_free_epoch(c: &mut Conn, account: i64) -> Result<(), SqlError> {
    c.update(
        "UPDATE game_sessions SET epoch = epoch + 1, token_hash = NULL WHERE account_id = ? AND world IS NULL",
        &[P::Long(account)],
    )?;
    Ok(())
}

/// Every session of the account moved on: a login that read a character before this change reads it again at its
/// claim.
fn move_epoch(c: &mut Conn, account: i64) -> Result<(), SqlError> {
    c.update(
        "UPDATE game_sessions SET epoch = epoch + 1, token_hash = NULL WHERE account_id = ?",
        &[P::Long(account)],
    )?;
    Ok(())
}

fn row(c: &mut Conn, name: &str) -> Result<Option<Row>, SqlError> {
    let rows = c.query(
        "SELECT a.id, a.username, a.former_name, u.password_salt, a.created_ws, a.creation_ip, u.rank, u.banned_until_ms, u.id FROM accounts a JOIN users u ON u.id = a.user_id WHERE lower(a.username) = lower(?)",
        &[P::str(name)],
    )?;
    let Some(rs) = rows.first() else {
        return Ok(None);
    };
    Ok(Some(Row {
        id: get::long(rs, 1)?,
        username: get::string(rs, 2)?,
        former_name: get::string(rs, 3)?,
        salt: get::string(rs, 4)?,
        created_at: get::long(rs, 5)?,
        creation_ip: get::string(rs, 6)?,
        rank: get::int(rs, 7)?,
        banned: get::long(rs, 8)?,
        user: get::long(rs, 9)?,
    }))
}

/// The name of the account other than `except` holding `name` or its hash; none for none.
fn holder(c: &mut Conn, name: &str, except: i64) -> Result<Option<String>, SqlError> {
    let rows = c.query(
        "SELECT username FROM accounts WHERE (lower(username) = lower(?) OR username_hash = ?) AND id <> ?",
        &[P::str(name), P::Long(username_to_hash(name)), P::Long(except)],
    )?;
    match rows.first() {
        Some(rs) => Ok(Some(get::string(rs, 1)?)),
        None => Ok(None),
    }
}

/// `ImportPolicy.GROUPS`' keys, in a `TreeMap`'s order.
const GROUP_IDS: [i32; 9] = [0, 1, 2, 3, 5, 7, 8, 9, 10];

/// `Accounts.group`: a group by its id or its name, ignoring case, among upstream's (Group.java:20-30,
/// Event.java:1012-1032).
pub fn group_of(g: &str) -> Result<i32, Error> {
    let s = fastrsc_java::string::strip(g);
    match fastrsc_java::number::parse_int(s, 10) {
        Ok(id) => {
            if import_policy::groups(id).is_some() {
                return Ok(id);
            }
        }
        Err(_) => {
            for id in GROUP_IDS {
                if import_policy::groups(id).is_some_and(|n| fastrsc_java::string::equals_ignore_case(n, s)) {
                    return Ok(id);
                }
            }
        }
    }
    let listed: Vec<String> =
        GROUP_IDS.iter().filter_map(|id| import_policy::groups(*id).map(|n| format!("{id}={n}"))).collect();
    refuse(Refusal::Rules, format!("Invalid group_id or group_name: {g} (one of {{{}}})", listed.join(", ")))
}

// ---- the world map's sessions ----

/// The staff row's action of every world map session's start and end.
pub const MAP_SESSION: &str = "map_session";
const MAX_MAP_FIELD: usize = 64;
const MAX_USER_AGENT: usize = 256;
/// A session's renewal moves its expiry at most this often, so a busy viewer does not write its row every request.
pub const MAP_RENEW_MS: i64 = 60_000;

/// `Accounts.MapPolicy`: which website logins the admin API takes, and how long their sessions last: `idle` after
/// the last use, renewed by each use, and `max` after the login at most. `players`: every user's logins, not only
/// staff members'. `operator_sessions`: whether operator sessions ([`Accounts::operator_session`]) are minted and
/// hold: off, a mint is refused and one already minted ends at its next use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapPolicy {
    pub players: bool,
    pub idle: Duration,
    pub max: Duration,
    pub operator_sessions: bool,
}

impl MapPolicy {
    pub const IDLE: Duration = Duration::from_secs(30 * 86_400);
    pub const MAX: Duration = Duration::from_secs(90 * 86_400);

    /// A policy with operator sessions off.
    pub const fn new(players: bool, idle: Duration, max: Duration) -> MapPolicy {
        MapPolicy { players, idle, max, operator_sessions: false }
    }

    /// Staff's logins alone, or every user's, with the default lengths, operator sessions off.
    pub const fn of(players: bool) -> MapPolicy {
        MapPolicy::new(players, MapPolicy::IDLE, MapPolicy::MAX)
    }

    /// This policy with operator sessions on or off.
    pub const fn with_operator_sessions(self, on: bool) -> MapPolicy {
        MapPolicy { operator_sessions: on, ..self }
    }
}

/// `Accounts.MapSession`: a website session: its id, which logs and its end name; its token, the browser's
/// credential, in the login's answer alone (none elsewhere); when it expires unless used again; its user (`user_id`)
/// as it is: the name it is shown by (the provider login's display name, else its username, else the user's label),
/// whether it is a staff member's (a rank holding any staff capability: `StaffRules.staff`, the deployment's rules),
/// the names of every account the user owns (each one's character in every realm bears it), and the staff
/// capabilities it holds now, by the same rules: none for a session that is not staff's, a banned staff member's among
/// them; and the provider it signed in with (`via`); and whether its user is banned now (`banned`, as a game login
/// reads a ban: [`banned_at`]), whose session plays no character from the map (docs/2026-11-24-world-map.md §7.8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapSession {
    pub id: String,
    pub token: Option<String>,
    pub expires_ms: i64,
    pub username: String,
    pub group: i32,
    pub group_name: String,
    pub staff: bool,
    pub characters: Vec<String>,
    /// A set, kept in the capabilities' order.
    pub capabilities: Vec<Capability>,
    pub user_id: i64,
    pub via: String,
    pub banned: bool,
}

impl MapSession {
    /// The canonical constructor: no capability for a session that is not staff's.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: String,
        token: Option<String>,
        expires_ms: i64,
        username: String,
        group: i32,
        group_name: String,
        staff: bool,
        characters: Vec<String>,
        capabilities: Vec<Capability>,
        user_id: i64,
        via: String,
        banned: bool,
    ) -> MapSession {
        let mut capabilities = if staff { capabilities } else { Vec::new() };
        capabilities.sort();
        capabilities.dedup();
        MapSession {
            id,
            token,
            expires_ms,
            username,
            group,
            group_name,
            staff,
            characters,
            capabilities,
            user_id,
            via,
            banned,
        }
    }
}

/// `Accounts.MapSessionState`: a website session as its user stands now: `valid` while it would be resolved
/// ([`Accounts::map_resolve`]), `staff` while it is a staff member's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapSessionState {
    pub id: String,
    pub username: String,
    pub group: i32,
    pub group_name: String,
    pub staff: bool,
    pub valid: bool,
}

/// The provider an operator session shows as ([`Accounts::operator_session`]): `via` on the user's Sessions card.
pub const OPERATOR_VIA: &str = "operator";
/// The longest an operator session may hold.
pub const OPERATOR_SESSION_MAX: Duration = Duration::from_secs(30 * 86_400);
/// The longest an operator session's label.
pub const MAX_OPERATOR_LABEL: usize = 40;

/// The provider a View as session shows as ([`Accounts::view_as`]): `via` on `/api/me`.
pub const VIEW_AS_VIA: &str = "view_as";
/// How long a View as session holds.
pub const VIEW_AS: Duration = Duration::from_secs(3600);
/// The staff row's action of a View as session's start and end.
pub const VIEW_AS_ACTION: &str = "view_as";

/// `Accounts.UserSession`: a user's live website session, as its own page lists it: `label` an operator session's,
/// none for any other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserSession {
    pub id: String,
    pub created_ms: i64,
    pub last_seen_ms: i64,
    pub expires_ms: i64,
    pub peer: String,
    pub user_agent: String,
    pub via: String,
    pub label: Option<String>,
}

/// A session's row and its user's as it stands now. `staff_at_login`: whether the user's rank was a staff member's
/// at the login, a ban aside; `group_staff`: whether the user's rank is a staff member's under the deployment's rules
/// now, a ban aside.
struct MapRow {
    id: String,
    user: i64,
    provider: String,
    staff_at_login: bool,
    created_ms: i64,
    last_seen_ms: i64,
    expires_ms: i64,
    username: String,
    rank: i32,
    banned: i64,
    peer: String,
    user_agent: String,
    characters: Vec<String>,
    group_staff: bool,
    capabilities: Vec<Capability>,
    operator_until: i64,
    viewer: Option<Viewer>,
    label: Option<String>,
}

impl MapRow {
    /// Whether the operator minted it ([`Accounts::operator_session`]): no login of the user's, and no View as.
    fn operator(&self) -> bool {
        self.viewer.is_none() && self.provider == OPERATOR_VIA
    }

    /// Whether the session is staff's at `now`: its rank's, and no ban holding the user.
    fn staff(&self, now: i64) -> bool {
        self.group_staff && !banned_at(self.banned, now)
    }

    /// Why the session no longer holds at `now`; none while it does.
    fn ended(&self, now: i64, policy: &MapPolicy) -> Option<&'static str> {
        if now >= self.expires_ms
            || now >= self.created_ms + policy.max.as_millis() as i64
            || self.operator_until != 0 && now >= self.operator_until
        {
            return Some("expired");
        }
        if self.operator() && !policy.operator_sessions {
            return Some("revoked: operator sessions off");
        }
        if let Some(v) = &self.viewer
            && (!v.holds || banned_at(v.banned, now) || !viewable(v.rank, self.rank))
        {
            return Some("revoked: View as no longer allowed");
        }
        if self.group_staff != self.staff_at_login {
            return Some("revoked: group changed");
        }
        if !self.group_staff && !policy.players {
            return Some("revoked: staff only");
        }
        None
    }
}

/// The staff member who started a View as session ([`Accounts::view_as`]): their user, the name the audit shows them
/// by, their group, their ban, and whether their group holds `Capability::ViewAs` now.
struct Viewer {
    user: i64,
    name: String,
    rank: i32,
    banned: i64,
    holds: bool,
}

fn map_row(c: &mut Conn, where_: &str, params: &[P], lock: bool) -> Result<Option<MapRow>, Error> {
    Ok(map_rows(c, where_, params, lock)?.into_iter().next())
}

fn map_rows(c: &mut Conn, where_: &str, params: &[P], lock: bool) -> Result<Vec<MapRow>, Error> {
    let sql = format!(
        "SELECT s.id, s.user_id, CASE WHEN s.viewed_by IS NOT NULL THEN '{VIEW_AS_VIA}' ELSE coalesce(l.provider, '{OPERATOR_VIA}') END, s.staff, s.created_ms, s.last_seen_ms, s.expires_ms, coalesce(nullif(l.display_name, ''), nullif(l.username, ''), u.label), u.rank, u.banned_until_ms, s.peer, s.user_agent, ARRAY(SELECT o.username FROM accounts o WHERE o.user_id = s.user_id ORDER BY lower(o.username)), coalesce(s.operator_until_ms, 0), s.viewed_by, coalesce((SELECT coalesce(nullif(x.display_name, ''), nullif(x.username, '')) FROM user_logins x WHERE x.user_id = v.id ORDER BY x.provider LIMIT 1), v.label), v.rank, v.banned_until_ms, s.label FROM website_sessions s JOIN users u ON u.id = s.user_id LEFT JOIN user_logins l ON l.id = s.login_id LEFT JOIN users v ON v.id = s.viewed_by WHERE {where_} ORDER BY s.id{}",
        if lock { " FOR UPDATE OF s" } else { "" }
    );
    let rows = c.query(&sql, params)?;
    let mut out = Vec::new();
    let mut rules: Option<StaffRules> = None;
    for rs in rows {
        let rules = match &rules {
            Some(r) => r.clone(),
            None => {
                let r = staff_rule_rows::read_in(c)?;
                rules = Some(r.clone());
                r
            }
        };
        let rank = get::int(&rs, 9)?;
        let viewer = match get::opt_long(&rs, 15)? {
            None => None,
            Some(viewed_by) => Some(Viewer {
                user: viewed_by,
                name: get::opt_string(&rs, 16)?.unwrap_or_default(),
                rank: get::int(&rs, 17)?,
                banned: get::long(&rs, 18)?,
                holds: rules.allows(get::int(&rs, 17)?, Capability::ViewAs),
            }),
        };
        out.push(MapRow {
            id: get::string(&rs, 1)?,
            user: get::long(&rs, 2)?,
            provider: get::string(&rs, 3)?,
            staff_at_login: get::bool(&rs, 4)?,
            created_ms: get::long(&rs, 5)?,
            last_seen_ms: get::long(&rs, 6)?,
            expires_ms: get::long(&rs, 7)?,
            username: get::string(&rs, 8)?,
            rank,
            banned: get::long(&rs, 10)?,
            peer: get::string(&rs, 11)?,
            user_agent: get::string(&rs, 12)?,
            characters: get::strings(&rs, 13)?.into_iter().map(Option::unwrap_or_default).collect(),
            group_staff: rules.staff(rank),
            capabilities: rules.held(rank),
            operator_until: get::long(&rs, 14)?,
            viewer,
            label: get::opt_string(&rs, 19)?,
        });
    }
    Ok(out)
}

/// A session's staff row: by the user, about the user.
fn session_row(c: &mut Conn, r: &MapRow, detail: &str) -> Result<(), SqlError> {
    account_rows::staff_row_of_user(
        c,
        0,
        None,
        Some(&r.username),
        None,
        Some(r.user),
        Some(r.user),
        Some(MAP_SESSION),
        detail,
    )?;
    Ok(())
}

/// The user agent kept: its first 256 UTF-16 units.
fn agent(user_agent: Option<&str>) -> String {
    match user_agent {
        None => String::new(),
        Some(a) if fastrsc_java::string::length(a) > MAX_USER_AGENT => utf16_prefix(a, MAX_USER_AGENT),
        Some(a) => a.to_string(),
    }
}

/// `s.substring(0, n)` of a Java string: a surrogate pair cut in two keeps its first half, which Java's UTF-8
/// encoder writes as `?`.
fn utf16_prefix(s: &str, n: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().take(n).collect();
    char::decode_utf16(units).map(|r| r.unwrap_or('?')).collect()
}

fn map_field(key: &str, value: Option<&str>) -> Result<String, Error> {
    match value {
        Some(v) if !fastrsc_java::string::is_blank(v) && fastrsc_java::string::length(v) <= MAX_MAP_FIELD => {
            Ok(v.to_string())
        }
        _ => refuse(Refusal::Rules, format!("{key} is 1 to {MAX_MAP_FIELD} characters")),
    }
}

fn map_detail(event: &str, session: &str, key: &str, value: &str) -> String {
    json::write(&Value::map().with("event", event).with("session", session).with(key, value))
}

/// `SecureRandom.nextBytes` of the operating system's random bytes.
fn random_bytes<const N: usize>() -> Result<[u8; N], Error> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| illegal_state(format!("no random bytes: {e}")))?;
    Ok(b)
}

fn session_id(bytes: usize) -> Result<String, Error> {
    let b: [u8; 16] = random_bytes()?;
    Ok(b[..bytes].iter().map(|x| format!("{x:02x}")).collect())
}

/// A session's token: 256 random bits, URL-safe base64 without padding, 43 characters.
fn token() -> Result<String, Error> {
    let b: [u8; 32] = random_bytes()?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b))
}

/// `[A-Za-z0-9_-]{43}`.
fn map_token(token: &str) -> bool {
    token.len() == 43 && token.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn sha256(s: &str) -> Vec<u8> {
    Sha256::digest(s.as_bytes()).to_vec()
}

/// `Passwords.hash(username, password, salt)`: bcrypt's salt from a fresh key of the operating system's random bytes.
fn password_hash(username: &str, password: &str, salt: &str) -> Result<String, Error> {
    let key: [u8; 16] = random_bytes()?;
    passwords::hash(username, password, salt, key)?.ok_or_else(|| Error::Thrown(Fault::null_pointer()))
}

fn not_found(name: &str) -> Error {
    Error::Refused(Refused::new(Refusal::NotFound, format!("no account is named {name}")))
}

/// `Accounts.Imported`: an export imported: the importer's entry, and the name the account took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub entry: Entry,
    pub username: String,
}

/// The importer an export goes through, made when an export comes (Java's `Supplier<Importer>`), over the accounts'
/// own deployment.
pub type ImporterOf = Box<dyn for<'d> Fn(&'d Deployment) -> Result<Importer<'d>, Error> + Send + Sync>;

/// The keys a website export must be signed by (Java's `LongFunction<PGPPublicKey>`).
pub type Trusted = Arc<dyn Fn(u64) -> Option<TrustedKey> + Send + Sync>;

impl Accounts {
    // ---- names ----

    /// `nameRule(name)`: registration's tests of `name` under every realm's conf, a name only an Admin gives refused;
    /// none when it passes them all.
    pub fn name_rule(&self, name: &str) -> Option<String> {
        self.name_rule_given(name, false)
    }

    /// `nameRule(name, adminOnly)`: registration's tests of `name` under every realm's conf; none when it passes them
    /// all. A name only an Admin gives (`AdminOnlyNames`) passes when `admin_only` says the operator or an Admin gives
    /// it, as `setGroup`'s `owner` says the operator means an Owner: a caller giving a name a player chose never sets
    /// it. A deliberate deviation (design §2, D-admin-only-names).
    pub fn name_rule_given(&self, name: &str, admin_only: bool) -> Option<String> {
        let mut why = None;
        if self.realms.is_empty() {
            why = importer::name_rule_given(name, false, false, true);
        }
        for (_, r) in &self.realms {
            why = importer::name_rule_given(name, r.can_contain_mod, r.can_equal_global, true);
            if why.is_some() {
                break;
            }
        }
        if why.is_none() && !admin_only && admin_only_names::holds(name) {
            why = Some(format!(
                "{name} is given only by an Admin or the operator: --admin-only (adminOnly in the admin API)"
            ));
        }
        why
    }

    /// [`Accounts::name_rule_given`]'s refusal as a code (`Importer.nameRuleCode`); none when the name passes.
    pub fn name_rule_code(&self, name: &str, admin_only: bool) -> Option<&'static str> {
        let mut code = None;
        if self.realms.is_empty() {
            code = importer::name_rule_code(name, false, false, true);
        }
        for (_, r) in &self.realms {
            code = importer::name_rule_code(name, r.can_contain_mod, r.can_equal_global, true);
            if code.is_some() {
                break;
            }
        }
        if code.is_none() && !admin_only && admin_only_names::holds(name) {
            code = Some(importer::NOT_ALLOWED);
        }
        code
    }

    /// Whether `name` can be taken by a new account: the rules, then the deployment's names and their hashes.
    pub fn name_check(&self, name: &str) -> Result<NameCheck, Error> {
        self.name_check_given(name, false)
    }

    /// [`Accounts::name_check`], a name only an Admin gives passing when `admin_only` says so
    /// ([`Accounts::name_rule_given`]).
    pub fn name_check_given(&self, name: &str, admin_only: bool) -> Result<NameCheck, Error> {
        if let Some(rule) = self.name_rule_given(name, admin_only) {
            return Ok(NameCheck { name: name.to_string(), available: false, reason: Some(rule) });
        }
        let holder = snapshot(&self.db, |c| Ok(holder(c, name, 0)?))?;
        Ok(match holder {
            None => NameCheck { name: name.to_string(), available: true, reason: None },
            Some(_) => NameCheck { name: name.to_string(), available: false, reason: Some(format!("{name} is taken")) },
        })
    }

    // ---- accounts made ----

    /// A new account, made with its character in every realm as a registration there makes it, never logged in, so
    /// its first login opens the appearance screen (`PgCharacterStore.newCharacters`): the name by registration's rules
    /// and free across the deployment, the password hashed as a registration hashes it, the rank a player's. A name
    /// only an Admin gives is taken only when `admin_only` says the operator or an Admin gives it
    /// ([`Accounts::name_rule_given`]).
    pub fn create(&self, name: &str, password: &str, creation_ip: &str) -> Result<Account, Error> {
        self.create_given(name, password, creation_ip, false)
    }

    pub fn create_given(
        &self,
        name: &str,
        password: &str,
        creation_ip: &str,
        admin_only: bool,
    ) -> Result<Account, Error> {
        if let Some(rule) = self.name_rule_given(name, admin_only) {
            return refuse(Refusal::Rules, rule);
        }
        if let Some(bad) = password_rule(Some(password)) {
            return refuse(Refusal::Rules, bad);
        }
        let hash = password_hash(name, password, "")?;
        let created = self.now() / 1000;
        let mut after = Vec::new();
        tx(&self.db, |c| {
            after.clear();
            if holder(c, name, 0)?.is_some() {
                return refuse(Refusal::Taken, format!("{name} is taken"));
            }
            let account = taken_as_refused(
                name,
                pg_character_store::insert_account(c, name, username_to_hash(name), &hash, 10, created, creation_ip),
            )?;
            self.announce(
                c,
                &mut after,
                &wire::Account {
                    realm: String::new(),
                    username: name.to_string(),
                    former_name: String::new(),
                    group_id: 10,
                },
            )?;
            for m in pg_character_store::new_characters(c, account, &self.keys)? {
                self.within(c, &mut after, m)?;
            }
            Ok(())
        })?;
        self.flush(after)?;
        self.lookup(name)
    }

    /// A new account owned by the user `user`, whose game password it logs in with, as [`Accounts::create`] makes one
    /// otherwise: the operator's, so no creation bucket or policy applies (`Users.createAccount` is the website's).
    pub fn create_for(&self, user: i64, name: &str, creation_ip: &str, admin_only: bool) -> Result<Account, Error> {
        if let Some(rule) = self.name_rule_given(name, admin_only) {
            return refuse(Refusal::Rules, rule);
        }
        let created = self.now() / 1000;
        let mut after = Vec::new();
        tx(&self.db, |c| {
            after.clear();
            let rows = c.query("SELECT rank FROM users WHERE id = ? FOR UPDATE", &[P::Long(user)])?;
            let Some(rs) = rows.first() else {
                return refuse(Refusal::NotFound, "no such user");
            };
            let rank = get::int(rs, 1)?;
            if holder(c, name, 0)?.is_some() {
                return refuse(Refusal::Taken, format!("{name} is taken"));
            }
            let account = taken_as_refused(
                name,
                pg_character_store::insert_account_of(c, user, name, username_to_hash(name), created, creation_ip),
            )?;
            self.announce(
                c,
                &mut after,
                &wire::Account {
                    realm: String::new(),
                    username: name.to_string(),
                    former_name: String::new(),
                    group_id: rank,
                },
            )?;
            for m in pg_character_store::new_characters(c, account, &self.keys)? {
                self.within(c, &mut after, m)?;
            }
            Ok(())
        })?;
        self.flush(after)?;
        self.lookup(name)
    }

    // ---- renames ----

    /// `::rename` of the account (Moderator.java:547-655, UsernameChange.java:35-81): the new name by the rules and
    /// free (the account's own in another case is a capitalization change), the account, every friend entry of the
    /// old name and every ignore of its hash moved to the new one (`renamePlayer`, MySqlGameDatabase.java:179-221), the
    /// change among the former names (`insertFormerName`, :2838-2852). The former name the account and the friend
    /// entries keep is the old name for a voluntary change, else the one the account had (:191-208). A player online
    /// is renamed by the world holding it after its final save, as `::rename` renames one (:603-618), and told so
    /// there; every world's players listing the account follow in memory. Refused for a clan member, whose clan every
    /// clan world holds by name, and while a world whose heartbeat is stale or that is down holds the session. A name
    /// only an Admin gives is taken only when `admin_only` says the operator or an Admin gives it
    /// ([`Accounts::name_rule_given`]).
    pub fn rename(
        &self,
        name: &str,
        new_name: &str,
        inappropriate: bool,
        reason: Option<&str>,
        by: &str,
    ) -> Result<Rename, Error> {
        self.rename_given(name, new_name, inappropriate, reason, by, false)
    }

    pub fn rename_given(
        &self,
        name: &str,
        new_name: &str,
        inappropriate: bool,
        reason: Option<&str>,
        by: &str,
        admin_only: bool,
    ) -> Result<Rename, Error> {
        // Registration's rules, reserved names refused, where upstream's ::rename tests only the length and the name
        // in use (Moderator.java:547-590), a deliberate deviation (design §2, D-reserved-names).
        if let Some(rule) = self.name_rule_given(new_name, admin_only) {
            return refuse(Refusal::Rules, rule);
        }
        let mut after = Vec::new();
        let r = tx(&self.db, |c| {
            after.clear();
            let Some(found) = row(c, name)? else {
                return Err(not_found(name));
            };
            let h = self.lock_sessions(c, found.id)?;
            // The name is read again under the lock: a rename between the two reads is no longer this name.
            let Some(i) = row(c, name)?.filter(|i| i.id == found.id) else {
                return Err(not_found(name));
            };
            if let Some(h) = h.as_ref().filter(|h| !h.live) {
                return refuse(
                    Refusal::Online,
                    format!(
                        "{}'s session is still held by world {} ({}), whose heartbeat is stale or which is down: try again once the deployment frees it (expiry_seconds)",
                        i.username, h.world, h.world_name
                    ),
                );
            }
            if holder(c, new_name, i.id)?.is_some() {
                return refuse(Refusal::Taken, format!("The name \"{new_name}\" is already in use."));
            }
            if new_name == i.username {
                return refuse(Refusal::Rules, format!("{} is already named so", i.username));
            }
            let clans = c.query(
                "SELECT c.name FROM clan_members m JOIN clans c ON c.id = m.clan_id WHERE m.account_id = ? AND NOT c.deleted",
                &[P::Long(i.id)],
            )?;
            if let Some(rs) = clans.first() {
                return refuse(
                    Refusal::Rules,
                    format!(
                        "{} is in the clan {}, which every clan world holds by name: they leave it before a rename",
                        i.username,
                        get::opt_string(rs, 1)?.unwrap_or_else(|| "null".to_string())
                    ),
                );
            }
            let old_hash = username_to_hash(&i.username);
            let mut listing = Vec::new();
            for rs in c.query(
                "SELECT account_id FROM account_friends WHERE lower(name) = lower(?) UNION SELECT account_id FROM account_ignores WHERE hash = ? ORDER BY 1",
                &[P::str(&i.username), P::Long(old_hash)],
            )? {
                let other = get::long(&rs, 1)?;
                if other != i.id {
                    listing.push(other);
                }
            }
            let change_type = if inappropriate {
                INAPPROPRIATE
            } else if fastrsc_java::string::equals_ignore_case(new_name, &i.username) {
                CAPITALIZATION
            } else {
                VOLUNTARY
            };
            let former = if change_type == VOLUNTARY { i.username.clone() } else { i.former_name.clone() };
            let former_hash = if former.is_empty() { 0 } else { username_to_hash(&former) };
            let mut spec = StoreRename {
                character_id: 0,
                old_name: i.username.clone(),
                new_name: new_name.to_string(),
                former_name: former.clone(),
                former_hash,
                change_type,
                time_sec: self.now() / 1000,
                who_changed: by.to_string(),
                reason: reason.unwrap_or("").to_string(),
            };
            if let Some(h) = h {
                // Moderator.java:610-617's lines for the player, told on its world as ::rename tells its own.
                let lines = if change_type == INAPPROPRIATE {
                    vec![
                        "@whi@Your username was deemed inappropriate by a moderator.".to_string(),
                        format!("@whi@Your account will be renamed to @cya@{new_name}@whi@ next login."),
                        format!("@whi@Use your new account name, @mag@{new_name}@whi@ to log in."),
                    ]
                } else {
                    vec![
                        format!(
                            "@whi@You will be renamed from @cya@{}@whi@ to @cya@{new_name}@whi@ next login!",
                            i.username
                        ),
                        format!("@whi@Use your new account name, @mag@{new_name}@whi@ to log in."),
                    ]
                };
                // Named by one of the account's characters, as the store parks one, so a rename asked again never
                // meets another account that has taken the old name since.
                let rows = c.query("SELECT min(id) FROM characters WHERE account_id = ?", &[P::Long(i.id)])?;
                spec.character_id = match rows.first() {
                    Some(rs) => get::long(rs, 1)?,
                    None => 0,
                };
                let parked = RenameParked {
                    rename: spec,
                    held_world: h.world,
                    held_epoch: h.epoch,
                    lines,
                    issuer: String::new(),
                };
                self.within(c, &mut after, account_rows::parked(&parked)?)?;
                return Ok(Rename {
                    from: i.username.clone(),
                    to: new_name.to_string(),
                    change_type,
                    former_name: former,
                    at_logout: true,
                });
            }
            account_rows::rename(c, i.id, &spec, 0, &mut |c, m| self.within(c, &mut after, m))?;
            // A lister's login that read its list before reads it again at its claim; one online follows in memory.
            for other in listing {
                self.lock_sessions(c, other)?;
                move_free_epoch(c, other)?;
            }
            move_epoch(c, i.id)?;
            Ok(Rename {
                from: i.username.clone(),
                to: new_name.to_string(),
                change_type,
                former_name: former,
                at_logout: false,
            })
        })?;
        self.flush(after)?;
        Ok(r)
    }

    // ---- exports ----

    /// A website export verified and imported as `ImportCli website` imports one (`WebsiteExport`, the importer's
    /// rules: one import per source character, the source's bans and mutes ignored, the staff and auction policies),
    /// under `name`, or the old name when none; a name against the rules or held is refused, for the website to ask
    /// for another.
    pub fn import_export(&self, outer_zip: &[u8], name: Option<&str>) -> Result<Imported, Error> {
        let export = match website_export::from_bytes(outer_zip, self.trusted.as_ref()) {
            Ok(e) => e,
            Err(ExportError::Refused(m)) => return refuse(Refusal::BadExport, m),
            Err(ExportError::Io(m)) => {
                return refuse(Refusal::BadExport, format!("the export could not be read: {m}"));
            }
        };
        let mut chosen = |c: &Candidate, refused: Option<&str>| -> Option<String> {
            if refused.is_some() {
                return None;
            }
            Some(match name {
                Some(n) if !fastrsc_java::string::is_blank(n) => fastrsc_java::string::strip(n).to_string(),
                _ => c.username.clone(),
            })
        };
        let importer = (self.importer)(&self.deployment)?;
        let report = match website_export::import_into(&importer, &export, &self.scratch, &mut chosen) {
            Ok(r) => r,
            Err(ImportError::Io(_)) => {
                return Err(illegal_state(format!(
                    "could not write the export's database under {}",
                    self.scratch.display()
                )));
            }
            Err(ImportError::Source(e)) => {
                return refuse(Refusal::BadExport, format!("the export's database could not be read: {}", e.message));
            }
            Err(ImportError::Database(e)) => return Err(Error::Store(e)),
            Err(ImportError::IllegalState(m)) => return Err(illegal_state(m)),
            Err(ImportError::IllegalArgument(m)) => return Err(Error::Thrown(Fault::illegal_argument(m))),
            Err(ImportError::Runtime(m)) => {
                return Err(Error::Thrown(Fault::new(FaultKind::Runtime, "java.lang.RuntimeException", Some(m))));
            }
        };
        if report.entries.len() != 1 {
            return refuse(Refusal::BadExport, format!("the export holds {} accounts, not one", report.entries.len()));
        }
        let e = report.entries.into_iter().next().expect("one entry");
        if e.outcome == Outcome::Imported {
            let username = snapshot(&self.db, |c| {
                let rows = c.query("SELECT username FROM accounts WHERE id = ?", &[P::Long(e.identity_id)])?;
                let rs = rows.first().ok_or_else(|| {
                    SqlError::new(Some("24000"), "ResultSet not positioned properly, perhaps you need to call next.")
                })?;
                Ok(get::string(rs, 1)?)
            })?;
            return Ok(Imported { entry: e, username });
        }
        let hook = e.hook.as_deref().unwrap_or("null");
        let why = e.why.as_deref().unwrap_or("null");
        let kind = match hook {
            "repeat" => Refusal::Repeat,
            "name" if why.contains(" is taken") => Refusal::Taken,
            "name" => Refusal::Rules,
            "read" | "translate" => Refusal::BadExport,
            _ => Refusal::Rules,
        };
        refuse(kind, format!("refused at {hook}: {why}"))
    }
}

/// `catch (PgCharacterStore.NameTaken e)`: a name held, refused as taken; any other failure as it is.
fn taken_as_refused(name: &str, inserted: Result<i64, Failure>) -> Result<i64, Error> {
    match inserted {
        Ok(account) => Ok(account),
        Err(Failure::Thrown(StoreError::NameTaken(_))) => refuse(Refusal::Taken, format!("{name} is taken")),
        Err(f) => Err(f.into()),
    }
}
