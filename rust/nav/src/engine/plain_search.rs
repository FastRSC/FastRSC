//! `PlainSearch`: one thread's query state over a [`PlainRouting`]: a forward half from source seeds and a backward
//! half from target seeds, each a Dijkstra over the whole graph. A route's cost is the least sum of the halves' labels
//! over the ranks both reach.
//!
//! A chain is a route as `[node, tag]` pairs in travel order, each tag the arc walked into its node: `TAG_SEED` at the
//! root, or the teleport's transport when the route opens with a cast from the start tile, rooted at the landing. A
//! cast source is never a link: a cast part way is the node cast from, then the landing tagged with the teleport. Of
//! equal routes, a chain meets at the lowest rank. Not thread-safe; reused query after query.

use std::sync::{Arc, Weak};

use fastrsc_game_data::geometry::Point;

use super::TAG_SEED;
use super::packed_cost::INF;
use super::plain_routing::{PlainMetric, PlainRouting};

pub struct PlainSearch {
    routing: Arc<PlainRouting>,
    pub forward: Half,
    pub backward: Half,
}

impl PlainSearch {
    pub fn new(routing: Arc<PlainRouting>) -> PlainSearch {
        PlainSearch { forward: Half::new(&routing, true), backward: Half::new(&routing, false), routing }
    }

    /// The forward half's cheapest route to a goal whose backward labels were kept: its reached ranks ascending, each
    /// one's cost to the goal and its `pred`. None when nothing meets.
    pub fn chain_to_labels(&self, ranks: &[i32], costs: &[i64], preds: &[i32]) -> Option<Vec<[i32; 2]>> {
        let mut best = INF;
        let mut at = -1;
        for (i, &r) in ranks.iter().enumerate() {
            let ru = r as usize;
            if self.forward.reached(r) && self.forward.dist[ru] != INF && self.forward.dist[ru] + costs[i] < best {
                best = self.forward.dist[ru] + costs[i];
                at = r;
            }
        }
        if at < 0 {
            return None;
        }
        Some(self.chain(at, &self.forward_edges(at), &self.labelled_edges(at, ranks, preds)))
    }

    /// The forward half's cheapest route to bank `bank`; none when it reaches none.
    pub fn chain_to_bank(&self, bank: i32) -> Option<Vec<[i32; 2]>> {
        let node = self.routing.graph.bank_node(bank);
        if !self.forward.reached(node) || self.forward.dist[node as usize] == INF {
            return None;
        }
        Some(self.chain(node, &self.forward_edges(node), &[]))
    }

    /// The cheapest route from bank `bank` to a goal kept as labels; neither half is touched.
    pub fn chain_from_bank(&self, bank: i32, ranks: &[i32], costs: &[i64], preds: &[i32]) -> Option<Vec<[i32; 2]>> {
        let node = self.routing.graph.bank_node(bank);
        let i = ranks.binary_search(&node).ok()?;
        if costs[i] == INF {
            return None;
        }
        Some(self.chain(node, &[], &self.labelled_edges(node, ranks, preds)))
    }

    /// `r`'s forward edges, from it back toward the seeds.
    fn forward_edges(&self, mut r: i32) -> Vec<i32> {
        let mut edges = Vec::new();
        while self.forward.pred[r as usize] >= 0 {
            edges.push(self.forward.pred[r as usize]);
            r = self.routing.tail(self.forward.pred[r as usize]);
        }
        edges
    }

    fn labelled_edges(&self, r: i32, ranks: &[i32], preds: &[i32]) -> Vec<i32> {
        let at = |rank: i32| ranks.binary_search(&rank).unwrap_or_else(|_| panic!("rank {rank} unlabelled"));
        let mut edges = Vec::new();
        let mut e = preds[at(r)];
        while e >= 0 {
            edges.push(e);
            e = preds[at(self.routing.tail(e))];
        }
        edges
    }

    fn chain(&self, meet: i32, up_edges: &[i32], down_edges: &[i32]) -> Vec<[i32; 2]> {
        let routing = &self.routing;
        let mut to = Vec::new();
        let mut tags = Vec::new();
        let start = match up_edges.last() {
            None => meet,
            Some(&e) => routing.tail(e),
        };
        for &e in up_edges.iter().rev() {
            to.push(routing.head(e));
            tags.push(routing.tag[routing.arc_of(e) as usize]);
        }
        for &e in down_edges {
            to.push(routing.tail(e));
            tags.push(routing.tag[routing.arc_of(e) as usize]);
        }
        let mut chain = Vec::with_capacity(to.len() + 1);
        let mut k = 0;
        if routing.is_source(start) {
            chain.push([to[0], tags[0]]);
            k = 1;
        } else {
            chain.push([start, TAG_SEED]);
        }
        while k < to.len() {
            if !routing.is_source(to[k]) {
                chain.push([to[k], tags[k]]);
            }
            k += 1;
        }
        chain
    }
}

/// One direction's Dijkstra: out-arcs from the seeds for a forward half, in-arcs back from them otherwise.
pub struct Half {
    routing: Arc<PlainRouting>,
    forward: bool,
    pub dist: Vec<i64>,
    pub pred: Vec<i32>,
    mark: Vec<i32>,
    stamp: i32,
    reached: Vec<i32>,
    size: usize,
    heap_key: Vec<i64>,
    heap_node: Vec<i32>,
    heap_size: usize,
    held_metric: Option<Weak<PlainMetric>>,
    held_source: Option<Point>,
}

impl Half {
    fn new(routing: &Arc<PlainRouting>, forward: bool) -> Half {
        let n = routing.node_count as usize;
        Half {
            routing: Arc::clone(routing),
            forward,
            dist: vec![0; n],
            pred: vec![0; n],
            mark: vec![0; n],
            stamp: 1,
            reached: vec![0; 256],
            size: 0,
            heap_key: vec![0; 256],
            heap_node: vec![0; 256],
            heap_size: 0,
            held_metric: None,
            held_source: None,
        }
    }

    pub fn reset(&mut self) {
        self.stamp += 1;
        if self.stamp == i32::MAX {
            self.mark.fill(0);
            self.stamp = 1;
        }
        self.size = 0;
        self.held_metric = None;
        self.held_source = None;
    }

    /// Seeds `node` at `cost`, the lower of two seeds on one node kept; true when this one is its label now.
    pub fn seed(&mut self, node: i32, cost: i64) -> bool {
        self.held_metric = None;
        self.held_source = None;
        let n = node as usize;
        if self.mark[n] == self.stamp {
            if cost < self.dist[n] {
                self.dist[n] = cost;
                self.pred[n] = -1;
                return true;
            }
            return false;
        }
        self.label(node, cost, -1);
        true
    }

    fn label(&mut self, node: i32, cost: i64, edge: i32) {
        let n = node as usize;
        self.mark[n] = self.stamp;
        self.dist[n] = cost;
        self.pred[n] = edge;
        if self.size == self.reached.len() {
            self.reached.resize(self.size * 2, 0);
        }
        self.reached[self.size] = node;
        self.size += 1;
    }

    /// Labels every rank the seeds reach under `m`.
    pub fn run(&mut self, m: &PlainMetric) {
        let routing = Arc::clone(&self.routing);
        let w = &m.weights;
        let (first, arcs, far, offset) = if self.forward {
            (&routing.out_first, &routing.out_arc, &routing.to, 0)
        } else {
            (&routing.in_first, &routing.in_arc, &routing.from, routing.arc_count)
        };
        self.heap_size = 0;
        for i in 0..self.size {
            let r = self.reached[i];
            self.push(self.dist[r as usize], r);
        }
        while self.heap_size > 0 {
            let d = self.heap_key[0];
            let u = self.heap_node[0] as usize;
            self.pop();
            if d > self.dist[u] {
                continue;
            }
            for k in first[u]..first[u + 1] {
                let a = arcs[k as usize];
                let wa = w[a as usize];
                if wa == INF {
                    continue;
                }
                let v = far[a as usize];
                let vu = v as usize;
                let c = d + wa;
                if self.mark[vu] != self.stamp {
                    self.label(v, c, offset + a);
                    self.push(c, v);
                } else if c < self.dist[vu] {
                    self.dist[vu] = c;
                    self.pred[vu] = offset + a;
                    self.push(c, v);
                } else if c == self.dist[vu] && wa > 0 && self.pred[vu] > offset + a {
                    // Of equal ways in, the lowest arc: a route is then a function of the weights alone, not of the
                    // order a search happened to relax them in, so two searches agree on it. Never over a free arc:
                    // two nodes could then each name the other.
                    self.pred[vu] = offset + a;
                }
            }
        }
        self.reached[..self.size].sort_unstable();
    }

    fn push(&mut self, key: i64, node: i32) {
        if self.heap_size == self.heap_key.len() {
            self.heap_key.resize(self.heap_size * 2, 0);
            self.heap_node.resize(self.heap_size * 2, 0);
        }
        let mut i = self.heap_size;
        self.heap_size += 1;
        while i > 0 {
            let parent = (i - 1) >> 1;
            if self.heap_key[parent] <= key {
                break;
            }
            self.heap_key[i] = self.heap_key[parent];
            self.heap_node[i] = self.heap_node[parent];
            i = parent;
        }
        self.heap_key[i] = key;
        self.heap_node[i] = node;
    }

    fn pop(&mut self) {
        self.heap_size -= 1;
        let key = self.heap_key[self.heap_size];
        let node = self.heap_node[self.heap_size];
        let mut i = 0;
        let half = self.heap_size >> 1;
        while i < half {
            let mut child = 2 * i + 1;
            if child + 1 < self.heap_size && self.heap_key[child + 1] < self.heap_key[child] {
                child += 1;
            }
            if self.heap_key[child] >= key {
                break;
            }
            self.heap_key[i] = self.heap_key[child];
            self.heap_node[i] = self.heap_node[child];
            i = child;
        }
        self.heap_key[i] = key;
        self.heap_node[i] = node;
    }

    /// Vouches that this half, as just run under `m`, was seeded from `source` alone. Holds `m` weakly.
    pub fn hold(&mut self, m: &Arc<PlainMetric>, source: Point) {
        self.held_metric = Some(Arc::downgrade(m));
        self.held_source = Some(source);
    }

    /// Whether the run [`Half::hold`] vouched for still stands: nothing has reset or seeded the half since.
    pub fn holds(&self, m: &Arc<PlainMetric>, source: Point) -> bool {
        self.held_metric.as_ref().is_some_and(|h| h.upgrade().is_some_and(|h| Arc::ptr_eq(&h, m)))
            && self.held_source == Some(source)
    }

    /// Whether the last run reached `rank`; its `dist` may still be `INF`.
    pub fn reached(&self, rank: i32) -> bool {
        self.mark[rank as usize] == self.stamp
    }

    /// How many ranks the last run reached.
    pub fn size(&self) -> usize {
        self.size
    }

    /// The `i`-th reached rank, ascending.
    pub fn rank_at(&self, i: usize) -> i32 {
        self.reached[i]
    }

    pub fn dist(&self, rank: i32) -> i64 {
        self.dist[rank as usize]
    }

    /// The edge that last improved `rank`'s label; negative at a seed and where none did.
    pub fn pred(&self, rank: i32) -> i32 {
        self.pred[rank as usize]
    }
}
