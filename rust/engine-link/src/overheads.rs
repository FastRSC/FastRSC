//! What a viewer's client draws over the mobs in its lists, and the chat lines waiting for room: the world's view of a
//! player (`view::overheads` in the server) and the hosted engine's model of a seat's custom client keep one each, by
//! these rules, so a seat is shown what a socket's client is. Players and NPCs are named by the caller's own ids (`P`,
//! `N`), and a chat line is the caller's own (`L`).
//! Deliberate deviations (design §2, U254, U255, U256, U261).
//!
//! The client keeps a timer per mob for each kind, a health bar, an action bubble, a chat line, a projectile, set by the
//! update that shows it and counted down each logic cycle while the mob is in its lists, and each frame draws an entry
//! for each mob in them whose timer runs, the viewer's own among them. A mob that leaves the lists keeps what is left of
//! its timers, and the client keys its mobs by index, so whoever comes back under that index takes them up. So an entry
//! here, by index, holds the ticks its timer may still run: counted down each tick its mob is in view, held while it is
//! out of view, live only in view. A mob whose held entries find no room is not taken back into the view until they do.
//! The viewer's own takes one slot of each kind, always.

use std::collections::VecDeque;

pub const BARS: usize = 0;
pub const BUBBLES: usize = 1;
pub const CHAT: usize = 2;
pub const PROJECTILES: usize = 3;
pub const KINDS: usize = 4;

/// Each kind's window in ticks: the client's timer, 200 logic cycles of 20 ms for a health bar, 150 for a bubble or a
/// chat line and 40 for a projectile, in 640 ms ticks rounded up, and three more for a client whose logic runs behind.
pub const WINDOW: [u8; KINDS] = [10, 8, 8, 5];

/// The slots of a health bar, of a chat line and of a projectile that only the pinned take: a bar of the viewer's own
/// fight, a line said to the viewer, a projectile aimed at it. More than the opponents a fight's three rounds before a
/// retreat let one viewer have in a bar's window.
pub const PINNED: i32 = 4;

/// An entry's flag: its mob is in view, in the kind's live list. Below it, the ticks its timer may still run.
const LIVE: u8 = 0x40;
const LEFT: u8 = 0x3F;

/// The slots of each kind a client has: its overhead slots for bars, bubbles and lines, its projectile slots.
pub fn slots(overhead: i32, projectile: i32) -> [i32; KINDS] {
    [overhead, overhead, overhead, projectile]
}

/// By index, the update a mark was last set in: a scratch of the update's, which grows to the index.
#[derive(Default)]
pub struct Stamps {
    at: Vec<i64>,
}

impl Stamps {
    pub fn get(&self, k: i32) -> i64 {
        self.at.get(k as usize).copied().unwrap_or(0)
    }

    pub fn set(&mut self, k: i32, stamp: i64) {
        let k = k as usize;
        if k >= self.at.len() {
            self.at.resize((k + 1).max(self.at.len() * 2).max(64), 0);
        }
        self.at[k] = stamp;
    }
}

/// Whose a waiting chat line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speaker<P, N> {
    Player(P),
    Npc(N),
}

/// A chat line waiting for room: its speaker, the speaker's index then, and the line.
struct Waiting<P, N, L> {
    speaker: Speaker<P, N>,
    index: i32,
    line: L,
}

/// A viewer's entries and its lines waiting, so that no frame holds more entries of a kind than its client's slots.
pub struct Overheads<P, N, L> {
    /// By kind, each player's and each NPC's entry, by index.
    players: [Vec<u8>; KINDS],
    npcs: [Vec<u8>; KINDS],
    /// By kind, the live entries' players' indices, and NPCs with their indices.
    live_players: [Vec<i32>; KINDS],
    live_npcs: [Vec<(N, i32)>; KINDS],
    players_ticked: Option<i64>,
    npcs_ticked: Option<i64>,
    /// This tick's update of the players, or of the NPCs, is a further one: content's own, mid-tick.
    players_again: bool,
    npcs_again: bool,
    /// The chat lines waiting for room, oldest first.
    waiting: VecDeque<Waiting<P, N, L>>,
}

impl<P, N, L> Default for Overheads<P, N, L> {
    fn default() -> Self {
        Overheads {
            players: Default::default(),
            npcs: Default::default(),
            live_players: Default::default(),
            live_npcs: Default::default(),
            players_ticked: None,
            npcs_ticked: None,
            players_again: false,
            npcs_again: false,
            waiting: VecDeque::new(),
        }
    }
}

fn fit(e: &mut Vec<u8>, k: usize) {
    if k >= e.len() {
        let n = (k + 1).max(e.len() * 2).max(64);
        e.resize(n, 0);
    }
}

impl<P: Copy + PartialEq, N: Copy + PartialEq, L: PartialEq> Overheads<P, N, L> {
    /// The entries live of `kind`, the viewer's own not counted.
    pub fn live(&self, kind: usize) -> i32 {
        (self.live_players[kind].len() + self.live_npcs[kind].len()) as i32
    }

    /// The chat lines waiting.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// Whether this tick's update of the players is a further one.
    pub fn players_again(&self) -> bool {
        self.players_again
    }

    /// Whether this tick's update of the NPCs is a further one.
    pub fn npcs_again(&self) -> bool {
        self.npcs_again
    }

    /// Whether one more of `kind` fits `slots`, the viewer's own slot kept, and the pinned ones' unless pinned.
    fn has_room(&self, kind: usize, pinned: bool, slots: i32) -> bool {
        let reserve = if pinned || kind == BUBBLES { 0 } else { PINNED };
        self.live(kind) < slots - 1 - reserve
    }

    /// How many more of `kind` not pinned fit `slots`.
    pub fn room(&self, kind: usize, slots: i32) -> i32 {
        (slots - 1 - if kind == BUBBLES { 0 } else { PINNED } - self.live(kind)).max(0)
    }

    /// The tick's count down of the players' entries, once a tick, against the view as this tick's update leaves it
    /// (`holds`, by index): one in view loses a tick, one out of it is held.
    pub fn tick_players(&mut self, holds: impl Fn(i32) -> bool, tick: i64) {
        self.players_again = self.players_ticked == Some(tick);
        if self.players_again {
            return;
        }
        self.players_ticked = Some(tick);
        for kind in 0..KINDS {
            let e = &mut self.players[kind];
            self.live_players[kind].retain(|&k| {
                let left = e[k as usize] & LEFT;
                if !holds(k) {
                    e[k as usize] = left;
                    false
                } else if left > 1 {
                    e[k as usize] = LIVE | (left - 1);
                    true
                } else {
                    e[k as usize] = 0;
                    false
                }
            });
        }
    }

    /// [`Overheads::tick_players`] for the NPCs' entries, `holds` by the NPC.
    pub fn tick_npcs(&mut self, holds: impl Fn(N) -> bool, tick: i64) {
        self.npcs_again = self.npcs_ticked == Some(tick);
        if self.npcs_again {
            return;
        }
        self.npcs_ticked = Some(tick);
        for kind in 0..KINDS {
            let e = &mut self.npcs[kind];
            self.live_npcs[kind].retain(|&(n, k)| {
                let left = e[k as usize] & LEFT;
                if !holds(n) {
                    e[k as usize] = left;
                    false
                } else if left > 1 {
                    e[k as usize] = LIVE | (left - 1);
                    true
                } else {
                    e[k as usize] = 0;
                    false
                }
            });
        }
    }

    /// Shows `kind` for the player of index `k`, in view: one live already is shown again, its window from now;
    /// another takes a slot if there is one. Whether it is shown.
    pub fn show_player(&mut self, kind: usize, k: i32, pinned: bool, slots: i32) -> bool {
        fit(&mut self.players[kind], k as usize);
        if self.players[kind][k as usize] & LIVE == 0 {
            if !self.has_room(kind, pinned, slots) {
                return false;
            }
            self.live_players[kind].push(k);
        }
        self.players[kind][k as usize] = LIVE | WINDOW[kind];
        true
    }

    /// [`Overheads::show_player`] for NPC `n`, of index `k`.
    pub fn show_npc(&mut self, kind: usize, n: N, k: i32, pinned: bool, slots: i32) -> bool {
        fit(&mut self.npcs[kind], k as usize);
        if self.npcs[kind][k as usize] & LIVE == 0 {
            if !self.has_room(kind, pinned, slots) {
                return false;
            }
            self.live_npcs[kind].push((n, k));
        }
        self.npcs[kind][k as usize] = LIVE | WINDOW[kind];
        true
    }

    /// Whether `kind` of the player of index `k` is live.
    pub fn is_live_player(&self, kind: usize, k: i32) -> bool {
        self.players[kind].get(k as usize).is_some_and(|&e| e & LIVE != 0)
    }

    /// Whether `kind` of the NPC of index `k` is live.
    pub fn is_live_npc(&self, kind: usize, k: i32) -> bool {
        self.npcs[kind].get(k as usize).is_some_and(|&e| e & LIVE != 0)
    }

    /// Whether any kind holds an entry of the player of index `k` that is not live: without one,
    /// [`Overheads::may_add_player`] takes it in and changes nothing.
    pub fn holds_player(&self, k: i32) -> bool {
        self.players.iter().any(|e| e.get(k as usize).is_some_and(|&e| e != 0 && e & LIVE == 0))
    }

    /// [`Overheads::holds_player`] for the NPC of index `k`.
    pub fn holds_npc(&self, k: i32) -> bool {
        self.npcs.iter().any(|e| e.get(k as usize).is_some_and(|&e| e != 0 && e & LIVE == 0))
    }

    /// Whether the player of index `k` may come into view: each of its held entries finds a slot of `slots`', which it
    /// then takes, a bar of the viewer's fight (`fight`) a pinned one.
    pub fn may_add_player(&mut self, k: i32, fight: bool, slots: &[i32; KINDS]) -> bool {
        let held = |e: &Vec<u8>| e.get(k as usize).is_some_and(|&e| e != 0 && e & LIVE == 0);
        for (kind, &slot) in slots.iter().enumerate() {
            if held(&self.players[kind]) && !self.has_room(kind, fight && kind == BARS, slot) {
                return false;
            }
        }
        for kind in 0..KINDS {
            if held(&self.players[kind]) {
                self.players[kind][k as usize] |= LIVE;
                self.live_players[kind].push(k);
            }
        }
        true
    }

    /// [`Overheads::may_add_player`] for NPC `n`, of index `k`.
    pub fn may_add_npc(&mut self, n: N, k: i32, fight: bool, slots: &[i32; KINDS]) -> bool {
        let held = |e: &Vec<u8>| e.get(k as usize).is_some_and(|&e| e != 0 && e & LIVE == 0);
        for (kind, &slot) in slots.iter().enumerate() {
            if held(&self.npcs[kind]) && !self.has_room(kind, fight && kind == BARS, slot) {
                return false;
            }
        }
        for kind in 0..KINDS {
            if held(&self.npcs[kind]) {
                self.npcs[kind][k as usize] |= LIVE;
                self.live_npcs[kind].push((n, k));
            }
        }
        true
    }

    /// The players' lines waiting that find a slot now, in their order, each handed to `deliver` with its speaker; each
    /// speaker's at most once (`shown` marks it with `stamp`). A waiting line whose speaker is no longer in the view
    /// (`in_view`, by the speaker and its index then) is dropped; one said to the viewer (`to_viewer`) takes the pinned
    /// slots. A speaker one of whose lines still waits is marked in `held`, so that its later ones wait behind it.
    #[allow(clippy::too_many_arguments)]
    pub fn show_waiting_players(
        &mut self,
        in_view: impl Fn(P, i32) -> bool,
        to_viewer: impl Fn(&L) -> bool,
        slots: i32,
        mut deliver: impl FnMut(P, L),
        shown: &mut Stamps,
        held: &mut Stamps,
        stamp: i64,
    ) {
        let queue = std::mem::take(&mut self.waiting);
        let mut kept = VecDeque::with_capacity(queue.len());
        for w in queue {
            let Speaker::Player(q) = w.speaker else {
                kept.push_back(w);
                continue;
            };
            let k = w.index;
            if !in_view(q, k) {
                continue;
            }
            if shown.get(k) != stamp && held.get(k) != stamp && self.show_player(CHAT, k, to_viewer(&w.line), slots) {
                shown.set(k, stamp);
                deliver(q, w.line);
                continue;
            }
            held.set(k, stamp);
            kept.push_back(w);
        }
        self.waiting = kept;
    }

    /// [`Overheads::show_waiting_players`] for the NPCs' lines.
    #[allow(clippy::too_many_arguments)]
    pub fn show_waiting_npcs(
        &mut self,
        in_view: impl Fn(N, i32) -> bool,
        to_viewer: impl Fn(&L) -> bool,
        slots: i32,
        mut deliver: impl FnMut(N, L),
        shown: &mut Stamps,
        held: &mut Stamps,
        stamp: i64,
    ) {
        let queue = std::mem::take(&mut self.waiting);
        let mut kept = VecDeque::with_capacity(queue.len());
        for w in queue {
            let Speaker::Npc(q) = w.speaker else {
                kept.push_back(w);
                continue;
            };
            let k = w.index;
            if !in_view(q, k) {
                continue;
            }
            if shown.get(k) != stamp && held.get(k) != stamp && self.show_npc(CHAT, q, k, to_viewer(&w.line), slots) {
                shown.set(k, stamp);
                deliver(q, w.line);
                continue;
            }
            held.set(k, stamp);
            kept.push_back(w);
        }
        self.waiting = kept;
    }

    /// `s`'s `line`, its index `k`, waits at the end, unless a further update in the tick finds it waiting already.
    /// A queue of `slots` lines drops its oldest for it.
    pub fn hold(&mut self, s: Speaker<P, N>, k: i32, line: &L, slots: i32)
    where
        L: Clone,
    {
        let again = if matches!(s, Speaker::Player(_)) { self.players_again } else { self.npcs_again };
        if again && self.waiting.iter().any(|w| w.speaker == s && w.line == *line) {
            return;
        }
        if self.waiting.len() as i32 >= slots {
            self.waiting.pop_front();
        }
        self.waiting.push_back(Waiting { speaker: s, index: k, line: line.clone() });
    }
}
