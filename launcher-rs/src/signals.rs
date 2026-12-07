//! A stop asked for: SIGTERM, SIGINT and SIGHUP, or Ctrl-C, Ctrl-Break and a closed console on Windows, as the JVM hears
//! them. Until a command hooks the stop (`hook`), one ends the program at once with the JVM's status, 128 and the
//! signal's number; once hooked, it is the command's to end cleanly.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::watch;

static STOP: OnceLock<watch::Sender<Option<i32>>> = OnceLock::new();
static HOOKED: AtomicBool = AtomicBool::new(false);

fn sender() -> &'static watch::Sender<Option<i32>> {
    STOP.get_or_init(|| watch::channel(None).0)
}

fn heard(signal: i32) {
    if HOOKED.load(Ordering::SeqCst) {
        sender().send_replace(Some(0));
    } else {
        std::process::exit(128 + signal);
    }
}

/// Listens for the system's stop signals; once, at the start.
pub fn install() {
    #[cfg(unix)]
    tokio::spawn(async move {
        use tokio::signal::unix::{SignalKind, signal};
        let (Ok(mut term), Ok(mut int), Ok(mut hup)) =
            (signal(SignalKind::terminate()), signal(SignalKind::interrupt()), signal(SignalKind::hangup()))
        else {
            return;
        };
        loop {
            let n = tokio::select! {
                _ = term.recv() => libc::SIGTERM,
                _ = int.recv() => libc::SIGINT,
                _ = hup.recv() => libc::SIGHUP,
            };
            heard(n);
        }
    });
    #[cfg(windows)]
    tokio::spawn(async move {
        use tokio::signal::windows;
        let (Ok(mut c), Ok(mut b), Ok(mut close), Ok(mut shut)) =
            (windows::ctrl_c(), windows::ctrl_break(), windows::ctrl_close(), windows::ctrl_shutdown())
        else {
            return;
        };
        loop {
            tokio::select! {
                _ = c.recv() => {}
                _ = b.recv() => {}
                _ = close.recv() => {}
                _ = shut.recv() => {}
            }
            heard(2);
        }
    });
}

/// From now on a stop is this program's to end cleanly, as a shutdown hook added to the JVM.
pub fn hook() {
    HOOKED.store(true, Ordering::SeqCst);
}

/// Completes once a stop is asked for.
pub async fn stopped() {
    let mut rx = sender().subscribe();
    let _ = rx.wait_for(|s| s.is_some()).await;
}

/// `System.exit(status)` from another thread: a hooked stop ends the program its own way, else it ends `status` now.
pub fn stop_now(status: i32) {
    if HOOKED.load(Ordering::SeqCst) {
        sender().send_replace(Some(status));
    } else {
        std::process::exit(status);
    }
}
