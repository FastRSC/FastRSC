//! What a seat's client is shown of the mobs round it where they crowd, as a socket's custom client is: the overheads
//! its client has slots for, a health bar, a bubble, a chat line and a projectile each (deliberate deviations, design
//! §2, U254, U255, U256, U261), the chat lines that waited for room, and the appearances its buffer had no room for,
//! which wait for the next tick (U101). ViewUpdater's `updatePlayers`' and `updateNpcs`' intake,
//! `updatePlayerAppearances` and `updateNpcAppearances` with their caps, and the custom ViewGenerator's `playerUpdates`
//! in its PlayerUpdateFrame, made of the world's mirror. The server keeps none of this for a hosted seat, whose view it
//! sends nowhere; the engine keeps it so that a script reads only what a socket's client would have been shown.
//!
//! The rules are the server's own, shared (`fastrsc_engine_link::overheads`). Where the engine cannot follow the
//! server: an update content makes mid-tick (an admin's command) is not seen, so a tick's caps are taken once; a line
//! that waited is sized by its speaker's place when it was said, not when it is sent; and a projectile whose victim left
//! the world in its tick, which the feed does not carry, is not counted.

use crate::link::world::{
    LINE_MUTED, LINE_TO_NPC, LINE_TO_PLAYER, LINE_TUTORIAL, Line, Mirror, Npc, Opponent, Player, SHOT_AT_NPC,
};
use crate::seen::{Seen, Viewer, is_admin};
use fastrsc_engine_link::overheads::{self, BARS, BUBBLES, CHAT, KINDS, Overheads, PROJECTILES, Speaker, Stamps};

/// The custom client's slots of each kind of overhead, and of projectiles in its scene (ClientProfile's
/// `CUSTOM_OVERHEADS`, `PROJECTILE_SLOTS`).
pub const OVERHEAD_SLOTS: i32 = 150;
pub const PROJECTILE_SLOTS: i32 = 50;

/// The custom client's read buffer, a packet's opcode and payload (ClientProfile's `CUSTOM_PACKET_BUFFER`).
pub const PACKET_LIMIT: i32 = 30_000;

/// A player as the overheads name one: its index and its name's hash. An NPC: its index and its id.
type P = (u16, u64);
type N = (u16, u16);

/// A seat's client's overheads, its lines waiting and its appearances waiting, kept from tick to tick; and what the
/// tick's updates showed it.
#[derive(Default)]
pub struct Crowd {
    ov: Overheads<P, N, Line>,
    /// The appearances its buffer had no room for, in their order, each the player's index and hash.
    deferred: Vec<P>,
    /// The tick's: whether it was sent a player update.
    pub sent: bool,
    /// The players whose damage it was shown, in the update's order, and by index.
    pub bars: Vec<u16>,
    bars_by_index: Vec<u16>,
    /// The players' chat lines it was shown, in the update's order: the speaker's index and the line.
    pub chats: Vec<(u16, Line)>,
    /// The NPCs whose damage it was shown, and their chat lines.
    pub npc_bars: Vec<u16>,
    pub npc_chats: Vec<(u16, Line)>,
}

/// What one tick's caps work in, the thread's: the update's lists and marks.
#[derive(Default)]
struct Scratch {
    bubbles: Vec<u16>,
    shots: Vec<u16>,
    now: Vec<u16>,
    chats: Vec<(u16, Option<Line>)>,
    looks: Vec<usize>,
    carriers: Vec<u16>,
    fresh: Vec<i64>,
    keep: Vec<bool>,
    queued: Stamps,
    shown: Stamps,
    held: Stamps,
    stamp: i64,
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::default();
}

fn slots() -> [i32; KINDS] {
    overheads::slots(OVERHEAD_SLOTS, PROJECTILE_SLOTS)
}

/// Whether `ref_` names the player of index `i`, or the NPC.
fn names(r: u32, npc: bool, i: u16) -> bool {
    match Opponent::of(r) {
        Some(Opponent::Player(k)) => !npc && k == i,
        Some(Opponent::Npc(k)) => npc && k == i,
        None => false,
    }
}

/// ViewUpdater's `fights`: whether the mob fights the viewer `me` of index `index`, its opponent or the one whose
/// opponent it is.
fn fights(me: &Player, index: u16, mob_opponent: u32, npc: bool, mob: u16) -> bool {
    names(me.opponent, npc, mob) || names(mob_opponent, false, index)
}

/// ViewUpdater's `distance`.
fn distance(me: &Player, x: u16, y: u16) -> i64 {
    (me.x.abs_diff(x).max(me.y.abs_diff(y)) as i64).min(0x7FFF)
}

/// The bytes the custom client's chat entry of `l` takes (ViewGenerator's `chat`): update types 1, 6 and 7, muted chat's
/// text an admin's only.
fn chat_bytes(l: &Line, admin: bool) -> i32 {
    let typ = if l.flags & LINE_TO_NPC != 0 {
        6
    } else if l.flags & (LINE_TUTORIAL | LINE_MUTED) != 0 {
        7
    } else if l.flags & LINE_TO_PLAYER != 0 {
        6
    } else {
        1
    };
    let text = if typ != 7 || admin { l.text.len() as i32 } else { 0 };
    3 + if typ == 6 { 0 } else { 4 } + if typ == 7 { 2 } else { 0 } + text + 1
}

/// A packet's length as PlayerUpdateFrame keeps it: its opcode and payload, its count so far.
struct Frame {
    len: i32,
    count: i32,
}

impl Frame {
    fn begin() -> Frame {
        Frame { len: 3, count: 0 }
    }

    /// An entry the tick must send: one past the buffer goes in another packet.
    fn entry(&mut self, n: i32) {
        self.len += n;
        if self.len > PACKET_LIMIT && self.count > 0 {
            *self = Frame { len: 3 + n, count: 0 };
        }
        self.count += 1;
    }
}

impl Crowd {
    /// Whether the tick showed it the damage of the player of index `i`.
    pub fn bar_shown(&self, i: u16) -> bool {
        self.bars_by_index.binary_search(&i).is_ok()
    }

    /// Whether the player `p` of index `i` may come into the view (`Overheads::may_add_player`).
    pub fn admit_player(&mut self, m: &Mirror, v: &Viewer, i: u16, p: &Player) -> bool {
        let Some(me) = m.players.get(&v.index) else { return true };
        self.ov.may_add_player(i as i32, fights(me, v.index, p.opponent, false, i), &slots())
    }

    /// Whether the NPC `n` of index `i` may come into the view.
    pub fn admit_npc(&mut self, m: &Mirror, v: &Viewer, i: u16, n: &Npc) -> bool {
        let Some(me) = m.players.get(&v.index) else { return true };
        self.ov.may_add_npc((i, n.id), i as i32, fights(me, v.index, n.opponent, true, i), &slots())
    }

    /// The tick's player update, after the players' list (`Seen::update_players`) and the players `heard`
    /// (`Seen::heard_players`): the overheads within the client's slots, the lines that waited, the appearances within
    /// its buffer, each sent marked in `seen` and the rest left due.
    pub fn players(&mut self, m: &Mirror, seen: &mut Seen, v: &Viewer, heard: &[u16], tick: u32) {
        SCRATCH.with_borrow_mut(|sc| self.players_in(m, seen, v, heard, tick, sc))
    }

    fn players_in(&mut self, m: &Mirror, seen: &mut Seen, v: &Viewer, heard: &[u16], tick: u32, sc: &mut Scratch) {
        self.sent = false;
        self.bars.clear();
        self.bars_by_index.clear();
        self.chats.clear();
        let Some(me) = m.players.get(&v.index) else { return };
        let slots = slots();
        self.ov.tick_players(|k| seen.player_set.binary_search(&(k as u16)).is_ok(), tick as i64);
        let at_me = |c: u16| m.shot(false, c).is_some_and(|s| s.kinds & SHOT_AT_NPC == 0 && s.victim == v.index);
        sc.bubbles.clear();
        sc.shots.clear();
        sc.looks.clear();
        sc.stamp += 1;
        let st = sc.stamp;
        if me.bubbled {
            sc.bubbles.push(v.index);
        }
        if m.shot(false, v.index).is_some() {
            sc.shots.push(v.index);
        }
        if me.damage.is_some() {
            self.bars.push(v.index);
        }
        let own_look = me.look_sent;
        for (k, hash) in std::mem::take(&mut self.deferred) {
            let Some(place) = seen.place(k).filter(|&at| seen.players[at].hash == hash) else { continue };
            if seen.players[place].due && sc.queued.get(k as i32) != st {
                sc.queued.set(k as i32, st);
                sc.looks.push(place);
            }
        }
        for (place, h) in seen.players.iter().enumerate() {
            let Some(p) = m.players.get(&h.index) else { continue };
            if p.bubbled {
                sc.bubbles.push(h.index);
            }
            if p.shot {
                sc.shots.push(h.index);
            }
            if p.damage.is_some() {
                self.bars.push(h.index);
            }
            if h.due && sc.queued.get(h.index as i32) != st {
                sc.queued.set(h.index as i32, st);
                sc.looks.push(place);
            }
        }
        let player = |i: u16| m.players.get(&i);
        let fight = |i: u16| player(i).is_some_and(|p| fights(me, v.index, p.opponent, false, i));
        let place_of = |i: u16| player(i).map_or((0, 0), |p| (p.x, p.y));
        // Deliberate deviations (design §2, U254, U255, U256): each kind within the client's slots.
        let mut bubbles = std::mem::take(&mut sc.bubbles);
        self.cap(sc, m, &mut bubbles, BUBBLES, v.index, me, |_| false, place_of, false);
        sc.bubbles = bubbles;
        let mut bars = std::mem::take(&mut self.bars);
        self.cap(sc, m, &mut bars, BARS, v.index, me, fight, place_of, false);
        self.bars = bars;
        self.cap_chats(sc, m, seen, v, heard, slots[CHAT]);
        // A deliberate deviation (design §2, U261): the projectiles in flight within the client's slots for them.
        let mut shots = std::mem::take(&mut sc.shots);
        self.cap(sc, m, &mut shots, PROJECTILES, v.index, me, at_me, place_of, false);
        sc.shots = shots;
        let count =
            sc.bubbles.len() + sc.chats.len() + self.bars.len() + sc.shots.len() + sc.looks.len() + own_look as usize;
        if !v.logged_in || count == 0 {
            return;
        }
        self.sent = true;
        let admin = is_admin(v.group);
        let mut f = Frame::begin();
        for _ in &sc.bubbles {
            f.entry(5);
        }
        for (i, waited) in &sc.chats {
            let line = waited.as_ref().or_else(|| player(*i).and_then(|p| p.line.as_ref()));
            f.entry(line.map_or(0, |l| chat_bytes(l, admin)));
        }
        for _ in &self.bars {
            f.entry(6);
        }
        for _ in &sc.shots {
            f.entry(7);
        }
        // PlayerUpdateFrame's `appearances`: once one does not fit, every later one but the pinned waits, those that carry a
        // line or a bubble the first appearance of their players.
        let mut pinned = false;
        sc.carriers.clear();
        sc.carriers.extend(sc.chats.iter().map(|c| c.0).chain(sc.bubbles.iter().copied()));
        sc.carriers.sort_unstable();
        let carries = |i: u16| sc.carriers.binary_search(&i).is_ok();
        if own_look {
            f.len += me.look_bytes as i32;
            f.count += 1;
            if f.len > PACKET_LIMIT {
                f.len -= me.look_bytes as i32;
                f.count -= 1;
                pinned = true;
                f.entry(me.look_bytes as i32);
            }
        }
        for &place in &sc.looks {
            let h = &seen.players[place];
            let Some(p) = m.players.get(&h.index) else { continue };
            let n = p.look_bytes as i32;
            let send = if pinned {
                h.unsent && carries(h.index)
            } else if f.len + n > PACKET_LIMIT {
                pinned = true;
                h.unsent && carries(h.index)
            } else {
                f.len += n;
                f.count += 1;
                continue_sent(seen, place, p);
                continue;
            };
            if send {
                f.entry(n);
                continue_sent(seen, place, p);
            } else {
                self.deferred.push((h.index, h.hash));
            }
        }
        seen.index_skulls();
        self.bars_by_index.clone_from(&self.bars);
        self.bars_by_index.sort_unstable();
        for (i, waited) in sc.chats.drain(..) {
            if let Some(l) = waited.or_else(|| player(i).and_then(|p| p.line.clone())) {
                self.chats.push((i, l));
            }
        }
    }

    /// The tick's NPC update, after the NPCs' list (`Seen::update_npcs`): its bars, lines and projectiles within the
    /// client's slots.
    pub fn npcs(&mut self, m: &Mirror, seen: &Seen, v: &Viewer, tick: u32) {
        SCRATCH.with_borrow_mut(|sc| self.npcs_in(m, seen, v, tick, sc))
    }

    fn npcs_in(&mut self, m: &Mirror, seen: &Seen, v: &Viewer, tick: u32, sc: &mut Scratch) {
        self.npc_bars.clear();
        self.npc_chats.clear();
        let Some(me) = m.players.get(&v.index) else { return };
        let slots = slots();
        self.ov.tick_npcs(
            |(k, id)| seen.npc_set.binary_search(&k).is_ok() && m.npcs.get(&k).is_some_and(|n| n.id == id),
            tick as i64,
        );
        let mut bars = Vec::new();
        sc.now.clear();
        sc.shots.clear();
        for &i in &seen.npcs {
            let Some(n) = m.npcs.get(&i) else { continue };
            if n.line.is_some() {
                sc.now.push(i);
            }
            if n.damage.is_some() {
                bars.push(i);
            }
            if m.shot(true, i).is_some() {
                sc.shots.push(i);
            }
        }
        let place_of = |i: u16| m.npcs.get(&i).map_or((0, 0), |n| (n.x, n.y));
        let fight = |i: u16| m.npcs.get(&i).is_some_and(|n| fights(me, v.index, n.opponent, true, i));
        let at_me = |i: u16| m.shot(true, i).is_some_and(|s| s.kinds & SHOT_AT_NPC == 0 && s.victim == v.index);
        self.cap(sc, m, &mut bars, BARS, v.index, me, fight, place_of, true);
        self.npc_bars = bars;
        self.cap_npc_chats(sc, m, seen, v, slots[CHAT]);
        let mut shots = std::mem::take(&mut sc.shots);
        self.cap(sc, m, &mut shots, PROJECTILES, v.index, me, at_me, place_of, true);
        sc.shots = shots;
    }

    /// ViewUpdater's `capPlayers`, `capNpcBars` and `capShots`: of `list`'s mobs of `kind`, the viewer's own, those
    /// live already or `pinned`, then the rest nearest first, the view's order between those as near, as far as the
    /// slots go.
    #[allow(clippy::too_many_arguments)]
    fn cap(
        &mut self,
        sc: &mut Scratch,
        m: &Mirror,
        list: &mut Vec<u16>,
        kind: usize,
        index: u16,
        me: &Player,
        pinned: impl Fn(u16) -> bool,
        place: impl Fn(u16) -> (u16, u16),
        npc: bool,
    ) {
        let slots = slots()[kind];
        sc.keep.clear();
        sc.fresh.clear();
        for (k, &q) in list.iter().enumerate() {
            let live = if npc { self.ov.is_live_npc(kind, q as i32) } else { self.ov.is_live_player(kind, q as i32) };
            let keep = if !npc && q == index {
                true
            } else if live || pinned(q) {
                self.show(m, kind, q, npc, true, slots)
            } else {
                let (x, y) = place(q);
                sc.fresh.push(distance(me, x, y) << 16 | k as i64);
                false
            };
            sc.keep.push(keep);
        }
        if sc.fresh.len() as i32 > self.ov.room(kind, slots) {
            sc.fresh.sort_unstable();
        }
        for j in 0..sc.fresh.len() {
            let k = (sc.fresh[j] & 0xFFFF) as usize;
            sc.keep[k] = self.show(m, kind, list[k], npc, false, slots);
        }
        let mut k = 0;
        list.retain(|_| {
            k += 1;
            sc.keep[k - 1]
        });
    }

    fn show(&mut self, m: &Mirror, kind: usize, q: u16, npc: bool, pinned: bool, slots: i32) -> bool {
        if npc {
            let id = m.npcs.get(&q).map_or(0, |n| n.id);
            self.ov.show_npc(kind, (q, id), q as i32, pinned, slots)
        } else {
            self.ov.show_player(kind, q as i32, pinned, slots)
        }
    }

    /// ViewUpdater's `capPlayerChats`: the viewer's own line; then those that waited and find room now, each speaker's
    /// oldest; then the lines said now, each that finds its speaker shown or a slot free and none of its speaker's
    /// waiting. The rest wait.
    fn cap_chats(&mut self, sc: &mut Scratch, m: &Mirror, seen: &Seen, v: &Viewer, heard: &[u16], slots: i32) {
        sc.chats.clear();
        let mut from = 0;
        if heard.first() == Some(&v.index) {
            sc.chats.push((v.index, None));
            from = 1;
        }
        sc.stamp += 1;
        let st = sc.stamp;
        let to_me = |l: &Line| l.flags & LINE_TO_PLAYER != 0 && l.to == v.index;
        if self.ov.waiting() > 0 {
            let chats = &mut sc.chats;
            self.ov.show_waiting_players(
                |(i, hash), k| k == i as i32 && seen.player(i).is_some_and(|h| h.hash == hash),
                to_me,
                slots,
                |(i, _), line| chats.push((i, Some(line))),
                &mut sc.shown,
                &mut sc.held,
                st,
            );
        }
        for &q in &heard[from..] {
            let k = q as i32;
            let (Some(p), Some(h)) = (m.players.get(&q), seen.player(q)) else { continue };
            let Some(line) = &p.line else { continue };
            if sc.shown.get(k) == st || sc.held.get(k) == st || !self.ov.show_player(CHAT, k, to_me(line), slots) {
                self.ov.hold(Speaker::Player((q, h.hash)), k, line, slots);
                sc.held.set(k, st);
            } else {
                sc.chats.push((q, None));
            }
        }
    }

    /// ViewUpdater's `capNpcChats`, of the NPCs' lines.
    fn cap_npc_chats(&mut self, sc: &mut Scratch, m: &Mirror, seen: &Seen, v: &Viewer, slots: i32) {
        sc.stamp += 1;
        let st = sc.stamp;
        let to_me = |l: &Line| l.flags & LINE_TO_PLAYER != 0 && l.to == v.index;
        if self.ov.waiting() > 0 {
            let chats = &mut self.npc_chats;
            self.ov.show_waiting_npcs(
                |(i, id), k| {
                    k == i as i32
                        && seen.npc_set.binary_search(&i).is_ok()
                        && m.npcs.get(&i).is_some_and(|n| n.id == id)
                },
                to_me,
                slots,
                |(i, _), line| chats.push((i, line)),
                &mut sc.shown,
                &mut sc.held,
                st,
            );
        }
        for k in 0..sc.now.len() {
            let q = sc.now[k];
            let Some(n) = m.npcs.get(&q) else { continue };
            let Some(line) = &n.line else { continue };
            let i = q as i32;
            if sc.shown.get(i) == st
                || sc.held.get(i) == st
                || !self.ov.show_npc(CHAT, (q, n.id), i, to_me(line), slots)
            {
                self.ov.hold(Speaker::Npc((q, n.id)), i, line, slots);
                sc.held.set(i, st);
            } else {
                self.npc_chats.push((q, line.clone()));
            }
        }
    }
}

/// The appearance of `p`, at `place` in `seen`, sent.
fn continue_sent(seen: &mut Seen, place: usize, p: &Player) {
    seen.players[place].looked(p);
}
