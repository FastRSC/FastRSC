//! The compiler's output: lang/ir.ts's form, written as lang/export.ts's `irJson` writes it, key for key.

use std::cell::Cell;

use bot_lang::sets::Set;
use bot_lang::text::js_num;

use crate::shapes::Shape;
use crate::types::Declared;

/// A span in the source, in UTF-16 code units, as the lab's editor counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub at: u32,
    pub end: u32,
}

/// A string of the script: UTF-16, as JavaScript has it, lone surrogates included.
pub type Text = Box<[u16]>;

pub enum Lit {
    Num(f64),
    /// A string, and the fixed set of names (bot_lang's sets.rs) it is one of where its place declares one: src/types.rs
    /// marks it so, and the runtime makes it that name's id.
    Str(Text, Cell<Option<Set>>),
    Bool(bool),
}

pub enum Target {
    Local {
        slot: u32,
        name: String,
    },
    /// A top-level variable of the program: its index in `Compiled::globals`, and its name.
    Global {
        g: u32,
        name: String,
    },
    /// A list's item or an object's field by a computed key: `e[i]`.
    Index {
        e: Box<Node<Expr>>,
        i: Box<Node<Expr>>,
    },
    /// An object's field by its name: `e.name`.
    Field {
        e: Box<Node<Expr>>,
        name: String,
    },
}

/// A property of an object literal.
pub enum Prop {
    /// `name: v`, `name` (shorthand), `"name": v`, `1: v`: the key as written, a text.
    Named(Text, Node<Expr>),
    /// `[k]: v`.
    Computed(Node<Expr>, Node<Expr>),
    /// `...o`.
    Spread(Node<Expr>),
}

pub enum Expr {
    Lit(Lit),
    Undef,
    List(Vec<Node<Expr>>),
    Spread(Box<Node<Expr>>),
    /// `t` its index in `Compiled::templates`, where a note keeps it (src/notes.rs).
    Tmpl {
        head: Text,
        parts: Vec<(Node<Expr>, Text)>,
        t: Option<u32>,
    },
    /// A template's value kept for a note (src/notes.rs): `e`, a list or an object written as text.
    Hole(Box<Node<Expr>>),
    Local {
        slot: u32,
        name: String,
    },
    /// A top-level variable or constant of the program, its own file's or imported: its index and its name.
    Global {
        g: u32,
        name: String,
    },
    Un {
        op: &'static str,
        e: Box<Node<Expr>>,
    },
    Bin {
        op: &'static str,
        l: Box<Node<Expr>>,
        r: Box<Node<Expr>>,
    },
    Cond {
        c: Box<Node<Expr>>,
        t: Box<Node<Expr>>,
        f: Box<Node<Expr>>,
    },
    /// A call of a function of the program: its index in `Compiled::fns`, and its name.
    Call {
        f: u32,
        fun: String,
        args: Vec<Node<Expr>>,
    },
    Cmd {
        fun: String,
        args: Vec<Node<Expr>>,
    },
    Done {
        warning: bool,
        msg: Option<Box<Node<Expr>>>,
    },
    Bot {
        name: String,
        args: Option<Vec<Node<Expr>>>,
    },
    /// `opt` for `e?.name`: undefined when `e` is, and so is the rest of its chain.
    Member {
        e: Box<Node<Expr>>,
        name: String,
        args: Option<Vec<Node<Expr>>>,
        opt: bool,
    },
    /// A chain with a `?.` in it: where a `?.` on undefined ends it, undefined.
    Chain(Box<Node<Expr>>),
    /// A def a script names: a constant (`ItemId.COINS`) or a lookup the compiler settles (`ItemDef.byName("Coins")`).
    /// `text` is its name, as the trace says it.
    Def {
        kind: &'static str,
        id: u32,
        text: String,
    },
    /// A fact of a def the script names (`ItemId.SHARK.heals`) that the compiler knows (api.rs `DefTable::known`): the
    /// member `e.name`, `e` the def, and `v` its value, a literal. The IR writes it as the member, with `v` as its
    /// `known`, and the runtime answers `v` as a literal, the trace reading it as the member.
    Known {
        e: Box<Node<Expr>>,
        name: String,
        v: Box<Node<Expr>>,
    },
    /// A lookup by a value: `ItemDef.byId(n)`, by "id", or `ItemDef.byName(name)`, by "name".
    DefOf {
        kind: &'static str,
        by: &'static str,
        e: Box<Node<Expr>>,
    },
    Math {
        name: String,
        args: Vec<Node<Expr>>,
    },
    /// `opt` for `e?.[i]`: undefined when `e` is, and so is the rest of its chain.
    Index {
        e: Box<Node<Expr>>,
        i: Box<Node<Expr>>,
        opt: bool,
    },
    /// An object literal.
    Obj(Vec<Prop>),
}

/// A switch's case: its test, none for `default`, and its statements.
pub type Case = (Option<Node<Expr>>, Vec<Node<Stmt>>);

pub enum Stmt {
    Let { slot: u32, init: Node<Expr> },
    Set { target: Target, op: &'static str, e: Node<Expr> },
    Expr { e: Node<Expr> },
    If { c: Node<Expr>, then: Vec<Node<Stmt>>, otherwise: Option<Vec<Node<Stmt>>> },
    While { c: Node<Expr>, body: Vec<Node<Stmt>> },
    For { slot: u32, of: Node<Expr>, body: Vec<Node<Stmt>> },
    Switch { e: Node<Expr>, cases: Vec<Case> },
    Break,
    Continue,
    Return { e: Node<Expr> },
}

/// A node and its span.
pub struct Node<T> {
    pub span: Span,
    pub k: T,
}

pub struct Fn {
    pub span: Span,
    /// Its file's index in `Compiled::files`: whose source the spans are in.
    pub file: u32,
    pub name: String,
    pub acts: bool,
    pub params: Vec<String>,
    pub slots: u32,
    pub body: Vec<Node<Stmt>>,
    /// Each local's declared type, the parameters' first, where it is one src/types.rs knows.
    pub slot_tys: Vec<Declared>,
    /// The declared return type, where it is one src/types.rs knows.
    pub ret: Declared,
    /// Each local's declared type, the parameters' first, and the return's, where it may refuse a string literal.
    pub slot_shapes: Vec<Option<Shape>>,
    pub ret_shape: Option<Shape>,
}

pub struct Global {
    pub span: Span,
    pub file: u32,
    pub name: String,
    pub mutable: bool,
    pub init: Node<Expr>,
    /// The declared type, where it is one src/types.rs knows.
    pub ty: Declared,
    /// The declared type, where it may refuse a string literal.
    pub shape: Option<Shape>,
}

/// JSON as `JSON.stringify` writes it.
pub struct Json(pub String);

impl Json {
    fn raw(&mut self, s: &str) {
        self.0.push_str(s);
    }

    /// A number; one JSON has no form for as {"num": "-0"} or {"num": "Infinity"}.
    fn num(&mut self, x: f64) {
        if x == 0.0 && x.is_sign_negative() {
            self.0.push_str("{\"num\":\"-0\"}");
        } else if x.is_finite() {
            js_num(&mut self.0, x);
        } else {
            self.0.push_str("{\"num\":\"");
            js_num(&mut self.0, x);
            self.0.push_str("\"}");
        }
    }

    fn uint(&mut self, n: u32) {
        self.0.push_str(&n.to_string());
    }

    pub fn str(&mut self, s: &str) {
        let units: Vec<u16> = s.encode_utf16().collect();
        self.text(&units);
    }

    /// A string, its lone surrogates escaped, as JSON.stringify does.
    pub fn text(&mut self, s: &[u16]) {
        self.0.push('"');
        for c in char::decode_utf16(s.iter().copied()) {
            match c {
                Ok('"') => self.0.push_str("\\\""),
                Ok('\\') => self.0.push_str("\\\\"),
                Ok('\u{8}') => self.0.push_str("\\b"),
                Ok('\u{c}') => self.0.push_str("\\f"),
                Ok('\n') => self.0.push_str("\\n"),
                Ok('\r') => self.0.push_str("\\r"),
                Ok('\t') => self.0.push_str("\\t"),
                Ok(c) if (c as u32) < 0x20 => self.0.push_str(&format!("\\u{:04x}", c as u32)),
                Ok(c) => self.0.push(c),
                Err(e) => self.0.push_str(&format!("\\u{:04x}", e.unpaired_surrogate())),
            }
        }
        self.0.push('"');
    }

    fn key(&mut self, k: &str) {
        self.0.push(',');
        self.str(k);
        self.0.push(':');
    }

    fn open(&mut self, span: Span, k: Option<&str>) {
        self.raw("{\"at\":");
        self.uint(span.at);
        self.raw(",\"end\":");
        self.uint(span.end);
        if let Some(k) = k {
            self.key("k");
            self.str(k);
        }
    }

    pub(crate) fn list<T>(&mut self, xs: &[T], f: impl std::ops::Fn(&mut Self, &T)) {
        self.0.push('[');
        for (i, x) in xs.iter().enumerate() {
            if i > 0 {
                self.0.push(',');
            }
            f(self, x);
        }
        self.0.push(']');
    }

    fn exprs(&mut self, xs: &[Node<Expr>]) {
        self.list(xs, |j, x| j.expr(x));
    }

    fn stmts(&mut self, xs: &[Node<Stmt>]) {
        self.list(xs, |j, x| j.stmt(x));
    }

    pub fn expr(&mut self, e: &Node<Expr>) {
        let kind = match &e.k {
            Expr::Lit(_) => "lit",
            Expr::Undef => "undef",
            Expr::List(_) => "list",
            Expr::Spread(_) => "spread",
            Expr::Tmpl { .. } => "tmpl",
            Expr::Hole(_) => "hole",
            Expr::Local { .. } => "local",
            Expr::Global { .. } => "global",
            Expr::Un { .. } => "un",
            Expr::Bin { .. } => "bin",
            Expr::Cond { .. } => "cond",
            Expr::Call { .. } => "call",
            Expr::Cmd { .. } => "cmd",
            Expr::Done { .. } => "done",
            Expr::Bot { .. } => "bot",
            Expr::Member { .. } | Expr::Known { .. } => "member",
            Expr::Chain(_) => "chain",
            Expr::Def { .. } => "def",
            Expr::DefOf { .. } => "defOf",
            Expr::Math { .. } => "math",
            Expr::Index { .. } => "index",
            Expr::Obj(_) => "obj",
        };
        self.open(e.span, Some(kind));
        match &e.k {
            Expr::Lit(v) => {
                self.key("v");
                match v {
                    Lit::Num(x) => self.num(*x),
                    Lit::Str(s, set) => {
                        self.text(s);
                        if let Some(set) = set.get() {
                            self.key("set");
                            self.str(set.name());
                        }
                    }
                    Lit::Bool(b) => self.raw(if *b { "true" } else { "false" }),
                }
            }
            Expr::Undef => {}
            Expr::List(items) => {
                self.key("items");
                self.exprs(items);
            }
            Expr::Spread(x) => {
                self.key("e");
                self.expr(x);
            }
            Expr::Hole(x) => {
                self.key("e");
                self.expr(x);
            }
            Expr::Tmpl { head, parts, t } => {
                if let Some(t) = t {
                    self.key("t");
                    self.uint(*t);
                }
                self.key("head");
                self.text(head);
                self.key("parts");
                self.list(parts, |j, (x, text)| {
                    j.raw("{\"e\":");
                    j.expr(x);
                    j.key("text");
                    j.text(text);
                    j.raw("}");
                });
            }
            Expr::Local { slot, name } => {
                self.key("slot");
                self.uint(*slot);
                self.key("name");
                self.str(name);
            }
            Expr::Global { g, name } => {
                self.key("g");
                self.uint(*g);
                self.key("name");
                self.str(name);
            }
            Expr::Un { op, e } => {
                self.key("op");
                self.str(op);
                self.key("e");
                self.expr(e);
            }
            Expr::Bin { op, l, r } => {
                self.key("op");
                self.str(op);
                self.key("l");
                self.expr(l);
                self.key("r");
                self.expr(r);
            }
            Expr::Cond { c, t, f } => {
                self.key("c");
                self.expr(c);
                self.key("t");
                self.expr(t);
                self.key("f");
                self.expr(f);
            }
            Expr::Call { f, fun, args } => {
                self.key("f");
                self.uint(*f);
                self.key("fn");
                self.str(fun);
                self.key("args");
                self.exprs(args);
            }
            Expr::Cmd { fun, args } => {
                self.key("fn");
                self.str(fun);
                self.key("args");
                self.exprs(args);
            }
            Expr::Done { warning, msg } => {
                self.key("warning");
                self.raw(if *warning { "true" } else { "false" });
                self.key("msg");
                match msg {
                    Some(x) => self.expr(x),
                    None => self.raw("null"),
                }
            }
            Expr::Bot { name, args } => {
                self.key("name");
                self.str(name);
                self.key("args");
                self.args(args.as_deref());
            }
            Expr::Member { e, name, args, opt } => {
                self.key("e");
                self.expr(e);
                self.key("name");
                self.str(name);
                self.key("args");
                self.args(args.as_deref());
                if *opt {
                    self.key("opt");
                    self.raw("true");
                }
            }
            Expr::Known { e, name, v } => {
                self.key("e");
                self.expr(e);
                self.key("name");
                self.str(name);
                self.key("args");
                self.args(None);
                self.key("known");
                self.expr(v);
            }
            Expr::Chain(x) => {
                self.key("e");
                self.expr(x);
            }
            Expr::Def { kind, id, text } => {
                self.key("kind");
                self.str(kind);
                self.key("id");
                self.uint(*id);
                self.key("text");
                self.str(text);
            }
            Expr::DefOf { kind, by, e } => {
                self.key("kind");
                self.str(kind);
                self.key("by");
                self.str(by);
                self.key("e");
                self.expr(e);
            }
            Expr::Math { name, args } => {
                self.key("name");
                self.str(name);
                self.key("args");
                self.exprs(args);
            }
            Expr::Index { e, i, opt } => {
                self.key("e");
                self.expr(e);
                self.key("i");
                self.expr(i);
                if *opt {
                    self.key("opt");
                    self.raw("true");
                }
            }
            Expr::Obj(props) => {
                self.key("props");
                self.list(props, |j, p| {
                    match p {
                        Prop::Named(k, v) => {
                            j.raw("{\"key\":");
                            j.text(k);
                            j.key("v");
                            j.expr(v);
                        }
                        Prop::Computed(k, v) => {
                            j.raw("{\"at\":");
                            j.expr(k);
                            j.key("v");
                            j.expr(v);
                        }
                        Prop::Spread(x) => {
                            j.raw("{\"spread\":");
                            j.expr(x);
                        }
                    }
                    j.raw("}");
                });
            }
        }
        self.raw("}");
    }

    fn args(&mut self, args: Option<&[Node<Expr>]>) {
        match args {
            Some(xs) => self.exprs(xs),
            None => self.raw("null"),
        }
    }

    fn stmt(&mut self, s: &Node<Stmt>) {
        let kind = match &s.k {
            Stmt::Let { .. } => "let",
            Stmt::Set { .. } => "set",
            Stmt::Expr { .. } => "expr",
            Stmt::If { .. } => "if",
            Stmt::While { .. } => "while",
            Stmt::For { .. } => "for",
            Stmt::Switch { .. } => "switch",
            Stmt::Break => "break",
            Stmt::Continue => "continue",
            Stmt::Return { .. } => "return",
        };
        self.open(s.span, Some(kind));
        match &s.k {
            Stmt::Let { slot, init } => {
                self.key("slot");
                self.uint(*slot);
                self.key("init");
                self.expr(init);
            }
            Stmt::Set { target, op, e } => {
                self.key("target");
                match target {
                    Target::Local { slot, name } => {
                        self.raw("{\"k\":\"local\",\"slot\":");
                        self.uint(*slot);
                        self.key("name");
                        self.str(name);
                    }
                    Target::Global { g, name } => {
                        self.raw("{\"k\":\"global\",\"g\":");
                        self.uint(*g);
                        self.key("name");
                        self.str(name);
                    }
                    Target::Index { e, i } => {
                        self.raw("{\"k\":\"index\"");
                        self.key("e");
                        self.expr(e);
                        self.key("i");
                        self.expr(i);
                    }
                    Target::Field { e, name } => {
                        self.raw("{\"k\":\"field\"");
                        self.key("e");
                        self.expr(e);
                        self.key("name");
                        self.str(name);
                    }
                }
                self.raw("}");
                self.key("op");
                self.str(op);
                self.key("e");
                self.expr(e);
            }
            Stmt::Expr { e } | Stmt::Return { e } => {
                self.key("e");
                self.expr(e);
            }
            Stmt::If { c, then, otherwise } => {
                self.key("c");
                self.expr(c);
                self.key("then");
                self.stmts(then);
                self.key("else");
                match otherwise {
                    Some(xs) => self.stmts(xs),
                    None => self.raw("null"),
                }
            }
            Stmt::While { c, body } => {
                self.key("c");
                self.expr(c);
                self.key("body");
                self.stmts(body);
            }
            Stmt::For { slot, of, body } => {
                self.key("slot");
                self.uint(*slot);
                self.key("of");
                self.expr(of);
                self.key("body");
                self.stmts(body);
            }
            Stmt::Switch { e, cases } => {
                self.key("e");
                self.expr(e);
                self.key("cases");
                self.list(cases, |j, (test, body)| {
                    j.raw("{\"test\":");
                    match test {
                        Some(t) => j.expr(t),
                        None => j.raw("null"),
                    }
                    j.key("body");
                    j.stmts(body);
                    j.raw("}");
                });
            }
            Stmt::Break | Stmt::Continue => {}
        }
        self.raw("}");
    }

    pub fn global(&mut self, g: &Global) {
        self.open(g.span, None);
        self.key("file");
        self.uint(g.file);
        self.key("name");
        self.str(&g.name);
        self.key("mutable");
        self.raw(if g.mutable { "true" } else { "false" });
        self.key("init");
        self.expr(&g.init);
        self.raw("}");
    }

    pub fn fun(&mut self, f: &Fn) {
        self.open(f.span, None);
        self.key("file");
        self.uint(f.file);
        self.key("name");
        self.str(&f.name);
        self.key("acts");
        self.raw(if f.acts { "true" } else { "false" });
        self.key("params");
        self.list(&f.params, |j, p| j.str(p));
        self.key("slots");
        self.uint(f.slots);
        self.key("body");
        self.stmts(&f.body);
        self.raw("}");
    }
}
