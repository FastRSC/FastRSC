//! The process's one way out once its worlds run, as Java's `System.exit` runs the shutdown hook (Main.java:44): a
//! signal (SIGTERM, SIGINT, SIGHUP) or a world's exit (failed fast, fenced) hands its status to the shutdown thread,
//! which stops what the process runs (every world's countdown and saves), waits for the crash reports in hand and the
//! recorder's last chunk, and exits with the first status it was handed. A later one is ignored, as a second
//! `System.exit` waits on the first's hooks. A close that panics still exits with that status, and one that has not
//! ended within its bound is left behind: the process exits anyway, with an alert.

use fastrsc_server::ops::journal::{self, Level};
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

type Close = Box<dyn FnOnce() + Send>;

/// How the process ends with a status.
type Exit = Arc<dyn Fn(i32) + Send + Sync>;

pub struct Shutdown {
    statuses: Mutex<Sender<i32>>,
    close: Arc<Mutex<Option<Close>>>,
}

impl Shutdown {
    /// The shutdown thread started, with nothing to close yet: a status before [`Shutdown::closing`] exits at once.
    /// The close is given `within` before the process exits without it: less than its unit's `TimeoutStopSec`, so
    /// that the status is the process's own and not the supervisor's kill.
    pub fn start(within: Duration) -> Arc<Shutdown> {
        Shutdown::start_with(within, Arc::new(exit_process))
    }

    fn start_with(within: Duration, exit: Exit) -> Arc<Shutdown> {
        let (send, statuses) = channel();
        let close: Arc<Mutex<Option<Close>>> = Arc::new(Mutex::new(None));
        let to_close = close.clone();
        std::thread::Builder::new()
            .name("shutdown".to_string())
            .spawn(move || run(&statuses, &to_close, within, &exit))
            .expect("the shutdown thread");
        Arc::new(Shutdown { statuses: Mutex::new(send), close })
    }

    /// What a status closes before the process exits.
    pub fn closing(&self, close: impl FnOnce() + Send + 'static) {
        *self.close.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(close));
    }

    /// The process to exit with `status`, once closed. Returns at once.
    pub fn exit(&self, status: i32) {
        let _ = self.statuses.lock().unwrap_or_else(PoisonError::into_inner).send(status);
    }

    /// A world's exit (`WorldHost`'s `exit`): through the shutdown thread.
    pub fn exits(self: &Arc<Self>) -> Arc<dyn Fn(i32) + Send + Sync> {
        let me = self.clone();
        Arc::new(move |status| me.exit(status))
    }

    /// SIGTERM, SIGINT and SIGHUP each the process's exit with the signal's own status, as its default would have
    /// ended it.
    pub fn on_signals(self: &Arc<Self>) {
        match Signals::new([SIGTERM, SIGINT, SIGHUP]) {
            Err(e) => journal::eprint(Level::Error, &format!("ERROR: no signal is handled: {e}")),
            Ok(mut signals) => {
                let me = self.clone();
                std::thread::Builder::new()
                    .name("signals".to_string())
                    .spawn(move || {
                        for signal in signals.forever() {
                            me.exit(128 + signal);
                        }
                    })
                    .expect("the signals' thread");
            }
        }
    }
}

/// `std::process::exit`, once: a second caller (the watchdog and the close both done) waits for the first's exit.
fn exit_process(status: i32) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    std::process::exit(status);
}

fn run(statuses: &Receiver<i32>, close: &Mutex<Option<Close>>, within: Duration, exit: &Exit) {
    let Ok(status) = statuses.recv() else { return };
    let close = close.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(close) = close {
        let (done, ended) = channel::<()>();
        let watchdog = exit.clone();
        std::thread::Builder::new()
            .name("shutdown watchdog".to_string())
            .spawn(move || {
                if ended.recv_timeout(within) == Err(RecvTimeoutError::Timeout) {
                    eprintln!(
                        "ALERT the process's close has not ended within {} s: exiting with {status} without it",
                        within.as_secs()
                    );
                    watchdog(status);
                }
            })
            .expect("the shutdown's watchdog");
        if let Err(panic) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(close)) {
            let why = fastrsc_server::host::crash_reports::panic_message(&*panic);
            eprintln!("ALERT the process's close panicked: {why}");
        }
        drop(done);
    }
    fastrsc_server::host::crash_reports::flush(fastrsc_server::host::crash_reports::FLUSH_WAIT);
    fastrsc_frec::recorder::stop();
    exit(status);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shutdown whose exits are kept, in order.
    fn kept(within: Duration) -> (Arc<Shutdown>, Receiver<i32>) {
        let (to, exits) = channel();
        let to = Mutex::new(to);
        let exit: Exit = Arc::new(move |status| {
            let _ = to.lock().unwrap_or_else(PoisonError::into_inner).send(status);
        });
        (Shutdown::start_with(within, exit), exits)
    }

    #[test]
    fn a_close_that_panics_still_exits_with_the_status() {
        let (shutdown, exits) = kept(Duration::from_secs(60));
        shutdown.closing(|| panic!("a programming bug in the close"));
        shutdown.exit(70);
        assert_eq!(Ok(70), exits.recv_timeout(Duration::from_secs(30)));
    }

    #[test]
    fn a_close_past_its_bound_is_left_behind_and_the_process_exits() {
        let (shutdown, exits) = kept(Duration::from_millis(200));
        let (_release, hung) = channel::<()>();
        shutdown.closing(move || {
            let _ = hung.recv();
        });
        shutdown.exit(75);
        assert_eq!(Ok(75), exits.recv_timeout(Duration::from_secs(30)), "the watchdog's exit");
    }

    #[test]
    fn a_close_within_its_bound_exits_once() {
        let (shutdown, exits) = kept(Duration::from_millis(500));
        shutdown.closing(|| {});
        shutdown.exit(0);
        assert_eq!(Ok(0), exits.recv_timeout(Duration::from_secs(30)));
        assert!(exits.recv_timeout(Duration::from_secs(1)).is_err(), "no watchdog's exit after the close ended");
    }
}
