//! `Grid`: the ground floor's base collision, and the routes the generator's players walk: found once per route,
//! shared by every client on it, so no client plans. A step is allowed as `PathValidation.checkAdjacent` allows it with
//! no mobs (fastrsc's `Pathing.adjacent`, PathValidation.java:523-623); a route's waypoints are the furthest tiles
//! `Path.addStep`'s slide reaches exactly, so the server walks the route as found. Tiles are packed `y << 10 | x`.

use crate::view::{STEP_X, STEP_Y};
use fastrsc_world::map::Landscape;
use std::collections::VecDeque;

pub const W: i32 = 1008;
pub const H: i32 = 944;

const WALL_NORTH: i32 = 1;
const WALL_EAST: i32 = 1 << 1;
const WALL_SOUTH: i32 = 1 << 2;
const WALL_WEST: i32 = 1 << 3;
const FULL_BLOCK_A: i32 = 1 << 4;
const FULL_BLOCK_B: i32 = 1 << 5;
const FULL_BLOCK_C: i32 = 1 << 6;

/// `Walking.MAX_PATH`: a walk's steps.
pub const MAX_LEG: i32 = 45;

pub struct Grid {
    mask: Vec<u8>,
    /// Bit d set when the step in sprite direction d is allowed.
    moves: Vec<u8>,
    dist: Vec<i32>,
    from: Vec<u8>,
}

pub fn pack(x: i32, y: i32) -> i32 {
    y << 10 | x
}

pub fn x(t: i32) -> i32 {
    t & 0x3FF
}

pub fn y(t: i32) -> i32 {
    ((t as u32) >> 10) as i32
}

pub fn chebyshev(a: i32, b: i32) -> i32 {
    (x(a) - x(b)).abs().max((y(a) - y(b)).abs())
}

fn trace(dist: &[i32], from: &[u8], c: i32) -> Vec<i32> {
    let mut c = c;
    let n = (dist[c as usize] + 1) as usize;
    let mut out = vec![0; n];
    for i in (0..n).rev() {
        out[i] = pack(c % W, c / W);
        if i > 0 {
            let d = from[c as usize] as usize;
            c -= STEP_X[d] + STEP_Y[d] * W;
        }
    }
    out
}

pub fn reversed(a: &[i32]) -> Vec<i32> {
    a.iter().rev().copied().collect()
}

impl Grid {
    pub fn new(land: &Landscape) -> Grid {
        let n = (W * H) as usize;
        let mut g = Grid { mask: vec![0; n], moves: vec![0; n], dist: vec![0; n], from: vec![0; n] };
        for yy in 0..H {
            for xx in 0..W {
                g.mask[(yy * W + xx) as usize] = land.traversal_mask(xx, yy) as u8;
            }
        }
        for yy in 1..H - 1 {
            for xx in 1..W - 1 {
                let mut m = 0;
                for d in 0..8 {
                    if g.adjacent(xx, yy, xx + STEP_X[d], yy + STEP_Y[d]) {
                        m |= 1 << d;
                    }
                }
                g.moves[(yy * W + xx) as usize] = m as u8;
            }
        }
        g
    }

    pub fn inside(&self, x: i32, y: i32) -> bool {
        x > 0 && y > 0 && x < W - 1 && y < H - 1
    }

    /// Not fully blocked: a player may stand on it.
    pub fn standable(&self, x: i32, y: i32) -> bool {
        self.inside(x, y)
            && (self.mask[(y * W + x) as usize] as i32 & (FULL_BLOCK_A | FULL_BLOCK_B | FULL_BLOCK_C)) == 0
            && self.moves[(y * W + x) as usize] != 0
    }

    fn m(&self, x: i32, y: i32) -> i32 {
        if self.inside(x, y) { self.mask[(y * W + x) as usize] as i32 } else { 0x70 }
    }

    fn blocking(&self, x: i32, y: i32, bit: i32, current: bool) -> bool {
        let mk = self.m(x, y);
        if bit > -1 && (mk & bit) != 0 {
            return true;
        }
        !current && (mk & (FULL_BLOCK_A | FULL_BLOCK_B | FULL_BLOCK_C)) != 0
    }

    fn adjacent(&self, start_x: i32, start_y: i32, dest_x: i32, dest_y: i32) -> bool {
        let mut cx = start_x;
        let mut cy = start_y;
        let mut my_x_blocked = false;
        let mut my_y_blocked = false;
        let mut new_x_blocked = false;
        let mut new_y_blocked = false;
        if start_x > dest_x {
            my_x_blocked = self.blocking(start_x, start_y, WALL_EAST, true);
            new_x_blocked = self.blocking(start_x - 1, start_y, WALL_WEST, false);
            cx = start_x - 1;
        } else if start_x < dest_x {
            my_x_blocked = self.blocking(start_x, start_y, WALL_WEST, true);
            new_x_blocked = self.blocking(start_x + 1, start_y, WALL_EAST, false);
            cx = start_x + 1;
        }
        if start_y > dest_y {
            my_y_blocked = self.blocking(start_x, start_y, WALL_NORTH, true);
            new_y_blocked = self.blocking(start_x, start_y - 1, WALL_SOUTH, false);
            cy = start_y - 1;
        } else if start_y < dest_y {
            my_y_blocked = self.blocking(start_x, start_y, WALL_SOUTH, true);
            new_y_blocked = self.blocking(start_x, start_y + 1, WALL_NORTH, false);
            cy = start_y + 1;
        }
        if my_x_blocked && my_y_blocked || my_x_blocked && start_y == dest_y || my_y_blocked && start_x == dest_x {
            return false;
        }
        if new_x_blocked && new_y_blocked || new_x_blocked && start_y == cy || new_y_blocked && start_x == cx {
            return false;
        }
        if my_x_blocked && new_x_blocked || my_y_blocked && new_y_blocked {
            return false;
        }
        if cx > start_x {
            new_x_blocked = self.blocking(cx, cy, WALL_EAST, false);
        } else if cx < start_x {
            new_x_blocked = self.blocking(cx, cy, WALL_WEST, false);
        }
        if cy > start_y {
            new_y_blocked = self.blocking(cx, cy, WALL_NORTH, false);
        } else if cy < start_y {
            new_y_blocked = self.blocking(cx, cy, WALL_SOUTH, false);
        }
        if new_x_blocked && new_y_blocked || new_x_blocked && start_y == cy || new_y_blocked && start_x == cx {
            return false;
        }
        if my_x_blocked && new_x_blocked || my_y_blocked && new_y_blocked {
            return false;
        }
        let mut diagonal = false;
        if start_x + 1 == dest_x && start_y + 1 == dest_y {
            diagonal = self.blocking(start_x + 1, start_y + 1, WALL_NORTH + WALL_EAST, false);
        } else if start_x + 1 == dest_x && start_y - 1 == dest_y {
            diagonal = self.blocking(start_x + 1, start_y - 1, WALL_SOUTH + WALL_EAST, false);
        } else if start_x - 1 == dest_x && start_y + 1 == dest_y {
            diagonal = self.blocking(start_x - 1, start_y + 1, WALL_NORTH + WALL_WEST, false);
        } else if start_x - 1 == dest_x && start_y - 1 == dest_y {
            diagonal = self.blocking(start_x - 1, start_y - 1, WALL_SOUTH + WALL_WEST, false);
        }
        if diagonal {
            return false;
        }
        !self.pass_through(start_x, start_y, dest_x, dest_y)
    }

    /// `Pathing.diagonalPassThrough`: a diagonal squeezing between two blocked corners.
    fn pass_through(&self, x: i32, y: i32, nx: i32, ny: i32) -> bool {
        let full = FULL_BLOCK_A + FULL_BLOCK_C;
        let m = |a, b| self.m(a, b);
        if nx == x - 1 && ny == y - 1 {
            if (m(x - 1, y) & full) != 0 && ((m(x, y - 1) & WALL_EAST) != 0 || (m(x - 1, y - 1) & WALL_WEST) != 0) {
                return true;
            }
            return (m(x, y - 1) & full) != 0
                && ((m(x - 1, y) & WALL_NORTH) != 0 || (m(x - 1, y - 1) & WALL_SOUTH) != 0);
        } else if nx == x + 1 && ny == y - 1 {
            if (m(x + 1, y) & full) != 0 && ((m(x, y - 1) & WALL_WEST) != 0 || (m(x + 1, y - 1) & WALL_EAST) != 0) {
                return true;
            }
            return (m(x, y - 1) & full) != 0
                && ((m(x + 1, y) & WALL_NORTH) != 0 || (m(x + 1, y - 1) & WALL_SOUTH) != 0);
        } else if nx == x - 1 && ny == y + 1 {
            if (m(x - 1, y) & full) != 0 && ((m(x, y + 1) & WALL_EAST) != 0 || (m(x - 1, y + 1) & WALL_WEST) != 0) {
                return true;
            }
            return (m(x, y + 1) & full) != 0
                && ((m(x - 1, y) & WALL_SOUTH) != 0 || (m(x - 1, y + 1) & WALL_NORTH) != 0);
        } else if nx == x + 1 && ny == y + 1 {
            if (m(x + 1, y) & full) != 0 && ((m(x, y + 1) & WALL_WEST) != 0 || (m(x + 1, y + 1) & WALL_EAST) != 0) {
                return true;
            }
            return (m(x, y + 1) & full) != 0
                && ((m(x + 1, y) & WALL_SOUTH) != 0 || (m(x + 1, y + 1) & WALL_NORTH) != 0);
        }
        false
    }

    pub fn can_step(&self, x: i32, y: i32, nx: i32, ny: i32) -> bool {
        let dx = nx - x;
        let dy = ny - y;
        for d in 0..8 {
            if STEP_X[d] == dx && STEP_Y[d] == dy {
                return (self.moves[(y * W + x) as usize] as i32 & 1 << d) != 0;
            }
        }
        dx == 0 && dy == 0
    }

    /// Where `Path.addStep`'s slide from `a` toward `b` ends (Walking.addStep, without players): the last tile it can
    /// step to, at most [`MAX_LEG`] steps on.
    pub fn slide(&self, a: i32, b: i32) -> i32 {
        let mut last_x = x(a);
        let mut last_y = y(a);
        let tx = x(b);
        let ty = y(b);
        let mut diff_x = tx - last_x;
        let mut diff_y = ty - last_y;
        let mut steps = 0;
        while (diff_x != 0 || diff_y != 0) && steps < MAX_LEG {
            let move_x = diff_x.signum();
            let move_y = diff_y.signum();
            let can_x = self.can_step(last_x, last_y, tx - (diff_x - move_x), ty - diff_y);
            let can_y = self.can_step(last_x, last_y, tx - diff_x, ty - (diff_y - move_y));
            let can_xy = self.can_step(last_x, last_y, tx - (diff_x - move_x), ty - (diff_y - move_y));
            if diff_x != 0 && diff_y != 0 && can_x && can_y {
                if can_xy {
                    diff_x -= move_x;
                    diff_y -= move_y;
                } else {
                    return pack(last_x, last_y);
                }
            } else if diff_x != 0 && can_x {
                diff_x -= move_x;
            } else if diff_y != 0 && can_y {
                diff_y -= move_y;
            } else {
                return pack(last_x, last_y);
            }
            last_x = tx - diff_x;
            last_y = ty - diff_y;
            steps += 1;
        }
        pack(last_x, last_y)
    }

    /// The shortest path from `start` to the nearest tile `goal` accepts within `max_steps`, start first, or None.
    /// The goal reads the grid as it stands.
    pub fn path(&mut self, start: i32, goal: impl Fn(&Grid, i32) -> bool, max_steps: i32) -> Option<Vec<i32>> {
        let mut dist = std::mem::take(&mut self.dist);
        let mut from = std::mem::take(&mut self.from);
        let found = self.search(&mut dist, &mut from, start, |t| goal(self, t), max_steps);
        self.dist = dist;
        self.from = from;
        found
    }

    fn search(
        &self,
        dist: &mut [i32],
        from: &mut [u8],
        start: i32,
        goal: impl Fn(i32) -> bool,
        max_steps: i32,
    ) -> Option<Vec<i32>> {
        dist.fill(-1);
        let mut q: VecDeque<i32> = VecDeque::new();
        let s = x(start) + y(start) * W;
        dist[s as usize] = 0;
        q.push_back(s);
        while let Some(c) = q.pop_front() {
            let cx = c % W;
            let cy = c / W;
            if goal(pack(cx, cy)) {
                return Some(trace(dist, from, c));
            }
            if dist[c as usize] >= max_steps {
                continue;
            }
            let mv = self.moves[c as usize] as i32;
            for d in 0..8 {
                if (mv & 1 << d) == 0 {
                    continue;
                }
                let n = c + STEP_X[d] + STEP_Y[d] * W;
                if dist[n as usize] < 0 {
                    dist[n as usize] = dist[c as usize] + 1;
                    from[n as usize] = d as u8;
                    q.push_back(n);
                }
            }
        }
        None
    }

    /// After [`Grid::flood`]: the path to `tile`, or None if it was not reached.
    pub fn trace_to(&self, tile: i32) -> Option<Vec<i32>> {
        let c = x(tile) + y(tile) * W;
        if self.dist[c as usize] < 0 { None } else { Some(trace(&self.dist, &self.from, c)) }
    }

    /// Every tile within `max_steps` of `start`, for [`Grid::trace_to`] and [`Grid::reached`].
    pub fn flood(&mut self, start: i32, max_steps: i32) {
        self.path(start, |_, _| false, max_steps);
    }

    pub fn reached(&self, tile: i32) -> i32 {
        let c = x(tile) + y(tile) * W;
        self.dist[c as usize]
    }

    /// A path's waypoints: from each, the furthest later tile the slide reaches exactly.
    pub fn waypoints(&self, path: &[i32]) -> Vec<i32> {
        if path.is_empty() {
            return Vec::new();
        }
        let mut out = vec![path[0]];
        let mut i = 0usize;
        while i < path.len() - 1 {
            let mut best = i + 1;
            let mut j = (path.len() - 1).min(i + MAX_LEG as usize);
            while j > i + 1 {
                if self.slide(path[i], path[j]) == path[j] {
                    best = j;
                    break;
                }
                j -= 1;
            }
            out.push(path[best]);
            i = best;
        }
        out
    }

    /// The standable tile nearest `(x, y)` within `r`, or -1.
    pub fn nearest_standable(&self, x: i32, y: i32, r: i32) -> i32 {
        for d in 0..=r {
            for dy in -d..=d {
                for dx in -d..=d {
                    if dx.abs().max(dy.abs()) == d && self.standable(x + dx, y + dy) {
                        return pack(x + dx, y + dy);
                    }
                }
            }
        }
        -1
    }
}
