//! One sample of a world for its feed (`FeedTick`): the players, NPCs and ground items that changed since the last
//! sample, or every one of them in a full sample, those gone since, the places whose scenery or boundary changed
//! against the world's boot (every one that differs in a full sample), the chat said since, the teleport bubbles shown
//! and the projectiles launched, the live ticks timed and the memory read, and the watched players' details. The game
//! thread fills it ([`super::FeedRecorder`]); the world feed's thread and the hosted engine's encoding read it. It holds
//! numbers and strings only: nothing of the world's.

/// A player's or an NPC's bits ([`PlayerRow::bits`], [`NpcRow::bits`]).
pub const IN_COMBAT: i32 = 1;
pub const SKULLED: i32 = 2;
/// Hidden from the public map: the user's `map_hidden`, or upstream's `setting_hide_online`.
pub const OPTED_OUT: i32 = 4;
/// Staff made invisible (`invisible` in the cache).
pub const HIDDEN: i32 = 8;
/// Shows no sprites of its own: a moderator possessing a mob (GameStateUpdater.java:863-870).
pub const NO_SPRITES: i32 = 16;
/// A mob new at its index since the last sample: its row replaces whatever the index held.
pub const NEW: i32 = 32;
/// Its line over its head this tick was typed in public chat ([`crate::model::ChatLine::typed`]), not said for it.
pub const TYPED_LINE: i32 = 64;
/// Teleporting this tick, which the views' tests read.
pub const TELEPORTING: i32 = 128;
/// An NPC waiting to respawn, which no view shows.
pub const RESPAWNING: i32 = 256;
/// A player that took a step this tick, which leaves the players' views to be shown anew.
pub const MOVED: i32 = 512;
/// A player sharing its party's loot ([`crate::model::ground_item::shares_loot`]).
pub const SHARES_LOOT: i32 = 1024;
/// A player not logged in, which no view shows.
pub const LOGGED_OUT: i32 = 2048;
/// A player's hits sent this tick to those who see it, apart from a hit's damage: a party member's restore
/// (`Player::hp_update`). An event of its tick, in [`PlayerRow::bits`] alone.
pub const HITS_SHOWN: i32 = 4096;
/// A player whose appearance id moved since its last sample (`Player::appearance_id`): the viewers that hold it are
/// sent its appearance. An event of its tick, in [`PlayerRow::bits`] alone.
pub const LOOK_SENT: i32 = 8192;
/// A player with an action bubble this tick (`Player::action_bubble`). An event of its tick, in [`PlayerRow::bits`] alone.
pub const BUBBLED: i32 = 16384;
/// A player with a projectile this tick (`Mob::projectile`). An event of its tick, in [`PlayerRow::bits`] alone.
pub const SHOT: i32 = 32768;

/// A chat line's bits ([`PlayerRow::line`], [`NpcRow::line`]): a line this tick.
pub const LINE: i32 = 1;
/// Muted.
pub const LINE_MUTED: i32 = 2;
/// Said for the mob by a plugin.
pub const LINE_PLUGIN: i32 = 4;
/// Said to a player, or to an NPC: its index is the line's recipient's.
pub const LINE_TO_PLAYER: i32 = 8;
pub const LINE_TO_NPC: i32 = 16;
/// A player's line as the custom client is sent it from Tutorial Island (`ViewGenerator.tutorialPlayer`).
pub const LINE_TUTORIAL: i32 = 32;

/// A place's object for none ([`PlaceRow::now`], [`PlaceRow::booted`]).
pub const SC_NONE: i32 = -1;

/// The chat kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatKind {
    Public,
    Private,
    Clan,
    Global,
}

/// A player as the sample copied it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerRow {
    pub index: i32,
    pub x: i32,
    pub y: i32,
    pub sprite: i32,
    pub hits: i32,
    pub max_hits: i32,
    /// Its combat level as the appearance block shows it, -1 on a world whose formula is not modelled.
    pub combat: i32,
    pub bits: i32,
    pub group: i32,
    /// The damage it took this tick, [`crate::model::mob::NO_DAMAGE`] for none.
    pub damage: i32,
    /// Its action bubble's item this tick, -1 for none.
    pub bubble: i32,
    /// Its look ([`crate::player::look::of`]) when it is to be sent: in a full sample, for a player new at the index,
    /// or one whose appearance changed since the last sample; else none.
    pub look: Option<[i32; crate::player::look::LENGTH]>,
    /// What it wears by the equipment tab's slots, an id (-1 none) and an amount a slot, when it changed or is to be
    /// sent whole; else none.
    pub equip: Option<[i32; 2 * EQUIP_SLOTS]>,
    pub iron_man: i32,
    /// Its party's key ([`crate::model::player::Party::feed_key`]), 0 for none.
    pub party: i32,
    /// Its chat line this tick: [`LINE`] and the rest, 0 for none; and whom it is said to, by index, -1 for none.
    pub line: i32,
    pub line_to: i32,
    /// Whom it fights, as [`crate::feed::feed_recorder::mob_ref`] names a mob, 0 for none.
    pub opponent: i32,
    /// The bytes its appearance takes in the custom client's player update
    /// ([`crate::protocol::custom::appearance_bytes`]).
    pub look_bytes: i32,
    /// Its username's hash, and its [`crate::model::Mob::last_move`].
    pub hash: i64,
    pub last_move: i64,
    pub name: Option<String>,
    /// Its line over its head, none for a muted one.
    pub overhead: Option<String>,
    /// Its chat line's text, muted or not.
    pub line_text: Option<String>,
}

/// An NPC as the sample copied it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NpcRow {
    pub index: i32,
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub sprite: i32,
    pub hits: i32,
    pub max_hits: i32,
    /// Its definition's combat level.
    pub combat: i32,
    pub bits: i32,
    pub damage: i32,
    /// Its chat line this tick ([`LINE`] and the rest, 0 for none), and whom it is said to, -1 for none.
    pub line: i32,
    pub line_to: i32,
    /// Whom it fights, as [`PlayerRow::opponent`].
    pub opponent: i32,
    pub last_move: i64,
    /// Its definition's name.
    pub name: Option<String>,
    /// Its line over its head, none for a muted one.
    pub overhead: Option<String>,
}

/// A ground item as the sample copied it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemRow {
    pub key: i32,
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub amount: i32,
    pub noted: bool,
    /// Every player sees it (`ViewUpdater.itemVisibleFrom` with no player).
    pub public: bool,
    /// Its id is only ever its owner's to see (`ViewUpdater.itemOwnerOnly`).
    pub owner_only: bool,
    /// Its owner's hash (0 for none), its killer's and the dead player's whose pile it is (-1 for none), its spawn
    /// game time, and the game time from which every player sees it (`i64::MIN` always, `i64::MAX` never).
    pub owner: i64,
    pub killer: i64,
    pub killed_by: i64,
    pub spawned: i64,
    pub public_from: i64,
}

/// A place whose object differs from the one the world booted with, or no longer does: its kind (0 scenery, keyed by
/// its tile, 1 a boundary, keyed by its tile and side), its tile, a boundary's side, the object there now and the one
/// booted there, each as its id times 8 plus its direction ([`SC_NONE`] none), and the name of the one there now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlaceRow {
    pub kind: i32,
    pub x: i32,
    pub y: i32,
    pub side: i32,
    pub now: i32,
    pub booted: i32,
    pub name: Option<String>,
}

/// A line of chat: its kind, who said it, the speaker's index (-1 where it is not in this world), to whom (a name, a
/// clan's, or none), the line, and the indices of the players whose game clients were sent it, ascending, each once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatRow {
    pub kind: ChatKind,
    pub from: String,
    pub from_index: i32,
    pub to: Option<String>,
    pub text: String,
    pub heard: Vec<i32>,
}

impl ChatKind {
    /// The kind as the feed names it.
    pub fn name(self) -> &'static str {
        match self {
            ChatKind::Public => "public",
            ChatKind::Private => "private",
            ChatKind::Clan => "clan",
            ChatKind::Global => "global",
        }
    }
}

/// The equipment tab's slots of [`PlayerRow::equip`].
pub const EQUIP_SLOTS: usize = 11;

/// A teleport or telegrab bubble: its tile, its kind (0 a teleport, 1 a telegrab), its flags, the tile of the player it
/// gives away.
pub const B_X: usize = 0;
pub const B_Y: usize = 1;
pub const B_KIND: usize = 2;
pub const B_FLAGS: usize = 3;
pub const B_ABOUT_X: usize = 4;
pub const B_ABOUT_Y: usize = 5;
pub const BUBBLE: usize = 6;

/// A projectile launched: bit 0 its caster an NPC, bit 1 its victim one, the caster's index, the victim's, its type
/// (the client's projectile sprite).
pub const R_KINDS: usize = 0;
pub const R_FROM: usize = 1;
pub const R_TO: usize = 2;
pub const R_TYPE: usize = 3;
pub const PROJECTILE: usize = 4;

/// A live tick timed: its tick, its time on the game thread and how late it started, in ns, the bytes the game thread
/// allocated in it (-1 unknown), the players online after it.
pub const T_TICK: usize = 0;
pub const T_NANOS: usize = 1;
pub const T_LATE: usize = 2;
pub const T_ALLOCATED: usize = 3;
pub const T_PLAYERS: usize = 4;
pub const TIMED: usize = 5;

/// The process's memory, read after a live tick: the tick, the memory used and committed in bytes, the collections and
/// their pauses' ms since the last read, the last pause's ms (-1 for none yet).
pub const M_TICK: usize = 0;
pub const M_USED: usize = 1;
pub const M_COMMITTED: usize = 2;
pub const M_COLLECTIONS: usize = 3;
pub const M_PAUSED_MS: usize = 4;
pub const M_LAST_PAUSE_MS: usize = 5;
pub const MEMORY: usize = 6;

/// A detail item's bits: a bank note, wielded.
pub const DETAIL_NOTED: i32 = 1;
pub const DETAIL_WIELDED: i32 = 2;

/// A cache value as a save keeps it: an int, a long, a boolean or a string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheCell {
    Int(i32),
    Long(i64),
    Bool(bool),
    Str(String),
}

/// A probed player's parts past its inventory and bank (`FeedTick.More`): the generation of the probe they were copied
/// under, the parts' bits (`FeedWire.DETAIL_SKILLS` to `DETAIL_EQUIPMENT`), the skills' levels, max levels and
/// experience, its quests' ids and stages in pairs, its cache's keys and values in pairs, its fatigue and its equipment
/// (slot, id, amount and [`DETAIL_NOTED`] bit, four ints an item); each part none that its bit leaves out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct More {
    pub generation: i32,
    pub parts: i32,
    pub level: Option<Vec<i32>>,
    pub max: Option<Vec<i32>>,
    pub xp: Option<Vec<i64>>,
    pub quests: Option<Vec<i32>>,
    pub cache: Option<Vec<(String, CacheCell)>>,
    pub fatigue: i32,
    pub equipment: Option<Vec<i32>>,
}

/// A watched player's details: its index, the watch's generation it was copied under, its name, its inventory and bank
/// (an item's id, amount and [`DETAIL_NOTED`] and [`DETAIL_WIELDED`] bits, three ints each; none for a list as the last
/// copy under that generation left it), and a probed player's other parts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detail {
    pub index: i32,
    pub generation: i32,
    pub name: String,
    pub inv: Option<Vec<i32>>,
    pub bank: Option<Vec<i32>>,
    pub more: Option<More>,
}

/// One sample.
#[derive(Clone, Debug, Default)]
pub struct FeedTick {
    pub tick: i64,
    /// The world's game time at the sample.
    pub game_time: i64,
    pub full: bool,
    pub players: Vec<PlayerRow>,
    pub players_gone: Vec<i32>,
    pub npcs: Vec<NpcRow>,
    pub npcs_gone: Vec<i32>,
    pub items: Vec<ItemRow>,
    /// The keys of the items gone.
    pub items_gone: Vec<i32>,
    pub sceneries: Vec<PlaceRow>,
    pub chats: Vec<ChatRow>,
    pub bubbles: Vec<[i32; BUBBLE]>,
    pub projectiles: Vec<[i32; PROJECTILE]>,
    pub timed: Vec<[i64; TIMED]>,
    pub memory: Vec<[i64; MEMORY]>,
    pub details: Vec<Detail>,
}

impl FeedTick {
    pub fn new() -> FeedTick {
        FeedTick::default()
    }

    /// Emptied for tick `tick`.
    pub fn reset(&mut self, tick: i64, full: bool) {
        self.tick = tick;
        self.full = full;
        self.players.clear();
        self.players_gone.clear();
        self.npcs.clear();
        self.npcs_gone.clear();
        self.items.clear();
        self.items_gone.clear();
        self.sceneries.clear();
        self.chats.clear();
        self.bubbles.clear();
        self.projectiles.clear();
        self.timed.clear();
        self.memory.clear();
        self.details.clear();
    }
}
