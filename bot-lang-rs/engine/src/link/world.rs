//! The world's changes on the link (docs/hosted-engine.md §6): the TICK frame's last section, one a world-tick
//! however many seats the link has, and the engine's mirror of the world kept from them. The server's side is
//! `fastrsc.server.feed.EngineWire`, the world feed's samples written for the engine.
//!
//! A section is a snapshot (the world whole, on a link's first sampled tick and after the engine asks for one) or a
//! delta against the sample before, whose tick it names. Players and NPCs come by server index, each with the parts of
//! it that changed; ground items by the feed's key, whole; scenery and boundaries as the places whose object differs
//! from the one the world booted with; chat as the tick's lines. Beside what a client is sent it carries what the
//! engine needs to apply the server's view rules itself: each player's name hash, staff group, invisibility, iron man
//! mode, party and its step this tick, the teleporting and respawning flags, the order of the mobs' last moves into
//! their regions, each mob's chat line and damage this tick, and each ground item's owner, killer and the game time it
//! turns public.

use super::frames::{In, Malformed, Out};
use std::collections::BTreeMap;

pub const NONE: u8 = 0;
pub const DELTA: u8 = 1;
pub const SNAPSHOT: u8 = 2;

/// A player's or an NPC's parts: new at its index (every part but the events follows), tile, sprite, state, hits, last
/// move; and the events, which hold for their tick alone: its chat line, the damage it took.
pub const NEW: u8 = 1;
pub const TILE: u8 = 2;
pub const SPRITE: u8 = 4;
pub const STATE: u8 = 8;
pub const HITS: u8 = 16;
pub const MOVE: u8 = 32;
pub const LINE: u8 = 64;
pub const DAMAGE: u8 = 128;
const ALL: u8 = NEW | TILE | SPRITE | STATE | HITS | MOVE;
const EVENTS: u8 = LINE | DAMAGE;

/// A mob's state flags.
pub const IN_COMBAT: u8 = 1;
pub const SKULLED: u8 = 2;
/// A player made invisible: hidden from those of a higher group (a greater number).
pub const INVISIBLE: u8 = 4;
pub const TELEPORTING: u8 = 8;
pub const RESPAWNING: u8 = 16;
/// A player's: it took a step this tick; it shares its party's loot; it is not logged in.
pub const MOVED: u8 = 16;
pub const SHARES_LOOT: u8 = 32;
pub const LOGGED_OUT: u8 = 64;
/// A player's events of its tick among its state flags, sent with its state in a tick that has them: its hits sent to
/// those who see it apart from a hit (a party member's restore), its appearance sent to those who hold it, its action
/// bubble, its projectile.
pub const HITS_SHOWN: u64 = 128;
pub const LOOK_SENT: u64 = 256;
pub const BUBBLED: u64 = 512;
pub const SHOT: u64 = 1024;

/// A chat line's flags: muted, said by a plugin, said to a player or to an NPC (`Line::to` its index), a player's
/// from Tutorial Island.
pub const LINE_MUTED: u8 = 1;
pub const LINE_PLUGIN: u8 = 2;
pub const LINE_TO_PLAYER: u8 = 4;
pub const LINE_TO_NPC: u8 = 8;
pub const LINE_TUTORIAL: u8 = 16;

/// A ground item's flags; each of `OWNED` to `PUBLIC_LATER` has its u64 after the item's fields, in that order.
pub const NOTED: u8 = 1;
pub const OWNED: u8 = 2;
pub const KILLER: u8 = 4;
pub const KILLED_BY: u8 = 8;
/// An owned one every player sees from `public_from` on.
pub const PUBLIC_LATER: u8 = 16;
/// Its id is only ever its owner's to see: members' on a free world, or untradable; no u64.
pub const OWNER_ONLY: u8 = 32;

/// The chat kinds.
pub const CHAT_PUBLIC: u8 = 0;
pub const CHAT_PRIVATE: u8 = 1;
pub const CHAT_CLAN: u8 = 2;
pub const CHAT_GLOBAL: u8 = 3;

/// No index: a chat line from no player.
pub const NO_INDEX: u16 = 0xffff;

/// A mob's chat line this tick: its flags, whom it is said to (`NO_INDEX` for none), its text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Line {
    pub flags: u8,
    pub to: u16,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Player {
    /// The name's hash, as the server keys players and ground items' owners.
    pub hash: u64,
    pub name: String,
    pub x: u16,
    pub y: u16,
    pub sprite: u8,
    pub flags: u8,
    pub group: u8,
    pub iron_man: u8,
    /// Its party's key, 0 for none.
    pub party: u32,
    /// Whom it fights, as [`Opponent::of`] reads it; 0 for none.
    pub opponent: u32,
    /// The bytes its appearance takes in the custom client's player update.
    pub look_bytes: u16,
    pub hits: u8,
    pub max_hits: u8,
    /// 255 for none.
    pub combat: u8,
    /// Its place in the world's order of moves into a region's list: of two in a region, the lower moved in first.
    pub moved: u64,
    /// This tick's events: its chat line, the hit it took, its hits shown apart from a hit, its appearance sent, its
    /// action bubble, its projectile.
    pub line: Option<Line>,
    pub damage: Option<u8>,
    pub hits_shown: bool,
    pub look_sent: bool,
    pub bubbled: bool,
    pub shot: bool,
}

impl Player {
    /// Whether it has an event this tick.
    fn evented(&self) -> bool {
        self.line.is_some() || self.damage.is_some() || self.hits_shown || self.look_sent || self.bubbled || self.shot
    }

    /// Whether it puts an entry in the player updates of those whose view holds it, its hits restored aside
    /// (`PlayerUpdates.count`): a hit, a bubble, a projectile, its appearance sent. Its chat line is the viewer's to
    /// hear or not (`Seen::heard`).
    pub fn updated(&self) -> bool {
        self.damage.is_some() || self.look_sent || self.bubbled || self.shot
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Npc {
    pub id: u16,
    pub x: u16,
    pub y: u16,
    pub sprite: u8,
    pub flags: u8,
    /// Whom it fights, as [`Opponent::of`] reads it; 0 for none.
    pub opponent: u32,
    pub hits: u8,
    pub max_hits: u8,
    pub moved: u64,
    pub line: Option<Line>,
    pub damage: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ground {
    pub id: u16,
    pub x: u16,
    pub y: u16,
    pub amount: u32,
    pub flags: u8,
    /// The game time it lay down at.
    pub spawned: u64,
    /// The hashes of its owner and of whoever killed the player it fell from; whether a player's death to an NPC
    /// left it; each 0 for none (`flags` says which it has).
    pub owner: u64,
    pub killer: u64,
    pub killed_by: u64,
    /// The game time from which every player sees it, with `PUBLIC_LATER`.
    pub public_from: u64,
}

impl Ground {
    /// Whether every player sees it at game time `now`; its owner, its killer and others aside.
    #[inline]
    pub fn public_at(&self, now: u64) -> bool {
        self.flags & OWNED == 0
            || (self.flags & OWNER_ONLY == 0 && (self.flags & PUBLIC_LATER == 0 || now >= self.public_from))
    }
}

/// A place whose object differs from the one the world booted with: its kind (0 scenery, 1 a boundary), tile and a
/// boundary's side; the object there now and the one booted there, each its id times 8 plus its direction, -1 for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PlaceKey {
    pub kind: u8,
    pub x: u16,
    pub y: u16,
    pub side: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub now: i32,
    pub baked: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub kind: u8,
    pub from_index: u16,
    pub from: String,
    pub to: String,
    pub text: String,
}

/// A player's record: its index, the parts it carries, the player as they leave it (parts not carried as default).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerRec {
    pub index: u16,
    pub parts: u8,
    pub p: Player,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpcRec {
    pub index: u16,
    pub parts: u8,
    pub n: Npc,
}

/// One tick's section.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Section {
    pub kind: u8,
    /// A delta's base: the tick of the sample before, which the engine's mirror must be of.
    pub base: u32,
    pub game_time: u64,
    pub players_gone: Vec<u16>,
    pub players: Vec<PlayerRec>,
    pub npcs_gone: Vec<u16>,
    pub npcs: Vec<NpcRec>,
    pub ground_gone: Vec<u32>,
    pub ground: Vec<(u32, Ground)>,
    pub places: Vec<(PlaceKey, Place)>,
    pub chat: Vec<Chat>,
    pub shots: Vec<Shot>,
}

/// A projectile of the tick whose caster and victim are both in the world: its kinds (`SHOT_BY_NPC`, `SHOT_AT_NPC`),
/// its caster's index and its victim's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    pub kinds: u8,
    pub caster: u16,
    pub victim: u16,
}

pub const SHOT_BY_NPC: u8 = 1;
pub const SHOT_AT_NPC: u8 = 2;

/// A mob as the feed names one (`FeedRecorder.mobRef`): a player or an NPC by index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opponent {
    Player(u16),
    Npc(u16),
}

impl Opponent {
    /// The mob `r` names: none for 0, else its index plus one, doubled, plus one for an NPC.
    pub fn of(r: u32) -> Option<Opponent> {
        let index = u16::try_from((r >> 1).checked_sub(1)?).ok()?;
        Some(if r & 1 != 0 { Opponent::Npc(index) } else { Opponent::Player(index) })
    }
}

fn read_line(i: &mut In) -> Result<Line, Malformed> {
    let flags = i.u8()?;
    let to = if flags & (LINE_TO_PLAYER | LINE_TO_NPC) != 0 { i.u16()? } else { NO_INDEX };
    Ok(Line { flags, to, text: i.str()? })
}

fn write_line(o: &mut Out, l: &Line) {
    o.u8(l.flags);
    if l.flags & (LINE_TO_PLAYER | LINE_TO_NPC) != 0 {
        o.u16(l.to);
    }
    o.str(&l.text);
}

fn count(i: &mut In, each: usize) -> Result<usize, Malformed> {
    let n = i.var()?;
    if n as usize > i.left() / each {
        return Err(Malformed(format!("{n} entries in {} bytes", i.left())));
    }
    Ok(n as usize)
}

impl Section {
    /// The section at `i`'s place: none for a tick with none.
    pub fn read(i: &mut In) -> Result<Option<Section>, Malformed> {
        let kind = i.u8()?;
        if kind == NONE {
            return Ok(None);
        }
        if kind != DELTA && kind != SNAPSHOT {
            return Err(Malformed(format!("a WORLD section of kind {kind}")));
        }
        let mut s = Section { kind, base: i.u32()?, game_time: i.u64()?, ..Section::default() };
        for _ in 0..count(i, 2)? {
            s.players_gone.push(i.u16()?);
        }
        for _ in 0..count(i, 3)? {
            let (index, parts) = (i.u16()?, i.u8()?);
            let mut p = Player::default();
            if parts & NEW != 0 {
                if parts & !EVENTS != ALL {
                    return Err(Malformed(format!("a new player of parts {parts:#x}")));
                }
                p.hash = i.u64()?;
                p.name = i.str()?;
            }
            if parts & TILE != 0 {
                (p.x, p.y) = (i.u16()?, i.u16()?);
            }
            if parts & SPRITE != 0 {
                p.sprite = i.u8()?;
            }
            if parts & STATE != 0 {
                let flags = i.var()?;
                if flags & !(0xFF | HITS_SHOWN | LOOK_SENT | BUBBLED | SHOT) != 0 {
                    return Err(Malformed(format!("a player's state flags {flags:#x}")));
                }
                (p.flags, p.hits_shown, p.look_sent) = (flags as u8, flags & HITS_SHOWN != 0, flags & LOOK_SENT != 0);
                (p.bubbled, p.shot) = (flags & BUBBLED != 0, flags & SHOT != 0);
                (p.group, p.iron_man) = (i.u8()?, i.u8()?);
                p.party = u32::try_from(i.var()?).map_err(|_| Malformed("a party key past u32".into()))?;
                p.opponent = u32::try_from(i.var()?).map_err(|_| Malformed("an opponent past u32".into()))?;
                p.look_bytes = i.u16()?;
            }
            if parts & HITS != 0 {
                (p.hits, p.max_hits, p.combat) = (i.u8()?, i.u8()?, i.u8()?);
            }
            if parts & MOVE != 0 {
                p.moved = i.var()?;
            }
            if parts & LINE != 0 {
                p.line = Some(read_line(i)?);
            }
            if parts & DAMAGE != 0 {
                p.damage = Some(i.u8()?);
            }
            s.players.push(PlayerRec { index, parts, p });
        }
        for _ in 0..count(i, 2)? {
            s.npcs_gone.push(i.u16()?);
        }
        for _ in 0..count(i, 3)? {
            let (index, parts) = (i.u16()?, i.u8()?);
            let mut n = Npc::default();
            if parts & NEW != 0 {
                if parts & !EVENTS != ALL {
                    return Err(Malformed(format!("a new NPC of parts {parts:#x}")));
                }
                n.id = i.u16()?;
            }
            if parts & TILE != 0 {
                (n.x, n.y) = (i.u16()?, i.u16()?);
            }
            if parts & SPRITE != 0 {
                n.sprite = i.u8()?;
            }
            if parts & STATE != 0 {
                n.flags = i.u8()?;
                n.opponent = u32::try_from(i.var()?).map_err(|_| Malformed("an opponent past u32".into()))?;
            }
            if parts & HITS != 0 {
                (n.hits, n.max_hits) = (i.u8()?, i.u8()?);
            }
            if parts & MOVE != 0 {
                n.moved = i.var()?;
            }
            if parts & LINE != 0 {
                n.line = Some(read_line(i)?);
            }
            if parts & DAMAGE != 0 {
                n.damage = Some(i.u8()?);
            }
            s.npcs.push(NpcRec { index, parts, n });
        }
        for _ in 0..count(i, 1)? {
            s.ground_gone.push(i.var()? as u32);
        }
        for _ in 0..count(i, 20)? {
            let key = i.var()? as u32;
            let mut g = Ground {
                id: i.u16()?,
                x: i.u16()?,
                y: i.u16()?,
                amount: i.u32()?,
                flags: i.u8()?,
                spawned: i.u64()?,
                ..Ground::default()
            };
            if g.flags & OWNED != 0 {
                g.owner = i.u64()?;
            }
            if g.flags & KILLER != 0 {
                g.killer = i.u64()?;
            }
            if g.flags & KILLED_BY != 0 {
                g.killed_by = i.u64()?;
            }
            if g.flags & PUBLIC_LATER != 0 {
                g.public_from = i.u64()?;
            }
            s.ground.push((key, g));
        }
        for _ in 0..count(i, 14)? {
            let key = PlaceKey { kind: i.u8()?, x: i.u16()?, y: i.u16()?, side: i.u8()? };
            s.places.push((key, Place { now: i.u32()? as i32, baked: i.u32()? as i32 }));
        }
        for _ in 0..count(i, 9)? {
            s.chat.push(Chat { kind: i.u8()?, from_index: i.u16()?, from: i.str()?, to: i.str()?, text: i.str()? });
        }
        for _ in 0..count(i, 5)? {
            s.shots.push(Shot { kinds: i.u8()?, caster: i.u16()?, victim: i.u16()? });
        }
        Ok(Some(s))
    }

    /// The section as the server writes it, for the tests and the checkers.
    pub fn write(&self, o: &mut Out) {
        o.u8(self.kind).u32(self.base).u64(self.game_time);
        o.var(self.players_gone.len() as u64);
        for &g in &self.players_gone {
            o.u16(g);
        }
        o.var(self.players.len() as u64);
        for r in &self.players {
            o.u16(r.index).u8(r.parts);
            let p = &r.p;
            if r.parts & NEW != 0 {
                o.u64(p.hash).str(&p.name);
            }
            if r.parts & TILE != 0 {
                o.u16(p.x).u16(p.y);
            }
            if r.parts & SPRITE != 0 {
                o.u8(p.sprite);
            }
            if r.parts & STATE != 0 {
                let events = if p.hits_shown { HITS_SHOWN } else { 0 }
                    | if p.look_sent { LOOK_SENT } else { 0 }
                    | if p.bubbled { BUBBLED } else { 0 }
                    | if p.shot { SHOT } else { 0 };
                o.var(p.flags as u64 | events).u8(p.group).u8(p.iron_man).var(p.party as u64);
                o.var(p.opponent as u64).u16(p.look_bytes);
            }
            if r.parts & HITS != 0 {
                o.u8(p.hits).u8(p.max_hits).u8(p.combat);
            }
            if r.parts & MOVE != 0 {
                o.var(p.moved);
            }
            if let Some(l) = &p.line {
                write_line(o, l);
            }
            if let Some(d) = p.damage {
                o.u8(d);
            }
        }
        o.var(self.npcs_gone.len() as u64);
        for &g in &self.npcs_gone {
            o.u16(g);
        }
        o.var(self.npcs.len() as u64);
        for r in &self.npcs {
            o.u16(r.index).u8(r.parts);
            let n = &r.n;
            if r.parts & NEW != 0 {
                o.u16(n.id);
            }
            if r.parts & TILE != 0 {
                o.u16(n.x).u16(n.y);
            }
            if r.parts & SPRITE != 0 {
                o.u8(n.sprite);
            }
            if r.parts & STATE != 0 {
                o.u8(n.flags).var(n.opponent as u64);
            }
            if r.parts & HITS != 0 {
                o.u8(n.hits).u8(n.max_hits);
            }
            if r.parts & MOVE != 0 {
                o.var(n.moved);
            }
            if let Some(l) = &n.line {
                write_line(o, l);
            }
            if let Some(d) = n.damage {
                o.u8(d);
            }
        }
        o.var(self.ground_gone.len() as u64);
        for &g in &self.ground_gone {
            o.var(g as u64);
        }
        o.var(self.ground.len() as u64);
        for (key, g) in &self.ground {
            o.var(*key as u64).u16(g.id).u16(g.x).u16(g.y).u32(g.amount).u8(g.flags).u64(g.spawned);
            for (flag, v) in
                [(OWNED, g.owner), (KILLER, g.killer), (KILLED_BY, g.killed_by), (PUBLIC_LATER, g.public_from)]
            {
                if g.flags & flag != 0 {
                    o.u64(v);
                }
            }
        }
        o.var(self.places.len() as u64);
        for (k, p) in &self.places {
            o.u8(k.kind).u16(k.x).u16(k.y).u8(k.side).u32(p.now as u32).u32(p.baked as u32);
        }
        o.var(self.chat.len() as u64);
        for c in &self.chat {
            o.u8(c.kind).u16(c.from_index).str(&c.from).str(&c.to).str(&c.text);
        }
        o.var(self.shots.len() as u64);
        for s in &self.shots {
            o.u8(s.kinds).u16(s.caster).u16(s.victim);
        }
    }
}

/// Why a section could not be applied: the mirror is lost, and the engine asks for a snapshot (`Commands::snapshot`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lost {
    /// A delta with no snapshot before it, or against another sample than the mirror's last: a sample in between went
    /// missing.
    Gap { base: u32, have: Option<u32> },
    /// A delta that changes a player or an NPC the mirror does not hold.
    Unknown(&'static str, u16),
}

/// The world as the engine mirrors it: as of the last section applied.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mirror {
    /// The tick of the last section applied; none before a snapshot, or once lost.
    pub tick: Option<u32>,
    pub game_time: u64,
    pub players: Slots<Player>,
    pub npcs: Slots<Npc>,
    pub ground: BTreeMap<u32, Ground>,
    pub places: BTreeMap<PlaceKey, Place>,
    /// The last section's projectiles, an event of its tick, by the caster's kind and index.
    pub shots: Vec<Shot>,
    /// The players and NPCs with events in the last section applied, whose events end with the next.
    evented: Evented,
}

impl Mirror {
    /// The projectile the player of index `caster`, or the NPC, launched in the last tick.
    pub fn shot(&self, npc: bool, caster: u16) -> Option<&Shot> {
        let key = (if npc { SHOT_BY_NPC } else { 0 }, caster);
        let k = self.shots.binary_search_by_key(&key, |s| (s.kinds & SHOT_BY_NPC, s.caster)).ok()?;
        Some(&self.shots[k])
    }
}

/// The players or the NPCs by the server's index: a slot an index, as the server keeps them, so that the views' many
/// lookups a tick are each one read.
#[derive(Clone, Debug)]
pub struct Slots<T> {
    at: Vec<Option<T>>,
    n: usize,
}

/// Equal as maps: whatever slots past the last each holds empty.
impl<T: PartialEq> PartialEq for Slots<T> {
    fn eq(&self, o: &Slots<T>) -> bool {
        self.n == o.n && self.iter().eq(o.iter())
    }
}

impl<T: Eq> Eq for Slots<T> {}

impl<T> Default for Slots<T> {
    fn default() -> Slots<T> {
        Slots { at: Vec::new(), n: 0 }
    }
}

impl<T> Slots<T> {
    #[inline]
    pub fn get(&self, i: &u16) -> Option<&T> {
        self.at.get(*i as usize)?.as_ref()
    }

    #[inline]
    pub fn get_mut(&mut self, i: &u16) -> Option<&mut T> {
        self.at.get_mut(*i as usize)?.as_mut()
    }

    #[inline]
    pub fn contains_key(&self, i: &u16) -> bool {
        self.get(i).is_some()
    }

    pub fn insert(&mut self, i: u16, v: T) -> Option<T> {
        let i = i as usize;
        if i >= self.at.len() {
            self.at.resize_with(i + 1, || None);
        }
        let old = self.at[i].replace(v);
        self.n += old.is_none() as usize;
        old
    }

    pub fn remove(&mut self, i: &u16) -> Option<T> {
        let old = self.at.get_mut(*i as usize)?.take();
        self.n -= old.is_some() as usize;
        old
    }

    pub fn clear(&mut self) {
        self.at.clear();
        self.n = 0;
    }

    pub fn len(&self) -> usize {
        self.n
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// By index, ascending.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (u16, &T)> + '_ {
        self.at.iter().enumerate().filter_map(|(i, v)| v.as_ref().map(|v| (i as u16, v)))
    }

    pub fn keys(&self) -> impl DoubleEndedIterator<Item = u16> + '_ {
        self.iter().map(|(i, _)| i)
    }

    pub fn values(&self) -> impl DoubleEndedIterator<Item = &T> + '_ {
        self.iter().map(|(_, v)| v)
    }

    pub fn to_map(&self) -> BTreeMap<u16, &T> {
        self.iter().collect()
    }
}

impl<T> std::ops::Index<&u16> for Slots<T> {
    type Output = T;

    fn index(&self, i: &u16) -> &T {
        self.get(i).expect("a slot held")
    }
}

/// Indices by kind; no part of what a mirror holds, so any two are equal.
#[derive(Clone, Debug, Default)]
struct Evented(Vec<u16>, Vec<u16>);

impl PartialEq for Evented {
    fn eq(&self, _: &Evented) -> bool {
        true
    }
}

impl Eq for Evented {}

impl Mirror {
    /// Applies tick `tick`'s section. On an error the mirror is lost until the next snapshot.
    pub fn apply(&mut self, tick: u32, s: &Section) -> Result<(), Lost> {
        let r = self.try_apply(tick, s);
        if r.is_err() {
            self.tick = None;
        }
        r
    }

    fn try_apply(&mut self, tick: u32, s: &Section) -> Result<(), Lost> {
        if s.kind == SNAPSHOT {
            self.players.clear();
            self.npcs.clear();
            self.ground.clear();
            self.places.clear();
        } else if self.tick != Some(s.base) {
            return Err(Lost::Gap { base: s.base, have: self.tick });
        }
        for i in self.evented.0.drain(..) {
            if let Some(p) = self.players.get_mut(&i) {
                (p.line, p.damage, p.hits_shown, p.look_sent, p.bubbled, p.shot) =
                    (None, None, false, false, false, false);
            }
        }
        for i in self.evented.1.drain(..) {
            if let Some(n) = self.npcs.get_mut(&i) {
                (n.line, n.damage) = (None, None);
            }
        }
        // An index left and taken again in the same tick: its going first.
        for i in &s.players_gone {
            self.players.remove(i);
        }
        for r in &s.players {
            if r.p.evented() {
                self.evented.0.push(r.index);
            }
            if r.parts & NEW != 0 {
                self.players.insert(r.index, r.p.clone());
                continue;
            }
            let p = self.players.get_mut(&r.index).ok_or(Lost::Unknown("player", r.index))?;
            let q = &r.p;
            (p.line, p.damage, p.hits_shown, p.look_sent) = (q.line.clone(), q.damage, q.hits_shown, q.look_sent);
            (p.bubbled, p.shot) = (q.bubbled, q.shot);
            if r.parts & TILE != 0 {
                (p.x, p.y) = (q.x, q.y);
            }
            if r.parts & SPRITE != 0 {
                p.sprite = q.sprite;
            }
            if r.parts & STATE != 0 {
                (p.flags, p.group, p.iron_man, p.party) = (q.flags, q.group, q.iron_man, q.party);
                (p.opponent, p.look_bytes) = (q.opponent, q.look_bytes);
            }
            if r.parts & HITS != 0 {
                (p.hits, p.max_hits, p.combat) = (q.hits, q.max_hits, q.combat);
            }
            if r.parts & MOVE != 0 {
                p.moved = p.moved.wrapping_add(q.moved);
            }
        }
        for i in &s.npcs_gone {
            self.npcs.remove(i);
        }
        for r in &s.npcs {
            if r.parts & EVENTS != 0 {
                self.evented.1.push(r.index);
            }
            if r.parts & NEW != 0 {
                self.npcs.insert(r.index, r.n.clone());
                continue;
            }
            let n = self.npcs.get_mut(&r.index).ok_or(Lost::Unknown("NPC", r.index))?;
            let q = &r.n;
            (n.line, n.damage) = (q.line.clone(), q.damage);
            if r.parts & TILE != 0 {
                (n.x, n.y) = (q.x, q.y);
            }
            if r.parts & SPRITE != 0 {
                n.sprite = q.sprite;
            }
            if r.parts & STATE != 0 {
                (n.flags, n.opponent) = (q.flags, q.opponent);
            }
            if r.parts & HITS != 0 {
                (n.hits, n.max_hits) = (q.hits, q.max_hits);
            }
            if r.parts & MOVE != 0 {
                n.moved = n.moved.wrapping_add(q.moved);
            }
        }
        for k in &s.ground_gone {
            self.ground.remove(k);
        }
        for (k, g) in &s.ground {
            self.ground.insert(*k, g.clone());
        }
        for (k, p) in &s.places {
            if p.now == p.baked {
                self.places.remove(k);
            } else {
                self.places.insert(*k, *p);
            }
        }
        self.shots.clone_from(&s.shots);
        self.shots.sort_unstable_by_key(|s| (s.kinds & SHOT_BY_NPC, s.caster));
        self.tick = Some(tick);
        self.game_time = s.game_time;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VECTORS: &str =
        include_str!("../../../../server/src/test/resources/fastrsc/server/net/engine-link-vectors.txt");

    fn vector(name: &str) -> Vec<u8> {
        let line = VECTORS
            .lines()
            .find_map(|l| l.strip_prefix(name).and_then(|r| r.strip_prefix('\t')))
            .unwrap_or_else(|| panic!("no vector {name}"));
        (0..line.len()).step_by(2).map(|k| u8::from_str_radix(&line[k..k + 2], 16).expect("hex")).collect()
    }

    fn section(name: &str) -> Section {
        let b = vector(name);
        let mut i = In::new(&b);
        let s = Section::read(&mut i).expect("a section").expect("not none");
        i.end(name).expect("nothing past it");
        let mut o = Out::default();
        s.write(&mut o);
        assert_eq!(o.0, b, "{name} written again");
        s
    }

    #[test]
    fn the_vectors_session_applied_as_deltas_is_its_last_snapshot() {
        let mut m = Mirror::default();
        let first = section("world-snapshot");
        assert_eq!(first.kind, SNAPSHOT);
        m.apply(10, &first).expect("the snapshot");
        assert_eq!(m.players[&3].name, "alice");
        assert_eq!(m.players[&3].hash, 0x0123_4567_89ab_cdef);
        assert_eq!(m.players[&7].flags, IN_COMBAT);
        assert_eq!(m.npcs[&5].flags, RESPAWNING);
        assert!(!m.ground[&1].public_at(1_063_000) && m.ground[&1].public_at(1_063_001));
        assert!(m.ground[&2].public_at(0) && m.ground[&2].flags & OWNER_ONLY != 0);
        assert_eq!((m.players[&3].iron_man, m.players[&3].party), (1, 1));
        assert_eq!(m.players[&3].line, Some(Line { flags: 0, to: NO_INDEX, text: "hi".into() }));
        assert_eq!(m.npcs[&0].line, Some(Line { flags: LINE_TO_PLAYER, to: 3, text: "Hello there".into() }));
        assert_eq!(
            first.chat,
            vec![Chat { kind: CHAT_PUBLIC, from_index: 3, from: "alice".into(), to: String::new(), text: "hi".into() }]
        );

        let d11 = section("world-delta-11");
        assert_eq!((d11.kind, d11.base), (DELTA, 10));
        // Alice's step, bob's damage and party, NPC 0's turn, fight and damage.
        let players = d11.players.iter().map(|r| (r.index, r.parts)).collect::<Vec<_>>();
        assert_eq!(players, vec![(3, TILE | STATE | MOVE), (7, STATE | DAMAGE)]);
        assert_eq!(d11.npcs.iter().map(|r| (r.index, r.parts)).collect::<Vec<_>>(), vec![(0, SPRITE | STATE | DAMAGE)]);
        m.apply(11, &d11).expect("tick 11");
        assert_eq!((m.players[&3].x, m.players[&3].moved, m.players[&3].flags), (121, 9, MOVED));
        assert_eq!(m.players[&3].line, None, "an event holds for its tick alone");
        assert_eq!(
            (m.players[&7].damage, m.players[&7].party, m.players[&7].flags),
            (Some(3), 1, IN_COMBAT | SHARES_LOOT)
        );
        assert_eq!((m.npcs[&0].damage, m.npcs[&0].line.as_ref()), (Some(2), None));
        // Bob and NPC 0 fight each other, and bob's projectile is at it.
        assert_eq!(
            (Opponent::of(m.players[&7].opponent), Opponent::of(m.npcs[&0].opponent)),
            (Some(Opponent::Npc(0)), Some(Opponent::Player(7)))
        );
        assert_eq!(m.shots, vec![Shot { kinds: SHOT_AT_NPC, caster: 7, victim: 0 }]);
        assert_eq!(m.players[&3].look_bytes, 40);
        let pile = &m.ground[&3];
        assert_eq!((pile.owner, pile.killer, pile.killed_by), (202, 0x0123_4567_89ab_cdef, 202));
        assert!(!pile.public_at(u64::MAX));
        assert!(!m.ground.contains_key(&2));

        m.apply(12, &section("world-delta-12")).expect("tick 12");
        assert!(!m.players.contains_key(&7) && !m.npcs.contains_key(&5));
        assert_eq!(m.players[&9].flags, TELEPORTING | LOGGED_OUT);
        let line = m.players[&9].line.as_ref().expect("carol's line");
        assert_eq!(
            (line.flags, line.to, line.text.as_str()),
            (LINE_MUTED | LINE_PLUGIN | LINE_TO_NPC, 0, "Can I come?")
        );
        assert_eq!(m.npcs[&0].damage, None);
        assert!(m.shots.is_empty(), "a projectile is its tick's");
        assert_eq!(m.players[&3].flags, INVISIBLE);
        assert_eq!(m.places.len(), 1, "the tree back as it booted, the door changed");

        // The server's full sample of tick 13 gives a snapshot and a delta, whose gone are what it lacks: the delta
        // leaves the mirror as the snapshot shows it.
        let d13 = section("world-delta-13");
        assert_eq!(d13.ground_gone, vec![1]);
        assert_eq!(d13.places.len(), 1, "the door back as it booted");
        m.apply(13, &d13).expect("tick 13");
        let mut whole = Mirror::default();
        whole.apply(13, &section("world-snapshot-13")).expect("the snapshot of tick 13");
        assert!(m.places.is_empty());
        assert_eq!(m, whole);
    }

    #[test]
    fn a_delta_against_another_sample_loses_the_mirror() {
        let mut m = Mirror::default();
        assert_eq!(m.apply(11, &section("world-delta-11")), Err(Lost::Gap { base: 10, have: None }));
        m.apply(10, &section("world-snapshot")).expect("the snapshot");
        assert_eq!(m.apply(13, &section("world-delta-12")), Err(Lost::Gap { base: 11, have: Some(10) }));
        assert_eq!(m.tick, None);
        assert!(matches!(m.apply(12, &section("world-delta-11")), Err(Lost::Gap { .. })));
    }
}
