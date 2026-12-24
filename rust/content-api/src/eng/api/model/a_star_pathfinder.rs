//! `AStarPathfinder` (model/AStarPathfinder.java), without its debug panel: a search over the square of `depth`
//! around the start, its x mirrored as the world's runs west, on the tiles' walls and full blocks as they stand. Each
//! node is opened in its neighbours' fixed order, the next taken as the least total cost, a tie to the lesser cost so
//! far, the first found of equals (AStarPathfinder.java:104-116).

use fastrsc_server::model::GameWorld;
use std::collections::VecDeque;

const BASIC_COST: i32 = 10;
const DIAG_COST: i32 = 14;

/// One of a node's walls, read.
type Wall = fn(&Node) -> bool;

/// `CollisionFlag`'s bits (util/rsc/CollisionFlag.java).
const WALL_NORTH: i32 = 1;
const WALL_EAST: i32 = 1 << 1;
const WALL_SOUTH: i32 = 1 << 2;
const WALL_WEST: i32 = 1 << 3;
const FULL_BLOCK: i32 = (1 << 4) | (1 << 5) | (1 << 6);
/// `Path.MAXIMUM_SIZE` (Path.java:12).
const MAXIMUM_SIZE: usize = 50;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Init,
    Open,
    Closed,
}

#[derive(Clone, Copy)]
enum Dir {
    South,
    SouthWest,
    West,
    NorthWest,
    North,
    NorthEast,
    East,
    SouthEast,
}

#[derive(Clone, Copy)]
struct Node {
    f_cost: i32,
    g_cost: i32,
    h_cost: i32,
    state: State,
    south_blocked: bool,
    north_blocked: bool,
    west_blocked: bool,
    east_blocked: bool,
    parent: Option<(usize, usize)>,
}

impl Node {
    const NEW: Node = Node {
        f_cost: 0,
        g_cost: 0,
        h_cost: 0,
        state: State::Init,
        south_blocked: false,
        north_blocked: false,
        west_blocked: false,
        east_blocked: false,
        parent: None,
    };
}

struct Search {
    depth: i32,
    board: Vec<Vec<Node>>,
    end: (i32, i32),
    open: Vec<(usize, usize)>,
    closed: Vec<(usize, usize)>,
}

impl Search {
    /// `calcDistance` (AStarPathfinder.java:94-100).
    fn distance(one: (i32, i32), two: (i32, i32)) -> i32 {
        let xdiff = (one.0 - two.0).abs();
        let ydiff = (one.1 - two.1).abs();
        let short = xdiff.min(ydiff);
        let long = xdiff.max(ydiff);
        short * DIAG_COST + (long - short) * BASIC_COST
    }

    /// `findNextNode` (AStarPathfinder.java:104-116).
    fn next(&self) -> Option<(usize, usize)> {
        let mut minimum = i32::MAX;
        let mut min_node: Option<(usize, usize)> = None;
        for &(x, y) in &self.open {
            let node = &self.board[x][y];
            if node.h_cost < minimum {
                minimum = node.h_cost;
                min_node = Some((x, y));
            } else if let Some((mx, my)) = min_node
                && node.h_cost == minimum
                && node.f_cost < self.board[mx][my].f_cost
            {
                min_node = Some((x, y));
            }
        }
        min_node
    }

    /// `Node.getNeighbor` (AStarPathfinder.java:272-285).
    fn neighbor(&self, (x, y): (usize, usize), dir: Dir) -> Option<(usize, usize)> {
        let last = 2 * self.depth as usize;
        match dir {
            Dir::South => (y < last).then(|| (x, y + 1)),
            Dir::SouthWest => (y < last && x > 0).then(|| (x - 1, y + 1)),
            Dir::West => (x > 0).then(|| (x - 1, y)),
            Dir::NorthWest => (y > 0 && x > 0).then(|| (x - 1, y - 1)),
            Dir::North => (y > 0).then(|| (x, y - 1)),
            Dir::NorthEast => (y > 0 && x < last).then(|| (x + 1, y - 1)),
            Dir::East => (x < last).then(|| (x + 1, y)),
            Dir::SouthEast => (y < last && x < last).then(|| (x + 1, y + 1)),
        }
    }

    /// `diagBlocked` (AStarPathfinder.java:187-228): a diagonal open only through both of its sides.
    fn diag_blocked(&self, at: (usize, usize), dir: Dir) -> bool {
        let (side1, side2, wall1, wall2): (Dir, Dir, Wall, Wall) = match dir {
            Dir::SouthWest => (Dir::West, Dir::South, |n| n.south_blocked, |n| n.west_blocked),
            Dir::NorthWest => (Dir::West, Dir::North, |n| n.north_blocked, |n| n.west_blocked),
            Dir::NorthEast => (Dir::East, Dir::North, |n| n.north_blocked, |n| n.east_blocked),
            Dir::SouthEast => (Dir::East, Dir::South, |n| n.south_blocked, |n| n.east_blocked),
            _ => return true,
        };
        if let Some((x1, y1)) = self.neighbor(at, side1)
            && let Some((x2, y2)) = self.neighbor(at, side2)
            && !wall1(&self.board[x1][y1])
            && !wall2(&self.board[x2][y2])
        {
            return false;
        }
        true
    }

    /// `Node.update` (AStarPathfinder.java:254-270): first reached it opens; a cheaper way later takes over, as does an
    /// equal one.
    fn update(&mut self, (x, y): (usize, usize), from: (usize, usize), cost: i32) {
        let from_f = self.board[from.0][from.1].f_cost;
        let end = self.end;
        let node = &mut self.board[x][y];
        match node.state {
            State::Init => {
                node.state = State::Open;
                node.f_cost = from_f.wrapping_add(cost);
                node.g_cost = Search::distance((x as i32, y as i32), end);
                self.open.push((x, y));
            }
            State::Closed => return,
            State::Open => {
                let new_f = from_f.wrapping_add(cost);
                if new_f > node.f_cost {
                    return;
                }
                node.f_cost = new_f;
            }
        }
        let node = &mut self.board[x][y];
        node.h_cost = node.f_cost.wrapping_add(node.g_cost);
        node.parent = Some(from);
    }

    /// `Node.selectNode` (AStarPathfinder.java:326-354): closed, then the sides and the diagonals updated in that
    /// order.
    fn select(&mut self, at: (usize, usize)) {
        if self.board[at.0][at.1].state == State::Open
            && let Some(i) = self.open.iter().position(|&o| o == at)
        {
            self.open.remove(i);
        }
        self.board[at.0][at.1].state = State::Closed;
        self.closed.push(at);
        let n = self.board[at.0][at.1];
        let sides = [
            (n.south_blocked, Dir::South),
            (n.west_blocked, Dir::West),
            (n.north_blocked, Dir::North),
            (n.east_blocked, Dir::East),
        ];
        for (blocked, dir) in sides {
            if !blocked && let Some(next) = self.neighbor(at, dir) {
                self.update(next, at, BASIC_COST);
            }
        }
        let diagonals = [
            (n.south_blocked || n.west_blocked, Dir::SouthWest),
            (n.north_blocked || n.west_blocked, Dir::NorthWest),
            (n.north_blocked || n.east_blocked, Dir::NorthEast),
            (n.south_blocked || n.east_blocked, Dir::SouthEast),
        ];
        for (blocked, dir) in diagonals {
            if !blocked
                && !self.diag_blocked(at, dir)
                && let Some(next) = self.neighbor(at, dir)
            {
                self.update(next, at, DIAG_COST);
            }
        }
    }
}

/// `new AStarPathfinder(world, start, end, depth)` (AStarPathfinder.java:32-46, its traversal at :51-92), then
/// `findPath` (:135-174) into a new path: the waypoints, as `Path.addDirect` (Path.java:201-205) puts each node back
/// from the end's parent at the front, the start's left out; none for a start on the end or no way there.
pub(crate) fn find_path(
    world: &GameWorld,
    start: (i32, i32),
    end: (i32, i32),
    depth: i32,
) -> Option<VecDeque<(i32, i32)>> {
    if depth < 1 {
        return None;
    }
    let size = (2 * depth + 1) as usize;
    let mut search = Search {
        depth,
        board: vec![vec![Node::NEW; size]; size],
        end: ((start.0 + depth) - end.0, end.1 - (start.1 - depth)),
        open: Vec::new(),
        closed: Vec::new(),
    };
    for x in -depth..=depth {
        for y in -depth..=depth {
            let (tx, ty) = (start.0 - x, start.1 + y);
            if !fastrsc_world::map::world_area::within_world(tx, ty) {
                continue;
            }
            // `TileValue.traversalMask`, a byte.
            let mask = i32::from(world.collision.traversal_mask(tx, ty) as i8);
            let (cx, cy) = ((x + depth) as usize, (y + depth) as usize);
            let b = &mut search.board;
            if mask & FULL_BLOCK != 0 {
                if y < depth {
                    b[cx][cy + 1].north_blocked = true;
                }
                if x > -depth {
                    b[cx - 1][cy].east_blocked = true;
                }
                if y > -depth {
                    b[cx][cy - 1].south_blocked = true;
                }
                if x < depth {
                    b[cx + 1][cy].west_blocked = true;
                }
            } else {
                let n = &mut b[cx][cy];
                if !n.south_blocked {
                    n.south_blocked = mask & (FULL_BLOCK | WALL_SOUTH) != 0;
                }
                if !n.west_blocked {
                    n.west_blocked = mask & (FULL_BLOCK | WALL_WEST) != 0;
                }
                if !n.north_blocked {
                    n.north_blocked = mask & (FULL_BLOCK | WALL_NORTH) != 0;
                }
                if !n.east_blocked {
                    n.east_blocked = mask & (FULL_BLOCK | WALL_EAST) != 0;
                }
            }
        }
    }
    if (depth, depth) == search.end {
        return None;
    }
    let d = depth as usize;
    search.select((d, d));
    loop {
        let next = search.next()?;
        if (next.0 as i32, next.1 as i32) == search.end {
            search.closed.push(next);
            break;
        }
        search.select(next);
    }
    // `buildPath` (AStarPathfinder.java:118-133).
    let mut waypoints = VecDeque::new();
    let last = *search.closed.last().expect("the end closed");
    let mut at = search.board[last.0][last.1].parent;
    while let Some((x, y)) = at {
        let node = search.board[x][y];
        let Some(parent) = node.parent else { break };
        if waypoints.len() <= MAXIMUM_SIZE {
            waypoints.push_front((start.0 + depth - x as i32, start.1 - depth + y as i32));
        }
        at = Some(parent);
    }
    Some(waypoints)
}
