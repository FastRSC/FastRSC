//! The process's one way out once its worlds run, as Java's `System.exit` runs the shutdown hook (Main.java:44): a
//! signal (SIGTERM, SIGINT, SIGHUP) or a world's exit (failed fast, fenced) hands its status to the shutdown thread,
//! which stops what the process runs (every world's countdown and saves), waits for the crash reports in hand and the
//! recorder's last chunk, and exits with the first status it was handed. A later one is ignored, as a second
//! `System.exit` waits on the first's hooks.

use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

type Close = Box<dyn FnOnce() + Send>;

pub struct Shutdown {
    statuses: Mutex<Sender<i32>>,
    close: Arc<Mutex<Option<Close>>>,
}

impl Shutdown {
    /// The shutdown thread started, with nothing to close yet: a status before [`Shutdown::closing`] exits at once.
    pub fn start() -> Arc<Shutdown> {
        let (send, statuses) = channel();
        let close: Arc<Mutex<Option<Close>>> = Arc::new(Mutex::new(None));
        let to_close = close.clone();
        std::thread::Builder::new()
            .name("shutdown".to_string())
            .spawn(move || run(&statuses, &to_close))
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
            Err(e) => eprintln!("ERROR: no signal is handled: {e}"),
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

fn run(statuses: &Receiver<i32>, close: &Mutex<Option<Close>>) {
    let Ok(status) = statuses.recv() else { return };
    let close = close.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(close) = close {
        close();
    }
    fastrsc_server::host::crash_reports::flush(fastrsc_server::host::crash_reports::FLUSH_WAIT);
    fastrsc_frec::recorder::stop();
    std::process::exit(status);
}
