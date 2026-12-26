//! The crash reports, the inbound log and their tools against the Java server's own, run live from its jar
//! (`tests/vectors/OpsVectors.java`): each side writes the same reports and the same records, the rings come out
//! byte for byte the same, the segments decompress to the same records, and each tool prints the same text as the
//! other on what either side wrote.

use fastrsc_server::fault::Fault;
use fastrsc_server::host::crash_reports::{self, CrashReports, Thrown};
use fastrsc_server::host::inbound_log_writer::{self, InboundLogWriter};
use fastrsc_server::host::{crash_tool, inbound_tool};
use fastrsc_server::ops::inbound_log::{self, InboundLog, InboundWriter};
use fastrsc_server::ops::inbound_records::{self, Rec};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

/// Whether a missing input skips its test: `FASTRSC_PUBLIC=true`, for a checkout without the build's outputs.
fn public_mode() -> bool {
    std::env::var("FASTRSC_PUBLIC").is_ok_and(|v| v == "true")
}

/// The Java server's jar: `FASTRSC_SERVER_JAR`, else `:server:fatJar`'s in this checkout. Missing, the test fails,
/// or is skipped (none) in the public mode.
fn server_jar() -> Option<PathBuf> {
    let path = std::env::var("FASTRSC_SERVER_JAR").map_or_else(
        |_| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/build/libs/fastrsc-server.jar")),
        PathBuf::from,
    );
    if path.is_file() {
        return Some(path);
    }
    let what =
        format!("no server jar at {} (:server:fatJar builds it, FASTRSC_SERVER_JAR names another)", path.display());
    if public_mode() {
        eprintln!("skipped: {what}");
        return None;
    }
    panic!("{what}; FASTRSC_PUBLIC=true skips the tests that need it");
}

/// The JDK's launcher: `FASTRSC_JAVA`, else `JAVA_HOME`'s, else the path's.
fn java() -> PathBuf {
    if let Ok(named) = std::env::var("FASTRSC_JAVA") {
        return PathBuf::from(named);
    }
    match std::env::var("JAVA_HOME") {
        Ok(home) => Path::new(&home).join("bin/java"),
        Err(_) => PathBuf::from("java"),
    }
}

/// `OpsVectors.java` run with `args`: its standard output.
fn ops_vectors(jar: &Path, args: &[&str]) -> String {
    let vectors = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/OpsVectors.java");
    let out = Command::new(java())
        .arg("-cp")
        .arg(jar)
        .arg(vectors)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("{} cannot be run: {e}", java().display()));
    assert!(out.status.success(), "OpsVectors {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).expect("UTF-8")
}

/// A directory of the test's own, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ops-tools-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

type Run = fn(&[String], &mut dyn Write) -> Result<i32, String>;

/// Each set of arguments run through Rust's tool, as `OpsVectors.tool` prints Java's.
fn rust_tool(run: Run, sets: &[Vec<String>]) -> String {
    let mut out = Vec::new();
    for args in sets {
        let status = run(args, &mut out).unwrap_or_else(|e| panic!("{args:?}: {e}"));
        writeln!(out, "-- exit {status} --").unwrap();
    }
    String::from_utf8(out).unwrap()
}

fn java_tool(jar: &Path, class: &str, sets: &[Vec<String>], at: &Path) -> String {
    let file = at.join(format!("{class}.args"));
    let lines: Vec<String> = sets.iter().map(|a| a.join("\t")).collect();
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    ops_vectors(jar, &["tool", class, file.to_str().unwrap()])
}

/// The two outputs equal line by line; the lines compared.
fn same(what: &str, java: &str, rust: &str) -> usize {
    let (j, r): (Vec<&str>, Vec<&str>) = (java.lines().collect(), rust.lines().collect());
    for (i, (a, b)) in j.iter().zip(&r).enumerate() {
        assert_eq!(b, a, "{what}: line {} (Rust's, then Java's)", i + 1);
    }
    assert_eq!(r.len(), j.len(), "{what}: the lines' count");
    j.len()
}

fn s(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

#[test]
fn crash_reports_and_their_tool_read_alike() {
    let Some(jar) = server_jar() else { return };
    let root = scratch("crash");
    let (java_dir, rust_dir, empty) = (root.join("java"), root.join("rust"), root.join("empty"));
    std::fs::create_dir_all(&empty).unwrap();
    ops_vectors(&jar, &["crash", java_dir.to_str().unwrap()]);
    let now = Arc::new(std::sync::atomic::AtomicI64::new(1_700_000_000_000));
    let clock = now.clone();
    let r = CrashReports::new(
        &rust_dir,
        1 << 20,
        "kimchi 1",
        "coleslaw",
        Arc::new(|_: &str| {}),
        Box::new(move || clock.load(std::sync::atomic::Ordering::SeqCst)),
    );
    r.write("fail-fast", "a bug", None, 42, "the state\n", "the packets\n").expect("written");
    now.fetch_add(61_234, std::sync::atomic::Ordering::SeqCst);
    let boom = Thrown::fault(&Fault::illegal_state("boom"));
    r.write("tick-exception", "an exception in the server tick", Some(&boom), 7, "world kimchi\n", "")
        .expect("written");
    now.fetch_add(60_001, std::sync::atomic::Ordering::SeqCst);
    let threads: Box<dyn FnOnce() -> String> = Box::new(|| "{\"threads\": []}".to_string());
    r.write_now("carriers-stalled", "the shards have not run for 6 s", vec![("threads.json", threads)])
        .expect("written");

    let names = |d: &Path| -> Vec<String> {
        crash_reports::list(d)
            .unwrap()
            .iter()
            .map(|b| b.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    };
    assert_eq!(names(&rust_dir), names(&java_dir), "the reports' names");
    assert_eq!(names(&rust_dir).len(), 3);
    let mut compared = 0;
    for name in names(&java_dir) {
        let read = |d: &Path, f: &str| std::fs::read_to_string(d.join(&name).join(f)).ok();
        let (j, r) = (read(&java_dir, "crash.txt").unwrap(), read(&rust_dir, "crash.txt").unwrap());
        // kind, why, world, realm, tick and time; jar, java and the trace are each server's own.
        let head = |t: &str| t.lines().take(6).map(str::to_string).collect::<Vec<_>>();
        assert_eq!(head(&r), head(&j), "{name}'s crash.txt");
        compared += 6;
        for f in ["state.txt", "inbound.txt", "threads.json"] {
            assert_eq!(read(&rust_dir, f), read(&java_dir, f), "{name}'s {f}");
            compared += 1;
        }
    }

    let mut lines = 0;
    for dir in [&java_dir, &rust_dir] {
        let d = dir.to_str().unwrap();
        let first = dir.join(&names(dir)[0]);
        let sets = vec![
            s(&["list", d]),
            s(&["show", d, "last"]),
            s(&["show", first.to_str().unwrap()]),
            s(&["show", dir.join("nothing").to_str().unwrap()]),
            s(&["show", empty.to_str().unwrap(), "last"]),
            s(&["list", root.join("absent").to_str().unwrap()]),
            s(&["list"]),
            vec![],
        ];
        let java = java_tool(&jar, "CrashTool", &sets, &root);
        let rust = rust_tool(crash_tool::run, &sets);
        lines += same(&format!("CrashTool on {d}"), &java, &rust);
    }
    eprintln!("crash reports: {compared} files and lines of the reports, {lines} lines of the tools' output compared");
    std::fs::remove_dir_all(&root).unwrap();
}

/// `OpsVectors.sequence`.
fn sequence(log: &mut InboundLog) {
    let wall = 1_700_000_000_000i64;
    log.player(1, wall, 1, 42, "bob", 0);
    log.player(1, wall, 2, 43, "Alice Two", 12);
    log.player(1, wall, 3, 44, "Zo\u{eb} the longest name of them all", 5);
    for i in 0..400i64 {
        let tick = 1 + i / 10;
        let at = wall + i * 600 + i % 3;
        let who = i % 4;
        let index = who as i32 + 1;
        let id = if who == 3 { 99 } else { 42 + who };
        let opcode = ((i * 37) % 256) as i32;
        let mut flags = 0;
        if i % 17 == 0 {
            flags |= inbound_log::WITHHELD;
        }
        if i % 23 == 0 {
            flags |= inbound_log::WITHHELD | inbound_log::MALFORMED;
        }
        if i % 29 == 0 {
            flags |= inbound_log::WITHHELD | inbound_log::IGNORED;
        }
        if i % 13 == 0 {
            flags |= inbound_log::DUEL_DECLINABLE;
        }
        if i % 31 == 0 {
            flags |= inbound_log::MAP;
        }
        let n = if i == 200 { 6_000 } else { (i * 7) % 40 };
        let payload: Vec<u8> = (0..n).map(|k| (i * 31 + k * 7) as u8).collect();
        log.packet(tick, at, index, id, opcode, flags, &payload, n);
        if i % 50 == 25 {
            log.session(tick, at, index, id, i % 100 == 25, i);
        }
        if i % 10 == 9 {
            log.tick_end(at);
        }
    }
}

/// Writers of two worlds sharing a directory each prune only their own segments: another world's, and one of a
/// world whose name starts with this one's, are kept, however old.
#[test]
fn writers_sharing_a_directory_prune_only_their_own_segments() {
    let dir = scratch("inbound-shared");
    let old = |name: &str| {
        let p = dir.join(format!("{name}-20200101-000000-000{}", inbound_log_writer::SUFFIX));
        std::fs::write(&p, vec![0u8; 3 << 20]).unwrap();
        p
    };
    let (theirs, longer, mine) = (old("kimchi-1001"), old("radium-1-2"), old("radium-1"));
    let header = inbound_records::segment(1, 0, "radium-1", "radium");
    let writer = InboundLogWriter::new(&dir, 4 << 20, "radium-1", 8, header, Arc::new(|_: &str| {})).unwrap();
    let mut log = InboundLog::new(2048, Some(writer.clone() as Arc<dyn InboundWriter>));
    sequence(&mut log);
    log.close();
    assert!(!mine.exists(), "its own oldest segment pruned to the cap");
    assert!(theirs.exists(), "another world's segment kept");
    assert!(longer.exists(), "the segment of a world whose name starts with this one's kept");
    assert!(writer.segment_path().is_some_and(|p| p.exists()), "its current segment kept");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Every record of the segments in `dir`, in order.
fn records(dir: &Path) -> Vec<Rec> {
    let mut out = Vec::new();
    for s in inbound_log_writer::segments(dir).unwrap() {
        let mut input = zstd::stream::read::Decoder::new(std::fs::File::open(&s).unwrap()).unwrap();
        inbound_records::read(&mut input, &mut |r| out.push(r)).unwrap();
    }
    out
}

#[test]
fn inbound_logs_and_their_tool_read_alike() {
    let Some(jar) = server_jar() else { return };
    let root = scratch("inbound");
    let (java_dir, rust_dir) = (root.join("java"), root.join("rust"));
    let java_ring = root.join("java.ring");
    ops_vectors(&jar, &["inbound", java_dir.to_str().unwrap(), java_ring.to_str().unwrap()]);
    let header = inbound_records::segment(
        1001,
        inbound_records::BANK_NOTES | inbound_records::EQUIPMENT_TAB,
        "kimchi-1001",
        "kimchi",
    );
    let writer = InboundLogWriter::new(&rust_dir, 64 << 20, "kimchi-1001", 8, header, Arc::new(|_: &str| {})).unwrap();
    let mut log = InboundLog::new(2048, Some(writer.clone() as Arc<dyn InboundWriter>));
    sequence(&mut log);
    log.close();
    let java_bytes = std::fs::read(&java_ring).unwrap();
    assert_eq!(log.ring_bytes(), java_bytes, "the ring's bytes");
    let (java_records, rust_records) = (records(&java_dir), records(&rust_dir));
    assert_eq!(rust_records.len(), java_records.len(), "the segments' records");
    for (i, (r, j)) in rust_records.iter().zip(&java_records).enumerate() {
        assert_eq!(r, j, "record {i}");
    }

    let mut lines = 0;
    let mut outputs = Vec::new();
    for dir in [&java_dir, &rust_dir] {
        let d = dir.to_str().unwrap();
        let segment = inbound_log_writer::segments(dir).unwrap().remove(0);
        let sets = vec![
            s(&[d]),
            s(&[d, "--player", "bob"]),
            s(&[d, "--player", "#43", "--opcode", "74"]),
            s(&[d, "--ticks", "5-9"]),
            s(&[d, "--ticks", "12"]),
            s(&[d, "--from", "2023-11-14T22:13:21Z", "--to", "2023-11-14T22:14:00.500Z"]),
            s(&[d, "--limit", "7"]),
            s(&[d, "--world", "1001", "--player", "ALICE TWO"]),
            s(&[d, "--world", "7"]),
            s(&[segment.to_str().unwrap(), "--player", "#99"]),
            s(&[d, "--limit", "x"]),
            s(&[d, "--ticks"]),
            vec![],
        ];
        let java = java_tool(&jar, "InboundTool", &sets, &root);
        let rust = rust_tool(inbound_tool::run, &sets);
        lines += same(&format!("InboundTool on {d}"), &java, &rust);
        outputs.push(java.replace(d, "<dir>"));
    }
    lines += same("InboundTool on Java's segments and on Rust's", &outputs[0], &outputs[1]);
    eprintln!(
        "inbound log: {} ring bytes and {} records equal; {lines} lines of the tools' output compared",
        java_bytes.len(),
        java_records.len()
    );
    std::fs::remove_dir_all(&root).unwrap();
}
