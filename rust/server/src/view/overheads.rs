//! What a viewer's client draws over the mobs in its lists, and the chat lines waiting for room.

use super::local_npcs::LocalNpcs;
use super::local_players::LocalPlayers;
use crate::model::{ChatLine, GameWorld, MobRef, NpcId, PlayerId};
use crate::protocol::client_profile::ClientProfile;
use std::collections::VecDeque;

pub const BARS: usize = 0;
pub const BUBBLES: usize = 1;
pub const CHAT: usize = 2;
pub const PROJECTILES: usize = 3;
const KINDS: usize = 4;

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

/// A chat line waiting for room: its speaker, the speaker's index then, and the line.
struct Waiting {
    speaker: MobRef,
    index: i32,
    line: ChatLine,
}

/// What a viewer's client draws over the mobs in its lists, and the chat lines waiting for room, so that no frame holds
/// more entries of a kind than the client's `ClientProfile::overhead_slots`, nor more projectiles in flight than its
/// `projectile_slots`. Game thread.
/// Deliberate deviations (design §2, U254, U255, U256, U261).
///
/// The client keeps a timer per mob for each kind, a health bar, an action bubble, a chat line, a projectile, set by the
/// update that shows it and counted down each logic cycle while the mob is in its lists, and each frame draws an entry
/// for each mob in them whose timer runs, the viewer's own among them. A mob that leaves the lists keeps what is left of its timers,
/// and the client keys its mobs by index, so whoever comes back under that index takes them up. So an entry here, by
/// index, holds the ticks its timer may still run: counted down each tick its mob is in view, held while it is out of
/// view, live only in view. A mob whose held entries find no room is not taken back into the view until they do. The
/// viewer's own takes one slot of each kind, always.
#[derive(Default)]
pub struct Overheads {
    /// By kind, each player's and each NPC's entry, by index.
    players: [Vec<u8>; KINDS],
    npcs: [Vec<u8>; KINDS],
    /// By kind, the live entries' players' indices, and NPCs with their indices.
    live_players: [Vec<i32>; KINDS],
    live_npcs: [Vec<(NpcId, i32)>; KINDS],
    players_ticked: Option<i64>,
    npcs_ticked: Option<i64>,
    /// This tick's update of the players, or of the NPCs, is a further one: content's own, mid-tick.
    players_again: bool,
    npcs_again: bool,
    /// The chat lines waiting for room, oldest first.
    waiting: VecDeque<Waiting>,
}

fn fit(e: &mut Vec<u8>, k: usize) {
    if k >= e.len() {
        let n = (k + 1).max(e.len() * 2).max(64);
        e.resize(n, 0);
    }
}

/// The slots of `kind` the client of `profile` has.
pub fn slots(kind: usize, profile: &ClientProfile) -> i32 {
    if kind == PROJECTILES { profile.projectile_slots } else { profile.overhead_slots }
}

impl Overheads {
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

    /// The tick's count down of the players' entries, once a tick, against `view` as this tick's update leaves it: one
    /// in view loses a tick, one out of it is held.
    pub fn tick_players(&mut self, view: &LocalPlayers, tick: i64) {
        self.players_again = self.players_ticked == Some(tick);
        if self.players_again {
            return;
        }
        self.players_ticked = Some(tick);
        for kind in 0..KINDS {
            let e = &mut self.players[kind];
            self.live_players[kind].retain(|&k| {
                let left = e[k as usize] & LEFT;
                if !view.holds(k) {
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

    /// [`Overheads::tick_players`] for the NPCs' entries.
    pub fn tick_npcs(&mut self, view: &LocalNpcs, tick: i64) {
        self.npcs_again = self.npcs_ticked == Some(tick);
        if self.npcs_again {
            return;
        }
        self.npcs_ticked = Some(tick);
        for kind in 0..KINDS {
            let e = &mut self.npcs[kind];
            self.live_npcs[kind].retain(|&(n, k)| {
                let left = e[k as usize] & LEFT;
                if !view.contains(n) {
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
    pub fn show_npc(&mut self, kind: usize, n: NpcId, k: i32, pinned: bool, slots: i32) -> bool {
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

    /// Whether the player of index `k` may come into view: each of its held entries finds a slot of `profile`'s, which
    /// it then takes, a bar of the viewer's fight (`fight`) a pinned one.
    pub fn may_add_player(&mut self, k: i32, fight: bool, profile: &ClientProfile) -> bool {
        let held = |e: &Vec<u8>| e.get(k as usize).is_some_and(|&e| e != 0 && e & LIVE == 0);
        for kind in 0..KINDS {
            if held(&self.players[kind]) && !self.has_room(kind, fight && kind == BARS, slots(kind, profile)) {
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
    pub fn may_add_npc(&mut self, n: NpcId, k: i32, fight: bool, profile: &ClientProfile) -> bool {
        let held = |e: &Vec<u8>| e.get(k as usize).is_some_and(|&e| e != 0 && e & LIVE == 0);
        for kind in 0..KINDS {
            if held(&self.npcs[kind]) && !self.has_room(kind, fight && kind == BARS, slots(kind, profile)) {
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

    /// The players' lines waiting that find a slot now, in their order: each speaker into `speakers`, and its line
    /// moved into `lines`, its place there into `waited`; each speaker's at most once (`shown` marks it with
    /// `stamp`). A waiting line whose speaker is no longer in `view` is dropped. A speaker one of whose lines still
    /// waits is marked in `held`, so that its later ones wait behind it.
    #[allow(clippy::too_many_arguments)]
    pub fn show_waiting_players(
        &mut self,
        viewer: PlayerId,
        view: &LocalPlayers,
        slots: i32,
        speakers: &mut Vec<PlayerId>,
        waited: &mut Vec<Option<usize>>,
        lines: &mut Vec<ChatLine>,
        shown: &mut Stamps,
        held: &mut Stamps,
        stamp: i64,
    ) {
        let mut queue = std::mem::take(&mut self.waiting);
        queue.retain_mut(|w| {
            let MobRef::Player(q) = w.speaker else { return true };
            let k = w.index;
            if !view.contains(q, k) {
                return false;
            }
            let to_viewer = w.line.recipient == Some(MobRef::Player(viewer));
            if shown.get(k) != stamp && held.get(k) != stamp && self.show_player(CHAT, k, to_viewer, slots) {
                shown.set(k, stamp);
                speakers.push(q);
                waited.push(Some(lines.len()));
                lines.push(std::mem::replace(&mut w.line, ChatLine::typed(String::new(), None, false)));
                return false;
            }
            held.set(k, stamp);
            true
        });
        self.waiting = queue;
    }

    /// [`Overheads::show_waiting_players`] for the NPCs' lines.
    #[allow(clippy::too_many_arguments)]
    pub fn show_waiting_npcs(
        &mut self,
        world: &GameWorld,
        viewer: PlayerId,
        view: &LocalNpcs,
        slots: i32,
        speakers: &mut Vec<NpcId>,
        waited: &mut Vec<Option<usize>>,
        lines: &mut Vec<ChatLine>,
        shown: &mut Stamps,
        held: &mut Stamps,
        stamp: i64,
    ) {
        let mut queue = std::mem::take(&mut self.waiting);
        queue.retain_mut(|w| {
            let MobRef::Npc(q) = w.speaker else { return true };
            let k = w.index;
            if !view.contains(q) || world.npc(q).index != k {
                return false;
            }
            let to_viewer = w.line.recipient == Some(MobRef::Player(viewer));
            if shown.get(k) != stamp && held.get(k) != stamp && self.show_npc(CHAT, q, k, to_viewer, slots) {
                shown.set(k, stamp);
                speakers.push(q);
                waited.push(Some(lines.len()));
                lines.push(std::mem::replace(&mut w.line, ChatLine::typed(String::new(), None, false)));
                return false;
            }
            held.set(k, stamp);
            true
        });
        self.waiting = queue;
    }

    /// `s`'s `line`, its index `k`, waits at the end, unless a further update in the tick finds it waiting already.
    /// A queue of `slots` lines drops its oldest for it.
    pub fn hold(&mut self, s: MobRef, k: i32, line: &ChatLine, slots: i32) {
        let again = if s.is_player() { self.players_again } else { self.npcs_again };
        if again && self.waiting.iter().any(|w| w.speaker == s && w.line == *line) {
            return;
        }
        if self.waiting.len() as i32 >= slots {
            self.waiting.pop_front();
        }
        self.waiting.push_back(Waiting { speaker: s, index: k, line: line.clone() });
    }
}
