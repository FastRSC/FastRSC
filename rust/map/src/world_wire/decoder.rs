//! `WorldWire.Decoder`, its `Section` and its `In`: frames read, as `WorldWire.java:1604` reads them.

use super::inflate::{self, Stop};
use super::{
    AMOUNT, BUBBLE, BUBBLE_TICK, Bubble, CHAT_DISTANT, CHAT_FROM_SPEAKER, CHAT_HEARD, CHAT_KIND, CHAT_KINDS,
    CHAT_OVERHEAD, CLASSES, COMBAT, CacheValue, Cell, Chat, ClassDelta, DEFLATED, DETAILS, DETAILS_ALL, DETAILS_BANK,
    DETAILS_CACHE, DETAILS_EQUIPMENT, DETAILS_FATIGUE, DETAILS_INVENTORY, DETAILS_QUESTS, DETAILS_SKILLS, DIR, DMG,
    DMG_TICK, DX, DZ, Details, EXT_AMOUNT, EXT_BOOLS, EXT_BUBBLE, EXT_COMBAT, EXT_DMG, EXT_FLAGS, EXT_ID, EXT_LOOK,
    EXT_MAX_HP, EXT_MSG, EXT_NAME, EXT_WORN, FLAGS, FORMAT, Frame, H_DIR, H_EXT, H_HIT, H_HP, HELLO, HP, Held, Hello,
    ID, IN_COMBAT, KEY, Keys, LOOK, MAX_HELD, MAX_HP, MAX_INFLATED, MAX_WORN, MOBS, MOVE_ABSOLUTE, MSG, MSG_TICK,
    Malformed, Memory, NAME, NOTED, PlayerDetails, Projectile, QuestStage, SKULLED, Skill, TICK, Tick, TickTime, WIDTH,
    WORN, Worn, X, Z,
};
use fastrsc_java::LinkedHashMap;
use std::collections::HashSet;
use std::sync::Arc;

type Pool = LinkedHashMap<i64, Vec<Cell>>;

/// Reads frames, holding each class's rows as the frames left them, since a frame names rows by their rank among them
/// and a step is from where its row stood. A reader of one stream, from its first frame; a hello of another format than
/// [`FORMAT`] is a [`Malformed::UnknownFormat`]. After a frame that does not read, the rows are as far as it got.
pub struct Decoder {
    rows: [Pool; CLASSES.len()],
    keys: [Keys; CLASSES.len()],
    sizes: [i32; MOBS.len() + 2],
}

impl Default for Decoder {
    fn default() -> Decoder {
        Decoder::new()
    }
}

fn class_index(cls: &str) -> usize {
    match CLASSES.iter().position(|c| *c == cls) {
        Some(i) => i,
        None => panic!("no such class: {cls}"),
    }
}

impl Decoder {
    pub fn new() -> Decoder {
        Decoder {
            rows: std::array::from_fn(|_| LinkedHashMap::new()),
            keys: std::array::from_fn(|_| Keys::empty()),
            sizes: [0; MOBS.len() + 2],
        }
    }

    /// Every row of `cls` as the frames left them, by key in the order they came, each [`WIDTH`] columns.
    pub fn rows(&self, cls: &str) -> &LinkedHashMap<i64, Vec<Cell>> {
        &self.rows[class_index(cls)]
    }

    /// The keys of `cls` held, which the next frame's ranks count among.
    pub fn keys(&self, cls: &str) -> &Keys {
        &self.keys[class_index(cls)]
    }

    /// The bytes of the last tick frame's head, of each of the [`MOBS`]' sections in order, and of its chat.
    pub fn sizes(&self) -> [i32; MOBS.len() + 2] {
        self.sizes
    }

    /// Forgets every row, for a reader starting again.
    pub fn reset(&mut self) {
        for pool in &mut self.rows {
            pool.clear();
        }
        self.keys = std::array::from_fn(|_| Keys::empty());
    }

    /// One frame; a [`Malformed`] for one that does not read.
    pub fn decode(&mut self, b: &[u8]) -> Result<Frame, Malformed> {
        if b.first() == Some(&DEFLATED) {
            let inner = Decoder::inflate(&b[1..])?;
            if inner.first() == Some(&DEFLATED) {
                return Err(Malformed::new("a deflated frame inside a deflated frame"));
            }
            return self.decode(&inner);
        }
        let mut input = In::new(b);
        self.sizes = [0; MOBS.len() + 2];
        let kind = input.u8()?;
        let f = match kind {
            HELLO => Frame::Hello(Decoder::hello(&mut input)?),
            TICK => Frame::Tick(self.tick(&mut input)?),
            DETAILS => Frame::Details(Decoder::details(&mut input)?),
            _ => return Err(Malformed::new(format!("no such frame kind: {kind}"))),
        };
        if input.at != input.end {
            return Err(Malformed::new(format!("{} bytes after the frame", input.end - input.at)));
        }
        Ok(f)
    }

    /// The frame raw-deflated in `b`, as `java.util.zip.Inflater` inflates it into a buffer of four times the input,
    /// at least 256 bytes, doubled up to [`MAX_INFLATED`] as it fills: past both bounds, or with input left and the
    /// output that full, the frame is too big (`WorldWire.java:1672`). A call to the inflater that writes nothing and
    /// leaves no input is a stream cut short, though the stream ended in it, as Java asks before it asks whether the
    /// stream ended (`WorldWire.java:1686`): one that inflates to nothing and ends in its last byte.
    fn inflate(b: &[u8]) -> Result<Vec<u8>, Malformed> {
        let first = 256i32.max((b.len() as i32).wrapping_mul(4)) as usize;
        let limit = if first >= MAX_INFLATED { first } else { MAX_INFLATED };
        let past = || Malformed::new(format!("a deflated frame past {MAX_INFLATED} bytes"));
        match inflate::inflate(b, limit) {
            Ok((out, all)) if out.is_empty() && all => Err(Malformed::new("a deflated frame cut short")),
            Ok((out, _)) => Ok(out),
            Err((Stop::Data(why), _)) => Err(Malformed::new(format!("a deflated frame that does not inflate: {why}"))),
            Err((Stop::Input, n)) if n < limit => Err(Malformed::new("a deflated frame cut short")),
            Err(_) => Err(past()),
        }
    }

    fn hello(input: &mut In<'_>) -> Result<Hello, Malformed> {
        let f = input.uvarint()?;
        if f != i64::from(FORMAT) {
            return Err(Malformed::UnknownFormat(f));
        }
        let world = input.uvarint()? as i32;
        let mut table = Vec::new();
        let realm = input.nstring(&mut table)?;
        let name = input.nstring(&mut table)?;
        let interval = input.uvarint()? as i32;
        let tick_ms = input.uvarint()?.min(i64::from(i32::MAX)) as i32;
        Ok(Hello { world, realm: realm.map(|s| s.to_string()), name: name.map(|s| s.to_string()), interval, tick_ms })
    }

    fn details(input: &mut In<'_>) -> Result<Details, Malformed> {
        let tick = input.uvarint()?;
        let n = input.count()?;
        let mut players = Vec::with_capacity(n);
        for _ in 0..n {
            let key = input.uvarint()?;
            let Some(name) = input.nstring(&mut Vec::new())? else {
                players.push(PlayerDetails::of_held(key, None, Some(Vec::new()), Some(Vec::new())));
                continue;
            };
            let parts = input.uvarint()?;
            if parts > i64::from(DETAILS_ALL) {
                return Err(Malformed::new(format!("details parts {parts}")));
            }
            let has = |bit: i32| parts & i64::from(bit) != 0;
            let inventory = if has(DETAILS_INVENTORY) { Some(Decoder::held(input)?) } else { None };
            let bank = if has(DETAILS_BANK) { Some(Decoder::held(input)?) } else { None };
            let skills = if has(DETAILS_SKILLS) { Some(Decoder::skills(input)?) } else { None };
            let quests = if has(DETAILS_QUESTS) { Some(Decoder::quests(input)?) } else { None };
            let cache = if has(DETAILS_CACHE) { Some(Decoder::cache(input)?) } else { None };
            let fatigue = if has(DETAILS_FATIGUE) { Some(input.uvarint()?) } else { None };
            let equipment = if has(DETAILS_EQUIPMENT) { Some(Decoder::equipment(input)?) } else { None };
            players.push(PlayerDetails {
                key,
                name: Some(name.to_string()),
                inventory,
                bank,
                skills,
                quests,
                cache,
                fatigue,
                equipment,
            });
        }
        Ok(Details { tick, players })
    }

    fn entries(input: &mut In<'_>, what: &str) -> Result<usize, Malformed> {
        let n = input.count()?;
        if n > MAX_HELD {
            return Err(Malformed::new(format!("{n} {what}")));
        }
        Ok(n)
    }

    fn held(input: &mut In<'_>) -> Result<Vec<Held>, Malformed> {
        let n = Decoder::entries(input, "stacks held")?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(Held { id: input.uvarint()?, amount: input.uvarint()?, bits: input.uvarint()? });
        }
        Ok(out)
    }

    fn skills(input: &mut In<'_>) -> Result<Vec<Skill>, Malformed> {
        let n = Decoder::entries(input, "skills")?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(Skill { current: input.uvarint()?, max: input.uvarint()?, xp: input.uvarint()? });
        }
        Ok(out)
    }

    fn quests(input: &mut In<'_>) -> Result<Vec<QuestStage>, Malformed> {
        let n = Decoder::entries(input, "quests")?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let id = input.uvarint()?;
            out.push(QuestStage { id, stage: Decoder::number(input)? });
        }
        Ok(out)
    }

    fn cache(input: &mut In<'_>) -> Result<Vec<(String, CacheValue)>, Malformed> {
        let n = Decoder::entries(input, "cache entries")?;
        let mut out = Vec::with_capacity(n);
        let mut keys = HashSet::with_capacity(n);
        for _ in 0..n {
            let Some(key) = input.nstring(&mut Vec::new())? else {
                return Err(Malformed::new("a cache entry without a key"));
            };
            let kind = input.uvarint()?;
            let value = match kind {
                0 => {
                    let v = Decoder::number(input)?;
                    if v != i64::from(v as i32) {
                        return Err(Malformed::new(format!("an int cache value {v}")));
                    }
                    CacheValue::Int(v as i32)
                }
                1 => match input.nstring(&mut Vec::new())? {
                    Some(v) => CacheValue::Str(v.to_string()),
                    None => return Err(Malformed::new("a null string cache value")),
                },
                2 => {
                    let v = input.uvarint()?;
                    if v > 1 {
                        return Err(Malformed::new(format!("a boolean cache value {v}")));
                    }
                    CacheValue::Bool(v == 1)
                }
                3 => {
                    let mut v: i64 = 0;
                    for _ in 0..8 {
                        v = v << 8 | i64::from(input.u8()?);
                    }
                    CacheValue::Long(v)
                }
                _ => return Err(Malformed::new(format!("a cache value of kind {kind}"))),
            };
            if !keys.insert(Arc::clone(&key)) {
                return Err(Malformed::new(format!("the cache key {key} twice")));
            }
            out.push((key.to_string(), value));
        }
        Ok(out)
    }

    fn equipment(input: &mut In<'_>) -> Result<Vec<Worn>, Malformed> {
        let n = Decoder::entries(input, "items worn")?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(Worn {
                slot: input.uvarint()?,
                id: input.uvarint()?,
                amount: input.uvarint()?,
                bits: input.uvarint()?,
            });
        }
        Ok(out)
    }

    /// A nullable number that may not be null.
    fn number(input: &mut In<'_>) -> Result<i64, Malformed> {
        input.nint()?.ok_or_else(|| Malformed::new("a null number"))
    }

    fn tick(&mut self, input: &mut In<'_>) -> Result<Tick, Malformed> {
        let flags = input.u8()?;
        let full = flags & 1 != 0;
        let tick = input.uvarint()?;
        let mut sections: Vec<Section> = Vec::with_capacity(CLASSES.len());
        let mut at = input.at;
        self.sizes[0] = (at - input.start) as i32;
        for i in 0..MOBS.len() {
            if full {
                self.rows[i].clear();
                self.keys[i] = Keys::empty();
            }
            sections.push(Decoder::section(input, &mut self.rows[i], self.keys[i].clone(), tick, false)?);
            self.sizes[i + 1] = (input.at - at) as i32;
            at = input.at;
        }
        let chat = Decoder::chat(input, &mut self.rows[0], &mut sections[0], tick)?;
        self.sizes[MOBS.len() + 1] = (input.at - at) as i32;
        let bubbles = Decoder::bubbles(input)?;
        let projectiles = Decoder::projectiles(input)?;
        let ticks = Decoder::ticks(input, tick)?;
        let memory = Decoder::memory(input, tick)?;
        for i in MOBS.len()..CLASSES.len() {
            if full {
                self.rows[i].clear();
                self.keys[i] = Keys::empty();
            }
            sections.push(Decoder::section(input, &mut self.rows[i], self.keys[i].clone(), tick, true)?);
        }
        let mut classes = Vec::with_capacity(CLASSES.len());
        for (i, sec) in sections.iter().enumerate() {
            classes.push((CLASSES[i], sec.delta(&self.rows[i])));
            self.keys[i] = sec.held.with(&sec.gone_sorted(), &sec.full_keys);
        }
        Ok(Tick { tick, full, classes, chat, bubbles, ticks, memory, projectiles })
    }

    fn ticks(input: &mut In<'_>, frame_tick: i64) -> Result<Vec<TickTime>, Malformed> {
        let n = input.count()?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let at = frame_tick.wrapping_sub(input.uvarint()?);
            let micros = input.uvarint()?;
            let late = input.uvarint()?;
            let kib = input.uvarint()? - 1;
            let players = input.uvarint()? - 1;
            if at < 0 {
                return Err(Malformed::new("a tick timed before tick 0"));
            }
            out.push(TickTime { tick: at, micros, late_micros: late, allocated_kib: kib, players });
        }
        Ok(out)
    }

    fn memory(input: &mut In<'_>, frame_tick: i64) -> Result<Vec<Memory>, Malformed> {
        let n = input.count()?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let at = frame_tick.wrapping_sub(input.uvarint()?);
            let m = Memory {
                tick: at,
                used_kib: input.uvarint()?,
                committed_kib: input.uvarint()?,
                collections: input.uvarint()?,
                paused_ms: input.uvarint()?,
                last_pause_ms: input.uvarint()? - 1,
            };
            if at < 0 {
                return Err(Malformed::new("memory read before tick 0"));
            }
            out.push(m);
        }
        Ok(out)
    }

    fn bubbles(input: &mut In<'_>) -> Result<Vec<Bubble>, Malformed> {
        let n = input.count()?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(Bubble {
                x: input.uvarint()?,
                z: input.uvarint()?,
                kind: input.uvarint()?,
                flags: input.uvarint()?,
                about_x: input.uvarint()?,
                about_z: input.uvarint()?,
            });
        }
        Ok(out)
    }

    fn projectiles(input: &mut In<'_>) -> Result<Vec<Projectile>, Malformed> {
        let n = input.count()?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let kinds = input.uvarint()?;
            out.push(Projectile {
                from_npc: kinds & 1 != 0,
                from: input.uvarint()?,
                to_npc: kinds & 2 != 0,
                to: input.uvarint()?,
                type_: input.uvarint()?,
            });
        }
        Ok(out)
    }

    /// A section ranked among `held`, its ids nullable numbers when `nint_ids`.
    fn section(
        input: &mut In<'_>,
        pool: &mut Pool,
        held: Keys,
        tick: i64,
        nint_ids: bool,
    ) -> Result<Section, Malformed> {
        let mut sec = Section::new(held);
        let mut table = Vec::new();
        let n = input.count()?;
        let mut r: i64 = -1;
        for _ in 0..n {
            r = input.next_key(r)?;
            sec.gone(pool, r)?;
        }
        Decoder::full_records(input, pool, &mut sec, tick, &mut table, nint_ids)?;
        let v = input.uvarint()?;
        let steps = (v as u64 >> 1) as i64;
        let held = sec.held.size();
        if steps > held as i64 {
            return Err(Malformed::new(format!("{steps} steps of {held} rows")));
        }
        let mut ranks = vec![0i32; steps as usize];
        if v & 1 != 0 {
            let bytes = (held + 7) >> 3;
            if bytes > input.end - input.at {
                return Err(Malformed::new(format!("a bitmap of {bytes} bytes in {}", input.end - input.at)));
            }
            let mut s = 0;
            for j in 0..bytes {
                let mut bits = u32::from(input.b[input.at + j]);
                while bits != 0 {
                    let rank = j * 8 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    if s == ranks.len() || rank >= held {
                        return Err(Malformed::new(format!("a bitmap of more steps than {steps}")));
                    }
                    ranks[s] = rank as i32;
                    s += 1;
                }
            }
            if s != ranks.len() {
                return Err(Malformed::new(format!("a bitmap of {s} steps, not {steps}")));
            }
            input.at += bytes;
        } else {
            r = -1;
            for rank in ranks.iter_mut() {
                r = input.next_key(r)?;
                *rank = r as i32;
            }
        }
        let mut bits: u32 = 0;
        let mut have = 0;
        for &rank in &ranks {
            if have < 3 {
                bits |= u32::from(input.u8()?) << have;
                have += 8;
            }
            sec.step(pool, i64::from(rank), (bits & 7) as usize)?;
            bits >>= 3;
            have -= 3;
        }
        let n = input.count()?;
        r = -1;
        for _ in 0..n {
            r = input.next_key(r)?;
            let key = sec.patch(pool, r)?;
            input.record(pool.get_mut(&key).expect("a row held"), tick, &mut table, nint_ids)?;
        }
        Ok(sec)
    }

    fn full_records(
        input: &mut In<'_>,
        pool: &mut Pool,
        sec: &mut Section,
        tick: i64,
        table: &mut Vec<Arc<str>>,
        nint_ids: bool,
    ) -> Result<(), Malformed> {
        let n = input.count()?;
        let mut key: i64 = -1;
        for _ in 0..n {
            key = input.next_key(key)?;
            let mut row = vec![Cell::Null; WIDTH];
            row[KEY] = Cell::Long(key);
            row[ID] =
                if nint_ids { input.nint()?.map_or(Cell::Null, Cell::Long) } else { Cell::Long(input.uvarint()?) };
            input.record(&mut row, tick, table, nint_ids)?;
            if row[X].is_null() || row[Z].is_null() {
                return Err(Malformed::new(format!("a full record of {key} without a place")));
            }
            sec.full(pool, key, row)?;
        }
        Ok(())
    }

    fn chat(input: &mut In<'_>, pool: &mut Pool, players: &mut Section, tick: i64) -> Result<Vec<Chat>, Malformed> {
        let lines = input.count()?;
        let mut chat = Vec::with_capacity(lines);
        if lines == 0 {
            return Ok(chat);
        }
        let mut seq = input.uvarint()?;
        let at = if seq > 0 { input.uvarint()? } else { 0 };
        let mut table = Vec::new();
        for i in 0..lines {
            let head = i32::from(input.u8()?);
            if head >> 6 != 0 {
                return Err(Malformed::new(format!("no such chat head: {head}")));
            }
            if seq > 0 && i > 0 {
                seq = input.next_key(seq)?;
            }
            let mut from = if head & CHAT_FROM_SPEAKER != 0 { None } else { input.nstring(&mut table)? };
            let index = input.nint()?;
            let to = input.nstring(&mut table)?;
            let text = input.nstring(&mut table)?;
            let mut heard = Vec::new();
            if head & CHAT_HEARD != 0 {
                let mut last: i64 = 0;
                for _ in 0..input.count()? {
                    let gap = input.uvarint()?;
                    if (gap == 0 && !heard.is_empty()) || last.wrapping_add(gap) < last {
                        return Err(Malformed::new("the players a line was sent to out of order"));
                    }
                    last = last.wrapping_add(gap);
                    heard.push(last);
                }
            }
            if head & (CHAT_FROM_SPEAKER | CHAT_OVERHEAD) != 0 {
                let Some(row) = index.and_then(|k| pool.peek(&k)) else {
                    let index = index.map_or("null".to_string(), |k| k.to_string());
                    return Err(Malformed::new(format!("a line of a speaker the reader has not: {index}")));
                };
                if head & CHAT_FROM_SPEAKER != 0 {
                    from = row[NAME].as_str().map(Arc::from);
                }
                if head & CHAT_OVERHEAD != 0 {
                    let key = index.expect("a speaker");
                    players.touched(pool, key);
                    let said = pool.get_mut(&key).expect("a row held");
                    said[MSG] = text.clone().map_or(Cell::Null, Cell::Str);
                    said[MSG_TICK] = Cell::Long(tick);
                }
            }
            chat.push(Chat {
                kind: CHAT_KINDS[(head & CHAT_KIND) as usize].to_string(),
                from: from.map_or(String::new(), |s| s.to_string()),
                index: index.unwrap_or(-1),
                to: to.map(|s| s.to_string()),
                text: text.map_or(String::new(), |s| s.to_string()),
                seq,
                at,
                distant: head & CHAT_DISTANT != 0,
                heard,
            });
        }
        Ok(chat)
    }
}

/// One class's section as it is read: what each row held before the frame became (gone, replaced by a full record, or
/// patched), the keys of the full records, and the rows patched as they were.
struct Section {
    held: Keys,
    state: Vec<u8>,
    was: Vec<Option<Vec<Cell>>>,
    full_keys: Vec<i64>,
    /// Each stepped row's facing before its step, by rank; made at the section's first step.
    was_dir: Option<Vec<Cell>>,
    gone: usize,
}

impl Section {
    const GONE: u8 = 1;
    const FULL: u8 = 2;
    const PATCHED: u8 = 3;
    /// A step's state: this, plus its direction.
    const STEPPED: u8 = 16;

    fn new(held: Keys) -> Section {
        let n = held.size();
        Section { held, state: vec![0; n], was: vec![None; n], full_keys: Vec::new(), was_dir: None, gone: 0 }
    }

    /// Rank `r` of a row not yet in the section. A step's rank is a gap's sum cut to Java's `int`, which may be
    /// negative: Java's array index then fails, which its decoder reads as a frame that ends early
    /// (`WorldWire.java:1663`).
    fn checked(&self, r: i64) -> Result<usize, Malformed> {
        let held = self.held.size();
        if r >= held as i64 {
            return Err(Malformed::new(format!("rank {r} of {held} rows")));
        }
        if r < 0 {
            return Err(Malformed::new("the frame ends early"));
        }
        let rank = r as usize;
        if self.state[rank] != 0 {
            return Err(Malformed::new(format!("a row twice in a section: {}", self.held.key(rank))));
        }
        Ok(rank)
    }

    fn gone(&mut self, pool: &mut Pool, r: i64) -> Result<(), Malformed> {
        let rank = self.checked(r)?;
        self.state[rank] = Section::GONE;
        self.gone += 1;
        pool.remove(&self.held.key(rank));
        Ok(())
    }

    fn full(&mut self, pool: &mut Pool, key: i64, row: Vec<Cell>) -> Result<(), Malformed> {
        if let Some(r) = self.held.rank(key) {
            let rank = self.checked(r as i64)?;
            self.state[rank] = Section::FULL;
        }
        self.full_keys.push(key);
        pool.put(key, row);
        Ok(())
    }

    /// The key of the row of rank `r`, to be patched in place, a copy of what it was kept.
    fn patch(&mut self, pool: &mut Pool, r: i64) -> Result<i64, Malformed> {
        let rank = self.checked(r)?;
        self.state[rank] = Section::PATCHED;
        let key = self.held.key(rank);
        self.was[rank] = Some(pool.peek(&key).expect("a row held").clone());
        Ok(key)
    }

    /// A step of the row of rank `r` in direction `d`, made in place: its patch is the step's columns.
    fn step(&mut self, pool: &mut Pool, r: i64, d: usize) -> Result<(), Malformed> {
        let rank = self.checked(r)?;
        let row = pool.get_mut(&self.held.key(rank)).expect("a row held");
        let (Cell::Long(x), Cell::Long(z)) = (&row[X], &row[Z]) else {
            return Err(Malformed::new("a step of a row without a place"));
        };
        let (x, z) = (*x, *z);
        let n = self.state.len();
        self.was_dir.get_or_insert_with(|| vec![Cell::Null; n])[rank] = row[DIR].clone();
        row[X] = Cell::Long(x.wrapping_add(DX[d]));
        row[Z] = Cell::Long(z.wrapping_add(DZ[d]));
        row[DIR] = Cell::Long(d as i64);
        self.state[rank] = Section::STEPPED | d as u8;
        Ok(())
    }

    /// The row of `key`, which the reader holds now, made ready to be changed in place after its section was read.
    fn touched(&mut self, pool: &mut Pool, key: i64) {
        match self.held.rank(key) {
            Some(r) if self.state[r] == 0 => {
                self.patch(pool, r as i64).expect("a row untouched");
            }
            Some(r) if self.state[r] >= Section::STEPPED => {
                let d = (self.state[r] & 7) as usize;
                let row = pool.peek(&key).expect("a row held");
                let mut before = row.clone();
                let (Cell::Long(x), Cell::Long(z)) = (&row[X], &row[Z]) else {
                    unreachable!("a stepped row has a place");
                };
                before[X] = Cell::Long(x.wrapping_sub(DX[d]));
                before[Z] = Cell::Long(z.wrapping_sub(DZ[d]));
                before[DIR] = self.was_dir.as_ref().expect("a step")[r].clone();
                self.was[r] = Some(before);
                self.state[r] = Section::PATCHED;
            }
            _ => {}
        }
    }

    fn gone_sorted(&self) -> Vec<i64> {
        let mut out = Vec::with_capacity(self.gone);
        for (r, &s) in self.state.iter().enumerate() {
            if s == Section::GONE {
                out.push(self.held.key(r));
            }
        }
        out
    }

    /// The section as a [`ClassDelta`], its rows as `pool` holds them now.
    fn delta(&self, pool: &Pool) -> ClassDelta {
        let mut r = Vec::with_capacity(self.gone);
        let mut p = Vec::new();
        for (rank, &s) in self.state.iter().enumerate() {
            if s == Section::GONE {
                r.push(self.held.key(rank));
            } else if s >= Section::STEPPED {
                let d = (s & 7) as usize;
                let row = pool.peek(&self.held.key(rank)).expect("a row held");
                let mut patch = Vec::with_capacity(7);
                patch.push(Cell::Long(self.held.key(rank)));
                if DX[d] != 0 {
                    patch.push(Cell::Long(X as i64));
                    patch.push(row[X].clone());
                }
                if DZ[d] != 0 {
                    patch.push(Cell::Long(Z as i64));
                    patch.push(row[Z].clone());
                }
                if self.was_dir.as_ref().expect("a step")[rank] != Cell::Long(d as i64) {
                    patch.push(Cell::Long(DIR as i64));
                    patch.push(Cell::Long(d as i64));
                }
                p.push(patch);
            } else if s == Section::PATCHED {
                let key = self.held.key(rank);
                let before = self.was[rank].as_ref().expect("a row patched");
                let row = pool.peek(&key).expect("a row held");
                let mut patch = vec![Cell::Long(key)];
                for c in 1..WIDTH {
                    if before[c] != row[c] {
                        patch.push(Cell::Long(c as i64));
                        patch.push(row[c].clone());
                    }
                }
                if patch.len() > 1 {
                    p.push(patch);
                }
            }
        }
        let u = self.full_keys.iter().map(|key| cut(pool.peek(key).expect("a row held"))).collect();
        ClassDelta { u, p, r }
    }
}

/// The row without its trailing nulls; its key column kept.
fn cut(row: &[Cell]) -> Vec<Cell> {
    let mut last = row.len() - 1;
    while last > 0 && row[last].is_null() {
        last -= 1;
    }
    row[..=last].to_vec()
}

/// A frame being read.
struct In<'b> {
    b: &'b [u8],
    start: usize,
    at: usize,
    end: usize,
}

impl<'b> In<'b> {
    fn new(b: &'b [u8]) -> In<'b> {
        In { b, start: 0, at: 0, end: b.len() }
    }

    fn u8(&mut self) -> Result<u8, Malformed> {
        if self.at >= self.end {
            return Err(Malformed::new("the frame ends early"));
        }
        self.at += 1;
        Ok(self.b[self.at - 1])
    }

    /// An unsigned LEB128 of at most ten bytes, whose bits past the 64th are dropped, as Java's `long` shift drops them.
    fn uvarint(&mut self) -> Result<i64, Malformed> {
        let mut v: i64 = 0;
        let mut shift = 0;
        while shift < 64 {
            let c = self.u8()?;
            v |= i64::from(c & 0x7F) << shift;
            if c & 0x80 == 0 {
                if v < 0 {
                    return Err(Malformed::new("a varint past 2^63"));
                }
                return Ok(v);
            }
            shift += 7;
        }
        Err(Malformed::new("a varint of more than ten bytes"))
    }

    fn count(&mut self) -> Result<usize, Malformed> {
        let n = self.uvarint()?;
        let left = self.end - self.at;
        if n > left as i64 {
            return Err(Malformed::new(format!("a count of {n} in {left} bytes")));
        }
        Ok(n as usize)
    }

    fn next_key(&mut self, last: i64) -> Result<i64, Malformed> {
        let k = last.wrapping_add(1).wrapping_add(self.uvarint()?);
        if k < 0 {
            return Err(Malformed::new("a key past 2^63"));
        }
        Ok(k)
    }

    fn nint(&mut self) -> Result<Option<i64>, Malformed> {
        let v = self.uvarint()?;
        if v == 0 {
            return Ok(None);
        }
        let v = v - 1;
        Ok(Some(((v as u64 >> 1) as i64) ^ -(v & 1)))
    }

    fn ntick(&mut self, frame_tick: i64) -> Result<Option<i64>, Malformed> {
        Ok(self.nint()?.map(|age| frame_tick.wrapping_sub(age)))
    }

    /// A nullable string, its bytes read as `new String(bytes, UTF_8)` reads them.
    fn nstring(&mut self, table: &mut Vec<Arc<str>>) -> Result<Option<Arc<str>>, Malformed> {
        let v = self.uvarint()?;
        if v == 0 {
            return Ok(None);
        }
        if v & 1 != 0 {
            let i = (v - 1) / 2;
            if i >= table.len() as i64 {
                return Err(Malformed::new(format!("string {i} of {}", table.len())));
            }
            return Ok(Some(Arc::clone(&table[i as usize])));
        }
        let len = v / 2 - 1;
        let left = self.end - self.at;
        if len > left as i64 {
            return Err(Malformed::new(format!("a string of {len} in {left} bytes")));
        }
        let len = len as usize;
        let s: Arc<str> = Arc::from(fastrsc_java::string::decode_utf8(&self.b[self.at..self.at + len]));
        self.at += len;
        table.push(Arc::clone(&s));
        Ok(Some(s))
    }

    fn record(
        &mut self,
        row: &mut [Cell],
        tick: i64,
        table: &mut Vec<Arc<str>>,
        nint_ids: bool,
    ) -> Result<(), Malformed> {
        let head = i32::from(self.u8()?);
        let motion = head & 0xF;
        if (1..=8).contains(&motion) {
            let (Cell::Long(x), Cell::Long(z)) = (&row[X], &row[Z]) else {
                return Err(Malformed::new("a step of a row without a place"));
            };
            let d = (motion - 1) as usize;
            let (x, z) = (*x, *z);
            row[X] = Cell::Long(x.wrapping_add(DX[d]));
            row[Z] = Cell::Long(z.wrapping_add(DZ[d]));
            row[DIR] = Cell::Long(d as i64);
        } else if motion == MOVE_ABSOLUTE {
            row[X] = Cell::Long(self.uvarint()?);
            row[Z] = Cell::Long(self.uvarint()?);
        } else if motion != 0 {
            return Err(Malformed::new(format!("no such motion: {motion}")));
        }
        let long = |v: Option<i64>| v.map_or(Cell::Null, Cell::Long);
        if head & H_DIR != 0 {
            row[DIR] = long(self.nint()?);
        }
        if head & H_HP != 0 {
            row[HP] = long(self.nint()?);
        }
        if head & H_HIT != 0 {
            row[DMG] = long(self.nint()?);
            row[DMG_TICK] = Cell::Long(tick);
        }
        if head & H_EXT == 0 {
            return Ok(());
        }
        let mask = self.uvarint()?;
        if mask >> (EXT_WORN + 1) != 0 {
            return Err(Malformed::new(format!("no such column in mask {mask:b}")));
        }
        let has = |bit: u32| mask & (1 << bit) != 0;
        if has(EXT_ID) {
            row[ID] = if nint_ids { long(self.nint()?) } else { Cell::Long(self.uvarint()?) };
        }
        if has(EXT_NAME) {
            row[NAME] = self.nstring(table)?.map_or(Cell::Null, Cell::Str);
        }
        if has(EXT_BOOLS) {
            let bits = self.u8()?;
            let flag = |b: u8| if bits & b != 0 { Cell::Long(1) } else { Cell::Null };
            row[IN_COMBAT] = flag(1);
            row[SKULLED] = flag(2);
            row[NOTED] = flag(4);
        }
        if has(EXT_MAX_HP) {
            row[MAX_HP] = long(self.nint()?);
        }
        if has(EXT_COMBAT) {
            row[COMBAT] = long(self.nint()?);
        }
        if has(EXT_LOOK) {
            row[LOOK] = self.look(table)?.map_or(Cell::Null, Cell::Str);
        }
        if has(EXT_DMG) {
            row[DMG] = long(self.nint()?);
            row[DMG_TICK] = long(self.ntick(tick)?);
        }
        if has(EXT_MSG) {
            row[MSG] = self.nstring(table)?.map_or(Cell::Null, Cell::Str);
            row[MSG_TICK] = long(self.ntick(tick)?);
        }
        if has(EXT_BUBBLE) {
            row[BUBBLE] = long(self.nint()?);
            row[BUBBLE_TICK] = long(self.ntick(tick)?);
        }
        if has(EXT_FLAGS) {
            let f = self.uvarint()?;
            row[FLAGS] = if f == 0 { Cell::Null } else { Cell::Long(f) };
        }
        if has(EXT_AMOUNT) {
            row[AMOUNT] = long(self.nint()?);
        }
        if has(EXT_WORN) {
            row[WORN] = self.worn()?.map_or(Cell::Null, |s| Cell::Str(Arc::from(s)));
        }
        Ok(())
    }

    fn worn(&mut self) -> Result<Option<String>, Malformed> {
        let n = self.uvarint()? - 1;
        if n < 0 {
            return Ok(None);
        }
        if n > MAX_WORN {
            return Err(Malformed::new(format!("worn items: {n}")));
        }
        let mut sb = String::new();
        for i in 0..n {
            if i > 0 {
                sb.push(',');
            }
            let (slot, id, amount) = (self.uvarint()?, self.uvarint()?, self.uvarint()?);
            sb.push_str(&format!("{slot}:{id}:{amount}"));
        }
        Ok(Some(sb))
    }

    fn look(&mut self, table: &mut Vec<Arc<str>>) -> Result<Option<Arc<str>>, Malformed> {
        let tag = self.uvarint()?;
        if tag == 0 {
            return Ok(None);
        }
        if tag == 1 {
            return self.nstring(table);
        }
        if tag != 2 && tag != 3 {
            return Err(Malformed::new(format!("no such appearance tag: {tag}")));
        }
        let mut s = String::with_capacity(48);
        if tag == 3 {
            for i in 0..12 {
                let v = self.uvarint()?;
                s.push_str(&format!("{}{v}", if i == 0 { "" } else { "," }));
            }
        }
        s.push('|');
        for i in 0..4 {
            let v = self.uvarint()?;
            s.push_str(&format!("{}{v}", if i == 0 { "" } else { "," }));
        }
        Ok(Some(Arc::from(s)))
    }
}
