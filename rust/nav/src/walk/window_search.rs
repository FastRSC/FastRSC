//! `WindowSearch`: a bounded A* over a [`StepView`] from the walker's tile into a target rectangle.
//!
//! Every legal step, cardinal or diagonal, costs [`STEP_COST`], since the server moves a player one tile a tick in any
//! direction; the view's [`StepView::extra`] is added for each tile entered. The search covers only a window
//! ([`window`]), and is guided by an exact heuristic: the static step count to the target over that window.
//!
//! Of equally cheap walks, the one of fewest steps, then onto fewest of the view's [`StepView::exposed`] tiles wins,
//! then one whose first step keeps the caller's [`Momentum`]. A window with no exposed tile skips those counts, and of
//! equally cheap walks takes one that keeps the momentum, then the one that marches deepest.
//!
//! Not thread-safe: an instance caches the heuristic of its last window and target.
//!
//! <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/WalkingQueue.java#L79>

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::world::collision_map::{CollisionMap, WIDTH};
use fastrsc_java::number;

use crate::engine::cluster_geometry::{self, CLUSTER_SIZE};
use crate::walk::step_view::StepView;

/// One step's cost in deci-ticks: a tick, whatever its direction.
pub const STEP_COST: i32 = 10;

/// What a tile a body stands on costs when bodies are not walls: enough that any way round wins, so only a sealed way
/// is priced through.
pub const OCCUPIED_COST: i32 = 1000;

pub const MAX_WINDOW: i32 = 9 * CLUSTER_SIZE * CLUSTER_SIZE;

/// Tiles of slack [`local_radius`] adds to the goal's distance, room to detour.
pub const LOCAL_PAD: i32 = 16;

pub const LOCAL_RADIUS_MIN: i32 = 24;
pub const LOCAL_RADIUS_MAX: i32 = 48;

/// Half-side, in tiles, of the square a walk with no corridor is searched over: the Chebyshev distance from `from` to
/// `goal` plus [`LOCAL_PAD`], held within [`LOCAL_RADIUS_MIN`] and [`LOCAL_RADIUS_MAX`]; -1 when the goal is further
/// away than [`LOCAL_RADIUS_MAX`].
pub fn local_radius(from: Point, goal: Point) -> i32 {
    let d = Point::chebyshev(from.x, from.y, goal.x, goal.y);
    if d + LOCAL_PAD > LOCAL_RADIUS_MAX {
        return if d <= LOCAL_RADIUS_MAX { LOCAL_RADIUS_MAX } else { -1 };
    }
    LOCAL_RADIUS_MIN.max(d + LOCAL_PAD)
}

/// The tiles a walk from `pos` into `target` is searched over, or none when they would outnumber nine clusters: the
/// clusters of `pos` and the target, widened to the clusters `corridor`'s corners lie in or, without a corridor, to
/// the [`local_radius`] square round `pos` when the target is near enough to have one.
pub fn window(map: &CollisionMap, pos: Point, target: Rect, corridor: Option<Rect>) -> Option<Rect> {
    let c1 = cluster_geometry::cluster_of(pos.x, pos.y);
    let c2 = cluster_geometry::cluster_of(target.min_x.clamp(0, WIDTH - 1), target.min_y);
    let w1 = cluster_bounds(c1);
    let w2 = cluster_bounds(c2);
    let mut x_min = w1.min_x.min(w2.min_x);
    let mut x_max = w1.max_x.max(w2.max_x);
    let mut y_min = w1.min_y.min(w2.min_y);
    let mut y_max = w1.max_y.max(w2.max_y);
    if let Some(corridor) = corridor {
        let lo = cluster_bounds(cluster_geometry::cluster_of(corridor.min_x, corridor.min_y));
        let hi = cluster_bounds(cluster_geometry::cluster_of(corridor.max_x, corridor.max_y));
        x_min = x_min.min(lo.min_x);
        x_max = x_max.max(hi.max_x);
        y_min = y_min.min(lo.min_y);
        y_max = y_max.max(hi.max_y);
    } else {
        let far = if Point::chebyshev(pos.x, pos.y, target.min_x, target.min_y)
            >= Point::chebyshev(pos.x, pos.y, target.max_x, target.max_y)
        {
            Point::of(target.min_x, target.min_y)
        } else {
            Point::of(target.max_x, target.max_y)
        };
        let r = local_radius(pos, far);
        if r > 0 {
            x_min = 0.max(x_min.min(pos.x - r));
            x_max = (WIDTH - 1).min(x_max.max(pos.x + r));
            y_min = 0.max(y_min.min(pos.y - r));
            y_max = (map.height() - 1).min(y_max.max(pos.y + r));
        }
    }
    let width = x_max - x_min + 1;
    let height = y_max - y_min + 1;
    if width <= 0 || height <= 0 || width as i64 * height as i64 > MAX_WINDOW as i64 {
        return None;
    }
    Some(Rect { min_x: x_min, min_y: y_min, max_x: x_max, max_y: y_max })
}

pub fn cluster_bounds(cluster: i32) -> Rect {
    Rect {
        min_x: cluster_geometry::min_x(cluster),
        min_y: cluster_geometry::min_y(cluster),
        max_x: cluster_geometry::max_x(cluster) - 1,
        max_y: cluster_geometry::max_y(cluster) - 1,
    }
}

/// The direction of a walk's first step, each component -1, 0 or 1, or [`Momentum::NONE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Momentum {
    pub dx: i32,
    pub dy: i32,
}

impl Momentum {
    pub const NONE: Momentum = Momentum { dx: i32::MIN, dy: i32::MIN };

    pub fn of(from: Point, to: Point) -> Momentum {
        Momentum { dx: (to.x - from.x).signum(), dy: (to.y - from.y).signum() }
    }
}

pub struct WindowSearch<'m> {
    map: &'m CollisionMap,
    h_field: Option<Vec<i32>>,
    h_x_min: i32,
    h_y_min: i32,
    h_width: i32,
    h_height: i32,
    h_target: Option<Rect>,
}

const NODE_MASK: i32 = 0x7FFFFF;

const STEPS_MASK: i32 = 0xFFF;

const EXPOSED_MASK: i32 = 0x7FF;

const EXPOSED_NODE_MASK: i32 = 0xFFFF;

/// `a >>> 1` of a Java int.
fn ushr1(a: i32) -> i32 {
    ((a as u32) >> 1) as i32
}

/// `(int) (key >>> n)` of a Java long.
fn key_bits(key: i64, n: u32) -> i32 {
    ((key as u64) >> n) as i32
}

impl<'m> WindowSearch<'m> {
    pub fn new(map: &'m CollisionMap) -> WindowSearch<'m> {
        WindowSearch { map, h_field: None, h_x_min: 0, h_y_min: 0, h_width: 0, h_height: 0, h_target: None }
    }

    /// The walk from `pos` into `target`, starting on `pos`; none when the window is too large or holds no way in.
    /// `corridor` widens the window ([`window`]). `onward` adds a target tile's Chebyshev steps to it, so a seam is
    /// crossed where the way on is cheapest. With `occupancy_hard` an occupied tile is a wall, else it costs
    /// [`OCCUPIED_COST`]; a target tile is never occupied. The walk is [`pulled`] straight.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        view: &dyn StepView,
        pos: Point,
        target: Rect,
        corridor: Option<Rect>,
        onward: Option<Rect>,
        occupancy_hard: bool,
        momentum: Momentum,
    ) -> Option<Vec<Point>> {
        let bx = window(self.map, pos, target, corridor)?;
        let x_min = bx.min_x;
        let y_min = bx.min_y;
        let x_max = bx.max_x;
        let y_max = bx.max_y;
        let width = x_max - x_min + 1;
        let height = y_max - y_min + 1;
        self.ensure_h_field(target, x_min, y_min, width, height);
        let n = (width * height) as usize;
        let start = ((pos.y - y_min) * width + (pos.x - x_min)) as usize;
        let fallback: Vec<i32>;
        let h: &[i32] = {
            let field = self.h_field.as_deref().expect("filled above");
            if field[start] == i32::MAX {
                // The view may open what the static map has closed (a door standing open): fall back to a Chebyshev
                // bound, which stays admissible.
                let mut f = vec![0; n];
                for (i, v) in f.iter_mut().enumerate() {
                    let hx = x_min + i as i32 % width;
                    let hy = y_min + i as i32 / width;
                    let tx = hx.clamp(target.min_x, target.max_x);
                    let ty = hy.clamp(target.min_y, target.max_y);
                    *v = STEP_COST * (hx - tx).abs().max((hy - ty).abs());
                }
                fallback = f;
                &fallback
            } else {
                &field[..n]
            }
        };
        // dist holds (cost << 1) | turned: the momentum bit orders only walks of equal cost, steps and exposure.
        let mut dist = vec![i32::MAX; n];
        let exposure = view.exposes_any(bx);
        let mut exposed: Vec<i32> = Vec::new();
        let mut steps: Vec<i32> = Vec::new();
        if exposure {
            exposed = vec![i32::MAX; n];
            exposed[start] = 0;
            steps = vec![i32::MAX; n];
            steps[start] = 0;
        }
        let mut parent = vec![-1i32; n];
        dist[start] = 0;
        let mut heap: Vec<i64> = vec![0; 1024];
        let mut heap_size = 0usize;
        heap[heap_size] = if exposure {
            pack_exposed(h[start], h[start] / STEP_COST, 0, 0, start as i32)
        } else {
            pack_tie(h[start], 0, 0, start as i32)
        };
        heap_size += 1;
        let mut found: i32 = -1;
        let mut best_arrival = i32::MAX;
        let mut best_steps = i32::MAX;
        let mut best_exposed = i32::MAX;
        while heap_size > 0 {
            let top = heap[0];
            let cur = (top & (if exposure { EXPOSED_NODE_MASK } else { NODE_MASK }) as i64) as usize;
            let f = key_bits(top, 40);
            let f_steps = if exposure { key_bits(top, 28) & STEPS_MASK } else { 0 };
            let seen = if exposure { key_bits(top, 17) & EXPOSED_MASK } else { 0 };
            if if exposure {
                !before(f, f_steps, seen, 0, ushr1(best_arrival), best_steps, best_exposed, best_arrival & 1)
            } else {
                (f << 1) >= best_arrival
            } {
                break;
            }
            heap_size -= 1;
            if heap_size > 0 {
                heap[0] = heap[heap_size];
                sift_down(&mut heap, heap_size, 0);
            }
            let stale = if exposure {
                before(
                    ushr1(dist[cur]),
                    steps[cur].min(STEPS_MASK),
                    exposed[cur].min(EXPOSED_MASK),
                    0,
                    f - h[cur],
                    f_steps - h[cur] / STEP_COST,
                    seen,
                    0,
                )
            } else {
                f - h[cur] > ushr1(dist[cur])
            };
            if stale {
                continue;
            }
            let cx = x_min + cur as i32 % width;
            let cy = y_min + cur as i32 / width;
            if target.contains(cx, cy) {
                let to_go = cost_to_go(cx, cy, onward);
                let arrival = ((ushr1(dist[cur]) + to_go) << 1) | (dist[cur] & 1);
                let arrival_steps = if exposure { steps[cur] + to_go / STEP_COST } else { 0 };
                let arrival_exposed = if exposure { exposed[cur] } else { 0 };
                if if exposure {
                    before(
                        ushr1(arrival),
                        arrival_steps,
                        arrival_exposed,
                        arrival & 1,
                        ushr1(best_arrival),
                        best_steps,
                        best_exposed,
                        best_arrival & 1,
                    )
                } else {
                    arrival < best_arrival
                } {
                    best_arrival = arrival;
                    best_steps = arrival_steps;
                    best_exposed = arrival_exposed;
                    found = cur as i32;
                }
                if onward.is_none() {
                    break;
                }
                // With a way on to price, the crossing may be cheaper further along the span: walk on.
            }
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if nx < x_min || ny < y_min || nx > x_max || ny > y_max {
                        continue;
                    }
                    let n_idx = ((ny - y_min) * width + (nx - x_min)) as usize;
                    let occupied = view.occupied(nx, ny) && !target.contains(nx, ny);
                    if occupied && occupancy_hard {
                        continue;
                    }
                    let occupancy_cost = if occupied { OCCUPIED_COST } else { 0 };
                    if !view.can_step(cx, cy, nx, ny) {
                        continue;
                    }
                    if h[n_idx] == i32::MAX {
                        continue;
                    }
                    let nd = ushr1(dist[cur]) + STEP_COST + occupancy_cost + view.extra(nx, ny);
                    let n_turned = if cur == start {
                        if momentum.dx != i32::MIN && (dx != momentum.dx || dy != momentum.dy) { 1 } else { 0 }
                    } else {
                        dist[cur] & 1
                    };
                    let n_key = (nd << 1) | n_turned;
                    if exposure {
                        let n_exposed = exposed[cur] + if view.exposed(nx, ny) { 1 } else { 0 };
                        let n_steps = steps[cur] + 1;
                        if before(
                            nd,
                            n_steps,
                            n_exposed,
                            n_turned,
                            ushr1(dist[n_idx]),
                            steps[n_idx],
                            exposed[n_idx],
                            dist[n_idx] & 1,
                        ) {
                            dist[n_idx] = n_key;
                            steps[n_idx] = n_steps;
                            exposed[n_idx] = n_exposed;
                            parent[n_idx] = cur as i32;
                            if heap_size >= heap.len() {
                                heap.resize(heap.len() * 2, 0);
                            }
                            heap[heap_size] = pack_exposed(
                                nd + h[n_idx],
                                n_steps + h[n_idx] / STEP_COST,
                                n_exposed,
                                n_turned,
                                n_idx as i32,
                            );
                            heap_size += 1;
                            sift_up(&mut heap, heap_size - 1);
                        }
                    } else if n_key < dist[n_idx] {
                        dist[n_idx] = n_key;
                        parent[n_idx] = cur as i32;
                        if heap_size >= heap.len() {
                            heap.resize(heap.len() * 2, 0);
                        }
                        heap[heap_size] = pack_tie(nd + h[n_idx], n_turned, nd, n_idx as i32);
                        heap_size += 1;
                        sift_up(&mut heap, heap_size - 1);
                    }
                }
            }
        }
        if found < 0 {
            return None;
        }
        let mut path = Vec::new();
        let mut cur = found;
        while cur >= 0 {
            path.push(Point::of(x_min + cur % width, y_min + cur / width));
            cur = parent[cur as usize];
        }
        path.reverse();
        Some(pulled_exposure(path, view, target, occupancy_hard, i32::MAX, exposure))
    }

    fn ensure_h_field(&mut self, target: Rect, x_min: i32, y_min: i32, width: i32, height: i32) {
        if self.h_field.is_some()
            && self.h_x_min == x_min
            && self.h_y_min == y_min
            && self.h_width == width
            && self.h_height == height
            && Some(target) == self.h_target
        {
            return;
        }
        let n = (width * height) as usize;
        // Kept and refilled while it is big enough: a walker's window moves every step.
        let mut h = match self.h_field.take() {
            Some(h) if h.len() >= n => h,
            _ => vec![0; n],
        };
        h[..n].fill(i32::MAX);
        // Every step costs the same, so a breadth-first flood settles each tile on first discovery.
        let mut queue = vec![0usize; n];
        let mut head = 0;
        let mut tail = 0;
        let x_max = x_min + width - 1;
        let y_max = y_min + height - 1;
        for ty in target.min_y.max(y_min)..=target.max_y.min(y_max) {
            for tx in target.min_x.max(x_min)..=target.max_x.min(x_max) {
                let idx = ((ty - y_min) * width + (tx - x_min)) as usize;
                h[idx] = 0;
                queue[tail] = idx;
                tail += 1;
            }
        }
        while head < tail {
            let cur = queue[head];
            head += 1;
            let cx = x_min + cur as i32 % width;
            let cy = y_min + cur as i32 / width;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if nx < x_min || ny < y_min || nx > x_max || ny > y_max {
                        continue;
                    }
                    // Toward the target, as a walker steps: a one-way wall counts the right way round.
                    if !self.map.can_step(nx, ny, cx, cy) {
                        continue;
                    }
                    let n_idx = ((ny - y_min) * width + (nx - x_min)) as usize;
                    if h[n_idx] == i32::MAX {
                        h[n_idx] = h[cur] + STEP_COST;
                        queue[tail] = n_idx;
                        tail += 1;
                    }
                }
            }
        }
        self.h_field = Some(h);
        self.h_x_min = x_min;
        self.h_y_min = y_min;
        self.h_width = width;
        self.h_height = height;
        self.h_target = Some(target);
    }
}

/// `path` with each stretch replaced by the straight line to the furthest later tile whose line is legal in `view`
/// and costs no more than the path's own way there, so the result is never longer or dearer. Still one tile per step;
/// no line spans more than `reach` tiles of the path.
pub fn pulled(path: Vec<Point>, view: &dyn StepView, target: Rect, occupancy_hard: bool, reach: i32) -> Vec<Point> {
    pulled_exposure(path, view, target, occupancy_hard, reach, false)
}

/// [`pulled`], and with `exposure` no line onto more [`StepView::exposed`] tiles than its stretch.
fn pulled_exposure(
    path: Vec<Point>,
    view: &dyn StepView,
    target: Rect,
    occupancy_hard: bool,
    reach: i32,
    exposure: bool,
) -> Vec<Point> {
    let n = path.len();
    if n < 3 {
        return path;
    }
    let mut own = vec![0i32; n];
    let mut own_exposed = if exposure { Some(vec![0i32; n]) } else { None };
    for k in 1..n {
        let p = path[k];
        own[k] = own[k - 1] + STEP_COST + charge(view, target, p);
        if let Some(oe) = own_exposed.as_mut() {
            oe[k] = oe[k - 1] + if view.exposed(p.x, p.y) { 1 } else { 0 };
        }
    }
    let mut out = Vec::with_capacity(n);
    out.push(path[0]);
    let mut i = 0usize;
    while i < n - 1 {
        let from = path[i];
        // Furthest first: a nearer line can hit a wall that a longer one clears.
        let mut end = i + 1;
        let mut found: Option<Vec<Point>> = None;
        let mut j = (n as i64 - 1).min(i as i64 + reach as i64) as usize;
        while j > i + 1 {
            if let Some(straight) = line(from, path[j], view, target, occupancy_hard) {
                let mut cost = 0;
                let mut onto = 0;
                for p in &straight {
                    cost += STEP_COST + charge(view, target, *p);
                    if own_exposed.is_some() && view.exposed(p.x, p.y) {
                        onto += 1;
                    }
                }
                let stretch_exposed = own_exposed.as_ref().map_or(0, |oe| oe[j] - oe[i]);
                if !before(own[j] - own[i], (j - i) as i32, stretch_exposed, 0, cost, straight.len() as i32, onto, 0) {
                    end = j;
                    found = Some(straight);
                    break;
                }
            }
            j -= 1;
        }
        match found {
            None => out.push(path[i + 1]),
            Some(straight) => out.extend(straight),
        }
        i = end;
    }
    out
}

fn charge(view: &dyn StepView, target: Rect, p: Point) -> i32 {
    let occupied = view.occupied(p.x, p.y) && !target.contains(p.x, p.y);
    view.extra(p.x, p.y) + if occupied { OCCUPIED_COST } else { 0 }
}

/// The tiles of the straight line from `a` (excluded) to `b`, one step apart; none when a step is illegal in `view`,
/// or, with `occupancy_hard`, a tile off the target is occupied.
pub fn line(a: Point, b: Point, view: &dyn StepView, target: Rect, occupancy_hard: bool) -> Option<Vec<Point>> {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let steps = dx.abs().max(dy.abs());
    let mut out = Vec::with_capacity(steps as usize);
    let mut px = a.x;
    let mut py = a.y;
    for k in 1..=steps {
        let x = a.x + number::round(dx as f64 * k as f64 / steps as f64) as i32;
        let y = a.y + number::round(dy as f64 * k as f64 / steps as f64) as i32;
        if !view.can_step(px, py, x, y) {
            return None;
        }
        if occupancy_hard && view.occupied(x, y) && !target.contains(x, y) {
            return None;
        }
        out.push(Point::of(x, y));
        px = x;
        py = y;
    }
    Some(out)
}

fn cost_to_go(x: i32, y: i32, onward: Option<Rect>) -> i32 {
    let Some(onward) = onward else {
        return 0;
    };
    let ox = x.clamp(onward.min_x, onward.max_x);
    let oy = y.clamp(onward.min_y, onward.max_y);
    STEP_COST * (x - ox).abs().max((y - oy).abs())
}

/// Heap key: f, then the momentum bit, then inverted g, then the node, so of equal f an unturned walk pops first, then
/// the deepest. The node takes 23 bits, enough for [`MAX_WINDOW`].
fn pack_tie(f: i32, turned: i32, g: i32, id: i32) -> i64 {
    ((f as i64) << 40) | ((turned as i64) << 39) | (((0xFFFF - g.min(0xFFFF)) as i64) << 23) | (id & NODE_MASK) as i64
}

/// Whether cost, steps, exposure and tie `a` come strictly before `b`, in that order.
#[allow(clippy::too_many_arguments)]
fn before(
    a_cost: i32,
    a_steps: i32,
    a_exposed: i32,
    a_tie: i32,
    b_cost: i32,
    b_steps: i32,
    b_exposed: i32,
    b_tie: i32,
) -> bool {
    if a_cost != b_cost {
        return a_cost < b_cost;
    }
    if a_steps != b_steps {
        return a_steps < b_steps;
    }
    if a_exposed != b_exposed {
        return a_exposed < b_exposed;
    }
    a_tie < b_tie
}

/// Heap key where exposure counts: f, then the steps f counts (held at [`STEPS_MASK`]), then the exposed tiles walked
/// onto (held at [`EXPOSED_MASK`]), then the momentum bit, then the node in 16 bits, enough for [`MAX_WINDOW`].
fn pack_exposed(f: i32, f_steps: i32, exposed: i32, turned: i32, id: i32) -> i64 {
    ((f as i64) << 40)
        | ((f_steps.min(STEPS_MASK) as i64) << 28)
        | ((exposed.min(EXPOSED_MASK) as i64) << 17)
        | ((turned as i64) << 16)
        | (id & EXPOSED_NODE_MASK) as i64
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
