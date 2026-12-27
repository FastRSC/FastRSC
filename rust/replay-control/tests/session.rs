//! The server loop held to the conversation recorded from the Java host
//! (`harness/src/test/java/fastrsc/harness/replay/ControlTranscriptTest.java`): `vectors/session.requests.bin`
//! is what the harness's `ProcessTarget` wrote, `vectors/session.answers.bin` what `ProcessHost` answered
//! for the scripted contract of that test. [`Scripted`] is the same contract, so the loop must answer the
//! same bytes.

use std::collections::BTreeMap;

use fastrsc_replay_control::wire::{Reader, Writer, read_frame};
use fastrsc_replay_control::{
    BootError, Call, Capabilities, Description, End, GREETING, Target, VERSION, opcode, serve, status,
};

const REQUESTS: &[u8] = include_bytes!("vectors/session.requests.bin");
const ANSWERS: &[u8] = include_bytes!("vectors/session.answers.bin");

/// The Java test's `stub.Contract`, call for call.
#[derive(Default)]
struct Scripted {
    environment: BTreeMap<String, String>,
    starts: i32,
    conf: String,
    overrides: BTreeMap<String, String>,
    ticks: u8,
    seed: i64,
    exclusive: bool,
    digesting: bool,
    wrote: BTreeMap<i32, i64>,
    links: BTreeMap<i32, Vec<u8>>,
    links_closed: Vec<i32>,
    calls: Vec<String>,
    refuse: Option<String>,
}

impl Scripted {
    fn env(&self, key: &str) -> &str {
        self.environment.get(key).map(String::as_str).unwrap_or("null")
    }

    fn link(&mut self, ordinal: i32) -> Call<&mut Vec<u8>> {
        self.links.get_mut(&ordinal).ok_or_else(|| format!("java.lang.IllegalStateException: no memory link {ordinal}"))
    }
}

impl Target for Scripted {
    fn describe(&mut self) -> Description {
        Description { identity: (0xA0..0xC0).collect(), needs_postgres: true }
    }

    fn init(&mut self, environment: &BTreeMap<String, String>) -> Result<Capabilities, BootError> {
        self.calls.push("init".to_string());
        self.environment = environment.clone();
        Ok(Capabilities { saved: true, fences: true, log_file: true })
    }

    fn start(&mut self, conf: &str, overrides: &BTreeMap<String, String>) -> Result<(), BootError> {
        self.calls.push(format!("start {conf}"));
        if let Some(reason) = &self.refuse {
            return Err(BootError::Refused(reason.clone()));
        }
        self.starts += 1;
        self.conf = conf.to_string();
        self.overrides = overrides.clone();
        self.ticks = 0;
        self.seed = 0;
        self.exclusive = false;
        self.digesting = false;
        self.wrote.clear();
        self.links.clear();
        self.links_closed.clear();
        Ok(())
    }

    fn port(&mut self) -> Call<i32> {
        Ok(43593 + self.starts)
    }

    fn host_exclusive(&mut self, on: bool) -> Call<()> {
        self.exclusive = on;
        Ok(())
    }

    fn tick_once(&mut self, timeout_ms: i64) -> Call<bool> {
        if timeout_ms < 10 {
            return Ok(false);
        }
        self.ticks += 1;
        Ok(true)
    }

    fn await_accepted(&mut self, client_port: i32, _timeout_ms: i64) -> Call<i32> {
        Ok(if client_port == 40001 { 0 } else { -1 })
    }

    fn await_accepts_queued(&mut self, _timeout_ms: i64) -> Call<()> {
        Ok(())
    }

    fn wrote_on(&mut self, client_port: i32, total_bytes: i64) -> Call<()> {
        self.wrote.insert(client_port, total_bytes);
        Ok(())
    }

    fn closed_on(&mut self, client_port: i32) -> Call<()> {
        match self.wrote.remove(&client_port) {
            Some(_) => Ok(()),
            None => Err(format!("java.lang.IllegalStateException: no connection from port {client_port}")),
        }
    }

    fn init_digest(&mut self) -> Call<()> {
        self.digesting = true;
        Ok(())
    }

    fn digest(&mut self) -> Call<Vec<u8>> {
        Ok(vec![2, self.ticks, 0, 0xFF, 0x80, 0x7F, (self.seed >> 56) as u8, self.seed as u8])
    }

    fn dump(&mut self) -> Call<String> {
        let wrote: Vec<String> = self.wrote.iter().map(|(k, v)| format!("{k}={v}")).collect();
        Ok(format!(
            "{{\"conf\":\"{}\",\"overrides\":{},\"boot_seed\":{},\"exclusive\":{},\"digesting\":{},\"ticks\":{},\
             \"wrote\":\"{{{}}}\",\"zone\":\"{}\",\"locale\":\"{}\",\"store\":\"{}@{}\",\"digest\":\"{}\",\
             \"name\":\"\u{17c}\u{f3}\u{142}w \u{1f422}\"}}",
            self.conf,
            self.overrides.len(),
            self.overrides.get("boot_seed").map(String::as_str).unwrap_or("null"),
            self.exclusive,
            self.digesting,
            self.ticks,
            wrote.join(", "),
            self.env("zone"),
            self.env("locale"),
            self.env("store_user"),
            self.env("store_host"),
            self.env("property.openrsc.record.digest"),
        ))
    }

    fn seed(&mut self, seed: i64) -> Call<()> {
        if seed == 13 {
            return Err("fastrsc.harness.replay.TargetServer$TargetException: seed failed in the target: \
                        java.util.concurrent.TimeoutException: the game thread did not answer"
                .to_string());
        }
        self.seed = seed;
        Ok(())
    }

    fn saved(&mut self) -> Call<Vec<u8>> {
        Ok(vec![1, 5, b'b', b'o', b't', b'_', b'a', 1, 0, 0, 0, 0, 0, 0, 0, 11])
    }

    fn fences(&mut self, client_port: i32) -> Call<[i64; 3]> {
        Ok(match self.wrote.get(&client_port) {
            Some(w) => [12, *w, 1],
            None => [-1, -1, 0],
        })
    }

    fn log_file(&mut self) -> Call<String> {
        Ok(format!("{}/embedded{}.log", self.env("log_dir"), self.starts))
    }

    fn link_open(&mut self) -> Call<i32> {
        let ordinal = 40 + self.links.len() as i32;
        self.links.insert(ordinal, Vec::new());
        Ok(ordinal)
    }

    fn link_write(&mut self, ordinal: i32, bytes: &[u8]) -> Call<()> {
        self.link(ordinal)?.extend(bytes.iter().rev());
        Ok(())
    }

    fn link_read(&mut self, ordinal: i32) -> Call<Option<Vec<u8>>> {
        let closed = self.links_closed.contains(&ordinal);
        let l = self.link(ordinal)?;
        if l.is_empty() && closed {
            return Ok(None);
        }
        Ok(Some(std::mem::take(l)))
    }

    fn link_close(&mut self, ordinal: i32) -> Call<()> {
        self.link(ordinal)?;
        self.links_closed.push(ordinal);
        Ok(())
    }

    fn link_fences(&mut self, ordinal: i32) -> Call<[i64; 3]> {
        let closed = self.links_closed.contains(&ordinal);
        let size = self.link(ordinal)?.len() as i64;
        Ok([i64::from(ordinal), size, i64::from(closed)])
    }

    fn link_token(&mut self, username: &str, token: &str) -> Call<bool> {
        Ok(username == "alice" && token.encode_utf16().count() == 20)
    }

    fn stop(&mut self) -> Call<()> {
        self.calls.push("stop".to_string());
        Ok(())
    }

    fn close(&mut self) {
        self.calls.push("close".to_string());
    }
}

/// The frames of one side after its handshake, each as its bytes after the length.
fn frames(mut side: &[u8]) -> Vec<Vec<u8>> {
    assert_eq!(&side[..4], &GREETING);
    side = &side[4..];
    let mut out = Vec::new();
    while let Some(f) = read_frame(&mut side).expect("whole frames") {
        out.push(f);
    }
    out
}

#[test]
fn the_loop_answers_the_recorded_requests_as_the_java_host_did() {
    let mut answered = Vec::new();
    let mut target = Scripted::default();
    let end = serve(REQUESTS, &mut answered, &mut target).expect("the streams hold");
    assert_eq!(end, End::Closed);
    let (ours, theirs) = (frames(&answered), frames(ANSWERS));
    let asked = frames(REQUESTS);
    assert_eq!(asked.len(), theirs.len(), "the vectors hold an answer for each request");
    for (i, request) in asked.iter().enumerate() {
        assert_eq!(ours.get(i), theirs.get(i), "the answer to request {i}, {}", opcode::name(request[0]));
    }
    assert_eq!(answered, ANSWERS);
    assert_eq!(
        target.calls,
        ["init", "start /data/logs/confs/lease/test.conf", "stop", "start uranium.conf", "stop", "close"],
        "one init, two servers each stopped once, and the close"
    );
}

#[test]
fn the_recorded_conversation_makes_every_request_of_the_protocol() {
    let asked: Vec<u8> = frames(REQUESTS).iter().map(|f| f[0]).collect();
    for op in opcode::DESCRIBE..=opcode::LINK_TOKEN {
        assert!(asked.contains(&op), "no {} in the vectors", opcode::name(op));
    }
    let statuses: Vec<u8> = frames(ANSWERS).iter().map(|f| f[0]).collect();
    assert!(statuses.contains(&status::OK) && statuses.contains(&status::FAILED));
}

#[test]
fn the_recorded_requests_read_as_the_protocol_says() {
    let asked = frames(REQUESTS);
    let init = asked.iter().find(|f| f[0] == opcode::INIT).expect("an init");
    let mut r = Reader::new(&init[1..]);
    let environment = r.map().expect("a map");
    r.end().expect("nothing after it");
    let keys: Vec<&str> = environment.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        ["data_root", "locale", "log_dir", "property.openrsc.record.digest", "store_host", "store_user", "zone"]
    );
    assert_eq!(Writer::new().map(&environment).body(), &init[1..], "written back, the same bytes");
    let wrote = asked.iter().find(|f| f[0] == opcode::WROTE_ON).expect("a wroteOn");
    let mut r = Reader::new(&wrote[1..]);
    assert_eq!((r.i32(), r.i64()), (Ok(40001), Ok(5_000_000_000)));
    let seed = asked.iter().find(|f| f[0] == opcode::SEED).expect("a seed");
    assert_eq!(Reader::new(&seed[1..]).i64(), Ok(-2));
}

/// The loop's answers to `requests` after a good handshake, each as its bytes after the length.
fn converse(target: &mut Scripted, requests: &[Writer]) -> (End, Vec<Vec<u8>>) {
    let mut input = GREETING.to_vec();
    for r in requests {
        r.frame(&mut input).expect("a vector takes it");
    }
    let mut answered = Vec::new();
    let end = serve(&input[..], &mut answered, target).expect("the streams hold");
    (end, frames(&answered))
}

fn failure(answer: &[u8]) -> String {
    let mut r = Reader::new(answer);
    assert_eq!(r.u8(), Ok(status::FAILED));
    let line = r.string().expect("a line");
    r.end().expect("nothing after it");
    line
}

/// The requests and failure lines of the Java host's own test of the same
/// (`ControlTranscriptTest.theHostFailsWhatItCannotReadAndStaysInStep`).
#[test]
fn what_cannot_be_read_is_failed_and_the_loop_stays_in_step() {
    let mut target = Scripted::default();
    let (end, answers) = converse(
        &mut target,
        &[
            Writer::new().u8(0x7E),
            Writer::new().u8(opcode::TICK_ONCE).i32(5),
            Writer::new().u8(opcode::DESCRIBE).u8(0),
            Writer::new().u8(opcode::TICK_ONCE).i64(5),
            Writer::new().u8(opcode::STOP),
            Writer::new().u8(opcode::DESCRIBE),
        ],
    );
    assert_eq!(end, End::HarnessGone);
    assert_eq!(answers.len(), 6);
    assert_eq!(failure(&answers[0]), "unknown opcode 0x7E");
    assert_eq!(failure(&answers[1]), "the request tickOnce does not parse: needs 8 more bytes at 1 of 5");
    assert_eq!(failure(&answers[2]), "the request describe does not parse: 1 bytes too many");
    assert_eq!(failure(&answers[3]), "tickOnce: no server runs in this process");
    assert_eq!(answers[4], [status::OK], "a stop with nothing running");
    assert_eq!(answers[5][0], status::OK);
    assert_eq!(target.calls, ["close"], "the target is closed when the requests end, and was asked nothing else");
}

#[test]
fn the_order_of_a_childs_life_is_kept_for_the_target() {
    let mut target = Scripted::default();
    let start = || Writer::new().u8(opcode::START).string("a.conf").map(&BTreeMap::new());
    let init = || Writer::new().u8(opcode::INIT).map(&BTreeMap::new());
    let (end, answers) = converse(
        &mut target,
        &[start(), init(), init(), start(), start(), Writer::new().u8(opcode::PORT), Writer::new().u8(opcode::CLOSE)],
    );
    assert_eq!(end, End::Closed);
    assert_eq!(failure(&answers[0]), "init first");
    assert_eq!(answers[1], [status::OK, 0, 0, 0, 7]);
    assert_eq!(failure(&answers[2]), "initialised already");
    assert_eq!(answers[3], [status::OK]);
    assert_eq!(failure(&answers[4]), "a server is running; stop it first");
    assert_eq!(answers[5], [status::OK, 0, 0, 0xAA, 0x4A]);
    assert_eq!(answers[6], [status::OK]);
    assert_eq!(target.calls, ["init", "start a.conf", "stop", "close"], "a close stops the server that runs");
}

#[test]
fn a_boot_the_target_refuses_is_answered_refused_and_no_server_runs() {
    let mut target =
        Scripted { refuse: Some("no rules for the conf key want_custom_sprites".to_string()), ..Scripted::default() };
    let (_, answers) = converse(
        &mut target,
        &[
            Writer::new().u8(opcode::INIT).map(&BTreeMap::new()),
            Writer::new().u8(opcode::START).string("a.conf").map(&BTreeMap::new()),
            Writer::new().u8(opcode::PORT),
        ],
    );
    let mut r = Reader::new(&answers[1]);
    assert_eq!(r.u8(), Ok(status::REFUSED));
    assert_eq!(r.string().as_deref(), Ok("no rules for the conf key want_custom_sprites"));
    assert_eq!(failure(&answers[2]), "port: no server runs in this process");
}

#[test]
fn a_handshake_of_another_version_is_answered_with_ours_and_ends_it() {
    let mut answered = Vec::new();
    let theirs = [b'R', b'R', b'T', VERSION + 1, 0, 0, 0, 1, opcode::DESCRIBE];
    let end = serve(&theirs[..], &mut answered, &mut Scripted::default()).expect("the streams hold");
    assert_eq!(end, End::BadHandshake);
    assert_eq!(end.status(), 2);
    assert_eq!(answered, GREETING, "its own version, for the harness to name, and no answer after it");
    let end = serve(&b"RR"[..], &mut Vec::new(), &mut Scripted::default()).expect("the streams hold");
    assert_eq!(end, End::BadHandshake);
}

#[test]
fn a_frame_that_is_none_ends_the_conversation_with_an_error() {
    for (bytes, kind) in [
        (&[0u8, 0, 0, 0][..], std::io::ErrorKind::InvalidData),
        (&[0x7F, 0xFF, 0xFF, 0xFF][..], std::io::ErrorKind::InvalidData),
        (&[0, 0, 0, 9, opcode::TICK_ONCE][..], std::io::ErrorKind::UnexpectedEof),
        (&[0, 0][..], std::io::ErrorKind::UnexpectedEof),
    ] {
        let mut input = GREETING.to_vec();
        input.extend_from_slice(bytes);
        let mut target = Scripted::default();
        let e = serve(&input[..], &mut Vec::new(), &mut target).expect_err("no frame");
        assert_eq!(e.kind(), kind, "{bytes:?}");
        assert_eq!(target.calls, ["close"]);
    }
}

#[test]
fn a_map_is_read_only_in_its_keys_byte_order() {
    let unordered = Writer::new().u32(2).string("b").string("").string("a").string("");
    assert_eq!(Reader::new(unordered.body()).map().map_err(|m| m.0), Err("the map's key a after b".to_string()));
    let twice = Writer::new().u32(2).string("a").string("").string("a").string("");
    assert!(Reader::new(twice.body()).map().is_err());
    let not_utf8 = Writer::new().bytes(&[0xC3]);
    assert!(Reader::new(not_utf8.body()).string().is_err());
    assert!(Reader::new(&[2]).bool().is_err());
}
