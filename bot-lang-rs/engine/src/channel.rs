//! The engine's self-hosted world (docs/self-hosted-bots.md §3.3): its seats are hosted-family channels of a launcher
//! link, which carries no WORLD section, and each seat knows the world only by the VIEW records its client's view gave
//! it. A seat's `ClientView` keeps them as the custom client keeps its lists (`PacketHandler`'s players, NPCs, objects,
//! walls and ground items), and the world's tables (`ChannelWorld`) are made from its seats' views alone: something no
//! seat of the process sees is nowhere in them. A script reads only what a player's client is shown (D5).
//! A deliberate deviation (design §2, D-hosted-family).

use crate::link::world::{LINE_MUTED, LINE_TO_NPC, LINE_TO_PLAYER, LINE_TUTORIAL, Line};
use crate::link::{Malformed, SeatTick};
use crate::realm::Realm;
use crate::tables::{self, Mob, Tables};
use fastrsc_engine_link::view::{self, Appearance, Damage, ItemOp, Known, NpcShown, PlayerShown, View};
use std::collections::{BTreeMap, HashMap};

/// The index an NPC's line to no one names (`link::world`'s).
const NO_INDEX: u16 = 0xFFFF;

/// A mob its client holds: its index, its NPC id (0 for a player), its tile and its sprite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub index: u16,
    pub id: u16,
    pub x: u16,
    pub y: u16,
    pub sprite: u8,
}

/// An object its client holds: its tile, its id (none for one the world removed there) and its direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Object {
    pub x: u16,
    pub y: u16,
    pub id: Option<u16>,
    pub dir: u8,
}

/// What one seat's client holds of the world, kept from its VIEW records; and what its view's updates showed this tick.
#[derive(Clone, Debug, Default)]
pub struct ClientView {
    /// Its own player's tile and sprite, as its players list last gave them, else its SEAT's tile.
    pub x: u16,
    pub y: u16,
    pub sprite: u8,
    /// The players and the NPCs its lists hold, in their order.
    pub players: Vec<Held>,
    pub npcs: Vec<Held>,
    /// Each player's last appearance, by index, while its list holds it: its own's too.
    pub looks: HashMap<u16, Appearance>,
    /// The scenery and the boundaries it was sent, the removals among them, in the order sent.
    pub scenery: Vec<Object>,
    pub walls: Vec<Object>,
    /// The ground items it holds: tile and id.
    pub items: Vec<(u16, u16, u16)>,
    /// This tick's: the players' chat, each with the flags of `link::world`'s lines; the NPCs' chat; the hits shown,
    /// a party member's restored hits among the players'; the players whose appearance came.
    pub chats: Vec<(u16, Line)>,
    pub npc_chats: Vec<(u16, Line)>,
    pub player_hits: Vec<(u16, Damage)>,
    pub party_hits: Vec<(u16, u8, u8)>,
    pub npc_hits: Vec<(u16, Damage)>,
    pub looked: Vec<u16>,
}

/// The tile a step of `sprite` leads to from (x, y), as the client moves a mob (`PacketHandler`'s `showNPCs`).
fn stepped(x: u16, y: u16, sprite: u8) -> (u16, u16) {
    let dx: i32 = match sprite {
        1..=3 => 1,
        5..=7 => -1,
        _ => 0,
    };
    let dy: i32 = match sprite {
        3..=5 => 1,
        0 | 1 | 7 => -1,
        _ => 0,
    };
    ((x as i32 + dx) as u16, (y as i32 + dy) as u16)
}

fn at(x: u16, d: i32) -> u16 {
    (x as i32 + d) as u16
}

/// Whether (x, y) is in the 8 by 8 region of (rx, ry), each a tile shifted down by 3.
fn in_region(x: u16, y: u16, rx: u16, ry: u16) -> bool {
    x >> 3 == rx && y >> 3 == ry
}

impl ClientView {
    /// Its player out of the world: the client's lists start again at its next login.
    pub fn logged_out(&mut self) {
        *self = ClientView::default();
    }

    /// A seat's VIEW records of a tick, its player at (x, y) as the tick ended, applied in order, as its client
    /// applies the packets they are of.
    pub fn apply(&mut self, x: u16, y: u16, views: &[View]) -> Result<(), Malformed> {
        self.chats.clear();
        self.npc_chats.clear();
        self.player_hits.clear();
        self.party_hits.clear();
        self.npc_hits.clear();
        self.looked.clear();
        (self.x, self.y) = (x, y);
        for v in views {
            self.view(v)?;
        }
        Ok(())
    }

    fn view(&mut self, v: &View) -> Result<(), Malformed> {
        match v {
            View::Players(p) => {
                (self.x, self.y, self.sprite) = (p.x, p.y, p.sprite);
                let looks = &mut self.looks;
                mobs(&mut self.players, &p.known, "players", |i| {
                    looks.remove(&i);
                })?;
                for a in &p.added {
                    let (x, y) = (at(self.x, a.dx as i32), at(self.y, a.dy as i32));
                    self.players.push(Held { index: a.index, id: 0, x, y, sprite: a.sprite });
                }
            }
            View::Npcs(n) => {
                mobs(&mut self.npcs, &n.known, "NPCs", |_| {})?;
                for a in &n.added {
                    let (x, y) = (at(self.x, a.dx as i32), at(self.y, a.dy as i32));
                    self.npcs.push(Held { index: a.index, id: a.id, x, y, sprite: a.sprite });
                }
            }
            View::PlayerUpdates { updates, .. } => {
                for u in updates {
                    match &u.shown {
                        PlayerShown::Chat { text, .. } => self.chats.push((u.index, line(0, text))),
                        PlayerShown::QuestChat(text) => self.chats.push((u.index, line(LINE_TO_NPC, text))),
                        PlayerShown::MutedChat { muted, tutorial, text, .. } => {
                            let flags = if *muted { LINE_MUTED } else { 0 } | if *tutorial { LINE_TUTORIAL } else { 0 };
                            self.chats.push((u.index, line(flags, text)));
                        }
                        PlayerShown::Damage(d) => self.player_hits.push((u.index, *d)),
                        PlayerShown::PartyHits { hits, max } => self.party_hits.push((u.index, *hits, *max)),
                        PlayerShown::Appearance(a) => {
                            self.looks.insert(u.index, (**a).clone());
                            self.looked.push(u.index);
                        }
                        PlayerShown::Bubble(_)
                        | PlayerShown::ProjectileAtNpc(_)
                        | PlayerShown::ProjectileAtPlayer(_) => {}
                    }
                }
            }
            View::NpcUpdates { updates, .. } => {
                for u in updates {
                    match &u.shown {
                        NpcShown::Chat { to, text } => {
                            let to = to.unwrap_or(NO_INDEX);
                            let flags = if to == NO_INDEX { 0 } else { LINE_TO_PLAYER };
                            self.npc_chats.push((u.index, Line { flags, to, text: text.clone() }));
                        }
                        NpcShown::Damage(d) => self.npc_hits.push((u.index, *d)),
                        NpcShown::ProjectileAtNpc(_) | NpcShown::ProjectileAtPlayer(_) => {}
                    }
                }
            }
            View::Scenery(objects) => {
                for o in objects {
                    let (x, y) = (at(self.x, o.dx as i32), at(self.y, o.dy as i32));
                    self.scenery.retain(|s| (s.x, s.y) != (x, y));
                    self.scenery.push(Object { x, y, id: o.id, dir: o.direction });
                }
            }
            View::Boundaries(objects) => {
                for o in objects {
                    let (x, y) = (at(self.x, o.dx as i32), at(self.y, o.dy as i32));
                    self.walls.retain(|w| (w.x, w.y, w.dir) != (x, y, o.direction));
                    self.walls.push(Object { x, y, id: o.id, dir: o.direction });
                }
            }
            View::Items(items) => {
                for g in items {
                    let (x, y) = (at(self.x, g.dx as i32), at(self.y, g.dy as i32));
                    match g.op {
                        ItemOp::Added => self.items.push((x, y, g.id)),
                        ItemOp::Removed => {
                            if let Some(k) = self.items.iter().position(|&i| i == (x, y, g.id)) {
                                self.items.remove(k);
                            }
                        }
                        ItemOp::OutOfRange => self.items.retain(|&(ix, iy, _)| !in_region(ix, iy, x >> 3, y >> 3)),
                    }
                }
            }
            View::Clears(regions) => {
                for c in regions {
                    let (rx, ry) = (at(self.x, c.dx as i32) >> 3, at(self.y, c.dy as i32) >> 3);
                    self.items.retain(|&(x, y, _)| !in_region(x, y, rx, ry));
                    self.scenery.retain(|o| !in_region(o.x, o.y, rx, ry));
                    self.walls.retain(|o| !in_region(o.x, o.y, rx, ry));
                }
            }
        }
        Ok(())
    }

    /// Its own player's last appearance, by its index.
    pub fn own_look(&self, index: u16) -> Option<&Appearance> {
        self.looks.get(&index)
    }
}

fn line(flags: u8, text: &str) -> Line {
    Line { flags, to: NO_INDEX, text: text.to_owned() }
}

/// A mob list's known entries applied to `held`, in its order: kept, stepped, turned or removed (`gone` told of each
/// removed). A list whose entries are not the mobs it holds is malformed.
fn mobs(held: &mut Vec<Held>, known: &[Known], what: &str, mut gone: impl FnMut(u16)) -> Result<(), Malformed> {
    if known.len() != held.len() {
        return Err(Malformed(format!("a {what} list of {} known, its client holding {}", known.len(), held.len())));
    }
    let mut k = 0;
    held.retain_mut(|m| {
        let keep = match known[k] {
            Known::Kept => true,
            Known::Moved(s) => {
                (m.x, m.y) = stepped(m.x, m.y, s);
                m.sprite = s;
                true
            }
            Known::Turned(s) => {
                m.sprite = s;
                true
            }
            Known::Removed => {
                gone(m.index);
                false
            }
        };
        k += 1;
        keep
    });
    Ok(())
}

/// A seat's records split: its VIEW records, read, and the others as they came.
pub fn split(records: &[u8]) -> Result<(Vec<View>, Vec<u8>), Malformed> {
    let mut rest = Vec::with_capacity(records.len());
    let mut at = 0;
    while at < records.len() {
        if records.len() - at < 3 {
            return Err(Malformed("a record cut short".into()));
        }
        let size = u16::from_be_bytes([records[at], records[at + 1]]) as usize;
        if size < 3 || at + size > records.len() {
            return Err(Malformed(format!("a record of {size} bytes")));
        }
        if !view::is_view(records[at + 2]) {
            rest.extend_from_slice(&records[at..at + size]);
        }
        at += size;
    }
    Ok((view::views(records)?, rest))
}

/// Seat `seat`'s ground items' looker on a `ChannelWorld`: the owner its items are held as, never a name's hash.
pub fn looker(seat: u32) -> u64 {
    1 << 63 | seat as u64
}

/// A world as its seats' views show it: their tables made from what their clients hold, each seat's view by its seat.
pub struct ChannelWorld<'r, 'w> {
    pub realm: &'r Realm<'w>,
    tables: Tables,
    /// The tick under way: the one after the views'.
    tick: u32,
    views: BTreeMap<u32, ClientView>,
}

impl<'r, 'w> ChannelWorld<'r, 'w> {
    pub fn new(realm: &'r Realm<'w>) -> ChannelWorld<'r, 'w> {
        ChannelWorld { realm, tables: Tables::default(), tick: 0, views: BTreeMap::new() }
    }

    /// Seat `seat`'s view; none for a seat not seen in the world.
    pub fn view(&self, seat: u32) -> Option<&ClientView> {
        self.views.get(&seat)
    }

    /// A seat gone: its view with it.
    pub fn forget(&mut self, seat: u32) {
        self.views.remove(&seat);
    }

    /// Tick `tick` ended with `seats`' messages: each one's VIEW records applied to its view and taken from its records,
    /// which keep the rest; then the tables made of the views. A seat whose records do not read is named with why: its
    /// view is dropped, and the others' go on.
    pub fn ended(&mut self, tick: u32, seats: &mut [SeatTick]) -> Vec<(u32, Malformed)> {
        let mut bad = Vec::new();
        for s in seats.iter_mut() {
            let v = self.views.entry(s.seat).or_default();
            if !s.in_world() {
                v.logged_out();
            }
            let applied = split(&s.records).and_then(|(views, rest)| {
                s.records = rest;
                v.apply(s.x, s.y, &views)
            });
            if let Err(e) = applied {
                v.logged_out();
                s.records.clear();
                bad.push((s.seat, e));
            }
        }
        self.tick = tick.wrapping_add(1);
        let index = |s: &SeatTick| s.in_world().then_some((s.seat, s.index, s.x, s.y));
        let own: Vec<(u32, u16, u16, u16)> = seats.iter().filter_map(index).collect();
        self.build(&own);
        bad
    }

    /// Its tables of the views: the baked placement with each object its seats' clients hold where it differs; the
    /// mobs they hold, and their own players; and the ground items each seat's client holds, as its own alone
    /// (`looker`), so that a seat is shown none another's client holds.
    fn build(&mut self, own: &[(u32, u16, u16, u16)]) {
        let (realm, t) = (self.realm, &mut self.tables);
        t.begin(&realm.place, self.tick);
        let mut scenery: BTreeMap<(u16, u16), Option<(u16, u8)>> = BTreeMap::new();
        let mut walls: BTreeMap<(u16, u16, u8), Option<u16>> = BTreeMap::new();
        let mut npcs: BTreeMap<u16, Held> = BTreeMap::new();
        let mut players: BTreeMap<u16, Held> = BTreeMap::new();
        for v in self.views.values() {
            for o in &v.scenery {
                scenery.insert((o.x, o.y), o.id.map(|id| (id, o.dir)));
            }
            for o in &v.walls {
                walls.insert((o.x, o.y, o.dir), o.id);
            }
            for n in &v.npcs {
                npcs.entry(n.index).or_insert(*n);
            }
            for p in &v.players {
                players.entry(p.index).or_insert(*p);
            }
        }
        for &(seat, index, x, y) in own {
            let sprite = self.views.get(&seat).map_or(0, |v| v.sprite);
            players.insert(index, Held { index, id: 0, x, y, sprite });
        }
        for (&(x, y), &now) in &scenery {
            let baked = realm.scenery_on(x, y);
            let was = baked.map(|i| {
                let p = &realm.place.scenery[i as usize];
                (p.id, p.dir)
            });
            if was == now {
                continue;
            }
            if let Some(i) = baked {
                t.scenery_gone(i);
            }
            if let Some((id, dir)) = now {
                let (w, h) = realm.defs.scenery.get(id as usize).map_or((1, 1), |d| (d.width, d.height));
                t.scenery_added(id, x, y, dir, w, h);
            }
        }
        for (&(x, y, dir), &now) in &walls {
            let baked = realm.wall_on(x, y, dir);
            if baked.map(|i| realm.place.walls[i as usize].id) == now {
                continue;
            }
            if let Some(i) = baked {
                t.wall_gone(i);
            }
            if let Some(id) = now {
                t.wall_added(id, x, y, dir);
            }
        }
        let fighting = |sprite: u8| sprite >= crate::hosted::FIGHTING_SPRITE;
        let mut spawns = realm.place.spawns.len();
        for n in npcs.values() {
            spawns = spawns.max(n.index as usize + 1);
            t.add_npc(Mob { index: n.index, id: n.id, x: n.x, y: n.y, fighting: fighting(n.sprite) });
        }
        for p in players.values() {
            t.add_player(Mob { index: p.index, id: 0, x: p.x, y: p.y, fighting: fighting(p.sprite) });
        }
        for (&seat, v) in &self.views {
            for &(x, y, id) in &v.items {
                t.add_ground(tables::Item {
                    x,
                    y,
                    id,
                    owner: looker(seat),
                    killer: 0,
                    killed_by: 0,
                    party: 0,
                    owner_only: true,
                    public_at: tables::NEVER_PUBLIC,
                });
            }
        }
        t.finish(spawns);
    }
}

impl crate::World for ChannelWorld<'_, '_> {
    fn tick(&self) -> u32 {
        self.tick
    }

    fn realm(&self) -> &Realm<'_> {
        self.realm
    }

    fn tables(&self) -> &Tables {
        &self.tables
    }
}

#[cfg(test)]
mod tests;
