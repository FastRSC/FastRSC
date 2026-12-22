//! The source parsed, and refused as TypeScript's parser refuses it: oxc's errors, less those TypeScript's parser does
//! not make (it leaves them to its checker, and the compiler then refuses the code in its own words), and with
//! those oxc does not make.

use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, ExportDefaultDeclaration, ExportDefaultDeclarationKind,
    Expression, ForInStatement, ForOfStatement, ForStatement, ForStatementInit, ForStatementLeft, Function,
    FunctionType, IdentifierReference, ImportSpecifier, NumericLiteral, PrivateFieldExpression, Program,
    SimpleAssignmentTarget, Statement, TSType, TSTypeName, TSTypeReference, UpdateExpression,
};
use oxc_ast_visit::Visit;
use oxc_parser::{ParseOptions, Parser};
use oxc_span::{GetSpan, SourceType};
use oxc_syntax::scope::ScopeFlags;

use crate::CompileError;
use crate::source::{Positions, bracket_past, parens, skip_trivia, word_at};

/// oxc's errors that TypeScript's parser does not make, by part of their message.
const CHECKERS: &[&str] = &[
    "Missing initializer in const declaration",
    "Only a single declaration is allowed in a `for...of` statement",
    "A 'default' clause cannot appear more than once",
    "modifier cannot appear on a parameter",
    "`await` is only allowed within async functions",
    "Unexpected new.target expression",
    "`for await` loops are only allowed within async functions",
    "is a reserved word that cannot be used here",
    "An enum member cannot have a numeric name",
    "Logical expressions and coalesce expressions cannot be mixed",
];

pub fn parse<'a>(alloc: &'a Allocator, src: &'a str, pos: &Positions) -> Result<Program<'a>, Vec<CompileError>> {
    if let Some(at) = bracket_past(src, DEPTH_MOST as usize) {
        return Err(vec![too_deep(pos, at as u32, at as u32 + 1)]);
    }
    let options = ParseOptions { allow_return_outside_function: true, ..ParseOptions::default() };
    let r = Parser::new(alloc, src, SourceType::ts()).with_options(options).parse();
    let mut errors: Vec<CompileError> = r
        .diagnostics
        .errors()
        .filter(|d| r.fatal_error || !checker(src, d))
        .map(|d| {
            let (at, end) = d.labels.first().map_or((0, 0), |l| (l.offset(), l.offset() + l.len()));
            CompileError { file: String::new(), at: pos.utf16(at), end: pos.utf16(end), message: d.message.to_string() }
        })
        .collect();
    if !r.fatal_error {
        let mut depth = Depth { depth: 0, past: None };
        depth.visit_program(&r.program);
        if let Some((at, end)) = depth.past {
            return Err(vec![too_deep(pos, at, end)]);
        }
        let mut more = Checks { src, pos, errors: Vec::new(), default_fn: None };
        more.visit_program(&r.program);
        errors.extend(more.errors);
        errors.sort_by_key(|e| (e.at, e.end));
    }
    if errors.is_empty() { Ok(r.program) } else { Err(errors) }
}

/// The deepest a script's syntax tree may go, every node counted. The passes after the parse recurse through it, and
/// a program much deeper than this would not load (its IR nests past what the runtime reads).
pub const DEPTH_MOST: u32 = 256;

fn too_deep(pos: &Positions, at: u32, end: u32) -> CompileError {
    let message = format!("The code is nested more than {DEPTH_MOST} deep.");
    CompileError { file: String::new(), at: pos.utf16(at), end: pos.utf16(end), message }
}

/// The first node deeper than `DEPTH_MOST`, its span. The walk goes no deeper than that through the kinds a tree
/// nests by: an expression, a statement, a type, a pattern.
struct Depth {
    depth: u32,
    past: Option<(u32, u32)>,
}

impl Depth {
    /// Whether the walk stops here, the node at `span` past the bound.
    fn stop(&mut self, span: oxc_span::Span) -> bool {
        if self.past.is_some() {
            return true;
        }
        if self.depth >= DEPTH_MOST {
            self.past = Some((span.start, span.end));
            return true;
        }
        false
    }
}

impl<'a> Visit<'a> for Depth {
    fn enter_node(&mut self, _: AstKind<'a>) {
        self.depth += 1;
    }

    fn leave_node(&mut self, _: AstKind<'a>) {
        self.depth -= 1;
    }

    fn visit_expression(&mut self, it: &Expression<'a>) {
        if !self.stop(it.span()) {
            oxc_ast_visit::walk::walk_expression(self, it);
        }
    }

    fn visit_statement(&mut self, it: &Statement<'a>) {
        if !self.stop(it.span()) {
            oxc_ast_visit::walk::walk_statement(self, it);
        }
    }

    fn visit_ts_type(&mut self, it: &TSType<'a>) {
        if !self.stop(it.span()) {
            oxc_ast_visit::walk::walk_ts_type(self, it);
        }
    }

    fn visit_ts_type_name(&mut self, it: &TSTypeName<'a>) {
        if !self.stop(it.span()) {
            oxc_ast_visit::walk::walk_ts_type_name(self, it);
        }
    }

    fn visit_assignment_target(&mut self, it: &AssignmentTarget<'a>) {
        if !self.stop(it.span()) {
            oxc_ast_visit::walk::walk_assignment_target(self, it);
        }
    }

    fn visit_binding_pattern(&mut self, it: &BindingPattern<'a>) {
        if !self.stop(it.span()) {
            oxc_ast_visit::walk::walk_binding_pattern(self, it);
        }
    }
}

/// Whether TypeScript's parser leaves oxc's error to its checker: a reserved word of strict code, not of TypeScript's.
fn checker(src: &str, d: &oxc_diagnostics::OxcDiagnostic) -> bool {
    CHECKERS.iter().any(|c| d.message.contains(c))
        && !d.labels.iter().any(|l| RESERVED.contains(&word_at(src, l.offset() as usize)))
}

/// TypeScript's reserved words, which are no name of a binding.
const RESERVED: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
];

/// What TypeScript's parser refuses and oxc's does not: `010` and `08`, a decimal with leading zeros; `x as T = 1`, a
/// type assertion assigned to without parentheses; `a?.#b`, a private name in an optional chain; `import {a as null}`,
/// a reserved word as an imported name; a function declared without a name, but for `export default`'s; `f<for>()`, a
/// reserved word as a type; `await in x`, `await` or `yield` as a name before a word; `for (let = 0;;)`, `let` as a name
/// at the start of a for loop's head.
struct Checks<'p> {
    src: &'p str,
    pos: &'p Positions,
    errors: Vec<CompileError>,
    /// The start of `export default`'s function, which may go without a name.
    default_fn: Option<u32>,
}

impl Checks<'_> {
    /// A for loop's head that starts with `let` as a name, not a declaration: TypeScript reads a declaration there.
    fn let_named(&mut self, span: oxc_span::Span, expression: bool) {
        if expression && word_at(self.src, span.start as usize) == "let" {
            self.error(span.start + 3, span.start + 3, "Variable declaration expected.");
        }
    }

    fn error(&mut self, at: u32, end: u32, message: &str) {
        let (at, end) = (self.pos.utf16(at), self.pos.utf16(end));
        self.errors.push(CompileError { file: String::new(), at, end, message: message.to_owned() });
    }

    /// An assignment's target `x as T` or `x satisfies T`, from `from` on, unless it is parenthesised.
    fn asserted(&mut self, t: &SimpleAssignmentTarget, from: u32) {
        if let SimpleAssignmentTarget::TSAsExpression(_)
        | SimpleAssignmentTarget::TSSatisfiesExpression(_)
        | SimpleAssignmentTarget::TSTypeAssertion(_) = t
        {
            let span = t.span();
            if parens(self.src, from as usize, span.start as usize, span.end as usize).is_none() {
                self.error(span.end, span.end, "';' expected.");
            }
        }
    }
}

impl<'a> Visit<'a> for Checks<'_> {
    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        if let Some(t) = a.left.as_simple_assignment_target() {
            self.asserted(t, a.span.start);
        }
        oxc_ast_visit::walk::walk_assignment_expression(self, a);
    }

    fn visit_update_expression(&mut self, u: &UpdateExpression<'a>) {
        if !u.prefix {
            self.asserted(&u.argument, u.span.start);
        }
        oxc_ast_visit::walk::walk_update_expression(self, u);
    }

    fn visit_export_default_declaration(&mut self, e: &ExportDefaultDeclaration<'a>) {
        if let ExportDefaultDeclarationKind::FunctionDeclaration(f) = &e.declaration {
            self.default_fn = Some(f.span.start);
        }
        oxc_ast_visit::walk::walk_export_default_declaration(self, e);
    }

    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        let declared = matches!(f.r#type, FunctionType::FunctionDeclaration | FunctionType::TSDeclareFunction);
        if declared && f.id.is_none() && self.default_fn != Some(f.span.start) {
            self.error(f.span.start, f.span.start, "Identifier expected.");
        }
        oxc_ast_visit::walk::walk_function(self, f, flags);
    }

    fn visit_ts_type_reference(&mut self, t: &TSTypeReference<'a>) {
        if let TSTypeName::IdentifierReference(id) = &t.type_name
            && RESERVED.contains(&id.name.as_str())
        {
            self.error(id.span.start, id.span.end, "Type expected.");
        }
        oxc_ast_visit::walk::walk_ts_type_reference(self, t);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        // `await` and `yield` before a word or a literal on their line are an expression of their own to TypeScript.
        if matches!(id.name.as_str(), "await" | "yield") {
            let gap = &self.src[id.span.end as usize..skip_trivia(self.src, id.span.end as usize)];
            let next = self.src[id.span.end as usize + gap.len()..].chars().next();
            let word = next.is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '"' | '\'' | '`' | '\\'));
            if word && !gap.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
                self.error(id.span.end, id.span.end, "Expression expected.");
            }
        }
    }

    fn visit_for_statement(&mut self, f: &ForStatement<'a>) {
        if let Some(init) = &f.init {
            self.let_named(init.span(), !matches!(init, ForStatementInit::VariableDeclaration(_)));
        }
        oxc_ast_visit::walk::walk_for_statement(self, f);
    }

    fn visit_for_in_statement(&mut self, f: &ForInStatement<'a>) {
        self.let_named(f.left.span(), !matches!(f.left, ForStatementLeft::VariableDeclaration(_)));
        oxc_ast_visit::walk::walk_for_in_statement(self, f);
    }

    fn visit_for_of_statement(&mut self, f: &ForOfStatement<'a>) {
        self.let_named(f.left.span(), !matches!(f.left, ForStatementLeft::VariableDeclaration(_)));
        oxc_ast_visit::walk::walk_for_of_statement(self, f);
    }

    fn visit_import_specifier(&mut self, s: &ImportSpecifier<'a>) {
        if RESERVED.contains(&s.local.name.as_str()) {
            self.error(s.local.span.start, s.local.span.end, "Identifier expected.");
        }
    }

    fn visit_private_field_expression(&mut self, p: &PrivateFieldExpression<'a>) {
        if p.optional {
            self.error(p.field.span.start, p.field.span.end, "An optional chain cannot contain private identifiers.");
        }
        oxc_ast_visit::walk::walk_private_field_expression(self, p);
    }

    fn visit_numeric_literal(&mut self, n: &NumericLiteral<'a>) {
        let raw = &self.src[n.span.start as usize..n.span.end as usize];
        let b = raw.as_bytes();
        if b.len() > 1 && b[0] == b'0' && b[1].is_ascii_digit() {
            let digits = raw.bytes().take_while(u8::is_ascii_digit).count();
            let message = if raw[..digits].bytes().all(|c| c < b'8') && digits == raw.len() {
                format!("Octal literals are not allowed. Use the syntax '0o{}'.", &raw[1..])
            } else {
                "Decimals with leading zeros are not allowed.".to_owned()
            };
            self.error(n.span.start, n.span.start + digits as u32, &message);
        }
    }
}
