//! `PlainRouting`: the routing that searches the graph as it is: every input arc, Dijkstra from the seeds, a node's
//! rank its own number. Arcs are numbered intra-cluster (by cluster, every ordered pair of distinct nodes), boundary,
//! transport, regional teleport (source to landing), cast entry (node to source, weightless). An edge is an arc for a
//! forward half and `arc_count + arc` for a backward one, so that its [`PlainRouting::tail`] is the end toward the
//! seeds either way.
//!
//! Java's `Routing`, `Metric` and `Search` are interfaces whose one implementation in nav is this one (another comes
//! only from a caller's `NavCaches`, which nav has none of), so here they are these types themselves.

use std::sync::Arc;

use fastrsc_game_data::world::collision_map::CollisionMap;
use fastrsc_java::format::{Arg, format};

use super::cluster_geometry::TOTAL_CLUSTERS;
use super::cluster_graph::ClusterGraph;
use super::danger_field::DangerField;
use super::packed_cost::{self, INF};
use super::plain_search::PlainSearch;
use super::{STEP_COST, TAG_BOUNDARY, TAG_INTRA};

pub struct PlainRouting {
    pub graph: Arc<ClusterGraph>,
    pub node_count: i32,
    pub first_source: i32,
    pub arc_count: i32,
    pub from: Vec<i32>,
    pub to: Vec<i32>,
    /// Per arc, its `TAG_INTRA`, `TAG_BOUNDARY` or transport index.
    pub tag: Vec<i32>,
    pub intra_arcs: i32,
    pub boundary_end: i32,
    pub transport_end: i32,
    pub anywhere_end: i32,
    /// Per intra arc, its cluster and its cell of the cluster's matrix.
    pub intra_cluster: Vec<i32>,
    pub intra_cell: Vec<i32>,
    /// Per transport or teleport arc, its transport.
    pub transport_of: Vec<i32>,
    /// Out-arcs of each node: `out_arc[out_first[v]]` up to `out_arc[out_first[v + 1]]`, in arc order.
    pub out_first: Vec<i32>,
    pub out_arc: Vec<i32>,
    pub in_first: Vec<i32>,
    pub in_arc: Vec<i32>,
    bank_slots: Vec<i32>,
    bank_labels: Arc<Vec<i64>>,
}

impl PlainRouting {
    pub fn new(graph: Arc<ClusterGraph>) -> PlainRouting {
        let real = graph.total_nodes();
        let node_count = real + graph.cast_source_count();
        let first_source = real;
        let mut f = Vec::new();
        let mut t = Vec::new();
        let mut tags = Vec::new();
        let mut cluster = Vec::new();
        let mut cell = Vec::new();
        for c in 0..TOTAL_CLUSTERS {
            let first = graph.cluster_first_node(c);
            let k = graph.cluster_node_count(c);
            for i in 0..k {
                for j in 0..k {
                    if i != j {
                        f.push(first + i);
                        t.push(first + j);
                        tags.push(TAG_INTRA);
                        cluster.push(c);
                        cell.push(i * k + j);
                    }
                }
            }
        }
        let intra_arcs = f.len() as i32;
        for u in 0..real {
            for &v in graph.out_boundary(u) {
                if u != v {
                    f.push(u);
                    t.push(v);
                    tags.push(TAG_BOUNDARY);
                }
            }
        }
        let boundary_end = f.len() as i32;
        let mut transports = Vec::new();
        for u in 0..real {
            let ts = graph.out_transports(u);
            for i in (0..ts.len()).step_by(2) {
                if u != ts[i + 1] {
                    f.push(u);
                    t.push(ts[i + 1]);
                    tags.push(ts[i]);
                    transports.push(ts[i]);
                }
            }
        }
        let transport_end = f.len() as i32;
        for a in 0..graph.anywhere_count() {
            f.push(first_source + graph.anywhere_source(a));
            t.push(graph.anywhere_dest_node(a));
            tags.push(graph.anywhere_transport_idx(a));
            transports.push(graph.anywhere_transport_idx(a));
        }
        let anywhere_end = f.len() as i32;
        for s in 0..graph.cast_source_count() {
            for &v in graph.cast_entry_nodes(s) {
                f.push(v);
                t.push(first_source + s);
                tags.push(TAG_INTRA);
            }
        }
        let arc_count = f.len() as i32;
        let out = adjacency(&f, node_count, arc_count);
        let inn = adjacency(&t, node_count, arc_count);
        let banks = graph.bank_node_count();
        let mut bank_slots = vec![-1; node_count as usize];
        let mut rows = 0;
        for i in 0..banks {
            let n = graph.bank_node(i) as usize;
            if bank_slots[n] < 0 {
                bank_slots[n] = rows;
                rows += 1;
            }
        }
        // A search labels every node it reaches, the banks' own among them, so a bank's row holds only itself.
        let mut bank_labels = vec![INF; (rows * banks) as usize];
        for i in 0..banks {
            bank_labels[(bank_slots[graph.bank_node(i) as usize] * banks + i) as usize] = 0;
        }
        PlainRouting {
            graph,
            node_count,
            first_source,
            arc_count,
            from: f,
            to: t,
            tag: tags,
            intra_arcs,
            boundary_end,
            transport_end,
            anywhere_end,
            intra_cluster: cluster,
            intra_cell: cell,
            transport_of: transports,
            out_first: out.0,
            out_arc: out.1,
            in_first: inn.0,
            in_arc: inn.1,
            bank_slots,
            bank_labels: Arc::new(bank_labels),
        }
    }

    pub fn bank_labels(&self) -> &Arc<Vec<i64>> {
        &self.bank_labels
    }

    /// The arc behind edge `edge` of either half.
    pub fn arc_of(&self, edge: i32) -> i32 {
        if edge < self.arc_count { edge } else { edge - self.arc_count }
    }

    /// The end of edge `edge` away from its half's seeds.
    pub fn head(&self, edge: i32) -> i32 {
        if edge < self.arc_count { self.to[edge as usize] } else { self.from[(edge - self.arc_count) as usize] }
    }

    pub fn is_source(&self, node: i32) -> bool {
        node >= self.first_source
    }

    pub fn node_count(&self) -> i32 {
        self.node_count
    }

    /// The first cast source's node, one past the graph's last node.
    pub fn first_source(&self) -> i32 {
        self.first_source
    }

    pub fn rank_of(&self, node: i32) -> i32 {
        node
    }

    /// Per rank, its row in a metric's bank labels, -1 for a rank with none.
    pub fn bank_slots(&self) -> &[i32] {
        &self.bank_slots
    }

    /// The end of edge `edge`, a half's `pred`, that lies toward the seeds of that half.
    pub fn tail(&self, edge: i32) -> i32 {
        if edge < self.arc_count { self.from[edge as usize] } else { self.to[(edge - self.arc_count) as usize] }
    }

    /// The metric of the class that may use the transports `can_use` marks, at `t_costs`, under `danger`.
    pub fn customize(
        &self,
        map: &CollisionMap,
        danger: &DangerField,
        can_use: &[bool],
        t_costs: &[i32],
    ) -> PlainMetric {
        PlainMetric::new(self, map, danger, can_use, t_costs)
    }

    /// A new search, for one thread.
    pub fn search(self: &Arc<Self>) -> PlainSearch {
        PlainSearch::new(Arc::clone(self))
    }

    pub fn stats(&self) -> String {
        "plain search".to_owned()
    }

    pub fn describe(&self) -> String {
        format(
            "plain: %d nodes, %d arcs (intra=%d boundary=%d transport=%d teleport=%d cast-entry=%d)",
            &[
                Arg::Int(self.node_count),
                Arg::Int(self.arc_count),
                Arg::Int(self.intra_arcs),
                Arg::Int(self.boundary_end - self.intra_arcs),
                Arg::Int(self.transport_end - self.boundary_end),
                Arg::Int(self.anywhere_end - self.transport_end),
                Arg::Int(self.arc_count - self.anywhere_end),
            ],
        )
        .expect("a fixed format")
    }
}

fn adjacency(end: &[i32], node_count: i32, arc_count: i32) -> (Vec<i32>, Vec<i32>) {
    let mut first = vec![0; node_count as usize + 1];
    let mut arcs = vec![0; arc_count as usize];
    for a in 0..arc_count as usize {
        first[end[a] as usize + 1] += 1;
    }
    for v in 0..node_count as usize {
        first[v + 1] += first[v];
    }
    let mut fill = first.clone();
    for a in 0..arc_count as usize {
        let at = &mut fill[end[a] as usize];
        arcs[*at as usize] = a as i32;
        *at += 1;
    }
    (first, arcs)
}

/// `PlainMetric`: every arc of a [`PlainRouting`] weighed for one class, packed: `INF` for an unusable transport or an
/// unreachable cell. Immutable once built; safe for concurrent use.
pub struct PlainMetric {
    pub weights: Vec<i64>,
    bank_labels: Arc<Vec<i64>>,
}

impl PlainMetric {
    fn new(r: &PlainRouting, map: &CollisionMap, danger: &DangerField, can_use: &[bool], t_costs: &[i32]) -> Self {
        let graph = &r.graph;
        let mut weights = vec![0i64; r.arc_count as usize];
        for (a, weight) in weights.iter_mut().enumerate().take(r.intra_arcs as usize) {
            let c = r.intra_cluster[a];
            let cell = r.intra_cell[a] as usize;
            let w = danger.intra_matrix(map, graph, c)[cell];
            *weight =
                if w == i32::MAX { INF } else { packed_cost::pack(w, danger.intra_matrix_times(map, graph, c)[cell]) };
        }
        for w in &mut weights[r.intra_arcs as usize..r.boundary_end as usize] {
            *w = packed_cost::pack(STEP_COST, STEP_COST);
        }
        for a in r.boundary_end..r.anywhere_end {
            let t = r.transport_of[(a - r.boundary_end) as usize] as usize;
            weights[a as usize] = if can_use[t] {
                landing(graph, danger, t_costs[t] + graph.price(t as i32), t_costs[t], r.to[a as usize])
            } else {
                INF
            };
        }
        // Cast entries stay 0: they move nowhere.
        PlainMetric { weights, bank_labels: Arc::clone(&r.bank_labels) }
    }

    /// What a byte-budgeted store weighs this by.
    pub fn bytes(&self) -> i64 {
        16 + 8 * self.weights.len() as i64
    }

    /// The packed cost from each rank of a bank row to bank `i`, at `[slot * banks + i]`; `INF` where it does not
    /// reach. Shared: never write it.
    pub fn to_bank_labels(&self) -> &[i64] {
        &self.bank_labels
    }

    /// The cost from bank `i` to each rank of a bank row, laid out as [`PlainMetric::to_bank_labels`].
    pub fn from_bank_labels(&self) -> &[i64] {
        &self.bank_labels
    }
}

/// A hop's cost is its time; its price and the landing's danger charge are weight only.
fn landing(graph: &ClusterGraph, danger: &DangerField, weight: i32, time: i32, node: i32) -> i64 {
    packed_cost::pack(weight + danger.penalty_at(graph.node_x(node), graph.node_y(node)), time)
}
