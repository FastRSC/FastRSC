//! `MapServiceExtensionsTest`, translated: a host application's additions to the map's server: its routes and beans
//! beside the map's, its page under a path of its own, and the map's own answers unchanged by them.
//!
//! Java's host gives configuration classes and beans to the map's Spring context, which the test reads back
//! (`context().getBean`); here the host's routes are given the map's beans ([`Beans`]), which the test holds against
//! the service's. A host page's location is a folder here, where Java takes a URI and adds its closing `/`.

mod support;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use fastrsc_map::json::Value;
use fastrsc_web::http::{Body, Entity, Reply};
use fastrsc_web::map::cache_policy::FOREVER;
use fastrsc_web::map::map_service::{Beans, Extensions, HostPage};
use fastrsc_web::map::map_settings::MapSettings;
use support::fake_sessions::FakeSessions;
use support::{Answer, Service, TempDir};

struct Case {
    dir: TempDir,
    service: Option<Service>,
}

impl Case {
    fn new() -> Case {
        Case { dir: TempDir::new("map-service-extensions"), service: None }
    }

    fn start(&mut self, extensions: Extensions) -> &Service {
        let dir = self.dir.path();
        if !dir.join("bake").exists() {
            support::bake(&dir.join("bake"), "radium", false, &[]);
        }
        let p = support::properties(&[
            ("listen", "127.0.0.1:0"),
            ("bake_dir", "bake"),
            ("worlds", "1"),
            ("link_origin", "ws://127.0.0.1:9"),
        ]);
        let settings = MapSettings::of(&p, dir).expect("the map's settings");
        self.service = Some(
            support::start(settings, Arc::new(FakeSessions::default()), support::no_links(), extensions)
                .expect("started"),
        );
        self.service.as_ref().expect("started")
    }

    fn get(&self, path: &str) -> Answer {
        support::get(self.service.as_ref().expect("a service").port(), path, &[])
    }
}

fn cache(r: &Answer) -> String {
    r.header("Cache-Control").unwrap_or_else(|| "(none)".into())
}

#[test]
fn a_hosts_route_is_served_on_the_maps_port_with_its_beans_and_the_maps() {
    let mut c = Case::new();
    let greeting = Arc::new("hi".to_string());
    let given: Arc<Mutex<Option<Beans>>> = Arc::default();
    let (g, held) = (greeting.clone(), given.clone());
    let s = c.start(Extensions {
        configure: Box::new(move |site, beans| {
            *held.lock().unwrap() = Some(beans.clone());
            let auth = beans.auth.clone();
            site.route(&["GET"], &["/api/hello"], move |_, _| {
                Ok(Reply::Entity(
                    Entity::new(200).body(Body::Json(
                        Value::object(vec![
                            ("text", Value::str(g.as_str())),
                            ("sessions", Value::Int(auth.sessions().len() as i64)),
                            // Java's `hub != null`: the map's reading of the worlds, which the host is given
                            ("hub", Value::Bool(true)),
                        ])
                        .to_json(),
                    )),
                ))
            })
        }),
        pages: Vec::new(),
    });
    let beans = given.lock().unwrap().clone().expect("the host was given the map's beans");
    assert!(Arc::ptr_eq(s.0.game(), &beans.game));
    assert!(Arc::ptr_eq(s.0.auth(), &beans.auth));
    let r = c.get("/api/hello");
    assert_eq!(200, r.status, "{}", r.text());
    assert!(r.text().contains("\"text\":\"hi\""), "{}", r.text());
    assert!(r.text().contains("\"hub\":true"), "{}", r.text());
    assert_eq!("no-store", cache(&r), "an answer under /api is never kept");
    assert_eq!(200, c.get("/api/realms").status, "the map's own routes beside it");
    assert_eq!(200, c.get("/api/auth/status").status);
}

#[test]
fn a_hosts_page_is_its_index_at_each_route_of_its_and_its_files_beside_it() {
    let mut c = Case::new();
    let page = c.dir.path().join("staff-page");
    std::fs::create_dir_all(page.join("assets")).expect("the page's folder");
    std::fs::write(page.join("index.html"), "<!doctype html><title>staff</title>").expect("its index");
    std::fs::write(page.join("assets/main-0a1b2c.js"), "console.log(1)").expect("its script");
    std::fs::write(page.join("icon.svg"), "<svg/>").expect("its icon");
    c.start(Extensions {
        configure: Box::new(|_, _| Ok(())),
        pages: vec![HostPage::page("/staff", page.clone()).expect("a page")],
    });

    for route in ["/staff", "/staff/", "/staff/p/Kestrel", "/staff/logs"] {
        let r = c.get(route);
        assert_eq!(200, r.status, "{route}");
        assert!(r.text().contains("<title>staff</title>"), "{route}: {}", r.text());
        assert_eq!("no-store", cache(&r), "{route}: a staff page is never kept");
    }
    let js = c.get("/staff/assets/main-0a1b2c.js");
    assert_eq!(200, js.status);
    assert_eq!("console.log(1)", js.text());
    assert_eq!(FOREVER, cache(&js), "named by its content: kept for good");
    let icon = c.get("/staff/icon.svg");
    assert_eq!(200, icon.status);
    assert_eq!("no-store", cache(&icon));
    assert_eq!(404, c.get("/staff/assets/gone-0a1b2c.js").status, "a file it lacks is not its index");
    assert_eq!(404, c.get("/staff/assets/chunk").status, "nor anything under assets/, kept for good");
    let encoded = c.get("/st%61ff/p/Kestrel");
    assert_eq!("no-store", cache(&encoded), "a route however it is spelled: {}", encoded.status);
    assert!(c.get("/staff/..%2Findex.html").status >= 400, "nothing outside the page");
}

#[test]
fn a_host_page_neither_shadows_the_map_nor_names_a_folder() {
    for path in ["/api", "/api/staff", "/c", "/play", "/staff/", "staff", "/..", "/a/.", "/a/../b"] {
        assert!(HostPage::page(path, PathBuf::from("/x/")).is_err(), "{path}");
    }
    assert_eq!(PathBuf::from("/x"), HostPage::page("/staff", PathBuf::from("/x")).expect("a page").location);
}

#[test]
fn only_the_root_page_names_routes_and_none_is_the_maps() {
    assert_eq!(
        vec!["/play/{world}".to_string()],
        HostPage::new("/", PathBuf::from("/x/"), &["/play/{world}"]).expect("the root page").routes
    );
    assert!(HostPage::new("/staff", PathBuf::from("/x/"), &["/a"]).is_err());
    for route in [
        "/api/me",
        "/api",
        "/c/x",
        "/play",
        "/play/",
        "/play/web",
        "/play/web/frame",
        "/play/web/client/x",
        "/assets/x",
        "/index.html",
        "/",
        "nowhere",
    ] {
        assert!(HostPage::new("/", PathBuf::from("/x/"), &[route]).is_err(), "{route}");
    }
}
