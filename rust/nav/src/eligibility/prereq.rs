//! `openrsc.nav.eligibility.Prereq`.
//!
//! Java interns every condition, so that equal structure is one instance and equality is identity. Here a condition
//! is shared behind an `Arc` and compares by structure, which answers the same.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

use fastrsc_game_data::defs::ItemDefs;

use super::eligibility_inputs::{EligibilityInputs, Fact};
use super::route_context::RouteContext;

/// Each operation's opcode in a compiled program is its discriminant: Java's `OP_TRUE` .. `OP_ANY`, and -1 for
/// `NAMED`, which compiles to its body (`Prereq.java:31-45`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
enum Op {
    ALWAYS = 0,
    NEVER = 1,
    FACT = 2,
    NOT_FACT = 3,
    ALL = 4,
    ANY = 5,
    NAMED = -1,
}

impl Op {
    fn opcode(self) -> i32 {
        self as i32
    }
}

#[derive(Debug, PartialEq, Eq, Hash)]
struct Node {
    op: Op,
    description: String,
    leaf: Option<Fact>,
    children: Vec<Prereq>,
    facts: Vec<Fact>,
    negated_facts: Vec<Fact>,
}

/// A condition on an account, built from [`Fact`]s with and, or and not, that says whether a transport may be taken.
/// It is data rather than an opaque predicate, so a caller can also ask which facts it reads ([`Prereq::facts`],
/// [`Prereq::inputs`]) and so what would satisfy it.
///
/// The evaluators agree with each other: [`Prereq::test`] reads the account, [`Prereq::test_banked`] the account as a
/// bank stop could leave it, [`Prereq::test_facts`] given truth values, and [`Prereq::run`] a [`Prereq::compile`]d
/// program over a bitset of them.
#[derive(Clone)]
pub struct Prereq(Arc<Node>);

impl PartialEq for Prereq {
    fn eq(&self, other: &Prereq) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

impl Eq for Prereq {}

impl Hash for Prereq {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl fmt::Debug for Prereq {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.description)
    }
}

impl fmt::Display for Prereq {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.description)
    }
}

fn union(ps: &[Prereq], negated: bool) -> Vec<Fact> {
    let mut out: Vec<Fact> = Vec::new();
    for p in ps {
        for f in if negated { &p.0.negated_facts } else { &p.0.facts } {
            if !out.contains(f) {
                out.push(f.clone());
            }
        }
    }
    out
}

fn joined_description(children: &[Prereq], sep: &str, parenthesize: Op) -> String {
    let mut sb = String::new();
    for (i, c) in children.iter().enumerate() {
        if i > 0 {
            sb.push_str(sep);
        }
        if c.0.op == parenthesize {
            sb.push('(');
            sb.push_str(&c.0.description);
            sb.push(')');
        } else {
            sb.push_str(&c.0.description);
        }
    }
    sb
}

fn joined_display(children: &[Prereq], sep: &str, parenthesize: Op, defs: Option<&ItemDefs>) -> String {
    let mut sb = String::new();
    for (i, c) in children.iter().enumerate() {
        if i > 0 {
            sb.push_str(sep);
        }
        let d = c.display(defs);
        if c.0.op == parenthesize {
            sb.push('(');
            sb.push_str(&d);
            sb.push(')');
        } else {
            sb.push_str(&d);
        }
    }
    sb
}

impl Prereq {
    fn node(op: Op, description: String, leaf: Option<Fact>, children: Vec<Prereq>) -> Prereq {
        let (facts, negated_facts) = match op {
            Op::FACT => (vec![leaf.clone().expect("a leaf")], Vec::new()),
            Op::NOT_FACT => (vec![leaf.clone().expect("a leaf")], vec![leaf.clone().expect("a leaf")]),
            Op::ALWAYS | Op::NEVER => (Vec::new(), Vec::new()),
            Op::ALL | Op::ANY | Op::NAMED => (union(&children, false), union(&children, true)),
        };
        Prereq(Arc::new(Node { op, description, leaf, children, facts, negated_facts }))
    }

    /// `Prereq.ALWAYS`: opens a transport to every account.
    pub fn always() -> Prereq {
        static ALWAYS: OnceLock<Prereq> = OnceLock::new();
        ALWAYS.get_or_init(|| Prereq::node(Op::ALWAYS, "always".to_string(), None, Vec::new())).clone()
    }

    /// `Prereq.NEVER`.
    pub fn never() -> Prereq {
        static NEVER: OnceLock<Prereq> = OnceLock::new();
        NEVER.get_or_init(|| Prereq::node(Op::NEVER, "never".to_string(), None, Vec::new())).clone()
    }

    /// Whether this is [`Prereq::always`].
    pub fn is_always(&self) -> bool {
        self.0.op == Op::ALWAYS
    }

    /// Holds when `f` does.
    pub fn fact(f: Fact) -> Prereq {
        let d = f.describe();
        Prereq::node(Op::FACT, d, Some(f), Vec::new())
    }

    /// Holds when `f` does not. `f` still counts among [`Prereq::facts`], and is also one of the
    /// [`Prereq::negated_facts`].
    pub fn not_fact(f: Fact) -> Prereq {
        let d = format!("not ({})", f.describe());
        Prereq::node(Op::NOT_FACT, d, Some(f), Vec::new())
    }

    /// Holds when every one of `ps` does, and so when `ps` is empty.
    pub fn all(ps: &[Prereq]) -> Prereq {
        Prereq::node(Op::ALL, joined_description(ps, " and ", Op::ANY), None, ps.to_vec())
    }

    /// Holds when at least one of `ps` does; never when `ps` is empty.
    pub fn any(ps: &[Prereq]) -> Prereq {
        Prereq::node(Op::ANY, joined_description(ps, " or ", Op::ALL), None, ps.to_vec())
    }

    /// `gate` under a name, such as "a pickaxe" over six item facts. It evaluates, compiles and declares exactly as
    /// `gate` does; only [`Prereq::description`], [`Prereq::display`] and [`Prereq::named_parts`] see the name.
    pub fn named(label: &str, gate: Prereq) -> Prereq {
        Prereq::node(Op::NAMED, label.to_string(), None, vec![gate])
    }

    /// The condition in words, such as "agility ≥ 20 and Biohazard complete", naming items by their `ItemId`
    /// constant. It is the same for every world.
    pub fn description(&self) -> &str {
        &self.0.description
    }

    /// [`Prereq::description`] with items named as `defs`' world names them.
    pub fn display(&self, defs: Option<&ItemDefs>) -> String {
        let n = &self.0;
        match n.op {
            Op::FACT => n.leaf.as_ref().expect("a leaf").display(defs),
            Op::NOT_FACT => format!("not ({})", n.leaf.as_ref().expect("a leaf").display(defs)),
            Op::ALL => joined_display(&n.children, " and ", Op::ANY, defs),
            Op::ANY => joined_display(&n.children, " or ", Op::ALL, defs),
            Op::NAMED | Op::ALWAYS | Op::NEVER => n.description.clone(),
        }
    }

    /// The condition in words as `word` puts each fact, told whether the fact is negated. A fact it puts as none
    /// holds without a word: an and leaves it out, and an or with such a part holds as a whole. A named condition
    /// keeps its name, and repeated parts are said once. None when nothing is left to say, as for
    /// [`Prereq::always`].
    pub fn render(&self, word: &mut dyn FnMut(&Fact, bool) -> Option<String>) -> Option<String> {
        let n = &self.0;
        match n.op {
            Op::FACT => word(n.leaf.as_ref().expect("a leaf"), false),
            Op::NOT_FACT => word(n.leaf.as_ref().expect("a leaf"), true),
            Op::ALL => joined_render(&n.children, " and ", Op::ANY, word),
            Op::ANY => joined_render(&n.children, " or ", Op::ALL, word),
            Op::NAMED => Some(n.description.clone()),
            Op::ALWAYS => None,
            Op::NEVER => Some(n.description.clone()),
        }
    }

    /// Whether the account in `ctx` meets this condition. Children are evaluated left to right and short-circuit like
    /// `&&` and `||`.
    pub fn test(&self, ctx: &RouteContext<'_>) -> bool {
        let n = &self.0;
        match n.op {
            Op::ALWAYS => true,
            Op::NEVER => false,
            Op::FACT => n.leaf.as_ref().expect("a leaf").test(ctx),
            Op::NOT_FACT => !n.leaf.as_ref().expect("a leaf").test(ctx),
            Op::ALL => n.children.iter().all(|p| p.test(ctx)),
            Op::ANY => n.children.iter().any(|p| p.test(ctx)),
            Op::NAMED => n.children[0].test(ctx),
        }
    }

    /// Whether the account could meet this condition after a bank stop: [`Prereq::test`] with [`Fact::test_banked`]
    /// at the leaves.
    pub fn test_banked(&self, ctx: &RouteContext<'_>) -> bool {
        let n = &self.0;
        match n.op {
            Op::ALWAYS => true,
            Op::NEVER => false,
            Op::FACT => n.leaf.as_ref().expect("a leaf").test_banked(ctx),
            Op::NOT_FACT => !n.leaf.as_ref().expect("a leaf").test_banked(ctx),
            Op::ALL => n.children.iter().all(|p| p.test_banked(ctx)),
            Op::ANY => n.children.iter().any(|p| p.test_banked(ctx)),
            Op::NAMED => n.children[0].test_banked(ctx),
        }
    }

    /// Evaluates this condition with `truth` answering each leaf fact. It agrees with [`Prereq::test`] whenever
    /// `truth` agrees with [`Fact::test`] on every fact this reads.
    pub fn test_facts(&self, truth: &mut dyn FnMut(&Fact) -> bool) -> bool {
        let n = &self.0;
        match n.op {
            Op::ALWAYS => true,
            Op::NEVER => false,
            Op::FACT => truth(n.leaf.as_ref().expect("a leaf")),
            Op::NOT_FACT => !truth(n.leaf.as_ref().expect("a leaf")),
            Op::ALL => {
                for p in &n.children {
                    if !p.test_facts(truth) {
                        return false;
                    }
                }
                true
            }
            Op::ANY => {
                for p in &n.children {
                    if p.test_facts(truth) {
                        return true;
                    }
                }
                false
            }
            Op::NAMED => n.children[0].test_facts(truth),
        }
    }

    /// This condition as a postfix program for [`Prereq::run`], with each fact numbered by `index_of`. A leaf is
    /// `(opcode, fact number)`; a composite is `(opcode, child count)` after its children.
    pub fn compile(&self, index_of: &mut dyn FnMut(&Fact) -> i32) -> Vec<i32> {
        let mut out = Vec::new();
        self.emit(&mut out, index_of);
        out
    }

    fn emit(&self, out: &mut Vec<i32>, index_of: &mut dyn FnMut(&Fact) -> i32) {
        let n = &self.0;
        match n.op {
            Op::ALWAYS | Op::NEVER => out.push(n.op.opcode()),
            Op::FACT | Op::NOT_FACT => {
                out.push(n.op.opcode());
                out.push(index_of(n.leaf.as_ref().expect("a leaf")));
            }
            Op::ALL | Op::ANY => {
                for p in &n.children {
                    p.emit(out, index_of);
                }
                out.push(n.op.opcode());
                out.push(n.children.len() as i32);
            }
            Op::NAMED => n.children[0].emit(out, index_of),
        }
    }

    /// Runs a [`Prereq::compile`]d program, bit `i` of `fact_bits` being the truth of fact number `i`. `stack` is
    /// scratch space, at least as long as `program`; with it owned by the caller, the call allocates nothing.
    pub fn run(program: &[i32], fact_bits: &[i64], stack: &mut [bool]) -> bool {
        const ALWAYS: i32 = Op::ALWAYS as i32;
        const NEVER: i32 = Op::NEVER as i32;
        const FACT: i32 = Op::FACT as i32;
        const NOT_FACT: i32 = Op::NOT_FACT as i32;
        const ALL: i32 = Op::ALL as i32;
        const ANY: i32 = Op::ANY as i32;
        let mut sp = 0usize;
        let mut pc = 0usize;
        let bit = |f: i32| (fact_bits[(f as u32 >> 6) as usize] & (1i64 << (f & 63))) != 0;
        while pc < program.len() {
            let op = program[pc];
            pc += 1;
            match op {
                ALWAYS => {
                    stack[sp] = true;
                    sp += 1;
                }
                NEVER => {
                    stack[sp] = false;
                    sp += 1;
                }
                FACT => {
                    let f = program[pc];
                    pc += 1;
                    stack[sp] = bit(f);
                    sp += 1;
                }
                NOT_FACT => {
                    let f = program[pc];
                    pc += 1;
                    stack[sp] = !bit(f);
                    sp += 1;
                }
                ALL => {
                    let count = program[pc];
                    pc += 1;
                    let mut all = true;
                    for _ in 0..count {
                        sp -= 1;
                        all &= stack[sp];
                    }
                    stack[sp] = all;
                    sp += 1;
                }
                ANY => {
                    let count = program[pc];
                    pc += 1;
                    let mut any = false;
                    for _ in 0..count {
                        sp -= 1;
                        any |= stack[sp];
                    }
                    stack[sp] = any;
                    sp += 1;
                }
                other => panic!("{other}"),
            }
        }
        stack[0]
    }

    /// Every fact this condition reads, without duplicates, in declaration order.
    pub fn facts(&self) -> &[Fact] {
        &self.0.facts
    }

    /// The facts this condition needs to be false: those under a [`Prereq::not_fact`].
    pub fn negated_facts(&self) -> &[Fact] {
        &self.0.negated_facts
    }

    pub fn is_named(&self) -> bool {
        self.0.op == Op::NAMED
    }

    /// The [`Prereq::named`] conditions this one is built from, itself included, outermost first and without
    /// duplicates; empty when it names nothing.
    pub fn named_parts(&self) -> Vec<Prereq> {
        let mut out = Vec::with_capacity(2);
        self.collect_named(&mut out);
        out
    }

    fn collect_named(&self, out: &mut Vec<Prereq>) {
        if self.0.op == Op::NAMED && !out.contains(self) {
            out.push(self.clone());
        }
        for p in &self.0.children {
            p.collect_named(out);
        }
    }

    /// The facts this condition reads, as [`EligibilityInputs`]; [`EligibilityInputs::none`] for none.
    pub fn inputs(&self) -> EligibilityInputs {
        if self.0.facts.is_empty() {
            EligibilityInputs::none()
        } else {
            EligibilityInputs::of(&self.0.facts, &self.0.negated_facts)
        }
    }
}

fn joined_render(
    children: &[Prereq],
    sep: &str,
    parenthesize: Op,
    word: &mut dyn FnMut(&Fact, bool) -> Option<String>,
) -> Option<String> {
    // A part of the other kind is bracketed only while it still joins more than one part.
    let inner = if parenthesize == Op::ANY { " or " } else { " and " };
    let mut parts: Vec<(String, bool)> = Vec::new();
    for child in children {
        let Some(part) = child.render(word) else {
            if parenthesize == Op::ALL {
                // An or with an alternative that holds holds.
                return None;
            }
            continue;
        };
        let nested = child.0.op == parenthesize || child.0.op == Op::NAMED;
        if !parts.iter().any(|(p, _)| *p == part) {
            let parens = nested && part.contains(inner);
            parts.push((part, parens));
        }
    }
    if parts.len() <= 1 {
        return parts.into_iter().next().map(|(p, _)| p);
    }
    let mut sb = String::new();
    for (part, parens) in parts {
        if !sb.is_empty() {
            sb.push_str(sep);
        }
        if parens {
            sb.push('(');
            sb.push_str(&part);
            sb.push(')');
        } else {
            sb.push_str(&part);
        }
    }
    Some(sb)
}
