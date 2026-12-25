//! `MapWebTest`, translated: the build header, the game client's page and the worlds' links, served over HTTP as the
//! service serves them. Java's test serves a Spring application of `MapWeb` and `WorldsEndpoint` alone, with the
//! settings, the worlds, the build and the links as beans; here a site of the same wiring: Spring Boot's resource
//! handlers, `MapWeb`'s write guard, build header and Play page (`PlayEndpoints`, its client's files), the worlds'
//! links read from a game process's world list ([`support::game`]), and an answer of the site's own under `/api/`.
//! The world list's own links are the game process's (fastrsc-realm-http's tests).

mod support;

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

use fastrsc_java::properties::Properties;
use fastrsc_map::json::Node;
use fastrsc_web::http::{Body, Entity, Reply, Resources, Server, Site, Stopper};
use fastrsc_web::map::map_service::{HIGHEST, LOWEST};
use fastrsc_web::map::map_settings::MapSettings;
use fastrsc_web::map::map_web;
use fastrsc_web::map::page_build::{self, PageBuild};
use fastrsc_web::map::play_endpoints::{self, PlayEndpoints};
use support::{Answer, TempDir};

fn settings() -> Properties {
    support::properties(&[
        ("data_root", "root"),
        ("realm_conf", "radium.conf"),
        ("client_cache", "cache"),
        ("bake_dir", "bake"),
        ("worlds", "1, 2"),
        ("link_origin", "wss://game.example.org"),
    ])
}

fn with_play(dir: &Path) -> Properties {
    let write = |path: &str, text: &str| {
        let out = dir.join(path);
        std::fs::create_dir_all(out.parent().expect("a folder")).expect("the client's folder");
        std::fs::write(out, text).expect("a client file");
    };
    write("client/teavm/classes.js", "function main() {}\n");
    write("client/index.html", "<script>server = location.search</script>\n");
    write("client/pack/a.orsc", "pack\n");
    let mut p = settings();
    p.put("play_client".into(), "client".into());
    p
}

/// Worlds 1 and 2 served as the service serves them, none of them reachable.
struct Served {
    port: u16,
    stopper: Stopper,
}

impl Drop for Served {
    fn drop(&mut self) {
        self.stopper.stop();
    }
}

/// The JVM endpoint each world published, by number.
fn start(dir: &Path, p: &Properties, builds: &[(&str, &str)], published: HashMap<i32, String>) -> Served {
    let settings = Arc::new(MapSettings::of(p, dir).expect("the map's settings"));
    let worlds: Vec<(i32, &str)> =
        settings.realms.iter().flat_map(|r| r.worlds.iter().map(|&w| (w, r.key.as_str()))).collect();
    let origin = settings.link_origin.to_string();
    let game = support::game(support::listing(&worlds, &origin, &published, settings.play.is_some()));
    let keys: Vec<&str> = settings.realms.iter().map(|r| r.key.as_str()).collect();
    let links = support::links(&game, &keys);
    let versions: BTreeMap<String, String> = builds.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let build = Arc::new(PageBuild::of(&versions, 1234));

    let mut site = Site::new();
    site.resources("/webjars/**", Resources::new(Vec::<std::path::PathBuf>::new())).expect("Spring Boot's");
    site.resources("/**", Resources::new(Vec::<std::path::PathBuf>::new())).expect("Spring Boot's");
    site.filter(HIGHEST, &["/*"], map_web::write_guard());
    site.filter(LOWEST, &["/*"], map_web::build_header(build));
    Arc::new(PlayEndpoints::new(settings.clone(), links.game.clone(), support::classpath()))
        .routes(&mut site)
        .expect("the Play page's routes");
    play_endpoints::client_files(&settings, &mut site).expect("the client's files");
    site.route(&["GET"], &["/api/probe"], |_, _| Ok(Reply::Entity(Entity::new(200).body(Body::Json("{}".into())))))
        .expect("the probe");

    let server = Server::bind("127.0.0.1:0", site).expect("bound");
    let port = server.local_addr().expect("an address").port();
    let stopper = server.stopper().expect("a stopper");
    std::thread::spawn(move || server.run());
    Served { port, stopper }
}

fn published() -> HashMap<i32, String> {
    HashMap::from([(2, "radium-1".to_string()), (1001, "kimchi-1".to_string())])
}

fn get(s: &Served, path: &str) -> Answer {
    support::get(s.port, path, &[])
}

fn json(a: &Answer) -> Node {
    Node::parse(&a.text()).expect("JSON")
}

/// Every answer under `/api/` names the build served, of the pages' versions and when the service started; the pages
/// and files outside it do not, nor does a service whose pages have no build.
#[test]
fn the_apis_answers_name_the_build_served() {
    let dir = TempDir::new("map-web");
    let s = start(dir.path(), &with_play(dir.path()), &[("home", "h1"), ("world", "w1")], published());
    let build = get(&s, "/api/probe").header(page_build::HEADER).unwrap_or_default();
    let (digest, started) = build.split_once(' ').unwrap_or_default();
    assert!(digest.len() == 16 && digest.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()), "{build}");
    assert_eq!("1234", started, "{build}");
    assert!(get(&s, "/play/web/client/pack/a.orsc").header(page_build::HEADER).is_none());
    let versions = |home: &str| -> BTreeMap<String, String> {
        BTreeMap::from([("home".to_string(), home.to_string()), ("world".to_string(), "w1".to_string())])
    };
    assert_eq!(PageBuild::of(&versions("h1"), 1234).value, Some(build.clone()));
    assert_ne!(PageBuild::of(&versions("h2"), 1234).value, Some(build), "another page's build");
    drop(s);
    let dev = start(dir.path(), &settings(), &[], published());
    assert!(get(&dev, "/api/probe").header(page_build::HEADER).is_none(), "a dev build names none");
}

#[test]
fn the_play_page_lists_the_realms_worlds_with_a_game_socket_and_serves_the_client() {
    let dir = TempDir::new("map-web");
    let p = with_play(dir.path());
    let realm = MapSettings::of(&p, dir.path()).expect("the map's settings").realms[0].name.clone();
    let s = start(dir.path(), &p, &[], published());
    let worlds = get(&s, "/api/play");
    assert_eq!(200, worlds.status);
    let want = format!(
        "[{{\"world\":2,\"name\":\"2\",\"realm\":\"{realm}\",\"link\":\"wss://game.example.org/ws/radium-1\"}}]"
    );
    let got = json(&worlds);
    assert!(
        support::same_json(&Node::parse(&want).expect("JSON"), &got),
        "world 1 has no JVM endpoint, and 1001 is another realm's: {}",
        got.to_json()
    );
    for old in ["/play?world=2", "/play/?world=2"] {
        let bare = get(&s, old);
        assert_eq!(302, bare.status, "{old}");
        assert_eq!(Some("/play/web?world=2".into()), bare.header("Location"), "{old}");
    }
    let frame = get(&s, "/play/web/frame?world=2");
    assert_eq!(200, frame.status);
    assert!(frame.text().contains("/play/web/client/teavm/classes.js"), "{}", frame.text());
    assert_eq!(Some("SAMEORIGIN".into()), frame.header("X-Frame-Options"));
    assert_eq!("function main() {}\n", get(&s, "/play/web/client/teavm/classes.js").text());
    assert_eq!("pack\n", get(&s, "/play/web/client/pack/a.orsc").text());
    for outside in [
        "/play/web/client/../token",
        "/play/web/client/%2e%2e/token",
        "/play/web/client/..%2Ftoken",
        "/play/web/client/../../token",
        "/play/web/client/index.html",
        "/play/web/client/teavm/../index.html",
        "/play/web/client/teavm/..%2Findex.html",
    ] {
        let r = get(&s, outside);
        assert!(r.status >= 400, "{outside}: {}", r.status);
        assert!(!r.text().contains("location.search"), "{outside}");
    }
}

/// Two worlds one JVM serves share its endpoint's URL, so the clients keep one link for both; a world with none is no
/// browser world.
#[test]
fn worlds_of_one_jvm_share_its_link() {
    let dir = TempDir::new("map-web");
    let published = HashMap::from([(1, "radium-1".to_string()), (2, "radium-1".to_string())]);
    let s = start(dir.path(), &with_play(dir.path()), &[], published);
    let listed = json(&get(&s, "/api/play"));
    assert_eq!(2, listed.size());
    assert_eq!("wss://game.example.org/ws/radium-1", listed.at(0).path("link").as_string_or(""));
    assert_eq!("wss://game.example.org/ws/radium-1", listed.at(1).path("link").as_string_or(""));
}

#[test]
fn a_world_with_no_endpoint_is_no_browser_world() {
    let dir = TempDir::new("map-web");
    let s = start(dir.path(), &with_play(dir.path()), &[], HashMap::new());
    assert_eq!(0, json(&get(&s, "/api/play")).size());
}

#[test]
fn without_a_client_there_is_no_play_page() {
    let dir = TempDir::new("map-web");
    let s = start(dir.path(), &settings(), &[], published());
    for path in ["/play", "/play/", "/play/web", "/play/web/frame", "/api/play", "/play/web/client/teavm/classes.js"] {
        assert_eq!(404, get(&s, path).status, "{path}");
    }
}
