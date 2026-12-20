//! A script written against an earlier version of the bot API, rewritten for the current one. Each change to the API
//! that an old script would mean something else under, or not compile under, is a migration: a rewrite of the source's
//! spans, as oxc parses it, that keeps its formatting and comments and what it does. The API's version is how many
//! there are; a script records the version it was written against, and is brought up to date by those after it, in
//! order.
//!
//! A script that does not parse, or that a migration cannot rewrite with its meaning kept, is left as it is: stuck at
//! the version before that migration, and named. A migration finds nothing to change in its own output: running one
//! again changes nothing; but one that rescales numbers (`Migration::rescales`), whose output reads as its input did,
//! which a script's version alone keeps from running twice.
//!
//! `bot` is a built-in that no script declares and that is read only as `bot.name` (compiler.rs refuses the rest), so
//! a migration finds what it rewrites by its words. A file that declares `bot` or uses it otherwise is stuck, as it
//! does not compile either.

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BinaryExpression, BindingIdentifier, CallExpression, Expression, IdentifierReference, Program,
    StaticMemberExpression, TSQualifiedName, TSTypeName, UnaryOperator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxc_syntax::operator::BinaryOperator;

use crate::source::Positions;

/// A migration: what it rewrites, and how.
pub struct Migration {
    /// What it changes, as the lab says it.
    pub note: &'static str,
    /// The API's names whose change it answers, as the API's snapshot names them (web/frontend/src/lab/bots/lang/api.txt).
    pub covers: &'static [&'static str],
    /// It rescales numbers: its output reads as a script of the version before it would, so that running it again
    /// would rescale them again.
    pub rescales: bool,
    edits: fn(&Program, &mut Edits),
}

/// Every migration, in order: the one at index `i` takes a script from version `i` to `i + 1`.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        note: "bot.wallAt(…) → bot.wallsAt(…)[0]", covers: &["Bot.wallAt"], rescales: false, edits: walls_at
    },
    Migration {
        note: "bot.npcs, players, scenery, walls, groundItems → calls",
        covers: &["Bot.npcs", "Bot.players", "Bot.scenery", "Bot.walls", "Bot.groundItems"],
        rescales: false,
        edits: lookups_called,
    },
    Migration {
        note: "a CPU is about a microsecond now, 14 of the CPU before: bot.cpu's numbers × 14",
        covers: &["Bot.cpu"],
        rescales: true,
        edits: cpu_rescaled,
    },
];

/// The bot API's version: the migrations' count.
pub const API_VERSION: u32 = MIGRATIONS.len() as u32;

/// A script brought up to date.
#[derive(Debug, PartialEq, Eq)]
pub struct Migrated {
    pub text: String,
    /// Each migration that changed the text: its index in MIGRATIONS, and how many places it rewrote.
    pub changes: Vec<(u32, u32)>,
}

/// Why a script was left as it is.
#[derive(Debug, PartialEq, Eq)]
pub struct Stuck {
    /// The version it stays at: the migration that could not rewrite it is MIGRATIONS[version].
    pub version: u32,
    /// Where, in UTF-16 code units of the text at that version.
    pub at: u32,
    pub end: u32,
    pub message: String,
}

/// `text`, written against version `from`, rewritten for API_VERSION; or why it cannot be.
pub fn migrate(text: &str, from: u32) -> Result<Migrated, Stuck> {
    if from > API_VERSION {
        return Err(Stuck { version: from, at: 0, end: 0, message: "Written for a later API".to_owned() });
    }
    let mut text = text.to_owned();
    let mut changes = Vec::new();
    for (v, m) in MIGRATIONS.iter().enumerate().skip(from as usize) {
        let v = v as u32;
        let (next, n) = apply(m, &text, v)?;
        if n > 0 {
            changes.push((v, n));
            text = next;
        }
    }
    Ok(Migrated { text, changes })
}

/// One migration over `text`, at version `v`: the text it makes, and how many places it rewrote.
pub fn apply(m: &Migration, text: &str, v: u32) -> Result<(String, u32), Stuck> {
    let pos = Positions::new(text);
    let stuck =
        |at: u32, end: u32, message: String| Stuck { version: v, at: pos.utf16(at), end: pos.utf16(end), message };
    let alloc = Allocator::default();
    let program = match crate::syntax::parse(&alloc, text, &pos) {
        Ok(p) => p,
        Err(es) => {
            let e = &es[0];
            return Err(Stuck { version: v, at: e.at, end: e.end, message: format!("Does not parse: {}", e.message) });
        }
    };
    let mut uses = BotUses::default();
    uses.visit_program(&program);
    if let Some((at, end, why)) = uses.stuck {
        return Err(stuck(at, end, why.to_owned()));
    }
    let mut edits = Edits::default();
    (m.edits)(&program, &mut edits);
    if let Some((at, end, why)) = edits.stuck {
        return Err(stuck(at, end, why));
    }
    let n = edits.places;
    let mut list = edits.list;
    list.sort_by_key(|e| (e.at, e.end));
    let mut out = String::with_capacity(text.len() + list.iter().map(|e| e.with.len()).sum::<usize>());
    let mut done = 0;
    for e in &list {
        assert!(e.at >= done, "{}: edits overlap at {}", m.note, e.at);
        out.push_str(&text[done as usize..e.at as usize]);
        out.push_str(&e.with);
        done = e.end;
    }
    out.push_str(&text[done as usize..]);
    if n > 0 && crate::syntax::parse(&Allocator::default(), &out, &Positions::new(&out)).is_err() {
        let first = list.first().map_or(0, |e| e.at);
        return Err(stuck(first, first, "Cannot be rewritten here".to_owned()));
    }
    Ok((out, n))
}

/// A migration's rewrites, in byte offsets of the text it read.
#[derive(Default)]
pub struct Edits {
    list: Vec<Edit>,
    /// How many places of the script it rewrote: a place may take more than one edit.
    places: u32,
    /// The first place it could not rewrite with its meaning kept.
    stuck: Option<(u32, u32, String)>,
}

struct Edit {
    at: u32,
    end: u32,
    with: String,
}

impl Edits {
    /// A place rewritten: `with` for each span's text.
    fn place(&mut self, edits: impl IntoIterator<Item = (u32, u32, String)>) {
        self.places += 1;
        self.list.extend(edits.into_iter().map(|(at, end, with)| Edit { at, end, with }));
    }

    fn stuck(&mut self, at: u32, end: u32, why: String) {
        self.stuck.get_or_insert((at, end, why));
    }
}

/// `bot`, wherever it is not read as `bot.name`: a script that does not compile, which no migration reads further.
#[derive(Default)]
struct BotUses {
    /// The starts of the `bot`s read as `bot.name`.
    named: Vec<u32>,
    stuck: Option<(u32, u32, &'static str)>,
}

impl<'a> Visit<'a> for BotUses {
    fn visit_static_member_expression(&mut self, s: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(id) = &s.object {
            self.named.push(id.span.start);
        }
        walk::walk_static_member_expression(self, s);
    }

    fn visit_ts_qualified_name(&mut self, q: &TSQualifiedName<'a>) {
        if let TSTypeName::IdentifierReference(id) = &q.left {
            self.named.push(id.span.start);
        }
        walk::walk_ts_qualified_name(self, q);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if id.name == "bot" && !self.named.contains(&id.span.start) {
            self.stuck.get_or_insert((id.span.start, id.span.end, "`bot` used other than as bot.name"));
        }
    }

    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        if id.name == "bot" {
            self.stuck.get_or_insert((id.span.start, id.span.end, "`bot` declared"));
        }
    }
}

/// Whether `e` is `bot`.
fn is_bot(e: &Expression) -> bool {
    matches!(e, Expression::Identifier(id) if id.name == "bot")
}

/// Each `bot.name` where `name` is one of `names`, passed to `found`; `typeof bot.name`, which no migration rewrites,
/// stuck.
struct BotMembers<'e, F: FnMut(&mut Edits, Member)> {
    names: &'static [&'static str],
    edits: &'e mut Edits,
    found: F,
    /// The starts of the `bot.name`s that are called, with their calls' ends.
    called: Vec<(u32, u32)>,
}

/// A `bot.name` one of a migration's names.
struct Member {
    /// The span of `bot.name`.
    at: u32,
    end: u32,
    /// The property's span.
    name_at: u32,
    name_end: u32,
    /// The end of its call, when it is called.
    call_end: Option<u32>,
}

impl<'a, F: FnMut(&mut Edits, Member)> Visit<'a> for BotMembers<'_, F> {
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        if let Expression::StaticMemberExpression(s) = &c.callee
            && is_bot(&s.object)
        {
            self.called.push((s.span.start, c.span.end));
        }
        walk::walk_call_expression(self, c);
    }

    fn visit_static_member_expression(&mut self, s: &StaticMemberExpression<'a>) {
        if is_bot(&s.object) && self.names.contains(&s.property.name.as_str()) {
            let call_end = self.called.iter().find(|(at, _)| *at == s.span.start).map(|(_, end)| *end);
            let m = Member {
                at: s.span.start,
                end: s.span.end,
                name_at: s.property.span.start,
                name_end: s.property.span.end,
                call_end,
            };
            (self.found)(self.edits, m);
        }
        walk::walk_static_member_expression(self, s);
    }

    fn visit_ts_qualified_name(&mut self, q: &TSQualifiedName<'a>) {
        if let TSTypeName::IdentifierReference(id) = &q.left
            && id.name == "bot"
            && self.names.contains(&q.right.name.as_str())
        {
            self.edits.stuck(q.span.start, q.span.end, format!("typeof bot.{}", q.right.name));
        }
        walk::walk_ts_qualified_name(self, q);
    }
}

fn bot_members(
    program: &Program,
    edits: &mut Edits,
    names: &'static [&'static str],
    found: impl FnMut(&mut Edits, Member),
) {
    BotMembers { names, edits, found, called: Vec::new() }.visit_program(program);
}

/// 1: `bot.wallAt(x, y, defs)`, the first wall at a tile, is `bot.wallsAt(x, y, defs)[0]`.
fn walls_at(program: &Program, edits: &mut Edits) {
    bot_members(program, edits, &["wallAt"], |edits, m| match m.call_end {
        Some(end) => edits.place([(m.name_at, m.name_end, "wallsAt".to_owned()), (end, end, "[0]".to_owned())]),
        None => edits.stuck(m.at, m.end, "bot.wallAt not called".to_owned()),
    });
}

/// 2: bot's lists of what it sees, `bot.npcs`, are calls, `bot.npcs()`. One called already is of this version.
fn lookups_called(program: &Program, edits: &mut Edits) {
    bot_members(program, edits, &["npcs", "players", "scenery", "walls", "groundItems"], |edits, m| {
        if m.call_end.is_none() {
            edits.place([(m.end, m.end, "()".to_owned())]);
        }
    });
}

/// What a CPU of the version before `cpu_rescaled` is now.
const CPU_SCALE: u32 = 14;

/// 3: a CPU is about a microsecond of the reference machine, where it was some 14. `bot.cpu.remaining(n)` asks for
/// `n` × 14: a number written as one, anything else times 14. `bot.cpu.used()` compared with a number written as one
/// is compared with it × 14; anything else is `(bot.cpu.used() / 14)`, the CPU as it was.
fn cpu_rescaled(program: &Program, edits: &mut Edits) {
    let src = program.source_text;
    let mut found: Vec<Found> = Vec::new();
    Finder { found: &mut found }.visit_program(program);
    let scale = |edits: &mut Edits, (at, end): (u32, u32)| match times(&src[at as usize..end as usize], CPU_SCALE) {
        Some(t) => edits.place([(at, end, t)]),
        None => edits.stuck(at, end, "A number the migration cannot multiply".to_owned()),
    };
    // The `bot.cpu.used()` calls rewritten through what they are compared with, each found before its call.
    let mut compared = Vec::new();
    for f in found {
        match f {
            Found::Compared { call, number } => {
                compared.push(call);
                scale(edits, number);
            }
            Found::Remaining { number: Some(n), .. } => scale(edits, n),
            Found::Remaining { number: None, arg: Some((at, end)), .. } => {
                edits.place([(at, at, "(".to_owned()), (end, end, format!(") * {CPU_SCALE}"))])
            }
            Found::Remaining { number: None, arg: None, at, end } => {
                edits.stuck(at, end, "bot.cpu.remaining without a number".to_owned())
            }
            Found::Used { at, end } => {
                if !compared.contains(&at) {
                    edits.place([(at, at, "(".to_owned()), (end, end, format!(" / {CPU_SCALE})"))]);
                }
            }
        }
    }
}

/// `e` without the parentheses round it.
fn bare<'a, 'b>(mut e: &'b Expression<'a>) -> &'b Expression<'a> {
    while let Expression::ParenthesizedExpression(p) = e {
        e = &p.expression;
    }
    e
}

/// Which of `bot.cpu`'s methods `c` calls.
fn cpu_call(c: &CallExpression) -> Option<&'static str> {
    let Expression::StaticMemberExpression(m) = &c.callee else { return None };
    let Expression::StaticMemberExpression(cpu) = &m.object else { return None };
    if !is_bot(&cpu.object) || cpu.property.name != "cpu" {
        return None;
    }
    match m.property.name.as_str() {
        "remaining" => Some("remaining"),
        "used" => Some("used"),
        _ => None,
    }
}

/// The span of a number written as one, `n` or `-n`, in `e`: its digits'.
fn written_number(e: &Expression) -> Option<(u32, u32)> {
    match bare(e) {
        Expression::NumericLiteral(n) => Some((n.span.start, n.span.end)),
        Expression::UnaryExpression(u)
            if matches!(u.operator, UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus) =>
        {
            match bare(&u.argument) {
                Expression::NumericLiteral(n) => Some((n.span.start, n.span.end)),
                _ => None,
            }
        }
        _ => None,
    }
}

enum Found {
    /// `bot.cpu.used()` at `call` compared with a number written as one, its digits at `number`.
    Compared {
        call: u32,
        number: (u32, u32),
    },
    /// `bot.cpu.remaining(arg)`: the number it is written as, else its argument's span.
    Remaining {
        at: u32,
        end: u32,
        number: Option<(u32, u32)>,
        arg: Option<(u32, u32)>,
    },
    Used {
        at: u32,
        end: u32,
    },
}

/// The uses of `bot.cpu`, each comparison before the calls in it.
struct Finder<'f> {
    found: &'f mut Vec<Found>,
}

impl<'a> Visit<'a> for Finder<'_> {
    fn visit_binary_expression(&mut self, b: &BinaryExpression<'a>) {
        let compares = matches!(
            b.operator,
            BinaryOperator::LessThan
                | BinaryOperator::LessEqualThan
                | BinaryOperator::GreaterThan
                | BinaryOperator::GreaterEqualThan
                | BinaryOperator::Equality
                | BinaryOperator::Inequality
                | BinaryOperator::StrictEquality
                | BinaryOperator::StrictInequality
        );
        let used = |e: &Expression| match bare(e) {
            Expression::CallExpression(c) if cpu_call(c) == Some("used") => Some(c.span.start),
            _ => None,
        };
        if compares {
            let pair = match (used(&b.left), written_number(&b.right), used(&b.right), written_number(&b.left)) {
                (Some(call), Some(number), _, _) | (_, _, Some(call), Some(number)) => Some((call, number)),
                _ => None,
            };
            if let Some((call, number)) = pair {
                self.found.push(Found::Compared { call, number });
            }
        }
        walk::walk_binary_expression(self, b);
    }

    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        match cpu_call(c) {
            Some("remaining") => {
                let arg = c.arguments.first().and_then(|a| a.as_expression());
                self.found.push(Found::Remaining {
                    at: c.span.start,
                    end: c.span.end,
                    number: arg.and_then(written_number),
                    arg: arg.map(|a| (a.span().start, a.span().end)),
                });
            }
            Some(_) => self.found.push(Found::Used { at: c.span.start, end: c.span.end }),
            None => {}
        }
        walk::walk_call_expression(self, c);
    }
}

/// A number as a script writes it, times `k`, written as a script would: exactly, in decimal.
fn times(raw: &str, k: u32) -> Option<String> {
    let raw: String = raw.chars().filter(|&c| c != '_').collect();
    let lower = raw.to_ascii_lowercase();
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(d) = lower.strip_prefix(prefix) {
            return u128::from_str_radix(d, radix).ok()?.checked_mul(k as u128).map(|n| n.to_string());
        }
    }
    let (mantissa, exp) = match lower.split_once('e') {
        Some((m, e)) => (m, e.parse::<i64>().ok()?),
        None => (lower.as_str(), 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if !int.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) || int.len() + frac.len() == 0 {
        return None;
    }
    // The number is `digits` × 10^-`scale`.
    let mut digits: Vec<u32> = int.chars().chain(frac.chars()).map(|c| c.to_digit(10).expect("a digit")).collect();
    let scale = frac.len() as i64 - exp;
    let mut carry = 0;
    for d in digits.iter_mut().rev() {
        let x = *d * k + carry;
        *d = x % 10;
        carry = x / 10;
    }
    while carry > 0 {
        digits.insert(0, carry % 10);
        carry /= 10;
    }
    let text: String = digits.iter().map(|d| char::from_digit(*d, 10).expect("a digit")).collect();
    let text = text.trim_start_matches('0');
    if text.is_empty() {
        return Some("0".to_owned());
    }
    if scale <= 0 {
        let zeros = (-scale) as usize;
        return Some(if text.len() + zeros <= 21 {
            format!("{text}{}", "0".repeat(zeros))
        } else {
            format!("{text}e{zeros}")
        });
    }
    let scale = scale as usize;
    let padded =
        if text.len() <= scale { format!("{}{text}", "0".repeat(scale + 1 - text.len())) } else { text.to_owned() };
    let (i, f) = padded.split_at(padded.len() - scale);
    let f = f.trim_end_matches('0');
    Some(if f.is_empty() { i.to_owned() } else { format!("{i}.{f}") })
}

#[cfg(test)]
mod tests {
    use super::times;

    #[test]
    fn a_number_written_times_k_is_exact() {
        for (raw, want) in [
            ("12", "168"),
            ("0.03", "0.42"),
            ("9.6", "134.4"),
            ("0.5", "7"),
            (".25", "3.5"),
            ("1e3", "14000"),
            ("1.5e-2", "0.21"),
            ("1_000", "14000"),
            ("0x10", "224"),
            ("0", "0"),
            ("0.0001", "0.0014"),
        ] {
            assert_eq!(times(raw, 14).as_deref(), Some(want), "{raw}");
        }
    }
}
