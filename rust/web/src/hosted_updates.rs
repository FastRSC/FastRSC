//! `HostedUpdates`: each hosted bot kept on its script as it stands now (docs/hosted-engine.md §12.4), so its owner
//! never assigns it again for a change of theirs or of a deploy's. A bot's script is compiled again from what it was
//! compiled from as it is now: the owner's files of the bot's entry and what it imports, each migrated first where it
//! is of an earlier bot API, or, for an example (`examples/…`), the example as this build ships it ([`Examples`]),
//! never its stored copy. A program that compiles is the bot's new one, a new generation where it changed, which a bot
//! running takes up; one that does not leaves the bot on the program it has, running as it was, its row saying why in
//! its owner's words (`update_error`) until a write of theirs after it compiles. A bot of an earlier bot API, which the
//! realm's JVM does not hand its engine, falls back on its own sources migrated, and is stopped, faulted with why, only
//! where neither compiles.
//!
//! The website's start brings every bot up to date ([`HostedUpdates::update`] for each user with one to,
//! `HostedMigrations`), then one thread of its own follows the owners' writes ([`HostedUpdates::saved`]): a user
//! waiting is taken in turn, one compile of theirs at a time, then waits behind the others where they have more. Each
//! write is made only on the bot's row as it was read, so an assign between the read and the write wins.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use fastrsc_admin::accounts::Error;
use fastrsc_admin::hosted_bots::{self, Assigned, Behind, Compiled};
use fastrsc_admin::hosted_refused::{self, HostedRefused};
use fastrsc_admin::json::{self, Value};
use fastrsc_admin::script_files::Text;
use sha2::{Digest, Sha256};

use crate::backend::{Backend, CallError};
use crate::bot_compiler::BotCompiler;
use crate::logger::{Level, Logger};

/// The lab's examples' folder: a script there is a shipped one, which the user's files never hold.
pub const EXAMPLES: &str = "examples/";
/// Where the examples are among the website's resources, as `:web:processResources` puts them.
pub const EXAMPLES_DIR: &str = "fastrsc/web/examples";
/// How long the thread waits for the database before it tries a user again.
pub const RETRY_MS: u64 = 5_000;

/// The lab's examples as this build ships them, by name.
#[derive(Clone, Debug)]
pub struct Examples {
    dir: PathBuf,
}

impl Examples {
    /// The examples in `dir`, each `<name>.ts`.
    pub fn new(dir: PathBuf) -> Examples {
        Examples { dir }
    }

    /// The examples among the website's resources, `classpath` the directory holding them.
    pub fn of(classpath: &std::path::Path) -> Examples {
        Examples::new(classpath.join(EXAMPLES_DIR))
    }

    /// The text of the example `entry` (`examples/<name>`); none for none.
    pub fn text(&self, entry: &str) -> Option<String> {
        let name = entry.strip_prefix(EXAMPLES)?;
        if name.is_empty() || name.contains('/') {
            return None;
        }
        std::fs::read_to_string(self.dir.join(name)).ok()
    }
}

/// What an update of a user's bots did: the bots given a new program (or their own sources migrated), those stopped
/// as neither compiles, those kept on the program they have; and whether more of theirs wait.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Updated {
    pub bots: i32,
    pub stuck: i32,
    pub kept: i32,
    pub more: bool,
}

/// A script compiled again: its program, or why it does not compile; none where its entry is gone.
type Now = Option<Result<Compiled, String>>;

#[derive(Default)]
struct Queue {
    /// The users waiting, in turn.
    users: VecDeque<i64>,
    /// Whether the start's run is done, after which the thread takes them.
    open: bool,
    /// Whether the thread is updating a user's bots.
    busy: bool,
    closed: bool,
}

pub struct HostedUpdates {
    backend: Arc<Backend>,
    compiler: Arc<BotCompiler>,
    examples: Examples,
    log: Logger,
    queue: Mutex<Queue>,
    changed: Condvar,
}

impl HostedUpdates {
    pub fn new(backend: Arc<Backend>, compiler: Arc<BotCompiler>, examples: Examples, log: Logger) -> HostedUpdates {
        HostedUpdates { backend, compiler, examples, log, queue: Mutex::new(Queue::default()), changed: Condvar::new() }
    }

    pub fn examples(&self) -> &Examples {
        &self.examples
    }

    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The thread that follows the owners' writes, started; it takes them once [`open`](Self::open).
    pub fn start(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new()
            .name("hosted updates".to_string())
            .spawn(move || me.follow())
            .expect("a thread for the hosted updates");
    }

    /// The start's run done: the writes waiting since are taken.
    pub fn open(&self) {
        self.queue().open = true;
        self.changed.notify_all();
    }

    /// The thread ended, the users waiting dropped.
    pub fn close(&self) {
        let mut q = self.queue();
        q.closed = true;
        q.users.clear();
        drop(q);
        self.changed.notify_all();
    }

    /// User `user` wrote a file of theirs: their bots compiled from one are brought up to date in turn.
    pub fn saved(&self, user: i64) {
        let mut q = self.queue();
        if q.closed || q.users.contains(&user) {
            return;
        }
        q.users.push_back(user);
        drop(q);
        self.changed.notify_all();
    }

    /// Whether, within `timeout`, the start's run is done and no user waits or is being updated.
    pub fn settled(&self, timeout: Duration) -> bool {
        let until = Instant::now() + timeout;
        let mut q = self.queue();
        loop {
            if q.open && !q.busy && q.users.is_empty() {
                return true;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            q = self.changed.wait_timeout(q, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    fn follow(&self) {
        loop {
            let user = {
                let mut q = self.queue();
                loop {
                    if q.closed {
                        return;
                    }
                    if q.open
                        && let Some(u) = q.users.pop_front()
                    {
                        q.busy = true;
                        break u;
                    }
                    q = self.changed.wait(q).unwrap_or_else(PoisonError::into_inner);
                }
            };
            let again = match self.update(user, false) {
                Ok(u) => u.more,
                Err(CallError::Unavailable(_)) => {
                    std::thread::sleep(Duration::from_millis(RETRY_MS));
                    true
                }
                Err(CallError::Failed(e)) => {
                    (self.log)(Level::Warn, &format!("user {user}'s bots not brought up to date: {}", shown_error(&e)));
                    false
                }
            };
            let mut q = self.queue();
            q.busy = false;
            if again && !q.closed && !q.users.contains(&user) {
                q.users.push_back(user);
            }
            drop(q);
            self.changed.notify_all();
        }
    }

    /// User `user`'s bots whose scripts changed since they were compiled brought up to date. At the start (`start`)
    /// all of them, a bot of an earlier bot API and an example's whose shipped text changed among them, each tried
    /// again whatever an earlier try found; else those of the first entry due, one compile, `more` saying whether
    /// others are, a bot whose latest version did not compile tried again only after a write since.
    pub fn update(&self, user: i64, start: bool) -> Result<Updated, CallError<Error>> {
        let b = &self.backend;
        let mut files = b.call(|op| op.accounts().scripts().all(user))?;
        files.retain(|(p, _)| !p.starts_with(EXAMPLES));
        let newest = files.iter().map(|(_, t)| t.version).max().unwrap_or(0);
        let mut due: Vec<(String, Vec<Assigned>)> = Vec::new();
        for a in b.call(|op| op.accounts().hosted().assigned(user))? {
            if !self.due(&a, &files, newest, start) {
                continue;
            }
            match due.iter_mut().find(|(e, _)| *e == a.entry) {
                Some((_, bots)) => bots.push(a),
                None => due.push((a.entry.clone(), vec![a])),
            }
        }
        let taken = if start { due.len() } else { due.len().min(1) };
        let mut done = Updated { more: due.len() > taken, ..Updated::default() };
        for (entry, bots) in due.into_iter().take(taken) {
            let now = self.compile_now(&entry, &files)?;
            for a in &bots {
                self.bring(a, &now, newest, &mut done)?;
            }
        }
        Ok(done)
    }

    /// Whether bot `a` is compiled again: one of an earlier bot API at the start alone (else its program is the start's
    /// to decide), one whose files changed since, and at the start an example whose shipped text did; outside the
    /// start, one whose latest version did not compile only after a write since.
    fn due(&self, a: &Assigned, files: &[(String, Text)], newest: i64, start: bool) -> bool {
        if a.api < hosted_bots::API {
            return start;
        }
        let shipped = start
            && a.entry.starts_with(EXAMPLES)
            && self.examples.text(&a.entry).is_some_and(|t| a.sources.iter().all(|(p, s)| *p != a.entry || *s != t));
        let changed = a.files.iter().any(|(p, v)| {
            !p.starts_with(EXAMPLES) && files.iter().find(|(f, _)| f == p).map(|(_, t)| t.version) != Some(*v)
        });
        shipped || changed && (start || a.tried < newest)
    }

    /// The script of `entry` compiled from what it is now: the user's `files`, each of its own bot API, and an
    /// example as this build ships it.
    fn compile_now(&self, entry: &str, files: &[(String, Text)]) -> Result<Now, CallError<Error>> {
        let mut inputs: Vec<(String, String, i32, i64)> =
            files.iter().map(|(p, t)| (p.clone(), t.text.clone(), t.api, t.version)).collect();
        if entry.starts_with(EXAMPLES) {
            let Some(text) = self.examples.text(entry) else { return Ok(None) };
            inputs.push((entry.to_string(), text, hosted_bots::API, 0));
        }
        if !inputs.iter().any(|(p, ..)| p == entry) {
            return Ok(None);
        }
        let texts: Vec<(String, String)> = inputs.iter().map(|(p, t, ..)| (p.clone(), t.clone())).collect();
        let api: Vec<(String, i32)> = inputs.iter().map(|(p, _, a, _)| (p.clone(), *a)).collect();
        let c = match self.compiler.recompile(&texts, &api, entry) {
            Ok(c) => c,
            Err(Error::Hosted(e)) if not_compiling(&e) => return Ok(Some(Err(error_of(&e)))),
            Err(e) => return Err(CallError::Failed(e)),
        };
        let mut versions = Vec::new();
        let mut sources = Vec::new();
        for f in &c.files {
            if let Some((_, t, _, v)) = inputs.iter().find(|(p, ..)| p == f) {
                versions.push((f.clone(), *v));
                let migrated = c.migrated.iter().find(|(p, _)| p == f).map(|(_, m)| m.clone());
                sources.push((f.clone(), migrated.unwrap_or_else(|| t.clone())));
            }
        }
        let sha256 = Sha256::digest(c.ir.as_bytes()).to_vec();
        let compiled = Compiled::new(c.ir, sha256, c.interests, versions, sources).map_err(CallError::Failed)?;
        Ok(Some(Ok(compiled)))
    }

    /// Bot `a` given what its script compiles to now, `now`, or, of an earlier bot API, its own sources migrated.
    fn bring(&self, a: &Assigned, now: &Now, newest: i64, done: &mut Updated) -> Result<(), CallError<Error>> {
        let b = &self.backend;
        let why = match now {
            Some(Ok(c)) => {
                b.call(|op| op.accounts().hosted().updated(a, c))?;
                done.bots += 1;
                return Ok(());
            }
            Some(Err(e)) => {
                Some(format!("Your latest version of {} does not compile, so it runs the one before: {e}", a.entry))
            }
            None => None,
        };
        if a.api >= hosted_bots::API {
            if let Some(why) = why {
                b.call(|op| op.accounts().hosted().not_updated(a, &why, newest))?;
                done.kept += 1;
            }
            return Ok(());
        }
        let behind = a.behind();
        match self.migrate_own(&behind)? {
            Ok(c) => {
                if let Some(why) = &why {
                    b.call(|op| op.accounts().hosted().not_updated(a, why, newest))?;
                }
                b.call(|op| op.accounts().hosted().migrated(&behind, &c))?;
                done.bots += 1;
            }
            Err(own) => {
                let why = match now {
                    Some(Err(e)) => format!("Your latest version of {} does not compile: {e}", a.entry),
                    _ => own,
                };
                b.call(|op| op.accounts().hosted().stuck(&behind, &why))?;
                done.stuck += 1;
            }
        }
        Ok(())
    }

    /// Bot `bh`'s own sources compiled again, migrated from its bot API; why not, as its owner reads it, for a script
    /// that does not compile so.
    fn migrate_own(&self, bh: &Behind) -> Result<Result<Compiled, String>, CallError<Error>> {
        let api: Vec<(String, i32)> = bh.sources.iter().map(|(p, _)| (p.clone(), bh.api)).collect();
        let c = match self.compiler.recompile(&bh.sources, &api, &bh.entry) {
            Ok(c) => c,
            Err(Error::Hosted(e)) if e.error() == hosted_refused::COMPILE => {
                return Ok(Err(format!("{}{}", e.message(), first_error(&e))));
            }
            Err(e) => return Err(CallError::Failed(e)),
        };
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
        Ok(Ok(Compiled::new(c.ir, sha256, c.interests, Vec::new(), sources).map_err(CallError::Failed)?))
    }
}

/// Whether refusal `e` is the script's: it does not compile, or compiles past the compiler's bounds.
fn not_compiling(e: &HostedRefused) -> bool {
    e.error() == hosted_refused::COMPILE || e.error() == hosted_refused::TOO_BIG
}

/// A compile's first error, as `"file: message"`; the refusal's message for none listed.
fn error_of(e: &HostedRefused) -> String {
    match first_error(e).strip_prefix(": ") {
        Some(first) => first.to_string(),
        None => e.message().to_string(),
    }
}

/// A compile's first error, as `": file: message"`; "" for none.
pub fn first_error(e: &HostedRefused) -> String {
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

/// An error as the log shows it: a refusal by its message.
fn shown_error(e: &Error) -> String {
    match e {
        Error::Hosted(h) => h.message().to_string(),
        other => format!("{other:?}"),
    }
}
