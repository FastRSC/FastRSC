//! What the bots of a world see, as tables built once a tick and shared by them (bot_lang::api, "What the bot
//! sees"), as the lab's game/viewTables.ts: scenery and walls by each tile of their footprint and by 8-tile cell, ground
//! items by cell, NPCs by server index and cell, players by cell. The map's scenery and walls are every world's
//! (`Cells`); a world's tables hold what is gone of them this tick and its moving things. A bot sees scenery,
//! walls and ground items in the 5 by 5 cells round its own (`in_grid`), NPCs and players within 15 tiles by truncated
//! pythagoras (`in_mob_view`); a read goes over the cells in order, cells by y then x, both rising, each cell's things
//! by tile the same way (a wall's direction next, a ground item's id), its NPCs and players by index.

use crate::data::{Placed, Placement, footprint};
use bot_lang::interest::{self, Interests};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// A cell's side, as a shift: 8 tiles.
const SHIFT: i32 = 3;
/// The cells each way of its own a bot sees scenery, walls and ground items in: the server's `view_distance`.
const GRID: i32 = 2;
/// The tiles each way of its own a bot sees NPCs and players within, and the square of that distance it sees them
/// short of.
const MOB_REACH: i32 = 15;
const MOB_SQUARE: i32 = 256;

#[inline]
pub fn in_grid(bx: u16, by: u16, x: u16, y: u16) -> bool {
    ((x as i32 >> SHIFT) - (bx as i32 >> SHIFT)).abs() <= GRID
        && ((y as i32 >> SHIFT) - (by as i32 >> SHIFT)).abs() <= GRID
}

#[inline]
pub fn in_mob_view(bx: u16, by: u16, x: u16, y: u16) -> bool {
    let (dx, dy) = (x as i32 - bx as i32, y as i32 - by as i32);
    dx * dx + dy * dy < MOB_SQUARE
}

/// The cells a read of a kind goes over round (bx, by): x0, x1, y0, y1, inclusive.
#[inline]
fn span(bx: u16, by: u16, mob: bool) -> (i32, i32, i32, i32) {
    let (bx, by) = (bx as i32, by as i32);
    if mob {
        ((bx - MOB_REACH) >> SHIFT, (bx + MOB_REACH) >> SHIFT, (by - MOB_REACH) >> SHIFT, (by + MOB_REACH) >> SHIFT)
    } else {
        ((bx >> SHIFT) - GRID, (bx >> SHIFT) + GRID, (by >> SHIFT) - GRID, (by >> SHIFT) + GRID)
    }
}

/// What a read of the tables went over: its cells, and the things in them.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Read {
    pub cells: u32,
    pub read: u32,
}

/// The map's things of a kind by cell, row-major, each cell's in the tables' order: indices into the placement's list.
pub struct Cells {
    cols: i32,
    rows: i32,
    start: Vec<u32>,
    items: Vec<u32>,
    /// Per tile of the map, row-major, where in its cell's run of `items` the things whose own tile it is begin;
    /// `NO_THING` for none. A cell's things are far fewer than a u16 counts (`build` holds them to it).
    first: Vec<u16>,
    width: u32,
}

/// A tile with no thing of its own (`Cells::first`).
const NO_THING: u16 = u16::MAX;

impl Cells {
    fn build(width: u32, height: u32, n: usize, at: impl Fn(usize) -> (u16, u16, u8)) -> Cells {
        let cols = width.div_ceil(8) as i32;
        let rows = height.div_ceil(8) as i32;
        let cell = |x: u16, y: u16| ((y as i32 >> SHIFT) * cols + (x as i32 >> SHIFT)) as usize;
        let mut items: Vec<u32> = (0..n as u32).collect();
        items.sort_by_key(|&i| {
            let (x, y, dir) = at(i as usize);
            (cell(x, y), y, x, dir, i)
        });
        let mut start = vec![0u32; (cols * rows + 1) as usize];
        for &i in &items {
            let (x, y, _) = at(i as usize);
            start[cell(x, y) + 1] += 1;
        }
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        // Over whole cells, so that each thing a cell holds has its tile.
        let (width, height) = (cols as u32 * 8, rows as u32 * 8);
        let mut first = vec![NO_THING; width as usize * height as usize];
        for (k, &i) in items.iter().enumerate().rev() {
            let (x, y, _) = at(i as usize);
            let off = k as u32 - start[cell(x, y)];
            assert!(off < NO_THING as u32, "a cell of {off} things or more at ({x}, {y})");
            first[y as usize * width as usize + x as usize] = off as u16;
        }
        Cells { cols, rows, start, items, first, width }
    }

    #[inline]
    fn cell(&self, cx: i32, cy: i32) -> &[u32] {
        if cx < 0 || cy < 0 || cx >= self.cols || cy >= self.rows {
            return &[];
        }
        let c = (cy * self.cols + cx) as usize;
        &self.items[self.start[c] as usize..self.start[c + 1] as usize]
    }

    /// The things whose own tile is (x, y), in order, and those after them.
    #[inline]
    fn from(&self, x: u16, y: u16) -> &[u32] {
        let t = y as usize * self.width as usize + x as usize;
        match self.first.get(t) {
            Some(&off) if (x as u32) < self.width && off != NO_THING => {
                let c = (y as usize >> SHIFT) * self.cols as usize + (x as usize >> SHIFT);
                &self.items[self.start[c] as usize + off as usize..]
            }
            _ => &[],
        }
    }

    fn bytes(&self) -> usize {
        (self.start.len() + self.items.len()) * 4 + self.first.len() * 2
    }
}

/// Hashes a tile's key (`tile_key`) of the map's, whose keys are the realm's alone: splitmix64's finaliser, every bit
/// of the key in every bit of the hash.
#[derive(Default, Clone, Copy)]
pub struct TileHasher(u64);

impl Hasher for TileHasher {
    #[inline]
    fn finish(&self) -> u64 {
        let x = self.0;
        let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0 << 8 | b as u64;
        }
    }
    #[inline]
    fn write_u32(&mut self, n: u32) {
        self.0 = n as u64;
    }
}

type TileMap<V> = HashMap<u32, V, BuildHasherDefault<TileHasher>>;

/// The map's scenery and walls by cell and by tile: a scenery's by each tile of its footprint, turned as it stands.
pub struct Fixed {
    pub scenery: Cells,
    pub walls: Cells,
    scenery_tiles: TileMap<Vec<u32>>,
    wall_tiles: TileMap<Vec<u32>>,
    /// The tiles two scenery's footprints or more cover.
    pub overlaps: usize,
}

#[inline]
fn tile_key(x: u16, y: u16) -> u32 {
    (x as u32) << 16 | y as u32
}

impl Fixed {
    pub fn new(w: u32, h: u32, p: &Placement) -> Fixed {
        let scenery = Cells::build(w, h, p.scenery.len(), |i| (p.scenery[i].x, p.scenery[i].y, 0));
        let walls = Cells::build(w, h, p.walls.len(), |i| (p.walls[i].x, p.walls[i].y, p.walls[i].dir));
        let mut scenery_tiles: TileMap<Vec<u32>> = TileMap::default();
        for i in 0..p.scenery.len() as u32 {
            let (x, y, fw, fh) = footprint(p, i);
            for ty in y..y + fh {
                for tx in x..x + fw {
                    scenery_tiles.entry(tile_key(tx, ty)).or_default().push(i);
                }
            }
        }
        for l in scenery_tiles.values_mut() {
            l.sort_by_key(|&i| (p.scenery[i as usize].y, p.scenery[i as usize].x, i));
        }
        let mut wall_tiles: TileMap<Vec<u32>> = TileMap::default();
        for (i, t) in p.walls.iter().enumerate() {
            wall_tiles.entry(tile_key(t.x, t.y)).or_default().push(i as u32);
        }
        for l in wall_tiles.values_mut() {
            l.sort_by_key(|&i| (p.walls[i as usize].dir, i));
        }
        let overlaps = scenery_tiles.values().filter(|l| l.len() > 1).count();
        Fixed { scenery, walls, scenery_tiles, wall_tiles, overlaps }
    }

    /// Its size in bytes, the maps' entries counted as their keys and lists.
    pub fn bytes(&self) -> usize {
        let map = |m: &TileMap<Vec<u32>>| m.values().map(|l| 4 + 24 + l.len() * 4).sum::<usize>();
        self.scenery.bytes() + self.walls.bytes() + map(&self.scenery_tiles) + map(&self.wall_tiles)
    }
}

/// An NPC or a player as the tables hold it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mob {
    pub index: u16,
    pub id: u16,
    pub x: u16,
    pub y: u16,
    pub fighting: bool,
}

/// Ticks an owned ground item is shown to its owner alone: the server's 64 seconds, scaled to its tick
/// (ViewUpdater's `itemVisibleFrom`).
pub const OWNED_TICKS: u32 = 100;

/// The ruler's ground item no bot owns.
pub const NO_OWNER: u32 = u32::MAX;

/// A ground item as the tables hold it, with what the server's test of each player reads. Players are their names'
/// hashes, 0 for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub x: u16,
    pub y: u16,
    pub id: u16,
    pub owner: u64,
    /// Whoever killed the player it fell from.
    pub killer: u64,
    /// The player whose death to an NPC left it.
    pub killed_by: u64,
    /// Its owner's party while the owner is in the world, 0 for none.
    pub party: u32,
    /// Its owner's alone for good: a members' item on a free world, or one that cannot be traded.
    pub owner_only: bool,
    /// The first tick whose view shows it to all, its owner's time run out; `NEVER_PUBLIC` for none yet.
    pub public_at: u32,
}

pub const NEVER_PUBLIC: u32 = u32::MAX;

impl Item {
    /// The first tick whose view shows an item that lay down in tick `spawned` to all: the view made at the end of
    /// the tick more than `OWNED_TICKS` on.
    pub fn public_after(spawned: u32) -> u32 {
        spawned.saturating_add(OWNED_TICKS + 2)
    }
}

/// The player a ground item test is of, as the server's reads it: its name's hash, iron man or not, its party's key
/// while it shares the party's loot (0 for none), and its client's highest item id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Looker {
    pub hash: u64,
    pub iron_man: bool,
    pub party: u32,
    pub max_item: i32,
}

impl Looker {
    /// A player of no party and no iron man, whose client knows every item: the ruler's bots, a hosted seat's.
    pub fn plain(hash: u64) -> Looker {
        Looker { hash, iron_man: false, party: 0, max_item: i32::MAX }
    }
}

impl Item {
    /// Whether the server shows it to `l` in the view of tick `tick`'s start, made at the end of the tick before
    /// (ViewUpdater's `itemVisibleFrom` and GroundItem's `belongsTo`): one its party's loot shares, one of no owner,
    /// its own (an iron man's own of a death to an NPC only), its killer's, an iron man's of any death to an NPC, and
    /// any other from its `public_at`, unless its owner's alone or past the client's ids.
    #[inline]
    pub fn seen_by(&self, l: &Looker, tick: u32) -> bool {
        if l.party != 0 && self.party == l.party {
            return true;
        }
        let died = self.killed_by != 0;
        if l.iron_man && died {
            if self.killed_by == l.hash {
                return true;
            }
        } else if self.owner == 0 || self.owner == l.hash {
            return true;
        }
        if self.owner_only {
            return false;
        }
        if self.killer == l.hash {
            return true;
        }
        if self.id as i32 > l.max_item {
            return false;
        }
        (l.iron_man && died) || tick >= self.public_at
    }
}

/// A seat's views' lists of NPCs, players and ground items: those made, and those its interests left empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sights {
    pub made: [u64; 3],
    pub skipped: [u64; 3],
}

impl Sights {
    pub const NPCS: usize = 0;
    pub const PLAYERS: usize = 1;
    pub const GROUND: usize = 2;

    /// Whether `want` has `interest`, counted as list `k` made or skipped.
    fn count(&mut self, want: Interests, interest: Interests, k: usize) -> bool {
        let on = want & interest != 0;
        if on {
            self.made[k] += 1;
        } else {
            self.skipped[k] += 1;
        }
        on
    }
}

/// What one player sees of the tables' mobs in its range: its own index, never among them, and the lists its view
/// holds by the server's rules, ascending (none for every one in range, as the ruler's bots see); the players its
/// client was last shown skulled, ascending; and its ground items' looker.
#[derive(Clone, Copy, Debug)]
pub struct Sight<'a> {
    pub me: u16,
    pub looker: Looker,
    pub npcs: Option<&'a [u16]>,
    pub players: Option<&'a [u16]>,
    pub skulls: &'a [u16],
}

impl Sight<'_> {
    /// Every mob in range, the ground items as `looker` sees them, no player skulled.
    pub fn all(me: u16, looker: Looker) -> Sight<'static> {
        Sight { me, looker, npcs: None, players: None, skulls: &[] }
    }

    /// Whether its client was last shown player `index` skulled.
    #[inline]
    pub fn skulled(&self, index: u16) -> bool {
        self.skulls.binary_search(&index).is_ok()
    }

    #[inline]
    pub fn npc(&self, index: u16) -> bool {
        self.npcs.is_none_or(|l| l.binary_search(&index).is_ok())
    }

    #[inline]
    pub fn player(&self, index: u16) -> bool {
        index != self.me && self.players.is_none_or(|l| l.binary_search(&index).is_ok())
    }
}

/// Things by cell: in the order a cell's are read, each cell's a range of them, the cells row-major over `cols` by
/// `rows` from the origin, as far as any thing has stood.
struct Bucketed<T> {
    all: Vec<T>,
    /// Each cell's range in `all`; empty for a cell that holds none.
    span: Vec<(u32, u32)>,
    cols: u32,
    rows: u32,
    /// The cells whose range `span` holds.
    filled: Vec<u32>,
    /// The sort's scratch: each thing with its cell.
    keyed: Vec<(u32, T)>,
    swap: Vec<(u32, T)>,
}

impl<T> Default for Bucketed<T> {
    fn default() -> Self {
        Bucketed {
            all: Vec::new(),
            span: Vec::new(),
            cols: 0,
            rows: 0,
            filled: Vec::new(),
            keyed: Vec::new(),
            swap: Vec::new(),
        }
    }
}

#[inline]
fn cell_key(cx: i32, cy: i32) -> u32 {
    (cx as u32) << 16 | cy as u32
}

impl<T: Copy> Bucketed<T> {
    /// Its things sorted by cell, row by row, then by `order`, those of one order as they were given: a stable radix
    /// sort by cell, a byte a pass, of the things in `order`.
    fn sort<K: Ord>(&mut self, at: impl Fn(&T) -> (u16, u16), order: impl Fn(&T) -> K) {
        if !self.all.is_sorted_by_key(&order) {
            self.all.sort_by_key(&order);
        }
        let cell = |t: &T| {
            let (x, y) = at(t);
            ((x >> SHIFT) as u32, (y >> SHIFT) as u32)
        };
        for &c in &self.filled {
            self.span[c as usize] = (0, 0);
        }
        self.filled.clear();
        let (cols, rows) = self.all.iter().fold((self.cols, self.rows), |(c, r), t| {
            let (cx, cy) = cell(t);
            (c.max(cx + 1), r.max(cy + 1))
        });
        if (cols, rows) != (self.cols, self.rows) {
            (self.cols, self.rows) = (cols, rows);
            self.span.clear();
            self.span.resize(cols as usize * rows as usize, (0, 0));
        }
        self.keyed.clear();
        self.keyed.extend(self.all.iter().map(|t| {
            let (cx, cy) = cell(t);
            (cy * cols + cx, *t)
        }));
        let most = (cols * rows).saturating_sub(1);
        let mut shift = 0;
        while let Some(&fill) = self.keyed.first()
            && shift < 32
            && (shift == 0 || most >> shift != 0)
        {
            let mut count = [0u32; 257];
            for &(k, _) in &self.keyed {
                count[(k >> shift & 0xff) as usize + 1] += 1;
            }
            for b in 0..256 {
                count[b + 1] += count[b];
            }
            self.swap.clear();
            self.swap.resize(self.keyed.len(), fill);
            for &e in &self.keyed {
                let b = &mut count[(e.0 >> shift & 0xff) as usize];
                self.swap[*b as usize] = e;
                *b += 1;
            }
            std::mem::swap(&mut self.keyed, &mut self.swap);
            shift += 8;
        }
        self.all.clear();
        self.all.extend(self.keyed.iter().map(|&(_, t)| t));
        let mut b = 0;
        while b < self.keyed.len() {
            let k = self.keyed[b].0;
            let e = b + self.keyed[b..].iter().take_while(|&&(c, _)| c == k).count();
            self.span[k as usize] = (b as u32, e as u32);
            self.filled.push(k);
            b = e;
        }
    }

    #[inline]
    fn cell(&self, cx: i32, cy: i32) -> &[T] {
        if cx < 0 || cy < 0 || cx as u32 >= self.cols || cy as u32 >= self.rows {
            return &[];
        }
        let (b, e) = self.span[(cy as u32 * self.cols + cx as u32) as usize];
        &self.all[b as usize..e as usize]
    }

    fn bytes(&self) -> usize {
        self.all.capacity() * std::mem::size_of::<T>()
            + (self.keyed.capacity() + self.swap.capacity()) * std::mem::size_of::<(u32, T)>()
            + self.span.capacity() * 8
            + self.filled.capacity() * 4
    }
}

/// The scenery or the walls the world put down that it did not boot with, this tick's: each one's index is the
/// placement's count of its kind and its place here (`Tables::scenery_of`); by cell and by each tile it covers.
#[derive(Default)]
struct Added {
    base: u32,
    all: Vec<Placed>,
    /// Each one's tiles: x, y, width, height.
    covers: Vec<(u16, u16, u16, u16)>,
    cells: TileMap<(u32, u32)>,
    tiles: TileMap<Vec<u32>>,
}

impl Added {
    fn clear(&mut self, base: usize) {
        self.base = base as u32;
        self.all.clear();
        self.covers.clear();
    }

    /// Done: by cell, each cell's by tile, then direction; and by tile.
    fn finish(&mut self) {
        let mut order: Vec<u32> = (0..self.all.len() as u32).collect();
        let key = |t: &Placed| ((t.y as i32 >> SHIFT), (t.x as i32 >> SHIFT), t.y, t.x, t.dir, t.id);
        order.sort_by_key(|&k| key(&self.all[k as usize]));
        self.all = order.iter().map(|&k| self.all[k as usize]).collect();
        self.covers = order.iter().map(|&k| self.covers[k as usize]).collect();
        self.cells.clear();
        self.tiles.clear();
        let mut k = 0;
        while k < self.all.len() {
            let c = cell_key(self.all[k].x as i32 >> SHIFT, self.all[k].y as i32 >> SHIFT);
            let mut j = k + 1;
            while j < self.all.len() && cell_key(self.all[j].x as i32 >> SHIFT, self.all[j].y as i32 >> SHIFT) == c {
                j += 1;
            }
            self.cells.insert(c, (k as u32, j as u32));
            k = j;
        }
        for (k, &(x, y, w, h)) in self.covers.iter().enumerate() {
            for ty in y..y.saturating_add(h) {
                for tx in x..x.saturating_add(w) {
                    self.tiles.entry(tile_key(tx, ty)).or_default().push(self.base + k as u32);
                }
            }
        }
    }

    fn cell(&self, cx: i32, cy: i32) -> std::ops::Range<u32> {
        if cx < 0 || cy < 0 || self.all.is_empty() {
            return 0..0;
        }
        match self.cells.get(&cell_key(cx, cy)) {
            Some(&(a, b)) => a..b,
            None => 0..0,
        }
    }

    /// The first in order whose own tile is (x, y), of the direction if one is given, as its index in `all`.
    #[inline]
    fn first(&self, x: u16, y: u16, dir: Option<u8>) -> Option<u32> {
        if self.all.is_empty() {
            return None;
        }
        self.cell(x as i32 >> SHIFT, y as i32 >> SHIFT).find(|&k| {
            let t = &self.all[k as usize];
            (t.x, t.y) == (x, y) && dir.is_none_or(|d| t.dir == d)
        })
    }

    fn bytes(&self) -> usize {
        self.all.capacity() * (std::mem::size_of::<Placed>() + 8) + self.cells.capacity() * 12 + self.tiles.len() * 32
    }
}

/// One world's tables, one tick's.
#[derive(Default)]
pub struct Tables {
    pub tick: u32,
    /// The map's scenery and walls gone this tick (a tree felled, a door opened for good).
    scenery_gone: Vec<bool>,
    walls_gone: Vec<bool>,
    /// What the world put down in their places, or where none stood.
    scenery_added: Added,
    walls_added: Added,
    npcs: Bucketed<Mob>,
    /// The NPCs' places in `npcs` by server index; `u32::MAX` for one dead.
    npc_at: Vec<u32>,
    players: Bucketed<Mob>,
    /// The players' places in `players` by server index; `u32::MAX` for none.
    player_at: Vec<u32>,
    ground: Bucketed<Item>,
}

impl Tables {
    /// Begins the tables of tick `tick`'s start, of the world as it stands then: none of the map's things gone, no
    /// NPCs, players or ground items, until the world's are given (`scenery_gone` to `add_ground`), then `finish`. Which
    /// of the mobs in its range a player sees is its `Sight`'s.
    pub fn begin(&mut self, p: &Placement, tick: u32) {
        self.tick = tick;
        self.scenery_gone.clear();
        self.scenery_gone.resize(p.scenery.len(), false);
        self.walls_gone.clear();
        self.walls_gone.resize(p.walls.len(), false);
        self.scenery_added.clear(p.scenery.len());
        self.walls_added.clear(p.walls.len());
        self.npcs.all.clear();
        self.npc_at.clear();
        self.players.all.clear();
        self.player_at.clear();
        self.ground.all.clear();
    }

    /// A scenery of the map's gone this tick (a tree felled, a gate opened for good), by its index in the placement's.
    #[inline]
    pub fn scenery_gone(&mut self, i: u32) {
        self.scenery_gone[i as usize] = true;
    }

    /// A boundary of the map's gone this tick (a door opened for good), by its index in the placement's.
    #[inline]
    pub fn wall_gone(&mut self, i: u32) {
        self.walls_gone[i as usize] = true;
    }

    /// A scenery the world put down that it did not boot with: `w` and `h` its def's size.
    pub fn scenery_added(&mut self, id: u16, x: u16, y: u16, dir: u8, w: u8, h: u8) {
        let t = Placed { id, x, y, dir, w: w.max(1), h: h.max(1) };
        let turned = dir != 0 && dir != 4;
        let (fw, fh) = if turned { (t.h, t.w) } else { (t.w, t.h) };
        self.scenery_added.all.push(t);
        self.scenery_added.covers.push((x, y, fw as u16, fh as u16));
    }

    /// A boundary the world put down that it did not boot with.
    pub fn wall_added(&mut self, id: u16, x: u16, y: u16, dir: u8) {
        self.walls_added.all.push(Placed { id, x, y, dir, w: 1, h: 1 });
        self.walls_added.covers.push((x, y, 1, 1));
    }

    /// An NPC alive, of the placement's spawns, shown to every bot.
    #[inline]
    pub fn add_npc(&mut self, m: Mob) {
        self.npcs.all.push(m);
    }

    /// A player, shown to every other bot.
    #[inline]
    pub fn add_player(&mut self, m: Mob) {
        self.players.all.push(m);
    }

    /// A ground item lying, shown to the bots `Item::seen_by` says.
    #[inline]
    pub fn add_ground(&mut self, g: Item) {
        self.ground.all.push(g);
    }

    /// Done: the things given put in their cells, in the tables' order. `spawns`: the placement's NPC spawns.
    pub fn finish(&mut self, spawns: usize) {
        self.scenery_added.finish();
        self.walls_added.finish();
        self.npcs.sort(|m| (m.x, m.y), |m| m.index);
        self.npc_at.resize(spawns, u32::MAX);
        for (k, m) in self.npcs.all.iter().enumerate() {
            self.npc_at[m.index as usize] = k as u32;
        }
        // Players are by index alone: names are not the tables'.
        self.players.sort(|m| (m.x, m.y), |m| m.index);
        let most = self.players.all.iter().map(|m| m.index as usize + 1).max().unwrap_or(0);
        self.player_at.resize(most, u32::MAX);
        for (k, m) in self.players.all.iter().enumerate() {
            self.player_at[m.index as usize] = k as u32;
        }
        self.ground.sort(|g| (g.x, g.y), |g| (g.y, g.x, g.id));
    }

    /// Its size in bytes.
    pub fn bytes(&self) -> usize {
        self.scenery_gone.capacity()
            + self.walls_gone.capacity()
            + self.scenery_added.bytes()
            + self.walls_added.bytes()
            + self.npcs.bytes()
            + self.npc_at.capacity() * 4
            + self.player_at.capacity() * 4
            + self.players.bytes()
            + self.ground.bytes()
    }

    /// The scenery of an index the tables gave: the placement's, or one the world put down.
    #[inline]
    pub fn scenery_of<'a>(&'a self, p: &'a Placement, i: u32) -> &'a Placed {
        match i.checked_sub(self.scenery_added.base) {
            Some(k) => &self.scenery_added.all[k as usize],
            None => &p.scenery[i as usize],
        }
    }

    /// The boundary of an index the tables gave.
    #[inline]
    pub fn wall_of<'a>(&'a self, p: &'a Placement, i: u32) -> &'a Placed {
        match i.checked_sub(self.walls_added.base) {
            Some(k) => &self.walls_added.all[k as usize],
            None => &p.walls[i as usize],
        }
    }

    /// Of one kind, the map's things standing and the world's added, of the cells round (bx, by), merged in each
    /// cell by tile, then direction.
    fn placed(
        cells: &Cells,
        gone: &[bool],
        listed: &[Placed],
        added: &Added,
        bx: u16,
        by: u16,
        mut out: impl FnMut(u32),
    ) -> Read {
        let (x0, x1, y0, y1) = span(bx, by, false);
        let mut r = Read { cells: ((x1 - x0 + 1) * (y1 - y0 + 1)) as u32, read: 0 };
        let key = |t: &Placed| (t.y, t.x, t.dir);
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                let mut extra = added.cell(cx, cy).peekable();
                for &i in cells.cell(cx, cy) {
                    if gone[i as usize] {
                        continue;
                    }
                    while let Some(&k) = extra.peek()
                        && key(&added.all[k as usize]) < key(&listed[i as usize])
                    {
                        r.read += 1;
                        out(added.base + k);
                        extra.next();
                    }
                    r.read += 1;
                    out(i);
                }
                for k in extra {
                    r.read += 1;
                    out(added.base + k);
                }
            }
        }
        r
    }

    /// The scenery a bot on (bx, by) sees, as the tables' indices (`scenery_of`), in order.
    pub fn scenery(&self, realm: &crate::Realm, bx: u16, by: u16, out: impl FnMut(u32)) -> Read {
        let (f, p) = (&realm.fixed, &realm.place);
        Self::placed(&f.scenery, &self.scenery_gone, &p.scenery, &self.scenery_added, bx, by, out)
    }

    /// The walls a bot on (bx, by) sees, as the tables' indices (`wall_of`), in order.
    pub fn walls(&self, realm: &crate::Realm, bx: u16, by: u16, out: impl FnMut(u32)) -> Read {
        let (f, p) = (&realm.fixed, &realm.place);
        Self::placed(&f.walls, &self.walls_gone, &p.walls, &self.walls_added, bx, by, out)
    }

    /// The ground items `l` on (bx, by) sees, in order: those the server shows it of the cells read.
    pub fn ground(&self, bx: u16, by: u16, l: &Looker, mut out: impl FnMut(&Item)) -> Read {
        let (x0, x1, y0, y1) = span(bx, by, false);
        let mut r = Read { cells: ((x1 - x0 + 1) * (y1 - y0 + 1)) as u32, read: 0 };
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                let c = self.ground.cell(cx, cy);
                r.read += c.len() as u32;
                c.iter().filter(|g| g.seen_by(l, self.tick)).for_each(&mut out);
            }
        }
        r
    }

    fn mobs(b: &Bucketed<Mob>, bx: u16, by: u16, seen: impl Fn(u16) -> bool, mut out: impl FnMut(&Mob)) -> Read {
        let (x0, x1, y0, y1) = span(bx, by, true);
        let mut r = Read { cells: ((x1 - x0 + 1) * (y1 - y0 + 1)) as u32, read: 0 };
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                let l = b.cell(cx, cy);
                r.read += l.len() as u32;
                for m in l.iter().filter(|m| in_mob_view(bx, by, m.x, m.y) && seen(m.index)) {
                    out(m);
                }
            }
        }
        r
    }

    /// The NPCs `s` on (bx, by) sees, in order.
    pub fn npcs(&self, bx: u16, by: u16, s: &Sight, out: impl FnMut(&Mob)) -> Read {
        Self::mobs(&self.npcs, bx, by, |i| s.npc(i), out)
    }

    /// The players `s` on (bx, by) sees, in order: never its own.
    pub fn players(&self, bx: u16, by: u16, s: &Sight, out: impl FnMut(&Mob)) -> Read {
        Self::mobs(&self.players, bx, by, |i| s.player(i), out)
    }

    /// Every mob in range of (bx, by), in order, whoever sees it: the candidates of a player's view.
    pub fn mobs_in_range(&self, npcs: bool, bx: u16, by: u16, out: impl FnMut(&Mob)) -> Read {
        Self::mobs(if npcs { &self.npcs } else { &self.players }, bx, by, |_| true, out)
    }

    /// What `s` on (bx, by) sees, into `v`'s lists of things, in the tables' order: its NPCs, players and ground items
    /// as `sight_mobs` makes them, the scenery and boundaries always.
    #[allow(clippy::too_many_arguments)]
    pub fn sight(
        &self,
        realm: &crate::Realm,
        bx: u16,
        by: u16,
        s: &Sight,
        want: Interests,
        v: &mut bot_view::View,
        made: &mut Sights,
    ) {
        use bot_view::Thing;
        self.sight_mobs(bx, by, s, want, v, made);
        let place = &realm.place;
        v.boundaries.clear();
        self.walls(realm, bx, by, |i| {
            let w = self.wall_of(place, i);
            v.boundaries.push(Thing { x: w.x, y: w.y, id: w.id, dir: w.dir });
        });
        v.scenery.clear();
        self.scenery(realm, bx, by, |i| {
            let w = self.scenery_of(place, i);
            v.scenery.push(Thing { x: w.x, y: w.y, id: w.id, dir: w.dir });
        });
    }

    /// The NPCs, players and ground items `s` on (bx, by) sees, into `v`'s lists, each only where `want` has its interest
    /// (bot_lang's interest.rs), else left empty; each list made or left empty counted in `made`.
    pub fn sight_mobs(&self, bx: u16, by: u16, s: &Sight, want: Interests, v: &mut bot_view::View, made: &mut Sights) {
        use bot_view::{Ground, MOB_FIGHTING, MOB_SKULLED, Mob as Seen};
        let fights = |m: &Mob| if m.fighting { MOB_FIGHTING } else { 0 };
        let skull = |m: &Mob| if s.skulled(m.index) { MOB_SKULLED } else { 0 };
        v.npcs.clear();
        if made.count(want, interest::NPCS, Sights::NPCS) {
            self.npcs(bx, by, s, |m| v.npcs.push(Seen { index: m.index, id: m.id, x: m.x, y: m.y, bits: fights(m) }));
        }
        v.players.clear();
        if made.count(want, interest::PLAYERS, Sights::PLAYERS) {
            self.players(bx, by, s, |m| {
                v.players.push(Seen { index: m.index, id: 0, x: m.x, y: m.y, bits: fights(m) | skull(m) })
            });
        }
        v.ground.clear();
        if made.count(want, interest::GROUND, Sights::GROUND) {
            self.ground(bx, by, &s.looker, |g| v.ground.push(Ground { x: g.x, y: g.y, id: g.id }));
        }
    }

    /// The NPC of a server index, alive.
    #[inline]
    pub fn npc(&self, index: u32) -> Option<&Mob> {
        match self.npc_at.get(index as usize) {
            Some(&k) if k != u32::MAX => Some(&self.npcs.all[k as usize]),
            _ => None,
        }
    }

    /// The player of a server index, in the world.
    #[inline]
    pub fn player(&self, index: u32) -> Option<&Mob> {
        match self.player_at.get(index as usize) {
            Some(&k) if k != u32::MAX => Some(&self.players.all[k as usize]),
            _ => None,
        }
    }

    /// Of the scenery a bot on (bx, by) sees (`scenery`) whose own tile is (x, y), the first in that order, as the
    /// tables' index (`scenery_of`): the map's by its tile, the world's of the tile's cell.
    pub fn scenery_seen(&self, f: &Fixed, p: &Placement, bx: u16, by: u16, x: u16, y: u16) -> Option<u32> {
        if !in_grid(bx, by, x, y) {
            return None;
        }
        let baked = f
            .scenery
            .from(x, y)
            .iter()
            .take_while(|&&i| (p.scenery[i as usize].x, p.scenery[i as usize].y) == (x, y))
            .find(|&&i| !self.scenery_gone[i as usize]);
        let added = self.scenery_added.first(x, y, None);
        match (baked, added) {
            // `placed` puts the world's before the map's of the tile only where its direction is the less.
            (Some(&b), Some(a)) if self.scenery_added.all[a as usize].dir >= p.scenery[b as usize].dir => Some(b),
            (Some(&b), None) => Some(b),
            (_, a) => a.map(|a| self.scenery_added.base + a),
        }
    }

    /// The boundary a bot on (bx, by) sees (`walls`) on (x, y) of the direction, the first in that order, as the
    /// tables' index (`wall_of`).
    #[allow(clippy::too_many_arguments)]
    pub fn wall_seen(&self, f: &Fixed, p: &Placement, bx: u16, by: u16, x: u16, y: u16, dir: u8) -> Option<u32> {
        if !in_grid(bx, by, x, y) {
            return None;
        }
        let baked = f
            .walls
            .from(x, y)
            .iter()
            .take_while(|&&i| (p.walls[i as usize].x, p.walls[i as usize].y) == (x, y))
            .find(|&&i| p.walls[i as usize].dir == dir && !self.walls_gone[i as usize]);
        match baked {
            Some(&b) => Some(b),
            None => self.walls_added.first(x, y, Some(dir)).map(|a| self.walls_added.base + a),
        }
    }

    /// Whether a bot on (bx, by) that `l` is sees a ground item of `id` on (x, y) (`ground`).
    pub fn ground_seen(&self, bx: u16, by: u16, l: &Looker, x: u16, y: u16, id: u16) -> bool {
        in_grid(bx, by, x, y) && self.ground_on(x, y, l).any(|(g, seen)| seen && g.id == id)
    }

    /// The NPC of a server index a bot on (bx, by) that `s` is sees (`npcs`).
    #[inline]
    pub fn npc_seen(&self, bx: u16, by: u16, s: &Sight, index: u32) -> Option<&Mob> {
        self.npc(index).filter(|m| in_mob_view(bx, by, m.x, m.y) && s.npc(m.index))
    }

    /// The player of a server index a bot on (bx, by) that `s` is sees (`players`).
    #[inline]
    pub fn player_seen(&self, bx: u16, by: u16, s: &Sight, index: u32) -> Option<&Mob> {
        self.player(index).filter(|m| in_mob_view(bx, by, m.x, m.y) && s.player(m.index))
    }

    /// Whether the lookups of a thing seen (`scenery_seen` to `player_seen`) give what a search of view `v`, made of
    /// these tables for a bot on (bx, by) that `s` is (`sight`), finds first: for each thing in it, and for the keys
    /// round them; with `wide`, for every tile of the cells round the bot's and one cell past them. The first that
    /// differs, told.
    #[allow(clippy::too_many_arguments)]
    pub fn check_seen(
        &self,
        f: &Fixed,
        p: &Placement,
        bx: u16,
        by: u16,
        s: &Sight,
        v: &bot_view::View,
        wide: bool,
    ) -> Result<(), String> {
        use bot_view::MOB_FIGHTING;
        let mut tiles: Vec<(u16, u16)> = Vec::new();
        let near = |x: u16, y: u16, out: &mut Vec<(u16, u16)>| {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)] {
                out.push(((x as i32 + dx).max(0) as u16, (y as i32 + dy).max(0) as u16));
            }
        };
        for t in v.scenery.iter().chain(&v.boundaries) {
            near(t.x, t.y, &mut tiles);
        }
        for g in &v.ground {
            near(g.x, g.y, &mut tiles);
        }
        if wide {
            let r = (GRID + 1) << SHIFT;
            let (cx, cy) = ((bx as i32 >> SHIFT) << SHIFT, (by as i32 >> SHIFT) << SHIFT);
            for y in (cy - r).max(0)..cy + r + 8 {
                for x in (cx - r).max(0)..cx + r + 8 {
                    tiles.push((x as u16, y as u16));
                }
            }
        }
        for &(x, y) in &tiles {
            let want = v.scenery.iter().find(|t| (t.x, t.y) == (x, y)).map(|t| (t.id, t.dir));
            let got = self.scenery_seen(f, p, bx, by, x, y).map(|i| self.scenery_of(p, i)).map(|t| (t.id, t.dir));
            if want != got {
                return Err(format!("scenery on ({x}, {y}): the view's {want:?}, looked up {got:?}"));
            }
            for dir in 0..8 {
                let want = v.boundaries.iter().find(|t| (t.x, t.y, t.dir) == (x, y, dir)).map(|t| t.id);
                let got = self.wall_seen(f, p, bx, by, x, y, dir).map(|i| self.wall_of(p, i).id);
                if want != got {
                    return Err(format!("wall on ({x}, {y}) dir {dir}: the view's {want:?}, looked up {got:?}"));
                }
            }
            for id in 0..4u16.max(v.ground.iter().map(|g| g.id + 2).max().unwrap_or(0)) {
                let want = v.ground.iter().any(|g| (g.x, g.y, g.id) == (x, y, id));
                if want != self.ground_seen(bx, by, &s.looker, x, y, id) {
                    return Err(format!("ground item {id} on ({x}, {y}): the view's {want}"));
                }
            }
        }
        let most = v.npcs.iter().chain(&v.players).map(|m| m.index as u32 + 2).max().unwrap_or(0);
        let most = most.max(self.npc_at.len() as u32).max(self.player_at.len() as u32 + 1);
        for index in 0..most {
            let seen = |l: &[bot_view::Mob]| {
                l.iter().find(|m| m.index as u32 == index).map(|m| (m.x, m.y, m.id, m.bits & MOB_FIGHTING != 0))
            };
            let found = |m: Option<&Mob>| m.map(|m| (m.x, m.y, m.id, m.fighting));
            if seen(&v.npcs) != found(self.npc_seen(bx, by, s, index)) {
                return Err(format!("NPC {index}: the view's {:?}", seen(&v.npcs)));
            }
            let player = found(self.player_seen(bx, by, s, index)).map(|m| (m.0, m.1, 0, m.3));
            if seen(&v.players) != player {
                return Err(format!("player {index}: the view's {:?}, looked up {player:?}", seen(&v.players)));
            }
        }
        Ok(())
    }

    /// The scenery on a tile, any it covers, standing, as the tables' indices, in order: the map's, then the world's.
    pub fn scenery_on<'a>(&'a self, realm: &'a crate::Realm, x: u16, y: u16) -> impl Iterator<Item = u32> + 'a {
        let baked = realm.fixed.scenery_tiles.get(&tile_key(x, y)).into_iter().flatten().copied();
        let added = self.scenery_added.tiles.get(&tile_key(x, y)).into_iter().flatten().copied();
        baked.filter(|&i| !self.scenery_gone[i as usize]).chain(added)
    }

    /// The walls on a tile, standing, as the tables' indices: the map's by direction, then the world's.
    pub fn walls_on<'a>(&'a self, realm: &'a crate::Realm, x: u16, y: u16) -> impl Iterator<Item = u32> + 'a {
        let baked = realm.fixed.wall_tiles.get(&tile_key(x, y)).into_iter().flatten().copied();
        let added = self.walls_added.tiles.get(&tile_key(x, y)).into_iter().flatten().copied();
        baked.filter(|&i| !self.walls_gone[i as usize]).chain(added)
    }

    /// The scenery on a tile, any it covers, as a bot on (bx, by) is answered it, as the tables' indices, in order: of
    /// those whose own tile is in view (`in_grid`), the standing (`scenery_on`); of the rest, the map's as it placed
    /// them, gone or not.
    pub fn scenery_shown<'a>(
        &'a self,
        realm: &'a crate::Realm,
        bx: u16,
        by: u16,
        x: u16,
        y: u16,
    ) -> impl Iterator<Item = u32> + 'a {
        let p = &realm.place;
        let seen = move |i: &u32| in_grid(bx, by, p.scenery[*i as usize].x, p.scenery[*i as usize].y);
        let baked = realm.fixed.scenery_tiles.get(&tile_key(x, y)).into_iter().flatten().copied();
        let added = self.scenery_added.tiles.get(&tile_key(x, y)).into_iter().flatten().copied();
        let added = added.filter(move |&i| {
            let t = &self.scenery_added.all[(i - self.scenery_added.base) as usize];
            in_grid(bx, by, t.x, t.y)
        });
        baked.filter(move |i| !seen(i) || !self.scenery_gone[*i as usize]).chain(added)
    }

    /// The walls on a tile as a bot on (bx, by) is answered them, as the tables' indices: in view (`in_grid`), the
    /// standing (`walls_on`); else the map's as it placed them.
    pub fn walls_shown<'a>(
        &'a self,
        realm: &'a crate::Realm,
        bx: u16,
        by: u16,
        x: u16,
        y: u16,
    ) -> impl Iterator<Item = u32> + 'a {
        let seen = in_grid(bx, by, x, y);
        let baked = realm.fixed.wall_tiles.get(&tile_key(x, y)).into_iter().flatten().copied();
        let added = self.walls_added.tiles.get(&tile_key(x, y)).into_iter().flatten().copied().filter(move |_| seen);
        baked.filter(move |&i| !seen || !self.walls_gone[i as usize]).chain(added)
    }

    /// The scenery whose own tile is (x, y) as a bot on (bx, by) is answered it, as the tables' index: in view, the one
    /// it sees (`scenery_seen`); else the first the map places there.
    pub fn scenery_as_shown(&self, f: &Fixed, p: &Placement, bx: u16, by: u16, x: u16, y: u16) -> Option<u32> {
        if in_grid(bx, by, x, y) {
            return self.scenery_seen(f, p, bx, by, x, y);
        }
        f.scenery.from(x, y).first().copied().filter(|&i| (p.scenery[i as usize].x, p.scenery[i as usize].y) == (x, y))
    }

    /// The boundary on (x, y) of the direction as a bot on (bx, by) is answered it: in view, the one it sees
    /// (`wall_seen`); else the one the map places there.
    #[allow(clippy::too_many_arguments)]
    pub fn wall_as_shown(&self, f: &Fixed, p: &Placement, bx: u16, by: u16, x: u16, y: u16, dir: u8) -> Option<u32> {
        if in_grid(bx, by, x, y) {
            return self.wall_seen(f, p, bx, by, x, y, dir);
        }
        f.walls
            .from(x, y)
            .iter()
            .take_while(|&&i| (p.walls[i as usize].x, p.walls[i as usize].y) == (x, y))
            .find(|&&i| p.walls[i as usize].dir == dir)
            .copied()
    }

    /// The scenery standing whose own tile is (x, y): a command's target there.
    pub fn scenery_at<'a>(&'a self, realm: &'a crate::Realm, x: u16, y: u16) -> Option<&'a Placed> {
        self.scenery_on(realm, x, y).map(|i| self.scenery_of(&realm.place, i)).find(|t| (t.x, t.y) == (x, y))
    }

    /// The boundary standing on (x, y) of the direction.
    pub fn wall_at<'a>(&'a self, realm: &'a crate::Realm, x: u16, y: u16, dir: u8) -> Option<&'a Placed> {
        self.walls_on(realm, x, y).map(|i| self.wall_of(&realm.place, i)).find(|t| t.dir == dir)
    }

    /// The scenery whose own tile is (x, y) that a command of a bot on (bx, by) acts on: in view, the one standing
    /// (`scenery_at`); else the one the map places there, as `scenery_as_shown` answers it.
    pub fn scenery_target<'a>(
        &'a self,
        realm: &'a crate::Realm,
        bx: u16,
        by: u16,
        x: u16,
        y: u16,
    ) -> Option<&'a Placed> {
        if in_grid(bx, by, x, y) {
            return self.scenery_at(realm, x, y);
        }
        let i = self.scenery_as_shown(&realm.fixed, &realm.place, bx, by, x, y)?;
        Some(&realm.place.scenery[i as usize])
    }

    /// The boundary on (x, y) of the direction that a command of a bot on (bx, by) acts on, as `scenery_target`.
    #[allow(clippy::too_many_arguments)]
    pub fn wall_target<'a>(
        &'a self,
        realm: &'a crate::Realm,
        bx: u16,
        by: u16,
        x: u16,
        y: u16,
        dir: u8,
    ) -> Option<&'a Placed> {
        if in_grid(bx, by, x, y) {
            return self.wall_at(realm, x, y, dir);
        }
        let i = self.wall_as_shown(&realm.fixed, &realm.place, bx, by, x, y, dir)?;
        Some(&realm.place.walls[i as usize])
    }

    /// The ground items on a tile, in order, with whether the server shows each to `l`.
    pub fn ground_on<'a>(&'a self, x: u16, y: u16, l: &'a Looker) -> impl Iterator<Item = (&'a Item, bool)> {
        let tick = self.tick;
        self.ground
            .cell(x as i32 >> SHIFT, y as i32 >> SHIFT)
            .iter()
            .filter(move |g| (g.x, g.y) == (x, y))
            .map(move |g| (g, g.seen_by(l, tick)))
    }

    /// The NPCs on a tile `s` sees, its range aside, in order.
    pub fn npcs_on<'a>(&'a self, x: u16, y: u16, s: &'a Sight) -> impl Iterator<Item = &'a Mob> {
        self.npcs
            .cell(x as i32 >> SHIFT, y as i32 >> SHIFT)
            .iter()
            .filter(move |m| (m.x, m.y) == (x, y) && s.npc(m.index))
    }

    /// The players on a tile `s` sees, its range aside, in order.
    pub fn players_on<'a>(&'a self, x: u16, y: u16, s: &'a Sight) -> impl Iterator<Item = &'a Mob> {
        self.players
            .cell(x as i32 >> SHIFT, y as i32 >> SHIFT)
            .iter()
            .filter(move |m| (m.x, m.y) == (x, y) && s.player(m.index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_owned_item_is_its_owners_alone_until_the_server_shows_it_to_all() {
        let dropped = Item {
            x: 1,
            y: 1,
            id: 2,
            owner: 7,
            killer: 0,
            killed_by: 0,
            party: 0,
            owner_only: false,
            public_at: Item::public_after(50),
        };
        let (seven, eight, nine) = (Looker::plain(7), Looker::plain(8), Looker::plain(9));
        // The owner's client is sent it in the view made at the end of tick 50, read at 51; another's 101 ticks on,
        // as the lab's world sends it.
        assert!(dropped.seen_by(&seven, 51));
        assert!(!dropped.seen_by(&eight, 51));
        assert!(!dropped.seen_by(&eight, 50 + OWNED_TICKS + 1));
        assert!(dropped.seen_by(&eight, 50 + OWNED_TICKS + 2));
        let nobodys = Item { owner: 0, ..dropped };
        assert!(nobodys.seen_by(&eight, 51));
        let loot = Item { killer: 9, ..dropped };
        assert!(loot.seen_by(&nine, 51) && !loot.seen_by(&eight, 51));
        let owners = Item { public_at: NEVER_PUBLIC, owner_only: true, killer: 9, ..dropped };
        assert!(owners.seen_by(&seven, u32::MAX) && !owners.seen_by(&eight, u32::MAX) && !owners.seen_by(&nine, 51));
    }

    /// GroundItem's `belongsTo` and ViewUpdater's `itemVisibleFrom`: a party sharing loot sees its members' drops, an
    /// iron man sees every pile a death to an NPC left but owns only his own, and a client sees no item past its ids
    /// until it is its own.
    #[test]
    fn parties_iron_men_and_the_clients_ids_are_the_servers_tests() {
        let drop = Item {
            x: 1,
            y: 1,
            id: 20,
            owner: 7,
            killer: 0,
            killed_by: 0,
            party: 3,
            owner_only: false,
            public_at: NEVER_PUBLIC,
        };
        let sharer = Looker { party: 3, ..Looker::plain(8) };
        assert!(drop.seen_by(&sharer, 1));
        assert!(!drop.seen_by(&Looker { party: 4, ..sharer }, 1));
        assert!(!drop.seen_by(&Looker::plain(8), 1), "one of the party not sharing its loot");
        assert!(!Item { party: 0, ..drop }.seen_by(&sharer, 1), "its owner out of the world");
        assert!(Item { owner_only: true, ..drop }.seen_by(&sharer, 1), "the party's share is before the owner's alone");

        let pile = Item { owner: 7, killed_by: 7, party: 0, ..drop };
        let iron = Looker { iron_man: true, ..Looker::plain(8) };
        assert!(pile.seen_by(&iron, 1), "an iron man sees another's pile");
        assert!(!Item { owner_only: true, ..pile }.seen_by(&iron, 1), "not one its owner's alone");
        let mine = Looker { iron_man: true, ..Looker::plain(7) };
        assert!(pile.seen_by(&mine, 1));
        assert!(
            !Item { owner_only: true, killed_by: 9, ..pile }.seen_by(&mine, 1),
            "an iron man's own of no death of his"
        );

        let late = Item { id: 21, owner: 0, party: 0, public_at: 0, ..drop };
        let short = Looker { max_item: 20, ..Looker::plain(8) };
        assert!(late.seen_by(&short, 5), "no one's");
        let owned = Item { owner: 7, ..late };
        assert!(!owned.seen_by(&short, 5) && owned.seen_by(&Looker { max_item: 20, ..Looker::plain(7) }, 5));
        assert!(Item { killer: 8, ..owned }.seen_by(&short, 5), "its killer's, before the ids");
        assert!(
            !Item { killed_by: 9, ..owned }.seen_by(&Looker { iron_man: true, ..short }, 5),
            "the ids before an iron man's"
        );
    }

    /// A bot's view holds the NPCs, players and ground items of its interests alone; the lists it skips are counted.
    #[test]
    fn a_view_makes_only_the_lists_its_interests_want() {
        let place = Placement {
            rules: crate::data::Rules {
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
            gather: HashMap::new(),
        };
        let mut t = Tables::default();
        t.begin(&place, 10);
        for (index, x) in [(1u16, 120u16), (2, 121), (3, 122)] {
            t.add_player(Mob { index, id: 0, x, y: 648, fighting: false });
        }
        t.add_npc(Mob { index: 0, id: 11, x: 123, y: 648, fighting: false });
        t.add_ground(Item {
            x: 121,
            y: 649,
            id: 10,
            owner: 0,
            killer: 0,
            killed_by: 0,
            party: 0,
            owner_only: false,
            public_at: 0,
        });
        t.finish(1);
        let sight = Sight::all(1, Looker::plain(1));
        let (mut v, mut made) = (bot_view::View::default(), Sights::default());
        t.sight_mobs(120, 648, &sight, interest::ALL, &mut v, &mut made);
        assert_eq!((v.players.len(), v.npcs.len(), v.ground.len()), (2, 1, 1), "every list, its own player left out");
        t.sight_mobs(120, 648, &sight, interest::NPCS, &mut v, &mut made);
        assert_eq!((v.players.len(), v.npcs.len(), v.ground.len()), (0, 1, 0));
        assert_eq!(made, Sights { made: [2, 1, 1], skipped: [0, 1, 1] });
    }

    /// A member of a thing seen reads it by its tile or index (`scenery_seen` to `player_seen`): what a search of
    /// the view the tables make finds first, where several share a tile too (directions, overlaps, the world's things
    /// put down among the map's, the map's gone), and nothing that the view does not hold.
    #[test]
    fn a_thing_seen_is_looked_up_as_the_view_holds_it() {
        let mut k = 11u32;
        let mut next = move |n: u32| {
            k = k.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (k >> 8) % n
        };
        let mut place = Placement {
            rules: crate::data::Rules {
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
            gather: HashMap::new(),
        };
        // Crowded: 900 scenery and 900 walls over 60 by 60 tiles, several a tile.
        for _ in 0..900 {
            let (x, y) = (90 + next(60) as u16, 610 + next(60) as u16);
            let (w, h) = (1 + next(2) as u8, 1 + next(2) as u8);
            place.scenery.push(Placed { id: next(40) as u16, x, y, dir: next(8) as u8, w, h });
            place.walls.push(Placed { id: next(40) as u16, x, y: y + next(2) as u16, dir: next(4) as u8, w: 1, h: 1 });
        }
        let fixed = Fixed::new(256, 1024, &place);
        let mut t = Tables::default();
        t.begin(&place, 10);
        for i in 0..900 {
            if next(5) == 0 {
                t.scenery_gone(i);
            }
            if next(5) == 0 {
                t.wall_gone(i);
            }
        }
        for _ in 0..150 {
            let (x, y) = (90 + next(60) as u16, 610 + next(60) as u16);
            t.scenery_added(next(40) as u16, x, y, next(8) as u8, 1, 1);
            t.wall_added(next(40) as u16, x, y, next(4) as u8);
        }
        for i in 0..300u16 {
            let (x, y) = (90 + next(60) as u16, 610 + next(60) as u16);
            let m = Mob { index: i, id: next(9) as u16, x, y, fighting: next(2) == 0 };
            t.add_npc(m);
            t.add_player(m);
            let id = next(3) as u16;
            let item = Item { x, y, id, owner: 0, killer: 0, killed_by: 0, party: 0, owner_only: false, public_at: 0 };
            t.add_ground(item);
            t.add_ground(Item { owner: 7, owner_only: true, public_at: NEVER_PUBLIC, ..item });
        }
        t.finish(300);
        let mut v = bot_view::View::default();
        let mut made = Sights::default();
        let twins = |l: &[bot_view::Thing]| l.windows(2).filter(|w| (w[0].x, w[0].y) == (w[1].x, w[1].y)).count();
        let (mut views, mut shared) = (0, (0, 0));
        for (bx, by) in [(120, 640), (93, 613), (149, 669), (104, 655), (130, 616), (60, 640), (200, 700)] {
            let npcs: Vec<u16> = (0..300).filter(|i| i % 3 != 0).collect();
            let s = Sight { me: 4, looker: Looker::plain(1), npcs: Some(&npcs), players: None, skulls: &[] };
            t.sight_mobs(bx, by, &s, interest::ALL, &mut v, &mut made);
            v.boundaries.clear();
            Tables::placed(&fixed.walls, &t.walls_gone, &place.walls, &t.walls_added, bx, by, |i| {
                let w = t.wall_of(&place, i);
                v.boundaries.push(bot_view::Thing { x: w.x, y: w.y, id: w.id, dir: w.dir });
            });
            v.scenery.clear();
            Tables::placed(&fixed.scenery, &t.scenery_gone, &place.scenery, &t.scenery_added, bx, by, |i| {
                let w = t.scenery_of(&place, i);
                v.scenery.push(bot_view::Thing { x: w.x, y: w.y, id: w.id, dir: w.dir });
            });
            views += !v.scenery.is_empty() as u32;
            shared = (shared.0.max(twins(&v.scenery)), shared.1.max(twins(&v.boundaries)));
            t.check_seen(&fixed, &place, bx, by, &s, &v, true).unwrap_or_else(|e| panic!("a bot on ({bx}, {by}): {e}"));
        }
        assert!(views >= 5);
        assert!(shared.0 > 10 && shared.1 > 10, "tiles that several things share: {shared:?}");
    }
}
