//! `MapRealmsTest`, translated: two realms served by one service, each its own bake under its own content-addressed
//! root, how long each answer may be kept, and who is sent the staff's 2D floors. The bakes are stand-ins with every
//! file a bake holds: Uranium's with the 3D world, Coleslaw's without.
//!
//! Java adds the route planner's files to Uranium's bake with realm-bake's `Rebake.add`; here they are among the
//! stand-in's files when it is hashed, the bake `Rebake.add` leaves (each under 1 KiB, so with no gzipped copy).

mod support;

use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use fastrsc_map::json::Node;
use fastrsc_map_bake::baked_tree::{self, BakedTree, Info};
use fastrsc_web::map::cache_policy::{FOREVER, NEVER, REVALIDATE, STAFF};
use fastrsc_web::map::map_service::Extensions;
use fastrsc_web::map::map_settings::{COOKIE, MapSettings};
use support::fake_sessions::FakeSessions;
use support::{Answer, Service};

/// `NavFiles.WASM`, `RUNTIME`, `SNAPSHOT` (NavFiles.java:27-29) and `walkFile("uranium")` (NavFiles.java:32).
const WASM: &str = "api/nav/nav.wasm";
const RUNTIME: &str = "api/nav/wasm-gc-module-runtime.js";
const SNAPSHOT: &str = "api/nav/world.snap.gz";
const WALK: &str = "api/nav/uranium.walk";
/// The route planner's files, which Uranium's bake holds as mapBake adds them.
const NAV: [&str; 4] = [WASM, RUNTIME, SNAPSHOT, WALK];

struct Class {
    dir: PathBuf,
    /// One staff member, `Kestrel`, and one player, `Wren`.
    sessions: Arc<FakeSessions>,
    service: Service,
}

static CLASS: LazyLock<Class> = LazyLock::new(|| {
    let dir = support::class_dir("map-realms");
    let nav: Vec<(&str, String)> = NAV.iter().map(|f| (*f, format!("{f} of uranium"))).collect();
    support::bake(&dir.join("bake-uranium"), "uranium", true, &nav);
    support::bake(&dir.join("bake-coleslaw"), "coleslaw", false, &[]);
    let p = support::properties(&[
        ("listen", "127.0.0.1:0"),
        ("link_origin", "ws://127.0.0.1:9"),
        ("realms", "uranium, coleslaw"),
        ("realm.uranium.name", "Uranium"),
        ("realm.uranium.bake_dir", "bake-uranium"),
        // Worlds no JVM serves: they show offline.
        ("realm.uranium.worlds", "1, 2"),
        ("realm.coleslaw.name", "Coleslaw"),
        ("realm.coleslaw.bake_dir", "bake-coleslaw"),
        ("realm.coleslaw.worlds", "1001"),
    ]);
    let settings = MapSettings::of(&p, &dir).expect("the map's settings");
    let sessions = Arc::new(FakeSessions::default().staff("Kestrel", 1, "Admin").player("Wren", &["Wren"]));
    let service = support::start(settings, sessions.clone(), support::no_links(), Extensions::none()).expect("started");
    Class { dir, sessions, service }
});

fn get(path: &str, headers: &[(&str, &str)]) -> Answer {
    support::get(CLASS.service.port(), path, headers)
}

fn realms() -> Node {
    Node::parse(&get("/api/realms", &[]).text()).expect("JSON")
}

/// The root `realm`'s assets are served under.
fn root(realm: &str) -> String {
    for r in realms().elements() {
        if r.path("key").as_string_or("") == realm {
            return r.path("root").as_string_or("");
        }
    }
    panic!("no realm {realm}");
}

fn cache_control(r: &Answer) -> String {
    r.header("Cache-Control").unwrap_or_else(|| "(none)".into())
}

fn assert_kept(policy: &str, status: u16, r: &Answer, what: &str) {
    assert_eq!(status, r.status, "{what}");
    assert_eq!(policy, cache_control(r), "{what}");
}

#[test]
fn the_realms_are_listed_in_the_settings_order_with_their_names_roots_and_worlds() {
    let r = get("/api/realms", &[]);
    assert_kept(REVALIDATE, 200, &r, "the roots' list");
    assert_eq!(Some("public, max-age=1".into()), r.header("CDN-Cache-Control"), "a shared cache's second");
    let realms = Node::parse(&r.text()).expect("JSON");
    assert_eq!(2, realms.size());
    assert_eq!("uranium", realms.at(0).path("key").as_string_or(""));
    assert_eq!("Uranium", realms.at(0).path("name").as_string_or(""));
    let hash = baked_tree::info(&CLASS.dir.join("bake-uranium")).expect("a bake").hash;
    assert_eq!(format!("/c/uranium/{hash}"), realms.at(0).path("root").as_string_or(""));
    assert!(realms.at(0).path("baked").as_boolean_or(false));
    assert_eq!("[1,2]", realms.at(0).path("worlds").to_json());
    assert_eq!("Coleslaw", realms.at(1).path("name").as_string_or(""));
    let coleslaw = realms.at(1).path("root").as_string_or("");
    let h = coleslaw.strip_prefix("/c/coleslaw/").unwrap_or("");
    assert!(h.len() == 16 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)), "{coleslaw}");
    assert!(!realms.at(1).path("baked").as_boolean_or(true), "a bake without the 3D world");
    assert_eq!("[1001]", realms.at(1).path("worlds").to_json());
}

#[test]
fn each_realm_serves_its_own_bake_under_its_root_for_good() {
    for realm in ["uranium", "coleslaw"] {
        let root = root(realm);
        let hash = &root[root.rfind('/').expect("a root") + 1..];
        for path in [
            "api/map/floors",
            "api/map/floor/0.public.png",
            "api/map/floor/3.public.geojson",
            "api/world/scenery.json",
            "api/items/defs-full",
        ] {
            let r = get(&format!("{root}/{path}"), &[]);
            assert_kept(FOREVER, 200, &r, &format!("{realm} {path}"));
            assert_eq!(format!("{path} of {realm}"), r.text(), "the realm's own file");
            assert_eq!(Some(format!("\"{hash}\"")), r.header("ETag"), "a strong ETag");
            assert_eq!(Some(baked_tree::content_type(path).to_string()), r.header("Content-Type"), "{path}");
        }
    }
    let manifest = format!("{}/api/world3d/manifest.json", root("uranium"));
    let baked = get(&manifest, &[]);
    assert_kept(FOREVER, 200, &baked, "a baked realm's 3D world");
    let etag = baked.header("ETag").expect("an ETag");
    assert_kept(FOREVER, 304, &get(&manifest, &[("If-None-Match", &etag)]), "revalidated by its ETag");
    assert_eq!(
        vec![0x1f, 0x8b],
        get(&format!("{}/api/world3d/bundle/f0_0.bin", root("uranium")), &[]).body,
        "a bundle as it is stored, gzipped, with no encoding"
    );
    assert_kept(NEVER, 404, &get(&format!("{}/api/world3d/manifest.json", root("coleslaw")), &[]), "a bake without it");
}

#[test]
fn the_route_planners_files_are_served_under_the_realms_root_as_their_types() {
    let types = [
        (WASM, "application/wasm"),
        (RUNTIME, "text/javascript"),
        (SNAPSHOT, "application/gzip"),
        (WALK, "application/octet-stream"),
    ];
    for (path, kind) in types {
        let r = get(&format!("{}/{path}", root("uranium")), &[]);
        assert_kept(FOREVER, 200, &r, path);
        assert_eq!(Some(kind.to_string()), r.header("Content-Type"), "{path}");
        assert!(r.header("Content-Encoding").is_none(), "{path} as it is stored");
        assert_eq!(format!("{path} of uranium"), r.text());
    }
    assert_kept(NEVER, 404, &get(&format!("{}/{WASM}", root("coleslaw")), &[]), "a bake without them");
}

#[test]
fn a_file_with_a_gzipped_copy_is_sent_gzipped_to_who_takes_it() {
    let defs = format!("{}/api/items/defs", root("uranium"));
    let gz = get(&defs, &[("Accept-Encoding", "br, gzip")]);
    assert_kept(FOREVER, 200, &gz, "the gzipped copy");
    assert_eq!(Some("gzip".into()), gz.header("Content-Encoding"));
    assert_eq!(Some("Accept-Encoding".into()), gz.header("Vary"));
    let etag = gz.header("ETag").unwrap_or_default();
    assert!(etag.ends_with("-gz\""), "an ETag of its own");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz.body[..]).read_to_string(&mut text).expect("gzip");
    assert_eq!("api/items/defs of uranium", text);
    let plain = get(&defs, &[("Accept-Encoding", "gzip;q=0")]);
    assert_eq!("api/items/defs of uranium", plain.text(), "refused gzip");
    assert!(plain.header("Content-Encoding").is_none());
    assert_eq!(Some("Accept-Encoding".into()), plain.header("Vary"));
    assert_kept(FOREVER, 304, &get(&defs, &[("If-None-Match", &etag)]), "either encoding's ETag");
}

#[test]
fn the_staffs_floors_are_sent_to_a_staff_session_alone_and_revalidated_each_time() {
    let staff_floor = format!("{}/api/map/floor/0.png", root("uranium"));
    for path in [
        "0.png",
        "1.walls-fill.png",
        "2.walls-lines.png",
        "3.geojson",
        "3.geojson.gz",
        "0.tiles/0/0_0.png",
        "2.walls-lines.tiles/0/0_0.png",
    ] {
        let r = get(&format!("{}/api/map/floor/{path}", root("uranium")), &[]);
        assert_kept(NEVER, 403, &r, &format!("anyone: {path}"));
    }
    let player_cookie = format!("{COOKIE}={}", CLASS.sessions.start("Wren", "").token);
    assert_kept(NEVER, 403, &get(&staff_floor, &[("Cookie", &player_cookie)]), "a player's session");
    let cookie = format!("{COOKIE}={}", CLASS.sessions.start("Kestrel", "").token);
    let staff = get(&staff_floor, &[("Cookie", &cookie)]);
    assert_kept(STAFF, 200, &staff, "a staff session");
    assert_eq!("api/map/floor/0.png of uranium", staff.text());
    let etag = staff.header("ETag").expect("an ETag");
    assert_kept(STAFF, 304, &get(&staff_floor, &[("Cookie", &cookie), ("If-None-Match", &etag)]), "");
    assert_kept(NEVER, 403, &get(&staff_floor, &[("If-None-Match", &etag)]), "anyone, revalidating");
    assert_kept(
        FOREVER,
        200,
        &get(&format!("{}/api/map/floor/0.public.png", root("uranium")), &[("Cookie", &cookie)]),
        "the public's floors, to staff too",
    );
    assert_kept(
        FOREVER,
        200,
        &get(&format!("{}/api/map/floor/1.walls-fill.public.tiles/0/0_0.png", root("uranium")), &[]),
        "the public's floor tiles, to anyone",
    );
}

#[test]
fn what_is_live_or_personal_is_never_kept() {
    assert_kept(NEVER, 200, &get("/api/auth/status", &[]), "the login's status");
    assert_kept(NEVER, 404, &get("/c/uranium/0000000000000000/api/map/floors", &[]), "another bake");
    assert_kept(NEVER, 404, &get("/c/elsewhere/0000000000000000/api/map/floors", &[]), "no such realm");
    assert_kept(NEVER, 404, &get(&format!("{}/api/map/nothing.json", root("uranium")), &[]), "no such file");
    assert_kept(NEVER, 404, &get(&format!("{}/api/../bake.json", root("uranium")), &[]), "outside the bake");
}

#[test]
fn the_service_serves_nothing_of_the_map_outside_the_roots() {
    let u = root("uranium");
    for path in [
        format!("{u}/api/map/floor/0.danger.png"),
        format!("{u}/api/map/floor/0.components.bin"),
        format!("{u}/api/auth/status"),
        format!("{u}/index.html"),
        "/api/map/floors".into(),
        "/api/map/root".into(),
        "/api/world3d/manifest.json".into(),
        "/api/items/defs".into(),
    ] {
        let r = get(&path, &[]);
        assert_eq!(4, r.status / 100, "{path}");
        assert_eq!(NEVER, cache_control(&r), "{path}");
    }
}

#[test]
fn a_bake_of_another_format_or_changed_since_is_refused() {
    let bake_dir = CLASS.dir.join("bake-refused");
    let info = support::bake(&bake_dir, "refused", false, &[]);
    BakedTree::open(&bake_dir).expect("the bake as it was made");
    std::fs::write(bake_dir.join(&info.hash).join("api/map/floors"), "changed").expect("a change");
    let refused = |dir: &std::path::Path| BakedTree::open(dir).err().expect("refused");
    assert!(refused(&bake_dir).contains("was changed after it was baked"));
    support::write_info(&bake_dir, &Info { format: "0.0.0".into(), ..info.clone() });
    assert!(refused(&bake_dir).contains("of format 0.0.0"));
    std::fs::remove_file(bake_dir.join(&info.hash).join("api/map/floor/2.public.png")).expect("a floor gone");
    support::write_info(&bake_dir, &info);
    assert!(refused(&bake_dir).contains("lacks api/map/floor/2.public.png"), "a bake without the public's floors");
    assert!(refused(&CLASS.dir.join("no-bake")).contains("no bake directory"));
}
