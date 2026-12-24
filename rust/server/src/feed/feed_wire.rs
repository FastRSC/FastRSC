//! The feed's binary frames (`FeedWire`), rsc-map-renderer's `WorldWire` of its one format, [`FORMAT`]
//! (docs/2026-11-24-world-map.md §6, the binary protocol): a world's rows of the world feed's columns ([`KEY`] to
//! [`WORN`]) and each sample's changes to them. On the feed's stream each frame follows its length as a varint.
//!
//! A frame starts with its kind: [`HELLO`] (the format, the world, its realm and name, the interval, the game tick's
//! length in ms) or [`TICK`]: its flags (1 full), the tick, a section each of players, NPCs and ground items, then the
//! chat, then the teleport bubbles ([`bubbles`]), then the projectiles ([`projectiles`]), then the ticks' times and the
//! memory ([`ticks`]), then a section each of the `objects` and `walls` classes: the scenery and boundaries that differ
//! from the world's boot, keyed by [`object_key`], an id of -1 the booted object gone; their ids, a full record's and a
//! patch's, are [`Buf::nint`]s, where every other class's are varints. A section is the rows gone, the full records
//! (rows new or replacing another mob's), the steps and the patch records. A row the reader holds is named by its rank
//! among the keys it held before the frame, ascending from 0; a full record's row by its key. Each list is in
//! ascending order, each rank or key as its gap from the last. The steps are the rows that took one step and changed
//! nothing else their record would carry (a line over the head the chat carries is not in it): their ranks as gaps or
//! as a bitmap over the rows held, whichever is shorter, then each one's direction in three bits. A patch record is a
//! head byte, its low four bits the motion (0 none, 1 to 8 one step in direction `m - 1`, which also turns the row's
//! `dir` to it, 9 the place as two varints), bit 4 `dir`, bit 5 `hp`, bit 6 a hit this tick, bit 7 a mask of the other
//! columns; a full record is the row's id and a patch record against an empty row. A chat line that is its speaker's
//! line over the head this tick says so, and the speaker's record leaves the line out. A chat line sent to any player
//! ([`CHAT_HEARD`]) ends with their count and their keys, ascending, each as its gap from the last; one without was
//! sent to none.
//!
//! [`DETAILS`], sent only to a reader that watches players, so a reader that never asks never meets one: the tick, the
//! count of records, then each: the player's key, its name (0 for none: the player gone from the world; else
//! `2(n + 1)` and `n` bytes of UTF-8), and with a name the bits of the parts that follow ([`DETAIL_INV`] to
//! [`DETAIL_EQUIPMENT`]), in the bits' order: the inventory's count and each item's id, amount and bits (1 a bank
//! note, 2 wielded); the bank's the same; the skills' count and each one's current level, max level and experience in
//! quarter points; the quests' count and each one's id and stage as a [`Buf::nint`]; the cache's count and each
//! entry's key as a name is written, its kind (0 int, 1 string, 2 boolean, 3 long) and its value: an int's a
//! [`Buf::nint`], a string's as a name is written, a boolean's 0 or 1, a long's eight bytes from the highest; the
//! fatigue; the equipment's count and each item's slot, id, amount and bits. A part left out is as the reader's last
//! record of the player left it.
//!
//! What Java throws as it writes (a negative varint, a key no reader holds), the writing here returns as a
//! [`WireError`], which the feed's thread takes as Java's catch does.

use super::feed_tick::{CacheCell, ChatKind, FeedTick};
use std::collections::HashMap;
use std::sync::Arc;

/// The format the hello names: `WorldWire.FORMAT`, which a reader of any other refuses.
pub const FORMAT: i64 = 10;
pub const HELLO: u8 = 1;
pub const TICK: u8 = 2;
/// A frame of watched players' inventories and banks; 3 is the browser's deflated frame, which a feed never sends.
pub const DETAILS: u8 = 4;
/// A details record's bits: its inventory follows, its bank follows, and the parts a probed player's alone carry.
pub const DETAIL_INV: i32 = 1;
pub const DETAIL_BANK: i32 = 2;
pub const DETAIL_BOTH: i32 = DETAIL_INV | DETAIL_BANK;
pub use super::feed_recorder::{DETAIL_CACHE, DETAIL_EQUIPMENT, DETAIL_FATIGUE, DETAIL_QUESTS, DETAIL_SKILLS};

/// A step's tile offsets by direction, `Mob.direction`'s 0 to 7 (Formulae.java:134-164).
pub const DX: [i64; 8] = [0, 1, 1, 1, 0, -1, -1, -1];
pub const DZ: [i64; 8] = [-1, -1, 0, 1, 1, 1, 0, -1];

pub const MOVE_ABSOLUTE: i32 = 9;
pub const H_DIR: i32 = 1 << 4;
pub const H_HP: i32 = 1 << 5;
pub const H_HIT: i32 = 1 << 6;
pub const H_EXT: i32 = 1 << 7;
const EXT_ID: u32 = 0;
const EXT_NAME: u32 = 1;
const EXT_BOOLS: u32 = 2;
const EXT_MAX_HP: u32 = 3;
const EXT_COMBAT: u32 = 4;
const EXT_LOOK: u32 = 5;
const EXT_DMG: u32 = 6;
const EXT_MSG: u32 = 7;
const EXT_BUBBLE: u32 = 8;
const EXT_FLAGS: u32 = 9;
const EXT_AMOUNT: u32 = 10;
/// A player's worn items: `n + 1` (0 for none), then `n` entries of slot, id and amount.
const EXT_WORN: u32 = 11;

/// A chat line's head: its kind in bits 0 and 1, then these.
pub const CHAT_FROM_SPEAKER: i32 = 1 << 2;
pub const CHAT_OVERHEAD: i32 = 1 << 3;
/// The players whose game clients were sent the line follow it; without it, none was.
pub const CHAT_HEARD: i32 = 1 << 5;

// The columns: live-map's `WorldPool`'s, then the feed's own.
pub const KEY: usize = 0;
pub const ID: usize = 1;
pub const X: usize = 2;
pub const Z: usize = 3;
pub const NAME: usize = 4;
pub const DIR: usize = 5;
pub const IN_COMBAT: usize = 6;
pub const HP: usize = 7;
pub const MAX_HP: usize = 8;
pub const COMBAT: usize = 9;
pub const LOOK: usize = 10;
pub const SKULLED: usize = 11;
pub const DMG: usize = 12;
pub const DMG_TICK: usize = 13;
pub const MSG: usize = 14;
pub const MSG_TICK: usize = 15;
pub const BUBBLE: usize = 16;
pub const BUBBLE_TICK: usize = 17;
pub const FLAGS: usize = 18;
/// A player's group; a ground item's amount.
pub const GROUP: usize = 19;
pub const AMOUNT: usize = 19;
pub const NOTED: usize = 20;
/// A player's worn items, none when none: `slot:id:amount` a slot, joined by commas in slot order. The slots are the
/// Coleslaw client's equipment tab's: 0 head, 1 cape, 2 amulet, 3 weapon, 4 body, 5 shield, 6 legs, 7 gloves, 8 boots,
/// 9 ring, 10 ammo ([`super::feed_recorder::TAB_SLOT`]); the amount is the stack's for an item that stacks, else 1.
pub const WORN: usize = 21;
pub const WIDTH: usize = 22;

/// The flags column.
pub const WILDERNESS: i64 = 1;
pub const OPTED_OUT: i64 = 2;
pub const HIDDEN_STAFF: i64 = 4;
/// The row's line over its head was said for it by the server or a plugin: an NPC's line, or a player's side of a
/// dialogue (Functions.java:308, the option chosen at Functions.java:359-361). Without it the line was typed in public
/// chat (ChatHandler.java:55-73), or came from a feed that does not mark its lines. It and [`NAMED`] describe the row's
/// last line, which a full snapshot may leave out once it is no longer shown.
pub const DIALOGUE: i64 = 8;
/// A [`DIALOGUE`] line that holds the name of a player in the world, or of one gone in the last minute, as a word or
/// words of it.
pub const NAMED: i64 = 16;
/// A ground item every player sees: no one's, or one whose owner's time has run out (GroundItem.java:147-166,
/// `ViewUpdater.itemVisibleFrom` with no player). Without it the item shows to its owner alone, or to those upstream
/// lets see another's (a party sharing loot, the killer, an iron man at a death pile), or came from a feed that does
/// not mark its items. The bit comes on in the first sample at or after the tick it turns visible to all.
pub const PUBLIC_ITEM: i64 = 32;

/// A row's cell: Java's `Integer`, `Long` or `String`, or null. A column's values are all of one type, so a number is
/// one kind here.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Cell {
    #[default]
    Null,
    Num(i64),
    Str(String),
}

impl Cell {
    pub fn num(&self) -> Option<i64> {
        match self {
            Cell::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Cell::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Cell::Null)
    }

    pub fn of(s: Option<String>) -> Cell {
        s.map_or(Cell::Null, Cell::Str)
    }
}

/// A row of the feed's columns.
pub type Row = [Cell; WIDTH];

/// A row as the feed's state and its deltas share it.
pub type RowRef = Arc<Row>;

/// An empty row.
pub fn empty_row() -> Row {
    std::array::from_fn(|_| Cell::Null)
}

/// What Java throws as a frame is written: the sample is not applied, and the feed starts over from a full one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WireError(pub String);

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// A key of the `objects` and `walls` classes, live-map's `BotLiveEncoder.objectKey`: the tile and the direction, so
/// the map's keys are the same whatever reports the place.
pub fn object_key(x: i32, z: i32, dir: i32) -> i32 {
    ((x & 0x1FFF) << 16) | ((z & 0x1FFF) << 3) | (dir & 0x7)
}

/// One class's changes in a sample: rows new or replacing another mob's, rows changed with what they were, keys gone.
#[derive(Default)]
pub struct Delta {
    pub u: Vec<RowRef>,
    pub pk: Vec<i32>,
    pub p_was: Vec<RowRef>,
    pub p_now: Vec<RowRef>,
    pub r: Vec<i32>,
}

impl Delta {
    pub fn changed(&mut self, key: i32, was: Option<RowRef>, now: RowRef) {
        match was {
            None => self.u.push(now),
            Some(was) => {
                if differ(&was, &now) {
                    self.pk.push(key);
                    self.p_was.push(was);
                    self.p_now.push(now);
                }
            }
        }
    }

    pub fn gone(&mut self, key: i32) {
        self.r.push(key);
    }

    pub fn empty(&self) -> bool {
        self.u.is_empty() && self.pk.is_empty() && self.r.is_empty()
    }
}

/// A watched player's details, or with no name, the player gone from the world: its inventory and bank, three ints an
/// item (its id, amount and noted and wielded bits); while probed, as copied under the probe's generation
/// `generation`, its skills (current, max level and experience in quarter points, three longs a skill), quests, cache
/// and equipment, each none and the fatigue -1 until copied; `lists` the [`DETAIL_INV`] to [`DETAIL_EQUIPMENT`] bits
/// of the parts its sample changed, which a binary reader is sent alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    pub key: i32,
    pub name: Option<String>,
    pub inv: Arc<Vec<i32>>,
    pub bank: Arc<Vec<i32>>,
    pub skills: Option<Arc<Vec<i64>>>,
    pub quests: Option<Arc<Vec<i32>>>,
    pub cache: Option<Arc<Vec<(String, CacheCell)>>>,
    pub fatigue: i32,
    pub equipment: Option<Arc<Vec<i32>>>,
    pub generation: i32,
    pub lists: i32,
}

impl Details {
    pub fn gone(key: i32) -> Details {
        Details {
            key,
            name: None,
            inv: Arc::new(Vec::new()),
            bank: Arc::new(Vec::new()),
            skills: None,
            quests: None,
            cache: None,
            fatigue: -1,
            equipment: None,
            generation: 0,
            lists: DETAIL_BOTH,
        }
    }

    /// The bits of the parts it holds.
    pub fn held(&self) -> i32 {
        DETAIL_BOTH
            | (if self.skills.is_some() { DETAIL_SKILLS } else { 0 })
            | (if self.quests.is_some() { DETAIL_QUESTS } else { 0 })
            | (if self.cache.is_some() { DETAIL_CACHE } else { 0 })
            | (if self.fatigue >= 0 { DETAIL_FATIGUE } else { 0 })
            | (if self.equipment.is_some() { DETAIL_EQUIPMENT } else { 0 })
    }

    /// Every part it holds, for a reader that holds none.
    pub fn whole(&self) -> Details {
        Details { lists: self.held(), ..self.clone() }
    }

    /// Its inventory and bank alone.
    pub fn lists_only(&self) -> Details {
        Details {
            skills: None,
            quests: None,
            cache: None,
            fatigue: -1,
            equipment: None,
            generation: 0,
            lists: self.lists & DETAIL_BOTH,
            ..self.clone()
        }
    }
}

/// A growable buffer with the format's primitives.
#[derive(Default)]
pub struct Buf {
    pub b: Vec<u8>,
    /// The strings of the section being written, by their place in it.
    table: HashMap<String, i64>,
    strings: i64,
    /// The first thing Java would have thrown writing it.
    error: Option<WireError>,
}

impl Buf {
    pub fn new() -> Buf {
        Buf { b: Vec::with_capacity(4096), ..Buf::default() }
    }

    pub fn u8(&mut self, v: i32) {
        self.b.push(v as u8);
    }

    pub fn uvarint(&mut self, v: i64) {
        if v < 0 {
            if self.error.is_none() {
                self.error = Some(WireError(format!("java.lang.IllegalArgumentException: a negative varint: {v}")));
            }
            return;
        }
        let mut v = v as u64;
        while v & !0x7F != 0 {
            self.b.push(((v & 0x7F) | 0x80) as u8);
            v >>= 7;
        }
        self.b.push(v as u8);
    }

    pub fn nint(&mut self, v: Option<i64>) {
        match v {
            None => self.uvarint(0),
            Some(v) => self.uvarint(((v << 1) ^ (v >> 63)).wrapping_add(1)),
        }
    }

    pub fn nstring(&mut self, s: Option<&str>) {
        let Some(s) = s else {
            self.uvarint(0);
            return;
        };
        if let Some(&at) = self.table.get(s) {
            self.uvarint(2 * at + 1);
            return;
        }
        self.plain(s);
        self.table.insert(s.to_string(), self.strings);
        self.strings += 1;
    }

    /// `s` as `2(n + 1)` and its `n` bytes of UTF-8, never a back reference.
    pub fn plain(&mut self, s: &str) {
        self.uvarint(2 * (s.len() as i64 + 1));
        self.b.extend_from_slice(s.as_bytes());
    }

    pub fn new_section(&mut self) {
        self.table.clear();
        self.strings = 0;
    }

    /// The bytes written, after their length as a varint: one frame of the stream; or what Java would have thrown.
    pub fn framed(self) -> Result<Vec<u8>, WireError> {
        if let Some(e) = self.error {
            return Err(e);
        }
        let mut out = Vec::with_capacity(varint_length(self.b.len() as i64) + self.b.len());
        let mut v = self.b.len() as u64;
        while v & !0x7F != 0 {
            out.push(((v & 0x7F) | 0x80) as u8);
            v >>= 7;
        }
        out.push(v as u8);
        out.extend_from_slice(&self.b);
        Ok(out)
    }
}

pub fn varint_length(v: i64) -> usize {
    let mut n = 1;
    let mut v = v as u64;
    while v & !0x7F != 0 {
        n += 1;
        v >>= 7;
    }
    n
}

/// One class's keys as every reader holds them, ascending: the rows a frame's ranks count among. A frame is ranked
/// against the keys before it, which [`Keys::apply`] then brings up to the frame.
#[derive(Default)]
pub struct Keys {
    k: Vec<i32>,
}

impl Keys {
    pub fn size(&self) -> usize {
        self.k.len()
    }

    /// The rank of `key`, which is no lower than `from`.
    pub fn rank(&self, key: i32, from: usize) -> Result<usize, WireError> {
        match self.k[from.min(self.k.len())..].binary_search(&key) {
            Ok(r) => Ok(from + r),
            Err(_) => Err(WireError(format!("java.lang.IllegalStateException: a key no reader holds: {key}"))),
        }
    }

    /// The keys after a frame: `gone` out, `added` in, both ascending; an added key already held stays once.
    pub fn apply(&mut self, gone: &[i32], added: &[i32]) {
        if gone.is_empty() && added.is_empty() {
            return;
        }
        let k = &self.k;
        let n = k.len();
        let mut next = Vec::with_capacity(n + added.len());
        let (mut g, mut a, mut i) = (0, 0, 0);
        while i < n {
            let key = k[i];
            let stop = gone.get(g).copied().unwrap_or(i32::MAX).min(added.get(a).copied().unwrap_or(i32::MAX));
            if key < stop {
                let mut run = i + 1;
                while run < n && k[run] < stop {
                    run += 1;
                }
                next.extend_from_slice(&k[i..run]);
                i = run;
                continue;
            }
            if a < added.len() && added[a] < key {
                next.push(added[a]);
                a += 1;
                continue;
            }
            if a < added.len() && added[a] == key {
                a += 1;
            }
            while g < gone.len() && gone[g] < key {
                g += 1;
            }
            if g < gone.len() && gone[g] == key {
                g += 1;
            } else {
                next.push(key);
            }
            i += 1;
        }
        next.extend_from_slice(&added[a..]);
        self.k = next;
    }

    pub fn clear(&mut self) {
        self.k.clear();
    }

    pub fn to_vec(&self) -> Vec<i32> {
        self.k.clone()
    }
}

/// The binary hello frame.
pub fn hello(world: i32, realm: &str, name: &str, interval: i32, tick_ms: i32) -> Vec<u8> {
    let mut out = Buf::new();
    out.u8(i32::from(HELLO));
    out.uvarint(FORMAT);
    out.uvarint(i64::from(world));
    out.nstring(Some(realm));
    out.nstring(Some(name));
    out.uvarint(i64::from(interval));
    out.uvarint(i64::from(tick_ms));
    out.framed().expect("a hello's numbers are none negative")
}

/// A [`DETAILS`] frame of `records` at `tick`, after its length.
pub fn details(tick: i64, records: &[Details]) -> Result<Vec<u8>, WireError> {
    let mut out = Buf::new();
    out.u8(i32::from(DETAILS));
    out.uvarint(tick);
    out.uvarint(records.len() as i64);
    for d in records {
        out.uvarint(i64::from(d.key));
        let Some(name) = &d.name else {
            out.uvarint(0);
            continue;
        };
        out.plain(name);
        let lists = d.lists;
        out.uvarint(i64::from(lists));
        for list in [DETAIL_INV, DETAIL_BANK] {
            if lists & list == 0 {
                continue;
            }
            let items = if list == DETAIL_INV { &d.inv } else { &d.bank };
            out.uvarint((items.len() / 3) as i64);
            for &v in items.iter() {
                out.uvarint(i64::from(v.max(0)));
            }
        }
        if lists & DETAIL_SKILLS != 0 {
            let k = d.skills.as_ref().ok_or_else(null_pointer)?;
            out.uvarint((k.len() / 3) as i64);
            for &v in k.iter() {
                out.uvarint(v.max(0));
            }
        }
        if lists & DETAIL_QUESTS != 0 {
            let q = d.quests.as_ref().ok_or_else(null_pointer)?;
            out.uvarint((q.len() / 2) as i64);
            for p in q.chunks(2) {
                out.uvarint(i64::from(p[0].max(0)));
                out.nint(Some(i64::from(p[1])));
            }
        }
        if lists & DETAIL_CACHE != 0 {
            let c = d.cache.as_ref().ok_or_else(null_pointer)?;
            out.uvarint(c.len() as i64);
            for (key, v) in c.iter() {
                out.plain(key);
                match v {
                    CacheCell::Int(v) => {
                        out.uvarint(0);
                        out.nint(Some(i64::from(*v)));
                    }
                    CacheCell::Bool(v) => {
                        out.uvarint(2);
                        out.uvarint(i64::from(*v));
                    }
                    CacheCell::Long(v) => {
                        out.uvarint(3);
                        out.b.extend_from_slice(&v.to_be_bytes());
                    }
                    CacheCell::Str(s) => {
                        out.uvarint(1);
                        out.plain(s);
                    }
                }
            }
        }
        if lists & DETAIL_FATIGUE != 0 {
            out.uvarint(i64::from(d.fatigue.max(0)));
        }
        if lists & DETAIL_EQUIPMENT != 0 {
            let e = d.equipment.as_ref().ok_or_else(null_pointer)?;
            out.uvarint((e.len() / 4) as i64);
            for &v in e.iter() {
                out.uvarint(i64::from(v.max(0)));
            }
        }
    }
    out.framed()
}

fn null_pointer() -> WireError {
    WireError("java.lang.NullPointerException".to_string())
}

/// The head of a tick frame.
pub fn head(out: &mut Buf, tick: i64, full: bool) {
    out.u8(i32::from(TICK));
    out.u8(i32::from(full));
    out.uvarint(tick);
}

/// The keys `rows`' rows are of, by their [`KEY`] column.
fn key_of(row: &Row) -> i32 {
    row[KEY].num().unwrap_or(0) as i32
}

/// One class's section of a delta, ranked against `held`, the keys before it, which it then brings up to the delta.
/// A row whose key `overhead` marks has its line over the head in the chat, and its record leaves it out. A row's id
/// is written as [`Buf::nint`] when `signed_ids` (the scenery classes, whose id -1 is a booted object gone), else as
/// a varint.
pub fn section(
    out: &mut Buf,
    d: &Delta,
    tick: i64,
    held: &mut Keys,
    overhead: Option<&[bool]>,
    signed_ids: bool,
) -> Result<(), WireError> {
    out.new_section();
    let mut gone = d.r.clone();
    gone.sort_unstable();
    ranks(out, &gone, held)?;
    let order = order(d.u.len(), |i| key_of(&d.u[i]));
    let mut full_keys = Vec::with_capacity(order.len());
    out.uvarint(order.len() as i64);
    let mut last: i64 = -1;
    let empty = empty_row();
    for &j in &order {
        let row = &d.u[j];
        let key = key_of(row);
        full_keys.push(key);
        out.uvarint(i64::from(key) - last - 1);
        last = i64::from(key);
        id(out, row[ID].num(), signed_ids);
        let plan = plan(&empty, row, tick, true, elided(overhead, key))?;
        write(out, &empty, row, tick, plan, signed_ids);
    }
    let patches = order_by(&d.pk);
    let mut step_ranks = Vec::new();
    let mut step_dirs = Vec::new();
    let mut rest = Vec::new();
    let mut last_rank = 0;
    for &i in &patches {
        let key = d.pk[i];
        let plan = plan(&d.p_was[i], &d.p_now[i], tick, false, elided(overhead, key))?;
        if plan == 0 {
            continue;
        }
        if (1..=8).contains(&plan) {
            last_rank = held.rank(key, last_rank)?;
            step_ranks.push(last_rank);
            step_dirs.push(plan as i32 - 1);
        } else {
            rest.push((i, plan));
        }
    }
    steps(out, &step_ranks, &step_dirs, held.size());
    out.uvarint(rest.len() as i64);
    let mut last: i64 = -1;
    let mut from = 0;
    for &(i, plan) in &rest {
        let r = held.rank(d.pk[i], from)?;
        from = r;
        out.uvarint(r as i64 - last - 1);
        last = r as i64;
        write(out, &d.p_was[i], &d.p_now[i], tick, plan, signed_ids);
    }
    held.apply(&gone, &full_keys);
    Ok(())
}

/// `held` brought up to `d` with no frame written, for a sample no binary reader reads.
pub fn advance(d: &Delta, held: &mut Keys) {
    let mut gone = d.r.clone();
    gone.sort_unstable();
    let mut added: Vec<i32> = d.u.iter().map(|r| key_of(r)).collect();
    added.sort_unstable();
    held.apply(&gone, &added);
}

fn elided(overhead: Option<&[bool]>, key: i32) -> bool {
    overhead.is_some_and(|o| key >= 0 && (key as usize) < o.len() && o[key as usize])
}

/// The steps: `2n` and the `n` ranks as gaps, or `2n + 1` and a bitmap over the `held` rows (rank `r` bit `r % 8` of
/// byte `r / 8`), whichever is shorter; then the directions, three bits each from the low bits up, in rank order.
pub fn steps(out: &mut Buf, ranks: &[usize], dirs: &[i32], held: usize) {
    let n = ranks.len();
    if n == 0 {
        out.uvarint(0);
        return;
    }
    let mut gaps = 0;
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
        let mut last: i64 = -1;
        for &r in ranks {
            out.uvarint(r as i64 - last - 1);
            last = r as i64;
        }
    }
    let mut bits: u32 = 0;
    let mut have = 0;
    for &d in dirs {
        bits |= (d as u32) << have;
        have += 3;
        if have >= 8 {
            out.u8(bits as i32);
            bits >>= 8;
            have -= 8;
        }
    }
    if have > 0 {
        out.u8(bits as i32);
    }
}

/// A section holding every row of `rows` as a full record, its ids as [`section`] writes them with `signed_ids`.
pub fn full_section(out: &mut Buf, rows: &[RowRef], tick: i64, signed_ids: bool) -> Result<(), WireError> {
    out.new_section();
    out.uvarint(0);
    let order = order(rows.len(), |i| key_of(&rows[i]));
    out.uvarint(order.len() as i64);
    let mut last: i64 = -1;
    let empty = empty_row();
    for &i in &order {
        let row = &rows[i];
        let key = key_of(row);
        out.uvarint(i64::from(key) - last - 1);
        last = i64::from(key);
        id(out, row[ID].num(), signed_ids);
        let plan = plan(&empty, row, tick, true, false)?;
        write(out, &empty, row, tick, plan, signed_ids);
    }
    out.uvarint(0);
    out.uvarint(0);
    Ok(())
}

fn chat_kind(k: ChatKind) -> i32 {
    match k {
        ChatKind::Public => 0,
        ChatKind::Private => 1,
        ChatKind::Clan => 2,
        ChatKind::Global => 3,
    }
}

/// Each chat line's head: its kind, [`CHAT_FROM_SPEAKER`] when its speaker's row (in `players`, after the sample)
/// bears the name it is from, and [`CHAT_OVERHEAD`] when that row's line over the head is it, typed this tick (a
/// [`DIALOGUE`] line of the same words is not the chat's); `overhead` is set at each such speaker's key.
pub fn chat_heads(t: &FeedTick, players: &[Option<RowRef>], tick: i64, overhead: &mut [bool]) -> Vec<i32> {
    let mut heads = Vec::with_capacity(t.chats.len());
    for c in &t.chats {
        let mut head = chat_kind(c.kind);
        let from = c.from_index;
        let row = if from >= 0 && (from as usize) < players.len() { players[from as usize].as_ref() } else { None };
        if let Some(row) = row {
            if row[NAME].str() == Some(c.from.as_str()) {
                head |= CHAT_FROM_SPEAKER;
            }
            if row[MSG].str() == Some(c.text.as_str())
                && row[MSG_TICK].num() == Some(tick)
                && flags(row) & DIALOGUE == 0
            {
                head |= CHAT_OVERHEAD;
                overhead[from as usize] = true;
            }
        }
        if !c.heard.is_empty() {
            head |= CHAT_HEARD;
        }
        heads.push(head);
    }
    heads
}

/// The sample's chat lines, unnumbered, each led by its head from [`chat_heads`].
pub fn chat(out: &mut Buf, t: &FeedTick, heads: &[i32]) {
    out.new_section();
    out.uvarint(t.chats.len() as i64);
    if t.chats.is_empty() {
        return;
    }
    out.uvarint(0);
    for (c, &head) in t.chats.iter().zip(heads) {
        out.u8(head);
        if head & CHAT_FROM_SPEAKER == 0 {
            out.nstring(Some(&c.from));
        }
        out.nint(if c.from_index < 0 { None } else { Some(i64::from(c.from_index)) });
        out.nstring(c.to.as_deref());
        out.nstring(Some(&c.text));
        if head & CHAT_HEARD != 0 {
            out.uvarint(c.heard.len() as i64);
            let mut last = 0;
            for &key in &c.heard {
                out.uvarint(i64::from(key) - last);
                last = i64::from(key);
            }
        }
    }
}

/// The sample's teleport bubbles: their count, then each one's six varints: its tile, its kind (0 a teleport, 1 a
/// telegrab), its flags and the tile of the player it gives away.
pub fn bubbles(out: &mut Buf, t: &FeedTick) {
    out.uvarint(t.bubbles.len() as i64);
    for b in &t.bubbles {
        for &v in b {
            out.uvarint(i64::from(v));
        }
    }
}

/// The sample's projectiles: their count, then each one's four varints, its kinds, caster, victim and type.
pub fn projectiles(out: &mut Buf, t: &FeedTick) {
    out.uvarint(t.projectiles.len() as i64);
    for p in &t.projectiles {
        for &v in p {
            out.uvarint(i64::from(v));
        }
    }
}

/// The sample's live ticks timed and memory read. The ticks' count, then each one's five varints: its tick as the
/// frame's less it, its time on the game thread and how late it started, in µs, the KiB the game thread allocated in
/// it plus one (0 unknown), and the players online plus one (0 unknown). Then the memory records' count, and each
/// one's six varints: its tick as the frame's less it, the memory used and committed in KiB, the collections and their
/// pauses' ms since the record before, and the last pause's ms plus one (0 for none yet).
pub fn ticks(out: &mut Buf, t: &FeedTick) {
    use super::feed_tick::{M_COLLECTIONS, M_COMMITTED, M_LAST_PAUSE_MS, M_PAUSED_MS, M_TICK, M_USED};
    use super::feed_tick::{T_ALLOCATED, T_LATE, T_NANOS, T_PLAYERS, T_TICK};
    out.uvarint(t.timed.len() as i64);
    for r in &t.timed {
        out.uvarint(t.tick - r[T_TICK]);
        out.uvarint(r[T_NANOS] / 1_000);
        out.uvarint(r[T_LATE] / 1_000);
        out.uvarint(if r[T_ALLOCATED] < 0 { 0 } else { r[T_ALLOCATED] / 1_024 + 1 });
        out.uvarint(if r[T_PLAYERS] < 0 { 0 } else { r[T_PLAYERS] + 1 });
    }
    out.uvarint(t.memory.len() as i64);
    for m in &t.memory {
        out.uvarint(t.tick - m[M_TICK]);
        out.uvarint(m[M_USED] / 1_024);
        out.uvarint(m[M_COMMITTED] / 1_024);
        out.uvarint(m[M_COLLECTIONS]);
        out.uvarint(m[M_PAUSED_MS]);
        out.uvarint(if m[M_LAST_PAUSE_MS] < 0 { 0 } else { m[M_LAST_PAUSE_MS] + 1 });
    }
}

/// Whether two rows differ in any column the format carries.
pub fn differ(was: &Row, now: &Row) -> bool {
    (1..WIDTH).any(|c| was[c] != now[c])
}

fn ranks(out: &mut Buf, keys: &[i32], held: &Keys) -> Result<(), WireError> {
    out.uvarint(keys.len() as i64);
    let mut last: i64 = -1;
    for &k in keys {
        let r = held.rank(k, (last + 1) as usize)?;
        out.uvarint(r as i64 - last - 1);
        last = r as i64;
    }
    Ok(())
}

/// The indices `0..n` in ascending order of their keys, then of themselves.
fn order(n: usize, key: impl Fn(usize) -> i32) -> Vec<usize> {
    let mut packed: Vec<(i32, usize)> = (0..n).map(|i| (key(i), i)).collect();
    packed.sort_unstable();
    packed.into_iter().map(|(_, i)| i).collect()
}

fn order_by(keys: &[i32]) -> Vec<usize> {
    order(keys.len(), |i| keys[i])
}

/// What `now`'s record against `was` holds: its head in the low byte, its mask above; 0 when nothing, and 1 to 8 for
/// a step and nothing else the record would carry. `no_line` leaves the line over the head out, as the chat carries
/// it.
pub fn plan(was: &Row, now: &Row, tick: i64, absolute: bool, no_line: bool) -> Result<i64, WireError> {
    let mut head: i64 = 0;
    let mut implied = -1;
    if absolute || was[X] != now[X] || was[Z] != now[Z] {
        let step = match (absolute, was[X].num(), was[Z].num()) {
            (false, Some(x0), Some(z0)) => {
                let (Some(x), Some(z)) = (now[X].num(), now[Z].num()) else {
                    return Err(null_pointer());
                };
                direction(x - x0, z - z0)
            }
            _ => -1,
        };
        if step >= 0 {
            head = i64::from(step) + 1;
            implied = step;
        } else {
            head = i64::from(MOVE_ABSOLUTE);
        }
    }
    let dir_out = if implied >= 0 { now[DIR].num() != Some(i64::from(implied)) } else { was[DIR] != now[DIR] };
    if dir_out {
        head |= i64::from(H_DIR);
    }
    if was[HP] != now[HP] {
        head |= i64::from(H_HP);
    }
    let dmg_changed = was[DMG] != now[DMG] || was[DMG_TICK] != now[DMG_TICK];
    let hit = dmg_changed && !now[DMG].is_null() && now[DMG_TICK].num() == Some(tick);
    if hit {
        head |= i64::from(H_HIT);
    }
    let mut mask: i64 = 0;
    if !absolute && was[ID] != now[ID] {
        mask |= 1 << EXT_ID;
    }
    if was[NAME] != now[NAME] {
        mask |= 1 << EXT_NAME;
    }
    if bools(was) != bools(now) {
        mask |= 1 << EXT_BOOLS;
    }
    if was[MAX_HP] != now[MAX_HP] {
        mask |= 1 << EXT_MAX_HP;
    }
    if was[COMBAT] != now[COMBAT] {
        mask |= 1 << EXT_COMBAT;
    }
    if was[LOOK] != now[LOOK] {
        mask |= 1 << EXT_LOOK;
    }
    if dmg_changed && !hit {
        mask |= 1 << EXT_DMG;
    }
    if !no_line && (was[MSG] != now[MSG] || was[MSG_TICK] != now[MSG_TICK]) {
        mask |= 1 << EXT_MSG;
    }
    if was[BUBBLE] != now[BUBBLE] || was[BUBBLE_TICK] != now[BUBBLE_TICK] {
        mask |= 1 << EXT_BUBBLE;
    }
    if flags(was) != flags(now) {
        mask |= 1 << EXT_FLAGS;
    }
    if was[AMOUNT] != now[AMOUNT] {
        mask |= 1 << EXT_AMOUNT;
    }
    if was[WORN] != now[WORN] {
        mask |= 1 << EXT_WORN;
    }
    if mask != 0 {
        head |= i64::from(H_EXT);
    }
    Ok(mask << 8 | head)
}

/// A row's id: a varint, 0 for none; with `signed`, [`Buf::nint`].
fn id(out: &mut Buf, id: Option<i64>, signed: bool) {
    if signed {
        out.nint(id);
    } else {
        out.uvarint(id.unwrap_or(0));
    }
}

/// The record [`plan`] planned, its id as [`id`] writes it.
fn write(out: &mut Buf, _was: &Row, now: &Row, tick: i64, plan: i64, signed_ids: bool) {
    let head = (plan & 0xFF) as i32;
    let mask = plan >> 8;
    out.u8(head);
    if head & 0xF == MOVE_ABSOLUTE {
        out.uvarint(now[X].num().unwrap_or(0));
        out.uvarint(now[Z].num().unwrap_or(0));
    }
    if head & H_DIR != 0 {
        out.nint(now[DIR].num());
    }
    if head & H_HP != 0 {
        out.nint(now[HP].num());
    }
    let dmg = now[DMG].num();
    if head & H_HIT != 0 {
        out.nint(dmg);
    }
    if mask == 0 {
        return;
    }
    out.uvarint(mask);
    if mask & (1 << EXT_ID) != 0 {
        id(out, now[ID].num(), signed_ids);
    }
    if mask & (1 << EXT_NAME) != 0 {
        out.nstring(now[NAME].str());
    }
    if mask & (1 << EXT_BOOLS) != 0 {
        out.u8(bools(now));
    }
    if mask & (1 << EXT_MAX_HP) != 0 {
        out.nint(now[MAX_HP].num());
    }
    if mask & (1 << EXT_COMBAT) != 0 {
        out.nint(now[COMBAT].num());
    }
    if mask & (1 << EXT_LOOK) != 0 {
        look(out, now[LOOK].str());
    }
    if mask & (1 << EXT_DMG) != 0 {
        out.nint(dmg);
        ntick(out, now[DMG_TICK].num(), tick);
    }
    if mask & (1 << EXT_MSG) != 0 {
        out.nstring(now[MSG].str());
        ntick(out, now[MSG_TICK].num(), tick);
    }
    if mask & (1 << EXT_BUBBLE) != 0 {
        out.nint(now[BUBBLE].num());
        ntick(out, now[BUBBLE_TICK].num(), tick);
    }
    if mask & (1 << EXT_FLAGS) != 0 {
        out.uvarint(flags(now));
    }
    if mask & (1 << EXT_AMOUNT) != 0 {
        out.nint(now[AMOUNT].num());
    }
    if mask & (1 << EXT_WORN) != 0 {
        worn(out, now[WORN].str());
    }
}

/// A [`WORN`] token: 0 for none, else the count of its entries plus one and each as three varints.
fn worn(out: &mut Buf, token: Option<&str>) {
    let Some(token) = token else {
        out.uvarint(0);
        return;
    };
    let entries: Vec<&str> = token.split(',').collect();
    out.uvarint(entries.len() as i64 + 1);
    for e in entries {
        for part in e.splitn(3, ':') {
            out.uvarint(part.parse().unwrap_or(-1));
        }
    }
}

fn ntick(out: &mut Buf, t: Option<i64>, tick: i64) {
    out.nint(t.map(|t| tick - t));
}

pub fn direction(dx: i64, dz: i64) -> i32 {
    (0..8).find(|&d| DX[d] == dx && DZ[d] == dz).map_or(-1, |d| d as i32)
}

fn bools(row: &Row) -> i32 {
    if row[IN_COMBAT].is_null() && row[SKULLED].is_null() && row[NOTED].is_null() {
        return 0;
    }
    (if truthy(row, IN_COMBAT) { 1 } else { 0 })
        | (if truthy(row, SKULLED) { 2 } else { 0 })
        | (if truthy(row, NOTED) { 4 } else { 0 })
}

fn truthy(row: &Row, col: usize) -> bool {
    row[col].num().is_some_and(|v| v != 0)
}

pub fn flags(row: &Row) -> i64 {
    row[FLAGS].num().unwrap_or(0)
}

/// An appearance token: 2 the four colours, 3 the twelve sprites and the colours, as varints; 1 and the string else.
fn look(out: &mut Buf, token: Option<&str>) {
    let Some(token) = token else {
        out.uvarint(0);
        return;
    };
    let Some(parts) = look_parts(token) else {
        out.uvarint(1);
        out.nstring(Some(token));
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

fn numbers(s: &str, count: usize) -> Option<Vec<i64>> {
    let parts: Vec<&str> = s.split(',').collect();
    if parts.len() != count {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for p in parts {
        if p.is_empty() || p.len() > 9 || (p.len() > 1 && p.starts_with('0')) || !p.bytes().all(|c| c.is_ascii_digit())
        {
            return None;
        }
        out.push(p.parse().ok()?);
    }
    Some(out)
}
