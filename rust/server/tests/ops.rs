//! The metrics and the Discord webhooks against the Java server's own classes: tests/vectors/MetricsVectors.java
//! wrote metrics.txt and tests/vectors/DiscordVectors.java wrote discord.txt from them, and each line here is made
//! again by the same calls and compared. The process's own metrics, which stand where the JVM's do, are left out of
//! the comparison; the endpoint that serves them is driven over HTTP.

mod support;

use fastrsc_server::host::discord_webhooks::{self, DiscordWebhooks};
use fastrsc_server::host::metrics_endpoint::{self, MetricsEndpoint};
use fastrsc_server::ops::exposition::Exposition;
use fastrsc_server::ops::histogram::Histogram;
use fastrsc_server::ops::metrics::Source;
use fastrsc_server::ops::ops_event::{EventSink, OpsEvent};
use fastrsc_server::ops::world_metrics::{self, LinkTotals, Saved, WorldMetrics};
use fastrsc_server::protocol::client_profile::Family;
use fastrsc_world::config::server_config::Discord;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

const METRICS: &str = include_str!("vectors/metrics.txt");
const DISCORD: &str = include_str!("vectors/discord.txt");

const TICKS: [i64; 11] =
    [0, 1, 5_000_000, 5_000_001, 10_000_000, 430_000_000, 640_000_000, 640_000_001, 5_000_000_000, 9_000_000_000, -3];

fn values() -> Vec<f64> {
    vec![
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1e15,
        1e15 - 1.0,
        -1e15,
        -1e15 + 1.0,
        0.1,
        -0.0,
        1e-7,
        1e-300,
        i64::MAX as f64,
        i64::MIN as f64,
        123456789.123,
        2.5,
        -2.5,
        1e21,
        1e7 + 0.5,
        f64::from_bits(1),
        f64::MAX,
        100.0 / 3.0,
        0.001,
        1e-3 * 3.0,
        4.35,
        9007199254740993.0,
        1e16,
        12345678.9,
        1e6,
        1e-5,
    ]
}

fn text(lines: &mut Vec<String>, x: &Exposition) {
    lines.extend(x.text().lines().map(str::to_string));
}

#[test]
fn metrics() {
    let mut lines = Vec::new();
    let a = Arc::new(WorldMetrics::new(1, "cabbage", "Cabbage \"one\"\\ \n line"));
    let b = Arc::new(WorldMetrics::new(2, "cabbage", "Two"));
    let c = Arc::new(WorldMetrics::new(-3, "uran\"ium\n", "\u{dc}n\u{ef}c\u{f8}d\u{e9} \u{2713} \u{1f600}"));
    for (i, nanos) in TICKS.iter().enumerate() {
        a.tick(*nanos, i as i32);
    }
    a.late();
    a.late();
    a.late();
    a.skipped(5);
    a.skipped(i64::MAX - 5);
    a.joined(Family::Custom);
    a.joined(Family::Custom);
    a.joined(Family::R235);
    a.left(Family::R235);
    a.left(Family::R38);
    a.joined(Family::R177);
    a.login_answered(0, true);
    a.login_answered(0, true);
    a.login_answered(64, true);
    a.login_answered(3, false);
    a.login_answered(3, false);
    a.login_answered(255, false);
    a.login_answered(256, false);
    a.login_answered(-1, false);
    a.login_answered(7, false);
    a.login_answered(0x10A, false);
    a.login_queue(4);
    a.saved(1_000_000, Saved::Written);
    a.saved(2_000_000, Saved::Written);
    a.saved(30_000_000_000, Saved::Unreachable);
    a.saved(30_000_000_001, Saved::Unreachable);
    a.saved(0, Saved::SessionLost);
    a.saved(2_500_000_000, Saved::Failed);
    a.saves_waiting(2);
    a.saves_failing(1);
    a.not_built_contained();
    a.not_built_contained();
    a.unreachable_contained();
    a.plugin_exception();
    a.plugin_exception();
    a.plugin_exception();
    a.engine_exception();
    a.connections(Box::new(|| [3, 4]));
    a.bot_links(Box::new(|| {
        Some(LinkTotals {
            links: 2,
            channels: 5,
            channels_max: 3,
            opens_in_flight: 1,
            queue_peak_max: 1 << 40,
            writing_nanos_max: 1_500_000_000,
            since_write_nanos_max: 0,
            read_bytes: i64::MAX,
            written_bytes: 12345,
        })
    }));
    a.audit(Box::new(|| [10, 2048, 1]));
    b.tick(1_000_000, 7);
    b.bot_links(Box::new(|| None));
    b.audit(Box::new(|| [i64::MAX, -1, 0]));
    c.tick(3_000_000_000, i32::MIN);
    c.connections(Box::new(|| [i32::MAX, -1]));
    c.saves_waiting(-7);
    a.register();
    b.register();
    c.register();

    lines.push("== worlds".to_string());
    let mut worlds = Exposition::new();
    a.write(&mut worlds);
    b.write(&mut worlds);
    c.write(&mut worlds);
    world_metrics::write_realms(&mut worlds);
    text(&mut lines, &worlds);
    lines.push("== reads".to_string());
    lines.push(format!("online {} {} {}", a.online(), b.online(), c.online()));
    lines.push(format!("ticks {} late {} skipped {}", a.ticks(), a.late_count(), a.skipped_count()));
    lines.push(format!(
        "logins {} refusals {} {} {} {}",
        a.logins_accepted(),
        a.refusals(3),
        a.refusals(255),
        a.refusals(-1),
        a.refusals(10)
    ));
    for (s, name) in Saved::VALUES.iter().zip(["WRITTEN", "UNREACHABLE", "SESSION_LOST", "FAILED"]) {
        lines.push(format!("saved {name} {}", a.saved_count(*s)));
    }
    lines.push(format!(
        "contained {} {} {} {}",
        a.not_built_count(),
        a.unreachable_count(),
        a.plugin_exceptions(),
        a.engine_exceptions()
    ));
    // The endpoint serves what is registered, then the process's own figures.
    let scraped = metrics_endpoint::scrape();
    assert!(scraped.contains("fastrsc_world_info{world=\"-3\""), "{scraped}");
    assert!(scraped.contains("\nfastrsc_realm_players_online{realm=\"cabbage\"} 17\n"), "{scraped}");
    a.deregister();
    b.deregister();
    c.deregister();

    lines.push("== values".to_string());
    let mut x = Exposition::new();
    for (i, v) in values().into_iter().enumerate() {
        let at = i.to_string();
        x.gauge("odd_values", "Values that are no whole number below 10^15.", &["at", &at], v);
    }
    x.counter(
        "odd_labels",
        "Help with \"quotes\" and \\ back\nslash.",
        &["k", "a\\b\"c\nd\re\tf \u{2713} \u{1f600}", "empty", ""],
        1.0,
    );
    x.counter("odd_labels", "Help ignored.", &[], 2.0);
    x.gauge("odd_values", "Help ignored, as is the type.", &["at", "again"], 3.0);
    x.histogram("given", "A histogram from counts.", &["w", "1"], &[0.1, 1.0, 2.5], &[1, 0, 3, 2], 7.25);
    x.histogram("given", "A histogram from counts.", &[], &[], &[4], f64::NAN);
    let h = Histogram::new(&[0.001, 0.5, 1.0, 1e-10]);
    for nanos in [0, 1_000_000, 1_000_001, -5, 2_000_000_000, 500_000_000] {
        h.record(nanos);
    }
    h.write(&mut x, "recorded_seconds", "A histogram recorded.", &["a", "b"]);
    lines.push(format!("count {}", h.count()));
    text(&mut lines, &x);
    support::same("metrics", METRICS, &lines);
}

/// The request, its status line and headers, then its body.
fn exchange(port: u16, request: &str) -> (String, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).expect("the endpoint");
    s.write_all(request.as_bytes()).expect("the request");
    let mut answer = String::new();
    s.read_to_string(&mut answer).expect("the answer");
    let (head, body) = answer.split_once("\r\n\r\n").expect("a head");
    (head.to_string(), body.to_string())
}

#[test]
fn endpoint() {
    let addresses = [
        ("off", Ok(None)),
        (" OfF ", Ok(None)),
        ("9460", Ok(Some(("127.0.0.1".to_string(), 9460)))),
        ("0.0.0.0:9460", Ok(Some(("0.0.0.0".to_string(), 9460)))),
        ("[::1]:9461", Ok(Some(("::1".to_string(), 9461)))),
        (":9462", Ok(Some(("127.0.0.1".to_string(), 9462)))),
        (
            "x",
            Err("java.lang.IllegalArgumentException: the metrics endpoint listens at host:port, a port, or off; not x"
                .to_string()),
        ),
        ("70000", Err("java.lang.IllegalArgumentException: port out of range:70000".to_string())),
    ];
    for (listen, expected) in addresses {
        assert_eq!(metrics_endpoint::address(listen), expected, "{listen}");
    }
    assert!(MetricsEndpoint::start("off").expect("off").is_none());
    // The allocator's heap under the JVM's names, as the daemon's jemalloc hands it over.
    fastrsc_server::host::allocations::heap_by(|| {
        Some(fastrsc_server::host::allocations::Heap { used: 5, committed: 8 })
    });
    // Content's regions, as the daemon hands content's count over.
    fastrsc_server::host::allocations::regions_by(|| fastrsc_server::host::allocations::Regions { kept: 3, freed: 41 });
    let endpoint = MetricsEndpoint::start("127.0.0.1:0").expect("the endpoint").expect("listening");
    let port = endpoint.port();
    let (head, body) = exchange(port, "GET /metrics HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
    assert!(head.contains("\r\nContent-Type: text/plain; version=0.0.4; charset=utf-8\r\n"), "{head}");
    assert!(head.contains(&format!("\r\nContent-Length: {}\r\n", body.len())), "{head}");
    for family in [
        "process_cpu_seconds_total",
        "process_open_fds",
        "process_max_fds",
        "process_virtual_memory_bytes",
        "process_resident_memory_bytes",
        "jvm_threads_current",
        "process_start_time_seconds",
        "process_uptime_seconds",
    ] {
        assert!(body.contains(&format!("\n{family} ")), "{family} in {body}");
    }
    for sample in [
        "jvm_memory_used_bytes{area=\"heap\"} 5\n",
        "jvm_memory_committed_bytes{area=\"heap\"} 8\n",
        "jvm_memory_max_bytes{area=\"heap\"} -1\n",
        "# TYPE fastrsc_content_regions_kept_total counter\nfastrsc_content_regions_kept_total 3\n",
        "# TYPE fastrsc_content_regions_freed_total counter\nfastrsc_content_regions_freed_total 41\n",
    ] {
        assert!(body.contains(sample), "{sample} in {body}");
    }
    let (head, body) = exchange(port, "HEAD /metrics?x=1 HTTP/1.1\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 200 OK\r\n") && body.is_empty(), "{head}");
    let (head, _) = exchange(port, "POST /metrics HTTP/1.1\r\nContent-Length: 0\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 405 "), "{head}");
    let (head, _) = exchange(port, "GET /metricsx HTTP/1.1\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 404 "), "{head}");
    endpoint.close();
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err(), "closed");
}

const AT: i64 = 1_767_225_600_000;
const PATHS: [&str; 7] = ["/staff", "/monitoring", "/naughty", "/general", "/auction", "/report", "/down"];

fn at(seconds: i64) -> i64 {
    AT + seconds * 1000
}

enum Step {
    Clock(i64),
    Event(OpsEvent),
}

/// `Arrays.toString` of `n` stack elements as `trace(n, width)` makes them.
fn trace(n: usize, width: usize) -> String {
    let elements: Vec<String> =
        (0..n).map(|i| format!("fastrsc.c{}{i}.m{i}(F{i}.java:{})", "x".repeat(width), i * 7)).collect();
    format!("[{}]", elements.join(", "))
}

fn s(v: &str) -> String {
    v.to_string()
}

fn staff_action(seconds: i64, group: i32, player: &str, text: String) -> Step {
    Step::Event(OpsEvent::StaffAction { at: at(seconds), world: s("W"), group, player: s(player), text })
}

fn failure(seconds: i64, error: &str, trace: String) -> Step {
    Step::Event(OpsEvent::Failure { at: at(seconds), world: s("W"), error: s(error), trace })
}

#[allow(clippy::too_many_arguments)]
fn filtered(seconds: i64, x: i32, y: i32, context: &str, typed: &str, sent: &str, problems: &[&str]) -> Step {
    Step::Event(OpsEvent::FilteredMessage {
        at: at(seconds),
        world: s("W"),
        player: s("Bob"),
        x,
        y,
        context: s(context),
        typed: s(typed),
        sent: s(sent),
        problems: problems.iter().map(|p| s(p)).collect(),
    })
}

fn steps() -> Vec<Step> {
    let mut out = vec![Step::Event(OpsEvent::StaffCommand {
        at: at(0),
        world: s("World \"1\""),
        group: 0,
        player: s("Admin Guy"),
        x: 120,
        y: 648,
        command: s("::give \"x\" \\ 1\n2\t3\u{1}\u{1f}\u{8}\u{c}\r \u{e9} \u{1f600} \u{7f}"),
    })];
    for group in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, -1] {
        out.push(Step::Event(OpsEvent::StaffCommand {
            at: at(i64::from(group) + 2),
            world: s("W"),
            group,
            player: format!("P{group}"),
            x: group,
            y: -group,
            command: format!("::g {group}"),
        }));
    }
    out.push(staff_action(20, 2, "Mod", s("banned a, b, c")));
    let accounts: Vec<String> = (0..400).map(|i| format!("account{i}")).collect();
    out.push(staff_action(21, 3, "P", accounts.join(", ")));
    out.push(staff_action(22, 3, "P", "x".repeat(4000)));
    out.push(staff_action(0, 2, "P", format!("{}\u{1f600}{}", "a".repeat(1866), "b".repeat(100))));
    out.push(staff_action(0, 2, "P", format!("{}, {}", "a".repeat(1864), "b".repeat(100))));
    out.push(staff_action(0, 2, "P", format!("{}, {}", "a".repeat(1865), "b".repeat(100))));
    out.push(staff_action(0, 2, "P", format!(", {}", "b".repeat(3000))));
    out.push(staff_action(0, 2, "P", "c".repeat(1867)));
    out.push(staff_action(0, 2, "P", "c".repeat(1868)));
    out.push(staff_action(0, 2, &"Q".repeat(1900), s("short, text")));
    out.push(failure(30, "java.lang.RuntimeException: a \"quoted\" \\ failure\nline", trace(2, 0)));
    out.push(failure(31, "java.lang.RuntimeException: long", trace(60, 10)));
    out.push(failure(32, "java.lang.IllegalStateException", trace(0, 0)));
    out.push(failure(33, "java.lang.Error: \u{e9}", format!("[c{}\u{1f600}.m(F.java:1)]", "y".repeat(1497))));
    out.push(Step::Clock(1_000_000));
    out.push(Step::Event(OpsEvent::ServerBehind {
        at: at(40),
        world: s("W"),
        line: s("dropped: within the hour of the start"),
    }));
    out.push(Step::Clock(3_600_000));
    out.push(Step::Event(OpsEvent::ServerBehind {
        at: at(41),
        world: s("World \"1\""),
        line: s("Tick 5 took 900 ms \"slow\"\nsecond line"),
    }));
    out.push(Step::Clock(7_199_999));
    out.push(Step::Event(OpsEvent::Monitoring { at: at(42), world: s("W"), text: s("dropped: within the hour") }));
    out.push(Step::Clock(7_200_000));
    out.push(Step::Event(OpsEvent::Monitoring {
        at: at(43),
        world: s("W"),
        text: s("Profiling information requested by **x** for world **W**:\n\n\"a\"\t1"),
    }));
    out.push(Step::Clock(7_200_001));
    out.push(Step::Event(OpsEvent::ServerBehind { at: at(44), world: s("W"), line: s("dropped") }));
    out.push(Step::Event(OpsEvent::CrossChat { at: at(50), world: s("W"), text: s("[InGame] Bob: hello") }));
    out.push(filtered(60, 100, 200, "public chat", "flagged text", "flagged text", &["badword: x", "leet \"1337\""]));
    out.push(filtered(
        61,
        100,
        200,
        "public chat",
        "you are a \"bad\" word",
        "you are a ***** word",
        &["badword: bad"],
    ));
    out.push(filtered(62, 1, 2, "private messages to Alice", "bad", "***", &["badword: bad"]));
    out.push(filtered(63, 1, 2, "global chat", "bad\nline", "***\nline", &[]));
    out.push(filtered(
        64,
        1,
        2,
        "clan chat",
        "x",
        "Cabbage",
        &["error filtering string: java.lang.StringIndexOutOfBoundsException"],
    ));
    for (seconds, context, typed, words) in [
        (70, "public chat", "alert1 and alert2", vec![s("alert1"), s("alert2")]),
        (71, "clan chat", "alert1", vec![s("alert1")]),
        (72, "private messages to Carol", "alert1", vec![s("alert1")]),
    ] {
        out.push(Step::Event(OpsEvent::AlertWords {
            at: at(seconds),
            world: s("W"),
            player: s("Bob"),
            x: 5,
            y: 6,
            context: s(context),
            typed: s(typed),
            words,
        }));
    }
    for (seconds, context, typed) in
        [(80, "public chat", "hi \"all\""), (81, "global chat", "hi"), (82, "private messages to Dan", "hi")]
    {
        out.push(Step::Event(OpsEvent::BabyModeFiltered {
            at: at(seconds),
            world: s("W"),
            player: s("Newbie"),
            x: 7,
            y: 8,
            context: s(context),
            typed: s(typed),
        }));
    }
    for (seconds, list, word, added) in
        [(90, "goodword", "nice", true), (91, "badword", "b\"a\"d", false), (92, "alertword", "alert", true)]
    {
        out.push(Step::Event(OpsEvent::FilterWordChanged {
            at: at(seconds),
            world: s("W"),
            player: s("Mod"),
            list: s(list),
            word: s(word),
            added,
        }));
    }
    for (seconds, on) in [(93, true), (94, false)] {
        out.push(Step::Event(OpsEvent::SpaceFilteringChanged { at: at(seconds), world: s("W"), player: s("Mod"), on }));
    }
    for (seconds, threshold) in [(95, 5), (96, 0), (97, -1)] {
        out.push(Step::Event(OpsEvent::BabyModeChanged {
            at: at(seconds),
            world: s("W"),
            player: s("Mod"),
            threshold,
        }));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn conf(
    base: &str,
    auction: bool,
    staff: bool,
    monitoring: bool,
    report: bool,
    naughty: bool,
    general: bool,
    bot: bool,
    downtime: bool,
) -> Discord {
    Discord {
        discord_auction_webhook_url: format!("{base}/auction"),
        discord_staff_commands_webhook_url: format!("{base}/staff"),
        discord_monitoring_webhook_url: format!("{base}/monitoring"),
        discord_report_abuse_webhook_url: format!("{base}/report"),
        discord_naughty_words_webhook_url: format!("{base}/naughty"),
        discord_general_webhook_url: format!("{base}/general"),
        cross_chat_channel: 5,
        want_discord_auction_updates: auction,
        want_discord_staff_commands: staff,
        want_discord_monitoring_updates: monitoring,
        want_discord_report_abuse_updates: report,
        want_discord_naughty_words_updates: naughty,
        want_discord_general_logging: general,
        want_discord_bot: bot,
        monitor_ip: s("localhost"),
        discord_downtime_report_webhook_url: format!("{base}/down"),
        want_discord_downtime_reports: downtime,
        ..Discord::default()
    }
}

type Posted = Arc<Mutex<Vec<(String, String)>>>;

/// An HTTP server of the test's own: each POST's path and body kept, in the order they came, and answered 204.
fn server() -> (u16, Posted) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the test's server");
    let port = listener.local_addr().expect("its address").port();
    let posted: Posted = Arc::default();
    let keep = posted.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            let head_end = loop {
                if let Some(at) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                    break at + 4;
                }
                let n = stream.read(&mut buf).expect("a request");
                assert!(n > 0, "a whole request");
                got.extend_from_slice(&buf[..n]);
            };
            let head = String::from_utf8_lossy(&got[..head_end]).to_string();
            let path = head.split(' ').nth(1).expect("a path").to_string();
            let length: usize = head
                .lines()
                .find_map(|l| l.strip_prefix("Content-Length: "))
                .and_then(|v| v.trim().parse().ok())
                .expect("a length");
            while got.len() < head_end + length {
                let n = stream.read(&mut buf).expect("a body");
                assert!(n > 0, "a whole body");
                got.extend_from_slice(&buf[..n]);
            }
            let body = String::from_utf8(got[head_end..head_end + length].to_vec()).expect("UTF-8");
            keep.lock().unwrap().push((path, body));
            let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\n\r\n");
        }
    });
    (port, posted)
}

fn written(lines: &mut Vec<String>, log: &Mutex<Vec<String>>, posted: &Posted) {
    for line in log.lock().unwrap().iter() {
        lines.push(format!("log {line}"));
    }
    let posted = posted.lock().unwrap();
    for path in PATHS {
        for (p, body) in posted.iter() {
            if p == path {
                lines.push(format!("post {p} {body}"));
            }
        }
    }
}

fn logger() -> (Arc<Mutex<Vec<String>>>, discord_webhooks::Log) {
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let keep = log.clone();
    (log, Arc::new(move |line: &str| keep.lock().unwrap().push(line.to_string())))
}

fn run(lines: &mut Vec<String>, posted: &Posted, name: &str, conf: &Discord, steps: &[&Step]) {
    lines.push(format!("== {name} wanted={}", discord_webhooks::wanted(conf)));
    posted.lock().unwrap().clear();
    let (log, logs) = logger();
    let clock = Arc::new(AtomicI64::new(0));
    let reads = clock.clone();
    let sink = DiscordWebhooks::with_clock(
        conf,
        "Vectors",
        Path::new("no-such-data-root"),
        logs,
        Box::new(move || reads.load(Ordering::SeqCst)),
        fastrsc_server::calendar::Zone::default(),
    )
    .expect("the sink");
    for step in steps {
        match step {
            Step::Clock(t) => clock.store(*t, Ordering::SeqCst),
            Step::Event(e) => sink.accept(e.clone()),
        }
    }
    sink.close();
    written(lines, &log, posted);
}

#[test]
fn discord() {
    let (port, posted) = server();
    let base = format!("http://127.0.0.1:{port}");
    let mut lines = vec![format!(
        "wanted {}",
        discord_webhooks::wanted(&conf(&base, false, false, false, false, false, false, false, false))
    )];
    for i in 0..8 {
        let f: Vec<bool> = (0..8).map(|j| i == j).collect();
        let c = conf(&base, f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7]);
        lines.push(format!("wanted {i} {}", discord_webhooks::wanted(&c)));
    }
    let steps = steps();
    let all: Vec<&Step> = steps.iter().collect();
    let confs = [
        ("all", conf(&base, true, true, true, true, true, true, true, true)),
        ("staff", conf(&base, false, true, false, false, false, false, false, false)),
        ("monitoring", conf(&base, false, false, true, false, false, false, false, false)),
        ("naughty", conf(&base, false, false, false, false, true, false, false, false)),
        ("general", conf(&base, false, false, false, false, false, true, false, false)),
        ("none", conf(&base, false, false, false, false, false, false, false, false)),
    ];
    for (name, c) in &confs {
        run(&mut lines, &posted, name, c, &all);
    }
    let bad = Discord {
        discord_general_webhook_url: format!("{base}/general"),
        want_discord_staff_commands: true,
        want_discord_general_logging: true,
        monitor_ip: s("localhost"),
        ..Discord::default()
    };
    run(&mut lines, &posted, "no url", &bad, &all[..1]);
    lines.push(s("== website"));
    posted.lock().unwrap().clear();
    let (log, logs) = logger();
    // `staff_commands`' conf, with the stamps in UTC as the generator's.
    let website = DiscordWebhooks::with_clock(
        &discord_webhooks::staff_commands_only(&format!("{base}/staff")),
        "Website",
        Path::new("no-such-data-root"),
        logs,
        Box::new(|| 0),
        fastrsc_server::calendar::Zone::default(),
    )
    .expect("the website's sink");
    for step in [&steps[0], &steps[12]] {
        if let Step::Event(e) = step {
            website.accept(e.clone());
        }
    }
    website.close();
    written(&mut lines, &log, &posted);
    support::same("discord", DISCORD, &lines);
}

#[test]
fn discord_bot_refused() {
    let dir = std::env::temp_dir().join(format!("fastrsc-discord-bot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a data root");
    std::fs::write(dir.join("Bot.tok"), "token").expect("the token file");
    let c = Discord { want_discord_bot: true, ..Discord::default() };
    let refused = DiscordWebhooks::new(&c, "Bot", &dir, Arc::new(|_: &str| {})).err();
    std::fs::remove_dir_all(&dir).expect("the data root removed");
    assert_eq!(
        refused.as_deref(),
        Some("want_discord_bot: true with the token file Bot.tok is unsupported: this server runs no Discord bot")
    );
}
