//! A logged-in player.
//!
//! The fields are `fastrsc.server.model.player.Player`'s, in its order. What that class keeps for the packages
//! this crate has not built is theirs to add with them: the client's limits and recording (protocol, net), the
//! batch and the stat restoration (player), the peer and the global chat's reader (social), the login history's session and ends, the account's
//! later state, the handovers, the staff edits, the joint saves and the auction escrow (persist, login, staff,
//! market), and the pending username change (content).

use super::item::ItemRef;
use super::party::{Invite, PartyRef};
use super::{ConcurrentHashOrder, Duel, Ignores, ItemList, Membership, MenuHandler, NpcAppearance, PlayerCache, Trade};
use crate::event::EventId;
use crate::fault::Fault;
use crate::model::ground_item::Source;
use crate::model::mob::Mob;
use crate::model::npc::Interaction;
use crate::model::{GameWorld, MobRef, NpcId, PlayerId};
use crate::protocol::client_profile::{ClientProfile, LoginLimits};
use crate::protocol::outbox::Outbox;
use crate::view::PlayerView;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

/// `Equipment.SLOT_COUNT`.
pub const EQUIPMENT_SLOTS: usize = 14;
/// `Inventory.MAX_SIZE`.
pub const INVENTORY_SIZE: usize = 30;
/// `Player.MAX_FATIGUE`.
pub const MAX_FATIGUE: i32 = 150_000;
/// The appearance sprite slots (`Player.wornItems`, Player.java:354).
pub const WORN_SLOTS: usize = 12;
/// `BankPreset.PRESET_COUNT`.
pub const BANK_PRESETS: usize = 2;

/// `PlayerSettings.BLOCK_ALL_CACHES` (PlayerSettings.java:23-29).
const BLOCK_ALL_CACHES: [&str; 5] = [
    "setting_block_all_chat",
    "setting_block_all_private",
    "setting_block_all_trade",
    "setting_block_all_duel",
    "setting_hide_all_status",
];

/// `UnregisterForcefulness`: a logout packet fails in combat, a closed channel waits it out, the wait's end forces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Force {
    Forced,
    WaitUntilCombatEnds,
    FailInCombat,
}

/// A private message waiting in the queue: the line and the friend's hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrivateMessage {
    pub message: String,
    pub friend: i64,
}

/// One `PlayerAppearance` object's impersonation: the NPC shown, none for none.
#[derive(Clone, Debug, Default)]
pub struct Impersonation {
    pub npc: Option<NpcAppearance>,
}

/// The user's mutes and map opt-out, the store's `CharacterStore.UserFlags` as the model reads it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserFlags {
    pub mute_expires: Option<i64>,
    pub global_mute: Option<i64>,
    pub shadow_mute: Option<bool>,
    pub map_hidden: bool,
}

/// What dealt a player damage, as `trackedDamageFromMob` keys it: a player under its username hash (its UUID), an
/// NPC as itself, respawns and all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum TrackKey {
    Player(i64),
    Npc(NpcId),
}

/// A staff rename run after a save, content's `UsernameChange.doChangeUsername`.
pub type UsernameChange = Rc<dyn Fn(&mut GameWorld) -> Result<(), Fault>>;

/// A logged-in player: the state the digest, world entry and the view read. Owned by the game thread.
/// A session attached to the character beside its first: its connection's accept ordinal, its outbox, and its view,
/// none for a hosted seat, which is sent none. A deliberate deviation (design §2, D-attach).
pub struct Attached {
    pub session: u32,
    pub out: Outbox,
    pub view: Option<Box<PlayerView>>,
}

pub struct Player {
    pub mob: Mob,
    pub username: String,
    pub username_hash: i64,
    pub index: i32,

    pub level: Vec<i32>,
    pub max_level: Vec<i32>,
    /// The experience by skill, in quarter points, as the world holds it.
    pub xp: Vec<i64>,
    /// `Skills.expCaps` (Skills.java:28, :220-222): the second each skill first reached the experience limit or
    /// wrapped, 0 for never. Nothing reads it but the stamp itself; it is not stored.
    pub exp_caps: Vec<i64>,

    pub fatigue: i32,
    pub combat_style: i32,
    pub prayers: Vec<bool>,
    /// `Player.skullEvent`: the "Player Add Skull" event while skulled, else none.
    pub skull_event: Option<EventId>,
    /// `Player.chargeEvent`: the "Charge Spell Removal" event while charged, else none.
    pub charge_event: Option<EventId>,
    /// `PlayerSettings.attackedBy`: game ms each player last attacked this one, by username hash.
    pub attacked_by: fastrsc_java::map::HashMap<i64, i64>,
    /// `Player.kills` and `deaths`: players killed and deaths to a player, in the wilderness.
    pub pk_kills: i32,
    pub pk_deaths: i32,
    /// `lastAntidote` and `poisonProtectionTime`: game ms, 0 for none (Player.java:232-236).
    pub last_antidote: i64,
    pub poison_protection_time: i64,
    /// `Player.cannonEvent` (Player.java:118): content's cannon firing, which every reset stops.
    pub cannon_event: Option<EventId>,

    pub inventory: ItemList,
    pub equipment: [Option<ItemRef>; EQUIPMENT_SLOTS],
    pub bank: ItemList,
    /// Each preset's 30 inventory and 14 equipment slots; none for an empty one.
    pub preset_inventory: [[Option<ItemRef>; INVENTORY_SIZE]; BANK_PRESETS],
    pub preset_equipment: [[Option<ItemRef>; EQUIPMENT_SLOTS]; BANK_PRESETS],
    /// The quests' stages by quest id; changed only through [`Player::set_quest_stage`].
    quests: BTreeMap<i32, i32>,
    pub quest_points: i32,
    /// The NPC kills by NPC id; changed only through [`Player::put_kills`].
    kills: BTreeMap<i32, i32>,
    /// The ids of the kills in the order upstream's `killCache` first had them put (Player.java:111): the login's
    /// rows (PlayerService.java:363-369), then each NPC's first kill (Player.java:3661-3662). Nothing is ever
    /// removed from that `HashMap`, so its iteration order, which `::kills` lists in (RegularPlayer.java:1148,
    /// :1164), follows from this order alone. Upstream's rows come back as they were first inserted
    /// (MySqlQueries.java:158 has no ORDER BY, over a table keyed by its `ID` alone), which is first-kill order
    /// within a bucket; the store hands a login its rows by NPC id, so two ids of one bucket that were both loaded
    /// list the lower first until the store keeps this order.
    kills_put: Vec<i32>,
    pub npc_kills: i32,
    /// `Player.lastNpcKilledId`: -1 for none this session.
    pub last_npc_killed_id: i32,
    /// The `can_range_again` attribute: a tick before which no shot is fired; 0 for none.
    pub can_range_again: i64,
    /// `Player.rangeEvent` and `throwingEvent`: the shooting under way, none for none.
    pub range_event: Option<EventId>,
    pub throwing_event: Option<EventId>,
    /// The `warned_xp_off` attribute: told once a session that experience is off.
    pub warned_xp_off: bool,
    /// The player cache: Integer, String, Boolean or Long values.
    pub cache: PlayerCache,
    /// The user's mutes and map opt-out in play (`setMuteExpires` and the rest, Player.java:1346-1376).
    pub flags: UserFlags,
    /// The account's state as this world last knew it stored (docs/account-changes.md §4.5): its rank and its
    /// user's flags, at `account_version`. The play is compared with it at each tick boundary, and what differs is
    /// an account change; a later state from another world is taken into both.
    pub account_rank: i32,
    pub account_flags: UserFlags,
    pub account_version: i64,
    /// `lastRecoveryChangeRequest` (Player.java:248): the wall second of the account's pending recovery change as
    /// the load read it, 0 for none; the welcome box counts the days since it.
    pub last_recovery_change_request: i64,
    /// The account changes of this player's play not yet committed.
    pub account_pending: i32,
    /// `Player.accountLater`: the latest account state another world, a tool or the store's answer gave while a
    /// change of this play was being written, taken once none is.
    pub account_later: Option<crate::persist::character_store::AccountState>,
    /// The staff edits made to the player not yet known stored, which every save carries (`staffEdits`).
    pub staff_edits: Vec<crate::persist::StaffEditDone>,
    /// Each staff edit tried on the player this session, by its request: empty for one made, else its refusal
    /// (`staffEditsMade`).
    pub staff_edits_made: std::collections::HashMap<String, String>,

    pub sleeping: bool,
    /// `sleepStateFatigue`: the fatigue the sleep screen shows, falling while the player sleeps.
    pub sleep_state_fatigue: i32,
    /// The generated sleep word, or the prerendered image's index, the answer is checked against.
    pub sleepword: Option<String>,
    pub prerendered_sleepword_index: i32,
    /// `incorrectSleepTries`: wrong answers since the last right one, counted on worlds with fatigue.
    pub incorrect_sleep_tries: i32,
    pub group_id: i32,
    /// `denyAllLogoutRequests`, staff's `::stayin` (Player.java:138, :2095-2106); for the session only.
    pub deny_all_logout_requests: bool,
    /// Auto camera, one mouse button, sound off: the players table's `cameraauto`, `onemouse` and `soundoff`, whose
    /// column defaults a new character gets (1, 0, 0).
    pub game_settings: [bool; 3],
    /// `Player.preferredLanguage` as a locale name: set at login from the cache (PlayerService.java: 472-478) and
    /// kept for the session, whatever later happens to the cache key.
    pub preferred_language: String,
    /// Block chat, private, trade, duel, hide status: the players table's `block_*` columns.
    pub privacy: [i32; 5],

    /// Game-time seconds of the last login, from the store; 0 for a character that never logged in.
    pub last_login: i64,
    pub last_ip: String,
    /// This session's login, which `World.registerPlayer` writes on the stored account as it joins (World.java:678):
    /// game-time seconds and the client's IP; 0 and none before the player joins.
    pub login_stamp: i64,
    pub login_ip: Option<String>,
    /// Whether this session is the operator's own from an address not public, under `public_clients_only`:
    /// `login_ip` is still its connection's, which the packet filter counts, but the account keeps `last_ip`, so
    /// the address is matched and sanctioned nowhere.
    pub operator_local: bool,
    /// Whether this session plays over a fastrsc link (a bot channel, the launcher's or the browser client's), whose
    /// login a session or browser token opened, never a game password (D-bot-transport, D-browser-link).
    pub linked: bool,
    /// Whether a map control plays this session (docs/2026-11-24-world-map.md §7.8): a direct login of the character
    /// takes it over. A deliberate deviation (design §2, D-map-control).
    pub map_controlled: bool,
    /// Whether a hosted bot plays this session (docs/hosted-engine.md): its outbox writes typed records for its engine
    /// and it is sent no view. A deliberate deviation (design §2, D-hosted-engine).
    pub hosted: bool,
    /// A hosted bot whose engine checks its views against the server's: its view, made as a socket player's and
    /// written nowhere, keeps the chat its updates carried, and the engine is told what it holds each tick
    /// (`hosted_generator::VIEW_CHECK`). D-hosted-engine.
    pub view_checked: bool,
    /// A hosted bot whose views are not checked: its view keeps its NPCs and its zone alone, what content reads of it
    /// (the cannon's targets, the zone change); its engine makes the rest from the world's feed. D-hosted-engine.
    pub view_npcs_only: bool,
    /// A hosted-family channel's player's view updates, its custom client's frames within that client's buffer, which
    /// the update writes to the seat as VIEW records ([`crate::protocol::hosted_view`]); none for any other session.
    /// D-hosted-family.
    pub view_out: Option<Box<Outbox>>,
    /// A hosted bot's memory, its seat's, which its saves take and write with it (docs/hosted-engine.md §10); none for
    /// any other session. D-hosted-engine.
    pub hosted_memory: Option<std::sync::Arc<dyn crate::persist::hosted_memory::Source>>,
    /// The picture of the word the player sleeps on, which a session attaching while it sleeps is sent; none awake.
    /// A deliberate deviation (design §2, D-attach).
    pub sleep_picture: Option<Rc<crate::protocol::outbox::SharedPending>>,
    /// The character's other sessions on this world beside its first (docs/hosted-engine.md §11), in the order they
    /// attached: each sent every event as the first is, in its own protocol, and its own view. Empty for a player of
    /// one session, as every player is where `sessions_per_character` is 1.
    /// A deliberate deviation (design §2, D-attach).
    pub attached: Vec<Attached>,
    /// A hosted seat of the player to close at the end of its turn, the CLOSED code its engine is told
    /// (`PlayerTick.dropHosted`); 0 for none. D-hosted-engine.
    pub drop_hosted: i32,
    /// `LoginRequest.usernameChangeType` (LoginRequest.java:40): how the login's name led to this account, -1 when
    /// it is the account's own; the join explains an inappropriate (1) or released (3) one
    /// (ActionSender.java:2171-2182).
    pub username_change_type: i32,
    /// `Player.changingAppearance`: the appearance screen is open, so an appearance packet is taken.
    pub changing_appearance: bool,
    /// `changingRecovery` and `changingDetails`: the recovery or contact details screen was sent.
    pub changing_recovery: bool,
    pub changing_details: bool,
    /// The `failedTicks` attribute: ticks in a row `guardPlayer` caught (Server.java:676-683).
    pub failed_ticks: i32,
    /// `UpdateFlags.hpUpdate`: the server index its `HpUpdate` was made with, -1 for none; the hits are read as the
    /// update is written (HpUpdate.java:12-24).
    pub hp_update: i32,
    /// `openPkPoints`, kept in the cache's `openpk_points` over a logout or a save (Player.java:1017-1019).
    pub open_pk_points: i64,
    /// `currentLogin`: game ms of `setLoggedIn(true)` (Player.java:2079).
    pub current_login: i64,
    pub iron_man: i32,
    pub iron_man_restriction: i32,
    /// `IRON_MAN_HC_DEATH`: what a hardcore iron man became at its death (Player.java:512-515).
    pub iron_man_hc_death: i32,
    /// `Player.party`, none out of one.
    pub party: Option<PartyRef>,
    /// `activePartyInvitation`: the invite this player has yet to answer.
    pub party_invite: Option<Rc<RefCell<Invite>>>,
    /// `expShared`, only ever set to 0 (Party.java:65).
    pub exp_shared: i32,

    /// `PlayerAppearance`: hair, top, trouser and skin colours, head and body sprites.
    pub hair_colour: i32,
    pub top_colour: i32,
    pub trouser_colour: i32,
    pub skin_colour: i32,
    pub head_sprite: i32,
    pub body_sprite: i32,
    /// `PlayerAppearance.impersonatingNpc` with its `npcAppearance` (PlayerAppearance.java:19-20, :184-191), the
    /// state of the appearance object the player has now: `PlayerSettings.setAppearance` hands over another
    /// (PlayerSettings.java:115-117), and the appearance screen makes a new one
    /// (PlayerAppearanceUpdater.java:62-95). Saves keep the player's own colours (GameDatabase.java:818-821).
    pub impersonation: Impersonation,
    pub male: bool,
    /// `Player.wornItems`: the appearance id shown per sprite slot.
    pub worn_items: [i32; WORN_SLOTS],
    pub appearance_id: i32,
    /// `UpdateFlags.appearanceChanged`, true for a new player (UpdateFlags.java:19).
    pub appearance_changed: bool,
    pub unlocked_skin_colours: Vec<bool>,

    /// Friends by username hash, in hash order (`Social.friendList`, a TreeMap), with the names as added.
    pub friends: BTreeMap<i64, String>,
    /// `friendListFormerNames`.
    pub friend_former_names: BTreeMap<i64, String>,
    /// `Social.ignoreList`, in the order added, a name twice when ignored twice.
    pub ignores: Ignores,
    /// `ignoreListFormerNames`: each ignored hash's former name's hash, kept when the hash is unignored.
    pub ignore_former_hashes: BTreeMap<i64, i64>,
    /// The name's socials as the bus orders the changes to them, which its saves store, on a world whose bus keeps its
    /// messages; none on another, or once the bus lost changes this world had yet to read.
    /// A deliberate deviation (design §2, D-socials-every-realm).
    pub ordered: Option<Box<crate::social::Ordered>>,
    /// This session's number on its world, which its changes to its socials carry.
    pub socials_session: i64,
    /// `getFormerName`: "" for an account never renamed.
    pub former_name: String,
    /// `privateMessageQueue`: at most two, one delivered a tick (Player.java:2364-2368).
    pub private_messages: VecDeque<PrivateMessage>,
    /// The friends this session's client holds, by hash, as `friends::shown_friends` keeps them.
    pub shown_friends: Option<BTreeSet<i64>>,
    /// The ignores it holds, by hash, a hash at least once; both none until it is sent its first list, neither past
    /// its profile's limit.
    pub shown_ignores: Option<Vec<i64>>,

    pub logged_in: bool,
    /// The client's version: the profile's at login, which `::setversion` may change (RegularPlayer.java:1293).
    /// Content reads it for what was out by a client version (docs/protocol-layer.md §5.4); the codec stays the
    /// profile's.
    pub client_version: i32,
    /// The code its login was answered with, which a session's recording begins with
    /// (LoginPacketHandler.java:62-65).
    pub login_response: i32,
    /// `questStages`' key order: a ConcurrentHashMap (Player.java:113), which is only ever put into.
    pub quest_order: ConcurrentHashOrder,
    quest_writes: i64,
    /// `Player.unregisterRequest`: asked for during the tick, decided at its logout phase.
    pub unregister_requested: bool,
    /// The request's `UnregisterForcefulness`.
    pub unregister_force: Option<Force>,
    /// `Player.unregisterEvent`: the "Unregister Player" event, once a request has had to wait; cleared by
    /// [`Player::connection_restored`] alone.
    pub unregister_event: Option<EventId>,
    /// The logout's wall ms, for the login history; 0 before the logout.
    pub logout_ms: i64,
    /// How the session ends, for the login history; none is unknown (`logoutEnd`). Set by
    /// [`Player::set_logout_end`] alone, which keeps [`Player::closed_code`] with it.
    logout_end: Option<crate::persist::login_history::End>,
    /// The CLOSED code of [`Player::logout_end`] (`EngineFrames.closedCode`), shared with its hosted seats, each of
    /// which reads it as it closes, as Java's reads `logoutEnd` then (GameServer.java:663-667). D-hosted-engine.
    pub closed_code: std::sync::Arc<std::sync::atomic::AtomicI32>,
    /// What the login history keeps beside the end (`logoutDetail`).
    pub logout_detail: Option<String>,
    /// The end and detail the unregister request not yet taken gives the session (`requestEnd`, `requestDetail`).
    pub request_end: Option<crate::persist::login_history::End>,
    pub request_detail: Option<String>,
    /// The session's key in the login history while it is open, and once it is closed (`history`,
    /// `closedHistory`).
    pub history: Option<crate::persist::login_history::Session>,
    pub closed_history: Option<crate::persist::login_history::Session>,
    /// `isUnregistering`: the logout has begun; the save that ends it is queued.
    pub unregistering: bool,
    /// The logout save has finished: the player leaves the world list between ticks.
    pub unregistered: bool,
    /// The connection's read side has ended.
    pub connection_closed: bool,
    /// Another world holds this player's session: it logs out and leaves without being saved (design §8).
    pub session_lost: bool,
    /// Game time of the player's construction at login (`sessionStart`, reference Player.java:446).
    pub session_start: i64,
    /// The logout save is queued: the connection is closing and nothing more goes out.
    pub logout_queued: bool,
    /// The store's row id, the stored password and when the character was made (wall seconds); the row id is
    /// written through [`Player::set_database_id`].
    database_id: i64,
    /// This player as the items its pack or stake leaves keep it.
    pub source: Rc<Source>,
    pub password: Option<String>,
    pub created_at: i64,
    /// `Player.activity`: steps and saves towards a kitten's growth (Player.java:1950-1958).
    pub activity: i32,
    /// `lastSpellCast`: wall ms, 0 for never, stored in the cache (`last_spell_cast`) with every save.
    pub last_spell_cast: i64,
    pub last_shot: i64,
    /// `usernameChangePending`: a staff rename, content's `UsernameChange.doChangeUsername`, run after each save that
    /// succeeds (PlayerService.java:102-105); it does nothing until the save is the logout's. None for none.
    pub username_change_pending: Option<UsernameChange>,
    /// `lastReport`: game ms of the last abuse report taken, 0 for never (Player.java:256).
    pub last_report: i64,
    /// `lastExchangeTime` and `lastClientActivity`: game ms, the player's construction at first (reference
    /// Player.java:145, :262).
    pub last_exchange_time: i64,
    pub last_client_activity: i64,
    /// `lastSaveTime`, `lastTimedEvent` and `Mob.lastMovement`: game ms, the player's construction at first.
    pub last_save_time: i64,
    pub last_timed_event: i64,
    pub last_moved: i64,
    /// The movement timer's count, the ticks out of combat since `last_moved` was last set, and the `last_moved` it
    /// counts from (PlayerEvents.updateTimeouts). Upstream counts game time since `lastMoved`
    /// (GameStateUpdater.java:121-131).
    pub still_ticks: i32,
    pub still_since: i64,
    /// `Mob.warnedToMove`: told to move by the idle check.
    pub warned_to_move: bool,
    /// `Player.speakTongues` (Player.java:141), content's to set: its public and private chat garbled
    /// (ChatHandler.java:46-50, FriendHandler.java:180-184).
    pub speak_tongues: bool,
    /// `Player.preferredIcon` (Player.java:137), content's to set (`::set_icon`, PlayerModerator.java:803-812): the
    /// icon staff chose, -1 for none; never saved.
    pub preferred_icon: i32,
    /// `Player.isSaving`: a save is queued and not yet written.
    pub saving: bool,
    /// A save other than the periodic autosave was asked for (a trade's, a duel's, the bank's, the auction house's,
    /// content's): the next save taken commits durably whatever the store does with autosaves.
    pub durable_save: bool,
    /// A save other than the periodic autosave was asked for while one was being written: another is taken once
    /// that one is, so the save asked for is never left to the next autosave,
    /// a deliberate deviation (design §2, D-forced-save-retaken).
    pub save_again: bool,
    /// Its place in the world, which only the world's lifecycle moves (docs/item-integrity.md §15.4).
    pub membership: Membership,
    /// Its friends and clan were told it is online, at its admission; told it left at its departure.
    pub announced: bool,
    /// Out of the world with its final save not yet answered: its row taken as it left, its account refused a login
    /// here and its session held from every other world until that save commits (docs/item-integrity.md §15).
    pub departing: bool,
    /// The save pass (`GameWorld.savePass`) of the player's last save the store has written; -1 before any.
    pub committed_pass: i64,
    /// The save pass of the last item to leave the player for the ground ([`crate::model::GameWorld::left`]); -1
    /// before any. Greater than [`Player::committed_pass`] while one has left since the last save the store wrote.
    pub left_pass: i64,
    /// `Player.joint`: the joint its next save commits in ([`crate::login::joint`]), none for a save alone.
    pub joint: Option<crate::login::joint::JointId>,
    /// `Player.handovers`: what it took from others since its last save was taken, each a row the store keeps with
    /// that save (docs/item-integrity.md §14.6).
    pub handovers: Vec<crate::persist::handover::Handover>,
    /// `Player.auction`: its auction house operation not yet settled, by the market's number for it
    /// (`market::escrow::Escrow`); its saves wait while it has one.
    pub auction: Option<u64>,
    /// The prayer drain's count, in drain rate: it starts at 0 at login and after running out of prayer, and is
    /// kept across everything else (Prayers.drain). Upstream keeps `prayerStatePoints` instead, 120ths of a level
    /// that every level set starts again (Skills.java:118-121).
    pub prayer_drain: i32,

    /// `Player.menuHandler`: the open option menu, none for none.
    pub menu_handler: Option<Box<dyn MenuHandler>>,
    /// `Player.option`: the menu option answered, -1 for none yet.
    pub option: i32,
    /// `UpdateFlags.actionBubble`: the item shown in a bubble over the player this tick, -1 for none; a second
    /// replaces the first; reset at cleanup.
    pub action_bubble: i32,
    /// `Player.canceledMenuHandler` (Player.java:151): a packet cancelled the open menu.
    pub canceled_menu_handler: bool,
    /// `Player.multiEndedEarly`: another player took the NPC this one's open menu was with, after twenty seconds;
    /// the dialogue that opened it reads and clears it.
    pub multi_ended_early: bool,
    /// `Player.shop`: the shop being looked at, its place in the world's shops, none for none.
    pub shop: Option<usize>,
    /// `Player.inBank`: the bank screen is open.
    pub accessing_bank: bool,
    /// `Mob.interactingNpc` and `Mob.npcInteraction`.
    pub interacting_npc: Option<NpcId>,
    pub npc_interaction: Option<Interaction>,
    /// `Player.batch`: the plugin's run of repetitions under way, none for none.
    pub batch: Option<crate::player::batch::BatchRef>,
    /// `Player.click`: 0 for a first command, 1 for a second.
    pub click: i32,

    /// The trade screen's state (`Player.trade`).
    pub trade: Trade,
    pub duel: Duel,
    /// `lastTileClicked`: the tile the player-blocking test last looked at, packed; -1 for none
    /// (Player.java:645-651).
    pub last_tile_clicked: i32,
    /// `sceneryMorph`: the scenery a player walks as, -1 for none (Player.java:147, :4393-4400).
    pub scenery_morph: i32,
    /// `WalkingQueue.playerWasWalking`: a step was taken from a path since the queue last ran dry.
    pub was_walking: bool,
    /// `Player.requiresOfferUpdate`: send the trade offers at the end of this player's tick.
    pub requires_offer_update: bool,
    /// The client's limitations from the login packet, which content reads; none when it sent none.
    pub client_limits: Option<crate::login::login_request::ClientLimits>,
    /// `qolOptOutWarned` and `certOptOutWarned` (Player.java:171-172): content warned the player once of what
    /// opting out costs; never saved.
    pub qol_opt_out_warned: bool,
    pub cert_opt_out_warned: bool,
    /// An authentic client's four ISAAC keys from its login block, which seed both ciphers at the join; none for a
    /// custom client.
    pub isaac_keys: Option<[i32; 4]>,
    /// `Player.sessionId` (Player.java:83): the session id a client of 93 to 177 logged in with, which its security
    /// blocks carry (LoginPacketHandler.java:389); 0 for any other.
    pub session_id: i32,
    /// What the client's KNOWN_PLAYERS packet last said (KnownPlayersHandler.java:10-16, Player.java:157-159): the
    /// count, and the server indices it listed; none until one came, as only a client of 61 to 204 sends it.
    pub known_players_count: i32,
    pub known_player_pids: Option<Vec<i32>>,

    /// `Player.walkToAction`: what to do on arrival, none for nothing.
    pub walk_to_action: Option<crate::action::WalkToAction>,
    /// The walk-to action running now, none outside one: the one `handlePlugin` is given for a trigger it hands
    /// over (PluginHandler.java:185-230).
    pub running_walk_to_action: Option<crate::action::WalkToId>,
    /// `Player.lastExecutedWalkToAction`.
    pub last_executed_walk_to_action: Option<crate::action::WalkToId>,
    /// The walking queue: the tiles still to step, x and y, oldest first.
    pub walk_queue: VecDeque<[i32; 2]>,
    /// `WalkingQueue.path != null`: a path is set, its steps maybe all taken. A set path that is empty is reset at
    /// the next step, which runs a drop waiting on the walk; no path is not.
    pub path_set: bool,
    /// `Mob.dropItemEvent` and `dropItemIndex`: a drop waiting for the walk to end; none for none.
    pub drop_item_event: Option<ItemRef>,
    pub drop_item_index: i32,

    /// The player's region list links ([`crate::model::Regions`]), and how often it has been taken out of a
    /// region's list.
    pub region: i32,
    pub region_prev: Option<PlayerId>,
    pub region_next: Option<PlayerId>,
    pub region_removals: i32,
    /// The tile within its region this player is listed on, -1 for none, and its tile list's links.
    pub counted_tile: i32,
    pub tile_prev: Option<PlayerId>,
    pub tile_next: Option<PlayerId>,

    /// The client's protocol profile, the default until the login sets it; `::setversion` gives the player another
    /// (RegularPlayer.java:1293), which the view tells from the last by identity.
    pub profile: Rc<ClientProfile>,
    /// What the client has been told is around it: its first session's, which content reads. Another session that
    /// becomes the first brings its own ([`Player::attached`]).
    pub view: Box<PlayerView>,
    /// What its first session is sent, written by the game thread and taken by the flush.
    pub out: Outbox,
    /// `Player.incomingPackets`: the packets read since the player's last turn, handled in its next
    /// (Player.java:2401-2414, :2486-2525).
    pub incoming: VecDeque<crate::net::Frame>,

    /// `trackedDamageFromMob` (Player.java:385, :4523-4551): each hit landed on this player, and what the defense
    /// cape blocked of it, by the mob that dealt it. Never iterated.
    tracked_damage: HashMap<TrackKey, [i32; 2]>,
    /// `Player.statRestore`: the stat restoration its login started, which its "StatRestorationEvent" runs; none
    /// before the login is answered.
    pub stat_restore: Option<crate::player::player_stat_restore::PlayerStatRestore>,
}

impl Player {
    /// `Player.send`: `packet` to every session of the player, its first's outbox, then each attached's, in the order
    /// they attached (D-attach).
    pub fn send(&mut self, packet: &crate::protocol::outbound::Outbound) -> Result<(), Fault> {
        use crate::protocol::outbound::Outbound;
        // A stat of a skill the client's arrays lack is not sent, a deliberate deviation (design §2, U260).
        let skill = match packet {
            Outbound::Stat(s) => s.skill,
            Outbound::Experience(e) => e.skill,
            Outbound::ExperienceChange(c) => c.skill,
            _ => -1,
        };
        if skill >= 0 && !self.profile.has_skill(skill) {
            return Ok(());
        }
        self.out.send(packet)?;
        for a in &mut self.attached {
            a.out.send(packet)?;
        }
        Ok(())
    }

    /// `Player.send(Outbound, Kept)`: a server message to every session, its payload kept per writer.
    pub fn send_message(
        &mut self,
        packet: &crate::protocol::outbound::Outbound,
        kept: &mut crate::protocol::outbox::Kept,
    ) -> Result<(), Fault> {
        self.out.send_message(packet, kept)?;
        for a in &mut self.attached {
            a.out.send_message(packet, kept)?;
        }
        Ok(())
    }

    /// `Player.sendLater`: [`Outbox::send_later`] on every session's outbox, a frame whose payload is still being
    /// made, shared by them (D-attach).
    pub fn send_later(&mut self, opcode: i32, payload: Box<dyn crate::protocol::outbox::Pending>) -> Result<(), Fault> {
        if self.attached.is_empty() {
            return self.out.send_later(opcode, payload);
        }
        let shared = crate::protocol::outbox::SharedPending::new(payload);
        self.out.send_later(opcode, Box::new(shared.clone()))?;
        for a in &mut self.attached {
            a.out.send_later(opcode, Box::new(shared.clone()))?;
        }
        Ok(())
    }

    /// `Player.sendOnTutorial`'s and `sendOnBlackHole`'s marks, on every session's outbox.
    pub fn told_on_tutorial(&mut self, on: bool) {
        self.out.told_on_tutorial = on;
        for a in &mut self.attached {
            a.out.told_on_tutorial = on;
        }
    }

    pub fn told_on_black_hole(&mut self, on: bool) {
        self.out.told_on_black_hole = on;
        for a in &mut self.attached {
            a.out.told_on_black_hole = on;
        }
    }

    pub fn new(username: impl Into<String>, username_hash: i64, skills: usize, prayer_count: usize) -> Player {
        Player {
            mob: Mob::at_tile(0, 0),
            username: username.into(),
            username_hash,
            index: -1,
            level: vec![0; skills],
            max_level: vec![0; skills],
            xp: vec![0; skills],
            exp_caps: vec![0; skills],
            fatigue: 0,
            combat_style: 0,
            prayers: vec![false; prayer_count],
            skull_event: None,
            charge_event: None,
            attacked_by: fastrsc_java::map::HashMap::new(),
            pk_kills: 0,
            pk_deaths: 0,
            last_antidote: 0,
            poison_protection_time: 0,
            cannon_event: None,
            inventory: ItemList::new(),
            equipment: std::array::from_fn(|_| None),
            bank: ItemList::new(),
            preset_inventory: std::array::from_fn(|_| std::array::from_fn(|_| None)),
            preset_equipment: std::array::from_fn(|_| std::array::from_fn(|_| None)),
            quests: BTreeMap::new(),
            quest_points: 0,
            kills: BTreeMap::new(),
            kills_put: Vec::new(),
            npc_kills: 0,
            last_npc_killed_id: -1,
            can_range_again: 0,
            range_event: None,
            throwing_event: None,
            warned_xp_off: false,
            cache: PlayerCache::new(),
            flags: UserFlags::default(),
            account_rank: 0,
            account_flags: UserFlags::default(),
            account_version: 0,
            last_recovery_change_request: 0,
            account_pending: 0,
            account_later: None,
            staff_edits: Vec::new(),
            staff_edits_made: std::collections::HashMap::new(),
            sleeping: false,
            sleep_state_fatigue: 0,
            sleepword: None,
            prerendered_sleepword_index: 0,
            incorrect_sleep_tries: 0,
            group_id: 10,
            deny_all_logout_requests: false,
            game_settings: [true, false, false],
            preferred_language: "None".to_string(),
            privacy: [0; 5],
            last_login: 0,
            last_ip: "0.0.0.0".to_string(),
            login_stamp: 0,
            login_ip: None,
            operator_local: false,
            linked: false,
            map_controlled: false,
            hosted: false,
            view_checked: false,
            view_npcs_only: false,
            view_out: None,
            hosted_memory: None,
            sleep_picture: None,
            attached: Vec::new(),
            drop_hosted: 0,
            username_change_type: -1,
            changing_appearance: false,
            changing_recovery: false,
            changing_details: false,
            failed_ticks: 0,
            hp_update: -1,
            open_pk_points: 0,
            current_login: 0,
            iron_man: 0,
            iron_man_restriction: 1,
            iron_man_hc_death: 0,
            party: None,
            party_invite: None,
            exp_shared: 0,
            hair_colour: 2,
            top_colour: 8,
            trouser_colour: 14,
            skin_colour: 0,
            head_sprite: 1,
            body_sprite: 2,
            impersonation: Impersonation::default(),
            male: true,
            worn_items: [0; WORN_SLOTS],
            appearance_id: 0,
            appearance_changed: true,
            unlocked_skin_colours: Vec::new(),
            friends: BTreeMap::new(),
            friend_former_names: BTreeMap::new(),
            ignores: Ignores::new(),
            ignore_former_hashes: BTreeMap::new(),
            ordered: None,
            socials_session: 0,
            former_name: String::new(),
            private_messages: VecDeque::new(),
            shown_friends: None,
            shown_ignores: None,
            logged_in: false,
            client_version: 0,
            login_response: 0,
            quest_order: ConcurrentHashOrder::new(),
            quest_writes: 0,
            unregister_requested: false,
            unregister_force: None,
            unregister_event: None,
            logout_ms: 0,
            logout_end: None,
            closed_code: std::sync::Arc::new(std::sync::atomic::AtomicI32::new(0)),
            logout_detail: None,
            request_end: None,
            request_detail: None,
            history: None,
            closed_history: None,
            unregistering: false,
            unregistered: false,
            connection_closed: false,
            session_lost: false,
            session_start: 0,
            logout_queued: false,
            database_id: 0,
            source: Rc::new(Source::new()),
            password: None,
            created_at: 0,
            activity: 0,
            last_spell_cast: 0,
            last_shot: 0,
            username_change_pending: None,
            last_report: 0,
            last_exchange_time: 0,
            last_client_activity: 0,
            last_save_time: 0,
            last_timed_event: 0,
            last_moved: 0,
            still_ticks: 0,
            still_since: 0,
            warned_to_move: false,
            speak_tongues: false,
            preferred_icon: -1,
            saving: false,
            durable_save: false,
            save_again: false,
            membership: Membership::default(),
            announced: false,
            departing: false,
            committed_pass: -1,
            left_pass: -1,
            joint: None,
            handovers: Vec::new(),
            auction: None,
            prayer_drain: 0,
            menu_handler: None,
            option: -1,
            action_bubble: -1,
            canceled_menu_handler: false,
            multi_ended_early: false,
            shop: None,
            accessing_bank: false,
            interacting_npc: None,
            npc_interaction: None,
            batch: None,
            click: 0,
            trade: Trade::new(),
            duel: Duel::new(),
            last_tile_clicked: -1,
            scenery_morph: -1,
            was_walking: false,
            requires_offer_update: false,
            client_limits: None,
            qol_opt_out_warned: false,
            cert_opt_out_warned: false,
            isaac_keys: None,
            session_id: 0,
            known_players_count: 0,
            known_player_pids: None,
            walk_to_action: None,
            running_walk_to_action: None,
            last_executed_walk_to_action: None,
            walk_queue: VecDeque::new(),
            path_set: false,
            drop_item_event: None,
            drop_item_index: -1,
            region: -1,
            region_prev: None,
            region_next: None,
            region_removals: 0,
            counted_tile: -1,
            tile_prev: None,
            tile_next: None,
            profile: Rc::new(ClientProfile::of(10010, LoginLimits::NONE, false).expect("the custom client's profile")),
            view: PlayerView::new(),
            out: Outbox::new(),
            incoming: VecDeque::new(),
            tracked_damage: HashMap::new(),
            stat_restore: None,
        }
    }

    pub fn database_id(&self) -> i64 {
        self.database_id
    }

    /// The store's row id, which the items this player's pack leaves read through its [`Source`].
    pub fn set_database_id(&mut self, id: i64) {
        self.database_id = id;
        self.source.stored(id);
    }

    /// The address this session writes on the account: the login's; the stored one before the join, and when
    /// operator-local.
    pub fn recorded_ip(&self) -> &str {
        match &self.login_ip {
            Some(ip) if !self.operator_local => ip,
            _ => &self.last_ip,
        }
    }

    /// `isKnownPlayer` (Player.java:4096-4103).
    pub fn known_player(&self, index: i32) -> bool {
        let Some(pids) = &self.known_player_pids else { return false };
        pids.iter().take(self.known_players_count.max(0) as usize).any(|&pid| pid == index)
    }

    /// `getPrivacySetting(i, isUsingCustomClient())` (PlayerSettings.java:70-84): a custom client's setting as
    /// stored; an authentic client's 0 none, else 2 all when its block-all flag is set and 1 non-friends when not.
    /// `custom_privacy_options` is the client profile's.
    pub fn privacy_setting(&self, i: usize, custom_privacy_options: bool) -> i32 {
        if custom_privacy_options || self.privacy[i] == 0 {
            return self.privacy[i];
        }
        if self.cache.bool(BLOCK_ALL_CACHES[i], false) { 2 } else { 1 }
    }

    /// `Player.setClientVersion` (Player.java:3948-3950). The player is served as a client of the new version from
    /// its next packet: its profile and its generator change with it, on the same frames. A version of no family is
    /// refused, and the player keeps its own: a deliberate deviation (design §2, U116). Whether the version was set.
    pub fn set_client_version(
        &mut self,
        image: &std::sync::Arc<fastrsc_world::WorldImage>,
        version: i32,
    ) -> Result<bool, Fault> {
        use crate::protocol::client_profile::Family;
        use crate::protocol::codecs;
        let Some(family) = Family::of(version) else { return Ok(false) };
        if codecs::framing(family) != codecs::framing(self.profile.family) {
            return Err(crate::not_built::unreachable(&format!(
                "::setversion takes a version of 15 to 92 from a client of 15 to 92 (RegularPlayer.java:1277, :1292), \
                 all on one framing; not {version}, served as {} on other frames",
                format!("{family:?}").to_uppercase()
            )));
        }
        self.client_version = version;
        let profile = ClientProfile::of(version, LoginLimits::NONE, self.profile.web_socket)
            .expect("a version of a family has a profile");
        self.profile = Rc::new(profile);
        self.out.plain(codecs::framing(family), codecs::generator(family, Some(image.clone())));
        Ok(true)
    }

    /// `Player.unregister`: one request at a time (Player.java:972-978). The login history's end stays as it is.
    pub fn unregister(&mut self, force: Force) {
        self.unregister_with(force, None, None);
    }

    /// [`Player::unregister`], with the login history's end the request gives the session should the logout phase
    /// take it ([`Player::request_taken`]): `end` none keeps the end a request before it gave, as a fight's wait
    /// forcing the logout does. Nothing the game reads.
    pub fn unregister_with(
        &mut self,
        force: Force,
        end: Option<crate::persist::login_history::End>,
        detail: Option<String>,
    ) {
        if self.unregistering || self.unregister_requested {
            return;
        }
        self.unregister_requested = true;
        self.unregister_force = Some(force);
        self.request_end = end;
        self.request_detail = detail;
    }

    /// `Player.connectionRestored`: the player's connection back (a session attached where every one had closed), a
    /// request to leave not forced let go of, and the event waiting to take it with it, which the caller stops.
    /// D-attach.
    /// How the session ends, for the login history (`logoutEnd`).
    pub fn logout_end(&self) -> Option<crate::persist::login_history::End> {
        self.logout_end
    }

    pub fn set_logout_end(&mut self, end: Option<crate::persist::login_history::End>) {
        self.logout_end = end;
        self.closed_code.store(crate::net::engine_frames::closed_code(end), std::sync::atomic::Ordering::SeqCst);
    }

    pub fn connection_restored(&mut self) -> Option<EventId> {
        self.connection_closed = false;
        if self.unregister_requested && self.unregister_force != Some(Force::Forced) {
            self.unregister_requested = false;
            self.request_end = None;
            self.request_detail = None;
        }
        if self.logout_end == Some(crate::persist::login_history::End::ConnectionLost) {
            self.set_logout_end(None);
            self.logout_detail = None;
        }
        self.unregister_event.take()
    }

    /// The logout phase took the request, to log out now or once a fight ends: its end is the session's, unless one
    /// taken before it waits out a fight already, whose end stands (a connection lost in a fight is not then a
    /// time-out) but against a kick, a ban or another world's claim, which end the session whatever came first.
    pub fn request_taken(&mut self) {
        use crate::persist::login_history::End;
        if let Some(end) = self.request_end.take()
            && (self.logout_end.is_none() || matches!(end, End::Kicked | End::Banned | End::SessionLost))
        {
            self.set_logout_end(Some(end));
            self.logout_detail = self.request_detail.take();
        }
        self.request_detail = None;
    }

    /// The logout phase refused the request (a logout in a fight): the end it gave goes with it.
    pub fn request_refused(&mut self) {
        self.request_end = None;
        self.request_detail = None;
    }

    /// [`Player::unregister`] forced, with `end`: a request not yet taken (a closed connection's, which would wait
    /// out a fight) is made forced and takes `end`. Nothing once the logout has begun.
    pub fn unregister_forced(&mut self, end: Option<crate::persist::login_history::End>) {
        if self.unregistering {
            return;
        }
        self.unregister_requested = true;
        self.unregister_force = Some(Force::Forced);
        self.request_end = end;
        self.request_detail = None;
    }

    /// `PlayerAppearance.getHairColour` (PlayerAppearance.java:58-62): what an appearance block shows.
    pub fn shown_hair_colour(&self) -> i32 {
        self.impersonation.npc.map_or(self.hair_colour, |n| n.shown_hair())
    }

    /// `PlayerAppearance.getTopColour` (PlayerAppearance.java:116-120).
    pub fn shown_top_colour(&self) -> i32 {
        self.impersonation.npc.map_or(self.top_colour, |n| n.shown_top())
    }

    /// `PlayerAppearance.getTrouserColour` (PlayerAppearance.java:126-130).
    pub fn shown_trouser_colour(&self) -> i32 {
        self.impersonation.npc.map_or(self.trouser_colour, |n| n.shown_trousers())
    }

    /// The skin colour an appearance block shows, with the viewer's client's `maxSkinColor`,
    /// a deliberate deviation (design §2, U56).
    pub fn shown_skin_colour(&self, viewer_limit: i32) -> i32 {
        self.impersonation.npc.map_or(self.skin_colour, |n| n.shown_skin(viewer_limit))
    }

    /// [`Self::shown_skin_colour`] with `viewer`'s limit, and the player's own colour past it the nearest within it, as
    /// an NPC's is: a deliberate deviation (design §2, U260).
    pub fn shown_skin_colour_to(&self, viewer: &crate::protocol::client_profile::ClientProfile) -> i32 {
        match self.impersonation.npc {
            Some(n) => n.shown_skin(viewer.max_skin_color),
            None if self.skin_colour <= viewer.max_skin_color || !viewer.known_limits => self.skin_colour,
            None => crate::model::player::npc_appearance::nearest_skin(self.skin_colour, viewer.max_skin_color),
        }
    }

    /// `Player.isRanging` (Player.java:2138-2140).
    pub fn ranging(&self) -> bool {
        self.range_event.is_some() || self.throwing_event.is_some()
    }

    /// `Player.isSkulled`.
    pub fn skulled(&self) -> bool {
        self.skull_event.is_some()
    }

    /// `Player.isAdmin`: owner or admin (Player.java:2009-2011, Group.java:8-16).
    pub fn is_admin(&self) -> bool {
        self.group_id == 0 || self.group_id == 1
    }

    /// `Player.isMod`: a moderator or above (Player.java:2017-2019, Group.java:8-16).
    pub fn is_mod(&self) -> bool {
        is_mod(self.group_id)
    }

    /// `Player.hasElevatedPriveledges`: owner, admin, super moderator or moderator (Player.java:2022-2031).
    pub fn has_elevated_privileges(&self) -> bool {
        self.group_id >= 0 && self.group_id <= 3
    }

    /// `Player.isPlayerMod`: a player moderator, or a moderator or above (Player.java:2021-2023).
    pub fn is_player_mod(&self) -> bool {
        self.group_id == 8 || self.is_mod()
    }

    /// The maximum levels summed, wrapping as an `int` does.
    pub fn total_level(&self) -> i32 {
        self.max_level.iter().fold(0i32, |t, m| t.wrapping_add(*m))
    }

    /// The quests' stages by quest id, in id order.
    pub fn quests(&self) -> &BTreeMap<i32, i32> {
        &self.quests
    }

    /// `getQuestStages().put`.
    pub fn set_quest_stage(&mut self, id: i32, stage: i32) -> Result<(), Fault> {
        self.quest_writes += 1;
        if self.quests.insert(id, stage).is_none() {
            self.quest_order.put_new(id)?;
        }
        Ok(())
    }

    /// How many stages [`Player::set_quest_stage`] has set; never negative.
    pub fn quest_writes(&self) -> i64 {
        self.quest_writes
    }

    /// The NPC kills by NPC id, in id order.
    pub fn kills(&self) -> &BTreeMap<i32, i32> {
        &self.kills
    }

    /// The ids of [`Player::kills`] in the order each was first put.
    pub fn kills_put(&self) -> &[i32] {
        &self.kills_put
    }

    /// `getKillCache().put`: a first put takes its place in [`Player::kills_put`].
    pub fn put_kills(&mut self, npc_id: i32, count: i32) {
        if self.kills.insert(npc_id, count).is_none() {
            self.kills_put.push(npc_id);
        }
    }

    /// `questStages.keySet()` in its ConcurrentHashMap's order.
    pub fn quest_iteration_order(&self) -> Vec<i32> {
        self.quest_order.order()
    }

    pub fn cache_int(&self, key: &str, otherwise: i32) -> i32 {
        self.cache.int(key, otherwise)
    }

    pub fn cache_bool(&self, key: &str, otherwise: bool) -> bool {
        self.cache.bool(key, otherwise)
    }

    /// `Point.inBounds`: inclusive on every side.
    pub fn in_bounds(&self, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
        self.mob.x >= x1 && self.mob.x <= x2 && self.mob.y >= y1 && self.mob.y <= y2
    }
}

/// `Player.isMod` of a player of `group_id`.
pub fn is_mod(group_id: i32) -> bool {
    (0..=3).contains(&group_id)
}

impl GameWorld {
    /// `trackKey`: a player under its username hash, an NPC as itself.
    fn track_key(&self, source: MobRef) -> TrackKey {
        match source {
            MobRef::Player(p) => TrackKey::Player(self.player(p).username_hash),
            MobRef::Npc(n) => TrackKey::Npc(n),
        }
    }

    /// `trackedDamageFromMob`'s add (Player.java:4523-4551).
    pub fn track_damage(&mut self, p: PlayerId, source: MobRef, damage: i32, blocked: i32) {
        let key = self.track_key(source);
        let t = self.player_mut(p).tracked_damage.entry(key).or_insert([0; 2]);
        t[0] = t[0].wrapping_add(damage);
        t[1] = t[1].wrapping_add(blocked);
    }

    /// `getTrackedDamage`: -1 for a mob that has dealt none.
    pub fn tracked_damage_from(&self, p: PlayerId, source: MobRef) -> i32 {
        self.player(p).tracked_damage.get(&self.track_key(source)).map_or(-1, |t| t[0])
    }

    /// `getTrackedBlockedDamage`: -1 for a mob that has dealt none.
    pub fn tracked_blocked_damage(&self, p: PlayerId, source: MobRef) -> i32 {
        self.player(p).tracked_damage.get(&self.track_key(source)).map_or(-1, |t| t[1])
    }

    pub fn reset_tracked_damage(&mut self, p: PlayerId, source: MobRef) {
        let key = self.track_key(source);
        self.player_mut(p).tracked_damage.remove(&key);
    }

    /// `Player.resetRange` (Player.java:2679-2688): the shooting stops; the event leaves the store at the cleanup.
    pub fn reset_range_player(&mut self, p: PlayerId) {
        if let Some(e) = self.player_mut(p).range_event.take() {
            self.stop_event(e);
            self.events.release(e);
        }
        if let Some(e) = self.player_mut(p).throwing_event.take() {
            self.stop_event(e);
            self.events.release(e);
        }
    }

    /// `Player.isAntidoteProtected` (reference Player.java:2072-2074): game ms, unscaled.
    pub fn antidote_protected(&self, p: PlayerId) -> bool {
        let p = self.player(p);
        self.game_time() - p.last_antidote < p.poison_protection_time
    }

    /// `Player.canBeReattacked` (Player.java:4552-4554): a retreat's immunity, in ticks.
    pub fn can_be_reattacked(&self, p: PlayerId) -> bool {
        self.player(p).mob.ran_away_timer + i64::from(self.config.game.pvp_reattack_timer) <= self.tick()
    }

    /// Whether the player may log out: always with a menu open; never for a staff member who denies logouts
    /// (`::stayin`) and whose client was active in the last 30 s; else for a player not fighting, in no duel. A menu
    /// open lets a player out only while it owns no script but the menu's (`owned_scripts`, content's count): a
    /// dropped connection would otherwise end another script mid-way,
    /// a deliberate deviation (design §2, D-menu-cancel-keeps-busy).
    pub fn can_logout(&self, id: PlayerId, owned_scripts: i32) -> bool {
        let p = self.player(id);
        if p.menu_handler.is_some() && owned_scripts <= 1 {
            return true;
        }
        let now = self.game_time();
        if p.deny_all_logout_requests && now - p.last_client_activity < self.scaled_game_ms(30000) {
            return false;
        }
        if p.mob.in_combat() || p.duel.active {
            return false;
        }
        let cooled = (now - p.last_client_activity > self.scaled_game_ms(30000)
            || now - p.mob.combat_timer > self.scaled_game_ms(10000))
            && now - p.last_shot > self.scaled_game_ms(10000)
            && now - p.last_exchange_time > self.scaled_game_ms(3000);
        !p.mob.busy && cooled
    }
}
