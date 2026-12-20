//! The runtime as the lab's pages run it (web/frontend/src/lab/bots/lang/machine.ts): its exports to JavaScript,
//! built for WebAssembly alone, in the module the compiler is in (compile/). They are here, and not in that crate,
//! so that the interpreter that runs on the page's host is built as this crate is, for speed. A program is loaded
//! from its IR and a bot started on it, each held here by a number; a tick runs one bot. The page writes at
//! `run_input(len)` and reads at `run_output()`, `run_output_len()` bytes.
//!
//! What a script asks of the game (`Host`) the page answers, in TypeScript for now: each call is written to a buffer
//! and handed to the import `host_call`, which answers into the buffer `reply(len)` gave it and returns the answer's
//! length. A value crosses as a tag and its content (`put`, `Reader::value`); a command's packet stays the page's, by
//! a number it gives, and the page is told when no command holds it any more (`host_drop`).
//!
//! - `run_names` writes the names the calls go by, as JSON: facts, commands, comparisons and def kinds, each by its
//!   index.
//! - `kind_name(len)` gives a buffer for a kind of handle's name, `kind_add()` its number from then on.
//! - `run_load` takes a program's IR and returns its number, or -1 and writes why.
//! - `run_start(program, from_program, from_bot)` starts a bot, its character's name at `run_input`, and returns its
//!   number, or -1 and writes the fault (`{"at", "end", "file", "message"}`); with `from_bot` not negative, the
//!   variables it still declares are that bot's (`Machine::restart`), its memory too; else its memory is the store's
//!   of its name.
//! - `run_tick(program, bot)` runs a tick, traced, and writes its result (`put_outcome`), a packet as its number;
//!   its memory saved and its requests of `memory.user` sent where it stands. `run_world_tick()` ends the world's
//!   tick for memory (`MemoryStore::end_tick`).
//! - Memory (mem.rs's `MemStore`, a kind 0 a bot's of the name, 1 the world's, 2 the user's): `run_memory_reset()`
//!   empties it; `run_memory_load(kind)` sets one, its name and bytes at `run_input` (`memory_input`), and returns 1,
//!   or 0 for bytes that are not the format; `run_memory_clear(kind)` empties one, the name at `run_input`, a bot's
//!   live memory too; `run_memory_changed()` writes the parts changed since it was last asked: a count, then each
//!   one's kind, name and bytes; `run_memory_shown(kind)` writes a part's entries, the name at `run_input`: a count,
//!   then each key and its value as `mem::show` writes it.
//! - `run_profile(on)` has the ticks keep their nodes, or not; `run_profiled(program)` writes the last tick's.
//! - `run_state(program, bot, mutable)` writes the bot's variables (`mutable` 1) or constants (0): a count, then each
//!   one's key (`file#name`) and value. `run_shown(program, bot)` writes its variables as JSON, each as a template
//!   shows it.
//! - `run_free_bot`, `run_free_program`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::api::{Command, CompareOp, DEF_KINDS, Name};
use crate::mem::{BotImage, Kv, MemStore, MemoryStore, Shared};
use crate::text::json_str;
use crate::walks::{self, Flight};
use crate::{
    Bot, Changed, Cx, Host, Inputs, Machine, Made, MarkKind, Operand, Other, Outcome, Program, Site, Test, Vals, Value,
    Watch, Watched,
};

#[link(wasm_import_module = "host")]
unsafe extern "C" {
    /// The page's answer to the call at `ptr`, `len` bytes of it: written where `reply` says before this returns, and
    /// this many bytes.
    fn host_call(ptr: *const u8, len: usize) -> usize;
    /// No command holds the packet any more.
    fn host_drop(packet: u32);
    /// The page says input `key`'s version now, by `run_version`, before this returns.
    fn host_version(key: u32);
}

/// A packet of the page's, by the number the page gave it: dropped there with the last command that holds it.
struct Slot(u32);

impl Drop for Slot {
    fn drop(&mut self) {
        // SAFETY: an import of no arguments but a number, which the page reads.
        unsafe { host_drop(self.0) }
    }
}

#[derive(Clone)]
struct Packet(Rc<Slot>);

#[derive(Default)]
struct Run {
    machine: Option<Machine<Packet>>,
    programs: Vec<Option<Program>>,
    bots: Vec<Option<Bot<Packet>>>,
    /// By bot, what its last tick's run read from (`run_changed`).
    watches: Vec<Watch>,
    /// By bot, its character's name and its program, for its memory.
    names: Vec<(String, u32)>,
    bridge: Bridge,
}

thread_local! {
    static RUN: RefCell<Run> = RefCell::new(Run::default());
    /// What the page wrote at `run_input`, and what it reads at `run_output`.
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// The page's answer to the call being made.
    static REPLY: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// The kinds of handle, by number: named once each, and never forgotten.
    static KINDS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    static KIND: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// What the page said its answers took beside the tick's work (`run_aside`), not yet asked for (`Host::aside`).
    static ASIDE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// What the page said of the answer to the call being made (`run_said`), not yet asked for (`Host::said`).
    static SAID: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
    /// The inputs the page said its answers were read from (`run_dep`), not yet asked for (`Inputs::depended`).
    static DEPS: RefCell<Vec<(u64, u64)>> = const { RefCell::new(Vec::new()) };
    /// The version the page last told (`run_version`).
    static VERSION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The page's answer to the call being made was read from input `key`, at this version.
#[unsafe(no_mangle)]
pub extern "C" fn run_dep(key: u32, hi: u32, lo: u32) {
    DEPS.with_borrow_mut(|d| d.push((key as u64, (hi as u64) << 32 | lo as u64)));
}

/// The page's answer to `host_version`.
#[unsafe(no_mangle)]
pub extern "C" fn run_version(hi: u32, lo: u32) {
    VERSION.set((hi as u64) << 32 | lo as u64);
}

impl Inputs for Bridge {
    fn depended(&mut self, out: &mut Vec<(u64, u64)>) {
        DEPS.with_borrow_mut(|d| out.append(d));
    }

    fn version(&mut self, key: u64) -> u64 {
        // SAFETY: an import of no arguments but a number, which the page reads.
        unsafe { host_version(key as u32) }
        VERSION.get()
    }
}

/// Whether a tick of `bot` that may take `limit` units would run its script again for what its last run read from
/// (`Watch::changed_within`): -1 for no; else the first read that changed, a fact as its name's number and above it
/// its handle's kind and one, a command as `1 << 24` and its number, and `2 << 24` for a run that read from more
/// than a tick is skipped by.
#[unsafe(no_mangle)]
pub extern "C" fn run_changed(bot: u32, limit: u32) -> i32 {
    RUN.with_borrow_mut(|run| {
        let Run { watches, bridge, .. } = run;
        let Some(watch) = watches.get(bot as usize) else { return 2 << 24 };
        match watch.changed_within(bridge, limit) {
            None => -1,
            Some(Changed::Fact { on, name }) => (on.map_or(0, |k| k as i32 + 1) << 8) | name as i32,
            Some(Changed::Command(c)) => 1 << 24 | c as i32,
            Some(Changed::Blind) => 2 << 24,
        }
    })
}

/// The page's answer to the call being made took `units` beside the tick's work: a new route's price. Shown where
/// the tick asked for it (`Outcome::costs`).
#[unsafe(no_mangle)]
pub extern "C" fn run_aside(units: u32) {
    ASIDE.set(ASIDE.get().saturating_add(units));
}

/// The page says something of its answer to the call being made, for the tick's trace to note at the call
/// (`Host::said`): `len` bytes of UTF-8, which it writes where this points.
#[unsafe(no_mangle)]
pub extern "C" fn run_said(len: usize) -> *mut u8 {
    SAID.with_borrow_mut(|s| s.insert(vec![0; len]).as_mut_ptr())
}

/// The walk of `tiles` tiles and the walk in flight of `sent`, cut from it at `from` (`walks::Flight`; none with
/// `flight` 0), as the page wrote them into `run_input`: each tile its x and y, an i32 each.
fn walk_input<T>(
    tiles: usize,
    sent: usize,
    from: usize,
    flight: u32,
    f: impl FnOnce(&[i32], Option<Flight>) -> T,
) -> T {
    INPUT.with_borrow(|input| {
        let ints: Vec<i32> = input.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let (walk, rest) = ints.split_at(2 * tiles);
        f(walk, (flight != 0).then_some(Flight { tiles: &rest[..2 * sent], from }))
    })
}

/// What a walk sends this tick (`walks::cut`), the bot on (x, y): whether it is sent, and as the output (`run_output`) the
/// tiles of it the packet holds, from and to, a u32 each.
#[unsafe(no_mangle)]
pub extern "C" fn walk_cut(tiles: usize, sent: usize, from: usize, flight: u32, x: i32, y: i32, walking: u32) -> u32 {
    let cut = walk_input(tiles, sent, from, flight, |walk, f| walks::cut(walk, (x, y), f, walking != 0));
    with_output(|out| {
        out.clear();
        out.extend_from_slice(&(cut.tiles.start as u32).to_le_bytes());
        out.extend_from_slice(&(cut.tiles.end as u32).to_le_bytes());
    });
    cut.send as u32
}

/// Whether the bot on (x, y) follows the stretch (`walks::follows`), on its tile `at` when it was answered.
#[unsafe(no_mangle)]
pub extern "C" fn walk_follows(
    tiles: usize,
    sent: usize,
    from: usize,
    flight: u32,
    x: i32,
    y: i32,
    walking: u32,
    at: usize,
) -> u32 {
    walk_input(tiles, sent, from, flight, |walk, f| walks::follows(walk, at, (x, y), f, walking != 0)) as u32
}

/// Whether the walk ahead of the bot on (x, y) is clear (`walks::clear`): `run_input` holds the walk's `tiles` tiles,
/// then `doors` doors of four i32s each, then `bodies` tiles.
#[unsafe(no_mangle)]
pub extern "C" fn walk_clear(tiles: usize, doors: usize, bodies: usize, x: i32, y: i32) -> u32 {
    INPUT.with_borrow(|input| {
        let ints: Vec<i32> = input.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let (walk, rest) = ints.split_at(2 * tiles);
        let (d, b) = rest.split_at(4 * doors);
        walks::clear(walk, (x, y), d, &b[..2 * bodies]) as u32
    })
}

fn with_output<T>(f: impl FnOnce(&mut Vec<u8>) -> T) -> T {
    OUTPUT.with_borrow_mut(f)
}

#[unsafe(no_mangle)]
pub extern "C" fn run_input(len: usize) -> *mut u8 {
    INPUT.with_borrow_mut(|input| {
        input.clear();
        input.resize(len, 0);
        input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run_output() -> *const u8 {
    OUTPUT.with_borrow(|out| out.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn run_output_len() -> usize {
    OUTPUT.with_borrow(|out| out.len())
}

/// Where the page writes its answers: room for `len` bytes at least, what it has written there kept.
#[unsafe(no_mangle)]
pub extern "C" fn reply(len: usize) -> *mut u8 {
    REPLY.with_borrow_mut(|r| {
        if r.len() < len {
            r.resize(len, 0);
        }
        r.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn kind_name(len: usize) -> *mut u8 {
    KIND.with_borrow_mut(|k| {
        k.clear();
        k.resize(len, 0);
        k.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn kind_add() -> u32 {
    let name = KIND.with_borrow(|k| String::from_utf8_lossy(k).into_owned());
    KINDS.with_borrow_mut(|kinds| {
        kinds.push(Box::leak(name.into_boxed_str()));
        (kinds.len() - 1) as u32
    })
}

const UNDEF: u8 = 0;
const NULL: u8 = 1;
const FALSE: u8 = 2;
const TRUE: u8 = 3;
const NUM: u8 = 4;
const TEXT: u8 = 5;
const LIST: u8 = 6;
const HANDLE: u8 = 7;
const DEF: u8 = 8;
const CMD: u8 = 9;
const TICK: u8 = 10;

fn put_u32(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}

fn put_text(out: &mut Vec<u8>, s: &str) {
    put_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}

fn put_site(out: &mut Vec<u8>, s: Site) {
    put_u32(out, s.at);
    put_u32(out, s.end);
    put_u32(out, s.file);
}

/// A value as the page reads it.
/// A value as the page reads it; past `MAX_DEPTH` lists deep or `MAX_PUT` values, undefined.
fn put(out: &mut Vec<u8>, vals: &Vals<Packet>, v: &Value<Packet>) {
    let mut left = crate::api::MAX_PUT;
    put_in(out, vals, v, 0, &mut left)
}

fn put_in(out: &mut Vec<u8>, vals: &Vals<Packet>, v: &Value<Packet>, deep: u8, left: &mut u32) {
    if *left == 0 || deep > crate::api::MAX_DEPTH {
        out.push(UNDEF);
        return;
    }
    *left -= 1;
    match v {
        Value::Undef => out.push(UNDEF),
        Value::Null => out.push(NULL),
        Value::Bool(b) => out.push(if *b { TRUE } else { FALSE }),
        Value::Num(n) => {
            out.push(NUM);
            out.extend_from_slice(&n.to_le_bytes());
        }
        Value::Tick(t, _) => {
            out.push(TICK);
            out.extend_from_slice(&t.to_le_bytes());
        }
        Value::Handle { kind, id, .. } => {
            out.push(HANDLE);
            out.push(*kind);
            out.extend_from_slice(&id.to_le_bytes());
        }
        Value::Def { kind, id } => {
            out.push(DEF);
            out.push(*kind);
            out.extend_from_slice(&id.to_le_bytes());
        }
        Value::Mem { .. } | Value::Req(_) => {
            out.push(TEXT);
            put_text(out, if matches!(v, Value::Mem { .. }) { "[memory]" } else { "[request]" });
        }
        _ => {
            if let Some(s) = vals.str(v) {
                out.push(TEXT);
                put_text(out, s);
            } else if let Some(c) = vals.command(v) {
                out.push(CMD);
                out.push(c.cmd as u8);
                put_u32(out, c.packet.0.0);
                put_text(out, c.why);
                put_site(out, c.site);
            } else if let Some((map, items)) = vals.entries(v) {
                // As the page reads one: a Set as the list of its keys, a Map as the list of its [key, value] lists.
                out.push(LIST);
                let step = if map { 2 } else { 1 };
                put_u32(out, (items.len() / step) as u32);
                for e in items.chunks(step) {
                    if map {
                        out.push(LIST);
                        put_u32(out, 2);
                    }
                    for x in e {
                        put_in(out, vals, x, deep + 1, left);
                    }
                }
            } else {
                let n = vals.len(v).expect("a list");
                out.push(LIST);
                put_u32(out, n as u32);
                for i in 0..n {
                    put_in(out, vals, &vals.item(v, i), deep + 1, left);
                }
            }
        }
    }
}

fn put_args(out: &mut Vec<u8>, vals: &Vals<Packet>, args: &[Value<Packet>]) {
    put_u32(out, args.len() as u32);
    for a in args {
        put(out, vals, a);
    }
}

/// The page's answer, read in order.
struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn u8(&mut self) -> u8 {
        self.at += 1;
        self.b[self.at - 1]
    }

    fn bytes<const N: usize>(&mut self) -> [u8; N] {
        self.at += N;
        self.b[self.at - N..self.at].try_into().expect("an answer's bytes")
    }

    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.bytes())
    }

    fn f64(&mut self) -> f64 {
        f64::from_le_bytes(self.bytes())
    }

    fn text(&mut self) -> &'a str {
        let n = self.u32() as usize;
        self.at += n;
        std::str::from_utf8(&self.b[self.at - n..self.at]).expect("an answer's text, as UTF-8")
    }

    /// A value of the tick's, as the page answered it.
    fn value(&mut self, cx: &mut Cx<Packet>) -> Value<Packet> {
        match self.u8() {
            UNDEF => Value::Undef,
            NULL => Value::Null,
            FALSE => Value::Bool(false),
            TRUE => Value::Bool(true),
            NUM => Value::Num(self.f64()),
            TICK => Value::tick(self.f64()),
            TEXT => {
                let s = self.text();
                cx.text(s)
            }
            LIST => {
                let n = self.u32() as usize;
                let items: Vec<_> = (0..n).map(|_| self.value(cx)).collect();
                let start = cx.list_start();
                for v in items {
                    cx.push_item(v);
                }
                cx.list_from(start)
            }
            HANDLE => {
                let kind = self.u8();
                cx.handle(kind, u64::from_le_bytes(self.bytes()))
            }
            DEF => {
                let kind = self.u8();
                Value::Def { kind, id: i32::from_le_bytes(self.bytes()) }
            }
            tag => panic!("an answer's value: tag {tag}"),
        }
    }
}

const BOT: u8 = 1;
const MEMBER: u8 = 2;
const COMMAND: u8 = 3;
const COMPARE: u8 = 4;
const DEF_FACT: u8 = 5;
const LOOKUP: u8 = 6;
const LACKS: u8 = 7;
const TESTING: u8 = 8;
const TESTED: u8 = 9;
const SHOWN: u8 = 10;

/// A fact a test asked, as the page reads it (machine.ts `operand`).
fn put_operand(req: &mut Vec<u8>, vals: &Vals<'_, Packet>, o: &Operand<'_, Packet>) {
    let (kind, id) = o.on.unwrap_or((0, 0));
    req.push(o.on.is_some() as u8);
    req.push(kind);
    req.extend_from_slice(&id.to_le_bytes());
    req.push(o.name as u8);
    req.push(o.args.is_some() as u8);
    put_args(req, vals, o.args.unwrap_or(&[]));
    match o.lin {
        None => req.push(0),
        Some(l) => {
            req.push(1);
            req.push(l.op as u8);
            req.extend_from_slice(&l.k.to_le_bytes());
            req.push(l.fact_first as u8);
        }
    }
}

/// The page as the host: each call written to `req` and answered by `host_call`.
#[derive(Default)]
struct Bridge {
    req: Vec<u8>,
    /// The page threw as it answered: nothing more is asked of it, and the tick faults, to be thrown away.
    threw: bool,
    /// The memory of the lab's bots: one user's, on one world.
    store: MemStore,
}

impl Bridge {
    /// A call begun: what it is, and the work the tick has left.
    fn begin(&mut self, op: u8, cx: &Cx<Packet>) -> &mut Vec<u8> {
        self.req.clear();
        self.req.push(op);
        put_u32(&mut self.req, cx.left());
        &mut self.req
    }

    /// The call in `req`, answered: what the page charged and faulted as it answered is the tick's, and `read` reads
    /// the answer. None when the page threw, now or before.
    fn ask<T>(&mut self, cx: &mut Cx<Packet>, read: impl FnOnce(&mut Reader, &mut Cx<Packet>) -> T) -> Option<T> {
        let mut len = 0;
        if !self.threw {
            // SAFETY: the page reads `req` before it answers, and writes only where `reply` says.
            len = unsafe { host_call(self.req.as_ptr(), self.req.len()) };
        }
        REPLY.with_borrow(|bytes| {
            let mut r = Reader { b: &bytes[..len], at: 0 };
            if self.threw || r.u8() != 0 {
                self.threw = true;
                cx.fault("the game did not answer");
                return None;
            }
            let charged = r.f64();
            if r.u8() != 0 {
                cx.fault(r.text());
            }
            if charged > 0.0 {
                cx.charge(charged as u32);
            }
            Some(read(&mut r, cx))
        })
    }
}

impl Host for Bridge {
    type Packet = Packet;

    fn shared(&mut self) -> Shared {
        self.store.shared()
    }

    fn peer_memory(&mut self, name: &str) -> Option<Rc<BotImage>> {
        self.store.peer(name)
    }

    fn kind_name(&self, kind: u8) -> &str {
        KINDS.with_borrow(|k| k[kind as usize])
    }

    fn bot(&mut self, cx: &mut Cx<Packet>, name: Name, args: Option<&[Value<Packet>]>) -> Value<Packet> {
        let req = self.begin(BOT, cx);
        req.push(name as u8);
        req.push(args.is_some() as u8);
        put_args(req, &cx.vals(), args.unwrap_or(&[]));
        self.ask(cx, |r, cx| r.value(cx)).unwrap_or(Value::Undef)
    }

    fn member(
        &mut self,
        cx: &mut Cx<Packet>,
        kind: u8,
        id: u64,
        name: Name,
        args: Option<&[Value<Packet>]>,
    ) -> Value<Packet> {
        let req = self.begin(MEMBER, cx);
        req.push(kind);
        req.extend_from_slice(&id.to_le_bytes());
        req.push(name as u8);
        req.push(args.is_some() as u8);
        put_args(req, &cx.vals(), args.unwrap_or(&[]));
        self.ask(cx, |r, cx| r.value(cx)).unwrap_or(Value::Undef)
    }

    fn command(&mut self, cx: &mut Cx<Packet>, cmd: Command, args: &[Value<Packet>]) -> Made<Packet> {
        let req = self.begin(COMMAND, cx);
        req.push(cmd as u8);
        put_args(req, &cx.vals(), args);
        let made = self.ask(cx, |r, cx| match r.u8() {
            0 => {
                let packet = Packet(Rc::new(Slot(r.u32())));
                let idle = r.u8() != 0;
                Made::Packet { packet, why: cx.text(r.text()), idle }
            }
            1 => Made::Warn(cx.text(r.text())),
            _ => Made::Fault(cx.text(r.text())),
        });
        made.unwrap_or_else(|| Made::Fault(cx.text("")))
    }

    fn compare(
        &mut self,
        cx: &mut Cx<Packet>,
        on: Option<(u8, u64)>,
        name: Name,
        args: &[Value<Packet>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        let req = self.begin(COMPARE, cx);
        let (kind, id) = on.unwrap_or((0, 0));
        req.push(on.is_some() as u8);
        req.push(kind);
        req.extend_from_slice(&id.to_le_bytes());
        req.push(name as u8);
        req.push(op as u8);
        req.extend_from_slice(&rhs.to_le_bytes());
        put_args(req, &cx.vals(), args);
        self.ask(cx, |r, _| match r.u8() {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
        .flatten()
    }

    fn def(&mut self, cx: &mut Cx<Packet>, kind: u8, id: i32, name: Name) -> Value<Packet> {
        let req = self.begin(DEF_FACT, cx);
        req.push(kind);
        req.extend_from_slice(&id.to_le_bytes());
        req.push(name as u8);
        self.ask(cx, |r, cx| r.value(cx)).unwrap_or(Value::Undef)
    }

    fn lookup(
        &mut self,
        cx: &mut Cx<Packet>,
        kind: u8,
        by_name: bool,
        key: &Value<Packet>,
    ) -> Result<Value<Packet>, Value<Packet>> {
        let req = self.begin(LOOKUP, cx);
        req.push(kind);
        req.push(by_name as u8);
        put(req, &cx.vals(), key);
        let found = self.ask(cx, |r, cx| match r.u8() {
            0 => Ok(r.value(cx)),
            _ => Err(cx.text(r.text())),
        });
        found.unwrap_or_else(|| Err(cx.text("")))
    }

    fn lacks(&mut self, cx: &mut Cx<Packet>, v: &Value<Packet>) -> Option<Value<Packet>> {
        let req = self.begin(LACKS, cx);
        put(req, &cx.vals(), v);
        let why = self.ask(cx, |r, cx| match r.u8() {
            0 => None,
            _ => Some(cx.text(r.text())),
        });
        why.unwrap_or_else(|| Some(cx.text("")))
    }

    fn shown(&mut self, cx: &mut Cx<Packet>, v: &Value<Packet>) -> Option<String> {
        let req = self.begin(SHOWN, cx);
        put(req, &cx.vals(), v);
        self.ask(cx, |r, _| match r.u8() {
            0 => None,
            _ => Some(r.text().to_owned()),
        })
        .flatten()
    }

    fn aside(&mut self) -> u32 {
        ASIDE.take()
    }

    fn said(&mut self) -> Option<String> {
        SAID.take().map(|b| String::from_utf8(b).expect("the page says UTF-8"))
    }

    fn testing(&mut self, cx: &mut Cx<Packet>) {
        self.begin(TESTING, cx);
        self.ask(cx, |_, _| ());
    }

    fn tested(&mut self, cx: &mut Cx<Packet>, test: Option<&Test<'_, Packet>>, holds: bool) -> bool {
        let req = self.begin(TESTED, cx);
        req.push(holds as u8);
        match test {
            None => req.push(0),
            Some(Test::Truthy(o)) => {
                req.push(1);
                put_operand(req, &cx.vals(), o);
            }
            Some(Test::Compare(o, op, other)) => {
                req.push(2);
                put_operand(req, &cx.vals(), o);
                req.push(*op as u8);
                match other {
                    Other::Num(k) => {
                        req.push(0);
                        req.extend_from_slice(&k.to_le_bytes());
                    }
                    Other::Fact(b) => {
                        req.push(1);
                        put_operand(req, &cx.vals(), b);
                    }
                }
            }
        }
        self.ask(cx, |r, _| r.u8() != 0).unwrap_or(false)
    }
}

/// A tick's result as lang/machine.ts reads it into its `TickResult`: what is sent (each a packet's number, its
/// command, the why and where), the marks (where, the kind by `MARK_*`, and what the kind holds), the chain (where,
/// the function's name, and the function), whether it wrote, the error if any, the work, the host's part, the work
/// by function, what the tick is doing, what each statement that ran took and each function (where, and the units,
/// `Outcome::costs` and `totals`), what the host took beside the work, and whether the tick went past its limit.
fn put_outcome(out: &mut Vec<u8>, o: &Outcome<Packet>) {
    let sent = o.sent();
    put_u32(out, sent.len() as u32);
    for x in sent {
        put_u32(out, x.packet.0.0);
        out.push(x.cmd as u8);
        put_text(out, o.text(x.why));
        put_site(out, x.site);
    }
    let marks = o.marks();
    put_u32(out, marks.len() as u32);
    for m in marks {
        put_site(out, m.site);
        match m.kind {
            MarkKind::If { holds, parts } => out.extend_from_slice(&[MARK_IF, holds as u8, parts as u8]),
            MarkKind::Test { holds } => out.extend_from_slice(&[MARK_TEST, holds as u8]),
            MarkKind::Loop { n } => {
                out.push(MARK_LOOP);
                put_u32(out, n);
            }
            MarkKind::Case { value } => {
                out.push(MARK_CASE);
                put_text(out, o.text(value));
            }
            MarkKind::Ran => out.push(MARK_RAN),
            MarkKind::Said { text } => {
                out.push(MARK_SAID);
                put_text(out, o.text(text));
            }
            MarkKind::Step { fun, state, why, source } => {
                out.extend_from_slice(&[MARK_STEP, state as u8, source as u8]);
                put_text(out, o.name(fun));
                put_text(out, o.text(why));
            }
        }
    }
    let chain = o.chain();
    put_u32(out, chain.len() as u32);
    for c in chain {
        put_site(out, c.site);
        put_text(out, o.name(c.fun));
        out.extend_from_slice(&c.f.map_or(-1, |f| f as i32).to_le_bytes());
    }
    // Whether it wrote, and whether that left a variable changed.
    out.push((o.wrote && !o.over) as u8 | ((o.changed && !o.over) as u8) << 1);
    match o.error() {
        None => out.push(0),
        Some(e) => {
            out.push(1);
            put_site(out, e.site);
            put_text(out, &e.message);
        }
    }
    put_u32(out, o.work);
    put_u32(out, o.host);
    let by = o.by();
    put_u32(out, by.len() as u32);
    for (name, work) in by {
        put_text(out, name);
        put_u32(out, work);
    }
    put_text(out, &o.doing());
    for costs in [&mut o.costs() as &mut dyn Iterator<Item = (Site, u32)>, &mut o.totals()] {
        let count = out.len();
        put_u32(out, 0);
        let mut n = 0u32;
        for (site, units) in costs.filter(|c| c.1 > 0) {
            put_site(out, site);
            put_u32(out, units);
            n += 1;
        }
        out[count..count + 4].copy_from_slice(&n.to_le_bytes());
    }
    put_u32(out, o.aside());
    out.push(o.over as u8);
}

const MARK_IF: u8 = 0;
const MARK_TEST: u8 = 1;
const MARK_LOOP: u8 = 2;
const MARK_CASE: u8 = 3;
const MARK_RAN: u8 = 4;
const MARK_STEP: u8 = 5;
const MARK_SAID: u8 = 6;

fn output_text(text: String) -> usize {
    with_output(|out| {
        *out = text.into_bytes();
        out.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run_names() -> usize {
    let list = |names: &mut dyn Iterator<Item = &str>| {
        let quoted: Vec<String> = names.map(|n| format!("\"{n}\"")).collect();
        format!("[{}]", quoted.join(","))
    };
    output_text(format!(
        "{{\"names\":{},\"commands\":{},\"ops\":{},\"defs\":{}}}",
        list(&mut Name::ALL.iter().map(|n| n.as_str())),
        list(&mut Command::ALL.iter().map(|c| c.as_str())),
        list(&mut CompareOp::ALL.iter().map(|o| o.as_str())),
        list(&mut DEF_KINDS.iter().copied()),
    ))
}

/// A free place in `slots`, or a new one, holding `x`: its number.
fn place<T>(slots: &mut Vec<Option<T>>, x: T) -> i32 {
    let at = slots.iter().position(Option::is_none).unwrap_or_else(|| {
        slots.push(None);
        slots.len() - 1
    });
    slots[at] = Some(x);
    at as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn run_load() -> i32 {
    let loaded =
        INPUT.with_borrow(|input| Program::load(std::str::from_utf8(input).expect("a program's IR, as UTF-8")));
    match loaded {
        Ok(p) => RUN.with_borrow_mut(|run| place(&mut run.programs, p)),
        Err(why) => {
            output_text(why);
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn run_free_program(program: u32) {
    RUN.with_borrow_mut(|run| run.programs[program as usize] = None);
}

#[unsafe(no_mangle)]
pub extern "C" fn run_free_bot(bot: u32) {
    // Dropped outside the borrow: what it keeps tells the page of each packet dropped.
    let bot = RUN.with_borrow_mut(|run| {
        if let Some(w) = run.watches.get_mut(bot as usize) {
            w.clear();
        }
        run.bots[bot as usize].take()
    });
    drop(bot);
}

#[unsafe(no_mangle)]
pub extern "C" fn run_start(program: u32, from_program: i32, from_bot: i32) -> i32 {
    let name = INPUT.with_borrow(|input| String::from_utf8_lossy(input).into_owned());
    RUN.with_borrow_mut(|run| {
        let Run { machine, programs, bots, bridge, names, .. } = run;
        let m = machine.get_or_insert_with(Machine::new);
        let p = programs[program as usize].as_ref().expect("a program loaded");
        bridge.threw = false;
        let started = if from_bot < 0 {
            let image = bridge.store.load_bot(&name).unwrap_or_default();
            m.start_from(p, bridge, &image)
        } else {
            let from_p = programs[from_program as usize].as_ref().expect("a program loaded");
            let from = bots[from_bot as usize].as_ref().expect("a bot started");
            m.restart(p, bridge, from_p, from)
        };
        match started {
            Ok(bot) => {
                let at = place(bots, bot);
                if names.len() <= at as usize {
                    names.resize(at as usize + 1, (String::new(), 0));
                }
                names[at as usize] = (name, program);
                at
            }
            Err(e) => {
                let mut out =
                    format!("{{\"at\":{},\"end\":{},\"file\":{},\"message\":", e.site.at, e.site.end, e.site.file);
                json_str(&mut out, &e.message);
                out.push('}');
                output_text(out);
                -1
            }
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run_tick(program: u32, bot: u32, limit: u32) -> usize {
    ASIDE.set(0);
    SAID.set(None);
    RUN.with_borrow_mut(|run| {
        let Run { machine, programs, bots, watches, bridge, names } = run;
        let m = machine.get_or_insert_with(Machine::new);
        let p = programs[program as usize].as_ref().expect("a program loaded");
        if watches.len() <= bot as usize {
            watches.resize_with(bot as usize + 1, Watch::new);
        }
        let watch = &mut watches[bot as usize];
        let name = &names[bot as usize].0;
        let bot = bots[bot as usize].as_mut().expect("a bot started");
        bridge.threw = false;
        DEPS.with_borrow_mut(|d| d.clear());
        watch.clear();
        let o = m.tick_within(p, bot, &mut Watched { host: bridge, watch }, true, limit);
        let over = o.over;
        let n = with_output(|out| {
            out.clear();
            put_outcome(out, &o);
            out.len()
        });
        // A tick past its limit is as if it had not run: the page's bots run on (lab.ts).
        if over {
            m.undo(bot);
        }
        bridge.store.send(name, m.take_requests());
        bridge.store.save_bot(name, bot.take_save(p));
        n
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run_world_tick() {
    RUN.with_borrow_mut(|run| run.bridge.store.end_tick());
}

/// What `run_input` holds for a part of memory: its name's length, the name, then its bytes.
fn memory_input<T>(f: impl FnOnce(&str, &[u8]) -> T) -> T {
    INPUT.with_borrow(|input| {
        let n = u32::from_le_bytes(input[..4].try_into().expect("a length")) as usize;
        let name = std::str::from_utf8(&input[4..4 + n]).expect("a name, as UTF-8");
        f(name, &input[4 + n..])
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run_memory_reset() {
    RUN.with_borrow_mut(|run| run.bridge.store = MemStore::new());
}

#[unsafe(no_mangle)]
pub extern "C" fn run_memory_load(kind: u32) -> u32 {
    memory_input(|name, bytes| {
        RUN.with_borrow_mut(|run| {
            let store = &mut run.bridge.store;
            match kind {
                0 => BotImage::from_bytes(bytes).map(|i| store.set_bot(name, i)),
                1 => Kv::from_bytes(bytes).map(|kv| store.set_world(kv)),
                _ => Kv::from_bytes(bytes).map(|kv| store.set_user(kv)),
            }
            .is_some() as u32
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run_memory_clear(kind: u32) {
    memory_input(|name, _| {
        RUN.with_borrow_mut(|run| {
            let Run { machine, programs, bots, names, bridge, .. } = run;
            match kind {
                0 => {
                    bridge.store.clear_bot(name);
                    let m = machine.get_or_insert_with(Machine::new);
                    for (bot, (n, program)) in bots.iter_mut().zip(names.iter()) {
                        if let (Some(bot), Some(Some(p))) = (bot, programs.get(*program as usize))
                            && n == name
                        {
                            let _ = m.load_memory(p, bot, &BotImage::default());
                        }
                    }
                }
                1 => bridge.store.clear_world(),
                _ => bridge.store.clear_user(),
            }
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run_memory_changed() -> usize {
    RUN.with_borrow_mut(|run| {
        let store = &mut run.bridge.store;
        let changed = store.take_changed();
        with_output(|out| {
            out.clear();
            let n = changed.bots.len() + changed.world as usize + changed.user as usize;
            put_u32(out, n as u32);
            for b in &changed.bots {
                out.push(0);
                put_text(out, b);
                let bytes = store.bot(b).map(BotImage::to_bytes).unwrap_or_default();
                put_u32(out, bytes.len() as u32);
                out.extend_from_slice(&bytes);
            }
            for (kind, on, bytes) in
                [(1u8, changed.world, store.world().to_bytes()), (2, changed.user, store.user().to_bytes())]
            {
                if on {
                    out.push(kind);
                    put_text(out, "");
                    put_u32(out, bytes.len() as u32);
                    out.extend_from_slice(&bytes);
                }
            }
            out.len()
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run_memory_shown(kind: u32) -> usize {
    let name = INPUT.with_borrow(|input| String::from_utf8_lossy(input).into_owned());
    RUN.with_borrow_mut(|run| {
        let store = &run.bridge.store;
        let entries: Vec<(String, String)> = match kind {
            0 => store.bot(&name).map_or(Vec::new(), |img| {
                img.roots.keys().map(|k| (k.clone(), img.show_key(k).unwrap_or_default())).collect()
            }),
            1 => store.world().iter().map(|(k, v)| (k.to_owned(), crate::mem::show(v).unwrap_or_default())).collect(),
            _ => store.user().iter().map(|(k, v)| (k.to_owned(), crate::mem::show(v).unwrap_or_default())).collect(),
        };
        with_output(|out| {
            out.clear();
            put_u32(out, entries.len() as u32);
            for (k, v) in &entries {
                put_text(out, k);
                put_text(out, v);
            }
            out.len()
        })
    })
}

/// Whether the ticks run from now keep their nodes (`Machine::set_profile`), for `run_profiled`.
#[unsafe(no_mangle)]
pub extern "C" fn run_profile(on: u32) {
    RUN.with_borrow_mut(|run| run.machine.get_or_insert_with(Machine::new).set_profile(on != 0));
}

/// The last tick's nodes (`Machine::profile`), of a bot of `program`: their count, then each one's kind, parent,
/// place, function (by its index in the names that follow, u32::MAX for none), start and end, a u32 each; then the
/// names' count and each name.
#[unsafe(no_mangle)]
pub extern "C" fn run_profiled(program: u32) -> usize {
    RUN.with_borrow_mut(|run| {
        let Run { machine, programs, .. } = run;
        let m = machine.get_or_insert_with(Machine::new);
        let p = programs[program as usize].as_ref().expect("a program loaded");
        let nodes = m.profile();
        let mut funs: Vec<u32> = Vec::new();
        with_output(|out| {
            out.clear();
            put_u32(out, nodes.len() as u32);
            for n in nodes {
                put_u32(out, n.kind as u32);
                put_u32(out, n.parent);
                put_site(out, n.site);
                let name = if n.fun == crate::program::NONE {
                    u32::MAX
                } else {
                    match funs.iter().position(|&f| f == n.fun) {
                        Some(i) => i as u32,
                        None => {
                            funs.push(n.fun);
                            funs.len() as u32 - 1
                        }
                    }
                };
                put_u32(out, name);
                put_u32(out, n.start);
                put_u32(out, n.end);
            }
            put_u32(out, funs.len() as u32);
            for &f in &funs {
                put_text(out, p.str(p.fns[f as usize].name));
            }
            out.len()
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run_state(program: u32, bot: u32, mutable: u32) -> usize {
    RUN.with_borrow_mut(|run| {
        let Run { machine, programs, bots, .. } = run;
        let m = machine.get_or_insert_with(Machine::new);
        let p = programs[program as usize].as_ref().expect("a program loaded");
        let bot = bots[bot as usize].as_ref().expect("a bot started");
        let vals = m.vals(p);
        with_output(|out| {
            out.clear();
            put_u32(out, 0);
            let mut n = 0u32;
            for ((name, g), v) in p.globals().zip(bot.globals()) {
                if g.mutable == (mutable != 0) {
                    put_text(out, &format!("{}#{name}", p.file(g.file)));
                    put(out, &vals, v);
                    n += 1;
                }
            }
            out[..4].copy_from_slice(&n.to_le_bytes());
            out.len()
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run_shown(program: u32, bot: u32) -> usize {
    RUN.with_borrow_mut(|run| {
        let Run { machine, programs, bots, bridge, .. } = run;
        let m = machine.get_or_insert_with(Machine::new);
        let p = programs[program as usize].as_ref().expect("a program loaded");
        let bot = bots[bot as usize].as_ref().expect("a bot started");
        let mut out = String::from("{");
        for ((name, g), v) in p.globals().zip(bot.globals()) {
            if !g.mutable {
                continue;
            }
            if out.len() > 1 {
                out.push(',');
            }
            json_str(&mut out, &format!("{}#{name}", p.file(g.file)));
            out.push(':');
            json_str(&mut out, &m.show(p, bridge, v));
        }
        out.push('}');
        output_text(out)
    })
}
