//! Reading the parity vectors, `tests/vectors/<name>.txt`, which `:net`'s `WireVectorsTest` makes from the Java
//! classes and is held to as well: a line a step, its fields tab-separated, bytes and text in hex.

#![allow(dead_code)]

pub fn lines(name: &str) -> Vec<Vec<String>> {
    let path = format!("{}/tests/vectors/{}.txt", env!("CARGO_MANIFEST_DIR"), name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {}", path, e));
    assert!(!text.is_empty(), "{} is empty", path);
    text.lines().map(|l| l.split('\t').map(str::to_string).collect()).collect()
}

/// A field of bytes: hex, `""` for none.
pub fn bytes(field: &str) -> Vec<u8> {
    if field == "\"\"" {
        return Vec::new();
    }
    (0..field.len()).step_by(2).map(|i| u8::from_str_radix(&field[i..i + 2], 16).expect("hex")).collect()
}

pub fn hex(b: &[u8]) -> String {
    if b.is_empty() { "\"\"".to_string() } else { b.iter().map(|x| format!("{:02x}", x)).collect() }
}

/// A field of text: its UTF-8 in hex; `-` for none.
pub fn text(field: &str) -> Option<String> {
    (field != "-").then(|| String::from_utf8(bytes(field)).expect("UTF-8"))
}

pub fn hex_text(s: Option<&str>) -> String {
    s.map(|s| hex(s.as_bytes())).unwrap_or("-".to_string())
}

pub fn fixture(name: &str) -> String {
    format!("{}/../../net/src/testFixtures/resources/fastrsc/server/net/{}", env!("CARGO_MANIFEST_DIR"), name)
}

use fastrsc_net::event::{Connection, NetEvent, Sink};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// What a transport told its world, in order.
#[derive(Default)]
pub struct Events {
    all: Mutex<Vec<NetEvent>>,
    moved: Condvar,
}

pub fn describe(e: &NetEvent) -> String {
    match e {
        NetEvent::Accepted(_) => "Accepted".to_string(),
        NetEvent::Read(_, f) => format!("read {} {} {} {}", f.opcode, hex(&f.payload), f.wire_bytes, f.length),
        NetEvent::SessionIdDecided(_) => "SessionIdDecided".to_string(),
        NetEvent::Closed(_) => "closed".to_string(),
    }
}

impl Events {
    pub fn new() -> Arc<Events> {
        Arc::new(Events::default())
    }

    pub fn sink(self: &Arc<Events>) -> Sink {
        let events = self.clone();
        Arc::new(move |e| {
            events.all.lock().unwrap().push(e);
            events.moved.notify_all();
        })
    }

    pub fn all(&self) -> Vec<NetEvent> {
        self.all.lock().unwrap().clone()
    }

    pub fn described(&self) -> Vec<String> {
        self.all().iter().map(describe).collect()
    }

    /// Waits until `found` finds something among the events so far; panics after `within`.
    pub fn wait<T>(&self, within: Duration, what: &str, found: impl Fn(&[NetEvent]) -> Option<T>) -> T {
        let deadline = Instant::now() + within;
        let mut all = self.all.lock().unwrap();
        loop {
            if let Some(t) = found(&all) {
                return t;
            }
            let left = deadline.checked_duration_since(Instant::now()).unwrap_or_default();
            assert!(
                !left.is_zero(),
                "{}: not within {:?}; the events: {:?}",
                what,
                within,
                all.iter().map(describe).collect::<Vec<_>>()
            );
            all = self.moved.wait_timeout(all, left).unwrap().0;
        }
    }

    /// The `n`th connection accepted, from 0.
    pub fn accepted(&self, n: usize) -> Arc<dyn Connection> {
        self.wait(Duration::from_secs(10), "an accept", |all| {
            all.iter().filter_map(|e| if let NetEvent::Accepted(c) = e { Some(c.clone()) } else { None }).nth(n)
        })
    }

    /// Waits until `c` has been told closed, and says so itself: its event goes out first.
    pub fn closed(&self, c: &Arc<dyn Connection>) {
        let ordinal = c.ordinal();
        self.wait(Duration::from_secs(10), "a close", |all| {
            all.iter().any(|e| matches!(e, NetEvent::Closed(x) if x.ordinal() == ordinal)).then_some(())
        });
        until(Duration::from_secs(10), "the connection saying it is closed", || c.closed());
    }

    /// The frames read of connection `ordinal` so far.
    pub fn frames(&self, ordinal: u32) -> Vec<fastrsc_net::frame::Frame> {
        self.all()
            .iter()
            .filter_map(
                |e| if let NetEvent::Read(c, f) = e { (c.ordinal() == ordinal).then(|| f.clone()) } else { None },
            )
            .collect()
    }
}

/// Waits until `done`; panics after `within`.
pub fn until(within: Duration, what: &str, done: impl Fn() -> bool) {
    let deadline = Instant::now() + within;
    while !done() {
        assert!(Instant::now() < deadline, "{}: not within {:?}", what, within);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A custom client's frame: its length in two bytes, its opcode, its payload.
pub fn packet(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut b = ((payload.len() + 1) as u16).to_be_bytes().to_vec();
    b.push(opcode);
    b.extend_from_slice(payload);
    b
}

pub fn quiet() -> fastrsc_net::Log {
    Arc::new(|_| {})
}

/// A log that keeps its lines.
pub fn kept() -> (fastrsc_net::Log, Arc<Mutex<Vec<String>>>) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let l = lines.clone();
    (Arc::new(move |line: &str| l.lock().unwrap().push(line.to_string())), lines)
}
