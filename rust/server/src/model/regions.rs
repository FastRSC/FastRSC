//! Each region's entities in upstream's order.

use super::arena::Arena;
use super::{GroundItems, ItemId, Npc, NpcId, ObjectId, Player, PlayerId, WorldObject};
use crate::fault::Fault;
use fastrsc_world::map::world_area;

const REGIONS: usize = world_area::REGIONS as usize;

/// A counted tile's key in [`Regions::npc_tiles`]: its region's tiles, then its own among them.
fn tile_key(region: usize, tile: i32) -> u32 {
    (region * world_area::TILES_PER_REGION as usize + tile as usize) as u32
}

/// A tile key's hash: the key times the golden ratio's 64-bit fraction, its high bits turned down.
#[derive(Default)]
pub struct TileHasher(u64);

impl std::hash::Hasher for TileHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }

    fn write_u32(&mut self, k: u32) {
        self.write_u64(u64::from(k));
    }

    fn write_u64(&mut self, k: u64) {
        self.0 = (self.0 ^ k).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(26);
    }
}

type TileMap = std::collections::HashMap<u32, (NpcId, NpcId), std::hash::BuildHasherDefault<TileHasher>>;

/// Each region's entities in upstream's order. Upstream keeps a region's entities in a `LinkedHashMultimap` keyed by
/// tile, which iterates in the order entries were added; every move takes the entry out and puts it back at the end
/// (Entity.java:42-52, Region.java:173-196), so a move within a region reorders it too. NPCs and players are
/// intrusive doubly linked lists in that last-move order; scenery and ground items, which never move, are lists in registration
/// order. The first NPC a tile lookup finds is the first in this order standing on it (Region.java:261-266).
pub struct Regions {
    npc_head: Vec<Option<NpcId>>,
    npc_tail: Vec<Option<NpcId>>,
    /// Per region, how many of its NPCs stand on each tile (`world_area::local`), made with the region's first NPC:
    /// a tile with none needs no walk of the region's NPCs to find none there. Every write of an NPC's tile is
    /// followed by [`Regions::moved`], so the counts are the list's.
    npcs_on_tile: Vec<Option<Vec<i16>>>,
    /// Per tile an NPC is counted on, the first and the last NPC standing there in last-move order, linked by
    /// [`Npc::tile_next`]: a tile's list is its region's order restricted to the tile, as each move appends an NPC to
    /// both, so the first NPC a tile lookup finds is read without walking the region.
    npc_tiles: TileMap,
    /// Per region and tile (`world_area::local`), the players standing there, linked in the order of their last
    /// move: each move appends a player to its tile's list as it does to its region's, so a tile's list is its
    /// region's last-move order restricted to the tile, as upstream's multimap is read by tile (Region.java:269-276).
    tile_head: Vec<Option<Vec<Option<PlayerId>>>>,
    tile_tail: Vec<Option<Vec<Option<PlayerId>>>>,
    player_head: Vec<Option<PlayerId>>,
    player_tail: Vec<Option<PlayerId>>,
    /// Each region's scenery and boundaries, in registration order; changed only in [`Regions::add_object`] and
    /// [`Regions::remove_object`].
    objects: Vec<Vec<ObjectId>>,
    items: Vec<Vec<ItemId>>,
    /// Per region, how many scenery and boundary objects were ever added to it, each at the end of its list, and
    /// removed.
    objects_added: Vec<i64>,
    objects_removed: Vec<i64>,
    /// Per region, how many ground items were ever placed in it: each goes at the end of its list.
    items_placed: Vec<i64>,
    /// Per region, its ground items' [`item_cell`]s, in its list's order.
    item_cells: Vec<Vec<i64>>,
    /// Per region, its ground items' spawn times, in its list's order.
    item_times: Vec<Vec<i64>>,
    /// The last [`REMOVALS_KEPT`] objects removed, removal n at n modulo it.
    removed_objects: Vec<Option<ObjectId>>,
    object_removals: i64,
    /// The last [`REMOVALS_KEPT`] ground items removed, removal n at n modulo it, each held while it is kept.
    removed_items: Vec<Option<ItemId>>,
    /// Beside each logged removal, its item's [`item_cell`] and identity, read without reading the item.
    removed_item_cells: Vec<i64>,
    removed_item_ids: Vec<u64>,
    item_removals: i64,
    /// Moves into a region list so far, NPCs' and players' together: each mob's [`super::Mob::last_move`].
    moves: i64,
    /// How many players a tile lookup has read: the ones on its tile, or its region's off the map's corner.
    pub players_read: std::cell::Cell<i64>,
}

/// How many of the last removals [`Regions::removed_object`] and [`Regions::removed_item`] still hold.
pub const REMOVALS_KEPT: usize = 4096;

/// A tile's 8 by 8 cell, x's in the high half and y's in the low, as the view's grid ranges compare them.
pub fn item_cell(x: i32, y: i32) -> i64 {
    (i64::from(x >> 3) << 32) | (i64::from(y >> 3) & 0xFFFF_FFFF)
}

fn not_kept(n: i64, of: i64) -> Fault {
    Fault::illegal_argument(format!("removal {n} of {of} is not kept"))
}

impl Default for Regions {
    fn default() -> Regions {
        Regions {
            npc_head: vec![None; REGIONS],
            npc_tail: vec![None; REGIONS],
            npcs_on_tile: (0..REGIONS).map(|_| None).collect(),
            npc_tiles: TileMap::default(),
            objects: vec![Vec::new(); REGIONS],
            items: vec![Vec::new(); REGIONS],
            objects_added: vec![0; REGIONS],
            objects_removed: vec![0; REGIONS],
            items_placed: vec![0; REGIONS],
            tile_head: (0..REGIONS).map(|_| None).collect(),
            tile_tail: (0..REGIONS).map(|_| None).collect(),
            player_head: vec![None; REGIONS],
            player_tail: vec![None; REGIONS],
            item_cells: vec![Vec::new(); REGIONS],
            item_times: vec![Vec::new(); REGIONS],
            removed_objects: vec![None; REMOVALS_KEPT],
            object_removals: 0,
            removed_items: vec![None; REMOVALS_KEPT],
            removed_item_cells: vec![0; REMOVALS_KEPT],
            removed_item_ids: vec![0; REMOVALS_KEPT],
            item_removals: 0,
            moves: 0,
            players_read: std::cell::Cell::new(0),
        }
    }
}

/// The region of a tile, as upstream's `RegionManager.getRegion` divides (truncating).
pub fn region_of(x: i32, y: i32) -> i32 {
    world_area::region(x, y)
}

fn wrapped_region(x: i32, y: i32) -> i32 {
    (x / world_area::REGION_SIZE).wrapping_mul(world_area::REGIONS_Y).wrapping_add(y / world_area::REGION_SIZE)
}

fn off_map(region: i32) -> Fault {
    Fault::index_out_of_bounds(format!("Index {region} out of bounds for length {}", world_area::REGIONS))
}

/// [`region_of`] a tile a command names, which may be off the map: the index upstream's region arrays throw on.
pub fn checked_region_of(x: i32, y: i32) -> Result<i32, Fault> {
    let r = wrapped_region(x, y);
    if (0..world_area::REGIONS).contains(&r) { Ok(r) } else { Err(off_map(r)) }
}

/// The region at region coordinates, or -1 where the world has none. Upstream makes an empty region for any
/// coordinates it is asked for (RegionManager.java:185-196), which holds nothing.
pub fn region_at(rx: i32, ry: i32) -> i32 {
    if rx < 0 || ry < 0 || rx >= world_area::REGIONS_X || ry >= world_area::REGIONS_Y {
        return -1;
    }
    rx * world_area::REGIONS_Y + ry
}

impl Regions {
    /// Puts `n` at the end of its tile's region, taking it out of where it was first. An NPC is in its region from
    /// its construction (Entity.java:127-130, Npc.java:129), so one made and never registered stands there too.
    pub fn moved(&mut self, npcs: &mut [Npc], id: NpcId) {
        self.remove(npcs, id);
        let n = &mut npcs[id.0 as usize];
        if n.mob.removed {
            return;
        }
        self.moves += 1;
        n.mob.last_move = self.moves;
        let r = region_of(n.mob.x, n.mob.y);
        n.region = r;
        let r = r as usize;
        // A tile off the map's corner (a negative coordinate) is not counted: a lookup there walks the region.
        let tile = if n.mob.x >= 0 && n.mob.y >= 0 { world_area::local(n.mob.x, n.mob.y) } else { -1 };
        if tile >= 0 {
            let counts = self.npcs_on_tile[r].get_or_insert_with(|| vec![0; world_area::TILES_PER_REGION as usize]);
            counts[tile as usize] += 1;
        }
        n.counted_tile = tile;
        n.tile_next = None;
        n.tile_prev = None;
        if tile >= 0 {
            match self.npc_tiles.entry(tile_key(r, tile)) {
                std::collections::hash_map::Entry::Occupied(mut e) => {
                    let last = e.get().1;
                    e.get_mut().1 = id;
                    npcs[id.0 as usize].tile_prev = Some(last);
                    npcs[last.0 as usize].tile_next = Some(id);
                }
                std::collections::hash_map::Entry::Vacant(e) => {
                    e.insert((id, id));
                }
            }
        }
        let n = &mut npcs[id.0 as usize];
        n.region_prev = self.npc_tail[r];
        n.region_next = None;
        match self.npc_tail[r] {
            Some(tail) => npcs[tail.0 as usize].region_next = Some(id),
            None => self.npc_head[r] = Some(id),
        }
        self.npc_tail[r] = Some(id);
    }

    pub fn remove(&mut self, npcs: &mut [Npc], id: NpcId) {
        let n = &mut npcs[id.0 as usize];
        if n.region < 0 {
            return;
        }
        let r = n.region as usize;
        let tile = n.counted_tile;
        if tile >= 0 {
            self.npcs_on_tile[r].as_mut().expect("counted in a region with counts")[tile as usize] -= 1;
            let (prev, next) = (n.tile_prev.take(), n.tile_next.take());
            let key = tile_key(r, tile);
            match prev {
                Some(p) => npcs[p.0 as usize].tile_next = next,
                None => match next {
                    Some(x) => self.npc_tiles.get_mut(&key).expect("a counted tile's list").0 = x,
                    None => {
                        self.npc_tiles.remove(&key);
                    }
                },
            }
            match next {
                Some(x) => npcs[x.0 as usize].tile_prev = prev,
                None => {
                    if let Some(p) = prev {
                        self.npc_tiles.get_mut(&key).expect("a counted tile's list").1 = p;
                    }
                }
            }
        }
        let n = &mut npcs[id.0 as usize];
        n.counted_tile = -1;
        let (prev, next) = (n.region_prev, n.region_next);
        n.region = -1;
        n.region_prev = None;
        n.region_next = None;
        match prev {
            Some(p) => npcs[p.0 as usize].region_next = next,
            None => self.npc_head[r] = next,
        }
        match next {
            Some(x) => npcs[x.0 as usize].region_prev = prev,
            None => self.npc_tail[r] = prev,
        }
    }

    /// Whether an NPC may stand on the tile: false only when none does.
    pub fn npc_may_stand(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 {
            return true;
        }
        match &self.npcs_on_tile[region_of(x, y) as usize] {
            Some(counts) => counts[world_area::local(x, y) as usize] > 0,
            None => false,
        }
    }

    /// The first NPC in last-move order standing on the tile, or none.
    pub fn npc_at(&self, npcs: &[Npc], x: i32, y: i32) -> Option<NpcId> {
        self.npc_at_seen(npcs, x, y, |_| true)
    }

    /// The first NPC in last-move order standing on the tile that `seen` accepts, or none.
    pub fn npc_at_seen(&self, npcs: &[Npc], x: i32, y: i32, mut seen: impl FnMut(NpcId) -> bool) -> Option<NpcId> {
        if !self.npc_may_stand(x, y) {
            return None;
        }
        let r = region_of(x, y) as usize;
        // A tile off the map's corner is not counted: its NPCs are found by a walk of the region.
        let (mut at, on_tile) = if x >= 0 && y >= 0 {
            (self.npc_tiles.get(&tile_key(r, world_area::local(x, y))).map(|e| e.0), true)
        } else {
            (self.npc_head[r], false)
        };
        while let Some(id) = at {
            let n = &npcs[id.0 as usize];
            if n.mob.x == x && n.mob.y == y && seen(id) {
                return Some(id);
            }
            at = if on_tile { n.tile_next } else { n.region_next };
        }
        None
    }

    /// The region's first NPC in last-move order, none for none; [`Npc::region_next`] walks on.
    pub fn first_npc(&self, region: i32) -> Option<NpcId> {
        self.npc_head[region as usize]
    }

    /// Puts `p` at the end of its tile's region, taking it out of where it was first.
    pub fn moved_player(&mut self, players: &mut Arena<Player>, id: PlayerId) {
        self.remove_player(players, id);
        let p = players.get_mut(id.0);
        self.moves += 1;
        p.mob.last_move = self.moves;
        let r = region_of(p.mob.x, p.mob.y);
        p.region = r;
        let r = r as usize;
        // A tile off the map's corner (a negative coordinate) is not listed: a lookup there walks the region.
        let tile = if p.mob.x >= 0 && p.mob.y >= 0 { world_area::local(p.mob.x, p.mob.y) } else { -1 };
        let mut last = None;
        if tile >= 0 {
            let tiles = world_area::TILES_PER_REGION as usize;
            let tails = self.tile_tail[r].get_or_insert_with(|| vec![None; tiles]);
            last = tails[tile as usize];
            tails[tile as usize] = Some(id);
            if last.is_none() {
                self.tile_head[r].get_or_insert_with(|| vec![None; tiles])[tile as usize] = Some(id);
            }
            p.tile_prev = last;
            p.tile_next = None;
        }
        p.counted_tile = tile;
        let tail = self.player_tail[r];
        p.region_prev = tail;
        p.region_next = None;
        if let Some(last) = last {
            players.get_mut(last.0).tile_next = Some(id);
        }
        match tail {
            Some(tail) => players.get_mut(tail.0).region_next = Some(id),
            None => self.player_head[r] = Some(id),
        }
        self.player_tail[r] = Some(id);
    }

    /// [`Regions::moved_player`] to a tile a command names, which may be off the map: upstream's region arrays then
    /// throw, on the region the player is left holding, and again at each later move out of it.
    pub fn moved_player_checked(&mut self, players: &mut Arena<Player>, id: PlayerId) -> Result<(), Fault> {
        let held = players.get(id.0).region;
        if held >= world_area::REGIONS {
            return Err(off_map(held));
        }
        self.remove_player(players, id);
        let p = players.get_mut(id.0);
        if let Err(e) = checked_region_of(p.mob.x, p.mob.y) {
            self.moves += 1;
            p.mob.last_move = self.moves;
            p.region = wrapped_region(p.mob.x, p.mob.y);
            return Err(e);
        }
        self.moved_player(players, id);
        Ok(())
    }

    pub fn remove_player(&mut self, players: &mut Arena<Player>, id: PlayerId) {
        let p = players.get_mut(id.0);
        if p.region < 0 {
            return;
        }
        let r = p.region as usize;
        let tile = p.counted_tile;
        let (tile_prev, tile_next) = (p.tile_prev.take(), p.tile_next.take());
        p.counted_tile = -1;
        let (prev, next) = (p.region_prev.take(), p.region_next.take());
        p.region = -1;
        p.region_removals += 1;
        if tile >= 0 {
            match tile_prev {
                Some(x) => players.get_mut(x.0).tile_next = tile_next,
                None => self.tile_head[r].as_mut().expect("listed on a tile")[tile as usize] = tile_next,
            }
            match tile_next {
                Some(x) => players.get_mut(x.0).tile_prev = tile_prev,
                None => self.tile_tail[r].as_mut().expect("listed on a tile")[tile as usize] = tile_prev,
            }
        }
        match prev {
            Some(x) => players.get_mut(x.0).region_next = next,
            None => self.player_head[r] = next,
        }
        match next {
            Some(x) => players.get_mut(x.0).region_prev = prev,
            None => self.player_tail[r] = prev,
        }
    }

    pub fn first_player(&self, region: i32) -> Option<PlayerId> {
        self.player_head[region as usize]
    }

    /// `Region.getPlayers` (Region.java:102-104): the `LinkedHashMultimap`'s values, every player in the region in
    /// last-move order.
    pub fn players(&self, players: &Arena<Player>, region: i32) -> Vec<PlayerId> {
        let mut out = Vec::new();
        let mut at = self.player_head[region as usize];
        while let Some(id) = at {
            out.push(id);
            at = players.get(id.0).region_next;
        }
        out
    }

    /// The first player in last-move order on the tile, none for none; [`Player::tile_next`] walks the tile on.
    fn first_on_tile(&self, x: i32, y: i32) -> Option<PlayerId> {
        let r = region_of(x, y) as usize;
        if x < 0 || y < 0 {
            return self.player_head[r];
        }
        self.tile_head[r].as_ref().and_then(|heads| heads[world_area::local(x, y) as usize])
    }

    /// Whether a player may stand on the tile: false only when none does.
    pub fn player_may_stand(&self, x: i32, y: i32) -> bool {
        self.first_on_tile(x, y).is_some()
    }

    /// `Region.getPlayer(x, y, observer, false)` (Region.java:228-235): the first player on the tile that the
    /// observer can see.
    pub fn player_at_seen(
        &self,
        players: &Arena<Player>,
        x: i32,
        y: i32,
        mut visible: impl FnMut(PlayerId) -> bool,
    ) -> Option<PlayerId> {
        let by_tile = x >= 0 && y >= 0;
        let mut at = self.first_on_tile(x, y);
        while let Some(id) = at {
            self.players_read.set(self.players_read.get() + 1);
            let p = players.get(id.0);
            if p.mob.x == x && p.mob.y == y && visible(id) {
                return Some(id);
            }
            at = if by_tile { p.tile_next } else { p.region_next };
        }
        None
    }

    /// The first player in last-move order standing on the tile, or none.
    pub fn player_at(&self, players: &Arena<Player>, x: i32, y: i32) -> Option<PlayerId> {
        self.player_at_seen(players, x, y, |_| true)
    }

    /// `o` into its region's list: only [`super::SceneryChanges`] registers an object, so every scenery and
    /// boundary the world adds, removes or replaces passes its journal (the world feed's).
    pub(super) fn add_object(&mut self, id: ObjectId, o: &WorldObject) {
        let r = region_of(o.x(), o.y()) as usize;
        self.objects[r].push(id);
        self.objects_added[r] += 1;
    }

    /// `o` out of its region's list: only [`super::SceneryChanges`], as [`Regions::add_object`].
    pub(super) fn remove_object(&mut self, id: ObjectId, o: &WorldObject) {
        let r = region_of(o.x(), o.y()) as usize;
        if let Some(at) = self.objects[r].iter().position(|&x| x == id) {
            self.objects[r].remove(at);
        }
        self.objects_removed[r] += 1;
        self.removed_objects[(self.object_removals as usize) & (REMOVALS_KEPT - 1)] = Some(id);
        self.object_removals += 1;
    }

    /// The object of removal `n`, counted from 0, one of the last [`REMOVALS_KEPT`].
    pub fn removed_object(&self, n: i64) -> Result<ObjectId, Fault> {
        if n < self.object_removals - REMOVALS_KEPT as i64 || n >= self.object_removals {
            return Err(not_kept(n, self.object_removals));
        }
        Ok(self.removed_objects[(n as usize) & (REMOVALS_KEPT - 1)].expect("a kept removal"))
    }

    /// How many times a scenery or a boundary was removed from any region, which only grows.
    pub fn object_removals(&self) -> i64 {
        self.object_removals
    }

    /// How many objects were ever added to the region, which only grows: the last ones added end its list.
    pub fn objects_added(&self, region: i32) -> i64 {
        self.objects_added[region as usize]
    }

    /// How many times an object was removed from the region, which only grows.
    pub fn objects_removed(&self, region: i32) -> i64 {
        self.objects_removed[region as usize]
    }

    /// The region's scenery and boundaries in registration order, read only; empty for none.
    pub fn objects(&self, region: i32) -> &[ObjectId] {
        &self.objects[region as usize]
    }

    pub fn add_item(&mut self, ground: &mut GroundItems, id: ItemId) {
        let item = ground.get_mut(id);
        let r = region_of(item.x, item.y) as usize;
        self.item_cells[r].push(item_cell(item.x, item.y));
        self.item_times[r].push(item.spawned_time);
        self.items[r].push(id);
        item.placed = self.items_placed[r];
        self.items_placed[r] += 1;
    }

    /// The region's ground items' cells, the i-th that of [`Regions::items`]' i-th. A pass that tests the cell first
    /// leaves the items out of its range untouched.
    pub fn item_cells(&self, region: i32) -> &[i64] {
        &self.item_cells[region as usize]
    }

    /// The region's ground items' spawn times, the i-th that of [`Regions::items`]' i-th.
    pub fn item_times(&self, region: i32) -> &[i64] {
        &self.item_times[region as usize]
    }

    /// How many ground items were ever placed in the region, which only grows: the last ones placed end its list.
    pub fn items_placed(&self, region: i32) -> i64 {
        self.items_placed[region as usize]
    }

    pub fn remove_item(&mut self, ground: &mut GroundItems, id: ItemId) {
        let item = ground.get(id);
        let (x, y) = (item.x, item.y);
        let r = region_of(x, y) as usize;
        if let Some(at) = self.items[r].iter().position(|&i| i == id) {
            self.items[r].remove(at);
            self.item_cells[r].remove(at);
            self.item_times[r].remove(at);
        }
        let at = (self.item_removals as usize) & (REMOVALS_KEPT - 1);
        ground.hold(id);
        if let Some(old) = self.removed_items[at].replace(id) {
            ground.release(old);
        }
        self.removed_item_cells[at] = item_cell(x, y);
        self.removed_item_ids[at] = id.bits();
        self.item_removals += 1;
    }

    /// The item of removal `n`, counted from 0, one of the last [`REMOVALS_KEPT`].
    pub fn removed_item(&self, n: i64) -> Result<ItemId, Fault> {
        if n < self.item_removals - REMOVALS_KEPT as i64 || n >= self.item_removals {
            return Err(not_kept(n, self.item_removals));
        }
        Ok(self.removed_items[(n as usize) & (REMOVALS_KEPT - 1)].expect("a kept removal"))
    }

    /// The cell of removal `n`'s item, as [`Regions::removed_item`] keeps it.
    pub fn removed_item_cell(&self, n: i64) -> Result<i64, Fault> {
        self.removed_item(n)?;
        Ok(self.removed_item_cells[(n as usize) & (REMOVALS_KEPT - 1)])
    }

    /// The identity of removal `n`'s item, as [`Regions::removed_item`] keeps it: upstream's
    /// `System.identityHashCode`, here the item's handle, which no two items alive share.
    pub fn removed_item_id(&self, n: i64) -> Result<u64, Fault> {
        self.removed_item(n)?;
        Ok(self.removed_item_ids[(n as usize) & (REMOVALS_KEPT - 1)])
    }

    /// How many times a ground item was removed from its region, which only grows; an item is removed once.
    pub fn item_removals(&self) -> i64 {
        self.item_removals
    }

    /// The region's ground items in placement order; empty for none.
    pub fn items(&self, region: i32) -> &[ItemId] {
        &self.items[region as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastrsc_java::SplittableRandom;
    use fastrsc_world::defs::NpcDef;
    use fastrsc_world::spawn::NpcLoc;

    /// The first NPC in its region's last-move order standing on the tile that `seen` accepts, by a walk of the
    /// region.
    fn by_region(r: &Regions, npcs: &[Npc], x: i32, y: i32, seen: impl Fn(NpcId) -> bool) -> Option<NpcId> {
        let mut at = r.first_npc(region_of(x, y));
        while let Some(id) = at {
            let n = &npcs[id.0 as usize];
            if n.mob.x == x && n.mob.y == y && seen(id) {
                return Some(id);
            }
            at = n.region_next;
        }
        None
    }

    #[test]
    fn a_tile_lookup_finds_the_npc_a_walk_of_its_region_finds() {
        let mut rng = SplittableRandom::new(7);
        let def = NpcDef::default();
        // NPCs crowded on a few tiles of two regions side by side, so most tiles hold several in turn.
        let (x0, y0) = (world_area::REGION_SIZE - 3, 2 * world_area::REGION_SIZE);
        let mut npcs: Vec<Npc> = (0..40)
            .map(|i| Npc::new(i, NpcLoc { start_x: x0, start_y: y0, ..NpcLoc::default() }, &def, &[1; 18]))
            .collect();
        let mut r = Regions::default();
        for i in 0..npcs.len() {
            r.moved(&mut npcs, NpcId(i as u32));
        }
        for step in 0..20_000 {
            let id = NpcId(rng.next_int_bound(npcs.len() as i32) as u32);
            match rng.next_int_bound(10) {
                0 => r.remove(&mut npcs, id),
                1 => {
                    npcs[id.0 as usize].mob.removed = !npcs[id.0 as usize].mob.removed;
                    r.moved(&mut npcs, id);
                }
                _ => {
                    let n = &mut npcs[id.0 as usize];
                    n.mob.x = x0 + rng.next_int_bound(6);
                    n.mob.y = y0 + rng.next_int_bound(3);
                    r.moved(&mut npcs, id);
                }
            }
            for x in x0 - 1..x0 + 7 {
                for y in y0 - 1..y0 + 4 {
                    assert_eq!(
                        r.npc_at(&npcs, x, y),
                        by_region(&r, &npcs, x, y, |_| true),
                        "step {step} at ({x}, {y})"
                    );
                    let odd = |n: NpcId| n.0 % 2 == 1;
                    assert_eq!(r.npc_at_seen(&npcs, x, y, odd), by_region(&r, &npcs, x, y, odd), "step {step}");
                }
            }
        }
    }
}
