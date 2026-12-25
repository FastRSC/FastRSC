//! Which realms each part of a linked program runs on, and the names it uses that a realm it runs on does not have:
//! Kimchi's own defs (`ItemId.DRAGON_WOODCUTTING_AXE`, past the stock game's) and skills (`"Runecraft"`), which stop a
//! bot on Radium where it uses them.
//!
//! The entry's onTick and the files' top levels run on the script's realms: `scriptConfig.realms`, else every realm.
//! A test of `bot.realm` narrows what it guards (`if`/`else`, `?:`, `&&`, `||`, `!`, `switch (bot.realm)`, and the
//! rest of a block after a branch that leaves it); a function runs on the realms of the calls that reach it.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::CompileError;
use crate::api::DEF_TABLES;
use crate::ir::{Expr, Fn, Global, Lit, Node, Span, Stmt, Target};

/// The realms, as `bot.realm` names them; a set of them is a bit each, in this order.
pub const REALMS: &[&str] = &["radium", "kimchi"];
const REALM_NAMES: &[&str] = &["Radium", "Kimchi"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Realms(u8);

impl Realms {
    pub const NONE: Realms = Realms(0);
    pub const ALL: Realms = Realms((1 << REALMS.len()) - 1);

    pub fn of(name: &str) -> Option<Realms> {
        REALMS.iter().position(|r| *r == name).map(|i| Realms(1 << i))
    }

    pub fn kimchi() -> Realms {
        Realms::of("kimchi").expect("Kimchi")
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn and(self, o: Realms) -> Realms {
        Realms(self.0 & o.0)
    }

    pub fn or(self, o: Realms) -> Realms {
        Realms(self.0 | o.0)
    }

    pub fn minus(self, o: Realms) -> Realms {
        Realms(self.0 & !o.0)
    }

    fn first(self) -> Option<usize> {
        (0..REALMS.len()).find(|i| self.0 & (1 << i) != 0)
    }

    /// As a message says them: "Radium", "Radium and Kimchi".
    pub fn names(self) -> String {
        let names: Vec<&str> = (0..REALMS.len()).filter(|i| self.0 & (1 << i) != 0).map(|i| REALM_NAMES[i]).collect();
        names.join(" and ")
    }
}

/// The realms a def is on: Kimchi's own, past the stock game's, are Kimchi's alone.
pub fn def_realms(kind: &str, id: u32) -> Realms {
    match DEF_TABLES.iter().find(|t| t.kind == kind) {
        Some(t) if id >= t.stock => Realms::kimchi(),
        _ => Realms::ALL,
    }
}

/// What Kimchi adds to the bot API (kimchi.d.ts), its defs aside.
const KIMCHI_API: &str = include_str!("../../../web/frontend/src/lab/bots/scripts/kimchi.d.ts");

/// The skills a realm alone has, by name (kimchi.d.ts's `interface KimchiSkills`), and the bot's methods that take a
/// skill (a parameter of type `Skill`).
fn skills() -> &'static (HashMap<&'static str, Realms>, HashSet<&'static str>) {
    static SKILLS: OnceLock<(HashMap<&'static str, Realms>, HashSet<&'static str>)> = OnceLock::new();
    SKILLS.get_or_init(|| {
        let body = KIMCHI_API.split_once("\ninterface KimchiSkills {\n").map_or("", |(_, b)| b);
        let only: HashMap<&str, Realms> = body
            .lines()
            .take_while(|l| *l != "}")
            .filter_map(|l| l.trim().strip_prefix("readonly ")?.split_once(':'))
            .map(|(name, _)| (name, Realms::kimchi()))
            .collect();
        let takes: HashSet<&str> = crate::types::bot_param_types()
            .iter()
            .filter(|(_, os)| os.iter().any(|ps| ps.contains(&"Skill")))
            .map(|(name, _)| *name)
            .collect();
        (only, takes)
    })
}

/// The realms a skill is on.
pub fn skill_realms(name: &str) -> Realms {
    skills().0.get(name).copied().unwrap_or(Realms::ALL)
}

/// The banks of the library's `Bank` a realm alone has, by name (library.ts's `interface KimchiBanks`).
fn kimchi_banks() -> &'static HashSet<&'static str> {
    static BANKS: OnceLock<HashSet<&'static str>> = OnceLock::new();
    BANKS.get_or_init(|| {
        let body =
            crate::modules::LIBRARY_SOURCE.split_once("\nexport interface KimchiBanks {\n").map_or("", |(_, b)| b);
        body.lines()
            .take_while(|l| *l != "}")
            .filter_map(|l| l.trim().strip_prefix("readonly ")?.split_once(':'))
            .map(|(name, _)| name)
            .collect()
    })
}

/// The realms the library's bank `name` (`Bank.NAME`) is on.
pub fn bank_realms(name: &str) -> Realms {
    if kimchi_banks().contains(name) { Realms::kimchi() } else { Realms::ALL }
}

/// The program's realm errors: each use of a name, in code that runs on a realm without it. `entry` is the entry's
/// path, `main` its onTick, `realms` what it runs on; `sources` each file's text, for the names and lines messages give.
pub struct Check<'p> {
    pub fns: &'p [Fn],
    pub globals: &'p [Global],
    pub paths: &'p [String],
    pub sources: &'p [&'p str],
    pub main: Option<u32>,
    pub realms: Realms,
}

pub fn check(c: &Check) -> Vec<CompileError> {
    let mut f = Flow {
        c,
        runs: vec![Realms::NONE; c.fns.len()],
        via: vec![vec![None; REALMS.len()]; c.fns.len()],
        aliases: c.globals.iter().map(|g| !g.mutable && is_realm(&g.init.k)).collect(),
        slots: Vec::new(),
        errors: None,
        file: 0,
        within: None,
    };
    if let Some(m) = c.main {
        f.runs[m as usize] = c.realms;
    }
    loop {
        let before = f.runs.clone();
        f.pass();
        if f.runs == before {
            break;
        }
    }
    f.errors = Some(Vec::new());
    f.pass();
    f.errors.unwrap_or_default()
}

fn is_realm(e: &Expr) -> bool {
    matches!(e, Expr::Bot { name, args: None } if name == "realm")
}

/// Where a statement list leaves to: on through its end, and out of the loop or switch around it.
#[derive(Clone, Copy)]
struct Exit {
    on: Realms,
    out: Realms,
}

/// A call that brings a realm into a function: its file, its span and the function it calls.
type Via = Option<(u32, Span, String)>;

struct Flow<'c> {
    c: &'c Check<'c>,
    /// Each function's realms: its callers'.
    runs: Vec<Realms>,
    /// Each function's first call on each realm.
    via: Vec<Vec<Via>>,
    /// The constants that are `bot.realm`.
    aliases: Vec<bool>,
    /// The function's locals that are `bot.realm`, while one is gone through.
    slots: Vec<bool>,
    errors: Option<Vec<CompileError>>,
    file: u32,
    within: Option<usize>,
}

impl Flow<'_> {
    fn pass(&mut self) {
        for g in self.c.globals {
            self.within = None;
            self.file = g.file;
            self.cond(&g.init, self.c.realms);
        }
        for i in 0..self.c.fns.len() {
            let f = &self.c.fns[i];
            if self.runs[i].is_empty() {
                continue;
            }
            self.within = Some(i);
            self.file = f.file;
            self.slots = vec![false; f.slots as usize];
            let mut set = HashSet::new();
            sets(&f.body, &mut set);
            lets(&f.body, &set, &mut self.slots);
            self.stmts(&f.body, self.runs[i]);
        }
    }

    fn stmts(&mut self, body: &[Node<Stmt>], on: Realms) -> Exit {
        let mut exit = Exit { on, out: Realms::NONE };
        for s in body {
            let e = self.stmt(s, exit.on);
            exit = Exit { on: e.on, out: exit.out.or(e.out) };
        }
        exit
    }

    fn stmt(&mut self, s: &Node<Stmt>, on: Realms) -> Exit {
        let stays = Exit { on, out: Realms::NONE };
        match &s.k {
            Stmt::Set { target: Target::Index { e: on_e, i }, e, .. } => {
                self.cond(on_e, on);
                self.cond(i, on);
                self.cond(e, on);
                stays
            }
            Stmt::Let { init: e, .. } | Stmt::Set { e, .. } | Stmt::Expr { e } => {
                self.cond(e, on);
                stays
            }
            Stmt::If { c, then, otherwise } => {
                let (t, f) = self.cond(c, on);
                let a = self.stmts(then, t);
                let b = match otherwise {
                    Some(o) => self.stmts(o, f),
                    None => Exit { on: f, out: Realms::NONE },
                };
                Exit { on: a.on.or(b.on), out: a.out.or(b.out) }
            }
            Stmt::While { c, body } => {
                let (t, _) = self.cond(c, on);
                self.stmts(body, t);
                stays
            }
            Stmt::For { of, body, .. } => {
                self.cond(of, on);
                self.stmts(body, on);
                stays
            }
            Stmt::Switch { e, cases } => {
                self.cond(e, on);
                let realm = self.realm(e);
                let tested = |t: &Option<Node<Expr>>| match t {
                    Some(Node { k: Expr::Lit(Lit::Str(s, _)), .. }) => {
                        Realms::of(&String::from_utf16_lossy(s)).unwrap_or(Realms::NONE)
                    }
                    _ => Realms::ALL,
                };
                let named = cases.iter().filter(|(t, _)| t.is_some()).fold(Realms::NONE, |a, (t, _)| a.or(tested(t)));
                let mut through = Realms::NONE;
                let mut out = Realms::NONE;
                for (test, body) in cases {
                    if let Some(t) = test {
                        self.cond(t, on);
                    }
                    let enters = match (realm, test) {
                        (false, _) => on,
                        (true, Some(_)) => on.and(tested(test)),
                        (true, None) => on.minus(named),
                    };
                    let e = self.stmts(body, enters.or(through));
                    through = e.on;
                    out = out.or(e.out);
                }
                let default = cases.iter().any(|(t, _)| t.is_none());
                let skipped = match (default, realm) {
                    (true, _) => Realms::NONE,
                    (false, true) => on.minus(named),
                    (false, false) => on,
                };
                Exit { on: out.or(through).or(skipped), out: Realms::NONE }
            }
            Stmt::Break => Exit { on: Realms::NONE, out: on },
            Stmt::Continue => Exit { on: Realms::NONE, out: Realms::NONE },
            Stmt::Return { e } => {
                self.cond(e, on);
                Exit { on: Realms::NONE, out: Realms::NONE }
            }
        }
    }

    /// Whether `e` is `bot.realm`, or a constant that is.
    fn realm(&self, e: &Node<Expr>) -> bool {
        match &e.k {
            Expr::Local { slot, .. } => self.slots.get(*slot as usize).copied().unwrap_or(false),
            Expr::Global { g, .. } => self.aliases[*g as usize],
            k => is_realm(k),
        }
    }

    /// `e` gone through on `on`; the realms on which it is true, and those on which it is false.
    fn cond(&mut self, n: &Node<Expr>, on: Realms) -> (Realms, Realms) {
        match &n.k {
            Expr::Bin { op: op @ ("==" | "!="), l, r } => {
                self.cond(l, on);
                self.cond(r, on);
                let named = match (&l.k, &r.k) {
                    (_, Expr::Lit(Lit::Str(s, _))) if self.realm(l) => Some(s),
                    (Expr::Lit(Lit::Str(s, _)), _) if self.realm(r) => Some(s),
                    _ => None,
                };
                let Some(s) = named else { return (on, on) };
                let is = Realms::of(&String::from_utf16_lossy(s)).unwrap_or(Realms::NONE);
                let (t, f) = (on.and(is), on.minus(is));
                if *op == "==" { (t, f) } else { (f, t) }
            }
            Expr::Un { op: "!", e } => {
                let (t, f) = self.cond(e, on);
                (f, t)
            }
            Expr::Bin { op: "&&", l, r } => {
                let (lt, lf) = self.cond(l, on);
                let (rt, rf) = self.cond(r, lt);
                (rt, lf.or(rf))
            }
            Expr::Bin { op: "||", l, r } => {
                let (lt, lf) = self.cond(l, on);
                let (rt, rf) = self.cond(r, lf);
                (lt.or(rt), rf)
            }
            Expr::Cond { c, t, f } => {
                let (ct, cf) = self.cond(c, on);
                let (tt, tf) = self.cond(t, ct);
                let (ft, ff) = self.cond(f, cf);
                (tt.or(ft), tf.or(ff))
            }
            _ => {
                self.expr(n, on);
                (on, on)
            }
        }
    }

    fn all(&mut self, es: &[Node<Expr>], on: Realms) {
        for e in es {
            self.cond(e, on);
        }
    }

    fn expr(&mut self, n: &Node<Expr>, on: Realms) {
        match &n.k {
            Expr::Lit(_) | Expr::Undef | Expr::Local { .. } | Expr::Global { .. } => {}
            Expr::List(xs) => self.all(xs, on),
            Expr::Spread(e) | Expr::Chain(e) | Expr::Hole(e) | Expr::Un { e, .. } | Expr::DefOf { e, .. } | Expr::Known { e, .. } => {
                self.cond(e, on);
            }
            Expr::Tmpl { parts, .. } => {
                for (e, _) in parts {
                    self.cond(e, on);
                }
            }
            Expr::Bin { l, r, .. } | Expr::Index { e: l, i: r, .. } => {
                self.cond(l, on);
                self.cond(r, on);
            }
            Expr::Obj(props) => {
                for p in props {
                    match p {
                        crate::ir::Prop::Named(_, v) | crate::ir::Prop::Spread(v) => {
                            self.cond(v, on);
                        }
                        crate::ir::Prop::Computed(k, v) => {
                            self.cond(k, on);
                            self.cond(v, on);
                        }
                    }
                }
            }
            Expr::Cond { .. } => {
                self.cond(n, on);
            }
            Expr::Call { f, fun, args } => {
                self.all(args, on);
                let f = *f as usize;
                let new = on.minus(self.runs[f]);
                for r in 0..REALMS.len() {
                    if new.0 & (1 << r) != 0 {
                        self.via[f][r] = Some((self.file, n.span, fun.clone()));
                    }
                }
                self.runs[f] = self.runs[f].or(on);
            }
            Expr::Cmd { fun, args } => {
                self.all(args, on);
                if bot_lang::api::Command::of(fun).is_some_and(|c| c.kimchi_only()) {
                    self.uses(n, Realms::kimchi(), on);
                }
            }
            Expr::Math { args, .. } => self.all(args, on),
            Expr::Done { msg, .. } => {
                if let Some(m) = msg {
                    self.cond(m, on);
                }
            }
            Expr::Bot { name, args } => {
                if let Some(args) = args {
                    self.all(args, on);
                    if skills().1.contains(name.as_str()) {
                        for a in args {
                            if let Expr::Lit(Lit::Str(s, _)) = &a.k {
                                self.uses(a, skill_realms(&String::from_utf16_lossy(s)), on);
                            }
                        }
                    }
                }
            }
            Expr::Member { e, name, args, .. } => {
                self.cond(e, on);
                if let Some(args) = args {
                    self.all(args, on);
                }
                // A bank of the library's `Bank` that a realm lacks.
                if let Expr::Global { g, .. } = &e.k
                    && let Some(global) = self.c.globals.get(*g as usize)
                    && global.name == "Bank"
                    && self.c.paths.get(global.file as usize).is_some_and(|p| p == crate::modules::LIBRARY)
                {
                    self.uses(n, bank_realms(name), on);
                }
            }
            Expr::Def { kind, id, .. } => self.uses(n, def_realms(kind, *id), on),
        }
    }

    /// A name `n` that is on `has`, used on `on`.
    fn uses(&mut self, n: &Node<Expr>, has: Realms, on: Realms) {
        let lacks = on.minus(has);
        if lacks.is_empty() || self.errors.is_none() {
            return;
        }
        let file = self.file as usize;
        let text = utf16_slice(self.c.sources[file], n.span);
        // `ItemId.BONECRUSHER` says BONECRUSHER; a call its callee, `bot.packet.bankPin`; the rest is said as written.
        let text = text.split_once('(').map_or(text, |(callee, _)| callee);
        let name = match text.rsplit_once('.') {
            _ if text.starts_with("bot.") => text,
            Some((_, n)) if n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => n,
            _ => text,
        };
        let who = if file == 0 { "this runs".to_owned() } else { format!("{} runs this", self.c.paths[0]) };
        let mut message = format!("{name} is {} only; {who} on {}", has.names(), lacks.names());
        if let Some(i) = self.within
            && let Some(r) = lacks.first()
            && let Some((at, span, fun)) = &self.via[i][r]
        {
            let line = line_of(self.c.sources[*at as usize], span.at);
            message += &format!(" (via {fun}(…) at {}:{line})", self.c.paths[*at as usize]);
        }
        message.push('.');
        let e = CompileError { file: self.c.paths[file].clone(), at: n.span.at, end: n.span.end, message };
        self.errors.as_mut().expect("errors").push(e);
    }
}

/// The locals a function sets.
fn sets(body: &[Node<Stmt>], out: &mut HashSet<u32>) {
    for s in body {
        match &s.k {
            Stmt::Set { target: Target::Local { slot, .. }, .. } => {
                out.insert(*slot);
            }
            Stmt::If { then, otherwise, .. } => {
                sets(then, out);
                if let Some(o) = otherwise {
                    sets(o, out);
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => sets(body, out),
            Stmt::Switch { cases, .. } => {
                for (_, b) in cases {
                    sets(b, out);
                }
            }
            _ => {}
        }
    }
}

/// The locals that are `bot.realm`: set to it, and never again.
fn lets(body: &[Node<Stmt>], set: &HashSet<u32>, out: &mut [bool]) {
    for s in body {
        match &s.k {
            Stmt::Let { slot, init } if is_realm(&init.k) && !set.contains(slot) => out[*slot as usize] = true,
            Stmt::If { then, otherwise, .. } => {
                lets(then, set, out);
                if let Some(o) = otherwise {
                    lets(o, set, out);
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } => lets(body, set, out),
            Stmt::Switch { cases, .. } => {
                for (_, b) in cases {
                    lets(b, set, out);
                }
            }
            _ => {}
        }
    }
}

/// The text at a span counted in UTF-16 units.
fn utf16_slice(src: &str, span: Span) -> &str {
    let (mut units, mut from, mut to) = (0u32, src.len(), src.len());
    for (i, c) in src.char_indices() {
        if units == span.at {
            from = i;
        }
        if units == span.end {
            to = i;
            break;
        }
        units += c.len_utf16() as u32;
    }
    &src[from.min(to)..to]
}

/// The line, from 1, of a UTF-16 offset.
fn line_of(src: &str, at: u32) -> usize {
    let mut units = 0u32;
    let mut line = 1;
    for c in src.chars() {
        if units >= at {
            break;
        }
        if c == '\n' {
            line += 1;
        }
        units += c.len_utf16() as u32;
    }
    line
}
