//! map2d's Java tests, translated: `WildernessBlankTest`, `MapGeoJsonExporterNpcSpawnTest` and `MapPreviewTest`.

use fastrsc_game_data::defs::npc_locs::{Pos, Spawn};
use fastrsc_game_data::defs::{DoorDefs, ObjectDefs};
use fastrsc_map::json::{Node, Value};
use fastrsc_map2d::{geojson, wilderness_blank};

/// `n` as a [`Value`].
fn value(n: &Node) -> Value {
    match n {
        Node::Null | Node::Missing => Value::Null,
        Node::Bool(b) => Value::Bool(*b),
        Node::Int(i) => Value::Int(i64::from(*i)),
        Node::Long(i) => Value::Int(*i),
        Node::Double(d) => Value::Double(*d),
        Node::Str(s) => Value::str(s.clone()),
        Node::Array(a) => Value::Array(a.iter().map(value).collect()),
        Node::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), value(v))).collect()),
        Node::Big(b) => Value::Raw(b.clone()),
    }
}

/// `v` as JSON read back, to walk as the Java tests walk a `JsonNode`.
fn node(v: &Value) -> Node {
    Node::parse(&v.to_json()).expect("JSON")
}

mod wilderness_blank_test {
    use super::*;

    #[test]
    fn the_features_reaching_in_are_left_out() {
        let fc = Node::parse(
            r#"{"type": "FeatureCollection", "floor": 0, "features": [
              {"geometry": {"type": "Point", "coordinates": [200.5, 300.5]}, "properties": {"kind": "npcSpawn"}},
              {"geometry": {"type": "Point", "coordinates": [200.5, 500.5]}, "properties": {"kind": "npcSpawn"}},
              {"geometry": {"type": "LineString", "coordinates": [[100, 432], [101, 432]]},
               "properties": {"kind": "door"}},
              {"geometry": {"type": "Polygon", "coordinates": [[[330, 420], [340, 420], [340, 440], [330, 420]]]},
               "properties": {"kind": "npcSpawn"}}]}"#,
        )
        .expect("JSON");
        let fc = value(&fc);
        let out = node(&wilderness_blank::features(&fc));
        assert_eq!(2, out.path("features").size(), "the spawn inside and the box across its edge left out");
        let first = out.path("features").at(0).path("geometry").path("coordinates").at(0);
        assert_eq!(Node::Double(200.5), *first);
        assert_eq!(4, node(&fc).path("features").size(), "the collection given is left as it was");
    }
}

mod map_geo_json_exporter_npc_spawn_test {
    use super::*;

    fn spawn(id: i32, x: i32, z: i32, min_x: i32, min_z: i32, max_x: i32, max_z: i32) -> Spawn {
        Spawn { id, start: Pos { x, z }, min: Pos { x: min_x, z: min_z }, max: Pos { x: max_x, z: max_z } }
    }

    fn floor0(spawns: &[Spawn]) -> Node {
        node(&geojson::build_floor(0, &[], &DoorDefs::default(), &[], &ObjectDefs::default(), None, spawns, None, None))
    }

    fn kind(feat: &Node) -> &str {
        match feat.path("properties").path("kind") {
            Node::Str(s) => s,
            _ => "",
        }
    }

    fn geometry(feat: &Node) -> &str {
        match feat.path("geometry").path("type") {
            Node::Str(s) => s,
            _ => "",
        }
    }

    #[test]
    fn roamer_gets_point_plus_box_stationary_gets_point_only() {
        let fc = floor0(&[
            spawn(1, 100, 50, 98, 48, 102, 52),
            spawn(2, 200, 60, 200, 60, 200, 60),
            spawn(3, 300, 1000, 300, 1000, 300, 1000),
        ]);
        let mut points = 0;
        let mut polygons = 0;
        let mut first_point_name = None;
        for feat in fc.path("features").elements() {
            if kind(feat) != "npcSpawn" {
                continue;
            }
            match geometry(feat) {
                "Point" => {
                    points += 1;
                    if first_point_name.is_none() {
                        first_point_name = Some(feat.path("properties").path("name").as_string_or(""));
                    }
                }
                "Polygon" => polygons += 1,
                _ => {}
            }
        }
        assert_eq!(2, points, "one point per floor-0 spawn (spawn 3 is on floor 1)");
        assert_eq!(1, polygons, "only the roaming spawn gets a wander box");
        assert_eq!(Some("npc 1".to_string()), first_point_name, "no NPC defs: the name falls back to npc <id>");
    }

    #[test]
    fn server_index_is_the_full_list_position_not_a_per_floor_counter() {
        let fc = floor0(&[spawn(1, 300, 1000, 300, 1000, 300, 1000), spawn(2, 200, 60, 200, 60, 200, 60)]);
        let mut found = None;
        for feat in fc.path("features").elements() {
            if kind(feat) == "npcSpawn" && geometry(feat) == "Point" {
                found = Some(feat.path("properties").path("serverIndex").as_int_or(0));
            }
        }
        assert_eq!(Some(1), found, "floor-0 spawn keeps its full-list serverIndex despite an excluded earlier spawn");
    }

    #[test]
    fn wander_box_is_a_closed_tile_inclusive_ring() {
        let fc = floor0(&[spawn(1, 100, 50, 98, 48, 102, 52)]);
        let mut ring = None;
        for feat in fc.path("features").elements() {
            if geometry(feat) == "Polygon" {
                ring = Some(feat.path("geometry").path("coordinates").at(0).clone());
            }
        }
        let ring = ring.expect("a ring");
        assert_eq!(5, ring.size(), "closed ring has 5 points (first == last)");
        let at = |i: usize, j: usize| ring.at(i).at(j).as_int_or(-1);
        assert_eq!(98, at(0, 0));
        assert_eq!(48, at(0, 1));
        assert_eq!(103, at(1, 0));
        assert_eq!(53, at(2, 1));
        assert_eq!(at(0, 0), at(4, 0));
        assert_eq!(at(0, 1), at(4, 1));
    }
}

mod map_preview_test {
    use fastrsc_java::random::{Lcg, Random};
    use fastrsc_map2d::{Argb, map_preview};
    use sha2::{Digest, Sha256};

    /// The PNG `MapPreviewTest.java:53`'s `imageIo` writes of the image `name`, as `tests/java/MapPreviewVectors.java`
    /// froze it: its length and SHA-256.
    fn image_io(name: &str) -> (usize, String) {
        let vectors = include_str!("vectors/map_preview.txt");
        let line = vectors.lines().find(|l| l.split(' ').next() == Some(name)).expect(name);
        let [_, length, sha] = line.split(' ').collect::<Vec<_>>()[..] else { panic!("{line}") };
        (length.parse().expect(length), sha.to_string())
    }

    fn written(png: &[u8]) -> (usize, String) {
        (png.len(), Sha256::digest(png).iter().map(|b| format!("{b:02x}")).collect())
    }

    #[test]
    fn an_argb_image_is_the_bytes_image_ios_writer_gives_it() {
        // Noise, which deflate cannot shrink, spans several IDAT chunks; the rest is runs, as a floor's walls are.
        let mut img = Argb::new(301, 157);
        let mut rnd = Lcg::new(7);
        for y in 0..img.height {
            for x in 0..img.width {
                img.px[y * img.width + x] = if y < 120 {
                    rnd.next_int() as u32
                } else if x / 9 % 2 == 0 {
                    0x6000_0000
                } else {
                    0x0012_3456
                };
            }
        }
        assert_eq!(image_io("noise"), written(&map_preview::png(&img)));
    }

    /// `MapPreviewTest.java:40`: Java's sub-image shares its parent's raster, which `MapPreview.argb` reads row by row;
    /// an [`Argb`] owns its pixels, so the part is its rows copied out.
    #[test]
    fn a_part_of_an_image_is_its_own_pixels() {
        let mut img = Argb::new(20, 10);
        for y in 0..10 {
            for x in 0..20 {
                img.px[y * 20 + x] = 0xFF00_0000 | ((x as u32) << 8) | y as u32;
            }
        }
        let mut part = Argb::new(5, 4);
        for y in 0..4 {
            part.px[y * 5..y * 5 + 5].copy_from_slice(&img.px[(2 + y) * 20 + 3..(2 + y) * 20 + 8]);
        }
        assert_eq!(image_io("part"), written(&map_preview::png(&part)));
    }
}
