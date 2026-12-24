//! `openrsc.livemap.live.WorldWire`: the world's binary frames, of one format, [`FORMAT`]: a world's players, NPCs and
//! ground items, and the scenery that differs from the map, as rows of [`COLUMNS`], a tick's changes to them in a few
//! bits each (a step is three bits and a bit of a bitmap), and a world feed's hello, chat, teleport bubbles,
//! projectiles, ticks timed and memory read. One frame is one WebSocket binary message; on a feed's byte stream each is
//! preceded by its length as a varint.
//!
//! A frame starts with its kind, [`HELLO`], [`TICK`], [`DETAILS`] (a world feed's, to a reader that asks), or
//! [`DEFLATED`] and another frame raw-deflated. A hello: its format, the world, its realm and name, the interval and
//! the game tick's ms. A tick: its flags (`1` full), the tick, a section of each of the [`MOBS`] in that order, the chat
//! lines, the teleport bubbles, the projectiles, the live ticks timed and the memory read, then a section of each of
//! the [`SCENERY`]. A section is the rows gone, the rows new or replacing another mob's at their key (full records), the
//! rows that took one step and changed nothing else their record would carry (the steps: a line over the head the chat
//! carries is not in the record), and the rows changed (patch records). A row the reader already holds is named by its
//! rank: its place, from 0, among the keys of the class it held before the frame, in ascending order ([`Keys`]); a full
//! record's row by its key. Each list is in ascending order with each rank or key written as its gap from the last, and
//! a row appears in a section once. The steps are `2n` and `n` ranks as gaps, or `2n + 1` and a bitmap over the rows
//! held (rank `r` is bit `r % 8` of byte `r / 8`); then each step's direction, three bits each from the low bits up. A
//! full frame holds every row as a full record and replaces whatever the reader held. A reader applies the gone rows,
//! then the full records, then the steps and patches, then the chat.
//!
//! A patch record is a head byte, then what it names: its low four bits the motion (0 none, 1 to 8 one step in
//! [`DX`]/[`DZ`]'s direction `m - 1`, which also turns the row's `dir` to it, 9 the place as two varints), then bit 4
//! `dir`, bit 5 `hp`, bit 6 a hit this tick (`dmg`, its tick the frame's), bit 7 a varint mask of the other columns,
//! which follow in its order: the id, the name, in combat, skulled and noted as one byte, max hp, combat level, the
//! appearance, an older hit and its tick, the line over the head and its tick, the bubble and its tick, the flags, a
//! player's group or an item's amount, and a player's worn items. A full record is the row's id, then a patch record
//! against an empty row. The [`SCENERY`]'s ids are nullable numbers, every other class's varints.
//!
//! The chat: the count of lines; then, when there are any, the first line's number (`0` for lines not numbered) and,
//! numbered, the time they were read in epoch ms; then each line: a head byte of its kind ([`CHAT_KINDS`]) in bits 0
//! and 1, bit 2 when it is from the name its speaker's row bears, bit 3 when it is the line over the speaker's head this
//! tick, bit 4 when it reaches none of the reader's own characters ([`Chat::distant`]) and bit 5 when the players it was
//! sent to follow ([`Chat::heard`]); numbered and after the first, its number's gap from the last; the speaker's name
//! unless bit 2; the speaker's player key; to whom; the line; with bit 5, the count of the players it was sent to and
//! their keys, ascending, each as its gap from the last (the first from 0). A line without bit 5 was sent to no player.
//! A record leaves out a line over the head that a chat line of bit 3 carries.
//!
//! The teleport bubbles: their count, then each one's six varints ([`Bubble`]). The projectiles ([`Projectile`]):
//! their count, then each one's four varints: bit 0 when its caster is an NPC and bit 1 when its victim is, the caster's
//! key, the victim's key and the projectile's type. The ticks timed ([`TickTime`]): their count, then each one's five
//! varints: its tick as the frame's less it, its time on the game thread and how late it started in µs, the KiB the
//! game thread allocated in it plus one (0 unknown) and the players online plus one (0 unknown). Then the memory records
//! ([`Memory`]): their count, then each one's six varints: its tick as the frame's less it, the heap used and committed
//! in KiB, the collections and their pauses' ms since the record before, and the last pause's ms plus one (0 for none
//! yet).
//!
//! Values: varints are unsigned LEB128; a nullable number is 0 for null, else its zigzag plus one; a tick column is
//! nullable and written as the frame's tick less it; a string is 0 for null, an odd `2i + 1` for the section's `i`th
//! string again, else `2(n + 1)` and `n` bytes of UTF-8.
//!
//! The encoder's rows are [`Row`]s; the decoder's are Java's lists, `Vec<Cell>`. What Java's encoder throws (a negative
//! varint, a key the reader does not hold, a row without a place, a worn token that does not read) the [`Buf`] keeps,
//! the first of them alone, as Java's first throw ends the frame: [`try_tick`] and [`try_hello`] answer it, the hub's to
//! refuse, and no value of a frame panics them. The other writers panic with it, for a caller's bug. A frame that does
//! not read is a [`Malformed`].

mod decoder;
mod deflate;
mod inflate;

pub use crate::row::{
    AMOUNT, BUBBLE, BUBBLE_TICK, COLUMNS, COMBAT, Cell, DIR, DMG, DMG_TICK, FLAGS, HP, ID, IN_COMBAT, KEY, LOOK,
    MAX_HP, MSG, MSG_TICK, NAME, NOTED, Row, SKULLED, WIDTH, WORN, X, Z,
};
pub use decoder::Decoder;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

/// The format of the frames, which a hello names: the one this module writes and reads. A reader refuses a hello of
/// any other ([`Malformed::UnknownFormat`]).
pub const FORMAT: i32 = 10;

/// A [`Details`] record's bit: its inventory follows.
pub const DETAILS_INVENTORY: i32 = 1;

/// A [`Details`] record's bit: its bank follows.
pub const DETAILS_BANK: i32 = 2;

/// A [`Details`] record's bit: its skills follow.
pub const DETAILS_SKILLS: i32 = 4;

/// A [`Details`] record's bit: its quests' stages follow.
pub const DETAILS_QUESTS: i32 = 8;

/// A [`Details`] record's bit: its cache follows.
pub const DETAILS_CACHE: i32 = 16;

/// A [`Details`] record's bit: its fatigue follows.
pub const DETAILS_FATIGUE: i32 = 32;

/// A [`Details`] record's bit: its equipment follows.
pub const DETAILS_EQUIPMENT: i32 = 64;

/// Every [`Details`] record's bit; a reader takes any other as malformed.
pub const DETAILS_ALL: i32 = 127;

/// A [`Details`] record's cache value's kinds, by their number.
pub const CACHE_KINDS: [&str; 4] = ["int", "string", "boolean", "long"];

pub const HELLO: u8 = 1;
pub const TICK: u8 = 2;
/// A frame of another kind, raw-deflated ([`deflated`]).
pub const DEFLATED: u8 = 3;
/// What some players hold ([`Details`]): a world feed sends it only to a reader that asked for those players, so a
/// reader that never asks never meets one.
pub const DETAILS: u8 = 4;
/// The most entries any list of a [`Details`] record holds, past which a reader takes it as malformed.
pub const MAX_HELD: usize = 10_000;
/// The most bytes a deflated frame may inflate to.
pub(crate) const MAX_INFLATED: usize = 64 << 20;

/// The classes of a tick frame, in its order: the [`MOBS`], then the [`SCENERY`].
pub const CLASSES: [&str; 5] = ["players", "npcs", "ground", "objects", "walls"];

/// The classes whose sections lead a tick frame, before its chat, in their order.
pub const MOBS: [&str; 3] = ["players", "npcs", "ground"];

/// The scenery and boundaries that differ from what the map shows of the world, whose sections follow a tick frame's
/// ticks and memory: rows of [`COLUMNS`] keyed by tile and direction, an `id` of -1 for the map's own object gone.
/// Their ids are written as nullable numbers, so -1 can be.
pub const SCENERY: [&str; 2] = ["objects", "walls"];

/// The most worn items a row carries, which a reader takes as malformed beyond.
pub const MAX_WORN: i64 = 64;

/// A step's tile offsets by direction, the game's sprite directions 0 to 7 (`Formulae.getDirection`).
pub(crate) const DX: [i64; 8] = [0, 1, 1, 1, 0, -1, -1, -1];

pub(crate) const DZ: [i64; 8] = [-1, -1, 0, 1, 1, 1, 0, -1];

pub(crate) const MOVE_ABSOLUTE: i32 = 9;
pub(crate) const H_DIR: i32 = 1 << 4;
pub(crate) const H_HP: i32 = 1 << 5;
pub(crate) const H_HIT: i32 = 1 << 6;
pub(crate) const H_EXT: i32 = 1 << 7;

pub(crate) const EXT_ID: u32 = 0;
pub(crate) const EXT_NAME: u32 = 1;
pub(crate) const EXT_BOOLS: u32 = 2;
pub(crate) const EXT_MAX_HP: u32 = 3;
pub(crate) const EXT_COMBAT: u32 = 4;
pub(crate) const EXT_LOOK: u32 = 5;
pub(crate) const EXT_DMG: u32 = 6;
pub(crate) const EXT_MSG: u32 = 7;
pub(crate) const EXT_BUBBLE: u32 = 8;
pub(crate) const EXT_FLAGS: u32 = 9;
pub(crate) const EXT_AMOUNT: u32 = 10;
pub(crate) const EXT_WORN: u32 = 11;

/// A chat line's kinds, by their bits in its head.
pub const CHAT_KINDS: [&str; 4] = ["public", "private", "clan", "global"];

pub(crate) const CHAT_KIND: i32 = 3;
pub(crate) const CHAT_FROM_SPEAKER: i32 = 1 << 2;
pub(crate) const CHAT_OVERHEAD: i32 = 1 << 3;
pub(crate) const CHAT_DISTANT: i32 = 1 << 4;
pub(crate) const CHAT_HEARD: i32 = 1 << 5;

/// A frame that does not read as this format: Java's `Malformed`, and its `UnknownFormat`, a hello of a format this
/// reader does not read, after which every frame would be misread, so the reader stops. A hello's kind and format come
/// first in every format, so any reader can tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Malformed {
    Frame(String),
    UnknownFormat(i64),
}

impl Malformed {
    pub(crate) fn new(why: impl Into<String>) -> Malformed {
        Malformed::Frame(why.into())
    }

    /// The format an [`Malformed::UnknownFormat`] hello names.
    pub fn format(&self) -> Option<i64> {
        match self {
            Malformed::UnknownFormat(f) => Some(*f),
            Malformed::Frame(_) => None,
        }
    }
}

/// Java's message.
impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Malformed::Frame(why) => f.write_str(why),
            Malformed::UnknownFormat(format) => {
                write!(f, "the frames are of format {format}; this reader reads format {FORMAT} only")
            }
        }
    }
}

impl std::error::Error for Malformed {}

// ---- frames as read ----

/// A frame read.
#[derive(Clone, Debug, PartialEq)]
pub enum Frame {
    Hello(Hello),
    Tick(Tick),
    Details(Details),
}

/// A stack a player holds: its item's id, its amount and its [`HELD_NOTED`] and [`HELD_WIELDED`] bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Held {
    pub id: i64,
    pub amount: i64,
    pub bits: i64,
}

/// A held stack's bit: a bank note of the item.
pub const HELD_NOTED: i64 = 1;
/// A held stack's bit: an inventory item wielded, on a world that wields from the inventory.
pub const HELD_WIELDED: i64 = 2;

/// A skill: its current level, its level as trained (`max`) and its experience in quarter points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Skill {
    pub current: i64,
    pub max: i64,
    pub xp: i64,
}

/// A quest's stage, by the quest's id: 0 not started, -1 complete.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct QuestStage {
    pub id: i64,
    pub stage: i64,
}

/// An item in an equipment slot, the slot its definition's wield position; its bits a [`Held`]'s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Worn {
    pub slot: i64,
    pub id: i64,
    pub amount: i64,
    pub bits: i64,
}

/// A cache value of a [`PlayerDetails`]: Java's `Integer`, `String`, `Boolean` or `Long` ([`CACHE_KINDS`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum CacheValue {
    Int(i32),
    Str(String),
    Bool(bool),
    Long(i64),
}

/// One player's details under the key its row goes by: its inventory, in its order; its bank, in its order; its
/// skills, in the game's order; its quests' stages; its cache, by key in its order, each value of a kind of
/// [`CACHE_KINDS`]; its fatigue; and its equipment, by slot. `name` is the player's, or none for a key whose player has
/// left the world, when the inventory and bank are empty and the rest none. A part none is one the record leaves out:
/// as the last record of the key left it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PlayerDetails {
    pub key: i64,
    pub name: Option<String>,
    pub inventory: Option<Vec<Held>>,
    pub bank: Option<Vec<Held>>,
    pub skills: Option<Vec<Skill>>,
    pub quests: Option<Vec<QuestStage>>,
    pub cache: Option<Vec<(String, CacheValue)>>,
    pub fatigue: Option<i64>,
    pub equipment: Option<Vec<Worn>>,
}

impl PlayerDetails {
    /// A record of an inventory and a bank, every other part left out.
    pub fn of_held(key: i64, name: Option<String>, inventory: Option<Vec<Held>>, bank: Option<Vec<Held>>) -> Self {
        PlayerDetails { key, name, inventory, bank, ..PlayerDetails::default() }
    }

    pub fn gone(&self) -> bool {
        self.name.is_none()
    }

    /// The `DETAILS_` bits of the parts this record holds.
    pub fn parts(&self) -> i32 {
        (if self.inventory.is_some() { DETAILS_INVENTORY } else { 0 })
            | (if self.bank.is_some() { DETAILS_BANK } else { 0 })
            | (if self.skills.is_some() { DETAILS_SKILLS } else { 0 })
            | (if self.quests.is_some() { DETAILS_QUESTS } else { 0 })
            | (if self.cache.is_some() { DETAILS_CACHE } else { 0 })
            | (if self.fatigue.is_some() { DETAILS_FATIGUE } else { 0 })
            | (if self.equipment.is_some() { DETAILS_EQUIPMENT } else { 0 })
    }
}

/// What the players a reader asked a world feed for hold, as of the sample of tick `tick`: each one new to the
/// reader's asking, or changed, or gone. Its bytes: [`DETAILS`], the tick, the count, then each player's key, its name
/// as a string without back references (0 for gone), and unless gone the `DETAILS_` bits of the parts that follow, in
/// the bits' order: the inventory's count and each stack's id, amount and bits; the bank's likewise; the skills' count
/// and each one's current level, max level and experience; the quests' count and each one's id and stage (a nullable
/// number); the cache's count and each entry's key (a string without back references), its kind ([`CACHE_KINDS`]) and
/// its value: an int's a nullable number, a long's eight bytes from the highest, a boolean's 0 or 1, a string's a
/// string without back references; the fatigue; the equipment's count and each item's slot, id, amount and bits. Every
/// number not said otherwise is a varint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    pub tick: i64,
    pub players: Vec<PlayerDetails>,
}

/// A [`Details`] frame of `players`, as a world feed writes it: a part none left out.
pub fn details(tick: i64, players: &[PlayerDetails]) -> Vec<u8> {
    let mut out = Buf::new(64);
    out.u8(DETAILS as i32);
    out.uvarint(tick);
    out.uvarint(players.len() as i64);
    let mut seen = Strings::default();
    for p in players {
        out.uvarint(p.key);
        out.nstring(p.name.as_deref(), None, &mut seen);
        if p.gone() {
            continue;
        }
        out.uvarint(i64::from(p.parts()));
        for held in [&p.inventory, &p.bank].into_iter().flatten() {
            out.uvarint(held.len() as i64);
            for h in held {
                out.uvarint(h.id);
                out.uvarint(h.amount);
                out.uvarint(h.bits);
            }
        }
        if let Some(skills) = &p.skills {
            out.uvarint(skills.len() as i64);
            for k in skills {
                out.uvarint(k.current);
                out.uvarint(k.max);
                out.uvarint(k.xp);
            }
        }
        if let Some(quests) = &p.quests {
            out.uvarint(quests.len() as i64);
            for q in quests {
                out.uvarint(q.id);
                out.nint(Some(q.stage));
            }
        }
        if let Some(cache) = &p.cache {
            out.uvarint(cache.len() as i64);
            for (key, value) in cache {
                out.nstring(Some(key), None, &mut seen);
                match value {
                    CacheValue::Int(v) => {
                        out.uvarint(0);
                        out.nint(Some(i64::from(*v)));
                    }
                    CacheValue::Str(v) => {
                        out.uvarint(1);
                        out.nstring(Some(v), None, &mut seen);
                    }
                    CacheValue::Bool(v) => {
                        out.uvarint(2);
                        out.uvarint(i64::from(*v));
                    }
                    CacheValue::Long(v) => {
                        out.uvarint(3);
                        out.bytes(&v.to_be_bytes());
                    }
                }
            }
        }
        if let Some(fatigue) = p.fatigue {
            out.uvarint(fatigue);
        }
        if let Some(equipment) = &p.equipment {
            out.uvarint(equipment.len() as i64);
            for w in equipment {
                out.uvarint(w.slot);
                out.uvarint(w.id);
                out.uvarint(w.amount);
                out.uvarint(w.bits);
            }
        }
    }
    out.into_bytes()
}

/// A world feed's first frame, of [`FORMAT`]; `tick_ms` the game tick's length, 0 for unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hello {
    pub world: i32,
    pub realm: Option<String>,
    pub name: Option<String>,
    pub interval: i32,
    pub tick_ms: i32,
}

/// A tick frame in live-map's JSON world-delta layout: per class `u` rows new or replacing another's, `p`
/// `[key, column, value, ...]` for the columns that changed, `r` keys gone. Rows hold numbers, strings or nulls, their
/// trailing nulls cut. `classes` is in [`CLASSES`]' order, each class once.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub tick: i64,
    pub full: bool,
    pub classes: Vec<(&'static str, ClassDelta)>,
    pub chat: Vec<Chat>,
    pub bubbles: Vec<Bubble>,
    pub ticks: Vec<TickTime>,
    pub memory: Vec<Memory>,
    pub projectiles: Vec<Projectile>,
}

impl Tick {
    /// Class `cls`'s part, as Java's `classes().get(cls)`.
    pub fn class(&self, cls: &str) -> Option<&ClassDelta> {
        self.classes.iter().find(|(c, _)| *c == cls).map(|(_, d)| d)
    }
}

/// A live tick of the world timed on its game thread: its tick; its time there and how late it started against its
/// schedule, in µs; the KiB the game thread allocated in it, -1 unknown; the players online after it, -1 unknown (the
/// public is not sent the count, which holds invisible staff).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TickTime {
    pub tick: i64,
    pub micros: i64,
    pub late_micros: i64,
    pub allocated_kib: i64,
    pub players: i64,
}

/// The world's JVM after a live tick, read about once a second: the heap used and committed in KiB, the collections
/// and their pauses' ms since the record before, and the last pause's ms, -1 for none yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Memory {
    pub tick: i64,
    pub used_kib: i64,
    pub committed_kib: i64,
    pub collections: i64,
    pub paused_ms: i64,
    pub last_pause_ms: i64,
}

/// A teleport or telegrab bubble shown at a tile on the frame's tick: `kind` the game's own, 0 a teleport and 1 a
/// telegrab or Iban's magic; `flags` the flags column's bits of the player it gives away (1 in the wilderness, where the
/// bubble is or the player stands; 2 opted out; 4 invisible staff), 0 for none; `about_x` and `about_z` that player's
/// tile. A bubble the server sends a player at a time is one for each (`ActionSender.java:1659`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Bubble {
    pub x: i64,
    pub z: i64,
    pub kind: i64,
    pub flags: i64,
    pub about_x: i64,
    pub about_z: i64,
}

/// A projectile a player or NPC launched at another on the frame's tick, as the game's client is sent it: the caster's
/// key (`from_npc` an NPC's, else a player's), the victim's (`to_npc` likewise) and its `type_`, the client's sprite of
/// it (1 magic, 2 ranged, and the custom ones past them). The client flies it from the caster to the victim over 40 of
/// its frames (`PacketHandler.java:2688`, `PacketHandler.java:1919`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Projectile {
    pub from_npc: bool,
    pub from: i64,
    pub to_npc: bool,
    pub to: i64,
    pub type_: i64,
}

/// One class's part of a [`Tick`].
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ClassDelta {
    pub u: Vec<Vec<Cell>>,
    pub p: Vec<Vec<Cell>>,
    pub r: Vec<i64>,
}

impl ClassDelta {
    pub fn empty(&self) -> bool {
        self.u.is_empty() && self.p.is_empty() && self.r.is_empty()
    }
}

/// A chat line: its kind ([`CHAT_KINDS`]), its speaker and the speaker's player key, -1 for none; its number, 0 for a
/// line not numbered, and when it was read, epoch ms, 0 for a line not numbered; whether it reaches none of the
/// reader's own characters; and the keys of the players whose game clients were sent it, ascending, empty for none.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Chat {
    pub kind: String,
    pub from: String,
    pub index: i64,
    pub to: Option<String>,
    pub text: String,
    pub seq: i64,
    pub at: i64,
    pub distant: bool,
    pub heard: Vec<i64>,
}

impl Chat {
    /// A line not numbered, as a world feed sends it, sent to no player.
    pub fn line(kind: &str, from: &str, index: i64, to: Option<&str>, text: &str) -> Chat {
        Chat {
            kind: kind.to_string(),
            from: from.to_string(),
            index,
            to: to.map(str::to_string),
            text: text.to_string(),
            ..Chat::default()
        }
    }
}

/// The record's `toString`, as Java's messages carry it.
impl fmt::Display for Chat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Chat[kind={}, from={}, index={}, to={}, text={}, seq={}, at={}, distant={}, heard={}]",
            self.kind,
            self.from,
            self.index,
            self.to.as_deref().unwrap_or("null"),
            self.text,
            self.seq,
            self.at,
            self.distant,
            longs(&self.heard)
        )
    }
}

/// `AbstractCollection.toString` of numbers.
fn longs(v: &[i64]) -> String {
    let items: Vec<String> = v.iter().map(i64::to_string).collect();
    format!("[{}]", items.join(", "))
}

/// One class's keys as a reader holds them, in ascending order: what a frame's ranks count among. Immutable; a clone
/// shares them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Keys {
    k: Arc<[i64]>,
}

impl Default for Keys {
    fn default() -> Keys {
        Keys::empty()
    }
}

impl Keys {
    /// `Keys.EMPTY`.
    pub fn empty() -> Keys {
        Keys { k: Arc::from([]) }
    }

    /// `keys`, which must be distinct, in any order.
    pub fn of(keys: impl IntoIterator<Item = i64>) -> Keys {
        let mut a: Vec<i64> = keys.into_iter().collect();
        a.sort_unstable();
        for i in 1..a.len() {
            if a[i] == a[i - 1] {
                panic!("a key twice: {}", a[i]);
            }
        }
        Keys { k: a.into() }
    }

    pub fn size(&self) -> usize {
        self.k.len()
    }

    /// The key of rank `r`, from 0 below [`Keys::size`].
    pub fn key(&self, r: usize) -> i64 {
        match self.k.get(r) {
            Some(&key) => key,
            None => panic!("rank {r} of {}", self.k.len()),
        }
    }

    /// The rank of `key`; none when it is not held.
    pub fn rank(&self, key: i64) -> Option<usize> {
        usize::try_from(binary_search(&self.k, key)).ok()
    }

    /// These keys without `gone` and with `added`, both ascending; an added key already held stays once.
    pub fn with(&self, gone: &[i64], added: &[i64]) -> Keys {
        if gone.is_empty() && added.is_empty() {
            return self.clone();
        }
        let mut out = Vec::with_capacity(self.k.len() + added.len());
        let mut g = 0;
        let mut a = 0;
        for &key in self.k.iter() {
            while a < added.len() && added[a] < key {
                out.push(added[a]);
                a += 1;
            }
            if a < added.len() && added[a] == key {
                a += 1;
            }
            while g < gone.len() && gone[g] < key {
                g += 1;
            }
            if g < gone.len() && gone[g] == key {
                g += 1;
                continue;
            }
            out.push(key);
        }
        out.extend_from_slice(&added[a..]);
        Keys { k: out.into() }
    }

    pub fn to_array(&self) -> Vec<i64> {
        self.k.to_vec()
    }

    pub fn as_slice(&self) -> &[i64] {
        &self.k
    }
}

/// `Arrays.binarySearch`: the index of a `key` in ascending `a`, the one Java's search meets first among equal keys,
/// or `-(insertion point) - 1`.
fn binary_search(a: &[i64], key: i64) -> isize {
    let mut low: isize = 0;
    let mut high = a.len() as isize - 1;
    while low <= high {
        let mid = ((low + high) as usize >> 1) as isize;
        let v = a[mid as usize];
        if v < key {
            low = mid + 1;
        } else if v > key {
            high = mid - 1;
        } else {
            return mid;
        }
    }
    -(low + 1)
}

// ---- writing ----

/// A growable byte buffer with the format's primitives.
#[derive(Clone, Debug, Default)]
pub struct Buf {
    b: Vec<u8>,
    /// What Java's encoder would have thrown first, as the exception's `toString`: the frame fails on it
    /// ([`try_tick`]). What is written after it is never sent.
    failed: Option<String>,
}

impl Buf {
    pub fn new(capacity: usize) -> Buf {
        Buf { b: Vec::with_capacity(capacity.max(16)), failed: None }
    }

    pub fn size(&self) -> usize {
        self.b.len()
    }

    pub fn to_byte_array(&self) -> Vec<u8> {
        if let Some(f) = self.failure() {
            panic!("{f}");
        }
        self.b.clone()
    }

    /// The bytes written, without a copy.
    pub fn into_bytes(self) -> Vec<u8> {
        if let Some(f) = self.failure() {
            panic!("{f}");
        }
        self.b
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.b
    }

    pub fn clear(&mut self) {
        self.b.clear();
    }

    /// The low byte of `v`.
    pub fn u8(&mut self, v: i32) {
        self.b.push(v as u8);
    }

    pub fn bytes(&mut self, src: &[u8]) {
        self.b.extend_from_slice(src);
    }

    /// `bytes(Buf)`: what `src` holds.
    pub fn buf(&mut self, src: &Buf) {
        self.b.extend_from_slice(&src.b);
    }

    /// What failed the bytes written: the `toString` of the exception Java's encoder threw first.
    pub fn failure(&self) -> Option<String> {
        self.failed.clone()
    }

    /// The frame failed with `exception`, Java's `toString` of what it threw, unless it failed before.
    pub(crate) fn fail(&mut self, exception: String) {
        self.failed.get_or_insert(exception);
    }

    /// The frame failed with an `IllegalArgumentException` saying `message`, unless it failed before.
    pub(crate) fn illegal(&mut self, message: String) {
        self.fail(format!("java.lang.IllegalArgumentException: {message}"));
    }

    pub fn uvarint(&mut self, v: i64) {
        if v < 0 {
            self.illegal(format!("a negative varint: {v}"));
            return;
        }
        let mut v = v as u64;
        while v & !0x7F != 0 {
            self.b.push((v & 0x7F) as u8 | 0x80);
            v >>= 7;
        }
        self.b.push(v as u8);
    }

    /// A nullable number; `i64::MIN`'s zigzag plus one wraps to 0, null's, as Java's `long` arithmetic does.
    pub(crate) fn nint(&mut self, v: Option<i64>) {
        self.uvarint(match v {
            None => 0,
            Some(v) => ((v << 1) ^ (v >> 63)).wrapping_add(1),
        });
    }

    pub(crate) fn ntick(&mut self, t: Option<i64>, frame_tick: i64) {
        self.nint(t.map(|t| frame_tick.wrapping_sub(t)));
    }

    /// A nullable string; with a `table`, one of the section's strings again as its back reference.
    pub(crate) fn nstring<'a>(
        &mut self,
        s: Option<&'a str>,
        table: Option<&mut HashMap<&'a str, i64>>,
        seen: &mut Strings,
    ) {
        let Some(s) = s else {
            self.uvarint(0);
            return;
        };
        let mut table = table;
        if let Some(at) = table.as_ref().and_then(|t| t.get(s)) {
            self.uvarint(2 * at + 1);
            return;
        }
        self.uvarint(2 * (s.len() as i64 + 1));
        self.bytes(s.as_bytes());
        if let Some(table) = table.as_mut() {
            table.insert(s, seen.count);
        }
        seen.count += 1;
    }
}

/// How many strings a section has written so far, which its back references count.
#[derive(Debug, Default)]
pub(crate) struct Strings {
    count: i64,
}

/// One class's changes for a frame: the keys gone, the rows new or replacing another's, and the rows changed with
/// what they were, against `held`, the keys the reader holds before the frame, which every key gone or changed must
/// be among. A shorter row's missing columns are null.
#[derive(Clone, Debug, Default)]
pub struct Changes {
    held: Keys,
    gone: Vec<i64>,
    full_keys: Vec<i64>,
    full: Vec<Arc<Row>>,
    patch_keys: Vec<i64>,
    was: Vec<Arc<Row>>,
    now: Vec<Arc<Row>>,
}

impl Changes {
    /// Changes to a reader that holds `held`; [`Changes::default`] to one that holds no row of the class, only full
    /// records.
    pub fn new(held: Keys) -> Changes {
        Changes { held, ..Changes::default() }
    }

    pub fn held(&self) -> &Keys {
        &self.held
    }

    /// The keys the reader holds after the frame: `held` without the gone and with the full records'.
    pub fn after(&self) -> Keys {
        self.held.with(&sorted(&self.gone), &sorted(&self.full_keys))
    }

    pub fn gone(&mut self, key: i64) {
        self.gone.push(key);
    }

    pub fn full(&mut self, key: i64, row: Arc<Row>) {
        self.full_keys.push(key);
        self.full.push(row);
    }

    pub fn patch(&mut self, key: i64, was: Arc<Row>, now: Arc<Row>) {
        self.patch_keys.push(key);
        self.was.push(was);
        self.now.push(now);
    }

    pub fn empty(&self) -> bool {
        self.gone.is_empty() && self.full_keys.is_empty() && self.patch_keys.is_empty()
    }

    pub fn gone_keys(&self) -> &[i64] {
        &self.gone
    }

    pub fn full_keys(&self) -> &[i64] {
        &self.full_keys
    }

    pub fn patch_keys(&self) -> &[i64] {
        &self.patch_keys
    }

    pub fn full_rows(&self) -> &[Arc<Row>] {
        &self.full
    }

    pub fn was_rows(&self) -> &[Arc<Row>] {
        &self.was
    }

    pub fn now_rows(&self) -> &[Arc<Row>] {
        &self.now
    }
}

/// A player's row by its key as the reader holds it after the frame (`LongFunction<List<Object>>`).
pub type Speakers<'s> = dyn Fn(i64) -> Option<Arc<Row>> + 's;

/// The head of a tick frame: its kind, flags and tick.
pub fn tick_head(out: &mut Buf, tick: i64, full: bool) {
    out.u8(TICK as i32);
    out.u8(i32::from(full));
    out.uvarint(tick);
}

/// A frame's chat lines, none for an empty `lines`, each line's head from [`chat_heads`] or, without `heads`, its
/// kind. Numbered lines must be in ascending order of their numbers and read at one time.
pub fn chat(out: &mut Buf, lines: &[Chat], heads: Option<&[i32]>) {
    let Some(first) = lines.first() else {
        out.uvarint(0);
        return;
    };
    out.uvarint(lines.len() as i64);
    let numbered = first.seq > 0;
    out.uvarint(if numbered { first.seq } else { 0 });
    if numbered {
        out.uvarint(first.at);
    }
    let mut table: HashMap<&str, i64> = HashMap::new();
    let mut seen = Strings::default();
    let mut last = 0i64;
    for (i, c) in lines.iter().enumerate() {
        let Some(kind) = CHAT_KINDS.iter().position(|k| *k == c.kind) else {
            out.illegal(format!("no such chat kind: {}", c.kind));
            return;
        };
        if numbered != (c.seq > 0) || (numbered && (c.at != first.at || (i > 0 && c.seq <= last))) {
            let all: Vec<String> = lines.iter().map(Chat::to_string).collect();
            out.illegal(format!("chat lines numbered out of order or read apart: [{}]", all.join(", ")));
            return;
        }
        let heard = &c.heard;
        if heard.windows(2).any(|w| w[1] <= w[0]) {
            out.illegal(format!("the players a line was sent to out of order: {}", longs(heard)));
            return;
        }
        let head = heads.map_or(kind as i32, |h| h[i])
            | if c.distant { CHAT_DISTANT } else { 0 }
            | if heard.is_empty() { 0 } else { CHAT_HEARD };
        out.u8(head);
        if numbered && i > 0 {
            out.uvarint(c.seq.wrapping_sub(last).wrapping_sub(1));
        }
        last = c.seq;
        if head & CHAT_FROM_SPEAKER == 0 {
            out.nstring(Some(&c.from), Some(&mut table), &mut seen);
        }
        out.nint(if c.index < 0 { None } else { Some(c.index) });
        out.nstring(c.to.as_deref(), Some(&mut table), &mut seen);
        out.nstring(Some(&c.text), Some(&mut table), &mut seen);
        if head & CHAT_HEARD != 0 {
            out.uvarint(heard.len() as i64);
            let mut last_key = 0i64;
            for &key in heard {
                out.uvarint(key.wrapping_sub(last_key));
                last_key = key;
            }
        }
    }
}

/// Each line's head: its kind, [`CHAT_FROM_SPEAKER`] when its speaker's row (`players`, the player of a key as the
/// reader holds it after the frame) bears the name it is from, and [`CHAT_OVERHEAD`] when that row's line over the head
/// is it, said at `frame_tick`. Each such speaker's key goes in `overhead`.
pub(crate) fn chat_heads(
    lines: &[Chat],
    players: &Speakers<'_>,
    frame_tick: i64,
    overhead: &mut HashSet<i64>,
) -> Vec<i32> {
    let mut heads = Vec::with_capacity(lines.len());
    for c in lines {
        let mut head = CHAT_KINDS.iter().position(|k| *k == c.kind).map_or(-1, |k| k as i32);
        let row = if c.index < 0 { None } else { players(c.index) };
        if let Some(row) = row {
            if row.str(NAME) == Some(c.from.as_str()) {
                head |= CHAT_FROM_SPEAKER;
            }
            if row.str(MSG) == Some(c.text.as_str()) && row.long(MSG_TICK) == Some(frame_tick) {
                head |= CHAT_OVERHEAD;
                overhead.insert(c.index);
            }
        }
        heads.push(head);
    }
    heads
}

/// `frame` as a [`DEFLATED`] frame, its kind and then the frame raw-deflated on its own at zlib's default level, so
/// one deflated frame serves every reader; the frame itself unless that is smaller by more than the kind byte
/// (WorldWire.java's `deflated`). The deflated bytes are zlib's, as `java.util.zip.Deflater` writes them.
pub fn deflated(frame: &[u8]) -> Vec<u8> {
    let packed = deflate::deflate(frame);
    if 1 + packed.len() < frame.len() {
        let mut out = Vec::with_capacity(1 + packed.len());
        out.push(DEFLATED);
        out.extend_from_slice(&packed);
        out
    } else {
        frame.to_vec()
    }
}

/// A hello frame: the first of a feed, and of each world a viewer is sent. It is never deflated, and its kind and
/// [`FORMAT`] lead it, so a reader of any format can tell it; `tick_ms` the game tick's length, 0 for unknown.
pub fn hello(world: i32, realm: Option<&str>, name: Option<&str>, interval: i32, tick_ms: i32) -> Vec<u8> {
    try_hello(world, realm, name, interval, tick_ms).unwrap_or_else(|f| panic!("{f}"))
}

/// [`hello`], what Java's encoder throws answered (a negative varint: a feed's negative interval), where `hello`
/// panics.
pub fn try_hello(
    world: i32,
    realm: Option<&str>,
    name: Option<&str>,
    interval: i32,
    tick_ms: i32,
) -> Result<Vec<u8>, String> {
    let mut out = Buf::new(64);
    out.u8(HELLO as i32);
    out.uvarint(i64::from(FORMAT));
    out.uvarint(i64::from(world));
    let mut seen = Strings::default();
    out.nstring(realm, None, &mut seen);
    out.nstring(name, None, &mut seen);
    out.uvarint(i64::from(interval));
    out.uvarint(i64::from(tick_ms.max(0)));
    match out.failure() {
        Some(f) => Err(f),
        None => Ok(out.into_bytes()),
    }
}

/// A whole tick frame: its head, a section of each of the [`MOBS`] (a class missing from `classes` empty), the chat,
/// the `bubbles`, the `projectiles`, the `ticks` timed and `memory` read, each of a tick no later than the frame's, and
/// a section of each of the [`SCENERY`]. `players` gives a player's row by its key as the reader holds it after the
/// frame; with it, a chat line names its speaker by the row, and a line over a speaker's head goes in the chat alone.
/// None writes each line whole. `classes` holds each class once.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    tick: i64,
    full: bool,
    classes: &[(&str, Changes)],
    chat: &[Chat],
    players: Option<&Speakers<'_>>,
    bubbles: &[Bubble],
    projectiles: &[Projectile],
    ticks: &[TickTime],
    memory: &[Memory],
) -> Vec<u8> {
    try_tick(tick, full, classes, chat, players, bubbles, projectiles, ticks, memory).unwrap_or_else(|f| panic!("{f}"))
}

/// [`tick`], what Java's encoder throws first answered as its `toString`, where `tick` panics.
#[allow(clippy::too_many_arguments)]
pub fn try_tick(
    tick: i64,
    full: bool,
    classes: &[(&str, Changes)],
    chat: &[Chat],
    players: Option<&Speakers<'_>>,
    bubbles: &[Bubble],
    projectiles: &[Projectile],
    ticks: &[TickTime],
    memory: &[Memory],
) -> Result<Vec<u8>, String> {
    let mut out = Buf::new(4096);
    tick_head(&mut out, tick, full);
    let mut overhead = HashSet::new();
    let heads = players.map(|p| chat_heads(chat, p, tick, &mut overhead));
    let none = HashSet::new();
    let empty = Changes::default();
    let of = |cls: &str| classes.iter().find(|(c, _)| *c == cls).map_or(&empty, |(_, c)| c);
    for cls in MOBS {
        section_of(&mut out, of(cls), tick, if cls == "players" { &overhead } else { &none }, false);
    }
    self::chat(&mut out, chat, heads.as_deref());
    self::bubbles(&mut out, bubbles);
    self::projectiles(&mut out, projectiles);
    times(&mut out, tick, ticks, memory);
    for cls in SCENERY {
        section_of(&mut out, of(cls), tick, &none, true);
    }
    match out.failure() {
        Some(f) => Err(f),
        None => Ok(out.into_bytes()),
    }
}

/// A frame's ticks timed and memory read, each of a tick no later than the frame's `frame_tick`.
pub fn times(out: &mut Buf, frame_tick: i64, ticks: &[TickTime], memory: &[Memory]) {
    out.uvarint(ticks.len() as i64);
    for r in ticks {
        out.uvarint(frame_tick.wrapping_sub(r.tick));
        out.uvarint(r.micros);
        out.uvarint(r.late_micros);
        out.uvarint(if r.allocated_kib < 0 { 0 } else { r.allocated_kib.wrapping_add(1) });
        out.uvarint(if r.players < 0 { 0 } else { r.players.wrapping_add(1) });
    }
    out.uvarint(memory.len() as i64);
    for m in memory {
        out.uvarint(frame_tick.wrapping_sub(m.tick));
        out.uvarint(m.used_kib);
        out.uvarint(m.committed_kib);
        out.uvarint(m.collections);
        out.uvarint(m.paused_ms);
        out.uvarint(if m.last_pause_ms < 0 { 0 } else { m.last_pause_ms.wrapping_add(1) });
    }
}

/// A frame's teleport bubbles: their count, then each one's six varints.
pub fn bubbles(out: &mut Buf, bubbles: &[Bubble]) {
    out.uvarint(bubbles.len() as i64);
    for b in bubbles {
        out.uvarint(b.x);
        out.uvarint(b.z);
        out.uvarint(b.kind);
        out.uvarint(b.flags);
        out.uvarint(b.about_x);
        out.uvarint(b.about_z);
    }
}

/// A frame's projectiles: their count, then each one's four varints.
pub fn projectiles(out: &mut Buf, projectiles: &[Projectile]) {
    out.uvarint(projectiles.len() as i64);
    for p in projectiles {
        out.uvarint(i64::from(p.from_npc) | if p.to_npc { 2 } else { 0 });
        out.uvarint(p.from);
        out.uvarint(p.to);
        out.uvarint(p.type_);
    }
}

/// One class's section, its lists put in order, its strings written once each.
pub fn section(out: &mut Buf, c: &Changes, frame_tick: i64) {
    section_of(out, c, frame_tick, &HashSet::new(), false);
    if let Some(f) = out.failure() {
        panic!("{f}");
    }
}

/// One class's section; the rows of `no_line`'s keys leave their line over the head to the chat; its ids written as
/// nullable numbers when `nint_ids`, as the [`SCENERY`]'s are.
pub(crate) fn section_of<'a>(out: &mut Buf, c: &'a Changes, frame_tick: i64, no_line: &HashSet<i64>, nint_ids: bool) {
    let empty = Row::new(WIDTH);
    let mut table: HashMap<&'a str, i64> = HashMap::new();
    let mut seen = Strings::default();
    let gone = sorted(&c.gone);
    out.uvarint(gone.len() as i64);
    let mut last: i64 = -1;
    for &k in &gone {
        let Some(r) = rank_of(out, &c.held, k) else { return };
        let r = r as i64;
        if r <= last {
            out.illegal(format!("a key gone twice: {k}"));
            return;
        }
        out.uvarint(r - last - 1);
        last = r;
    }
    let order_full = order(&c.full_keys);
    out.uvarint(order_full.len() as i64);
    last = -1;
    for &i in &order_full {
        let key = c.full_keys[i];
        out.uvarint(key.wrapping_sub(last).wrapping_sub(1));
        last = key;
        let row: &'a Row = &c.full[i];
        let id = row.long(ID);
        if nint_ids {
            out.nint(id);
        } else {
            out.uvarint(id.unwrap_or(0));
        }
        let Some(plan) = plan(out, &empty, row, frame_tick, true, !no_line.is_empty() && no_line.contains(&key)) else {
            return;
        };
        write(out, row, frame_tick, plan, &mut table, &mut seen, nint_ids);
    }
    let n = c.patch_keys.len();
    let mut step_ranks = Vec::with_capacity(n);
    let mut step_dirs = Vec::with_capacity(n);
    let mut rest_ranks = Vec::with_capacity(n);
    let mut rest = Vec::with_capacity(n);
    let mut rest_plans = Vec::with_capacity(n);
    for i in order(&c.patch_keys) {
        let key = c.patch_keys[i];
        let no_line = !no_line.is_empty() && no_line.contains(&key);
        let Some(plan) = plan(out, &c.was[i], &c.now[i], frame_tick, false, no_line) else { return };
        if plan == 0 {
            continue;
        }
        let Some(r) = rank_of(out, &c.held, key) else { return };
        if (1..=8).contains(&plan) {
            step_ranks.push(r);
            step_dirs.push(plan as i32 - 1);
        } else {
            rest_ranks.push(r);
            rest.push(i);
            rest_plans.push(plan);
        }
    }
    steps(out, &step_ranks, &step_dirs, c.held.size());
    out.uvarint(rest.len() as i64);
    last = -1;
    for j in 0..rest.len() {
        out.uvarint(rest_ranks[j] as i64 - last - 1);
        last = rest_ranks[j] as i64;
        write(out, &c.now[rest[j]], frame_tick, rest_plans[j], &mut table, &mut seen, nint_ids);
    }
}

/// `key`'s rank in `held`; none, the frame failed, for a key the reader does not hold.
fn rank_of(out: &mut Buf, held: &Keys, key: i64) -> Option<usize> {
    let r = held.rank(key);
    if r.is_none() {
        out.illegal(format!("a key the reader does not hold: {key}"));
    }
    r
}

/// The steps: `2n` and the `n` ranks as gaps, or `2n + 1` and a bitmap over the `held` rows, whichever is shorter;
/// then the directions, three bits each from the low bits up, in rank order.
fn steps(out: &mut Buf, ranks: &[usize], dirs: &[i32], held: usize) {
    let n = ranks.len();
    if n == 0 {
        out.uvarint(0);
        return;
    }
    let mut gaps = 0usize;
    let mut last: i64 = -1;
    for &r in ranks {
        gaps += varint_length(r as i64 - last - 1);
        last = r as i64;
    }
    let bitmap = (held + 7) >> 3;
    if bitmap < gaps {
        out.uvarint(2 * n as i64 + 1);
        let base = out.b.len();
        out.b.resize(base + bitmap, 0);
        for &r in ranks {
            out.b[base + (r >> 3)] |= 1 << (r & 7);
        }
    } else {
        out.uvarint(2 * n as i64);
        last = -1;
        for &r in ranks {
            out.uvarint(r as i64 - last - 1);
            last = r as i64;
        }
    }
    let mut bits = 0i32;
    let mut have = 0;
    for &d in dirs {
        bits |= d << have;
        have += 3;
        if have >= 8 {
            out.u8(bits);
            bits = ((bits as u32) >> 8) as i32;
            have -= 8;
        }
    }
    if have > 0 {
        out.u8(bits);
    }
}

pub(crate) fn varint_length(v: i64) -> usize {
    let mut v = v as u64;
    let mut n = 1;
    while v & !0x7F != 0 {
        n += 1;
        v >>= 7;
    }
    n
}

fn sorted(keys: &[i64]) -> Vec<i64> {
    let mut a = keys.to_vec();
    a.sort_unstable();
    a
}

/// The indices of `keys`, which are distinct, in ascending order of their keys.
fn order(keys: &[i64]) -> Vec<usize> {
    let sorted = sorted(keys);
    let mut out = vec![0usize; sorted.len()];
    for (i, &k) in keys.iter().enumerate() {
        out[binary_search(&sorted, k) as usize] = i;
    }
    out
}

/// What `now`'s record against `was` holds: its head in the low byte, its mask above; 0 when nothing, and 1 to 8 for
/// one step and nothing else the record would carry. `no_line` leaves the line over the head out, as the chat carries
/// it. None, the frame failed, for a row without a place.
fn plan(out: &mut Buf, was: &Row, now: &Row, frame_tick: i64, absolute: bool, no_line: bool) -> Option<i64> {
    let mut head: i32 = 0;
    let (x0, z0, x1, z1) = (was.long(X), was.long(Z), now.long(X), now.long(Z));
    let mut implied: i32 = -1;
    if absolute || x0 != x1 || z0 != z1 {
        let (Some(x1), Some(z1)) = (x1, z1) else {
            out.illegal(format!("a row without a place: {now}"));
            return None;
        };
        let step = match (absolute, x0, z0) {
            (false, Some(x0), Some(z0)) => direction(x1.wrapping_sub(x0), z1.wrapping_sub(z0)),
            _ => -1,
        };
        if step >= 0 {
            head = step + 1;
            implied = step;
        } else {
            head = MOVE_ABSOLUTE;
        }
    }
    let dir = now.long(DIR);
    let dir_out = if implied >= 0 { dir != Some(i64::from(implied)) } else { was.long(DIR) != dir };
    if dir_out {
        head |= H_DIR;
    }
    if !absolute && only_place_and_facing(was, now) {
        return Some(i64::from(head));
    }
    if was.long(HP) != now.long(HP) {
        head |= H_HP;
    }
    let dmg = now.long(DMG);
    let dmg_tick = now.long(DMG_TICK);
    let dmg_changed = was.long(DMG) != dmg || was.long(DMG_TICK) != dmg_tick;
    let hit = dmg_changed && dmg.is_some() && dmg_tick == Some(frame_tick);
    if hit {
        head |= H_HIT;
    }
    let mut mask: i64 = 0;
    if was.long(ID) != now.long(ID) && !absolute {
        mask |= 1 << EXT_ID;
    }
    if was.str(NAME) != now.str(NAME) {
        mask |= 1 << EXT_NAME;
    }
    if bools(was) != bools(now) {
        mask |= 1 << EXT_BOOLS;
    }
    if was.long(MAX_HP) != now.long(MAX_HP) {
        mask |= 1 << EXT_MAX_HP;
    }
    if was.long(COMBAT) != now.long(COMBAT) {
        mask |= 1 << EXT_COMBAT;
    }
    if was.str(LOOK) != now.str(LOOK) {
        mask |= 1 << EXT_LOOK;
    }
    if dmg_changed && !hit {
        mask |= 1 << EXT_DMG;
    }
    if !no_line && (was.str(MSG) != now.str(MSG) || was.long(MSG_TICK) != now.long(MSG_TICK)) {
        mask |= 1 << EXT_MSG;
    }
    if was.long(BUBBLE) != now.long(BUBBLE) || was.long(BUBBLE_TICK) != now.long(BUBBLE_TICK) {
        mask |= 1 << EXT_BUBBLE;
    }
    if flags(was) != flags(now) {
        mask |= 1 << EXT_FLAGS;
    }
    if was.long(AMOUNT) != now.long(AMOUNT) {
        mask |= 1 << EXT_AMOUNT;
    }
    if was.str(WORN) != now.str(WORN) {
        mask |= 1 << EXT_WORN;
    }
    if mask != 0 {
        head |= H_EXT;
    }
    Some(mask << 8 | i64::from(head))
}

/// Whether the rows hold the same values in every column but the key, the place and facing.
fn only_place_and_facing(was: &Row, now: &Row) -> bool {
    let n = was.len().max(now.len());
    (1..n).all(|c| c == X || c == Z || c == DIR || was.same_at(now, c))
}

/// The record [`plan`] planned for `now`.
fn write<'a>(
    out: &mut Buf,
    now: &'a Row,
    frame_tick: i64,
    plan: i64,
    table: &mut HashMap<&'a str, i64>,
    seen: &mut Strings,
    nint_ids: bool,
) {
    let head = (plan & 0xFF) as i32;
    let mask = ((plan as u64) >> 8) as i64;
    out.u8(head);
    if head & 0xF == MOVE_ABSOLUTE {
        // Objects.requireNonNull's throw: plan wrote no absolute move for a row without a place.
        let (Some(x), Some(z)) = (now.long(X), now.long(Z)) else {
            out.fail("java.lang.NullPointerException".to_string());
            return;
        };
        out.uvarint(x);
        out.uvarint(z);
    }
    if head & H_DIR != 0 {
        out.nint(now.long(DIR));
    }
    if head & H_HP != 0 {
        out.nint(now.long(HP));
    }
    let dmg = now.long(DMG);
    if head & H_HIT != 0 {
        out.nint(dmg);
    }
    if mask == 0 {
        return;
    }
    out.uvarint(mask);
    if mask & (1 << EXT_ID) != 0 {
        let id = now.long(ID);
        if nint_ids {
            out.nint(id);
        } else {
            out.uvarint(id.unwrap_or(0));
        }
    }
    if mask & (1 << EXT_NAME) != 0 {
        out.nstring(now.str(NAME), Some(table), seen);
    }
    if mask & (1 << EXT_BOOLS) != 0 {
        out.u8(bools(now));
    }
    if mask & (1 << EXT_MAX_HP) != 0 {
        out.nint(now.long(MAX_HP));
    }
    if mask & (1 << EXT_COMBAT) != 0 {
        out.nint(now.long(COMBAT));
    }
    if mask & (1 << EXT_LOOK) != 0 {
        look(out, now.str(LOOK), table, seen);
    }
    if mask & (1 << EXT_DMG) != 0 {
        out.nint(dmg);
        out.ntick(now.long(DMG_TICK), frame_tick);
    }
    if mask & (1 << EXT_MSG) != 0 {
        out.nstring(now.str(MSG), Some(table), seen);
        out.ntick(now.long(MSG_TICK), frame_tick);
    }
    if mask & (1 << EXT_BUBBLE) != 0 {
        out.nint(now.long(BUBBLE));
        out.ntick(now.long(BUBBLE_TICK), frame_tick);
    }
    if mask & (1 << EXT_FLAGS) != 0 {
        out.uvarint(flags(now));
    }
    if mask & (1 << EXT_AMOUNT) != 0 {
        out.nint(now.long(AMOUNT));
    }
    if mask & (1 << EXT_WORN) != 0 {
        worn(out, now.str(WORN));
    }
}

/// Worn items: `n + 1` (0 for null) and each entry's slot, id and amount as varints. The entries are split as
/// `String.split` splits, trailing empty ones dropped, and each number read as `Long.parseLong` reads it.
fn worn(out: &mut Buf, token: Option<&str>) {
    let Some(token) = token.filter(|t| !t.is_empty()) else {
        out.uvarint(0);
        return;
    };
    let entries = fastrsc_java::string::split(token, ',');
    out.uvarint(entries.len() as i64 + 1);
    for e in entries {
        let f = fastrsc_java::string::split(e, ':');
        if f.len() != 3 {
            out.illegal(format!("worn of {token}"));
            return;
        }
        for v in f {
            match fastrsc_java::number::parse_long(v, 10) {
                Ok(n) => out.uvarint(n),
                Err(_) => {
                    let message = fastrsc_java::number::parse_message(v, 10);
                    out.fail(format!("java.lang.NumberFormatException: {message}"));
                    return;
                }
            }
        }
    }
}

/// The direction of a step of `(dx, dz)`, -1 when it is not one step.
pub(crate) fn direction(dx: i64, dz: i64) -> i32 {
    (0..8).find(|&d| DX[d] == dx && DZ[d] == dz).map_or(-1, |d| d as i32)
}

fn bools(row: &Row) -> i32 {
    i32::from(truthy(row, IN_COMBAT)) | i32::from(truthy(row, SKULLED)) << 1 | i32::from(truthy(row, NOTED)) << 2
}

fn truthy(row: &Row, col: usize) -> bool {
    row.long(col).is_some_and(|v| v != 0)
}

fn flags(row: &Row) -> i64 {
    row.long(FLAGS).unwrap_or(0)
}

/// An appearance token (`s1,...,s12|hair,top,trousers,skin`, or with no sprites `|h,t,tr,s`): 0 null, 2 the four
/// colours, 3 the twelve sprites and the colours, as varints; 1 and the token as a string otherwise.
fn look<'a>(out: &mut Buf, token: Option<&'a str>, table: &mut HashMap<&'a str, i64>, seen: &mut Strings) {
    let Some(token) = token else {
        out.uvarint(0);
        return;
    };
    let Some(parts) = look_parts(token) else {
        out.uvarint(1);
        out.nstring(Some(token), Some(table), seen);
        return;
    };
    out.uvarint(if parts.len() == 4 { 2 } else { 3 });
    for p in parts {
        out.uvarint(p);
    }
}

fn look_parts(token: &str) -> Option<Vec<i64>> {
    let bar = token.find('|')?;
    if token[bar + 1..].contains('|') {
        return None;
    }
    let mut out = if bar == 0 { Vec::new() } else { numbers(&token[..bar], 12)? };
    out.extend(numbers(&token[bar + 1..], 4)?);
    Some(out)
}

/// `count` numbers of `s` split at its commas, each one to nine decimal digits without a leading zero.
fn numbers(s: &str, count: usize) -> Option<Vec<i64>> {
    let parts: Vec<&str> = s.split(',').collect();
    if parts.len() != count {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for p in parts {
        if p.is_empty() || p.len() > 9 || (p.len() > 1 && p.starts_with('0')) || !p.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        out.push(p.parse().expect("digits"));
    }
    Some(out)
}
