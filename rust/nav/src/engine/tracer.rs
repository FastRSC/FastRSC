//! `Tracer`: a route's steps laid out as the tiles a plain walk through them crosses, for drawing. Every stretch
//! between two steps lies in one cluster, so each is a breadth-first search over that cluster's
//! [`ClusterEdges`](super::cluster_edges::ClusterEdges); no leg plane is read, so drawing builds nothing the planner
//! keeps. No danger is charged: the route's seams, hops and stops are the engine's choice, and between them this
//! draws the shortest walk. A stretch the search cannot make is drawn straight and marked a jump. Each unbroken run
//! is pulled straight as the walker pulls its own path ([`window_search::pulled`]). One per trace: it holds the
//! search's scratch.

use fastrsc_game_data::geometry::{Area, Point, Rect};
use fastrsc_game_data::world::collision_map::{CollisionMap, WIDTH};

use super::cluster_edges::{self, FEASIBLE_MASK};
use super::cluster_geometry::{self, CLUSTER_SIZE};
use super::cluster_graph::ClusterGraph;
use crate::planner_types::DangerCharge;
use crate::route::{Route, Step};
use crate::traced_route::TracedRoute;
use crate::walk::step_view::{self, OfMap};
use crate::walk::window_search;

/// The most tiles one trace lays out; a longer route is cut short.
const MAX_TILES: usize = 20_000;

/// The longest line a run is pulled straight across: past the walker's own window, and bounded.
const PULL_REACH: i32 = 64;

const CS: i32 = CLUSTER_SIZE;
const CELLS: usize = (CS * CS) as usize;
const CARDINALS: [usize; 4] = [1, 3, 5, 7];

pub(crate) struct Tracer<'e> {
    map: &'e CollisionMap,
    graph: &'e ClusterGraph,
    plain: OfMap<'e>,

    parent: Vec<i32>,
    seen: Vec<i32>,
    goal: Vec<i32>,
    queue: Vec<i32>,
    /// Per goal cell of a seam, the far-side tile its crossing step lands on.
    across: Vec<i32>,

    generation: i32,

    xs: Vec<i32>,
    ys: Vec<i32>,
    jump: Vec<bool>,
    x: i32,
    y: i32,
}

impl<'e> Tracer<'e> {
    pub(crate) fn new(map: &'e CollisionMap, graph: &'e ClusterGraph) -> Tracer<'e> {
        Tracer {
            map,
            graph,
            plain: step_view::of_map(map, DangerCharge::NONE),
            parent: vec![0; CELLS],
            seen: vec![0; CELLS],
            goal: vec![0; CELLS],
            queue: vec![0; CELLS],
            across: vec![0; CELLS],
            generation: 0,
            xs: Vec::with_capacity(256),
            ys: Vec::with_capacity(256),
            jump: Vec::with_capacity(256),
            x: 0,
            y: 0,
        }
    }

    /// The trace of `route` from `from`, its runs pulled straight only when `pull`.
    pub(crate) fn trace(mut self, from: Point, route: &Route<'_>, pull: bool) -> TracedRoute {
        self.x = from.x;
        self.y = from.y;
        self.add(self.x, self.y, false);
        for step in &route.steps {
            if self.xs.len() >= MAX_TILES {
                break;
            }
            match step {
                Step::Cross { span, .. } => self.cross(*span),
                Step::Hop { entry, landing, .. } => {
                    self.walk_to(*entry);
                    self.x = landing.x;
                    self.y = landing.y;
                    self.add(self.x, self.y, true);
                }
                Step::BankStop { bank, .. } => self.walk_to(*bank),
                Step::Arrive { target, .. } => self.walk_into(target),
            }
        }
        if pull { self.pulled_straight() } else { TracedRoute { xs: self.xs, ys: self.ys, jump: self.jump } }
    }

    fn pulled_straight(&self) -> TracedRoute {
        let size = self.xs.len();
        let mut ox = Vec::with_capacity(size);
        let mut oy = Vec::with_capacity(size);
        let mut oj = Vec::with_capacity(size);
        let mut start = 0;
        while start < size {
            let mut end = start + 1;
            while end < size && !self.jump[end] {
                end += 1;
            }
            let run: Vec<Point> = (start..end).map(|i| Point::of(self.xs[i], self.ys[i])).collect();
            let last = run[run.len() - 1];
            let walked = window_search::pulled(run, &self.plain, Rect::of_points(last, last), false, PULL_REACH);
            for (i, p) in walked.iter().enumerate() {
                ox.push(p.x);
                oy.push(p.y);
                oj.push(i == 0 && self.jump[start]);
            }
            start = end;
        }
        TracedRoute { xs: ox, ys: oy, jump: oj }
    }

    /// To a tile one cardinal step from `span`, the far side's entrance, and the step onto it.
    fn cross(&mut self, span: Rect) {
        if span.contains(self.x, self.y) {
            return;
        }
        let cluster = cluster_geometry::cluster_of(self.x, self.y);
        let x_min = cluster_geometry::min_x(cluster);
        let y_min = cluster_geometry::min_y(cluster);
        let stamp = self.next_generation();
        let mut any = false;
        for fy in span.min_y..=span.max_y {
            for fx in span.min_x..=span.max_x {
                for d in CARDINALS {
                    let nx = fx - cluster_edges::DX[d];
                    let ny = fy - cluster_edges::DY[d];
                    let l = local(nx, ny, x_min, y_min);
                    if l >= 0 && cluster_edges::can_step(self.map, nx, ny, fx, fy) {
                        self.goal[l as usize] = stamp;
                        self.across[l as usize] = fy * WIDTH + fx;
                        any = true;
                    }
                }
            }
        }
        let end = if any { self.search(cluster, x_min, y_min, stamp) } else { -1 };
        if end < 0 {
            self.straight_to((span.min_x + span.max_x) / 2, (span.min_y + span.max_y) / 2);
            return;
        }
        self.x = self.across[end as usize] % WIDTH;
        self.y = self.across[end as usize] / WIDTH;
        self.add(self.x, self.y, false);
    }

    fn walk_to(&mut self, p: Point) {
        if p.x == self.x && p.y == self.y {
            return;
        }
        let cluster = cluster_geometry::cluster_of(self.x, self.y);
        let x_min = cluster_geometry::min_x(cluster);
        let y_min = cluster_geometry::min_y(cluster);
        let l = local(p.x, p.y, x_min, y_min);
        let stamp = self.next_generation();
        if l < 0 {
            self.straight_to(p.x, p.y);
            return;
        }
        self.goal[l as usize] = stamp;
        if self.search(cluster, x_min, y_min, stamp) < 0 {
            self.straight_to(p.x, p.y);
        }
    }

    fn walk_into(&mut self, area: &Area) {
        if area.contains(self.x, self.y) {
            return;
        }
        let cluster = cluster_geometry::cluster_of(self.x, self.y);
        let x_min = cluster_geometry::min_x(cluster);
        let y_min = cluster_geometry::min_y(cluster);
        let stamp = self.next_generation();
        let mut any = false;
        let x0 = area.min_x().max(x_min);
        let x1 = area.max_x().min(x_min + CS - 1);
        let y0 = area.min_y().max(y_min);
        let y1 = area.max_y().min(y_min + CS - 1);
        for gy in y0..=y1 {
            for gx in x0..=x1 {
                if area.contains(gx, gy) {
                    self.goal[local(gx, gy, x_min, y_min) as usize] = stamp;
                    any = true;
                }
            }
        }
        if !any || self.search(cluster, x_min, y_min, stamp) < 0 {
            self.straight_to((area.min_x() + area.max_x()) / 2, (area.min_y() + area.max_y()) / 2);
        }
    }

    /// Breadth-first from the walk's tile to the nearest cell marked `stamp` in `goal`, appending the way and ending
    /// the walk there: the cell's local index, or -1, with nothing appended, when the cluster holds no way to one.
    fn search(&mut self, cluster: i32, x_min: i32, y_min: i32, stamp: i32) -> i32 {
        let start = local(self.x, self.y, x_min, y_min);
        if start < 0 {
            return -1;
        }
        let graph = self.graph;
        let out = &graph.edges(self.map, cluster).out;
        let visit = self.next_generation();
        let mut head = 0usize;
        let mut tail = 0usize;
        self.seen[start as usize] = visit;
        self.parent[start as usize] = -1;
        self.queue[tail] = start;
        tail += 1;
        let mut found = -1;
        while head < tail {
            let cell = self.queue[head];
            head += 1;
            if self.goal[cell as usize] == stamp {
                found = cell;
                break;
            }
            let mut feasible = out[cell as usize] & FEASIBLE_MASK;
            while feasible != 0 {
                let d = feasible.trailing_zeros() as usize;
                feasible &= feasible - 1;
                let next = cell + cluster_edges::STEP[d];
                if self.seen[next as usize] != visit {
                    self.seen[next as usize] = visit;
                    self.parent[next as usize] = cell;
                    self.queue[tail] = next;
                    tail += 1;
                }
            }
        }
        if found < 0 {
            return -1;
        }
        let mut n = 0usize;
        let mut c = found;
        while c != start {
            self.queue[n] = c;
            n += 1;
            c = self.parent[c as usize];
        }
        for i in (0..n).rev() {
            let q = self.queue[i];
            self.add(x_min + q % CS, y_min + q / CS, false);
        }
        self.x = x_min + found % CS;
        self.y = y_min + found / CS;
        found
    }

    fn straight_to(&mut self, tx: i32, ty: i32) {
        self.x = tx;
        self.y = ty;
        self.add(tx, ty, true);
    }

    fn add(&mut self, ax: i32, ay: i32, is_jump: bool) {
        self.xs.push(ax);
        self.ys.push(ay);
        self.jump.push(is_jump);
    }

    /// One counter stamps both `goal` and `seen`, so neither can read the other's marks as its own.
    fn next_generation(&mut self) -> i32 {
        self.generation += 1;
        self.generation
    }
}

fn local(tx: i32, ty: i32, x_min: i32, y_min: i32) -> i32 {
    let lx = tx - x_min;
    let ly = ty - y_min;
    if lx < 0 || ly < 0 || lx >= CS || ly >= CS { -1 } else { ly * CS + lx }
}
