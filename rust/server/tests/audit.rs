//! The audit log and its reader against the Java server's own `AuditLog` and `AuditTool`: tests/vectors/
//! AuditVectors.java ran tests/vectors/audit.script into audit.txt, which the Rust log writes again line by line; and,
//! at test time, the Java classes in the server's jar (`FASTRSC_SERVER_JAR`, run by `FASTRSC_JAVA`) write the runs of
//! tests/vectors/audit-runs.script as the Rust log does, and read the directories each wrote as the Rust tool does,
//! byte for byte.

mod support;

use fastrsc_server::audit::audit_log::{self, AuditLog};
use fastrsc_server::host::audit_tool;
use fastrsc_server::host::audit_writer::{self, AuditWriter};
use fastrsc_server::model::Player;
use fastrsc_server::model::player::Item;
use fastrsc_server::persist::Handover;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

const VECTORS: &str = include_str!("vectors/audit.txt");
const SCRIPT: &str = include_str!("vectors/audit.script");
const RUNS: &str = include_str!("vectors/audit-runs.script");
const GENERATOR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/AuditVectors.java");
const RUNS_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/vectors/audit-runs.script");

/// 2026-12-24T09:00:00Z.
const HOUR_9: i64 = 1_798_102_800_000;
const HOUR_MS: i64 = 3_600_000;
const JAVA_HEADER: [u8; 10] = [0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];

type Said = Arc<Mutex<Vec<String>>>;

fn say(said: &Said, line: String) {
    said.lock().unwrap().push(line);
}

/// A directory of this test's own under the target's, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("audit-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn jar() -> PathBuf {
    let path = std::env::var("FASTRSC_SERVER_JAR").map_or_else(
        |_| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/build/libs/fastrsc-server.jar")),
        PathBuf::from,
    );
    assert!(
        path.is_file(),
        "no server jar at {} (:server:fatJar builds it, FASTRSC_SERVER_JAR names another)",
        path.display()
    );
    path
}

fn java() -> PathBuf {
    if let Ok(named) = std::env::var("FASTRSC_JAVA") {
        return PathBuf::from(named);
    }
    std::env::var("JAVA_HOME").map_or_else(|_| PathBuf::from("java"), |home| Path::new(&home).join("bin/java"))
}

/// Java run on `args`, its standard output; a failure fails the test.
fn run_java(args: &[&str]) -> Vec<u8> {
    let out = Command::new(java())
        .arg("--enable-final-field-mutation=ALL-UNNAMED")
        .arg("-cp")
        .arg(jar())
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("java ({}) does not run: {e}", java().display()));
    assert!(out.status.success(), "java {args:?}: {}\n{}", out.status, String::from_utf8_lossy(&out.stderr));
    out.stdout
}

/// A script's argument: `\s` a space, `\t`, `\n`, `\r` and `\\` as in Java, `\x{hex}` a code point, `\e` alone empty.
fn arg(s: &str) -> String {
    if s == "\\e" {
        return String::new();
    }
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next().unwrap() {
            's' => out.push(' '),
            't' => out.push('\t'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            '\\' => out.push('\\'),
            'x' => {
                let hex: String = chars.by_ref().skip(1).take_while(|c| *c != '}').collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).unwrap()).unwrap());
            }
            other => panic!("no escape \\{other} in {s}"),
        }
    }
    out
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

/// A script run on the Rust log, as AuditVectors.java runs one on Java's.
struct Script {
    dir: PathBuf,
    said: Said,
    clock: Arc<AtomicI64>,
    pass: i64,
    players: HashMap<String, Player>,
    kept: HashMap<String, Vec<u8>>,
    log: Option<(AuditLog, Arc<AuditWriter>)>,
}

impl Script {
    /// What the script printed.
    fn run(dir: &Path, script: &str) -> Vec<String> {
        let mut s = Script {
            dir: dir.to_path_buf(),
            said: Arc::new(Mutex::new(Vec::new())),
            clock: Arc::new(AtomicI64::new(0)),
            pass: 0,
            players: HashMap::new(),
            kept: HashMap::new(),
            log: None,
        };
        for line in script.lines() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let a: Vec<String> = line.split(' ').map(arg).collect();
            s.op(&a);
        }
        s.said.lock().unwrap().clone()
    }

    fn op(&mut self, a: &[String]) {
        let int = |s: &str| s.parse::<i32>().unwrap();
        let long = |s: &str| s.parse::<i64>().unwrap();
        let bit = |s: &str| s == "1";
        let container = |s: &str| s.as_bytes()[0];
        match a[0].as_str() {
            "boot" => {
                let (said, steps, clock) = (self.said.clone(), self.said.clone(), self.clock.clone());
                let w = AuditWriter::start(
                    &self.dir,
                    &a[1],
                    &a[2],
                    Box::new(move |s: &str| say(&said, s.to_string())),
                    audit_writer::HELD,
                    Box::new(move || clock.load(Ordering::SeqCst)),
                );
                w.set_slice(0);
                w.set_step(Box::new(move |s: &str| say(&steps, format!("step {s}"))));
                self.log = Some((AuditLog::open(w.file(), int(&a[3]), bit(&a[4])), w));
            }
            "clock" => self.clock.store(long(&a[1]), Ordering::SeqCst),
            "pass" => self.pass = long(&a[1]),
            "player" => {
                let mut p = Player::new(a[3].clone(), 0, 18, 14);
                p.set_database_id(long(&a[2]));
                self.players.insert(a[1].clone(), p);
            }
            "inv" => {
                let item = Item::new(int(&a[2]), int(&a[3]), bit(&a[4]), false);
                self.players.get_mut(&a[1]).unwrap().inventory.push(item);
            }
            "equip" => {
                let item = Item::new(int(&a[3]), int(&a[4]), bit(&a[5]), true);
                self.players.get_mut(&a[1]).unwrap().equipment[a[2].parse::<usize>().unwrap()] = Some(item);
            }
            "bank" => {
                let item = Item::new(int(&a[2]), int(&a[3]), bit(&a[4]), false);
                self.players.get_mut(&a[1]).unwrap().bank.push(item);
            }
            "sum" => {
                let s = audit_log::sum(&self.players[&a[1]]);
                say(&self.said, format!("sum {} {s:x} {s}", a[1]));
            }
            "side" => {
                let (log, _) = self.log.as_mut().unwrap();
                let p = &self.players[&a[1]];
                log.side(
                    p,
                    self.pass,
                    container(&a[2]),
                    int(&a[3]),
                    bit(&a[4]),
                    long(&a[5]),
                    a[6].clone(),
                    long(&a[7]),
                );
            }
            "moved" => {
                let (log, _) = self.log.as_mut().unwrap();
                log.moved(&self.players[&a[1]], self.pass, container(&a[2]), int(&a[3]), bit(&a[4]), long(&a[5]));
            }
            "scope" => self.log.as_mut().unwrap().0.scope = (a[1] != "-").then(|| Cow::Owned(a[1].clone())),
            "running" => self.log.as_mut().unwrap().0.running = (a[1] != "-").then(|| Cow::Owned(a[1].clone())),
            "text" => {
                let mut columns = a[3].clone();
                for (k, p) in &self.players {
                    columns = columns.replace(&format!("{{sum:{k}}}"), &format!("{:x}", audit_log::sum(p)));
                }
                self.log.as_mut().unwrap().0.text(container(&a[1]), long(&a[2]), columns);
            }
            "flagged" => {
                let h = Handover {
                    pass: long(&a[2]),
                    pair: long(&a[3]),
                    giver: long(&a[4]),
                    taker: long(&a[5]),
                    item: int(&a[6]),
                    noted: bit(&a[7]),
                    amount: long(&a[8]),
                    cause: a[9].clone(),
                    time_ms: 0,
                };
                let (log, _) = self.log.as_mut().unwrap();
                log.flagged(&self.players[&a[1]], &h, long(&a[10]));
            }
            "flush" => {
                let (log, w) = self.log.as_mut().unwrap();
                let seq = log.flush();
                w.barrier().await_written(seq);
                say(&self.said, format!("flush {seq}"));
            }
            "close" => self.log.as_mut().unwrap().0.close(),
            "halt" => self.log.as_mut().unwrap().0.halt(),
            "die" => {
                let (mut log, w) = self.log.take().unwrap();
                let seq = log.flush();
                w.barrier().await_written(seq);
            }
            "compress" => {
                let w = &self.log.as_ref().unwrap().1;
                w.set_slice(a[1].parse().unwrap());
                w.compress_slice();
                w.set_slice(0);
            }
            "keep" => {
                self.kept.insert(a[1].clone(), std::fs::read(self.dir.join(&a[1])).unwrap());
            }
            "putback" => std::fs::write(self.dir.join(&a[1]), &self.kept[&a[1]]).unwrap(),
            "held" => {
                let file = self.dir.join(&a[1]);
                say(&self.said, format!("held {} {}", a[1], held(&audit_writer::gz(&file), &file)));
            }
            "breakgz" => break_gz(&self.dir.join(&a[1]), &a[2]),
            other => panic!("no operation {other}"),
        }
    }
}

/// The members of `gz` and the bytes of `file` they hold, as AuditVectors.java prints them.
fn held(gz: &Path, file: &Path) -> String {
    let members: String = audit_writer::members(gz).unwrap().iter().map(|(crc, len)| format!("{crc}:{len},")).collect();
    format!("members={members} held={}", audit_writer::held(gz, file).unwrap())
}

/// The first member of the `.gz` appended again, broken as `mode` says, or bytes no member starts with.
fn break_gz(gz: &Path, mode: &str) {
    let b = std::fs::read(gz).unwrap();
    let m = &b[..audit_writer::member(&b, 0, b.len()).end];
    let mut add = Vec::new();
    match mode {
        "cut" => add.extend_from_slice(&m[..m.len() / 2]),
        "again" => {
            add.extend_from_slice(&m[..m.len() / 2]);
            add.extend_from_slice(m);
        }
        "trailer" => add.extend_from_slice(&m[..m.len() - 4]),
        "junk" => add.extend_from_slice(b"junk\n"),
        other => panic!("no mode {other}"),
    }
    let mut all = b.clone();
    all.extend_from_slice(&add);
    std::fs::write(gz, all).unwrap();
}

fn lines(b: &[u8], out: &mut Vec<String>) {
    let mut start = 0;
    for (i, &c) in b.iter().enumerate() {
        if c == b'\n' {
            out.push(format!("  {}", latin1(&b[start..i])));
            start = i + 1;
        }
    }
    if start < b.len() {
        out.push(format!("  unterminated {}", latin1(&b[start..])));
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> =
        std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// Every file in `dir` by name: a plain one's lines, a compressed one's members.
fn files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for name in names(dir) {
        let b = std::fs::read(dir.join(&name)).unwrap();
        if !name.ends_with(".gz") {
            out.push(format!("file {name} {}", b.len()));
            lines(&b, &mut out);
            continue;
        }
        out.push(format!("file {name}"));
        let mut at = 0;
        while at < b.len() {
            let m = audit_writer::member(&b, at, b.len());
            let header: String = b[at..b.len().min(at + 10)].iter().map(|c| format!("{c:02x}")).collect();
            out.push(format!(
                "member {header} {} {}",
                m.why.as_deref().unwrap_or("whole"),
                m.data.as_ref().map_or(-1, |d| d.len() as i64)
            ));
            if let Some(data) = &m.data {
                lines(data, &mut out);
            }
            if m.why.is_some() {
                break;
            }
            at = m.end;
        }
    }
    out
}

fn grid() -> Vec<String> {
    let mut out = Vec::new();
    for c in [b'I', b'B', b'E', b'Z', 0] {
        for item in [0, 1, 2, 10, 546, 1000, 8191, 65535, i32::MAX, -1, i32::MIN] {
            for noted in [false, true] {
                out.push(format!("weight {c} {item} {} {}", u8::from(noted), audit_log::weight(c, item, noted)));
            }
        }
    }
    out
}

#[test]
fn the_log_writes_the_lines_and_files_javas_writes() {
    let dir = scratch("format");
    let mut out = grid();
    out.push("--- script".to_string());
    out.extend(Script::run(&dir, SCRIPT));
    out.push("--- files".to_string());
    out.extend(files(&dir));
    support::same("audit", VECTORS, &out);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Java's `AuditLog.held` and `members` of each (`.gz`, hour's file) pair, as `held` prints them.
fn java_held(pairs: &[(PathBuf, PathBuf)]) -> Vec<String> {
    let commands: String =
        pairs.iter().map(|(gz, file)| format!("held\t{}\t{}\n", gz.display(), file.display())).collect();
    let frames = batch(&commands);
    frames.into_iter().map(|(status, bytes)| format!("{status} {}", String::from_utf8(bytes).unwrap())).collect()
}

/// AuditVectors.java's batch of `commands`: each command's status and bytes.
fn batch(commands: &str) -> Vec<(String, Vec<u8>)> {
    static BATCHES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = scratch(&format!("batch-{}", BATCHES.fetch_add(1, Ordering::SeqCst)));
    let file = dir.join("commands.tsv");
    std::fs::write(&file, commands).unwrap();
    let out = run_java(&[GENERATOR, "batch", file.to_str().unwrap()]);
    std::fs::remove_dir_all(&dir).unwrap();
    let mut frames = Vec::new();
    let mut at = 0;
    while at < out.len() {
        let end = at + out[at..].iter().position(|&c| c == b'\n').unwrap();
        let head = std::str::from_utf8(&out[at..end]).unwrap();
        let parts: Vec<&str> = head.split(' ').collect();
        assert_eq!((parts[0], parts[1]), ("===", frames.len().to_string().as_str()), "a frame's head: {head}");
        let n: usize = parts[3].parse().unwrap();
        frames.push((parts[2].to_string(), out[end + 1..end + 1 + n].to_vec()));
        at = end + 1 + n;
    }
    frames
}

/// A writer on `dir` at the clock's time, its slices left to the test, its steps said into `steps`.
fn writer(dir: &Path, clock: &Arc<AtomicI64>, steps: &Said) -> (AuditLog, Arc<AuditWriter>) {
    let (c, s) = (clock.clone(), steps.clone());
    let w = AuditWriter::start(
        dir,
        "w",
        "w",
        Box::new(|line: &str| panic!("the log failed: {line}")),
        audit_writer::HELD,
        Box::new(move || c.load(Ordering::SeqCst)),
    );
    w.set_slice(0);
    w.set_step(Box::new(move |step: &str| say(&s, step.to_string())));
    (AuditLog::open(w.file(), 1, true), w)
}

fn flushed(log: &mut AuditLog, w: &Arc<AuditWriter>) {
    let seq = log.flush();
    w.barrier().await_written(seq);
}

fn compressed(w: &Arc<AuditWriter>) {
    w.set_slice(1 << 30);
    w.compress_slice();
    w.set_slice(0);
}

fn inflated(gz: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    flate2::read::MultiGzDecoder::new(gz).read_to_end(&mut out).unwrap();
    out
}

/// The members' headers, Java's each, and that they are whole and end the file.
fn headers_are_javas(gz: &[u8], members: usize) {
    let mut at = 0;
    for i in 0..members {
        assert_eq!(gz[at..at + 10], JAVA_HEADER, "member {i}'s header");
        let m = audit_writer::member(gz, at, gz.len());
        assert_eq!(m.why, None, "member {i}");
        at = m.end;
    }
    assert_eq!(at, gz.len());
}

#[test]
fn a_past_hour_is_compressed_whole_and_a_death_after_its_rename_is_held() {
    let dir = scratch("rotation");
    let clock = Arc::new(AtomicI64::new(HOUR_9 + 1000));
    let steps: Said = Arc::new(Mutex::new(Vec::new()));
    let (mut log, w) = writer(&dir, &clock, &steps);
    for i in 0..3000 {
        log.text(b'T', i, format!("{i}\tline of the hour 09\t{}", "x".repeat(i as usize % 97)));
        if i % 500 == 0 {
            flushed(&mut log, &w);
        }
    }
    flushed(&mut log, &w);
    let nine = dir.join("w-20261224-09.audit");
    let ten = dir.join("w-20261224-10.audit");
    let hour = std::fs::read(&nine).unwrap();
    assert!(hour.len() > 3 << 16, "{} bytes, more than three reads", hour.len());
    // A .gz.tmp a death left is written anew.
    std::fs::write(dir.join("w-20261224-09.audit.gz.tmp"), b"left by a death").unwrap();
    clock.store(HOUR_9 + HOUR_MS + 5, Ordering::SeqCst);
    log.text(b'T', 0, "the hour 10");
    flushed(&mut log, &w);
    assert!(nine.exists() && ten.exists());
    compressed(&w);
    let slices = hour.len().div_ceil(1 << 16);
    let mut want = vec!["slice"; slices];
    want.extend(["tmp written", "moved", "directory forced", "source deleted"]);
    assert_eq!(*steps.lock().unwrap(), want);
    assert_eq!(names(&dir), ["w-20261224-09.audit.gz", "w-20261224-10.audit"]);
    let gz = std::fs::read(audit_writer::gz(&nine)).unwrap();
    headers_are_javas(&gz, 1);
    assert_eq!(inflated(&gz), hour);
    assert_eq!(audit_writer::member(&gz, 0, gz.len()).data.unwrap(), hour);

    // A death between the rename and the delete: the hour's file back beside its .gz, all of it held.
    std::fs::write(&nine, &hour).unwrap();
    let gz_path = audit_writer::gz(&nine);
    assert_eq!(audit_writer::held(&gz_path, &nine).unwrap(), hour.len() as u64);
    // The same length with a byte changed is held by none.
    let other = dir.join("other.audit");
    let mut changed = hour.clone();
    changed[7] ^= 1;
    std::fs::write(&other, &changed).unwrap();
    assert_eq!(audit_writer::held(&gz_path, &other).unwrap(), 0);
    log.close();

    // A boot in the same hour writes on after it; the hour's next compression appends a member of the rest.
    steps.lock().unwrap().clear();
    clock.store(HOUR_9 + 2000, Ordering::SeqCst);
    let (mut log, w) = writer(&dir, &clock, &steps);
    log.text(b'T', 1, "after the death");
    flushed(&mut log, &w);
    clock.store(HOUR_9 + 2 * HOUR_MS, Ordering::SeqCst);
    log.text(b'T', 2, "the hour 11");
    flushed(&mut log, &w);
    let whole = std::fs::read(&nine).unwrap();
    assert!(whole.starts_with(&hour) && whole.len() > hour.len());
    compressed(&w);
    // The hour 10's file, later than the boot's, is not queued.
    assert_eq!(
        *steps.lock().unwrap(),
        ["slice", "tmp written", "appending", "moved", "directory forced", "source deleted"]
    );
    assert_eq!(names(&dir), ["other.audit", "w-20261224-09.audit.gz", "w-20261224-10.audit", "w-20261224-11.audit"]);
    let gz = std::fs::read(&gz_path).unwrap();
    headers_are_javas(&gz, 2);
    assert_eq!(inflated(&gz), whole);
    std::fs::write(&nine, &whole).unwrap();
    assert_eq!(audit_writer::held(&gz_path, &nine).unwrap(), whole.len() as u64);
    log.close();

    let pairs = [(gz_path.clone(), nine.clone()), (gz_path.clone(), other.clone())];
    let rust: Vec<String> = pairs.iter().map(|(gz, file)| format!("0 {}", held(gz, file))).collect();
    assert_eq!(java_held(&pairs), rust);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The tool's command lines over the directory `dir` of the world "Test World".
/// A writer whose log lines are said into `said`, its slices left to the test.
fn alerting(dir: &Path, clock: &Arc<AtomicI64>, said: &Said) -> (AuditLog, Arc<AuditWriter>) {
    let (c, s) = (clock.clone(), said.clone());
    let w = AuditWriter::start(
        dir,
        "w",
        "w",
        Box::new(move |line: &str| say(&s, line.to_string())),
        audit_writer::HELD,
        Box::new(move || c.load(Ordering::SeqCst)),
    );
    w.set_slice(0);
    (AuditLog::open(w.file(), 1, true), w)
}

/// What the writer could not do on disk is told in the JDK's words: the exception `Files` or `FileChannel.open`
/// throws, by the path it names.
#[test]
fn a_failure_on_disk_is_told_as_the_jdk_words_it() {
    let base = scratch("failures");
    let clock = Arc::new(AtomicI64::new(HOUR_9 + 1000));
    let said: Said = Arc::new(Mutex::new(Vec::new()));
    // The directory is a file: its creation fails.
    let file = base.join("not-a-directory");
    std::fs::write(&file, b"").unwrap();
    let (mut log, _w) = alerting(&file, &clock, &said);
    log.close();
    assert_eq!(
        said.lock().unwrap().first().cloned(),
        Some(format!(
            "ALERT the audit log in {0} could not be written, 1 time(s) so far; its lines since are lost: \
             java.nio.file.FileAlreadyExistsException: {0}",
            file.display()
        ))
    );
    // A past hour whose .gz.tmp is a directory: its compression cannot open it.
    said.lock().unwrap().clear();
    let dir = base.join("logs");
    let (mut log, w) = alerting(&dir, &clock, &said);
    log.text(b'T', 0, "the hour 09");
    flushed(&mut log, &w);
    clock.store(HOUR_9 + HOUR_MS + 5, Ordering::SeqCst);
    log.text(b'T', 0, "the hour 10");
    flushed(&mut log, &w);
    let tmp = dir.join("w-20261224-09.audit.gz.tmp");
    std::fs::create_dir(&tmp).unwrap();
    compressed(&w);
    assert_eq!(
        *said.lock().unwrap(),
        [format!(
            "ALERT the audit log in {} could not be written, 1 time(s) so far; its lines since are lost: \
             java.nio.file.FileSystemException: {}: Is a directory",
            dir.display(),
            tmp.display()
        )]
    );
    log.close();
    std::fs::remove_dir_all(&base).unwrap();
}

fn commands(dir: &Path) -> Vec<Vec<String>> {
    let d = dir.to_str().unwrap();
    let mut out: Vec<Vec<&str>> = vec![
        vec![],
        vec![d],
        vec![d, "Test World"],
        vec![d, "Test World", "frob"],
        vec![d, "Test World", "trace", "alice"],
        vec![d, "Test World", "check"],
        vec![d, "Test World", "check", "all", "--from"],
        vec!["--to", "0", d, "Test World", "conserve", "10"],
        vec![d, "Test World", "trace", "alice", "x"],
        vec![d, "Test World", "conserve", "ten"],
        vec![d, "Test World", "cluster", "5x"],
        vec!["--from", "yesterday", d, "Test World", "check", "all"],
        vec!["--from", "", d, "Test World", "check", "all"],
        vec!["--from", "\u{661}\u{662}", d, "Test World", "check", "all"],
        vec!["--to", "\u{661}\u{662}", d, "Test World", "conserve", "10"],
        vec![d, " TEST world ", "check", "all"],
        vec![d, "Other", "check", "all"],
        vec![d, "Other", "trace", "alice", "10"],
        vec![d, "Bad", "check", "all"],
        vec![d, "Bad", "check", "mallory"],
        vec![d, "Bad", "check", "bob"],
    ];
    let missing = format!("{d}/missing");
    out.push(vec![&missing, "Test World", "check", "all"]);
    let whos = [
        "alice",
        "ALICE",
        "100",
        "bob",
        "101",
        "carol ann",
        "102",
        "Zo?",
        "103",
        "nobody",
        "-5",
        "999",
        "99999999999999999999",
        "\u{661}\u{660}\u{660}",
    ];
    let ranges: [&[&str]; 5] = [
        &[],
        &["--from", "2026-12-24T10:00:00Z"],
        &["--to", "1798110000000"],
        &["--from", "1798106405000", "--to", "2026-12-24T11:30:00+00:00"],
        &["--from", "2026-12-24T10:30:00.5Z"],
    ];
    let mut all = Vec::new();
    for range in ranges {
        let mut with = |rest: &[&str]| {
            let mut c: Vec<String> = range.iter().map(|s| s.to_string()).collect();
            c.push(d.to_string());
            c.push("Test World".to_string());
            c.extend(rest.iter().map(|s| s.to_string()));
            all.push(c);
        };
        for who in whos {
            for item in ["10", "81", "546"] {
                with(&["trace", who, item]);
            }
            with(&["check", who]);
        }
        with(&["check", "all"]);
        for cluster in ["500", "501", "502", "503", "504", "505", "506", "0", "999", "-1"] {
            with(&["cluster", cluster]);
        }
        for item in ["10", "81", "546", "999"] {
            with(&["conserve", item]);
        }
    }
    out.iter().map(|c| c.iter().map(|s| s.to_string()).collect()).chain(all).collect()
}

/// The Rust tool on `args`: its status as the batch names it, and what it printed.
fn rust_tool(args: &[String]) -> (String, Vec<u8>) {
    let mut out = Vec::new();
    let status = match audit_tool::run(args, &mut out) {
        Ok(status) => status.to_string(),
        Err(_) => "threw".to_string(),
    };
    (status, out)
}

#[test]
fn the_tool_reads_the_rust_and_the_java_logs_as_javas_does() {
    let rust_dir = scratch("tool-rust");
    let java_dir = scratch("tool-java");
    let rust_said = Script::run(&rust_dir, RUNS);
    let java_said = run_java(&[GENERATOR, "write", java_dir.to_str().unwrap(), RUNS_PATH]);
    support::same("audit-runs", std::str::from_utf8(&java_said).unwrap(), &rust_said);
    assert_eq!(names(&rust_dir), names(&java_dir));
    for name in names(&rust_dir) {
        let (r, j) = (std::fs::read(rust_dir.join(&name)).unwrap(), std::fs::read(java_dir.join(&name)).unwrap());
        if name.ends_with(".audit") {
            assert!(r == j, "{name}: the Rust log wrote other bytes than Java's");
        }
    }

    let mut lines = String::new();
    let mut rust = Vec::new();
    for dir in [&rust_dir, &java_dir] {
        let pair =
            (audit_writer::gz(&dir.join("test_world-20261224-11.audit")), dir.join("test_world-20261224-11.audit"));
        lines.push_str(&format!("held\t{}\t{}\n", pair.0.display(), pair.1.display()));
        rust.push((vec![], ("0".to_string(), held(&pair.0, &pair.1).into_bytes())));
        for c in commands(dir) {
            lines.push_str(&if c.is_empty() { "tool\n".to_string() } else { format!("tool\t{}\n", c.join("\t")) });
            let r = rust_tool(&c);
            rust.push((c, r));
        }
    }
    let java_frames = batch(&lines);
    assert_eq!(java_frames.len(), rust.len());
    for ((args, (status, bytes)), (java_status, java_bytes)) in rust.iter().zip(&java_frames) {
        assert!(
            (status, bytes) == (java_status, java_bytes),
            "{args:?}: status {status}, Java's {java_status}\n--- Rust\n{}--- Java\n{}",
            String::from_utf8_lossy(bytes),
            String::from_utf8_lossy(java_bytes)
        );
    }

    // The tool's own command line, as the operator runs it.
    for dir in [&rust_dir, &java_dir] {
        let d = dir.to_str().unwrap();
        for c in [
            vec![d, "Test World", "check", "all"],
            vec![d, "Test World", "trace", "alice", "10"],
            vec![d, "Test World"],
        ] {
            let out = Command::new(java())
                .arg("-cp")
                .arg(jar())
                .arg("fastrsc.server.audit.AuditTool")
                .args(&c)
                .output()
                .unwrap_or_else(|e| panic!("java ({}) does not run: {e}", java().display()));
            let args: Vec<String> = c.iter().map(|s| s.to_string()).collect();
            let (status, bytes) = rust_tool(&args);
            assert_eq!(out.status.code().map(|c| c.to_string()), Some(status), "{c:?}");
            assert!(
                out.stdout == bytes,
                "{c:?}\n--- Rust\n{}--- Java\n{}",
                String::from_utf8_lossy(&bytes),
                String::from_utf8_lossy(&out.stdout)
            );
        }
    }
    std::fs::remove_dir_all(&rust_dir).unwrap();
    std::fs::remove_dir_all(&java_dir).unwrap();
}
