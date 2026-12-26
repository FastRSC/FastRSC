//! `HostedMigrations`: the stored scripts brought to the bot API this build's engine runs ([`hosted_bots::API`]) and the
//! bots to their scripts as they stand (docs/hosted-engine.md §12.4), from the website's start until done, the database
//! waited for: each user's files of an earlier API migrated, as the lab's page migrates the files it keeps, their texts
//! before the migration kept, a file the migrations cannot rewrite left as it was with why; then each user's bots of an
//! earlier API, of an example or of files changed since brought up to date ([`HostedUpdates::update`]). Each write is
//! made only on the row as it was read, and a row brought up to date is not compiled again, so a second run, or two
//! at once, does nothing more; a stuck one, and one whose latest version does not compile, is tried again at each
//! start. Once done, the owners' writes are followed ([`HostedUpdates::open`]).
//!
//! The compiler is given each file's bot API in the files' order, where Java's `HashMap` gives it in its own: the
//! compiler reads them by path.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use fastrsc_admin::accounts::Error;
use fastrsc_admin::hosted_bots;

use crate::backend::{Backend, CallError};
use crate::bot_compiler::{BotCompiler, Stuck};
use crate::hosted_updates::HostedUpdates;
use crate::logger::{Level, Logger};

/// How long a run waits for the database before it tries again.
pub const RETRY_MS: u64 = 5_000;

/// What a run did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Done {
    pub files: i32,
    pub files_stuck: i32,
    pub bots: i32,
    pub bots_stuck: i32,
    pub bots_kept: i32,
}

/// The start's run, done: what it did, none for none run or one given up.
#[derive(Default)]
struct Started {
    done: Mutex<Option<Option<Done>>>,
    set: Condvar,
}

pub struct HostedMigrations {
    backend: Arc<Backend>,
    compiler: Arc<BotCompiler>,
    updates: Arc<HostedUpdates>,
    log: Logger,
    started: Arc<Started>,
}

impl HostedMigrations {
    pub fn new(
        backend: Arc<Backend>,
        compiler: Arc<BotCompiler>,
        updates: Arc<HostedUpdates>,
        log: Logger,
    ) -> HostedMigrations {
        HostedMigrations { backend, compiler, updates, log, started: Arc::new(Started::default()) }
    }

    /// A run started on a thread of its own, tried again while the database cannot be reached.
    pub fn start(self: &Arc<Self>, compiles: bool) {
        if !compiles {
            self.complete(None);
            return;
        }
        let me = self.clone();
        std::thread::Builder::new()
            .name("hosted migrations".to_string())
            .spawn(move || {
                let mut d = None;
                let ended = loop {
                    match me.run() {
                        Ok(done) => {
                            d = Some(done);
                            break Ok(done);
                        }
                        Err(CallError::Unavailable(_)) => std::thread::sleep(Duration::from_millis(RETRY_MS)),
                        Err(CallError::Failed(e)) => break Err(e),
                    }
                };
                match ended {
                    Ok(d) => {
                        if d.files + d.files_stuck + d.bots + d.bots_stuck + d.bots_kept > 0 {
                            (me.log)(
                                Level::Info,
                                &format!(
                                    "stored scripts brought to bot API {}: {} files migrated, {} stuck; {} bots compiled again, {} stuck, {} kept on the program they run",
                                    hosted_bots::API,
                                    d.files,
                                    d.files_stuck,
                                    d.bots,
                                    d.bots_stuck,
                                    d.bots_kept
                                ),
                            );
                        }
                    }
                    Err(Error::Hosted(e)) => (me.log)(
                        Level::Warn,
                        &format!("stored scripts not brought to bot API {}: {}", hosted_bots::API, e.message()),
                    ),
                    // The JVM's handler of an uncaught exception, which ends the thread.
                    Err(e) => eprintln!("Exception in thread \"hosted migrations\" {e}"),
                }
                me.complete(d);
            })
            .expect("a thread for the hosted migrations");
    }

    fn complete(&self, d: Option<Done>) {
        let mut done = self.started.done.lock().unwrap_or_else(PoisonError::into_inner);
        if done.is_none() {
            *done = Some(d);
        }
        self.started.set.notify_all();
        drop(done);
        self.updates.open();
    }

    /// `started().get(timeout)`: the start's run once done, within `timeout`; none past it.
    pub fn started(&self, timeout: Duration) -> Option<Option<Done>> {
        let done = self.started.done.lock().unwrap_or_else(PoisonError::into_inner);
        let (done, _) =
            self.started.set.wait_timeout_while(done, timeout, |d| d.is_none()).unwrap_or_else(PoisonError::into_inner);
        *done
    }

    /// Every stored script of an earlier bot API brought to [`hosted_bots::API`], or left with why, and every bot to
    /// its script as it stands.
    pub fn run(&self) -> Result<Done, CallError<Error>> {
        let b = &self.backend;
        let mut files = 0;
        let mut files_stuck = 0;
        for user in b.call(|op| op.accounts().scripts().behind())? {
            let behind: Vec<_> = b
                .call(|op| op.accounts().scripts().all(user))?
                .into_iter()
                .filter(|(_, t)| t.api < hosted_bots::API)
                .collect();
            let texts: Vec<(String, String)> = behind.iter().map(|(p, t)| (p.clone(), t.text.clone())).collect();
            let api: Vec<(String, i32)> = behind.iter().map(|(p, t)| (p.clone(), t.api)).collect();
            let m = self.compiler.migrate(&texts, &api).map_err(CallError::Failed)?;
            let stuck: HashMap<&str, &Stuck> = m.stuck.iter().map(|s| (s.file.as_str(), s)).collect();
            for (_, t) in &behind {
                match stuck.get(t.path.as_str()) {
                    Some(s) => {
                        b.call(|op| op.accounts().scripts().stuck(user, t, &s.why()))?;
                        files_stuck += 1;
                    }
                    None => {
                        let text = m.migrated.iter().find(|(p, _)| *p == t.path).map(|(_, x)| x.as_str());
                        b.call(|op| op.accounts().scripts().migrated(user, t, text))?;
                        files += 1;
                    }
                }
            }
        }
        let mut bots = 0;
        let mut bots_stuck = 0;
        let mut bots_kept = 0;
        for user in b.call(|op| op.accounts().hosted().stale())? {
            let u = self.updates.update(user, true)?;
            bots += u.bots;
            bots_stuck += u.stuck;
            bots_kept += u.kept;
        }
        Ok(Done { files, files_stuck, bots, bots_stuck, bots_kept })
    }
}
