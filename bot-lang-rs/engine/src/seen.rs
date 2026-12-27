//! What one player's view holds of the world's players and NPCs, kept from tick to tick as the server keeps it
//! (ViewUpdater's `updatePlayers` and `updateNpcs`, the custom client's branch), and the chat lines that view shows it
//! (`updatePlayerAppearances`, `updateNpcAppearances`, the custom client's ViewGenerator and the lab's client): each
//! made of the world's mirror alone, and of what the server tells the player of itself.
//!
//! A view keeps whom it held, and drops one that left its range, left the world, teleported, fights, took a step or
//! became invisible to it, or an NPC that respawns; then it adds those in range it does not hold, region by region of
//! the viewer's visible ones and each region's in the order they last moved into it, until it holds its cap. Under its
//! cap it holds every one in range the rules let it see; at its cap, which ones is that order's.

use crate::link::world::{
    IN_COMBAT, INVISIBLE, LINE_MUTED, LINE_PLUGIN, LINE_TO_NPC, LINE_TO_PLAYER, LINE_TUTORIAL, LOGGED_OUT, Line, MOVED,
    Mirror, Npc, Player, RESPAWNING, SKULLED, TELEPORTING,
};
use crate::tables::{Tables, in_mob_view};

/// The most players a custom client's view holds (ClientProfile's `CUSTOM_VIEW`), a deliberate deviation (design
/// §2, U45), and the most NPCs any view holds (ViewUpdater's `updateNpcs`).
pub const PLAYERS_IN_VIEW: usize = 255;
pub const NPCS_IN_VIEW: usize = 255;

/// The tiles from a region's edge within which its neighbour is visible: the view distance's 2 cells (ViewUpdater's
/// `visibleRegions`); a region's side; the world's regions across and down (WorldArea).
const REGION_VIEW: u16 = 16;
const REGION: u16 = 48;
const REGIONS_X: i32 = 21;
const REGIONS_Y: i32 = 84;

/// The regions a player on (x, y) is shown mobs of, in the server's order: its own, the one across y, the one across
/// x, the corner (ViewUpdater's `visibleRegions`); as many as there are.
fn visible_regions(x: u16, y: u16, out: &mut [(i32, i32); 4]) -> usize {
    let (rx, ry) = ((x / REGION) as i32, (y / REGION) as i32);
    let side = |o: u16| {
        if o <= REGION_VIEW {
            -1
        } else if REGION - o <= REGION_VIEW {
            1
        } else {
            0
        }
    };
    let (dx, dy) = (side(x % REGION), side(y % REGION));
    let mut n = 0;
    let mut add = |rx: i32, ry: i32| {
        if (0..REGIONS_X).contains(&rx) && (0..REGIONS_Y).contains(&ry) {
            out[n] = (rx, ry);
            n += 1;
        }
    };
    add(rx, ry);
    if dy != 0 {
        add(rx, ry + dy);
    }
    if dx != 0 {
        add(rx + dx, ry);
        if dy != 0 {
            add(rx + dx, ry + dy);
        }
    }
    n
}

/// The player whose view it is: its index, tile and staff group, whether it is logged in, and its client's cap on
/// players.
#[derive(Clone, Copy, Debug)]
pub struct Viewer {
    pub index: u16,
    pub x: u16,
    pub y: u16,
    pub group: u8,
    pub logged_in: bool,
    pub max_players: usize,
}

impl Viewer {
    /// The viewer of player `index` of the mirror, with the custom client's cap; none for one not in it.
    pub fn of(m: &Mirror, index: u16) -> Option<Viewer> {
        let p = m.players.get(&index)?;
        Some(Viewer {
            index,
            x: p.x,
            y: p.y,
            group: p.group,
            logged_in: p.flags & LOGGED_OUT == 0,
            max_players: PLAYERS_IN_VIEW,
        })
    }
}

/// `Player.isMod` (Player.java:2017-2019, Group.java:8-16): a group of 0 to 3; `hasElevatedPriveledges` is the same.
#[inline]
pub fn is_mod(group: u8) -> bool {
    group <= 3
}

/// `Player.isAdmin` (Player.java:2009-2011): an owner or an admin.
#[inline]
pub fn is_admin(group: u8) -> bool {
    group <= 1
}

/// `Player.isInvisibleTo` for a player viewer (Player.java:3667-3696): invisible, and of a lower group number.
#[inline]
fn invisible_to(p: &Player, group: u8) -> bool {
    p.flags & INVISIBLE != 0 && p.group < group
}

/// The NPCs the world keeps from a player's view though in range, by index, ascending: those invisible to it
/// (`Npc.isInvisibleTo`), and those it adds only where its view holds them already (the Ned boat it has not hired).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hidden {
    pub always: Vec<u16>,
    pub unless_held: Vec<u16>,
}

impl Hidden {
    /// The server's record of them: an index with the top bit for the second kind.
    pub fn of(raw: &[u16]) -> Hidden {
        let mut h = Hidden::default();
        for &r in raw {
            if r & 0x8000 != 0 { h.unless_held.push(r & 0x7fff) } else { h.always.push(r) }
        }
        h.always.sort_unstable();
        h.unless_held.sort_unstable();
        h
    }
}

/// A player its view holds: its index and name's hash, as the server's list keeps it, and what the client knows of
/// its look (`look`). The server sends a player's appearance when the view takes it in, its known appearance an
/// entry's own, and again each time its appearance id moves (ViewUpdater's `updatePlayerAppearances`); nothing else
/// tells the client of these. One the client's buffer had no room for waits (`due`) for a later update (design §2,
/// U101): until the first is sent, the view knows no look of it, but the one it had of the same player under the same
/// index in a tick that dropped it and took it in again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub index: u16,
    pub hash: u64,
    /// Its look as the last appearance sent of it gave it; none before the first.
    pub look: Option<Look>,
    /// Its appearance is to be sent: taken in, or its appearance moved, since the last one sent.
    pub due: bool,
    /// No appearance of it was sent since the view took it in (LocalPlayers' `UNKNOWN`).
    pub unsent: bool,
}

/// What the client knows of a player's look: its name, combat level and skull, as an appearance gave them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub name: Name,
    pub combat: u8,
    pub skulled: bool,
}

impl Look {
    pub fn of(p: &Player) -> Look {
        Look { name: Name::of(&p.name), combat: p.combat, skulled: p.flags & SKULLED != 0 }
    }
}

impl Held {
    /// The player `p` of `index` as the view takes it in, its appearance due.
    fn of(index: u16, p: &Player) -> Held {
        Held { index, hash: p.hash, look: None, due: true, unsent: true }
    }

    /// Its appearance sent: what it shows now.
    pub fn looked(&mut self, p: &Player) {
        (self.look, self.due, self.unsent) = (Some(Look::of(p)), false, false);
    }
}

/// A player's name as a view holds it: in place where it fits (a player's is 12 characters at most), else on the heap.
/// A view holding its 255 players holds no allocation for each.
#[derive(Clone, PartialEq, Eq)]
pub enum Name {
    Inline { len: u8, bytes: [u8; NAME_INLINE] },
    Heap(Box<str>),
}

/// The most bytes a name held in place takes (`Name`): the rest of the 24 a `String` takes.
const NAME_INLINE: usize = 22;

impl Name {
    pub fn of(s: &str) -> Name {
        if s.len() <= NAME_INLINE {
            let mut bytes = [0u8; NAME_INLINE];
            bytes[..s.len()].copy_from_slice(s.as_bytes());
            Name::Inline { len: s.len() as u8, bytes }
        } else {
            Name::Heap(s.into())
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            // SAFETY: the first `len` bytes of a `&str` (`of`).
            Name::Inline { len, bytes } => unsafe { std::str::from_utf8_unchecked(&bytes[..*len as usize]) },
            Name::Heap(s) => s,
        }
    }
}

impl std::fmt::Debug for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), f)
    }
}

impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

/// A view's players and NPCs.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    /// The server's lists, in their order: kept, then added.
    pub players: Vec<Held>,
    pub npcs: Vec<u16>,
    /// The same by index, ascending.
    pub player_set: Vec<u16>,
    pub npc_set: Vec<u16>,
    /// The players it holds whose last appearance sent showed a skull, by index, ascending.
    pub skulled_set: Vec<u16>,
    /// The players its last update took in, each sent its appearance.
    pub took_in: usize,
    /// Each player's index and place in `players`, the index in the high half, ascending.
    player_by: Vec<u32>,
    /// Each player's name hash and index, by hash, made when first asked for in a tick (`players_hashed`).
    player_hash: std::cell::OnceCell<Vec<(u64, u16)>>,
}

/// What an update works in and lets go of (`Seen::update`), the thread's: candidates to add (their region's place
/// among the viewer's, their last move, their index), `Seen::player_by`'s of the players added, and the two merged.
#[derive(Default)]
struct Scratch {
    adding: Vec<(u8, u64, u16)>,
    dropped: Vec<Held>,
    added: Vec<u32>,
    merged: Vec<u32>,
}

thread_local! {
    static SCRATCH: std::cell::RefCell<Scratch> = std::cell::RefCell::default();
}

/// A player's index and its place in a view's list, as `Seen::player_by` keeps them.
#[inline]
fn by(index: u16, place: usize) -> u32 {
    (index as u32) << 16 | place as u32
}

impl Seen {
    /// The view of the tick the mirror holds, made from the last, as a view with no overheads or buffer to keep
    /// within makes it (a hosted seat's on the server): the players' list, unless the viewer is not logged in, each
    /// appearance due sent, and the NPCs'. `t` is the mirror's tables.
    pub fn update(&mut self, m: &Mirror, t: &Tables, v: &Viewer, hidden: &Hidden) {
        self.update_players(m, t, v, &mut |_, _| true);
        for h in &mut self.players {
            if h.due {
                h.looked(&m.players[&h.index]);
            }
        }
        self.index_skulls();
        self.update_npcs(m, t, v, hidden, &mut |_, _| true);
    }

    /// The players' list of the tick, unless the viewer is not logged in, each player it takes in one `admit` lets in
    /// (ViewUpdater's `updatePlayers`: the cap tested first, then the overheads). Their appearances are left due.
    pub fn update_players(&mut self, m: &Mirror, t: &Tables, v: &Viewer, admit: &mut dyn FnMut(u16, &Player) -> bool) {
        SCRATCH.with_borrow_mut(|sc| self.players_in(m, t, v, admit, sc))
    }

    /// The NPCs' list of the tick, each NPC it takes in one `admit` lets in (ViewUpdater's `updateNpcs`).
    pub fn update_npcs(
        &mut self,
        m: &Mirror,
        t: &Tables,
        v: &Viewer,
        hidden: &Hidden,
        admit: &mut dyn FnMut(u16, &Npc) -> bool,
    ) {
        SCRATCH.with_borrow_mut(|sc| self.npcs_in(m, t, v, hidden, admit, sc))
    }

    fn players_in(
        &mut self,
        m: &Mirror,
        t: &Tables,
        v: &Viewer,
        admit: &mut dyn FnMut(u16, &Player) -> bool,
        sc: &mut Scratch,
    ) {
        let mut regions = [(0, 0); 4];
        let n = visible_regions(v.x, v.y, &mut regions);
        self.took_in = 0;
        let rank = |x: u16, y: u16| {
            let r = ((x / REGION) as i32, (y / REGION) as i32);
            regions[..n].iter().position(|&q| q == r).map(|k| k as u8)
        };
        if v.logged_in {
            sc.dropped.clear();
            let dropped = &mut sc.dropped;
            self.players.retain_mut(|h| match m.players.get(&h.index) {
                Some(p) if p.hash == h.hash => {
                    h.due |= p.look_sent;
                    let keep = in_mob_view(v.x, v.y, p.x, p.y)
                        && p.flags & (LOGGED_OUT | TELEPORTING | IN_COMBAT | MOVED) == 0
                        && !invisible_to(p, v.group);
                    if !keep && h.look.is_some() {
                        dropped.push(h.clone());
                    }
                    keep
                }
                _ => false,
            });
            self.index_players();
            sc.adding.clear();
            let (set, adding) = (&self.player_set, &mut sc.adding);
            t.mobs_in_range(false, v.x, v.y, |mob| {
                if mob.index == v.index || set.binary_search(&mob.index).is_ok() {
                    return;
                }
                let Some(p) = m.players.get(&mob.index) else { return };
                if p.flags & LOGGED_OUT != 0
                    || invisible_to(p, v.group)
                    || (p.flags & TELEPORTING != 0 && p.flags & IN_COMBAT == 0)
                {
                    return;
                }
                if let Some(r) = rank(p.x, p.y) {
                    adding.push((r, p.moved, mob.index));
                }
            });
            sc.adding.sort_unstable();
            sc.added.clear();
            for &(_, _, i) in &sc.adding {
                if self.players.len() >= v.max_players {
                    break;
                }
                let p = &m.players[&i];
                if !admit(i, p) {
                    continue;
                }
                sc.added.push(by(i, self.players.len()));
                let mut h = Held::of(i, p);
                h.look = sc.dropped.iter().find(|d| d.index == i && d.hash == p.hash).and_then(|d| d.look.clone());
                self.players.push(h);
            }
            self.took_in = sc.added.len();
            self.merge_added(sc);
        }
    }

    fn npcs_in(
        &mut self,
        m: &Mirror,
        t: &Tables,
        v: &Viewer,
        hidden: &Hidden,
        admit: &mut dyn FnMut(u16, &Npc) -> bool,
        sc: &mut Scratch,
    ) {
        let mut regions = [(0, 0); 4];
        let n = visible_regions(v.x, v.y, &mut regions);
        let rank = |x: u16, y: u16| {
            let r = ((x / REGION) as i32, (y / REGION) as i32);
            regions[..n].iter().position(|&q| q == r).map(|k| k as u8)
        };
        self.npcs.retain(|i| match m.npcs.get(i) {
            Some(n) => {
                hidden.always.binary_search(i).is_err()
                    && in_mob_view(v.x, v.y, n.x, n.y)
                    && n.flags & (TELEPORTING | IN_COMBAT | RESPAWNING) == 0
            }
            None => false,
        });
        self.npc_set.clear();
        self.npc_set.extend_from_slice(&self.npcs);
        self.npc_set.sort_unstable();
        sc.adding.clear();
        let (set, adding) = (&self.npc_set, &mut sc.adding);
        t.mobs_in_range(true, v.x, v.y, |mob| {
            if set.binary_search(&mob.index).is_ok()
                || hidden.always.binary_search(&mob.index).is_ok()
                || hidden.unless_held.binary_search(&mob.index).is_ok()
            {
                return;
            }
            let Some(n) = m.npcs.get(&mob.index) else { return };
            if n.flags & RESPAWNING != 0 {
                return;
            }
            if let Some(r) = rank(n.x, n.y) {
                adding.push((r, n.moved, mob.index));
            }
        });
        sc.adding.sort_unstable();
        for &(_, _, i) in &sc.adding {
            if self.npcs.len() >= NPCS_IN_VIEW {
                break;
            }
            if admit(i, &m.npcs[&i]) {
                self.npcs.push(i);
            }
        }
        self.npc_set.clear();
        self.npc_set.extend_from_slice(&self.npcs);
        self.npc_set.sort_unstable();
    }

    /// The view as the server's stood, of the players and the NPCs given in its order: where a check begins.
    pub fn seed(&mut self, m: &Mirror, players: &[u16], npcs: &[u16]) {
        self.players.clear();
        for &i in players {
            if let Some(p) = m.players.get(&i) {
                let mut h = Held::of(i, p);
                h.looked(p);
                self.players.push(h);
            }
        }
        self.npcs.clear();
        self.npcs.extend_from_slice(npcs);
        self.index_players();
        self.index_skulls();
        self.npc_set = self.npcs.clone();
        self.npc_set.sort_unstable();
    }

    /// The view's player of an index.
    #[inline]
    pub fn player(&self, index: u16) -> Option<&Held> {
        Some(&self.players[self.place(index)?])
    }

    /// The place in `players` of the view's player of an index.
    #[inline]
    pub fn place(&self, index: u16) -> Option<usize> {
        let k = self.player_by.partition_point(|&b| b < by(index, 0));
        let &b = self.player_by.get(k).filter(|&&b| b >> 16 == index as u32)?;
        Some((b & 0xffff) as usize)
    }

    /// The indices of the players whose names hash to `hash` and whose look the view knows, by index.
    pub fn players_hashed(&self, hash: u64) -> impl Iterator<Item = u16> + '_ {
        let by_hash = self.player_hash.get_or_init(|| {
            let mut v: Vec<(u64, u16)> =
                self.players.iter().filter(|h| h.look.is_some()).map(|h| (h.hash, h.index)).collect();
            v.sort_unstable();
            v
        });
        let from = by_hash.partition_point(|&(h, _)| h < hash);
        by_hash[from..].iter().take_while(move |&&(h, _)| h == hash).map(|&(_, i)| i)
    }

    /// The lists as a client was sent them (`channel::ClientView`): `players` and `npcs` in its order, and the sets of
    /// them.
    pub fn shown(&mut self, players: impl Iterator<Item = Held>, npcs: impl Iterator<Item = u16>) {
        self.players.clear();
        self.players.extend(players);
        self.npcs.clear();
        self.npcs.extend(npcs);
        self.npc_set.clear();
        self.npc_set.extend_from_slice(&self.npcs);
        self.npc_set.sort_unstable();
        self.took_in = 0;
        self.index_players();
        self.index_skulls();
    }

    /// `skulled_set` of `players`, as their looks show them.
    pub fn index_skulls(&mut self) {
        self.skulled_set.clear();
        self.skulled_set
            .extend(self.players.iter().filter(|h| h.look.as_ref().is_some_and(|l| l.skulled)).map(|h| h.index));
        self.skulled_set.sort_unstable();
    }

    /// `player_by` and `player_set` of `players`.
    fn index_players(&mut self) {
        self.player_by.clear();
        self.player_by.extend(self.players.iter().enumerate().map(|(k, h)| by(h.index, k)));
        self.player_by.sort_unstable();
        self.player_hash.take();
        self.player_set.clear();
        self.player_set.extend(self.player_by.iter().map(|&b| (b >> 16) as u16));
    }

    /// `player_by` and `player_set` with the players `added` holds, after those it held.
    fn merge_added(&mut self, sc: &mut Scratch) {
        if sc.added.is_empty() {
            return;
        }
        sc.added.sort_unstable();
        sc.merged.clear();
        let (mut a, mut b) = (self.player_by.iter().peekable(), sc.added.iter().peekable());
        while let (Some(&&x), Some(&&y)) = (a.peek(), b.peek()) {
            if x < y {
                sc.merged.push(x);
                a.next();
            } else {
                sc.merged.push(y);
                b.next();
            }
        }
        sc.merged.extend(a);
        sc.merged.extend(b);
        std::mem::swap(&mut self.player_by, &mut sc.merged);
        self.player_hash.take();
        self.player_set.clear();
        self.player_set.extend(self.player_by.iter().map(|&b| (b >> 16) as u16));
    }

    /// The players and the NPCs whose chat the view's updates carry this tick, in the server's order
    /// (`updatePlayerAppearances`, `updateNpcAppearances`): its own, unless muted or a line its client echoes itself
    /// (GameStateUpdater.java:599-616), then its players' it is shown (`chatShown`), then its NPCs' that speak.
    pub fn heard(&self, m: &Mirror, v: &Viewer, social: &Social, players: &mut Vec<u16>, npcs: &mut Vec<u16>) {
        self.heard_players(m, v, social, players);
        self.heard_npcs(m, npcs);
    }

    /// The players of [`Seen::heard`].
    pub fn heard_players(&self, m: &Mirror, v: &Viewer, social: &Social, players: &mut Vec<u16>) {
        players.clear();
        let Some(me) = m.players.get(&v.index) else { return };
        if let Some(l) = &me.line {
            let echoed = social.echoes && l.flags & LINE_TO_NPC == 0;
            if (l.flags & LINE_MUTED == 0 || is_mod(v.group)) && (!echoed || l.flags & LINE_PLUGIN != 0) {
                players.push(v.index);
            }
        }
        for h in &self.players {
            let Some(p) = m.players.get(&h.index) else { continue };
            let Some(l) = &p.line else { continue };
            let to_someone = l.flags & (LINE_TO_PLAYER | LINE_TO_NPC) != 0;
            if social.chat_shown(v.group, p, to_someone) && (l.flags & LINE_MUTED == 0 || is_mod(v.group)) {
                players.push(h.index);
            }
        }
    }

    /// The NPCs of [`Seen::heard`].
    pub fn heard_npcs(&self, m: &Mirror, npcs: &mut Vec<u16>) {
        npcs.clear();
        npcs.extend(self.npcs.iter().copied().filter(|i| m.npcs.get(i).is_some_and(|n| n.line.is_some())));
    }
}

/// The lines of the chat `heard` (`Seen::heard`) the lab's client shows the viewer, in order: each its text, its
/// sender's name ("" for an NPC's, which the client shows as the server's) and an NPC's index. An NPC's line is shown
/// to the player whose index its recipient's is, whomever that index is of (PacketHandler.java:1894-1904).
pub fn lines(m: &Mirror, v: &Viewer, players: &[u16], npcs: &[u16], out: impl FnMut(&str, &str, Option<u16>)) {
    lines_of(
        v,
        players.iter().filter_map(|i| m.players.get(i).and_then(|p| Some((*i, p.line.as_ref()?, p.name.as_str())))),
        npcs.iter().filter_map(|i| Some((*i, m.npcs.get(i)?.line.as_ref()?))),
        out,
    );
}

/// [`lines`] of the players' lines given, each its speaker's index, the line and the name the client knows it by,
/// and the NPCs' lines given.
pub fn lines_of<'a>(
    v: &Viewer,
    players: impl Iterator<Item = (u16, &'a Line, &'a str)>,
    npcs: impl Iterator<Item = (u16, &'a Line)>,
    mut out: impl FnMut(&str, &str, Option<u16>),
) {
    for (i, l, name) in players {
        if shown_type(l.flags, v.group, i == v.index) {
            out(&l.text, name, None);
        }
    }
    for (i, l) in npcs {
        if l.to == v.index {
            out(&l.text, "", Some(i));
        }
    }
}

/// Whether the client shows a player's line of these flags to a viewer of `group`: the custom client's update types
/// (ViewGenerator's `chat`) as the lab's client shows them. Type 7 (from Tutorial Island, or muted) carries its text to
/// an admin alone; type 6 (to someone, or a dialogue's side) shows only as the viewer's own; type 1 to all.
fn shown_type(flags: u8, group: u8, own: bool) -> bool {
    if flags & LINE_TO_NPC != 0 {
        return own;
    }
    if flags & (LINE_TUTORIAL | LINE_MUTED) != 0 {
        return is_admin(group);
    }
    flags & LINE_TO_PLAYER == 0 || own
}

/// What the server reads of the viewer to show it another's chat: its chat privacy (0 all, 1 friends, 2 none), its
/// friends' and ignored names' hashes, ascending, and whether its client echoes its own public chat.
#[derive(Clone, Debug, Default)]
pub struct Social {
    pub privacy: u8,
    pub friends: Vec<u64>,
    pub ignores: Vec<u64>,
    pub echoes: bool,
}

impl Social {
    /// ViewUpdater's `chatShown` (GameStateUpdater.java:646-650).
    fn chat_shown(&self, group: u8, speaker: &Player, to_someone: bool) -> bool {
        if is_mod(group) || is_mod(speaker.group) || to_someone {
            return true;
        }
        if self.privacy == 2 {
            return false;
        }
        if self.privacy != 0 && self.friends.binary_search(&speaker.hash).is_err() {
            return false;
        }
        self.ignores.binary_search(&speaker.hash).is_err()
    }
}

/// What a view holds, as the server tells it (its dump, a seat's VIEW_CHECK records) or the engine makes it: its
/// players and NPCs in the view's order; its ground items, scenery and boundaries; the players and NPCs whose chat its
/// updates carried.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub players: Vec<u16>,
    pub npcs: Vec<u16>,
    pub ground: Vec<(u16, u16, u16)>,
    pub scenery: Vec<(u16, u16, u16, u8)>,
    pub walls: Vec<(u16, u16, u16, u8)>,
    pub heard_players: Vec<u16>,
    pub heard_npcs: Vec<u16>,
}

impl Shown {
    /// The server's dump of a view (`PlayerView.seen`): each list a u16 count first.
    pub fn read(i: &mut crate::link::In) -> Result<Shown, crate::link::Malformed> {
        let mut s = Shown::default();
        for list in 0..crate::link::records::VIEW_CHECK_WIDTHS.len() as u8 {
            let n = i.u16()? as usize;
            let w = crate::link::records::VIEW_CHECK_WIDTHS[list as usize];
            let mut fields = Vec::with_capacity(n * w);
            for _ in 0..n {
                for f in 0..w {
                    fields.push(if f == 3 { i.u8()? as u16 } else { i.u16()? });
                }
            }
            s.add(list, &fields);
        }
        Ok(s)
    }

    /// Entries of list `list` (records' `VIEW_CHECK`), their fields in a row.
    pub fn add(&mut self, list: u8, fields: &[u16]) {
        match list {
            0 => self.players.extend_from_slice(fields),
            1 => self.npcs.extend_from_slice(fields),
            2 => self.ground.extend(fields.as_chunks::<3>().0.iter().map(|f| (f[0], f[1], f[2]))),
            3 | 4 => {
                let to = if list == 3 { &mut self.scenery } else { &mut self.walls };
                to.extend(fields.as_chunks::<4>().0.iter().map(|f| (f[0], f[1], f[2], f[3] as u8)));
            }
            5 => self.heard_players.extend_from_slice(fields),
            _ => self.heard_npcs.extend_from_slice(fields),
        }
    }

    /// The engine's: `seen`'s lists, the things `v` shows and the chat `heard`.
    pub fn of(seen: &Seen, v: &bot_view::View, heard_players: &[u16], heard_npcs: &[u16]) -> Shown {
        Shown {
            players: seen.players.iter().map(|h| h.index).collect(),
            npcs: seen.npcs.clone(),
            ground: v.ground.iter().map(|g| (g.x, g.y, g.id)).collect(),
            scenery: v.scenery.iter().map(|t| (t.x, t.y, t.id, t.dir)).collect(),
            walls: v.boundaries.iter().map(|t| (t.x, t.y, t.id, t.dir)).collect(),
            heard_players: heard_players.to_vec(),
            heard_npcs: heard_npcs.to_vec(),
        }
    }

    /// Its VIEW_CHECK records' bytes, each list in one record.
    pub fn check_bytes(&self) -> usize {
        7 * 6
            + 2 * (self.players.len() + self.npcs.len() + self.heard_players.len() + self.heard_npcs.len())
            + 6 * self.ground.len()
            + 7 * (self.scenery.len() + self.walls.len())
    }

    /// Where the engine's view (`self`) differs from the server's, in words, list by list; none where they agree. The
    /// mobs and the chat in order; the things as sets, whose order the client does not read.
    pub fn differ(&self, theirs: &Shown) -> Option<String> {
        fn sorted<T: Ord + Clone>(v: &[T]) -> Vec<T> {
            let mut v = v.to_vec();
            v.sort_unstable();
            v
        }
        fn set<T: Ord + Clone + std::fmt::Debug>(what: &str, a: &[T], b: &[T], out: &mut String) {
            let (a, b) = (sorted(a), sorted(b));
            if a != b {
                let only_a: Vec<&T> = a.iter().filter(|x| b.binary_search(x).is_err()).collect();
                let only_b: Vec<&T> = b.iter().filter(|x| a.binary_search(x).is_err()).collect();
                if only_a.is_empty() && only_b.is_empty() {
                    out.push_str(&format!("{what}: the engine's {a:?}, the server's {b:?}; "));
                } else {
                    out.push_str(&format!("{what}: the engine's alone {only_a:?}, the server's alone {only_b:?}; "));
                }
            }
        }
        fn list(what: &str, a: &[u16], b: &[u16], out: &mut String) {
            if a != b {
                out.push_str(&format!("{what}: the engine's {a:?}, the server's {b:?}; "));
            }
        }
        let mut out = String::new();
        list("players", &self.players, &theirs.players, &mut out);
        list("NPCs", &self.npcs, &theirs.npcs, &mut out);
        set("ground", &self.ground, &theirs.ground, &mut out);
        set("scenery", &self.scenery, &theirs.scenery, &mut out);
        set("boundaries", &self.walls, &theirs.walls, &mut out);
        list("players heard", &self.heard_players, &theirs.heard_players, &mut out);
        list("NPCs heard", &self.heard_npcs, &theirs.heard_npcs, &mut out);
        (!out.is_empty()).then_some(out)
    }
}

/// `DataConversions.usernameToHash` (DataConversions.java:548-575): base 37 over at most 12 characters.
pub fn name_hash(name: &str) -> u64 {
    let b = name.as_bytes();
    if b.is_ascii() {
        // Lowered, a character neither a letter nor a digit is a space, the spaces at either end trimmed: the
        // letters and digits from the first to the last, each other between them adding nothing.
        let (Some(first), Some(last)) =
            (b.iter().position(u8::is_ascii_alphanumeric), b.iter().rposition(u8::is_ascii_alphanumeric))
        else {
            return 0;
        };
        let mut l: u64 = 0;
        for &c in b[first..=last].iter().take(12) {
            l = l.wrapping_mul(37);
            let c = c.to_ascii_lowercase();
            if c.is_ascii_lowercase() {
                l += 1 + (c - b'a') as u64;
            } else if c.is_ascii_digit() {
                l += 27 + (c - b'0') as u64;
            }
        }
        return l;
    }
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { ' ' })
        .collect();
    let t = s.trim();
    let mut l: u64 = 0;
    for c in t.chars().take(12) {
        l = l.wrapping_mul(37);
        if c.is_ascii_lowercase() {
            l += 1 + c as u64 - 'a' as u64;
        } else if c.is_ascii_digit() {
            l += 27 + c as u64 - '0' as u64;
        }
    }
    l
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ASCII way is the other's: a name lowered, its characters but letters and digits spaces, trimmed, 12 at most.
    #[test]
    fn a_names_hash_is_usernametohash() {
        let slow = |name: &str| {
            let s: String = name
                .to_lowercase()
                .chars()
                .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { ' ' })
                .collect();
            s.trim().chars().take(12).fold(0u64, |l, c| {
                l.wrapping_mul(37)
                    + match c {
                        'a'..='z' => 1 + c as u64 - 'a' as u64,
                        '0'..='9' => 27 + c as u64 - '0' as u64,
                        _ => 0,
                    }
            })
        };
        for name in ["Zezima", "  bob ", "a_b-c", "Mod Ash", "123456789012345", "", "--", "x y", "ÄÖ é", "Ab\u{e9}c"]
        {
            assert_eq!(name_hash(name), slow(name), "{name:?}");
        }
        assert_eq!(name_hash("ZEZIMA"), name_hash("zezima"));
    }

    #[test]
    fn the_visible_regions_are_the_servers() {
        let mut r = [(0, 0); 4];
        // Mid-region: its own alone.
        assert_eq!(visible_regions(120, 120, &mut r), 1);
        // Near a region's south-east corner: across y, across x, then the corner.
        assert_eq!(visible_regions(140, 140, &mut r), 4);
        assert_eq!(r, [(2, 2), (2, 3), (3, 2), (3, 3)]);
        // The map's edge has no region beyond it.
        assert_eq!(visible_regions(3, 3, &mut r), 1);
    }

    /// EngineCrowdViewTest's crowd of 320 players and 320 NPCs, past both caps: each tick the mirror of its mobs, and the
    /// view made from the last is the server's, in its order.
    #[test]
    fn a_crowd_past_both_caps_is_viewed_as_the_server_views_it() {
        use crate::data::{Placement, Rules};
        use crate::link::world::{Npc, Player};
        use crate::tables::{Mob, Tables};
        let text = include_str!("../../../server/src/test/resources/fastrsc/server/view/engine-crowd-vectors.txt");
        let place = Placement {
            rules: Rules {
                tick_ms: 640,
                fatigue: false,
                batching: false,
                npc_blocking: 0,
                equipment_tab: false,
                respawn: (0, 0),
                idle_time_out: 100,
                idle_in_fights: false,
                right_click_bank: false,
            },
            npcs: Vec::new(),
            spawns: Vec::new(),
            scenery: Vec::new(),
            walls: Vec::new(),
            doors: Vec::new(),
            gates: Vec::new(),
            gather: std::collections::HashMap::new(),
        };
        let (mut m, mut t, mut seen) = (Mirror::default(), Tables::default(), Seen::default());
        let (mut ticks, mut capped) = (0, [false; 2]);
        let num = |f: &str| f.parse::<u64>().expect("a number");
        let mut lists: [Vec<u16>; 2] = Default::default();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let f: Vec<&str> = line.split(' ').collect();
            match f[0] {
                "tick" => {
                    m = Mirror::default();
                    t.begin(&place, num(f[1]) as u32);
                }
                "P" | "N" => {
                    let (index, x, y, moved, flags) =
                        (num(f[1]) as u16, num(f[2]) as u16, num(f[3]) as u16, num(f[4]), num(f[5]) as u8);
                    if f[0] == "P" {
                        let p =
                            Player { hash: index as u64 + 1000, x, y, flags, group: 10, moved, ..Player::default() };
                        if flags & LOGGED_OUT == 0 && (flags & TELEPORTING == 0 || flags & IN_COMBAT != 0) {
                            t.add_player(Mob { index, id: 0, x, y, fighting: false });
                        }
                        m.players.insert(index, p);
                    } else {
                        if flags & RESPAWNING == 0 {
                            t.add_npc(Mob { index, id: 11, x, y, fighting: false });
                        }
                        m.npcs.insert(index, Npc { id: 11, x, y, flags, moved, ..Npc::default() });
                    }
                }
                "V" => {
                    let k = (f[1] == "npcs") as usize;
                    lists[k] = f[2..].iter().map(|v| num(v) as u16).collect();
                    if k == 0 {
                        continue;
                    }
                    t.finish(m.npcs.keys().last().map_or(0, |i| i as usize + 1));
                    let v = Viewer::of(&m, 0).expect("the viewer");
                    seen.update(&m, &t, &v, &Hidden::default());
                    let players: Vec<u16> = seen.players.iter().map(|h| h.index).collect();
                    assert_eq!(players, lists[0], "tick {ticks}: the players");
                    assert_eq!(seen.npcs, lists[1], "tick {ticks}: the NPCs");
                    capped[0] |= players.len() == PLAYERS_IN_VIEW;
                    capped[1] |= seen.npcs.len() == NPCS_IN_VIEW;
                    ticks += 1;
                }
                _ => panic!("a line {line}"),
            }
        }
        assert_eq!((ticks, capped), (6, [true, true]));
    }

    #[test]
    fn a_name_hashes_as_the_server_hashes_it() {
        assert_eq!(name_hash("a"), 1);
        assert_eq!(name_hash("Ab"), 37 + 2);
        assert_eq!(name_hash(" b_ "), 2);
        assert_eq!(name_hash("a b"), 37 * 37 + 2);
        assert_eq!(name_hash("aaaaaaaaaaaaaaaa"), name_hash("aaaaaaaaaaaa"));
    }
}
