//! `StaticTargetTables`: the landscape's locs of one def id as nearest-target candidates: where each stands, the
//! static tiles it is engaged from, and the 8-tile chunk it stands in. A function of the map, built once per
//! (kind, id) on first ask and kept. Only a loc that stands on its place is a candidate
//! (`StaticLocIndex::scenery_stands`). Safe for concurrent use.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use fastrsc_game_data::geometry::targetable::{Kind, Targetable};
use fastrsc_game_data::geometry::{Area, Dest, Point};
use fastrsc_game_data::world::collision_map::{CollisionMap, WIDTH};

use crate::planner_types::{Nearest, StaticTargets};
use crate::travel_time::TravelTime;

/// One id's standing locs, index-aligned: `engage[i]` as `y * WIDTH + x`, the rows in each chunk by [`chunk_key`],
/// and `reach`, how far any loc's engage tile lies from the loc, so a window widened by it holds every loc engaged
/// from inside.
pub(crate) struct Table {
    id: i32,
    x: Vec<i32>,
    y: Vec<i32>,
    dir: Vec<i32>,
    engage: Vec<Vec<i32>>,
    by_chunk: HashMap<i64, Vec<i32>>,
    reach: i32,
}

impl Table {
    fn size(&self) -> i32 {
        self.x.len() as i32
    }

    fn rows_in(&self, cx: i32, cy: i32) -> Option<&[i32]> {
        self.by_chunk.get(&chunk_key(cx, cy)).map(Vec::as_slice)
    }
}

#[derive(Debug)]
struct Loc {
    kind: Kind,
    id: i32,
    x: i32,
    z: i32,
    dir: i32,
}

impl Targetable for Loc {
    fn id(&self) -> i32 {
        self.id
    }

    fn x(&self) -> i32 {
        self.x
    }

    fn z(&self) -> i32 {
        self.z
    }

    fn kind(&self) -> Kind {
        self.kind
    }

    fn dir(&self) -> i32 {
        self.dir
    }
}

fn chunk_key(cx: i32, cy: i32) -> i64 {
    ((cx as i64) << 32) | (cy as i64 & 0xFFFF_FFFF)
}

pub(crate) struct StaticTargetTables {
    tables: Mutex<HashMap<i64, Arc<Table>>>,
}

impl StaticTargetTables {
    pub(crate) fn new() -> StaticTargetTables {
        StaticTargetTables { tables: Mutex::new(HashMap::new()) }
    }

    fn of(&self, map: &CollisionMap, kind: Kind, id: i32) -> Arc<Table> {
        let key = ((kind_ordinal(kind) as i64) << 32) | (id as i64 & 0xFFFF_FFFF);
        if let Some(t) = self.tables.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return Arc::clone(t);
        }
        let built = Arc::new(build(map, kind, id));
        Arc::clone(self.tables.lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_insert(built))
    }

    /// One query's candidates: its ids' tables, less the locs it excepts. A candidate is named by its global index,
    /// its row plus the sizes of the tables before it, ids sorted: a function of the ids alone, so labels kept under
    /// the ids and [`Targets::excluded`] name the same locs in every query.
    pub(crate) fn select(&self, map: &CollisionMap, q: &StaticTargets) -> Targets {
        let mut ids = q.ids.clone();
        ids.sort_unstable();
        ids.dedup();
        let mut ts = Vec::with_capacity(ids.len());
        let mut base = vec![0; ids.len()];
        let mut total = 0;
        for (i, &id) in ids.iter().enumerate() {
            let t = self.of(map, q.kind, id);
            base[i] = total;
            total += t.size();
            ts.push(t);
        }
        let mut excluded: Vec<i32> = Vec::new();
        let b = &q.except;
        if !b.is_empty() {
            for cy in b.origin_cy()..b.origin_cy() + b.side() {
                for cx in b.origin_cx()..b.origin_cx() + b.side() {
                    if !b.is_live_chunk(cx, cy) {
                        continue;
                    }
                    for (t, table) in ts.iter().enumerate() {
                        if let Some(rows) = table.rows_in(cx, cy) {
                            excluded.extend(rows.iter().map(|&row| base[t] + row));
                        }
                    }
                }
            }
        }
        for &key in &q.except_keys {
            let x = (key >> 32) as i32;
            // A boundary's key carries its direction in the low byte.
            let y = if q.kind == Kind::Scenery { key as i32 } else { (((key as u64) >> 8) & 0xFF_FFFF) as i32 };
            for (t, table) in ts.iter().enumerate() {
                let Some(rows) = table.rows_in(x >> 3, y >> 3) else {
                    continue;
                };
                for &row in rows {
                    let r = row as usize;
                    if table.x[r] == x && table.y[r] == y && q.excepts(x, y, table.dir[r]) {
                        excluded.push(base[t] + row);
                    }
                }
            }
        }
        excluded.sort_unstable();
        excluded.dedup();
        Targets { tables: ts, base, total, excluded }
    }
}

fn kind_ordinal(kind: Kind) -> i32 {
    match kind {
        Kind::Npc => 0,
        Kind::Player => 1,
        Kind::PlayerTrade => 2,
        Kind::PlayerUse => 3,
        Kind::Scenery => 4,
        Kind::Boundary => 5,
        Kind::Ground => 6,
        Kind::NpcSpawn => 7,
    }
}

fn build(map: &CollisionMap, kind: Kind, id: i32) -> Table {
    let index = map.static_loc_index();
    let scenery = kind == Kind::Scenery;
    let handles = if scenery { index.scenery_with_id(id) } else { index.boundaries_with_id(id) };
    let mut xs = Vec::with_capacity(handles.len());
    let mut ys = Vec::with_capacity(handles.len());
    let mut dirs = Vec::with_capacity(handles.len());
    let mut engage = Vec::with_capacity(handles.len());
    let mut by_chunk: HashMap<i64, Vec<i32>> = HashMap::new();
    let mut reach = 0;
    for &h in handles {
        if !(if scenery { index.scenery_stands(h) } else { index.boundary_stands(h) }) {
            continue;
        }
        let x = if scenery { index.scenery_x(h) } else { index.boundary_x(h) };
        let y = if scenery { index.scenery_y(h) } else { index.boundary_y(h) };
        let dir = if scenery { index.scenery_dir(h) } else { index.boundary_dir(h) };
        let tiles = map.engage_tiles(&Loc { kind, id, x, z: y, dir }, None);
        let mut packed = Vec::with_capacity(tiles.len());
        for t in &tiles {
            reach = reach.max(Point::chebyshev(t.x, t.y, x, y));
            packed.push(t.y * WIDTH + t.x);
        }
        by_chunk.entry(chunk_key(x >> 3, y >> 3)).or_default().push(xs.len() as i32);
        xs.push(x);
        ys.push(y);
        dirs.push(dir);
        engage.push(packed);
    }
    Table { id, x: xs, y: ys, dir: dirs, engage, by_chunk, reach }
}

/// Java's `Targets` also carries its kind and ids, the key `Engine.targetLabels` caches labels under; that cache
/// cannot change an answer and is left out, so they are too.
pub(crate) struct Targets {
    tables: Vec<Arc<Table>>,
    base: Vec<i32>,
    pub(crate) total: i32,
    pub(crate) excluded: Vec<i32>,
}

impl Targets {
    /// Whether every candidate is excepted.
    pub(crate) fn is_empty(&self) -> bool {
        self.total == self.excluded.len() as i32
    }

    pub(crate) fn is_excluded(&self, global: i32) -> bool {
        !self.excluded.is_empty() && self.excluded.binary_search(&global).is_ok()
    }

    fn table_of(&self, global: i32) -> usize {
        match self.base.binary_search(&global) {
            Ok(mut t) => {
                // An empty table shares its base with the next. Java's binary search may land on any of equal
                // bases; each is walked forward to the last.
                while t + 1 < self.base.len() && self.base[t + 1] == global {
                    t += 1;
                }
                t
            }
            Err(insertion) => insertion - 1,
        }
    }

    /// Every candidate of the ids, excepted or not, by global index.
    pub(crate) fn for_each_of_ids(&self, mut candidate: impl FnMut(i32)) {
        for (t, table) in self.tables.iter().enumerate() {
            for row in 0..table.size() {
                candidate(self.base[t] + row);
            }
        }
    }

    /// Every candidate not excepted that may have an engage tile within `radius` of `from`: a superset, by chunk.
    pub(crate) fn for_each_near(&self, from: Point, radius: i32, mut candidate: impl FnMut(i32)) {
        for (t, table) in self.tables.iter().enumerate() {
            let r = radius + table.reach;
            for cy in (from.y - r) >> 3..=(from.y + r) >> 3 {
                for cx in (from.x - r) >> 3..=(from.x + r) >> 3 {
                    let Some(rows) = table.rows_in(cx, cy) else {
                        continue;
                    };
                    for &row in rows {
                        let global = self.base[t] + row;
                        if !self.is_excluded(global) {
                            candidate(global);
                        }
                    }
                }
            }
        }
    }

    /// Candidate `global`'s engage tiles, as `y * WIDTH + x`.
    pub(crate) fn engage(&self, global: i32) -> &[i32] {
        let t = self.table_of(global);
        &self.tables[t].engage[(global - self.base[t]) as usize]
    }

    /// Arriving on any of `tiles`, as `y * WIDTH + x`.
    pub(crate) fn dest(tiles: &[i32]) -> Dest {
        let areas: Vec<Area> = tiles.iter().map(|&t| Area::from(Point::of(t % WIDTH, t / WIDTH))).collect();
        Dest::any_of(&areas)
    }

    pub(crate) fn nearest(&self, global: i32, time: TravelTime) -> Nearest {
        let t = self.table_of(global);
        let tb = &self.tables[t];
        let i = (global - self.base[t]) as usize;
        Nearest { live: -1, id: tb.id, x: tb.x[i], y: tb.y[i], dir: tb.dir[i], time }
    }
}
