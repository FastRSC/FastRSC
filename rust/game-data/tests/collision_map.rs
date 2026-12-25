//! The collision map's and the server data's queries over the authentic world: nav's `StaticStepsTest`, translated,
//! and the answers `tests/java/CollisionMapVectors.java` froze from the Java into `tests/vectors/collision_map.txt`,
//! asked the same way here. They read the server conf tree [`ServerConf::resolve`] finds, as the Java does.

use std::sync::OnceLock;

use fastrsc_game_data::data::Location;
use fastrsc_game_data::geometry::targetable::Kind;
use fastrsc_game_data::geometry::{Area, Dest, Point, Rect, Targetable};
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{
    FULL_BLOCK_A, FULL_BLOCK_C, HEIGHT, PROJECTILE_PASS, WALL_EAST, WALL_NORTH, WALL_SOUTH, WIDTH,
};
use fastrsc_game_data::world::overlays::NONE;
use fastrsc_game_data::world::{CollisionMap, LocalOverlay, Overlays, TileOccupancy};
use fastrsc_game_data::world_profile::WorldProfile;

/// The authentic world, loaded once for every test of this binary, as nav's `RealDefs.serverData()`.
fn data() -> &'static ServerData {
    static DATA: OnceLock<ServerData> = OnceLock::new();
    DATA.get_or_init(|| {
        let conf = ServerConf::resolve().expect("the server conf tree");
        let world = WorldProfile::authentic();
        let landscape = world.open_landscape(&conf).expect("the landscape");
        ServerData::load(&conf, world, &landscape).expect("the server data")
    })
}

fn map() -> &'static CollisionMap {
    data().collision_map()
}

mod static_steps_test {
    use super::*;

    struct Nothing;

    impl LocalOverlay for Nothing {
        fn flags(&self, _: i32, _: i32) -> i32 {
            0
        }

        fn is_live(&self, _: i32, _: i32) -> bool {
            false
        }
    }

    #[test]
    fn every_baked_step_is_the_rules_answer() {
        let map = map();
        let mut wrong = Vec::new();
        let mut allowed: i64 = 0;
        for y in -1..=HEIGHT {
            for x in -1..=WIDTH {
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let baked = map.can_step(x, y, x + dx, y + dy);
                        if baked != map.can_step_through(x, y, x + dx, y + dy, Some(&Nothing), None) && wrong.len() < 20
                        {
                            wrong.push(format!("({x},{y}) -> ({},{}): baked {baked}", x + dx, y + dy));
                        }
                        allowed += i64::from(baked);
                    }
                }
            }
        }
        assert_eq!(Vec::<String>::new(), wrong);
        assert!(allowed > 1_000_000, "the map has walkable steps: {allowed}");
    }
}

mod java_vectors {
    use super::*;

    /// FNV-1a 64 over ints, each as its 4 little-endian bytes, as the generator hashes.
    struct Fnv {
        h: u64,
        n: i64,
        trues: i64,
    }

    impl Fnv {
        fn new() -> Fnv {
            Fnv { h: 0xcbf29ce484222325, n: 0, trues: 0 }
        }

        fn add(&mut self, v: i32) {
            for b in v.to_le_bytes() {
                self.h ^= u64::from(b);
                self.h = self.h.wrapping_mul(0x100000001b3);
            }
            self.n += 1;
        }

        fn bool(&mut self, b: bool) {
            self.add(i32::from(b));
            self.trues += i64::from(b);
        }

        fn points(&mut self, ps: &[Point]) {
            self.add(ps.len() as i32);
            for p in ps {
                self.add(p.x);
                self.add(p.y);
            }
        }

        fn point(&mut self, p: Option<Point>) {
            self.add(p.map_or(i32::MIN, |p| p.x));
            self.add(p.map_or(i32::MIN, |p| p.y));
        }

        fn line(&self, name: &str) -> String {
            format!("{name}\t{}\t{}\t{:x}", self.n, self.trues, self.h)
        }
    }

    #[derive(Debug)]
    struct Target {
        id: i32,
        x: i32,
        z: i32,
        kind: Kind,
        dir: i32,
    }

    impl Targetable for Target {
        fn id(&self) -> i32 {
            self.id
        }

        fn x(&self) -> i32 {
            self.x
        }

        fn z(&self) -> i32 {
            self.z
        }

        fn kind(&self) -> Kind {
            self.kind
        }

        fn dir(&self) -> i32 {
            self.dir
        }
    }

    /// Walls and blocks on a deterministic scatter, live in every other chunk.
    struct Scatter(i32);

    impl LocalOverlay for Scatter {
        fn flags(&self, x: i32, y: i32) -> i32 {
            match (x * 31 + y * 17 + self.0) % 13 {
                0 => WALL_NORTH,
                1 => WALL_EAST | WALL_SOUTH,
                2 => FULL_BLOCK_C,
                3 => FULL_BLOCK_A,
                4 => PROJECTILE_PASS,
                _ => 0,
            }
        }

        fn is_live(&self, x: i32, y: i32) -> bool {
            ((x >> 3) + (y >> 3)) & 1 == 0
        }
    }

    const A: Scatter = Scatter(0);
    const B: Scatter = Scatter(5);

    struct Ab;

    impl Overlays for Ab {
        fn walk_overlay(&self) -> Option<&dyn LocalOverlay> {
            Some(&A)
        }

        fn los_overlay(&self) -> Option<&dyn LocalOverlay> {
            Some(&B)
        }
    }

    fn occupied(x: i32, y: i32) -> bool {
        (x * 7 + y * 3) % 5 == 0
    }

    const REGIONS: [[i32; 4]; 8] = [
        [100, 620, 160, 680],
        [80, 480, 160, 540],
        [280, 520, 340, 580],
        [100, 1400, 150, 1450],
        [200, 3300, 250, 3350],
        [-1, -1, 8, 8],
        [WIDTH - 8, HEIGHT - 8, WIDTH, HEIGHT],
        [300, 935, 330, 955],
    ];

    fn in_regions(x: i32, y: i32) -> bool {
        REGIONS.iter().any(|r| x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3])
    }

    fn expected() -> Vec<String> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/collision_map.txt");
        std::fs::read_to_string(path).expect("the vectors").lines().map(str::to_string).collect()
    }

    fn java_name(debug: &str) -> String {
        let mut out = String::new();
        for (i, c) in debug.chars().enumerate() {
            if c.is_ascii_uppercase() && i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_uppercase());
        }
        out
    }

    fn java_list(v: &[i32]) -> String {
        format!("[{}]", v.iter().map(i32::to_string).collect::<Vec<_>>().join(", "))
    }

    #[test]
    fn the_queries_answer_as_the_java_does() {
        let data = data();
        let map = map();
        let (a, b): (Option<&dyn LocalOverlay>, Option<&dyn LocalOverlay>) = (Some(&A), Some(&B));
        let mob: Option<&dyn TileOccupancy> = Some(&occupied);
        let mut out = Vec::new();

        let mut components = Fnv::new();
        let mut steps = Fnv::new();
        let st = map.static_steps();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                components.add(map.component_id(x, y));
                steps.add(i32::from(st[(y * WIDTH + x) as usize]));
            }
        }
        out.push(format!("component_count\t{}", map.component_count()));
        out.push(components.line("component_id"));
        out.push(steps.line("static_steps"));

        let mut flags = Fnv::new();
        let mut can_step = Fnv::new();
        let mut adjacent = Fnv::new();
        let mut reach_mob = Fnv::new();
        let mut path = Fnv::new();
        let mut distance = Fnv::new();
        let mut reach_scenery = Fnv::new();
        let mut misc = Fnv::new();
        let mut around = Fnv::new();
        let mut range = Fnv::new();
        let mut mob_targets = Fnv::new();
        let mut closest_mob = Fnv::new();
        for r in REGIONS {
            for y in r[1]..=r[3] {
                for x in r[0]..=r[2] {
                    flags.add(map.flags_through(x, y, a));
                    flags.add(map.flags_through(x, y, None));
                    flags.bool(map.fully_blocked_through(x, y, b));
                    flags.bool(map.fully_blocked_in(x, y, &Ab));
                    flags.bool(map.projectile_allowed(x, y));
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let (tx, ty) = (x + dx, y + dy);
                            can_step.bool(map.can_step(x, y, tx, ty));
                            can_step.bool(map.can_step_through(x, y, tx, ty, a, None));
                            can_step.bool(map.can_step_through(x, y, tx, ty, a, mob));
                            can_step.bool(map.can_step_in(x, y, tx, ty, &Ab, mob));
                            can_step.bool(map.can_step_in(x, y, tx, ty, &NONE, None));
                            adjacent.bool(map.check_adjacent(x, y, tx, ty));
                            adjacent.bool(map.check_adjacent_through(x, y, tx, ty, b, mob));
                            for f in 0..4 {
                                distance.bool(map.check_adjacent_distance(x, y, tx, ty, f & 1 != 0, f & 2 != 0, a));
                            }
                        }
                    }
                    for dy in -2..=2 {
                        for dx in -2..=2 {
                            reach_mob.bool(map.can_reach_mob(x, y, x + dx, y + dy, b));
                            reach_mob.bool(map.can_reach_mob_in(x, y, x + dx, y + dy, &Ab));
                            reach_mob.bool(map.reaches_mob_in_place(x, y, x + dx, y + dy, a));
                        }
                    }
                    path.bool(map.check_path(x, y, x + 3, y - 2, a));
                    path.bool(map.check_path(x, y, x - 4, y + 4, None));
                    path.bool(map.check_path(x, y, x, y, b));
                    path.bool(map.check_path_in(x, y, x + 1, y + 5, &Ab));
                    reach_scenery.bool(map.can_reach_scenery(x, y, x + 1, x + 2, y - 1, y, a));
                    reach_scenery.bool(map.can_reach_scenery(x, y, x + 1, x + 1, y + 1, y + 1, None));
                    reach_scenery.bool(map.can_reach_scenery(x, y, x - 1, x, y - 2, y - 1, b));
                    reach_scenery.bool(map.can_reach_scenery(x, y, x + 2, x + 1, y, y, None));
                    misc.bool(map.within_trade_range(x, y, x + 3, y + 2, a));
                    misc.bool(map.can_take_ground_item(x, y, x, y + 1, a));
                    misc.bool(map.can_take_ground_item(x, y, x + 1, y + 1, None));
                    misc.bool(map.can_take_ground_item(x, y, x, y, b));
                    misc.bool(map.can_reach_player(x, y, x + 2, y + 1, a));
                    misc.bool(map.can_reach_player(x, y, x - 3, y - 3, None));
                    misc.bool(map.resolves_from(x, y, x + 3, y + 3, 4, a));
                    misc.bool(map.resolves_from_in(x, y, x - 2, y + 1, 4, &Ab));
                    misc.bool(CollisionMap::same_server_region(x, y, x + 5, y - 7));
                    misc.bool(CollisionMap::at_boundary(x, y, x + 1, y, (x + y) & 3));
                    if (x + y) % 3 == 0 {
                        for w in 1..=2 {
                            for h in 1..=2 {
                                let rect = Rect::of(x, y, x + w - 1, y + h - 1);
                                around.points(&map.engage_tiles_around_in(rect, &NONE));
                                around.points(&map.engage_tiles_around(rect, a));
                                match map.blocked_goal_ring(&Dest::from(rect), &NONE) {
                                    None => around.add(0),
                                    Some(Dest::Area(Area::Rect(r))) if r == rect => around.add(1),
                                    Some(Dest::AnyOf(any)) => {
                                        around.add(2);
                                        around.add(any.options().len() as i32);
                                    }
                                    Some(other) => panic!("a ring of {rect}: {other:?}"),
                                }
                            }
                        }
                    }
                    if (x * 3 + y) % 9 == 0 {
                        range.points(&map.range_tiles(x, y, 4, a));
                        range.points(&map.range_tiles_in(x, y, 2, &NONE));
                    }
                    if (x + 2 * y) % 7 == 0 {
                        for kind in
                            [Kind::Npc, Kind::Player, Kind::PlayerTrade, Kind::PlayerUse, Kind::Ground, Kind::NpcSpawn]
                        {
                            let t = Target { id: 0, x, z: y, kind, dir: 0 };
                            mob_targets.points(&map.engage_tiles(&t, a));
                            mob_targets.points(&map.engage_tiles_in(&t, &NONE));
                            mob_targets.bool(map.can_engage_in(x + 1, y, &t, &Ab));
                            closest_mob.point(map.closest_engage_tile(x + 5, y - 3, &t, &NONE));
                            closest_mob.point(map.closest_engage_tile(x - 4, y + 2, &t, &Ab));
                        }
                    }
                }
            }
        }
        out.push(flags.line("flags"));
        out.push(can_step.line("can_step"));
        out.push(adjacent.line("check_adjacent"));
        out.push(reach_mob.line("reach_mob"));
        out.push(path.line("check_path"));
        out.push(distance.line("check_adjacent_distance"));
        out.push(reach_scenery.line("can_reach_scenery"));
        out.push(misc.line("misc"));
        out.push(around.line("engage_tiles_around"));
        out.push(range.line("range_tiles"));
        out.push(mob_targets.line("mob_targets"));
        out.push(closest_mob.line("closest_mob"));

        let mut scenery = Fnv::new();
        for l in data.scenery_locs() {
            let (x, y) = (l.pos.x, l.pos.y);
            if !in_regions(x, y) && !(1190..=1232).contains(&l.id) {
                continue;
            }
            let t = Target { id: l.id, x, z: y, kind: Kind::Scenery, dir: l.direction };
            scenery.add(l.id);
            scenery.points(&map.engage_tiles(&t, None));
            scenery.points(&map.engage_tiles_in(&t, &Ab));
            for dy in -4..=4 {
                for dx in -4..=4 {
                    scenery.bool(map.at_scenery(x + dx, y + dy, l.id, x, y, l.direction, a));
                }
            }
            scenery.point(map.closest_engage_tile(x + 4, y + 3, &t, &NONE));
        }
        out.push(scenery.line("scenery_targets"));

        let mut boundary = Fnv::new();
        for l in data.boundary_locs() {
            let (x, y) = (l.pos.x, l.pos.y);
            if !in_regions(x, y) {
                continue;
            }
            let t = Target { id: l.id, x, z: y, kind: Kind::Boundary, dir: l.direction };
            boundary.points(&map.engage_tiles(&t, a));
            boundary.point(map.closest_engage_tile(x - 3, y + 3, &t, &Ab));
        }
        out.push(boundary.line("boundary_targets"));

        let mut items = Fnv::new();
        for i in -2..1300 {
            items.bool(data.is_stackable(i));
            items.bool(data.rides_as_stack(i));
            items.bool(data.rides_as_notes(i));
            items.add(data.heal_for(i));
            items.bool(data.item(i).is_none());
            for j in -2..1300 {
                if data.displaces(i, j) {
                    items.add(i);
                    items.add(j);
                }
            }
        }
        out.push(items.line("items"));

        let mut npcs = Fnv::new();
        for s in data.npc_spawns() {
            for shift in -2..=2 {
                let got = data.npc_spawn_of(s.server_index + shift, s.id, s.start_x, s.start_z);
                npcs.add(got.map_or(-1, |g| g.server_index));
                let got = data.npc_spawn_of(s.server_index + shift, s.id, s.max_x + 1, s.min_z);
                npcs.add(got.map_or(-1, |g| g.server_index));
            }
        }
        for id in -2..900 {
            for &i in data.npc_server_indices_of(id) {
                npcs.add(i);
            }
            npcs.bool(data.npc(id).is_none());
        }
        out.push(npcs.line("npcs"));

        for i in -1..60 {
            if let Some(sp) = data.spell(i) {
                out.push(format!(
                    "spell\t{i}\t{}\t{}\t{}",
                    sp.id,
                    sp.name.as_deref().unwrap_or("null"),
                    sp.required_level
                ));
            }
        }

        for l in Location::ALL {
            out.push(format!(
                "location\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                l.name(),
                l.label(),
                java_name(&format!("{:?}", l.kind())),
                l.x(),
                l.z(),
                l.area(),
                l.bank_area().map_or("null".to_string(), |b| b.to_string()),
                l.chest().map_or("null".to_string(), |c| c.to_string()),
                l.exists_in(data),
                java_list(&l.staff_ids(data)),
                java_list(l.npc_ids()),
                java_list(l.npc_indexes()),
                l.is_scenery(),
            ));
        }

        let want = expected();
        for (i, (got, want)) in out.iter().zip(&want).enumerate() {
            assert_eq!(got, want, "line {}", i + 1);
        }
        assert_eq!(out.len(), want.len(), "lines");
    }
}
