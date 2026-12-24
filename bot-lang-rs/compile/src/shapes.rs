//! The declared types a string literal is checked against, as far as they say which strings they take: a union of
//! literals (`CombatStyle`), an interface's keys (`ItemName`, `keyof ItemNames & string`), and the objects and lists
//! around them (a `Loadout`'s bands' items), from the bot API's declarations and a script's annotations. What a type
//! does not settle here (a type parameter, a conditional type, a script's own type) takes any string, so that a literal
//! refused here is one TypeScript refuses too; a def's name the defs share, which TypeScript takes, is refused besides,
//! as looking it up by name refuses it as the script runs.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock, PoisonError};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    FormalParameters, Statement, TSLiteral, TSSignature, TSType, TSTypeName, TSTypeOperatorOperator,
    TSTypeParameterDeclaration, TSTypeParameterInstantiation,
};
use oxc_span::SourceType;

use bot_lang::sets::Set;

use crate::api::{CONSTANTS, DEF_TABLES, DEFS};

/// The declarations, each by its path beside bot.d.ts: bot.d.ts and the files it references.
const DECLARATIONS: &[(&str, &str)] = &[
    ("bot.d.ts", crate::types::API),
    ("language.d.ts", crate::types::LANGUAGE),
    ("config.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/config.d.ts")),
    ("defs/items.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/items.d.ts")),
    ("defs/npcs.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/npcs.d.ts")),
    ("defs/prayers.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/prayers.d.ts")),
    ("defs/quests.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/quests.d.ts")),
    ("defs/scenery.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/scenery.d.ts")),
    ("defs/spells.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/spells.d.ts")),
    ("defs/walls.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/walls.d.ts")),
    ("kimchi.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/kimchi.d.ts")),
    ("defs/kimchi/items.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/kimchi/items.d.ts")),
    ("defs/kimchi/npcs.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/kimchi/npcs.d.ts")),
    ("defs/kimchi/quests.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/kimchi/quests.d.ts")),
    ("defs/kimchi/scenery.d.ts", include_str!("../../../web/frontend/src/lab/bots/scripts/defs/kimchi/scenery.d.ts")),
];

/// A type, as far as a string literal is checked against it.
#[derive(Clone, Debug)]
pub enum Shape {
    /// Not settled here: takes anything.
    Any,
    Str,
    Lit(String),
    /// A primitive but a string: no string, object or list.
    Prim,
    /// No string, and a structure not followed: a function, a tuple, `object`.
    Opaque,
    Union(Vec<Shape>),
    Inter(Vec<Shape>),
    /// A declared type, by its name, with its type arguments.
    Ref(String, Vec<Shape>),
    Array(Box<Shape>),
    Object(Box<Object>),
    KeyOf(Box<Shape>),
    /// `{[K in keys]?: value}`.
    Mapped(Box<Shape>, Box<Shape>),
}

#[derive(Clone, Debug, Default)]
pub struct Object {
    /// Each member's name, type, and whether it is optional.
    members: Vec<(String, Shape, bool)>,
    /// An index signature: a member of any name may be there.
    open: bool,
    /// A member of a computed key (`[defKind]`), whose name is not known here.
    computed: bool,
    /// What no string or list has: a call or construct signature, or a member of a computed key it requires.
    foreign: bool,
    /// The members by name, the first of a name.
    index: HashMap<String, usize>,
}

/// A function's or a method's parameters.
#[derive(Debug)]
struct Sig {
    params: Vec<Shape>,
    /// A rest parameter's items.
    rest: Option<Shape>,
    required: usize,
}

/// A declared type: its type parameters, and its body.
#[derive(Debug)]
struct Decl {
    params: Vec<String>,
    body: Shape,
}

/// How deep a type's declarations are followed.
const DEPTH: u32 = 32;

/// How many of the closest names an error names.
const CLOSEST: usize = 3;

/// How many of the defs a name is shared by an error names.
const LISTED: usize = 8;

/// What a top-level statement of the declarations declares.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// An interface or a type alias.
    Type,
    /// A constant or a variable.
    Value,
    Function,
}

/// The declarations' top-level statements, each as its text, by the name it declares. A statement starts on a line of
/// its own at the first column, as Prettier writes the declarations, and runs to the next; each is parsed alone, when
/// its name is first looked up, so that a compile pays only for the declarations it reads.
fn statements() -> &'static HashMap<&'static str, Vec<(Kind, &'static str)>> {
    static STATEMENTS: OnceLock<HashMap<&'static str, Vec<(Kind, &'static str)>>> = OnceLock::new();
    STATEMENTS.get_or_init(|| {
        let mut out: HashMap<&str, Vec<(Kind, &str)>> = HashMap::new();
        for (_, src) in DECLARATIONS {
            let mut open: Option<(Kind, &str, usize)> = None;
            let mut at = 0;
            for line in src.split_inclusive('\n') {
                let start = [
                    ("interface ", Kind::Type),
                    ("type ", Kind::Type),
                    ("declare const ", Kind::Value),
                    ("declare var ", Kind::Value),
                    ("declare function ", Kind::Function),
                ]
                .into_iter()
                .find_map(|(k, kind)| line.strip_prefix(k).map(|rest| (kind, rest)));
                if let Some((kind, rest)) = start {
                    if let Some((kind, name, from)) = open {
                        out.entry(name).or_default().push((kind, &src[from..at]));
                    }
                    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '$')).unwrap_or(0);
                    open = Some((kind, &rest[..end], at));
                }
                at += line.len();
            }
            if let Some((kind, name, from)) = open {
                out.entry(name).or_default().push((kind, &src[from..]));
            }
        }
        out
    })
}

/// `f` of a statement of the declarations, parsed; None when it does not parse as one.
fn parsed<R>(text: &str, f: impl FnOnce(&Statement) -> R) -> Option<R> {
    let alloc = Allocator::default();
    let r = oxc_parser::Parser::new(&alloc, text, SourceType::d_ts()).parse();
    match r.program.body.as_slice() {
        [s] if r.diagnostics.errors().next().is_none() => Some(f(s)),
        _ => None,
    }
}

/// What `make` gives for `name`, made once.
fn cached<T: Send + Sync>(
    cache: &'static Mutex<HashMap<String, &'static T>>,
    name: &str,
    make: impl FnOnce() -> T,
) -> &'static T {
    let mut cache = cache.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(t) = cache.get(name) {
        return t;
    }
    let t: &'static T = Box::leak(Box::new(make()));
    cache.insert(name.to_owned(), t);
    t
}

/// A declared type, its interface's declarations merged as TypeScript merges them; None when there is none.
fn decl(name: &str) -> Option<&'static Decl> {
    static DECLS: LazyLock<Mutex<HashMap<String, &'static Option<Decl>>>> = LazyLock::new(Mutex::default);
    let made = cached(&*DECLS, name, || {
        let texts = statements().get(name)?;
        let (mut params, mut members, mut bases, mut alias) = (Vec::new(), Object::default(), Vec::new(), None);
        for (kind, text) in texts {
            if *kind != Kind::Type {
                continue;
            }
            parsed(text, |s| match s {
                Statement::TSTypeAliasDeclaration(a) => {
                    let params = names_of(a.type_parameters.as_deref());
                    alias = Some(Decl { params, body: shape(&a.type_annotation, &|_| false) });
                }
                Statement::TSInterfaceDeclaration(i) => {
                    params = names_of(i.type_parameters.as_deref());
                    let own = object(&i.body.body, &|_| false);
                    members.members.extend(own.members);
                    members.open |= own.open;
                    members.computed |= own.computed;
                    members.foreign |= own.foreign;
                    for base in &i.extends {
                        bases.push(reference(&base.type_name, base.type_arguments.as_deref(), &|_| false));
                    }
                }
                _ => {}
            });
        }
        if alias.is_some() {
            return alias;
        }
        let own = Shape::Object(Box::new(members.indexed()));
        let body = if bases.is_empty() { own } else { Shape::Inter([own].into_iter().chain(bases).collect()) };
        Some(Decl { params, body })
    });
    made.as_ref()
}

/// The overloads of a method of `interface Bot` (`bot`) or of a declared function.
fn sigs(bot: bool, name: &str) -> &'static [Sig] {
    static BOT: OnceLock<HashMap<String, Vec<Sig>>> = OnceLock::new();
    static FUNCTIONS: LazyLock<Mutex<HashMap<String, &'static Vec<Sig>>>> = LazyLock::new(Mutex::default);
    if bot {
        let methods = BOT.get_or_init(|| {
            let mut out: HashMap<String, Vec<Sig>> = HashMap::new();
            for (kind, text) in statements().get("Bot").into_iter().flatten() {
                if *kind != Kind::Type {
                    continue;
                }
                parsed(text, |s| {
                    let Statement::TSInterfaceDeclaration(i) = s else { return };
                    for m in &i.body.body {
                        if let TSSignature::TSMethodSignature(m) = m
                            && let Some(n) = m.key.static_name()
                        {
                            let generic = names_of(m.type_parameters.as_deref());
                            let sig = sig(&m.params, &|n| generic.iter().any(|g| g == n));
                            out.entry(n.display().to_string()).or_default().push(sig);
                        }
                    }
                });
            }
            out
        });
        return methods.get(name).map_or(&[], Vec::as_slice);
    }
    cached(&*FUNCTIONS, name, || {
        let mut out = Vec::new();
        for (kind, text) in statements().get(name).into_iter().flatten() {
            if *kind != Kind::Function {
                continue;
            }
            parsed(text, |s| {
                if let Statement::FunctionDeclaration(f) = s {
                    let generic = names_of(f.type_parameters.as_deref());
                    out.push(sig(&f.params, &|n| generic.iter().any(|g| g == n)));
                }
            });
        }
        out
    })
    .as_slice()
}

/// The types of defs' names (`ItemName`, of `declare const ItemDef: Defs<ItemDef, ItemName>`), each with its kind's
/// index in DEF_TABLES.
fn def_names() -> &'static HashMap<String, usize> {
    static NAMES: OnceLock<HashMap<String, usize>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut out = HashMap::new();
        for (k, def) in DEFS.iter().enumerate() {
            for (kind, text) in statements().get(def).into_iter().flatten() {
                if *kind != Kind::Value {
                    continue;
                }
                parsed(text, |s| {
                    let Statement::VariableDeclaration(d) = s else { return };
                    for v in &d.declarations {
                        if let Some(t) = &v.type_annotation
                            && let TSType::TSTypeReference(r) = &t.type_annotation
                            && let Some(args) = &r.type_arguments
                            && let [_, TSType::TSTypeReference(n)] = args.params.as_slice()
                            && let TSTypeName::IdentifierReference(n) = &n.type_name
                        {
                            out.insert(n.name.to_string(), k);
                        }
                    }
                });
            }
        }
        out
    })
}

/// The members of a string (`members(true)`) or a list (language.d.ts's `String` and `ReadonlyArray`).
fn members(string: bool) -> &'static HashSet<String> {
    static STRING: OnceLock<HashSet<String>> = OnceLock::new();
    static LIST: OnceLock<HashSet<String>> = OnceLock::new();
    let (cell, of) = if string { (&STRING, "String") } else { (&LIST, "ReadonlyArray") };
    cell.get_or_init(|| match decl(of).map(|d| &d.body) {
        Some(Shape::Object(o)) => o.members.iter().map(|m| m.0.clone()).collect(),
        _ => HashSet::new(),
    })
}

fn names_of(d: Option<&TSTypeParameterDeclaration>) -> Vec<String> {
    d.map_or_else(Vec::new, |d| d.params.iter().map(|p| p.name.name.to_string()).collect())
}

fn sig(params: &FormalParameters, unknown: &dyn Fn(&str) -> bool) -> Sig {
    let of = |t: Option<&oxc_ast::ast::TSTypeAnnotation>| t.map_or(Shape::Any, |t| shape(&t.type_annotation, unknown));
    Sig {
        params: params.items.iter().map(|p| of(p.type_annotation.as_deref())).collect(),
        rest: params.rest.as_ref().map(|r| match of(r.type_annotation.as_deref()) {
            Shape::Array(t) => *t,
            _ => Shape::Any,
        }),
        required: params.items.iter().take_while(|p| !p.optional && p.initializer.is_none()).count(),
    }
}

fn object(members: &[TSSignature], unknown: &dyn Fn(&str) -> bool) -> Object {
    let mut o = Object::default();
    for m in members {
        match m {
            TSSignature::TSPropertySignature(p) => match p.key.static_name() {
                Some(name) => {
                    let t = p.type_annotation.as_ref().map_or(Shape::Any, |t| shape(&t.type_annotation, unknown));
                    o.members.push((name.display().to_string(), t, p.optional));
                }
                None => {
                    o.computed = true;
                    o.foreign |= !p.optional;
                }
            },
            TSSignature::TSMethodSignature(m) => match m.key.static_name() {
                Some(name) => o.members.push((name.display().to_string(), Shape::Opaque, m.optional)),
                None => {
                    o.computed = true;
                    o.foreign |= !m.optional;
                }
            },
            TSSignature::TSIndexSignature(_) => o.open = true,
            TSSignature::TSCallSignatureDeclaration(_) | TSSignature::TSConstructSignatureDeclaration(_) => {
                o.foreign = true;
            }
        }
    }
    o.indexed()
}

fn reference(name: &TSTypeName, args: Option<&TSTypeParameterInstantiation>, unknown: &dyn Fn(&str) -> bool) -> Shape {
    let TSTypeName::IdentifierReference(id) = name else { return Shape::Any };
    let name = id.name.as_str();
    if unknown(name) {
        return Shape::Any;
    }
    let mut args: Vec<Shape> = args.map_or_else(Vec::new, |a| a.params.iter().map(|t| shape(t, unknown)).collect());
    match name {
        "Array" | "ReadonlyArray" if args.len() == 1 => Shape::Array(Box::new(args.remove(0))),
        _ => Shape::Ref(name.to_owned(), args),
    }
}

/// A type as written; a name `unknown` says is not one of the declarations' is not followed.
fn shape(t: &TSType, unknown: &dyn Fn(&str) -> bool) -> Shape {
    match t {
        TSType::TSStringKeyword(_) => Shape::Str,
        TSType::TSBigIntKeyword(_)
        | TSType::TSBooleanKeyword(_)
        | TSType::TSNeverKeyword(_)
        | TSType::TSNullKeyword(_)
        | TSType::TSNumberKeyword(_)
        | TSType::TSSymbolKeyword(_)
        | TSType::TSUndefinedKeyword(_)
        | TSType::TSVoidKeyword(_)
        | TSType::TSTypePredicate(_) => Shape::Prim,
        TSType::TSObjectKeyword(_)
        | TSType::TSFunctionType(_)
        | TSType::TSConstructorType(_)
        | TSType::TSTupleType(_)
        | TSType::TSNamedTupleMember(_) => Shape::Opaque,
        TSType::TSArrayType(a) => Shape::Array(Box::new(shape(&a.element_type, unknown))),
        TSType::TSUnionType(u) => Shape::Union(u.types.iter().map(|t| shape(t, unknown)).collect()),
        TSType::TSIntersectionType(i) => Shape::Inter(i.types.iter().map(|t| shape(t, unknown)).collect()),
        TSType::TSParenthesizedType(p) => shape(&p.type_annotation, unknown),
        TSType::TSLiteralType(l) => match &l.literal {
            TSLiteral::StringLiteral(s) => Shape::Lit(s.value.display().to_string()),
            TSLiteral::TemplateLiteral(_) => Shape::Any,
            _ => Shape::Prim,
        },
        TSType::TSTypeLiteral(l) => Shape::Object(Box::new(object(&l.members, unknown))),
        TSType::TSMappedType(m) if m.name_type.is_none() => {
            let key = m.key.name.as_str();
            let value = m.type_annotation.as_ref().map_or(Shape::Any, |t| shape(t, &|n| n == key || unknown(n)));
            Shape::Mapped(Box::new(shape(&m.constraint, unknown)), Box::new(value))
        }
        TSType::TSTypeOperatorType(o) => match o.operator {
            TSTypeOperatorOperator::Keyof => Shape::KeyOf(Box::new(shape(&o.type_annotation, unknown))),
            TSTypeOperatorOperator::Readonly => shape(&o.type_annotation, unknown),
            TSTypeOperatorOperator::Unique => Shape::Prim,
        },
        TSType::TSTypeReference(r) => reference(&r.type_name, r.type_arguments.as_deref(), unknown),
        _ => Shape::Any,
    }
}

/// Whether a type takes a string, and if not, the strings it takes, with the types they are of.
enum Fit<'a> {
    /// It does; of a def's name of the kind, where only such a name takes it.
    Yes(Option<usize>),
    Unknown,
    No(Vec<(Option<&'a str>, Vec<Cow<'a, str>>)>),
}

/// The work a program's checks may do, so that a script's worst case is bounded whatever its types and literals:
/// past it, what is left is taken unchecked.
pub struct Budget(Cell<u64>);

/// The work of the checks of one program, in steps of about 20 ns, some 40 ms: a type visited, a name listed, eight
/// letters of two names compared.
const WORK: u64 = 2_000_000;

/// The steps of an error's message, as it is written and sent.
const MESSAGE: u64 = 100;

impl Budget {
    pub fn new() -> Self {
        Budget(Cell::new(WORK))
    }

    /// Whether `n` steps are left, spending them.
    fn spend(&self, n: u64) -> bool {
        let left = self.0.get();
        self.0.set(left.saturating_sub(n));
        left >= n
    }

    /// Whether it is spent.
    pub fn spent(&self) -> bool {
        self.0.get() == 0
    }
}

impl Default for Budget {
    fn default() -> Self {
        Budget::new()
    }
}

impl Object {
    /// With its members' names indexed.
    fn indexed(mut self) -> Self {
        self.index = HashMap::with_capacity(self.members.len());
        for (i, (n, _, _)) in self.members.iter().enumerate() {
            self.index.entry(n.clone()).or_insert(i);
        }
        self
    }

    fn get(&self, name: &str) -> Option<&Shape> {
        self.index.get(name).map(|i| &self.members[*i].1)
    }
}

impl Shape {
    /// What a script's annotation declares; None where no string literal is refused by it. A name `unknown` says
    /// is the script's own, or a type parameter's.
    pub fn of_annotation(t: Option<&oxc_ast::ast::TSTypeAnnotation>, unknown: &dyn Fn(&str) -> bool) -> Option<Shape> {
        match shape(&t?.type_annotation, unknown) {
            Shape::Any | Shape::Str | Shape::Prim => None,
            s => Some(s),
        }
    }

    /// The declared type's body, its type arguments in place of its parameters.
    fn resolve(name: &str, args: &[Shape], b: &Budget) -> Option<Cow<'static, Shape>> {
        // A lookup by name, under a lock.
        if !b.spend(4) {
            return None;
        }
        let d = decl(name)?;
        if d.params.is_empty() {
            return Some(Cow::Borrowed(&d.body));
        }
        let given: HashMap<&str, &Shape> =
            d.params.iter().enumerate().map(|(i, p)| (p.as_str(), args.get(i).unwrap_or(&Shape::Any))).collect();
        Some(Cow::Owned(d.body.with(&given, b)))
    }

    /// The type, its type parameters `given` replaced; Any past the budget, which takes more.
    fn with(&self, given: &HashMap<&str, &Shape>, b: &Budget) -> Shape {
        if !b.spend(1) {
            return Shape::Any;
        }
        let all = |xs: &[Shape]| xs.iter().map(|x| x.with(given, b)).collect();
        match self {
            Shape::Ref(n, args) if args.is_empty() && given.contains_key(n.as_str()) => given[n.as_str()].cloned(b),
            Shape::Ref(n, args) => Shape::Ref(n.clone(), all(args)),
            Shape::Union(xs) => Shape::Union(all(xs)),
            Shape::Inter(xs) => Shape::Inter(all(xs)),
            Shape::Array(t) => Shape::Array(Box::new(t.with(given, b))),
            Shape::KeyOf(t) => Shape::KeyOf(Box::new(t.with(given, b))),
            Shape::Mapped(k, v) => Shape::Mapped(Box::new(k.with(given, b)), Box::new(v.with(given, b))),
            Shape::Object(o) => Shape::Object(Box::new(
                Object {
                    members: o.members.iter().map(|(n, t, opt)| (n.clone(), t.with(given, b), *opt)).collect(),
                    ..Object::clone(o)
                }
                .indexed(),
            )),
            s => s.clone(),
        }
    }

    /// A copy; Any past the budget, which takes more.
    fn cloned(&self, b: &Budget) -> Shape {
        self.with(&HashMap::new(), b)
    }

    /// Whether the object type takes a value whose members are `has`: all it requires are there.
    fn weak_for(o: &Object, has: &HashSet<String>) -> bool {
        !o.foreign && o.members.iter().all(|(n, _, optional)| *optional || has.contains(n))
    }

    fn fit(&self, s: &str, depth: u32, b: &Budget) -> Fit<'_> {
        if depth > DEPTH || !b.spend(1) {
            return Fit::Unknown;
        }
        match self {
            Shape::Any => Fit::Unknown,
            Shape::Str => Fit::Yes(None),
            Shape::Lit(x) if x == s => Fit::Yes(None),
            Shape::Lit(x) => Fit::No(vec![(None, vec![Cow::Borrowed(x)])]),
            Shape::Prim | Shape::Opaque | Shape::Array(_) => Fit::No(Vec::new()),
            Shape::Object(o) if o.open || Shape::weak_for(o, members(true)) => Fit::Unknown,
            Shape::Object(_) => Fit::No(Vec::new()),
            Shape::Mapped(..) => Fit::Unknown,
            Shape::KeyOf(t) => match t.has_key(s, depth + 1, b) {
                None => Fit::Unknown,
                Some(true) => Fit::Yes(None),
                Some(false) => match t.keys(depth + 1, b) {
                    Some(keys) => Fit::No(vec![(None, keys)]),
                    None => Fit::Unknown,
                },
            },
            Shape::Union(xs) => {
                let (mut kind, mut unknown, mut no) = (None, false, Vec::new());
                for x in xs {
                    if b.spent() {
                        return Fit::Unknown;
                    }
                    match x.fit(s, depth + 1, b) {
                        Fit::Yes(None) => return Fit::Yes(None),
                        Fit::Yes(k) => kind = k,
                        Fit::Unknown => unknown = true,
                        Fit::No(sets) => no.extend(sets),
                    }
                }
                if kind.is_some() {
                    Fit::Yes(kind)
                } else if unknown {
                    Fit::Unknown
                } else {
                    Fit::No(no)
                }
            }
            // Any of an intersection is what its others are.
            Shape::Inter(xs) => {
                let (mut kind, mut unknown, mut no) = (None, false, None::<Vec<_>>);
                for x in xs.iter().filter(|x| !matches!(x, Shape::Any)) {
                    if b.spent() {
                        return Fit::Unknown;
                    }
                    match x.fit(s, depth + 1, b) {
                        Fit::Yes(k) => kind = kind.or(k),
                        Fit::Unknown => unknown = true,
                        Fit::No(sets) => no.get_or_insert_with(Vec::new).extend(sets),
                    }
                }
                match no {
                    Some(sets) => Fit::No(sets),
                    None if unknown => Fit::Unknown,
                    None => Fit::Yes(kind),
                }
            }
            Shape::Ref(name, args) => {
                let fit = match Shape::resolve(name, args, b) {
                    None => return Fit::Unknown,
                    Some(Cow::Borrowed(body)) => body.fit(s, depth + 1, b),
                    Some(Cow::Owned(body)) => match body.fit(s, depth + 1, b) {
                        Fit::Yes(k) => Fit::Yes(k),
                        Fit::Unknown => Fit::Unknown,
                        Fit::No(sets) => {
                            let names: usize = sets.iter().map(|(_, xs)| xs.len()).sum();
                            if !b.spend(4 * names as u64) {
                                return Fit::Unknown;
                            }
                            Fit::No(
                                sets.into_iter()
                                    .map(|(of, xs)| {
                                        let of = of.map(|o| statements().get_key_value(o).map_or("", |(k, _)| *k));
                                        (of, xs.into_iter().map(|x| Cow::Owned(x.into_owned())).collect())
                                    })
                                    .collect(),
                            )
                        }
                    },
                };
                match fit {
                    Fit::Yes(None) if args.is_empty() => Fit::Yes(def_names().get(name).copied()),
                    // The literals of a type of no type arguments are named by it.
                    Fit::No(sets) if args.is_empty() => {
                        Fit::No(sets.into_iter().map(|(of, names)| (of.or(Some(name.as_str())), names)).collect())
                    }
                    f => f,
                }
            }
        }
    }

    /// Whether an object type has the key `s`; None where that is not known.
    fn has_key(&self, s: &str, depth: u32, b: &Budget) -> Option<bool> {
        if depth > DEPTH || !b.spend(1) {
            return None;
        }
        match self {
            Shape::Object(o) if !o.open && !o.computed => Some(o.index.contains_key(s)),
            // `keyof (A & B)` is `keyof A | keyof B`.
            Shape::Inter(xs) => {
                let mut found = Some(false);
                for x in xs {
                    match x.has_key(s, depth + 1, b) {
                        Some(true) => return Some(true),
                        Some(false) => {}
                        None => found = None,
                    }
                }
                found
            }
            Shape::Ref(name, args) => Shape::resolve(name, args, b)?.has_key(s, depth + 1, b),
            Shape::Mapped(k, _) => match k.fit(s, depth + 1, b) {
                Fit::Yes(_) => Some(true),
                Fit::No(_) => Some(false),
                Fit::Unknown => None,
            },
            _ => None,
        }
    }

    /// An object type's keys; None where they are not known.
    fn keys(&self, depth: u32, b: &Budget) -> Option<Vec<Cow<'_, str>>> {
        if depth > DEPTH || !b.spend(1) {
            return None;
        }
        match self {
            Shape::Object(o) if !o.open && !o.computed => {
                b.spend(o.members.len() as u64).then(|| o.members.iter().map(|m| Cow::Borrowed(m.0.as_str())).collect())
            }
            Shape::Inter(xs) => {
                let mut all = Vec::new();
                for x in xs {
                    all.extend(x.keys(depth + 1, b)?);
                }
                Some(all)
            }
            Shape::Ref(name, args) => match Shape::resolve(name, args, b)? {
                Cow::Borrowed(body) => body.keys(depth + 1, b),
                Cow::Owned(body) => {
                    let keys = body.keys(depth + 1, b)?;
                    b.spend(4 * keys.len() as u64)
                        .then(|| keys.into_iter().map(|k| Cow::Owned(k.into_owned())).collect())
                }
            },
            _ => None,
        }
    }

    /// The type an object literal's member `name` is checked against; None where no object is taken.
    fn member(&self, name: &str, depth: u32, b: &Budget) -> Option<Cow<'_, Shape>> {
        if depth > DEPTH || !b.spend(1) {
            return Some(Cow::Owned(Shape::Any));
        }
        match self {
            Shape::Any | Shape::Opaque => Some(Cow::Owned(Shape::Any)),
            Shape::Str | Shape::Lit(_) | Shape::Prim | Shape::Array(_) | Shape::KeyOf(_) => None,
            Shape::Object(o) => Some(o.get(name).map_or(Cow::Owned(Shape::Any), Cow::Borrowed)),
            Shape::Mapped(k, v) => match k.fit(name, depth + 1, b) {
                Fit::Yes(_) => Some(Cow::Borrowed(v)),
                _ => Some(Cow::Owned(Shape::Any)),
            },
            Shape::Union(xs) => some_union(xs.iter().map(|x| x.member(name, depth + 1, b)), b),
            Shape::Inter(xs) => all_inter(xs.iter().map(|x| x.member(name, depth + 1, b)), b),
            Shape::Ref(n, args) => match Shape::resolve(n, args, b) {
                None => Some(Cow::Owned(Shape::Any)),
                Some(Cow::Borrowed(body)) => body.member(name, depth + 1, b),
                Some(Cow::Owned(body)) => body.member(name, depth + 1, b).map(|m| Cow::Owned(m.cloned(b))),
            },
        }
    }

    /// The type a list literal's items are checked against; None where no list is taken.
    fn item(&self, depth: u32, b: &Budget) -> Option<Cow<'_, Shape>> {
        if depth > DEPTH || !b.spend(1) {
            return Some(Cow::Owned(Shape::Any));
        }
        match self {
            Shape::Any | Shape::Opaque | Shape::Mapped(..) => Some(Cow::Owned(Shape::Any)),
            Shape::Array(t) => Some(Cow::Borrowed(t)),
            Shape::Str | Shape::Lit(_) | Shape::Prim | Shape::KeyOf(_) => None,
            Shape::Object(o) if o.open || Shape::weak_for(o, members(false)) => Some(Cow::Owned(Shape::Any)),
            Shape::Object(_) => None,
            Shape::Union(xs) => some_union(xs.iter().map(|x| x.item(depth + 1, b)), b),
            Shape::Inter(xs) => all_inter(xs.iter().map(|x| x.item(depth + 1, b)), b),
            Shape::Ref(n, args) => match Shape::resolve(n, args, b) {
                None => Some(Cow::Owned(Shape::Any)),
                Some(Cow::Borrowed(body)) => body.item(depth + 1, b),
                Some(Cow::Owned(body)) => body.item(depth + 1, b).map(|m| Cow::Owned(m.cloned(b))),
            },
        }
    }

    pub fn member_of(&self, name: &str, b: &Budget) -> Cow<'_, Shape> {
        self.member(name, 0, b).unwrap_or(Cow::Owned(Shape::Any))
    }

    pub fn item_of(&self, b: &Budget) -> Cow<'_, Shape> {
        self.item(0, b).unwrap_or(Cow::Owned(Shape::Any))
    }

    /// Whether an object literal of the type may have a member named `key`, where the type's keys are a set of names
    /// (`{[S in Skill]?: number}`): another type's members are TypeScript's to check.
    fn key_fit(&self, key: &str, depth: u32, b: &Budget) -> Fit<'_> {
        if depth > DEPTH || !b.spend(1) {
            return Fit::Unknown;
        }
        match self {
            Shape::Mapped(k, _) => match (k.fit(key, depth + 1, b), &**k) {
                // `[Q in keyof QuestNames]`: a key of QuestNames.
                (Fit::No(sets), Shape::KeyOf(of))
                    if let Shape::Ref(name, args) = &**of
                        && args.is_empty() =>
                {
                    let label = key_label(name);
                    Fit::No(sets.into_iter().map(|(l, xs)| (l.or(Some(label)), xs)).collect())
                }
                (fit, _) => fit,
            },
            Shape::Object(o) if !o.open && !o.computed && o.get(key).is_none() => Fit::No(Vec::new()),
            Shape::Str | Shape::Lit(_) | Shape::Prim | Shape::Array(_) | Shape::KeyOf(_) => Fit::No(Vec::new()),
            Shape::Union(xs) | Shape::Inter(xs) => {
                let (mut unknown, mut no) = (false, Vec::new());
                for x in xs {
                    match x.key_fit(key, depth + 1, b) {
                        Fit::Yes(k) => return Fit::Yes(k),
                        Fit::Unknown => unknown = true,
                        Fit::No(sets) => no.extend(sets),
                    }
                }
                if unknown { Fit::Unknown } else { Fit::No(no) }
            }
            Shape::Ref(name, args) => match Shape::resolve(name, args, b) {
                None => Fit::Unknown,
                Some(Cow::Borrowed(body)) => body.key_fit(key, depth + 1, b),
                // The keys of a type of type arguments are not followed.
                Some(Cow::Owned(_)) => Fit::Unknown,
            },
            Shape::Object(_) => Fit::Yes(None),
            Shape::Any | Shape::Opaque => Fit::Unknown,
        }
    }

    /// Why an object literal of the type may not have a member named `key`; None where it may, or where that is not
    /// known here.
    pub fn refuses_key(&self, key: &str, b: &Budget) -> Option<String> {
        Shape::report(self.key_fit(key, 0, b), key, b)
    }

    /// Why the type refuses the string literal `s`; None when it takes it, or where that is not known here.
    pub fn refuses(&self, s: &str, b: &Budget) -> Option<String> {
        Shape::report(self.fit(s, 0, b), s, b)
    }

    /// The fixed set of names (bot_lang's sets.rs) the type takes the string literal `s` as one of: a union's first
    /// such; None past the budget.
    pub fn set_of(&self, s: &str, b: &Budget) -> Option<Set> {
        self.set_in(s, 0, b)
    }

    fn set_in(&self, s: &str, depth: u32, b: &Budget) -> Option<Set> {
        if depth > DEPTH || !b.spend(1) {
            return None;
        }
        match self {
            Shape::Ref(name, args)
                if args.is_empty()
                    && let Some(set) = alias_set(name) =>
            {
                set.id(s).map(|_| set)
            }
            Shape::Ref(name, args) => Shape::resolve(name, args, b)?.set_in(s, depth + 1, b),
            Shape::Union(xs) | Shape::Inter(xs) => xs.iter().find_map(|x| x.set_in(s, depth + 1, b)),
            _ => None,
        }
    }

    /// The bot API's declared type of `bot`'s member `name`.
    pub fn of_bot(name: &str, b: &Budget) -> Shape {
        Shape::Ref("Bot".to_owned(), Vec::new()).member_of(name, b).into_owned()
    }

    /// A declared type of the bot API, by its name.
    pub fn named(name: &str) -> Shape {
        Shape::Ref(name.to_owned(), Vec::new())
    }

    fn report(fit: Fit, s: &str, b: &Budget) -> Option<String> {
        match fit {
            Fit::Yes(Some(k)) => {
                let t = &DEF_TABLES[k];
                if !b.spend(4) {
                    return None;
                }
                let ids = named(k, s);
                if ids.len() > 1 && !b.spend(MESSAGE) {
                    return None;
                }
                (ids.len() > 1).then(|| {
                    let of = CONSTANTS[k];
                    let mut called: Vec<String> = ids.iter().take(LISTED).map(|id| t.called(*id, of)).collect();
                    if ids.len() > LISTED {
                        called.push(format!("{} more", ids.len() - LISTED));
                    }
                    format!("{} {}s are named {s:?}: name one by its {of}, {}.", ids.len(), t.kind, called.join(", "))
                })
            }
            Fit::Yes(None) | Fit::Unknown => None,
            Fit::No(sets) => {
                let mut labels: Vec<&str> = Vec::new();
                let mut names: Vec<&str> = Vec::new();
                for (label, xs) in &sets {
                    if let Some(l) = label
                        && !labels.contains(l)
                    {
                        labels.push(l);
                    }
                    names.extend(xs.iter().map(|x| &**x));
                }
                let closest = closest(s, &names, b);
                if closest.is_empty() || !b.spend(MESSAGE) {
                    return None;
                }
                let what = if labels.is_empty() {
                    "none of the strings declared here".to_owned()
                } else {
                    format!("no {}", labels.join(" or "))
                };
                Some(format!("{s:?} is {what}: did you mean {}?", or_list(&closest)))
            }
        }
    }
}

/// The fixed set a declared type of the name is: KimchiSkill's names are Skill's. A `kind` has no type of its own
/// (`member_set`).
fn alias_set(name: &str) -> Option<Set> {
    match name {
        "KimchiSkill" => Some(Set::Skill),
        "Kind" => None,
        n => Set::of(n),
    }
}

/// The fixed set a member of the name is answered with, of whatever it is a member: a route step's, a thing's or a
/// def's `kind`, an item def's `wieldSkill`.
pub fn member_set(name: &str) -> Option<Set> {
    match name {
        "kind" => Some(Set::Kind),
        "wieldSkill" => Some(Set::Skill),
        _ => None,
    }
}

/// "key of I", for the declared interface `I`: made once for each.
fn key_label(name: &str) -> &'static str {
    static LABELS: LazyLock<Mutex<HashMap<String, &'static String>>> = LazyLock::new(Mutex::default);
    cached(&*LABELS, name, || format!("key of {name}")).as_str()
}

/// The defs of the kind (its index in DEF_TABLES) named `s`, of either realm.
fn named(k: usize, s: &str) -> &'static [u32] {
    static NAMED: OnceLock<Vec<HashMap<&'static str, Vec<u32>>>> = OnceLock::new();
    let all = NAMED.get_or_init(|| {
        DEF_TABLES
            .iter()
            .map(|t| {
                let mut by: HashMap<&str, Vec<u32>> = HashMap::new();
                for (id, n) in t.names.iter().enumerate() {
                    by.entry(n).or_default().push(id as u32);
                }
                by
            })
            .collect()
    });
    all[k].get(s).map_or(&[], Vec::as_slice)
}

/// The union of the types of the members that have one; None when none has.
fn some_union<'a>(xs: impl Iterator<Item = Option<Cow<'a, Shape>>>, b: &Budget) -> Option<Cow<'a, Shape>> {
    let mut all: Vec<Cow<Shape>> = xs.flatten().collect();
    if all.iter().any(|x| matches!(**x, Shape::Any)) {
        return Some(Cow::Owned(Shape::Any));
    }
    match all.len() {
        0 => None,
        1 => all.pop(),
        _ => Some(Cow::Owned(Shape::Union(all.iter().map(|x| x.cloned(b)).collect()))),
    }
}

/// The intersection of the members' types, Any aside, as what it is of the others is theirs; None when one has none.
fn all_inter<'a>(xs: impl Iterator<Item = Option<Cow<'a, Shape>>>, b: &Budget) -> Option<Cow<'a, Shape>> {
    let mut all: Vec<Cow<Shape>> = xs.collect::<Option<_>>()?;
    all.retain(|x| !matches!(**x, Shape::Any));
    match all.len() {
        0 => Some(Cow::Owned(Shape::Any)),
        1 => all.pop(),
        _ => Some(Cow::Owned(Shape::Inter(all.iter().map(|x| x.cloned(b)).collect()))),
    }
}

/// `"a"`, `"a" or "b"`, `"a", "b" or "c"`.
fn or_list(xs: &[&str]) -> String {
    let quoted: Vec<String> = xs.iter().map(|x| format!("{x:?}")).collect();
    match quoted.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// The names nearest `s` by edits, ASCII case aside: those at the least distance, the first few in order; none past
/// the budget.
fn closest<'n>(s: &str, names: &[&'n str], b: &Budget) -> Vec<&'n str> {
    let mut row = Vec::new();
    let mut scored: Vec<(usize, &str)> = Vec::with_capacity(names.len());
    for n in names {
        if !b.spend(2 + (s.len() * n.len() / 8) as u64) {
            return Vec::new();
        }
        scored.push((distance(s.as_bytes(), n.as_bytes(), &mut row), n));
    }
    scored.sort_unstable();
    scored.dedup_by(|a, b| a.1 == b.1);
    let Some(&(least, _)) = scored.first() else { return Vec::new() };
    scored.into_iter().take_while(|(d, _)| *d == least).take(CLOSEST).map(|(_, n)| n).collect()
}

/// Levenshtein's distance, of bytes, ASCII case aside; `row` is the table's row, kept between calls.
fn distance(a: &[u8], b: &[u8], row: &mut Vec<usize>) -> usize {
    row.clear();
    row.extend(0..=b.len());
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (row[j + 1] + 1).min(row[j] + 1).min(diagonal + usize::from(!ca.eq_ignore_ascii_case(cb)));
            diagonal = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// The bot API's method's or a declared function's parameter `i`'s type, of the overloads `n` arguments fit: their
/// union.
pub fn param(bot: bool, name: &str, n: usize, i: usize, b: &Budget) -> Cow<'static, Shape> {
    let fit = sigs(bot, name).iter().filter(|s| n >= s.required && (n <= s.params.len() || s.rest.is_some()));
    some_union(fit.map(|s| Some(s.params.get(i).or(s.rest.as_ref()).map_or(Cow::Owned(Shape::Any), Cow::Borrowed))), b)
        .unwrap_or(Cow::Owned(Shape::Any))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each file a declaration references is one read here.
    #[test]
    fn every_referenced_declaration_is_read() {
        for (path, src) in DECLARATIONS {
            let dir = path.rsplit_once('/').map_or("", |(d, _)| d);
            for line in src.lines() {
                let Some(rest) = line.strip_prefix("/// <reference path=\"./") else { continue };
                let file = rest.split('"').next().unwrap_or_default();
                let full = if dir.is_empty() { file.to_owned() } else { format!("{dir}/{file}") };
                assert!(DECLARATIONS.iter().any(|(p, _)| *p == full), "{path} references {full}, which is not read");
            }
        }
    }

    #[test]
    fn the_def_names_are_known() {
        assert_eq!(def_names().get("ItemName"), Some(&0));
        assert_eq!(def_names().get("NpcName"), Some(&1));
    }

    /// Each statement of the declarations parses alone, as one: what is read of them is all there is.
    #[test]
    fn every_statement_parses_alone() {
        let mut n = 0;
        for (name, texts) in statements() {
            for (_, text) in texts {
                assert_eq!(parsed(text, |_| ()), Some(()), "{name}'s statement does not parse alone:\n{text}");
                n += 1;
            }
        }
        let starts: usize = DECLARATIONS
            .iter()
            .map(|(_, src)| {
                let alloc = Allocator::default();
                oxc_parser::Parser::new(&alloc, src, SourceType::d_ts()).parse().program.body.len()
            })
            .sum();
        assert_eq!(n, starts, "the declarations have statements not read");
    }

    #[test]
    fn a_literal_is_of_the_fixed_set_its_type_names() {
        let b = Budget::new();
        assert_eq!(Shape::named("ItemRef").set_of("Lobster", &b), Some(Set::ItemName));
        assert_eq!(Shape::named("ItemRef").set_of("Lobstr", &b), None);
        assert_eq!(Shape::of_bot("realm", &b).set_of("kimchi", &b), Some(Set::Realm));
        assert_eq!(Shape::named("KimchiSkill").set_of("Runecraft", &b), Some(Set::Skill));
        assert_eq!(param(true, "level", 1, 0, &b).set_of("Hits", &b), Some(Set::Skill));
        assert_eq!(Shape::named("ItemDef").member_of("wieldSkill", &b).set_of("Hits", &b), member_set("wieldSkill"));
        // The route steps' kinds are the set's first, and the rest are things' and defs'.
        let body = Shape::resolve("RouteStep", &[], &b).expect("RouteStep");
        let Shape::Union(steps) = &*body else { panic!("RouteStep is a union") };
        let of: Vec<String> = steps
            .iter()
            .map(|s| match &*s.member_of("kind", &b) {
                Shape::Lit(k) => k.clone(),
                k => panic!("a kind {k:?}"),
            })
            .collect();
        assert_eq!(of, Set::Kind.names()[..of.len()]);
        assert!(Set::Kind.names()[of.len()..].contains(&"groundItem"));
    }

    #[test]
    fn closest_names_by_edits() {
        assert_eq!(closest("Lobstr", &["Lobster", "Shark", "Raw lobster"], &Budget::new()), vec!["Lobster"]);
        assert_eq!(or_list(&["a", "b", "c"]), "\"a\", \"b\" or \"c\"");
    }
}
