//! `BotCompiler`: the bot-lang compiler as the website runs it for a hosted bot's assign (docs/hosted-engine.md §12.2):
//! `bot-lang-compile` in a process of its own for each compile, given the user's files and the entry on its standard
//! input, at most so many at once and one a user (a compile past them is refused as [`hosted_refused::COMPILER`], a
//! user's second as 429 `rate_limited`), each killed past its seconds and held to its heap (`--memory-mib`, which the
//! compiler counts and past which it exits [`EXIT_MEMORY`]) and its CPU seconds (`--cpu-seconds`), its request at most
//! [`REQUEST_MOST`] bytes, its answer read up to [`ANSWER_MOST`] and its IR at most [`IR_MOST`] bytes (413
//! `too_big`). A compile past its time or memory is the script's
//! error (422 `compile`). A file of an earlier bot API is migrated first, by the compiler (docs/hosted-engine.md
//! §12.4): one a migration cannot rewrite is the script's error too. A compiler of another bot API than
//! [`hosted_bots::API`], which the engine of this build runs, is refused as [`hosted_refused::COMPILER`].
//! A deliberate deviation (design §2, D-hosted-engine).
//!
//! An error's fields (`file`, `at`, `end`, `message`) are in that order: Java's `Map.of` iterates them in an order
//! drawn at each JVM's start.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use fastrsc_admin::accounts::Error;
use fastrsc_admin::hosted_bots;
use fastrsc_admin::hosted_refused::{self, HostedRefused};
use fastrsc_admin::json::Value as Detail;
use fastrsc_map::json::{Node, Value};
use fastrsc_server::fault::{Fault, Kind};

use crate::site_settings::Hosted;

/// The most bytes of a compile's answer.
pub const ANSWER_MOST: usize = 64 << 20;
/// The most bytes of a request, as the compiler reads them.
pub const REQUEST_MOST: usize = 8 << 20;
/// The most bytes of a script's IR: a world's link to its engine carries a program in one frame of 16 MiB at most.
pub const IR_MOST: usize = 4 << 20;
/// The compiler's exit past its memory.
pub const EXIT_MEMORY: i32 = 3;
/// The exit of a process the kernel ended past its CPU time: 128 and SIGXCPU, or SIGKILL past the hard limit.
const EXIT_XCPU: i32 = 128 + 24;
const EXIT_KILLED: i32 = 128 + 9;

/// A script compiled: its IR, what its bot cares about, the files its code is in, its entry's first, and the texts of
/// those a migration changed, by path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compiled {
    pub ir: String,
    pub interests: i32,
    pub files: Vec<String>,
    pub migrated: Vec<(String, String)>,
}

/// A file a migration cannot rewrite: the bot API version it stays at, where, in UTF-16 units, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stuck {
    pub file: String,
    pub version: i32,
    pub at: i32,
    pub end: i32,
    pub message: String,
}

impl Stuck {
    /// As its owner reads it.
    pub fn why(&self) -> String {
        format!("Stuck at bot API version {}: {}", self.version, self.message)
    }
}

/// Files migrated: the texts the migrations changed, by path, and those they could not rewrite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Migrated {
    pub migrated: Vec<(String, String)>,
    pub stuck: Vec<Stuck>,
}

/// `Semaphore(atOnce)`.
struct Slots {
    free: Mutex<i32>,
    freed: Condvar,
}

impl Slots {
    fn try_acquire(&self) -> bool {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        if *free > 0 {
            *free -= 1;
            true
        } else {
            false
        }
    }

    fn acquire(&self) {
        let mut free = self.free.lock().unwrap_or_else(PoisonError::into_inner);
        while *free <= 0 {
            free = self.freed.wait(free).unwrap_or_else(PoisonError::into_inner);
        }
        *free -= 1;
    }

    fn release(&self) {
        *self.free.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.freed.notify_one();
    }
}

/// A slot held until dropped.
struct Slot<'a>(&'a Slots);

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        self.0.release();
    }
}

pub struct BotCompiler {
    settings: Hosted,
    slots: Slots,
    compiling: Mutex<HashSet<i64>>,
}

impl BotCompiler {
    pub fn new(settings: Hosted) -> BotCompiler {
        let slots = Slots { free: Mutex::new(settings.at_once), freed: Condvar::new() };
        BotCompiler { settings, slots, compiling: Mutex::new(HashSet::new()) }
    }

    /// User `user`'s `files` compiled from `entry`; refused as [`hosted_refused::COMPILE`] with its errors, past its
    /// time or its memory; as 429 `rate_limited` while another of the user's runs; as 413 `too_big` past
    /// [`REQUEST_MOST`]; and as [`hosted_refused::COMPILER`] with no compiler set, every slot taken, or a compiler
    /// that failed.
    pub fn compile(
        &self,
        user: i64,
        files: &[(String, String)],
        api: &[(String, i32)],
        entry: &str,
    ) -> Result<Compiled, Error> {
        let compiler = self.compiler()?;
        let request = request(files, api, Some(entry))?;
        if !self.compiling.lock().unwrap_or_else(PoisonError::into_inner).insert(user) {
            return Err(Error::Hosted(HostedRefused::of(
                429,
                "rate_limited",
                "a compile of yours is running: try again once it is done",
            )));
        }
        let out = (|| {
            if !self.slots.try_acquire() {
                return Err(unavailable("the compiler is busy: try again shortly"));
            }
            let _slot = Slot(&self.slots);
            compiled(&answer(&self.run(compiler, &request, entry)?)?, entry)
        })();
        self.compiling.lock().unwrap_or_else(PoisonError::into_inner).remove(&user);
        out
    }

    /// As [`BotCompiler::compile`], for a deploy's migration of what is stored: no user's, waiting for a slot.
    /// Refused as `compile` is but for the user's and the slots' limits.
    pub fn recompile(&self, files: &[(String, String)], api: &[(String, i32)], entry: &str) -> Result<Compiled, Error> {
        let compiler = self.compiler()?;
        let request = request(files, api, Some(entry))?;
        self.slots.acquire();
        let _slot = Slot(&self.slots);
        compiled(&answer(&self.run(compiler, &request, entry)?)?, entry)
    }

    /// `files`, of the bot API versions `api` names, migrated to [`hosted_bots::API`], waiting for a slot.
    pub fn migrate(&self, files: &[(String, String)], api: &[(String, i32)]) -> Result<Migrated, Error> {
        let compiler = self.compiler()?;
        let request = request(files, api, None)?;
        self.slots.acquire();
        let _slot = Slot(&self.slots);
        let a = answer(&self.run(compiler, &request, "")?)?;
        Ok(Migrated { migrated: migrated(&a)?, stuck: stuck(&a)? })
    }

    fn compiler(&self) -> Result<&Path, Error> {
        self.settings
            .compiler
            .as_deref()
            .ok_or_else(|| unavailable("this site compiles no bots: site.bot_compiler is not set"))
    }

    fn run(&self, compiler: &Path, request: &[u8], entry: &str) -> Result<Vec<u8>, Error> {
        let mut p = Command::new(compiler)
            .arg("--memory-mib")
            .arg(self.settings.mib.to_string())
            .arg("--cpu-seconds")
            .arg(self.settings.seconds.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| unavailable(&format!("the compiler did not start: {e}")))?;
        let ran = (|| {
            let mut stdout = p.stdout.take().expect("a piped standard output");
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(read_all(&mut stdout));
            });
            if let Some(mut stdin) = p.stdin.take() {
                // A compiler that ended before reading its request: its exit says why.
                let _ = stdin.write_all(request);
            }
            let wait = Duration::from_secs(self.settings.seconds.max(0) as u64);
            let answer = match rx.recv_timeout(wait) {
                Ok(Ok(a)) => a,
                Ok(Err(e)) => {
                    return Err(unavailable(&format!(
                        "the compiler's answer was not read: java.io.UncheckedIOException: {e}"
                    )));
                }
                Err(_) => return Err(self.too_long(entry)),
            };
            let Some(status) = wait_for(&mut p, wait) else { return Err(self.too_long(entry)) };
            let exit = exit_value(status);
            if exit == EXIT_MEMORY {
                return Err(script_error(
                    entry,
                    &format!("The script needs more than {} MiB to compile.", self.settings.mib),
                ));
            }
            if exit == EXIT_XCPU || exit == EXIT_KILLED {
                return Err(self.too_long(entry));
            }
            match answer {
                Some(a) if exit == 0 => Ok(a),
                _ => Err(unavailable(&format!("the compiler failed (exit {exit})"))),
            }
        })();
        let _ = p.kill();
        let _ = p.wait();
        ran
    }

    fn too_long(&self, entry: &str) -> Error {
        script_error(entry, &format!("The script takes more than {} s to compile.", self.settings.seconds))
    }
}

/// `Process.waitFor(timeout)`: the exit, none past `wait`.
fn wait_for(p: &mut std::process::Child, wait: Duration) -> Option<ExitStatus> {
    let until = Instant::now() + wait;
    loop {
        if let Ok(Some(s)) = p.try_wait() {
            return Some(s);
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `Process.exitValue()`: a process a signal ended exits 128 and the signal.
fn exit_value(s: ExitStatus) -> i32 {
    s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0))
}

/// The process's answer, none past [`ANSWER_MOST`] bytes.
fn read_all(r: &mut impl Read) -> std::io::Result<Option<Vec<u8>>> {
    let mut b = Vec::new();
    r.take(ANSWER_MOST as u64 + 1).read_to_end(&mut b)?;
    Ok(if b.len() > ANSWER_MOST { None } else { Some(b) })
}

fn request(files: &[(String, String)], api: &[(String, i32)], entry: Option<&str>) -> Result<Vec<u8>, Error> {
    let mut r = vec![
        ("files".to_string(), Value::Object(files.iter().map(|(p, t)| (p.clone(), Value::str(t.as_str()))).collect())),
        ("api".to_string(), Value::Object(api.iter().map(|(p, v)| (p.clone(), Value::Int(i64::from(*v)))).collect())),
    ];
    if let Some(e) = entry {
        r.push(("entry".to_string(), Value::str(e)));
    }
    let request = Value::Object(r).to_json().into_bytes();
    if request.len() > REQUEST_MOST {
        return Err(Error::Hosted(HostedRefused::of(
            413,
            hosted_refused::TOO_BIG,
            format!("the files are more than {REQUEST_MOST} bytes to compile"),
        )));
    }
    Ok(request)
}

/// The compiler's answer, of the bot API this website's engine runs.
fn answer(bytes: &[u8]) -> Result<Node, Error> {
    let a = Node::parse(&String::from_utf8_lossy(bytes)).map_err(|e| thrown(e.class(), format!("{e:?}")))?;
    let api = a.path("api").as_int_or(-1);
    if api != hosted_bots::API {
        return Err(unavailable(&format!(
            "the compiler is of bot API version {api}, the engine of {}",
            hosted_bots::API
        )));
    }
    Ok(a)
}

/// A runtime exception Java lets through: Jackson's, or the `NullPointerException` of a field the answer lacks.
fn thrown(class: &'static str, message: String) -> Error {
    Error::Thrown(Fault::new(Kind::Runtime, class, Some(message)))
}

fn field<'a>(n: &'a Node, name: &str) -> Result<&'a Node, Error> {
    n.get(name).ok_or_else(|| Error::Thrown(Fault::null_pointer()))
}

fn element(n: &Node, i: usize) -> Result<&Node, Error> {
    n.get_index(i).ok_or_else(|| Error::Thrown(Fault::null_pointer()))
}

fn string(n: &Node) -> Result<String, Error> {
    n.as_string().map_err(|e| thrown("tools.jackson.databind.exc.JsonNodeException", e.0))
}

fn int(n: &Node) -> Result<i32, Error> {
    n.as_int().map_err(|e| thrown("tools.jackson.databind.exc.JsonNodeException", e.0))
}

fn migrated(a: &Node) -> Result<Vec<(String, String)>, Error> {
    let mut out = Vec::new();
    for (k, v) in field(a, "migrated")?.properties() {
        out.push((k.clone(), string(v)?));
    }
    Ok(out)
}

fn stuck(a: &Node) -> Result<Vec<Stuck>, Error> {
    let mut out = Vec::new();
    for e in a.path("stuck").elements() {
        out.push(Stuck {
            file: string(element(e, 0)?)?,
            version: int(element(e, 1)?)?,
            at: int(element(e, 2)?)?,
            end: int(element(e, 3)?)?,
            message: string(element(e, 4)?)?,
        });
    }
    Ok(out)
}

fn error(file: String, at: i32, end: i32, message: String) -> Detail {
    Detail::Map(vec![
        ("file".to_string(), Detail::Str(file)),
        ("at".to_string(), Detail::Long(i64::from(at))),
        ("end".to_string(), Detail::Long(i64::from(end))),
        ("message".to_string(), Detail::Str(message)),
    ])
}

fn compiled(a: &Node, entry: &str) -> Result<Compiled, Error> {
    let mut errors = Vec::new();
    for s in stuck(a)? {
        let why = s.why();
        errors.push(error(s.file, s.at, s.end, why));
    }
    for e in a.path("errors").elements() {
        errors.push(error(
            string(element(e, 0)?)?,
            int(element(e, 1)?)?,
            int(element(e, 2)?)?,
            string(element(e, 3)?)?,
        ));
    }
    if !errors.is_empty() {
        return Err(Error::Hosted(HostedRefused::new(
            422,
            hosted_refused::COMPILE,
            format!("the script does not compile: {} errors", errors.len()),
            vec![("errors".to_string(), Detail::List(errors))],
        )));
    }
    let mut files = Vec::new();
    for f in field(a, "files")?.elements() {
        files.push(string(f)?);
    }
    if files.is_empty() {
        files.push(entry.to_string());
    }
    let ir = string(field(a, "ir")?)?;
    if ir.len() > IR_MOST {
        return Err(Error::Hosted(HostedRefused::new(
            413,
            hosted_refused::TOO_BIG,
            format!("the script compiles to more than {IR_MOST} bytes"),
            Vec::new(),
        )));
    }
    Ok(Compiled { ir, interests: int(field(a, "interests")?)?, files, migrated: migrated(a)? })
}

/// A compile refused for what the script asks of the compiler, as one error of its entry.
fn script_error(entry: &str, message: &str) -> Error {
    Error::Hosted(HostedRefused::new(
        422,
        hosted_refused::COMPILE,
        message,
        vec![("errors".to_string(), Detail::List(vec![error(entry.to_string(), 0, 0, message.to_string())]))],
    ))
}

fn unavailable(message: &str) -> Error {
    Error::Hosted(HostedRefused::of(503, hosted_refused::COMPILER, message))
}
