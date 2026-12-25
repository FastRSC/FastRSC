//! `FlatWalk`: A* over [`StepMasks`] inside a window, one walk at a time: what a `LocalField` around the start would
//! answer for one goal, without settling the rest of the window. The bound is the Chebyshev distance, exact on open
//! ground since a diagonal is one step. A walk is at most 65535 steps and a window under 2^24 tiles. Holds its scratch:
//! one per thread.

use super::cluster_edges;
use super::danger_field::DangerField;
use super::legs;
use super::step_masks::StepMasks;

pub struct FlatWalk {
    dist: Vec<i32>,
    seen: Vec<i32>,
    hops: Vec<i32>,
    generation: i32,
    heap: Vec<i64>,
    /// The tile [`FlatWalk::steps_into`] stopped on, as `y * 65536 + x`; -1 when it found none.
    pub reached: i32,
    /// The step count of the walk [`FlatWalk::weight_into`] found; -1 when it found none.
    pub reached_steps: i32,
}

impl Default for FlatWalk {
    fn default() -> Self {
        FlatWalk {
            dist: Vec::new(),
            seen: Vec::new(),
            hops: Vec::new(),
            generation: 0,
            heap: vec![0; 256],
            reached: -1,
            reached_steps: -1,
        }
    }
}

impl FlatWalk {
    fn begin(&mut self, n: usize) {
        if self.dist.len() < n {
            self.dist = vec![0; n];
            self.seen = vec![0; n];
            self.generation = 0;
        }
        self.generation += 1;
        if self.generation == i32::MAX {
            self.seen.fill(0);
            self.generation = 1;
        }
    }

    fn push(&mut self, size: &mut usize, k: i64) {
        if *size == self.heap.len() {
            self.heap.resize(*size * 2, 0);
        }
        self.heap[*size] = k;
        self.sift_up(*size);
        *size += 1;
    }

    fn pop(&mut self, size: &mut usize) -> i64 {
        let top = self.heap[0];
        *size -= 1;
        if *size > 0 {
            self.heap[0] = self.heap[*size];
            self.sift_down(*size);
        }
        top
    }

    /// Steps from `(sx, sy)` to `(gx, gy)`, both in the window, without leaving it; -1 when none.
    #[allow(clippy::too_many_arguments)]
    pub fn steps(
        &mut self,
        steps: &StepMasks,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        sx: i32,
        sy: i32,
        gx: i32,
        gy: i32,
    ) -> i32 {
        let width = x1 - x0 + 1;
        self.begin((width * (y1 - y0 + 1)) as usize);
        let generation = self.generation;
        let start = ((sy - y0) * width + (sx - x0)) as usize;
        let goal = ((gy - y0) * width + (gx - x0)) as usize;
        let mut size = 0;
        self.dist[start] = 0;
        self.seen[start] = generation;
        self.heap[size] = key(chebyshev(sx, sy, gx, gy), 0, start as i32);
        size += 1;
        while size > 0 {
            let top = self.pop(&mut size);
            let idx = (top & 0xFFFFFF) as usize;
            let g = 0xFFFF - ((top as u64 >> 24) & 0xFFFF) as i32;
            if g > self.dist[idx] {
                continue;
            }
            if idx == goal {
                return g;
            }
            let x = x0 + idx as i32 % width;
            let y = y0 + idx as i32 / width;
            let mut out = steps.at(x, y);
            while out != 0 {
                let d = out.trailing_zeros() as usize;
                out &= out - 1;
                let nx = x + cluster_edges::DX[d];
                let ny = y + cluster_edges::DY[d];
                if nx < x0 || ny < y0 || nx > x1 || ny > y1 {
                    continue;
                }
                let n_idx = ((ny - y0) * width + (nx - x0)) as usize;
                if self.seen[n_idx] == generation && self.dist[n_idx] <= g + 1 {
                    continue;
                }
                self.seen[n_idx] = generation;
                self.dist[n_idx] = g + 1;
                self.push(&mut size, key(g + 1 + chebyshev(nx, ny, gx, gy), g + 1, n_idx as i32));
            }
        }
        -1
    }

    /// Steps from `(sx, sy)` to the nearest tile of `[rx0..rx1] x [ry0..ry1]` without leaving the window, or -1; the
    /// tile is [`FlatWalk::reached`].
    #[allow(clippy::too_many_arguments)]
    pub fn steps_into(
        &mut self,
        steps: &StepMasks,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        sx: i32,
        sy: i32,
        rx0: i32,
        ry0: i32,
        rx1: i32,
        ry1: i32,
    ) -> i32 {
        self.reached = -1;
        let width = x1 - x0 + 1;
        self.begin((width * (y1 - y0 + 1)) as usize);
        let generation = self.generation;
        let start = ((sy - y0) * width + (sx - x0)) as usize;
        let mut size = 0;
        self.dist[start] = 0;
        self.seen[start] = generation;
        self.heap[size] = key(to_rect(sx, sy, rx0, ry0, rx1, ry1), 0, start as i32);
        size += 1;
        while size > 0 {
            let top = self.pop(&mut size);
            let idx = (top & 0xFFFFFF) as usize;
            let g = 0xFFFF - ((top as u64 >> 24) & 0xFFFF) as i32;
            if g > self.dist[idx] {
                continue;
            }
            let x = x0 + idx as i32 % width;
            let y = y0 + idx as i32 / width;
            if x >= rx0 && x <= rx1 && y >= ry0 && y <= ry1 {
                self.reached = y * 65536 + x;
                return g;
            }
            let mut out = steps.at(x, y);
            while out != 0 {
                let d = out.trailing_zeros() as usize;
                out &= out - 1;
                let nx = x + cluster_edges::DX[d];
                let ny = y + cluster_edges::DY[d];
                if nx < x0 || ny < y0 || nx > x1 || ny > y1 {
                    continue;
                }
                let n_idx = ((ny - y0) * width + (nx - x0)) as usize;
                if self.seen[n_idx] == generation && self.dist[n_idx] <= g + 1 {
                    continue;
                }
                self.seen[n_idx] = generation;
                self.dist[n_idx] = g + 1;
                self.push(&mut size, key(g + 1 + to_rect(nx, ny, rx0, ry0, rx1, ry1), g + 1, n_idx as i32));
            }
        }
        -1
    }

    /// The lightest walk from `(sx, sy)` into the rectangle without leaving the window, a step weighing
    /// `Legs::STEP_COST` plus `danger`'s charge on the tile it enters, or -1 when none weighs at most `bound`. Nothing
    /// heavier than `bound` is queued, so a tight bound settles little. The walk's step count is
    /// [`FlatWalk::reached_steps`].
    #[allow(clippy::too_many_arguments)]
    pub fn weight_into(
        &mut self,
        steps: &StepMasks,
        danger: &DangerField,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        sx: i32,
        sy: i32,
        rx0: i32,
        ry0: i32,
        rx1: i32,
        ry1: i32,
        bound: i64,
    ) -> i64 {
        self.reached_steps = -1;
        let width = x1 - x0 + 1;
        let n = (width * (y1 - y0 + 1)) as usize;
        if self.dist.len() < n {
            self.dist = vec![0; n];
            self.seen = vec![0; n];
            self.generation = 0;
        }
        if self.hops.len() < n {
            self.hops = vec![0; n];
        }
        self.generation += 1;
        if self.generation == i32::MAX {
            self.seen.fill(0);
            self.generation = 1;
        }
        let generation = self.generation;
        let sc = legs::STEP_COST as i64;
        let start = ((sy - y0) * width + (sx - x0)) as usize;
        let mut size = 0;
        self.dist[start] = 0;
        self.hops[start] = 0;
        self.seen[start] = generation;
        self.heap[size] = weight_key(sc * to_rect(sx, sy, rx0, ry0, rx1, ry1) as i64, start as i32);
        size += 1;
        while size > 0 {
            let top = self.pop(&mut size);
            let idx = (top & 0xFFFFFF) as usize;
            let g = self.dist[idx];
            let x = x0 + idx as i32 % width;
            let y = y0 + idx as i32 / width;
            // A stale entry: the tile was reached lighter since.
            if (top as u64 >> 24) as i64 != g as i64 + sc * to_rect(x, y, rx0, ry0, rx1, ry1) as i64 {
                continue;
            }
            if x >= rx0 && x <= rx1 && y >= ry0 && y <= ry1 {
                self.reached_steps = self.hops[idx];
                return g as i64;
            }
            let mut out = steps.at(x, y);
            while out != 0 {
                let d = out.trailing_zeros() as usize;
                out &= out - 1;
                let nx = x + cluster_edges::DX[d];
                let ny = y + cluster_edges::DY[d];
                if nx < x0 || ny < y0 || nx > x1 || ny > y1 {
                    continue;
                }
                let n_idx = ((ny - y0) * width + (nx - x0)) as usize;
                let w = g as i64 + sc + danger.penalty_at(nx, ny) as i64;
                let f = w + sc * to_rect(nx, ny, rx0, ry0, rx1, ry1) as i64;
                if f > bound || (self.seen[n_idx] == generation && self.dist[n_idx] as i64 <= w) {
                    continue;
                }
                self.seen[n_idx] = generation;
                self.dist[n_idx] = w as i32;
                self.hops[n_idx] = self.hops[idx] + 1;
                self.push(&mut size, weight_key(f, n_idx as i32));
            }
        }
        -1
    }

    fn sift_up(&mut self, mut i: usize) {
        let heap = &mut self.heap;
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

    fn sift_down(&mut self, size: usize) {
        let heap = &mut self.heap;
        let v = heap[0];
        let mut i = 0;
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
}

fn weight_key(f: i64, idx: i32) -> i64 {
    (f << 24) | idx as i64
}

fn to_rect(x: i32, y: i32, rx0: i32, ry0: i32, rx1: i32, ry1: i32) -> i32 {
    let dx = if x < rx0 {
        rx0 - x
    } else if x > rx1 {
        x - rx1
    } else {
        0
    };
    let dy = if y < ry0 {
        ry0 - y
    } else if y > ry1 {
        y - ry1
    } else {
        0
    };
    dx.max(dy)
}

fn chebyshev(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    (ax - bx).abs().max((ay - by).abs())
}

/// f, then g inverted so that equal f pops the deepest first, then the cell.
fn key(f: i32, g: i32, idx: i32) -> i64 {
    ((f as i64) << 40) | (((0xFFFF - g) as i64) << 24) | idx as i64
}
