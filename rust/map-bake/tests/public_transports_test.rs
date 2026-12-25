//! map-bake's `PublicTransportsTest`, translated. It reads the server conf tree `ServerConf::resolve` finds, as the
//! Java test does.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use fastrsc_game_data::geometry::Point;
use fastrsc_game_data::landscape::LandscapeSource;
use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::server_data::ServerData;
use fastrsc_game_data::world::collision_map::{FLOOR_COUNT, FLOOR_HEIGHT, WIDTH};
use fastrsc_game_data::world_profile::WorldProfile;
use fastrsc_java::regex::Pattern;
use fastrsc_map::json::Value;
use fastrsc_map_bake::public_transports::{self, File, Kind};
use fastrsc_nav::transports::all_transports;
use fastrsc_nav::transports::spec::transport_def::Registry;

const COLESLAW: &str = "rsccoleslaw";

/// `RealDefs.serverData(world)`, loaded once per world: the authentic one for none.
fn server_data(world: Option<&str>) -> &'static ServerData {
    static WORLDS: OnceLock<Mutex<HashMap<Option<String>, &'static ServerData>>> = OnceLock::new();
    let mut worlds = WORLDS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    worlds.entry(world.map(str::to_string)).or_insert_with(|| {
        let conf = ServerConf::resolve().expect("the server conf tree");
        let profile = match world {
            None => WorldProfile::authentic().clone(),
            Some(w) => WorldProfile::from_conf(&conf, w).expect("the world's conf"),
        };
        let landscape = LandscapeSource::resolve(&conf, &profile).expect("the landscape");
        Box::leak(Box::new(ServerData::load(&conf, &profile, &landscape).expect("the server data")))
    })
}

// A registry constant, a player-cache key, a routing switch, a note, a planner weight.
fn internal() -> Pattern {
    Pattern::compile(
        "[A-Z0-9]+_[A-Z0-9_]+|\\bcache\\b|allowed|\u{2265}|\u{2264}| \u{2014} |\\bhits\\b|price|planner|\\bbot\\b",
    )
    .expect("the pattern")
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Route {
    action: Option<String>,
    x: i32,
    z: i32,
    fare: Option<String>,
    needs: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    kind: String,
    title: String,
    x: i32,
    z: i32,
    routes: Vec<Route>,
}

fn items(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        other => panic!("not a list: {other:?}"),
    }
}

fn int(v: &Value) -> i32 {
    match v {
        Value::Int(i) => *i as i32,
        other => panic!("not an int: {other:?}"),
    }
}

/// A place's routes, each as its seven ints.
fn routes(place: &Value) -> Vec<Vec<i32>> {
    items(&items(place)[7]).iter().map(|r| items(r).iter().map(int).collect()).collect()
}

fn text_at(text: &[String], i: i32) -> Option<String> {
    if i < 0 || text[i as usize].is_empty() { None } else { Some(text[i as usize].clone()) }
}

fn decode(file: &File) -> Vec<Place> {
    let text = &file.text;
    let mut out = Vec::new();
    for p in &file.places {
        let routes = routes(p)
            .into_iter()
            .map(|r| Route {
                action: text_at(text, r[0]),
                x: r[1],
                z: r[2],
                fare: text_at(text, r[3]),
                needs: text_at(text, r[4]),
            })
            .collect();
        let head = items(p);
        out.push(Place {
            kind: file.kinds[int(&head[0]) as usize].clone(),
            title: text[int(&head[1]) as usize].clone(),
            x: int(&head[2]),
            z: int(&head[3]),
            routes,
        });
    }
    out
}

fn only<'a>(places: &'a [Place], title: &str) -> &'a Place {
    let found: Vec<&Place> = places.iter().filter(|p| p.title == title).collect();
    assert_eq!(1, found.len(), "{title}");
    found[0]
}

fn in_world(x: i32, z: i32) -> bool {
    (0..WIDTH).contains(&x) && (0..FLOOR_COUNT * FLOOR_HEIGHT).contains(&z)
}

fn cooking_guild(places: &[Place]) -> &Place {
    places.iter().find(|p| p.x == 179 && p.z == 488).expect("the Cooking Guild's door")
}

fn route(action: &str, x: i32, z: i32, fare: Option<&str>, needs: Option<&str>) -> Route {
    Route { action: Some(action.to_string()), x, z, fare: fare.map(str::to_string), needs: needs.map(str::to_string) }
}

#[test]
fn names_what_is_taken_where_it_lands_its_fare_and_needs_in_game_terms() {
    let places = decode(&public_transports::of(server_data(None)));
    let tobias = only(&places, "Captain Tobias");
    assert_eq!("boat", tobias.kind);
    assert_eq!(route("Talk to Captain Tobias", 324, 713, Some("30 Coins"), None), tobias.routes[0]);
    let guild = places.iter().find(|p| p.x == 599 && p.z == 757).expect("the Wizards' Guild door");
    assert_eq!("door", guild.kind);
    assert_eq!(Some("Magic 66"), guild.routes[0].needs.as_deref(), "the Wizards' Guild door");
    assert!(places.iter().any(|p| p.kind == "glider"), "the gnome gliders");
}

#[test]
fn carries_nothing_of_the_routing_and_keeps_to_the_map() {
    let internal = internal();
    for p in decode(&public_transports::of(server_data(None))) {
        let mut texts = vec![p.title.clone()];
        for r in &p.routes {
            for s in [&r.action, &r.fare, &r.needs].into_iter().flatten() {
                texts.push(s.clone());
            }
            assert!(in_world(r.x, r.z), "{p:?} lands off the map");
        }
        for s in &texts {
            assert!(!internal.matcher(s).find().expect("a match"), "routing's words in {}: {s}", p.title);
        }
        assert!(in_world(p.x, p.z), "{p:?} off the map");
        assert!(!p.routes.is_empty());
    }
}

#[test]
fn every_route_is_drawn_from_where_its_transport_stands_the_player() {
    for data in [server_data(None), server_data(Some(COLESLAW))] {
        let mut taken: HashSet<[i32; 4]> = HashSet::new();
        for t in all_transports::default_registry(data).iter() {
            for e in t.entries() {
                let l = t.destination_from(e);
                taken.insert([e.x, e.y, l.x, l.y]);
            }
        }
        for p in &public_transports::of(data).places {
            for r in routes(p) {
                let route = [r[5], r[6], r[1], r[2]];
                assert!(taken.contains(&route), "a route from where none is taken: {route:?} of {p:?}");
            }
        }
    }
    // The Al Kharid toll gate: each way is taken from the side it leaves.
    let file = public_transports::of(server_data(None));
    let gate = file
        .places
        .iter()
        .find(|p| int(&items(p)[2]) == 92 && int(&items(p)[3]) == 649)
        .expect("the Al Kharid toll gate");
    for r in routes(gate) {
        assert_ne!(r[5], r[1], "a crossing of the gate starts on the side it leaves: {r:?}");
        // Al Kharid, east of the gate, has the lower x.
        let heading = if r[1] < r[5] { "heading east" } else { "heading west" };
        assert!(file.text[r[0] as usize].ends_with(heading), "named as it goes: {r:?}");
    }
}

#[test]
fn an_alternative_the_fare_meets_leaves_nothing_to_need() {
    // Either the beam's unlock or a rope; the rope is the fare.
    let places = decode(&public_transports::of(server_data(Some(COLESLAW))));
    let rope = only(&places, "Search the beam and go down the rope");
    let tied = rope.routes.iter().find(|r| r.fare.as_deref() == Some("Rope")).expect("the rope's route");
    assert_eq!(Some("Legends Quest complete"), tied.needs.as_deref());
}

#[test]
fn each_realm_has_its_own_transports() {
    let authentic_places = decode(&public_transports::of(server_data(None)));
    let coleslaw_places = decode(&public_transports::of(server_data(Some(COLESLAW))));
    let authentic = cooking_guild(&authentic_places);
    let coleslaw = cooking_guild(&coleslaw_places);
    assert_eq!(Some("Cooking 32 and a chef's hat"), authentic.routes[0].needs.as_deref());
    assert_eq!(Some("Cooking 32 and (a chef's hat or cooking cape)"), coleslaw.routes[0].needs.as_deref());
}

#[test]
fn draws_a_transport_by_its_registry_and_how_far_it_goes() {
    let here = Point::of(100, 500);
    let kind_of = public_transports::kind_of;
    assert_eq!(Kind::STAIRS, kind_of(Some(Registry::Climbs), "CLIMB", Some("Ladder"), here, Point::of(100, 1444)));
    assert_eq!(
        Kind::BOAT,
        kind_of(Some(Registry::NpcRoutes), "SHIP_PORT_SARIM_TO_KARAMJA", None, here, Point::of(160, 560))
    );
    assert_eq!(Kind::GLIDER, kind_of(Some(Registry::NpcRoutes), "GLIDER_TO_VARROCK", None, here, Point::of(400, 300)));
    assert_eq!(
        Kind::TELEPORT,
        kind_of(Some(Registry::Portals), "PORTAL_AIR_ALTAR", Some("Portal"), here, Point::of(101, 500))
    );
    assert_eq!(
        Kind::DOOR,
        kind_of(Some(Registry::SpecialDoor), "DOOR_WIZARDS_GUILD", Some("Door"), here, Point::of(101, 500))
    );
    assert_eq!(
        Kind::BOAT,
        kind_of(None, "LADY_OF_THE_WAVES", Some("Ship"), here, Point::of(170, 650)),
        "a ship by its name"
    );
    assert_eq!(
        Kind::TELEPORT,
        kind_of(None, "FISHING_TRAWLER_EXIT_BARREL", Some("Barrel"), here, Point::of(400, 500)),
        "a jump across the map"
    );
    assert_eq!(
        Kind::STAIRS,
        kind_of(None, "LADY_LUMBRIDGE_LEAVE_SHIP_LADDER", Some("Ladder"), here, Point::of(100, 1444)),
        "a ship's ladder climbs"
    );
}
