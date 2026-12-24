//! The types of a linked program's values where they are number, string or boolean, and the uses TypeScript refuses for
//! them: an operator on the wrong kinds, a value of one kind where another is declared. What the checker cannot tell
//! (a union, a handle, a list, `undefined`) it leaves to TypeScript, so a program it passes may still be one TypeScript
//! refuses; one it refuses, TypeScript refuses too.
//!
//! A type is a declared one (`let n: number`, a parameter's, a function's return type) or what TypeScript infers: a
//! variable's from its initialiser, a function's from what it returns, the bot API's and the language's own from their
//! declarations (bot.d.ts, language.d.ts).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::CompileError;
use crate::ir::{Expr, Fn, Global, Lit, Node, Prop, Stmt, Target};
use crate::shapes::{self, Shape};

/// A declared type: none where nothing is declared, so it is inferred; else the type, where it is one of these.
pub type Declared = Option<Option<Ty>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Num,
    Str,
    Bool,
    /// A moment (bot.d.ts's `Tick`): compared and moved by its methods alone.
    Tick,
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::Num => "number",
            Ty::Str => "string",
            Ty::Bool => "boolean",
            Ty::Tick => "Tick",
        }
    }

    /// What a variable's annotation declares. A constant's type, other than one of these, TypeScript narrows to its
    /// value's, which is what is inferred.
    pub fn of_declaration(t: Option<&oxc_ast::ast::TSTypeAnnotation>, mutable: bool) -> Declared {
        Ty::of_annotation(t).filter(|t| mutable || t.is_some())
    }

    /// What an annotation declares.
    pub fn of_annotation(t: Option<&oxc_ast::ast::TSTypeAnnotation>) -> Declared {
        use oxc_ast::ast::TSType;
        t.map(|t| match &t.type_annotation {
            TSType::TSNumberKeyword(_) => Some(Ty::Num),
            TSType::TSStringKeyword(_) => Some(Ty::Str),
            TSType::TSBooleanKeyword(_) => Some(Ty::Bool),
            TSType::TSTypeReference(r) if r.type_arguments.is_none() && r.type_name.to_string() == "Tick" => {
                Some(Ty::Tick)
            }
            _ => None,
        })
    }
}

pub(crate) const API: &str = include_str!("../../../web/frontend/src/lab/bots/scripts/bot.d.ts");
pub(crate) const LANGUAGE: &str = include_str!("../../../web/frontend/src/lab/bots/scripts/language.d.ts");

/// The interfaces of options only ever written in place, in the call (compiler.rs's `OPTIONS`): no value of one is
/// read, so their members leave the members' types alone.
const WRITTEN_IN_PLACE: &[&str] = &["PlayerFilters"];

/// The members the declarations give one of these types wherever they declare them, by name: a member declared with
/// another type anywhere is not here, as whose member a value reads is not known.
fn members() -> &'static HashMap<&'static str, Ty> {
    static MEMBERS: OnceLock<HashMap<&'static str, Ty>> = OnceLock::new();
    MEMBERS.get_or_init(|| {
        let mut seen: HashMap<&str, Option<Ty>> = HashMap::new();
        let mut in_place = false;
        for line in API.lines().chain(LANGUAGE.lines()) {
            if let Some(name) = line.strip_prefix("interface ") {
                in_place = WRITTEN_IN_PLACE.contains(&name.trim_end_matches(" {"));
            } else if line == "}" {
                in_place = false;
            }
            if in_place {
                continue;
            }
            let Some(member) = line.strip_prefix("    ") else { continue };
            if member.starts_with(' ') || member.starts_with('*') || member.starts_with('/') {
                continue;
            }
            let member = member.strip_prefix("readonly ").unwrap_or(member);
            let end = member.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$')).unwrap_or(0);
            if end == 0 {
                continue;
            }
            let name = &member[..end];
            // An optional member is its type or undefined.
            let ty = member[end..].strip_prefix('?').map_or(member, |_| "").strip_suffix(';').and_then(|m| {
                let (_, t) = m.rsplit_once(": ")?;
                match t {
                    "number" => Some(Ty::Num),
                    "string" => Some(Ty::Str),
                    "boolean" => Some(Ty::Bool),
                    "Tick" => Some(Ty::Tick),
                    _ => None,
                }
            });
            seen.entry(name).and_modify(|t| *t = if *t == ty { ty } else { None }).or_insert(ty);
        }
        seen.into_iter().filter_map(|(n, t)| Some((n, t?))).collect()
    })
}

/// The bot API's methods' parameters' types (bot.d.ts's `interface Bot`), by name, an overload each: an optional
/// one's is not known.
fn bot_params() -> &'static HashMap<&'static str, Vec<Vec<Option<Ty>>>> {
    static PARAMS: OnceLock<HashMap<&'static str, Vec<Vec<Option<Ty>>>>> = OnceLock::new();
    PARAMS.get_or_init(|| {
        let ty = |t: &str| match t {
            "number" => Some(Ty::Num),
            "string" => Some(Ty::Str),
            "boolean" => Some(Ty::Bool),
            _ => None,
        };
        bot_param_types()
            .iter()
            .map(|(name, os)| (*name, os.iter().map(|ps| ps.iter().map(|p| ty(p)).collect()).collect()))
            .collect()
    })
}

/// The bot API's methods' parameters' types as declared, by name, an overload each; "" for an optional one's. A
/// `bot.packet` call's (`interface BotPacket`) by its command's name, `packet.bankDeposit`.
pub(crate) fn bot_param_types() -> &'static HashMap<&'static str, Vec<Vec<&'static str>>> {
    static PARAMS: OnceLock<HashMap<&'static str, Vec<Vec<&'static str>>>> = OnceLock::new();
    PARAMS.get_or_init(|| {
        let mut out = HashMap::new();
        for (head, prefix) in [("\ninterface Bot {\n", ""), ("\ninterface BotPacket {\n", "packet.")] {
            params_of(API.split_once(head).map_or("", |(_, b)| b), prefix, &mut out);
        }
        out
    })
}

/// The parameters' types of the one-line methods of an interface's `body`, each named `prefix` and its name.
fn params_of(body: &'static str, prefix: &str, out: &mut HashMap<&'static str, Vec<Vec<&'static str>>>) {
    for line in body.lines().take_while(|l| *l != "}") {
        let Some(m) = line.strip_prefix("    ") else { continue };
        let end = m.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(0);
        if end == 0 || !m.ends_with(';') {
            continue;
        }
        let (name, rest) = m.split_at(end);
        // The parameters: from the `(` after the type parameters to its `)`.
        let mut depth = 0;
        let mut open = None;
        let mut params = Vec::new();
        let mut from = 0;
        for (i, c) in rest.char_indices() {
            match c {
                '<' | '{' | '[' => depth += 1,
                '>' | '}' | ']' => depth -= 1,
                '(' if depth == 0 && open.is_none() => {
                    open = Some(i);
                    from = i + 1;
                }
                '(' => depth += 1,
                ')' if depth == 0 => {
                    params.push(&rest[from..i]);
                    break;
                }
                ')' => depth -= 1,
                ',' if depth == 0 && open.is_some() => {
                    params.push(&rest[from..i]);
                    from = i + 1;
                }
                _ => {}
            }
        }
        if open.is_none() {
            continue;
        }
        let tys = params
            .iter()
            .filter(|p| !p.trim().is_empty())
            .map(|p| match p.trim().split_once(": ") {
                Some((n, t)) if !n.ends_with('?') => t,
                _ => "",
            })
            .collect::<Vec<_>>();
        let name: &'static str =
            if prefix.is_empty() { name } else { Box::leak(format!("{prefix}{name}").into_boxed_str()) };
        out.entry(name).or_default().push(tys);
    }
}

/// A string's members (language.d.ts's `interface String`); a number and a boolean have none.
const STRING_MEMBERS: &[&str] = &["length", "includes", "indexOf"];

/// A Tick's members (bot.d.ts's `interface Tick`), each with what it gives.
const TICK_MEMBERS: &[(&str, Ty)] =
    &[("isAfter", Ty::Bool), ("isBefore", Ty::Bool), ("is", Ty::Bool), ("after", Ty::Tick), ("before", Ty::Tick)];

/// The program's types, as far as they are known: each variable's and each function's return.
struct Types<'p> {
    fns: &'p [Fn],
    globals: &'p [Global],
    paths: &'p [String],
    global: Vec<Option<Ty>>,
    ret: Vec<Option<Ty>>,
    /// The function's locals, while one is gone through.
    slots: Vec<Option<Ty>>,
    /// The function gone through, while one is.
    within: Option<usize>,
    /// The function's returns, while one is gone through: whether all were of one type, and which.
    returns: Option<Option<Ty>>,
    errors: Option<Vec<CompileError>>,
    file: u32,
    budget: shapes::Budget,
}

/// The uses TypeScript refuses in the program, each at its code.
pub fn check(fns: &[Fn], globals: &[Global], paths: &[String]) -> Vec<CompileError> {
    let mut t = Types {
        fns,
        globals,
        paths,
        global: globals.iter().map(|g| g.ty.flatten()).collect(),
        ret: fns.iter().map(|f| f.ret.flatten()).collect(),
        slots: Vec::new(),
        within: None,
        returns: None,
        errors: None,
        file: 0,
        budget: shapes::Budget::new(),
    };
    // A variable's and a function's types as TypeScript infers them, from the others' as far as they are known: a pass
    // more for each a type was learnt in.
    for _ in 0..64 {
        let before = (t.global.clone(), t.ret.clone());
        t.pass();
        if (t.global.clone(), t.ret.clone()) == before {
            break;
        }
    }
    t.errors = Some(Vec::new());
    t.pass();
    t.errors.unwrap_or_default()
}

impl<'p> Types<'p> {
    fn pass(&mut self) {
        for (g, global) in self.globals.iter().enumerate() {
            self.within = None;
            self.file = global.file;
            let ty = self.expr(&global.init);
            if let Some(shape) = &global.shape {
                self.literals(shape, &global.init);
            }
            if let Some(declared) = global.ty {
                self.assignable(declared, ty, &global.init, &global.name);
            } else if self.errors.is_none() {
                self.global[g] = ty;
            }
        }
        for (i, f) in self.fns.iter().enumerate() {
            self.within = Some(i);
            self.file = f.file;
            self.slots = f.slot_tys.iter().map(|t| t.flatten()).collect();
            self.slots.resize(f.slots as usize, None);
            self.returns = None;
            self.stmts(&f.body);
            if f.ret.is_none() && self.errors.is_none() {
                self.ret[i] = self.returns.flatten();
            }
        }
    }

    fn error(&mut self, n: &Node<impl Sized>, message: String) {
        let file = self.paths[self.file as usize].clone();
        if let Some(errors) = &mut self.errors {
            errors.push(CompileError { file, at: n.span.at, end: n.span.end, message });
        }
    }

    /// A value of type `ty` where `to` is declared, for `what`.
    fn assignable(&mut self, to: Option<Ty>, ty: Option<Ty>, n: &Node<Expr>, what: &str) {
        if let (Some(to), Some(ty)) = (to, ty)
            && to != ty
        {
            self.error(n, format!("`{what}` is a {}: this is a {}.", to.name(), ty.name()));
        }
    }

    fn stmts(&mut self, body: &[Node<Stmt>]) {
        for s in body {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Node<Stmt>) {
        match &s.k {
            Stmt::Let { slot, init } => {
                let ty = self.expr(init);
                if let Some(shape) = self.slot_shape(*slot) {
                    self.literals(shape, init);
                }
                match self.fns[self.within.unwrap_or(0)].slot_tys.get(*slot as usize).copied().flatten() {
                    Some(declared) => self.assignable(declared, ty, init, "this variable"),
                    None => self.slots[*slot as usize] = ty,
                }
            }
            Stmt::Set { target, op, e } => {
                let (to, name) = match target {
                    Target::Local { slot, name } => (self.slots[*slot as usize], name),
                    Target::Global { g, name } => (self.global[*g as usize], name),
                    // An item: of a type these do not follow.
                    Target::Index { e: on, i } => {
                        self.expr(on);
                        self.expr(i);
                        self.expr(e);
                        return;
                    }
                    Target::Field { e: on, .. } => {
                        self.expr(on);
                        self.expr(e);
                        return;
                    }
                };
                let ty = self.expr(e);
                let shape = match target {
                    Target::Local { slot, .. } => self.slot_shape(*slot),
                    Target::Global { g, .. } => self.globals[*g as usize].shape.as_ref(),
                    _ => None,
                };
                if *op == "="
                    && let Some(shape) = shape
                {
                    self.literals(shape, e);
                }
                match *op {
                    "=" => self.assignable(to, ty, e, name),
                    "+=" => match (to, ty) {
                        (Some(Ty::Str), _) => {}
                        (Some(Ty::Num), Some(Ty::Str)) => self.assignable(to, ty, e, name),
                        (to, ty) => self.arithmetic(s, "+=", to, ty, true),
                    },
                    op => {
                        self.arithmetic(s, op, to, ty, false);
                    }
                }
            }
            Stmt::Expr { e } => {
                self.expr(e);
            }
            Stmt::If { c, then, otherwise } => {
                self.expr(c);
                self.stmts(then);
                if let Some(o) = otherwise {
                    self.stmts(o);
                }
            }
            Stmt::While { c, body } => {
                self.expr(c);
                self.stmts(body);
            }
            Stmt::For { slot, of, body } => {
                self.expr(of);
                self.slots[*slot as usize] = None;
                self.stmts(body);
            }
            Stmt::Switch { e, cases } => {
                let on = self.expr(e);
                if on == Some(Ty::Tick) {
                    self.error(e, "A switch on a Tick: compare it with `is`.".into());
                }
                for (test, body) in cases {
                    if let Some(test) = test {
                        self.compared(e, test);
                        let ty = self.expr(test);
                        if let (Some(a), Some(b)) = (on, ty)
                            && a != b
                        {
                            self.error(test, format!("The switch is on a {}: this case is a {}.", a.name(), b.name()));
                        }
                    }
                    self.stmts(body);
                }
            }
            Stmt::Break | Stmt::Continue => {}
            Stmt::Return { e } => {
                let ty = self.expr(e);
                let Some(i) = self.within else { return };
                let f = &self.fns[i];
                if let Some(shape) = &f.ret_shape {
                    self.literals(shape, e);
                }
                if let (Some(declared), Some(ty)) = (f.ret.flatten(), ty)
                    && declared != ty
                {
                    let name = f.name.clone();
                    self.error(e, format!("{name} returns a {}: this is a {}.", declared.name(), ty.name()));
                }
                self.returns = Some(match self.returns {
                    None => ty,
                    Some(r) if r == ty => r,
                    Some(_) => None,
                });
            }
        }
    }

    /// An arithmetic operator's operands: numbers. `either`: one of them a string is `+`'s, which joins it.
    fn arithmetic(&mut self, n: &Node<impl Sized>, op: &str, l: Option<Ty>, r: Option<Ty>, either: bool) {
        if either && (l == Some(Ty::Str) || r == Some(Ty::Str)) {
            return;
        }
        let Some(bad) = [l, r].into_iter().flatten().find(|t| *t != Ty::Num) else { return };
        let message = if bad == Ty::Tick {
            format!(
                "`{op}` takes numbers, not a Tick: a Tick is a moment. Compare it with `isAfter`/`isBefore`, or move it \
                 with `after(n)`."
            )
        } else if either {
            format!("`{op}` adds numbers or joins strings, not a {}.", bad.name())
        } else {
            format!("`{op}` takes numbers, not a {}.", bad.name())
        };
        self.error(n, message);
    }

    /// The declared type of the function's local, where it may refuse a string literal.
    fn slot_shape(&self, slot: u32) -> Option<&'p Shape> {
        let fns: &'p [Fn] = self.fns;
        fns.get(self.within?)?.slot_shapes.get(slot as usize)?.as_ref()
    }

    /// The string literals of `e` where `shape` is declared, as TypeScript takes them: in the objects and lists it
    /// is made of, either way of a condition, and after `??` and `||`.
    fn literals(&mut self, shape: &Shape, e: &Node<Expr>) {
        if self.errors.is_none() || self.budget.spent() {
            return;
        }
        match &e.k {
            Expr::Lit(Lit::Str(units, set)) => {
                let s = String::from_utf16_lossy(units);
                if let Some(message) = shape.refuses(&s, &self.budget) {
                    self.error(e, message);
                } else if set.get().is_none() {
                    set.set(shape.set_of(&s, &self.budget));
                }
            }
            Expr::Obj(props) => {
                for p in props {
                    if let Prop::Named(key, v) = p {
                        let key = String::from_utf16_lossy(key);
                        // The key has no span of its own: its value's is the nearest.
                        if let Some(message) = shape.refuses_key(&key, &self.budget) {
                            self.error(v, message);
                        }
                        let member = shape.member_of(&key, &self.budget);
                        self.literals(&member, v);
                    }
                }
            }
            Expr::List(items) => {
                let item = shape.item_of(&self.budget);
                for x in items {
                    self.literals(&item, x);
                }
            }
            Expr::Cond { t, f, .. } => {
                self.literals(shape, t);
                self.literals(shape, f);
            }
            Expr::Bin { op: "??" | "||", r, .. } => self.literals(shape, r),
            _ => {}
        }
    }

    /// A string literal compared with a fact of `bot` (`bot.realm == "kimchi"`) or a variable of a declared type,
    /// against that type: one it never equals TypeScript refuses. Compared with a member the host answers with a fixed
    /// set's name (`step.kind`), whatever it is a member of, it is marked as of that set where it is one of its names.
    fn compared(&mut self, a: &Node<Expr>, b: &Node<Expr>) {
        if self.errors.is_none() {
            return;
        }
        for (other, lit) in [(a, b), (b, a)] {
            let Expr::Lit(Lit::Str(units, set)) = &lit.k else { continue };
            let other = if let Expr::Chain(e) = &other.k { e } else { other };
            match &other.k {
                Expr::Bot { name, args: None } => {
                    let shape = Shape::of_bot(name, &self.budget);
                    self.literals(&shape, lit);
                }
                Expr::Local { slot, .. } => {
                    if let Some(shape) = self.slot_shape(*slot) {
                        self.literals(shape, lit);
                    }
                }
                Expr::Global { g, .. } => {
                    let globals: &'p [Global] = self.globals;
                    if let Some(shape) = &globals[*g as usize].shape {
                        self.literals(shape, lit);
                    }
                }
                Expr::Member { name, args: None, .. } | Expr::Known { name, .. } if set.get().is_none() => {
                    let of = shapes::member_set(name);
                    set.set(of.filter(|s| s.id(&String::from_utf16_lossy(units)).is_some()));
                }
                _ => {}
            }
        }
    }

    /// The arguments of one of the bot API's methods (`bot`) or of a declared function, against their declared
    /// types' string literals.
    fn api_literals(&mut self, bot: bool, name: &str, args: &[Node<Expr>]) {
        for (i, a) in args.iter().enumerate() {
            let param = shapes::param(bot, name, args.len(), i, &self.budget);
            self.literals(&param, a);
        }
    }

    /// The arguments of one of the bot API's methods, against its parameters' types: those of its overload of as many
    /// parameters, where it has one alone.
    fn api_args(&mut self, name: &str, args: &[Node<Expr>]) {
        let params = bot_params().get(name).and_then(|os| {
            let mut fit = os.iter().filter(|ps| ps.len() == args.len());
            let one = fit.next();
            if fit.next().is_some() { None } else { one.or(if os.len() == 1 { os.first() } else { None }) }
        });
        for (i, a) in args.iter().enumerate() {
            let ty = self.expr(a);
            if let (Some(Some(declared)), Some(ty)) = (params.and_then(|p| p.get(i)), ty)
                && *declared != ty
            {
                self.error(a, format!("bot.{name} takes a {} here: this is a {}.", declared.name(), ty.name()));
            }
        }
    }

    fn exprs(&mut self, es: &[Node<Expr>]) {
        for e in es {
            self.expr(e);
        }
    }

    fn expr(&mut self, n: &Node<Expr>) -> Option<Ty> {
        match &n.k {
            Expr::Lit(Lit::Num(_)) => Some(Ty::Num),
            Expr::Lit(Lit::Str(..)) => Some(Ty::Str),
            Expr::Lit(Lit::Bool(_)) => Some(Ty::Bool),
            Expr::Undef => None,
            Expr::List(items) => {
                self.exprs(items);
                None
            }
            Expr::Spread(e) | Expr::Chain(e) | Expr::Hole(e) => {
                self.expr(e);
                None
            }
            Expr::Tmpl { parts, .. } => {
                for (e, _) in parts {
                    self.expr(e);
                }
                Some(Ty::Str)
            }
            Expr::Local { slot, .. } => self.slots.get(*slot as usize).copied().flatten(),
            Expr::Global { g, .. } => self.global[*g as usize],
            Expr::Un { op, e } => {
                let ty = self.expr(e);
                match *op {
                    "!" | "delete" => Some(Ty::Bool),
                    "typeof" => Some(Ty::Str),
                    "-" => {
                        self.arithmetic(n, "-", ty, None, false);
                        Some(Ty::Num)
                    }
                    _ => {
                        if ty == Some(Ty::Tick) {
                            self.arithmetic(n, op, ty, None, false);
                        }
                        Some(Ty::Num)
                    }
                }
            }
            Expr::Bin { op, l, r } => {
                let (a, b) = (self.expr(l), self.expr(r));
                match *op {
                    "+" => {
                        self.arithmetic(n, "+", a, b, true);
                        match (a, b) {
                            (Some(Ty::Str), _) | (_, Some(Ty::Str)) => Some(Ty::Str),
                            (Some(Ty::Num), Some(Ty::Num)) => Some(Ty::Num),
                            _ => None,
                        }
                    }
                    "-" | "*" | "/" | "%" => {
                        self.arithmetic(n, op, a, b, false);
                        Some(Ty::Num)
                    }
                    "<" | "<=" | ">" | ">=" => {
                        if a == Some(Ty::Tick) || b == Some(Ty::Tick) {
                            let method = if op.starts_with('<') { "isBefore" } else { "isAfter" };
                            self.error(
                                n,
                                format!("`{op}` compares numbers or strings, not a Tick: write `a.{method}(b)`."),
                            );
                        } else if let (Some(x), Some(y)) = (a, b)
                            && (x != y || x == Ty::Bool)
                        {
                            let (x, y) = (x.name(), y.name());
                            self.error(n, format!("`{op}` compares two numbers or two strings, not a {x} and a {y}."));
                        }
                        Some(Ty::Bool)
                    }
                    "in" => Some(Ty::Bool),
                    "==" | "!=" => {
                        self.compared(l, r);
                        if a == Some(Ty::Tick) && b == Some(Ty::Tick) {
                            self.error(n, format!("`{op}` on two Ticks is refused: write `a.is(b)`."));
                        } else if let (Some(x), Some(y)) = (a, b)
                            && x != y
                        {
                            self.error(n, format!("A {} is never equal to a {}.", x.name(), y.name()));
                        }
                        Some(Ty::Bool)
                    }
                    _ => {
                        if a == b {
                            a
                        } else {
                            None
                        }
                    }
                }
            }
            Expr::Cond { c, t, f } => {
                self.expr(c);
                let (a, b) = (self.expr(t), self.expr(f));
                if a == b { a } else { None }
            }
            Expr::Call { f, fun, args } => {
                let tys: Vec<Option<Ty>> = args.iter().map(|a| self.expr(a)).collect();
                let fns: &'p [Fn] = self.fns;
                let callee = &fns[*f as usize];
                // A `this` parameter takes no argument.
                let skip = usize::from(callee.params.first().is_some_and(|p| p == "this"));
                for (i, a) in args.iter().enumerate() {
                    if let Some(Some(shape)) = callee.slot_shapes.get(i + skip) {
                        self.literals(shape, a);
                    }
                }
                for (i, (a, ty)) in args.iter().zip(tys).enumerate() {
                    let declared = callee.slot_tys.get(i + skip).copied().flatten().flatten();
                    if let (Some(d), Some(ty)) = (declared, ty)
                        && d != ty
                    {
                        let param = callee.params.get(i + skip).cloned().unwrap_or_default();
                        self.error(a, format!("{fun}'s `{param}` is a {}: this is a {}.", d.name(), ty.name()));
                    }
                }
                self.ret[*f as usize]
            }
            Expr::Cmd { fun, args } => {
                self.api_args(fun, args);
                self.api_literals(crate::compiler::bot_command(fun), fun, args);
                None
            }
            // `list(defs)`, `new Set(items)` and `new Map(pairs)`, the language's own functions, are calls of this form
            // too.
            Expr::Math { name, args }
                if matches!(name.as_str(), "list" | "Set" | "Map") || name.starts_with("Object.") =>
            {
                self.exprs(args);
                None
            }
            Expr::Math { name, args } if name == "Array.isArray" => {
                self.exprs(args);
                Some(Ty::Bool)
            }
            Expr::Math { name, args } => {
                for a in args {
                    let ty = self.expr(a);
                    self.arithmetic(a, &format!("Math.{name}"), ty, None, false);
                }
                Some(Ty::Num)
            }
            Expr::Done { msg, .. } => {
                if let Some(m) = msg {
                    self.expr(m);
                }
                None
            }
            Expr::Bot { name, args } => {
                if let Some(args) = args {
                    self.api_args(name, args);
                    self.api_literals(true, name, args);
                }
                members().get(name.as_str()).copied()
            }
            Expr::Member { e, name, args, opt } => {
                let on = self.expr(e);
                let arg = match args {
                    Some(args) if on == Some(Ty::Tick) && args.len() == 1 => self.expr(&args[0]),
                    Some(args) => {
                        self.exprs(args);
                        None
                    }
                    None => None,
                };
                if on == Some(Ty::Tick) {
                    let given = TICK_MEMBERS.iter().find(|(m, _)| *m == name.as_str()).map(|m| m.1);
                    let wants = if given == Some(Ty::Tick) { Ty::Num } else { Ty::Tick };
                    if given.is_none() {
                        self.error(n, format!("A Tick has no `{name}`."));
                    } else if let Some(a) = arg
                        && a != wants
                    {
                        let what = if wants == Ty::Tick { "a Tick" } else { "a whole number of ticks" };
                        self.error(n, format!("`{name}` takes {what}, not a {}.", a.name()));
                    }
                    return given;
                }
                if let Some(on) = on
                    && (on != Ty::Str || !STRING_MEMBERS.contains(&name.as_str()))
                {
                    self.error(n, format!("A {} has no `{name}`.", on.name()));
                    return None;
                }
                // An object's field of the name may hold anything: what a thing's fact is, TypeScript tells.
                let _ = opt;
                None
            }
            Expr::Def { .. } => None,
            Expr::Known { e, v, .. } => {
                self.expr(e);
                self.expr(v)
            }
            Expr::DefOf { e, .. } => {
                self.expr(e);
                None
            }
            Expr::Index { e, i, .. } => {
                self.expr(e);
                self.expr(i);
                None
            }
            Expr::Obj(props) => {
                for p in props {
                    match p {
                        Prop::Named(_, v) | Prop::Spread(v) => {
                            self.expr(v);
                        }
                        Prop::Computed(k, v) => {
                            self.expr(k);
                            self.expr(v);
                        }
                    }
                }
                None
            }
        }
    }
}
