//! The child's end of the replay harness's control protocol: the server contract a replay drives
//! (record/replay design §4.4) as requests on standard input and answers on standard output, for a
//! server that runs as a process of its own. The harness's end, and the protocol's definition, is
//! `harness/src/main/java/fastrsc/harness/replay/ControlProtocol.java`; this crate is held to a
//! conversation recorded from the Java host of that file (`tests/vectors`, `tests/session.rs`).
//!
//! # The child
//!
//! `rrec verify --target process:<executable> [--target-arg A]…` starts the child with that command
//! line and nothing of the protocol's own. Standard input carries requests, standard output answers
//! and nothing else, standard error the child's log. The game's bytes do not travel here: the harness
//! connects over loopback TCP to the port [`Target::port`] answers. When standard input ends the
//! harness is gone: [`serve`] closes the target and the child exits.
//!
//! # Encoding
//!
//! Integers are big-endian two's complement. A `bool` is one byte, 0 or 1. `bytes` is a `u32` length
//! and that many bytes; a `string` is `bytes` of UTF-8; a `map` is a `u32` count and that many pairs
//! of strings, in ascending order of the keys' bytes, no key twice ([`wire`]).
//!
//! # Handshake
//!
//! The harness writes four bytes, `R R T` and its version; the child answers `R R T` and its own
//! ([`VERSION`]). A child that reads anything else answers all the same and exits with status 2.
//!
//! # Requests and answers
//!
//! The harness sends one request and reads its answer before it sends the next. A request is a `u32`
//! length, then the opcode, a `u8`, and its arguments. An answer is a `u32` length, then a status, a
//! `u8`, and: for [`status::OK`] the result; for [`status::FAILED`] a `string`, the failure as one
//! line, which the harness reports word for word as the replay's FAILED detail; for
//! [`status::REFUSED`], which only `INIT` and `START` may answer, a `string`, why this child cannot
//! run what was asked, which the harness reports as the recording's REFUSED reason.
//!
//! | opcode | request | arguments | result |
//! |---|---|---|---|
//! | 0x01 | `DESCRIBE` | | `bytes` identity, `u32` needs |
//! | 0x02 | `INIT` | `map` environment | `u32` capabilities |
//! | 0x03 | `START` | `string` conf, `map` overrides | |
//! | 0x04 | `PORT` | | `i32` |
//! | 0x05 | `HOST_EXCLUSIVE` | `bool` on | |
//! | 0x06 | `TICK_ONCE` | `i64` timeoutMs | `bool` ran |
//! | 0x07 | `AWAIT_ACCEPTED` | `i32` clientPort, `i64` timeoutMs | `i32` ordinal |
//! | 0x08 | `AWAIT_ACCEPTS_QUEUED` | `i64` timeoutMs | |
//! | 0x09 | `WROTE_ON` | `i32` clientPort, `i64` totalBytes | |
//! | 0x0A | `CLOSED_ON` | `i32` clientPort | |
//! | 0x0B | `INIT_DIGEST` | | |
//! | 0x0C | `DIGEST` | | `bytes` |
//! | 0x0D | `DUMP` | | `string` |
//! | 0x0E | `SEED` | `i64` seed | |
//! | 0x0F | `SAVED` | | `bytes` |
//! | 0x10 | `FENCES` | `i32` clientPort | `i64` start, `i64` end, `i64` closing |
//! | 0x11 | `LOG_FILE` | | `string` |
//! | 0x12 | `STOP` | | |
//! | 0x13 | `CLOSE` | | |
//! | 0x14 | `LINK_OPEN` | | `i32` ordinal |
//! | 0x15 | `LINK_WRITE` | `i32` ordinal, `bytes` | |
//! | 0x16 | `LINK_READ` | `i32` ordinal | `bool` ended, `bytes` |
//! | 0x17 | `LINK_CLOSE` | `i32` ordinal | |
//! | 0x18 | `LINK_FENCES` | `i32` ordinal | `i64` start, `i64` end, `i64` closing |
//! | 0x19 | `LINK_TOKEN` | `string` username, `string` token | `bool` kept |
//!
//! `DESCRIBE` any number of times, `INIT` once, then `START`, the calls on the running server and
//! `STOP`, over again for each replay the harness gives the child, and `CLOSE`. [`serve`] keeps that
//! order: a call on a server that is not running, a second `INIT` and a `START` before `INIT` or
//! over a running server are answered FAILED without reaching the [`Target`]; `STOP` with nothing
//! running is OK. An opcode it does not know and arguments that do not parse are answered FAILED
//! too, and the conversation goes on.
//!
//! The `LINK_` calls carry a launcher link the server holds in memory (bot-transport §6.5), which a
//! recording holds as a connection from client port 1: [`Target::link_open`] opens one, its number the
//! server's next accept ordinal, and the others name it by that ordinal. Its bytes travel here, as
//! the requests' and the answers' `bytes`, not over a socket.

#![forbid(unsafe_code)]

pub mod wire;

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::process::ExitCode;

use wire::{Malformed, Reader, Writer};

/// The protocol's version: the handshake's fourth byte.
pub const VERSION: u8 = 2;

/// The handshake, from either side at this version.
pub const GREETING: [u8; 4] = [b'R', b'R', b'T', VERSION];

/// An answer's first byte.
pub mod status {
    pub const OK: u8 = 0;
    pub const FAILED: u8 = 1;
    pub const REFUSED: u8 = 2;
}

/// A request's first byte.
pub mod opcode {
    pub const DESCRIBE: u8 = 0x01;
    pub const INIT: u8 = 0x02;
    pub const START: u8 = 0x03;
    pub const PORT: u8 = 0x04;
    pub const HOST_EXCLUSIVE: u8 = 0x05;
    pub const TICK_ONCE: u8 = 0x06;
    pub const AWAIT_ACCEPTED: u8 = 0x07;
    pub const AWAIT_ACCEPTS_QUEUED: u8 = 0x08;
    pub const WROTE_ON: u8 = 0x09;
    pub const CLOSED_ON: u8 = 0x0A;
    pub const INIT_DIGEST: u8 = 0x0B;
    pub const DIGEST: u8 = 0x0C;
    pub const DUMP: u8 = 0x0D;
    pub const SEED: u8 = 0x0E;
    pub const SAVED: u8 = 0x0F;
    pub const FENCES: u8 = 0x10;
    pub const LOG_FILE: u8 = 0x11;
    pub const STOP: u8 = 0x12;
    pub const CLOSE: u8 = 0x13;
    pub const LINK_OPEN: u8 = 0x14;
    pub const LINK_WRITE: u8 = 0x15;
    pub const LINK_READ: u8 = 0x16;
    pub const LINK_CLOSE: u8 = 0x17;
    pub const LINK_FENCES: u8 = 0x18;
    pub const LINK_TOKEN: u8 = 0x19;

    /// A request's name, as the harness's failure lines have it.
    pub fn name(opcode: u8) -> String {
        let name = match opcode {
            DESCRIBE => "describe",
            INIT => "init",
            START => "start",
            PORT => "port",
            HOST_EXCLUSIVE => "hostExclusive",
            TICK_ONCE => "tickOnce",
            AWAIT_ACCEPTED => "awaitAccepted",
            AWAIT_ACCEPTS_QUEUED => "awaitAcceptsQueued",
            WROTE_ON => "wroteOn",
            CLOSED_ON => "closedOn",
            INIT_DIGEST => "initDigest",
            DIGEST => "digest",
            DUMP => "dump",
            SEED => "seed",
            SAVED => "saved",
            FENCES => "fences",
            LOG_FILE => "logFile",
            STOP => "stop",
            CLOSE => "close",
            LINK_OPEN => "linkOpen",
            LINK_WRITE => "linkWrite",
            LINK_READ => "linkRead",
            LINK_CLOSE => "linkClose",
            LINK_FENCES => "linkFences",
            LINK_TOKEN => "linkToken",
            other => return format!("opcode 0x{other:02X}"),
        };
        name.to_string()
    }
}

/// `DESCRIBE`'s needs: the child's worlds keep their rows on a Postgres server the harness is to start
/// and name in `INIT`'s `store_host` and `store_user`.
pub const NEEDS_POSTGRES: u32 = 1;
/// `INIT`'s capabilities: the child answers `SAVED`.
pub const HAS_SAVED: u32 = 1;
/// `INIT`'s capabilities: the child answers `FENCES`.
pub const HAS_FENCES: u32 = 2;
/// `INIT`'s capabilities: the child answers `LOG_FILE`.
pub const HAS_LOG_FILE: u32 = 4;

/// What the child is, before it is given anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    /// What a recording's META `jarSha256` would be had this build recorded it: 32 bytes that name the
    /// build. A replay whose META names them is a determinism replay, any other a differential one.
    pub identity: Vec<u8>,
    pub needs_postgres: bool,
}

/// Which optional calls the child has; the harness asks only for these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub saved: bool,
    pub fences: bool,
    pub log_file: bool,
}

impl Capabilities {
    pub fn bits(self) -> u32 {
        (if self.saved { HAS_SAVED } else { 0 })
            | (if self.fences { HAS_FENCES } else { 0 })
            | (if self.log_file { HAS_LOG_FILE } else { 0 })
    }
}

/// Why `INIT` or `START` did not do what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootError {
    /// It went wrong: the replay is FAILED, with this line.
    Failed(String),
    /// This child cannot run what was asked (a zone it has no rules for, a conf key it does not
    /// implement): the recording is REFUSED, with this reason.
    Refused(String),
}

/// A call's result, or the failure as one line: the replay is FAILED with it, word for word.
pub type Call<T> = Result<T, String>;

/// The server contract, as [`serve`] calls it: one implementation hosts one server at a time, `start`
/// then `stop`, over again. `serve` keeps the order, so `init` comes once and first, the calls between
/// `start` and `stop` find a server running, and `start` finds none.
///
/// Every value is the one the Java server's contract returns for the same call, byte for byte: that
/// is what makes a replay into this target comparable with one into the jar.
pub trait Target {
    fn describe(&mut self) -> Description;

    /// What holds for every server started here. The keys: `data_root`, the data root's directory;
    /// `log_dir`, where the server writes its own logs; `zone`, the IANA time zone id the server's
    /// calendar is to read, and `locale`, the BCP 47 tag it is to format in (the recording's, where its
    /// META names them, else the harness's own); `store_host` (`host:port`) and `store_user`, the
    /// Postgres server asked for in [`Description::needs_postgres`], on which each server started makes
    /// a scratch database of its own; `property.<name>`, a switch the harness sets as a JVM system
    /// property for a server in its own JVM (`property.fastrsc.view.live`), to ignore when unknown.
    fn init(&mut self, environment: &BTreeMap<String, String>) -> Result<Capabilities, BootError>;

    /// Boots one server: `conf` is the base conf file's path, `overrides` the settings laid over it,
    /// `boot_seed`, `clock_origin` and `server_port` (0: any free port on loopback) among them. Returns
    /// once the server listens and stands before its first tick.
    fn start(&mut self, conf: &str, overrides: &BTreeMap<String, String>) -> Result<(), BootError>;

    /// The TCP port the server listens on.
    fn port(&mut self) -> Call<i32>;

    /// The host alone decides when a tick runs, from now on: no tick but in [`Target::tick_once`].
    fn host_exclusive(&mut self, on: bool) -> Call<()>;

    /// Runs one tick, with the pass between ticks before it, and returns once it has ended, every byte
    /// it wrote handed to its connection. Before the tick, waits until the server has taken in what the
    /// harness told it of: for each connection named by [`Target::wrote_on`], that many bytes read off
    /// its socket and handled (or the connection closed), and for each named by [`Target::closed_on`],
    /// its close seen, after which the port is forgotten. `false`, with no tick run, when that and the
    /// tick take longer than `timeout_ms`.
    fn tick_once(&mut self, timeout_ms: i64) -> Call<bool>;

    /// Waits until the server has accepted the connection whose peer port is `client_port`, and returns
    /// the ordinal it gave it: 0 for the first accepted since `start`, 1 for the next. -1 when
    /// `timeout_ms` pass first.
    fn await_accepted(&mut self, client_port: i32, timeout_ms: i64) -> Call<i32>;

    /// Returns once every connection [`Target::await_accepted`] has answered for is queued for the pass
    /// between ticks that admits it, so that the next tick admits it; at once for a server that queues
    /// a connection before it answers for it.
    fn await_accepts_queued(&mut self, timeout_ms: i64) -> Call<()>;

    /// The harness has written `total_bytes` in all on the connection from `client_port`: the next tick
    /// waits for them. Returns at once; a later call for the port replaces the total.
    fn wrote_on(&mut self, client_port: i32, total_bytes: i64) -> Call<()>;

    /// The harness has closed its end of the connection from `client_port`: the next tick waits until
    /// the server has seen the close. Returns at once.
    fn closed_on(&mut self, client_port: i32) -> Call<()>;

    /// Keeps a digest of every tick from now on.
    fn init_digest(&mut self) -> Call<()>;

    /// The digest of the last finished tick, or of the world as it booted when none has run.
    fn digest(&mut self) -> Call<Vec<u8>>;

    /// The world's state as JSON.
    fn dump(&mut self) -> Call<String>;

    /// Seeds the server's random streams anew.
    fn seed(&mut self, seed: i64) -> Call<()>;

    /// Saves every player online, then every saved character's digest. Asked only with
    /// [`Capabilities::saved`].
    fn saved(&mut self) -> Call<Vec<u8>>;

    /// The last finished tick's outbound offsets on the connection from `client_port`: at the tick's
    /// start, after the pass between ticks, at its end, and 1 when the server had asked to close it by
    /// then, else 0; `[-1, -1, 0]` for a port no tick has seen. Asked only with
    /// [`Capabilities::fences`].
    fn fences(&mut self, client_port: i32) -> Call<[i64; 3]>;

    /// The running server's own log file. Asked only with [`Capabilities::log_file`].
    fn log_file(&mut self) -> Call<String>;

    /// Opens a launcher link in memory (bot-transport §6.5) and returns its number: the server's next
    /// accept ordinal, as a connection accepted then would have had.
    fn link_open(&mut self) -> Call<i32>;

    /// The client's `bytes` on link `ordinal`, preamble and HELLO first: each whole frame handled by the
    /// world before this returns.
    fn link_write(&mut self, ordinal: i32, bytes: &[u8]) -> Call<()>;

    /// What the server wrote on link `ordinal` since the last call, frame by frame as written; none once
    /// the link has ended and all of it was read.
    fn link_read(&mut self, ordinal: i32) -> Call<Option<Vec<u8>>>;

    /// The client closes link `ordinal`: its channels lost, in id order.
    fn link_close(&mut self, ordinal: i32) -> Call<()>;

    /// Link `ordinal`'s fences of the last finished tick, as [`Target::fences`] gives a connection's.
    /// Asked only with [`Capabilities::fences`].
    fn link_fences(&mut self, ordinal: i32) -> Call<[i64; 3]>;

    /// Keeps `token` as a launcher's session token of `username`'s user, as the launcher's sign-in
    /// mints one, for every realm and open for a day; false for no such account.
    fn link_token(&mut self, username: &str, token: &str) -> Call<bool>;

    /// Stops the running server and frees its port and its scratch database.
    fn stop(&mut self) -> Call<()>;

    /// The child is about to exit: `serve` has stopped the server if one ran.
    fn close(&mut self) {}
}

/// How a conversation ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The harness asked the child to close.
    Closed,
    /// The requests ended without a close: the harness is gone.
    HarnessGone,
    /// The handshake was not this version's.
    BadHandshake,
}

impl End {
    /// The status the child exits with.
    pub fn status(self) -> u8 {
        match self {
            End::Closed => 0,
            End::HarnessGone => 1,
            End::BadHandshake => 2,
        }
    }
}

fn ok() -> Writer {
    Writer::new().u8(status::OK)
}

fn failed(line: &str) -> Writer {
    Writer::new().u8(status::FAILED).string(line)
}

/// What became of one request.
enum Answer {
    Ok(Writer),
    Failed(String),
    Refused(String),
}

impl From<Malformed> for Answer {
    fn from(m: Malformed) -> Self {
        Answer::Failed(m.0)
    }
}

struct Session<'t, T: Target> {
    target: &'t mut T,
    initialised: bool,
    running: bool,
}

impl<T: Target> Session<'_, T> {
    fn stop(&mut self) -> Call<()> {
        if !self.running {
            return Ok(());
        }
        self.running = false;
        self.target.stop()
    }

    fn close(&mut self) {
        if let Err(line) = self.stop() {
            eprintln!("replay-control: the server did not stop: {line}");
        }
        self.target.close();
    }

    /// Parses `request`'s arguments and makes the call; a parse failure names the request.
    fn answer(&mut self, op: u8, request: &[u8]) -> Answer {
        let mut reader = Reader::new(request);
        let read = reader.u8().and_then(|_| self.dispatch(op, &mut reader));
        match read {
            Err(m) => Answer::Failed(format!("the request {} does not parse: {}", opcode::name(op), m.0)),
            Ok(a) => a,
        }
    }

    fn dispatch(&mut self, op: u8, r: &mut Reader<'_>) -> Result<Answer, Malformed> {
        fn call<V>(result: Call<V>, write: impl FnOnce(Writer, V) -> Writer) -> Answer {
            match result {
                Ok(v) => Answer::Ok(write(ok(), v)),
                Err(line) => Answer::Failed(line),
            }
        }
        fn boot<V>(result: Result<V, BootError>, write: impl FnOnce(Writer, V) -> Writer) -> Answer {
            match result {
                Ok(v) => Answer::Ok(write(ok(), v)),
                Err(BootError::Failed(line)) => Answer::Failed(line),
                Err(BootError::Refused(reason)) => Answer::Refused(reason),
            }
        }
        fn not_running(op: u8) -> Answer {
            Answer::Failed(format!("{}: no server runs in this process", opcode::name(op)))
        }
        let known = (opcode::DESCRIBE..=opcode::LINK_TOKEN).contains(&op);
        if !known {
            return Ok(Answer::Failed(format!("unknown {}", opcode::name(op))));
        }
        let t = &mut *self.target;
        Ok(match op {
            opcode::DESCRIBE => {
                r.end()?;
                let d = t.describe();
                Answer::Ok(ok().bytes(&d.identity).u32(if d.needs_postgres { NEEDS_POSTGRES } else { 0 }))
            }
            opcode::INIT => {
                let environment = r.map()?;
                r.end()?;
                if self.initialised {
                    return Ok(Answer::Failed("initialised already".to_string()));
                }
                let answer = boot(t.init(&environment), |w, c| w.u32(c.bits()));
                self.initialised = matches!(answer, Answer::Ok(_));
                answer
            }
            opcode::START => {
                let conf = r.string()?;
                let overrides = r.map()?;
                r.end()?;
                if !self.initialised {
                    return Ok(Answer::Failed("init first".to_string()));
                }
                if self.running {
                    return Ok(Answer::Failed("a server is running; stop it first".to_string()));
                }
                let answer = boot(t.start(&conf, &overrides), |w, ()| w);
                self.running = matches!(answer, Answer::Ok(_));
                answer
            }
            opcode::STOP => {
                r.end()?;
                call(self.stop(), |w, ()| w)
            }
            opcode::CLOSE => {
                r.end()?;
                self.close();
                Answer::Ok(ok())
            }
            opcode::PORT => {
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.port(), Writer::i32)
            }
            opcode::HOST_EXCLUSIVE => {
                let on = r.bool()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.host_exclusive(on), |w, ()| w)
            }
            opcode::TICK_ONCE => {
                let timeout_ms = r.i64()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.tick_once(timeout_ms), Writer::bool)
            }
            opcode::AWAIT_ACCEPTED => {
                let client_port = r.i32()?;
                let timeout_ms = r.i64()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.await_accepted(client_port, timeout_ms), Writer::i32)
            }
            opcode::AWAIT_ACCEPTS_QUEUED => {
                let timeout_ms = r.i64()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.await_accepts_queued(timeout_ms), |w, ()| w)
            }
            opcode::WROTE_ON => {
                let client_port = r.i32()?;
                let total_bytes = r.i64()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.wrote_on(client_port, total_bytes), |w, ()| w)
            }
            opcode::CLOSED_ON => {
                let client_port = r.i32()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.closed_on(client_port), |w, ()| w)
            }
            opcode::INIT_DIGEST => {
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.init_digest(), |w, ()| w)
            }
            opcode::DIGEST => {
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.digest(), |w, d| w.bytes(&d))
            }
            opcode::DUMP => {
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.dump(), |w, d| w.string(&d))
            }
            opcode::SEED => {
                let seed = r.i64()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.seed(seed), |w, ()| w)
            }
            opcode::SAVED => {
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.saved(), |w, s| w.bytes(&s))
            }
            opcode::FENCES => {
                let client_port = r.i32()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.fences(client_port), |w, f| w.i64(f[0]).i64(f[1]).i64(f[2]))
            }
            opcode::LOG_FILE => {
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.log_file(), |w, l| w.string(&l))
            }
            opcode::LINK_OPEN => {
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.link_open(), Writer::i32)
            }
            opcode::LINK_WRITE => {
                let ordinal = r.i32()?;
                let bytes = r.bytes()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.link_write(ordinal, bytes), |w, ()| w)
            }
            opcode::LINK_READ => {
                let ordinal = r.i32()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.link_read(ordinal), |w, read| match read {
                    Some(b) => w.bool(false).bytes(&b),
                    None => w.bool(true).bytes(&[]),
                })
            }
            opcode::LINK_CLOSE => {
                let ordinal = r.i32()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.link_close(ordinal), |w, ()| w)
            }
            opcode::LINK_FENCES => {
                let ordinal = r.i32()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.link_fences(ordinal), |w, f| w.i64(f[0]).i64(f[1]).i64(f[2]))
            }
            opcode::LINK_TOKEN => {
                let username = r.string()?;
                let token = r.string()?;
                r.end()?;
                if !self.running {
                    return Ok(not_running(op));
                }
                call(t.link_token(&username, &token), Writer::bool)
            }
            _ => unreachable!("every known opcode has an arm"),
        })
    }
}

/// Serves `target` to the harness at the other end of the streams, one request at a time, until it
/// asks to close or its requests end; either way the server is stopped, if one runs, and
/// [`Target::close`] called. An error is the streams': a read or write that failed, or bytes that are
/// no frame, after which the two sides are out of step.
pub fn serve<T: Target>(mut input: impl Read, mut output: impl Write, target: &mut T) -> io::Result<End> {
    let theirs = wire::read_greeting(&mut input)?;
    output.write_all(&GREETING)?;
    output.flush()?;
    if theirs != GREETING {
        return Ok(End::BadHandshake);
    }
    let mut session = Session { target, initialised: false, running: false };
    loop {
        let request = match wire::read_frame(&mut input) {
            Ok(Some(request)) => request,
            Ok(None) => {
                session.close();
                return Ok(End::HarnessGone);
            }
            Err(e) => {
                session.close();
                return Err(e);
            }
        };
        let op = request[0];
        let answer = match session.answer(op, &request) {
            Answer::Ok(w) => w,
            Answer::Failed(line) => failed(&line),
            Answer::Refused(reason) => Writer::new().u8(status::REFUSED).string(&reason),
        };
        answer.frame(&mut output)?;
        if op == opcode::CLOSE {
            return Ok(End::Closed);
        }
    }
}

/// [`serve`] on the process's standard input and output, for a `main` to return: the status the
/// protocol gives each end, and 1 with a line on standard error when the streams broke.
///
/// Nothing else in the process may write to standard output: a server's own prints go to standard
/// error.
pub fn serve_stdio<T: Target>(mut target: T) -> ExitCode {
    match serve(io::stdin().lock(), io::stdout().lock(), &mut target) {
        Ok(end) => ExitCode::from(end.status()),
        Err(e) => {
            eprintln!("replay-control: the harness's requests broke off: {e}");
            ExitCode::from(1)
        }
    }
}
