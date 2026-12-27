//! The hosted bot engine's core: each bot runs its script on the runtime (bot_lang) within what its CPU bucket holds
//! (`budget`), reads what its client holds and what it sees (`host`), walks with the walker's navigators, and sends its
//! commands (`runner`). It reads a world through `World` and its own character through `Seat`, and knows nothing of
//! where they come from: the script ruler's simulated world, a link to a game server, or a server it runs inside.
//!
//! A realm's data (`Realm`: the defs, the walker's world, what stands where) is loaded once and shared by every world
//! of the realm; a world's tables (`Tables`) are made once a tick and shared by its bots. Bots hold `Rc`s and are not
//! `Send`: a thread runs its own bots, with a `Shard` of what they share.

pub mod account;
pub mod budget;
pub mod channel;
pub mod clock;
pub mod crowd;
pub mod data;
pub mod fleet;
pub mod heard;
pub mod host;
pub mod hosted;
pub mod link;
#[cfg(feature = "measure")]
pub mod measure;
pub mod memory;
pub mod needs;
pub mod packet;
pub mod packets;
pub mod pvp;
pub mod realm;
pub mod runner;
pub mod seen;
#[cfg(feature = "selfhosted")]
pub mod selfhosted;
#[cfg(not(target_family = "wasm"))]
pub mod serve;
pub mod shared;
pub mod sleepword;
pub mod tables;
pub mod trading;
pub mod users;
pub mod walker;

pub use account::{Account, ProfileIds, Profiles};
pub use host::{
    Clock, Door, HELD_UP, K_NPC, K_SCENERY, K_WALL, Nearest, PlanTrip, RouteStep, SCENERY_EXTENT, SLOT, WORN, Walking,
    thread_cpu_ns,
};
pub use packet::{On, Open, Packet};
pub use realm::Realm;
pub use runner::{Client, Gate, Ran, Runner, Shard};
pub use tables::Tables;

/// Inventory slots.
pub const INV: usize = 30;
/// The fatigue scale: a character's fatigue at 100%.
pub const FATIGUE_MAX: u32 = 750;

/// One world as its bots read it in a tick: the same for every bot of the world, and changed by none while they run.
pub trait World {
    /// The tick under way.
    fn tick(&self) -> u32;
    /// The realm's data, every world of the realm's.
    fn realm(&self) -> &Realm<'_>;
    /// What its bots see this tick: its things by cell, made once at the tick's start (tables.rs).
    fn tables(&self) -> &Tables;
}

/// What a client's stats and quest tabs show beside the levels and the quests' stages.
#[derive(Clone, Copy)]
pub struct Sheet<'a> {
    /// Each skill's experience as the world sends it, in quarters; the client shows a whole one of four.
    pub xp: &'a [u32; 20],
    /// The equipment's armour, aim, power, magic and prayer bonuses.
    pub bonuses: [i32; 5],
    /// The NPCs it killed, all its life.
    pub kills: u32,
    /// Each quest's id and its name as the world sent it, sorted by name.
    pub quest_names: &'a [(u16, String)],
}

/// One bot's character, as its client holds it beside its view (`bot_view::View`, given with it), and where its
/// commands go. Read while the bot runs; told the commands after.
pub trait Seat {
    /// Its player's index among the world's players.
    fn index(&self) -> u16;
    /// Its tile as the world has it now: after the commands it sent this tick so far.
    fn at(&self) -> (u16, u16);
    /// The tick it last took a step of a walk, `u32::MAX` for never; and the tick it last moved, by a step or else.
    fn stepped_at(&self) -> u32;
    fn moved_at(&self) -> u32;
    /// Whether it walks: a walk it was sent has steps left.
    fn walking(&self) -> bool;
    /// Its fatigue, of `FATIGUE_MAX`.
    fn fatigue(&self) -> u32;
    fn sleeping(&self) -> bool;
    fn deaths(&self) -> u32;
    /// The rounds of the fight it is in; none out of one.
    fn combat_rounds(&self) -> Option<u32>;
    /// What it sees of the world's tables: the mobs its view holds and its ground items' looker.
    fn sight(&self) -> tables::Sight<'_>;
    /// Its combat level as its client was last shown it; none where it was not.
    fn combat_level(&self) -> Option<u8>;
    /// The player on its tile it fights, by server index.
    fn player_opponent(&self) -> Option<u16>;
    /// Whether prayer `i` (its def's number) is on; its combat style by number.
    fn prayer(&self, i: usize) -> bool;
    fn combat_style(&self) -> u8;
    /// An NPC its view holds that fights: its hits and max hits as its client last saw them hit; none for one it saw
    /// take no damage.
    fn npc_hits(&self, index: u16) -> Option<(u8, u8)>;
    /// A player its view holds: its name and combat level as its client knows them.
    fn player_look(&self, index: u16) -> Option<(&str, u8)>;
    /// A player its view holds: its name's hash and combat level as its client knows them.
    fn player_known(&self, index: u16) -> Option<(u64, u8)>;
    /// The players its view holds whose names hash to `hash` (`seen::name_hash`), each its index, to `out`.
    fn players_hashed(&self, hash: u64, out: &mut dyn FnMut(u16));
    /// A player its view holds: its hits and max hits as the last damage update its client was sent of it showed;
    /// none for one it was sent none of since its view took it in.
    fn player_hits(&self, index: u16) -> Option<(u8, u8)> {
        let _ = index;
        None
    }
    /// Whether a player its view holds is of its party.
    fn party_mate(&self, index: u16) -> bool {
        let _ = index;
        false
    }
    /// Whether a name, by its hash (`seen::name_hash`), is on its friends list as its client keeps it.
    fn friend(&self, hash: u64) -> bool {
        self.friends().binary_search(&hash).is_ok()
    }
    /// Its friends list as its client keeps it: the names' hashes, sorted.
    fn friends(&self) -> &[u64] {
        &[]
    }
    /// Whether a name, by its hash, is of one of its user's characters.
    fn mine(&self, hash: u64) -> bool {
        let _ = hash;
        false
    }
    /// The lines it heard last, with their ticks, the oldest first.
    fn heard(&self) -> impl DoubleEndedIterator<Item = (u32, &str)>;
    /// The tick of the latest of them holding `text`, whatever the case, and what it looked through
    /// (`heard::Heard::at`).
    fn heard_at(&mut self, text: &str) -> (Option<u32>, heard::Scan);
    /// The tick the game's idle warning was last heard.
    fn idle_warned(&self) -> Option<u32>;
    /// What its client has open.
    fn open(&self) -> Open;
    /// The prices it has seen in shops: NPC id, item, price.
    fn shops_seen(&self) -> &[(u16, u16, u32)];
    /// The stock and the price of the item in the shop it has open; none for none open, or an item it does not sell.
    fn shop_offer(&self, item: u16) -> Option<(u32, u32)>;
    /// The shop it has open, each item it sells: item, stock, price. None where its shops never change.
    fn shop_offers(&self) -> &[(u16, u32, u32)] {
        &[]
    }
    /// What decides its routes (account.rs), as its character is now.
    fn account(&self) -> Account<'_>;
    /// What its client's stats and quest tabs show beside its levels, quest stages and quest points (`account`).
    fn sheet(&self) -> Sheet<'_>;
    /// A quest's name as its client was sent it; none where it was not.
    fn quest_name(&self, id: u16) -> Option<&str> {
        let _ = id;
        None
    }
    /// Its client hands out a crossing's act on `on` (`walker::cross::Act`), for the ride of `transport` to `landing`:
    /// what a world that does not run the crossing's own script needs to ride it. False where the world holds no such
    /// thing to act on.
    fn ride(&mut self, on: Door, transport: u32, landing: u32) -> bool;
    /// Its trade requests, its open trade window and this tick's private messages, as its client keeps them; none
    /// where its world has no trades or private messages.
    fn trading(&self) -> &trading::Trading {
        &trading::NONE
    }
    /// A command it sends, the world taking it in the bot's turn; with a walk, the tiles of the walk its walker sent,
    /// which a walk to their end follows.
    fn send(&mut self, packet: &Packet, route: &[u32]);
    /// Why it refused a command `send` was handed this tick, past its rates (`bot_lang::api::MAX_COMMANDS`,
    /// `SENT_WINDOW`): the script's fault. None for none.
    fn refused(&mut self) -> Option<String> {
        None
    }
}
