//! `WalkFileTest`: the walker's file, field by field and over the real worlds.
//!
//! `aTransportThatPricesItsFareInCodeIsRefused` keeps its first half: Java refuses a transport that overrides
//! `consumes` by reflection, which Rust cannot see; `declared_fares` returns the clauses.

use std::sync::OnceLock;

use fastrsc_game_data::data::item_id;
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::landscape as raw_sector;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{
    self, FLOOR_COUNT, FLOOR_HEIGHT, HEIGHT, LOAD_REGION_X_FROM, LOAD_REGION_X_TO, LOAD_REGION_Y_FROM,
    LOAD_REGION_Y_TO, WALL_EAST, WALL_WEST, WIDTH,
};
use fastrsc_java::random::{Lcg, Random};
use fastrsc_nav::cache::NavCaches;
use fastrsc_nav::engine::DangerPlane;
use fastrsc_nav::pathfinder::Pathfinder;
use fastrsc_nav::transports::banks;
use fastrsc_nav::transports::engage_spec::{self, Action, EngageSpec, ItemSelector, Target};
use fastrsc_nav::walkfile::walk_file::{
    self, Bank, Banker, Consumable, Entry, Fact, FareClause, Items, Refusal, SceneryDef, TRAIT_BATCHING, Transport,
    WalkFile,
};

use crate::real_defs::{self, COLESLAW};

fn pathfinder() -> &'static Pathfinder<'static> {
    static PF: OnceLock<Pathfinder<'static>> = OnceLock::new();
    PF.get_or_init(|| Pathfinder::load(real_defs::server_data(), NavCaches::none()).expect("the pathfinder"))
}

fn pathfinder_of(world: &str) -> Pathfinder<'static> {
    Pathfinder::load(real_defs::server_data_of(world), NavCaches::none()).expect("the pathfinder")
}

fn walk_file(data: &ServerData, pf: &Pathfinder<'_>) -> WalkFile {
    WalkFile::of(data, pf).expect("the walk file")
}

#[test]
fn a_small_world_writes_the_bytes_the_walker_reads() {
    let mut loc_mask = vec![0u8; 16 * 16];
    loc_mask[17] = 0x40;
    let file = WalkFile {
        width: 16,
        height: 16,
        floor_height: 8,
        traits: TRAIT_BATCHING,
        steps: vec![0xFF; 16 * 16],
        reach: vec![0x5A; 3 * 16 * 16],
        mask: vec![0x41; 16 * 16],
        loc_mask,
        scenery: vec![SceneryDef { width: 1, height: 2, typ: 1 }, SceneryDef { width: 0, height: 6, typ: 3 }],
        door_types: vec![0, 1, 1],
        facts: vec![Fact {
            kind: 2,
            kind_name: "WEAR".to_string(),
            item: 5,
            skill: -1,
            threshold: 1,
            cache_key: String::new(),
            on_foot: false,
            all_eligible: true,
            refuses_notes: true,
        }],
        regions: vec![],
        consumables: vec![
            Consumable { id: -1, item: 597, uses_key: "charged_ds_amulet".to_string(), per_item: 4 },
            Consumable { id: 5, item: 5, uses_key: String::new(), per_item: 0 },
        ],
        transports: vec![Transport {
            name: "d".to_string(),
            kind: "Door".to_string(),
            cost: 30,
            price: 0,
            gate: vec![2, 0],
            on_foot: false,
            all_eligible: true,
            fares: vec![FareClause { when: vec![0], id: -1, count: 1 }, FareClause { when: vec![], id: 5, count: 3 }],
            boundary: None,
            scenery: None,
            region: -1,
            landing: None,
            entries: vec![Entry { entry: Point::of(1, 2), landing: Point::of(1, 3) }],
            engage: Some(EngageSpec::sequence(
                Action::UseItem(ItemSelector::BestCutter),
                Target::Scenery(engage_spec::Scenery { object_id: 40, x: 1, y: 2, also_ids: vec![41] }),
                vec![vec!["yes".to_string(), "ok".to_string()], vec!["go".to_string()]],
            )),
            worn_apart: vec![5, 6],
        }],
        banks: vec![
            Bank { tile: Point::of(3, 4), chest: Some(Point::of(5, 6)), staff: vec![Banker { index: 70, id: 95 }] },
            Bank { tile: Point::of(7, 8), chest: None, staff: vec![] },
        ],
        refusals: vec![Refusal { kind_name: "WEAR".to_string(), banned: vec![10, 11], noted: vec![12] }],
        items: Items { knife: 13, melee_weapons: vec![14], meals: vec![15, 16] },
        danger_ladder: vec![21],
        danger: vec![DangerPlane { x0: 0, y0: 0, base: plane(7), ceiling: plane(21), exposure: exposure_at(66) }],
    };

    // The documented layout, field by field.
    let mut b = Vec::new();
    b.extend_from_slice(b"RSCWALKA");
    ints(&mut b, &[16, 16, 8, 1]);
    b.extend_from_slice(&[0xFF; 16 * 16]);
    b.extend_from_slice(&[0x5A; 3 * 16 * 16]);
    b.extend_from_slice(&[0x41; 16 * 16]);
    b.extend_from_slice(&file.loc_mask);
    ints(&mut b, &[2]);
    b.extend_from_slice(&[1, 2, 1, 0, 6, 3]);
    ints(&mut b, &[3]);
    b.extend_from_slice(&[0, 1, 1]);
    ints(&mut b, &[1]);
    b.push(2);
    str(&mut b, "WEAR");
    ints(&mut b, &[5, -1, 1]);
    str(&mut b, "");
    b.extend_from_slice(&[0, 1, 1]);
    ints(&mut b, &[0]);
    // A charge: its holder, the cache int counting its uses, the charges an item holds; then an item.
    ints(&mut b, &[2, -1, 597]);
    str(&mut b, "charged_ds_amulet");
    ints(&mut b, &[4, 5]);
    ints(&mut b, &[1]);
    str(&mut b, "d");
    str(&mut b, "Door");
    ints(&mut b, &[30, 0, 2, 2, 0]);
    b.extend_from_slice(&[0, 1]);
    // One charge while fact 0 holds, and three of item 5 always.
    b.push(2);
    ints(&mut b, &[1, 0, -1, 1, 0, 5, 3]);
    ints(&mut b, &[-1, -1, -1, -1, -1, -1, -1, -1, -1, 1, 1, 2, 1, 3]);
    // Declared, at scenery 40 or 41 on (1, 2), the best cutter used on it from the entry, two menus in order.
    b.extend_from_slice(&[2, 0]);
    ints(&mut b, &[40, 1, 2]);
    b.push(1);
    ints(&mut b, &[41]);
    b.push(2);
    ints(&mut b, &[-1]);
    b.extend_from_slice(&[0, 1, 1, 2, 2]);
    str(&mut b, "yes");
    str(&mut b, "ok");
    b.push(1);
    str(&mut b, "go");
    // Items 5 and 6 worn apart.
    b.push(1);
    ints(&mut b, &[5, 6]);
    ints(&mut b, &[2, 3, 4, 5, 6]);
    b.push(1);
    ints(&mut b, &[70, 95, 7, 8, -1, -1]);
    b.push(0);
    ints(&mut b, &[1]);
    str(&mut b, "WEAR");
    ints(&mut b, &[2, 10, 11, 1, 12]);
    ints(&mut b, &[13, 1, 14, 2, 15, 16]);
    ints(&mut b, &[1, 21, 1, 0, 0]);
    for i in 0..64 * 64 {
        b.push(if i == 65 { 7 } else { 0 });
        b.extend_from_slice(&(if i == 65 { 21u16 } else { 0 }).to_be_bytes());
        b.extend_from_slice(&(if i == 66 { 0xFFFFu16 } else { 0 }).to_be_bytes());
    }

    assert_eq!(b, bytes(&file));
}

#[test]
fn a_region_transport_writes_its_landing_and_boundary_and_anchor() {
    let file = WalkFile {
        width: 8,
        height: 8,
        floor_height: 8,
        traits: 0,
        steps: vec![0; 64],
        reach: vec![0; 3 * 64],
        mask: vec![0; 64],
        loc_mask: vec![0; 64],
        scenery: vec![],
        door_types: vec![],
        facts: vec![],
        regions: vec![vec![0; 8]],
        consumables: vec![],
        transports: vec![Transport {
            name: "t".to_string(),
            kind: "Teleport".to_string(),
            cost: 50,
            price: 7,
            gate: vec![0],
            on_foot: true,
            all_eligible: true,
            fares: vec![],
            boundary: Some(engage_spec::Boundary { boundary_id: 9, x: 1, y: 2, dir: 3 }),
            scenery: Some(Point::of(4, 5)),
            region: 0,
            landing: Some(Point::of(6, 7)),
            entries: vec![],
            engage: None,
            worn_apart: vec![],
        }],
        banks: vec![Bank { tile: Point::of(2, 3), chest: None, staff: vec![] }],
        refusals: vec![],
        items: Items { knife: 1, melee_weapons: vec![], meals: vec![] },
        danger_ladder: vec![],
        danger: vec![],
    };
    let written = bytes(&file);
    let mut r = Reader { b: &written, at: 8 + 16 + 64 + 3 * 64 + 2 * 64 + 4 + 4 + 4 + 4 + 8 + 4 + 4 };
    assert_eq!("t", r.str());
    assert_eq!("Teleport", r.str());
    assert_eq!(vec![50, 7, 1, 0], r.ints(4));
    assert_eq!(vec![1, 1, 0], vec![r.byte(), r.byte(), r.byte()], "usable, no fare");
    assert_eq!(vec![9, 1, 2, 3, 4, 5, 0, 6, 7, 0], r.ints(10));
    assert_eq!(0, r.byte(), "taken by its own code");
    assert_eq!(0, r.byte(), "no items worn apart");
    assert_eq!(vec![1, 2, 3, -1, -1], r.ints(5));
    assert_eq!(0, r.byte(), "no bankers");
    assert_eq!(vec![0, 1, 0, 0, 0, 0], r.ints(6));
    assert_eq!(written.len(), r.at);
}

#[test]
fn the_real_world_writes_every_transport_a_step_per_tile_and_its_defs() {
    let data = real_defs::server_data();
    let pf = pathfinder();
    let file = walk_file(data, pf);
    assert_eq!((WIDTH * HEIGHT) as usize, file.steps.len());
    assert_eq!(3 * (WIDTH * HEIGHT) as usize, file.reach.len());
    assert_eq!(walk_file::mask(data, false), file.mask);
    assert_eq!(walk_file::mask(data, true), file.loc_mask);
    assert_defs_and_traits(data, &file);
    assert_eq!(pf.transports().len(), file.transports.len());
    assert!(!file.regions.is_empty(), "teleports are cast from a region");
    for t in &file.transports {
        assert!(
            if t.region >= 0 { t.landing.is_some() && t.entries.is_empty() } else { t.landing.is_none() },
            "{}",
            t.name
        );
        assert!(t.cost >= 0, "{}", t.name);
        if let Some(landing) = t.landing {
            assert!(on_map(landing), "{}", t.name);
        }
        for e in &t.entries {
            assert!(on_map(e.entry) && on_map(e.landing), "{} {:?}", t.name, e);
        }
        for &op in &t.gate {
            assert!(op >= 0, "{}", t.name);
        }
    }
    let written = bytes(&file);
    let mut r = Reader { b: &written, at: 8 };
    assert_eq!(vec![WIDTH, HEIGHT, FLOOR_HEIGHT, 0], r.ints(4));
    assert!(!file.danger_ladder.is_empty() && !file.danger.is_empty(), "aggressive NPCs make danger");
    let danger = 4 + 4 * file.danger_ladder.len() + 4 + file.danger.len() * (8 + 64 * 64 * 5);
    let items = &file.items;
    let item_bytes = 4 + 4 + 4 * items.melee_weapons.len() + 4 + 4 * items.meals.len();
    let mut tail = Reader { b: &written, at: written.len() - danger - item_bytes };
    assert_eq!(item_id::KNIFE, tail.int());
    assert_eq!(items.melee_weapons.len() as i32, tail.int());
    assert!(!items.melee_weapons.is_empty() && !items.meals.is_empty(), "melee weapons and meals");
    assert_eq!(banks::tiles(data).len(), file.banks.len());
    assert!(file.banks.iter().all(|b| b.chest.is_some() || !b.staff.is_empty()), "every bank stop opens");
    assert!(!file.refusals.is_empty(), "a gate refuses carried gear");
    for (i, t) in pf.transports().iter().enumerate() {
        assert_eq!(t.engage_spec(), file.transports[i].engage, "{}", t.name());
    }
}

/// Each transport carries the pairs of items its gate wants worn that displace each other, in both worlds: the guard's
/// door in the Black Knights' Fortress takes either iron chain mail, both worn on the body.
#[test]
fn the_items_a_gate_wants_worn_that_displace_each_other_are_written_in_pairs() {
    let mut apart = 0;
    let mut guard = 0;
    let coleslaw = pathfinder_of(COLESLAW);
    for pf in [pathfinder(), &coleslaw] {
        let data = pf.server_data();
        let file = walk_file(data, pf);
        for (i, t) in pf.transports().iter().enumerate() {
            let pairs = &file.transports[i].worn_apart;
            let worn = t.worn_gate();
            for k in (0..pairs.len()).step_by(2) {
                assert!(worn.contains(&pairs[k]) && worn.contains(&pairs[k + 1]), "{}", t.name());
                assert!(
                    data.displaces(pairs[k], pairs[k + 1]) || data.displaces(pairs[k + 1], pairs[k]),
                    "{}",
                    t.name()
                );
            }
            if t.name().starts_with("DOOR_BLACK_KNIGHT_GUARD") && worn.contains(&item_id::IRON_CHAIN_MAIL_BODY) {
                let mut sorted = pairs.clone();
                sorted.sort_unstable();
                assert_eq!(vec![item_id::IRON_CHAIN_MAIL_BODY, item_id::IRON_CHAIN_MAIL_TOP], sorted, "{}", t.name());
                guard += 1;
            }
            apart += pairs.len() / 2;
        }
    }
    assert!(apart > 0, "a gate wants items worn apart");
    assert!(guard > 0, "the Black Knights' Fortress guard door wants either chain mail worn");
}

/// The loc mask is a part of the mask: the static locs stamp many tiles, and the landscape's walls and terrain the
/// mask alone. A generic free door the map reads open stands closed in both, as the server spawns it.
#[test]
fn the_loc_mask_is_a_part_of_the_mask_with_the_free_doors_closed() {
    let data = real_defs::server_data();
    let map = data.collision_map();
    let mask = walk_file::mask(data, false);
    let loc_mask = walk_file::mask(data, true);
    // Boundary 2, a door any player opens, on the east edge of (114, 523).
    let door = (523 * WIDTH + 114) as usize;
    assert_eq!(0, map.flags(114, 523) & WALL_EAST);
    assert_eq!(WALL_EAST, i32::from(mask[door]) & WALL_EAST);
    assert_eq!(WALL_EAST, i32::from(loc_mask[door]) & WALL_EAST);
    assert_eq!(WALL_WEST, i32::from(mask[door - 1]) & WALL_WEST);
    let mut locs = 0;
    let mut landscape = 0;
    for i in 0..mask.len() {
        assert_eq!(0, loc_mask[i] & !mask[i], "{},{}", i as i32 % WIDTH, i as i32 / WIDTH);
        locs += i32::from(loc_mask[i] != 0);
        landscape += i32::from(mask[i] & !loc_mask[i] != 0);
    }
    assert!(locs > 10_000, "static locs stamp the map: {locs}");
    assert!(landscape > 10_000, "the landscape blocks without locs: {landscape}");
}

/// What `mask` reads the server's mask by holds in both worlds' landscapes: a tile is `in_sector` exactly when a loaded
/// sector holds it, and no wall of a sector lies on a floor's seam, so the seam's walls are the map's own seal. One of
/// the worlds leaves some tiles in no sector.
#[test]
fn in_sector_is_exact_and_no_landscape_wall_lies_on_a_seam() {
    let mut unloaded = 0;
    for (world, data) in [("authentic", real_defs::server_data()), (COLESLAW, real_defs::server_data_of(COLESLAW))] {
        let map = data.collision_map();
        let mut loaded = vec![false; (WIDTH * HEIGHT) as usize];
        let mut seam_walls = 0;
        let landscape = data.world().open_landscape(&ServerConf::resolve().expect("conf")).expect("the landscape");
        let region = raw_sector::REGION_SIZE as i32;
        for floor in 0..FLOOR_COUNT {
            for rx in LOAD_REGION_X_FROM..=LOAD_REGION_X_TO {
                for ry in LOAD_REGION_Y_FROM..=LOAD_REGION_Y_TO {
                    let Some(s) = landscape.sector(floor, rx, ry).expect("a sector") else { continue };
                    for i in 0..raw_sector::SIZE as i32 {
                        let bx = (rx - LOAD_REGION_X_FROM) * region + i / region;
                        let by = (ry - LOAD_REGION_Y_FROM) * region + floor * FLOOR_HEIGHT + i % region;
                        if !map.in_bounds(bx, by) {
                            continue;
                        }
                        loaded[(by * WIDTH + bx) as usize] = true;
                        let wall = i32::from(s.vertical_wall[i as usize]);
                        if by > 0 && by % FLOOR_HEIGHT == 0 && wall > 0 && data.door_defs().collides(wall - 1) {
                            seam_walls += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(0, seam_walls, "{world}: landscape walls on a seam");
        for (i, &l) in loaded.iter().enumerate() {
            let (x, y) = (i as i32 % WIDTH, i as i32 / WIDTH);
            assert_eq!(l, map.in_sector(x, y), "{world} {x},{y}");
            unloaded += i32::from(!l);
        }
    }
    assert!(unloaded > 0, "some tiles lie in no sector");
}

/// Every fare is written as its clauses, each spending one of the file's consumables: a rub of the dragonstone amulet
/// one of its charges, an Al Kharid toll ten coins until Prince Ali is far enough on.
#[test]
fn fares_are_written_as_clauses_over_the_file_consumables() {
    let pf = pathfinder();
    let file = walk_file(pf.server_data(), pf);
    let ids: Vec<i32> = file.consumables.iter().map(|c| c.id).collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, ids, "ascending");
    assert_eq!(
        Consumable {
            id: -1,
            item: item_id::CHARGED_DRAGONSTONE_AMULET,
            uses_key: "charged_ds_amulet".to_string(),
            per_item: 4
        },
        file.consumables[0]
    );
    let mut paying = 0;
    for (i, t) in pf.transports().iter().enumerate() {
        let w = &file.transports[i];
        assert_eq!(t.fares().len(), w.fares.len(), "{}", t.name());
        for c in &w.fares {
            assert!(ids.contains(&c.id), "{} spends {}", t.name(), c.id);
            assert!(c.count > 0, "{}", t.name());
            for &op in &c.when {
                assert!(op >= 0, "{}", t.name());
            }
        }
        paying += i32::from(!w.fares.is_empty());
        if t.name().starts_with("DRAGONSTONE_AMULET_") {
            assert_eq!(1, w.fares.len(), "{}", t.name());
            assert_eq!(-1, w.fares[0].id, "{}", t.name());
            assert_eq!(1, w.fares[0].count, "{}", t.name());
        }
    }
    assert!(paying > 50, "most consuming transports are fare clauses: {paying}");
}

#[test]
fn a_transport_that_prices_its_fare_in_code_is_refused() {
    let shantay = pathfinder()
        .transports()
        .iter()
        .find(|t| t.name().starts_with("SHANTAY_PASS_INTO_DESERT"))
        .expect("the Shantay Pass");
    assert_eq!(shantay.fares(), walk_file::declared_fares(shantay.as_ref()));
}

/// The defs are the game data's, by id, and only Coleslaw batches.
fn assert_defs_and_traits(data: &ServerData, file: &WalkFile) {
    assert_eq!(data.object_defs().size() as usize, file.scenery.len());
    for (id, s) in file.scenery.iter().enumerate() {
        let d = data.object_defs().get(id as i32).expect("an object def");
        assert_eq!(SceneryDef { width: d.width, height: d.height, typ: d.typ }, *s, "scenery {id}");
    }
    assert_eq!(data.door_defs().size() as usize, file.door_types.len());
    for (id, &t) in file.door_types.iter().enumerate() {
        assert_eq!(data.door_defs().door_type(id as i32), i32::from(t), "boundary {id}");
    }
    assert_eq!(1, file.door_types[2], "a door blocks");
    assert_eq!(0, file.traits);
    assert_eq!(TRAIT_BATCHING, walk_file::traits(real_defs::server_data_of(COLESLAW).world()));
}

#[test]
fn only_tiles_a_character_can_be_on_keep_their_steps() {
    let pf = pathfinder();
    let map = pf.server_data().collision_map();
    let all = map.static_steps();
    let kept = walk_file::reachable_steps(pf).expect("the steps");
    let respawn = (648 * WIDTH + 120) as usize;
    let blocked_landing = (111 * WIDTH + 301) as usize;
    let fisher_realm = (27 * WIDTH + 398) as usize;
    let grand_tree = (449 * WIDTH + 701) as usize;
    assert!(map.fully_blocked(301, 111));
    for tile in [respawn, blocked_landing, fisher_realm, grand_tree] {
        assert!(all[tile] != 0, "{},{}", tile as i32 % WIDTH, tile as i32 / WIDTH);
    }
    assert_eq!(all[respawn], kept[respawn]);
    assert_eq!(all[blocked_landing], kept[blocked_landing]);
    assert_eq!(all[fisher_realm], kept[fisher_realm], "the Holy Grail's Titan puts a player down in the Fisher Realm");
    assert_eq!(0, kept[grand_tree], "no start, transport or plugin placement leads to (701, 449)");
}

/// Each reach plane's bit is the server's checkAdjacentDistance with its flags, from every tile to each neighbour on
/// its floor. Low fences let a projectile through: somewhere the planes disagree.
#[test]
fn the_reach_planes_are_the_servers_reach_from_each_tile() {
    let map = real_defs::collision_map();
    let reach = walk_file::reach(map);
    let tiles = WIDTH * HEIGHT;
    let mut r = Lcg::new(7);
    let mut checked = 0;
    let mut differ = false;
    while checked < 20_000 {
        let i = r.next_int_bound(tiles);
        let (x, y) = (i % WIDTH, i / WIDTH);
        let mut bit = 0;
        for d in 0..9 {
            if d == 4 {
                continue;
            }
            let nx = x + d % 3 - 1;
            let ny = y + d / 3 - 1;
            for k in 0..3 {
                let flags = walk_file::REACH_FLAGS[k];
                let want = map.in_bounds(nx, ny)
                    && ny / FLOOR_HEIGHT == y / FLOOR_HEIGHT
                    && map.check_adjacent_distance(
                        x,
                        y,
                        nx,
                        ny,
                        flags.ignore_projectile_allowed,
                        flags.want_diag_check,
                        None,
                    );
                let got = reach[(k as i32 * tiles + i) as usize] & (1 << bit) != 0;
                assert_eq!(want, got, "{x},{y} to {nx},{ny}");
            }
            differ |= (reach[i as usize] ^ reach[(tiles + i) as usize]) & (1 << bit) != 0;
            bit += 1;
        }
        checked += 1;
    }
    assert!(differ, "a projectile passes somewhere a walk-to-mob reach does not, or the other way");
}

fn on_map(p: Point) -> bool {
    p.x >= 0 && p.x < collision_map::WIDTH && p.y >= 0 && p.y < collision_map::HEIGHT
}

fn bytes(file: &WalkFile) -> Vec<u8> {
    let mut out = Vec::new();
    file.write(&mut out).expect("written");
    out
}

fn ints(o: &mut Vec<u8>, vs: &[i32]) {
    for v in vs {
        o.extend_from_slice(&v.to_be_bytes());
    }
}

fn str(o: &mut Vec<u8>, s: &str) {
    o.extend_from_slice(&(s.len() as u16).to_be_bytes());
    o.extend_from_slice(s.as_bytes());
}

/// A `ByteBuffer` over the written file.
struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> i32 {
        let v = i32::from(self.b[self.at] as i8);
        self.at += 1;
        v
    }

    fn int(&mut self) -> i32 {
        let v = i32::from_be_bytes(self.b[self.at..self.at + 4].try_into().expect("4 bytes"));
        self.at += 4;
        v
    }

    fn ints(&mut self, n: usize) -> Vec<i32> {
        (0..n).map(|_| self.int()).collect()
    }

    fn str(&mut self) -> String {
        let n = i16::from_be_bytes([self.b[self.at], self.b[self.at + 1]]) as usize;
        self.at += 2;
        let s = String::from_utf8(self.b[self.at..self.at + n].to_vec()).expect("UTF-8");
        self.at += n;
        s
    }
}

/// A cluster's exposure with only tile `i` exposed, to any level.
fn exposure_at(i: usize) -> Vec<i16> {
    let mut p = vec![0i16; 64 * 64];
    p[i] = -1;
    p
}

/// A cluster's plane with `value` on tile (1, 1) and nothing elsewhere.
fn plane(value: i16) -> Vec<i16> {
    let mut p = vec![0i16; 64 * 64];
    p[65] = value;
    p
}
