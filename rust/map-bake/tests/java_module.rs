//! map-bake's Java tests, translated: `HiddenAreaDrawnTest`, `ItemViewsTest` and `WorldBakeTest`. They read the server
//! conf tree [`ServerConf::resolve`] finds, as the Java tests do.

use std::path::PathBuf;

use fastrsc_game_data::geometry::{hidden_area, wilderness};
use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{FLOOR_COUNT, FLOOR_HEIGHT, WIDTH};
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_map::json::Node;

/// `RealDefs.serverData(world)`: the world of the server conf's `world`, the authentic one for none.
fn server_data(world: Option<&str>) -> ServerData {
    let conf = ServerConf::resolve().expect("the server conf tree");
    let profile = match world {
        None => WorldProfile::authentic().clone(),
        Some(w) => WorldProfile::from_conf(&conf, w).expect("the world's conf"),
    };
    let landscape = LandscapeSource::resolve(&conf, &profile).expect("the landscape");
    ServerData::load(&conf, &profile, &landscape).expect("the server data")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("map-bake").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("the case's old directory");
    }
    std::fs::create_dir_all(&dir).expect("the case's directory");
    dir
}

mod hidden_area_drawn_test {
    use super::*;

    /// The rectangle the public map draws over the terrain (`api/map/floors`' `hidden`), on every floor, is all
    /// hidden, as is every tile of the server's wilderness.
    #[test]
    fn everything_the_map_draws_as_hidden_and_all_the_wilderness_is_hidden() {
        for f in 0..FLOOR_COUNT {
            for x in 0..WIDTH {
                for row in 0..FLOOR_HEIGHT {
                    let z = f * FLOOR_HEIGHT + row;
                    let drawn = hidden_area::DRAWN.covers(x, row);
                    let hidden = hidden_area::hidden(x, z);
                    assert!(
                        !((drawn && !hidden) || (wilderness::contains(x, z) && !hidden)),
                        "floor {f} tile {x},{row}: drawn {drawn}, hidden {hidden}"
                    );
                }
            }
        }
        assert_eq!(hidden_area::Tiles { x0: 47, x1: 336, z0: 95, z1: 430 }, hidden_area::DRAWN);
    }
}

mod item_views_test {
    use std::collections::BTreeMap;

    use fastrsc_map_bake::item_views;

    use super::*;

    fn full(data: &ServerData) -> Node {
        let v = item_views::full(data.item_defs(), |t| data.affected_types(t).to_vec());
        Node::parse(&v.to_json()).expect("JSON")
    }

    fn by_name<'a>(full: &'a Node, name: &str) -> &'a Node {
        full.properties()
            .iter()
            .map(|(_, r)| r)
            .find(|r| matches!(r.path("name"), Node::Str(n) if n.eq_ignore_ascii_case(name)))
            .unwrap_or_else(|| panic!("no {name}"))
    }

    fn strings(n: &Node) -> Vec<String> {
        n.elements().map(|e| e.as_string_or("")).collect()
    }

    #[test]
    fn a_worn_item_blocks_the_slots_whose_every_item_would_take_it_off() {
        for data in [server_data(None), server_data(Some("rsccoleslaw"))] {
            let full = full(&data);
            let two_hander = by_name(&full, "Iron 2-handed Sword");
            assert_eq!("weapon", two_hander.path("slot").as_string_or(""));
            assert_eq!(vec!["shield"], strings(two_hander.path("blocks")), "a 2-hander leaves no hand for a shield");
            assert_eq!(vec!["gloves"], strings(by_name(&full, "Iron Plate Mail Body").path("blocks")));
            assert_eq!(vec!["boots"], strings(by_name(&full, "Iron Plate Mail Legs").path("blocks")));
            assert!(by_name(&full, "Iron Short Sword").path("blocks").is_missing(), "a sword and a shield go together");
            assert!(by_name(&full, "Amulet of accuracy").path("blocks").is_missing());
        }
    }

    #[test]
    fn every_blocking_item_listed() {
        // Each kind of item that blocks a slot, by the slots it blocks: printed for the reviewer's eye.
        let mut kinds = BTreeMap::<String, i32>::new();
        let data = server_data(None);
        for (_, row) in full(&data).properties() {
            if row.has("blocks") {
                let kind = format!("{} -> {:?}", row.path("slot").as_string_or(""), strings(row.path("blocks")));
                *kinds.entry(kind).or_default() += 1;
            }
        }
        println!("blocking items: {kinds:?}");
        assert!(kinds.len() >= 3, "{kinds:?}");
    }
}

mod world_bake_test {
    use fastrsc_game_data::defs::npc_locs::{self, Pos, Spawn};
    use fastrsc_game_data::world::collision_map::WIDTH;
    use fastrsc_map_bake::baked_tree::{self, BakedTree};
    use fastrsc_map_bake::floor_tiles;
    use fastrsc_map_bake::world_bake::{self, Inputs};
    use fastrsc_map2d::terrain;

    use super::*;

    /// A PNG of the bake's own writer, decoded: its ARGB pixels, row by row.
    struct Png {
        width: usize,
        height: usize,
        px: Vec<u32>,
    }

    impl Png {
        fn rgb(&self, x: usize, y: usize) -> u32 {
            self.px[y * self.width + x]
        }
    }

    fn png(tree: &BakedTree, path: &str) -> Png {
        let bytes = std::fs::read(tree.files().join(path)).expect("the PNG");
        let mut at = 8;
        let (mut width, mut height) = (0, 0);
        let mut zlib = Vec::new();
        while at < bytes.len() {
            let len = u32::from_be_bytes(bytes[at..at + 4].try_into().expect("4 bytes")) as usize;
            let kind = &bytes[at + 4..at + 8];
            let data = &bytes[at + 8..at + 8 + len];
            match kind {
                b"IHDR" => {
                    width = u32::from_be_bytes(data[0..4].try_into().expect("4 bytes")) as usize;
                    height = u32::from_be_bytes(data[4..8].try_into().expect("4 bytes")) as usize;
                    assert_eq!(&data[8..10], &[8, 6], "8-bit RGBA");
                }
                b"IDAT" => zlib.extend_from_slice(data),
                _ => {}
            }
            at += 12 + len;
        }
        let raw = fastrsc_world::io::inflate_all(&zlib[2..zlib.len() - 4]).expect("the image's rows");
        let mut px = Vec::with_capacity(width * height);
        for row in raw.chunks_exact(1 + 4 * width) {
            assert_eq!(0, row[0], "rows unfiltered");
            for p in row[1..].as_chunks::<4>().0 {
                px.push(u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]));
            }
        }
        assert_eq!(width * height, px.len());
        Png { width, height, px }
    }

    fn json(tree: &BakedTree, path: &str) -> Node {
        Node::parse_bytes(&std::fs::read(tree.files().join(path)).expect("the file")).expect("JSON")
    }

    fn index_of(spawns: &[Spawn], id: i32, x: i32, z: i32) -> usize {
        spawns
            .iter()
            .position(|s| s.id == id && s.start.x == x && s.start.z == z)
            .unwrap_or_else(|| panic!("no spawn of {id} at {x},{z}"))
    }

    fn spawn_at(spawns: &Node, server_index: usize) -> &Node {
        spawns
            .elements()
            .find(|s| s.path("serverIndex").as_int_or(-1) == server_index as i32)
            .unwrap_or_else(|| panic!("no spawn {server_index}"))
    }

    fn text(n: &Node) -> &str {
        match n {
            Node::Str(s) => s,
            _ => "",
        }
    }

    fn has_spawn_feature(fc: &Node, server_index: usize) -> bool {
        fc.path("features").elements().any(|f| {
            let p = f.path("properties");
            text(p.path("kind")) == "npcSpawn" && p.path("serverIndex").as_int_or(-1) == server_index as i32
        })
    }

    fn spawn_feature(fc: &Node, server_index: usize) -> &Node {
        fc.path("features")
            .elements()
            .find(|f| {
                let p = f.path("properties");
                text(p.path("kind")) == "npcSpawn"
                    && p.path("serverIndex").as_int_or(-1) == server_index as i32
                    && text(f.path("geometry").path("type")) == "Point"
            })
            .unwrap_or_else(|| panic!("no spawn feature {server_index}"))
    }

    /// Whether a point feature (a spawn, a transport) lies in the blank.
    fn inside(fc: &Node) -> bool {
        fc.path("features").elements().any(|f| {
            let c = f.path("geometry").path("coordinates");
            text(f.path("geometry").path("type")) == "Point"
                && hidden_area::DRAWN.covers(c.at(0).as_int_or(-1), c.at(1).as_int_or(-1))
        })
    }

    #[test]
    fn bakes_both_audiences_once_and_opens_as_a_host_needs_it() {
        let dir = temp_dir("world-bake");
        // The spawns a server that spawns its own way runs: Baraek roaming a square of 6, a spawn that never spawns.
        let mut spawns = server_data(None).npc_locs().to_vec();
        let baraek = index_of(&spawns, 26, 128, 505);
        let gone = baraek + 1;
        spawns[baraek] =
            Spawn { id: 26, start: Pos { x: 128, z: 505 }, min: Pos { x: 122, z: 499 }, max: Pos { x: 134, z: 511 } };
        let was = spawns[gone];
        spawns[gone] = Spawn { id: -1, ..was };
        let spawns_file = dir.join("npc-spawns.json");
        npc_locs::write(&spawns_file, &spawns).expect("the spawns file");
        let inputs = Inputs {
            key: "uranium".to_string(),
            conf: ServerConf::resolve().expect("the server conf tree"),
            realm_conf: None,
            client_cache: None,
            landscape_file: None,
            npc_spawns: Some(spawns_file),
        };
        let bake_dir = dir.join("bake");
        let info = world_bake::bake(&inputs, &bake_dir, false, &mut |_| {}).expect("the bake");
        assert!(!info.has3d, "no client cache");
        assert_eq!(baked_tree::FORMAT, info.format);
        assert!(world_bake::is_current(&bake_dir, &inputs).expect("the bake's inputs"));
        let tree = BakedTree::open(&bake_dir).expect("a bake a host opens");
        assert_eq!(info.hash, tree.hash());
        let staff = png(&tree, "api/map/floor/0.png");
        let anyone = png(&tree, "api/map/floor/0.public.png");
        let s = terrain::SCALE;
        let wild_x = (WIDTH as usize - 1 - 200) * s;
        assert_eq!(
            staff.rgb(wild_x, 300 * s),
            anyone.rgb(wild_x, 300 * s),
            "the wilderness's terrain as it is: the page draws the hidden tiles over it"
        );
        let lumbridge_x = (WIDTH as usize - 1 - 120) * s;
        assert_eq!(staff.rgb(lumbridge_x, 650 * s), anyone.rgb(lumbridge_x, 650 * s), "the rest as it is");
        assert!(inside(&json(&tree, "api/map/floor/0.geojson")), "the staff's features in the wilderness");
        assert!(!inside(&json(&tree, "api/map/floor/0.public.geojson")), "the public's without them");
        assert_eq!(
            Node::parse(r#"{"x0": 47, "x1": 336, "z0": 95, "z1": 430}"#).expect("JSON"),
            json(&tree, "api/map/floors").path("hidden").clone(),
            "the tiles the page draws as hidden, over both views"
        );
        let floors = json(&tree, "api/map/floors");
        let tiles = floors.path("tiles");
        assert_eq!(floor_tiles::PX as i32, tiles.path("px").as_int_or(-1));
        assert_eq!(6, tiles.path("pxPerTile").path("walls-lines").as_int_or(-1));
        let levels = tiles.path("levels").path("walls-lines").as_int_or(-1);
        assert_eq!(floor_tiles::levels(WIDTH as usize * 6, FLOOR_HEIGHT as usize * 6), levels);
        let lines = png(&tree, "api/map/floor/0.walls-lines.public.png");
        let tile = png(&tree, "api/map/floor/0.walls-lines.public.tiles/0/1_2.png");
        assert_eq!(
            lines.rgb(floor_tiles::PX + 17, 2 * floor_tiles::PX + 5),
            tile.rgb(17, 5),
            "level 0 is the image cut"
        );
        let top = png(&tree, &format!("api/map/floor/0.walls-lines.tiles/{}/0_0.png", levels - 1));
        assert!(top.width <= floor_tiles::PX && top.height <= floor_tiles::PX, "the last level is one tile");
        assert!(tree.files().join("api/items/defs-full.gz").is_file(), "a gzipped copy");
        let baked = json(&tree, "api/world/npc-spawns.json");
        let b = spawn_at(&baked, baraek);
        assert_eq!(
            vec![122, 499, 134, 511],
            ["minX", "minZ", "maxX", "maxZ"].map(|k| b.path(k).as_int_or(-1)).to_vec(),
            "Baraek's box as the spawns file gives it"
        );
        assert_eq!(-1, spawn_at(&baked, gone).path("id").as_int_or(0), "a spawn that never spawns keeps its place");
        assert!(!has_spawn_feature(&json(&tree, "api/map/floor/0.geojson"), gone), "and the 2D map draws none for it");
        let upstream = spawn_at(&baked, baraek + 2);
        let u = spawns[baraek + 2];
        assert_eq!(
            vec![u.min.x, u.max.z],
            vec![upstream.path("minX").as_int_or(-1), upstream.path("maxZ").as_int_or(-1)]
        );
        assert_eq!(
            Node::parse("[122, 499, 135, 512]").expect("JSON"),
            spawn_feature(&json(&tree, "api/map/floor/0.geojson"), baraek).path("properties").path("box").clone(),
            "and the 2D map's wander zone"
        );
        assert_eq!(
            info,
            world_bake::bake(&inputs, &bake_dir, false, &mut |_| {}).expect("the bake"),
            "the same inputs: not baked again"
        );
        let again = world_bake::bake(&inputs, &bake_dir, true, &mut |_| {}).expect("the bake");
        assert!(bake_dir.join(&info.hash).is_dir(), "the bake it replaced stays beside it");
        assert_eq!(again.hash, BakedTree::open(&bake_dir).expect("a bake a host opens").hash());
    }
}
