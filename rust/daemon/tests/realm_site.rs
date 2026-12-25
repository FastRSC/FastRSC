//! The game process's routes on its WebSocket port ([`realm_site::mount`]): `/api/worlds` read from the worlds a map
//! endpoint on the port serves ([`ProcessLive`]), while the endpoint's path still takes its map links' upgrades, and a
//! path under no prefix is the port's own.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::sync::Arc;

use fastrsc_bot_transport::{Opening, WebSockets};
use fastrsc_daemon::realm_site;
use fastrsc_map::json::Node;
use fastrsc_map::row::COLUMNS;
use fastrsc_net::ws::HttpService;
use fastrsc_realm_http::RealmSite;
use fastrsc_realm_http::live::{Live, Realm, Realms};
use fastrsc_realm_http::process_live::{self, ProcessLive};
use fastrsc_realm_http::world_capacity::WorldCapacity;
use fastrsc_realm_http::world_links::WorldLinks;
use fastrsc_server::net::map_endpoint::{MapEndpoint, Port};
use fastrsc_server::net::map_links::MapLinks;

struct One(Arc<MapEndpoint>);

impl process_live::Worlds for One {
    fn each(&self, f: &mut dyn FnMut(&str, i32, &Arc<MapLinks>)) {
        for n in self.0.hub().worlds() {
            f("radium", n, self.0.maps());
        }
    }
}

fn exchange(port: u16, request: &str) -> String {
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("connect");
    s.write_all(request.as_bytes()).expect("the request");
    let mut out = Vec::new();
    s.read_to_end(&mut out).expect("the answer");
    String::from_utf8_lossy(&out).into_owned()
}

#[test]
fn the_routes_share_the_port_with_the_endpoints() {
    let sockets = WebSockets::new();
    let listener = sockets
        .listen(Opening {
            address: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            port: 0,
            tls: Arc::new(|| None),
            peers: Arc::new(fastrsc_net::trusted::NoPeers),
            headers: Vec::new(),
            origins: Vec::new(),
            log: Arc::new(|_| {}),
        })
        .expect("the port");
    let port = listener.port();
    let endpoint = Arc::new(
        MapEndpoint::open(
            "radium",
            "radium-1",
            Arc::new(|_, then| then(Ok(None))),
            Arc::new(|_| {}),
            Arc::new(fastrsc_net::trusted::NoPeers),
            &[],
            Port::Shared(sockets.clone(), port),
        )
        .expect("the endpoint"),
    );
    assert_eq!(port, endpoint.port(), "on the port open");
    endpoint.world(1);
    let columns = COLUMNS.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(",");
    for frame in [
        format!(r#"{{"e":"hello","d":{{"world":1,"realm":"radium","name":"1","interval":1,"columns":[{columns}]}}}}"#),
        r#"{"e":"tick","d":{"tick":1,"full":true,"players":{"u":[[1,0,120,650,"Alpha",2,null,10,10,3,"look"]]},"npcs":{"u":[]},"ground":{"u":[]}}}"#.to_string(),
    ] {
        endpoint.publish(1, &Node::parse(&frame).expect("JSON")).expect("published");
    }
    let realms = Arc::new(Realms {
        realms: vec![Realm { key: "radium".to_string(), worlds: vec![1, 2], inputs: None, bake_dir: None }],
        capacity: WorldCapacity::slots_only(),
        browser: false,
        card_nice: 0,
    });
    let links = WorldLinks::new(
        "ws://127.0.0.1:9",
        Box::new(|| Ok([(1, "radium-1".to_string())].into_iter().collect())),
        Box::new(|| 0),
    );
    let live: Arc<dyn Live> = Arc::new(ProcessLive::new(Box::new(One(endpoint.clone())), Some(links)));
    let site = RealmSite::new(realms, live, fastrsc_realm_http::log::none()).expect("the routes");
    let service: Arc<dyn HttpService> = Arc::new(site.service());
    realm_site::mount(&listener, &service).expect("mounted");

    let answer = exchange(port, "GET /api/worlds HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    assert!(answer.starts_with("HTTP/1.1 200 \r\n"), "{answer}");
    // The list, whatever its framing: chunked, its one chunk.
    let list = &answer[answer.find("\r\n[").expect("a list") + 2..=answer.rfind(']').expect("a list")];
    let body = Node::parse(list).expect("JSON");
    let (one, two) = (body.at(0), body.at(1));
    assert_eq!(1, one.path("world").as_int_or(0), "{}", body.to_json());
    assert!(one.path("live").as_boolean_or(false), "world 1 live on the endpoint: {}", body.to_json());
    assert_eq!(1, one.path("players").as_int_or(0), "{}", body.to_json());
    assert_eq!("ws://127.0.0.1:9/ws/radium-1", one.path("link").as_string_or(""), "{}", body.to_json());
    assert!(!two.path("live").as_boolean_or(true), "world 2 served by no endpoint here: {}", body.to_json());
    assert!(two.path("link").is_null(), "{}", body.to_json());

    let page = exchange(
        port,
        "GET /ws/radium-1 HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\
         Sec-WebSocket-Protocol: fastrsc-map.1\r\n\r\n",
    );
    assert!(page.starts_with("HTTP/1.1 101"), "the endpoint's upgrade: {page}");

    let other = exchange(port, "GET /api/realms HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
    assert!(!other.contains("application/json"), "/api/realms itself is the website's: {other}");
}
