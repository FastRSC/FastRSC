//! `RealmCard3dTest`, translated: the realms' 3D cards over a served map (`RealmCard3d`): a realm whose data root, conf
//! and client cache are set (the test data root's Coleslaw realm, the client's own cache) has a frame of now in its
//! shot, each frame of now's neighbours drawn once for every caller and kept for good, any other refused, and its link
//! preview the frame of now; a realm without them has no card and no preview.
//!
//! Java's serves the whole website (`WebFixture`, a database among it); here the map's realms answer
//! (`/api/realms/players`) and the cards' routes are served alone. The pages' previews (`/`, `/worlds/radium`) need
//! the whole website and are not served here.

#[path = "../../world/tests/common/mod.rs"]
mod common;
mod support;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;

use fastrsc_http::{Server, Site};
use fastrsc_map::json::Node;
use fastrsc_realm_http::card3d::card_angle;
use fastrsc_realm_http::live::{self, Realm, Realms};
use fastrsc_realm_http::realm_card3d::{self, FRAME_MS, HEIGHT, RealmCard3d, WIDTH};
use fastrsc_realm_http::realm_cards::RealmCards;
use fastrsc_realm_http::world_capacity::WorldCapacity;
use fastrsc_realm_http::worlds_endpoint::WorldsEndpoint;

#[test]
fn every_realms_frames_begin_together() {
    assert_eq!(0, realm_card3d::frame(0));
    assert_eq!(0, realm_card3d::frame(FRAME_MS - 1));
    assert_eq!(1, realm_card3d::frame(FRAME_MS));
    assert_eq!(-1, realm_card3d::frame(-1));
}

struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Answer {
    fn header(&self, name: &str) -> String {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.clone()).unwrap_or_default()
    }
}

/// `GET path`, its connection closed after.
fn get(addr: SocketAddr, path: &str) -> Answer {
    let mut s = TcpStream::connect(addr).expect("connect");
    write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").expect("the request");
    let mut r = BufReader::new(s);
    let mut line = String::new();
    r.read_line(&mut line).expect("the status line");
    let status = line.split(' ').nth(1).and_then(|c| c.parse().ok()).expect("a status");
    let mut headers = Vec::new();
    loop {
        line.clear();
        r.read_line(&mut line).expect("a header");
        let l = line.trim_end();
        if l.is_empty() {
            break;
        }
        let (n, v) = l.split_once(':').expect("a header");
        headers.push((n.to_string(), v.trim().to_string()));
    }
    let mut raw = Vec::new();
    r.read_to_end(&mut raw).expect("the body");
    let chunked = headers.iter().any(|(n, v)| n.eq_ignore_ascii_case("Transfer-Encoding") && v.contains("chunked"));
    let body = if chunked { dechunk(&raw) } else { raw };
    Answer { status, headers, body }
}

fn dechunk(mut raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let end = raw.windows(2).position(|w| w == b"\r\n").expect("a chunk's size");
        let size = usize::from_str_radix(std::str::from_utf8(&raw[..end]).unwrap().trim(), 16).expect("a size");
        raw = &raw[end + 2..];
        if size == 0 {
            return out;
        }
        out.extend_from_slice(&raw[..size]);
        raw = &raw[size + 2..];
    }
}

fn number(n: &Node) -> f64 {
    match n {
        Node::Int(i) => f64::from(*i),
        Node::Long(l) => *l as f64,
        Node::Double(d) => *d,
        _ => -1.0,
    }
}

#[test]
fn a_realm_with_its_inputs_serves_its_frames_and_its_preview() {
    let Some(root) = common::data_root() else { return };
    let cache = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../clients/openrsc/Client_Base/Cache"));
    let realm = |key: &str, worlds: Vec<i32>, inputs| Realm { key: key.to_string(), worlds, inputs, bake_dir: None };
    let settings = Arc::new(Realms {
        realms: vec![
            realm("kimchi", vec![1001], live::inputs(&root, "rsccoleslaw.conf", Some(&cache))),
            realm("radium", vec![1], None),
        ],
        capacity: WorldCapacity::slots_only(),
        browser: false,
        card_nice: 0,
    });
    let endpoint = Arc::new(WorldsEndpoint::new(settings.clone(), Arc::new(support::FedLive::default())));
    let cards: Arc<dyn RealmCards> =
        Arc::new(RealmCard3d::new(settings.clone(), endpoint.clone(), fastrsc_realm_http::log::none()));
    endpoint.cards_made(cards.clone());
    let mut site = Site::new();
    cards.clone().routes(&mut site).expect("the cards' routes");
    let server = Server::bind("127.0.0.1:0", site).expect("bind");
    let addr = server.local_addr().expect("address");
    std::thread::spawn(move || server.run());

    let shots = Node::parse(&endpoint.realm_players().expect("the realms' shots").to_json()).expect("JSON");
    let text = shots.to_json();
    assert!(shots.path("radium").path("frame").is_null(), "radium has no inputs: {text}");
    let frame = shots.path("kimchi").path("frame").as_long_or(-1);
    assert!(frame > 0, "kimchi's frame of now: {text}");
    assert!(shots.path("radium").path("view").is_null(), "no frame, no view: {text}");
    // No world is live: the view is of the realm's first world, the frame's angle, a tile of the map at the card's zoom.
    let view = shots.path("kimchi").path("view");
    let view_text = view.to_json();
    assert_eq!(1001, view.path("world").as_int_or(-1), "the realm's first world: {view_text}");
    let angle = &card_angle::ALL[frame.rem_euclid(card_angle::ALL.len() as i64) as usize];
    assert_eq!(angle.yaw, number(view.path("yaw")), "the frame's yaw: {view_text}");
    assert_eq!(angle.pitch, number(view.path("pitch")), "the frame's pitch: {view_text}");
    let x = number(view.path("x"));
    let z = number(view.path("z"));
    let floor = view.path("floor").as_int_or(-1);
    assert!(
        (0.0..1008.0).contains(&x) && (0.0..944.0).contains(&z) && (0..=3).contains(&floor),
        "a tile of the map: {view_text}"
    );
    let zoom = number(view.path("zoom"));
    assert!(
        zoom >= (f64::from(HEIGHT) / 40.0).floor() && zoom <= (f64::from(HEIGHT) / 14.0).ceil(),
        "the card's tiles top to bottom: {view_text}"
    );
    assert!(((x * 10.0) - (x * 10.0).round_ties_even()).abs() <= 1e-9, "to a tenth: {view_text}");

    let first = get(addr, &format!("/api/realms/kimchi/card3d/{frame}.jpg"));
    assert_eq!(200, first.status);
    assert_eq!("image/jpeg", first.header("Content-Type"));
    let keep = first.header("Cache-Control");
    assert!(keep.contains("max-age=31536000") && keep.contains("public") && keep.contains("immutable"), "{keep}");
    let (w, h) = jpeg_size(&first.body);
    assert_eq!(format!("{WIDTH}x{HEIGHT}"), format!("{w}x{h}"));
    assert_eq!(first.body, get(addr, &format!("/api/realms/kimchi/card3d/{frame}.jpg")).body, "drawn once");

    assert_eq!(404, get(addr, &format!("/api/realms/kimchi/card3d/{}.jpg", frame + 5)).status);
    assert_eq!(404, get(addr, &format!("/api/realms/kimchi/card3d/{}.jpg", frame - 5)).status);
    assert_eq!(404, get(addr, &format!("/api/realms/radium/card3d/{frame}.jpg")).status);

    let preview = get(addr, &format!("/api/realms/kimchi/card.jpg?v={frame}"));
    assert_eq!(200, preview.status);
    assert_eq!(first.body, preview.body, "a preview's v its frame");
    let kept = preview.header("Cache-Control");
    assert!(kept.contains("max-age=31536000") && kept.contains("immutable"), "{kept}");
    for other in [String::new(), format!("?v={}", frame - 50)] {
        let card = get(addr, &format!("/api/realms/kimchi/card.jpg{other}"));
        assert_eq!(200, card.status, "{other}");
        assert_eq!("image/jpeg", card.header("Content-Type"));
        let brief = card.header("Cache-Control");
        assert!(brief.contains("max-age=5") && !brief.contains("immutable"), "{other}: {brief}");
    }
    assert_eq!(404, get(addr, "/api/realms/radium/card.jpg").status, "radium has no card");
    assert_eq!(404, get(addr, "/api/realms/nowhere/card.jpg").status, "nor a key of no realm's");
}

/// A baseline JPEG's width and height, from its start-of-frame segment.
fn jpeg_size(jpg: &[u8]) -> (usize, usize) {
    let mut i = 2;
    while i + 9 < jpg.len() {
        assert_eq!(0xFF, jpg[i], "a marker");
        let marker = jpg[i + 1];
        let len = usize::from(jpg[i + 2]) << 8 | usize::from(jpg[i + 3]);
        if marker == 0xC0 {
            let h = usize::from(jpg[i + 5]) << 8 | usize::from(jpg[i + 6]);
            let w = usize::from(jpg[i + 7]) << 8 | usize::from(jpg[i + 8]);
            return (w, h);
        }
        i += 2 + len;
    }
    panic!("no start of frame");
}
