//! `openrsc.nav.transports.ErnestBasementMaze`.

use std::collections::{HashMap, VecDeque};
use std::fmt;

use fastrsc_game_data::defs::boundary_locs;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::CollisionMap;

use crate::transport::enumerate_entries;

pub const LEVERS: i32 = 6;

pub const ALL_LEVERS: i32 = (1 << LEVERS) - 1;

const LEVER_IDS: [i32; 6] = [124, 125, 126, 127, 128, 129];

/// What an opened door stands as for 3 seconds: an open frame the player cannot click.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/Functions.java#L1692>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/plugins/Functions.java#L1708>.
pub const OPEN_DOORFRAME: i32 = 11;

const A: i32 = 1;
const B: i32 = 1 << 1;
const C: i32 = 1 << 2;
const D: i32 = 1 << 3;
const E: i32 = 1 << 4;
const F: i32 = 1 << 5;

const SEED_DOOR: i32 = 30;

const SEED_TILE: Point = Point::of(226, 3378);

/// One way a door opens: every lever in `down` down and every lever in `up` up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Combination {
    pub down: i32,
    pub up: i32,
}

impl Combination {
    pub const fn new(down: i32, up: i32) -> Combination {
        Combination { down, up }
    }

    pub fn opens(&self, levers: i32) -> bool {
        (levers & self.down) == self.down && (levers & self.up) == 0
    }

    pub fn levers(&self) -> i32 {
        self.down | self.up
    }
}

impl fmt::Display for Combination {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Combination[down={}, up={}]", self.down, self.up)
    }
}

/// Each door's combinations; any one opens it. Door 25's two server branches differ only in lever C, so one
/// combination that leaves C out stands for both.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ErnestTheChicken.java#L578>.
pub const COMBINATIONS: &[(i32, &[Combination])] = &[
    (25, &[Combination::new(D | E | F, A | B)]),
    (26, &[Combination::new(F | D, B)]),
    (27, &[Combination::new(A | B | D, 0)]),
    (28, &[Combination::new(D, 0)]),
    (29, &[Combination::new(C | D | F, A | B | E)]),
    (30, &[Combination::new(F, E)]),
    (31, &[Combination::new(D, B | F)]),
    (32, &[Combination::new(A | B, C | D | E | F)]),
    (33, &[Combination::new(D, C), Combination::new(C | D | F, A | B | E)]),
];

fn has_combinations(id: i32) -> bool {
    COMBINATIONS.iter().any(|&(door, _)| door == id)
}

/// The combinations of door `id`; panics for an id that is not a lever door.
pub fn combinations_of(id: i32) -> &'static [Combination] {
    match COMBINATIONS.iter().find(|&&(door, _)| door == id) {
        Some(&(_, cs)) => cs,
        None => panic!("no combinations for door {id}"),
    }
}

/// One room: its walking component, and `anchor`, a walkable tile of it beside a door.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Room {
    pub index: i32,
    pub component: i32,
    pub anchor: Point,
}

impl fmt::Display for Room {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Room[index={}, component={}, anchor={}]", self.index, self.component, self.anchor)
    }
}

/// A lever door on `wall`, facing `dir` 0 or 1, between its low flank (`y - 1` or `x - 1`) and its high flank, the
/// wall tile itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Door {
    pub id: i32,
    pub wall: Point,
    pub dir: i32,
    pub low_room: i32,
    pub low_flank: Point,
    pub high_room: i32,
    pub high_flank: Point,
}

impl Door {
    pub fn opens(&self, levers: i32) -> bool {
        combinations_of(self.id).iter().any(|c| c.opens(levers))
    }

    /// The mask of every lever one of this door's combinations reads.
    pub fn reads(&self) -> i32 {
        let mut m = 0;
        for c in combinations_of(self.id) {
            m |= c.levers();
        }
        m
    }

    pub fn flank_in(&self, room: i32) -> Point {
        if room == self.low_room { self.low_flank } else { self.high_flank }
    }

    pub fn across(&self, room: i32) -> i32 {
        if room == self.low_room { self.high_room } else { self.low_room }
    }
}

impl fmt::Display for Door {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Door[id={}, wall={}, dir={}, lowRoom={}, lowFlank={}, highRoom={}, highFlank={}]",
            self.id, self.wall, self.dir, self.low_room, self.low_flank, self.high_room, self.high_flank
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Lever {
    pub index: i32,
    pub scenery_id: i32,
    pub at: Point,
    pub room: i32,
}

impl Lever {
    pub fn letter(&self) -> char {
        lever_name(self.index)
    }
}

impl fmt::Display for Lever {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Lever[index={}, sceneryId={}, at={}, room={}]", self.index, self.scenery_id, self.at, self.room)
    }
}

pub fn lever_name(i: i32) -> char {
    char::from(b'A' + i as u8)
}

/// The next step through the maze: a lever pull, or a door crossing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Move {
    Pull(Pull),
    Cross(Cross),
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Move::Pull(p) => p.fmt(f),
            Move::Cross(c) => c.fmt(f),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pull {
    pub lever: Lever,
}

impl fmt::Display for Pull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Pull[lever={}]", self.lever)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cross {
    pub door: Door,
    pub from: i32,
    pub to: i32,
}

impl Cross {
    pub fn near(&self) -> Point {
        self.door.flank_in(self.from)
    }
}

impl fmt::Display for Cross {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Cross[door={}, from={}, to={}]", self.door, self.from, self.to)
    }
}

/// The Draynor Manor basement of Ernest the Chicken as a puzzle: its rooms (the walking components the lever doors
/// join), its lever doors and its six levers, and a search for the next move from any room under any lever positions.
///
/// A lever pull toggles that lever between up and down for this player alone, and the ladder out resets all six,
/// which opens no door, as all up does. Each door opens only on its combinations ([`COMBINATIONS`]), and an opened
/// door moves the player to its far side. The rooms are found by flooding from door 30 at (226,3378), the one door the
/// server matches by its tile, so copies of these door ids elsewhere are not part of the maze.
///
/// Lever masks: bit `i` is lever `i` (A is 0), set when the lever is down.
///
/// Java's maze keeps the world's collision map for [`ErnestBasementMaze::room_of`]; here the caller passes it.
///
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ErnestTheChicken.java#L242>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ErnestTheChicken.java#L155>.
/// See <https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/authentic/quests/free/ErnestTheChicken.java#L534>.
#[derive(Debug)]
pub struct ErnestBasementMaze {
    rooms: Vec<Room>,
    doors: Vec<Door>,
    levers: Vec<Lever>,
    room_by_component: HashMap<i32, i32>,
}

/// `FLANK_ORDER`: by y, then by x.
fn flank_le(a: Point, q: Point) -> bool {
    (a.y, a.x) <= (q.y, q.x)
}

fn low(b: &boundary_locs::Loc) -> Point {
    if b.direction == 0 { Point::of(b.pos.x, b.pos.y - 1) } else { Point::of(b.pos.x - 1, b.pos.y) }
}

fn points(ps: &[Point]) -> String {
    let parts: Vec<String> = ps.iter().map(Point::to_string).collect();
    format!("[{}]", parts.join(", "))
}

impl ErnestBasementMaze {
    fn new(rooms: Vec<Room>, doors: Vec<Door>, levers: Vec<Lever>) -> ErnestBasementMaze {
        let mut room_by_component = HashMap::new();
        for r in &rooms {
            room_by_component.insert(r.component, r.index);
        }
        ErnestBasementMaze { rooms, doors, levers, room_by_component }
    }

    /// The basement of `env`'s world, or none when it has none. Panics when a lever is not placed in exactly one of
    /// its rooms.
    pub fn for_world(env: &ServerData) -> Option<ErnestBasementMaze> {
        let map = env.collision_map();
        let mut placed: Vec<&boundary_locs::Loc> = Vec::new();
        for b in env.boundary_locs() {
            let by_id = has_combinations(b.id) && b.id != SEED_DOOR;
            let seed = b.id == SEED_DOOR && b.pos.x == SEED_TILE.x && b.pos.y == SEED_TILE.y;
            if (by_id || seed) && (b.direction == 0 || b.direction == 1) {
                placed.push(b);
            }
        }
        let mut comps: Vec<i32> = Vec::new();
        let mut grew = true;
        let mut seeded = false;
        while grew {
            grew = false;
            for b in &placed {
                let high = Point::of(b.pos.x, b.pos.y);
                let low = low(b);
                let hc = map.component_id(high.x, high.y);
                let lc = map.component_id(low.x, low.y);
                if hc == 0 || lc == 0 || hc == lc {
                    continue;
                }
                let is_seed = b.id == SEED_DOOR;
                if (is_seed && !seeded) || comps.contains(&hc) || comps.contains(&lc) {
                    seeded |= is_seed;
                    for c in [hc, lc] {
                        if !comps.contains(&c) {
                            comps.push(c);
                            grew = true;
                        }
                    }
                }
            }
        }
        if comps.is_empty() {
            return None;
        }
        let mut anchors: Vec<(i32, Point)> = Vec::new();
        for b in &placed {
            let high = Point::of(b.pos.x, b.pos.y);
            let low = low(b);
            for p in [high, low] {
                let c = map.component_id(p.x, p.y);
                if comps.contains(&c) {
                    match anchors.iter_mut().find(|(k, _)| *k == c) {
                        Some((_, a)) => {
                            if !flank_le(*a, p) {
                                *a = p;
                            }
                        }
                        None => anchors.push((c, p)),
                    }
                }
            }
        }
        let mut ordered = anchors.clone();
        ordered.sort_by_key(|&(_, a)| (a.y, a.x));
        let mut rooms: Vec<Room> = Vec::new();
        for (c, anchor) in ordered {
            rooms.push(Room { index: rooms.len() as i32, component: c, anchor });
        }
        let mut room_of: HashMap<i32, i32> = HashMap::new();
        for r in &rooms {
            room_of.insert(r.component, r.index);
        }
        let mut doors: Vec<Door> = Vec::new();
        for b in &placed {
            let high = Point::of(b.pos.x, b.pos.y);
            let low = low(b);
            let hr = room_of.get(&map.component_id(high.x, high.y));
            let lr = room_of.get(&map.component_id(low.x, low.y));
            if let (Some(&hr), Some(&lr)) = (hr, lr)
                && hr != lr
            {
                doors.push(Door {
                    id: b.id,
                    wall: high,
                    dir: b.direction,
                    low_room: lr,
                    low_flank: low,
                    high_room: hr,
                    high_flank: high,
                });
            }
        }
        let mut levers: Vec<Lever> = Vec::new();
        for i in 0..LEVER_IDS.len() as i32 {
            match lever(env, map, &room_of, i) {
                Some(lever) => levers.push(lever),
                None => {
                    let values: Vec<Point> = anchors.iter().map(|&(_, a)| a).collect();
                    panic!(
                        "ERNEST MAZE: lever {} (scenery {}) is not placed in one room of the basement {}",
                        lever_name(i),
                        LEVER_IDS[i as usize],
                        points(&values)
                    );
                }
            }
        }
        Some(ErnestBasementMaze::new(rooms, doors, levers))
    }

    pub fn rooms(&self) -> &[Room] {
        &self.rooms
    }

    pub fn doors(&self) -> &[Door] {
        &self.doors
    }

    pub fn levers(&self) -> &[Lever] {
        &self.levers
    }

    /// The room `p` is in, or `-1` outside the basement; `map` is the world's the maze was derived from.
    pub fn room_of(&self, map: &CollisionMap, p: Point) -> i32 {
        self.room_by_component.get(&map.component_id(p.x, p.y)).copied().unwrap_or(-1)
    }

    /// The first move of a shortest way from `room`, under `levers`, into `target`, or none when already there or
    /// there is no way. A door is crossed only when every lever it reads is in the `sure` mask or has been pulled on
    /// the way, and never when its bit (its index in [`ErnestBasementMaze::doors`]) is in `excluded`. Ties go to the
    /// lower lever, then the earlier door.
    pub fn next(&self, room: i32, levers: i32, sure: i32, excluded: i32, target: i32) -> Option<Move> {
        let path = self.search(room, levers, sure, excluded, target)?;
        let &mv = path.first()?;
        if mv < LEVERS {
            return Some(Move::Pull(Pull { lever: self.levers[mv as usize] }));
        }
        let d = self.doors[(mv - LEVERS) as usize];
        Some(Move::Cross(Cross { door: d, from: room, to: d.across(room) }))
    }

    /// The number of moves of a shortest way, with every lever trusted, or `-1` when none.
    pub fn distance(&self, room: i32, levers: i32, target: i32) -> i32 {
        match self.search(room, levers, ALL_LEVERS, 0, target) {
            None => -1,
            Some(path) => path.len() as i32,
        }
    }

    pub fn index_of(&self, door: &Door) -> i32 {
        self.doors.iter().position(|d| d == door).map_or(-1, |i| i as i32)
    }

    fn search(&self, room: i32, levers: i32, sure: i32, excluded: i32, target: i32) -> Option<Vec<i32>> {
        if room == target {
            return Some(Vec::new());
        }
        let span = 1 << LEVERS;
        // A state is (room * 64 + levers) * 64 + sure; a move is a lever index, or LEVERS + a door index.
        let states = self.rooms.len() * (span * span) as usize;
        let mut parent = vec![-2i32; states];
        let mut via = vec![0i32; states];
        let start = (room * span + levers) * span + sure;
        parent[start as usize] = -1;
        let mut queue: VecDeque<i32> = VecDeque::new();
        queue.push_back(start);
        while let Some(s) = queue.pop_front() {
            let r = s / (span * span);
            let l = (s / span) % span;
            let k = s % span;
            if r == target {
                let mut moves = Vec::new();
                let mut at = s;
                while parent[at as usize] >= 0 {
                    moves.push(via[at as usize]);
                    at = parent[at as usize];
                }
                moves.reverse();
                return Some(moves);
            }
            for lv in &self.levers {
                if lv.room == r {
                    let bit = 1 << lv.index;
                    visit(&mut queue, &mut parent, &mut via, s, (r * span + (l ^ bit)) * span + (k | bit), lv.index);
                }
            }
            for (d, door) in self.doors.iter().enumerate() {
                let d = d as i32;
                let here = door.low_room == r || door.high_room == r;
                let trusted = (door.reads() & !k) == 0 && (excluded & (1 << d)) == 0;
                if here && trusted && door.opens(l) {
                    visit(&mut queue, &mut parent, &mut via, s, (door.across(r) * span + l) * span + k, LEVERS + d);
                }
            }
        }
        None
    }
}

fn lever(env: &ServerData, map: &CollisionMap, room_of: &HashMap<i32, i32>, i: i32) -> Option<Lever> {
    let mut found: Option<Lever> = None;
    for s in env.scenery_locs() {
        if s.id != LEVER_IDS[i as usize] {
            continue;
        }
        let mut room: Option<i32> = None;
        for e in enumerate_entries(map, s.pos.x, s.pos.y) {
            if let Some(&r) = room_of.get(&map.component_id(e.x, e.y)) {
                if room.is_some_and(|room| room != r) {
                    return None;
                }
                room = Some(r);
            }
        }
        if let Some(room) = room {
            if found.is_some() {
                return None;
            }
            found = Some(Lever { index: i, scenery_id: LEVER_IDS[i as usize], at: Point::of(s.pos.x, s.pos.y), room });
        }
    }
    found
}

fn visit(queue: &mut VecDeque<i32>, parent: &mut [i32], via: &mut [i32], from: i32, to: i32, mv: i32) {
    if parent[to as usize] == -2 {
        parent[to as usize] = from;
        via[to as usize] = mv;
        queue.push_back(to);
    }
}
