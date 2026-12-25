//! A fatal signal's report: the test runs itself again as a child that records, then executes an undefined
//! instruction (SIGILL, the address in the function itself) on a thread of its own, and reads what the handler left
//! behind.

use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process::Command;

const CHILD: &str = "FASTRSC_FREC_FATAL_CHILD";
const SENT: &str = "FASTRSC_FREC_FATAL_SENT";

#[inline(never)]
fn crash_on_the_doomed_thread() {
    // SAFETY: ud2 raises SIGILL here; the handler under test runs, then the process dies of it.
    unsafe { std::arch::asm!("ud2") };
}

fn child(dir: PathBuf) {
    fastrsc_frec::start(fastrsc_frec::Settings::new(&dir)).unwrap();
    fastrsc_frec::fatal::install(&dir).unwrap();
    std::thread::Builder::new()
        .name("doomed".into())
        .spawn(|| {
            fastrsc_frec::thread("doomed", "world");
            fastrsc_frec::mark(fastrsc_frec::Mark::Dump, 7, 4242, 0);
            if std::env::var_os(SENT).is_some() {
                // SAFETY: a signal sent to this thread, as `kill` sends one.
                unsafe { libc::raise(libc::SIGSEGV) };
                std::thread::sleep(std::time::Duration::from_secs(5));
            } else {
                crash_on_the_doomed_thread();
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

/// The child run as the test `name`, its signal sent when `sent`; its directory and its output.
fn run_child(name: &str, sent: bool) -> (PathBuf, std::process::Output) {
    let dir = std::env::temp_dir().join(format!("frec-fatal-{}-{sent}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args(["--exact", name, "--test-threads", "1"]).env(CHILD, &dir);
    if sent {
        c.env(SENT, "1");
    }
    // SAFETY: setrlimit only, before exec: no core file from the child.
    unsafe {
        c.pre_exec(|| {
            let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
            libc::setrlimit(libc::RLIMIT_CORE, &none);
            Ok(())
        });
    }
    let out = c.output().unwrap();
    (dir, out)
}

#[test]
fn a_signal_sent_from_outside_is_reported_and_kills_too() {
    if let Ok(dir) = std::env::var(CHILD) {
        child(PathBuf::from(dir));
        return;
    }
    let (dir, out) = run_child("a_signal_sent_from_outside_is_reported_and_kills_too", true);
    assert_eq!(out.status.signal(), Some(libc::SIGSEGV), "the child dies of the signal: {:?}", out.status);
    let report =
        std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.extension().is_some_and(|x| x == "txt"));
    let text = std::fs::read_to_string(report.expect("a report")).unwrap();
    assert!(text.contains("signal: 11 SIGSEGV") && text.contains("thread: doomed"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_fatal_signal_leaves_its_stack_and_the_rings_then_dies_of_it() {
    if let Ok(dir) = std::env::var(CHILD) {
        child(PathBuf::from(dir));
        return;
    }
    let (dir, out) = run_child("a_fatal_signal_leaves_its_stack_and_the_rings_then_dies_of_it", false);
    assert_eq!(out.status.signal(), Some(libc::SIGILL), "the child dies of the signal: {:?}", out.status);
    let pid = {
        let names: Vec<String> =
            std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        let txt = names.iter().find(|n| n.starts_with("fatal-") && n.ends_with(".txt")).expect("a report");
        txt.trim_start_matches("fatal-").trim_end_matches(".txt").to_string()
    };
    let report = dir.join(format!("fatal-{pid}.txt"));
    let text = std::fs::read_to_string(&report).unwrap();
    assert!(text.contains("signal: 4 SIGILL"), "{text}");
    assert!(text.contains("thread: doomed"), "{text}");

    let named = Command::new(env!("CARGO_BIN_EXE_fastrsc-frec")).arg("fatal").arg(&report).output().unwrap();
    let named = String::from_utf8_lossy(&named.stdout);
    assert!(named.contains("crash_on_the_doomed_thread"), "the stack names the function that raised it:\n{named}");

    let rings = fastrsc_frec::read::open_one(&dir.join(format!("fatal-{pid}.frec"))).unwrap();
    assert!(
        rings
            .events
            .iter()
            .any(|e| e.thread == "doomed" && e.kind == fastrsc_frec::schema::MARK && e.fields.get(2) == Some(&4242)),
        "the dying thread's ring holds its last mark"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
