//! The bus's contract, the same in memory and in Postgres: `BusTest`'s cases (backbone/src/test/java/fastrsc/backbone/
//! bus/BusTest.java), each with its expectations, on the Rust bus.

mod common;
mod fixtures;

use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::pg_bus::{self, PgBus};
use fastrsc_backbone::bus::{Delivery, EVERY_WORLD, Endpoint, Message, Mode};
use fastrsc_backbone::deployment::{Deployment, Node};
use fastrsc_backbone::sql::Failure;
use fastrsc_server::persist::StoreError;
use fixtures::{Fresh, KIMCHI, RADIUM};
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn deployment(transport: &str, fresh: &Fresh) -> Deployment {
    let db = fresh.open("bus test");
    if transport == "pg" {
        fixtures::pg(db, Mode::Stepped)
    } else {
        fixtures::memory(db, Arc::new(MemoryBus::new(Mode::Stepped)))
    }
}

fn text(to: i32, s: &str) -> Message {
    Message::of(to, 7, s.as_bytes().to_vec())
}

fn body(m: &Message) -> String {
    String::from_utf8_lossy(&m.body).into_owned()
}

/// What arrived, as text: each message by sender and body, each world-down and resync named.
fn arrived(e: &dyn Endpoint) -> Vec<String> {
    e.arrived()
        .into_iter()
        .map(|d| match d {
            Delivery::Received(m) => format!("{}:{}", m.from, body(&m)),
            Delivery::WorldDown { world, .. } => format!("down {world}"),
            Delivery::Resync(_) => "resync".to_string(),
        })
        .collect()
}

fn step(worlds: &[&Node]) {
    for w in worlds {
        w.endpoint.flush().join().expect("flushed");
    }
    for w in worlds {
        w.endpoint.catch_up().join().expect("caught up");
    }
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// Every world sees one order: each sender's posts in the order it made them, a broadcast everywhere but at its
/// sender, a message to one world only there; nothing moves until the step.
fn one_order_for_every_world(transport: &str) {
    let Some(pg) = fixtures::server() else { return };
    let d = deployment(transport, &fixtures::fresh(&pg));
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", RADIUM, false).expect("two");
    let three = d.register(3, "Three", KIMCHI, false).expect("three");
    let all = [&one, &two, &three];
    one.endpoint.post(text(EVERY_WORLD, "a1"));
    two.endpoint.post(text(EVERY_WORLD, "b1"));
    one.endpoint.post(text(3, "a2 to three"));
    two.endpoint.post(text(1, "b2 to one"));
    one.endpoint.post(text(EVERY_WORLD, "a3"));
    three.endpoint.catch_up().join().expect("caught up");
    assert_eq!(arrived(&*three.endpoint), Vec::<String>::new());
    step(&all);
    assert_eq!(arrived(&*one.endpoint), strings(&["2:b1", "2:b2 to one"]));
    assert_eq!(arrived(&*two.endpoint), strings(&["1:a1", "1:a3"]));
    assert_eq!(arrived(&*three.endpoint), strings(&["1:a1", "1:a2 to three", "1:a3", "2:b1"]));
    assert_eq!(arrived(&*three.endpoint), Vec::<String>::new());
    for w in all {
        w.close();
    }
    d.close();
}

#[test]
fn one_order_for_every_world_memory() {
    one_order_for_every_world("memory");
}

#[test]
fn one_order_for_every_world_pg() {
    one_order_for_every_world("pg");
}

/// As the importer posts: inside its transaction where the bus is that database, else after the commit.
fn announce(d: &Deployment, m: Message) {
    let within = d.db().tx(|c| Ok(d.bus().announce_within(c, &m)?)).expect("announced");
    if !within {
        d.bus().announce(m).expect("announced");
    }
}

/// What no world sends (an import) reaches every world, in the bus's order among the worlds' own: on Postgres inside
/// the sender's transaction, so a rolled-back one never arrives; in memory after it.
fn a_message_from_no_world_reaches_every_world(transport: &str) {
    let Some(pg) = fixtures::server() else { return };
    let d = deployment(transport, &fixtures::fresh(&pg));
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", KIMCHI, false).expect("two");
    let all = [&one, &two];
    one.endpoint.post(text(EVERY_WORLD, "a1"));
    step(&all);
    assert_eq!(arrived(&*one.endpoint), Vec::<String>::new());
    assert_eq!(arrived(&*two.endpoint), strings(&["1:a1"]));
    announce(&d, text(EVERY_WORLD, "imported"));
    let rolled_back: Result<(), StoreError> = d.db().tx(|c| {
        if !d.bus().announce_within(c, &text(EVERY_WORLD, "rolled back"))? {
            return Err(Failure::Thrown(StoreError::IllegalState("memory: never posted".to_string())));
        }
        Err(Failure::Thrown(StoreError::IllegalState("rolled back".to_string())))
    });
    // the transaction's message goes with it
    assert!(matches!(rolled_back, Err(StoreError::IllegalState(_))), "{rolled_back:?}");
    two.endpoint.post(text(EVERY_WORLD, "b1"));
    step(&all);
    assert_eq!(arrived(&*one.endpoint), strings(&["0:imported", "2:b1"]));
    assert_eq!(arrived(&*two.endpoint), strings(&["0:imported"]));
    one.close();
    two.close();
    d.close();
}

#[test]
fn a_message_from_no_world_reaches_every_world_memory() {
    a_message_from_no_world_reaches_every_world("memory");
}

#[test]
fn a_message_from_no_world_reaches_every_world_pg() {
    a_message_from_no_world_reaches_every_world("pg");
}

fn kept(e: &dyn Endpoint) -> Vec<String> {
    e.joined()
        .state
        .iter()
        .map(|m| {
            let k = m.key.expect("a kept message's key");
            format!("{}/{}@{}:{}", k.key, k.scope, k.epoch, body(m))
        })
        .collect()
}

/// A keyed message is kept for worlds that join later: the latest epoch wins whatever order they came in, a key's
/// scopes are kept apart (a name's presence in each realm), a retire removes it, and a world-down removes what the
/// instance kept and reaches every other world, the reaper included.
fn keyed_state_and_world_down(transport: &str) {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let d = deployment(transport, &fresh);
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", RADIUM, false).expect("two");
    one.endpoint.post(text(EVERY_WORLD, "k5 epoch 2").keyed(5, 0, 2, false));
    two.endpoint.post(text(EVERY_WORLD, "k5 epoch 1").keyed(5, 0, 1, false));
    one.endpoint.post(text(EVERY_WORLD, "k6").keyed(6, 0, 1, false));
    two.endpoint.post(text(EVERY_WORLD, "k7").keyed(7, 0, 1, false));
    two.endpoint.post(text(EVERY_WORLD, "k7 retired").keyed(7, 0, 1, true));
    two.endpoint.post(text(EVERY_WORLD, "k5 scope 2").keyed(5, 2, 1, false));
    step(&[&one, &two]);
    assert_eq!(arrived(&*two.endpoint), strings(&["1:k5 epoch 2", "1:k6"]));
    assert_eq!(arrived(&*one.endpoint), strings(&["2:k5 epoch 1", "2:k7", "2:k7 retired", "2:k5 scope 2"]));
    let three = d.register(3, "Three", RADIUM, false).expect("three");
    assert_eq!(kept(&*three.endpoint), strings(&["5/0@2:k5 epoch 2", "5/2@1:k5 scope 2", "6/0@1:k6"]));
    fresh.exec("UPDATE worlds SET heartbeat = now() - interval '1 hour' WHERE number = 1");
    assert_eq!(two.heartbeat().expect("a beat"), vec![1]);
    step(&[&one, &two, &three]);
    assert_eq!(arrived(&*two.endpoint), strings(&["down 1"]));
    assert_eq!(arrived(&*three.endpoint), strings(&["down 1"]));
    let four = d.register(4, "Four", RADIUM, false).expect("four");
    assert_eq!(kept(&*four.endpoint), strings(&["5/2@1:k5 scope 2"]));
    one.endpoint.post(text(EVERY_WORLD, "from the grave"));
    step(&[&one, &two, &three, &four]);
    assert!(one.endpoint.fenced());
    assert_eq!(arrived(&*four.endpoint), Vec::<String>::new());
    for w in [&one, &two, &three, &four] {
        w.close();
    }
    d.close();
}

#[test]
fn keyed_state_and_world_down_memory() {
    keyed_state_and_world_down("memory");
}

#[test]
fn keyed_state_and_world_down_pg() {
    keyed_state_and_world_down("pg");
}

/// Polls `e` until `got` holds `count`, for up to 20 s.
fn await_arrived(e: &dyn Endpoint, got: &mut Vec<String>, count: usize) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while got.len() < count && Instant::now() < deadline {
        got.extend(arrived(e));
        std::thread::sleep(Duration::from_millis(20));
    }
    got.extend(arrived(e));
    assert_eq!(got.len(), count, "arrived: {got:?}");
}

/// Live: the process's doorbell connection, and its bus reader line, cut lose only doorbells and a read. Each
/// connects again and the reader reads on from its position, so every message arrives once, in order.
#[test]
fn a_live_reader_resumes_after_its_connection_is_cut() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let d = fixtures::pg(fresh.open("bus live"), Mode::Live);
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", RADIUM, false).expect("two");
    let mut got = Vec::new();
    one.endpoint.post(text(2, "m1"));
    await_arrived(&*two.endpoint, &mut got, 1);
    for round in 0..3 {
        let cut = fresh.one(
            "SELECT count(pg_terminate_backend(pid)) FROM pg_stat_activity WHERE application_name IN ('bus live bus listener', 'bus live bus reader')",
        );
        assert!(cut >= 1, "cut {cut}");
        for i in 0..5 {
            one.endpoint.post(text(2, &format!("r{round}m{i}")));
        }
        await_arrived(&*two.endpoint, &mut got, 1 + 5 * (round + 1));
    }
    let mut expected = strings(&["1:m1"]);
    for round in 0..3 {
        for i in 0..5 {
            expected.push(format!("1:r{round}m{i}"));
        }
    }
    assert_eq!(got, expected);
    one.close();
    two.close();
    d.close();
}

/// Live: the bus's connections are the process's, one doorbell listener and one reader line whatever the number of
/// its worlds, and each world reads what was sent to it.
#[test]
fn live_readers_share_one_listener_and_one_reader_line() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let d = fixtures::pg(fresh.open("bus shared"), Mode::Live);
    let worlds: Vec<_> = (1..=6).map(|n| d.register(n, &format!("W{n}"), RADIUM, false).expect("a world")).collect();
    for n in 2..=6 {
        worlds[0].endpoint.post(text(n, &format!("to {n}")));
    }
    for (i, w) in worlds.iter().enumerate().skip(1) {
        let mut got = Vec::new();
        await_arrived(&*w.endpoint, &mut got, 1);
        assert_eq!(got, vec![format!("1:to {}", i + 1)]);
    }
    let count = |name: &str| {
        fresh.one(&format!("SELECT count(*) FROM pg_stat_activity WHERE application_name = 'bus shared {name}'"))
    };
    assert_eq!(count("bus listener"), 1);
    assert_eq!(count("bus reader"), 1);
    for w in &worlds {
        w.close();
    }
    d.close();
}

/// The test's clock, which the bus reads, under a lock its holder may take again, as Java's `synchronized`: a
/// boundary moves the clock and takes what arrived, which reads the clock, as one.
struct Clock {
    holder: Mutex<(Option<std::thread::ThreadId>, u32)>,
    free: std::sync::Condvar,
    nanos: AtomicI64,
}

impl Clock {
    fn new(nanos: i64) -> Clock {
        Clock { holder: Mutex::new((None, 0)), free: std::sync::Condvar::new(), nanos: AtomicI64::new(nanos) }
    }

    fn held<T>(&self, work: impl FnOnce(&AtomicI64) -> T) -> T {
        let me = std::thread::current().id();
        {
            let mut h = self.holder.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            while h.0.is_some_and(|t| t != me) {
                h = self.free.wait(h).unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            *h = (Some(me), h.1 + 1);
        }
        let out = work(&self.nanos);
        let mut h = self.holder.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        h.1 -= 1;
        if h.1 == 0 {
            h.0 = None;
            self.free.notify_all();
        }
        out
    }

    fn now(&self) -> i64 {
        self.held(|n| n.load(Ordering::SeqCst))
    }

    /// The clock moved on by `nanos`; its new reading.
    fn advance(&self, nanos: i64) -> i64 {
        self.held(|n| n.fetch_add(nanos, Ordering::SeqCst) + nanos)
    }
}

/// A boundary of `e`'s world `millis` after the last: the clock moved and what arrived taken, as one.
fn boundary(clock: &Clock, millis: i64, e: &dyn Endpoint) -> Vec<String> {
    clock.held(|n| {
        n.fetch_add(millis * 1_000_000, Ordering::SeqCst);
        arrived(e)
    })
}

/// Waits for `e`'s reader to have read at `nanos` on the bus's clock.
fn await_read(e: &dyn Endpoint, nanos: i64) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while pg_bus::last_read(e) != nanos && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(pg_bus::last_read(e), nanos, "a read at the clock's {nanos}");
}

/// Live, on the bus's clock, which the test moves: a world takes what arrived every 200 ms, and its reader reads
/// once between two boundaries. A reader awake in its window, from 30 ms before the boundary it expects, reads before
/// the boundary, and what it read arrives there; one that sleeps through the window reads at once after the
/// boundary, and what it read arrives at the next. Every message arrives once, in order.
#[test]
fn a_live_reader_reads_once_a_tick() {
    let Some(pg) = fixtures::server() else { return };
    let _alone = fixtures::alone();
    let fresh = fixtures::fresh(&pg);
    let clock = Arc::new(Clock::new(1_000_000_000));
    let db = fresh.open("bus paced");
    let read_clock = clock.clone();
    let bus = Arc::new(PgBus::with_clock(
        db.clone(),
        Mode::Live,
        Duration::from_millis(200),
        Arc::new(move || read_clock.now()),
    ));
    let d = Deployment::new(db, bus, fixtures::EXPIRY, Duration::from_secs(600));
    d.define_realm(RADIUM).expect("radium");
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", RADIUM, false).expect("two");
    let e = &*two.endpoint;
    await_read(e, clock.now());
    let reads_before = pg_bus::reads(e);
    // Two boundaries teach the reader the interval.
    assert_eq!(boundary(&clock, 0, e), Vec::<String>::new());
    assert_eq!(boundary(&clock, 200, e), Vec::<String>::new());
    // Each tick's messages are written before the clock moves; W: the reader wakes in its window, S: it sleeps
    // through it.
    let ticks = "WSSWSWWSSSWWSW";
    let mut carried: Vec<String> = Vec::new();
    for (t, tick) in ticks.chars().enumerate() {
        let mut batch = Vec::new();
        for i in 0..10 {
            one.endpoint.post(text(2, &format!("t{t}m{i}")));
            batch.push(format!("1:t{t}m{i}"));
        }
        one.endpoint.flush().join().expect("flushed");
        let mut expected = carried.clone();
        let got;
        if tick == 'W' {
            let now = clock.advance(180_000_000);
            await_read(e, now);
            got = boundary(&clock, 20, e);
            expected.extend(batch);
            carried = Vec::new();
        } else {
            got = boundary(&clock, 200, e);
            await_read(e, clock.now());
            carried = batch;
        }
        assert_eq!(got, expected, "tick {t} ({tick})");
        assert_eq!(pg_bus::reads(e) - reads_before, t as i64 + 1, "one read a tick, through tick {t}");
    }
    one.close();
    two.close();
    d.close();
}

/// Live: the process reads the bus once for all of its worlds. A ring wakes every world's reader, and one fetch serves
/// them all: the process's fetches are a fraction of its worlds' reads, and each world reads what was sent to it, once,
/// in order.
#[test]
fn one_fetch_serves_every_live_world() {
    let Some(pg) = fixtures::server() else { return };
    let _alone = fixtures::alone();
    let fresh = fixtures::fresh(&pg);
    let db = fresh.open("bus feed");
    let bus = Arc::new(PgBus::new(db.clone(), Mode::Live, Duration::from_millis(200)));
    let d = Deployment::new(db, bus.clone(), fixtures::EXPIRY, Duration::from_secs(600));
    d.define_realm(RADIUM).expect("radium");
    let worlds: Vec<_> = (1..=8).map(|n| d.register(n, &format!("W{n}"), RADIUM, false).expect("a world")).collect();
    let mut got = vec![Vec::new(); worlds.len()];
    let mut expected = vec![Vec::new(); worlds.len()];
    for round in 0..10 {
        let to = if round % 2 == 0 { EVERY_WORLD } else { 2 + round % 7 };
        worlds[0].endpoint.post(text(to, &format!("m{round}")));
        for (i, w) in worlds.iter().enumerate().skip(1) {
            if to == EVERY_WORLD || to == w.number {
                expected[i].push(format!("1:m{round}"));
            }
            await_arrived(&*w.endpoint, &mut got[i], expected[i].len());
        }
    }
    std::thread::sleep(Duration::from_millis(500));
    for (i, w) in worlds.iter().enumerate() {
        got[i].extend(arrived(&*w.endpoint));
        assert_eq!(got[i], expected[i], "world {}", w.number);
    }
    let reads: i64 = worlds.iter().map(|w| pg_bus::reads(&*w.endpoint)).sum();
    let fetches = bus.fetches();
    assert!(fetches > 0 && fetches * 3 <= reads, "{fetches} fetches for {reads} reads of 8 worlds");
    for w in &worlds {
        w.close();
    }
    d.close();
}

/// Live: worlds whose readers are all behind a partition the prune drops start over from the snapshot their fetch
/// took, then read on: none skips a message without a resync.
#[test]
fn live_worlds_behind_a_dropped_partition_start_over() {
    let Some(pg) = fixtures::server() else { return };
    let _alone = fixtures::alone();
    let fresh = fixtures::fresh(&pg);
    let clock = Arc::new(Clock::new(1_000_000_000));
    let db = fresh.open("bus feed drop");
    let read_clock = clock.clone();
    let bus = Arc::new(PgBus::with_clock(
        db.clone(),
        Mode::Live,
        Duration::from_millis(200),
        Arc::new(move || read_clock.now()),
    ));
    let d = Deployment::new(db.clone(), bus, fixtures::EXPIRY, Duration::from_secs(600));
    d.define_realm(RADIUM).expect("radium");
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", RADIUM, false).expect("two");
    await_read(&*one.endpoint, clock.now());
    await_read(&*two.endpoint, clock.now());
    // Two boundaries each teach the readers a tick of 200 ms; on the stopped clock they then wait for their window.
    assert_eq!(boundary(&clock, 0, &*one.endpoint), Vec::<String>::new());
    assert_eq!(boundary(&clock, 0, &*two.endpoint), Vec::<String>::new());
    assert_eq!(boundary(&clock, 200, &*one.endpoint), Vec::<String>::new());
    assert_eq!(boundary(&clock, 0, &*two.endpoint), Vec::<String>::new());
    one.endpoint.post(text(EVERY_WORLD, "dropped"));
    one.endpoint.flush().join().expect("flushed");
    fresh.exec("UPDATE bus_messages SET posted_at = now() - interval '1 hour'");
    {
        let mut c = db.connection().expect("a connection");
        assert_eq!(pg_bus::prune(&mut c, Duration::from_secs(600)).expect("pruned"), 1);
        c.commit().expect("committed");
    }
    one.endpoint.post(text(EVERY_WORLD, "after"));
    one.endpoint.flush().join().expect("flushed");
    let now = clock.advance(180_000_000);
    await_read(&*two.endpoint, now);
    await_read(&*one.endpoint, now);
    assert_eq!(boundary(&clock, 20, &*two.endpoint), strings(&["resync", "1:after"]));
    assert_eq!(boundary(&clock, 0, &*one.endpoint), strings(&["resync"]));
    one.close();
    two.close();
    d.close();
}

/// Live: a batch the database refuses for any reason but an outage would be refused again. The writer drops it, logs
/// what it held, and writes on.
#[test]
fn a_live_writer_drops_a_batch_the_database_refuses_and_writes_on() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let d = fixtures::pg(fresh.open("bus refused"), Mode::Live);
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", RADIUM, false).expect("two");
    fresh.exec(
        "CREATE FUNCTION refuse_kind_99() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.kind = 99 THEN RAISE EXCEPTION 'kind 99 refused' USING ERRCODE = '23514'; END IF; RETURN NEW; END $$",
    );
    fresh.exec(
        "CREATE TRIGGER refuse_kind_99 BEFORE INSERT ON bus_messages FOR EACH ROW EXECUTE FUNCTION refuse_kind_99()",
    );
    let logged = Arc::new(Mutex::new(Vec::<String>::new()));
    let into = logged.clone();
    one.endpoint.log(Arc::new(move |line| into.lock().expect("the log").push(line.to_string())));
    one.endpoint.post(Message::of(2, 99, b"refused".to_vec()));
    let deadline = Instant::now() + Duration::from_secs(20);
    while logged.lock().expect("the log").is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    one.endpoint.post(text(2, "after"));
    let mut got = Vec::new();
    await_arrived(&*two.endpoint, &mut got, 1);
    assert_eq!(got, strings(&["1:after"]));
    let logged = logged.lock().expect("the log").clone();
    assert_eq!(logged.len(), 1, "{logged:?}");
    assert!(
        logged[0]
            .starts_with("bus writer of world 1: the database refused a batch of 1 (kind to world: 99>2), dropped: "),
        "{}",
        logged[0]
    );
    one.close();
    two.close();
    d.close();
}

/// A TCP proxy to the test's Postgres that can be cut (`TcpProxy`): a partition closes every connection through it
/// and refuses new ones until it heals. From the partition's start nothing more is passed on.
struct TcpProxy {
    port: u16,
    shared: Arc<ProxyShared>,
}

struct ProxyShared {
    open: Mutex<Vec<TcpStream>>,
    cut: AtomicBool,
    closed: AtomicBool,
}

impl ProxyShared {
    /// Every connection through the proxy closed, and new ones refused.
    fn partition(&self) {
        let mut open = self.open.lock().expect("the proxy");
        self.cut.store(true, Ordering::SeqCst);
        for s in open.drain(..) {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

impl TcpProxy {
    fn start(target: u16) -> TcpProxy {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().expect("its address").port();
        let shared = Arc::new(ProxyShared {
            open: Mutex::new(Vec::new()),
            cut: AtomicBool::new(false),
            closed: AtomicBool::new(false),
        });
        let accepting = shared.clone();
        std::thread::spawn(move || {
            for client in listener.incoming() {
                if accepting.closed.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(client) = client else { continue };
                // Held against a partition, which closes every connection made before it.
                let mut open = accepting.open.lock().expect("the proxy");
                if accepting.cut.load(Ordering::SeqCst) {
                    let _ = client.shutdown(Shutdown::Both);
                    continue;
                }
                let Ok(upstream) = TcpStream::connect(("127.0.0.1", target)) else { continue };
                open.push(client.try_clone().expect("a clone"));
                open.push(upstream.try_clone().expect("a clone"));
                drop(open);
                for (from, to) in
                    [(client.try_clone().expect("a clone"), upstream.try_clone().expect("a clone")), (upstream, client)]
                {
                    let piping = accepting.clone();
                    std::thread::spawn(move || pipe(from, to, &piping));
                }
            }
        });
        TcpProxy { port, shared }
    }

    fn partition(&self) {
        self.shared.partition();
    }

    fn heal(&self) {
        let _open = self.shared.open.lock().expect("the proxy");
        self.shared.cut.store(false, Ordering::SeqCst);
    }
}

fn pipe(mut from: TcpStream, mut to: TcpStream, shared: &ProxyShared) {
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        match from.read(&mut buf) {
            Ok(n) if n > 0 && !shared.cut.load(Ordering::SeqCst) => {
                if to.write_all(&buf[..n]).is_err() {
                    break;
                }
            }
            _ => break,
        }
    }
    // one side went: close both
    let _ = from.shutdown(Shutdown::Both);
    let _ = to.shutdown(Shutdown::Both);
}

impl Drop for TcpProxy {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::SeqCst);
        self.shared.partition();
        // Wakes the accepting thread, which sees the proxy closed.
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

/// Polls `done` every 20 ms for up to 10 s.
fn until(done: impl Fn() -> bool, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Live: a batch whose commit lands while its answer is lost (the writer's link cut as the commit is held at its
/// end) is not written again when the writer, told the database is out of reach, asks again: the receiver gets it
/// once, and what is posted after it arrives behind it.
#[test]
fn a_batch_whose_commit_answer_was_lost_arrives_once() {
    let Some(pg) = fixtures::server() else { return };
    let _alone = fixtures::alone();
    let fresh = fixtures::fresh(&pg);
    let proxy = TcpProxy::start(pg.port.number);
    let far_config = fixtures::Fresh {
        pg: pg.clone(),
        config: fastrsc_backbone::database::Config {
            host: format!("127.0.0.1:{}", proxy.port),
            ..fresh.config.clone()
        },
    };
    let far = fixtures::pg(far_config.open("bus far"), Mode::Live);
    let near = fixtures::pg(fresh.open("bus near"), Mode::Live);
    let one = far.register(1, "One", RADIUM, false).expect("one");
    let two = near.register(2, "Two", RADIUM, false).expect("two");
    // World 1's first transaction that writes a message sleeps at its commit.
    fresh.exec("CREATE SEQUENCE stalls");
    fresh.exec(
        "CREATE FUNCTION stall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.from_world = 1 AND coalesce(current_setting('stall.slept', true), '') = '' THEN PERFORM set_config('stall.slept', '1', true); IF nextval('stalls') = 1 THEN PERFORM pg_sleep(2); END IF; END IF; RETURN NULL; END $$",
    );
    fresh.exec(
        "CREATE CONSTRAINT TRIGGER stall AFTER INSERT ON bus_messages DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION stall()",
    );
    one.endpoint.post(text(2, "hello"));
    let sleeping = || {
        fresh.one("SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep' AND datname = current_database()")
    };
    until(|| sleeping() > 0, "the commit sleeps");
    proxy.partition();
    until(|| sleeping() == 0, "the commit lands");
    assert_eq!(fresh.one("SELECT count(*) FROM bus_messages WHERE from_world = 1"), 1);
    proxy.heal();
    one.endpoint.post(text(2, "after"));
    let mut got = Vec::new();
    await_arrived(&*two.endpoint, &mut got, 2);
    std::thread::sleep(Duration::from_secs(1));
    got.extend(arrived(&*two.endpoint));
    assert_eq!(got, strings(&["1:hello", "1:after"]));
    one.close();
    two.close();
    far.close();
    near.close();
}

/// A reader behind messages the bus has pruned starts over from a snapshot of what is kept.
#[test]
fn a_reader_behind_the_pruning_resyncs() {
    let Some(pg) = fixtures::server() else { return };
    let fresh = fixtures::fresh(&pg);
    let d = fixtures::pg(fresh.open("bus prune"), Mode::Stepped);
    let one = d.register(1, "One", RADIUM, false).expect("one");
    let two = d.register(2, "Two", RADIUM, false).expect("two");
    one.endpoint.post(text(EVERY_WORLD, "kept").keyed(9, 0, 1, false));
    one.endpoint.post(text(EVERY_WORLD, "old"));
    one.endpoint.flush().join().expect("flushed");
    fresh.exec("UPDATE bus_messages SET posted_at = now() - interval '1 hour'");
    {
        let mut c = d.db().connection().expect("a connection");
        assert_eq!(pg_bus::prune(&mut c, Duration::from_secs(600)).expect("pruned"), 2);
        c.commit().expect("committed");
    }
    one.endpoint.post(text(EVERY_WORLD, "new"));
    one.endpoint.flush().join().expect("flushed");
    two.endpoint.catch_up().join().expect("caught up");
    let got = two.endpoint.arrived();
    assert_eq!(got.len(), 2);
    let Delivery::Resync(r) = &got[0] else { panic!("a resync first: {got:?}") };
    assert_eq!(r.state.iter().map(body).collect::<Vec<_>>(), strings(&["kept"]));
    let Delivery::Received(m) = &got[1] else { panic!("then the message: {got:?}") };
    assert_eq!(body(m), "new");
    assert!(!two.endpoint.fenced());
    one.close();
    two.close();
    d.close();
}

/// Deployment.java:91-114: a registration refused throws as Java's does, an undeclared realm's an
/// IllegalArgumentException, a number up elsewhere's a WorldRunning.
#[test]
fn a_registration_refused_throws_as_java_s() {
    let Some(pg) = fixtures::server() else { return };
    let d = deployment("memory", &fixtures::fresh(&pg));
    let refused = |r: Result<Node, StoreError>| r.err().expect("refused").to_string();
    assert_eq!(
        refused(d.register(9, "Nine", "nowhere", false)),
        "java.lang.IllegalArgumentException: realm nowhere is not declared"
    );
    let one = d.register(1, "One", RADIUM, false).expect("one");
    assert_eq!(
        refused(d.register(1, "One again", RADIUM, false)),
        "fastrsc.backbone.Deployment$WorldRunning: world 1 is up elsewhere: its heartbeat is fresh"
    );
    one.close();
    d.close();
}
