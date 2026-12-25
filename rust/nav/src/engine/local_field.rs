//! `LocalField`: the exact walk to every tile of a window around a start: one Dijkstra over [`StepMasks`], a step
//! weighing [`STEP_COST`] plus the danger field's charge on the tile it enters, and taking [`STEP_COST`] of time
//! whatever it is charged. Walks only: a transport is a wall here, so what the field reaches it prices exactly, and
//! what it cannot is the hierarchy's to price. The window is the walker's own local one
//! ([`window_search::local_radius`]). Immutable once built.

use std::sync::Arc;

use fastrsc_game_data::geometry::{Point, Rect};
use fastrsc_game_data::world::collision_map::CollisionMap;

use super::cluster_edges;
use super::danger_field::DangerField;
use super::legs;
use super::step_masks::StepMasks;
use crate::walk::window_search;

pub const STEP_COST: i32 = legs::STEP_COST;

pub const MAX_RADIUS: i32 = window_search::LOCAL_RADIUS_MAX;

pub struct LocalField {
    cx: i32,
    cy: i32,
    radius: i32,
    x0: i32,
    y0: i32,
    width: i32,
    height: i32,
    weight: Vec<i32>,
    time: Vec<i32>,
    /// The view the field was charged under; compared by identity.
    pub danger: Option<Arc<DangerField>>,
    flat: bool,
}

fn same(a: &Option<Arc<DangerField>>, b: Option<&Arc<DangerField>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

impl LocalField {
    #[allow(clippy::too_many_arguments)]
    fn new(
        cx: i32,
        cy: i32,
        radius: i32,
        danger: Option<Arc<DangerField>>,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    ) -> Self {
        let width = x1 - x0 + 1;
        let height = y1 - y0 + 1;
        LocalField {
            cx,
            cy,
            radius,
            x0,
            y0,
            width,
            height,
            weight: vec![0; (width * height) as usize],
            time: vec![0; (width * height) as usize],
            danger,
            flat: true,
        }
    }

    /// The half-side a window around `from` needs to price `goal`, or -1 when no window reaches it.
    pub fn radius_for(from: Point, goal: Point) -> i32 {
        window_search::local_radius(from, goal)
    }

    /// Whether this field answers the uncharged walk from `from` for a window of `radius`: built there, at least that
    /// wide, and charged nothing it reached.
    pub fn serves_plain(&self, from: Point, radius: i32) -> bool {
        self.flat && self.radius >= 0 && self.cx == from.x && self.cy == from.y && self.radius >= radius
    }

    pub fn serves(&self, from: Point, danger: Option<&Arc<DangerField>>, radius: i32) -> bool {
        self.radius >= 0
            && self.cx == from.x
            && self.cy == from.y
            && same(&self.danger, danger)
            && self.radius >= radius
    }

    /// Whether this is the field a build for exactly these arguments would make.
    pub fn is_build_of(&self, from: Point, danger: Option<&Arc<DangerField>>, radius: i32) -> bool {
        self.radius == radius && self.cx == from.x && self.cy == from.y && same(&self.danger, danger)
    }

    /// The field around `from`: a square of half-side `radius`, clipped to the map.
    pub fn build(
        steps: &StepMasks,
        map: &CollisionMap,
        danger: Option<Arc<DangerField>>,
        from: Point,
        radius: i32,
    ) -> LocalField {
        let mut f = LocalField::new(
            from.x,
            from.y,
            radius,
            danger,
            0.max(from.x - radius),
            0.max(from.y - radius),
            (map.width() - 1).min(from.x + radius),
            (map.height() - 1).min(from.y + radius),
        );
        f.run(steps);
        f
    }

    /// The field over `bx`: the window the walker searches for a walk it is handed a corridor for
    /// ([`window_search::window`]). Never a [`LocalField::serves`] candidate.
    pub fn over(steps: &StepMasks, danger: Option<Arc<DangerField>>, from: Point, bx: Rect) -> LocalField {
        let mut f = LocalField::new(from.x, from.y, -1, danger, bx.min_x, bx.min_y, bx.max_x, bx.max_y);
        f.run(steps);
        f
    }

    fn run(&mut self, steps: &StepMasks) {
        self.weight.fill(i32::MAX);
        self.time.fill(i32::MAX);
        // A window charging no tile is a uniform-cost walk, which a breadth-first fill settles exactly.
        let (x0, y0, width, height) = (self.x0, self.y0, self.width, self.height);
        let charged = self.danger.as_ref().is_some_and(|d| d.charges_any_in(x0, y0, x0 + width - 1, y0 + height - 1));
        if !charged {
            self.run_flat(steps);
            return;
        }
        let danger = Arc::clone(self.danger.as_ref().expect("charged"));
        let n = (width * height) as usize;
        let mut penalty = vec![0; n];
        danger.penalties_into(x0, y0, width, height, &mut penalty);
        let mut heap: Vec<i64> = vec![0; 16.max(n / 4)];
        let mut heap_size = 0usize;
        let start = self.index(self.cx, self.cy);
        self.weight[start] = 0;
        self.time[start] = 0;
        heap[heap_size] = key(0, start as i32);
        heap_size += 1;
        while heap_size > 0 {
            let top = heap[0];
            let g = (top as u64 >> 24) as i32;
            let idx = (top & 0xFFFFFF) as usize;
            heap_size -= 1;
            if heap_size > 0 {
                heap[0] = heap[heap_size];
                sift_down(&mut heap, heap_size, 0);
            }
            if g > self.weight[idx] {
                continue;
            }
            let x = x0 + idx as i32 % width;
            let y = y0 + idx as i32 / width;
            let t = self.time[idx] + STEP_COST;
            let mut out = steps.at(x, y);
            while out != 0 {
                let d = out.trailing_zeros() as usize;
                out &= out - 1;
                let nx = x + cluster_edges::DX[d];
                let ny = y + cluster_edges::DY[d];
                if nx < x0 || ny < y0 || nx >= x0 + width || ny >= y0 + height {
                    continue;
                }
                let n_idx = self.index(nx, ny);
                let charge = penalty[n_idx];
                self.flat &= charge == 0;
                let w = g + STEP_COST + charge;
                if w < self.weight[n_idx] {
                    self.weight[n_idx] = w;
                    self.time[n_idx] = t;
                    if heap_size == heap.len() {
                        heap.resize(heap.len() * 2, 0);
                    }
                    heap[heap_size] = key(w, n_idx as i32);
                    sift_up(&mut heap, heap_size);
                    heap_size += 1;
                }
            }
        }
    }

    fn run_flat(&mut self, steps: &StepMasks) {
        let (x0, y0, width, height) = (self.x0, self.y0, self.width, self.height);
        let mut queue = vec![0usize; (width * height) as usize];
        let mut head = 0;
        let mut tail = 0;
        let start = self.index(self.cx, self.cy);
        self.weight[start] = 0;
        self.time[start] = 0;
        queue[tail] = start;
        tail += 1;
        while head < tail {
            let idx = queue[head];
            head += 1;
            let x = x0 + idx as i32 % width;
            let y = y0 + idx as i32 / width;
            let t = self.time[idx] + STEP_COST;
            let mut out = steps.at(x, y);
            while out != 0 {
                let d = out.trailing_zeros() as usize;
                out &= out - 1;
                let nx = x + cluster_edges::DX[d];
                let ny = y + cluster_edges::DY[d];
                if nx < x0 || ny < y0 || nx >= x0 + width || ny >= y0 + height {
                    continue;
                }
                let n_idx = self.index(nx, ny);
                if self.weight[n_idx] == i32::MAX {
                    self.weight[n_idx] = t;
                    self.time[n_idx] = t;
                    queue[tail] = n_idx;
                    tail += 1;
                }
            }
        }
    }

    pub fn covers(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && y >= self.y0 && x < self.x0 + self.width && y < self.y0 + self.height
    }

    /// The walk's weight to `(x, y)`, danger charged; `i32::MAX` where the window has none.
    pub fn weight(&self, x: i32, y: i32) -> i32 {
        if self.covers(x, y) { self.weight[self.index(x, y)] } else { i32::MAX }
    }

    /// That walk's time, in deci-ticks; meaningful only where [`LocalField::weight`] is finite.
    pub fn time(&self, x: i32, y: i32) -> i32 {
        if self.covers(x, y) { self.time[self.index(x, y)] } else { i32::MAX }
    }

    fn index(&self, x: i32, y: i32) -> usize {
        ((y - self.y0) * self.width + (x - self.x0)) as usize
    }
}

fn key(weight: i32, idx: i32) -> i64 {
    ((weight as i64) << 24) | idx as i64
}

fn sift_up(heap: &mut [i64], mut i: usize) {
    let v = heap[i];
    while i > 0 {
        let p = (i - 1) >> 1;
        if heap[p] <= v {
            break;
        }
        heap[i] = heap[p];
        i = p;
    }
    heap[i] = v;
}

fn sift_down(heap: &mut [i64], size: usize, mut i: usize) {
    let v = heap[i];
    loop {
        let l = 2 * i + 1;
        if l >= size {
            break;
        }
        let r = l + 1;
        let c = if r < size && heap[r] < heap[l] { r } else { l };
        if heap[c] >= v {
            break;
        }
        heap[i] = heap[c];
        i = c;
    }
    heap[i] = v;
}
