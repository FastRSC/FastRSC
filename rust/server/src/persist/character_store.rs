//! `fastrsc.server.persist.CharacterStore`: where characters persist. Every call runs off the game thread and
//! completes later; a world applies the result between ticks (in test mode it waits there for it, so a load or
//! save always lands at a tick boundary).
//!
//! Left with the packages that read them: `loginHistory` (the log writers' sink), and `WorldStore`'s auction
//! house.

use crate::model::player::player_cache::CacheValue;
use crate::persist::character_row::{CharacterRow, RowRef, Slot};
use crate::persist::completion::Completion;
use crate::persist::errors::StoreError;
use crate::persist::handover::Handover;
use crate::persist::hosted_memory;
use crate::persist::new_character::NewCharacter;
use crate::persist::staff_edit_done::StaffEditDone;
use std::collections::HashMap;
use std::sync::Arc;

/// A default no world reaches: every world boots on the deployment's store, which does `what`; only a test's
/// store does without it.
fn unreachable<T>(what: &str) -> Completion<T> {
    Completion::failed(StoreError::Unreachable(format!(
        "unreachable: the deployment's store, every world's, {what}; a store without it is a test's"
    )))
}

/// An account as the players table keeps it (`Backbone.Account`): its username, its former name ("" for none) and
/// its group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub username: String,
    pub former_name: String,
    pub group_id: i32,
}

/// What a login token opens now (`SessionTokens.Kind`): nothing; a sign-in's, every account of its user; or the
/// website's browser client's, one account in one realm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    None,
    Session,
    Browser,
}

/// A save asked for: the logout's final one with `release`; with `periodic` the autosave interval's alone, which a
/// store may commit without waiting for its log's flush. Saves of one `group` other than 0 commit in one
/// transaction or, when the database is out of reach, not at all. `handovers` are what the character took from
/// others since its last save was taken: a store that keeps such rows writes them in this save's transaction, a
/// deliberate deviation (design §2, D-handover-rows), and any other drops them. `joint`, within a group, names the
/// cluster of linked characters the save belongs to (0 for none): when the group meets the database out of reach,
/// each cluster's members are written afterwards only with the rest of that cluster until it commits.
/// `staff_edits` are the staff edits made to the player not yet known stored; any store but one that keeps staff
/// edits drops them. `hosted` is what of a hosted bot's memory changed since last written, none for none: a store
/// that keeps it writes it in this save's transaction (docs/hosted-engine.md §10), and any other drops it:
/// a deliberate deviation (design §2, D-hosted-engine).
#[derive(Clone, Debug)]
pub struct ToSave {
    pub row: RowRef,
    pub release: bool,
    pub periodic: bool,
    pub group: i32,
    pub handovers: Vec<Handover>,
    pub joint: i64,
    pub staff_edits: Vec<StaffEditDone>,
    pub hosted: Option<hosted_memory::Saved>,
}

impl ToSave {
    /// A save alone that carries nothing.
    pub fn of(row: RowRef, release: bool, periodic: bool) -> ToSave {
        ToSave {
            row,
            release,
            periodic,
            group: 0,
            handovers: Vec::new(),
            joint: 0,
            staff_edits: Vec::new(),
            hosted: None,
        }
    }
}

/// The world's audit log as a commit sees it (docs/item-integrity.md §14.6): a commit of saves must not reach the
/// database before the lines of the changes they cover reach the operating system. A store reads [`handed`] where
/// the saves are asked for, on the game thread just after the flush, and waits on [`await_written`] before it
/// sends their commit.
///
/// [`handed`]: AuditBarrier::handed
/// [`await_written`]: AuditBarrier::await_written
pub trait AuditBarrier: Send + Sync {
    /// The number of the last flush handed to the log's writer, which only grows.
    fn handed(&self) -> i64;

    /// Returns once flush `seq` is with the operating system, or its write failed and was reported.
    fn await_written(&self, seq: i64);
}

/// A world with no audit log: nothing to wait for.
pub struct NoAudit;

impl AuditBarrier for NoAudit {
    fn handed(&self) -> i64 {
        0
    }

    fn await_written(&self, _seq: i64) {}
}

/// What [`CharacterStore::save_all`] was asked for: each save's outcome in order, and, for each, when its commit is
/// durable. A store whose commit did not wait for the log completes its save first and its durability once the log
/// holds it, or fails it once it can no longer tell (a crash of the database may have lost it).
pub struct Asked {
    pub saves: Vec<Completion<()>>,
    pub durable: Vec<Completion<()>>,
}

/// Upstream's recovery questions of an account (`player_recovery`, or a pending change of them in
/// `player_change_recovery`): five questions, five answers hashed as passwords, when (wall seconds) and from where
/// they were set; `previous` and `earlier`, the two passwords before the current one, kept with the questions only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recovery {
    pub questions: Vec<String>,
    pub answers: Vec<String>,
    pub date_set: i64,
    pub ip_set: String,
    pub previous: Option<String>,
    pub earlier: Option<String>,
}

/// `getPlayerLoginData` (MySqlGameDatabase.java:393-414): the password as stored now; the legacy salt, "" for an
/// account made since bcrypt; and `banned`, until when (wall ms) the account is banned, -1 for good, 0 for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginData {
    pub password: String,
    pub salt: String,
    pub banned: i64,
}

/// What a login reads of an account: the character as [`CharacterStore::load`] returns it, its [`LoginData`], and
/// whether the login token it was asked with opens the account here.
#[derive(Clone, Debug)]
pub struct ForLogin {
    pub row: RowRef,
    pub data: LoginData,
    pub token: bool,
}

/// Upstream's `InvoluntaryChangeDetails`: the account's name now, and the change's `UsernameChangeType` id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormerNameChange {
    pub username: String,
    pub change_type: i32,
}

/// `getPlayerLoginDataByFormerName`'s row: the account's name now, and its [`LoginData`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormerNameLogin {
    pub username: String,
    pub data: LoginData,
}

/// A rename's rows: `renamePlayer`'s three updates and `insertFormerName`'s row (MySqlGameDatabase.java:179-221,
/// :2838-2852; MySqlQueries.java:165-167, :229).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rename {
    pub character_id: i64,
    pub old_name: String,
    pub new_name: String,
    pub former_name: String,
    pub former_hash: i64,
    pub change_type: i32,
    pub time_sec: i64,
    pub who_changed: String,
    pub reason: String,
}

/// What became of a rename.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renamed {
    Made,
    /// Parked with the world holding the session, which makes it after its player's final save.
    Parked,
    /// Not made: a world holds the session and the rename was to be made only while none does.
    Held,
    /// Not made: the world holding the session is down or its heartbeat is stale.
    Stale,
    /// Not made: another account holds the new name.
    Taken,
    /// Not made: the account no longer has the old name.
    Gone,
}

impl Renamed {
    /// `Enum.name`.
    pub fn name(self) -> &'static str {
        match self {
            Renamed::Made => "MADE",
            Renamed::Parked => "PARKED",
            Renamed::Held => "HELD",
            Renamed::Stale => "STALE",
            Renamed::Taken => "TAKEN",
            Renamed::Gone => "GONE",
        }
    }
}

/// How a rename meets a session a world holds: whether it is parked with the holder; the epoch of this world's own
/// session whose player is logging out (UsernameChange.java:35-41), 0 for none; what the holder tells its player;
/// and the staff member the holder tells once it makes the rename.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renaming {
    pub park: bool,
    pub logout_epoch: i64,
    pub lines: Vec<String>,
    pub issuer: String,
}

impl Renaming {
    /// Upstream's rename of a player not online (Moderator.java:620-645): made only while no world holds the
    /// session.
    pub fn offline() -> Renaming {
        Renaming { park: false, logout_epoch: 0, lines: Vec::new(), issuer: String::new() }
    }

    /// A rename of a player online elsewhere: parked with the world holding it, telling its player `lines`, and
    /// `issuer` once it is made (empty for none).
    pub fn park(lines: Vec<String>, issuer: String) -> Renaming {
        Renaming { park: true, logout_epoch: 0, lines, issuer }
    }

    /// The rename of this world's player logging out, which held its session at `epoch` (0 once released).
    pub fn at_logout(epoch: i64) -> Renaming {
        Renaming { park: true, logout_epoch: epoch, lines: Vec::new(), issuer: String::new() }
    }
}

/// Upstream's `player_contact_details` row (core.sql:336-348).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactDetails {
    pub full_name: String,
    pub zip_code: String,
    pub country: String,
    pub email: String,
    pub date_modified: i64,
    pub ip: String,
}

/// A `player_security_changes` row (core.sql:374-383; SecurityChangeLog.java:17-36).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecurityChange {
    pub event: String,
    pub time_sec: i64,
    pub ip: String,
    pub message: String,
}

impl SecurityChange {
    /// `ChangeEvent.PASSWORD_CHANGE` (SecurityChangeLog.java:60).
    pub const PASSWORD: &'static str = "pass_change";
    /// `ChangeEvent.RECOVERY_QUESTIONS_CHANGE` (SecurityChangeLog.java:61).
    pub const RECOVERY: &'static str = "recovery_change";
    /// `ChangeEvent.CONTACT_DETAILS_CHANGE` (SecurityChangeLog.java:62).
    pub const CONTACT: &'static str = "contact_change";
}

/// What a recovery attempt reads of an account (RecoveryAttemptRequest.java:102-112).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForRecovery {
    pub data: LoginData,
    pub recovery: Option<Recovery>,
    pub online: bool,
}

/// Upstream's `PlayerIps`: the players row's `login_ip` and `creation_ip`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerIps {
    pub login_ip: String,
    pub creation_ip: String,
}

/// Upstream's `LinkedPlayer`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedPlayer {
    pub id: i64,
    pub username: String,
    pub banned: i64,
    pub group_id: i32,
    pub global_mute: Option<i64>,
    pub mute_expires: Option<i64>,
}

/// An account's ban and its user's mutes, each an end: -1 for good, 0 for none, else wall ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sanctions {
    pub banned: i64,
    pub mute_expires: i64,
    pub global_mute: i64,
}

/// The user's mutes and map opt-out, which every account of the user shares (docs/account-changes.md §2.4):
/// upstream keeps the mutes in the player's cache as `mute_expires`, `global_mute` (Longs) and `shadow_mute` (a
/// Boolean) (Player.java:1346-1376, :2120-2136). Each end is -1 for good, 0 for none, else wall ms; none where
/// upstream would hold no key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UserFlags {
    pub mute_expires: Option<i64>,
    pub global_mute: Option<i64>,
    pub shadow_mute: Option<bool>,
    pub map_hidden: bool,
}

impl UserFlags {
    pub const NONE: UserFlags =
        UserFlags { mute_expires: None, global_mute: None, shadow_mute: None, map_hidden: false };
}

/// One of [`UserFlags`], by the name staff rows and upstream's cache give it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    MuteExpires,
    GlobalMute,
    ShadowMute,
    MapHidden,
}

impl Flag {
    /// Every flag's name, which no character's cache holds: a save leaves out a key of one.
    pub const NAMES: [&'static str; 4] = ["mute_expires", "global_mute", "shadow_mute", "map_hidden"];

    pub fn key(self) -> &'static str {
        match self {
            Flag::MuteExpires => "mute_expires",
            Flag::GlobalMute => "global_mute",
            Flag::ShadowMute => "shadow_mute",
            Flag::MapHidden => "map_hidden",
        }
    }
}

/// How a [`FlagChange`] writes its flag: set; `updateMute` (MySqlGameDatabase.java:2706-2722), set only where one
/// is stored; or set where the stored value is still the one expected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlagMode {
    Set,
    Update,
    SetIf,
}

/// One user flag an [`AccountChange`] writes: a Long for an end, a Boolean for the others, a null for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlagChange {
    pub flag: Flag,
    pub value: CacheValue,
    pub mode: FlagMode,
    pub expected: CacheValue,
}

/// What a staff command's change of an account asks beyond its state (docs/account-changes.md §4.2, §4.9).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub issuer_group: Option<i32>,
    pub held_only: bool,
    pub lines: Vec<String>,
}

/// An account change (docs/account-changes.md §4.2): absolute values for the account named `username`, none
/// leaving a field as it is: a deliberate deviation (design §2, D-account-state).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountChange {
    pub username: String,
    pub rank: Option<i32>,
    pub banned: Option<i64>,
    pub flags: Vec<FlagChange>,
    pub kick: bool,
    pub issuer: Option<String>,
    pub action: String,
    pub password_of: Option<String>,
    pub command: Option<Command>,
}

/// An account's state as every world keeps a copy of it (docs/account-changes.md §4.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountState {
    pub id: i64,
    pub username: String,
    pub former_name: String,
    pub rank: i32,
    pub version: i64,
    pub banned: i64,
    pub flags: UserFlags,
}

/// What became of an [`AccountChange`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changed {
    Made,
    Refused,
    NotHeld,
    NoAccount,
}

/// An account change's outcome: the state as the change found it and after it, and the world that held its session
/// and the character it held there, 0 for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeOutcome {
    pub changed: Changed,
    pub before: Option<AccountState>,
    pub state: Option<AccountState>,
    pub held_by: i32,
    pub held_character: i64,
}

/// What a change or a rename runs, once, when it first waits for the database (`Runnable outOfReach`).
pub type OutOfReach = Box<dyn FnOnce() + Send>;

/// Where characters persist.
pub trait CharacterStore: Send + Sync {
    fn load(&self, username: &str) -> Completion<Option<RowRef>>;

    fn create(&self, c: NewCharacter) -> Completion<RowRef>;

    /// `checkRecentlyRegistered`'s count (MySqlGameDatabase.java:495-510): the accounts made from the IP since that
    /// game-time second, exclusive.
    fn registered_since(&self, ip: &str, since_sec: i64) -> Completion<i32>;

    /// Every stored username, in `String` order.
    fn usernames(&self) -> Completion<Vec<String>>;

    /// Every account as the players table keeps it, by id.
    fn accounts(&self) -> Completion<Vec<Account>>;

    /// Replaces the stored character with `row`, in one transaction.
    fn save(&self, row: RowRef) -> Completion<()>;

    /// One skill's maximum of the character `id`, the rest of its row left as stored.
    fn save_max_skill(&self, id: i64, skill: i32, max: i32) -> Completion<()>;

    /// The login stamp of the character `id`, `PlayerOnlineFlagQuery`'s `login_date` and `login_ip`
    /// (PlayerOnlineFlagQuery.java:16-21).
    fn stamp_login(&self, _id: i64, _login_date_sec: i64, _ip: &str) -> Completion<()> {
        unreachable("keeps login stamps")
    }

    /// The cache of the character `id` replaced, the rest of its row left as stored.
    fn save_cache(&self, _id: i64, _cache: crate::persist::character_row::CacheMap) -> Completion<()> {
        unreachable("keeps cache rows")
    }

    /// The session claim (design §8), once `loaded`'s password has checked: the character as stored when the claim
    /// took hold, or none while a claim of the identity is pending or joined on this world, or held by any other
    /// ("already logged in"), deliberate deviations (design §2, U1, U2). With `via_map` the session is marked as
    /// held by a map login; a store that keeps sessions for several worlds fails a claim with [`StoreError::HeldByMap`]
    /// while another world holds the session for one, a deliberate deviation (design §2, D-map-control). By default
    /// every claim is granted with the row it loaded.
    fn claim(&self, loaded: &RowRef, _via_map: bool) -> Completion<Option<RowRef>> {
        Completion::done(Some(loaded.clone()))
    }

    /// The logout's final save and the session's release, in one transaction.
    fn save_and_release(&self, row: RowRef) -> Completion<()> {
        self.save(row)
    }

    /// Every account of the deployment with a character, by its character's id (`CharacterStore.staffIndex`).
    fn staff_index(&self) -> Completion<Vec<crate::persist::staff_index::Entry>> {
        unreachable("keeps the staff index")
    }

    /// The deployment's staff rules (`staff_rules`); upstream's split for a store that keeps none.
    fn staff_rules(&self) -> Completion<crate::staff::StaffRules> {
        Completion::done(crate::staff::StaffRules::default())
    }

    /// Where this world's game log rows go (upstream's log tables, mysql/core.sql); none for a store that keeps none.
    fn game_logs(&self) -> Option<Arc<dyn crate::persist::game_log_writer::Sink>> {
        None
    }

    /// The world's audit log, whose lines handed before saves are asked for their commit waits for.
    fn audit_barrier(&self, _barrier: Arc<dyn AuditBarrier>) {}

    /// Each save as [`save`] or [`save_and_release`] makes it, asked for at once: a store may commit several in one
    /// transaction, and commits a group's together; each character's calls still run in the order made. A call
    /// that fails has queued none of them.
    ///
    /// [`save`]: CharacterStore::save
    /// [`save_and_release`]: CharacterStore::save_and_release
    fn save_all(&self, saves: Vec<ToSave>) -> Result<Asked, StoreError> {
        let mut out = Vec::with_capacity(saves.len());
        let mut durable = Vec::with_capacity(saves.len());
        for s in saves {
            // One future for both lists in Java; here its outcome is handed to each.
            let outcome = if s.release { self.save_and_release(s.row) } else { self.save(s.row) }.join();
            out.push(match &outcome {
                Ok(()) => Completion::done(()),
                Err(e) => Completion::failed(e.clone()),
            });
            durable.push(match outcome {
                Ok(()) => Completion::done(()),
                Err(e) => Completion::failed(e),
            });
        }
        Ok(Asked { saves: out, durable })
    }

    /// Frees the session of a claim that never joined the world, writing nothing.
    fn release(&self, _id: i64) -> Completion<()> {
        Completion::done(())
    }

    /// The account's [`LoginData`], or none without an account.
    fn login_data(&self, _username: &str) -> Completion<Option<LoginData>> {
        unreachable("keeps security rows")
    }

    /// [`load`] and [`login_data`] of one account at once, the login's reads before its password is checked, and
    /// whether a live login token whose SHA-256 is `token` opens the account in this realm; none asks for none.
    ///
    /// [`load`]: CharacterStore::load
    /// [`login_data`]: CharacterStore::login_data
    /// [`CharacterStore::load_for_login`] for a login whose token is a hosted bot's (`hosted`), which no other
    /// login's token opens, a deliberate deviation (design §2, D-hosted-engine).
    fn load_for_login_hosted(
        &self,
        username: &str,
        token: Option<&[u8]>,
        _hosted: bool,
    ) -> Completion<Option<ForLogin>> {
        self.load_for_login(username, token)
    }

    fn load_for_login(&self, username: &str, _token: Option<&[u8]>) -> Completion<Option<ForLogin>> {
        let row = match self.load(username).join() {
            Ok(Some(row)) => row,
            Ok(None) => return Completion::done(None),
            Err(e) => return Completion::failed(e),
        };
        match self.login_data(username).join() {
            Ok(d) => Completion::done(d.map(|data| ForLogin { row, data, token: false })),
            Err(e) => Completion::failed(e),
        }
    }

    /// The memory of the hosted bot of the character `id` as kept, with its user's on world `world`
    /// (docs/hosted-engine.md §10): read once the character's claim holds, so it is of the save the character was read
    /// at; none for no such character. A store that keeps none has none.
    /// A deliberate deviation (design §2, D-hosted-engine).
    fn hosted_memory(&self, _id: i64, _world: i32) -> Completion<Option<hosted_memory::Loaded>> {
        Completion::done(Some(hosted_memory::Loaded {
            user_id: 0,
            bot: hosted_memory::Kept::EMPTY,
            world: hosted_memory::Kept::EMPTY,
            user: hosted_memory::User::NONE,
        }))
    }

    /// User `user_id`'s kept memory as its rows hold it (docs/hosted-engine.md §10.1): the hosted bot's of character
    /// `character_id`, none for 0; their `bot.worldMemory` on world `world`, none for 0; and their `bot.userMemory`.
    /// A store that keeps none has none.
    fn hosted_memory_rows(
        &self,
        user_id: i64,
        _character_id: i64,
        _character: &str,
        _world: i32,
    ) -> Completion<hosted_memory::Loaded> {
        Completion::done(hosted_memory::Loaded {
            user_id,
            bot: hosted_memory::Kept::EMPTY,
            world: hosted_memory::Kept::EMPTY,
            user: hosted_memory::User::NONE,
        })
    }

    /// One of user `user_id`'s kept memory's rows replaced, where it still holds what `was` read of it
    /// ([`hosted_memory_rows`](CharacterStore::hosted_memory_rows)): the bot's of character `character_id` by `kept`,
    /// else the world's of `world` by `kept`, else theirs by `user`, over `was`'s version alone. False, nothing
    /// written, where it changed since. A store that keeps none refuses.
    #[allow(clippy::too_many_arguments)]
    fn hosted_memory_replace(
        &self,
        _user_id: i64,
        _character_id: i64,
        _character: &str,
        _world: i32,
        _was: hosted_memory::Loaded,
        _kept: hosted_memory::Kept,
        _user: hosted_memory::User,
    ) -> Completion<bool> {
        Completion::failed(StoreError::Unreachable("this store keeps no hosted memory".to_string()))
    }

    /// What a login token whose SHA-256 is `token` opens now (docs/bot-transport.md §12.2), and its user's number, 0
    /// for none.
    fn token_kind(&self, _token: &[u8]) -> Completion<(TokenKind, i64)> {
        Completion::done((TokenKind::None, 0))
    }

    /// Keeps `token` as a hosted bot's token for the character of the account named `username` here
    /// (docs/hosted-engine.md), open for `unused_ms` unused and `idle_ms` past each use: false for no such account. A
    /// store that keeps no tokens keeps none. A deliberate deviation (design §2, D-hosted-engine).
    fn keep_hosted_token(&self, _username: &str, _token: &str, _unused_ms: i64, _idle_ms: i64) -> Completion<bool> {
        Completion::done(false)
    }

    /// Keeps `token` as a session token of `username`'s user, for every realm and bound to no website session, opening
    /// a link and a login for `unused_ms` from now and `idle_ms` after each use: a host's, under the test capability.
    /// False for no such account. A store that keeps no tokens keeps none.
    fn keep_link_token(&self, _username: &str, _token: &str, _unused_ms: i64, _idle_ms: i64) -> Completion<bool> {
        Completion::done(false)
    }

    /// The secret of the map token key `id` (`map_token_keys`, docs/2026-11-24-world-map.md §7.2).
    fn map_token_key(&self, _id: i64) -> Completion<Option<Vec<u8>>> {
        Completion::done(None)
    }

    /// `queryFormerNameInvoluntaryChange` (MySqlGameDatabase.java:445-465, MySqlQueries.java:232).
    fn involuntary_change(&self, _attempted: &str) -> Completion<Option<FormerNameChange>> {
        unreachable("keeps former names")
    }

    /// `queryPlayerLoginDataByFormerName` (MySqlGameDatabase.java:419-443, MySqlQueries.java:141).
    fn login_data_by_former_name(&self, _former_name: &str) -> Completion<Option<FormerNameLogin>> {
        unreachable("keeps former names")
    }

    /// `renamePlayer` then `insertFormerName`, parked with the world holding the session where one does
    /// (Moderator.java:605-606, UsernameChange.java:37-41). `out_of_reach`, none for none, runs once, off the game
    /// thread, when the rename first waits for the database.
    fn rename(&self, _r: Rename, _how: Renaming, _out_of_reach: Option<OutOfReach>) -> Completion<Renamed> {
        unreachable("renames an account")
    }

    /// A staff edit posted to this world (docs/staff-edits.md §4) that it did not make: refused with `line`, or
    /// with no `line` missed, no player here holding the session it was posted to. Written only while the edit is
    /// still the one posted (`attempt`) and not yet answered; off the game thread.
    fn staff_edit_not_made(&self, _request_id: &str, _attempt: i32, _line: Option<&str>) -> Completion<()> {
        Completion::done(())
    }

    /// The epoch of the session this world's claim holds of the account named by `username_hash`; 0 for none.
    fn epoch_of(&self, _username_hash: i64) -> i64 {
        0
    }

    /// `banPlayer` (MySqlGameDatabase.java:225-251).
    fn ban(&self, _username: &str, _until: i64) -> Completion<()> {
        unreachable("keeps security rows")
    }

    /// `getContactDetails`.
    fn contact_details(&self, _username: &str) -> Completion<Option<ContactDetails>> {
        unreachable("keeps security rows")
    }

    /// `newContactDetails` with `insert`; else `updateContactDetails`.
    fn put_contact_details(&self, _username: &str, _d: ContactDetails, _insert: bool) -> Completion<()> {
        unreachable("keeps security rows")
    }

    /// A password change's writes (PasswordChangeRequest.java:92-103).
    fn change_password(&self, _username: &str, _hash: &str, _previous: Option<&str>) -> Completion<()> {
        unreachable("keeps security rows")
    }

    fn recovery(&self, _username: &str, _pending: bool) -> Completion<Option<Recovery>> {
        unreachable("keeps security rows")
    }

    fn add_recovery(&self, _username: &str, _r: Recovery, _pending: bool) -> Completion<()> {
        unreachable("keeps security rows")
    }

    /// `cancelRecoveryChangeRequest`.
    fn cancel_recovery_change(&self, _username: &str) -> Completion<()> {
        unreachable("keeps security rows")
    }

    /// `SecurityChangeLog`'s insert (SecurityChangeLog.java:46-55).
    fn add_security_change(&self, _username: &str, _change: SecurityChange) -> Completion<()> {
        unreachable("keeps security rows")
    }

    fn security_changes(&self, _username: &str) -> Completion<Vec<SecurityChange>> {
        unreachable("keeps security rows")
    }

    fn for_recovery(&self, _username: &str) -> Completion<Option<ForRecovery>> {
        unreachable("keeps security rows")
    }

    /// `newRecoveryAttempt` (RecoveryAttemptRequest.java:135, MySqlQueries.java:149).
    fn add_recovery_attempt(&self, _username: &str, _time_sec: i64, _ip: &str) -> Completion<()> {
        unreachable("keeps security rows")
    }

    /// `queryInsertLoginAttempt` (MySqlGameDatabase.java:2913-2927): false when its nonce breaks the table's
    /// unique key (sqlite/patches/2023_02_01_former_names.sql:22-25).
    fn insert_login_attempt(
        &self,
        _player_id: i64,
        _ip: &str,
        _time_sec: i64,
        _client_version: i32,
        _nonce: Option<&str>,
    ) -> Completion<bool> {
        unreachable("keeps login rows")
    }

    /// `queryPlayerIps` (MySqlGameDatabase.java:2374-2392, MySqlQueries.java:175).
    fn player_ips(&self, _username: &str) -> Completion<Option<PlayerIps>> {
        unreachable("keeps IPs")
    }

    /// Every account whose login or creation IP is one of `ips`, as the worlds write addresses, each matched whole;
    /// the caller decides which addresses relate (`client_addresses::relatable`),
    /// a deliberate deviation (design §2, D-related-addresses).
    fn linked_players(&self, _ips: Vec<String>) -> Completion<Vec<LinkedPlayer>> {
        unreachable("keeps IPs")
    }

    /// The sanctions stored for each account `usernames` names, a deliberate deviation (design §2, D-sanction-reach).
    fn sanctions(&self, _usernames: Vec<String>) -> Completion<HashMap<String, Sanctions>> {
        Completion::done(HashMap::new())
    }

    /// The account change, durable once it completes, waiting out an outage of the database; its outcome.
    /// `out_of_reach`, none for none, runs once, off the game thread, when the change first waits for the database.
    fn change_account(&self, _change: AccountChange, _out_of_reach: Option<OutOfReach>) -> Completion<ChangeOutcome> {
        unreachable("keeps accounts")
    }

    /// `queryInsertPlayerMute` for each character's account (MySqlQueries.java:133; MySqlGameDatabase.java:2686-2704,
    /// :2762-2790): the user's `flag`, an end, set to `end`. `username` names the lane, the first character's.
    fn insert_mute(&self, _username: &str, _character_ids: Vec<i64>, _flag: Flag, _end: i64) -> Completion<()> {
        unreachable("writes mutes alone")
    }

    /// `updateMute` for each character's account (MySqlQueries.java:215, MySqlGameDatabase.java:2706-2722,
    /// :2792-2822): the user's `flag` set to `end` where one is stored.
    fn update_mute(&self, _username: &str, _character_ids: Vec<i64>, _flag: Flag, _end: i64) -> Completion<()> {
        unreachable("writes mutes alone")
    }

    /// `lines` told to every character of the user owning the account `username` that a world holds, the account's
    /// own aside: a mute's notice to the user's other characters online, as the mute is theirs too,
    /// a deliberate deviation (design §2, D-user-state). A store whose accounts are each a user of their own tells
    /// none.
    fn tell_other_characters(&self, _username: &str, _lines: Vec<String>) -> Completion<()> {
        Completion::done(())
    }

    /// A deliberate deviation (design §2, D-ipv6-sanction-prefix): each mute stored for the users of the realm's
    /// characters last logged in from the IP set to 0; from any address its mute held (`ClientAddresses.held`), an
    /// IPv6 one's /56.
    fn clear_mutes_by_login_ip(&self, _ip: &str) -> Completion<()> {
        unreachable("writes mutes alone")
    }

    /// `players.banned` set for each account (MySqlGameDatabase.java:254-268): the account's ban replaced by one
    /// until `until` ms, -1 for good, none at 0; each of `kick` unregistered wherever its session is held as its ban
    /// commits.
    fn ban_all(&self, _usernames: Vec<String>, _until: i64, _kick: Vec<String>) -> Completion<()> {
        unreachable("keeps security rows")
    }

    /// `copyPassword` (MySqlQueries.java:82): the account named exactly `to` given the password and legacy salt of
    /// the one named `from`, ignoring case.
    fn copy_password(&self, _from: &str, _to: &str) -> Completion<()> {
        unreachable("keeps security rows")
    }

    /// Where this world's login history goes ([`crate::persist::login_history`]); none for a store that keeps none.
    fn login_history(&self) -> Option<Arc<dyn crate::persist::login_history::Sink>> {
        None
    }

    /// `updatePlayerLocation` (MySqlQueries.java:216).
    fn move_character(&self, _username: &str, _character_id: i64, _x: i32, _y: i32) -> Completion<()> {
        unreachable("moves a character alone")
    }

    /// One stored item gone (MySqlQueries.java:109, :112, :118): the item `loaded` from the container (0
    /// inventory, 1 equipment, 2 bank), while its slot still holds it as loaded.
    fn remove_item(&self, _username: &str, _character_id: i64, _container: i32, _loaded: Slot) -> Completion<()> {
        unreachable("removes an item alone")
    }

    /// `save_BankRemovePartialStack` (MySqlQueries.java:113).
    fn set_item_amount(
        &self,
        _username: &str,
        _character_id: i64,
        _container: i32,
        _loaded: Slot,
        _amount: i32,
    ) -> Completion<()> {
        unreachable("removes an item alone")
    }

    fn close(&self);
}

/// What a row's writes outside a save make of it, as the Java store's `with…` copies do.
pub fn with_slots(r: &CharacterRow, container: i32, change: impl FnOnce(&mut Vec<Slot>)) -> CharacterRow {
    let mut next = r.clone();
    match container {
        0 => change(&mut next.inventory),
        1 => change(&mut next.equipment),
        _ => change(&mut next.bank),
    }
    next
}
