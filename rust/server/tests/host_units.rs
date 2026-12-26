//! The host's parts that need no world, as the Java server's unit tests hold them: `InboxTest`, `HandoffTest`,
//! `ServerLogTest`, `MainTest` and `LiveCheckTest`.
#![cfg(feature = "host")]

use fastrsc_server::fault::{Fault, Kind};
use fastrsc_server::handoff::{Completion, Handoff, Pending};
use fastrsc_server::host::args::{self, BadArguments};
use fastrsc_server::host::data_root_manifest::{self, DataRootManifest};
use fastrsc_server::host::inbox::Inbox;
use fastrsc_server::host::live_check::{self, Failure};
use fastrsc_server::host::server_log::{self, ServerLog};
use fastrsc_server::not_built::Mode;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

static SCRATCH: AtomicU32 = AtomicU32::new(0);

fn scratch(name: &str) -> PathBuf {
    let n = SCRATCH.fetch_add(1, Ordering::SeqCst);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("units-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

fn write(root: &Path, path: &str, content: &str) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().expect("a parent")).expect("the directories");
    std::fs::write(file, content).expect("the file");
}

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

// ---- InboxTest: the order handed, the quiet adds that wait for the next one, and no wake lost. A wait is ended by
// an item, the stop the world thread hands it, where Java's is also ended by an interrupt.

#[test]
fn items_come_in_the_order_handed_quiet_or_not() {
    let inbox: Inbox<&str> = Inbox::new();
    inbox.add_quietly("a");
    inbox.add("b");
    inbox.add_quietly("c");
    assert_eq!("a", inbox.take());
    assert_eq!(Some("b"), inbox.poll());
    assert_eq!("c", inbox.take());
    assert_eq!(None, inbox.poll());
}

#[test]
fn a_quiet_add_comes_with_the_next_add() {
    let inbox: Arc<Inbox<&str>> = Arc::new(Inbox::new());
    let (taken, takes) = channel();
    let game = {
        let inbox = inbox.clone();
        std::thread::spawn(move || {
            loop {
                let item = inbox.take();
                if item == "stop" || taken.send(item).is_err() {
                    return;
                }
            }
        })
    };
    std::thread::sleep(Duration::from_millis(50));
    inbox.add_quietly("read");
    std::thread::sleep(Duration::from_millis(50));
    inbox.add("tick");
    let two = [takes.recv_timeout(Duration::from_secs(5)), takes.recv_timeout(Duration::from_secs(5))];
    assert_eq!([Ok("read"), Ok("tick")], two);
    inbox.add("stop");
    game.join().unwrap();
}

/// A quiet add then a waking one, 100,000 times, the game thread taking both each time and the producer waiting for
/// that: the waking add each time finds the game thread waiting or about to, the race a lost wake would lose.
#[test]
fn each_waking_add_wakes_a_waiting_game_thread() {
    let inbox: Arc<Inbox<u64>> = Arc::new(Inbox::new());
    let rounds = 100_000u64;
    let (took, takes) = channel();
    let game = {
        let inbox = inbox.clone();
        std::thread::spawn(move || {
            for i in 0..rounds {
                let (a, b) = (inbox.take(), inbox.take());
                assert_eq!((2 * i, 2 * i + 1), (a, b), "round {i}");
                took.send(()).unwrap();
            }
        })
    };
    for i in 0..rounds {
        inbox.add_quietly(2 * i);
        inbox.add(2 * i + 1);
        assert!(takes.recv_timeout(Duration::from_secs(10)).is_ok(), "round {i} never taken: a wake lost");
    }
    game.join().unwrap();
}

/// Four threads each hand 50,000 items, most quiet and each run of them ended by one that wakes, while the game
/// thread takes them: every item comes, each thread's in its order.
#[test]
fn no_wake_is_lost_and_each_threads_order_holds() {
    let inbox: Arc<Inbox<u64>> = Arc::new(Inbox::new());
    let (threads, each) = (4u64, 50_000u64);
    let producers: Vec<_> = (0..threads)
        .map(|id| {
            let inbox = inbox.clone();
            std::thread::spawn(move || {
                for i in 0..each {
                    let item = id << 32 | i;
                    if i % 7 == 6 || i == each - 1 {
                        inbox.add(item);
                    } else {
                        inbox.add_quietly(item);
                    }
                }
            })
        })
        .collect();
    let (done, finished) = channel();
    let taker = {
        let inbox = inbox.clone();
        std::thread::spawn(move || {
            let mut next = [0u64; 4];
            for _ in 0..threads * each {
                let item = inbox.take();
                let id = (item >> 32) as usize;
                assert_eq!(next[id], item & 0xffff_ffff, "thread {id}");
                next[id] += 1;
            }
            done.send(()).unwrap();
        })
    };
    assert!(finished.recv_timeout(Duration::from_secs(60)).is_ok(), "every item taken");
    taker.join().unwrap();
    for p in producers {
        p.join().unwrap();
    }
    assert_eq!(None, inbox.poll());
}

// ---- HandoffTest: the waiting handoff hands a finished work's value or failure to its completion as the queued
// one does, at once and in place; a not-built refusal is contained first, which in stop mode fails where it was
// asked.

struct World {
    mode: Mode,
    lines: Vec<String>,
    seen: Vec<Result<i32, Fault>>,
}

fn contain(w: &mut World, e: Fault, who: &str, action: &str) -> Result<(), Fault> {
    if w.mode == Mode::Stop {
        return Err(e);
    }
    w.lines.push(format!("NOT BUILT, contained: {action} of {who} failed: {}", e.message.unwrap_or_default()));
    Ok(())
}

fn world(mode: Mode) -> World {
    World { mode, lines: Vec::new(), seen: Vec::new() }
}

fn waited(mode: Mode, work: Pending<i32>) -> (Result<(), Fault>, World) {
    let mut w = world(mode);
    let h: Handoff<World> = Handoff::Waiting { contain };
    let asked = h.then(&mut w, work, |w, done| w.seen.push(done));
    (asked, w)
}

fn queued(work: Pending<i32>) -> World {
    let mut w = world(Mode::Stop);
    let inbox: Arc<Mutex<Vec<Completion<World>>>> = Arc::default();
    let to = inbox.clone();
    let h: Handoff<World> =
        Handoff::Queued { inbox: Arc::new(move |c| to.lock().unwrap().push(c)), workers: Arc::new(|work| work()) };
    h.then(&mut w, work, |w, done| w.seen.push(done)).unwrap();
    let completions: Vec<Completion<World>> = inbox.lock().unwrap().drain(..).collect();
    for c in completions {
        c(&mut w);
    }
    w
}

#[test]
fn a_failure_reaches_the_completion_as_it_does_live() {
    let failure =
        Fault::new(Kind::Runtime, "java.lang.IllegalStateException", Some("the store is out of reach".into()));
    let (asked, waited) = waited(Mode::Stop, Pending::done(Err(failure.clone())));
    assert_eq!(Ok(()), asked);
    let live = queued(Pending::done(Err(failure.clone())));
    assert_eq!(vec![Err(failure)], waited.seen);
    assert_eq!(live.seen, waited.seen);
}

#[test]
fn a_computation_that_fails_is_a_failed_work_not_a_failure_where_it_was_asked() {
    let h: Handoff<World> = Handoff::Waiting { contain };
    assert!(h.waits());
    let failure = Fault::illegal_argument("a login past its block's end");
    let thrown = failure.clone();
    let mut w = world(Mode::Stop);
    h.then(&mut w, h.compute(move || Err::<i32, Fault>(thrown)), |w, done| w.seen.push(done)).unwrap();
    h.then(&mut w, h.compute(|| Ok(7)), |w, done| w.seen.push(done)).unwrap();
    assert_eq!(vec![Err(failure), Ok(7)], w.seen);
}

#[test]
fn work_on_a_worker_comes_back_through_the_inbox() {
    let inbox: Arc<Inbox<Completion<World>>> = Arc::new(Inbox::new());
    let to = inbox.clone();
    let h: Handoff<World> = Handoff::Queued {
        inbox: Arc::new(move |c| to.add(c)),
        workers: Arc::new(|work| {
            std::thread::spawn(work);
        }),
    };
    assert!(!h.waits());
    let mut w = world(Mode::Stop);
    h.then(&mut w, h.compute(|| Ok(7)), |w, done| w.seen.push(done)).unwrap();
    assert!(w.seen.is_empty(), "nothing in place: the completion is the game thread's to run");
    inbox.take()(&mut w);
    assert_eq!(vec![Ok(7)], w.seen);
}

#[test]
fn a_not_built_refusal_stops_where_it_was_asked_or_is_contained_and_handed_over() {
    let gap = Fault::new(
        Kind::Unsupported,
        "java.lang.UnsupportedOperationException",
        Some("not built: the SQL pool's work".into()),
    );
    let (asked, stopped) = waited(Mode::Stop, Pending::done(Err(gap.clone())));
    assert_eq!(Err(gap.clone()), asked);
    assert!(stopped.seen.is_empty());
    let (asked, contained) = waited(Mode::Contain, Pending::done(Err(gap.clone())));
    assert_eq!(Ok(()), asked);
    assert_eq!(vec![Err(gap)], contained.seen);
    assert_eq!(
        vec!["NOT BUILT, contained: work off the game thread of the world failed: not built: the SQL pool's work"],
        contained.lines
    );
}

// ---- ServerLogTest: a world's log file written by a thread of its own: the lines in the calls' order with their
// instants, every one written by a stop, and a caller never held while the disk holds the writes, the lines past
// what the queue keeps dropped and counted.

#[test]
fn lines_keep_their_calls_order_and_a_stop_writes_every_one() {
    let dir = scratch("log");
    let log = Arc::new(ServerLog::open(&dir, "Test World").unwrap());
    let callers: Vec<_> = (0..3)
        .map(|caller| {
            let log = log.clone();
            std::thread::spawn(move || {
                for i in 0..2_000 {
                    log.line(&format!("caller {caller} line {i}"));
                }
            })
        })
        .collect();
    for c in callers {
        c.join().unwrap();
    }
    log.trace("java.lang.IllegalStateException: traced\n\tat a frame\n");
    log.close();
    let text = std::fs::read_to_string(dir.join("test_world.log")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let mut next = [0usize; 3];
    let mut last = String::new();
    let traced = lines.iter().position(|l| l.contains("traced")).expect("the trace");
    for (i, l) in lines[..traced].iter().enumerate() {
        let f: Vec<&str> = l.split(' ').collect();
        // An instant of nine fraction digits or none sorts as text only against its like: compare the seconds,
        // then the fraction as a number.
        let at = format!("{:0<30}", f[0].trim_end_matches('Z'));
        assert!(at >= last, "instants in the file's order at {i}: {at} after {last}");
        last = at;
        assert_eq!("INFO", f[1]);
        let caller: usize = f[3].parse().unwrap();
        assert_eq!(next[caller], f[5].parse::<usize>().unwrap(), "caller {caller}'s lines in its order");
        next[caller] += 1;
    }
    assert_eq!([2_000, 2_000, 2_000], next);
    assert_eq!("java.lang.IllegalStateException: traced", lines[traced], "the trace after every line before it");
    assert!(lines[traced + 1].trim().starts_with("at "), "{}", lines[traced + 1]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A disk that holds every write until it is released.
struct Stalled {
    gate: Arc<(Mutex<(bool, bool)>, Condvar)>,
    written: Arc<Mutex<Vec<u8>>>,
}

impl Write for Stalled {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let (state, moved) = &*self.gate;
        let mut s = state.lock().unwrap();
        s.1 = true;
        moved.notify_all();
        while !s.0 {
            s = moved.wait(s).unwrap();
        }
        self.written.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

type Gate = Arc<(Mutex<(bool, bool)>, Condvar)>;

fn stalled(name: &str, held: usize) -> (ServerLog, Gate, Arc<Mutex<Vec<u8>>>) {
    let gate: Gate = Arc::default();
    let written: Arc<Mutex<Vec<u8>>> = Arc::default();
    let sink = Stalled { gate: gate.clone(), written: written.clone() };
    // An instant as long as the clock's: the bound counts characters.
    let stamp = Box::new(|| server_log::instant(1_797_638_400, 123_456_789));
    let log = ServerLog::to(PathBuf::from(format!("{name}.log")), Box::new(sink), name, held, stamp, false).unwrap();
    (log, gate, written)
}

fn release(gate: &Gate) {
    gate.0.lock().unwrap().0 = true;
    gate.1.notify_all();
}

#[test]
fn a_caller_is_never_held_by_a_stalled_disk_and_the_lines_past_the_bound_are_dropped_and_counted() {
    let held = 1 << 16;
    let (log, gate, written) = stalled("Stalled", held);
    log.line("line 0");
    {
        let (state, moved) = &*gate;
        let (s, timeout) = moved.wait_timeout_while(state.lock().unwrap(), Duration::from_secs(10), |s| !s.1).unwrap();
        assert!(!timeout.timed_out() && s.1, "the writer at the disk");
    }
    // Each line is its instant, its level and its text: 40 characters or so, so this is about twice the bound.
    let calls = 2 * held / 40;
    let start = Instant::now();
    for i in 1..calls {
        log.line(&format!("line {i}"));
    }
    let ms = start.elapsed().as_millis();
    assert!(ms < 5_000, "the calls took {ms} ms with the disk stalled");
    release(&gate);
    log.drain();
    log.line("after");
    log.line("last");
    log.close();
    let text = String::from_utf8(written.lock().unwrap().clone()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let kept = lines.len() - 3;
    for (i, l) in lines[..kept].iter().enumerate() {
        assert!(l.ends_with(&format!(" INFO line {i}")), "a prefix of the calls, in order: {l}");
    }
    assert!(kept > calls / 3 && kept < calls, "{kept} of {calls} kept");
    let dropped = format!(" WARN the server log dropped {} lines while the disk held its writes", calls - kept);
    assert!(lines[kept].ends_with(&dropped), "{}", lines[kept]);
    assert!(lines[kept + 1].ends_with(" INFO after"), "the count just before the first line kept after the gap");
    assert!(lines[kept + 2].ends_with(" INFO last"));
}

#[test]
fn a_stop_writes_the_count_of_lines_dropped_at_the_end() {
    let (log, gate, written) = stalled("Stopped", 100);
    for l in ["one", "two", "three", "four"] {
        log.line(l);
    }
    release(&gate);
    log.close();
    let text = String::from_utf8(written.lock().unwrap().clone()).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(3, lines.len(), "{}", lines.join("|"));
    assert!(lines[0].ends_with(" INFO one") && lines[1].ends_with(" INFO two"), "{}", lines.join("|"));
    assert!(lines[2].ends_with(" WARN the server log dropped 2 lines while the disk held its writes"), "{}", lines[2]);
}

/// A disk that refuses every write as full until it is given room.
struct Full {
    room: Arc<std::sync::atomic::AtomicBool>,
    written: Arc<Mutex<Vec<u8>>>,
}

impl Write for Full {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if !self.room.load(Ordering::SeqCst) {
            return Err(std::io::Error::from_raw_os_error(28));
        }
        self.written.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// As Java's `PrintStream` swallows its `IOException`s: a full disk loses the lines written meanwhile, holds up no
/// caller and no stop, and the lines after it has room again are written.
#[test]
fn a_full_disk_loses_its_lines_and_holds_up_nothing() {
    let room = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let written: Arc<Mutex<Vec<u8>>> = Arc::default();
    let sink = Full { room: room.clone(), written: written.clone() };
    let stamp = Box::new(|| server_log::instant(1_797_638_400, 0));
    let log = ServerLog::to(PathBuf::from("Full.log"), Box::new(sink), "Full", 1 << 16, stamp, false).unwrap();
    let start = Instant::now();
    for i in 0..20_000 {
        log.line(&format!("lost {i}"));
    }
    log.drain();
    assert!(start.elapsed() < Duration::from_secs(5), "the calls took {:?} with the disk full", start.elapsed());
    room.store(true, Ordering::SeqCst);
    for i in 0..20_000 {
        log.line(&format!("kept {i}"));
    }
    log.close();
    let text = String::from_utf8(written.lock().unwrap().clone()).unwrap();
    assert!(
        text.ends_with(" INFO kept 19999\n"),
        "the lines after the disk has room again: {}",
        &text[text.len() - 80..]
    );
    assert!(text.contains(" INFO kept 0\n"));
}

// ---- MainTest: a live boot's overrides: files read as confs, then key=value arguments, the last to name a key
// winning.

#[test]
fn files_then_arguments_in_order() {
    let dir = scratch("args");
    let file = dir.join("live.conf");
    let conf = "store_host: localhost:5432\nstore_database: live\nserver_port: 43594\nserver_port: 1 # the first \
                line keeps it\n";
    std::fs::write(&file, conf).unwrap();
    let args: Vec<String> = ["--overrides", file.to_str().unwrap(), "server_port=43595", "world_number = 2"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let expected = map(&[
        ("store_host", "localhost:5432"),
        ("store_database", "live"),
        ("server_port", "43595"),
        ("world_number", "2"),
    ]);
    assert_eq!(Ok(expected), args::overrides(&args));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_argument_without_a_key_or_a_file_is_refused() {
    for bad in ["store_host", "=x", "--overrides"] {
        assert!(matches!(args::overrides(&[bad.to_string()]), Err(BadArguments::Refused(_))), "{bad}");
    }
}

// ---- LiveCheckTest: a live boot refuses a world with the test capability or `not_built=stop`, read from its confs
// and overrides, and one whose data root holds a login RSA pair that is public: the reference's committed pair, or
// OpenRSC's own key. The store's settings are not read: the store is not built.

/// A data root of a conf and a fresh login pair, which `openssl` makes: this port has no key tool.
fn live_root(name: &str) -> PathBuf {
    let root = scratch(name);
    write(&root, "connections.conf", "db_type: sqlite\n");
    write(&root, "live.conf", "game:\n\tgame_tick: 430\n\tserver_name: Live\n");
    let server = root.join("server.pem");
    let made = std::process::Command::new("openssl")
        .args(["genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:1024", "-out"])
        .arg(&server)
        .output()
        .expect("openssl makes the test's login pair");
    assert!(made.status.success(), "openssl genpkey: {}", String::from_utf8_lossy(&made.stderr));
    let public = std::process::Command::new("openssl")
        .args(["pkey", "-pubout", "-in"])
        .arg(&server)
        .arg("-out")
        .arg(root.join("client.pem"))
        .output()
        .expect("openssl writes the public half");
    assert!(public.status.success(), "openssl pkey: {}", String::from_utf8_lossy(&public.stderr));
    root
}

fn check(root: &Path, overrides: &[(&str, &str)]) -> Result<live_check::Checked, Failure> {
    live_check::check("world 1 (Live)", root, "live.conf", &map(overrides), true)
}

fn refused(root: &Path, overrides: &[(&str, &str)]) -> String {
    match check(root, overrides) {
        Err(Failure::Refused(message)) => message,
        Err(other) => panic!("{overrides:?}: not a refusal: {other:?}"),
        Ok(_) => panic!("{overrides:?}: passed"),
    }
}

#[test]
fn a_live_world_passes_and_contains() {
    let root = live_root("passes");
    let s = check(&root, &[]).unwrap();
    assert!(!s.settings.test_capability);
    assert_eq!(Mode::Contain, s.settings.not_built);
    assert_eq!(430, s.config.game.game_tick);
    assert_eq!(Mode::Contain, check(&root, &[("not_built", "contain")]).unwrap().settings.not_built);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_test_capability_is_refused_from_the_conf_or_an_override() {
    let root = live_root("capability");
    let r = refused(&root, &[("test_capability", "true")]);
    assert!(r.starts_with("world 1 (Live): ") && r.contains("test_capability"), "{r}");
    refused(&root, &[("test_capability", "true"), ("lockstep", "true"), ("boot_seed", "1")]);
    assert!(!check(&root, &[("test_capability", "false")]).unwrap().settings.test_capability);
    write(&root, "live.conf", "game:\n\tgame_tick: 430\n\tserver_name: Live\ngame:\n\ttest_capability: true\n");
    refused(&root, &[]);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn not_built_stop_is_refused() {
    let root = live_root("stop");
    assert!(refused(&root, &[("not_built", "stop")]).contains("not_built"));
    refused(&root, &[("not_built", "STOP")]);
    std::fs::remove_dir_all(&root).unwrap();
}

/// Each setting this server does not support is refused by its key, before any world boots.
#[test]
fn each_unsupported_setting_is_refused_by_name() {
    let root = live_root("unsupported");
    let cases: [(&[(&str, &str)], &str); 7] = [
        (&[("want_reset_event", "true")], "want_reset_event: true is unsupported"),
        (&[("want_experience_elixirs", "true")], "want_experience_elixirs: true is unsupported"),
        (&[("want_improved_pathfinding", "true")], "want_improved_pathfinding: true is unsupported"),
        (&[("skip_tutorial_gives_items", "true")], "skip_tutorial_gives_items: true is unsupported"),
        (
            &[("custom_sprites", "true"), ("form_fitting_chainmail", "true")],
            "form_fitting_chainmail: true with custom_sprites and without want_equipment_tab is unsupported",
        ),
        (
            &[("custom_sprites", "true")],
            "custom_sprites: true without want_custom_quests or want_openpk_points is unsupported",
        ),
        (&[("max_walking_speed", "2")], "max_walking_speed: 2 is unsupported"),
    ];
    for (overrides, expected) in cases {
        let r = refused(&root, overrides);
        assert!(r.starts_with(&format!("world 1 (Live): {expected}")), "{r}");
    }
    let passing: [&[(&str, &str)]; 4] = [
        &[
            ("custom_sprites", "true"),
            ("form_fitting_chainmail", "true"),
            ("want_equipment_tab", "true"),
            ("want_custom_quests", "true"),
        ],
        &[("custom_sprites", "true"), ("want_openpk_points", "true")],
        &[("form_fitting_chainmail", "true")],
        &[("max_walking_speed", "1"), ("want_reset_event", "false")],
    ];
    for overrides in passing {
        assert!(check(&root, overrides).is_ok(), "{overrides:?}");
    }
    std::fs::remove_dir_all(&root).unwrap();
}

/// The Discord bot is refused where upstream would start it: wanted, with a channel and its token file in the data
/// root.
#[test]
fn the_discord_bot_is_refused_with_its_token_file() {
    let root = live_root("discord");
    let bot = [("want_discord_bot", "true"), ("cross_chat_channel", "1")];
    assert!(check(&root, &bot).is_ok());
    write(&root, "Live.tok", "token");
    assert_eq!(
        "world 1 (Live): want_discord_bot: true with the token file Live.tok is unsupported: this server runs no \
         Discord bot",
        refused(&root, &bot)
    );
    assert!(check(&root, &[]).is_ok());
    std::fs::remove_dir_all(&root).unwrap();
}

/// Several at once are all named.
#[test]
fn every_unsupported_setting_of_a_conf_is_named() {
    let root = live_root("several");
    let r = refused(&root, &[("want_reset_event", "true"), ("max_walking_speed", "3")]);
    assert!(
        r.contains("want_reset_event: true is unsupported") && r.contains("max_walking_speed: 3 is unsupported"),
        "{r}"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_references_committed_pair_is_refused() {
    let root = live_root("devkeys");
    let keys = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../backbone/src/testFixtures/resources/fastrsc/server/login/dev-keys");
    for f in ["client.pem", "server.pem"] {
        std::fs::copy(keys.join(f), root.join(f)).unwrap_or_else(|e| panic!("{}: {e}", keys.join(f).display()));
    }
    let r = refused(&root, &[]);
    assert!(
        r.starts_with("world 1 (Live): the data root's login RSA pair is the reference's committed dev-keys"),
        "{r}"
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_data_root_without_a_pair_cannot_be_read() {
    let root = live_root("nopair");
    std::fs::remove_file(root.join("server.pem")).unwrap();
    assert!(matches!(check(&root, &[]), Err(Failure::Io(_))));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_setting_the_boot_refuses_is_refused_here_too() {
    let root = live_root("lockstep");
    assert!(matches!(check(&root, &[("lockstep", "true")]), Err(Failure::Config(_))));
    std::fs::remove_dir_all(&root).unwrap();
}

/// A world on its deployment's store names none of its own (Settings.java:217-219).
#[test]
fn a_world_on_its_deployments_store_names_none() {
    let root = live_root("hostedstore");
    for o in [&[("store_host", "localhost:5432")][..], &[("store_database", "live")], &[("store_scratch", "true")]] {
        assert_eq!(
            Some(Failure::Config(
                "a world on its deployment's store names no store_host, store_database or store_scratch".to_string()
            )),
            check(&root, o).err(),
            "{o:?}"
        );
    }
    assert!(check(&root, &[("store_host", " "), ("store_scratch", "false")]).is_ok(), "blank and false name none");
    std::fs::remove_dir_all(&root).unwrap();
}

/// A sleep word list the boot would refuse is refused before any world boots (LiveCheck.java:50).
#[test]
fn a_sleep_word_list_the_boot_refuses_is_refused_here_too() {
    let root = live_root("sleepwords");
    match check(&root, &[("sleepword_words", "words.list")]) {
        Err(Failure::Config(m)) => assert!(m.contains("words.list"), "{m}"),
        other => panic!("not refused as a setting: {:?}", other.err()),
    }
    write(&root, "words.list", "apple\n");
    assert!(check(&root, &[("sleepword_words", "words.list")]).is_ok());
    std::fs::remove_dir_all(&root).unwrap();
}

/// Worlds whose endpoints share a WebSocket port are refused where they differ in what the port is opened with; on
/// ports of their own, or agreeing, they pass.
#[test]
fn worlds_sharing_a_websocket_port_agree_on_how_it_is_opened() {
    let root = live_root("sharedport");
    let endpoint = |name: &'static str, port: &'static str, more: &[(&'static str, &'static str)]| {
        let mut o =
            vec![("fastrsc_websocket", "true"), ("fastrsc_websocket_port", port), ("fastrsc_websocket_name", name)];
        o.extend_from_slice(more);
        check(&root, &o).expect("a world that passes alone")
    };
    let radium =
        || ("world 1 (Radium)".to_string(), endpoint("radium", "43490", &[("ws_origins", "https://a.example")]));
    let agrees = endpoint("kimchi", "43490", &[("ws_origins", "https://a.example")]);
    assert_eq!(Ok(()), live_check::shared_ports(&[radium(), ("world 1001 (Kimchi)".to_string(), agrees)]));
    let elsewhere = endpoint("kimchi", "43491", &[("ws_origins", "https://b.example")]);
    assert_eq!(Ok(()), live_check::shared_ports(&[radium(), ("world 1001 (Kimchi)".to_string(), elsewhere)]));
    for (key, value) in
        [("ws_origins", "https://b.example"), ("trusted_proxies", "10.0.0.0/8"), ("ssl_server_cert_path", "kimchi.pem")]
    {
        let more = if key == "ws_origins" {
            vec![(key, value)]
        } else {
            vec![("ws_origins", "https://a.example"), (key, value)]
        };
        let differs = endpoint("kimchi", "43490", &more);
        match live_check::shared_ports(&[radium(), ("world 1001 (Kimchi)".to_string(), differs)]) {
            Err(Failure::Refused(m)) => assert!(
                m.starts_with("world 1001 (Kimchi) and world 1 (Radium) share the WebSocket port 43490")
                    && m.contains(key),
                "{key}: {m}"
            ),
            other => panic!("{key}: not refused: {other:?}"),
        }
    }
    std::fs::remove_dir_all(&root).unwrap();
}

/// A manifest of the data root's pair, `connections.conf` and two files under `conf/`, from the corpora's reference.
fn manifest(root: &Path, source: &str) {
    write(root, "conf/server/defs/NpcDefs.json", "[]");
    write(root, "conf/server/defs/ItemDefs.json", "[]");
    let mut files = BTreeMap::new();
    for f in [
        "client.pem",
        "server.pem",
        "connections.conf",
        "conf/server/defs/NpcDefs.json",
        "conf/server/defs/ItemDefs.json",
    ] {
        files.insert(f.to_string(), data_root_manifest::sha256_of(&root.join(f)).unwrap());
    }
    let text = DataRootManifest::new(source, data_root_manifest::JAR, files).unwrap().text();
    write(root, data_root_manifest::FILE, &text);
}

fn root_refused(root: &Path) -> String {
    match live_check::data_root(root) {
        Err(Failure::Refused(message)) => message,
        other => panic!("not a refusal: {other:?}"),
    }
}

/// A deliberate deviation (design §2, D-data-root-manifest): each file that differs is named, in path order.
#[test]
fn a_data_root_that_differs_from_its_manifest_is_refused_naming_each_file() {
    let root = live_root("differs");
    manifest(&root, data_root_manifest::SOURCE);
    assert_eq!(Ok(()), live_check::data_root(&root));
    write(&root, "conf/server/defs/NpcDefs.json", "[{}]");
    std::fs::remove_file(root.join("connections.conf")).unwrap();
    write(&root, "conf/server/data/sleepwords/sleep_word.png", "png");
    assert_eq!(
        format!(
            "{}: the data root differs from its manifest: not listed conf/server/data/sleepwords/sleep_word.png, \
             changed conf/server/defs/NpcDefs.json, missing connections.conf; assemble it again with \
             fastrsc.server.DataRootTool (docs/deploy.md)",
            root.display()
        ),
        root_refused(&root)
    );
    std::fs::remove_dir_all(&root).unwrap();
}

/// A deliberate deviation (design §2, D-data-root-manifest): past twenty, the rest are counted.
#[test]
fn a_long_list_of_differences_is_cut_at_twenty() {
    let root = live_root("long");
    manifest(&root, data_root_manifest::SOURCE);
    for i in 0..25u8 {
        write(&root, &format!("conf/server/extra{}.txt", (b'a' + i) as char), "x");
    }
    let r = root_refused(&root);
    assert!(r.contains("not listed conf/server/extrat.txt, and 5 more;"), "{r}");
    assert!(!r.contains("extrau"), "{r}");
    std::fs::remove_dir_all(&root).unwrap();
}

/// The files at the top of the data root that the manifest does not list change in place, and are not checked: the
/// IP files an operator edits, the word files staff rewrite, a conf, a world on its own's logs.
#[test]
fn the_files_the_deployment_edits_in_place_are_not_checked() {
    let root = live_root("inplace");
    manifest(&root, data_root_manifest::SOURCE);
    for f in ["ipbans.txt", "ipmutes.txt", "badwords.txt", "goodwords.txt", "alertwords.txt"] {
        write(&root, f, "edited\n");
    }
    write(&root, "live.conf", "game:\n\tgame_tick: 640\n");
    write(&root, "logs/Live.log", "line\n");
    assert_eq!(Ok(()), live_check::data_root(&root));
    std::fs::remove_dir_all(&root).unwrap();
}

/// A deliberate deviation (design §2, D-data-root-manifest): no manifest, or one from another reference, is refused.
#[test]
fn a_data_root_without_a_manifest_or_from_another_reference_is_refused() {
    let root = live_root("nomanifest");
    let shown = root.display().to_string();
    assert_eq!(
        format!(
            "{shown}: no fastrsc-data-root.manifest; assemble the data root with fastrsc.server.DataRootTool \
             (docs/deploy.md)"
        ),
        root_refused(&root)
    );
    manifest(&root, "e3d94fbab0c90092b13daf38c1268b3af65339c0");
    let other = root_refused(&root);
    assert!(
        other.starts_with(&format!(
            "{shown}: the data root is the reference's at e3d94fbab0c90092b13daf38c1268b3af65339c0"
        )),
        "{other}"
    );
    let bad = format!(
        "source\t{}\njar\t{}\nfile\tabc\tconnections.conf\n",
        data_root_manifest::SOURCE,
        data_root_manifest::JAR
    );
    write(&root, data_root_manifest::FILE, &bad);
    assert_eq!(format!("{shown}: fastrsc-data-root.manifest line 3: not a SHA-256: abc"), root_refused(&root));
    std::fs::remove_dir_all(&root).unwrap();
}
