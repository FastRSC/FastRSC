//! The self-hosted engine end to end against a stand-in world JVM's bot transport on loopback, speaking the hosted
//! family: a bot of `bots.json`, its script importing another file of the folder, opens its channel and its script's
//! commands come; the link lost, its channel is opened again, reattach only, and its seat is made anew, the state it
//! held gone with the old; its world restarting closes it, and it logs in again by itself; a kick stops it for good,
//! marked not running in `bots.json`, and nothing opens it again. A bot whose session the website refused logs in again
//! as soon as the machine signs in again, its wait cut short. A server that refuses the engine's protocol (ERROR 2) stops
//! its bots, each still wanted running for the next engine, and the engine says it is out of date.

use super::driver::{Config, Engine};
use super::keep::{Keep, Wanted};
use crate::link::command::Command;
use crate::link::{CLOSED, CLOSED_KICKED, CLOSED_LOGOUT, CLOSED_SERVER_RESTART, IN_WORLD, LOGIN_OK};
use fastrsc_botlink::client::link::Options;
use fastrsc_botlink::wire::{self, In, Out};
use fastrsc_engine_link::hosted_family::{self as family, COMMAND, control, seat};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const TICK: Duration = Duration::from_millis(60);
const WAIT: Duration = Duration::from_secs(20);

/// What the stand-in saw, and what it is asked to do at its next tick.
#[derive(Default)]
struct Seen {
    conns: usize,
    /// Each OPEN: its username, version, limits and whether reattach only.
    opens: Vec<(String, i32, Vec<u8>, bool)>,
    /// The channels open on the connection now.
    open: Vec<i32>,
    /// The channels whose next SEAT carries an inventory of one item: each opened afresh, not reattached.
    stocked: Vec<i32>,
    /// The chat commands since the last OPEN: the script's.
    commands: usize,
    drop: bool,
    close_with: Option<u8>,
    /// The only session HELLO takes, where set: any other is answered ERROR 11. The HELLOs refused so.
    accept: Option<String>,
    rejected: usize,
    /// HELLO is answered ERROR 2, the protocol not spoken.
    unsupported: bool,
    /// The LOGOUT commands: each answered by its channel's CLOSED, a logout's, at the next tick.
    logouts: usize,
}

/// A world JVM's bot transport on loopback: WELCOME of world 1, each OPEN answered OK, a SEAT of the player in the
/// world to each open channel each tick, then a BATCH.
async fn stand_in(seen: Arc<Mutex<Seen>>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((s, _)) = l.accept().await {
            seen.lock().unwrap().conns += 1;
            let (mut r, mut w) = s.into_split();
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
            let ticks = seen.clone();
            let ttx = tx.clone();
            let ticking = tokio::spawn(async move {
                let mut k = 1u32;
                loop {
                    tokio::time::sleep(TICK).await;
                    let mut b = Vec::new();
                    {
                        let mut s = ticks.lock().unwrap();
                        if s.drop {
                            s.drop = false;
                            s.open.clear();
                            let _ = ttx.send(Vec::new());
                            return;
                        }
                        let close = s.close_with.take();
                        let stocked = std::mem::take(&mut s.stocked);
                        for &c in &s.open {
                            // INVENTORY: an item, 10 of 25.
                            let held: &[u8] =
                                if stocked.contains(&c) { &[0, 11, 3, 1, 0, 10, 0, 0, 0, 25, 0] } else { &[] };
                            let m = match close {
                                Some(code) => control(CLOSED, code),
                                None => seat(k as i32, IN_WORLD, 1, 100, 100, held),
                            };
                            b.extend(wire::frame(wire::data_head(c), &m));
                            if close.is_some() {
                                b.extend(Out::new().uv(c as u64).u8(wire::BY_SERVER).control(wire::CLOSED));
                            }
                        }
                        if close.is_some() {
                            s.open.clear();
                        }
                    }
                    b.extend(Out::new().uv(u64::from(k)).control(wire::BATCH));
                    if ttx.send(b).is_err() {
                        return;
                    }
                    k += 1;
                }
            });
            tokio::spawn(async move {
                // An empty write is the tick's ask to drop the connection.
                while let Some(b) = rx.recv().await {
                    if b.is_empty() || w.write_all(&b).await.is_err() {
                        return;
                    }
                }
            });
            let seen = seen.clone();
            tokio::spawn(async move {
                let mut pre = [0u8; 5];
                if r.read_exact(&mut pre).await.is_err() {
                    return;
                }
                let mut reader = wire::Reader::new(wire::MAX_FRAME);
                let mut hosted: HashMap<i32, family::Reader> = HashMap::new();
                let mut buf = vec![0u8; 65536];
                loop {
                    let n = match r.read(&mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    let fed = reader.feed(&buf[..n], &mut |f, _| {
                        let mut s = seen.lock().unwrap();
                        if f.data() {
                            let h = hosted.entry(f.channel()).or_default();
                            let (mut count, mut logouts) = (0, 0);
                            h.feed(&f.payload, family::MAX_IN, &mut |kind, body| {
                                count += usize::from(kind == COMMAND && body.first() == Some(&Command::CHAT));
                                logouts += usize::from(kind == COMMAND && body.first() == Some(&Command::LOGOUT));
                                Ok(())
                            })
                            .expect("the engine's hosted messages");
                            s.commands += count;
                            if logouts > 0 {
                                s.logouts += logouts;
                                s.close_with = Some(CLOSED_LOGOUT);
                            }
                            return Ok(());
                        }
                        let mut i = In::new(&f.payload);
                        match f.kind() {
                            wire::HELLO => {
                                let _client = i.str(64)?;
                                let session = i.str(256)?;
                                if s.unsupported {
                                    let e = Out::new()
                                        .uv(wire::UNSUPPORTED)
                                        .str("protocol not spoken")
                                        .control(wire::ERROR);
                                    let _ = tx.send(e);
                                    return Ok(());
                                }
                                if s.accept.as_ref().is_some_and(|a| *a != session) {
                                    s.rejected += 1;
                                    let e = Out::new()
                                        .uv(wire::SESSION_REJECTED)
                                        .str("no such session")
                                        .control(wire::ERROR);
                                    let _ = tx.send(e);
                                    return Ok(());
                                }
                                let w = Out::new()
                                    .uv(2)
                                    .uv(0)
                                    .str("Test")
                                    .uv(1)
                                    .uv(1)
                                    .uv(64)
                                    .uv(wire::MAX_FRAME as u64)
                                    .uv(32)
                                    .uv(15)
                                    .uv(30)
                                    .bytes(&[])
                                    .control(wire::WELCOME);
                                let _ = tx.send(w);
                            }
                            wire::OPEN => {
                                let id = i.uv_int(i32::MAX)?;
                                let _world = i.uv_int(i32::MAX)?;
                                let version = i.uv_int(i32::MAX)?;
                                let username = i.str(64)?;
                                let _uid = i.i64()?;
                                let limits = i.bytes(64)?;
                                let reattach = i.more() && i.uv()? & wire::REATTACH_ONLY != 0;
                                s.opens.push((username, version, limits, reattach));
                                s.open.push(id);
                                if !reattach {
                                    s.stocked.push(id);
                                }
                                s.commands = 0;
                                hosted.remove(&id);
                                let a = Out::new().uv(id as u64).u8(wire::OK).u8(LOGIN_OK).uv(0).control(wire::OPENED);
                                let _ = tx.send(a);
                            }
                            wire::CLOSE => {
                                let id = i.uv_int(i32::MAX)?;
                                s.open.retain(|c| *c != id);
                                let _ = tx.send(Out::new().uv(id as u64).u8(wire::ANSWER).control(wire::CLOSED));
                            }
                            wire::PING => {
                                let _ = tx.send(Out::new().uv(i.uv()?).control(wire::PONG));
                            }
                            _ => {}
                        }
                        Ok(())
                    });
                    if fed.is_err() {
                        break;
                    }
                }
                ticking.abort();
            });
        }
    });
    port
}

/// Waits for `what` of the stand-in's, at most `WAIT`.
fn until(seen: &Mutex<Seen>, what: &str, f: impl Fn(&Seen) -> bool) {
    let end = Instant::now() + WAIT;
    while !f(&seen.lock().unwrap()) {
        assert!(Instant::now() < end, "no {what} in {WAIT:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_bot_rides_out_a_lost_link_and_a_restart_and_a_kick_stops_it_for_good_its_page_watching_it_throughout() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let port = rt.block_on(stand_in(seen.clone()));
    let dir = std::env::temp_dir().join(format!("fastrsc-selfhosted-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    std::fs::write(
        dir.join("lib/say.ts"),
        "export function say(): Action {\n    return bot.packet.chat(\"here\");\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("says.ts"),
        "import { say } from \"./lib/say\";\nexport const scriptConfig: ScriptConfig = {};\n\
         export function onTick(): Action {\n    return bot.inventory.length > 0 ? say() : idle();\n}\n",
    )
    .unwrap();
    let wren =
        Wanted { character: "Wren".into(), realm: "test".into(), world: 1, script: "says.ts".into(), running: true };
    Keep::of(&dir).save_bots(std::slice::from_ref(&wren)).unwrap();
    let cfg = Config {
        folder: dir.clone(),
        session: "session".into(),
        user: "user".into(),
        realms: HashMap::from([("test".into(), crate::fleet::tests::realm())]),
        links: HashMap::from([(("test".into(), 1), format!("tcp://127.0.0.1:{port}"))]),
        sleep_words: None,
        link: Options::defaults("selfhosted-test"),
        compile: Arc::new(crate::serve::compile_in),
    };
    let engine = Engine::start(cfg, rt.handle().clone()).unwrap();

    until(&seen, "commands", |s| s.opens.len() == 1 && s.commands >= 3);
    {
        let s = seen.lock().unwrap();
        let (name, version, limits, reattach) = &s.opens[0];
        assert_eq!((name.as_str(), *version, *reattach), ("Wren", family::VERSION, false));
        assert_eq!(limits.len(), 2, "its interests, a u16");
    }
    assert_eq!(engine.list()[0].1.state, "running");

    seen.lock().unwrap().drop = true;
    until(&seen, "a reattach", |s| s.conns == 2 && s.opens.len() == 2);
    assert!(seen.lock().unwrap().opens[1].3, "reattach only");
    std::thread::sleep(TICK * 10);
    assert_eq!(
        seen.lock().unwrap().commands,
        0,
        "a fresh seat: what the old one held is gone, and the script says nothing"
    );

    seen.lock().unwrap().close_with = Some(CLOSED_SERVER_RESTART);
    until(&seen, "a login again and its commands", |s| s.opens.len() == 3 && s.commands >= 3);
    assert!(!seen.lock().unwrap().opens[2].3, "a fresh OPEN");
    let mut news = engine.hub().subscribe();
    let end = Instant::now() + WAIT;
    loop {
        match news.try_recv() {
            Ok(super::hub::News::Bot { name, event: "bot", json }) if name == "wren" && json.contains("\"cpu\"") => {
                break;
            }
            Ok(_) => {}
            Err(_) => {
                assert!(Instant::now() < end, "no turn of the bot logged in again reached its page");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    seen.lock().unwrap().close_with = Some(CLOSED_KICKED);
    let end = Instant::now() + WAIT;
    while engine.list()[0].1.state != "stopped" {
        assert!(Instant::now() < end, "not stopped: {:?}", engine.list());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!engine.list()[0].0.running && !Keep::of(&dir).bots().unwrap()[0].running, "not wanted running");
    std::thread::sleep(TICK * 20);
    assert_eq!(seen.lock().unwrap().opens.len(), 3, "nothing opened it again");

    engine.quit();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_engines_end_logs_each_bot_out_and_the_next_start_runs_it_again() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let port = rt.block_on(stand_in(seen.clone()));
    let dir = std::env::temp_dir().join(format!("fastrsc-selfhosted-quit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("says.ts"),
        "export const scriptConfig: ScriptConfig = {};\n\
         export function onTick(): Action {\n    return bot.packet.chat(\"here\");\n}\n",
    )
    .unwrap();
    let wren =
        Wanted { character: "Wren".into(), realm: "test".into(), world: 1, script: "says.ts".into(), running: true };
    Keep::of(&dir).save_bots(std::slice::from_ref(&wren)).unwrap();
    let cfg = || Config {
        folder: dir.clone(),
        session: "session".into(),
        user: "user".into(),
        realms: HashMap::from([("test".into(), crate::fleet::tests::realm())]),
        links: HashMap::from([(("test".into(), 1), format!("tcp://127.0.0.1:{port}"))]),
        sleep_words: None,
        link: Options::defaults("selfhosted-test"),
        compile: Arc::new(crate::serve::compile_in),
    };
    let engine = Engine::start(cfg(), rt.handle().clone()).unwrap();
    until(&seen, "commands", |s| s.opens.len() == 1 && s.commands >= 3);

    let began = Instant::now();
    engine.quit();
    assert_eq!(seen.lock().unwrap().logouts, 1, "its player logged out, not held");
    assert!(began.elapsed() < super::driver::QUIT_WAIT, "its logout's CLOSED ended the wait");
    assert!(Keep::of(&dir).bots().unwrap()[0].running, "wanted running still");

    let again = Engine::start(cfg(), rt.handle().clone()).unwrap();
    until(&seen, "the next start's login and its commands", |s| s.opens.len() == 2 && s.commands >= 3);
    assert!(!seen.lock().unwrap().opens[1].3, "a fresh OPEN");
    again.quit();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_bot_whose_session_was_refused_logs_in_at_once_when_the_machine_signs_in_again() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let seen = Arc::new(Mutex::new(Seen { accept: Some("new".into()), ..Seen::default() }));
    let port = rt.block_on(stand_in(seen.clone()));
    let dir = std::env::temp_dir().join(format!("fastrsc-selfhosted-signin-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("says.ts"),
        "export const scriptConfig: ScriptConfig = {};\nexport function onTick(): Action {\n    return idle();\n}\n",
    )
    .unwrap();
    let wren =
        Wanted { character: "Wren".into(), realm: "test".into(), world: 1, script: "says.ts".into(), running: true };
    Keep::of(&dir).save_bots(std::slice::from_ref(&wren)).unwrap();
    let cfg = Config {
        folder: dir.clone(),
        session: "old".into(),
        user: "user".into(),
        realms: HashMap::from([("test".into(), crate::fleet::tests::realm())]),
        links: HashMap::from([(("test".into(), 1), format!("tcp://127.0.0.1:{port}"))]),
        sleep_words: None,
        link: Options::defaults("selfhosted-test"),
        compile: Arc::new(crate::serve::compile_in),
    };
    let engine = Engine::start(cfg, rt.handle().clone()).unwrap();

    // Refused twice: its next try waits at least 4 of the world's ticks (`fastrsc_engine_link::waits`), 2.5 s.
    until(&seen, "two refusals", |s| s.rejected >= 2);
    assert!(seen.lock().unwrap().opens.is_empty());
    let signed_in = Instant::now();
    rt.block_on(engine.set_session("new"));
    until(&seen, "an open with the new session", |s| s.opens.len() == 1);
    let took = signed_in.elapsed();
    assert!(took < Duration::from_millis(1500), "it waited out its back-off: {took:?}");
    assert!(!seen.lock().unwrap().opens[0].3, "a fresh OPEN");

    engine.quit();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_server_that_refuses_the_engines_protocol_stops_its_bots_wanted_running_still() {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let seen = Arc::new(Mutex::new(Seen { unsupported: true, ..Seen::default() }));
    let port = rt.block_on(stand_in(seen.clone()));
    let dir = std::env::temp_dir().join(format!("fastrsc-selfhosted-outdated-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("says.ts"),
        "export const scriptConfig: ScriptConfig = {};\nexport function onTick(): Action {\n    return idle();\n}\n",
    )
    .unwrap();
    let wren =
        Wanted { character: "Wren".into(), realm: "test".into(), world: 1, script: "says.ts".into(), running: true };
    Keep::of(&dir).save_bots(std::slice::from_ref(&wren)).unwrap();
    let cfg = Config {
        folder: dir.clone(),
        session: "session".into(),
        user: "user".into(),
        realms: HashMap::from([("test".into(), crate::fleet::tests::realm())]),
        links: HashMap::from([(("test".into(), 1), format!("tcp://127.0.0.1:{port}"))]),
        sleep_words: None,
        link: Options::defaults("selfhosted-test"),
        compile: Arc::new(crate::serve::compile_in),
    };
    let engine = Engine::start(cfg, rt.handle().clone()).unwrap();
    assert!(!engine.outdated());

    let end = Instant::now() + WAIT;
    while engine.list()[0].1.state != "stopped" {
        assert!(Instant::now() < end, "not stopped: {:?}", engine.list());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(engine.outdated());
    assert_eq!(engine.list()[0].1.why, super::driver::OUT_OF_DATE);
    assert!(engine.list()[0].0.running && Keep::of(&dir).bots().unwrap()[0].running, "still wanted running");
    let conns = seen.lock().unwrap().conns;
    std::thread::sleep(TICK * 40);
    assert_eq!(seen.lock().unwrap().conns, conns, "nothing connected again");
    assert!(seen.lock().unwrap().opens.is_empty());

    engine.quit();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `method` of `path` on the engine's port `port`, with `headers` and `body`: the answer's status and body.
fn call(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> (u16, String) {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut q = format!("{method} {path} HTTP/1.1\r\nContent-Length: {}\r\n", body.len());
    for (k, v) in headers {
        q.push_str(&format!("{k}: {v}\r\n"));
    }
    q.push_str("\r\n");
    q.push_str(body);
    s.write_all(q.as_bytes()).unwrap();
    let mut a = String::new();
    s.read_to_string(&mut a).unwrap();
    let status = a.get(9..12).and_then(|c| c.parse().ok()).unwrap_or(0);
    (status, a.split_once("\r\n\r\n").map_or(String::new(), |(_, b)| b.to_owned()))
}

/// `v`'s shape (web's LocalSourceShapesTest): each object's keys and each value's JSON type, an array's by its first
/// element, a null matching any; the notes' and the script's own JSON, and a bot's files by path, by their kind alone.
fn shape(key: &str, v: &serde_json::Value) -> serde_json::Value {
    use serde_json::{Value, json};
    match v {
        Value::Null => json!("null"),
        _ if ["status", "templates", "vars", "entries", "files"].contains(&key) => {
            json!(if v.is_object() {
                "object"
            } else if v.is_array() {
                "array"
            } else {
                "other"
            })
        }
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), shape(k, v))).collect()),
        Value::Array(a) => Value::Array(a.first().map(|f| shape("", f)).into_iter().collect()),
        Value::Number(_) => json!("number"),
        Value::Bool(_) => json!("boolean"),
        Value::String(_) => json!("string"),
    }
}

/// The website's shape of `name` in the vectors both sides are held to.
fn website(name: &str) -> serde_json::Value {
    let text = include_str!("../../tests/vectors/local-source-shapes.json");
    shape("", &serde_json::from_str::<serde_json::Value>(text).unwrap()[name])
}

/// Each key of `ours` the website's `name` has, its value of the same shape, an object's keys again each the website's,
/// a null either side matching any.
fn within(name: &str, ours: &serde_json::Value) {
    fn under(at: &str, ours: &serde_json::Value, theirs: &serde_json::Value) {
        match (ours.as_object(), theirs.as_object()) {
            (Some(o), Some(t)) => {
                for (k, v) in o {
                    let w = t.get(k).unwrap_or_else(|| panic!("{at}: {k} is none of the website's: {ours}"));
                    under(&format!("{at}.{k}"), v, w);
                }
            }
            _ => assert!(
                ours == theirs || ours == "null" || theirs == "null",
                "{at}: ours {ours}, the website's {theirs}"
            ),
        }
    }
    under(name, &shape("", ours), &website(name));
}

#[test]
fn the_local_page_runs_a_bot_on_this_machine_and_answers_as_the_website_does() {
    use super::folder::ScriptsFolder;
    use super::local::Me;
    use super::page::{self, Page};
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};

    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let world = rt.block_on(stand_in(seen.clone()));
    let dir = std::env::temp_dir().join(format!("fastrsc-selfhosted-page-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("says.ts"),
        "export const scriptConfig: ScriptConfig = {};\nexport function onTick(): Action {\n    \
         return bot.inventory.length > 0 ? bot.packet.chat(\"here\") : idle();\n}\n",
    )
    .unwrap();
    let cfg = Config {
        folder: dir.clone(),
        session: "session".into(),
        user: "user".into(),
        realms: HashMap::from([("test".into(), crate::fleet::tests::realm())]),
        links: HashMap::from([(("test".into(), 1), format!("tcp://127.0.0.1:{world}"))]),
        sleep_words: None,
        link: Options::defaults("selfhosted-test"),
        compile: Arc::new(crate::serve::compile_in),
    };
    let engine = Engine::start(cfg, rt.handle().clone()).unwrap();
    let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = listener.local_addr().unwrap().port();
    let secret = fastrsc_cli::running::secret();
    let me = Me {
        user: "user".into(),
        characters: vec![("Wren".into(), "test".into(), 3, 32, None)],
        realms: vec![("test".into(), vec![1])],
    };
    let folder = Arc::new(ScriptsFolder::new(&dir));
    let p = Page { engine: engine.clone(), secret: secret.clone(), port, dir: None, folder, me };
    rt.spawn(page::serve(listener, Arc::new(p)));

    let host = format!("127.0.0.1:{port}");
    let own = format!("http://127.0.0.1:{port}");
    let bearer = format!("Bearer {secret}");
    let run = r#"{"character":"Wren","realm":"test","world":1,"script":"says.ts"}"#;
    let ask = |h: &[(&str, &str)]| call(port, "POST", "/bots/run", h, run).0;
    assert_eq!(ask(&[("Host", &host), ("Origin", &own), ("Authorization", "Bearer 00")]), 401, "a wrong secret");
    assert_eq!(ask(&[("Host", &host), ("Origin", "http://evil.example"), ("Authorization", &bearer)]), 403);
    assert_eq!(ask(&[("Host", "evil.example:80"), ("Origin", &own), ("Authorization", &bearer)]), 421);
    std::thread::sleep(TICK * 5);
    assert!(seen.lock().unwrap().opens.is_empty() && engine.list().is_empty(), "nothing ran");

    // Run on my machine: the lab's call of the control API, from the page's own origin.
    assert_eq!(ask(&[("Host", &host), ("Origin", &own), ("Authorization", &bearer)]), 200);
    until(&seen, "the bot's login and its commands", |s| s.opens.len() == 1 && s.commands >= 1);
    assert_eq!(seen.lock().unwrap().opens[0].0, "Wren");

    let get = |path: &str| {
        let (status, body) = call(port, "GET", path, &[("Host", &host), ("Authorization", &bearer)], "");
        assert_eq!(status, 200, "{path}: {body}");
        serde_json::from_str::<serde_json::Value>(&body).unwrap()
    };
    let mut hosted = get("/api/me/hosted");
    let bot = hosted["bots"][0].take();
    assert_eq!(
        (bot["character"].as_str(), bot["entry"].as_str(), bot["state"].as_str()),
        (Some("Wren"), Some("says.ts"), Some("running"))
    );
    assert_eq!(shape("", &bot), website("hostedBot"), "a bot of /api/me/hosted");
    hosted["bots"] = serde_json::json!([]);
    assert_eq!(shape("", &hosted), website("hosted"), "/api/me/hosted");
    let mut scripts = get("/api/me/scripts");
    let file = scripts["files"][0].take();
    assert_eq!(file["path"], "says.ts");
    assert_eq!(shape("", &file), website("scriptFile"), "a file of /api/me/scripts");
    scripts["files"] = serde_json::json!([]);
    assert_eq!(shape("", &scripts), website("scripts"), "/api/me/scripts");

    // The hub's events on the page's WebSocket: the list, each bot's status, then the bot watched, whole and as it goes.
    let events = rt.block_on(async {
        let mut q = format!("ws://127.0.0.1:{port}/api/live").into_client_request().unwrap();
        q.headers_mut().insert("origin", own.parse().unwrap());
        q.headers_mut().insert("sec-websocket-protocol", format!("fastrsc, {secret}").parse().unwrap());
        let stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let (mut ws, answer) = tokio_tungstenite::client_async(q, stream).await.unwrap();
        assert_eq!(answer.headers()["sec-websocket-protocol"], "fastrsc");
        ws.send(Message::text(r#"{"watch":"Wren"}"#)).await.unwrap();
        let mut events: Vec<(String, serde_json::Value)> = Vec::new();
        let end = tokio::time::Instant::now() + WAIT;
        while !(events.iter().any(|e| e.0 == "bot" && e.1["full"] == true)
            && events.iter().any(|e| e.0 == "bot" && e.1.get("cpu").is_some()))
        {
            let m = tokio::time::timeout_at(end, ws.next())
                .await
                .unwrap_or_else(|_| panic!("the events in time: {events:?}"))
                .unwrap()
                .unwrap();
            let v: serde_json::Value = serde_json::from_str(m.to_text().unwrap()).unwrap();
            events.push((v["event"].as_str().unwrap().to_owned(), v["data"].clone()));
        }
        events
    });
    assert_eq!(events[0].0, "hosted");
    assert_eq!(shape("", &events[0].1["bots"][0]), website("hostedBot"), "a hosted event's bot");
    for (event, data) in &events[1..] {
        within(event, data);
    }
    let status = events.iter().find(|e| e.0 == "botStatus").expect("a botStatus event");
    assert_eq!(status.1["name"], "Wren");
    let cpu = &events.iter().find(|e| e.1.get("cpu").is_some()).unwrap().1["cpu"];
    assert!(cpu["taken"].is_number() && cpu.get("bucket").is_none(), "its turn's CPU, no budget: {cpu}");

    engine.quit();
    std::fs::remove_dir_all(&dir).unwrap();
}
