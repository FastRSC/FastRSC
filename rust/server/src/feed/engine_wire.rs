//! The world feed's second encoding, for the hosted engine (docs/hosted-engine.md §6, `EngineWire`): each sample the
//! recorder takes ([`super::FeedRecorder`]) written as the WORLD section of the world's TICK frame. A sample gives a
//! delta against the sample before; a full one a snapshot as well, for the links that wait for one, its delta's gone
//! things those it no longer holds. It runs on the game thread as the sample is handed over, so the section goes in the
//! tick's own frame. It keeps what it last wrote of each player, NPC, ground item and place, and writes only what
//! changed. It reads the sample alone.
//! A deliberate deviation (design §2, D-hosted-engine).

use super::feed_tick::{self as ft, ChatKind, FeedTick, ItemRow, NpcRow, PlayerRow};
use crate::model::mob::NO_DAMAGE;
use crate::net::engine_frames::Out;
use std::collections::{HashMap, HashSet};

/// The section's kinds.
pub const NONE: i32 = 0;
pub const DELTA: i32 = 1;
pub const SNAPSHOT: i32 = 2;

/// A player's or an NPC's parts: new at its index (every part but the events follows), its tile, sprite, state, hits,
/// last move; and this tick's events, which hold for its tick alone: its chat line, the damage it took.
pub const NEW: i32 = 1;
pub const TILE: i32 = 2;
pub const SPRITE: i32 = 4;
pub const STATE: i32 = 8;
pub const HITS: i32 = 16;
pub const MOVE: i32 = 32;
pub const LINE: i32 = 64;
pub const DAMAGE: i32 = 128;
pub const ALL: i32 = NEW | TILE | SPRITE | STATE | HITS | MOVE;

/// A mob's state flags.
pub const IN_COMBAT: i32 = 1;
pub const SKULLED: i32 = 2;
/// A player made invisible (`invisible` in its cache), which those of a higher group do not see.
pub const INVISIBLE: i32 = 4;
pub const TELEPORTING: i32 = 8;
pub const RESPAWNING: i32 = 16;
/// A player's: it took a step this tick; it shares its party's loot; it is not logged in.
pub const MOVED: i32 = 16;
pub const SHARES_LOOT: i32 = 32;
pub const LOGGED_OUT: i32 = 64;
/// A player's events of its tick, among its state flags, which carry them in a tick that has them whether its state
/// changed or not: its hits sent to those who see it apart from a hit (a party member's restore), its appearance sent to
/// those who hold it, its action bubble, its projectile: what puts it in its viewers' player updates.
pub const HITS_SHOWN: i32 = 128;
pub const LOOK_SENT: i32 = 256;
pub const BUBBLED: i32 = 512;
pub const SHOT: i32 = 1024;

/// A chat line's flags: muted, said by a plugin, said to a player or to an NPC (an index follows), from Tutorial
/// Island.
pub const LINE_MUTED: i32 = 1;
pub const LINE_PLUGIN: i32 = 2;
pub const LINE_TO_PLAYER: i32 = 4;
pub const LINE_TO_NPC: i32 = 8;
pub const LINE_TUTORIAL: i32 = 16;

/// A ground item's flags, each of [`OWNED`] to [`PUBLIC_LATER`] with its u64 after the item's fields.
pub const NOTED: i32 = 1;
pub const OWNED: i32 = 2;
pub const KILLER: i32 = 4;
pub const KILLED_BY: i32 = 8;
/// An owned one every player sees from the game time that follows; without it or [`OWNER_ONLY`], at once.
pub const PUBLIC_LATER: i32 = 16;
/// Its id is only ever its owner's to see: members' on a free world, or untradable (`ViewUpdater.itemOwnerOnly`).
pub const OWNER_ONLY: i32 = 32;

/// The chat kinds.
pub const CHAT_PUBLIC: i32 = 0;
pub const CHAT_PRIVATE: i32 = 1;
pub const CHAT_CLAN: i32 = 2;
pub const CHAT_GLOBAL: i32 = 3;

/// A mob's fields as written: x, y, sprite, state (flags, and a player's group and iron man mode above them), hits
/// (packed), a player's party, its opponent, a player's appearance's bytes.
const W: usize = 8;

/// What was last written of each player and NPC by index.
#[derive(Default)]
struct Mobs {
    has: Vec<bool>,
    last: Vec<i32>,
    r#move: Vec<i64>,
    seen: Vec<i32>,
}

impl Mobs {
    fn new() -> Mobs {
        Mobs { has: vec![false; 64], last: vec![0; 64 * W], r#move: vec![0; 64], seen: vec![0; 64] }
    }

    fn fit(&mut self, i: usize) {
        if i >= self.has.len() {
            let n = (i + 1).max(self.has.len() * 2);
            self.has.resize(n, false);
            self.last.resize(n * W, 0);
            self.r#move.resize(n, 0);
            self.seen.resize(n, 0);
        }
    }
}

/// The world feed's encoding for the hosted engine: the last sample's delta and snapshot, and what was last written
/// of the world.
pub struct EngineWire {
    players: Mobs,
    npcs: Mobs,
    /// By key: id, x, y, amount, flags, spawned, owner, killer, killed by, public from.
    items: HashMap<i32, [i64; 10]>,
    /// By [`place_key`]: the object there now and the one booted there.
    places: HashMap<i64, [i64; 2]>,
    generation: i32,
    delta: Out,
    snapshot: Out,
    /// A list's records while they are counted.
    rec: Out,
    has_delta: bool,
    has_snapshot: bool,
    /// Whether the samples' chat is written: a bot on a link cares about it.
    chat: bool,
    last_tick: i64,
    samples: i64,
    delta_bytes: i64,
    snapshot_bytes: i64,
    nanos: i64,
    last_nanos: i64,
    f: [i32; W],
    /// The host's monotonic clock in ns, which times the samples; none times nothing.
    clock: Option<Box<dyn Fn() -> i64>>,
}

impl Default for EngineWire {
    fn default() -> EngineWire {
        EngineWire::new()
    }
}

impl EngineWire {
    pub fn new() -> EngineWire {
        EngineWire {
            players: Mobs::new(),
            npcs: Mobs::new(),
            items: HashMap::new(),
            places: HashMap::new(),
            generation: 0,
            delta: Out::with_capacity(4096),
            snapshot: Out::with_capacity(4096),
            rec: Out::with_capacity(4096),
            has_delta: false,
            has_snapshot: false,
            chat: true,
            last_tick: -1,
            samples: 0,
            delta_bytes: 0,
            snapshot_bytes: 0,
            nanos: 0,
            last_nanos: 0,
            f: [0; W],
            clock: None,
        }
    }

    /// The host's monotonic clock in ns, which times each sample from now on ([`EngineWire::nanos`]).
    pub fn clock(&mut self, nanos: Box<dyn Fn() -> i64>) {
        self.clock = Some(nanos);
    }

    /// Whether the next samples' chat lines are written, or none: no link's bot cares about chat (the `CHAT`
    /// interest), and the engine keeps none of them. A list of events alone, so it may stop and start between any two
    /// samples.
    pub fn chat(&mut self, on: bool) {
        self.chat = on;
    }

    /// Whether the last sample gave a delta, for the links holding the world as of the sample before.
    pub fn has_delta(&self) -> bool {
        self.has_delta
    }

    /// Whether the last sample gave a snapshot: a full one.
    pub fn has_snapshot(&self) -> bool {
        self.has_snapshot
    }

    /// Appends the last sample's delta to `o`.
    pub fn append_delta(&self, o: &mut Out) {
        self.delta.append_to(o);
    }

    /// Appends the last sample's snapshot to `o`.
    pub fn append_snapshot(&self, o: &mut Out) {
        self.snapshot.append_to(o);
    }

    /// The last sample's delta, as [`EngineWire::append_delta`] appends it.
    pub fn delta(&self) -> &[u8] {
        self.delta.as_slice()
    }

    /// The last sample's snapshot, as [`EngineWire::append_snapshot`] appends it.
    pub fn snapshot(&self) -> &[u8] {
        self.snapshot.as_slice()
    }

    /// The sections are sent: the next tick has none until a sample comes.
    pub fn sent(&mut self) {
        self.has_delta = false;
        self.has_snapshot = false;
    }

    /// Samples written, their deltas' and snapshots' bytes, and their time on the game thread in ns, since the start.
    pub fn samples(&self) -> i64 {
        self.samples
    }

    pub fn delta_bytes(&self) -> i64 {
        self.delta_bytes
    }

    pub fn snapshot_bytes(&self) -> i64 {
        self.snapshot_bytes
    }

    pub fn nanos(&self) -> i64 {
        self.nanos
    }

    /// The last sample's time on the game thread, in ns.
    pub fn last_nanos(&self) -> i64 {
        self.last_nanos
    }

    fn now(&self) -> i64 {
        self.clock.as_ref().map_or(0, |c| c())
    }

    /// Sample `t`, just filled: its delta, unless no sample came before it, and for a full sample its snapshot.
    pub fn sample(&mut self, t: &FeedTick) {
        let t0 = self.now();
        self.has_delta = false;
        self.has_snapshot = false;
        if !t.full && self.last_tick < 0 {
            // Nothing to build on: a link's wait for a snapshot has the recorder's next sample full.
            return;
        }
        self.generation += 1;
        let mut o = std::mem::take(&mut self.delta);
        o.reset();
        o.u8(DELTA).u32(self.last_tick & 0xFFFF_FFFF).u64(t.game_time);
        self.write_players(&mut o, t);
        self.write_npcs(&mut o, t);
        self.ground(&mut o, t);
        self.scenery(&mut o, t);
        self.write_chat(&mut o, t);
        write_projectiles(&mut o, t);
        self.delta = o;
        self.has_delta = self.last_tick >= 0;
        if t.full {
            self.write_snapshot(t);
            self.has_snapshot = true;
            self.snapshot_bytes += self.snapshot.size() as i64;
        }
        if self.has_delta {
            self.delta_bytes += self.delta.size() as i64;
        }
        self.last_tick = t.tick;
        self.samples += 1;
        self.last_nanos = self.now() - t0;
        self.nanos += self.last_nanos;
    }

    /// A sample failed: nothing of it is sent, and the next is full.
    pub fn failed(&mut self) {
        self.has_delta = false;
        self.has_snapshot = false;
        self.last_tick = -1;
    }

    /// Player row `r` as [`Mobs::last`] holds it, into `f`.
    fn player(r: &PlayerRow, f: &mut [i32; W]) {
        let combat = r.combat;
        f[0] = r.x;
        f[1] = r.y;
        f[2] = r.sprite;
        f[3] = player_flags(r.bits) | (r.group & 0xFF) << 8 | u8(r.iron_man) << 16;
        f[4] = u8(r.hits) | u8(r.max_hits) << 8 | (if combat < 0 { 255 } else { u8(combat) }) << 16;
        f[5] = r.party;
        f[6] = r.opponent;
        f[7] = r.look_bytes;
    }

    fn npc(r: &NpcRow, f: &mut [i32; W]) {
        f[0] = r.x;
        f[1] = r.y;
        f[2] = r.sprite;
        f[3] = npc_flags(r.bits);
        f[4] = u8(r.hits) | u8(r.max_hits) << 8;
        f[5] = 0;
        f[6] = r.opponent;
        f[7] = 0;
    }

    fn write_player(out: &mut Out, f: &[i32; W], r: &PlayerRow, parts: i32, r#move: i64) {
        out.u16(r.index).u8(parts);
        if parts & NEW != 0 {
            out.u64(r.hash);
            out.str(r.name.as_deref().unwrap_or(""));
        }
        tile(out, f, parts);
        if parts & STATE != 0 {
            out.var(i64::from((f[3] & 0xFF) | player_events(r.bits)));
            out.u8(((f[3] as u32) >> 8) as i32 & 0xFF).u8(((f[3] as u32) >> 16) as i32);
            out.var(i64::from(f[5] as u32)).var(i64::from(f[6])).u16(f[7]);
        }
        if parts & HITS != 0 {
            out.u8(f[4] & 0xFF).u8(((f[4] as u32) >> 8) as i32 & 0xFF).u8(((f[4] as u32) >> 16) as i32);
        }
        if parts & MOVE != 0 {
            out.var(r#move);
        }
        if parts & LINE != 0 {
            line(out, r.line, r.line_to, r.line_text.as_deref());
        }
        if parts & DAMAGE != 0 {
            out.u8(u8(r.damage));
        }
    }

    fn write_npc(out: &mut Out, f: &[i32; W], r: &NpcRow, parts: i32, r#move: i64) {
        out.u16(r.index).u8(parts);
        if parts & NEW != 0 {
            out.u16(r.id);
        }
        tile(out, f, parts);
        if parts & STATE != 0 {
            out.u8(f[3]).var(i64::from(f[6]));
        }
        if parts & HITS != 0 {
            out.u8(f[4] & 0xFF).u8(((f[4] as u32) >> 8) as i32);
        }
        if parts & MOVE != 0 {
            out.var(r#move);
        }
        if parts & LINE != 0 {
            line(out, r.line, r.line_to, r.overhead.as_deref());
        }
        if parts & DAMAGE != 0 {
            out.u8(u8(r.damage));
        }
    }

    /// The gone of a delta: those `gone` names that were written, and from a full sample those it lacks, `indices`
    /// its rows' indices; no longer written.
    fn gone(&self, out: &mut Out, m: &mut Mobs, gone: &[i32], full: bool, indices: impl Iterator<Item = i32>) {
        for i in indices {
            let i = i as usize;
            m.fit(i);
            m.seen[i] = self.generation;
        }
        let mut out2: Vec<usize> = Vec::new();
        for &i in gone {
            let i = i as usize;
            if i < m.has.len() && m.has[i] {
                m.has[i] = false;
                out2.push(i);
            }
        }
        if full {
            for i in 0..m.has.len() {
                if m.has[i] && m.seen[i] != self.generation {
                    m.has[i] = false;
                    out2.push(i);
                }
            }
        }
        out.var(out2.len() as i64);
        for i in out2 {
            out.u16(i as i32);
        }
    }

    fn write_players(&mut self, o: &mut Out, t: &FeedTick) {
        let mut m = std::mem::take(&mut self.players);
        self.gone(o, &mut m, &t.players_gone, t.full, t.players.iter().map(|r| r.index));
        self.rec.reset();
        let mut n = 0;
        for r in &t.players {
            let i = r.index as usize;
            EngineWire::player(r, &mut self.f);
            let r#move = r.last_move;
            let parts = parts(&m, &self.f, i, r.bits & ft::NEW != 0, r#move)
                | events(r.line, r.damage)
                | (if player_events(r.bits) != 0 { STATE } else { 0 });
            if parts != 0 {
                let written = if parts & NEW != 0 { r#move } else { r#move.wrapping_sub(m.r#move[i]) };
                EngineWire::write_player(&mut self.rec, &self.f, r, parts, written);
                keep(&mut m, &self.f, i, r#move);
                n += 1;
            }
        }
        o.var(n);
        self.rec.append_to(o);
        self.players = m;
    }

    fn write_npcs(&mut self, o: &mut Out, t: &FeedTick) {
        let mut m = std::mem::take(&mut self.npcs);
        self.gone(o, &mut m, &t.npcs_gone, t.full, t.npcs.iter().map(|r| r.index));
        self.rec.reset();
        let mut n = 0;
        for r in &t.npcs {
            let i = r.index as usize;
            EngineWire::npc(r, &mut self.f);
            let r#move = r.last_move;
            let parts = parts(&m, &self.f, i, r.bits & ft::NEW != 0, r#move) | events(r.line, r.damage);
            if parts != 0 {
                let written = if parts & NEW != 0 { r#move } else { r#move.wrapping_sub(m.r#move[i]) };
                EngineWire::write_npc(&mut self.rec, &self.f, r, parts, written);
                keep(&mut m, &self.f, i, r#move);
                n += 1;
            }
        }
        o.var(n);
        self.rec.append_to(o);
        self.npcs = m;
    }

    fn ground(&mut self, o: &mut Out, t: &FeedTick) {
        let mut gone: Vec<i32> = Vec::new();
        for &key in &t.items_gone {
            if self.items.remove(&key).is_some() {
                gone.push(key);
            }
        }
        if t.full {
            let held: HashSet<i32> = t.items.iter().map(|r| r.key).collect();
            let mut lacked: Vec<i32> = self.items.keys().copied().filter(|k| !held.contains(k)).collect();
            lacked.sort_unstable();
            for key in lacked {
                self.items.remove(&key);
                gone.push(key);
            }
        }
        o.var(gone.len() as i64);
        for key in gone {
            o.var(i64::from(key as u32));
        }
        self.rec.reset();
        let mut n = 0;
        for r in &t.items {
            let g = item(r);
            if self.items.insert(r.key, g) != Some(g) {
                write_item(&mut self.rec, r.key, &g);
                n += 1;
            }
        }
        o.var(n);
        self.rec.append_to(o);
    }

    fn scenery(&mut self, o: &mut Out, t: &FeedTick) {
        self.rec.reset();
        let mut n = 0;
        let mut held: Option<HashSet<i64>> = if t.full { Some(HashSet::new()) } else { None };
        for r in &t.sceneries {
            let key = place_key(r.kind, r.x, r.y, r.side);
            let now = i64::from(r.now);
            let baked = i64::from(r.booted);
            let was = if now == baked { self.places.remove(&key) } else { self.places.insert(key, [now, baked]) };
            if let Some(held) = &mut held {
                held.insert(key);
            }
            let changed = match was {
                None => now != baked,
                Some(w) => w[0] != now || w[1] != baked,
            };
            if changed {
                write_place(&mut self.rec, key, now, baked);
                n += 1;
            }
        }
        if let Some(held) = held {
            let mut lacked: Vec<i64> = self.places.keys().copied().filter(|k| !held.contains(k)).collect();
            lacked.sort_unstable();
            for key in lacked {
                let was = self.places.remove(&key).expect("a key of the places");
                write_place(&mut self.rec, key, was[1], was[1]);
                n += 1;
            }
        }
        o.var(n);
        self.rec.append_to(o);
    }

    fn write_chat(&self, o: &mut Out, t: &FeedTick) {
        let chats: &[ft::ChatRow] = if self.chat { &t.chats } else { &[] };
        o.var(chats.len() as i64);
        for c in chats {
            let code = match c.kind {
                ChatKind::Private => CHAT_PRIVATE,
                ChatKind::Clan => CHAT_CLAN,
                ChatKind::Global => CHAT_GLOBAL,
                ChatKind::Public => CHAT_PUBLIC,
            };
            let from = c.from_index;
            o.u8(code).u16(if from < 0 { 0xFFFF } else { from });
            o.str(&c.from).str(c.to.as_deref().unwrap_or("")).str(&c.text);
        }
    }

    /// Full sample `t` whole, as [`EngineWire::sample`]'s delta of it has left what was written.
    fn write_snapshot(&mut self, t: &FeedTick) {
        let mut o = std::mem::take(&mut self.snapshot);
        o.reset();
        o.u8(SNAPSHOT).u32(0).u64(t.game_time);
        o.var(0).var(t.players.len() as i64);
        for r in &t.players {
            EngineWire::player(r, &mut self.f);
            EngineWire::write_player(&mut o, &self.f, r, ALL | events(r.line, r.damage), r.last_move);
        }
        o.var(0).var(t.npcs.len() as i64);
        for r in &t.npcs {
            EngineWire::npc(r, &mut self.f);
            EngineWire::write_npc(&mut o, &self.f, r, ALL | events(r.line, r.damage), r.last_move);
        }
        o.var(0).var(t.items.len() as i64);
        for r in &t.items {
            write_item(&mut o, r.key, &item(r));
        }
        let mut n = 0;
        self.rec.reset();
        for r in &t.sceneries {
            if r.now != r.booted {
                write_place(&mut self.rec, place_key(r.kind, r.x, r.y, r.side), i64::from(r.now), i64::from(r.booted));
                n += 1;
            }
        }
        o.var(n);
        self.rec.append_to(&mut o);
        self.write_chat(&mut o, t);
        write_projectiles(&mut o, t);
        self.snapshot = o;
    }
}

/// The tick's projectiles whose caster and victim are both in the world: each its kinds, caster and victim.
fn write_projectiles(o: &mut Out, t: &FeedTick) {
    o.var(t.projectiles.len() as i64);
    for p in &t.projectiles {
        o.u8(p[ft::R_KINDS]).u16(p[ft::R_FROM]).u16(p[ft::R_TO]);
    }
}

fn player_flags(bits: i32) -> i32 {
    (if bits & ft::IN_COMBAT != 0 { IN_COMBAT } else { 0 })
        | (if bits & ft::SKULLED != 0 { SKULLED } else { 0 })
        | (if bits & ft::HIDDEN != 0 { INVISIBLE } else { 0 })
        | (if bits & ft::TELEPORTING != 0 { TELEPORTING } else { 0 })
        | (if bits & ft::MOVED != 0 { MOVED } else { 0 })
        | (if bits & ft::SHARES_LOOT != 0 { SHARES_LOOT } else { 0 })
        | (if bits & ft::LOGGED_OUT != 0 { LOGGED_OUT } else { 0 })
}

/// A player's events among its state flags, of its row's bits.
fn player_events(bits: i32) -> i32 {
    (if bits & ft::HITS_SHOWN != 0 { HITS_SHOWN } else { 0 })
        | (if bits & ft::LOOK_SENT != 0 { LOOK_SENT } else { 0 })
        | (if bits & ft::BUBBLED != 0 { BUBBLED } else { 0 })
        | (if bits & ft::SHOT != 0 { SHOT } else { 0 })
}

/// A chat line's flags as written, of a row's line bits; -1 for no line.
fn line_flags(bits: i32) -> i32 {
    if bits & ft::LINE == 0 {
        return -1;
    }
    (if bits & ft::LINE_MUTED != 0 { LINE_MUTED } else { 0 })
        | (if bits & ft::LINE_PLUGIN != 0 { LINE_PLUGIN } else { 0 })
        | (if bits & ft::LINE_TO_PLAYER != 0 { LINE_TO_PLAYER } else { 0 })
        | (if bits & ft::LINE_TO_NPC != 0 { LINE_TO_NPC } else { 0 })
        | (if bits & ft::LINE_TUTORIAL != 0 { LINE_TUTORIAL } else { 0 })
}

/// The events of a mob's row: [`LINE`] and [`DAMAGE`] as it has them.
fn events(line_bits: i32, damage: i32) -> i32 {
    (if line_bits & ft::LINE != 0 { LINE } else { 0 }) | (if damage != NO_DAMAGE { DAMAGE } else { 0 })
}

fn line(out: &mut Out, bits: i32, to: i32, text: Option<&str>) {
    let flags = line_flags(bits);
    out.u8(flags);
    if flags & (LINE_TO_PLAYER | LINE_TO_NPC) != 0 {
        out.u16(to);
    }
    out.str(text.unwrap_or(""));
}

fn npc_flags(bits: i32) -> i32 {
    (if bits & ft::IN_COMBAT != 0 { IN_COMBAT } else { 0 })
        | (if bits & ft::TELEPORTING != 0 { TELEPORTING } else { 0 })
        | (if bits & ft::RESPAWNING != 0 { RESPAWNING } else { 0 })
}

fn tile(out: &mut Out, f: &[i32; W], parts: i32) {
    if parts & TILE != 0 {
        out.u16(f[0]).u16(f[1]);
    }
    if parts & SPRITE != 0 {
        out.u8(f[2]);
    }
}

/// The parts of a mob at `i` that differ from what was last written of it, its fields `f`.
fn parts(m: &Mobs, f: &[i32; W], i: usize, fresh: bool, r#move: i64) -> i32 {
    if !m.has[i] || fresh {
        return ALL;
    }
    let b = i * W;
    let l = &m.last;
    (if l[b] != f[0] || l[b + 1] != f[1] { TILE } else { 0 })
        | (if l[b + 2] != f[2] { SPRITE } else { 0 })
        | (if l[b + 3] != f[3] || l[b + 5] != f[5] || l[b + 6] != f[6] || l[b + 7] != f[7] { STATE } else { 0 })
        | (if l[b + 4] != f[4] { HITS } else { 0 })
        | (if m.r#move[i] != r#move { MOVE } else { 0 })
}

fn keep(m: &mut Mobs, f: &[i32; W], i: usize, r#move: i64) {
    m.has[i] = true;
    m.last[i * W..i * W + W].copy_from_slice(f);
    m.r#move[i] = r#move;
}

/// Item row `r` as [`EngineWire`]'s items hold it.
fn item(r: &ItemRow) -> [i64; 10] {
    let from = r.public_from;
    let flags = (if r.noted { NOTED } else { 0 })
        | (if r.owner != 0 { OWNED } else { 0 })
        | (if r.killer != -1 { KILLER } else { 0 })
        | (if r.killed_by != -1 { KILLED_BY } else { 0 })
        | (if r.owner_only { OWNER_ONLY } else { 0 })
        | (if from == i64::MAX || from == i64::MIN { 0 } else { PUBLIC_LATER });
    [
        i64::from(r.id),
        i64::from(r.x),
        i64::from(r.y),
        i64::from(r.amount as u32),
        i64::from(flags),
        r.spawned,
        r.owner,
        r.killer,
        r.killed_by,
        from,
    ]
}

fn write_item(out: &mut Out, key: i32, g: &[i64; 10]) {
    let flags = g[4] as i32;
    out.var(i64::from(key as u32)).u16(g[0] as i32).u16(g[1] as i32).u16(g[2] as i32).u32(g[3]).u8(flags).u64(g[5]);
    if flags & OWNED != 0 {
        out.u64(g[6]);
    }
    if flags & KILLER != 0 {
        out.u64(g[7]);
    }
    if flags & KILLED_BY != 0 {
        out.u64(g[8]);
    }
    if flags & PUBLIC_LATER != 0 {
        out.u64(g[9]);
    }
}

fn place_key(kind: i32, x: i32, y: i32, side: i32) -> i64 {
    (i64::from(kind) << 40) | (i64::from(side) << 32) | (i64::from(x & 0xFFFF) << 16) | i64::from(y & 0xFFFF)
}

fn write_place(out: &mut Out, key: i64, now: i64, baked: i64) {
    let k = key as u64;
    out.u8((k >> 40) as i32).u16((k >> 16 & 0xFFFF) as i32).u16((k & 0xFFFF) as i32).u8((k >> 32 & 0xFF) as i32);
    out.u32(now & 0xFFFF_FFFF).u32(baked & 0xFFFF_FFFF);
}

fn u8(v: i32) -> i32 {
    v.clamp(0, 255)
}
