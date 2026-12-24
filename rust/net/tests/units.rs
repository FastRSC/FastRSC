//! `:net`'s unit tests of the pre-login gate, the memory transport and the TLS context, as Java's `PreLoginGateTest`,
//! `MemoryTransportTest` and `TlsTest` hold them.

mod common;

use common::{Events, describe, fixture, quiet};
use fastrsc_net::event::{Connection, NetEvent, Transport};
use fastrsc_net::frame::Frame;
use fastrsc_net::gate::{PreLoginGate, SESSION_ID_MS};
use fastrsc_net::memory::MemoryTransport;
use fastrsc_net::tls::{Error, Tls};
use fastrsc_prelogin::families::OpcodeCheck;
use fastrsc_prelogin::frame_reader::{Client, Framing};
use fastrsc_prelogin::isaac::Isaac;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn frame(opcode: i32, length: usize, joined: bool) -> Frame {
    Frame::new(opcode, vec![0; length], length + 2, joined)
}

fn session_request(half_hash: u8) -> Frame {
    Frame::new(32, vec![half_hash, 0], 4, false)
}

#[test]
fn the_first_frame_and_every_frame_a_handler_takes_pass() {
    let g = PreLoginGate::silent();
    assert!(g.passes(&frame(77, 3, false)), "the first read clears the session id's sending");
    assert!(!g.passes(&frame(77, 3, false)));
    assert!(!g.passes(&frame(0, 10, false)), "10 bytes reach no handler");
    assert!(g.passes(&frame(0, 11, false)), "a login");
    assert!(g.passes(&frame(19, 0, false)), "the configs");
    assert!(!g.passes(&frame(19, 2, false)));
    assert!(g.passes(&frame(4, 1, false)), "a forgotten password, at any length for the custom client (U64)");
    assert!(g.passes(&frame(5, 1, true)), "a player's");
}

#[test]
fn a_session_request_passes_the_first_time_only() {
    let g = PreLoginGate::silent();
    g.passes(&frame(77, 3, false));
    assert!(!g.passes(&session_request(40)), "a half hash out of range changes nothing");
    assert!(!g.passes(&session_request(0x80)), "nor one that is negative as a byte");
    assert!(g.passes(&session_request(12)));
    assert!(!g.passes(&session_request(12)), "the long session id is set already");
    let first = PreLoginGate::silent();
    assert!(first.passes(&session_request(3)));
    assert!(!first.passes(&session_request(3)));
}

/// The cost bound: a flood of a million short frames before a login hands the game one.
#[test]
fn a_flood_before_a_login_hands_the_game_one_frame() {
    let g = PreLoginGate::silent();
    let passed = (0..1_000_000).filter(|i| g.passes(&frame(50 + i % 150, (i % 11) as usize, false))).count();
    assert_eq!(passed, 1);
}

/// A connection that keeps the bytes written to it, each with when it was written.
struct Written {
    bytes: Mutex<Sender<(Vec<u8>, Instant)>>,
}

fn written() -> (Arc<Written>, Receiver<(Vec<u8>, Instant)>) {
    let (tx, rx) = channel();
    (Arc::new(Written { bytes: Mutex::new(tx) }), rx)
}

impl Connection for Written {
    fn ordinal(&self) -> u32 {
        0
    }

    fn client_port(&self) -> u16 {
        0
    }

    fn host_address(&self) -> String {
        String::new()
    }

    fn accepted(&self) -> Instant {
        Instant::now()
    }

    fn bytes_handled(&self) -> u64 {
        0
    }

    fn closed(&self) -> bool {
        false
    }

    fn write(&self, bytes: Vec<u8>) {
        self.bytes.lock().unwrap().send((bytes, Instant::now())).unwrap();
    }

    fn bytes_written(&self) -> u64 {
        0
    }

    fn closing(&self) -> bool {
        false
    }

    fn close(&self) {}

    fn close_after_writes(&self) {}

    fn joined(&self, _joined: bool) {}

    fn authentic(&self, _isaac: Isaac, _check: Option<OpcodeCheck>) {}

    fn plain(&self, _framing: Framing) {}

    fn client(&self) -> Client {
        Client::Unknown
    }
}

fn decisions() -> (Box<dyn Fn(i32) + Send + Sync>, Receiver<i32>) {
    let (tx, rx) = channel();
    let tx = Mutex::new(tx);
    (Box::new(move |id| tx.lock().unwrap().send(id).unwrap()), rx)
}

const SOON: Duration = Duration::from_secs(5);

#[test]
fn a_client_that_sent_nothing_is_sent_four_bytes_at_the_timer() {
    let (w, bytes) = written();
    let (decided, ids) = decisions();
    let accepted = Instant::now();
    let g = PreLoginGate::sending_session_id(w, accepted, Duration::from_millis(SESSION_ID_MS), decided);
    g.id(0x01020304);
    assert_eq!(g.session_id(), None, "none before the timer");
    let (b, at) = bytes.recv_timeout(SOON).unwrap();
    let ms = (at - accepted).as_millis();
    assert_eq!(b, [1, 2, 3, 4]);
    assert!((640..700).contains(&ms), "{ms} ms");
    assert_eq!(ids.recv_timeout(SOON).unwrap(), 0x01020304);
    assert_eq!(g.session_id(), Some(0x01020304));
    assert!(!g.pending());
}

#[test]
fn a_session_request_is_answered_with_eight_bytes_and_any_other_frame_with_none() {
    let (w, bytes) = written();
    let (decided, ids) = decisions();
    let g = PreLoginGate::sending_session_id(w, Instant::now(), Duration::from_millis(50), decided);
    g.passes(&session_request(5));
    g.id(7);
    assert_eq!(bytes.recv_timeout(SOON).unwrap().0, [0, 0, 0, 0, 0, 0, 0, 7]);
    assert_eq!(ids.recv_timeout(SOON).unwrap(), 7);
    let (quiet, none) = written();
    let (decided, ids) = decisions();
    let h = PreLoginGate::sending_session_id(quiet, Instant::now(), Duration::from_millis(50), decided);
    h.passes(&frame(77, 3, false));
    h.id(9);
    assert_eq!(ids.recv_timeout(SOON).unwrap(), 9);
    assert_eq!(h.session_id(), Some(9), "the id the connection's though none was sent");
    assert!(none.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
fn an_id_given_after_the_timer_goes_at_once_and_a_cancelled_gate_sends_nothing() {
    let (w, bytes) = written();
    let long_ago = Instant::now() - Duration::from_secs(1);
    let g = PreLoginGate::sending_session_id(w, long_ago, Duration::from_millis(640), Box::new(|_| {}));
    std::thread::sleep(Duration::from_millis(100));
    assert!(bytes.try_recv().is_err(), "nothing until the id is given");
    g.id(3);
    assert_eq!(bytes.try_recv().unwrap().0, [0, 0, 0, 3]);
    let (c, none) = written();
    let h = PreLoginGate::sending_session_id(c, Instant::now(), Duration::from_millis(50), Box::new(|_| {}));
    h.id(4);
    h.cancel();
    assert!(none.recv_timeout(Duration::from_millis(300)).is_err());
    assert!(!h.pending());
}

/// What a world hands its game thread from a frame and from the timer's decision keeps the order the gate saw them
/// in: a decision that comes while a frame is being handed on waits for it, as under the Java server's lock on the
/// gate.
#[test]
fn a_frame_handed_on_comes_before_the_decision_that_followed_it() {
    let (w, _bytes) = written();
    let order: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let decided = order.clone();
    let long_ago = Instant::now() - Duration::from_secs(1);
    let g = PreLoginGate::sending_session_id(
        w,
        long_ago,
        Duration::from_millis(640),
        Box::new(move |_| decided.lock().unwrap().push("decided")),
    );
    // The timer has run: the id, once given, is decided at once.
    std::thread::sleep(Duration::from_millis(100));
    let giver = g.clone();
    let mut given = None;
    g.pass(&session_request(5), || {
        given = Some(std::thread::spawn(move || giver.id(7)));
        std::thread::sleep(Duration::from_millis(200));
        order.lock().unwrap().push("read");
    });
    given.unwrap().join().unwrap();
    assert_eq!(*order.lock().unwrap(), ["read", "decided"]);
    assert_eq!(g.session_id(), Some(7));
    let mut handed = false;
    g.pass(&frame(77, 3, false), || handed = true);
    assert!(!handed, "a frame that changes nothing is handed nowhere");
}

#[test]
fn writes_wait_for_the_host_and_a_close_is_told_once() {
    let events = Events::new();
    let t = MemoryTransport::new(quiet());
    t.start(0, events.sink()).unwrap();
    let a = t.connect(1, "10.0.0.1");
    let b = t.connect(2, "10.0.0.2");
    assert_eq!((a.ordinal(), b.ordinal()), (0, 1));
    a.write(vec![1, 2]);
    let returned = Arc::new(Mutex::new(Vec::new()));
    let r = returned.clone();
    a.write_lent(vec![3, 4, 5], 2, Box::new(move |buf| r.lock().unwrap().push(buf)));
    assert_eq!(*returned.lock().unwrap(), vec![vec![3, 4, 5]]);
    assert_eq!(a.drain(), [1, 2, 3, 4]);
    assert_eq!(a.drain(), [0u8; 0]);
    assert_eq!(a.bytes_written(), 4);
    a.close_after_writes();
    a.close();
    b.client_close();
    a.receive(&[0, 1, 19]);
    assert_eq!(events.described(), ["Accepted", "Accepted", "closed", "closed"]);
    assert!(a.closed() && a.closing());
    assert_eq!(t.connection_from(0, 2).map(|c| c.ordinal()), Some(1));
}

/// A framing installed by the world as it is handed a frame is the next frame's, the feed under way included.
#[test]
fn a_framing_installed_from_the_sink_is_taken_up_before_the_next_frame() {
    let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    let t = MemoryTransport::new(quiet());
    t.start(
        0,
        Arc::new(move |e| {
            if let NetEvent::Read(c, f) = &e {
                if f.opcode == 0 {
                    c.plain(Framing::Clear);
                }
                assert_eq!(c.client(), if f.opcode == 0 { Client::Authentic } else { c.client() });
            }
            s.lock().unwrap().push(describe(&e));
        }),
    )
    .unwrap();
    let c = t.connect(9, "10.0.0.9");
    assert_eq!(c.client(), Client::Unknown);
    // A custom frame of opcode 0, then three bytes that are a whole frame of a 93 to 182 client's
    // (RSCProtocolDecoder.java:239-324), and under the custom framing the head of one of 567 bytes.
    c.receive(&[0, 2, 0, 9, 2, 55, 7]);
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 3, "{seen:?}");
    assert_eq!(seen[1], "read 0 09 4 1");
    assert_eq!(seen[2], "read 7 37 3 2");
    assert_eq!(c.client(), Client::Authentic);
}

/// A certificate file that does not parse fails as a key store's load fails, not as a certificate's own failure: the
/// command then answers its four generic lines (Moderator.java:1513-1517), not the X.509 one (:1511-1512).
#[test]
fn a_certificate_file_that_does_not_parse_is_no_certificate_failure() {
    let dir = std::env::temp_dir().join(format!("fastrsc-net-tls-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (cert, key) = (dir.join("cert.pem"), dir.join("key.pem"));
    let good = std::fs::read_to_string(fixture("cert.pem")).unwrap();
    std::fs::write(&cert, &good).unwrap();
    std::fs::copy(fixture("key.pem"), &key).unwrap();
    let tls = Tls::load(&cert, &key).expect("the files as they are load");
    let not_after = tls.reload_now().expect("the files as they are load again");
    assert!(not_after > std::time::SystemTime::now());

    let body = &good[good.find('\n').unwrap() + 1..good.find("-----END").unwrap()];
    let half = format!("-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n", &body[..body.len() / 2]);
    std::fs::write(&cert, half).unwrap();
    assert!(matches!(tls.reload_now(), Err(Error::Security(_))), "a truncated certificate: {:?}", tls.reload_now());
    std::fs::write(&cert, "not a certificate\n").unwrap();
    assert!(matches!(tls.reload_now(), Err(Error::Security(_))), "no certificate: {:?}", tls.reload_now());
    std::fs::write(&cert, &good).unwrap();
    std::fs::write(&key, "-----BEGIN RSA PRIVATE KEY-----\nAAAA\n-----END RSA PRIVATE KEY-----\n").unwrap();
    assert!(matches!(tls.reload_now(), Err(Error::Security(_))), "a key not PKCS#8: {:?}", tls.reload_now());
    let _in_use = tls.get();
    std::fs::remove_dir_all(&dir).unwrap();
}
