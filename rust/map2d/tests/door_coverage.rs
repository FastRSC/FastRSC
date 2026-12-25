//! `MapGeoJsonExporterDoorCoverageTest`, translated: which doors a transport's anchor keeps off the map.

use std::sync::OnceLock;

use fastrsc_game_data::defs::{DoorDefs, ObjectDefs, boundary_locs};
use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_map::json::Node;
use fastrsc_map2d::geojson;
use fastrsc_nav::transport::Transport;
use fastrsc_nav::transports::engage_spec::Boundary;

/// The authentic world's door defs (`RealDefs.serverData().doorDefs()`).
fn door_defs() -> &'static DoorDefs {
    static DATA: OnceLock<ServerData> = OnceLock::new();
    DATA.get_or_init(|| {
        let conf = ServerConf::resolve().expect("the server conf tree");
        let profile = WorldProfile::authentic().clone();
        let landscape = LandscapeSource::resolve(&conf, &profile).expect("the landscape");
        ServerData::load(&conf, &profile, &landscape).expect("the server data")
    })
    .door_defs()
}

struct TestTransport {
    entries: Vec<Point>,
    dest: Point,
    boundary: Option<Boundary>,
    scenery_anchor: Option<Point>,
}

impl Transport for TestTransport {
    fn is_entry(&self, x: i32, y: i32) -> bool {
        self.entries.iter().any(|e| e.x == x && e.y == y)
    }

    fn entries(&self) -> Vec<Point> {
        self.entries.clone()
    }

    fn destination_from(&self, _from: Point) -> Point {
        self.dest
    }

    fn boundary(&self) -> Option<Boundary> {
        self.boundary
    }

    fn scenery_anchor(&self) -> Option<Point> {
        self.scenery_anchor
    }

    fn cost(&self) -> i32 {
        10
    }

    fn name(&self) -> &str {
        "test transport"
    }
}

fn transport(
    entries: Vec<Point>,
    dest_x: i32,
    dest_y: i32,
    boundary: Option<Boundary>,
    scenery_anchor: Option<Point>,
) -> TestTransport {
    TestTransport { entries, dest: Point::of(dest_x, dest_y), boundary, scenery_anchor }
}

fn ladder(x: i32, y: i32) -> TestTransport {
    let mut entries = Vec::new();
    for dy in -1..=1 {
        for dx in -1..=1 {
            entries.push(Point::of(x + dx, y + dy));
        }
    }
    transport(entries, x, y + 944, None, Some(Point::of(x, y)))
}

fn door(x: i32, y: i32, dir: i32) -> boundary_locs::Loc {
    boundary_locs::Loc { id: 2, pos: Point::of(x, y), direction: dir }
}

fn wall(x: i32, y: i32, dir: i32) -> Option<Boundary> {
    Some(Boundary { boundary_id: 2, x, y, dir })
}

fn floor0(doors: &[boundary_locs::Loc], transports: &[&dyn Transport]) -> Node {
    let fc =
        geojson::build_floor(0, doors, door_defs(), &[], &ObjectDefs::default(), Some(transports), &[], None, None);
    Node::parse(&fc.to_json()).expect("JSON")
}

fn rendered_door_starts(fc: &Node) -> Vec<Point> {
    let mut out = Vec::new();
    let features = fc.path("features");
    for i in 0..features.size() {
        let feat = features.at(i);
        if !matches!(feat.path("properties").path("kind"), Node::Str(k) if k == "door") {
            continue;
        }
        let p0 = feat.path("geometry").path("coordinates").at(0);
        out.push(Point::of(p0.at(0).as_int().expect("an int"), p0.at(1).as_int().expect("an int")));
    }
    out
}

#[test]
fn free_diagonal_doors_render_despite_a_ladder_transport_nearby() {
    let doors = [door(360, 568, 2), door(364, 569, 3), door(359, 572, 3), door(363, 573, 2)];
    let fc = floor0(&doors, &[&ladder(360, 570)]);
    assert_eq!(
        4,
        rendered_door_starts(&fc).len(),
        "a ladder near (but not anchored on) diagonal doors must not suppress them"
    );
}

#[test]
fn door_with_an_anchored_transport_is_suppressed() {
    let doors = [door(100, 100, 2), door(105, 100, 3)];
    let crosser = transport(vec![Point::of(100, 99)], 100, 101, wall(100, 100, 2), None);
    let rendered = rendered_door_starts(&floor0(&doors, &[&crosser]));
    assert_eq!(1, rendered.len(), "anchored door suppressed, free door kept");
    assert_eq!(106, rendered[0].x);
    assert_eq!(101, rendered[0].y);
}

#[test]
fn anchors_do_not_leak_across_kinds_or_tiles() {
    let doors = [door(50, 50, 0), door(60, 50, 0)];
    let flank_entry_no_anchor = transport(vec![Point::of(50, 50)], 500, 3000, None, None);
    let scenery_anchored_same_tile = transport(vec![Point::of(60, 49)], 60, 55, None, Some(Point::of(60, 50)));
    let claims60 = transport(vec![Point::of(60, 49)], 60, 50, wall(60, 50, 0), None);
    let rendered =
        rendered_door_starts(&floor0(&doors, &[&flank_entry_no_anchor, &scenery_anchored_same_tile, &claims60]));
    assert_eq!(
        1,
        rendered.len(),
        "only the boundary-anchored transport suppresses its door; entry-tile overlap and scenery anchors on the same \
         tile do not"
    );
    assert!(rendered[0].x == 50, "the unanchored (50,50) door is the one that renders");
}

#[test]
fn a_boundary_is_claimed_by_its_edge_not_its_tile() {
    let doors = [door(70, 50, 0), door(70, 50, 1)];
    let east_edge = transport(vec![Point::of(71, 50)], 69, 50, wall(70, 50, 1), None);
    let rendered = rendered_door_starts(&floor0(&doors, &[&east_edge]));
    assert_eq!(1, rendered.len(), "only the crossed edge is suppressed");
    assert_eq!(Point::of(70, 50), rendered[0]);

    let any_edge = transport(vec![Point::of(71, 50)], 69, 50, wall(70, 50, -1), None);
    assert_eq!(
        0,
        rendered_door_starts(&floor0(&doors, &[&any_edge])).len(),
        "an edge the definition does not know claims every wall of the tile"
    );
}
