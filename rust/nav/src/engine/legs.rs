//! `Legs`: the tile-level ends of every route through the hierarchy: per cluster, the walk from any of its tiles to
//! each of its nodes (`to_nodes`) and from each node to any tile (`from_nodes`).
//!
//! Costs are weights in deci-ticks: [`STEP_COST`] a step, and under a danger field the field's charge as well, on the
//! tile each step enters for `to_nodes` and on the tile it leaves for `from_nodes`. A node costs the least over the
//! tiles of its span (`ClusterGraph::node_span_lo`). `i32::MAX` means no walk inside the cluster. Static map only, so
//! an answer is a function of (cluster, direction, danger view) and is kept under exactly that. Safe for concurrent
//! use. Java's pools of scratch arrays are left out: every array is filled before it is read.

use std::collections::HashSet;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use fastrsc_game_data::world::collision_map::{CollisionMap, WIDTH};
use fastrsc_java::format::{Arg, format};

use super::cluster_edges::{self, ClusterEdges, FEASIBLE_MASK};
use super::cluster_geometry::{self, CLUSTER_SIZE};
use super::cluster_graph::ClusterGraph;
use super::danger_field::DangerField;
use crate::cache::{NavCache, NavCaches, NavStore};

/// One step's weight and time in deci-ticks, diagonal or straight: the server moves a walking player one tile a tick
/// (WalkingQueue.java:79 at df86308af).
pub const STEP_COST: i32 = 10;

/// `LegCells`: a plane's cells.
pub trait LegCells: Send + Sync {
    fn get(&self, index: i32) -> i32;

    fn byte_size(&self) -> i64;
}

/// `LegCells.OnHeap`.
pub struct OnHeap {
    pub values: Vec<i32>,
}

impl LegCells for OnHeap {
    fn get(&self, index: i32) -> i32 {
        self.values[index as usize]
    }

    fn byte_size(&self) -> i64 {
        self.values.len() as i64 * 4
    }
}

/// One cluster's walks in one direction under one danger view, for every tile and every node.
pub struct ClusterLegs {
    pub x_min: i32,
    pub y_min: i32,
    pub node_count: i32,
    /// Cell-major: for each tile of the cluster's grid in row order, every node's entry in turn, `stride` ints each,
    /// the weight and then, on a plane that keeps one, the time.
    pub cells: Box<dyn LegCells>,
    /// 2 when an entry keeps a time beside its weight, 1 when the weight is the time.
    pub stride: i32,
}

impl ClusterLegs {
    /// A plane from the builders' node-major layout (`grids[node * 4096 + tile]`, `times` alike, or none where weight
    /// is time), transposed to `cells`' layout.
    pub fn from_node_major(
        x_min: i32,
        y_min: i32,
        node_count: i32,
        grids: &[i32],
        times: Option<&[i32]>,
    ) -> ClusterLegs {
        let cell_count = (CLUSTER_SIZE * CLUSTER_SIZE) as usize;
        let nc = node_count as usize;
        let stride = if times.is_none() { 1 } else { 2 };
        let mut cells = Vec::with_capacity(nc * cell_count * stride);
        for l in 0..cell_count {
            let mut src = l;
            while src < l + nc * cell_count {
                cells.push(grids[src]);
                if let Some(t) = times {
                    cells.push(t[src]);
                }
                src += cell_count;
            }
        }
        ClusterLegs { x_min, y_min, node_count, cells: Box::new(OnHeap { values: cells }), stride: stride as i32 }
    }

    /// What the plane store weighs this plane at.
    pub fn bytes(&self) -> i64 {
        16 + self.cells.byte_size()
    }

    /// Where tile `(x, y)`'s entries start in `cells`, or -1 off the cluster.
    pub fn cell_at(&self, x: i32, y: i32) -> i32 {
        let cs = CLUSTER_SIZE;
        let lx = x - self.x_min;
        let ly = y - self.y_min;
        if lx < 0 || ly < 0 || lx >= cs || ly >= cs {
            return -1;
        }
        (ly * cs + lx) * self.node_count * self.stride
    }

    pub fn costs_at(&self, x: i32, y: i32) -> Vec<i32> {
        let at = self.cell_at(x, y);
        if at < 0 {
            return vec![i32::MAX; self.node_count as usize];
        }
        (0..self.node_count).map(|i| self.cells.get(at + i * self.stride)).collect()
    }
}

/// `ClusterKey`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClusterKey {
    pub cluster: i32,
    pub to_nodes: bool,
    pub danger_sig: i32,
}

/// Java's `-Dnav.legs.verify=true`, a JVM property with no counterpart here: off.
const VERIFY_SWEEP: bool = false;

pub struct Legs<'a> {
    map: &'a CollisionMap,
    graph: Arc<ClusterGraph>,
    w: i32,
    cluster_cache: Box<dyn NavCache<ClusterKey, Arc<ClusterLegs>>>,
    missed_once: Mutex<HashSet<ClusterKey>>,
    retains: bool,
    plane_builds: AtomicI64,
    sweeps: AtomicI64,
}

impl<'a> Legs<'a> {
    pub fn new(map: &'a CollisionMap, graph: Arc<ClusterGraph>, caches: &NavCaches) -> Legs<'a> {
        Legs {
            map,
            graph,
            w: WIDTH,
            cluster_cache: caches.weighed(NavStore::CLUSTER_LEGS),
            missed_once: Mutex::new(HashSet::new()),
            retains: caches.retains(),
            plane_builds: AtomicI64::new(0),
            sweeps: AtomicI64::new(0),
        }
    }

    pub fn to_nodes(&self, cluster: i32, danger: Option<&DangerField>) -> Arc<ClusterLegs> {
        self.cluster_legs(cluster, true, danger)
    }

    pub fn costs_at(
        &self,
        cluster: i32,
        x: i32,
        y: i32,
        to_nodes: bool,
        danger: Option<&DangerField>,
        out_times: Option<&mut [i32]>,
    ) -> Vec<i32> {
        self.costs_at_any(cluster, &[x], &[y], 1, to_nodes, danger, out_times)
    }

    /// The least cost over the `count` tiles `(xs[i], ys[i])` to (or from) each of the cluster's nodes, filling
    /// `out_times`, when given, with each node's time along the walk its weight chose, index-aligned with the result.
    #[allow(clippy::too_many_arguments)]
    pub fn costs_at_any(
        &self,
        cluster: i32,
        xs: &[i32],
        ys: &[i32],
        count: i32,
        to_nodes: bool,
        danger: Option<&DangerField>,
        out_times: Option<&mut [i32]>,
    ) -> Vec<i32> {
        let danger_here = danger.is_some_and(|d| d.any_danger() && d.cluster_penalty(cluster) != 0);
        let effective = if danger_here { danger } else { None };
        let k = ClusterKey {
            cluster,
            to_nodes,
            danger_sig: if danger_here { danger.map_or(0, |d| d.view_signature(cluster)) } else { 0 },
        };
        if let Some(done) = self.cluster_cache.get_if_present(&k)
            && !VERIFY_SWEEP
        {
            return min_over(&done, xs, ys, count, out_times);
        }
        if !VERIFY_SWEEP && self.retains && !self.missed_once.lock().unwrap_or_else(|e| e.into_inner()).insert(k) {
            return min_over(&self.cluster_legs(cluster, to_nodes, danger), xs, ys, count, out_times);
        }
        self.sweeps.fetch_add(1, Ordering::Relaxed);
        self.sweep_from_tiles(cluster, xs, ys, count, to_nodes, effective, out_times)
    }

    pub fn plane_builds(&self) -> i64 {
        self.plane_builds.load(Ordering::Relaxed)
    }

    pub fn sweeps(&self) -> i64 {
        self.sweeps.load(Ordering::Relaxed)
    }

    pub fn stats(&self) -> String {
        let cs = self.cluster_cache.stats();
        format(
            "legs: %d entries, %dMB held, hitRate=%.3f, loads=%d, missCost=%.2fms, evictionWeight=%dMB",
            &[
                Arg::Long(cs.entries),
                Arg::Long(cs.held_bytes >> 20),
                Arg::Double(cs.hit_rate()),
                Arg::Long(cs.loads),
                Arg::Double(cs.miss_cost_ms()),
                Arg::Long(cs.evicted_bytes >> 20),
            ],
        )
        .expect("a fixed format")
    }

    fn edges(&self, cluster: i32) -> &ClusterEdges {
        self.graph.edges(self.map, cluster)
    }

    fn cluster_legs(&self, cluster: i32, to_nodes: bool, danger: Option<&DangerField>) -> Arc<ClusterLegs> {
        let danger_here = danger.is_some_and(|d| d.any_danger() && d.cluster_penalty(cluster) != 0);
        let k = ClusterKey {
            cluster,
            to_nodes,
            danger_sig: if danger_here { danger.map_or(0, |d| d.view_signature(cluster)) } else { 0 },
        };
        self.cluster_cache.get(k, &mut |_| {
            self.plane_builds.fetch_add(1, Ordering::Relaxed);
            Arc::new(self.build_cluster_legs(cluster, to_nodes, if danger_here { danger } else { None }))
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn sweep_from_tiles(
        &self,
        cluster: i32,
        xs: &[i32],
        ys: &[i32],
        count: i32,
        to_nodes: bool,
        danger: Option<&DangerField>,
        out_times: Option<&mut [i32]>,
    ) -> Vec<i32> {
        let x_min = cluster_geometry::min_x(cluster);
        let x_max = cluster_geometry::max_x(cluster);
        let y_min = cluster_geometry::min_y(cluster);
        let y_max = cluster_geometry::max_y(cluster);
        let danger = danger.filter(|d| d.intersects(x_min, y_min, x_max - 1, y_max - 1));
        let d_base = danger.and_then(|d| d.base_cells(cluster));
        let d_ceil = danger.and_then(|d| d.ceil_cells(cluster));
        let d_gate = danger.map_or(0, |d| d.gate());
        let d_scale = danger.map_or(0, |d| d.scale());
        let cs = CLUSTER_SIZE;
        let cell_count = (cs * cs) as usize;
        let node_count = self.graph.cluster_node_count(cluster);
        let first_node = self.graph.cluster_first_node(cluster);
        let mut out = vec![i32::MAX; node_count as usize];
        if node_count == 0 {
            return out;
        }
        let mut dist = vec![i32::MAX; cell_count];
        let mut time: Option<Vec<i32>> = danger.map(|_| vec![0; cell_count]);
        // Seeded at the tile, not the node, so the masks are fill_node's swapped, and in both directions the danger
        // charge falls on the cell the sweep newly reaches.
        let adj = if to_nodes { &self.edges(cluster).out } else { &self.edges(cluster).in_ };
        if danger.is_none() {
            // Every step costs the same, so first reach is shortest: a FIFO queue, each cell enqueued once.
            let mut queue = vec![0i32; cell_count];
            let mut head = 0;
            let mut tail = 0;
            for t in 0..count as usize {
                let x = xs[t];
                let y = ys[t];
                if x < x_min || x >= x_max || y < y_min || y >= y_max {
                    continue;
                }
                let start = ((y - y_min) * cs + (x - x_min)) as usize;
                if dist[start] == i32::MAX {
                    dist[start] = 0;
                    queue[tail] = start as i32;
                    tail += 1;
                }
            }
            if tail == 0 {
                return out;
            }
            while head < tail {
                let local = queue[head];
                head += 1;
                let n_cost = dist[local as usize] + 10;
                let mut feasible = adj[local as usize] & FEASIBLE_MASK;
                while feasible != 0 {
                    let d = feasible.trailing_zeros() as usize;
                    feasible &= feasible - 1;
                    let n_local = (local + cluster_edges::STEP[d]) as usize;
                    if dist[n_local] == i32::MAX {
                        dist[n_local] = n_cost;
                        queue[tail] = n_local as i32;
                        tail += 1;
                    }
                }
            }
        } else {
            let mut heap: Vec<i64> = vec![0; (cell_count * 8).max(32768)];
            let mut heap_size = 0usize;
            let mut seeded = false;
            for t in 0..count as usize {
                let x = xs[t];
                let y = ys[t];
                if x < x_min || x >= x_max || y < y_min || y >= y_max {
                    continue;
                }
                let start = (y - y_min) * cs + (x - x_min);
                dist[start as usize] = 0;
                ensure(&mut heap, heap_size + 1);
                heap[heap_size] = pack_key(0, start);
                heap_size += 1;
                sift_up(&mut heap, heap_size - 1);
                seeded = true;
            }
            if !seeded {
                return out;
            }
            while heap_size > 0 {
                let top = heap[0];
                let g = (top >> 20) as i32;
                let local = (top & 0xFFFFF) as i32;
                heap_size -= 1;
                if heap_size > 0 {
                    heap[0] = heap[heap_size];
                    sift_down(&mut heap, heap_size, 0);
                }
                if g > dist[local as usize] {
                    continue;
                }
                let mut feasible = adj[local as usize] & FEASIBLE_MASK;
                while feasible != 0 {
                    let d = feasible.trailing_zeros() as usize;
                    feasible &= feasible - 1;
                    let n_local = local + cluster_edges::STEP[d];
                    let mut n_cost = g + STEP_COST;
                    if let (Some(ceil), Some(base)) = (d_ceil, d_base)
                        && ceil[n_local as usize] as i32 > d_gate
                    {
                        n_cost += base[n_local as usize] as i32 * d_scale;
                    }
                    if n_cost < dist[n_local as usize] {
                        dist[n_local as usize] = n_cost;
                        if let Some(t) = time.as_mut() {
                            t[n_local as usize] = t[local as usize] + STEP_COST;
                        }
                        ensure(&mut heap, heap_size + 1);
                        heap[heap_size] = pack_key(n_cost, n_local);
                        heap_size += 1;
                        sift_up(&mut heap, heap_size - 1);
                    }
                }
            }
        }
        let w = self.w;
        let mut out_times = out_times;
        for ord in 0..node_count {
            let node = first_node + ord;
            let lo = self.graph.node_span_lo(node);
            let hi = self.graph.node_span_hi(node);
            let x0 = (lo % w).min(hi % w);
            let x1 = (lo % w).max(hi % w);
            let y0 = (lo / w).min(hi / w);
            let y1 = (lo / w).max(hi / w);
            let mut best = i32::MAX;
            let mut best_time = i32::MAX;
            for sy in y0..=y1 {
                for sx in x0..=x1 {
                    let l = local(sx, sy, x_min, y_min, cs);
                    if l >= 0 && dist[l as usize] < best {
                        best = dist[l as usize];
                        // The span's least is a choice of tile, and the time is that tile's.
                        best_time = match &time {
                            None => dist[l as usize],
                            Some(t) => t[l as usize],
                        };
                    }
                }
            }
            out[ord as usize] = best;
            if let Some(ot) = out_times.as_deref_mut()
                && (ord as usize) < ot.len()
            {
                ot[ord as usize] = best_time;
            }
        }
        out
    }

    fn build_cluster_legs(&self, cluster: i32, to_nodes: bool, danger: Option<&DangerField>) -> ClusterLegs {
        let cs = CLUSTER_SIZE;
        let node_count = self.graph.cluster_node_count(cluster);
        let n = (node_count * cs * cs) as usize;
        let mut grids = vec![0; n];
        let mut times: Option<Vec<i32>> = danger.map(|_| vec![0; n]);
        for ord in 0..node_count {
            self.fill_node(&mut grids, times.as_deref_mut(), ord, cluster, to_nodes, danger);
        }
        ClusterLegs::from_node_major(
            cluster_geometry::min_x(cluster),
            cluster_geometry::min_y(cluster),
            node_count,
            &grids,
            times.as_deref(),
        )
    }

    /// One node's plane, written node-major at `grids[ord * 4096]`: a sweep seeded at its span.
    fn fill_node(
        &self,
        grids: &mut [i32],
        mut times: Option<&mut [i32]>,
        ord: i32,
        cluster: i32,
        to_nodes: bool,
        danger: Option<&DangerField>,
    ) {
        let x_min = cluster_geometry::min_x(cluster);
        let x_max = cluster_geometry::max_x(cluster);
        let y_min = cluster_geometry::min_y(cluster);
        let y_max = cluster_geometry::max_y(cluster);
        let danger = danger.filter(|d| d.intersects(x_min, y_min, x_max - 1, y_max - 1));
        let d_base = danger.and_then(|d| d.base_cells(cluster));
        let d_ceil = danger.and_then(|d| d.ceil_cells(cluster));
        let d_gate = danger.map_or(0, |d| d.gate());
        let d_scale = danger.map_or(0, |d| d.scale());
        let cs = CLUSTER_SIZE;
        let cell_count = (cs * cs) as usize;
        let first_node = self.graph.cluster_first_node(cluster);
        let base = ord as usize * cell_count;
        grids[base..base + cell_count].fill(i32::MAX);
        let node = first_node + ord;
        let w = self.w;
        let lo = self.graph.node_span_lo(node);
        let hi = self.graph.node_span_hi(node);
        let x0 = (lo % w).min(hi % w);
        let x1 = (lo % w).max(hi % w);
        let y0 = (lo / w).min(hi / w);
        let y1 = (lo / w).max(hi / w);
        // Seeded at the node: a to_nodes plane walks its steps backwards.
        let adj = if to_nodes { &self.edges(cluster).in_ } else { &self.edges(cluster).out };
        if danger.is_none() {
            let mut queue = vec![0i32; cell_count];
            let mut head = 0;
            let mut tail = 0;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let l = local(x, y, x_min, y_min, cs);
                    if l >= 0 && grids[base + l as usize] == i32::MAX {
                        grids[base + l as usize] = 0;
                        queue[tail] = l;
                        tail += 1;
                    }
                }
            }
            while head < tail {
                let local_idx = queue[head];
                head += 1;
                let n_cost = grids[base + local_idx as usize] + 10;
                let mut feasible = adj[local_idx as usize] & FEASIBLE_MASK;
                while feasible != 0 {
                    let d = feasible.trailing_zeros() as usize;
                    feasible &= feasible - 1;
                    let n_local = local_idx + cluster_edges::STEP[d];
                    if grids[base + n_local as usize] == i32::MAX {
                        grids[base + n_local as usize] = n_cost;
                        queue[tail] = n_local;
                        tail += 1;
                    }
                }
            }
            return;
        }
        let mut heap: Vec<i64> = vec![0; (cell_count * 8).max(32768)];
        let mut heap_size = 0usize;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let l = local(x, y, x_min, y_min, cs);
                if l >= 0 {
                    grids[base + l as usize] = 0;
                    if let Some(t) = times.as_deref_mut() {
                        t[base + l as usize] = 0;
                    }
                    ensure(&mut heap, heap_size + 1);
                    heap[heap_size] = pack_key(0, l);
                    heap_size += 1;
                }
            }
        }
        while heap_size > 0 {
            let top = heap[0];
            let g = (top >> 20) as i32;
            let local_idx = (top & 0xFFFFF) as i32;
            heap_size -= 1;
            if heap_size > 0 {
                heap[0] = heap[heap_size];
                sift_down(&mut heap, heap_size, 0);
            }
            if g > grids[base + local_idx as usize] {
                continue;
            }
            let pen = match (d_ceil, d_base) {
                (Some(ceil), Some(b)) if ceil[local_idx as usize] as i32 > d_gate => {
                    b[local_idx as usize] as i32 * d_scale
                }
                _ => 0,
            };
            let mut feasible = adj[local_idx as usize] & FEASIBLE_MASK;
            while feasible != 0 {
                let d = feasible.trailing_zeros() as usize;
                feasible &= feasible - 1;
                let n_local = local_idx + cluster_edges::STEP[d];
                let n_cost = g + STEP_COST + pen;
                if n_cost < grids[base + n_local as usize] {
                    grids[base + n_local as usize] = n_cost;
                    if let Some(t) = times.as_deref_mut() {
                        t[base + n_local as usize] = t[base + local_idx as usize] + STEP_COST;
                    }
                    ensure(&mut heap, heap_size + 1);
                    heap[heap_size] = pack_key(n_cost, n_local);
                    heap_size += 1;
                    sift_up(&mut heap, heap_size - 1);
                }
            }
        }
    }
}

fn min_over(plane: &ClusterLegs, xs: &[i32], ys: &[i32], count: i32, out_times: Option<&mut [i32]>) -> Vec<i32> {
    let mut out = plane.costs_at(xs[0], ys[0]);
    let cells = &plane.cells;
    let stride = plane.stride;
    let time_offset = stride - 1;
    let mut out_times = out_times;
    let timed = out_times.as_deref().map_or(0, |t| out.len().min(t.len()));
    let first = plane.cell_at(xs[0], ys[0]);
    if let Some(ot) = out_times.as_deref_mut() {
        for (i, slot) in ot.iter_mut().enumerate().take(timed) {
            *slot = if first < 0 { i32::MAX } else { cells.get(first + i as i32 * stride + time_offset) };
        }
    }
    for t in 1..count as usize {
        let at = plane.cell_at(xs[t], ys[t]);
        if at < 0 {
            continue;
        }
        for i in 0..out.len() {
            let c = cells.get(at + i as i32 * stride);
            // Not min: the time has to be the winning tile's.
            if c < out[i] {
                out[i] = c;
                if i < timed
                    && let Some(ot) = out_times.as_deref_mut()
                {
                    ot[i] = cells.get(at + i as i32 * stride + time_offset);
                }
            }
        }
    }
    out
}

fn local(x: i32, y: i32, x_min: i32, y_min: i32, cs: i32) -> i32 {
    let lx = x - x_min;
    let ly = y - y_min;
    if lx < 0 || ly < 0 || lx >= cs || ly >= cs {
        return -1;
    }
    ly * cs + lx
}

fn pack_key(cost: i32, id: i32) -> i64 {
    ((cost as i64) << 20) | (id as i64 & 0xFFFFF)
}

fn sift_up(heap: &mut [i64], mut i: usize) {
    let key = heap[i];
    while i > 0 {
        let p = (i - 1) >> 1;
        if heap[p] <= key {
            break;
        }
        heap[i] = heap[p];
        i = p;
    }
    heap[i] = key;
}

fn sift_down(heap: &mut [i64], n: usize, mut i: usize) {
    let key = heap[i];
    let half = n >> 1;
    while i < half {
        let l = (i << 1) + 1;
        let r = l + 1;
        let mut smallest = l;
        if r < n && heap[r] < heap[l] {
            smallest = r;
        }
        if heap[smallest] >= key {
            break;
        }
        heap[i] = heap[smallest];
        i = smallest;
    }
    heap[i] = key;
}

fn ensure(heap: &mut Vec<i64>, needed: usize) {
    if heap.len() < needed {
        let n = (heap.len() * 2).max(needed);
        heap.resize(n, 0);
    }
}
