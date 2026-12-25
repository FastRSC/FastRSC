//! `PageBuildTest`, translated, but for `theServedBuildIsTheWorldPagesInTheJar`, which needs the built pages and comes
//! with the pages' serving.

use std::collections::BTreeMap;

use fastrsc_web::map::page_build::{PageBuild, entry, version};

#[test]
fn the_build_is_the_entry_scripts_name() {
    let html = "<!doctype html><head><link rel=\"modulepreload\" href=\"/assets/three-Ab1.js\">\
                <script type=\"module\" crossorigin src=\"/assets/world-l_-h8WC1.js\"></script></head>";
    assert_eq!(Some("world-l_-h8WC1.js"), entry(html).as_deref());
    assert_eq!(Some("world-x.js"), entry("<script type=\"module\" src=\"./assets/world-x.js\"></script>").as_deref());
    assert_eq!(
        Some("index-x.js"),
        entry("<script type=\"module\" src=\"/map/assets/index-x.js\"></script>").as_deref()
    );
}

#[test]
fn a_new_bake_is_a_new_version_though_the_page_is_the_same() {
    let roots = |r: &[&str]| r.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let before = version(Some("world-A.js"), &roots(&["/c/realm-b/2222", "/c/realm-a/1111"]));
    let after = version(Some("world-A.js"), &roots(&["/c/realm-b/2222", "/c/realm-a/3333"]));
    assert_eq!(Some("world-A.js /c/realm-a/1111 /c/realm-b/2222"), before.as_deref());
    assert_ne!(before, after);
    assert_eq!(None, version(None, &roots(&["/c/realm-a/1111"])), "a dev page never reloads");
}

fn build(home: &str, world: &str, started: i64) -> Option<String> {
    let v: BTreeMap<String, String> =
        [("home".to_string(), home.to_string()), ("world".to_string(), world.to_string())].into_iter().collect();
    PageBuild::of(&v, started).value
}

#[test]
fn the_build_is_a_digest_of_the_pages_versions_and_when_the_service_started() {
    let b = build("home-A.js /c/a/1", "world-A.js /c/a/1", 1234).expect("a build");
    let (digest, started) = b.split_once(' ').expect("a digest and a start");
    assert!(digest.len() == 16 && digest.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)), "{b}");
    assert_eq!("1234", started, "{b}");
    let first = |s: Option<String>| s.expect("a build").split(' ').next().expect("a digest").to_string();
    assert_eq!(
        digest,
        first(build("home-A.js /c/a/1", "world-A.js /c/a/1", 99)),
        "a restart of the same build has its digest"
    );
    assert_ne!(digest, first(build("home-A.js /c/a/1", "world-A.js /c/a/2", 1234)), "a new bake is a new build");
    assert_eq!(None, PageBuild::of(&BTreeMap::new(), 1234).value, "a dev build has none");
}

#[test]
fn a_page_with_no_bundled_entry_has_no_build() {
    assert_eq!(None, entry("<script type=\"module\" src=\"/src/world/main.tsx\"></script>"));
}
