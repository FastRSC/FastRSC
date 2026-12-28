//! A program, a script and the files it imports, lowered from the compiler's IR (lang/ir.ts, as lang/export.ts writes
//! it) into flat arrays: nodes refer to each other by index, a block's statements and a call's arguments lie side by
//! side, every name is resolved (locals and globals to slots, calls to functions, facts and commands to enums), and a
//! list of literals is made once. One `Program` serves every bot that runs the script.

use crate::api::{Command, CompareOp, MAIN, MathFn, Name, def_kind};
use crate::sets::Set;
use serde_json::Value as Json;
use std::collections::HashMap;

/// What `typeof` answers of a value, by `Program::typeofs`' order: of no value, an object (a list, a Set, a Map, a thing,
/// a def, a command, a Tick, an action's `done()`), a boolean, a number and a text.
pub(crate) const TYPEOFS: [&str; 5] = ["undefined", "object", "boolean", "number", "string"];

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

/// An arithmetic operator, by the number the page's bridge sends it as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArithOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

/// Which side of a comparison is a fact the host may test against the other: `bot.x > 5`, `5 < tree.x`; or `Lin`, a
/// test of facts as asked (`Lower::askable`), each alone or with one operation with a number or a variable, against
/// each other or a number or a variable, that the host may take whole (`Host::tested`):
/// `bot.heardAt(t) >= bot.movedAt`, `bot.level("Hits") * 2 < bot.maxLevel("Hits")`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    None,
    Left,
    Right,
    Lin,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum X {
    Undef,
    /// `bot.memory`, `bot.worldMemory` or `bot.userMemory`, by its kind (run.rs `MEM_BOT`, `MEM_WORLD`, `MEM_USER`).
    Memory(u8),
    Num(f64),
    Str(u32),
    /// A literal of a fixed set's name (sets.rs).
    Sym(Set, u16),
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
    /// A template: `t` its index in the program's table (the IR's `templates`), NONE for none.
    Tmpl {
        head: u32,
        parts: u32,
        len: u32,
        t: u32,
    },
    /// `bot.setStatus(arg)` or `bot.log(arg)` (`log`), `md` its markdown: `n` 0 for one value `arg`, a template or any;
    /// else a status's `n` lines from `arg`, side by side (an array literal).
    Note {
        log: bool,
        md: bool,
        arg: u32,
        n: u32,
    },
    /// A value of a template kept for a note (the compiler's `hole`): `e`, written as text where it is a list or an
    /// object, as a template shows it then.
    Hole(u32),
    Local {
        slot: u32,
        name: u32,
    },
    Global(u32),
    Not(u32),
    Neg(u32),
    Pos(u32),
    /// `typeof e`: one of `TYPEOFS`.
    TypeOf(u32),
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
    /// A def's fact the compiler knows (compile's `Expr::Known`): `e.name`, `e` the def, answered as `v`, a literal,
    /// for its node alone.
    Known {
        e: u32,
        name: Name,
        v: u32,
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
    /// `opt` for `e?.[i]`: the chain is cut short (`X::Chain`) where `e` is undefined.
    Index {
        e: u32,
        i: u32,
        opt: bool,
    },
    /// An object literal: its properties are `Program::props[start..start + len]`.
    Object {
        start: u32,
        len: u32,
    },
    /// `e.key`, `key` a text of the program, of a name no fact has: an object's field.
    Field {
        e: u32,
        key: u32,
        opt: bool,
    },
    /// `delete e.key` (`i` NONE) or `delete e[i]`.
    Delete {
        e: u32,
        key: u32,
        i: u32,
    },
    /// `key in e`.
    In {
        key: u32,
        e: u32,
    },
}

/// A property of an object literal: `v` its value's node, or what it spreads.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Prop {
    /// `name: v`, the name a text of the program.
    Named { key: u32, v: u32 },
    /// `[k]: v`.
    Computed { k: u32, v: u32 },
    /// `...v`.
    Spread(u32),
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
    /// `on[i] op e`.
    SetItem {
        on: u32,
        i: u32,
        op: AssignOp,
        e: u32,
    },
    /// `on.key op e`, `key` a text of the program.
    SetField {
        on: u32,
        key: u32,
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
    Sym(Set, u16),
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
    /// The file it is in: whose source its spans are in.
    pub file: u32,
}

#[derive(Debug)]
pub struct Global {
    pub(crate) name: u32,
    /// The file that declares it, by its index in the program's files.
    pub file: u32,
    pub mutable: bool,
    pub(crate) init: u32,
}

/// A compiled program, ready to run.
#[derive(Debug, Default)]
pub struct Program {
    /// Its files' paths, by their index.
    pub(crate) files: Vec<Box<str>>,
    pub(crate) x: Vec<X>,
    pub(crate) xspan: Vec<Span>,
    pub(crate) s: Vec<S>,
    pub(crate) sspan: Vec<Span>,
    pub(crate) parts: Vec<(u32, u32)>,
    pub(crate) props: Vec<Prop>,
    /// The text of each fact's name read of a value (`X::Member`), by `Name as usize`: an object's field of the name.
    pub(crate) name_strs: Vec<u32>,
    pub(crate) cases: Vec<Case>,
    pub(crate) pool: Vec<ConstVal>,
    pub(crate) strs: Vec<Box<str>>,
    /// Each text's hash as a key (coll.rs `text_hash`), by its id: made once loaded.
    pub(crate) str_hashes: Vec<u64>,
    /// Each text's length in UTF-16 units, as a script counts it.
    pub(crate) str_units: Vec<u32>,
    pub(crate) fns: Vec<Func>,
    pub(crate) globals: Vec<Global>,
    pub(crate) main: u32,
    /// The string ids of "onTick" and of each command's name, by `Command as usize`.
    pub(crate) main_name: u32,
    pub(crate) cmd_names: Vec<u32>,
    /// The string ids of `TYPEOFS`, in its order.
    pub(crate) typeofs: [u32; TYPEOFS.len()],
    /// The facts as asked (`Lower::askable`) whose value is used only as a test (`if`, `while`, `?:`, `!`, and `&&`
    /// and `||` in one), a bit a node: whether it is truthy is all a run takes of them, the host told so
    /// (`Test::Truthy`).
    pub(crate) truthy: Vec<u64>,
    /// The Ticks compared by their methods as a test of facts (`t.isAfter(u)`, `Side::Lin`'s), a bit a node.
    pub(crate) ticked: Vec<u64>,
    /// Its IR's `templates`, as JSON: each note template's fixed parts, which a page puts its notes' text together from.
    pub(crate) templates: Box<str>,
}

#[inline]
fn bit(bits: &[u64], e: u32) -> bool {
    bits.get(e as usize >> 6).is_some_and(|w| w >> (e & 63) & 1 != 0)
}

fn set_bit(bits: &mut Vec<u64>, e: u32) {
    let w = e as usize >> 6;
    if bits.len() <= w {
        bits.resize(w + 1, 0);
    }
    bits[w] |= 1 << (e & 63);
}

/// The facts whose answer is a Tick: compared by their methods, never as numbers.
pub(crate) fn tick_fact(name: Name) -> bool {
    matches!(name, Name::Now | Name::MovedAt | Name::HeardAt | Name::IdleLogoutAt)
}

impl Program {
    /// Whether node `e` is a fact used only as a test (`truthy`).
    #[inline]
    pub(crate) fn tested(&self, e: u32) -> bool {
        bit(&self.truthy, e)
    }

    /// Whether node `e` is a Tick's comparison as a test of facts (`ticked`).
    #[inline]
    pub(crate) fn tick_test(&self, e: u32) -> bool {
        bit(&self.ticked, e)
    }

    /// Lowers a program's IR (`irJson`).
    pub fn load(ir: &str) -> Result<Program, String> {
        let ir: Json = serde_json::from_str(ir).map_err(|e| format!("the program's IR: {e}"))?;
        let mut p = Lower::new().run(&ir)?;
        p.str_hashes = p.strs.iter().map(|s| crate::coll::text_hash(s)).collect();
        p.str_units = p.strs.iter().map(|s| crate::text::utf16_len(s) as u32).collect();
        p.templates = ir.get("templates").map_or_else(|| "[]".into(), |t| t.to_string().into());
        Ok(p)
    }

    /// Its notes' templates as JSON (`templates` of its IR), `[]` for none.
    pub fn templates(&self) -> &str {
        &self.templates
    }

    pub fn str(&self, id: u32) -> &str {
        &self.strs[id as usize]
    }

    /// The text of fact `name`, as an object's field.
    #[inline]
    pub(crate) fn name_str(&self, name: Name) -> u32 {
        self.name_strs[name as usize]
    }

    /// Text `id`'s hash as a key (coll.rs `text_hash`).
    #[inline]
    pub(crate) fn str_hash(&self, id: u32) -> u64 {
        self.str_hashes[id as usize]
    }

    /// Text `id`'s length in UTF-16 units.
    #[inline]
    pub(crate) fn str_units(&self, id: u32) -> u32 {
        self.str_units[id as usize]
    }

    /// A file's path, by its index.
    pub fn file(&self, i: u32) -> &str {
        &self.files[i as usize]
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
            + self.str_hashes.capacity() * 8
            + self.str_units.capacity() * 4
            + self.files.iter().map(|s| s.len() + size_of::<Box<str>>()).sum::<usize>()
            + self.fns.capacity() * size_of::<Func>()
            + self.globals.capacity() * size_of::<Global>()
            + (self.truthy.capacity() + self.ticked.capacity()) * 8
            + self.templates.len()
    }
}

struct Lower {
    p: Program,
    strs: HashMap<String, u32>,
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

/// A literal's name of the fixed set its `set` names, where it has one: its text, where the set has no such name.
fn sym(e: &Json, s: &str) -> Option<(Set, u16)> {
    let set = Set::of(e.get("set")?.as_str()?)?;
    Some((set, set.id(s)?))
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
    /// Whether node `e` is a fact as the host is told it in a test (`Host::tested`): `bot.name(args)`, or
    /// `thing.name(args)` with `thing` a variable, each argument a literal or a variable, so that what it asks is
    /// read before it is asked, and nothing it runs has an effect.
    fn askable(&self, e: u32) -> bool {
        let x = &self.p.x;
        let plain = |a: u32, n: u32| {
            (a..a + n).all(|i| {
                matches!(
                    x[i as usize],
                    X::Num(_)
                        | X::Str(_)
                        | X::Sym(..)
                        | X::Bool(_)
                        | X::Undef
                        | X::Local { .. }
                        | X::Global(_)
                        | X::ConstList { .. }
                        | X::Def { .. }
                )
            })
        };
        match x[e as usize] {
            X::Bot { name, args, n, .. } => !matches!(name, Name::CpuUsed | Name::CpuRemaining) && plain(args, n),
            X::Member { e: on, args, n, opt: false, .. } => {
                matches!(x[on as usize], X::Local { .. } | X::Global(_)) && plain(args, n)
            }
            _ => false,
        }
    }

    /// A number a test of facts takes as it is: a literal, or a variable; or a variable's Tick moved by one
    /// (`t.after(3)`).
    fn number(&self, e: u32) -> bool {
        let plain = |e: u32| matches!(self.p.x[e as usize], X::Num(_) | X::Local { .. } | X::Global(_));
        plain(e) || self.moved(e).is_some_and(|(on, by)| plain(on) && plain(by))
    }

    /// `on.after(by)` or `on.before(by)`: its Tick and how far it moves it.
    fn moved(&self, e: u32) -> Option<(u32, u32)> {
        match self.p.x[e as usize] {
            X::Member { e: on, name: Name::After | Name::Before, args, n: 1, has: true, opt: false } => {
                Some((on, args))
            }
            _ => None,
        }
    }

    /// A fact as asked, alone or with one operation with a number (`number`): `bot.level("Hits") * 2`,
    /// `bot.movedAt.after(5)`.
    fn linear(&self, e: u32) -> bool {
        let plain = |e: u32| matches!(self.p.x[e as usize], X::Num(_) | X::Local { .. } | X::Global(_));
        self.askable(e)
            || matches!(self.p.x[e as usize], X::Arith { l, r, .. }
                if (self.askable(l) && self.number(r)) || (self.number(l) && self.askable(r)))
            || self.moved(e).is_some_and(|(on, by)| self.askable(on) && plain(by))
    }

    /// Node `c` is used only as a test: a fact as asked is marked so (`Program::truthy`), and so are those an `&&` or
    /// `||` is made of.
    fn test_of(&mut self, c: u32) {
        match self.p.x[c as usize] {
            X::And(l, r) | X::Or(l, r) => {
                self.test_of(l);
                self.test_of(r);
            }
            _ if self.askable(c) => set_bit(&mut self.p.truthy, c),
            _ => {}
        }
    }

    fn new() -> Lower {
        Lower {
            p: Program {
                files: Vec::new(),
                x: Vec::new(),
                xspan: Vec::new(),
                s: Vec::new(),
                sspan: Vec::new(),
                parts: Vec::new(),
                props: Vec::new(),
                name_strs: vec![NONE; Name::ALL.len()],
                cases: Vec::new(),
                pool: Vec::new(),
                strs: Vec::new(),
                str_hashes: Vec::new(),
                str_units: Vec::new(),
                fns: Vec::new(),
                globals: Vec::new(),
                main: 0,
                main_name: 0,
                cmd_names: Vec::new(),
                typeofs: [0; TYPEOFS.len()],
                truthy: Vec::new(),
                ticked: Vec::new(),
                templates: "[]".into(),
            },
            strs: HashMap::new(),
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

    fn run(mut self, ir: &Json) -> R<Program> {
        self.p.main_name = self.intern(MAIN);
        self.p.cmd_names = Command::ALL.iter().map(|c| self.intern(c.as_str())).collect();
        self.p.typeofs = TYPEOFS.map(|t| self.intern(t));
        for f in arr_of(ir, "files")? {
            self.p.files.push(f.as_str().ok_or("a file is not text")?.into());
        }
        let files = self.p.files.len() as u32;
        let file_of = |j: &Json| -> R<u32> {
            let f = u32_of(j, "file")?;
            if f >= files {
                return Err(format!("file {f} of {files}"));
            }
            Ok(f)
        };
        // Every function and variable first, so that a call or a read resolves whatever the order.
        let fns = arr_of(ir, "fns")?;
        for f in fns {
            let span = span_of(f)?;
            let params = arr_of(f, "params")?.len() as u32;
            let slots = u32_of(f, "slots")?;
            let name = str_of(f, "name")?;
            if slots < params {
                return Err(format!("{name}: fewer slots than parameters"));
            }
            let name = self.intern(name);
            let file = file_of(f)?;
            self.p.fns.push(Func { name, span, acts: bool_of(f, "acts")?, params, slots, body: 0, n: 0, file });
        }
        let globals = arr_of(ir, "globals")?;
        for g in globals {
            let name = self.intern(str_of(g, "name")?);
            self.p.globals.push(Global { name, file: file_of(g)?, mutable: bool_of(g, "mutable")?, init: NONE });
        }
        for (i, g) in globals.iter().enumerate() {
            self.nesting = 0;
            self.slots = 0;
            self.p.globals[i].init = self.expr(get(g, "init")?)?;
        }
        for (id, f) in fns.iter().enumerate() {
            self.nesting = 0;
            self.slots = self.p.fns[id].slots;
            let (body, n) = self.block(arr_of(f, "body")?)?;
            let func = &mut self.p.fns[id];
            func.body = body;
            func.n = n;
        }
        self.p.main = u32_of(ir, "main")?;
        let main = self.p.fns.get(self.p.main as usize).ok_or("no onTick")?;
        if self.p.str(main.name) != MAIN {
            return Err("main is not onTick".into());
        }
        if main.params != 0 {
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
                if str_of(t, "k")? == "index" {
                    let on = self.expr(get(t, "e")?)?;
                    let i = self.expr(get(t, "i")?)?;
                    return Ok(S::SetItem { on, i, op, e: self.expr(get(s, "e")?)? });
                }
                if str_of(t, "k")? == "field" {
                    let on = self.expr(get(t, "e")?)?;
                    let key = self.intern(str_of(t, "name")?);
                    return Ok(S::SetField { on, key, op, e: self.expr(get(s, "e")?)? });
                }
                let e = self.expr(get(s, "e")?)?;
                match str_of(t, "k")? {
                    "local" => S::SetLocal { slot: self.slot(t)?, op, e },
                    _ => S::SetGlobal { slot: self.global(t)?, op, e },
                }
            }
            "expr" => S::Expr(self.expr(get(s, "e")?)?),
            "if" => {
                let c = self.expr(get(s, "c")?)?;
                self.test_of(c);
                let (then, nthen) = self.block(arr_of(s, "then")?)?;
                let (els, nels) = match get(s, "else")? {
                    Json::Null => (NONE, 0),
                    e => self.block(e.as_array().ok_or("`else` is not a list")?)?,
                };
                S::If { c, then, nthen, els, nels }
            }
            "while" => {
                let c = self.expr(get(s, "c")?)?;
                self.test_of(c);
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

    fn global(&self, j: &Json) -> R<u32> {
        let g = u32_of(j, "g")?;
        if g as usize >= self.p.globals.len() {
            return Err(format!("variable {g} of {}", self.p.globals.len()));
        }
        Ok(g)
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
                Json::String(s) => match sym(e, s) {
                    Some((set, id)) => X::Sym(set, id),
                    None => X::Str(self.intern(s)),
                },
                Json::Bool(b) => X::Bool(*b),
                v => X::Num(num_of(v)?),
            },
            "list" => {
                let items = arr_of(e, "items")?;
                if !items.is_empty() && items.iter().all(|i| i.get("k").and_then(|k| k.as_str()) == Some("lit")) {
                    let start = self.p.pool.len() as u32;
                    for i in items {
                        let v = match get(i, "v")? {
                            Json::String(s) => match sym(i, s) {
                                Some((set, id)) => ConstVal::Sym(set, id),
                                None => ConstVal::Str(self.intern(s)),
                            },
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
                let t = match e.get("t") {
                    None => NONE,
                    Some(_) => u32_of(e, "t")?,
                };
                X::Tmpl { head, parts: start, len, t }
            }
            "hole" => X::Hole(self.expr(get(e, "e")?)?),
            "local" => X::Local { slot: self.slot(e)?, name: self.intern(str_of(e, "name")?) },
            "global" => X::Global(self.global(e)?),
            "un" if str_of(e, "op")? == "delete" => {
                let at = get(e, "e")?;
                let on = self.expr(get(at, "e")?)?;
                match str_of(at, "k")? {
                    "member" => X::Delete { e: on, key: self.intern(str_of(at, "name")?), i: NONE },
                    "index" => X::Delete { e: on, key: NONE, i: self.expr(get(at, "i")?)? },
                    k => return Err(format!("delete of {k}")),
                }
            }
            "un" => {
                let x = self.expr(get(e, "e")?)?;
                match str_of(e, "op")? {
                    "!" => {
                        self.test_of(x);
                        X::Not(x)
                    }
                    "-" => X::Neg(x),
                    "+" => X::Pos(x),
                    "typeof" => X::TypeOf(x),
                    op => return Err(format!("unary {op}")),
                }
            }
            "bin" => {
                let op = str_of(e, "op")?;
                let (lj, rj) = (get(e, "l")?, get(e, "r")?);
                let l = self.expr(lj)?;
                let r = self.expr(rj)?;
                // A Tick is no number the host compares: its fact is compared as the runtime compares it, and faults.
                // `bot.cpu`'s are the runtime's own to answer.
                let fact = |j: &Json| {
                    matches!(j.get("k").and_then(|k| k.as_str()), Some("bot" | "member"))
                        && j.get("known").is_none()
                        && j.get("name")
                            .and_then(|n| n.as_str())
                            .and_then(Name::of)
                            .is_some_and(|n| !tick_fact(n) && !matches!(n, Name::CpuUsed | Name::CpuRemaining))
                };
                let (lin, num) = (|e| self.linear(e), |e| self.number(e));
                let side = if (lin(l) && lin(r))
                    || (lin(l) && !self.askable(l) && num(r))
                    || (num(l) && lin(r) && !self.askable(r))
                {
                    Side::Lin
                } else {
                    match (fact(lj), fact(rj)) {
                        (true, false) => Side::Left,
                        (false, true) => Side::Right,
                        _ => Side::None,
                    }
                };
                let cmp = |op| X::Cmp { op, side, l, r };
                match op {
                    "in" => X::In { key: l, e: r },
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
            "cond" => {
                let c = self.expr(get(e, "c")?)?;
                self.test_of(c);
                X::Cond { c, t: self.expr(get(e, "t")?)?, f: self.expr(get(e, "f")?)? }
            }
            "call" => {
                let f = u32_of(e, "f")?;
                if f as usize >= self.p.fns.len() {
                    return Err(format!("function {f} of {}", self.p.fns.len()));
                }
                let (args, n) = self.exprs(arr_of(e, "args")?)?;
                X::Call { f, args, n }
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
            "bot" if matches!(str_of(e, "name")?, "setStatus" | "log") => {
                let log = str_of(e, "name")? == "log";
                let args = arr_of(e, "args")?;
                let (Some(first), true) = (args.first(), args.len() <= 2) else {
                    return Err(format!("a note of {} arguments", args.len()));
                };
                let md = match args.get(1) {
                    None => true,
                    Some(o) => get(o, "v")?.as_bool().ok_or("a note's markdown is not a boolean")?,
                };
                if !log && str_of(first, "k")? == "list" {
                    let (arg, n) = self.exprs(arr_of(first, "items")?)?;
                    if n == 0 || n as usize > crate::api::NOTE_LINES {
                        return Err(format!("a status of {n} lines"));
                    }
                    X::Note { log, md, arg, n }
                } else {
                    X::Note { log, md, arg: self.expr(first)?, n: 0 }
                }
            }
            "bot" => {
                let name = str_of(e, "name")?;
                let name = Name::of(name).ok_or_else(|| format!("bot has no `{name}`"))?;
                let (args, n, has) = self.opt_args(e)?;
                if !has && name == Name::Memory {
                    X::Memory(crate::run::MEM_BOT)
                } else if !has && name == Name::WorldMemory {
                    X::Memory(crate::run::MEM_WORLD)
                } else if !has && name == Name::UserMemory {
                    X::Memory(crate::run::MEM_USER)
                } else {
                    X::Bot { name, args, n, has }
                }
            }
            "member" if e.get("known").is_some() => {
                let on = self.expr(get(e, "e")?)?;
                let text = str_of(e, "name")?;
                let name = Name::of(text).ok_or_else(|| format!("no fact `{text}` known"))?;
                let v = self.expr(get(e, "known")?)?;
                if !matches!(self.p.x[v as usize], X::Num(_) | X::Str(_) | X::Sym(..) | X::Bool(_)) {
                    return Err(format!("`known` is not a literal in {}", short(e)));
                }
                X::Known { e: on, name, v }
            }
            "member" => {
                let on = self.expr(get(e, "e")?)?;
                let text = str_of(e, "name")?;
                let opt = match e.get("opt") {
                    None => false,
                    Some(o) => o.as_bool().ok_or_else(|| format!("`opt` is not a boolean in {}", short(e)))?,
                };
                let (args, n, has) = self.opt_args(e)?;
                let Some(name) = Name::of(text) else {
                    if has {
                        return Err(format!("no method `{text}`"));
                    }
                    let key = self.intern(text);
                    self.nesting -= 1;
                    return Ok((X::Field { e: on, key, opt }, span));
                };
                if !has {
                    let id = self.intern(text);
                    self.p.name_strs[name as usize] = id;
                }
                let x = X::Member { e: on, name, args, n, has, opt };
                // A Tick compared by its method, with what a test of facts takes on each side.
                if matches!(name, Name::IsAfter | Name::IsBefore | Name::Is) && has && n == 1 && !opt {
                    let (lin, num) = (|e| self.linear(e), |e| self.number(e));
                    if (lin(on) && (lin(args) || num(args))) || (num(on) && lin(args)) {
                        let at = self.p.x.len() as u32;
                        set_bit(&mut self.p.ticked, at);
                    }
                }
                x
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
            "index" => {
                let opt = match e.get("opt") {
                    None => false,
                    Some(o) => o.as_bool().ok_or_else(|| format!("`opt` is not a boolean in {}", short(e)))?,
                };
                X::Index { e: self.expr(get(e, "e")?)?, i: self.expr(get(e, "i")?)?, opt }
            }
            "obj" => {
                let props = arr_of(e, "props")?;
                let mut out = Vec::with_capacity(props.len());
                for p in props {
                    out.push(if let Some(k) = p.get("key") {
                        let key = self.intern(k.as_str().ok_or("`key` is not a text")?);
                        Prop::Named { key, v: self.expr(get(p, "v")?)? }
                    } else if let Some(k) = p.get("at") {
                        let k = self.expr(k)?;
                        Prop::Computed { k, v: self.expr(get(p, "v")?)? }
                    } else {
                        Prop::Spread(self.expr(get(p, "spread")?)?)
                    });
                }
                let start = self.p.props.len() as u32;
                self.p.props.extend(out);
                X::Object { start, len: props.len() as u32 }
            }
            k => return Err(format!("expression {k}")),
        };
        self.nesting -= 1;
        Ok((x, span))
    }
}
