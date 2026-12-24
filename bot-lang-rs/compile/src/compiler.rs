//! A file's TypeScript, lowered to the interpreter's form (lang/ir.ts), read from oxc's tree. Only the subset the
//! interpreter runs is accepted: anything else is an error at its node, never code that runs differently from
//! TypeScript. Types are TypeScript's to check (the editor, scripts/tsconfig.json); here they are only skipped.
//!
//! The game's names are built in, as the declarations make them ambient: `bot` and its commands (`bot.walk`), `done`,
//! `idle`, `list`, `WARNING`, each kind's constants and lookups, and the types. Both realms' defs are named; a def the
//! realm running lacks stops the bot where it is used.
//!
//! A file is compiled in two passes, which modules.rs drives over the program's files: `declare` reads its top level
//! (what it declares, imports and exports), and `compile`, once every file's names are linked, its code.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use oxc_ast::ast::ImportOrExportKind;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentOperator, AssignmentTarget, BinaryOperator, BindingPattern,
    CallExpression, ChainElement, Declaration, Directive, ExportDefaultDeclarationKind, Expression, ForStatementLeft,
    Function, ImportDeclaration, ImportDeclarationSpecifier, LogicalOperator, ModuleExportName, ObjectExpression,
    ObjectPropertyKind, Program, PropertyKey, PropertyKind, SimpleAssignmentTarget, Statement, TemplateElement,
    UnaryOperator, UpdateOperator, VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_span::{GetSpan, Span as OxcSpan};

use crate::CompileError;
use crate::api::{
    ARRAY_FNS, BOT_METHODS, BOT_PROPS, BUILTINS, COLLECTIONS, COMMANDS, CONSTANTS, CPU_METHODS, DEF_LOOKUPS,
    DEF_TABLES, DEFS, DONE_TYPES, ENDS, Fact, LIBRARY_MODULE, MATH, MEMBER_METHODS, MEMBER_PROPS, OBJECT_FNS,
    ONE_OR_MANY, PACKETS, TYPES, arity,
};
use crate::ir::{Expr, Fn, Global, Json, Lit, Node, Prop, Span, Stmt, Target, Text};
use crate::modules::{Cv, Link, library_exports};
use crate::realms::{REALMS, Realms, def_realms, skill_realms};
use crate::shapes::{Budget, Shape};
use crate::source::{Positions, parens, skip_trivia, word_at};
use crate::types::{Declared, Ty};
use bot_lang::api::{MAIN, NOTE_HOLES, NOTE_LINES};
use bot_lang::sets::Set;

/// A def's fact as the literal the host's answer equals: a skill as its name of `Set::Skill`.
fn fact_lit(fact: Fact) -> Lit {
    let text = |s: &str| -> Text { s.encode_utf16().collect() };
    match fact {
        Fact::Num(x) => Lit::Num(x),
        Fact::Bool(b) => Lit::Bool(b),
        Fact::Text(s) => Lit::Str(text(s), Cell::new(None)),
        Fact::Skill(id) => Lit::Str(text(Set::Skill.names()[id as usize]), Cell::new(Some(Set::Skill))),
    }
}

/// Code refused: where, in bytes, and why.
struct Refused {
    at: u32,
    end: u32,
    message: String,
}

type R<T> = Result<T, Refused>;

fn refused<T>(span: OxcSpan, message: impl Into<String>) -> R<T> {
    Err(Refused { at: span.start, end: span.end, message: message.into() })
}

/// Whether a player acts on scenery of these commands (its def's two slots): its first is other than WalkTo, or its
/// second other than Examine, as the realm bake's sites have it (PlannerFiles.scenery).
fn scenery_acted_on(commands: &[&str]) -> bool {
    let acts =
        |i: usize, none: &str| commands.get(i).is_some_and(|c| !c.trim().is_empty() && !c.eq_ignore_ascii_case(none));
    acts(0, "WalkTo") || acts(1, "Examine")
}

/// What a top-level name is: this file's, or another's it imports (`unit`, the file's, and its name there).
#[derive(Clone)]
enum Decl {
    /// A top-level variable; `mutable` for this file's `let`s: another file's are set in that file only.
    Global {
        unit: u32,
        name: String,
        mutable: bool,
        many: bool,
    },
    Fn {
        unit: u32,
        name: String,
    },
    /// A file's scriptConfig, which only another scriptConfig reads.
    Config {
        unit: u32,
    },
    /// Imported from a file that does not compile.
    Broken {
        path: String,
    },
}

/// What a file exports by a name, as a file that imports it sees it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Export {
    Fn,
    Global { many: bool },
    Config,
}

/// An `import` of the file: what it names, resolved by modules.rs to the file it imports from.
pub struct Import {
    /// The module's text, as written, and where.
    pub spec: String,
    pub spec_span: OxcSpan,
    /// The file it names; None when there is none.
    pub target: Option<u32>,
    /// The names imported: each as the file exports it, as this one names it, and where; types aside.
    pub names: Vec<(String, String, OxcSpan)>,
    /// The names imported as types only (`import type`, `{type T}`).
    pub types: Vec<(String, OxcSpan)>,
}

/// Where code runs: in a function, or as the files start, in a top-level variable's first value or the scriptConfig.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ctx {
    Fn(u32),
    Init,
}

/// A use, as the files start, of what another file of an import cycle may not have set yet.
pub struct Use {
    pub ctx: Ctx,
    pub span: OxcSpan,
    pub what: Used,
}

#[derive(Clone, Copy)]
pub enum Used {
    /// A top-level variable read: its index in the program.
    Read(u32),
    /// A function called: what it reads, or the functions it calls do.
    Call(u32),
}

enum Resolved {
    Local {
        slot: u32,
        mutable: bool,
        many: bool,
    },
    Global {
        g: u32,
        mutable: bool,
        many: bool,
        /// Another file's.
        imported: bool,
        /// As its file declares it.
        name: String,
    },
    Fn {
        f: u32,
        name: String,
    },
    Config,
    Cmd,
    End,
    DoneType,
    Builtin,
    Bot,
    /// A kind's constants, `ItemId`: its index in `DEF_TABLES`.
    Consts(u8),
    /// A kind's lookups, `ItemDef`.
    Defs(u8),
}

/// The command `idle()`, built in beside `done()`: every other command is bot's.
const IDLE: &str = "idle";

/// bot's memories, whose fields are the script's: `bot.memory`, `bot.worldMemory`, `bot.userMemory`.
const MEMORIES: &[&str] = &["memory", "worldMemory", "userMemory"];

/// A built-in name, as a script uses it; None for a name no script has without declaring it.
fn builtin(name: &str) -> Option<Resolved> {
    Some(match name {
        "bot" => Resolved::Bot,
        IDLE => Resolved::Cmd,
        _ if arity(ENDS, name).is_some() => Resolved::End,
        _ if DONE_TYPES.contains(&name) => Resolved::DoneType,
        _ if arity(BUILTINS, name).is_some() => Resolved::Builtin,
        _ => match CONSTANTS.iter().position(|c| *c == name) {
            Some(k) => Resolved::Consts(k as u8),
            None => Resolved::Defs(DEFS.iter().position(|c| *c == name)? as u8),
        },
    })
}

/// A name a script may not declare: a built-in value or type.
fn reserved(name: &str) -> bool {
    builtin(name).is_some() || TYPES.contains(&name) || arity(COLLECTIONS, name).is_some()
}

/// Why a script may not declare `name`.
fn built_in(name: &str) -> String {
    format!("`{name}` is built in: name it otherwise.")
}

/// One of bot's commands, `bot.walk(x, y)`.
pub(crate) fn bot_command(name: &str) -> bool {
    name != IDLE && arity(COMMANDS, name).is_some()
}

/// A variable declared as one name or many (`items: Items`).
fn many_of(t: Option<&oxc_ast::ast::TSTypeAnnotation>) -> bool {
    use oxc_ast::ast::{TSType, TSTypeName};
    matches!(t.map(|t| &t.type_annotation), Some(TSType::TSTypeReference(r))
        if matches!(&r.type_name, TSTypeName::IdentifierReference(id) if ONE_OR_MANY.contains(&id.name.as_str())))
}

/// A type with `undefined` among its members: `Npc | undefined`.
fn optional(t: Option<&oxc_ast::ast::TSTypeAnnotation>) -> bool {
    use oxc_ast::ast::TSType;
    matches!(t.map(|t| &t.type_annotation), Some(TSType::TSUnionType(u))
        if u.types.iter().any(|m| matches!(m, TSType::TSUndefinedKeyword(_))))
}

const ONE_OR_MANY_USE: &str = "Use list(defs) to go through one def or many.";

/// The names every JavaScript object has from its prototype: a field of one reads or writes otherwise there.
const OWN_NAMES: &[&str] = &[
    "__proto__",
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// Refuses a field of one of `OWN_NAMES`.
fn own_name(name: &str, span: OxcSpan) -> R<()> {
    if OWN_NAMES.contains(&name) {
        return refused(span, format!("`{name}` is every JavaScript object's own: name the field otherwise."));
    }
    Ok(())
}

const UNDEFINED_NAME: &str = "`undefined` is the value undefined: name it otherwise.";

/// The methods that change a list, a Set or a Map: a statement of their own, as a call of a function is.
const CHANGES: &[&str] = &[
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "add",
    "set",
    "delete",
    "clear",
    "getAndSet",
    "compareAndSet",
    "getAndIncrement",
    "incrementAndGet",
    "getAndAdd",
    "setIfAbsent",
];

const NEEDS_VALUE: &str = "A variable needs a value; one typed `T | undefined` starts as undefined.";

const DONE_TYPE_USE: &str = "WARNING is done's first argument: done(WARNING) or done(WARNING, why).";

/// How many of a name's defs an error lists.
const LISTED: usize = 8;

/// The bot's methods whose last argument is options, `{command: "Chop"}`, by name, with the most arguments before
/// them, and the options in the order the host takes them: after those arguments, undefined for each the call leaves
/// out, each option given or undefined, to the last given. A `command` is one of the first argument's defs' commands.
/// An option of fields, `within.x`, is written in place as an object of them all, `within: {x, y, r}`, each passed.
const OPTIONS: &[(&str, u32, &[&str])] = &[
    ("nearestScenery", 1, &["command"]),
    ("nearestWall", 1, &["command"]),
    ("nearestNpc", 1, &["command", "inCombat", "index"]),
    ("nearestGroundItem", 1, &["within.x", "within.y", "within.r", "fits"]),
    ("item", 1, &["worn"]),
    ("count", 1, &["worn"]),
    // `seenBy(x, y, …)` or `seenBy(tiles, …)`: the host tells them apart by the first. Its options may be a list of
    // groups (`GROUPED`).
    ("seenBy", 2, &["npcIds", "npcs", "range"]),
    // `players(names, {…})` or `players({…})` (`ALONE`).
    (
        "players",
        1,
        &[
            "minCombatLevel",
            "maxCombatLevel",
            "nameIn",
            "nameNotIn",
            "minDistance",
            "maxDistance",
            "sameMapComponent",
            "canRange",
            "canMage",
            "canRangeMe",
            "canMageMe",
            "rangeRadius",
            "myUser",
            "attackable",
            "minWildLevel",
            "maxWildLevel",
            "skulled",
            "inCombat",
            "maxHitsPercent",
            "notFriends",
            "sort",
            "limit",
            "canReach",
            "maxSteps",
        ],
    ),
];

/// The methods whose options may be given alone, the arguments before them all left out.
const ALONE: &[&str] = &["players"];

/// The methods whose options may be a list of groups written in place, `[{npcIds: a, range: 7}, {npcIds: b}]`, and the
/// most groups each takes: each group's options all passed, undefined for each it leaves out, group after group.
const GROUPED: &[(&str, usize)] = &[("seenBy", 8)];

/// The methods whose options name a command of their first argument's defs.
fn takes_command(name: &str) -> bool {
    OPTIONS.iter().any(|(m, _, os)| *m == name && os.contains(&"command"))
}

/// Options as a call writes them: `{within: {x: …, y: …, r: …}, fits: …}`.
fn written_options(options: &[&str]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < options.len() {
        match options[i].split_once('.') {
            Some((group, _)) => {
                let fields: Vec<&str> = options[i..]
                    .iter()
                    .map_while(|o| o.split_once('.').filter(|(g, _)| *g == group).map(|(_, f)| f))
                    .collect();
                i += fields.len();
                let inner = fields.iter().map(|f| format!("{f}: …")).collect::<Vec<_>>().join(", ");
                parts.push(format!("{group}: {{{inner}}}"));
            }
            None => {
                parts.push(format!("{}: …", options[i]));
                i += 1;
            }
        }
    }
    format!("{{{}}}", parts.join(", "))
}

fn quoted(xs: &[&str]) -> String {
    xs.iter().map(|x| format!("{x:?}")).collect::<Vec<_>>().join(", ")
}

/// A statement of the top level, as TypeScript's tree has it.
enum Top<'b, 'a> {
    /// An interface or a type: only for the editor; its name when exported.
    Type(Option<&'b str>),
    Import(&'b ImportDeclaration<'a>),
    /// A function declaration: its span with its modifiers, and whether `export` is among them.
    Function {
        f: &'b Function<'a>,
        span: OxcSpan,
        exported: bool,
    },
    /// `export const scriptConfig = {…}`: the script's settings, a literal, which its ticks never read.
    Config {
        d: &'b VariableDeclaration<'a>,
        span: OxcSpan,
    },
    /// A variable statement: its span with its modifiers; `declare`d, which gives it no value.
    Var {
        d: &'b VariableDeclaration<'a>,
        span: OxcSpan,
        exported: bool,
        declared: bool,
    },
    /// `export default`, `export {a}`, `export * from`: refused, with why.
    Refused(OxcSpan, &'static str),
    Other(OxcSpan),
}

/// A statement of a function's body: a directive prologue's string is an expression statement to TypeScript.
enum Body<'b, 'a> {
    Directive(&'b Directive<'a>),
    Statement(&'b Statement<'a>),
}

pub struct Compiler<'s> {
    src: &'s str,
    pos: &'s Positions,
    /// This file's index among the program's, and its path.
    pub unit: u32,
    pub path: &'s str,
    pub errors: Vec<CompileError>,
    decls: HashMap<String, Decl>,
    /// What the file declares, in order: its functions and its top-level variables.
    pub fn_names: Vec<String>,
    pub global_names: Vec<String>,
    /// Its `export`s, values and types.
    pub exports: HashMap<String, Export>,
    pub types: HashSet<String>,
    pub imports: Vec<Import>,
    /// It declares onTick, exported or not.
    pub main: Option<(OxcSpan, bool)>,
    /// The program's names, once every file is declared.
    link: Rc<Link>,
    /// Its top-level variables and functions, compiled, by their index in the program.
    pub globals: Vec<(u32, Global)>,
    pub fns: Vec<(u32, Fn)>,
    scopes: Vec<HashMap<String, (u32, bool, bool)>>,
    slots: u32,
    /// The function's locals' declared types, for src/types.rs.
    slot_tys: Vec<Declared>,
    slot_shapes: Vec<Option<Shape>>,
    /// The names of types the file declares or imports, and the function's type parameters: not the bot API's.
    own_types: HashSet<String>,
    type_params: Vec<String>,
    loops: u32,
    switches: u32,
    /// Per function, the functions its returns call: it acts when one of them does.
    pub returns_call: HashMap<u32, Vec<u32>>,
    /// The functions with a return of a command or done().
    pub returns_action: HashSet<u32>,
    /// Functions called where they are not returned: an error for each that acts.
    pub unreturned: Vec<(OxcSpan, String, u32)>,
    /// The program's variables read and functions called, and where.
    pub uses: Vec<Use>,
    current: Ctx,
    in_return: bool,
    /// A `?.` was compiled since the chain being compiled started.
    optional: bool,
    /// scriptConfig's value.
    pub config: Option<Cv>,
    /// The names scriptConfig uses that a realm lacks, each with the realms it is set up on.
    pub config_uses: RefCell<Vec<ConfigUse>>,
    /// The realms the part of scriptConfig gone through is set up on: `lab.kimchi`'s Kimchi alone.
    config_block: Cell<Realms>,
}

/// A name of scriptConfig that only some realms have: where, what it says, the realms it is on and those its part of
/// scriptConfig is set up on.
pub struct ConfigUse {
    pub span: Span,
    pub name: String,
    pub has: Realms,
    pub block: Realms,
}

/// A def as scriptConfig's JSON has it, `{"def":"item","id":10}`: its kind and id.
fn def_of_json(s: &str) -> Option<(&str, u32)> {
    let rest = s.strip_prefix("{\"def\":\"")?;
    let (kind, rest) = rest.split_once('"')?;
    let id = rest.strip_prefix(",\"id\":")?.strip_suffix('}')?;
    Some((kind, id.parse().ok()?))
}

/// Where in scriptConfig a value is: its top, `lab`, a realm's block or `lab` itself for the fields both have, or below.
#[derive(Clone, Copy, PartialEq)]
enum Level {
    Config,
    Lab,
    Fields,
    Other,
}

impl Level {
    fn of(fields: Option<(&str, &[&str])>) -> Level {
        match fields.map(|f| f.0) {
            Some(CONFIG) => Level::Config,
            Some("scriptConfig.lab") => Level::Lab,
            Some(of) if of.starts_with("scriptConfig.lab.") => Level::Fields,
            _ => Level::Other,
        }
    }
}

/// The script's settings: `export const scriptConfig: ScriptConfig`.
pub const CONFIG: &str = "scriptConfig";
/// scriptConfig's fields, and its `lab`'s: where the lab starts the bot, and what it has there, and on each realm what
/// differs there, its fields in place of the shared ones.
const CONFIG_FIELDS: &[&str] = &["realms", "lab"];
const LAB_FIELDS: &[&str] = &["start", "stats", "inventory", "bank", "quests", "cache", "radium", "kimchi"];
const REALM_FIELDS: &[&str] = &["start", "stats", "inventory", "bank", "quests", "cache"];
const CONFIG_LITERAL: &str = "scriptConfig is written out: numbers, texts, true or false, defs (ItemId.COINS), lists \
     and objects, and another file's scriptConfig; nothing worked out.";

const EXPORT_WHERE_DECLARED: &str = "Export where it is declared: export function f(…) or export const x = ….";

/// An `import` the language does not take: why, and how to write it.
fn import_form(from: &str) -> String {
    format!("Import by name: import {{a}} from \"{from}\".")
}

const BIN: &[(BinaryOperator, &str)] = &[
    (BinaryOperator::Addition, "+"),
    (BinaryOperator::Subtraction, "-"),
    (BinaryOperator::Multiplication, "*"),
    (BinaryOperator::Division, "/"),
    (BinaryOperator::Remainder, "%"),
    (BinaryOperator::LessThan, "<"),
    (BinaryOperator::LessEqualThan, "<="),
    (BinaryOperator::GreaterThan, ">"),
    (BinaryOperator::GreaterEqualThan, ">="),
    (BinaryOperator::Equality, "=="),
    (BinaryOperator::StrictEquality, "=="),
    (BinaryOperator::Inequality, "!="),
    (BinaryOperator::StrictInequality, "!="),
];

fn assign_op(op: AssignmentOperator) -> Option<&'static str> {
    Some(match op {
        AssignmentOperator::Assign => "=",
        AssignmentOperator::Addition => "+=",
        AssignmentOperator::Subtraction => "-=",
        AssignmentOperator::Multiplication => "*=",
        AssignmentOperator::Division => "/=",
        AssignmentOperator::Remainder => "%=",
        _ => return None,
    })
}

/// `let` and `const` as TypeScript's flags have them: `await using` carries the const flag, `using` neither.
fn let_or_const(kind: VariableDeclarationKind) -> bool {
    matches!(kind, VariableDeclarationKind::Let | VariableDeclarationKind::Const | VariableDeclarationKind::AwaitUsing)
}

fn is_const(kind: VariableDeclarationKind) -> bool {
    matches!(kind, VariableDeclarationKind::Const | VariableDeclarationKind::AwaitUsing)
}

fn binding_name<'b>(p: &'b BindingPattern) -> Option<&'b str> {
    match p {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

/// The names of the types a file declares or imports, at its top level.
fn own_types(program: &Program) -> HashSet<String> {
    let mut out = HashSet::new();
    for s in &program.body {
        let name = match s {
            Statement::ImportDeclaration(i) => {
                for x in i.specifiers.iter().flatten() {
                    out.insert(x.local().name.to_string());
                }
                continue;
            }
            Statement::TSTypeAliasDeclaration(t) => &t.id.name,
            Statement::TSInterfaceDeclaration(i) => &i.id.name,
            Statement::TSEnumDeclaration(e) => &e.id.name,
            Statement::ClassDeclaration(c) if let Some(id) = &c.id => &id.name,
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::TSTypeAliasDeclaration(t) => &t.id.name,
                Declaration::TSInterfaceDeclaration(i) => &i.id.name,
                Declaration::TSEnumDeclaration(e) => &e.id.name,
                Declaration::ClassDeclaration(c) if let Some(id) = &c.id => &id.name,
                _ => continue,
            },
            Statement::ExportDefaultDeclaration(e) => match &e.declaration {
                ExportDefaultDeclarationKind::TSInterfaceDeclaration(i) => &i.id.name,
                _ => continue,
            },
            _ => continue,
        };
        out.insert(name.to_string());
    }
    out
}

fn text_of(s: &oxc_ast::ast::StringLiteral) -> Text {
    s.value.encode_utf16().collect()
}

fn cooked(t: &TemplateElement) -> Text {
    t.value.cooked.map_or_else(Box::default, |c| c.encode_utf16().collect())
}

impl<'s> Compiler<'s> {
    pub fn new(src: &'s str, pos: &'s Positions, unit: u32, path: &'s str) -> Self {
        Compiler {
            src,
            pos,
            unit,
            path,
            errors: Vec::new(),
            decls: HashMap::new(),
            fn_names: Vec::new(),
            global_names: Vec::new(),
            exports: HashMap::new(),
            types: HashSet::new(),
            imports: Vec::new(),
            main: None,
            link: Rc::default(),
            globals: Vec::new(),
            fns: Vec::new(),
            scopes: Vec::new(),
            slots: 0,
            slot_tys: Vec::new(),
            slot_shapes: Vec::new(),
            own_types: HashSet::new(),
            type_params: Vec::new(),
            loops: 0,
            switches: 0,
            returns_call: HashMap::new(),
            returns_action: HashSet::new(),
            unreturned: Vec::new(),
            uses: Vec::new(),
            current: Ctx::Init,
            in_return: false,
            optional: false,
            config: None,
            config_uses: RefCell::new(Vec::new()),
            config_block: Cell::new(Realms::ALL),
        }
    }

    fn span(&self, s: OxcSpan) -> Span {
        Span { at: self.pos.utf16(s.start), end: self.pos.utf16(s.end) }
    }

    fn node<T>(&self, s: OxcSpan, k: T) -> Node<T> {
        Node { span: self.span(s), k }
    }

    /// An error at `at..end`, in bytes of this file.
    pub fn error(&mut self, at: u32, end: u32, message: String) {
        let (at, end) = (self.pos.utf16(at), self.pos.utf16(end));
        self.errors.push(CompileError { file: self.path.to_owned(), at, end, message });
    }

    /// A refusal's error; none for one whose error is another's, made where that is.
    fn attempt(&mut self, r: R<()>) {
        if let Err(e) = r
            && !e.message.is_empty()
        {
            self.error(e.at, e.end, e.message);
        }
    }

    /// The top level's statements, each from where TypeScript has it start.
    fn tops<'b, 'a>(&self, program: &'b Program<'a>) -> Vec<Top<'b, 'a>> {
        let mut top: Vec<Top> = program.directives.iter().map(|d| Top::Other(d.span)).collect();
        let mut after = program.directives.last().map_or(0, |d| d.span.end);
        for s in &program.body {
            // Decorators oxc's parser leaves out of a statement start it, as TypeScript's parser has them.
            let first = skip_trivia(self.src, after as usize) as u32;
            let at = if first < s.span().start && self.src[first as usize..].starts_with('@') {
                first
            } else {
                s.span().start
            };
            top.push(self.top(s, at));
            after = s.span().end;
        }
        top
    }

    /// The first pass: the top level's names, imports and exports, so each body may use any of them.
    pub fn declare(&mut self, program: &Program) {
        for s in &self.tops(program) {
            let r = self.declare_top(s);
            self.attempt(r);
        }
    }

    /// The program's names, and those this file imports, bound: `exports` is each file's, `broken` whether it does not
    /// compile.
    pub fn bind(&mut self, link: Rc<Link>, exports: &[(HashMap<String, Export>, HashSet<String>)], broken: &[bool]) {
        self.link = link;
        for i in 0..self.imports.len() {
            let Some(target) = self.imports[i].target else { continue };
            let path = self.link.paths[target as usize].clone();
            let (values, types) = &exports[target as usize];
            for (name, local, span) in std::mem::take(&mut self.imports[i].names) {
                let d = if broken[target as usize] {
                    Decl::Broken { path: path.clone() }
                } else {
                    match values.get(&name) {
                        Some(Export::Fn) => Decl::Fn { unit: target, name: name.clone() },
                        Some(Export::Global { many }) => {
                            Decl::Global { unit: target, name: name.clone(), mutable: false, many: *many }
                        }
                        Some(Export::Config) => Decl::Config { unit: target },
                        None if types.contains(&name) => continue,
                        None => {
                            let message = if self.link.paths.get(target as usize).is_some_and(|p| p == LIBRARY_MODULE) {
                                format!("{LIBRARY_MODULE} has no `{name}`.")
                            } else {
                                format!("{path} exports no `{name}`.")
                            };
                            self.error(span.start, span.end, message);
                            continue;
                        }
                    }
                };
                let r = self.name(span, &local, d);
                self.attempt(r);
            }
            for (name, span) in std::mem::take(&mut self.imports[i].types) {
                if !broken[target as usize] && !values.contains_key(&name) && !types.contains(&name) {
                    self.error(span.start, span.end, format!("{path} exports no `{name}`."));
                }
            }
        }
    }

    /// The second pass: the code. `configs` is each file's scriptConfig, None while one is not compiled yet.
    pub fn compile(&mut self, program: &Program, configs: &[Option<Rc<Option<Cv>>>]) {
        self.own_types = own_types(program);
        let top = self.tops(program);
        for s in &top {
            match s {
                Top::Var { d, declared: false, .. } => {
                    for v in &d.declarations {
                        let r = self.global(v, d.kind);
                        self.attempt(r);
                    }
                }
                Top::Function { f, span, .. } => {
                    let r = self.fun(f, *span);
                    self.attempt(r);
                }
                Top::Config { d, span } => {
                    let r = self.script_config(d, *span, configs);
                    self.attempt(r);
                }
                _ => {}
            }
        }
    }

    /// A top-level statement, which starts at `at`.
    fn top<'b, 'a>(&self, s: &'b Statement<'a>, at: u32) -> Top<'b, 'a> {
        let from = |span: OxcSpan| OxcSpan::new(at, span.end);
        match s {
            Statement::TSInterfaceDeclaration(_) | Statement::TSTypeAliasDeclaration(_) => Top::Type(None),
            Statement::ImportDeclaration(i) => Top::Import(i),
            Statement::FunctionDeclaration(f) => Top::Function { f, span: from(f.span), exported: false },
            Statement::VariableDeclaration(d) => {
                Top::Var { d, span: from(d.span), exported: false, declared: d.declare }
            }
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::TSInterfaceDeclaration(i) => Top::Type(Some(i.id.name.as_str())),
                Declaration::TSTypeAliasDeclaration(t) => Top::Type(Some(t.id.name.as_str())),
                Declaration::FunctionDeclaration(f) => Top::Function { f, span: from(e.span), exported: true },
                Declaration::VariableDeclaration(d)
                    if d.declarations.iter().any(|v| binding_name(&v.id) == Some(CONFIG)) =>
                {
                    Top::Config { d, span: from(e.span) }
                }
                Declaration::VariableDeclaration(d) => {
                    Top::Var { d, span: from(e.span), exported: true, declared: d.declare }
                }
                _ => Top::Other(from(e.span)),
            },
            Statement::ExportNamedDeclaration(_)
            | Statement::ExportFromDeclaration(_)
            | Statement::ExportAllDeclaration(_)
            | Statement::TSExportAssignment(_) => Top::Refused(from(s.span()), EXPORT_WHERE_DECLARED),
            Statement::ExportDefaultDeclaration(e) => match &e.declaration {
                ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => Top::Type(None),
                _ => Top::Refused(from(e.span), "Export by name: export function f(…), not export default."),
            },
            _ => Top::Other(from(s.span())),
        }
    }

    /// What a file's `export` makes its name, as other files see it.
    fn export(&mut self, span: OxcSpan, name: &str, e: Export) -> R<()> {
        if self.exports.insert(name.to_owned(), e).is_some() {
            return refused(span, format!("`{name}` is exported twice."));
        }
        Ok(())
    }

    fn declare_top(&mut self, s: &Top) -> R<()> {
        match s {
            Top::Type(name) => {
                if let Some(n) = name {
                    self.types.insert((*n).to_owned());
                }
                Ok(())
            }
            Top::Import(i) => self.import_from(i),
            Top::Function { f, span, exported } => {
                let (Some(id), Some(_)) = (&f.id, &f.body) else {
                    return refused(*span, "A function needs a name and a body.");
                };
                // Found though refused: its error is what is wrong with it, not that there is none.
                if id.name == MAIN {
                    self.main = Some((id.span, *exported));
                }
                if f.r#async {
                    return refused(
                        self.async_span(*span),
                        "A bot's functions are not async: a function returns its action.",
                    );
                }
                if f.generator {
                    return refused(*span, "Generators are not supported.");
                }
                let name = id.name.as_str();
                self.name(id.span, name, Decl::Fn { unit: self.unit, name: name.to_owned() })?;
                self.fn_names.push(name.to_owned());
                if *exported {
                    self.export(id.span, name, Export::Fn)?;
                }
                Ok(())
            }
            Top::Var { d, span, exported, declared } => {
                if *declared {
                    return refused(*span, NEEDS_VALUE);
                }
                if !let_or_const(d.kind) {
                    return refused(*span, "Use let or const, not var.");
                }
                let mutable = !is_const(d.kind);
                for v in &d.declarations {
                    let Some(name) = binding_name(&v.id) else {
                        return refused(v.id.span(), "Destructuring is not supported.");
                    };
                    let many = many_of(v.type_annotation.as_deref());
                    let decl = Decl::Global { unit: self.unit, name: name.to_owned(), mutable, many };
                    self.name(v.id.span(), name, decl)?;
                    self.global_names.push(name.to_owned());
                    if *exported {
                        self.export(v.id.span(), name, Export::Global { many })?;
                    }
                }
                Ok(())
            }
            Top::Config { d, span } => {
                if d.kind != VariableDeclarationKind::Const {
                    return refused(*span, "scriptConfig is a const.");
                }
                let [v] = d.declarations.as_slice() else {
                    return refused(*span, "scriptConfig is declared on its own.");
                };
                if self.decls.get(CONFIG).is_some_and(|d| matches!(d, Decl::Config { unit } if *unit == self.unit)) {
                    return refused(v.id.span(), "scriptConfig is given twice.");
                }
                self.name(v.id.span(), CONFIG, Decl::Config { unit: self.unit })?;
                self.export(v.id.span(), CONFIG, Export::Config)
            }
            Top::Refused(span, why) => refused(*span, *why),
            Top::Other(span) => {
                refused(*span, "The top level holds variables and functions only; code runs in onTick.")
            }
        }
    }

    /// `export const scriptConfig = {…}`, settled as it compiles: its value is a literal, or another file's.
    fn script_config(&mut self, d: &VariableDeclaration, span: OxcSpan, configs: &[Option<Rc<Option<Cv>>>]) -> R<()> {
        if d.kind != VariableDeclarationKind::Const || d.declarations.len() != 1 || self.config.is_some() {
            return Ok(());
        }
        let v = &d.declarations[0];
        let Some(init) = &v.init else {
            return refused(v.span, "scriptConfig needs its value: {lab: {…}}.");
        };
        let _ = span;
        let value = self.config_value(init, Some((CONFIG, CONFIG_FIELDS)), configs)?;
        self.config = Some(value);
        self.config_literals(&Shape::named("ScriptConfig"), init, &Budget::new());
        Ok(())
    }

    /// scriptConfig's string literals and its objects' keys, against config.d.ts's types: a quest's name, a skill's,
    /// a realm's.
    fn config_literals(&mut self, shape: &Shape, e: &Expression, b: &Budget) {
        if b.spent() {
            return;
        }
        match e {
            Expression::ParenthesizedExpression(p) => self.config_literals(shape, &p.expression, b),
            Expression::TSAsExpression(x) => self.config_literals(shape, &x.expression, b),
            Expression::TSSatisfiesExpression(x) => self.config_literals(shape, &x.expression, b),
            Expression::StringLiteral(t) => {
                if let Some(message) = shape.refuses(&String::from_utf16_lossy(&text_of(t)), b) {
                    self.error(t.span.start, t.span.end, message);
                }
            }
            Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
                if let Some(message) = shape.refuses(&String::from_utf16_lossy(&cooked(&t.quasis[0])), b) {
                    self.error(t.span.start, t.span.end, message);
                }
            }
            Expression::ObjectExpression(o) => {
                for p in &o.properties {
                    let ObjectPropertyKind::ObjectProperty(p) = p else { continue };
                    let Some(key) = p.key.static_name() else { continue };
                    let key = key.display().to_string();
                    if let Some(message) = shape.refuses_key(&key, b) {
                        self.error(p.key.span().start, p.key.span().end, message);
                    }
                    let member = shape.member_of(&key, b);
                    self.config_literals(&member, &p.value, b);
                }
            }
            Expression::ArrayExpression(a) => {
                let item = shape.item_of(b);
                for x in &a.elements {
                    if let Some(x) = x.as_expression() {
                        self.config_literals(&item, x, b);
                    }
                }
            }
            _ => {}
        }
    }

    /// The fields an object of scriptConfig named `of` has, where it is one of its objects.
    fn config_fields(of: Option<&str>, key: &str) -> Option<(&'static str, &'static [&'static str])> {
        match (of, key) {
            (Some(CONFIG), "lab") => Some(("scriptConfig.lab", LAB_FIELDS)),
            (Some("scriptConfig.lab"), "radium") => Some(("scriptConfig.lab.radium", REALM_FIELDS)),
            (Some("scriptConfig.lab"), "kimchi") => Some(("scriptConfig.lab.kimchi", REALM_FIELDS)),
            _ => None,
        }
    }

    /// A value of scriptConfig; an object whose fields are `fields` where given, named `of`.
    fn config_value(
        &self,
        e: &Expression,
        fields: Option<(&str, &[&str])>,
        configs: &[Option<Rc<Option<Cv>>>],
    ) -> R<Cv> {
        let span = e.span();
        let value = match e {
            Expression::ParenthesizedExpression(p) => return self.config_value(&p.expression, fields, configs),
            Expression::ObjectExpression(o) => {
                let mut out: Vec<(String, Cv)> = Vec::new();
                let mut given: Vec<String> = Vec::new();
                for p in &o.properties {
                    let p = match p {
                        ObjectPropertyKind::ObjectProperty(p) => p,
                        ObjectPropertyKind::SpreadProperty(s) => {
                            let spread = self.config_ref(&s.argument, configs)?;
                            self.config_scan(&spread, self.span(s.span), Level::of(fields), self.config_block.get());
                            let Cv::Obj(spread) = spread else {
                                return refused(s.span, "Only an object is spread into an object.");
                            };
                            for (key, v) in spread {
                                if let Some((of, allowed)) = fields
                                    && !allowed.contains(&key.as_str())
                                {
                                    return refused(
                                        s.span,
                                        format!("{of} has no `{key}`: its fields are {}.", allowed.join(", ")),
                                    );
                                }
                                match out.iter_mut().find(|(k, _)| *k == key) {
                                    Some(slot) => slot.1 = v,
                                    None => out.push((key, v)),
                                }
                            }
                            continue;
                        }
                    };
                    let key = match &p.key {
                        PropertyKey::StaticIdentifier(id) if !p.shorthand => id.name.to_string(),
                        PropertyKey::StaticStringLiteral(k) => String::from_utf16_lossy(&text_of(k)),
                        _ => return refused(p.key.span(), "Name each field: name: value."),
                    };
                    if p.kind != PropertyKind::Init || p.method {
                        return refused(p.span, "Name each field: name: value.");
                    }
                    if key.parse::<u32>().is_ok() {
                        return refused(p.key.span(), "A field's name is not a number.");
                    }
                    if let Some((of, allowed)) = fields
                        && !allowed.contains(&key.as_str())
                    {
                        return refused(
                            p.key.span(),
                            format!("{of} has no `{key}`: its fields are {}.", allowed.join(", ")),
                        );
                    }
                    if given.contains(&key) {
                        return refused(p.key.span(), format!("{key} is given twice."));
                    }
                    let level = Level::of(fields);
                    if level == Level::Config && key == "realms" {
                        self.config_realms(&p.value)?;
                    }
                    if matches!(level, Level::Lab | Level::Fields)
                        && key == "stats"
                        && let Expression::ObjectExpression(o) = p.value.without_parentheses()
                    {
                        for s in &o.properties {
                            if let ObjectPropertyKind::ObjectProperty(s) = s
                                && let Some(name) = s.key.static_name()
                                && let Some(name) = name.as_str()
                            {
                                self.config_use(s.key.span(), name, skill_realms(name));
                            }
                        }
                    }
                    let block = self.config_block.get();
                    if level == Level::Lab
                        && let Some(r) = Realms::of(&key)
                    {
                        self.config_block.set(r);
                    }
                    let v = self.config_value(&p.value, Self::config_fields(fields.map(|f| f.0), &key), configs);
                    self.config_block.set(block);
                    let v = v?;
                    match out.iter_mut().find(|(k, _)| *k == key) {
                        Some(slot) => slot.1 = v,
                        None => out.push((key.clone(), v)),
                    }
                    given.push(key);
                }
                return Ok(Cv::Obj(out));
            }
            _ if let Some(v) = self.config_named(e, configs)? => {
                self.config_scan(&v, self.span(span), Level::of(fields), self.config_block.get());
                if let (Some((of, allowed)), Cv::Obj(fs)) = (fields, &v)
                    && let Some((key, _)) = fs.iter().find(|(k, _)| !allowed.contains(&k.as_str()))
                {
                    return refused(span, format!("{of} has no `{key}`: its fields are {}.", allowed.join(", ")));
                }
                if let (Some((of, allowed)), false) = (fields, matches!(v, Cv::Obj(_))) {
                    return refused(span, format!("{of} is an object: {{{}}}.", allowed.join(", ")));
                }
                return Ok(v);
            }
            _ if fields.is_some() => {
                let (of, allowed) = fields.expect("fields");
                return refused(span, format!("{of} is an object: {{{}}}.", allowed.join(", ")));
            }
            Expression::ArrayExpression(a) => {
                let mut items = Vec::new();
                for x in &a.elements {
                    match x {
                        ArrayExpressionElement::SpreadElement(s) => {
                            let spread = self.config_ref(&s.argument, configs)?;
                            self.config_scan(&spread, self.span(s.span), Level::Other, self.config_block.get());
                            let Cv::List(spread) = spread else {
                                return refused(s.span, "Only a list is spread into a list.");
                            };
                            items.extend(spread);
                        }
                        ArrayExpressionElement::Elision(_) => return refused(x.span(), CONFIG_LITERAL),
                        _ => items.push(self.config_value(x.to_expression(), None, configs)?),
                    }
                }
                Cv::List(items)
            }
            Expression::NumericLiteral(n) => Self::config_number(n.value, span)?,
            Expression::UnaryExpression(u)
                if u.operator == UnaryOperator::UnaryNegation
                    && matches!(&u.argument, Expression::NumericLiteral(_)) =>
            {
                let Expression::NumericLiteral(n) = &u.argument else { unreachable!() };
                Self::config_number(-n.value, span)?
            }
            Expression::StringLiteral(t) => Cv::text(&text_of(t)),
            Expression::TemplateLiteral(t) if t.expressions.is_empty() => Cv::text(&cooked(&t.quasis[0])),
            Expression::BooleanLiteral(b) => Cv::Scalar(if b.value { "true" } else { "false" }.to_owned()),
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(id) = &m.object else {
                    return refused(span, CONFIG_LITERAL);
                };
                let Some(k) = Self::consts(&self.resolve(&id.name, id.span)?) else {
                    return refused(span, CONFIG_LITERAL);
                };
                let t = &DEF_TABLES[k as usize];
                let name = m.property.name.as_str();
                let Some(id) = t.constant(name) else {
                    return refused(m.property.span, format!("{} has no {name}.", id.name));
                };
                self.config_use(span, name, def_realms(t.kind, id));
                let mut j = Json(String::new());
                j.0.push_str("{\"def\":");
                j.str(t.kind);
                j.0.push_str(&format!(",\"id\":{id}}}"));
                Cv::Scalar(j.0)
            }
            _ => return refused(span, CONFIG_LITERAL),
        };
        Ok(value)
    }

    /// `scriptConfig.realms`: a list of realms, written out.
    fn config_realms(&self, e: &Expression) -> R<()> {
        let Expression::ArrayExpression(a) = e.without_parentheses() else {
            return refused(e.span(), "scriptConfig.realms lists the realms the script runs on: [\"kimchi\"].");
        };
        if a.elements.is_empty() {
            return refused(e.span(), "scriptConfig.realms names at least one realm.");
        }
        let mut seen = Realms::NONE;
        for x in &a.elements {
            let named = match x {
                ArrayExpressionElement::StringLiteral(t) => Some(String::from_utf16_lossy(&text_of(t))),
                _ => None,
            };
            let Some(r) = named.as_deref().and_then(Realms::of) else {
                let realms: Vec<String> = REALMS.iter().map(|r| format!("\"{r}\"")).collect();
                return refused(x.span(), format!("A realm is one of {}.", realms.join(", ")));
            };
            if !seen.and(r).is_empty() {
                return refused(x.span(), format!("{} is given twice.", named.unwrap_or_default()));
            }
            seen = seen.or(r);
        }
        Ok(())
    }

    /// A name of scriptConfig at `span`, on `has`.
    fn config_use(&self, span: OxcSpan, name: &str, has: Realms) {
        if has != Realms::ALL {
            let block = self.config_block.get();
            let span = self.span(span);
            self.config_uses.borrow_mut().push(ConfigUse { span, name: name.to_owned(), has, block });
        }
    }

    /// The names that only some realms have in a value of another file's scriptConfig, used at `at`, at `level` of this
    /// one, in a part set up on `block`.
    fn config_scan(&self, v: &Cv, at: Span, level: Level, block: Realms) {
        let found = |name: String, has: Realms, block: Realms| {
            if has != Realms::ALL {
                self.config_uses.borrow_mut().push(ConfigUse { span: at, name, has, block });
            }
        };
        match v {
            Cv::Scalar(s) => {
                if let Some((kind, id)) = def_of_json(s)
                    && let Some(t) = DEF_TABLES.iter().find(|t| t.kind == kind)
                {
                    let name =
                        t.constants.iter().find(|(_, i)| *i == id).map_or(format!("{kind} {id}"), |c| c.0.into());
                    found(name, def_realms(kind, id), block);
                }
            }
            Cv::List(xs) => {
                for x in xs {
                    self.config_scan(x, at, Level::Other, block);
                }
            }
            Cv::Obj(fs) => {
                for (k, x) in fs {
                    let (level, block) = match (level, k.as_str()) {
                        (Level::Config, "lab") => (Level::Lab, block),
                        (Level::Lab, k) if Realms::of(k).is_some() => (Level::Fields, Realms::of(k).expect("a realm")),
                        (Level::Lab | Level::Fields, "stats") => {
                            if let Cv::Obj(skills) = x {
                                for (s, _) in skills {
                                    found(s.clone(), skill_realms(s), block);
                                }
                            }
                            (Level::Other, block)
                        }
                        _ => (Level::Other, block),
                    };
                    self.config_scan(x, at, level, block);
                }
            }
        }
    }

    /// Another file's scriptConfig, or a field of it, spread: refused when `e` is neither.
    fn config_ref(&self, e: &Expression, configs: &[Option<Rc<Option<Cv>>>]) -> R<Cv> {
        match self.config_named(e, configs)? {
            Some(v) => Ok(v),
            None => refused(e.span(), "Spread another file's scriptConfig, or a field of it."),
        }
    }

    /// `minerConfig` or `minerConfig.lab.start`, an imported scriptConfig or a field of it: its value; None when `e`
    /// names none.
    fn config_named(&self, e: &Expression, configs: &[Option<Rc<Option<Cv>>>]) -> R<Option<Cv>> {
        let mut path: Vec<(&str, OxcSpan)> = Vec::new();
        let mut at = e;
        let id = loop {
            match at {
                Expression::ParenthesizedExpression(p) => at = &p.expression,
                Expression::StaticMemberExpression(m) if !m.optional => {
                    path.push((m.property.name.as_str(), m.property.span));
                    at = &m.object;
                }
                Expression::Identifier(id) => break id,
                _ => return Ok(None),
            }
        };
        let Some(Decl::Config { unit }) = self.decls.get(id.name.as_str()) else { return Ok(None) };
        if *unit == self.unit {
            return refused(id.span, "scriptConfig does not read itself.");
        }
        let of = &self.link.paths[*unit as usize];
        let value = match configs.get(*unit as usize) {
            Some(Some(v)) => match v.as_ref() {
                Some(v) => v.clone(),
                // Its errors are its file's.
                None => return refused(id.span, ""),
            },
            _ => {
                return refused(
                    id.span,
                    format!(
                        "{of}'s scriptConfig is read as the files start, but {}: it is not settled yet.",
                        self.link.cycle(self.unit, *unit)
                    ),
                );
            }
        };
        let mut value = value;
        let mut named = id.name.to_string();
        for (field, span) in path.into_iter().rev() {
            let Cv::Obj(fs) = value else {
                return refused(span, format!("{named} is not an object."));
            };
            let Some((_, v)) = fs.into_iter().find(|(k, _)| k == field) else {
                return refused(span, format!("{named} has no `{field}`."));
            };
            value = v;
            named = format!("{named}.{field}");
        }
        Ok(Some(value))
    }

    fn config_number(x: f64, span: OxcSpan) -> R<Cv> {
        if x.fract() != 0.0 || x.abs() > 2f64.powi(53) {
            return refused(span, "scriptConfig's numbers are whole.");
        }
        Ok(Cv::Scalar((x as i64).to_string()))
    }

    /// The `async` modifier of a function declaration starting at `span`.
    fn async_span(&self, span: OxcSpan) -> OxcSpan {
        let mut pos = span.start as usize;
        loop {
            pos = skip_trivia(self.src, pos);
            let w = word_at(self.src, pos);
            if w == "async" || w.is_empty() {
                return OxcSpan::new(pos as u32, (pos + w.len()) as u32);
            }
            pos += w.len();
        }
    }

    fn name(&mut self, span: OxcSpan, name: &str, d: Decl) -> R<()> {
        if name == "undefined" {
            return refused(span, UNDEFINED_NAME);
        }
        if reserved(name) {
            return refused(span, built_in(name));
        }
        if self.decls.contains_key(name) {
            return refused(span, format!("`{name}` is declared twice."));
        }
        self.decls.insert(name.to_owned(), d);
        Ok(())
    }

    /// `import {gather} from "@fastrsc/library"`, `import {bank as bankAll} from "../lib/bank"`: names, each bound once
    /// every file is declared.
    fn import_from(&mut self, s: &ImportDeclaration) -> R<()> {
        let from = s.source.value.as_str().unwrap_or("");
        let mut named = s.specifiers.iter().flatten().filter_map(|x| match x {
            ImportDeclarationSpecifier::ImportSpecifier(el) => Some((el.local.name.as_str(), el.span)),
            _ => None,
        });
        if let Some((name, span)) = named.find(|(n, _)| reserved(n)) {
            return refused(span, format!("{name} is built in: no import needed."));
        }
        if s.with_clause.is_some() || s.phase.is_some() {
            return refused(s.span, import_form(from));
        }
        let mut import = Import {
            spec: from.to_owned(),
            spec_span: s.source.span,
            target: None,
            names: Vec::new(),
            types: Vec::new(),
        };
        let types_only = s.import_kind == ImportOrExportKind::Type;
        for sp in s.specifiers.iter().flatten() {
            let el = match sp {
                ImportDeclarationSpecifier::ImportSpecifier(el) => el,
                ImportDeclarationSpecifier::ImportDefaultSpecifier(d) => {
                    return refused(d.span, format!("A file has no default export. {}", import_form(from)));
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(n) => {
                    return refused(n.span, format!("Import each name. {}", import_form(from)));
                }
            };
            let imported = match &el.imported {
                ModuleExportName::StringLiteral(_) => return refused(el.span, import_form(from)),
                m => m.name().to_string(),
            };
            if types_only || el.import_kind == ImportOrExportKind::Type {
                import.types.push((imported, el.span));
            } else {
                import.names.push((imported, el.local.name.to_string(), el.span));
            }
        }
        self.imports.push(import);
        Ok(())
    }

    /// `bot`.
    fn is_bot(&self, e: &Expression) -> R<bool> {
        match e {
            Expression::Identifier(id) if id.name == "bot" => {
                Ok(matches!(self.resolve(&id.name, id.span)?, Resolved::Bot))
            }
            _ => Ok(false),
        }
    }

    /// Whether `e` is `bot.cpu`.
    fn is_bot_cpu(&self, e: &Expression) -> R<bool> {
        match e {
            Expression::StaticMemberExpression(s) if s.property.name == "cpu" && !s.optional => self.is_bot(&s.object),
            _ => Ok(false),
        }
    }

    /// Whether `e` is `bot.packet`.
    fn is_bot_packet(&self, e: &Expression) -> R<bool> {
        match e {
            Expression::StaticMemberExpression(s) if s.property.name == "packet" && !s.optional => {
                self.is_bot(&s.object)
            }
            _ => Ok(false),
        }
    }

    fn global(&mut self, d: &VariableDeclarator, kind: VariableDeclarationKind) -> R<()> {
        let Some(name) = binding_name(&d.id) else {
            return refused(d.span, NEEDS_VALUE);
        };
        let Some(&g) = self.link.globals.get(&(self.unit, name.to_owned())) else { return Ok(()) };
        self.scopes.clear();
        self.current = Ctx::Init;
        let init = self.init(d, kind)?;
        let span = self.span(d.span);
        let ty = Ty::of_declaration(d.type_annotation.as_deref(), !is_const(kind));
        let shape = self.shape(d.type_annotation.as_deref());
        let global = Global { span, file: self.unit, name: name.to_owned(), mutable: !is_const(kind), init, ty, shape };
        self.globals.push((g, global));
        Ok(())
    }

    /// A variable's first value: its initialiser, or undefined for one typed `T | undefined` without.
    fn init(&mut self, d: &VariableDeclarator, kind: VariableDeclarationKind) -> R<Node<Expr>> {
        match &d.init {
            Some(init) => self.expr(init),
            None if !is_const(kind) && optional(d.type_annotation.as_deref()) => Ok(self.node(d.span, Expr::Undef)),
            None => refused(d.span, NEEDS_VALUE),
        }
    }

    fn fun(&mut self, f: &Function, span: OxcSpan) -> R<()> {
        let name = f.id.as_ref().map_or("", |id| id.name.as_str()).to_owned();
        let Some(&index) = self.link.fns.get(&(self.unit, name.clone())) else { return Ok(()) };
        if f.body.is_none() || f.r#async || f.generator {
            return Ok(());
        }
        self.scopes = vec![HashMap::new()];
        self.slots = 0;
        self.slot_tys = Vec::new();
        self.slot_shapes = Vec::new();
        self.type_params = f.type_parameters.iter().flat_map(|d| &d.params).map(|p| p.name.name.to_string()).collect();
        self.current = Ctx::Fn(index);
        self.loops = 0;
        self.switches = 0;
        let mut params = Vec::new();
        if let Some(this) = &f.this_param {
            self.param(&mut params, "this", this.this_span, this.span, true, false)?;
        }
        for p in &f.params.items {
            let Some(n) = binding_name(&p.pattern) else {
                return refused(p.pattern.span(), "Destructuring is not supported.");
            };
            let plain = p.initializer.is_none() && !p.optional;
            self.param(&mut params, n, p.pattern.span(), p.span, plain, many_of(p.type_annotation.as_deref()))?;
            let slot = params.len() as u32 - 1 + u32::from(f.this_param.is_some());
            self.typed(slot, Ty::of_annotation(p.type_annotation.as_deref()), p.type_annotation.as_deref());
        }
        if let Some(rest) = &f.params.rest {
            let Some(n) = binding_name(&rest.rest.argument) else {
                return refused(rest.rest.argument.span(), "Destructuring is not supported.");
            };
            self.param(&mut params, n, rest.rest.argument.span(), rest.span, false, false)?;
        }
        let body = match &f.body {
            Some(b) => {
                let stmts: Vec<Body> =
                    b.directives.iter().map(Body::Directive).chain(b.statements.iter().map(Body::Statement)).collect();
                self.block(&stmts)
            }
            None => self.block(&[]),
        };
        let span = self.span(span);
        let (slot_tys, ret) = (std::mem::take(&mut self.slot_tys), Ty::of_annotation(f.return_type.as_deref()));
        let (slot_shapes, ret_shape) = (std::mem::take(&mut self.slot_shapes), self.shape(f.return_type.as_deref()));
        let f = Fn {
            span,
            file: self.unit,
            name,
            acts: false,
            params,
            slots: self.slots,
            body,
            slot_tys,
            ret,
            slot_shapes,
            ret_shape,
        };
        self.fns.push((index, f));
        Ok(())
    }

    fn param(
        &mut self,
        params: &mut Vec<String>,
        name: &str,
        name_span: OxcSpan,
        span: OxcSpan,
        plain: bool,
        many: bool,
    ) -> R<()> {
        if !plain {
            return refused(
                span,
                "A parameter is a plain name: no default, rest or `?`; type it `T | undefined` and pass undefined.",
            );
        }
        params.push(name.to_owned());
        self.local(name_span, name, true, many)?;
        Ok(())
    }

    /// An object literal's properties: named, computed or spread; no methods, getters or setters.
    fn props(&mut self, o: &ObjectExpression) -> R<Vec<Prop>> {
        let mut out = Vec::new();
        for p in &o.properties {
            let p = match p {
                ObjectPropertyKind::SpreadProperty(x) => {
                    out.push(Prop::Spread(self.expr(&x.argument)?));
                    continue;
                }
                ObjectPropertyKind::ObjectProperty(p) => p,
            };
            if p.kind != PropertyKind::Init || p.method {
                return refused(p.span, "An object holds values: no methods, getters or setters.");
            }
            let v = self.expr(&p.value)?;
            match &p.key {
                PropertyKey::PrivateIdentifier(_) => {
                    return refused(p.key.span(), "An object's fields are public: no #.");
                }
                PropertyKey::StaticBigIntLiteral(k) => return refused(k.span, "A bot has no BigInt."),
                PropertyKey::StaticIdentifier(id) => {
                    own_name(&id.name, id.span)?;
                    out.push(Prop::Named(id.name.encode_utf16().collect(), v));
                }
                PropertyKey::StaticStringLiteral(k) => {
                    own_name(k.value.as_str().unwrap_or(""), k.span)?;
                    out.push(Prop::Named(text_of(k), v));
                }
                PropertyKey::StaticNumericLiteral(n) => {
                    let mut t = String::new();
                    bot_lang::text::js_num(&mut t, n.value);
                    out.push(Prop::Named(t.encode_utf16().collect(), v));
                }
                k => {
                    let k = self.expr(k.to_expression())?;
                    out.push(Prop::Computed(k, v));
                }
            }
        }
        Ok(out)
    }

    /// `delete o.name` or `delete o[key]`: an object's field.
    fn delete(&mut self, u: &oxc_ast::ast::UnaryExpression) -> R<Node<Expr>> {
        let target = u.argument.without_parentheses();
        let at = match target {
            Expression::StaticMemberExpression(m) if !m.optional => {
                self.field_owner(&m.object)?;
                let e = self.expr(&m.object)?;
                Expr::Member { e: Box::new(e), name: m.property.name.to_string(), args: None, opt: false }
            }
            Expression::ComputedMemberExpression(c) if !c.optional => {
                self.field_owner(&c.object)?;
                let e = self.expr(&c.object)?;
                let i = self.expr(&c.expression)?;
                Expr::Index { e: Box::new(e), i: Box::new(i), opt: false }
            }
            _ => return refused(u.span, "Only an object's field is deleted: delete o.name or delete o[key]."),
        };
        let at = self.node(target.span(), at);
        Ok(self.node(u.span, Expr::Un { op: "delete", e: Box::new(at) }))
    }

    /// Whether `e` is what the game answers, a thing or a def, whose facts are the game's: `bot.fact`, `bot.find(…)`,
    /// `ItemId.LOGS`, `ItemDef.byId(1)`; not one of bot's memories.
    fn is_thing(&self, e: &Expression) -> R<bool> {
        let bots = |m: &oxc_ast::ast::StaticMemberExpression| -> R<bool> {
            Ok(self.is_bot(&m.object)? && !MEMORIES.contains(&m.property.name.as_str()))
        };
        Ok(match e.without_parentheses() {
            Expression::StaticMemberExpression(m) => bots(m)? || self.kind_of(&m.object, Self::consts)?.is_some(),
            Expression::CallExpression(c) => match c.callee.without_parentheses() {
                Expression::StaticMemberExpression(m) => bots(m)? || self.kind_of(&m.object, Self::lookups)?.is_some(),
                _ => false,
            },
            Expression::ChainExpression(c) => match &c.expression {
                oxc_ast::ast::ChainElement::CallExpression(c) => match c.callee.without_parentheses() {
                    Expression::StaticMemberExpression(m) => bots(m)?,
                    _ => false,
                },
                _ => false,
            },
            _ => false,
        })
    }

    /// Refuses a field of what is no object a script may change: bot, a def's table.
    fn field_owner(&self, e: &Expression) -> R<()> {
        if self.is_bot(e)? || self.is_bot_cpu(e)? {
            return refused(e.span(), "bot's facts are its own: they are not assigned to.");
        }
        if self.kind_of(e, Self::consts)?.is_some() || self.kind_of(e, Self::lookups)?.is_some() {
            return refused(e.span(), "The game's defs are not assigned to.");
        }
        Ok(())
    }

    /// Refuses going through, searching or counting a variable of one name or many.
    fn not_many(&self, e: &Expression) -> R<()> {
        let Expression::Identifier(id) = e else { return Ok(()) };
        match self.resolve(id.name.as_str(), id.span)? {
            Resolved::Local { many: true, .. } | Resolved::Global { many: true, .. } => {
                refused(id.span, ONE_OR_MANY_USE)
            }
            _ => Ok(()),
        }
    }

    /// A local's declared type, for src/types.rs.
    fn typed(&mut self, slot: u32, t: Declared, annotation: Option<&oxc_ast::ast::TSTypeAnnotation>) {
        let slot = slot as usize;
        if self.slot_tys.len() <= slot {
            self.slot_tys.resize(slot + 1, None);
            self.slot_shapes.resize(slot + 1, None);
        }
        self.slot_tys[slot] = t;
        self.slot_shapes[slot] = self.shape(annotation);
    }

    /// What an annotation declares, as far as it may refuse a string literal: its types the file's own aside.
    fn shape(&self, annotation: Option<&oxc_ast::ast::TSTypeAnnotation>) -> Option<Shape> {
        Shape::of_annotation(annotation, &|n| self.own_types.contains(n) || self.type_params.iter().any(|p| p == n))
    }

    fn local(&mut self, span: OxcSpan, name: &str, mutable: bool, many: bool) -> R<u32> {
        if name == "undefined" {
            return refused(span, UNDEFINED_NAME);
        }
        if reserved(name) {
            return refused(span, built_in(name));
        }
        let Some(scope) = self.scopes.last_mut() else {
            return refused(span, "A local outside a function.");
        };
        if scope.contains_key(name) {
            return refused(span, format!("`{name}` is declared twice."));
        }
        let slot = self.slots;
        self.slots += 1;
        scope.insert(name.to_owned(), (slot, mutable, many));
        Ok(slot)
    }

    fn block(&mut self, stmts: &[Body]) -> Vec<Node<Stmt>> {
        self.scopes.push(HashMap::new());
        let mut out = Vec::new();
        for s in stmts {
            match self.stmt(s) {
                Ok(xs) => out.extend(xs),
                Err(e) => self.error(e.at, e.end, e.message),
            }
        }
        self.scopes.pop();
        out
    }

    fn statements(&mut self, stmts: &[Statement]) -> Vec<Node<Stmt>> {
        let body: Vec<Body> = stmts.iter().map(Body::Statement).collect();
        self.block(&body)
    }

    fn body(&mut self, s: &Statement) -> Vec<Node<Stmt>> {
        match s {
            Statement::BlockStatement(b) => self.statements(&b.body),
            _ => self.block(&[Body::Statement(s)]),
        }
    }

    /// A variable statement in a function; `span` with its modifiers, which TypeScript's parser accepts there.
    fn lets(&mut self, d: &VariableDeclaration, span: OxcSpan) -> R<Vec<Node<Stmt>>> {
        if !let_or_const(d.kind) {
            return refused(span, "Use let or const, not var.");
        }
        let mutable = !is_const(d.kind);
        let mut out = Vec::new();
        let last = d.declarations.len() - 1;
        for (i, v) in d.declarations.iter().enumerate() {
            let Some(name) = binding_name(&v.id) else {
                return refused(v.id.span(), "Destructuring is not supported.");
            };
            let init = self.init(v, d.kind)?;
            let slot = self.local(v.id.span(), name, mutable, many_of(v.type_annotation.as_deref()))?;
            self.typed(slot, Ty::of_declaration(v.type_annotation.as_deref(), mutable), v.type_annotation.as_deref());
            // Each declaration is a statement of its own; the first's starts at the keyword, the last's ends with the `;`.
            let at = if i == 0 { span.start } else { v.span.start };
            let end = if i == last { span.end } else { v.span.end };
            out.push(self.node(OxcSpan::new(at, end), Stmt::Let { slot, init }));
        }
        Ok(out)
    }

    fn stmt(&mut self, s: &Body) -> R<Vec<Node<Stmt>>> {
        let s = match s {
            Body::Directive(d) => return refused(d.expression.span, "This does nothing on its own."),
            Body::Statement(s) => *s,
        };
        let span = s.span();
        Ok(match s {
            Statement::EmptyStatement(_) => vec![],
            Statement::BlockStatement(b) => self.statements(&b.body),
            Statement::VariableDeclaration(d) => self.lets(d, span)?,
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::VariableDeclaration(d) => self.lets(d, span)?,
                Declaration::FunctionDeclaration(_) => {
                    return refused(span, "A function inside a function is not supported.");
                }
                _ => return refused(span, "Not supported in a bot."),
            },
            Statement::ExportDefaultDeclaration(e) => match &e.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(_) => {
                    return refused(span, "A function inside a function is not supported.");
                }
                _ => return refused(span, "Not supported in a bot."),
            },
            Statement::ExpressionStatement(e) => vec![self.expr_stmt(&e.expression, span)?],
            Statement::IfStatement(i) => {
                let c = self.expr(&i.test)?;
                let then = self.body(&i.consequent);
                let otherwise = i.alternate.as_ref().map(|e| self.body(e));
                vec![self.node(span, Stmt::If { c, then, otherwise })]
            }
            Statement::WhileStatement(w) => {
                let c = self.expr(&w.test)?;
                let body = self.looped(&w.body);
                vec![self.node(span, Stmt::While { c, body })]
            }
            Statement::ForOfStatement(f) => {
                if f.r#await {
                    return refused(span, "for await is not supported.");
                }
                let ForStatementLeft::VariableDeclaration(init) = &f.left else {
                    let left = f.left.span();
                    let from = self.after_for_paren(span.start as usize);
                    let at = parens(self.src, from, left.start as usize, left.end as usize)
                        .map_or(left, |(a, e)| OxcSpan::new(a as u32, e as u32));
                    return refused(at, "Write for (const x of list).");
                };
                if init.declarations.len() != 1 {
                    return refused(init.span, "Write for (const x of list).");
                }
                let d = &init.declarations[0];
                let Some(name) = binding_name(&d.id) else {
                    return refused(d.id.span(), "Destructuring is not supported.");
                };
                self.not_many(&f.right)?;
                let of = self.expr(&f.right)?;
                self.scopes.push(HashMap::new());
                // Refused here, the loop's scope stays pushed for the rest of the function.
                let slot = self.local(d.id.span(), name, !is_const(init.kind), false)?;
                let body = self.looped(&f.body);
                self.scopes.pop();
                vec![self.node(span, Stmt::For { slot, of, body })]
            }
            Statement::ForStatement(_) | Statement::ForInStatement(_) | Statement::DoWhileStatement(_) => {
                return refused(span, "Use for (const x of list) or while.");
            }
            Statement::SwitchStatement(sw) => {
                let e = self.expr(&sw.discriminant)?;
                self.switches += 1;
                let mut cases = Vec::new();
                for cl in &sw.cases {
                    let test = match &cl.test {
                        Some(t) => Some(self.expr(t)?),
                        None => None,
                    };
                    let body = self.statements(&cl.consequent);
                    cases.push((test, body));
                }
                self.switches -= 1;
                vec![self.node(span, Stmt::Switch { e, cases })]
            }
            Statement::BreakStatement(b) => {
                if b.label.is_some() {
                    return refused(span, "Labels are not supported.");
                }
                if self.loops == 0 && self.switches == 0 {
                    return refused(span, "Not inside a loop.");
                }
                vec![self.node(span, Stmt::Break)]
            }
            Statement::ContinueStatement(c) => {
                if c.label.is_some() {
                    return refused(span, "Labels are not supported.");
                }
                if self.loops == 0 {
                    return refused(span, "Not inside a loop.");
                }
                vec![self.node(span, Stmt::Continue)]
            }
            Statement::ReturnStatement(r) => {
                let Some(arg) = &r.argument else {
                    return refused(span, "Return a value: an action, done() for none, or undefined.");
                };
                self.in_return = true;
                let e = self.expr(arg);
                self.in_return = false;
                vec![self.node(span, Stmt::Return { e: e? })]
            }
            Statement::FunctionDeclaration(_) => {
                return refused(span, "A function inside a function is not supported.");
            }
            Statement::ThrowStatement(_) | Statement::TryStatement(_) => {
                return refused(span, "throw and try are not supported.");
            }
            _ => return refused(span, "Not supported in a bot."),
        })
    }

    /// The offset just past a for statement's `(`.
    fn after_for_paren(&self, start: usize) -> usize {
        let mut pos = skip_trivia(self.src, start + 3);
        if word_at(self.src, pos) == "await" {
            pos = skip_trivia(self.src, pos + 5);
        }
        pos + 1
    }

    fn looped(&mut self, s: &Statement) -> Vec<Node<Stmt>> {
        self.loops += 1;
        let out = self.body(s);
        self.loops -= 1;
        out
    }

    fn expr_stmt(&mut self, e: &Expression, span: OxcSpan) -> R<Node<Stmt>> {
        match e {
            Expression::AssignmentExpression(a) => {
                if let Some(op) = assign_op(a.operator) {
                    let target = self.target(&a.left, a.span.start as usize)?;
                    let v = self.expr(&a.right)?;
                    return Ok(self.node(span, Stmt::Set { target, op, e: v }));
                }
            }
            Expression::UpdateExpression(u) => {
                let one = self.node(u.span, Expr::Lit(Lit::Num(1.0)));
                let op = if u.operator == UpdateOperator::Increment { "+=" } else { "-=" };
                let from = if u.prefix { u.span.start as usize + 2 } else { u.span.start as usize };
                let target = self.simple_target(&u.argument, from)?;
                return Ok(self.node(span, Stmt::Set { target, op, e: one }));
            }
            Expression::AwaitExpression(a) => {
                return refused(a.span, "A bot does not await: a function returns its action.");
            }
            _ => {}
        }
        let x = self.expr(e)?;
        let name = match &x.k {
            Expr::Cmd { fun, .. } if bot_command(fun) || fun.starts_with("packet.") => Some(format!("bot.{fun}")),
            Expr::Cmd { fun, .. } => Some(fun.clone()),
            Expr::Done { .. } => Some("done".to_owned()),
            _ => None,
        };
        if let Some(name) = name {
            return refused(e.span(), format!("{name}(…) does nothing unless returned: return it."));
        }
        if let Expr::Member { name, args: Some(_), .. } = &x.k
            && CHANGES.contains(&name.as_str())
        {
            return Ok(self.node(span, Stmt::Expr { e: x }));
        }
        if matches!(&x.k, Expr::Bot { name, args: Some(_) } if name == "setStatus" || name == "log") {
            return Ok(self.node(span, Stmt::Expr { e: x }));
        }
        if matches!(&x.k, Expr::Un { op: "delete", .. })
            || matches!(&x.k, Expr::Math { name, .. } if name == "Object.assign")
        {
            return Ok(self.node(span, Stmt::Expr { e: x }));
        }
        let Expr::Call { f, fun, .. } = &x.k else {
            return refused(e.span(), "This does nothing on its own.");
        };
        self.unreturned.push((e.span(), fun.clone(), *f));
        Ok(self.node(span, Stmt::Expr { e: x }))
    }

    fn target(&mut self, t: &AssignmentTarget, from: usize) -> R<Target> {
        match t.as_simple_assignment_target() {
            Some(s) => self.simple_target(s, from),
            None => {
                let span = t.span();
                let at = parens(self.src, from, span.start as usize, span.end as usize)
                    .map_or(span, |(a, e)| OxcSpan::new(a as u32, e as u32));
                refused(at, "Only a variable can be assigned to.")
            }
        }
    }

    /// An assignment's target: a variable, not parenthesised (TypeScript keeps the parentheses).
    fn simple_target(&mut self, t: &SimpleAssignmentTarget, from: usize) -> R<Target> {
        let span = t.span();
        if let Some((at, end)) = parens(self.src, from, span.start as usize, span.end as usize) {
            return refused(OxcSpan::new(at as u32, end as u32), "Only a variable can be assigned to.");
        }
        if let SimpleAssignmentTarget::StaticMemberExpression(m) = t {
            if m.optional {
                return refused(span, "Only a variable or a field can be assigned to.");
            }
            self.field_owner(&m.object)?;
            own_name(&m.property.name, m.property.span)?;
            let e = self.expr(&m.object)?;
            return Ok(Target::Field { e: Box::new(e), name: m.property.name.to_string() });
        }
        if let SimpleAssignmentTarget::ComputedMemberExpression(c) = t {
            if c.optional {
                return refused(span, "Only a variable can be assigned to.");
            }
            self.field_owner(&c.object)?;
            self.not_many(&c.object)?;
            let e = self.expr(&c.object)?;
            let i = self.expr(&c.expression)?;
            return Ok(Target::Index { e: Box::new(e), i: Box::new(i) });
        }
        let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = t else {
            return refused(span, "Only a variable can be assigned to.");
        };
        let name = id.name.as_str();
        if name == "undefined" {
            return refused(id.span, "`undefined` is not a variable.");
        }
        match self.resolve(name, id.span)? {
            Resolved::Local { slot, mutable, .. } => {
                if !mutable {
                    return refused(id.span, format!("`{name}` is a const."));
                }
                Ok(Target::Local { slot, name: name.to_owned() })
            }
            Resolved::Global { g, mutable, imported, name: declared, .. } => {
                if imported {
                    let of = &self.link.paths[self.link.global_unit[g as usize] as usize];
                    return refused(id.span, format!("`{name}` is {of}'s: only its own file sets it."));
                }
                if !mutable {
                    return refused(id.span, format!("`{name}` is a const."));
                }
                Ok(Target::Global { g, name: declared })
            }
            _ => refused(id.span, format!("`{name}` is not a variable.")),
        }
    }

    fn resolve(&self, name: &str, span: OxcSpan) -> R<Resolved> {
        for scope in self.scopes.iter().rev() {
            if let Some(&(slot, mutable, many)) = scope.get(name) {
                return Ok(Resolved::Local { slot, mutable, many });
            }
        }
        match self.decls.get(name) {
            Some(Decl::Global { unit, name: declared, mutable, many }) => {
                let Some(&g) = self.link.globals.get(&(*unit, declared.clone())) else {
                    return refused(span, format!("`{name}` has errors."));
                };
                let imported = *unit != self.unit;
                let (mutable, many, name) = (*mutable, *many, declared.clone());
                return Ok(Resolved::Global { g, mutable, many, imported, name });
            }
            Some(Decl::Fn { unit, name: declared }) => {
                let Some(&f) = self.link.fns.get(&(*unit, declared.clone())) else {
                    return refused(span, format!("`{name}` has errors."));
                };
                return Ok(Resolved::Fn { f, name: declared.clone() });
            }
            Some(Decl::Config { .. }) => return Ok(Resolved::Config),
            Some(Decl::Broken { path }) => return refused(span, format!("`{name}` is {path}'s, which has errors.")),
            None => {}
        }
        if let Some(r) = builtin(name) {
            return Ok(r);
        }
        if library_exports().iter().any(|f| f == name) {
            return refused(
                span,
                format!("`{name}` is in {LIBRARY_MODULE}: import {{{name}}} from \"{LIBRARY_MODULE}\"."),
            );
        }
        if bot_command(name) {
            return refused(span, format!("`{name}` is bot's: bot.{name}(…)."));
        }
        if name == "memory" {
            return refused(span, "`memory` is bot's: bot.memory, bot.worldMemory, bot.userMemory.");
        }
        if TYPES.contains(&name) || self.types.contains(name) {
            return refused(span, format!("`{name}` is a type."));
        }
        if name == "Math" || name == "Date" {
            return refused(span, format!("{name} here is not supported; ask bot instead."));
        }
        if arity(COLLECTIONS, name).is_some() {
            return refused(span, format!("Make one with new {name}(…)."));
        }
        refused(span, format!("Unknown name `{name}`."))
    }

    fn args(&mut self, at: OxcSpan, args: &[Argument], (min, max): (u32, u32), what: &str) -> R<Vec<Node<Expr>>> {
        let n = args.len() as u32;
        if n < min || n > max {
            let count = if min == max { min.to_string() } else { format!("{min} to {max}") };
            let s = if max == 1 { "" } else { "s" };
            return refused(at, format!("{what} takes {count} argument{s}."));
        }
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            match a {
                Argument::SpreadElement(s) => return refused(s.span, "Spread is not supported."),
                _ => out.push(self.expr(a.to_expression())?),
            }
        }
        Ok(out)
    }

    /// A chain of `||` and `??`, read left to right as TypeScript reads it: for oxc, `??` binds looser than `||`, so
    /// that `a ?? b || c` is `a ?? (b || c)`; for TypeScript, `(a ?? b) || c`.
    fn or_chain(&mut self, e: &Expression) -> R<Node<Expr>> {
        fn operands<'e, 'a>(e: &'e Expression<'a>, ops: &mut Vec<&'static str>, out: &mut Vec<&'e Expression<'a>>) {
            match e {
                Expression::LogicalExpression(b) if b.operator != LogicalOperator::And => {
                    operands(&b.left, ops, out);
                    ops.push(if b.operator == LogicalOperator::Or { "||" } else { "??" });
                    operands(&b.right, ops, out);
                }
                _ => out.push(e),
            }
        }
        let (mut ops, mut items) = (Vec::new(), Vec::new());
        operands(e, &mut ops, &mut items);
        let at = items[0].span().start;
        let mut l = self.expr(items[0])?;
        for (op, item) in ops.into_iter().zip(&items[1..]) {
            let r = self.expr(item)?;
            l = self.node(OxcSpan::new(at, item.span().end), Expr::Bin { op, l: Box::new(l), r: Box::new(r) });
        }
        Ok(l)
    }

    fn expr(&mut self, e: &Expression) -> R<Node<Expr>> {
        let span = e.span();
        let k = match e {
            Expression::ParenthesizedExpression(p) => return self.expr(&p.expression),
            Expression::TSAsExpression(x) => return self.expr(&x.expression),
            Expression::TSSatisfiesExpression(x) => return self.expr(&x.expression),
            Expression::TSNonNullExpression(x) => return self.expr(&x.expression),
            Expression::TSTypeAssertion(x) => return self.expr(&x.expression),
            Expression::ChainExpression(c) => {
                let outer = std::mem::replace(&mut self.optional, false);
                let inner = match &c.expression {
                    ChainElement::CallExpression(call) => self.call(call),
                    ChainElement::TSNonNullExpression(x) => self.expr(&x.expression),
                    m => self.expr_member(m.as_member_expression().expect("a member")),
                };
                let optional = std::mem::replace(&mut self.optional, outer);
                let inner = inner?;
                return Ok(if optional { self.node(span, Expr::Chain(Box::new(inner))) } else { inner });
            }
            Expression::NumericLiteral(n) => Expr::Lit(Lit::Num(n.value)),
            Expression::StringLiteral(s) => Expr::Lit(Lit::Str(text_of(s), Cell::new(None))),
            Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
                Expr::Lit(Lit::Str(cooked(&t.quasis[0]), Cell::new(None)))
            }
            Expression::BooleanLiteral(b) => Expr::Lit(Lit::Bool(b.value)),
            Expression::NullLiteral(_) => {
                return refused(span, "Write done() for no action, undefined for no value; not null.");
            }
            Expression::TemplateLiteral(t) => {
                let mut parts = Vec::new();
                for (x, q) in t.expressions.iter().zip(&t.quasis[1..]) {
                    parts.push((self.expr(x)?, cooked(q)));
                }
                Expr::Tmpl { head: cooked(&t.quasis[0]), parts, t: None }
            }
            Expression::ArrayExpression(a) => {
                let mut items = Vec::new();
                // Where each element starts as TypeScript places a hole: just past the `[` or `,` before it.
                let mut pos = a.span.start as usize + 1;
                for (i, x) in a.elements.iter().enumerate() {
                    if i > 0 {
                        pos = skip_trivia(self.src, pos) + 1;
                    }
                    match x {
                        ArrayExpressionElement::Elision(_) => {
                            return refused(OxcSpan::new(pos as u32, pos as u32), "A list has no holes.");
                        }
                        ArrayExpressionElement::SpreadElement(s) => {
                            let inner = self.expr(&s.argument)?;
                            items.push(self.node(s.span, Expr::Spread(Box::new(inner))));
                            pos = s.span.end as usize;
                        }
                        _ => {
                            let x = x.to_expression();
                            items.push(self.expr(x)?);
                            pos = x.span().end as usize;
                        }
                    }
                }
                Expr::List(items)
            }
            Expression::ObjectExpression(o) => Expr::Obj(self.props(o)?),
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if name == "Infinity" {
                    Expr::Lit(Lit::Num(f64::INFINITY))
                } else if name == "undefined" {
                    Expr::Undef
                } else {
                    match self.resolve(name, id.span)? {
                        Resolved::Local { slot, .. } => Expr::Local { slot, name: name.to_owned() },
                        Resolved::Global { g, name, .. } => {
                            self.uses.push(Use { ctx: self.current, span, what: Used::Read(g) });
                            Expr::Global { g, name }
                        }
                        Resolved::Config => {
                            return refused(span, format!("`{name}` is a scriptConfig: only a scriptConfig reads it."));
                        }
                        Resolved::Bot => return refused(span, "Use one of bot's facts, like bot.hits."),
                        Resolved::DoneType => return refused(span, DONE_TYPE_USE),
                        Resolved::Consts(k) => {
                            let first = DEF_TABLES[k as usize].constants.first().map_or("", |c| c.0);
                            return refused(span, format!("Name one of {name}'s defs: {name}.{first}."));
                        }
                        Resolved::Defs(_) => {
                            return refused(span, format!("Look one up: {name}.byName(name) or {name}.byId(id)."));
                        }
                        _ => return refused(span, format!("Call `{name}`.")),
                    }
                }
            }
            Expression::UnaryExpression(u) => {
                if u.operator == UnaryOperator::Delete {
                    return self.delete(u);
                }
                let op = match u.operator {
                    UnaryOperator::LogicalNot => "!",
                    UnaryOperator::UnaryNegation => "-",
                    UnaryOperator::UnaryPlus => "+",
                    UnaryOperator::Typeof => "typeof",
                    UnaryOperator::BitwiseNot => return refused(span, "Use ++ and -- on their own line."),
                    _ => return refused(span, "Not supported in a bot."),
                };
                Expr::Un { op, e: Box::new(self.expr(&u.argument)?) }
            }
            Expression::UpdateExpression(u) => {
                return refused(
                    span,
                    if u.prefix { "Use ++ and -- on their own line." } else { "Not supported in a bot." },
                );
            }
            Expression::BinaryExpression(b) if b.operator == BinaryOperator::In => {
                let l = self.expr(&b.left)?;
                let r = self.expr(&b.right)?;
                Expr::Bin { op: "in", l: Box::new(l), r: Box::new(r) }
            }
            Expression::BinaryExpression(b) => {
                let Some(&(_, op)) = BIN.iter().find(|(o, _)| *o == b.operator) else {
                    return refused(span, "This operator is not supported.");
                };
                let l = self.expr(&b.left)?;
                let r = self.expr(&b.right)?;
                Expr::Bin { op, l: Box::new(l), r: Box::new(r) }
            }
            Expression::LogicalExpression(b) if b.operator == LogicalOperator::And => {
                let l = self.expr(&b.left)?;
                let r = self.expr(&b.right)?;
                Expr::Bin { op: "&&", l: Box::new(l), r: Box::new(r) }
            }
            Expression::LogicalExpression(_) => return self.or_chain(e),
            Expression::SequenceExpression(_) | Expression::PrivateInExpression(_) => {
                return refused(span, "This operator is not supported.");
            }
            Expression::AssignmentExpression(a) => {
                return refused(
                    span,
                    if assign_op(a.operator).is_some() {
                        "Assign on its own line."
                    } else {
                        "This operator is not supported."
                    },
                );
            }
            Expression::ConditionalExpression(c) => {
                let cond = self.expr(&c.test)?;
                let t = self.expr(&c.consequent)?;
                let f = self.expr(&c.alternate)?;
                Expr::Cond { c: Box::new(cond), t: Box::new(t), f: Box::new(f) }
            }
            Expression::AwaitExpression(_) => {
                return refused(span, "A bot does not await: a function returns its action.");
            }
            Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::PrivateFieldExpression(_) => {
                return self.expr_member(e.as_member_expression().expect("a member"));
            }
            Expression::CallExpression(c) => return self.call(c),
            Expression::ImportExpression(i) => {
                return refused(OxcSpan::new(i.span.start, i.span.start + 6), "Call a function by its name.");
            }
            Expression::NewExpression(n) => return self.new_expr(n),
            _ => return refused(span, "Not supported in a bot."),
        };
        Ok(self.node(span, k))
    }

    fn expr_member(&mut self, m: &oxc_ast::ast::MemberExpression) -> R<Node<Expr>> {
        use oxc_ast::ast::MemberExpression as M;
        let span = m.span();
        let (object, name, name_span, optional) = match m {
            M::ComputedMemberExpression(c) => {
                self.not_many(&c.object)?;
                let e = self.expr(&c.object)?;
                let i = self.expr(&c.expression)?;
                self.optional |= c.optional;
                return Ok(self.node(span, Expr::Index { e: Box::new(e), i: Box::new(i), opt: c.optional }));
            }
            M::StaticMemberExpression(s) => (&s.object, s.property.name.to_string(), s.property.span, s.optional),
            M::PrivateFieldExpression(p) => (&p.object, format!("#{}", p.field.name), p.field.span, p.optional),
        };
        if let Some(k) = self.kind_of(object, Self::consts)? {
            if optional {
                return refused(span, "A constant is always there: write . for ?..");
            }
            return self.constant(span, object, k, &name, name_span);
        }
        if let Some(_k) = self.kind_of(object, Self::lookups)? {
            return refused(name_span, format!("Call {}.{name}(…).", self.src_of(object.span())));
        }
        if optional && self.is_bot(object)? {
            return refused(span, "bot is always there: write bot. for bot?..");
        }
        if self.is_bot_cpu(object)? {
            let message = if arity(CPU_METHODS, &name).is_some() {
                format!("Call bot.cpu.{name}(…).")
            } else {
                format!("bot.cpu has no {name}.")
            };
            return refused(name_span, message);
        }
        if self.is_bot_packet(object)? {
            let message = if arity(PACKETS, &name).is_some() {
                format!("Call bot.packet.{name}(…).")
            } else {
                format!("bot.packet has no {name}.")
            };
            return refused(name_span, message);
        }
        if self.is_bot(object)? {
            if name == "cpu" {
                return refused(name_span, "Call bot.cpu.remaining(n) or bot.cpu.used().");
            }
            if name == "packet" {
                return refused(name_span, "Call a command of bot.packet, as bot.packet.bankDeposit(item, amount).");
            }
            if !BOT_PROPS.contains(&name.as_str()) {
                let message = if arity(BOT_METHODS, &name).is_some() || bot_command(&name) {
                    format!("Call bot.{name}(…).")
                } else {
                    format!("bot has no {name}.")
                };
                return refused(name_span, message);
            }
            return Ok(self.node(span, Expr::Bot { name, args: None }));
        }
        if name.starts_with('#') {
            return refused(name_span, "An object's fields are public: no #.");
        }
        own_name(&name, name_span)?;
        if let Expression::Identifier(id) = object
            && (id.name == "Math" || id.name == "Object" || id.name == "Array")
            && self.resolve(&id.name, id.span).is_err()
        {
            return refused(span, format!("{}.{name} is not supported in a bot.", id.name));
        }
        if !MEMBER_PROPS.contains(&name.as_str()) && self.is_thing(object)? {
            return refused(name_span, format!("No such fact: {name}."));
        }
        if name == "length" {
            self.not_many(object)?;
        }
        let e = self.expr(object)?;
        self.optional |= optional;
        if let Expr::Def { kind, id, .. } = e.k
            && let Some(t) = DEF_TABLES.iter().find(|t| t.kind == kind)
            && let Some(fact) = t.known(id, &name)
        {
            let v = self.node(span, Expr::Lit(fact_lit(fact)));
            return Ok(self.node(span, Expr::Known { e: Box::new(e), name, v: Box::new(v) }));
        }
        Ok(self.node(span, Expr::Member { e: Box::new(e), name, args: None, opt: optional }))
    }

    /// The kind of def whose constants (`consts`) or lookups an expression names; None when it names neither.
    fn kind_of(&self, e: &Expression, which: fn(&Resolved) -> Option<u8>) -> R<Option<u8>> {
        match e {
            Expression::Identifier(id) if CONSTANTS.contains(&id.name.as_str()) || DEFS.contains(&id.name.as_str()) => {
                Ok(which(&self.resolve(&id.name, id.span)?))
            }
            _ => Ok(None),
        }
    }

    fn consts(r: &Resolved) -> Option<u8> {
        if let Resolved::Consts(k) = r { Some(*k) } else { None }
    }

    fn lookups(r: &Resolved) -> Option<u8> {
        if let Resolved::Defs(k) = r { Some(*k) } else { None }
    }

    fn src_of(&self, s: OxcSpan) -> &str {
        &self.src[s.start as usize..s.end as usize]
    }

    fn def(&self, span: OxcSpan, k: u8, id: u32) -> Node<Expr> {
        let t = &DEF_TABLES[k as usize];
        self.node(span, Expr::Def { kind: t.kind, id, text: t.names[id as usize].to_owned() })
    }

    /// `ItemId.COINS`: the def, settled here.
    fn constant(&self, span: OxcSpan, object: &Expression, k: u8, name: &str, name_span: OxcSpan) -> R<Node<Expr>> {
        let t = &DEF_TABLES[k as usize];
        let of = self.src_of(object.span());
        match t.constant(name) {
            Some(id) => Ok(self.def(span, k, id)),
            None => refused(name_span, format!("{of} has no {name}.")),
        }
    }

    /// `ItemDef.byName("Coins")`, `ItemDef.byId(10)`: settled here when given a literal, else looked up as it runs.
    fn lookup(&mut self, span: OxcSpan, k: u8, of: &str, by: &str, args: &[Argument]) -> R<Node<Expr>> {
        let n = arity(DEF_LOOKUPS, by).expect("a lookup");
        let mut args = self.args(span, args, n, &format!("{of}.{by}"))?;
        let t = &DEF_TABLES[k as usize];
        let arg = args.pop().expect("one argument");
        match (&arg.k, by) {
            (Expr::Lit(Lit::Num(x)), "byId") => {
                let id = *x as u32;
                if *x != id as f64 || id as usize >= t.names.len() {
                    return refused(span, {
                        let mut n = String::new();
                        bot_lang::text::js_num(&mut n, *x);
                        format!("No {} has the id {n}.", t.kind)
                    });
                }
                Ok(self.def(span, k, id))
            }
            (Expr::Lit(Lit::Str(units, _)), "byName") => {
                let name = String::from_utf16_lossy(units);
                let ids = t.named(&name);
                match ids.as_slice() {
                    [id] => Ok(self.def(span, k, *id)),
                    [] => refused(span, format!("No {} is named {name:?}.", t.kind)),
                    _ => {
                        let mut called: Vec<String> =
                            ids.iter().take(LISTED).map(|id| t.called(*id, CONSTANTS[k as usize])).collect();
                        if ids.len() > LISTED {
                            called.push(format!("{} more", ids.len() - LISTED));
                        }
                        refused(
                            span,
                            format!("{} {}s are named {name:?}: name one, {}.", ids.len(), t.kind, called.join(", ")),
                        )
                    }
                }
            }
            _ => Ok(self.node(
                span,
                Expr::DefOf { kind: t.kind, by: if by == "byId" { "id" } else { "name" }, e: Box::new(arg) },
            )),
        }
    }

    /// `bot.nearestScenery(SceneryId.WILLOW_TREE, {command: "Chop"})`: a literal command none of the defs named has is
    /// refused. `defs` and `command` are compiled; `written` is where the command is written.
    fn check_command(&self, defs: &Node<Expr>, command: &Node<Expr>, written: OxcSpan) -> R<()> {
        let Expr::Lit(Lit::Str(units, _)) = &command.k else { return Ok(()) };
        let mut named: Vec<(&str, u32)> = Vec::new();
        match &defs.k {
            Expr::Def { kind, id, .. } => named.push((kind, *id)),
            Expr::List(items) => {
                for x in items {
                    let Expr::Def { kind, id, .. } = &x.k else { return Ok(()) };
                    named.push((kind, *id));
                }
            }
            _ => return Ok(()),
        }
        let command = String::from_utf16_lossy(units);
        let mut all: Vec<&str> = Vec::new();
        for &(kind, id) in &named {
            let t = DEF_TABLES.iter().find(|t| t.kind == kind).expect("a kind");
            let cs = t.commands_of(id, false).iter().chain(t.commands_of(id, true));
            if cs.clone().any(|c| *c == command) {
                return Ok(());
            }
            for c in cs.copied() {
                if !c.is_empty() && !all.contains(&c) {
                    all.push(c);
                }
            }
        }
        let message = match named.as_slice() {
            [(kind, id)] => {
                let k = DEF_TABLES.iter().position(|t| t.kind == *kind).expect("a kind");
                let name = DEF_TABLES[k].called(*id, CONSTANTS[k]);
                match all.as_slice() {
                    [] => format!("{name} has no commands, so no {command:?}."),
                    cs => format!("{name} has no command {command:?}: its commands are {}.", quoted(cs)),
                }
            }
            _ => match all.as_slice() {
                [] => format!("None of them has commands, so no {command:?}."),
                cs => format!("None of them has the command {command:?}: theirs are {}.", quoted(cs)),
            },
        };
        refused(written, message)
    }

    /// `bot.nearestScenery(SceneryId.RANGE)`: a def written in place, alone or in a list, that a player cannot act on
    /// in either realm (its first command WalkTo, its second Examine) is never found, and refused.
    fn check_acted_on(&self, defs: &Node<Expr>) -> R<()> {
        let one = |x: &Node<Expr>| -> R<()> {
            let Expr::Def { kind: "scenery", id, .. } = &x.k else { return Ok(()) };
            let k = DEF_TABLES.iter().position(|t| t.kind == "scenery").expect("scenery's defs");
            let t = &DEF_TABLES[k];
            if [false, true].into_iter().any(|kimchi| scenery_acted_on(t.commands_of(*id, kimchi))) {
                return Ok(());
            }
            refused(
                OxcSpan::new(x.span.at, x.span.end),
                format!(
                    "{} has no command but WalkTo and Examine: bot.nearestScenery finds only scenery a player acts \
                     on.",
                    t.called(*id, CONSTANTS[k])
                ),
            )
        };
        match &defs.k {
            Expr::List(items) => items.iter().try_for_each(one),
            _ => one(defs),
        }
    }

    /// A bot method's arguments: the first `lead` as any arguments, undefined for each left out, then its options,
    /// written in place as an object literal, each as the host takes them (`OPTIONS`). A command among them is checked
    /// against the first's defs.
    fn bot_args(
        &mut self,
        at: OxcSpan,
        args: &[Argument],
        n: (u32, u32),
        name: &str,
        lead: u32,
        options: &[&str],
    ) -> R<Vec<Node<Expr>>> {
        let written = written_options(options);
        let alone = ALONE.contains(&name) && matches!(args, [Argument::ObjectExpression(_)]);
        let Some((last, first)) = args.split_last().filter(|(_, first)| !first.is_empty() || alone) else {
            return self.args(at, args, n, &format!("bot.{name}"));
        };
        let groups = GROUPED.iter().find(|(m, _)| *m == name).map(|(_, most)| *most);
        if let (Some(most), Argument::ArrayExpression(list)) = (groups, last)
            && first.len() as u32 <= lead
        {
            let mut out = self.args(at, first, (1, lead), &format!("bot.{name}"))?;
            while (out.len() as u32) < lead {
                out.push(self.node(list.span, Expr::Undef));
            }
            if list.elements.is_empty() || list.elements.len() > most {
                return refused(list.span, format!("bot.{name} takes 1 to {most} groups of options."));
            }
            for e in &list.elements {
                let ArrayExpressionElement::ObjectExpression(o) = e else {
                    return refused(
                        e.span(),
                        format!("bot.{name}'s groups of options are written in place: {written}."),
                    );
                };
                let group = self.options(o, name, options, &written, None)?;
                let span = o.span;
                out.extend(group.into_iter().map(|g| g.unwrap_or_else(|| self.node(span, Expr::Undef))));
            }
            return Ok(out);
        }
        let Argument::ObjectExpression(o) = last else {
            if args.len() as u32 <= lead {
                return self.args(at, args, n, &format!("bot.{name}"));
            }
            return refused(last.span(), format!("bot.{name}'s options are written in place: {written}."));
        };
        if first.len() as u32 > lead {
            return self.args(at, args, n, &format!("bot.{name}"));
        }
        let mut out =
            if first.is_empty() { Vec::new() } else { self.args(at, first, (1, lead), &format!("bot.{name}"))? };
        while (out.len() as u32) < lead {
            out.push(self.node(o.span, Expr::Undef));
        }
        let given = self.options(o, name, options, &written, out.first().filter(|_| !first.is_empty()))?;
        let end = given.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        for g in given.into_iter().take(end) {
            out.push(g.unwrap_or_else(|| self.node(o.span, Expr::Undef)));
        }
        Ok(out)
    }

    /// An object literal of a bot method's options, each by its place in `options`: None for one left out. A command
    /// among them is checked against `defs`, the call's first argument, where given.
    fn options(
        &mut self,
        o: &ObjectExpression,
        name: &str,
        options: &[&str],
        written: &str,
        defs: Option<&Node<Expr>>,
    ) -> R<Vec<Option<Node<Expr>>>> {
        let mut given: Vec<Option<(Node<Expr>, OxcSpan)>> = options.iter().map(|_| None).collect();
        for p in &o.properties {
            let ObjectPropertyKind::ObjectProperty(p) = p else {
                return refused(p.span(), format!("bot.{name}'s options are written in place: {written}."));
            };
            let key = match &p.key {
                PropertyKey::StaticIdentifier(id) if !p.method && p.kind == PropertyKind::Init => id.name.as_str(),
                _ => return refused(p.span, format!("bot.{name}'s options are written in place: {written}.")),
            };
            let fields: Vec<usize> = (0..options.len())
                .filter(|&i| options[i].split_once('.').is_some_and(|(group, _)| group == key))
                .collect();
            if !fields.is_empty() {
                // An option of fields: an object of them all, written in place.
                let inner = written_options(&fields.iter().map(|&i| options[i]).collect::<Vec<_>>());
                let inner = inner.strip_prefix(&format!("{{{key}: ")).and_then(|s| s.strip_suffix('}')).unwrap_or("");
                let Expression::ObjectExpression(o) = p.value.without_parentheses() else {
                    return refused(p.value.span(), format!("bot.{name}'s {key} is written in place: {inner}."));
                };
                if fields.iter().any(|&i| given[i].is_some()) {
                    return refused(p.key.span(), format!("{key} is given twice."));
                }
                for q in &o.properties {
                    let field = match q {
                        ObjectPropertyKind::ObjectProperty(q) if !q.method && q.kind == PropertyKind::Init => {
                            match &q.key {
                                PropertyKey::StaticIdentifier(id) => Some((id.name.as_str(), q)),
                                _ => None,
                            }
                        }
                        _ => None,
                    };
                    let Some((f, q)) = field else {
                        return refused(q.span(), format!("bot.{name}'s {key} is written in place: {inner}."));
                    };
                    let Some(&i) = fields.iter().find(|&&i| options[i].split_once('.').is_some_and(|(_, x)| x == f))
                    else {
                        return refused(q.key.span(), format!("bot.{name}'s {key} has no {f}: it is {inner}."));
                    };
                    if given[i].is_some() {
                        return refused(q.key.span(), format!("{f} is given twice."));
                    }
                    given[i] = Some((self.expr(&q.value)?, q.value.span()));
                }
                if let Some(&i) = fields.iter().find(|&&i| given[i].is_none()) {
                    let f = options[i].split_once('.').map_or("", |(_, f)| f);
                    return refused(o.span, format!("bot.{name}'s {key} needs its {f}: it is {inner}."));
                }
                continue;
            }
            let Some(i) = options.iter().position(|o| *o == key) else {
                return refused(p.key.span(), format!("bot.{name} has no option {key}: its options are {written}."));
            };
            if given[i].is_some() {
                return refused(p.key.span(), format!("{key} is given twice."));
            }
            given[i] = Some((self.expr(&p.value)?, p.value.span()));
        }
        let mut out = Vec::with_capacity(given.len());
        for (i, g) in given.into_iter().enumerate() {
            match g {
                Some((e, span)) => {
                    if options[i] == "command"
                        && let Some(defs) = defs
                    {
                        self.check_command(defs, &e, span)?;
                    }
                    out.push(Some(e));
                }
                None => out.push(None),
            }
        }
        Ok(out)
    }

    fn call(&mut self, c: &CallExpression) -> R<Node<Expr>> {
        let span = c.span;
        // A function or method is never a value, so never undefined: `?.()` would be a call as any.
        if c.optional {
            return refused(span, "?.() is not supported: call a method by its name.");
        }
        let member = match &c.callee {
            Expression::StaticMemberExpression(s) => Some((&s.object, s.property.name.to_string(), s.property.span)),
            Expression::PrivateFieldExpression(p) => Some((&p.object, format!("#{}", p.field.name), p.field.span)),
            _ => None,
        };
        if let Some((on, name, name_span)) = member {
            if matches!(&c.callee, Expression::StaticMemberExpression(m) if m.optional) && self.is_bot(on)? {
                return refused(span, "bot is always there: write bot. for bot?..");
            }
            if self.is_bot_cpu(on)? {
                let Some(n) = arity(CPU_METHODS, &name) else {
                    return refused(name_span, format!("bot.cpu has no {name}."));
                };
                let args = self.args(span, &c.arguments, n, &format!("bot.cpu.{name}"))?;
                return Ok(self.node(span, Expr::Bot { name: format!("cpu.{name}"), args: Some(args) }));
            }
            if self.is_bot_packet(on)? {
                if arity(PACKETS, &name).is_none() {
                    return refused(name_span, format!("bot.packet has no {name}."));
                }
                return self.command(span, &format!("packet.{name}"), &c.arguments);
            }
            if self.is_bot(on)? {
                if name == "act" {
                    return refused(span, "Return the action: a function's action is what it returns.");
                }
                if bot_command(&name) {
                    return self.command(span, &name, &c.arguments);
                }
                if name == "setStatus" || name == "log" {
                    return self.note(span, &name, &c.arguments);
                }
                let Some(n) = arity(BOT_METHODS, &name) else {
                    let message = if BOT_PROPS.contains(&name.as_str()) {
                        format!("bot.{name} is not called.")
                    } else {
                        format!("bot has no {name}.")
                    };
                    return refused(name_span, message);
                };
                let args = match OPTIONS.iter().find(|(m, _, _)| *m == name) {
                    Some((_, lead, options)) => self.bot_args(span, &c.arguments, n, &name, *lead, options)?,
                    None => self.args(span, &c.arguments, n, &format!("bot.{name}"))?,
                };
                if name == "nearestScenery"
                    && let Some(defs) = args.first()
                {
                    self.check_acted_on(defs)?;
                }
                return Ok(self.node(span, Expr::Bot { name, args: Some(args) }));
            }
            if matches!(on, Expression::Identifier(id) if id.name == "Object")
                && self.resolve("Object", name_span).is_err()
            {
                let Some(n) = arity(OBJECT_FNS, &name) else {
                    return refused(name_span, format!("Object.{name} is not supported in a bot."));
                };
                let args = self.args(span, &c.arguments, n, &format!("Object.{name}"))?;
                return Ok(self.node(span, Expr::Math { name: format!("Object.{name}"), args }));
            }
            if matches!(on, Expression::Identifier(id) if id.name == "Array")
                && self.resolve("Array", name_span).is_err()
            {
                let Some(n) = arity(ARRAY_FNS, &name) else {
                    return refused(name_span, format!("Array.{name} is not supported in a bot."));
                };
                let args = self.args(span, &c.arguments, n, &format!("Array.{name}"))?;
                return Ok(self.node(span, Expr::Math { name: format!("Array.{name}"), args }));
            }
            if matches!(on, Expression::Identifier(id) if id.name == "Math") {
                let Some(n) = arity(MATH, &name) else {
                    return refused(name_span, format!("Math.{name} is not supported in a bot."));
                };
                let args = self.args(span, &c.arguments, n, &format!("Math.{name}"))?;
                return Ok(self.node(span, Expr::Math { name, args }));
            }
            if let Some(k) = self.kind_of(on, Self::lookups)? {
                if arity(DEF_LOOKUPS, &name).is_none() {
                    return refused(
                        name_span,
                        format!("{}.{name} is no lookup: byName or byId.", self.src_of(on.span())),
                    );
                }
                let of = self.src_of(on.span()).to_owned();
                return self.lookup(span, k, &of, &name, &c.arguments);
            }
            let Some(n) = arity(MEMBER_METHODS, &name) else {
                if name == "forEach" {
                    return refused(name_span, "Go through it with for…of.");
                }
                return refused(name_span, format!("No such method: {name}."));
            };
            let opt = matches!(&c.callee, Expression::StaticMemberExpression(m) if m.optional);
            self.not_many(on)?;
            let e = self.expr(on)?;
            let args = if name == "sort" && c.arguments.len() == 1 {
                vec![self.sort_order(&c.arguments[0])?]
            } else {
                self.args(span, &c.arguments, n, &name)?
            };
            self.optional |= opt;
            return Ok(self.node(span, Expr::Member { e: Box::new(e), name, args: Some(args), opt }));
        }
        let Expression::Identifier(callee) = &c.callee else {
            return refused(c.callee.span(), "Call a function by its name.");
        };
        let fun = callee.name.as_str();
        if arity(COLLECTIONS, fun).is_some() {
            return refused(callee.span, format!("Make one with new {fun}(…)."));
        }
        if fun == "undefined" {
            return refused(callee.span, "`undefined` is not a function.");
        }
        match self.resolve(fun, callee.span)? {
            Resolved::Cmd => self.command(span, fun, &c.arguments),
            Resolved::End => {
                self.returned(None);
                self.done(span, &c.arguments)
            }
            Resolved::Builtin => {
                let n = arity(BUILTINS, fun).expect("a builtin");
                let args = self.args(span, &c.arguments, n, fun)?;
                Ok(self.node(span, Expr::Math { name: fun.to_owned(), args }))
            }
            Resolved::Fn { f, name } => {
                self.returned(Some(f));
                self.uses.push(Use { ctx: self.current, span, what: Used::Call(f) });
                let args = self.args(span, &c.arguments, (0, 16), fun)?;
                Ok(self.node(span, Expr::Call { f, fun: name, args }))
            }
            _ => refused(callee.span, format!("`{fun}` is not a function.")),
        }
    }

    /// `bot.setStatus(text, options)` or `bot.log(text, options)`: the text, a template, a status's lines in an array
    /// literal, or any value; the options written in place, `{markdown: false}`, as the flag. A template given in place
    /// is kept as its template and values (notes.rs, the runtime's).
    fn note(&mut self, span: OxcSpan, name: &str, args: &[Argument]) -> R<Node<Expr>> {
        let usage = format!("Write bot.{name}(text) or bot.{name}(text, {{markdown: false}}).");
        let (1..=2) = args.len() else { return refused(span, usage) };
        let Some(first) = args[0].as_expression() else { return refused(args[0].span(), usage) };
        let first = match first.without_parentheses() {
            Expression::ArrayExpression(a) if name == "setStatus" => {
                if a.elements.is_empty() || a.elements.len() > NOTE_LINES {
                    return refused(a.span, format!("A status has 1 to {NOTE_LINES} lines."));
                }
                let mut items = Vec::new();
                for x in &a.elements {
                    let Some(x) = x.as_expression() else {
                        return refused(x.span(), "A status's lines are written in place: no spread, no holes.");
                    };
                    items.push(self.expr(x)?);
                }
                self.node(a.span, Expr::List(items))
            }
            Expression::ArrayExpression(a) => {
                return refused(a.span, "bot.log writes one line: log each apart.");
            }
            e => self.expr(e)?,
        };
        let holes = |x: &Node<Expr>| match &x.k {
            Expr::Tmpl { parts, .. } => parts.len(),
            _ => 0,
        };
        let values = match &first.k {
            Expr::List(items) => items.iter().map(holes).sum(),
            _ => holes(&first),
        };
        if values > NOTE_HOLES {
            return refused(span, format!("A note holds {NOTE_HOLES} values at most."));
        }
        let mut out = vec![first];
        if let Some(o) = args.get(1) {
            const OPTIONS: &str = "The options are written in place: {markdown: false}.";
            let Some(Expression::ObjectExpression(o)) = o.as_expression().map(|e| e.without_parentheses()) else {
                return refused(o.span(), OPTIONS);
            };
            let flag = match o.properties.as_slice() {
                [ObjectPropertyKind::ObjectProperty(p)]
                    if !p.method
                        && p.kind == PropertyKind::Init
                        && matches!(&p.key, PropertyKey::StaticIdentifier(id) if id.name == "markdown") =>
                {
                    match p.value.without_parentheses() {
                        Expression::BooleanLiteral(b) => b.value,
                        _ => return refused(p.value.span(), "markdown is true or false, written in place."),
                    }
                }
                _ => return refused(o.span, OPTIONS),
            };
            out.push(self.node(o.span, Expr::Lit(Lit::Bool(flag))));
        }
        Ok(self.node(span, Expr::Bot { name: name.to_owned(), args: Some(out) }))
    }

    /// `sort`'s callback, one of the two that order numbers, `(a, b) => a - b` (from the least) and `(a, b) => b - a`
    /// (from the most): written as its body's text, which the runtime reads as the order (run.rs `list_sort`).
    fn sort_order(&self, arg: &Argument) -> R<Node<Expr>> {
        const ONLY: &str = "sort takes no callback but (a, b) => a - b, from the least number, or (a, b) => b - a, \
                            from the most; sort() orders texts.";
        let Argument::ArrowFunctionExpression(f) = arg else { return refused(arg.span(), ONLY) };
        let names: Vec<&str> = f.params.items.iter().filter_map(|p| binding_name(&p.pattern)).collect();
        let body = match (f.get_expression(), f.get_function_body().map(|b| b.statements.as_slice())) {
            (Some(x), _) => Some(x.without_parentheses()),
            (None, Some([Statement::ReturnStatement(r)])) => r.argument.as_ref().map(|x| x.without_parentheses()),
            _ => None,
        };
        let order = match (names.as_slice(), f.params.items.len(), &f.params.rest, body) {
            ([a, b], 2, None, Some(Expression::BinaryExpression(x))) if x.operator == BinaryOperator::Subtraction => {
                match (&x.left.without_parentheses(), &x.right.without_parentheses()) {
                    (Expression::Identifier(l), Expression::Identifier(r)) if l.name == *a && r.name == *b => "a - b",
                    (Expression::Identifier(l), Expression::Identifier(r)) if l.name == *b && r.name == *a => "b - a",
                    _ => return refused(arg.span(), ONLY),
                }
            }
            _ => return refused(arg.span(), ONLY),
        };
        Ok(self.node(arg.span(), Expr::Lit(Lit::Str(order.encode_utf16().collect(), Cell::new(None)))))
    }

    /// `new Set(items)` or `new Map(pairs)`, the one thing made with `new`: written as the language's own function of
    /// that name.
    fn new_expr(&mut self, n: &oxc_ast::ast::NewExpression) -> R<Node<Expr>> {
        let Expression::Identifier(id) = &n.callee else {
            return refused(n.callee.span(), "Only a Set or a Map is made with new: new Set(…), new Map(…).");
        };
        let name = id.name.as_str();
        let Some(count) = arity(COLLECTIONS, name) else {
            let message = match name {
                "WeakSet" | "WeakMap" => format!("{name} is not supported: use {}.", &name[4..]),
                _ => "Only a Set or a Map is made with new: new Set(…), new Map(…).".to_owned(),
            };
            return refused(id.span, message);
        };
        let args = self.args(n.span, &n.arguments, count, &format!("new {name}"))?;
        Ok(self.node(n.span, Expr::Math { name: name.to_owned(), args }))
    }

    /// A command: `idle()`, or one of bot's, `bot.walk(x, y)`.
    fn command(&mut self, span: OxcSpan, fun: &str, arguments: &[Argument]) -> R<Node<Expr>> {
        self.returned(None);
        let n = match fun.strip_prefix("packet.") {
            Some(packet) => arity(PACKETS, packet).expect("a packet"),
            None => arity(COMMANDS, fun).expect("a command"),
        };
        let what = if fun == IDLE { fun.to_owned() } else { format!("bot.{fun}") };
        let args = self.args(span, arguments, n, &what)?;
        // A target looked up in place names its defs: bot.interact(bot.nearestNpc(NpcId.BANKER), "Bank").
        if fun == "interact"
            && let [target, command] = args.as_slice()
            && let Expr::Bot { name, args: Some(found) } = &target.k
            && takes_command(name)
            && let Some(defs) = found.first()
        {
            self.check_command(defs, command, arguments[1].span())?;
        }
        Ok(self.node(span, Expr::Cmd { fun: fun.to_owned(), args }))
    }

    /// `done(…)`: no argument, a note, `WARNING`, or `WARNING` and a why.
    fn done(&mut self, span: OxcSpan, args: &[Argument]) -> R<Node<Expr>> {
        let (min, max) = arity(ENDS, "done").expect("done");
        if (args.len() as u32) < min || args.len() as u32 > max {
            return refused(span, format!("done takes {min} to {max} arguments."));
        }
        let warning = args.first().is_some_and(|a| self.is_done_type(a));
        let rest = if warning { &args[1..] } else { args };
        if !warning && rest.len() > 1 {
            if self.is_done_type(&rest[1]) {
                return refused(rest[1].span(), "WARNING comes first: done(WARNING, why).");
            }
            return refused(span, "done takes a note, or WARNING and a why: done(WARNING, why).");
        }
        let msg = match rest.first() {
            Some(Argument::SpreadElement(s)) => return refused(s.span, "Spread is not supported."),
            Some(a) => Some(Box::new(self.expr(a.to_expression())?)),
            None => None,
        };
        Ok(self.node(span, Expr::Done { warning, msg }))
    }

    /// `WARNING`, parenthesised or asserted as TypeScript lets it be.
    fn is_done_type(&self, a: &Argument) -> bool {
        let Some(mut e) = a.as_expression() else { return false };
        loop {
            e = match e {
                Expression::ParenthesizedExpression(p) => &p.expression,
                Expression::TSAsExpression(x) => &x.expression,
                Expression::TSSatisfiesExpression(x) => &x.expression,
                Expression::TSNonNullExpression(x) => &x.expression,
                Expression::TSTypeAssertion(x) => &x.expression,
                Expression::Identifier(id) => {
                    return matches!(self.resolve(id.name.as_str(), id.span), Ok(Resolved::DoneType));
                }
                _ => return false,
            };
        }
    }

    /// Within a return, what the function may return: what tells whether it acts. None for a command or an end.
    fn returned(&mut self, call: Option<u32>) {
        let Ctx::Fn(current) = self.current else { return };
        if !self.in_return {
            return;
        }
        match call {
            None => {
                self.returns_action.insert(current);
            }
            Some(f) => self.returns_call.entry(current).or_default().push(f),
        }
    }
}
