//! The world's ground items.

use super::arena::Arena;
use super::{GroundItem, ItemId};
use fastrsc_world::map::world_area;
use std::collections::HashMap;

/// The world's ground items, per tile in placement order (Region.java:156-167), and the arena every ground item
/// lives in. The tiles are kept in the order each first got an item since it was last empty, as the Java's
/// `LinkedHashMap` keeps them.
#[derive(Default)]
pub struct GroundItems {
    arena: Arena<GroundItem>,
    /// The items placed, taken or restacked since the world feed last took them, in that order, an item once for
    /// each; none while the world has no feed. Each is held while it is listed.
    pub journal: Option<Vec<ItemId>>,
    by_tile: HashMap<i32, Tile>,
    /// The tiles holding items, by the order they entered.
    order: std::collections::BTreeMap<u64, i32>,
    next_seq: u64,
    count: i64,
}

struct Tile {
    seq: u64,
    items: Vec<ItemId>,
}

impl GroundItems {
    /// A new item, in no tile yet and held by nobody ([`super::arena`]).
    pub fn make(&mut self, item: GroundItem) -> ItemId {
        ItemId(self.arena.make(item))
    }

    pub fn get(&self, id: ItemId) -> &GroundItem {
        self.arena.get(id.0)
    }

    pub fn get_mut(&mut self, id: ItemId) -> &mut GroundItem {
        self.arena.get_mut(id.0)
    }

    /// Whether the arena still has the item.
    pub fn has(&self, id: ItemId) -> bool {
        self.arena.has(id.0)
    }

    /// [`super::arena::Arena::hold`].
    pub fn hold(&mut self, id: ItemId) {
        self.arena.hold(id.0);
    }

    /// [`super::arena::Arena::release`].
    pub fn release(&mut self, id: ItemId) {
        self.arena.release(id.0);
    }

    /// [`super::arena::Arena::sweep`].
    pub fn sweep(&mut self) {
        self.arena.sweep();
    }

    /// The items the arena has, on the ground or not.
    pub fn live(&self) -> usize {
        self.arena.live()
    }

    /// `item`'s amount changed where it lies: the world feed takes it again.
    pub fn touched(&mut self, id: ItemId) {
        if let Some(journal) = &mut self.journal {
            journal.push(id);
            self.arena.hold(id.0);
        }
    }

    pub fn add(&mut self, id: ItemId) {
        let item = self.arena.get(id.0);
        let tile = world_area::pack(item.x, item.y);
        let (order, next_seq) = (&mut self.order, &mut self.next_seq);
        self.by_tile
            .entry(tile)
            .or_insert_with(|| {
                let seq = *next_seq;
                *next_seq += 1;
                order.insert(seq, tile);
                Tile { seq, items: Vec::with_capacity(2) }
            })
            .items
            .push(id);
        self.count += 1;
        self.arena.hold(id.0);
        self.touched(id);
    }

    /// Out of its tile, the tile gone once empty.
    pub fn remove(&mut self, id: ItemId) {
        let item = self.arena.get(id.0);
        let tile = world_area::pack(item.x, item.y);
        if let Some(t) = self.by_tile.get_mut(&tile)
            && let Some(at) = t.items.iter().position(|&i| i == id)
        {
            t.items.remove(at);
            self.count -= 1;
            if t.items.is_empty() {
                let seq = t.seq;
                self.by_tile.remove(&tile);
                self.order.remove(&seq);
            }
            self.touched(id);
            self.arena.release(id.0);
        }
    }

    /// The tile's items in placement order, which is their order in the tile's region too; empty for none.
    pub fn at(&self, x: i32, y: i32) -> &[ItemId] {
        self.by_tile.get(&world_area::pack(x, y)).map_or(&[], |t| &t.items)
    }

    pub fn count(&self) -> i64 {
        self.count
    }

    /// Visits every tile holding items, with its items in placement order.
    pub fn for_each_tile(&self, mut visitor: impl FnMut(i32, &[ItemId])) {
        for tile in self.order.values() {
            visitor(*tile, &self.by_tile[tile].items);
        }
    }
}
