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

use std::collections::{HashMap, HashSet};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BinaryExpression, BindingIdentifier, CallExpression, ComputedMemberExpression, Expression, ExpressionStatement,
    IdentifierReference, ImportDeclarationSpecifier, Program, Statement, StaticMemberExpression, TSQualifiedName,
    TSTypeName, TSTypeReference, UnaryOperator,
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
    Migration {
        note: "memory is objects: bot.memory[k], bot.worldMemory, bot.userMemory, bot.botMemory(name)",
        covers: &[
            "Bot.memory",
            "interface BotMemory",
            "BotMemory.clear",
            "BotMemory.delete",
            "BotMemory.get",
            "BotMemory.has",
            "BotMemory.keys",
            "BotMemory.set",
            "BotMemory.size",
            "Memory.of",
            "Memory.user",
            "Memory.world",
            "interface MemoryReads",
            "MemoryReads.get",
            "MemoryReads.has",
            "MemoryReads.keys",
            "MemoryReads.size",
            "interface WorldMemory",
            "WorldMemory.clear",
            "WorldMemory.compareAndSet",
            "WorldMemory.delete",
            "WorldMemory.getAndAdd",
            "WorldMemory.getAndIncrement",
            "WorldMemory.getAndSet",
            "WorldMemory.incrementAndGet",
            "WorldMemory.set",
            "WorldMemory.setIfAbsent",
            "interface UserMemory",
            "UserMemory.keys",
            "type PeerMemory",
            "memory",
        ],
        rescales: false,
        edits: memory_objects,
    },
    Migration {
        note: "a CPU is a unit, about a nanosecond: bot.cpu's numbers × 1,000",
        covers: &["Bot.cpu"],
        rescales: true,
        edits: cpu_in_units,
    },
    Migration {
        note: "a bucket holds 1,000,000 CPU, where it held 336,000: bot.cpu's numbers × 1,000,000 / 336,000, rounded up",
        covers: &["Bot.cpu"],
        rescales: true,
        edits: cpu_per_bucket,
    },
    Migration {
        note: "banking is bot.ensureLoadout(loadout): packed(items) → bot.count(items, {worn: false}), openBank(…) → \
               bot.openBank(…); a route step's arrives is gone",
        covers: &[
            "RouteStepOf.arrives",
            "type OneOrMany",
            "library.bagFromBank",
            "library.bankDeposit",
            "library.bankWithdraw",
            "library.have",
            "library.openBank",
            "library.packed",
        ],
        rescales: false,
        edits: library_banking,
    },
    Migration {
        note: "the library's haveCoins is gone: buyOne gets the coins it needs",
        covers: &["library.haveCoins"],
        rescales: false,
        edits: library_coins,
    },
    Migration {
        note: "openShop(…) → bot.openShop(…), walkTo(…) → bot.walkTo(…)",
        covers: &["library.openShop", "library.walkTo"],
        rescales: false,
        edits: library_trips,
    },
    Migration {
        note: "bot.botMemory(name) is gone: bots share through bot.worldMemory",
        covers: &["Bot.botMemory"],
        rescales: false,
        edits: bot_memory_gone,
    },
    Migration {
        note: "buyOne(items, keeper, x, y) → buyOne(items, shop): a shop of the library's Shop, or one's own",
        covers: &["library.buyOne"],
        rescales: false,
        edits: library_buy_one,
    },
    Migration {
        note: "a bank's rectangles are its areas: Bank.NAME.x0 → Bank.NAME.areas[0].x0, the one its tile is in",
        covers: &["Bank.x0", "Bank.x1", "Bank.y0", "Bank.y1"],
        rescales: false,
        edits: bank_areas,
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
const CPU_SCALE: (u32, u32) = (14, 1);

/// What a CPU of the version before `cpu_in_units` is now: a CPU is a unit.
const UNITS_SCALE: (u32, u32) = (1_000, 1);

/// What a CPU of the version before `cpu_per_bucket` is now: a bucket holds a million, where it held 336,000.
const BUCKET_SCALE: (u32, u32) = (1_000_000, 336_000);

/// 3: a CPU is about a microsecond of the reference machine, where it was some 14. `bot.cpu`'s numbers × 14, as
/// `rescale_cpu` rewrites them.
fn cpu_rescaled(program: &Program, edits: &mut Edits) {
    rescale_cpu(program, edits, CPU_SCALE);
}

/// 5: a CPU is a unit, about a nanosecond of the reference machine, where it was a thousand. `bot.cpu`'s numbers ×
/// 1,000, as `rescale_cpu` rewrites them.
fn cpu_in_units(program: &Program, edits: &mut Edits) {
    rescale_cpu(program, edits, UNITS_SCALE);
}

/// 6: a bucket holds 1,000,000 CPU, where it held 336,000, and every price is as much more. `bot.cpu`'s numbers ×
/// 1,000,000 / 336,000, a number written as one rounded up to a whole one, as `rescale_cpu` rewrites them.
fn cpu_per_bucket(program: &Program, edits: &mut Edits) {
    rescale_cpu(program, edits, BUCKET_SCALE);
}

/// The library's banking steps that a loadout (`bot.ensureLoadout`) replaced, which no rewrite means the same by: a
/// script that imports one is stuck.
const RETIRED: &[&str] = &["bagFromBank", "bankDeposit", "bankWithdraw", "have"];

/// 7: banking is a loadout's (`bot.ensureLoadout`). `packed(items)`, the unworn count, is `bot.count(items, {worn:
/// false})`, and `openBank(…)` is `bot.openBank(…)`, which goes to the nearest bank, the banker's where one is in view;
/// their imports go. A script that imports one of `RETIRED`, or reads a route step's `arrives`, which is gone, is stuck.
fn library_banking(program: &Program, edits: &mut Edits) {
    let src = program.source_text;
    let mut packed: Vec<&str> = Vec::new();
    let mut open: Vec<&str> = Vec::new();
    for s in &program.body {
        let Statement::ImportDeclaration(d) = s else { continue };
        if d.source.value != crate::modules::LIBRARY {
            continue;
        }
        let Some(specs) = &d.specifiers else { continue };
        let mut gone = Vec::new();
        for (i, sp) in specs.iter().enumerate() {
            let ImportDeclarationSpecifier::ImportSpecifier(sp) = sp else { continue };
            let name = sp.imported.name();
            if RETIRED.contains(&name.as_str()) {
                return edits.stuck(
                    sp.span.start,
                    sp.span.end,
                    format!("{name}: banking is bot.ensureLoadout(loadout) now"),
                );
            }
            if name == "openBank" {
                open.push(sp.local.name.as_str());
                gone.push(i);
            }
            if name == "packed" {
                packed.push(sp.local.name.as_str());
                gone.push(i);
            }
        }
        drop_specifiers(src, d, &gone, edits);
    }
    LibraryCalls { packed: &packed, open: &open, edits }.visit_program(program);
}

/// Takes the specifiers at `gone` out of import `d`, and the whole import with its line's end when it is all of them.
fn drop_specifiers(src: &str, d: &oxc_ast::ast::ImportDeclaration, gone: &[usize], edits: &mut Edits) {
    let Some(specs) = &d.specifiers else { return };
    if gone.is_empty() {
        return;
    }
    if gone.len() == specs.len() {
        let end = if src[d.span.end as usize..].starts_with('\n') { d.span.end + 1 } else { d.span.end };
        edits.place([(d.span.start, end, String::new())]);
        return;
    }
    // Each from its start to the next one's, or the last from the end of the one before it.
    for &i in gone {
        let span = specs[i].span();
        let (at, end) = match specs.get(i + 1) {
            Some(next) if !gone.contains(&(i + 1)) => (span.start, next.span().start),
            Some(_) => (span.start, specs[i + 1].span().start),
            None => (specs[i - 1].span().end, span.end),
        };
        edits.place([(at, end, String::new())]);
    }
}

/// The library's functions that are the bot's own now, by the bot's names.
const BOT_OWN: &[(&str, &str)] = &[("openShop", "bot.openShop"), ("walkTo", "bot.walkTo")];

/// 9: the library's `openShop` and `walkTo` are `bot.openShop` and `bot.walkTo`, which take the same arguments and
/// do the same: their imports go and their calls are the bot's. One read other than called is stuck.
fn library_trips(program: &Program, edits: &mut Edits) {
    let src = program.source_text;
    let mut own: Vec<(&str, &str)> = Vec::new();
    for s in &program.body {
        let Statement::ImportDeclaration(d) = s else { continue };
        if d.source.value != crate::modules::LIBRARY {
            continue;
        }
        let mut gone = Vec::new();
        for (i, sp) in d.specifiers.iter().flatten().enumerate() {
            let ImportDeclarationSpecifier::ImportSpecifier(sp) = sp else { continue };
            if let Some(&(_, to)) = BOT_OWN.iter().find(|(from, _)| sp.imported.name() == *from) {
                own.push((sp.local.name.as_str(), to));
                gone.push(i);
            }
        }
        drop_specifiers(src, d, &gone, edits);
    }
    BotOwnCalls { own: &own, edits }.visit_program(program);
}

/// The calls of the library's functions that are the bot's own, by the names they are imported as.
struct BotOwnCalls<'n, 'e> {
    own: &'n [(&'n str, &'n str)],
    edits: &'e mut Edits,
}

impl<'a> Visit<'a> for BotOwnCalls<'_, '_> {
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        if let Expression::Identifier(id) = &c.callee
            && let Some(&(_, to)) = self.own.iter().find(|(local, _)| id.name == *local)
        {
            self.edits.place([(id.span.start, id.span.end, to.to_owned())]);
            for arg in &c.arguments {
                self.visit_argument(arg);
            }
            return;
        }
        walk::walk_call_expression(self, c);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if let Some(&(local, _)) = self.own.iter().find(|(local, _)| id.name == *local) {
            self.edits.stuck(id.span.start, id.span.end, format!("{local} not called"));
        }
    }
}

/// 8: the library's `haveCoins`, which fought goblins for coins, is its `buyOne`'s alone: a script that imports it is
/// stuck.
fn library_coins(program: &Program, edits: &mut Edits) {
    for s in &program.body {
        let Statement::ImportDeclaration(d) = s else { continue };
        if d.source.value != crate::modules::LIBRARY {
            continue;
        }
        for sp in d.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(sp) = sp else { continue };
            if sp.imported.name() == "haveCoins" {
                return edits.stuck(sp.span.start, sp.span.end, "haveCoins is gone: buyOne gets its coins".to_owned());
            }
        }
    }
}

/// 10: `bot.botMemory(name)`, another running bot's `bot.memory`, is gone: what bots share is `bot.worldMemory`, which no
/// rewrite of one bot's memory into can keep the meaning of.
fn bot_memory_gone(program: &Program, edits: &mut Edits) {
    bot_members(program, edits, &["botMemory"], |edits, m| {
        edits.stuck(m.at, m.end, "bot.botMemory is gone: share through bot.worldMemory".to_owned())
    });
}

/// 11: the library's `buyOne` takes a shop, its keepers, tile and the camp whose coins pay for it, where it took a keeper
/// and a tile and fought any goblin in view for its coins: a call of the four arguments is stuck, as no shop's camp keeps
/// what it did.
fn library_buy_one(program: &Program, edits: &mut Edits) {
    let mut names: Vec<&str> = Vec::new();
    for s in &program.body {
        let Statement::ImportDeclaration(d) = s else { continue };
        if d.source.value != crate::modules::LIBRARY {
            continue;
        }
        for sp in d.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(sp) = sp else { continue };
            if sp.imported.name() == "buyOne" {
                names.push(sp.local.name.as_str());
            }
        }
    }
    if !names.is_empty() {
        BuyOneCalls { names: &names, edits }.visit_program(program);
    }
}

/// The calls of `buyOne` with a keeper and a tile, by the names it is imported as.
struct BuyOneCalls<'n, 'e> {
    names: &'n [&'n str],
    edits: &'e mut Edits,
}

impl<'a> Visit<'a> for BuyOneCalls<'_, '_> {
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        if let Expression::Identifier(id) = &c.callee
            && self.names.contains(&id.name.as_str())
            && c.arguments.len() == 4
        {
            let why = "buyOne takes a shop: buyOne(items, Shop.GERRANT)".to_owned();
            return self.edits.stuck(c.span.start, c.span.end, why);
        }
        walk::walk_call_expression(self, c);
    }
}

/// 12: a bank holds each of the server's rectangles of it (`areas`, the one its tile is in first), where it held that
/// one alone (`x0`, `y0`, `x1`, `y1`): a read of one of a bank the library's `Bank` names (`Bank.ZANARIS.x0`) reads its
/// first area's. A bank read otherwise (a variable of type `Bank`) is not known for one here; it no longer compiles.
fn bank_areas(program: &Program, edits: &mut Edits) {
    let mut names: Vec<&str> = Vec::new();
    for s in &program.body {
        let Statement::ImportDeclaration(d) = s else { continue };
        if d.source.value != crate::modules::LIBRARY {
            continue;
        }
        for sp in d.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(sp) = sp else { continue };
            if sp.imported.name() == "Bank" {
                names.push(sp.local.name.as_str());
            }
        }
    }
    if !names.is_empty() {
        BankCorners { names: &names, edits }.visit_program(program);
    }
}

/// The reads of a corner of a bank the library's `Bank` names, by the names `Bank` is imported as.
struct BankCorners<'n, 'e> {
    names: &'n [&'n str],
    edits: &'e mut Edits,
}

impl<'a> Visit<'a> for BankCorners<'_, '_> {
    fn visit_static_member_expression(&mut self, s: &StaticMemberExpression<'a>) {
        if ["x0", "y0", "x1", "y1"].contains(&s.property.name.as_str())
            && let Expression::StaticMemberExpression(bank) = &s.object
            && let Expression::Identifier(id) = &bank.object
            && self.names.contains(&id.name.as_str())
        {
            let at = s.property.span.start;
            self.edits.place([(at, at, "areas[0].".to_owned())]);
            return;
        }
        walk::walk_static_member_expression(self, s);
    }
}

/// The calls of `packed` and `openBank`, by the names they are imported as, and the reads of `arrives`.
struct LibraryCalls<'n, 'e> {
    packed: &'n [&'n str],
    open: &'n [&'n str],
    edits: &'e mut Edits,
}

impl<'a> Visit<'a> for LibraryCalls<'_, '_> {
    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        if let Expression::Identifier(id) = &c.callee
            && self.open.contains(&id.name.as_str())
        {
            self.edits.place([(id.span.start, id.span.end, "bot.openBank".to_owned())]);
        }
        if let Expression::Identifier(id) = &c.callee
            && self.packed.contains(&id.name.as_str())
        {
            match c.arguments.as_slice() {
                [arg] if arg.as_expression().is_some() => {
                    let end = arg.span().end;
                    self.edits.place([
                        (id.span.start, id.span.end, "bot.count".to_owned()),
                        (end, end, ", {worn: false}".to_owned()),
                    ]);
                }
                _ => self.edits.stuck(c.span.start, c.span.end, "packed(…) of other than one list".to_owned()),
            }
            for arg in &c.arguments {
                self.visit_argument(arg);
            }
            return;
        }
        walk::walk_call_expression(self, c);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if self.packed.contains(&id.name.as_str()) {
            self.edits.stuck(id.span.start, id.span.end, "packed not called".to_owned());
        }
    }

    fn visit_static_member_expression(&mut self, s: &StaticMemberExpression<'a>) {
        if s.property.name == "arrives" {
            self.edits.stuck(s.span.start, s.span.end, "a route step's arrives is gone".to_owned());
        }
        walk::walk_static_member_expression(self, s);
    }
}

/// `bot.cpu`'s numbers × `k`, a fraction `num / den`. `bot.cpu.remaining(n)` asks for `n` × `k`: a number written as
/// one (rounded up to a whole one where `den` is not 1), anything else times `k`. `bot.cpu.used()` compared with a
/// number written as one is compared with it × `k`, so rounded; anything else is `(bot.cpu.used() / k)`, the CPU as
/// it was.
fn rescale_cpu(program: &Program, edits: &mut Edits, (num, den): (u32, u32)) {
    let src = program.source_text;
    let mut found: Vec<Found> = Vec::new();
    Finder { found: &mut found }.visit_program(program);
    let scaled = |raw: &str| if den == 1 { times(raw, num) } else { times_up(raw, num, den) };
    let scale = |edits: &mut Edits, (at, end): (u32, u32)| match scaled(&src[at as usize..end as usize]) {
        Some(t) => edits.place([(at, end, t)]),
        None => edits.stuck(at, end, "A number the migration cannot multiply".to_owned()),
    };
    let (times_k, over_k) = if den == 1 {
        (format!(" * {num}"), format!(" / {num}"))
    } else {
        (format!(" * {num} / {den}"), format!(" * {den} / {num}"))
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
                edits.place([(at, at, "(".to_owned()), (end, end, format!("){times_k}"))])
            }
            Found::Remaining { number: None, arg: None, at, end } => {
                edits.stuck(at, end, "bot.cpu.remaining without a number".to_owned())
            }
            Found::Used { at, end } => {
                if !compared.contains(&at) {
                    edits.place([(at, at, "(".to_owned()), (end, end, format!("{over_k})"))]);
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

/// 4: the memories are objects. `bot.memory` and world memory, `memory.world`, are a script's objects where they were
/// Maps, `bot.worldMemory`; another bot's, `memory.of(name)`, is its `bot.memory` itself, `bot.botMemory(name)`; user
/// memory, `memory.user`, is `bot.userMemory`, as it was but for `keys(prefix)`. A Map's method is the object's form:
/// `m.get(k)` is `m[k]`, `m.has(k)` `(k in m)`, `m.keys()` `Object.keys(m)`, `m.size` `Object.keys(m).length`; as a
/// statement, `m.set(k, v)` is `m[k] = v`, `m.delete(k)` `delete m[k]`, `m.clear()` a loop that deletes each key. World
/// memory's atomics, whose changes are there at once as bots run one at a time, are its reads and writes as statements:
/// `getAndIncrement(k)` is `m[k] = (m[k] ?? 0) + 1`. A method whose answer is used where the form has none, a memory kept
/// or passed whole, or `keys(prefix)`, is stuck. A script that declares `memory` has none of the old one's (it did not
/// compile).
fn memory_objects(program: &Program, edits: &mut Edits) {
    let mut declares = Declares::default();
    declares.visit_program(program);
    Memories {
        src: program.source_text,
        edits,
        own: declares.memory,
        listed: HashSet::new(),
        statements: HashSet::new(),
        done: HashSet::new(),
        handled: HashSet::new(),
        receivers: HashMap::new(),
        named: HashSet::new(),
        used: HashSet::new(),
    }
    .visit_program(program);
}

/// Whether a script declares `memory`.
#[derive(Default)]
struct Declares {
    memory: bool,
}

impl<'a> Visit<'a> for Declares {
    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        self.memory |= id.name == "memory";
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mem {
    /// `bot.memory`.
    Bot,
    /// `memory.world`, now `bot.worldMemory`.
    World,
    /// `memory.user`, now `bot.userMemory`.
    User,
    /// `memory.of(name)`, now `bot.botMemory(name)`.
    Peer,
}

impl Mem {
    /// As the version before wrote it.
    fn old(self) -> &'static str {
        match self {
            Mem::Bot => "bot.memory",
            Mem::World => "memory.world",
            Mem::User => "memory.user",
            Mem::Peer => "memory.of(…)",
        }
    }

    /// Its words now: what is written in place of `memory.world` or `memory.of`.
    fn words(self) -> &'static str {
        match self {
            Mem::Bot => "bot.memory",
            Mem::World => "bot.worldMemory",
            Mem::User => "bot.userMemory",
            Mem::Peer => "bot.botMemory",
        }
    }

    /// As a message names it now.
    fn now(self) -> &'static str {
        match self {
            Mem::Peer => "bot.botMemory(name)",
            m => m.words(),
        }
    }

    /// The Map's methods it had, rewritten.
    fn methods(self) -> &'static [&'static str] {
        match self {
            Mem::Bot => &["get", "set", "has", "delete", "keys", "clear"],
            Mem::World => &[
                "get",
                "set",
                "has",
                "delete",
                "keys",
                "clear",
                "getAndSet",
                "compareAndSet",
                "getAndIncrement",
                "incrementAndGet",
                "getAndAdd",
                "setIfAbsent",
            ],
            Mem::Peer => &["get", "has", "keys"],
            Mem::User => &[],
        }
    }
}

/// A memory read: which, the span of its words (`bot.memory`, `memory.world`, `memory.user`, or `memory.of` of
/// `memory.of(name)`), and of the whole of it, parentheses and `!` too; whether `memory.of(name)`'s name mentions
/// what this migration rewrites.
struct Recv {
    mem: Mem,
    core: (u32, u32),
    at: u32,
    end: u32,
    mentions: bool,
}

/// The memory `e` is, where it is one; `memory`'s only where the script does not declare its own.
fn receiver(e: &Expression, own: bool) -> Option<Recv> {
    let (at, end) = (e.span().start, e.span().end);
    let mut x = e;
    loop {
        match x {
            Expression::ParenthesizedExpression(p) => x = &p.expression,
            Expression::TSNonNullExpression(n) => x = &n.expression,
            _ => break,
        }
    }
    let named = |e: &Expression, name: &str| matches!(e, Expression::Identifier(id) if id.name == name);
    let recv =
        |mem, s: &StaticMemberExpression, mentions| Recv { mem, core: (s.span.start, s.span.end), at, end, mentions };
    match x {
        Expression::StaticMemberExpression(s) if !s.optional && named(&s.object, "bot") => {
            (s.property.name == "memory").then(|| recv(Mem::Bot, s, false))
        }
        Expression::StaticMemberExpression(s) if !s.optional && !own && named(&s.object, "memory") => {
            match s.property.name.as_str() {
                "world" => Some(recv(Mem::World, s, false)),
                "user" => Some(recv(Mem::User, s, false)),
                _ => None,
            }
        }
        Expression::CallExpression(c) if !c.optional && !own && c.arguments.len() == 1 => match &c.callee {
            Expression::StaticMemberExpression(s)
                if !s.optional && named(&s.object, "memory") && s.property.name == "of" =>
            {
                let name = c.arguments[0].as_expression()?;
                Some(recv(Mem::Peer, s, mentions(name)))
            }
            _ => None,
        },
        _ => None,
    }
}

/// `bot.memory`, as the object it is now.
fn bot_memory(e: &Expression) -> Option<(u32, u32)> {
    match e.without_parentheses() {
        Expression::StaticMemberExpression(s)
            if !s.optional
                && s.property.name == "memory"
                && matches!(&s.object, Expression::Identifier(id) if id.name == "bot") =>
        {
            Some((s.span.start, s.span.end))
        }
        _ => None,
    }
}

/// Whether `e`, written beside an operator, needs no parentheses: it binds as tightly as a member.
fn tight(e: &Expression) -> bool {
    matches!(
        e,
        Expression::Identifier(_)
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::ArrayExpression(_)
            | Expression::ObjectExpression(_)
            | Expression::ParenthesizedExpression(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)
            | Expression::CallExpression(_)
            | Expression::ChainExpression(_)
            | Expression::TSNonNullExpression(_)
    )
}

/// Whether `e` reads the same written twice, and holds nothing this migration rewrites: a name, or a text.
fn pure(e: &Expression) -> bool {
    match e {
        Expression::Identifier(id) => id.name != "memory",
        Expression::StringLiteral(_) | Expression::NumericLiteral(_) => true,
        Expression::TemplateLiteral(t) => {
            t.expressions.iter().all(|e| matches!(e, Expression::Identifier(id) if id.name != "memory"))
        }
        _ => false,
    }
}

/// Whether what `e` holds mentions `memory` or `bot.memory`.
#[derive(Default)]
struct Mentions {
    found: bool,
}

impl<'a> Visit<'a> for Mentions {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.found |= id.name == "memory";
    }

    fn visit_static_member_expression(&mut self, s: &StaticMemberExpression<'a>) {
        self.found |= s.property.name == "memory";
        walk::walk_static_member_expression(self, s);
    }
}

fn mentions(e: &Expression) -> bool {
    let mut m = Mentions::default();
    m.visit_expression(e);
    m.found
}

/// The rewrites of `memory_objects`. Spans are (start, end) in bytes.
struct Memories<'s, 'e> {
    src: &'s str,
    edits: &'e mut Edits,
    /// The script declares `memory`.
    own: bool,
    /// The starts of the expression statements that are items of a list of statements, where one may be two.
    listed: HashSet<u32>,
    /// The calls that are expression statements.
    statements: HashSet<(u32, u32)>,
    /// The calls rewritten as a chain of `set`s.
    done: HashSet<(u32, u32)>,
    /// The members of the methods rewritten with their calls.
    handled: HashSet<(u32, u32)>,
    /// The memories' words read by a rewritten method or `size`: whether they are rewritten where they are, else they
    /// are part of what the rewrite writes anew.
    receivers: HashMap<(u32, u32), bool>,
    /// The starts of the `memory`s read as `memory.world`, `memory.user` or `memory.of`.
    named: HashSet<u32>,
    /// The `bot.memory`s read as an object: a field, `in`, `Object.keys`.
    used: HashSet<(u32, u32)>,
}

fn span(s: oxc_span::Span) -> (u32, u32) {
    (s.start, s.end)
}

impl Memories<'_, '_> {
    fn text(&self, (at, end): (u32, u32)) -> &str {
        &self.src[at as usize..end as usize]
    }

    /// The memory written whole as it is now, parentheses and `!` kept.
    fn written(&self, r: &Recv) -> String {
        format!("{}{}{}", self.text((r.at, r.core.0)), r.mem.words(), self.text((r.core.1, r.end)))
    }

    /// Where a statement goes after another on the line of the one at `at`: on a line of its own, as indented.
    fn separator(&self, at: u32) -> String {
        let line = self.src[..at as usize].rfind('\n').map_or(0, |i| i + 1);
        let lead = &self.src[line..at as usize];
        if lead.chars().all(|c| c == ' ' || c == '\t') { format!("\n{lead}") } else { " ".to_owned() }
    }

    /// `m.set(a, x).set(b, y)`, a statement of a list: `m[a] = x; m[b] = y`, the first `set` rewritten as one alone.
    fn set_chain(&mut self, s: &ExpressionStatement, c: &CallExpression) {
        let mut calls = Vec::new();
        let mut x = c;
        let r = loop {
            let Expression::StaticMemberExpression(m) = &x.callee else { return };
            if m.optional || x.optional || m.property.name != "set" {
                return;
            }
            calls.push(x);
            if let Some(r) = receiver(&m.object, self.own) {
                break r;
            }
            let Expression::CallExpression(inner) = &m.object else { return };
            x = inner;
        };
        if calls.len() < 2 || !matches!(r.mem, Mem::Bot | Mem::World) {
            return;
        }
        calls.reverse();
        let first = span(calls[0].span);
        for c in &calls[1..] {
            self.done.insert(span(c.span));
        }
        if !self.listed.contains(&s.span.start) {
            self.edits.stuck(s.span.start, s.span.end, format!("{}.set(…).set(…) outside a block", r.mem.old()));
            return;
        }
        self.statements.insert(first);
        let (sep, words) = (self.separator(s.span.start), r.mem.words());
        for w in calls.windows(2) {
            let (before, c) = (w[0], w[1]);
            let args: Option<Vec<&Expression>> = c.arguments.iter().map(|a| a.as_expression()).collect();
            let Some([k, v]) = args.as_deref() else {
                self.edits.stuck(c.span.start, c.span.end, "Cannot be rewritten here".to_owned());
                return;
            };
            if let Expression::StaticMemberExpression(m) = &c.callee {
                self.handled.insert(span(m.span));
            }
            self.edits.place([
                (before.span.end, k.span().start, format!(";{sep}{words}[")),
                (k.span().end, v.span().start, "] = ".to_owned()),
                (v.span().end, c.span.end, String::new()),
            ]);
        }
    }

    /// `m.name(args)` on memory `r`.
    fn method(&mut self, c: &CallExpression, m: &StaticMemberExpression, r: &Recv) {
        let name = m.property.name.as_str();
        let (at, end) = span(c.span);
        if r.mem == Mem::User {
            if name == "keys" && !c.arguments.is_empty() {
                self.edits.stuck(
                    at,
                    end,
                    "memory.user.keys(prefix): filter bot.userMemory.keys() by the prefix".into(),
                );
            }
            return;
        }
        if !r.mem.methods().contains(&name) {
            return;
        }
        self.handled.insert(span(m.span));
        let old = format!("{}.{name}", r.mem.old());
        let args: Option<Vec<&Expression>> = c.arguments.iter().map(|a| a.as_expression()).collect();
        let statement = self.statements.contains(&(at, end));
        let plain = !m.optional && !c.optional && args.is_some();
        let args = args.unwrap_or_default();
        let written = self.written(r);
        let (keyed, now) = (format!("write it with {}[key]", r.mem.now()), r.mem.now());
        let words = |s: &mut Self, rewritten: bool| {
            s.receivers.insert(r.core, rewritten);
        };
        let edits: Vec<(u32, u32, String)> = match (name, args.as_slice()) {
            ("get", [k]) if m.optional && !c.optional => {
                words(self, true);
                vec![(r.end, k.span().start, "?.[".into()), (k.span().end, end, "]".into())]
            }
            _ if !plain && m.optional => {
                return self.edits.stuck(at, end, format!("{}?.{name}(…): test {now} first", r.mem.old()));
            }
            _ if !plain => return self.edits.stuck(at, end, "Cannot be rewritten here".to_owned()),
            ("get", [k]) => {
                words(self, true);
                vec![(r.end, k.span().start, "[".into()), (k.span().end, end, "]".into())]
            }
            ("has", [k]) => {
                if r.mentions {
                    return self.edits.stuck(at, end, "Cannot be rewritten here".to_owned());
                }
                words(self, false);
                let (open, close) = if tight(k) { ("(", "") } else { ("((", ")") };
                vec![(at, k.span().start, open.into()), (k.span().end, end, format!("{close} in {written})"))]
            }
            ("keys", []) => {
                words(self, true);
                vec![(r.at, r.at, "Object.keys(".into()), (r.end, end, ")".into())]
            }
            ("keys", [_]) => {
                return self.edits.stuck(at, end, format!("{old}(prefix): filter Object.keys({now}) by the prefix"));
            }
            ("set" | "getAndSet", [k, v]) if statement => {
                words(self, true);
                vec![
                    (r.end, k.span().start, "[".into()),
                    (k.span().end, v.span().start, "] = ".into()),
                    (v.span().end, end, String::new()),
                ]
            }
            ("delete", [k]) if statement => {
                words(self, true);
                vec![(at, at, "delete ".into()), (r.end, k.span().start, "[".into()), (k.span().end, end, "]".into())]
            }
            ("clear", []) if statement => {
                words(self, false);
                vec![(at, end, format!("for (const key of Object.keys({written})) delete {written}[key]"))]
            }
            ("getAndIncrement" | "incrementAndGet", [k]) if statement && pure(k) => {
                words(self, false);
                let k = self.text(span(k.span()));
                vec![(at, end, format!("{written}[{k}] = ({written}[{k}] ?? 0) + 1"))]
            }
            ("getAndAdd", [k, n]) if statement && pure(k) => {
                words(self, false);
                let k = self.text(span(k.span()));
                let (open, close) = if tight(n) { ("", "") } else { ("(", ")") };
                vec![
                    (at, n.span().start, format!("{written}[{k}] = ({written}[{k}] ?? 0) + {open}")),
                    (n.span().end, end, close.into()),
                ]
            }
            ("setIfAbsent", [k, v]) if statement && pure(k) && self.listed_call(c) => {
                words(self, false);
                let k = self.text(span(k.span()));
                vec![
                    (at, v.span().start, format!("if (!({k} in {written})) {written}[{k}] = ")),
                    (v.span().end, end, String::new()),
                ]
            }
            (
                "set" | "delete" | "clear" | "getAndSet" | "getAndIncrement" | "incrementAndGet" | "getAndAdd"
                | "setIfAbsent" | "compareAndSet",
                _,
            ) if !statement => {
                return self.edits.stuck(at, end, format!("{old}(…) answers here: {keyed}"));
            }
            _ => return self.edits.stuck(at, end, format!("{old}(…): {keyed}")),
        };
        self.edits.place(edits);
    }

    /// Whether call `c` is a statement of a list of statements.
    fn listed_call(&self, c: &CallExpression) -> bool {
        self.listed.contains(&c.span.start)
    }

    fn stuck(&mut self, (at, end): (u32, u32), why: impl Into<String>) {
        self.edits.stuck(at, end, why.into());
    }
}

impl<'a> Visit<'a> for Memories<'_, '_> {
    fn visit_statements(&mut self, it: &oxc_allocator::Vec<'a, Statement<'a>>) {
        for s in it {
            if let Statement::ExpressionStatement(e) = s {
                self.listed.insert(e.span.start);
            }
        }
        walk::walk_statements(self, it);
    }

    fn visit_expression_statement(&mut self, s: &ExpressionStatement<'a>) {
        if let Expression::CallExpression(c) = &s.expression {
            self.statements.insert(span(c.span));
            self.set_chain(s, c);
        }
        walk::walk_expression_statement(self, s);
    }

    fn visit_call_expression(&mut self, c: &CallExpression<'a>) {
        if let Expression::StaticMemberExpression(m) = &c.callee {
            if !self.done.contains(&span(c.span))
                && let Some(r) = receiver(&m.object, self.own)
            {
                self.method(c, m, &r);
            }
            if matches!(&m.object, Expression::Identifier(id) if id.name == "Object")
                && matches!(m.property.name.as_str(), "keys" | "values" | "entries")
                && let Some(b) = c.arguments.first().and_then(|a| a.as_expression()).and_then(bot_memory)
            {
                self.used.insert(b);
            }
        }
        walk::walk_call_expression(self, c);
    }

    fn visit_computed_member_expression(&mut self, c: &ComputedMemberExpression<'a>) {
        if let Some(b) = bot_memory(&c.object) {
            self.used.insert(b);
        }
        walk::walk_computed_member_expression(self, c);
    }

    fn visit_binary_expression(&mut self, b: &BinaryExpression<'a>) {
        if b.operator == BinaryOperator::In
            && let Some(m) = bot_memory(&b.right)
        {
            self.used.insert(m);
        }
        walk::walk_binary_expression(self, b);
    }

    fn visit_static_member_expression(&mut self, s: &StaticMemberExpression<'a>) {
        let at = span(s.span);
        if !self.own
            && let Expression::Identifier(id) = &s.object
            && id.name == "memory"
        {
            self.named.insert(id.span.start);
            let mem = match s.property.name.as_str() {
                "world" => Some(Mem::World),
                "user" => Some(Mem::User),
                "of" => Some(Mem::Peer),
                _ => None,
            };
            match (mem, self.receivers.get(&at)) {
                (Some(Mem::User), _) => self.edits.place([(at.0, at.1, Mem::User.words().to_owned())]),
                (Some(mem), Some(true)) => self.edits.place([(at.0, at.1, mem.words().to_owned())]),
                (Some(_), Some(false)) => {}
                (Some(mem), None) => self.stuck(at, format!("{} used whole: use {}, an object", mem.old(), mem.now())),
                (None, _) => self.stuck(at, "`memory` used other than as memory.world, memory.user, memory.of(name)"),
            }
        }
        if let Some(r) = receiver(&s.object, self.own)
            && r.mem != Mem::User
        {
            let name = s.property.name.as_str();
            if name == "size" {
                if s.optional {
                    self.stuck(at, format!("{}?.size: test {} first", r.mem.old(), r.mem.now()));
                } else {
                    self.receivers.insert(r.core, true);
                    self.edits.place([(r.at, r.at, "Object.keys(".to_owned()), (r.end, at.1, ").length".to_owned())]);
                }
            } else if r.mem.methods().contains(&name) {
                if !self.handled.contains(&at) {
                    self.stuck(at, format!("{}.{name} not called", r.mem.old()));
                }
            } else if r.mem == Mem::Bot {
                self.used.insert(r.core);
            }
        }
        if !s.optional
            && s.property.name == "memory"
            && matches!(&s.object, Expression::Identifier(id) if id.name == "bot")
            && !self.receivers.contains_key(&at)
            && !self.used.contains(&at)
        {
            self.stuck(at, "bot.memory used whole: an object now, not a Map");
        }
        walk::walk_static_member_expression(self, s);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if !self.own && id.name == "memory" && !self.named.contains(&id.span.start) {
            self.stuck(span(id.span), "`memory` used other than as memory.world, memory.user, memory.of(name)");
        }
    }

    fn visit_ts_type_reference(&mut self, t: &TSTypeReference<'a>) {
        if let TSTypeName::IdentifierReference(id) = &t.type_name
            && matches!(id.name.as_str(), "BotMemory" | "MemoryReads" | "WorldMemory" | "PeerMemory")
        {
            self.stuck(span(id.span), format!("The type {}: Memory now", id.name));
        }
        walk::walk_ts_type_reference(self, t);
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

/// `raw`, a number as a script writes it, × `num` / `den`, rounded up to a whole number; None past 2^128.
fn times_up(raw: &str, num: u32, den: u32) -> Option<String> {
    let exact = times(raw, num)?;
    if exact.contains('e') {
        return None;
    }
    let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
    let digits: u128 = format!("{int}{frac}").parse().ok()?;
    let below = (den as u128).checked_mul(10u128.checked_pow(frac.len() as u32)?)?;
    Some(digits.div_ceil(below).to_string())
}

#[cfg(test)]
mod tests {
    use super::{times, times_up};

    #[test]
    fn a_number_written_times_a_fraction_is_rounded_up_to_a_whole_one() {
        for (raw, want) in [
            ("336000", "1000000"),
            ("42000", "125000"),
            ("168000", "500000"),
            ("1", "3"),
            ("250000", "744048"),
            ("0.5", "2"),
            ("1e3", "2977"),
            ("0x10", "48"),
            ("0", "0"),
        ] {
            assert_eq!(times_up(raw, 1_000_000, 336_000).as_deref(), Some(want), "{raw}");
        }
        assert_eq!(times_up("1e40", 1_000_000, 336_000), None);
    }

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
