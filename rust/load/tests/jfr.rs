//! The JFR reader against the JDK's: `tests/java/JfrDump.java` records a multi-chunk and a one-chunk recording and
//! prints every event of each as `RecordingFile` reads it, one line each; the Rust reader prints the same lines.
//!
//! Needs the JDK: `FASTRSC_JAVA`, a `java` of JDK 25 or later.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use fastrsc_load::jfr::{self, Event, Method, StackTrace, Thread};

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn java(java: &Path, args: &[&Path]) -> String {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/java/JfrDump.java");
    // Without the flag, an exception thrown often enough from compiled code loses its message.
    let out =
        Command::new(java).arg("-XX:-OmitStackTraceInFastThrow").arg(&source).args(args).output().expect("java runs");
    assert!(out.status.success(), "java {args:?} failed: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).expect("the dump is UTF-8")
}

/// The chunks of a recording file, by their headers' sizes.
fn chunks(file: &Path) -> usize {
    let bytes = std::fs::read(file).expect("the recording reads");
    let mut pos = 0usize;
    let mut n = 0;
    while pos < bytes.len() {
        assert_eq!(&bytes[pos..pos + 4], b"FLR\0", "a chunk starts at {pos}");
        let size = i64::from_be_bytes(bytes[pos + 8..pos + 16].try_into().expect("8 bytes"));
        pos += usize::try_from(size).expect("a chunk size");
        n += 1;
    }
    n
}

/// `JfrDump.text`.
fn text(s: Option<&str>) -> String {
    let Some(s) = s else { return "null".into() };
    let mut out = String::from("\"");
    for c in s.encode_utf16() {
        if (0x20..0x7f).contains(&c) && c != u16::from(b'"') && c != u16::from(b'\\') {
            out.push(char::from(c as u8));
        } else {
            out.push_str(&format!("\\u{c:04x}"));
        }
    }
    out.push('"');
    out
}

fn thread(t: Option<Thread>) -> String {
    match t {
        None => "null".into(),
        Some(t) => format!(
            "{{{},{},{},{},{}}}",
            t.id,
            text(t.java_name.as_deref()),
            text(t.os_name.as_deref()),
            t.os_thread_id,
            t.java_thread_id
        ),
    }
}

fn method(m: Option<Method>) -> String {
    match m {
        None => "null".into(),
        Some(m) => {
            format!("{}#{}#{}", text(m.type_name.as_deref()), text(m.name.as_deref()), text(m.descriptor.as_deref()))
        }
    }
}

fn stack(s: Option<StackTrace>) -> String {
    let Some(s) = s else { return "null".into() };
    let mut out = format!("{{{}", s.truncated);
    for f in s.frames {
        out.push_str(&format!(";{}@{}:{}", method(f.method), f.line_number, text(f.r#type.as_deref())));
    }
    out.push('}');
    out
}

/// `JfrDump.call`: the value, or `!` and the panic's message.
fn call<T: Display>(f: impl FnOnce() -> T) -> String {
    match panic::catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v.to_string(),
        Err(e) => {
            let message =
                e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
            format!("!{}", message.unwrap_or_default())
        }
    }
}

/// `JfrDump.line`.
fn line(out: &mut String, e: &Event) {
    out.push_str(e.type_name());
    out.push_str(&format!("|{}|{}|{}", e.start_time_epoch_millis(), e.start_time_epoch_nanos(), e.duration_nanos()));
    out.push_str(&format!("|thread={}|stack={}", thread(e.thread()), stack(e.stack_trace())));
    out.push_str(&format!(
        "|has={},{},{}",
        e.has_field("eventThread.javaName"),
        e.has_field("nope"),
        e.has_field("stackTrace")
    ));
    for f in e.fields() {
        let n = f.name;
        out.push_str(&format!("|{n}:{}{}:{}", f.type_name, if f.array { "[]" } else { "" }, f.timespan.unwrap_or("-")));
        out.push_str(&format!(" L={}", call(|| e.get_long(n))));
        out.push_str(&format!(" I={}", call(|| e.get_int(n))));
        out.push_str(&format!(" D={}", call(|| format!("{:x}", e.get_double(n).to_bits()))));
        out.push_str(&format!(" S={}", call(|| text(e.get_string(n).as_deref()))));
        out.push_str(&format!(" T={}", call(|| e.get_duration(n))));
        out.push_str(&format!(" TH={}", call(|| thread(e.get_thread(n)))));
        out.push_str(&format!(" M={}", call(|| method(e.get_method(n)))));
    }
    out.push('\n');
}

fn rust_dump(file: &Path) -> String {
    let hook = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));
    let mut out = String::new();
    let read = jfr::read_events(file, |e| line(&mut out, e));
    panic::set_hook(hook);
    read.expect("the Rust reader reads the recording");
    out
}

fn counts(dump: &str) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for l in dump.lines() {
        *counts.entry(l.split('|').next().unwrap_or_default()).or_default() += 1;
    }
    counts
}

fn assert_same(file: &Path, expected: &str, actual: &str) {
    if expected == actual {
        return;
    }
    let (e, a): (Vec<&str>, Vec<&str>) = (expected.lines().collect(), actual.lines().collect());
    for (i, (x, y)) in e.iter().zip(&a).enumerate() {
        if x != y {
            let (xs, ys): (Vec<&str>, Vec<&str>) = (x.split('|').collect(), y.split('|').collect());
            let at = xs.iter().zip(&ys).position(|(p, q)| p != q).unwrap_or(xs.len().min(ys.len()));
            panic!(
                "{}: event {i} ({}) differs at part {at}:\n  JDK:  {:?}\n  Rust: {:?}",
                file.display(),
                xs[0],
                xs.get(at),
                ys.get(at)
            );
        }
    }
    panic!("{}: the JDK read {} events, the Rust reader {}", file.display(), e.len(), a.len());
}

#[test]
fn reads_every_event_as_the_jdk_does() {
    let java_bin =
        PathBuf::from(std::env::var_os("FASTRSC_JAVA").expect(
            "FASTRSC_JAVA must name a `java` of JDK 25 or later: the test compares the reader with the JDK's own",
        ));
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).expect("a clock").as_nanos();
    let dir = TempDir(std::env::temp_dir().join(format!("fastrsc-jfr-{}-{nanos}", std::process::id())));
    std::fs::create_dir_all(&dir.0).expect("the temp dir");
    let multi = dir.0.join("multi.jfr");
    let single = dir.0.join("single.jfr");
    java(&java_bin, &[Path::new("record"), &multi, &single]);

    assert!(chunks(&multi) >= 3, "the start and stop of the second recording rotate the first's chunks");
    assert_eq!(chunks(&single), 1);
    let checks: [(&Path, &[&str]); 2] = [
        (
            &multi,
            &[
                "fastrsc.Tick",
                "fastrsc.StoreBatch",
                "fastrsc.StoreCall",
                "fastrsc.Odd",
                "jdk.ExecutionSample",
                "jdk.MethodTrace",
                "jdk.ThreadCPULoad",
                "jdk.ThreadAllocationStatistics",
                "jdk.GarbageCollection",
                "jdk.GCPhasePause",
                "jdk.GCHeapSummary",
            ],
        ),
        (&single, &["fastrsc.Tick", "fastrsc.StoreCall", "fastrsc.Odd", "jdk.GarbageCollection"]),
    ];
    for (file, kinds) in checks {
        let expected = java(&java_bin, &[Path::new("dump"), file]);
        let actual = rust_dump(file);
        let counts = counts(&expected);
        println!("{}: {} chunks, {counts:?}", file.display(), chunks(file));
        for kind in kinds {
            assert!(counts.get(kind).copied().unwrap_or(0) > 0, "{}: no {kind} events: {counts:?}", file.display());
        }
        assert_same(file, &expected, &actual);
    }
}
