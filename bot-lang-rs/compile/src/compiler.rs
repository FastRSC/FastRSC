//! A script's TypeScript, lowered to the interpreter's form (lang/ir.ts), read from oxc's tree. Only the subset the
//! interpreter runs is accepted: anything else is an error at its node, never code that runs differently from
//! TypeScript. Types are TypeScript's to check (the editor, scripts/tsconfig.json); here they are only skipped.

use std::collections::{HashMap, HashSet};

use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentOperator, AssignmentTarget, BinaryOperator, BindingPattern,
    CallExpression, ChainElement, Declaration, Directive, ExportDefaultDeclarationKind, Expression, ForStatementLeft,
    Function, ImportDeclaration, ImportDeclarationSpecifier, ImportOrExportKind, LogicalOperator, ModuleExportName,
    Program, SimpleAssignmentTarget, Statement, TemplateElement, UnaryOperator, UpdateOperator, VariableDeclaration,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_span::{GetSpan, Span as OxcSpan};

use crate::api::{
    BOT_METHODS, BOT_MODULE, BOT_PROPS, BUILTINS, COMMANDS, DONE_TYPES, ENDS, LIBRARY_MODULE, MATH, MEMBER_METHODS,
    MEMBER_PROPS, ONE_OR_MANY, TYPES, arity,
};
use crate::ir::{Expr, Fn, Global, Lit, Node, Span, Stmt, Target, Text};
use crate::source::{Positions, parens, skip_trivia, word_at};
use crate::{CompileError, Library};
use bot_lang::api::MAIN;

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

/// What a top-level name is.
#[derive(Clone, Copy)]
enum Decl {
    Global { mutable: bool, many: bool },
    Fn { imported: bool },
    Bot,
    Cmd,
    End,
    DoneType,
    Builtin,
    Type,
}

enum Resolved {
    Local { slot: u32, mutable: bool, many: bool },
    Global { mutable: bool, many: bool },
    Fn { imported: bool },
    Cmd,
    End,
    DoneType,
    Builtin,
    Bot,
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

const ONE_OR_MANY_USE: &str = "Use list(names) to go through one name or many.";

const UNDEFINED_NAME: &str = "`undefined` is the value undefined: name it otherwise.";

const NEEDS_VALUE: &str = "A variable needs a value; one typed `T | undefined` starts as undefined.";

const DONE_TYPE_USE: &str = "WARNING is done's first argument: done(WARNING) or done(WARNING, why).";

/// A statement of the top level, as TypeScript's tree has it.
enum Top<'b, 'a> {
    /// An interface or a type: only for the editor.
    Skip,
    Import(&'b ImportDeclaration<'a>),
    /// A function declaration: its span with its modifiers, and whether `export` is among them.
    Function {
        f: &'b Function<'a>,
        span: OxcSpan,
        exported: bool,
    },
    /// A variable statement: its span with its modifiers, and whether it has any.
    Var {
        d: &'b VariableDeclaration<'a>,
        span: OxcSpan,
        modifiers: bool,
    },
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
    library: Option<&'s Library>,
    pub errors: Vec<CompileError>,
    decls: HashMap<String, Decl>,
    pub globals: Vec<Global>,
    /// The functions in the order their names were first given one; a later one of a name replaces the earlier.
    pub fns: Vec<Fn>,
    fn_index: HashMap<String, usize>,
    scopes: Vec<HashMap<String, (u32, bool, bool)>>,
    slots: u32,
    loops: u32,
    switches: u32,
    /// Per function, the functions its returns call: it acts when one of them does.
    returns_call: HashMap<String, Vec<(String, bool)>>,
    /// The functions with a return of a command or done().
    returns_action: HashSet<String>,
    /// Functions called where they are not returned: an error for each that acts.
    unreturned: Vec<(OxcSpan, String, bool)>,
    current: String,
    in_return: bool,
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

fn text_of(s: &oxc_ast::ast::StringLiteral) -> Text {
    s.value.encode_utf16().collect()
}

fn cooked(t: &TemplateElement) -> Text {
    t.value.cooked.map_or_else(Box::default, |c| c.encode_utf16().collect())
}

impl<'s> Compiler<'s> {
    pub fn new(src: &'s str, pos: &'s Positions, library: Option<&'s Library>) -> Self {
        Compiler {
            src,
            pos,
            library,
            errors: Vec::new(),
            decls: HashMap::new(),
            globals: Vec::new(),
            fns: Vec::new(),
            fn_index: HashMap::new(),
            scopes: Vec::new(),
            slots: 0,
            loops: 0,
            switches: 0,
            returns_call: HashMap::new(),
            returns_action: HashSet::new(),
            unreturned: Vec::new(),
            current: String::new(),
            in_return: false,
        }
    }

    fn span(&self, s: OxcSpan) -> Span {
        Span { at: self.pos.utf16(s.start), end: self.pos.utf16(s.end) }
    }

    fn node<T>(&self, s: OxcSpan, k: T) -> Node<T> {
        Node { span: self.span(s), k }
    }

    fn error(&mut self, at: u32, end: u32, message: String) {
        let (at, end) = (self.pos.utf16(at), self.pos.utf16(end));
        self.errors.push(CompileError { at, end, message });
    }

    fn attempt(&mut self, r: R<()>) {
        if let Err(e) = r {
            self.error(e.at, e.end, e.message);
        }
    }

    pub fn run(&mut self, program: &Program, is_library: bool) {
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
        for s in &top {
            let r = self.declare_top(s, is_library);
            self.attempt(r);
        }
        let named =
            top.iter().any(|s| matches!(s, Top::Function { f, .. } if f.id.as_ref().is_some_and(|n| n.name == MAIN)));
        if !is_library && !named {
            self.errors.push(CompileError {
                at: 0,
                end: 0,
                message: format!("A bot needs `export function {MAIN}(): Action`."),
            });
        }
        for s in &top {
            match s {
                Top::Var { d, .. } => {
                    for v in &d.declarations {
                        let r = self.global(v, d.kind);
                        self.attempt(r);
                    }
                }
                Top::Function { f, span, exported } => {
                    let r = self.fun(f, *span, *exported);
                    self.attempt(r);
                }
                _ => {}
            }
        }
        self.settle_acts();
    }

    /// A top-level statement, which starts at `at`.
    fn top<'b, 'a>(&self, s: &'b Statement<'a>, at: u32) -> Top<'b, 'a> {
        let from = |span: OxcSpan| OxcSpan::new(at, span.end);
        match s {
            Statement::TSInterfaceDeclaration(_) | Statement::TSTypeAliasDeclaration(_) => Top::Skip,
            Statement::ImportDeclaration(i) => Top::Import(i),
            Statement::FunctionDeclaration(f) => Top::Function { f, span: from(f.span), exported: false },
            Statement::VariableDeclaration(d) => Top::Var { d, span: from(d.span), modifiers: d.declare },
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::TSInterfaceDeclaration(_) | Declaration::TSTypeAliasDeclaration(_) => Top::Skip,
                Declaration::FunctionDeclaration(f) => Top::Function { f, span: from(e.span), exported: true },
                Declaration::VariableDeclaration(d) => Top::Var { d, span: from(e.span), modifiers: true },
                _ => Top::Other(from(e.span)),
            },
            Statement::ExportDefaultDeclaration(e) => match &e.declaration {
                ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => Top::Skip,
                ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                    Top::Function { f, span: from(e.span), exported: true }
                }
                _ => Top::Other(from(e.span)),
            },
            _ => Top::Other(from(s.span())),
        }
    }

    /// Which functions act: those returning a command or done(), and those returning what one that acts does.
    fn settle_acts(&mut self) {
        for f in &mut self.fns {
            f.acts = self.returns_action.contains(&f.name);
        }
        let mut changed = true;
        while changed {
            changed = false;
            for i in 0..self.fns.len() {
                if self.fns[i].acts {
                    continue;
                }
                let calls = self.returns_call.get(&self.fns[i].name);
                if calls.is_some_and(|cs| cs.iter().any(|(f, imported)| self.acts(f, *imported))) {
                    self.fns[i].acts = true;
                    changed = true;
                }
            }
        }
        for (span, f, imported) in std::mem::take(&mut self.unreturned) {
            if self.acts(&f, imported) {
                self.error(span.start, span.end, format!("{f}(…) does nothing unless returned: return it."));
            }
        }
    }

    fn acts(&self, f: &str, imported: bool) -> bool {
        if imported {
            self.library.and_then(|l| l.fns.get(f)).is_some_and(|f| f.acts)
        } else {
            self.fn_index.get(f).is_some_and(|&i| self.fns[i].acts)
        }
    }

    /// The first pass: the top level's names, so each body may use any of them.
    fn declare_top(&mut self, s: &Top, is_library: bool) -> R<()> {
        match s {
            Top::Skip => Ok(()),
            Top::Import(i) => self.import_from(i, is_library),
            Top::Function { f, span, exported } => {
                let (Some(id), Some(_)) = (&f.id, &f.body) else {
                    return refused(*span, "A function needs a name and a body.");
                };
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
                if !is_library && *exported != (name == MAIN) {
                    let message = if *exported {
                        format!("Only {MAIN} is exported.")
                    } else {
                        format!("{MAIN} must be exported.")
                    };
                    return refused(id.span, message);
                }
                self.name(id.span, name, Decl::Fn { imported: false })
            }
            Top::Var { d, span, modifiers } => {
                if is_library {
                    return refused(*span, "The library has no variables.");
                }
                if *modifiers {
                    return refused(*span, "A variable is not exported.");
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
                    self.name(v.id.span(), name, Decl::Global { mutable, many })?;
                }
                Ok(())
            }
            Top::Other(span) => {
                refused(*span, "The top level holds variables and functions only; code runs in onTick.")
            }
        }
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
        if self.decls.contains_key(name) {
            return refused(span, format!("`{name}` is declared twice."));
        }
        self.decls.insert(name.to_owned(), d);
        Ok(())
    }

    /// `import {bot, walk, done, type Action} from "@fastrsc/bot"`, `import {walkTo} from "@fastrsc/library"`.
    fn import_from(&mut self, s: &ImportDeclaration, is_library: bool) -> R<()> {
        let from = s.source.value.as_str().unwrap_or("");
        if from != BOT_MODULE && (from != LIBRARY_MODULE || is_library) {
            let message = if is_library {
                format!("The library imports from \"{BOT_MODULE}\" only.")
            } else {
                format!("A bot imports from \"{BOT_MODULE}\" and \"{LIBRARY_MODULE}\" only.")
            };
            return refused(s.source.span, message);
        }
        let by_name = s
            .specifiers
            .as_ref()
            .filter(|sp| sp.iter().all(|x| matches!(x, ImportDeclarationSpecifier::ImportSpecifier(_))));
        let Some(specifiers) = by_name else {
            return refused(s.span, format!("Import by name: import {{walkTo}} from \"{LIBRARY_MODULE}\"."));
        };
        let type_only = s.import_kind == ImportOrExportKind::Type;
        for sp in specifiers {
            let ImportDeclarationSpecifier::ImportSpecifier(el) = sp else { unreachable!("by name") };
            let renamed = match &el.imported {
                ModuleExportName::StringLiteral(_) => true,
                m => m.span() != el.local.span,
            };
            if renamed {
                return refused(el.span, "Import a name as it is.");
            }
            let name = el.local.name.as_str();
            if from == BOT_MODULE {
                if TYPES.contains(&name) {
                    self.name(el.span, name, Decl::Type)?;
                } else if type_only || el.import_kind == ImportOrExportKind::Type {
                    return refused(el.span, format!("{BOT_MODULE} has no type `{name}`."));
                } else if name == "bot" {
                    self.name(el.span, name, Decl::Bot)?;
                } else if arity(COMMANDS, name).is_some() {
                    self.name(el.span, name, Decl::Cmd)?;
                } else if arity(ENDS, name).is_some() {
                    self.name(el.span, name, Decl::End)?;
                } else if DONE_TYPES.contains(&name) {
                    self.name(el.span, name, Decl::DoneType)?;
                } else if arity(BUILTINS, name).is_some() {
                    self.name(el.span, name, Decl::Builtin)?;
                } else {
                    return refused(el.span, format!("{BOT_MODULE} has no `{name}`."));
                }
                continue;
            }
            if !self.library.and_then(|l| l.fns.get(name)).is_some_and(|f| f.exported) {
                return refused(el.span, format!("{LIBRARY_MODULE} has no `{name}`."));
            }
            self.name(el.span, name, Decl::Fn { imported: true })?;
        }
        Ok(())
    }

    /// `bot`, imported.
    fn is_bot(&self, e: &Expression) -> R<bool> {
        match e {
            Expression::Identifier(id) if id.name == "bot" => {
                Ok(matches!(self.resolve(&id.name, id.span)?, Resolved::Bot))
            }
            _ => Ok(false),
        }
    }

    fn global(&mut self, d: &VariableDeclarator, kind: VariableDeclarationKind) -> R<()> {
        let Some(name) = binding_name(&d.id) else {
            return refused(d.span, NEEDS_VALUE);
        };
        self.scopes.clear();
        let init = self.init(d, kind)?;
        let span = self.span(d.span);
        self.globals.push(Global { span, name: name.to_owned(), mutable: !is_const(kind), init });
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

    fn fun(&mut self, f: &Function, span: OxcSpan, exported: bool) -> R<()> {
        let name = f.id.as_ref().map_or("", |id| id.name.as_str()).to_owned();
        self.scopes = vec![HashMap::new()];
        self.slots = 0;
        self.current = name.clone();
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
        let library = self.library.is_none();
        let exported = library && exported;
        let span = self.span(span);
        let f = Fn { span, name: name.clone(), acts: false, params, slots: self.slots, body, library, exported };
        match self.fn_index.get(&name) {
            Some(&i) => self.fns[i] = f,
            None => {
                self.fn_index.insert(name, self.fns.len());
                self.fns.push(f);
            }
        }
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

    fn local(&mut self, span: OxcSpan, name: &str, mutable: bool, many: bool) -> R<u32> {
        if name == "undefined" {
            return refused(span, UNDEFINED_NAME);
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
            Expr::Cmd { fun, .. } => Some(fun.as_str()),
            Expr::Done { .. } => Some("done"),
            _ => None,
        };
        if let Some(name) = name {
            return refused(e.span(), format!("{name}(…) does nothing unless returned: return it."));
        }
        let Expr::Call { fun, imported, .. } = &x.k else {
            return refused(e.span(), "This does nothing on its own.");
        };
        self.unreturned.push((e.span(), fun.clone(), *imported));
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
            Resolved::Global { mutable, .. } => {
                if !mutable {
                    return refused(id.span, format!("`{name}` is a const."));
                }
                Ok(Target::Global { name: name.to_owned() })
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
            Some(Decl::Type) => return refused(span, format!("`{name}` is a type.")),
            Some(Decl::Global { mutable, many }) => return Ok(Resolved::Global { mutable: *mutable, many: *many }),
            Some(Decl::Fn { imported }) => return Ok(Resolved::Fn { imported: *imported }),
            Some(Decl::Bot) => return Ok(Resolved::Bot),
            Some(Decl::Cmd) => return Ok(Resolved::Cmd),
            Some(Decl::End) => return Ok(Resolved::End),
            Some(Decl::DoneType) => return Ok(Resolved::DoneType),
            Some(Decl::Builtin) => return Ok(Resolved::Builtin),
            None => {}
        }
        if self.fn_index.contains_key(name) {
            return Ok(Resolved::Fn { imported: false });
        }
        if self.library.and_then(|l| l.fns.get(name)).is_some_and(|f| f.exported) {
            return refused(
                span,
                format!("`{name}` is in {LIBRARY_MODULE}: import {{{name}}} from \"{LIBRARY_MODULE}\"."),
            );
        }
        if name == "bot"
            || arity(COMMANDS, name).is_some()
            || arity(ENDS, name).is_some()
            || DONE_TYPES.contains(&name)
            || arity(BUILTINS, name).is_some()
        {
            return refused(span, format!("`{name}` is in {BOT_MODULE}: import {{{name}}} from \"{BOT_MODULE}\"."));
        }
        if name == "Math" || name == "Date" {
            return refused(span, format!("{name} here is not supported; ask bot instead."));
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
                return match &c.expression {
                    ChainElement::CallExpression(call) => self.call(call),
                    ChainElement::TSNonNullExpression(x) => self.expr(&x.expression),
                    m => self.expr_member(m.as_member_expression().expect("a member")),
                };
            }
            Expression::NumericLiteral(n) => Expr::Lit(Lit::Num(n.value)),
            Expression::StringLiteral(s) => Expr::Lit(Lit::Str(text_of(s))),
            Expression::TemplateLiteral(t) if t.expressions.is_empty() => Expr::Lit(Lit::Str(cooked(&t.quasis[0]))),
            Expression::BooleanLiteral(b) => Expr::Lit(Lit::Bool(b.value)),
            Expression::NullLiteral(_) => {
                return refused(span, "Write done() for no action, undefined for no value; not null.");
            }
            Expression::TemplateLiteral(t) => {
                let mut parts = Vec::new();
                for (x, q) in t.expressions.iter().zip(&t.quasis[1..]) {
                    parts.push((self.expr(x)?, cooked(q)));
                }
                Expr::Tmpl { head: cooked(&t.quasis[0]), parts }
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
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if name == "Infinity" {
                    Expr::Lit(Lit::Num(f64::INFINITY))
                } else if name == "undefined" {
                    Expr::Undef
                } else {
                    match self.resolve(name, id.span)? {
                        Resolved::Local { slot, .. } => Expr::Local { slot, name: name.to_owned() },
                        Resolved::Global { .. } => Expr::Global { name: name.to_owned() },
                        Resolved::Bot => return refused(span, "Use one of bot's facts, like bot.hits."),
                        Resolved::DoneType => return refused(span, DONE_TYPE_USE),
                        _ => return refused(span, format!("Call `{name}`.")),
                    }
                }
            }
            Expression::UnaryExpression(u) => {
                let op = match u.operator {
                    UnaryOperator::LogicalNot => "!",
                    UnaryOperator::UnaryNegation => "-",
                    UnaryOperator::UnaryPlus => "+",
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
                return Ok(self.node(span, Expr::Index { e: Box::new(e), i: Box::new(i) }));
            }
            M::StaticMemberExpression(s) => (&s.object, s.property.name.to_string(), s.property.span, s.optional),
            M::PrivateFieldExpression(p) => (&p.object, format!("#{}", p.field.name), p.field.span, p.optional),
        };
        if optional {
            return refused(span, "?. is not supported: test for undefined first, `x == undefined ? … : x.y`.");
        }
        if self.is_bot(object)? {
            if !BOT_PROPS.contains(&name.as_str()) {
                let message = if arity(BOT_METHODS, &name).is_some() {
                    format!("Call bot.{name}(…).")
                } else {
                    format!("bot has no {name}.")
                };
                return refused(name_span, message);
            }
            return Ok(self.node(span, Expr::Bot { name, args: None }));
        }
        if !MEMBER_PROPS.contains(&name.as_str()) {
            return refused(name_span, format!("No such fact: {name}."));
        }
        if name == "length" {
            self.not_many(object)?;
        }
        let e = self.expr(object)?;
        Ok(self.node(span, Expr::Member { e: Box::new(e), name, args: None }))
    }

    fn call(&mut self, c: &CallExpression) -> R<Node<Expr>> {
        let span = c.span;
        let member = match &c.callee {
            Expression::StaticMemberExpression(s) => Some((&s.object, s.property.name.to_string(), s.property.span)),
            Expression::PrivateFieldExpression(p) => Some((&p.object, format!("#{}", p.field.name), p.field.span)),
            _ => None,
        };
        if let Some((on, name, name_span)) = member {
            if self.is_bot(on)? {
                if name == "act" {
                    return refused(span, "Return the action: a function's action is what it returns.");
                }
                let Some(n) = arity(BOT_METHODS, &name) else {
                    let message = if BOT_PROPS.contains(&name.as_str()) {
                        format!("bot.{name} is not called.")
                    } else {
                        format!("bot has no {name}.")
                    };
                    return refused(name_span, message);
                };
                let args = self.args(span, &c.arguments, n, &format!("bot.{name}"))?;
                return Ok(self.node(span, Expr::Bot { name, args: Some(args) }));
            }
            if matches!(on, Expression::Identifier(id) if id.name == "Math") {
                let Some(n) = arity(MATH, &name) else {
                    return refused(name_span, format!("Math.{name} is not supported in a bot."));
                };
                let args = self.args(span, &c.arguments, n, &format!("Math.{name}"))?;
                return Ok(self.node(span, Expr::Math { name, args }));
            }
            let Some(n) = arity(MEMBER_METHODS, &name) else {
                return refused(name_span, format!("No such method: {name}."));
            };
            self.not_many(on)?;
            let e = self.expr(on)?;
            let args = self.args(span, &c.arguments, n, &name)?;
            return Ok(self.node(span, Expr::Member { e: Box::new(e), name, args: Some(args) }));
        }
        let Expression::Identifier(callee) = &c.callee else {
            return refused(c.callee.span(), "Call a function by its name.");
        };
        let fun = callee.name.as_str();
        if fun == "undefined" {
            return refused(callee.span, "`undefined` is not a function.");
        }
        match self.resolve(fun, callee.span)? {
            Resolved::Cmd => {
                self.returned(None);
                let n = arity(COMMANDS, fun).expect("a command");
                let args = self.args(span, &c.arguments, n, fun)?;
                Ok(self.node(span, Expr::Cmd { fun: fun.to_owned(), args }))
            }
            Resolved::End => {
                self.returned(None);
                self.done(span, &c.arguments)
            }
            Resolved::Builtin => {
                let n = arity(BUILTINS, fun).expect("a builtin");
                let args = self.args(span, &c.arguments, n, fun)?;
                Ok(self.node(span, Expr::Math { name: fun.to_owned(), args }))
            }
            Resolved::Fn { imported } => {
                self.returned(Some((fun, imported)));
                let args = self.args(span, &c.arguments, (0, 16), fun)?;
                Ok(self.node(span, Expr::Call { fun: fun.to_owned(), args, imported }))
            }
            _ => refused(callee.span, format!("`{fun}` is not a function.")),
        }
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
    fn returned(&mut self, call: Option<(&str, bool)>) {
        if !self.in_return {
            return;
        }
        match call {
            None => {
                self.returns_action.insert(self.current.clone());
            }
            Some((f, imported)) => {
                self.returns_call.entry(self.current.clone()).or_default().push((f.to_owned(), imported));
            }
        }
    }
}
