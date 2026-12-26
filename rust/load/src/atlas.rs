//! `Atlas`: where each activity happens, read once from a realm's world image: the rocks, trees, fishing spots, stalls,
//! NPC camps, pickpocket marks and talkers of the ground floor outside the wilderness, gathered into sites of a 16-tile
//! cell; each site's nearest reachable bank and the route there and back; the banks as towns, and the routes between
//! neighbouring towns. Clients only read it.

use crate::grid::{self, Grid};
use fastrsc_java::string::{compare_to, equals_ignore_case, to_lower_case};
use fastrsc_world::WorldImage;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Kind {
    Mine,
    Chop,
    Fish,
    Stall,
    Pickpocket,
    Fight,
    Talk,
    Town,
}

impl Kind {
    pub const ALL: [Kind; 8] =
        [Kind::Mine, Kind::Chop, Kind::Fish, Kind::Stall, Kind::Pickpocket, Kind::Fight, Kind::Talk, Kind::Town];

    /// `Enum.name()`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Mine => "MINE",
            Kind::Chop => "CHOP",
            Kind::Fish => "FISH",
            Kind::Stall => "STALL",
            Kind::Pickpocket => "PICKPOCKET",
            Kind::Fight => "FIGHT",
            Kind::Talk => "TALK",
            Kind::Town => "TOWN",
        }
    }

    /// `Kind.valueOf(name)`.
    pub fn value_of(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }

    pub fn ordinal(self) -> usize {
        self as usize
    }
}

/// A target: a scenery tile (with the command that works it and the level it needs), or an NPC id.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Target {
    pub tile: i32,
    pub id: i32,
    pub command: i32,
    pub level: i32,
}

/// A site: where its players stand, what they work, the bank they use (None: they drop what they gather) and its
/// routes, and its rank by distance to a bank (0 nearest), which crowding weights.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Site {
    pub kind: Kind,
    pub name: String,
    pub start: i32,
    pub targets: Vec<Target>,
    pub bank_tile: i32,
    pub to_bank: Option<Vec<i32>>,
    pub from_bank: Option<Vec<i32>>,
    pub rank: i32,
}

const CELL: i32 = 16;

/// NPCs whose dialogue is a menu or two and stays where it is (no travel, no fight).
const TALKERS: [&str; 49] = [
    "man",
    "woman",
    "hans",
    "shopkeeper",
    "shop assistant",
    "bartender",
    "barmaid",
    "cook",
    "doric",
    "romeo",
    "juliet",
    "apothecary",
    "gertrude",
    "aggie",
    "baraek",
    "horvik",
    "lowe",
    "zaff",
    "thessalia",
    "bob",
    "gerrant",
    "wydin",
    "betty",
    "brian",
    "louie legs",
    "ranael",
    "harry",
    "arhein",
    "gaius",
    "dommik",
    "zeke",
    "peksa",
    "thurgo",
    "wayne",
    "herquin",
    "rommik",
    "grum",
    "jiminua",
    "frincos",
    "jakut",
    "fishing tutor",
    "father aereck",
    "guide",
    "monk",
    "drunken man",
    "tramp",
    "valaine",
    "scavvo",
    "hickton",
];

/// Pickpocketing's level per mark (Thieving.java's `Pickpocket`), by name.
const MARKS: [(&str, i32); 12] = [
    ("man", 1),
    ("woman", 1),
    ("farmer", 10),
    ("warrior", 25),
    ("warrior woman", 25),
    ("workman", 25),
    ("rogue", 32),
    ("guard", 40),
    ("knight", 55),
    ("watchman", 65),
    ("paladin", 70),
    ("hero", 80),
];

pub struct Atlas {
    pub image: Arc<WorldImage>,
    pub grid: Grid,
    /// By kind, in the order the kinds were first found, the towns last.
    pub sites: Vec<(Kind, Vec<Arc<Site>>)>,
    /// Bankers' NPC ids.
    pub bankers: HashSet<i32>,
    /// Towns (the banks).
    pub towns: Vec<Arc<Site>>,
    /// Their neighbours' routes: `routes[i].get(j)` from town i to j, in a Java `HashMap`'s order.
    pub routes: Vec<fastrsc_java::HashMap<i32, Vec<i32>>>,
    /// The townsfolk's spawn tiles: where the idle crowd stands, as before.
    pub homes: Vec<i32>,
    bank_stands: Vec<[i32; 2]>,
}

/// Cells by kind, each kind's in insertion order, as a `LinkedHashMap<Kind, LinkedHashMap<Long, List<Target>>>`.
#[derive(Default)]
struct Cells {
    kinds: Vec<KindCells>,
}

/// One kind's cells in insertion order, and each cell's place among them.
type KindCells = (Kind, Vec<(i64, Vec<Target>)>, HashMap<i64, usize>);

impl Cells {
    fn add(&mut self, k: Kind, tile: i32, t: Target) {
        let key = ((grid::x(tile) / CELL) as i64) << 32 | (grid::y(tile) / CELL) as i64;
        let ki = match self.kinds.iter().position(|e| e.0 == k) {
            Some(i) => i,
            None => {
                self.kinds.push((k, Vec::new(), HashMap::new()));
                self.kinds.len() - 1
            }
        };
        let (_, cells, index) = &mut self.kinds[ki];
        let ci = *index.entry(key).or_insert_with(|| {
            cells.push((key, Vec::new()));
            cells.len() - 1
        });
        cells[ci].1.push(t);
    }
}

/// The ground floor outside the wilderness (NpcAi.wildernessLevel).
pub fn usable(x: i32, y: i32) -> bool {
    y > 0 && y < grid::H && x > 0 && x < grid::W && fastrsc_server::npc::npc_ai::wilderness_level(x, y) == 0
}

fn eq_ic(a: &str, b: Option<&String>) -> bool {
    b.is_some_and(|b| equals_ignore_case(a, b))
}

impl Atlas {
    pub fn new(image: Arc<WorldImage>) -> Atlas {
        let grid = Grid::new(&image.landscape);
        let mut a = Atlas {
            image: image.clone(),
            grid,
            sites: Vec::new(),
            bankers: HashSet::new(),
            towns: Vec::new(),
            routes: Vec::new(),
            homes: Vec::new(),
            bank_stands: Vec::new(),
        };
        let defs = &image.definitions;
        for (i, d) in defs.npcs.iter().enumerate() {
            if d.name.as_deref().is_some_and(|n| to_lower_case(n).contains("banker")) {
                a.bankers.insert(i as i32);
            }
        }
        let mut bank_tiles: Vec<[i32; 2]> = Vec::new();
        for n in &image.spawns.npcs {
            if usable(n.start_x, n.start_y) && a.bankers.contains(&n.id) {
                bank_tiles.push([n.start_x, n.start_y]);
            }
            if usable(n.start_x, n.start_y) && (n.id == 11 || a.bankers.contains(&n.id)) {
                let t = a.grid.nearest_standable(n.start_x, n.start_y, 2);
                if t >= 0 {
                    a.homes.push(t);
                }
            }
        }
        a.build_towns(bank_tiles);
        let mut cells = Cells::default();
        for s in &image.spawns.scenery {
            if s.r#type != 0 || !usable(s.x, s.y) {
                continue;
            }
            let d = if s.id >= 0 && (s.id as usize) < defs.game_objects.len() {
                Some(&defs.game_objects[s.id as usize])
            } else {
                None
            };
            let mine = defs.object_mining.get(&s.id);
            let wood = defs.object_woodcutting.get(&s.id);
            let fish = defs.object_fishing.get(&s.id);
            let tile = grid::pack(s.x, s.y);
            if let Some(mine) = mine.filter(|m| m.ore_id > 0) {
                cells.add(Kind::Mine, tile, Target { tile, id: s.id, command: 1, level: mine.required_lvl });
            } else if let Some(wood) = wood {
                cells.add(Kind::Chop, tile, Target { tile, id: s.id, command: 1, level: wood.required_level });
            } else if let Some(fish) = fish {
                for (c, spot) in fish.iter().take(2).enumerate() {
                    let mut level = i32::MAX;
                    for f in spot.defs.as_ref().expect("a fishing spot's catches") {
                        level = level.min(f.required_level);
                    }
                    cells.add(Kind::Fish, tile, Target { tile, id: s.id, command: c as i32 + 1, level });
                }
            } else if let Some(d) = d
                && let Some(name) = &d.name
                && to_lower_case(name).contains("stall")
                && !equals_ignore_case(name, "empty stall")
            {
                let c = if eq_ic("steal from", d.command1.as_ref()) {
                    1
                } else if eq_ic("steal from", d.command2.as_ref()) {
                    2
                } else {
                    0
                };
                if c > 0 {
                    cells.add(Kind::Stall, tile, Target { tile, id: s.id, command: c, level: 5 });
                }
            }
        }
        for n in &image.spawns.npcs {
            if !usable(n.start_x, n.start_y) || n.id < 0 || n.id as usize >= defs.npcs.len() {
                continue;
            }
            let d = &defs.npcs[n.id as usize];
            let name = d.name.as_deref().map_or(String::new(), to_lower_case);
            let tile = grid::pack(n.start_x, n.start_y);
            let pick = if eq_ic("pickpocket", d.command1.as_ref()) {
                1
            } else if eq_ic("pickpocket", d.command2.as_ref()) {
                2
            } else {
                0
            };
            if pick > 0 {
                let level = MARKS.iter().find(|m| m.0 == name).map_or(50, |m| m.1);
                cells.add(Kind::Pickpocket, tile, Target { tile, id: n.id, command: pick, level });
            }
            if d.attackable && d.combat_level >= 2 && d.combat_level <= 40 && d.hits >= 3 && !a.bankers.contains(&n.id)
            {
                cells.add(Kind::Fight, tile, Target { tile, id: n.id, command: 0, level: d.combat_level });
            }
            if TALKERS.contains(&name.as_str()) {
                cells.add(Kind::Talk, tile, Target { tile, id: n.id, command: 0, level: 1 });
            }
        }
        for (kind, kind_cells, _) in cells.kinds {
            let mut out = Vec::new();
            for (key, targets) in kind_cells {
                if let Some(s) = a.site(kind, key, &targets) {
                    out.push(s);
                }
            }
            a.sites.push((kind, rank(out)));
        }
        a.sites.push((Kind::Town, a.towns.clone()));
        a
    }

    /// The sites of a kind, or None when none was found.
    pub fn sites_of(&self, k: Kind) -> Option<&Vec<Arc<Site>>> {
        self.sites.iter().find(|e| e.0 == k).map(|e| &e.1)
    }

    /// A cell's site: its start beside the first target it can reach, the targets reachable from there within 40
    /// steps, and the nearest bank within 160 steps. Fewer than `min` reachable targets make no site.
    fn site(&mut self, kind: Kind, key: i64, targets: &[Target]) -> Option<Site> {
        let min = match kind {
            Kind::Mine | Kind::Chop | Kind::Fight => 2,
            _ => 1,
        };
        let npc = matches!(kind, Kind::Pickpocket | Kind::Fight | Kind::Talk);
        let mut start = -1;
        for t in targets {
            start = if npc {
                self.grid.nearest_standable(grid::x(t.tile), grid::y(t.tile), 2)
            } else {
                self.beside(t.tile)
            };
            if start >= 0 {
                break;
            }
        }
        if start < 0 {
            return None;
        }
        self.grid.flood(start, 40);
        let mut reachable = Vec::new();
        for t in targets {
            let tx = grid::x(t.tile);
            let ty = grid::y(t.tile);
            let mut ok = false;
            'scan: for dy in -1..=1 {
                for dx in -1..=1 {
                    if self.grid.inside(tx + dx, ty + dy) && self.grid.reached(grid::pack(tx + dx, ty + dy)) >= 0 {
                        ok = true;
                        break 'scan;
                    }
                }
            }
            if ok {
                reachable.push(*t);
            }
        }
        if reachable.len() < min {
            return None;
        }
        let path = self.bank_path(start);
        let bank = path.as_ref().map_or(-1, |p| p[p.len() - 1]);
        let to = path.as_ref().map(|p| self.grid.waypoints(p));
        let back = path.as_ref().map(|p| self.grid.waypoints(&grid::reversed(p)));
        let name = format!(
            "{}@{},{}",
            to_lower_case(kind.name()),
            (key >> 32) * CELL as i64,
            (key & 0xFFFF_FFFF) * CELL as i64
        );
        let rank = path.as_ref().map_or(i32::MAX, |p| p.len() as i32);
        Some(Site { kind, name, start, targets: reachable, bank_tile: bank, to_bank: to, from_bank: back, rank })
    }

    /// A fixed job's site (the stress client's): its players start at `start`, work `targets`, and bank at the bank
    /// nearest `start` by path where `start` is on the ground floor and one is within reach; else they bank nowhere.
    pub fn job_site(&mut self, kind: Kind, name: &str, start: i32, targets: Vec<Target>) -> Site {
        let (x, y) = (grid::x(start), grid::y(start));
        let ground = self.grid.inside(x, y);
        let from = if ground { self.grid.nearest_standable(x, y, 3) } else { -1 };
        let path = if from >= 0 { self.bank_path(from) } else { None };
        let bank = path.as_ref().map_or(-1, |p| p[p.len() - 1]);
        let to = path.as_ref().map(|p| self.grid.waypoints(p));
        let back = path.as_ref().map(|p| self.grid.waypoints(&grid::reversed(p)));
        Site {
            kind,
            name: name.to_string(),
            start: if from >= 0 { from } else { start },
            targets,
            bank_tile: bank,
            to_bank: to,
            from_bank: back,
            rank: 0,
        }
    }

    /// A standable tile next to a scenery tile.
    fn beside(&self, tile: i32) -> i32 {
        let x = grid::x(tile);
        let y = grid::y(tile);
        const ORDER: [[i32; 2]; 8] = [[0, 1], [0, -1], [1, 0], [-1, 0], [1, 1], [-1, -1], [1, -1], [-1, 1]];
        for o in ORDER {
            if self.grid.standable(x + o[0], y + o[1]) {
                return grid::pack(x + o[0], y + o[1]);
            }
        }
        -1
    }

    /// The path to the nearest tile next to a banker's spawn with no wall between, 160 steps at most: a talk reaches a
    /// banker only from next to it (WalkToMobAction's radius 1, checkAdjacentDistance on the walls).
    fn bank_path(&mut self, start: i32) -> Option<Vec<i32>> {
        if self.bank_stands.is_empty() {
            return None;
        }
        let stands = std::mem::take(&mut self.bank_stands);
        let found = self.grid.path(
            start,
            |g, t| {
                let tx = grid::x(t);
                let ty = grid::y(t);
                stands.iter().any(|b| {
                    (b[0] - tx).abs() <= 1
                        && (b[1] - ty).abs() <= 1
                        && (b[0] != tx || b[1] != ty)
                        && g.can_step(tx, ty, b[0], b[1])
                })
            },
            160,
        );
        self.bank_stands = stands;
        found
    }

    /// The towns: one per cell of bankers, standing where its bankers can be talked to; each town's routes to the
    /// towns it reaches within 400 steps, its four nearest by path.
    fn build_towns(&mut self, bank_tiles: Vec<[i32; 2]>) {
        self.bank_stands.extend_from_slice(&bank_tiles);
        let mut by_cell: Vec<(i64, Vec<[i32; 2]>)> = Vec::new();
        let mut index: HashMap<i64, usize> = HashMap::new();
        for b in &bank_tiles {
            let key = ((b[0] / CELL) as i64) << 32 | (b[1] / CELL) as i64;
            let i = *index.entry(key).or_insert_with(|| {
                by_cell.push((key, Vec::new()));
                by_cell.len() - 1
            });
            by_cell[i].1.push(*b);
        }
        for (_, tiles) in &by_cell {
            let b = tiles[0];
            let mut stand = -1;
            // In front of the counter: a standable tile two from the banker that a flood from it can reach.
            'found: for r in 1..=3i32 {
                for dy in -r..=r {
                    for dx in -r..=r {
                        if dx.abs().max(dy.abs()) == r && self.grid.standable(b[0] + dx, b[1] + dy) && r >= 2 {
                            stand = grid::pack(b[0] + dx, b[1] + dy);
                            break 'found;
                        }
                    }
                }
            }
            if stand < 0 {
                continue;
            }
            self.towns.push(Arc::new(Site {
                kind: Kind::Town,
                name: format!("bank@{},{}", b[0], b[1]),
                start: stand,
                targets: vec![Target { tile: grid::pack(b[0], b[1]), id: 0, command: 0, level: 1 }],
                bank_tile: stand,
                to_bank: Some(vec![stand]),
                from_bank: Some(vec![stand]),
                rank: 0,
            }));
        }
        for i in 0..self.towns.len() {
            self.grid.flood(self.towns[i].start, 400);
            let mut reach: Vec<[i32; 2]> = Vec::new();
            for j in 0..self.towns.len() {
                let d = self.grid.reached(self.towns[j].start);
                if j != i && d > 0 {
                    reach.push([j as i32, d]);
                }
            }
            reach.sort_by_key(|a| a[1]);
            let mut out = fastrsc_java::HashMap::new();
            for r in reach.iter().take(4) {
                let j = r[0];
                let traced = self.grid.trace_to(self.towns[j as usize].start).expect("a town the flood reached");
                out.put(j, self.grid.waypoints(&traced));
            }
            self.routes.push(out);
        }
    }

    pub fn summary(&self) -> String {
        let mut b = String::new();
        for (k, sites) in &self.sites {
            let mut banked = 0;
            let mut targets = 0;
            for s in sites {
                if s.to_bank.is_some() {
                    banked += 1;
                }
                targets += s.targets.len();
            }
            b.push_str(&format!("{}: {} sites, {} targets, {} with a bank\n", k.name(), sites.len(), targets, banked));
        }
        let edges: usize = self.routes.iter().map(|r| r.len()).sum();
        b.push_str(&format!("towns {}, routes {}, homes {}\n", self.towns.len(), edges, self.homes.len()));
        b
    }
}

/// Sites in rank order, nearest a bank first, ties by name.
fn rank(mut s: Vec<Site>) -> Vec<Arc<Site>> {
    s.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| compare_to(&a.name, &b.name).cmp(&0)));
    s.into_iter()
        .enumerate()
        .map(|(i, mut x)| {
            x.rank = i as i32;
            Arc::new(x)
        })
        .collect()
}
