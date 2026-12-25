//! live-map's assets tests, translated: `BakedWorldTest`, `NavLayersControllerDangerTest`, `LiveMapWebTest`. They load
//! the real world and its pathfinder, and bake it; the bake runs the `map-bake` program beside the test binary, so
//! `cargo build -p fastrsc-map-bake --bin map-bake` into the same target first (a missing program fails the bake).

#[path = "common/real_defs.rs"]
mod real_defs;

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use fastrsc_game_data::server_conf::ServerConf;
use fastrsc_game_data::world::collision_map::{FLOOR_COUNT, FLOOR_HEIGHT, WIDTH};
use fastrsc_live_map::assets::WorldAssets;
use fastrsc_live_map::assets::baked_world::{BakedWorld, default_program};
use fastrsc_live_map::assets::map_nav;
use fastrsc_live_map::assets::nav_layers_controller::{Layer, NavLayersController};
use fastrsc_live_map::auth::PasswordAuth;
use fastrsc_live_map::dto::BotLiveDto;
use fastrsc_live_map::live::{AnonymousView, LiveRoster};
use fastrsc_live_map::live_map::{Application, LiveMap};
use fastrsc_map2d::terrain::SCALE;
use fastrsc_nav::probe::nav_danger_export::NavDangerExport;

/// A fresh directory under the port's scratch space.
fn temp_dir(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn bakes_in_a_process_of_its_own_and_then_serves_the_bake_as_it_finds_it_at_the_next_start() {
    let dir = temp_dir("baked-world");
    let assets = WorldAssets {
        client_cache: dir.join("no-client-cache"),
        bake_dir: dir.clone(),
        conf: ServerConf::resolve().unwrap(),
        landscape_file: None,
    };
    let world = BakedWorld::new(assets.clone(), real_defs::server_data(), default_program()).unwrap();
    world.open_or_bake();
    assert!(world.root().is_none(), "baking");
    // The bound catches a bake that hangs, not a slow one: the bake takes about 30 s on a runner of its own, and five
    // to ten times that on a full check's shard, beside its test JVMs and this binary's other tests, which load the
    // same world at once.
    let until = Instant::now() + Duration::from_secs(900);
    while world.tree().is_none() && world.failure().is_none() {
        assert!(Instant::now() < until, "the bake took over 15 minutes");
        std::thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(None, world.failure());
    let tree = world.tree().unwrap();
    assert_eq!(Some(format!("/c/uranium/{}", tree.hash())), world.root());
    assert!(!tree.info().has3d);
    assert!(tree.files().join("api/map/floor/0.public.png").is_file());

    let again = BakedWorld::new(assets, real_defs::server_data(), default_program()).unwrap();
    again.open_or_bake();
    assert_eq!(world.root(), again.root(), "the same inputs: the bake it finds, at once");
}

fn ctrl() -> &'static NavLayersController {
    static CTRL: OnceLock<NavLayersController> = OnceLock::new();
    CTRL.get_or_init(|| NavLayersController::new(Arc::new(map_nav::of(real_defs::pathfinder()))))
}

fn tiles(floor: i32) -> Arc<fastrsc_nav::probe::nav_danger_export::FloorTiles> {
    match ctrl().floor_danger_tiles(floor) {
        Ok(Layer::Tiles(t)) => t,
        _ => panic!("floor {floor}'s danger tiles"),
    }
}

#[test]
fn danger_tiles_match_the_export_and_carry_sane_values() {
    let tiles = tiles(0);
    assert_eq!(0, tiles.floor);
    let export = NavDangerExport::build(real_defs::pathfinder(), 0).unwrap();
    assert_eq!(export.raw_ceiling(), tiles.ceiling);
    assert!(!tiles.x.is_empty(), "floor 0 should have dangerous tiles (wilderness et al.)");
    assert_eq!(tiles.x.len(), tiles.z.len());
    assert_eq!(tiles.x.len(), tiles.v.len());
    let step = (tiles.x.len() / 500).max(1);
    for i in (0..tiles.x.len()).step_by(step) {
        let v = tiles.v[i];
        assert!(v > 0 && v <= tiles.ceiling, "value out of range: {v}");
        assert_eq!(
            export.raw_penalty_at(tiles.x[i], tiles.z[i]),
            v,
            "JSON value must equal the export's raw penalty at ({}, {})",
            tiles.x[i],
            tiles.z[i]
        );
    }
}

#[test]
fn danger_png_paints_exactly_the_dangerous_tiles() {
    let Ok(Layer::Bytes(_, png)) = ctrl().floor_danger_png(0) else { panic!("floor 0's danger PNG") };
    let mut reader = png::Decoder::new(std::io::Cursor::new(png.as_ref().clone())).read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    assert_eq!(WIDTH as u32 * SCALE as u32, info.width);
    assert_eq!(FLOOR_HEIGHT as u32 * SCALE as u32, info.height);
    assert_eq!(png::ColorType::Rgba, info.color_type);
    let argb = |x: usize, y: usize| {
        let i = (y * info.width as usize + x) * 4;
        (buf[i + 3] as u32) << 24 | (buf[i] as u32) << 16 | (buf[i + 1] as u32) << 8 | buf[i + 2] as u32
    };
    let tiles = tiles(0);
    let mut checked = 0;
    let step = (tiles.x.len() / 200).max(1);
    for i in (0..tiles.x.len()).step_by(step) {
        let px = (WIDTH as usize - 1 - tiles.x[i] as usize) * SCALE;
        let py = tiles.z[i] as usize * SCALE;
        let c = argb(px, py);
        assert!(c >> 24 > 0, "dangerous tile must be painted at ({px},{py})");
        assert_eq!(0xFF, (c >> 16) & 0xFF, "gradient is red-anchored");
        checked += 1;
    }
    assert!(checked > 0);
    let sea_px = (WIDTH as usize - 1 - 5) * SCALE;
    assert_eq!(0, argb(sea_px, 900 * SCALE) >> 24, "safe tile must stay transparent");
}

#[test]
fn a_higher_combat_level_sees_fewer_hostile_zones() {
    let low = NavDangerExport::build(real_defs::pathfinder(), 0).unwrap().tiles(0);
    let high = NavDangerExport::build(real_defs::pathfinder(), 126).unwrap().tiles(0);
    assert!(!high.x.is_empty(), "aggressors of level 63 and above still threaten a maxed observer");
    assert!(
        high.x.len() < low.x.len(),
        "a maxed observer must see fewer hostile zones than a level-0 one ({} vs {})",
        high.x.len(),
        low.x.len()
    );
}

#[test]
fn rejects_out_of_range_floors() {
    assert!(matches!(ctrl().floor_danger_png(-1), Ok(Layer::NotFound)));
    assert!(matches!(ctrl().floor_danger_tiles(FLOOR_COUNT), Ok(Layer::NotFound)));
}

/// No bots, all shown.
struct NoBots;

impl LiveRoster for NoBots {
    fn usernames(&self, _: bool) -> Vec<String> {
        Vec::new()
    }

    fn unparked(&self, _: &str) -> Option<BotLiveDto> {
        None
    }
}

impl AnonymousView for NoBots {
    fn shows(&self, _: &BotLiveDto) -> bool {
        true
    }

    fn shows_detail(&self, _: &str) -> bool {
        true
    }
}

/// The live map on a site of its own, its world baked first, so the map finds it baked.
fn web() -> SocketAddr {
    static WEB: OnceLock<SocketAddr> = OnceLock::new();
    *WEB.get_or_init(|| {
        let env = real_defs::server_data();
        let dir = temp_dir("live-map-web");
        let assets = WorldAssets {
            client_cache: dir.join("no-client-cache"),
            bake_dir: dir.clone(),
            conf: ServerConf::resolve().unwrap(),
            landscape_file: None,
        };
        fastrsc_map_bake::world_bake::bake(&assets.inputs(env.world()).unwrap(), &assets.bakes(), false, &mut |_| {})
            .unwrap();
        let mut site = fastrsc_http::Site::new();
        let map = LiveMap::register(
            &mut site,
            Application {
                server_data: env,
                nav: Arc::new(map_nav::of(real_defs::pathfinder())),
                assets,
                bake_program: default_program(),
                auth: Arc::new(PasswordAuth::new("map_auth", "map-auth-v1", None)),
                roster: Arc::new(NoBots),
                anonymous: Arc::new(NoBots),
                policy: None,
                overlays: Vec::new(),
                history: None,
                ops: None,
                holdings: None,
                panels: None,
                flush_ms: None,
            },
        )
        .unwrap();
        map.start();
        std::mem::forget(map);
        let server = fastrsc_http::Server::bind("127.0.0.1:0", site).unwrap();
        let addr = server.local_addr().unwrap();
        std::thread::spawn(move || server.run());
        addr
    })
}

struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Answer {
    fn header(&self, name: &str) -> String {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone()).unwrap_or_default()
    }
}

fn get(path: &str) -> Answer {
    let mut s = TcpStream::connect(web()).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let at = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..at]).into_owned();
    let mut body = raw[at + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let status = lines.next().unwrap()[9..12].parse().unwrap();
    let headers: Vec<(String, String)> =
        lines.filter_map(|l| l.split_once(": ")).map(|(n, v)| (n.to_string(), v.to_string())).collect();
    if headers.iter().any(|(n, v)| n.eq_ignore_ascii_case("Transfer-Encoding") && v == "chunked") {
        let mut out = Vec::new();
        let mut rest = &body[..];
        loop {
            let nl = rest.windows(2).position(|w| w == b"\r\n").unwrap();
            let n = usize::from_str_radix(std::str::from_utf8(&rest[..nl]).unwrap(), 16).unwrap();
            if n == 0 {
                break;
            }
            out.extend_from_slice(&rest[nl + 2..nl + 2 + n]);
            rest = &rest[nl + 4 + n..];
        }
        body = out;
    }
    Answer { status, headers, body: String::from_utf8_lossy(&body).into_owned() }
}

#[test]
fn serves_the_world_data_and_the_floors() {
    let spawns = get("/api/world/npc-spawns.json");
    assert_eq!(200, spawns.status);
    assert!(spawns.body.starts_with('['), "the spawns are a JSON array");
    let floors = get("/api/map/floors");
    assert_eq!(200, floors.status);
    assert!(floors.body.contains("\"floors\":[0,1,2,3]"), "{}", floors.body);
    let floor = get("/api/map/floor/0.geojson");
    assert_eq!(200, floor.status);
    assert!(floor.body.contains("\"kind\":\"transport\""), "the floor carries its transports");
}

#[test]
fn serves_the_bake_under_its_root_for_good_and_at_its_own_paths_revalidated() {
    let root = get("/api/map/root");
    assert_eq!(200, root.status);
    let m = regex::Regex::new(r#""root":"(/c/uranium/[0-9a-f]{16})""#).unwrap();
    let r = m.captures(&root.body).unwrap_or_else(|| panic!("{}", root.body))[1].to_string();
    assert!(root.body.contains("\"baked\":false"), "no client cache, no 3D world");
    let rooted = get(&format!("{r}/api/map/floor/0.geojson"));
    assert_eq!(200, rooted.status);
    assert_eq!("public, max-age=31536000, immutable", rooted.header("Cache-Control"));
    assert!(!rooted.body.contains("\"kind\":\"transport\""), "the bake's features have no transports");
    assert_eq!(200, get(&format!("{r}/api/map/floor/0.public.png")).status, "the public's floors too");
    let own = get("/api/map/floor/0.png");
    assert_eq!(200, own.status);
    assert_eq!("no-cache", own.header("Cache-Control"));
    assert_eq!(404, get("/c/uranium/0000000000000000/api/map/floor/0.png").status, "another bake");
    assert_eq!(404, get("/api/world3d/manifest.json").status, "a bake without the 3D world");
}
