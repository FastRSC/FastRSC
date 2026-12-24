//! The bot transport held to the Java world's, by the vectors its `BotVectorsTest` writes (`tests/vectors`): the
//! switches as read, what the transport works out, and transcripts of links on scripted pipes, replayed here step by
//! step. Each line is a step made from fixed inputs, its fields tab-separated, bytes and text in hex.

mod common;

use common::*;
use fastrsc_bot_transport::family::{self, Family};
use fastrsc_bot_transport::wire::{self, Frame, In, Out};
use fastrsc_bot_transport::{BotLink, BotSettings, BotTransport, Bucket, World};
use fastrsc_net::event::{Connection, NetEvent};
use fastrsc_prelogin::frame_reader::Framing;
use fastrsc_world::config::ConfSettings;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn text(s: &str) -> String {
    String::from_utf8(unhex(s)).unwrap()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn lines(conf: &str) -> BTreeMap<String, String> {
    conf.lines().map(|l| l.split_once('=').unwrap()).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn conf(text: &str) -> ConfSettings {
    ConfSettings::empty().r#override(&lines(text))
}

fn settings_line(s: &BotSettings) -> String {
    [
        s.enabled.to_string(),
        s.port.to_string(),
        s.max_channels.to_string(),
        s.opens_in_flight.to_string(),
        s.open_burst.to_string(),
        s.open_refill.to_string(),
        s.max_players_per_ip.to_string(),
        s.max_links_per_ip.to_string(),
        s.max_pending_per_ip.to_string(),
        s.handshake_burst.to_string(),
        s.handshakes_per_second.to_string(),
        s.heartbeat_seconds.to_string(),
        s.queue_kib_per_player.to_string(),
        s.exempt_hosts.join("|"),
        s.compression.to_string(),
        s.zstd_level.to_string(),
        s.max_browser_links_per_ip.to_string(),
        s.upstream_web_socket.to_string(),
        s.max_deflate_links.to_string(),
        s.endpoint_port.to_string(),
        s.endpoint_name.clone().unwrap_or_else(|| "null".into()),
    ]
    .join(",")
}

/// The kinds of line a vector file must hold, each at least once.
fn all_seen(kinds: &BTreeMap<String, u32>, wanted: &[&str]) {
    for kind in wanted {
        assert!(kinds.contains_key(*kind), "no {kind} line");
    }
}

#[test]
fn the_switches_are_read_as_the_java_world_reads_them() {
    let frozen = include_str!("vectors/bot-settings.tsv");
    let mut kinds = BTreeMap::new();
    let off = BotSettings::read(&conf("bot_transport_compression=off")).unwrap();
    let exempting = BotSettings::read(&conf("bot_transport_exempt_hosts=203.0.113.7 2001:db8::1")).unwrap();
    for (n, line) in frozen.lines().enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        *kinds.entry(f[0].to_string()).or_insert(0) += 1;
        let at = format!("line {}: {line}", n + 1);
        match f[0] {
            "off" => assert_eq!(f[1], settings_line(&BotSettings::off()), "{at}"),
            "read" => {
                let got = match BotSettings::read(&conf(&text(f[1]))) {
                    Ok(s) => format!("ok\t{}", settings_line(&s)),
                    Err(e) => format!("err\t{}", hex(e.message.as_bytes())),
                };
                let want = format!("{}\t{}", f[2], f[3]);
                let shown = if f[2] == "err" { text(f[3]) } else { f[3].to_string() };
                assert_eq!(want, got, "{at}\nconf: {:?}\nwanted: {shown}", text(f[1]));
            }
            "overrides" => {
                let s = BotSettings::read(&conf(&text(f[1]))).unwrap();
                let got = match BotSettings::check_overrides(&lines(&text(f[2])), &s) {
                    Ok(()) => "ok\t".to_string(),
                    Err(e) => format!("err\t{}", hex(e.message.as_bytes())),
                };
                assert_eq!(format!("{}\t{}", f[3], f[4]), got, "{at}");
            }
            "required" => {
                let host = text(f[1]);
                let got = (BotSettings::off().compression_required(&host), off.compression_required(&host));
                assert_eq!((f[2], f[3]), (&*got.0.to_string(), &*got.1.to_string()), "{at}: {host:?}");
            }
            "exempt" => {
                let host = text(f[1]);
                let got = (exempting.exempt(&host), BotSettings::off().exempt(&host));
                assert_eq!((f[2], f[3]), (&*got.0.to_string(), &*got.1.to_string()), "{at}: {host:?}");
            }
            "path" => assert_eq!(text(f[2]), BotSettings::endpoint_path(&text(f[1])), "{at}"),
            other => panic!("{other}: {at}"),
        }
    }
    all_seen(&kinds, &["off", "read", "overrides", "required", "exempt", "path"]);
}

fn framing(f: Framing) -> &'static str {
    match f {
        Framing::Custom => "CUSTOM",
        Framing::Isaac => "ISAAC",
        Framing::Clear => "CLEAR",
        Framing::U16 => "U16",
    }
}

#[test]
fn the_transport_works_out_what_the_java_worlds_does() {
    let frozen = include_str!("vectors/bot-transport.tsv");
    let mut kinds = BTreeMap::new();
    for (n, line) in frozen.lines().enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        *kinds.entry(f[0].to_string()).or_insert(0) += 1;
        let at = format!("line {}: {line}", n + 1);
        match f[0] {
            "login" => {
                let got = BotTransport::login_frame(
                    f[1].parse().unwrap(),
                    &text(f[2]),
                    &text(f[3]),
                    f[4].parse().unwrap(),
                    &unhex(f[5]),
                );
                assert_eq!(f[6], hex(&got), "{at}");
            }
            "sanitize" => {
                let got = BotTransport::sanitize(&text(f[1]));
                assert_eq!(text(f[2]), got, "{at}: {:?}", text(f[1]));
            }
            "code" => {
                let version: i32 = f[1].parse().unwrap();
                let got: Vec<String> = (-1..=110).map(|r| BotTransport::code(version, r).to_string()).collect();
                assert_eq!(f[2], got.join(","), "{at}");
            }
            "takeup" => {
                let (a, b) = (text(f[1]), text(f[2]));
                let got = (BotTransport::may_take_up(true, &a, &b), BotTransport::may_take_up(false, &a, &b));
                assert_eq!((f[3], f[4]), (&*got.0.to_string(), &*got.1.to_string()), "{at}: {a:?} {b:?}");
            }
            "family" => {
                let version: i32 = f[1].parse().unwrap();
                let got = Family::of(version).map_or("null", Family::name);
                assert_eq!(f[2], got, "{at}");
                assert_eq!(f[3], family::channel_framing(version).map_or("null", framing), "{at}");
            }
            "bucket" => {
                // Every step at the bucket's first instant, as the vector's were all but.
                let b = Bucket::at(f[1].parse().unwrap(), f[2].parse().unwrap(), 5);
                let got: Vec<String> = f[3]
                    .split(',')
                    .map(|op| match op {
                        "t" => b.take_at(5).to_string(),
                        "i" => b.idle_at(5).to_string(),
                        "g" => {
                            b.give_at(5);
                            "-".to_string()
                        }
                        _ => panic!("{op}"),
                    })
                    .collect();
                assert_eq!(f[4], got.join(","), "{at}");
            }
            other => panic!("{other}: {at}"),
        }
    }
    all_seen(&kinds, &["login", "sanitize", "code", "takeup", "family", "bucket"]);
}

// ---- links on scripted pipes ----

/// What a world was handed: a connection accepted, or a line as the vectors write it.
enum Seen {
    Accepted(i32, Arc<dyn Connection>),
    Line(String),
}

/// `line` with each run of digits between `before`, which is not empty, and `after` made `to`.
fn numbered(line: &str, before: &str, after: &str, to: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find(before) {
        let tail = &rest[at + before.len()..];
        let digits = tail.len() - tail.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 && tail[digits..].starts_with(after) {
            out.push_str(&rest[..at]);
            out.push_str(to);
            rest = &tail[digits + after.len()..];
        } else {
            out.push_str(&rest[..at + before.len()]);
            rest = tail;
        }
    }
    out + rest
}

fn normalised(line: &str) -> String {
    let line = numbered(line, "link ", "", "link #");
    let line = numbered(&line, "after ", " s", "after # s");
    let line = numbered(&line, "channels, ", " KiB out", "channels, # KiB out");
    let line = numbered(&line, "last write ", " ms ago", "last write # ms ago");
    erring(&numbered(&line, ", a write under way ", " ms", ""))
}

/// A failing link's end names its ERROR or says that it was written, whichever of its reader and its writer said so
/// first: told as ERROR alone, as the vectors tell it.
fn erring(line: &str) -> String {
    let Some(at) = line.find(" s: ") else { return line.to_string() };
    let cause = &line[at + 4..];
    let numbered = cause.strip_prefix("ERROR ").is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
    if !numbered && !cause.starts_with("its ERROR written; ") {
        return line.to_string();
    }
    let ends = cause.match_indices("; ").map(|m| m.0).find(|i| {
        let rest = &cause[i + 2..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        digits > 0 && rest[digits..].starts_with(" channels,")
    });
    match ends {
        Some(ends) => format!("{} s: ERROR{}", &line[..at], &cause[ends..]),
        None => line.to_string(),
    }
}

/// One transport, its worlds 1 and 2, and what they were handed and logged.
struct Stage {
    events: Arc<Mutex<Vec<Seen>>>,
    logs: Arc<Mutex<Vec<String>>>,
    reattaches: Arc<AtomicBool>,
    transport: Arc<BotTransport>,
    one: Arc<World>,
    two: Arc<World>,
    links: Vec<Link>,
    nonce: u64,
    events_told: usize,
    logs_told: usize,
}

struct Link {
    pipe: Arc<FakePipe>,
    link: Arc<BotLink>,
    written: Vec<Frame>,
    told: usize,
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.transport.close();
    }
}

const WAIT: Duration = Duration::from_secs(10);

impl Stage {
    fn new(compression: bool) -> Stage {
        let settings = BotSettings {
            enabled: true,
            port: 0,
            max_channels: 4,
            opens_in_flight: 32,
            open_burst: 600,
            open_refill: 10,
            max_players_per_ip: 1000,
            max_links_per_ip: 4,
            max_pending_per_ip: 2,
            handshake_burst: 4,
            handshakes_per_second: 50,
            heartbeat_seconds: 15,
            queue_kib_per_player: 64,
            exempt_hosts: Vec::new(),
            compression,
            zstd_level: 1,
            max_browser_links_per_ip: 20,
            upstream_web_socket: false,
            max_deflate_links: 1000,
            ..BotSettings::off()
        };
        let transport = BotTransport::new(settings, "kimchi");
        let events = Arc::new(Mutex::new(Vec::new()));
        let logs = Arc::new(Mutex::new(Vec::new()));
        let reattaches = Arc::new(AtomicBool::new(true));
        let ordinals = Arc::new(AtomicU32::new(100));
        let attach = |number: i32| {
            let (logged, asked, answer) = (logs.clone(), events.clone(), reattaches.clone());
            let hooks = Arc::new(TestHooks {
                number,
                config: vec![0, 3, 19],
                log: Box::new(move |l| logged.lock().unwrap().push(normalised(l))),
                reattach: Box::new(move |c, done| {
                    asked.lock().unwrap().push(Seen::Line(format!("reattach\t{number}\t{}", c.ordinal())));
                    done(answer.load(Ordering::SeqCst));
                }),
            });
            let (seen, next) = (events.clone(), ordinals.clone());
            transport.attach(
                hooks,
                Arc::new(move |e| {
                    let line = match e {
                        NetEvent::Accepted(c) => Seen::Accepted(number, c),
                        NetEvent::Read(c, f) => Seen::Line(format!(
                            "read\t{number}\t{}\t{}\t{}\t{}\t{}\t{}",
                            c.ordinal(),
                            f.opcode,
                            hex(&f.payload),
                            f.wire_bytes,
                            f.joined,
                            f.length
                        )),
                        NetEvent::Closed(c) => Seen::Line(format!("closed\t{number}\t{}", c.ordinal())),
                        _ => Seen::Line("other".into()),
                    };
                    seen.lock().unwrap().push(line);
                }),
                Box::new(move || next.fetch_add(1, Ordering::SeqCst)),
            )
        };
        let one = attach(1);
        let two = attach(2);
        Stage {
            events,
            logs,
            reattaches,
            transport,
            one,
            two,
            links: Vec::new(),
            nonce: 1_000_000,
            events_told: 0,
            logs_told: 0,
        }
    }

    fn link(&mut self, host: &str, tls: bool) {
        let pipe = FakePipe::new();
        let link = BotLink::new(&self.transport, Box::new(Piped(pipe.clone())), host, tls, false);
        link.start();
        assert!(pipe.await_idle(WAIT), "the reader waits for its first bytes");
        self.links.push(Link { pipe, link, written: Vec::new(), told: 0 });
    }

    fn connection(&self, ordinal: u32) -> Arc<dyn Connection> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .find_map(|e| match e {
                Seen::Accepted(_, c) if c.ordinal() == ordinal => Some(c.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no connection {ordinal}"))
    }

    fn ends(&self) -> usize {
        self.logs.lock().unwrap().iter().filter(|l| l.contains(" ended after ")).count()
    }

    /// What the worlds were handed and logged since the last telling. An accepted connection's own words are those
    /// of the world's channel of the name the vector's line gives.
    fn tell(&mut self, wanted: &[&str], out: &mut Vec<String>) {
        let events = self.events.lock().unwrap();
        for e in &events[self.events_told..] {
            out.push(match e {
                Seen::Line(line) => format!("e\t{line}"),
                Seen::Accepted(number, c) => {
                    let name = wanted
                        .iter()
                        .filter_map(|w| w.strip_prefix(&format!("e\taccepted\t{number}\t{}\t", c.ordinal())))
                        .filter_map(|w| text(w.split('\t').next().unwrap()).split_once('(').map(|x| x.1.to_string()))
                        .next()
                        .unwrap_or_default();
                    let world = if *number == 1 { &self.one } else { &self.two };
                    let words =
                        world.channel(name.trim_end_matches(')')).map_or_else(|| "?".to_string(), |c| c.to_string());
                    let agent = c.handshake().and_then(|h| h.user_agent.clone()).unwrap_or_default();
                    format!(
                        "e\taccepted\t{number}\t{}\t{}\t{}\t{}",
                        c.ordinal(),
                        hex(words.as_bytes()),
                        hex(c.host_address().as_bytes()),
                        hex(agent.as_bytes())
                    )
                }
            });
        }
        self.events_told = events.len();
        let logs = self.logs.lock().unwrap();
        let mut told: Vec<&String> = logs[self.logs_told..].iter().collect();
        told.sort();
        out.extend(told.iter().map(|l| format!("l\t{}", hex(l.as_bytes()))));
        self.logs_told = logs.len();
    }
}

fn first(f: &Frame) -> u64 {
    In::new(&f.payload).uv().unwrap()
}

impl Link {
    fn take(&mut self) {
        while let Some(w) = self.pipe.writes.poll() {
            self.written.extend(frames(&w));
        }
    }

    /// The frames written since the last telling, but BATCH and the script's own PONGs: the link's own first, then
    /// each channel's, in the order written.
    fn frames(&mut self, out: &mut Vec<String>) {
        self.take();
        let mut told = Vec::new();
        for f in &self.written[self.told..] {
            if f.data() {
                told.push((i64::from(f.channel()), format!("s\tD\t{}\t{}", f.channel(), hex(&f.payload))));
            } else if f.kind() != wire::BATCH && !(f.kind() == wire::PONG && first(f) >= 1_000_000) {
                let channels = f.kind() == wire::OPENED || f.kind() == wire::CLOSED;
                let key = if channels { first(f) as i64 } else { -1 };
                told.push((key, format!("s\t{}\t\t{}", f.kind(), hex(&f.payload))));
            }
        }
        self.told = self.written.len();
        told.sort_by_key(|x| x.0);
        out.extend(told.into_iter().map(|x| x.1));
    }
}

impl Stage {
    /// Waits until link `n` has written all it had, as the vectors' maker did: nothing waiting in a buffer of its,
    /// and a PING sent now answered.
    fn settle(&mut self, n: usize, at: &str) {
        let (one, two) = (self.one.clone(), self.two.clone());
        let nonce = self.nonce;
        self.nonce += 1;
        let l = &mut self.links[n];
        let deadline = Instant::now() + WAIT;
        while !l.pipe.is_closed()
            && l.link.pending_bytes(None).len()
                + l.link.pending_bytes(Some(&one)).len()
                + l.link.pending_bytes(Some(&two)).len()
                > 0
        {
            assert!(Instant::now() < deadline, "the link wrote what waited: {at}");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(l.pipe.feed(control(wire::PING, Out::with_capacity(8).uv(nonce))), "the reader read a PING: {at}");
        loop {
            l.take();
            if l.written.iter().any(|f| !f.data() && f.kind() == wire::PONG && first(f) == nonce) {
                return;
            }
            assert!(Instant::now() < deadline, "the link answered a PING: {at}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Waits for link `n`'s end: its pipe closed and its end's line logged.
    fn ended(&mut self, n: usize, ends_before: usize, at: &str) {
        let deadline = Instant::now() + WAIT;
        while !self.links[n].pipe.is_closed() || self.ends() == ends_before {
            assert!(Instant::now() < deadline, "the link ended: {at}: {:?}", self.logs.lock().unwrap());
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// One case of the transcripts, replayed: each step done to a link as the vector's line says, and what the link
/// wrote, its worlds were handed and it logged held to the lines that follow, to the step's `-` or the link's `x`.
fn replay(name: &str, steps: &[(usize, &str)]) {
    let mut stage = Stage::new(!name.contains("compression off"));
    let mut current = 0;
    let mut i = 0;
    while i < steps.len() {
        let (number, line) = steps[i];
        let at = format!("case {name:?}, line {number}: {line}");
        let f: Vec<&str> = line.split('\t').collect();
        i += 1;
        match f[0] {
            "link" => {
                stage.link(&text(f[1]), f[2] == "true");
                current = stage.links.len() - 1;
                continue;
            }
            "on" => {
                current = f[1].parse().unwrap();
                continue;
            }
            "r" => {
                stage.reattaches.store(f[1] == "true", Ordering::SeqCst);
                continue;
            }
            "j" => {
                stage.connection(f[1].parse().unwrap()).joined(true);
                continue;
            }
            "none" => continue,
            _ => {}
        }
        // A step: what is done, then what came of it.
        let acts = matches!(f[0], "c" | "w" | "k");
        let mut from = if acts { i } else { i - 1 };
        let eof = acts && steps.get(from).is_some_and(|s| s.1 == "ceof");
        if eof {
            from += 1;
        }
        let mut to = from;
        while steps[to].1 != "-" && steps[to].1 != "x" {
            to += 1;
        }
        let ends = steps[to].1 == "x";
        let wanted: Vec<&str> = steps[from..to].iter().map(|s| s.1).collect();
        let ends_before = stage.ends();
        match f[0] {
            "c" if ends => {
                let pipe = &stage.links[current].pipe;
                pipe.to_read.add(unhex(f[1]));
                if eof {
                    pipe.to_read.add(Vec::new());
                }
            }
            "c" => assert!(stage.links[current].pipe.feed(unhex(f[1])), "the reader read its bytes: {at}"),
            "w" => stage.connection(f[1].parse().unwrap()).write(unhex(f[2])),
            "k" => stage.connection(f[1].parse().unwrap()).close(),
            _ => {}
        }
        if ends {
            stage.ended(current, ends_before, &at);
        } else {
            stage.settle(current, &at);
        }
        let mut got = Vec::new();
        stage.links[current].frames(&mut got);
        stage.tell(&wanted, &mut got);
        assert_eq!(wanted, got, "{at}\nwanted:\n{}\ngot:\n{}", shown(&wanted), shown(&got));
        i = to + 1;
    }
}

/// Lines with their hex fields of text beside them, for a failure's message.
fn shown<S: AsRef<str>>(lines: &[S]) -> String {
    lines
        .iter()
        .map(|l| {
            let l = l.as_ref();
            let last = l.rsplit('\t').next().unwrap_or("");
            let readable = if l.starts_with('l') || l.starts_with("s\t9") {
                String::from_utf8_lossy(&unhex(last)).into_owned()
            } else {
                String::new()
            };
            format!("  {l}  {readable}\n")
        })
        .collect()
}

#[test]
fn links_on_scripted_pipes_do_what_the_java_worlds_do() {
    let frozen = include_str!("vectors/bot-links.tsv");
    let mut cases: Vec<(String, Vec<(usize, &str)>)> = Vec::new();
    for (n, line) in frozen.lines().enumerate() {
        match line.strip_prefix("case\t") {
            Some(name) => cases.push((name.to_string(), Vec::new())),
            None => cases.last_mut().expect("a case first").1.push((n + 1, line)),
        }
    }
    assert!(cases.len() >= 20, "{} cases", cases.len());
    for (name, steps) in &cases {
        replay(name, steps);
    }
}
