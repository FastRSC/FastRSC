//! `StaffFloorPathsTest`, translated: the staff's floors (`BakedTree.staffOnly`) under every spelling of their path:
//! percent-encoded, with `.`, `..` and repeated `/` segments, path parameters (`;jsessionid=…`), and in another case.
//! Each request line is sent as written, on a socket of its own, so no client normalises it first. Without a staff
//! session, a spelling the servlet container maps to the floor is refused, 403, by `CachePolicy` and by `RealmFiles`
//! alike; one it does not map there is no floor (404), or no path at all (400); none is ever the floor.

mod support;

use std::sync::{Arc, LazyLock};

use fastrsc_web::map::cache_policy::{FOREVER, NEVER};
use fastrsc_web::map::map_service::Extensions;
use fastrsc_web::map::map_settings::{COOKIE, MapSettings};
use support::Service;
use support::fake_sessions::FakeSessions;

const FLOOR: &str = "api/map/floor/0.png of uranium";

struct Class {
    hash: String,
    sessions: Arc<FakeSessions>,
    service: Service,
}

static CLASS: LazyLock<Class> = LazyLock::new(|| {
    let dir = support::class_dir("staff-floor-paths");
    let hash = support::bake(&dir.join("bake-uranium"), "uranium", true, &[]).hash;
    let p = support::properties(&[
        ("listen", "127.0.0.1:0"),
        ("link_origin", "ws://127.0.0.1:9"),
        ("realms", "uranium"),
        ("realm.uranium.name", "Uranium"),
        ("realm.uranium.bake_dir", "bake-uranium"),
        ("realm.uranium.worlds", "1"),
    ]);
    let settings = MapSettings::of(&p, &dir).expect("the map's settings");
    let sessions = Arc::new(FakeSessions::default().staff("Kestrel", 1, "Admin").player("Wren", &["Wren"]));
    let service = support::start(settings, sessions.clone(), support::no_links(), Extensions::none()).expect("started");
    Class { hash, sessions, service }
});

struct Answer {
    status: u16,
    head: String,
    body: String,
}

/// `method target` sent as written, with `headers`.
fn send(method: &str, target: &str, headers: &[&str]) -> Answer {
    let (status, head, body) = support::raw(CLASS.service.port(), method, target, headers);
    Answer { status, head, body }
}

fn get(target: &str, headers: &[&str]) -> Answer {
    send("GET", target, headers)
}

/// Spellings the container maps to the staff's floor of Uranium, `/c/uranium/<hash>/api/map/floor/0.png`.
fn floor_spellings() -> Vec<(&'static str, String)> {
    let h = &CLASS.hash;
    let first = format!("%{:x}{}", h.as_bytes()[0], &h[1..]);
    vec![
        ("plain", format!("/c/uranium/{h}/api/map/floor/0.png")),
        ("the prefix encoded", format!("/%63/uranium/{h}/api/map/floor/0.png")),
        ("the prefix and the key encoded", format!("/%63/%75ranium/{h}/api/map/floor/0.png")),
        ("the key encoded", format!("/c/%75%72%61%6e%69%75%6d/{h}/api/map/floor/0.png")),
        ("the hash's first digit encoded", format!("/c/uranium/{first}/api/map/floor/0.png")),
        ("the file's path encoded", format!("/c/uranium/{h}/%61pi/map/floor/%30%2Epng")),
        ("every byte encoded", format!("/{}", encode_all(&format!("c/uranium/{h}/api/map/floor/0.png")))),
        ("a session id", format!("/c/uranium/{h}/api/map/floor/0.png;jsessionid=0123456789ABCDEF")),
        ("a parameter on the prefix", format!("/c;x=1/uranium/{h}/api/map/floor/0.png")),
        ("a parameter on the key", format!("/c/uranium;x=1/{h}/api/map/floor/0.png")),
        ("a parameter on the hash", format!("/c/uranium/{h};x=1/api/map/floor/0.png")),
        ("a parameter mid-path", format!("/c/uranium/{h}/api;x=1/map/floor/0.png")),
        ("an empty parameter", format!("/c;/uranium/{h}/api/map/floor/0.png")),
        ("a dot segment", format!("/c/./uranium/{h}/api/map/./floor/0.png")),
        ("a dot segment encoded", format!("/c/%2e/uranium/{h}/api/map/floor/0.png")),
        ("up from the api", format!("/api/../c/uranium/{h}/api/map/floor/0.png")),
        ("up from the api, encoded", format!("/api/%2e%2e/c/uranium/{h}/api/map/floor/0.png")),
        ("up from a page", format!("/map/../c/uranium/{h}/api/map/floor/0.png")),
        ("up within the bake", format!("/c/uranium/{h}/api/map/x/../floor/0.png")),
        ("up from another realm's key", format!("/c/coleslaw/../uranium/{h}/api/map/floor/0.png")),
        ("a doubled slash first", format!("//c/uranium/{h}/api/map/floor/0.png")),
        ("a doubled slash after the prefix", format!("/c//uranium/{h}/api/map/floor/0.png")),
        ("a doubled slash in the file's path", format!("/c/uranium/{h}/api//map//floor/0.png")),
        ("a dot segment with a parameter", format!("/c/.;x=1/uranium/{h}/api/map/floor/0.png")),
        ("the gzipped copy's name", format!("/c/uranium/{h}/api/map/floor/0.png.gz")),
        ("the floor's lines", format!("/%63/uranium/{h}/api/map/floor/0.walls-lines.png")),
        ("the floor's features", format!("/%63/uranium/{h}/api/map/floor/0.geojson")),
    ]
}

fn encode_all(path: &str) -> String {
    path.chars().map(|c| if c == '/' { "/".to_string() } else { format!("%{:02X}", c as u32) }).collect()
}

/// A session cookie of `name`'s, as a sign-in starts one.
fn cookie(name: &str) -> String {
    format!("{COOKIE}={}", CLASS.sessions.start(name, "").token)
}

fn check(failures: &mut Vec<String>, what: &str, a: Answer, status: u16) {
    if a.status != status || a.body.contains(" of uranium") {
        failures.push(format!("{what}: {} {}", a.status, a.body.trim()));
    } else if !a.head.to_lowercase().contains("cache-control: no-store") {
        failures.push(format!("{what}: kept, {}", a.head));
    }
}

#[test]
fn every_spelling_of_a_staff_floor_is_refused_without_a_staff_session() {
    let player = format!("Cookie: {}", cookie("Wren"));
    let mut failures = Vec::new();
    for (name, path) in floor_spellings() {
        for method in ["GET", "HEAD"] {
            check(&mut failures, &format!("{name}, {method}, no session"), send(method, &path, &[]), 403);
            check(
                &mut failures,
                &format!("{name}, {method}, a player's session"),
                send(method, &path, &[&player]),
                403,
            );
        }
        let revalidating = format!("If-None-Match: \"{}\"", CLASS.hash);
        check(&mut failures, &format!("{name}, revalidating"), get(&path, &[&revalidating]), 403);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_staff_session_is_sent_the_floor_under_any_of_those_spellings() {
    let staff = format!("Cookie: {}", cookie("Kestrel"));
    for (name, path) in floor_spellings() {
        if path.contains("walls-lines") || path.contains("geojson") || path.ends_with(".gz") {
            continue;
        }
        let a = get(&path, &[&staff]);
        assert_eq!(200, a.status, "{name}");
        assert_eq!(FLOOR, a.body, "{name}");
    }
}

#[test]
fn spellings_the_container_does_not_map_to_the_floor_are_no_floor() {
    let h = &CLASS.hash;
    let other = [
        format!("/C/uranium/{h}/api/map/floor/0.png"),
        format!("/%43/uranium/{h}/api/map/floor/0.png"),
        format!("/c/Uranium/{h}/api/map/floor/0.png"),
        format!("/c/uranium/{}/api/map/floor/0.png", h.to_uppercase()),
        format!("/c/uranium/{h}/API/map/floor/0.png"),
        format!("/c/uranium/{h}/api/map/floor/0.PNG"),
        format!("/c%2Furanium/{h}/api/map/floor/0.png"),
        format!("/c/uranium%2F{h}/api/map/floor/0.png"),
        format!("/c/uranium/{h}%2Fapi%2Fmap%2Ffloor%2F0.png"),
        format!("/c/uranium/{h}/api%5Cmap%5Cfloor%5C0.png"),
        format!("/c\\uranium\\{h}\\api\\map\\floor\\0.png"),
        format!("/c/uranium/{h}/api/map/floor/0.png%00"),
        format!("/c/uranium/{h}/api/map/floor/0.png%3Bx=1"),
        format!("/c/uranium/{h}/api/map/floor/.0.png"),
        format!("/../c/uranium/{h}/api/map/floor/0.png"),
        format!("/%2e%2e/c/uranium/{h}/api/map/floor/0.png"),
        format!("/c/uranium/{h}/../{h}/api/map/floor/0.png%20"),
        format!("/c/uranium/{h}/api/map/floor/0.png/"),
    ];
    let mut failures = Vec::new();
    for t in &other {
        let a = get(t, &[]);
        if a.status == 200 || a.body.contains(" of uranium") {
            failures.push(format!("{t}: {} {}", a.status, a.body.trim()));
        }
        assert_ne!(200, a.status, "{t}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_publics_files_are_still_sent_for_good() {
    let a = get(&format!("/%63/uranium/{}/api/map/floor/0.public.png", CLASS.hash), &[]);
    assert_eq!(200, a.status);
    assert_eq!("api/map/floor/0.public.png of uranium", a.body);
    assert!(a.head.contains(FOREVER), "{}", a.head);
    assert!(!a.head.contains(NEVER), "{}", a.head);
}
