//! `ClusterGraph`: the static graph the hierarchy routes over: a few nodes per cluster ([`cluster_geometry`]) and the
//! arcs between them, from the collision map, the transports and the banks alone. Which transports an account may use
//! is decided at query time, so one graph serves every account.
//!
//! Nodes are tiles, numbered so that each cluster's are one contiguous range. On each side of every run of passable
//! boundary between neighbouring clusters there is an entrance, one per stretch of the run along which the walkable
//! component on neither side changes; every transport entry and landing and every bank tile is a portal. Arcs are the
//! walks inside a cluster ([`ClusterGraph::intra_matrix`]), single steps across a boundary
//! ([`ClusterGraph::out_boundary`]) and transports ([`ClusterGraph::out_transports`]). A transport with no entry
//! tiles is used from anywhere in its region and has only a landing ([`ClusterGraph::anywhere_dest_node`]). Weights
//! are deci-ticks.
//!
//! Immutable and safe to share. Java's graph holds its collision map; here the map is passed to what reads it
//! ([`ClusterGraph::edges`]), so a graph can be kept by [`ServerData::kept`] past any borrow of the map.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use fastrsc_game_data::geometry::{Point, TeleportRegion};
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{CollisionMap, FLOOR_COUNT, FLOOR_HEIGHT, WIDTH};

use super::cluster_edges::{self, ClusterEdges};
use super::cluster_geometry::{
    self, CLUSTER_SIZE, CLUSTERS_PER_FLOOR, CLUSTERS_PER_FLOOR_Y, CLUSTERS_X, TOTAL_CLUSTERS,
};
use super::danger_field::DangerField;
use super::legs;
use crate::bank_site::BankSite;
use crate::log;
use crate::transport::Transport;

const LOG: &str = "openrsc.nav.engine.ClusterGraph";

pub type Transports = Arc<Vec<Box<dyn Transport>>>;

pub struct ClusterGraph {
    transports: Transports,
    transport_price: Vec<i32>,
    pub(crate) cluster_first_node: Vec<i32>,
    pub(crate) total_nodes: i32,
    pub(crate) node_x: Vec<i32>,
    pub(crate) node_y: Vec<i32>,
    pub(crate) node_cluster: Vec<i32>,
    pub(crate) node_span_lo: Vec<i32>,
    pub(crate) node_span_hi: Vec<i32>,
    pub(crate) cluster_matrix: Vec<Option<Vec<i32>>>,
    pub boundary_a: Vec<i32>,
    pub boundary_b: Vec<i32>,
    pub(crate) boundary_edge_count: i32,
    pub transport_from: Vec<i32>,
    pub transport_to: Vec<i32>,
    pub transport_idx: Vec<i32>,
    pub(crate) transport_edge_count: i32,
    pub(crate) anywhere_dest_node: Vec<i32>,
    pub(crate) anywhere_transport_idx: Vec<i32>,
    pub(crate) anywhere_source: Vec<i32>,
    source_region: Vec<Option<TeleportRegion>>,
    pub(crate) cast_entry_first: Vec<i32>,
    pub(crate) cast_entry_nodes: Vec<i32>,
    pub(crate) bank_nodes: Vec<i32>,
    out_transports: Vec<Vec<i32>>,
    out_boundary: Vec<Vec<i32>>,
    edge_tables: Vec<OnceLock<ClusterEdges>>,
}

/// The graphs built of one world's map, by the identity of their transport and bank lists, held weakly as Java's
/// `BUILT` holds them.
#[derive(Default)]
struct Built(Mutex<Vec<BuiltEntry>>);

/// A graph, its bank list and its transport list's address.
type BuiltEntry = (Weak<ClusterGraph>, Weak<Vec<BankSite>>, usize);

pub const STEP_COST: i32 = legs::STEP_COST;

impl ClusterGraph {
    /// The graph of these inputs, built once and shared while anything holds it. The inputs are compared by identity:
    /// a list assembled anew gets a graph of its own, so a narrowed transport list is never answered with the full
    /// one's. Takes seconds on the full map; thread-safe.
    pub fn build(data: &ServerData, transports: &Transports, banks: &Arc<Vec<BankSite>>) -> Arc<ClusterGraph> {
        let built = data.kept(|_| Built::default());
        let mut list = built.0.lock().unwrap_or_else(|e| e.into_inner());
        let key = Arc::as_ptr(transports) as *const () as usize;
        let mut i = 0;
        while i < list.len() {
            let (g, b, t) = &list[i];
            match g.upgrade() {
                None => {
                    list.remove(i);
                    continue;
                }
                Some(g) => {
                    if *t == key && b.upgrade().is_some_and(|b| Arc::ptr_eq(&b, banks)) {
                        return g;
                    }
                }
            }
            i += 1;
        }
        let g = Arc::new(build_uncached(data.collision_map(), transports, banks));
        list.push((Arc::downgrade(&g), Arc::downgrade(banks), key));
        g
    }

    /// `cluster`'s step masks, baked on first ask and kept.
    pub fn edges(&self, map: &CollisionMap, cluster: i32) -> &ClusterEdges {
        self.edge_tables[cluster as usize].get_or_init(|| ClusterEdges::build(map, cluster))
    }

    pub fn total_nodes(&self) -> i32 {
        self.total_nodes
    }

    pub fn node_x(&self, node_id: i32) -> i32 {
        self.node_x[node_id as usize]
    }

    pub fn node_y(&self, node_id: i32) -> i32 {
        self.node_y[node_id as usize]
    }

    pub fn node_cluster(&self, node_id: i32) -> i32 {
        self.node_cluster[node_id as usize]
    }

    /// One end of the node's span, as `y * WIDTH + x`: for an entrance, the run of boundary tiles it stands for, any
    /// of which crosses as well as its own; for any other node, its own tile.
    pub fn node_span_lo(&self, node_id: i32) -> i32 {
        self.node_span_lo[node_id as usize]
    }

    /// The other end of [`ClusterGraph::node_span_lo`]'s span.
    pub fn node_span_hi(&self, node_id: i32) -> i32 {
        self.node_span_hi[node_id as usize]
    }

    /// The cluster's first node: its nodes are the [`ClusterGraph::cluster_node_count`] ids from this one.
    pub fn cluster_first_node(&self, cluster_id: i32) -> i32 {
        self.cluster_first_node[cluster_id as usize]
    }

    pub fn cluster_node_count(&self, cluster_id: i32) -> i32 {
        self.cluster_first_node[cluster_id as usize + 1] - self.cluster_first_node[cluster_id as usize]
    }

    /// The cluster's walking costs between its nodes, row-major `n x n` by local index, `i32::MAX` where no walk
    /// inside the cluster joins them; none for a cluster with no nodes.
    pub fn intra_matrix(&self, cluster_id: i32) -> Option<&[i32]> {
        self.cluster_matrix[cluster_id as usize].as_deref()
    }

    /// One cell of [`ClusterGraph::intra_matrix`]; `i32::MAX` also for a cluster with no nodes.
    pub fn intra_cost(&self, cluster_id: i32, a: i32, b: i32) -> i32 {
        match &self.cluster_matrix[cluster_id as usize] {
            None => i32::MAX,
            Some(m) => m[(a * self.cluster_node_count(cluster_id) + b) as usize],
        }
    }

    /// The cluster's walking weights between its nodes under `danger`, filling `out_times`, when given, with each
    /// path's time.
    pub fn compute_danger_aware_matrix(
        &self,
        map: &CollisionMap,
        c: i32,
        danger: &DangerField,
        mut out_times: Option<&mut [i32]>,
    ) -> Vec<i32> {
        let n = self.cluster_node_count(c);
        if n == 0 {
            return Vec::new();
        }
        if n == 1 {
            if let Some(t) = out_times.as_deref_mut()
                && !t.is_empty()
            {
                t[0] = 0;
            }
            return vec![0];
        }
        let x_min = cluster_geometry::min_x(c);
        let y_min = cluster_geometry::min_y(c);
        let w = CLUSTER_SIZE;
        let cell_count = (w * w) as usize;
        let nu = n as usize;
        let mut result = vec![i32::MAX; nu * nu];
        let first_node = self.cluster_first_node[c as usize];
        let span_locals: Vec<Vec<i32>> = (0..n).map(|i| self.span_local_ids(first_node + i, x_min, y_min, w)).collect();
        let edges = self.edges(map, c);
        let mut penalty = vec![0i32; cell_count];
        for l in 0..cell_count as i32 {
            if edges.in_[l as usize] != 0 {
                penalty[l as usize] = danger.penalty_at(x_min + l % w, y_min + l / w);
            }
        }
        let mut dist = vec![0i32; cell_count];
        let mut time: Option<Vec<i32>> = out_times.as_ref().map(|_| vec![0i32; cell_count]);
        let mut long_heap = vec![0i64; cell_count * 8];
        for src in 0..nu {
            dist.fill(i32::MAX);
            if let Some(t) = time.as_mut() {
                t.fill(i32::MAX);
            }
            let mut heap_size = 0usize;
            for &s_local in &span_locals[src] {
                if dist[s_local as usize] == i32::MAX {
                    dist[s_local as usize] = 0;
                    if let Some(t) = time.as_mut() {
                        t[s_local as usize] = 0;
                    }
                    long_heap[heap_size] = pack_dijkstra_key(0, s_local);
                    heap_size += 1;
                }
            }
            if heap_size == 0 {
                result[src * nu + src] = 0;
                continue;
            }
            while heap_size > 0 {
                let top = long_heap[0];
                let cost = (top as u64 >> 32) as i32;
                let local = top as i32;
                heap_size -= 1;
                if heap_size > 0 {
                    long_heap[0] = long_heap[heap_size];
                    sift_down(&mut long_heap, heap_size, 0);
                }
                if cost > dist[local as usize] {
                    continue;
                }
                let mut m = edges.out[local as usize];
                while m != 0 {
                    let n_local = local + cluster_edges::STEP[m.trailing_zeros() as usize];
                    let n_cost = cost + STEP_COST + penalty[n_local as usize];
                    if n_cost < dist[n_local as usize] {
                        dist[n_local as usize] = n_cost;
                        if let Some(t) = time.as_mut() {
                            t[n_local as usize] = t[local as usize] + STEP_COST;
                        }
                        long_heap[heap_size] = pack_dijkstra_key(n_cost, n_local);
                        sift_up(&mut long_heap, heap_size);
                        heap_size += 1;
                    }
                    m &= m - 1;
                }
            }
            for dst in 0..nu {
                if dst == src {
                    result[src * nu + src] = 0;
                    if let Some(t) = out_times.as_deref_mut() {
                        t[src * nu + src] = 0;
                    }
                    continue;
                }
                let mut best = i32::MAX;
                let mut best_time = i32::MAX;
                for &d_local in &span_locals[dst] {
                    let d = dist[d_local as usize];
                    if d < best {
                        best = d;
                        best_time = match &time {
                            None => d,
                            Some(t) => t[d_local as usize],
                        };
                    }
                }
                if best != i32::MAX {
                    // The plain distance is a floor under any charged one; seeding a whole span at 0 can read below it.
                    let base = self.intra_cost(c, src as i32, dst as i32);
                    result[src * nu + dst] = best.max(base);
                    best_time = if base == i32::MAX { best_time } else { best_time.max(base) };
                }
                if let Some(t) = out_times.as_deref_mut() {
                    t[src * nu + dst] = best_time;
                }
            }
        }
        result
    }

    pub fn anywhere_count(&self) -> i32 {
        self.anywhere_dest_node.len() as i32
    }

    /// The landing node of teleport `i` of the [`ClusterGraph::anywhere_count`] used from anywhere in a region.
    pub fn anywhere_dest_node(&self, i: i32) -> i32 {
        self.anywhere_dest_node[i as usize]
    }

    /// Teleport `i`'s index into the transports.
    pub fn anywhere_transport_idx(&self, i: i32) -> i32 {
        self.anywhere_transport_idx[i as usize]
    }

    /// Teleport `i`'s cast source: one per distinct region, shared by every teleport of it.
    pub fn anywhere_source(&self, i: i32) -> i32 {
        self.anywhere_source[i as usize]
    }

    pub fn cast_source_count(&self) -> i32 {
        self.source_region.len() as i32
    }

    /// The region cast source `s`'s teleports are used from.
    pub fn cast_source_region(&self, s: i32) -> Option<TeleportRegion> {
        self.source_region[s as usize]
    }

    /// The nodes a route may cast from part way through, for cast source `s`.
    pub fn cast_entry_nodes(&self, s: i32) -> &[i32] {
        &self.cast_entry_nodes
            [self.cast_entry_first[s as usize] as usize..self.cast_entry_first[s as usize + 1] as usize]
    }

    pub fn bank_node_count(&self) -> i32 {
        self.bank_nodes.len() as i32
    }

    /// Bank `i`'s node, in the order the banks were given, less any off the map.
    pub fn bank_node(&self, i: i32) -> i32 {
        self.bank_nodes[i as usize]
    }

    /// Every transport leaving the node, flat as `[transportIdx, destNode, ...]`.
    pub fn out_transports(&self, node_id: i32) -> &[i32] {
        &self.out_transports[node_id as usize]
    }

    /// Every node one step from this one across a cluster boundary, and from a blocked transport landing the
    /// neighbours it steps off to. Each such step weighs [`STEP_COST`].
    pub fn out_boundary(&self, node_id: i32) -> &[i32] {
        &self.out_boundary[node_id as usize]
    }

    /// Transport `transport_idx`'s price, at least 0.
    pub fn price(&self, transport_idx: i32) -> i32 {
        self.transport_price[transport_idx as usize]
    }

    /// The list the graph was built from, which every transport index indexes.
    pub fn transports(&self) -> &Transports {
        &self.transports
    }

    fn span_local_ids(&self, node: i32, x_min: i32, y_min: i32, cs: i32) -> Vec<i32> {
        let mw = WIDTH;
        let lo = self.node_span_lo[node as usize];
        let hi = self.node_span_hi[node as usize];
        let x0 = (lo % mw).min(hi % mw);
        let x1 = (lo % mw).max(hi % mw);
        let y0 = (lo / mw).min(hi / mw);
        let y1 = (lo / mw).max(hi / mw);
        let mut out = Vec::with_capacity(((x1 - x0 + 1) * (y1 - y0 + 1)) as usize);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let l = local_id(x, y, x_min, y_min, cs);
                if l >= 0 {
                    out.push(l);
                }
            }
        }
        out
    }
}

fn build_uncached(map: &CollisionMap, transports: &Transports, banks: &[BankSite]) -> ClusterGraph {
    let t0 = std::time::Instant::now();
    let mut b = Builder::new(map, transports, banks);
    b.compute_intra_cluster_components();
    b.enumerate_entrances();
    b.enumerate_portals();
    b.enumerate_blocked_landing_escapes();
    b.assign_node_ids();
    b.compute_intra_cluster_matrices();
    b.build_boundary_edges();
    b.build_transport_edges();
    b.build_cast_sources();
    let g = b.into_graph();
    log::info(LOG, || {
        format!(
            "nav: cluster graph built in {}ms — {} nodes, {} boundary pairs, {} transport edges, {} teleports from {} \
             cast sources ({} cast entries)",
            t0.elapsed().as_millis(),
            g.total_nodes,
            g.boundary_edge_count,
            g.transport_edge_count,
            g.anywhere_dest_node.len(),
            g.source_region.len(),
            g.cast_entry_nodes.len()
        )
    });
    g
}

fn local_id(x: i32, y: i32, x_min: i32, y_min: i32, w: i32) -> i32 {
    let lx = x - x_min;
    let ly = y - y_min;
    if lx < 0 || ly < 0 || lx >= w || ly >= w {
        return -1;
    }
    ly * w + lx
}

fn pack_dijkstra_key(cost: i32, local_id: i32) -> i64 {
    ((cost as i64) << 32) | (local_id as i64 & 0xFFFF_FFFF)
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

fn abs_tile_id(x: i32, y: i32) -> i32 {
    y * WIDTH + x
}

fn un_x(tile_id: i32) -> i32 {
    tile_id - (tile_id / WIDTH) * WIDTH
}

fn un_y(tile_id: i32) -> i32 {
    tile_id / WIDTH
}

struct Builder<'a> {
    map: &'a CollisionMap,
    transports: &'a Transports,
    entrances_by_cluster: Vec<Vec<i32>>,
    portals_by_cluster: Vec<Vec<i32>>,
    span_by_tile: HashMap<i32, [i32; 2]>,
    raw_boundary_pairs: Vec<[i64; 2]>,
    raw_escape_pairs: Vec<[i64; 2]>,
    tile_to_node: HashMap<i32, i32>,
    cluster_first_node: Vec<i32>,
    total_nodes: i32,
    node_x: Vec<i32>,
    node_y: Vec<i32>,
    node_cluster: Vec<i32>,
    node_span_lo: Vec<i32>,
    node_span_hi: Vec<i32>,
    cluster_matrix: Vec<Option<Vec<i32>>>,
    edge_tables: Vec<OnceLock<ClusterEdges>>,
    boundary_a: Vec<i32>,
    boundary_b: Vec<i32>,
    boundary_edge_count: i32,
    transport_from: Vec<i32>,
    transport_to: Vec<i32>,
    transport_idx: Vec<i32>,
    transport_edge_count: i32,
    anywhere_dest_node: Vec<i32>,
    anywhere_transport_idx: Vec<i32>,
    anywhere_source: Vec<i32>,
    source_region: Vec<Option<TeleportRegion>>,
    cast_entry_first: Vec<i32>,
    cast_entry_nodes: Vec<i32>,
    bank_nodes: Vec<i32>,
    out_transports: Vec<Vec<i32>>,
    out_boundary: Vec<Vec<i32>>,
    escape_from_node: Vec<i32>,
    escape_to_node: Vec<i32>,
    escape_edge_count: i32,
    intra_comp: Vec<Vec<u8>>,
    /// Transports with no entry tiles that are not entry-free: broken entry data, not a teleport. Treated as one it
    /// would carry every account from every tile, so it is left out. By index: Java's set is by identity.
    broken_entryless: Vec<bool>,
    banks: &'a [BankSite],
}

impl<'a> Builder<'a> {
    fn new(map: &'a CollisionMap, transports: &'a Transports, banks: &'a [BankSite]) -> Builder<'a> {
        let mut broken_entryless = vec![false; transports.len()];
        for (i, t) in transports.iter().enumerate() {
            if t.entries().is_empty() && !t.entry_free() {
                broken_entryless[i] = true;
                log::error(LOG, || {
                    format!(
                        "ClusterGraph: transport \"{}\" has NO entry tiles but is not entryFree() — its entry \
                         enumeration is broken (blocked/mis-modelled entrance). Dropping it from the graph instead of \
                         promoting it to an anywhere teleport.",
                        t.name()
                    )
                });
            }
        }
        let total = TOTAL_CLUSTERS as usize;
        Builder {
            map,
            transports,
            entrances_by_cluster: vec![Vec::new(); total],
            portals_by_cluster: vec![Vec::new(); total],
            span_by_tile: HashMap::new(),
            raw_boundary_pairs: Vec::new(),
            raw_escape_pairs: Vec::new(),
            tile_to_node: HashMap::new(),
            cluster_first_node: Vec::new(),
            total_nodes: 0,
            node_x: Vec::new(),
            node_y: Vec::new(),
            node_cluster: Vec::new(),
            node_span_lo: Vec::new(),
            node_span_hi: Vec::new(),
            cluster_matrix: Vec::new(),
            edge_tables: (0..total).map(|_| OnceLock::new()).collect(),
            boundary_a: Vec::new(),
            boundary_b: Vec::new(),
            boundary_edge_count: 0,
            transport_from: Vec::new(),
            transport_to: Vec::new(),
            transport_idx: Vec::new(),
            transport_edge_count: 0,
            anywhere_dest_node: Vec::new(),
            anywhere_transport_idx: Vec::new(),
            anywhere_source: Vec::new(),
            source_region: Vec::new(),
            cast_entry_first: Vec::new(),
            cast_entry_nodes: Vec::new(),
            bank_nodes: Vec::new(),
            out_transports: Vec::new(),
            out_boundary: Vec::new(),
            escape_from_node: Vec::new(),
            escape_to_node: Vec::new(),
            escape_edge_count: 0,
            intra_comp: Vec::new(),
            broken_entryless,
            banks,
        }
    }

    fn compute_intra_cluster_components(&mut self) {
        let cs = CLUSTER_SIZE;
        let cell_count = (cs * cs) as usize;
        let mut queue = vec![0i32; cell_count];
        self.intra_comp = Vec::with_capacity(TOTAL_CLUSTERS as usize);
        for c in 0..TOTAL_CLUSTERS {
            let x_min = cluster_geometry::min_x(c);
            let y_min = cluster_geometry::min_y(c);
            let x_max = cluster_geometry::max_x(c);
            let y_max = cluster_geometry::max_y(c);
            let mut comp = vec![0u8; cell_count];
            let mut next_id: u8 = 0;
            for local in 0..cell_count as i32 {
                if comp[local as usize] != 0 {
                    continue;
                }
                let sx = x_min + local % cs;
                let sy = y_min + local / cs;
                if sx >= x_max || sy >= y_max {
                    continue;
                }
                if !self.map.in_bounds(sx, sy) || self.map.fully_blocked(sx, sy) {
                    continue;
                }
                // A byte holds 127 ids: components past that stay unlabelled.
                if next_id == 127 {
                    continue;
                }
                next_id += 1;
                comp[local as usize] = next_id;
                let mut head = 0;
                let mut tail = 0;
                queue[tail] = local;
                tail += 1;
                while head < tail {
                    let cur = queue[head];
                    head += 1;
                    let cx = x_min + cur % cs;
                    let cy = y_min + cur / cs;
                    for dy in -1..=1 {
                        let ny = cy + dy;
                        if ny < y_min || ny >= y_max {
                            continue;
                        }
                        for dx in -1..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let nx = cx + dx;
                            if nx < x_min || nx >= x_max {
                                continue;
                            }
                            let n_local = ((ny - y_min) * cs + (nx - x_min)) as usize;
                            if comp[n_local] != 0 {
                                continue;
                            }
                            if !self.map.can_step(cx, cy, nx, ny) {
                                continue;
                            }
                            comp[n_local] = next_id;
                            queue[tail] = n_local as i32;
                            tail += 1;
                        }
                    }
                }
            }
            self.intra_comp.push(comp);
        }
    }

    fn comp_at(&self, cluster: i32, x: i32, y: i32) -> i32 {
        let cs = CLUSTER_SIZE;
        let lx = x - cluster_geometry::min_x(cluster);
        let ly = y - cluster_geometry::min_y(cluster);
        if lx < 0 || ly < 0 || lx >= cs || ly >= cs {
            return 0;
        }
        self.intra_comp[cluster as usize][(ly * cs + lx) as usize] as i32
    }

    fn enumerate_entrances(&mut self) {
        for floor in 0..FLOOR_COUNT {
            let floor_base = floor * CLUSTERS_PER_FLOOR;
            for cy in 0..CLUSTERS_PER_FLOOR_Y {
                for cx in 0..CLUSTERS_X {
                    let cluster = floor_base + cy * CLUSTERS_X + cx;
                    if cx + 1 < CLUSTERS_X {
                        self.scan_vertical_boundary(cluster, cluster + 1);
                    }
                    if cy + 1 < CLUSTERS_PER_FLOOR_Y {
                        self.scan_horizontal_boundary(cluster, cluster + CLUSTERS_X);
                    }
                }
            }
        }
    }

    fn scan_vertical_boundary(&mut self, cluster_a: i32, cluster_b: i32) {
        let x_left = cluster_geometry::max_x(cluster_a) - 1;
        let x_right = cluster_geometry::max_x(cluster_a);
        let y0 = cluster_geometry::min_y(cluster_a);
        let y1 = cluster_geometry::max_y(cluster_a);
        let mut span_start = -1;
        for y in y0..=y1 {
            // Both ways: a pair one of whose tiles is fully blocked can be stepped off, never onto, and is no entrance
            // (PathValidation.java:280 at df86308af).
            let passable = y < y1
                && self.map.in_bounds(x_left, y)
                && self.map.in_bounds(x_right, y)
                && self.map.can_step(x_left, y, x_right, y)
                && self.map.can_step(x_right, y, x_left, y);
            if passable {
                if span_start < 0 {
                    span_start = y;
                }
            } else if span_start >= 0 {
                self.add_boundary_span(cluster_a, x_left, span_start, y - 1, cluster_b, x_right);
                span_start = -1;
            }
        }
    }

    fn scan_horizontal_boundary(&mut self, cluster_a: i32, cluster_b: i32) {
        let y_top = cluster_geometry::max_y(cluster_a) - 1;
        let y_bottom = cluster_geometry::max_y(cluster_a);
        let x0 = cluster_geometry::min_x(cluster_a);
        let x1 = cluster_geometry::max_x(cluster_a);
        let mut span_start = -1;
        for x in x0..=x1 {
            let passable = x < x1
                && self.map.in_bounds(x, y_top)
                && self.map.in_bounds(x, y_bottom)
                && self.map.can_step(x, y_top, x, y_bottom)
                && self.map.can_step(x, y_bottom, x, y_top);
            if passable {
                if span_start < 0 {
                    span_start = x;
                }
            } else if span_start >= 0 {
                self.add_boundary_span_horiz(cluster_a, y_top, span_start, x - 1, cluster_b, y_bottom);
                span_start = -1;
            }
        }
    }

    /// Splits a passable run where the walkable component on either side changes, and puts an entrance pair at the
    /// middle of each stretch, so every component that touches the boundary gets one.
    fn add_boundary_span(
        &mut self,
        cluster_a: i32,
        x_left: i32,
        y_start: i32,
        y_end: i32,
        cluster_b: i32,
        x_right: i32,
    ) {
        let mut cur_comp_a = self.comp_at(cluster_a, x_left, y_start);
        let mut cur_comp_b = self.comp_at(cluster_b, x_right, y_start);
        let mut group_start = y_start;
        for y in y_start + 1..=y_end + 1 {
            let ca = if y <= y_end { self.comp_at(cluster_a, x_left, y) } else { -1 };
            let cb = if y <= y_end { self.comp_at(cluster_b, x_right, y) } else { -1 };
            if ca != cur_comp_a || cb != cur_comp_b {
                let y_mid = ((group_start + (y - 1)) as u32 >> 1) as i32;
                let tile_a = abs_tile_id(x_left, y_mid);
                let tile_b = abs_tile_id(x_right, y_mid);
                self.append_entrance(cluster_a, tile_a);
                self.append_entrance(cluster_b, tile_b);
                self.span_by_tile
                    .entry(tile_a)
                    .or_insert([abs_tile_id(x_left, group_start), abs_tile_id(x_left, y - 1)]);
                self.span_by_tile
                    .entry(tile_b)
                    .or_insert([abs_tile_id(x_right, group_start), abs_tile_id(x_right, y - 1)]);
                self.raw_boundary_pairs.push([tile_a as i64, tile_b as i64]);
                group_start = y;
                cur_comp_a = ca;
                cur_comp_b = cb;
            }
        }
    }

    fn add_boundary_span_horiz(
        &mut self,
        cluster_a: i32,
        y_top: i32,
        x_start: i32,
        x_end: i32,
        cluster_b: i32,
        y_bottom: i32,
    ) {
        let mut cur_comp_a = self.comp_at(cluster_a, x_start, y_top);
        let mut cur_comp_b = self.comp_at(cluster_b, x_start, y_bottom);
        let mut group_start = x_start;
        for x in x_start + 1..=x_end + 1 {
            let ca = if x <= x_end { self.comp_at(cluster_a, x, y_top) } else { -1 };
            let cb = if x <= x_end { self.comp_at(cluster_b, x, y_bottom) } else { -1 };
            if ca != cur_comp_a || cb != cur_comp_b {
                let x_mid = ((group_start + (x - 1)) as u32 >> 1) as i32;
                let tile_a = abs_tile_id(x_mid, y_top);
                let tile_b = abs_tile_id(x_mid, y_bottom);
                self.append_entrance(cluster_a, tile_a);
                self.append_entrance(cluster_b, tile_b);
                self.span_by_tile.entry(tile_a).or_insert([abs_tile_id(group_start, y_top), abs_tile_id(x - 1, y_top)]);
                self.span_by_tile
                    .entry(tile_b)
                    .or_insert([abs_tile_id(group_start, y_bottom), abs_tile_id(x - 1, y_bottom)]);
                self.raw_boundary_pairs.push([tile_a as i64, tile_b as i64]);
                group_start = x;
                cur_comp_a = ca;
                cur_comp_b = cb;
            }
        }
    }

    fn append_entrance(&mut self, cluster_id: i32, tile_id: i32) {
        let existing = &mut self.entrances_by_cluster[cluster_id as usize];
        if !existing.contains(&tile_id) {
            existing.push(tile_id);
        }
    }

    fn enumerate_portals(&mut self) {
        let transports = Arc::clone(self.transports);
        for (i, t) in transports.iter().enumerate() {
            if self.broken_entryless[i] {
                continue;
            }
            let entries = t.entries();
            if entries.is_empty() {
                // Used from anywhere: its landing is taken to be the same wherever it is used from.
                let dest = t.destination_from(Point::of(0, 0));
                if self.map.in_bounds(dest.x, dest.y) {
                    self.append_portal(cluster_geometry::cluster_of(dest.x, dest.y), abs_tile_id(dest.x, dest.y));
                }
                continue;
            }
            for e in entries {
                if !self.map.in_bounds(e.x, e.y) {
                    continue;
                }
                let dest = t.destination_from(e);
                if !self.map.in_bounds(dest.x, dest.y) {
                    continue;
                }
                self.append_portal(cluster_geometry::cluster_of(e.x, e.y), abs_tile_id(e.x, e.y));
                self.append_portal(cluster_geometry::cluster_of(dest.x, dest.y), abs_tile_id(dest.x, dest.y));
            }
        }
        for bank in self.banks {
            let tile = bank.tile;
            if !self.map.in_bounds(tile.x, tile.y) {
                continue;
            }
            self.append_portal(cluster_geometry::cluster_of(tile.x, tile.y), abs_tile_id(tile.x, tile.y));
        }
    }

    fn append_portal(&mut self, cluster_id: i32, tile_id: i32) {
        let existing = &mut self.portals_by_cluster[cluster_id as usize];
        if !existing.contains(&tile_id) {
            existing.push(tile_id);
        }
    }

    /// A one-way step from every fully blocked transport landing to each neighbour `can_step` allows from it: the
    /// server puts a player down there unchecked and ignores the block of the tile it stands on, but the passes above
    /// join walkable tiles only. One way, so no route walks through the blocked tile (Player.java:2947,
    /// PathValidation.java:280 and Path.java:102 at df86308af).
    fn enumerate_blocked_landing_escapes(&mut self) {
        let mut seen_edge: HashSet<i64> = HashSet::new();
        let transports = Arc::clone(self.transports);
        for (i, t) in transports.iter().enumerate() {
            if self.broken_entryless[i] {
                continue;
            }
            let entries = t.entries();
            if entries.is_empty() {
                let d = t.destination_from(Point::of(0, 0));
                self.add_escapes(d, &mut seen_edge);
                continue;
            }
            for e in entries {
                if !self.map.in_bounds(e.x, e.y) {
                    continue;
                }
                let d = t.destination_from(e);
                self.add_escapes(d, &mut seen_edge);
            }
        }
    }

    fn add_escapes(&mut self, tile: Point, seen_edge: &mut HashSet<i64>) {
        if !self.map.in_bounds(tile.x, tile.y) || !self.map.fully_blocked(tile.x, tile.y) {
            return;
        }
        let bx = tile.x;
        let by = tile.y;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if (dx | dy) == 0 {
                    continue;
                }
                if self.map.in_bounds(bx + dx, by + dy) && self.map.can_step(bx, by, bx + dx, by + dy) {
                    self.add_escape(bx, by, bx + dx, by + dy, seen_edge);
                }
            }
        }
    }

    fn add_escape(&mut self, bx: i32, by: i32, nx: i32, ny: i32, seen_edge: &mut HashSet<i64>) {
        let from = abs_tile_id(bx, by) as i64;
        let to = abs_tile_id(nx, ny) as i64;
        if !seen_edge.insert((from << 32) | to) {
            return;
        }
        // The neighbour may be no node yet.
        self.append_portal(cluster_geometry::cluster_of(nx, ny), to as i32);
        self.raw_escape_pairs.push([from, to]);
    }

    fn assign_node_ids(&mut self) {
        let n = TOTAL_CLUSTERS as usize;
        self.cluster_first_node = vec![0; n + 1];
        let mut cursor = 0;
        for c in 0..n {
            self.cluster_first_node[c] = cursor;
            cursor += (self.entrances_by_cluster[c].len() + self.portals_by_cluster[c].len()) as i32;
        }
        self.cluster_first_node[n] = cursor;
        self.total_nodes = cursor;
        let total = cursor as usize;
        self.node_x = vec![0; total];
        self.node_y = vec![0; total];
        self.node_cluster = vec![0; total];
        self.node_span_lo = vec![0; total];
        self.node_span_hi = vec![0; total];
        for c in 0..n {
            let start = self.cluster_first_node[c];
            let mut idx = start as usize;
            let ents = std::mem::take(&mut self.entrances_by_cluster[c]);
            for &e in &ents {
                self.node_x[idx] = un_x(e);
                self.node_y[idx] = un_y(e);
                self.node_cluster[idx] = c as i32;
                let span = self.span_by_tile.get(&e);
                self.node_span_lo[idx] = span.map_or(e, |s| s[0]);
                self.node_span_hi[idx] = span.map_or(e, |s| s[1]);
                self.tile_to_node.insert(e, idx as i32);
                idx += 1;
            }
            let ports = std::mem::take(&mut self.portals_by_cluster[c]);
            for &p in &ports {
                // A portal on an entrance's tile is that entrance.
                if ents.contains(&p) {
                    continue;
                }
                self.node_x[idx] = un_x(p);
                self.node_y[idx] = un_y(p);
                self.node_cluster[idx] = c as i32;
                self.node_span_lo[idx] = p;
                self.node_span_hi[idx] = p;
                self.tile_to_node.insert(p, idx as i32);
                idx += 1;
            }
            self.entrances_by_cluster[c] = ents;
            self.portals_by_cluster[c] = ports;
            self.cluster_first_node[c + 1] = idx as i32;
        }
        self.total_nodes = self.cluster_first_node[n];
        let total = self.total_nodes as usize;
        self.node_x.truncate(total);
        self.node_y.truncate(total);
        self.node_cluster.truncate(total);
        self.node_span_lo.truncate(total);
        self.node_span_hi.truncate(total);
        let mut bank_nodes = Vec::with_capacity(self.banks.len());
        for bank in self.banks {
            if let Some(&node) = self.tile_to_node.get(&abs_tile_id(bank.tile.x, bank.tile.y)) {
                bank_nodes.push(node);
            }
        }
        self.bank_nodes = bank_nodes;
    }

    fn compute_intra_cluster_matrices(&mut self) {
        let mut matrices = Vec::with_capacity(TOTAL_CLUSTERS as usize);
        for c in 0..TOTAL_CLUSTERS {
            let count = self.cluster_first_node[c as usize + 1] - self.cluster_first_node[c as usize];
            matrices.push(match count {
                0 => None,
                1 => Some(vec![0]),
                _ => Some(self.compute_cluster_matrix(c, count)),
            });
        }
        self.cluster_matrix = matrices;
    }

    fn compute_cluster_matrix(&self, c: i32, n: i32) -> Vec<i32> {
        let x_min = cluster_geometry::min_x(c);
        let y_min = cluster_geometry::min_y(c);
        let w = CLUSTER_SIZE;
        let cell_count = (w * w) as usize;
        let nu = n as usize;
        let mut result = vec![i32::MAX; nu * nu];
        let first_node = self.cluster_first_node[c as usize] as usize;
        // Every step costs the same, so a breadth-first search gives the distances.
        let out = &self.edge_tables[c as usize].get_or_init(|| ClusterEdges::build(self.map, c)).out;
        let mut dist = vec![0i32; cell_count];
        let mut queue = vec![0i32; cell_count];
        for src in 0..nu {
            dist.fill(i32::MAX);
            let sx = self.node_x[first_node + src];
            let sy = self.node_y[first_node + src];
            let s_local = local_id(sx, sy, x_min, y_min, w);
            if s_local < 0 {
                result[src * nu + src] = 0;
                continue;
            }
            dist[s_local as usize] = 0;
            let mut head = 0;
            let mut tail = 0;
            queue[tail] = s_local;
            tail += 1;
            while head < tail {
                let local = queue[head];
                head += 1;
                let n_cost = dist[local as usize] + STEP_COST;
                let mut m = out[local as usize];
                while m != 0 {
                    let n_local = local + cluster_edges::STEP[m.trailing_zeros() as usize];
                    if dist[n_local as usize] == i32::MAX {
                        dist[n_local as usize] = n_cost;
                        queue[tail] = n_local;
                        tail += 1;
                    }
                    m &= m - 1;
                }
            }
            for dst in 0..nu {
                if dst == src {
                    result[src * nu + src] = 0;
                    continue;
                }
                let dx = self.node_x[first_node + dst];
                let dy = self.node_y[first_node + dst];
                let d_local = local_id(dx, dy, x_min, y_min, w);
                if d_local < 0 {
                    continue;
                }
                let d = dist[d_local as usize];
                if d != i32::MAX {
                    result[src * nu + dst] = d;
                }
            }
        }
        result
    }

    fn build_boundary_edges(&mut self) {
        let mut a = Vec::with_capacity(self.raw_boundary_pairs.len());
        let mut b = Vec::with_capacity(self.raw_boundary_pairs.len());
        for pair in &self.raw_boundary_pairs {
            let (Some(&na), Some(&nb)) =
                (self.tile_to_node.get(&(pair[0] as i32)), self.tile_to_node.get(&(pair[1] as i32)))
            else {
                continue;
            };
            a.push(na);
            b.push(nb);
        }
        self.boundary_edge_count = a.len() as i32;
        self.boundary_a = a;
        self.boundary_b = b;
        let mut from = Vec::with_capacity(self.raw_escape_pairs.len());
        let mut to = Vec::with_capacity(self.raw_escape_pairs.len());
        for pair in &self.raw_escape_pairs {
            let (Some(&n_from), Some(&n_to)) =
                (self.tile_to_node.get(&(pair[0] as i32)), self.tile_to_node.get(&(pair[1] as i32)))
            else {
                continue;
            };
            from.push(n_from);
            to.push(n_to);
        }
        self.escape_edge_count = from.len() as i32;
        self.escape_from_node = from;
        self.escape_to_node = to;
    }

    fn build_transport_edges(&mut self) {
        let mut concrete: Vec<[i32; 3]> = Vec::new();
        let mut anywhere: Vec<[i32; 2]> = Vec::new();
        for (i, t) in self.transports.iter().enumerate() {
            if self.broken_entryless[i] {
                continue;
            }
            let entries = t.entries();
            if entries.is_empty() {
                let dest = t.destination_from(Point::of(0, 0));
                if !self.map.in_bounds(dest.x, dest.y) {
                    continue;
                }
                let Some(&dest_node) = self.tile_to_node.get(&abs_tile_id(dest.x, dest.y)) else {
                    continue;
                };
                anywhere.push([dest_node, i as i32]);
                continue;
            }
            for e in entries {
                if !self.map.in_bounds(e.x, e.y) {
                    continue;
                }
                let dest = t.destination_from(e);
                if !self.map.in_bounds(dest.x, dest.y) {
                    continue;
                }
                let (Some(&e_node), Some(&d_node)) = (
                    self.tile_to_node.get(&abs_tile_id(e.x, e.y)),
                    self.tile_to_node.get(&abs_tile_id(dest.x, dest.y)),
                ) else {
                    continue;
                };
                concrete.push([e_node, d_node, i as i32]);
            }
        }
        self.transport_from = concrete.iter().map(|e| e[0]).collect();
        self.transport_to = concrete.iter().map(|e| e[1]).collect();
        self.transport_idx = concrete.iter().map(|e| e[2]).collect();
        self.transport_edge_count = concrete.len() as i32;
        self.anywhere_dest_node = anywhere.iter().map(|e| e[0]).collect();
        self.anywhere_transport_idx = anywhere.iter().map(|e| e[1]).collect();
    }

    /// One cast source per teleport region, and each source's cast-entry nodes. A teleport lands where it lands
    /// wherever it is cast, so a route starting in the region casts from its start tile and a cast further on pays
    /// only where the start could not: a node of the region a route can reach from outside it (any node of a cluster
    /// holding a tile outside it, or the head of an arc from outside), a bank, where the pack changes, or a teleport
    /// landing.
    fn build_cast_sources(&mut self) {
        let mut regions: Vec<Option<TeleportRegion>> = Vec::new();
        self.anywhere_source = vec![0; self.anywhere_transport_idx.len()];
        for k in 0..self.anywhere_transport_idx.len() {
            let r = self.transports[self.anywhere_transport_idx[k] as usize].region();
            let s = match regions.iter().position(|x| *x == r) {
                Some(s) => s,
                None => {
                    regions.push(r);
                    regions.len() - 1
                }
            };
            self.anywhere_source[k] = s as i32;
        }
        self.source_region = regions;
        self.cast_entry_first = vec![0; self.source_region.len() + 1];
        let total = self.total_nodes as usize;
        let mut entries = Vec::new();
        for s in 0..self.source_region.len() {
            // Java's region is never null here: an anywhere transport is an entry-free one, which has its region.
            let r = self.source_region[s].expect("an entry-free transport's region");
            let inside: Vec<bool> = (0..total).map(|n| r.contains(self.node_x[n], self.node_y[n])).collect();
            let mut reached = vec![false; total];
            for c in 0..TOTAL_CLUSTERS {
                let first = self.cluster_first_node[c as usize] as usize;
                let last = self.cluster_first_node[c as usize + 1] as usize;
                if first < last && self.leaves_region(c, &r) {
                    reached[first..last].fill(true);
                }
            }
            for i in 0..self.boundary_edge_count as usize {
                reached[self.boundary_b[i] as usize] |= !inside[self.boundary_a[i] as usize];
                reached[self.boundary_a[i] as usize] |= !inside[self.boundary_b[i] as usize];
            }
            for i in 0..self.escape_edge_count as usize {
                reached[self.escape_to_node[i] as usize] |= !inside[self.escape_from_node[i] as usize];
            }
            for i in 0..self.transport_edge_count as usize {
                reached[self.transport_to[i] as usize] |= !inside[self.transport_from[i] as usize];
            }
            for &bank in &self.bank_nodes {
                reached[bank as usize] = true;
            }
            for &landing in &self.anywhere_dest_node {
                reached[landing as usize] = true;
            }
            for n in 0..total {
                if inside[n] && reached[n] {
                    entries.push(n as i32);
                }
            }
            self.cast_entry_first[s + 1] = entries.len() as i32;
        }
        self.cast_entry_nodes = entries;
    }

    fn leaves_region(&self, c: i32, r: &TeleportRegion) -> bool {
        let floor_end = (cluster_geometry::floor_of(c) + 1) * FLOOR_HEIGHT;
        let x1 = cluster_geometry::max_x(c).min(self.map.width());
        let y1 = cluster_geometry::max_y(c).min(floor_end);
        for y in cluster_geometry::min_y(c)..y1 {
            for x in cluster_geometry::min_x(c)..x1 {
                if !r.contains(x, y) {
                    return true;
                }
            }
        }
        false
    }

    fn into_graph(mut self) -> ClusterGraph {
        self.build_per_node_adjacency();
        let transport_price = self.transports.iter().map(|t| t.price().max(0)).collect();
        ClusterGraph {
            transports: Arc::clone(self.transports),
            transport_price,
            cluster_first_node: self.cluster_first_node,
            total_nodes: self.total_nodes,
            node_x: self.node_x,
            node_y: self.node_y,
            node_cluster: self.node_cluster,
            node_span_lo: self.node_span_lo,
            node_span_hi: self.node_span_hi,
            cluster_matrix: self.cluster_matrix,
            boundary_a: self.boundary_a,
            boundary_b: self.boundary_b,
            boundary_edge_count: self.boundary_edge_count,
            transport_from: self.transport_from,
            transport_to: self.transport_to,
            transport_idx: self.transport_idx,
            transport_edge_count: self.transport_edge_count,
            anywhere_dest_node: self.anywhere_dest_node,
            anywhere_transport_idx: self.anywhere_transport_idx,
            anywhere_source: self.anywhere_source,
            source_region: self.source_region,
            cast_entry_first: self.cast_entry_first,
            cast_entry_nodes: self.cast_entry_nodes,
            bank_nodes: self.bank_nodes,
            out_transports: self.out_transports,
            out_boundary: self.out_boundary,
            edge_tables: self.edge_tables,
        }
    }

    // Escape steps go one way, landing to neighbour.
    fn build_per_node_adjacency(&mut self) {
        let total = self.total_nodes as usize;
        let mut out_transports: Vec<Vec<i32>> = vec![Vec::new(); total];
        for i in 0..self.transport_edge_count as usize {
            let from = self.transport_from[i] as usize;
            out_transports[from].push(self.transport_idx[i]);
            out_transports[from].push(self.transport_to[i]);
        }
        let mut out_boundary: Vec<Vec<i32>> = vec![Vec::new(); total];
        for i in 0..self.boundary_edge_count as usize {
            let a = self.boundary_a[i];
            let b = self.boundary_b[i];
            out_boundary[a as usize].push(b);
            out_boundary[b as usize].push(a);
        }
        for i in 0..self.escape_edge_count as usize {
            out_boundary[self.escape_from_node[i] as usize].push(self.escape_to_node[i]);
        }
        self.out_transports = out_transports;
        self.out_boundary = out_boundary;
    }
}
