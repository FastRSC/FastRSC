//! A script and the library, lowered from the compiler's IR (lang/ir.ts, as lang/export.ts writes it) into flat arrays:
//! nodes refer to each other by index, a block's statements and a call's arguments lie side by side, every name is
//! resolved (locals and globals to slots, calls to functions, facts and commands to enums), and a list of literals is
//! made once. One `Program` serves every bot that runs the script.

use crate::api::{Command, CompareOp, MAIN, MathFn, Name, def_kind};
use serde_json::Value as Json;
use std::collections::HashMap;

/// No node: an absent optional child.
pub(crate) const NONE: u32 = u32::MAX;

/// How deep a function's code may nest, statements and expressions together. The runtime recurses as the code nests,
/// 65 calls deep at most: this bounds its stack.
pub const MAX_NESTING: u32 = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub at: u32,
    pub end: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArithOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

/// Which side of a comparison is a fact the host may test against the other: `bot.x > 5`, `5 < tree.x`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    None,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum X {
    Undef,
    Num(f64),
    Str(u32),
    Bool(bool),
    /// A list of literals: its items in `Program::pool`, and as nodes from `items`.
    ConstList {
        start: u32,
        len: u32,
        items: u32,
    },
    /// A list: its items are the `len` nodes from `start`, `Spread` among them.
    List {
        start: u32,
        len: u32,
    },
    Spread(u32),
    Tmpl {
        head: u32,
        parts: u32,
        len: u32,
    },
    Local {
        slot: u32,
        name: u32,
    },
    Global(u32),
    Not(u32),
    Neg(u32),
    Pos(u32),
    And(u32, u32),
    Or(u32, u32),
    Nullish(u32, u32),
    Cmp {
        op: CompareOp,
        side: Side,
        l: u32,
        r: u32,
    },
    Arith {
        op: ArithOp,
        l: u32,
        r: u32,
    },
    Cond {
        c: u32,
        t: u32,
        f: u32,
    },
    Call {
        f: u32,
        args: u32,
        n: u32,
        imported: bool,
    },
    Cmd {
        cmd: Command,
        args: u32,
        n: u32,
    },
    /// `done()`, `done(note)`, `done(WARNING)` or `done(WARNING, why)`: `msg` the note or the why, NONE for none.
    Done {
        warning: bool,
        msg: u32,
    },
    /// `bot.name`, `bot.name(args)`: `has` when called.
    Bot {
        name: Name,
        args: u32,
        n: u32,
        has: bool,
    },
    /// `opt` for `e?.name`: undefined when `e` is, and so is the rest of its chain.
    Member {
        e: u32,
        name: Name,
        args: u32,
        n: u32,
        has: bool,
        opt: bool,
    },
    /// A chain with a `?.` in it.
    Chain(u32),
    /// A def the script names: `text` its name, as the trace says it.
    Def {
        kind: u8,
        id: i32,
        text: u32,
    },
    /// A def looked up by the value of `e`: by its name, or its id.
    DefOf {
        kind: u8,
        by_name: bool,
        e: u32,
    },
    Math {
        f: MathFn,
        args: u32,
        n: u32,
    },
    Index {
        e: u32,
        i: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AssignOp {
    Set,
    Arith(ArithOp),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum S {
    Let {
        slot: u32,
        e: u32,
    },
    SetLocal {
        slot: u32,
        op: AssignOp,
        e: u32,
    },
    SetGlobal {
        slot: u32,
        op: AssignOp,
        e: u32,
    },
    Expr(u32),
    /// `els` NONE for no else.
    If {
        c: u32,
        then: u32,
        nthen: u32,
        els: u32,
        nels: u32,
    },
    While {
        c: u32,
        body: u32,
        n: u32,
    },
    For {
        slot: u32,
        of: u32,
        body: u32,
        n: u32,
    },
    /// Its cases are `Program::cases[cases..cases + n]`.
    Switch {
        e: u32,
        cases: u32,
        n: u32,
    },
    Break,
    Continue,
    /// `e` NONE for a bare return.
    Return(u32),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Case {
    /// NONE for `default`.
    pub test: u32,
    pub body: u32,
    pub n: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ConstVal {
    Num(f64),
    Str(u32),
    Bool(bool),
}

#[derive(Debug)]
pub(crate) struct Func {
    pub name: u32,
    pub span: Span,
    pub acts: bool,
    pub params: u32,
    pub slots: u32,
    pub body: u32,
    pub n: u32,
    pub library: bool,
}

#[derive(Debug)]
pub struct Global {
    pub(crate) name: u32,
    pub mutable: bool,
    pub(crate) init: u32,
}

/// A compiled script with the library it imports from, ready to run.
#[derive(Debug)]
pub struct Program {
    pub(crate) x: Vec<X>,
    pub(crate) xspan: Vec<Span>,
    pub(crate) s: Vec<S>,
    pub(crate) sspan: Vec<Span>,
    pub(crate) parts: Vec<(u32, u32)>,
    pub(crate) cases: Vec<Case>,
    pub(crate) pool: Vec<ConstVal>,
    pub(crate) strs: Vec<Box<str>>,
    pub(crate) fns: Vec<Func>,
    pub(crate) globals: Vec<Global>,
    pub(crate) main: u32,
    /// The string ids of "onTick" and of each command's name, by `Command as usize`.
    pub(crate) main_name: u32,
    pub(crate) cmd_names: Vec<u32>,
}

impl Program {
    /// Lowers a script's IR and the library's (`irJson` of each).
    pub fn load(script: &str, library: &str) -> Result<Program, String> {
        let script: Json = serde_json::from_str(script).map_err(|e| format!("the script's IR: {e}"))?;
        let library: Json = serde_json::from_str(library).map_err(|e| format!("the library's IR: {e}"))?;
        Lower::new().run(&script, &library)
    }

    pub fn str(&self, id: u32) -> &str {
        &self.strs[id as usize]
    }

    /// The top-level variables, in order: a bot's state.
    pub fn globals(&self) -> impl Iterator<Item = (&str, &Global)> {
        self.globals.iter().map(|g| (self.str(g.name), g))
    }

    /// The bytes the program takes: shared by every bot that runs it.
    pub fn bytes(&self) -> usize {
        use std::mem::size_of;
        size_of::<Program>()
            + self.x.capacity() * size_of::<X>()
            + self.xspan.capacity() * size_of::<Span>()
            + self.s.capacity() * size_of::<S>()
            + self.sspan.capacity() * size_of::<Span>()
            + self.parts.capacity() * 8
            + self.cases.capacity() * size_of::<Case>()
            + self.pool.capacity() * size_of::<ConstVal>()
            + self.strs.iter().map(|s| s.len() + size_of::<Box<str>>()).sum::<usize>()
            + self.fns.capacity() * size_of::<Func>()
            + self.globals.capacity() * size_of::<Global>()
    }
}

struct Lower {
    p: Program,
    strs: HashMap<String, u32>,
    /// The functions of the code being lowered, by name: the script's, or the library's.
    script_fns: HashMap<String, u32>,
    lib_fns: HashMap<String, u32>,
    globals: HashMap<String, u32>,
    in_library: bool,
    nesting: u32,
    /// The slots of the function being lowered; none at the top level.
    slots: u32,
}

type R<T> = Result<T, String>;

fn get<'a>(j: &'a Json, k: &str) -> R<&'a Json> {
    j.get(k).ok_or_else(|| format!("no `{k}` in {}", short(j)))
}

fn short(j: &Json) -> String {
    let s = j.to_string();
    if s.len() > 120 { format!("{}…", &s[..s.floor_char_boundary(120)]) } else { s }
}

fn u32_of(j: &Json, k: &str) -> R<u32> {
    get(j, k)?.as_u64().and_then(|v| u32::try_from(v).ok()).ok_or_else(|| format!("`{k}` is not a u32 in {}", short(j)))
}

fn str_of<'a>(j: &'a Json, k: &str) -> R<&'a str> {
    get(j, k)?.as_str().ok_or_else(|| format!("`{k}` is not text in {}", short(j)))
}

fn bool_of(j: &Json, k: &str) -> R<bool> {
    get(j, k)?.as_bool().ok_or_else(|| format!("`{k}` is not a boolean in {}", short(j)))
}

fn arr_of<'a>(j: &'a Json, k: &str) -> R<&'a [Json]> {
    get(j, k)?.as_array().map(|v| v.as_slice()).ok_or_else(|| format!("`{k}` is not a list in {}", short(j)))
}

fn span_of(j: &Json) -> R<Span> {
    Ok(Span { at: u32_of(j, "at")?, end: u32_of(j, "end")? })
}

/// A number literal: JSON's, or `{"num": "Infinity"}` for one JSON has no form for.
fn num_of(j: &Json) -> R<f64> {
    if let Some(v) = j.as_f64() {
        return Ok(v);
    }
    match j.get("num").and_then(|v| v.as_str()) {
        Some("Infinity") => Ok(f64::INFINITY),
        Some("-Infinity") => Ok(f64::NEG_INFINITY),
        Some("NaN") => Ok(f64::NAN),
        Some("-0") => Ok(-0.0),
        _ => Err(format!("not a number: {}", short(j))),
    }
}

fn arith_of(op: &str) -> Option<ArithOp> {
    Some(match op {
        "+" => ArithOp::Add,
        "-" => ArithOp::Sub,
        "*" => ArithOp::Mul,
        "/" => ArithOp::Div,
        "%" => ArithOp::Rem,
        _ => return None,
    })
}

impl Lower {
    fn new() -> Lower {
        Lower {
            p: Program {
                x: Vec::new(),
                xspan: Vec::new(),
                s: Vec::new(),
                sspan: Vec::new(),
                parts: Vec::new(),
                cases: Vec::new(),
                pool: Vec::new(),
                strs: Vec::new(),
                fns: Vec::new(),
                globals: Vec::new(),
                main: 0,
                main_name: 0,
                cmd_names: Vec::new(),
            },
            strs: HashMap::new(),
            script_fns: HashMap::new(),
            lib_fns: HashMap::new(),
            globals: HashMap::new(),
            in_library: false,
            nesting: 0,
            slots: 0,
        }
    }

    fn intern(&mut self, s: &str) -> u32 {
        if let Some(&id) = self.strs.get(s) {
            return id;
        }
        let id = self.p.strs.len() as u32;
        self.p.strs.push(s.into());
        self.strs.insert(s.to_owned(), id);
        id
    }

    fn run(mut self, script: &Json, library: &Json) -> R<Program> {
        self.p.main_name = self.intern(MAIN);
        self.p.cmd_names = Command::ALL.iter().map(|c| self.intern(c.as_str())).collect();
        // Every function first, so a call resolves whatever the order: the script's, then the library's.
        let mut bodies = Vec::new();
        for (lib, ir) in [(false, script), (true, library)] {
            let fns = get(ir, "fns")?.as_object().ok_or("`fns` is not an object")?;
            for (name, f) in fns {
                let id = self.p.fns.len() as u32;
                let span = span_of(f)?;
                let params = arr_of(f, "params")?.len() as u32;
                let slots = u32_of(f, "slots")?;
                if slots < params {
                    return Err(format!("{name}: fewer slots than parameters"));
                }
                let name_id = self.intern(name);
                self.p.fns.push(Func {
                    name: name_id,
                    span,
                    acts: bool_of(f, "acts")?,
                    params,
                    slots,
                    body: 0,
                    n: 0,
                    library: lib,
                });
                if bool_of(f, "library")? != lib {
                    return Err(format!("{name}: in the wrong module"));
                }
                if lib { &mut self.lib_fns } else { &mut self.script_fns }.insert(name.clone(), id);
                bodies.push((id, lib, f));
            }
        }
        if !arr_of(library, "globals")?.is_empty() {
            return Err("the library has variables".into());
        }
        for (i, g) in arr_of(script, "globals")?.iter().enumerate() {
            let name = str_of(g, "name")?;
            if self.globals.insert(name.to_owned(), i as u32).is_some() {
                return Err(format!("`{name}` declared twice"));
            }
        }
        for g in arr_of(script, "globals")? {
            let name = self.intern(str_of(g, "name")?);
            self.nesting = 0;
            self.slots = 0;
            let init = self.expr(get(g, "init")?)?;
            self.p.globals.push(Global { name, mutable: bool_of(g, "mutable")?, init });
        }
        for (id, lib, f) in bodies {
            self.in_library = lib;
            self.nesting = 0;
            self.slots = self.p.fns[id as usize].slots;
            let (body, n) = self.block(arr_of(f, "body")?)?;
            let func = &mut self.p.fns[id as usize];
            func.body = body;
            func.n = n;
        }
        self.p.main = *self.script_fns.get(MAIN).ok_or("no onTick")?;
        if self.p.fns[self.p.main as usize].params != 0 {
            return Err("onTick takes no parameters".into());
        }
        Ok(self.p)
    }

    fn deeper(&mut self) -> R<()> {
        self.nesting += 1;
        if self.nesting > MAX_NESTING {
            return Err(format!("code nested more than {MAX_NESTING} deep"));
        }
        Ok(())
    }

    /// Statements, side by side: the first's index and how many.
    fn block(&mut self, stmts: &[Json]) -> R<(u32, u32)> {
        self.deeper()?;
        let start = self.p.s.len();
        for _ in stmts {
            self.p.s.push(S::Break);
            self.p.sspan.push(Span { at: 0, end: 0 });
        }
        for (i, s) in stmts.iter().enumerate() {
            let (node, span) = (self.stmt(s)?, span_of(s)?);
            self.p.s[start + i] = node;
            self.p.sspan[start + i] = span;
        }
        self.nesting -= 1;
        Ok((start as u32, stmts.len() as u32))
    }

    fn stmt(&mut self, s: &Json) -> R<S> {
        Ok(match str_of(s, "k")? {
            "let" => S::Let { slot: self.slot(s)?, e: self.expr(get(s, "init")?)? },
            "set" => {
                let t = get(s, "target")?;
                let op = match str_of(s, "op")? {
                    "=" => AssignOp::Set,
                    op => AssignOp::Arith(
                        arith_of(op.strip_suffix('=').unwrap_or("")).ok_or_else(|| format!("assignment {op}"))?,
                    ),
                };
                let e = self.expr(get(s, "e")?)?;
                match str_of(t, "k")? {
                    "local" => S::SetLocal { slot: self.slot(t)?, op, e },
                    _ => S::SetGlobal { slot: self.global(str_of(t, "name")?)?, op, e },
                }
            }
            "expr" => S::Expr(self.expr(get(s, "e")?)?),
            "if" => {
                let c = self.expr(get(s, "c")?)?;
                let (then, nthen) = self.block(arr_of(s, "then")?)?;
                let (els, nels) = match get(s, "else")? {
                    Json::Null => (NONE, 0),
                    e => self.block(e.as_array().ok_or("`else` is not a list")?)?,
                };
                S::If { c, then, nthen, els, nels }
            }
            "while" => {
                let c = self.expr(get(s, "c")?)?;
                let (body, n) = self.block(arr_of(s, "body")?)?;
                S::While { c, body, n }
            }
            "for" => {
                let of = self.expr(get(s, "of")?)?;
                let (body, n) = self.block(arr_of(s, "body")?)?;
                S::For { slot: self.slot(s)?, of, body, n }
            }
            "switch" => {
                let e = self.expr(get(s, "e")?)?;
                let mut cases = Vec::new();
                for c in arr_of(s, "cases")? {
                    let test = match get(c, "test")? {
                        Json::Null => NONE,
                        t => self.expr(t)?,
                    };
                    let (body, n) = self.block(arr_of(c, "body")?)?;
                    cases.push(Case { test, body, n });
                }
                let start = self.p.cases.len() as u32;
                let n = cases.len() as u32;
                self.p.cases.extend(cases);
                S::Switch { e, cases: start, n }
            }
            "break" => S::Break,
            "continue" => S::Continue,
            "return" => S::Return(match get(s, "e")? {
                Json::Null => NONE,
                e => self.expr(e)?,
            }),
            k => return Err(format!("statement {k}")),
        })
    }

    fn slot(&self, j: &Json) -> R<u32> {
        let slot = u32_of(j, "slot")?;
        if slot >= self.slots {
            return Err(format!("slot {slot} of {}", self.slots));
        }
        Ok(slot)
    }

    fn global(&self, name: &str) -> R<u32> {
        self.globals.get(name).copied().ok_or_else(|| format!("no variable `{name}`"))
    }

    fn push(&mut self, x: X, span: Span) -> u32 {
        self.p.x.push(x);
        self.p.xspan.push(span);
        (self.p.x.len() - 1) as u32
    }

    /// Expressions side by side, as a call's arguments or a list's items are: the first's index and how many.
    fn exprs(&mut self, es: &[Json]) -> R<(u32, u32)> {
        let start = self.p.x.len();
        for _ in es {
            self.push(X::Done { warning: false, msg: NONE }, Span { at: 0, end: 0 });
        }
        for (i, e) in es.iter().enumerate() {
            let (x, span) = self.node(e)?;
            self.p.x[start + i] = x;
            self.p.xspan[start + i] = span;
        }
        Ok((start as u32, es.len() as u32))
    }

    fn expr(&mut self, e: &Json) -> R<u32> {
        let (x, span) = self.node(e)?;
        Ok(self.push(x, span))
    }

    /// Optional arguments: `has` false for a property read.
    fn opt_args(&mut self, e: &Json) -> R<(u32, u32, bool)> {
        match get(e, "args")? {
            Json::Null => Ok((NONE, 0, false)),
            a => {
                let (start, n) = self.exprs(a.as_array().ok_or("`args` is not a list")?)?;
                Ok((start, n, true))
            }
        }
    }

    fn node(&mut self, e: &Json) -> R<(X, Span)> {
        self.deeper()?;
        let span = span_of(e)?;
        let x = match str_of(e, "k")? {
            "lit" => match get(e, "v")? {
                Json::String(s) => X::Str(self.intern(s)),
                Json::Bool(b) => X::Bool(*b),
                v => X::Num(num_of(v)?),
            },
            "list" => {
                let items = arr_of(e, "items")?;
                if !items.is_empty() && items.iter().all(|i| i.get("k").and_then(|k| k.as_str()) == Some("lit")) {
                    let start = self.p.pool.len() as u32;
                    for i in items {
                        let v = match get(i, "v")? {
                            Json::String(s) => ConstVal::Str(self.intern(s)),
                            Json::Bool(b) => ConstVal::Bool(*b),
                            v => ConstVal::Num(num_of(v)?),
                        };
                        self.p.pool.push(v);
                    }
                    let (nodes, _) = self.exprs(items)?;
                    X::ConstList { start, len: items.len() as u32, items: nodes }
                } else {
                    let (start, len) = self.exprs(items)?;
                    X::List { start, len }
                }
            }
            "undef" => X::Undef,
            "spread" => X::Spread(self.expr(get(e, "e")?)?),
            "tmpl" => {
                let head = self.intern(str_of(e, "head")?);
                let mut parts = Vec::new();
                for p in arr_of(e, "parts")? {
                    let x = self.expr(get(p, "e")?)?;
                    parts.push((x, self.intern(str_of(p, "text")?)));
                }
                let start = self.p.parts.len() as u32;
                let len = parts.len() as u32;
                self.p.parts.extend(parts);
                X::Tmpl { head, parts: start, len }
            }
            "local" => X::Local { slot: self.slot(e)?, name: self.intern(str_of(e, "name")?) },
            "global" => X::Global(self.global(str_of(e, "name")?)?),
            "un" => {
                let x = self.expr(get(e, "e")?)?;
                match str_of(e, "op")? {
                    "!" => X::Not(x),
                    "-" => X::Neg(x),
                    "+" => X::Pos(x),
                    op => return Err(format!("unary {op}")),
                }
            }
            "bin" => {
                let op = str_of(e, "op")?;
                let (lj, rj) = (get(e, "l")?, get(e, "r")?);
                let l = self.expr(lj)?;
                let r = self.expr(rj)?;
                let fact = |j: &Json| matches!(j.get("k").and_then(|k| k.as_str()), Some("bot" | "member"));
                let side = match (fact(lj), fact(rj)) {
                    (true, false) => Side::Left,
                    (false, true) => Side::Right,
                    _ => Side::None,
                };
                let cmp = |op| X::Cmp { op, side, l, r };
                match op {
                    "&&" => X::And(l, r),
                    "||" => X::Or(l, r),
                    "??" => X::Nullish(l, r),
                    "<" => cmp(CompareOp::Lt),
                    "<=" => cmp(CompareOp::Le),
                    ">" => cmp(CompareOp::Gt),
                    ">=" => cmp(CompareOp::Ge),
                    "==" => cmp(CompareOp::Eq),
                    "!=" => cmp(CompareOp::Ne),
                    op => X::Arith { op: arith_of(op).ok_or_else(|| format!("binary {op}"))?, l, r },
                }
            }
            "cond" => X::Cond { c: self.expr(get(e, "c")?)?, t: self.expr(get(e, "t")?)?, f: self.expr(get(e, "f")?)? },
            "call" => {
                let name = str_of(e, "fn")?;
                let imported = bool_of(e, "imported")?;
                let table = if imported || self.in_library { &self.lib_fns } else { &self.script_fns };
                let f = *table.get(name).ok_or_else(|| format!("no function `{name}`"))?;
                let (args, n) = self.exprs(arr_of(e, "args")?)?;
                X::Call { f, args, n, imported }
            }
            "cmd" => {
                let name = str_of(e, "fn")?;
                let cmd = Command::of(name).ok_or_else(|| format!("no command `{name}`"))?;
                let (args, n) = self.exprs(arr_of(e, "args")?)?;
                X::Cmd { cmd, args, n }
            }
            "done" => X::Done {
                warning: get(e, "warning")?
                    .as_bool()
                    .ok_or_else(|| format!("`warning` is not a boolean in {}", short(e)))?,
                msg: match get(e, "msg")? {
                    Json::Null => NONE,
                    m => self.expr(m)?,
                },
            },
            "bot" => {
                let name = str_of(e, "name")?;
                let name = Name::of(name).ok_or_else(|| format!("bot has no `{name}`"))?;
                let (args, n, has) = self.opt_args(e)?;
                X::Bot { name, args, n, has }
            }
            "member" => {
                let on = self.expr(get(e, "e")?)?;
                let name = str_of(e, "name")?;
                let name = Name::of(name).ok_or_else(|| format!("no fact `{name}`"))?;
                let (args, n, has) = self.opt_args(e)?;
                let opt = match e.get("opt") {
                    None => false,
                    Some(o) => o.as_bool().ok_or_else(|| format!("`opt` is not a boolean in {}", short(e)))?,
                };
                X::Member { e: on, name, args, n, has, opt }
            }
            "chain" => X::Chain(self.expr(get(e, "e")?)?),
            "def" => {
                let kind = str_of(e, "kind")?;
                let kind = def_kind(kind).ok_or_else(|| format!("no def kind `{kind}`"))?;
                let id = u32_of(e, "id")?;
                let id = i32::try_from(id).map_err(|_| format!("def id {id}"))?;
                X::Def { kind, id, text: self.intern(str_of(e, "text")?) }
            }
            "defOf" => {
                let kind = str_of(e, "kind")?;
                let kind = def_kind(kind).ok_or_else(|| format!("no def kind `{kind}`"))?;
                let by_name = match str_of(e, "by")? {
                    "name" => true,
                    "id" => false,
                    by => return Err(format!("a lookup by {by}")),
                };
                X::DefOf { kind, by_name, e: self.expr(get(e, "e")?)? }
            }
            "math" => {
                let name = str_of(e, "name")?;
                let f = MathFn::of(name).ok_or_else(|| format!("Math.{name}"))?;
                let (args, n) = self.exprs(arr_of(e, "args")?)?;
                X::Math { f, args, n }
            }
            "index" => X::Index { e: self.expr(get(e, "e")?)?, i: self.expr(get(e, "i")?)? },
            k => return Err(format!("expression {k}")),
        };
        self.nesting -= 1;
        Ok((x, span))
    }
}
