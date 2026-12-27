//! A seat's VIEW records on an untrusted launcher link (docs/self-hosted-bots.md §3.3): the view updates its player's
//! custom client would be sent, a record a packet, its bit-packed and line-ended fields unpacked. The server writes them
//! with `HostedView`, whose doc lists the fields, after the seat's other records; `hosted-family.txt`'s `view-records`
//! hold both servers and this reader to the same bytes.
//!
//! A seat's records are framed as the custom client's packets are (docs/hosted-engine.md §3): `u16` the record's whole
//! size, `u8 kind`, then its fields. [`views`] reads the VIEW kinds among them and passes the others by.
//!
//! The reader takes only what the writer can write: a field past the bits it was packed in, a flag other than 0 or 1,
//! or an entry out of its place is [`Malformed`]. So every record it takes, [`View::write`] gives back byte for byte.
//! A deliberate deviation (design §2, D-hosted-family).

use crate::{In, Malformed, Out};

pub const PLAYERS: u8 = 84;
pub const NPCS: u8 = 85;
pub const PLAYER_UPDATES: u8 = 86;
pub const NPC_UPDATES: u8 = 87;
pub const SCENERY: u8 = 88;
pub const BOUNDARIES: u8 = 89;
pub const ITEMS: u8 = 90;
pub const CLEARS: u8 = 91;

/// A mob list's entry ops.
pub const KEPT: u8 = 0;
pub const MOVED: u8 = 1;
pub const TURNED: u8 = 2;
pub const REMOVED: u8 = 3;
pub const ADDED: u8 = 4;

/// The id SCENERY and BOUNDARIES give a removed object.
pub const REMOVED_OBJECT: u16 = 60000;

/// Whether a record of `kind` is a VIEW record.
pub fn is_view(kind: u8) -> bool {
    (PLAYERS..=CLEARS).contains(&kind)
}

/// A known mob as its list goes on: where a mob moved or turned to, its new sprite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Known {
    Kept,
    /// A step: its sprite below 8.
    Moved(u8),
    /// A turn on its tile: its sprite below 12.
    Turned(u8),
    Removed,
}

/// A player the list adds: its index, its tile from the viewer's, its sprite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddedPlayer {
    pub index: u16,
    pub dx: i8,
    pub dy: i8,
    pub sprite: u8,
}

/// An NPC the list adds, as a player and its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddedNpc {
    pub index: u16,
    pub dx: i8,
    pub dy: i8,
    pub sprite: u8,
    pub id: u16,
}

/// The players list: the viewer's tile and sprite, then the players it knew, in its order, then those added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Players {
    pub x: u16,
    pub y: u16,
    pub sprite: u8,
    pub known: Vec<Known>,
    pub added: Vec<AddedPlayer>,
}

/// The NPCs list: those it knew, in its order, then those added.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Npcs {
    pub known: Vec<Known>,
    pub added: Vec<AddedNpc>,
}

/// A hit shown: the damage, the hits left and the max hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Damage {
    pub damage: u8,
    pub hits: u8,
    pub max: u8,
}

/// A projectile cast: its type and the victim's index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Projectile {
    pub projectile: u16,
    pub victim: u16,
}

/// A player's appearance, as the client draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appearance {
    pub name: String,
    /// The worn sprites, at most 255.
    pub worn: Vec<u16>,
    pub hair: u8,
    pub top: u8,
    pub trousers: u8,
    pub skin: u8,
    pub combat_level: u8,
    pub skulled: bool,
    pub clan_tag: Option<String>,
    pub invisible: bool,
    pub invulnerable: bool,
    pub group: u8,
    pub crown: i32,
}

/// What a player update shows, by its type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlayerShown {
    /// 0: an action bubble of an item.
    Bubble(u16),
    /// 1: public chat.
    Chat { crown: i32, text: String },
    /// 6: a plugin's quest chat.
    QuestChat(String),
    /// 7: chat of a muted player or one on Tutorial Island, its text empty but to an admin.
    MutedChat { crown: i32, muted: bool, tutorial: bool, text: String },
    /// 2
    Damage(Damage),
    /// 3
    ProjectileAtNpc(Projectile),
    /// 4
    ProjectileAtPlayer(Projectile),
    /// 5
    Appearance(Box<Appearance>),
    /// 9: a party member's hits and max hits.
    PartyHits { hits: u8, max: u8 },
}

/// A player update: the player's index and what it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerUpdate {
    pub index: u16,
    pub shown: PlayerShown,
}

/// What an NPC update shows, by its type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NpcShown {
    /// 1: chat, and the index of the player it speaks to.
    Chat { to: Option<u16>, text: String },
    /// 2
    Damage(Damage),
    /// 3
    ProjectileAtNpc(Projectile),
    /// 4
    ProjectileAtPlayer(Projectile),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NpcUpdate {
    pub index: u16,
    pub shown: NpcShown,
}

/// A scenery or a boundary added at its offset from the viewer, or removed there (`id` none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Object {
    pub id: Option<u16>,
    pub dx: i8,
    pub dy: i8,
    pub direction: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemOp {
    Added,
    Removed,
    /// The client forgets the items at the offset; its `id` is 0.
    OutOfRange,
}

/// A ground item's change at its offset from the viewer. `noted` is the noted byte of a bank-notes world, else false.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundItem {
    pub op: ItemOp,
    /// Below 32768.
    pub id: u16,
    pub dx: i8,
    pub dy: i8,
    pub noted: bool,
}

/// A region the client forgets, by its offset from the viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clear {
    pub dx: i16,
    pub dy: i16,
}

/// A VIEW record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum View {
    Players(Players),
    Npcs(Npcs),
    /// The count as the client reads it (where the record holds its own player's alone, those it holds), then the
    /// updates.
    PlayerUpdates {
        count: u16,
        updates: Vec<PlayerUpdate>,
    },
    NpcUpdates {
        count: u16,
        updates: Vec<NpcUpdate>,
    },
    Scenery(Vec<Object>),
    Boundaries(Vec<Object>),
    Items(Vec<GroundItem>),
    Clears(Vec<Clear>),
}

/// The VIEW records among a seat's records, in order; the other kinds passed by. Any record's framing broken, or a
/// VIEW record's fields, is [`Malformed`].
pub fn views(records: &[u8]) -> Result<Vec<View>, Malformed> {
    let mut i = In::new(records);
    let mut out = Vec::new();
    while i.left() > 0 {
        let size = usize::from(i.u16()?);
        if size < 3 {
            return Err(Malformed(format!("a record of {size} B")));
        }
        let kind = i.u8()?;
        let body = i.bytes(size - 3)?;
        if is_view(kind) {
            out.push(View::read(kind, body)?);
        }
    }
    Ok(out)
}

fn malformed<T>(what: impl Into<String>) -> Result<T, Malformed> {
    Err(Malformed(what.into()))
}

/// A flag the writer gives as 0 or 1.
fn flag(i: &mut In<'_>) -> Result<bool, Malformed> {
    match i.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        b => malformed(format!("a flag of {b}")),
    }
}

fn i8(i: &mut In<'_>) -> Result<i8, Malformed> {
    Ok(i.u8()? as i8)
}

fn i32(i: &mut In<'_>) -> Result<i32, Malformed> {
    Ok(i.u32()? as i32)
}

/// A string the server wrote from its own: UTF-8, or the record is malformed.
fn string(i: &mut In<'_>) -> Result<String, Malformed> {
    let n = usize::from(i.u16()?);
    match std::str::from_utf8(i.bytes(n)?) {
        Ok(s) => Ok(s.to_owned()),
        Err(_) => malformed("a string not UTF-8"),
    }
}

/// A value packed in `bits` bits.
fn within(v: u16, bits: u32, what: &str) -> Result<u16, Malformed> {
    if u32::from(v) >> bits != 0 {
        return malformed(format!("{what} {v} past {bits} bits"));
    }
    Ok(v)
}

/// A mob's offset, packed in 6 bits.
fn offset(i: &mut In<'_>) -> Result<i8, Malformed> {
    let d = i8(i)?;
    if !(-32..32).contains(&d) {
        return malformed(format!("an offset of {d}"));
    }
    Ok(d)
}

/// A list's known entries, then its added ones to the end, each read by `added`.
fn mobs<T>(
    i: &mut In<'_>,
    mut added: impl FnMut(&mut In<'_>) -> Result<T, Malformed>,
) -> Result<(Vec<Known>, Vec<T>), Malformed> {
    let n = i.u8()?;
    let mut known = Vec::with_capacity(usize::from(n).min(i.left()));
    for _ in 0..n {
        known.push(match i.u8()? {
            KEPT => Known::Kept,
            MOVED => Known::Moved(within(u16::from(i.u8()?), 3, "a sprite")? as u8),
            TURNED => {
                let s = i.u8()?;
                if s >= 12 {
                    return malformed(format!("a turn to sprite {s}"));
                }
                Known::Turned(s)
            }
            REMOVED => Known::Removed,
            op => return malformed(format!("a known mob's op {op}")),
        });
    }
    let mut more = Vec::new();
    while i.left() > 0 {
        match i.u8()? {
            ADDED => more.push(added(i)?),
            op => return malformed(format!("an added mob's op {op}")),
        }
    }
    Ok((known, more))
}

fn damage(i: &mut In<'_>) -> Result<Damage, Malformed> {
    Ok(Damage { damage: i.u8()?, hits: i.u8()?, max: i.u8()? })
}

fn projectile(i: &mut In<'_>) -> Result<Projectile, Malformed> {
    Ok(Projectile { projectile: i.u16()?, victim: i.u16()? })
}

fn appearance(i: &mut In<'_>) -> Result<Appearance, Malformed> {
    let name = string(i)?;
    let n = i.u8()?;
    let mut worn = Vec::with_capacity(usize::from(n).min(i.left() / 2));
    for _ in 0..n {
        worn.push(i.u16()?);
    }
    Ok(Appearance {
        name,
        worn,
        hair: i.u8()?,
        top: i.u8()?,
        trousers: i.u8()?,
        skin: i.u8()?,
        combat_level: i.u8()?,
        skulled: flag(i)?,
        clan_tag: if flag(i)? { Some(string(i)?) } else { None },
        invisible: flag(i)?,
        invulnerable: flag(i)?,
        group: i.u8()?,
        crown: i32(i)?,
    })
}

fn player_shown(kind: u8, i: &mut In<'_>) -> Result<PlayerShown, Malformed> {
    Ok(match kind {
        0 => PlayerShown::Bubble(i.u16()?),
        1 => PlayerShown::Chat { crown: i32(i)?, text: string(i)? },
        6 => PlayerShown::QuestChat(string(i)?),
        7 => PlayerShown::MutedChat { crown: i32(i)?, muted: flag(i)?, tutorial: flag(i)?, text: string(i)? },
        2 => PlayerShown::Damage(damage(i)?),
        3 => PlayerShown::ProjectileAtNpc(projectile(i)?),
        4 => PlayerShown::ProjectileAtPlayer(projectile(i)?),
        5 => PlayerShown::Appearance(Box::new(appearance(i)?)),
        9 => PlayerShown::PartyHits { hits: i.u8()?, max: i.u8()? },
        _ => return malformed(format!("a player update of type {kind}")),
    })
}

fn npc_shown(kind: u8, i: &mut In<'_>) -> Result<NpcShown, Malformed> {
    Ok(match kind {
        1 => {
            let to = i.u16()?;
            NpcShown::Chat { to: (to != 0xFFFF).then_some(to), text: string(i)? }
        }
        2 => NpcShown::Damage(damage(i)?),
        3 => NpcShown::ProjectileAtNpc(projectile(i)?),
        4 => NpcShown::ProjectileAtPlayer(projectile(i)?),
        _ => return malformed(format!("an NPC update of type {kind}")),
    })
}

fn objects(i: &mut In<'_>) -> Result<Vec<Object>, Malformed> {
    let mut v = Vec::new();
    while i.left() > 0 {
        let id = i.u16()?;
        v.push(Object { id: (id != REMOVED_OBJECT).then_some(id), dx: i8(i)?, dy: i8(i)?, direction: i.u8()? });
    }
    Ok(v)
}

fn items(i: &mut In<'_>) -> Result<Vec<GroundItem>, Malformed> {
    let mut v = Vec::new();
    while i.left() > 0 {
        let op = match i.u8()? {
            0 => ItemOp::Added,
            1 => ItemOp::Removed,
            2 => ItemOp::OutOfRange,
            op => return malformed(format!("a ground item's op {op}")),
        };
        let id = within(i.u16()?, 15, "an item")?;
        if op == ItemOp::OutOfRange && id != 0 {
            return malformed(format!("an item {id} out of range"));
        }
        v.push(GroundItem { op, id, dx: i8(i)?, dy: i8(i)?, noted: flag(i)? });
    }
    Ok(v)
}

impl View {
    pub fn kind(&self) -> u8 {
        match self {
            View::Players(_) => PLAYERS,
            View::Npcs(_) => NPCS,
            View::PlayerUpdates { .. } => PLAYER_UPDATES,
            View::NpcUpdates { .. } => NPC_UPDATES,
            View::Scenery(_) => SCENERY,
            View::Boundaries(_) => BOUNDARIES,
            View::Items(_) => ITEMS,
            View::Clears(_) => CLEARS,
        }
    }

    /// A VIEW record of `kind` whose fields are `body`, all of it.
    pub fn read(kind: u8, body: &[u8]) -> Result<View, Malformed> {
        let i = &mut In::new(body);
        let view = match kind {
            PLAYERS => {
                let x = within(i.u16()?, 11, "an x")?;
                let y = within(i.u16()?, 13, "a y")?;
                let sprite = within(u16::from(i.u8()?), 4, "a sprite")? as u8;
                let (known, added) = mobs(i, |i| {
                    Ok(AddedPlayer {
                        index: within(i.u16()?, 11, "a player")?,
                        dx: offset(i)?,
                        dy: offset(i)?,
                        sprite: within(u16::from(i.u8()?), 4, "a sprite")? as u8,
                    })
                })?;
                View::Players(Players { x, y, sprite, known, added })
            }
            NPCS => {
                let (known, added) = mobs(i, |i| {
                    Ok(AddedNpc {
                        index: within(i.u16()?, 12, "an NPC")?,
                        dx: offset(i)?,
                        dy: offset(i)?,
                        sprite: within(u16::from(i.u8()?), 4, "a sprite")? as u8,
                        id: within(i.u16()?, 10, "an NPC id")?,
                    })
                })?;
                View::Npcs(Npcs { known, added })
            }
            PLAYER_UPDATES => {
                let count = i.u16()?;
                let mut updates = Vec::new();
                while i.left() > 0 {
                    let index = i.u16()?;
                    let kind = i.u8()?;
                    updates.push(PlayerUpdate { index, shown: player_shown(kind, i)? });
                }
                View::PlayerUpdates { count, updates }
            }
            NPC_UPDATES => {
                let count = i.u16()?;
                let mut updates = Vec::new();
                while i.left() > 0 {
                    let index = i.u16()?;
                    let kind = i.u8()?;
                    updates.push(NpcUpdate { index, shown: npc_shown(kind, i)? });
                }
                View::NpcUpdates { count, updates }
            }
            SCENERY => View::Scenery(objects(i)?),
            BOUNDARIES => View::Boundaries(objects(i)?),
            ITEMS => View::Items(items(i)?),
            CLEARS => {
                let mut v = Vec::new();
                while i.left() > 0 {
                    v.push(Clear { dx: i.u16()? as i16, dy: i.u16()? as i16 });
                }
                View::Clears(v)
            }
            _ => return malformed(format!("no VIEW record of kind {kind}")),
        };
        i.done()?;
        Ok(view)
    }

    /// The record, framed, on `o`. A list of more than 255 known mobs or worn sprites, or a record past 65,535 bytes,
    /// is a programming error.
    pub fn write(&self, o: &mut Out) {
        let start = o.0.len();
        o.u16(0).u8(self.kind());
        match self {
            View::Players(p) => {
                o.u16(p.x).u16(p.y).u8(p.sprite);
                known(o, &p.known);
                for a in &p.added {
                    o.u8(ADDED).u16(a.index).u8(a.dx as u8).u8(a.dy as u8).u8(a.sprite);
                }
            }
            View::Npcs(n) => {
                known(o, &n.known);
                for a in &n.added {
                    o.u8(ADDED).u16(a.index).u8(a.dx as u8).u8(a.dy as u8).u8(a.sprite).u16(a.id);
                }
            }
            View::PlayerUpdates { count, updates } => {
                o.u16(*count);
                for u in updates {
                    write_player_update(o, u);
                }
            }
            View::NpcUpdates { count, updates } => {
                o.u16(*count);
                for u in updates {
                    o.u16(u.index);
                    match &u.shown {
                        NpcShown::Chat { to, text } => {
                            o.u8(1).u16(to.unwrap_or(0xFFFF)).str(text);
                        }
                        NpcShown::Damage(d) => write_damage(o.u8(2), d),
                        NpcShown::ProjectileAtNpc(p) => write_projectile(o.u8(3), p),
                        NpcShown::ProjectileAtPlayer(p) => write_projectile(o.u8(4), p),
                    }
                }
            }
            View::Scenery(v) | View::Boundaries(v) => {
                for b in v {
                    o.u16(b.id.unwrap_or(REMOVED_OBJECT)).u8(b.dx as u8).u8(b.dy as u8).u8(b.direction);
                }
            }
            View::Items(v) => {
                for g in v {
                    let op = match g.op {
                        ItemOp::Added => 0,
                        ItemOp::Removed => 1,
                        ItemOp::OutOfRange => 2,
                    };
                    o.u8(op).u16(g.id).u8(g.dx as u8).u8(g.dy as u8).u8(u8::from(g.noted));
                }
            }
            View::Clears(v) => {
                for c in v {
                    o.u16(c.dx as u16).u16(c.dy as u16);
                }
            }
        }
        let size = o.0.len() - start;
        assert!(size <= usize::from(u16::MAX), "a VIEW record of {size} B");
        o.0[start..start + 2].copy_from_slice(&(size as u16).to_be_bytes());
    }
}

fn known(o: &mut Out, known: &[Known]) {
    assert!(known.len() <= 255, "{} known mobs", known.len());
    o.u8(known.len() as u8);
    for k in known {
        match *k {
            Known::Kept => o.u8(KEPT),
            Known::Moved(s) => o.u8(MOVED).u8(s),
            Known::Turned(s) => o.u8(TURNED).u8(s),
            Known::Removed => o.u8(REMOVED),
        };
    }
}

fn write_damage(o: &mut Out, d: &Damage) {
    o.u8(d.damage).u8(d.hits).u8(d.max);
}

fn write_projectile(o: &mut Out, p: &Projectile) {
    o.u16(p.projectile).u16(p.victim);
}

fn write_player_update(o: &mut Out, u: &PlayerUpdate) {
    o.u16(u.index);
    match &u.shown {
        PlayerShown::Bubble(item) => {
            o.u8(0).u16(*item);
        }
        PlayerShown::Chat { crown, text } => {
            o.u8(1).u32(*crown as u32).str(text);
        }
        PlayerShown::QuestChat(text) => {
            o.u8(6).str(text);
        }
        PlayerShown::MutedChat { crown, muted, tutorial, text } => {
            o.u8(7).u32(*crown as u32).u8(u8::from(*muted)).u8(u8::from(*tutorial)).str(text);
        }
        PlayerShown::Damage(d) => write_damage(o.u8(2), d),
        PlayerShown::ProjectileAtNpc(p) => write_projectile(o.u8(3), p),
        PlayerShown::ProjectileAtPlayer(p) => write_projectile(o.u8(4), p),
        PlayerShown::Appearance(a) => {
            assert!(a.worn.len() <= 255, "{} worn sprites", a.worn.len());
            o.u8(5).str(&a.name).u8(a.worn.len() as u8);
            for w in &a.worn {
                o.u16(*w);
            }
            o.u8(a.hair).u8(a.top).u8(a.trousers).u8(a.skin).u8(a.combat_level).u8(u8::from(a.skulled));
            match &a.clan_tag {
                Some(tag) => o.u8(1).str(tag),
                None => o.u8(0),
            };
            o.u8(u8::from(a.invisible)).u8(u8::from(a.invulnerable)).u8(a.group).u32(a.crown as u32);
        }
        PlayerShown::PartyHits { hits, max } => {
            o.u8(9).u8(*hits).u8(*max);
        }
    }
}

#[cfg(test)]
mod tests;
