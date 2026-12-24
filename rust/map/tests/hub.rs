//! The map hub against Java's: `vectors/hub-vectors.txt`, written by `vectors/HubVectors.java` against the server's
//! jar, replayed step by step: two worlds fed JSON feed frames, viewers of every audience joining, moving, inspecting,
//! peeking, following and leaving. After each step each viewer must have been sent what Java sent it, in Java's order:
//! every event, every frame byte for byte (a seed deflated compared inflated: Java's zlib and this deflater pick other
//! bytes for the same frame), every end. Two events Java writes from an immutable two-entry map, whose order a JVM
//! picks at its start (`chat-history`, `own`), are compared as JSON objects.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use fastrsc_map::feed_world::FeedWorld;
use fastrsc_map::json::Node;
use fastrsc_map::map_hub::{MapHub, Sink, WatcherId};
use fastrsc_map::public_ids::PublicIds;
use fastrsc_map::view_scope::{StaffScope, ViewScope};
use std::collections::BTreeMap;
use std::io::Read as _;
use std::sync::{Arc, Mutex};

const ROUND_KEYS: [i64; 4] = [0x1234_5678_9abc_def0, -0x0fed_cba9_8765_4321, 0x0bad_cafe_dead_beef, 42];
const BLOCK: i64 = 777;
/// `WorldWire.DEFLATED`.
const DEFLATED: u8 = 3;

struct Recorder {
    name: String,
    out: Arc<Mutex<Vec<String>>>,
}

impl Sink for Recorder {
    fn event(&self, event: &str, data: &str) {
        let data = if event == "serverTime" { "0" } else { data };
        self.out.lock().unwrap().push(format!("event\t{}\t{event}\t{data}", self.name));
    }

    fn frame(&self, frame: &Arc<[u8]>) {
        self.out.lock().unwrap().push(format!("frame\t{}\t{}", self.name, STANDARD.encode(frame)));
    }

    fn end(&self, code: i32, msg: &str) {
        self.out.lock().unwrap().push(format!("end\t{}\t{code}\t{msg}", self.name));
    }
}

/// A frame as a reader takes it: a deflated one inflated.
fn plain(b64: &str) -> Vec<u8> {
    let b = STANDARD.decode(b64).expect("base64");
    if b.first() == Some(&DEFLATED) {
        let mut out = Vec::new();
        flate2::read::DeflateDecoder::new(&b[1..]).read_to_end(&mut out).expect("a deflated frame");
        out
    } else {
        b
    }
}

/// `n` with every object's properties in key order.
fn sorted(n: &Node) -> Node {
    match n {
        Node::Array(a) => Node::Array(a.iter().map(sorted).collect()),
        Node::Object(p) => {
            let mut p: Vec<(String, Node)> = p.iter().map(|(k, v)| (k.clone(), sorted(v))).collect();
            p.sort_by(|a, b| a.0.cmp(&b.0));
            Node::Object(p)
        }
        other => other.clone(),
    }
}

fn same(want: &str, got: &str) -> bool {
    if want == got {
        return true;
    }
    let (w, g): (Vec<&str>, Vec<&str>) = (want.split('\t').collect(), got.split('\t').collect());
    if w.len() != g.len() || w[..2] != g[..2] {
        return false;
    }
    match w[0] {
        "frame" => w[2] != g[2] && plain(w[2]) == plain(g[2]),
        "event" if (w[2] == "chat-history" || w[2] == "own") && w[2] == g[2] => {
            sorted(&Node::parse(w[3]).expect("JSON")) == sorted(&Node::parse(g[3]).expect("JSON"))
        }
        _ => false,
    }
}

fn by_sink(lines: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for l in lines {
        let sink = l.split('\t').nth(1).expect("a sink").to_string();
        out.entry(sink).or_default().push(l.clone());
    }
    out
}

struct Replay {
    hub: MapHub,
    out: Arc<Mutex<Vec<String>>>,
    logged: Arc<Mutex<Vec<String>>>,
    viewers: BTreeMap<String, WatcherId>,
}

fn bit(s: &str) -> bool {
    s == "1"
}

impl Replay {
    fn new() -> Replay {
        let logged = Arc::new(Mutex::new(Vec::new()));
        let log = logged.clone();
        Replay {
            hub: MapHub::new(
                ViewScope::Public,
                PublicIds::new(ROUND_KEYS, BLOCK),
                Arc::new(|| 1_000_000),
                Arc::new(move |l: &str| log.lock().unwrap().push(l.to_string())),
            ),
            out: Arc::new(Mutex::new(Vec::new())),
            logged,
            viewers: BTreeMap::new(),
        }
    }

    /// Runs one step; whether its frame was refused, for a `publish`.
    fn step(&mut self, op: &[&str]) -> bool {
        let n = |i: usize| op[i].parse::<i64>().expect("a number");
        let w = |r: &Replay, i: usize| r.viewers[op[i]];
        match op[0] {
            "attach" => self.hub.attach(FeedWorld::new(n(1) as i32)),
            "publish" => {
                let frame = Node::parse(op[3]).expect("JSON");
                return match self.hub.apply_json(n(1) as i32, &frame, n(2)) {
                    Ok(()) => false,
                    Err(Ok(_)) => true,
                    Err(Err(e)) => panic!("publish failed: {e}"),
                };
            }
            "lost" => self.hub.lost(n(1) as i32).expect("lost"),
            "join" => {
                let sink: Arc<dyn Sink> = Arc::new(Recorder { name: op[1].to_string(), out: self.out.clone() });
                let world = n(3) as i32;
                let staff = || StaffScope::of(n(4), bit(op[5]), bit(op[6]), bit(op[7]));
                let id = match op[2] {
                    "anonymous" => self.hub.join_anonymous(sink, world),
                    "everything" => self.hub.join(sink, ViewScope::Everything, world),
                    "nothing" => self.hub.join(sink, ViewScope::Nothing, world),
                    "staff" => self.hub.join(sink, staff(), world),
                    "ownchat" => self.hub.join(sink, ViewScope::staff(staff(), op[8].split(',')), world),
                    "owner" => {
                        let names: Vec<String> = op[4].split(',').map(str::to_string).collect();
                        self.hub.join_owner(sink, &names, world)
                    }
                    other => panic!("a viewer of kind {other}"),
                };
                self.viewers.insert(op[1].to_string(), id.expect("the join"));
            }
            "inspect" => self.hub.inspect(w(self, 1), n(2)),
            "inspectNamed" => self.hub.inspect_named(w(self, 1), op[2]),
            "peek" => self.hub.peek(w(self, 1), n(2)),
            "watch" => {
                self.hub.watch(w(self, 1), n(2) as i32).expect("the watch");
            }
            "follow" => self.hub.follow(w(self, 1), (op[2] != "-").then_some(op[2]), n(3)),
            "broadcast" => self.hub.broadcast_worlds(),
            "leave" => {
                let id = self.viewers.remove(op[1]).expect("a viewer");
                self.hub.leave(id);
            }
            other => panic!("a step {other}"),
        }
        false
    }
}

#[test]
fn every_viewer_is_sent_what_java_sends_it() {
    let text = include_str!("vectors/hub-vectors.txt");
    let mut r = Replay::new();
    let mut steps = 0;
    let mut compared = 0;
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let op: Vec<&str> = line.split('\t').collect();
        assert_eq!(op[0], "op", "a step first: {line}");
        let mut want = Vec::new();
        let mut want_logged = Vec::new();
        let mut bad = false;
        while let Some(next) = lines.peek() {
            if next.starts_with("op\t") {
                break;
            }
            let next = lines.next().expect("peeked");
            if next.starts_with("bad\t") {
                bad = true;
            } else if let Some(l) = next.strip_prefix("log\t") {
                // Java's line and its stack trace's first frame: the line alone is the hub's.
                want_logged.push(l.split(" | ").next().expect("a line").to_string());
            } else {
                want.push(next.to_string());
            }
        }
        let refused = r.step(&op[1..]);
        assert_eq!(refused, bad, "step {steps} ({}): refused", op[1]);
        let got = std::mem::take(&mut *r.out.lock().unwrap());
        let logged = std::mem::take(&mut *r.logged.lock().unwrap());
        assert_eq!(want_logged, logged, "step {steps} ({}): what the hub logged", op[1]);
        compared += logged.len();
        let (want, got) = (by_sink(&want), by_sink(&got));
        assert_eq!(
            want.keys().collect::<Vec<_>>(),
            got.keys().collect::<Vec<_>>(),
            "step {steps} ({}): the viewers sent anything",
            &line[..line.len().min(200)]
        );
        for (sink, w) in &want {
            let g = &got[sink];
            assert_eq!(w.len(), g.len(), "step {steps} ({}): what {sink} was sent:\n{w:#?}\n{g:#?}", op[1]);
            for (a, b) in w.iter().zip(g) {
                assert!(same(a, b), "step {steps} ({}): {sink} was sent\n{b}\nnot\n{a}", op[1]);
                compared += 1;
            }
        }
        steps += 1;
    }
    assert!(steps > 1000 && compared > 3800, "{steps} steps, {compared} outputs compared");
}

/// A feed's negative interval, which its hello frame cannot be written with: the hello is written outside the seed's
/// catch (MapHub.java:308), so the join throws to its caller, the viewer left in the hub and in its audience, sent the
/// join's events and nothing of the world, and none ended or logged.
#[test]
fn a_hello_that_cannot_be_written_is_thrown_to_the_caller() {
    let mut r = Replay::new();
    r.step(&["attach", "1"]);
    let columns =
        format!("[{}]", fastrsc_map::row::COLUMNS.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(","));
    let hello = format!(
        r#"{{"e":"hello","d":{{"world":1,"realm":"r","name":"W1","interval":-3,"tickMs":640,"columns":{columns}}}}}"#
    );
    assert!(!r.step(&["publish", "1", "1000", &hello]), "the hello taken");
    let tick = r#"{"e":"tick","d":{"tick":2,"full":true,"players":{"u":[[1,0,120,650,"Al",2]]}}}"#;
    assert!(!r.step(&["publish", "1", "1000", tick]), "the tick taken");
    let sink: Arc<dyn Sink> = Arc::new(Recorder { name: "s0".to_string(), out: r.out.clone() });
    assert_eq!(
        r.hub.join_anonymous(sink, 1),
        Err(fastrsc_map::map_hub::Thrown("java.lang.IllegalArgumentException: a negative varint: -3".to_string()))
    );
    let sent = std::mem::take(&mut *r.out.lock().unwrap());
    let kinds: Vec<&str> = sent.iter().map(|l| l.split('\t').next().unwrap_or("")).collect();
    assert!(kinds.iter().all(|k| *k == "event"), "events alone: {sent:#?}");
    assert_eq!(sent.len(), 3, "snapshot, serverTime, worlds: {sent:#?}");
    assert_eq!(r.hub.viewers(), 1, "the viewer stays in the hub");
    assert!(r.logged.lock().unwrap().is_empty(), "nothing logged");
}
