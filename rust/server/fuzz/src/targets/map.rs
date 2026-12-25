//! The live map's inputs: a world's feed frames (WorldWire) read and applied to a hub, a page's map token, and the
//! map's JSON, the JSON feed's frames applied too.

use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::Node;
use fastrsc_map::map_hub::{MapHub, Sink};
use fastrsc_map::map_token::{MapToken, TokenError};
use fastrsc_map::public_ids::PublicIds;
use fastrsc_map::view_scope::ViewScope;
use fastrsc_map::world_wire::Decoder;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

struct Viewer;

impl Sink for Viewer {
    fn event(&self, _event: &str, _data: &str) {}

    fn frame(&self, _frame: &Arc<[u8]>) {}

    fn end(&self, _code: i32, _msg: &str) {}
}

fn hub() -> MapHub {
    let hub = MapHub::new(
        ViewScope::Public,
        PublicIds::new([0x1234_5678_9abc_def0, -0x0fed_cba9_8765_4321, 0x0bad_cafe_dead_beef, 42], 777),
        Arc::new(|| 1_000_000),
        Arc::new(|_| {}),
    );
    hub.attach(FeedWorld::new(1));
    let _ = hub.join_anonymous(Arc::new(Viewer), 1);
    let _ = hub.join(Arc::new(Viewer), ViewScope::Everything, 1);
    hub
}

/// A world's feed: frames, each a u16 length and its bytes, read in order by one reader, each frame read applied to a
/// hub's world with two viewers; a frame that does not read loses the world's rows, as a link that broke.
pub fn world_wire(data: &[u8]) {
    let mut d = Decoder::new();
    let h = hub();
    let mut at = 0;
    let mut now = 1_000_000;
    while data.len() - at >= 2 {
        let n = (usize::from(data[at]) << 8 | usize::from(data[at + 1])).min(data.len() - at - 2);
        let frame = &data[at + 2..at + 2 + n];
        at += 2 + n;
        now += 640;
        match d.decode(frame) {
            Ok(f) => {
                if h.apply(1, &f, now).is_err() {
                    let _ = h.lost(1);
                    d.reset();
                }
            }
            Err(_) => {
                let _ = h.lost(1);
                d.reset();
            }
        }
        let _ = d.sizes();
    }
}

fn k9() -> Vec<u8> {
    (0..32u32).map(|i| (i * 37 + 1) as u8).collect()
}

fn key(id: i64) -> Option<Vec<u8>> {
    match id {
        7 => Some(vec![b'k'; 32]),
        9 => Some(k9()),
        _ => None,
    }
}

/// What Java's verify made of each token of `rust/map/tests/vectors/token-vectors.txt`: `ok` or `refused: <why>`.
fn token_oracle() -> &'static HashMap<String, String> {
    static O: OnceLock<HashMap<String, String>> = OnceLock::new();
    O.get_or_init(|| {
        let path = super::rust_dir().join("map/tests/vectors/token-vectors.txt");
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut o = HashMap::new();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f[0] == "verify" && f.len() >= 3 && f[2] != "failed" {
                let outcome =
                    if f[2] == "ok" { "ok".to_string() } else { format!("refused: {}", f.get(3).unwrap_or(&"")) };
                o.insert(f[1].to_string(), outcome);
            }
        }
        o
    })
}

/// A page's map token, of any bytes, verified against two keys, at the vectors' time; a token Java verified is held
/// to its outcome. One that verifies is signed again and verifies the same.
pub fn map_token(data: &[u8]) {
    let Ok(token) = std::str::from_utf8(data) else { return };
    let got = MapToken::verify(token, "r", 1_000_000, &key);
    if let Some(theirs) = token_oracle().get(token) {
        let ours = match &got {
            Ok(_) => "ok".to_string(),
            Err(TokenError::Refused(m)) => format!("refused: {m}"),
            Err(TokenError::Failed(m)) => format!("failed: {m}"),
        };
        assert_eq!(&ours, theirs, "Java's verdict on {token:?}");
    }
    let _ = MapToken::shaped(token);
    if let Ok(t) = got {
        let _ = t.may_control("alice");
        let _ = t.may_follow("bob");
        for id in [7, 9] {
            let again = t.sign(id, &key(id).expect("a key"));
            assert!(MapToken::verify(&again, "r", 1_000_000, &key).is_ok(), "a token signed again: {again}");
        }
    }
}

/// What Java's Jackson made of each read of `rust/map/tests/vectors/json-vectors.txt` without an escape: `ok` and
/// its tree, or `fails` and how.
fn json_oracle() -> &'static HashMap<String, (bool, String)> {
    static O: OnceLock<HashMap<String, (bool, String)>> = OnceLock::new();
    O.get_or_init(|| {
        let path = super::rust_dir().join("map/tests/vectors/json-vectors.txt");
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut o = HashMap::new();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f[0] == "read" && f.len() >= 4 && !f[1].contains('\\') && !f[3].contains('\\') {
                o.insert(f[1].to_string(), (f[2] == "ok", f[3].to_string()));
            }
        }
        o
    })
}

/// The map's JSON of any bytes: read, every accessor of the root asked, written and read again to the same tree,
/// and applied to a hub's world as a frame of the JSON feed. A read Java made is held to its outcome.
pub fn map_json(data: &[u8]) {
    let got = Node::parse_bytes(data);
    if let Ok(text) = std::str::from_utf8(data)
        && let Some((ok, theirs)) = json_oracle().get(text)
    {
        match &got {
            Ok(n) => {
                assert!(ok, "{text:?} fails in Java, reads here");
                assert_eq!(&n.to_json(), theirs, "the tree of {text:?}");
            }
            Err(e) => {
                assert!(!ok, "{text:?} reads in Java, fails here");
                assert_eq!(e.class(), theirs, "how {text:?} fails");
            }
        }
    }
    let Ok(n) = got else { return };
    let _ = (n.kind(), n.size(), n.is_int(), n.is_long(), n.as_string_or("d"), n.as_int_or(-1), n.as_long_or(0));
    let _ = (n.as_string(), n.as_int(), n.as_long(), n.as_boolean_or(false));
    for e in n.elements() {
        let _ = e.as_string_or("");
    }
    let json = n.to_json();
    let again = Node::parse(&json).unwrap_or_else(|e| panic!("{json:?}, written, does not read: {e:?}"));
    assert_eq!(again.to_json(), json, "a tree written and read again");
    let h = hub();
    let _ = h.apply_json(1, &n, 1_000_640);
}
