//! `MapWebTest`'s world list, translated: two worlds one endpoint serves share its link, each listed with it, and a
//! world with a link is a browser world where the website serves the browser client; one with none is none.

mod support;

use std::collections::HashMap;
use std::sync::Arc;

use fastrsc_map::json::{Node, Value};
use fastrsc_realm_http::live::{Live, Realm, Realms};
use fastrsc_realm_http::world_capacity::WorldCapacity;
use fastrsc_realm_http::worlds_endpoint::WorldsEndpoint;

fn listed(links: HashMap<i32, String>, browser: bool) -> Node {
    let realms = Arc::new(Realms {
        realms: vec![Realm { key: "radium".to_string(), worlds: vec![1, 2], inputs: None, bake_dir: None }],
        capacity: WorldCapacity::slots_only(),
        browser,
        card_nice: 0,
    });
    let live: Arc<dyn Live> = Arc::new(support::FedLive { links, ..Default::default() });
    Node::parse(&Value::Array(WorldsEndpoint::new(realms, live).listing()).to_json()).expect("JSON")
}

#[test]
fn worlds_of_one_endpoint_share_its_link_and_a_world_with_none_is_no_browser_world() {
    let link = "wss://game.example.org/ws/radium-1".to_string();
    let all = listed(HashMap::from([(1, link.clone()), (2, link.clone())]), true);
    for i in 0..2 {
        assert_eq!(link, all.at(i).path("link").as_string_or(""), "{}", all.to_json());
        assert!(all.at(i).path("browser").as_boolean_or(false), "{}", all.to_json());
    }
    let none = listed(HashMap::new(), true);
    assert!(none.at(0).path("link").is_null(), "{}", none.to_json());
    assert!(!none.at(0).path("browser").as_boolean_or(true));
    let no_client = listed(HashMap::from([(1, link)]), false);
    assert!(!no_client.at(0).path("browser").as_boolean_or(true), "no browser client served");
}

/// As the website's, a read of the routes by a page of another origin is answered with nothing that lets it read
/// the answer.
#[test]
fn a_page_of_another_origin_is_let_read_nothing() {
    use std::io::{Read, Write};
    let realms = Arc::new(Realms {
        realms: vec![Realm { key: "radium".to_string(), worlds: vec![1], inputs: None, bake_dir: None }],
        capacity: WorldCapacity::slots_only(),
        browser: false,
        card_nice: 0,
    });
    let live: Arc<dyn Live> = Arc::new(support::FedLive::default());
    let site = fastrsc_realm_http::RealmSite::new(realms, live, fastrsc_realm_http::log::none()).expect("the routes");
    let server = fastrsc_http::Server::bind("127.0.0.1:0", site.site).expect("bind");
    let addr = server.local_addr().expect("address");
    std::thread::spawn(move || server.run());
    for method in ["GET", "HEAD"] {
        let mut s = std::net::TcpStream::connect(addr).expect("connect");
        write!(
            s,
            "{method} /api/worlds HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: https://elsewhere.example\r\nConnection: close\r\n\r\n"
        )
        .expect("the request");
        let mut answer = String::new();
        s.read_to_string(&mut answer).expect("the answer");
        assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
        assert!(!answer.to_ascii_lowercase().contains("access-control-"), "{method}: {answer}");
    }
}

/// The answer of `GET /api/worlds` of a process whose one realm runs `worlds`, its head lowercased.
fn worlds_head(worlds: Vec<i32>) -> String {
    use std::io::{Read, Write};
    let realms = Arc::new(Realms {
        realms: vec![Realm { key: "radium".to_string(), worlds, inputs: None, bake_dir: None }],
        capacity: WorldCapacity::slots_only(),
        browser: false,
        card_nice: 0,
    });
    let live: Arc<dyn Live> = Arc::new(support::FedLive::default());
    let site = fastrsc_realm_http::RealmSite::new(realms, live, fastrsc_realm_http::log::none()).expect("the routes");
    let server = fastrsc_http::Server::bind("127.0.0.1:0", site.site).expect("bind");
    let addr = server.local_addr().expect("address");
    std::thread::spawn(move || server.run());
    let mut s = std::net::TcpStream::connect(addr).expect("connect");
    s.write_all(b"GET /api/worlds HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").expect("the request");
    let mut answer = String::new();
    s.read_to_string(&mut answer).expect("the answer");
    answer.split("\r\n\r\n").next().unwrap_or_default().to_ascii_lowercase()
}

/// No browser keeps the world list; a shared cache keeps it a second, and an empty one not at all.
#[test]
fn the_world_list_is_kept_by_no_browser_and_an_empty_one_by_no_cache() {
    let listed = worlds_head(vec![1, 2]);
    assert!(listed.starts_with("http/1.1 200 "), "{listed}");
    assert!(listed.contains("\r\ncache-control: no-store"), "{listed}");
    assert!(listed.contains("\r\ncdn-cache-control: public, max-age=1"), "{listed}");
    let empty = worlds_head(Vec::new());
    assert!(empty.contains("\r\ncache-control: no-store"), "{empty}");
    assert!(!empty.contains("cdn-cache-control"), "{empty}");
}
