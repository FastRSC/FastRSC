//! `HostedMigrations`: the stored scripts brought to the bot API this build's engine runs ([`hosted_bots::API`]) as a
//! deploy raises it (docs/hosted-engine.md §12.4), from the website's start until done, the database waited for: each
//! user's files of an earlier API migrated, as the lab's page migrates the files it keeps, their texts before the
//! migration kept, a file the migrations cannot rewrite left as it was with why; then each bot whose program is of an
//! earlier API compiled again from its own sources migrated, or stopped and faulted with why, which its owner sees.
//! Each write is made only on the row as it was read, and a row brought to the API is not read again, so a second
//! run, or two at once, does nothing more; a stuck one is tried again at each start.
//!
//! The compiler is given each file's bot API in the files' order, where Java's `HashMap` gives it in its own: the
//! compiler reads them by path.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use fastrsc_admin::accounts::Error;
use fastrsc_admin::hosted_bots::{self, Compiled};
use fastrsc_admin::hosted_refused::{self, HostedRefused};
use fastrsc_admin::json::{self, Value};
use sha2::{Digest, Sha256};

use crate::backend::{Backend, CallError};
use crate::bot_compiler::{BotCompiler, Stuck};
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
    log: Logger,
    started: Arc<Started>,
}

impl HostedMigrations {
    pub fn new(backend: Arc<Backend>, compiler: Arc<BotCompiler>, log: Logger) -> HostedMigrations {
        HostedMigrations { backend, compiler, log, started: Arc::new(Started::default()) }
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
                        if d.files + d.files_stuck + d.bots + d.bots_stuck > 0 {
                            (me.log)(
                                Level::Info,
                                &format!(
                                    "stored scripts brought to bot API {}: {} files migrated, {} stuck; {} bots compiled again, {} stuck",
                                    hosted_bots::API,
                                    d.files,
                                    d.files_stuck,
                                    d.bots,
                                    d.bots_stuck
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
    }

    /// `started().get(timeout)`: the start's run once done, within `timeout`; none past it.
    pub fn started(&self, timeout: Duration) -> Option<Option<Done>> {
        let done = self.started.done.lock().unwrap_or_else(PoisonError::into_inner);
        let (done, _) =
            self.started.set.wait_timeout_while(done, timeout, |d| d.is_none()).unwrap_or_else(PoisonError::into_inner);
        *done
    }

    /// Every stored script of an earlier bot API brought to [`hosted_bots::API`], or left with why.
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
        for bh in b.call(|op| op.accounts().hosted().behind())? {
            let api: Vec<(String, i32)> = bh.sources.iter().map(|(p, _)| (p.clone(), bh.api)).collect();
            let compiled = match self.compiler.recompile(&bh.sources, &api, &bh.entry) {
                Ok(c) => {
                    let mut sources = Vec::new();
                    for f in &c.files {
                        let text = c
                            .migrated
                            .iter()
                            .find(|(p, _)| p == f)
                            .or_else(|| bh.sources.iter().find(|(p, _)| p == f))
                            .map(|(_, x)| x.clone());
                        if let Some(text) = text
                            && !sources.iter().any(|(p, _): &(String, String)| p == f)
                        {
                            sources.push((f.clone(), text));
                        }
                    }
                    let sha256 = Sha256::digest(c.ir.as_bytes()).to_vec();
                    Compiled::new(c.ir, sha256, c.interests, Vec::new(), sources).map_err(CallError::Failed)?
                }
                Err(Error::Hosted(e)) if e.error() == hosted_refused::COMPILE => {
                    let why = format!("{}{}", e.message(), first_error(&e));
                    b.call(|op| op.accounts().hosted().stuck(&bh, &why))?;
                    bots_stuck += 1;
                    continue;
                }
                Err(e) => return Err(CallError::Failed(e)),
            };
            b.call(|op| op.accounts().hosted().migrated(&bh, &compiled))?;
            bots += 1;
        }
        Ok(Done { files, files_stuck, bots, bots_stuck })
    }
}

/// A compile's first error, as `": file: message"`; "" for none.
fn first_error(e: &HostedRefused) -> String {
    let errors = e.details().iter().find(|(k, _)| k == "errors").map(|(_, v)| v);
    let Some(Value::List(errors)) = errors else { return String::new() };
    let Some(first @ Value::Map(_)) = errors.first() else { return String::new() };
    format!(": {}: {}", shown(first.get("file")), shown(first.get("message")))
}

/// A value as `String.valueOf` shows it.
fn shown(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "null".to_string(),
        Some(Value::Str(s)) => s.clone(),
        Some(other) => json::write(other),
    }
}
