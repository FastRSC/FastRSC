//! Where a run's time goes, by the node running (feature `measure`, off by default): each statement and expression the
//! runtime evaluates sets `CUR` to its kind while it runs, its children's aside, and counts itself in `COUNT`. A
//! sampler outside the runtime (the ruler's) reads `CUR` at a fixed rate, so that a kind's samples are its own time.
//! Nothing here touches a run's state, its work or what it decides.

use crate::api::{Command, MathFn, Name};
#[cfg(feature = "measure-nodes")]
use crate::program::{S, Side, X};
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering::Relaxed, compiler_fence};

/// What runs: `OUTSIDE` the runtime, a node's kind or one the caller sets (a host's answer, the skip gate).
pub static CUR: AtomicU16 = AtomicU16::new(OUTSIDE);

/// How many times each kind began.
pub static COUNT: [AtomicU64; KINDS] = [const { AtomicU64::new(0) }; KINDS];

pub const KINDS: usize = 2048;
pub const OUTSIDE: u16 = 0;
/// The ruler's skip gate (`Watch::changed_within`).
pub const GATE: u16 = 1;
/// A tick's run outside any node: `Machine::tick_within` before and after onTick's call.
pub const TICK: u16 = 2;
const STMT: u16 = 16;
const EXPR: u16 = 32;
const MEMBER: u16 = 256;
const BOT: u16 = 512;
const MATH: u16 = 768;
const CMP: u16 = 800;
/// A host's answer of a fact (`Host::bot`, `member`, `compare`), by its name.
pub const HOST: u16 = 1024;
/// A host's command (`Host::command`), by its command.
pub const COMMAND: u16 = 1280;
pub const DEF: u16 = 1400;
pub const LOOKUP: u16 = 1401;
pub const LACKS: u16 = 1402;
pub const TESTING: u16 = 1403;
pub const TESTED: u16 = 1404;
/// The host's other answers: `aside`, `said`, `remaining`, `shared`, `peer_memory`, `read_shared`, `ticks_compared`.
pub const HOST_OTHER: u16 = 1405;

const STMTS: [&str; 13] = [
    "Let",
    "SetLocal",
    "SetGlobal",
    "SetItem",
    "Expr",
    "If",
    "While",
    "For",
    "Switch",
    "Break",
    "Continue",
    "Return",
    "SetField",
];
const EXPRS: [&str; 38] = [
    "Undef",
    "Memory",
    "Num",
    "Str",
    "Bool",
    "ConstList",
    "List",
    "Spread",
    "Tmpl",
    "Local",
    "Global",
    "Not",
    "Neg",
    "Pos",
    "And",
    "Or",
    "Nullish",
    "Cmp",
    "Arith",
    "Cond",
    "Call",
    "Cmd",
    "Done",
    "Bot",
    "Member",
    "Chain",
    "Def",
    "DefOf",
    "Math",
    "Index",
    "Object",
    "Field",
    "Delete",
    "In",
    "TypeOf",
    "Known",
    "Note",
    "Hole",
];

/// The kind `k` names, as a report shows it.
pub fn name(k: u16) -> String {
    match k {
        OUTSIDE => "outside".into(),
        GATE => "gate".into(),
        TICK => "tick (no node)".into(),
        DEF => "host def (data)".into(),
        LOOKUP => "host lookup".into(),
        LACKS => "host lacks".into(),
        TESTING => "host testing".into(),
        TESTED => "host tested".into(),
        HOST_OTHER => "host other".into(),
        _ if (STMT..STMT + 13).contains(&k) => format!("S::{}", STMTS[(k - STMT) as usize]),
        _ if (EXPR..EXPR + 38).contains(&k) => format!("X::{}", EXPRS[(k - EXPR) as usize]),
        _ if (MEMBER..BOT).contains(&k) => format!("X::Member .{}", name_of(k - MEMBER)),
        _ if (BOT..MATH).contains(&k) => format!("X::Bot bot.{}", name_of(k - BOT)),
        _ if (MATH..CMP).contains(&k) => {
            format!("X::Math {}", MathFn::ALL.get((k - MATH) as usize).map_or("?", |f| f.as_str()))
        }
        _ if (CMP..CMP + 4).contains(&k) => {
            format!("X::Cmp {}", ["plain", "fact left", "fact right", "lin"][(k - CMP) as usize])
        }
        _ if (HOST..COMMAND).contains(&k) => format!("host {}", name_of(k - HOST)),
        _ if (COMMAND..DEF).contains(&k) => {
            format!("host command {}", Command::ALL.get((k - COMMAND) as usize).map_or("?", |c| c.as_str()))
        }
        _ => format!("kind {k}"),
    }
}

fn name_of(i: u16) -> &'static str {
    Name::ALL.get(i as usize).map_or("?", |n| n.as_str())
}

/// The kind a fact's answer is timed as.
pub fn host(name: Name) -> u16 {
    HOST + name as u16
}

pub fn command(cmd: Command) -> u16 {
    COMMAND + cmd as u16
}

const _: () = assert!(Command::ALL.len() <= (DEF - COMMAND) as usize, "the commands' kinds run into DEF");

#[cfg(feature = "measure-nodes")]
pub(crate) fn stmt(s: &S) -> u16 {
    STMT + match s {
        S::Let { .. } => 0,
        S::SetLocal { .. } => 1,
        S::SetGlobal { .. } => 2,
        S::SetItem { .. } => 3,
        S::Expr(_) => 4,
        S::If { .. } => 5,
        S::While { .. } => 6,
        S::For { .. } => 7,
        S::Switch { .. } => 8,
        S::Break => 9,
        S::Continue => 10,
        S::Return(_) => 11,
        S::SetField { .. } => 12,
    }
}

#[cfg(feature = "measure-nodes")]
pub(crate) fn expr(x: &X) -> u16 {
    match *x {
        X::Member { name, .. } => MEMBER + name as u16,
        X::Bot { name, .. } => BOT + name as u16,
        X::Math { f, .. } => MATH + f as u16,
        X::Cmp { side, .. } => {
            CMP + match side {
                Side::None => 0,
                Side::Left => 1,
                Side::Right => 2,
                Side::Lin => 3,
            }
        }
        X::Undef => EXPR,
        X::Memory(_) => EXPR + 1,
        X::Num(_) => EXPR + 2,
        X::Str(_) | X::Sym(..) => EXPR + 3,
        X::Bool(_) => EXPR + 4,
        X::ConstList { .. } => EXPR + 5,
        X::List { .. } => EXPR + 6,
        X::Spread(_) => EXPR + 7,
        X::Tmpl { .. } => EXPR + 8,
        X::Local { .. } => EXPR + 9,
        X::Global(_) => EXPR + 10,
        X::Not(_) => EXPR + 11,
        X::Neg(_) => EXPR + 12,
        X::Pos(_) => EXPR + 13,
        X::And(..) => EXPR + 14,
        X::Or(..) => EXPR + 15,
        X::Nullish(..) => EXPR + 16,
        X::Arith { .. } => EXPR + 18,
        X::Cond { .. } => EXPR + 19,
        X::Call { .. } => EXPR + 20,
        X::Cmd { .. } => EXPR + 21,
        X::Done { .. } => EXPR + 22,
        X::Chain(_) => EXPR + 25,
        X::Def { .. } => EXPR + 26,
        X::DefOf { .. } => EXPR + 27,
        X::Index { .. } => EXPR + 29,
        X::Object { .. } => EXPR + 30,
        X::Field { .. } => EXPR + 31,
        X::Delete { .. } => EXPR + 32,
        X::In { .. } => EXPR + 33,
        X::TypeOf(_) => EXPR + 34,
        X::Known { .. } => EXPR + 35,
        X::Note { .. } => EXPR + 36,
        X::Hole(_) => EXPR + 37,
    }
}

/// `k` runs until the guard drops, and what ran before runs again.
#[must_use]
pub struct Enter(u16);

#[inline(always)]
pub fn enter(k: u16) -> Enter {
    let c = &COUNT[k as usize];
    c.store(c.load(Relaxed) + 1, Relaxed);
    let was = CUR.load(Relaxed);
    CUR.store(k, Relaxed);
    compiler_fence(std::sync::atomic::Ordering::SeqCst);
    Enter(was)
}

impl Drop for Enter {
    #[inline(always)]
    fn drop(&mut self) {
        compiler_fence(std::sync::atomic::Ordering::SeqCst);
        CUR.store(self.0, Relaxed);
    }
}
