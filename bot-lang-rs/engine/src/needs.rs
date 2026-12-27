//! What a no route lacks, read out by the game's names (the lab's planner/needs.ts `lacked`): the parts of the gate of
//! the way it needs that the account fails, "Shantay desert pass", "Witch's house at stage 2+", "30 coins and no Karamja
//! rum". A gate is the walker file's program (walk's gate.rs, postfix) over its facts; a fact of a kind without a name
//! here keeps the walker's text for it, and a gate reading a fact past the file's (one the hosted cut added) is none.

use crate::data::{Defs, ITEM, SKILLS};
use bot_inputs::Fact;

const OP_TRUE: i32 = 0;
const OP_FALSE: i32 = 1;
const OP_FACT: i32 = 2;
const OP_NOT_FACT: i32 = 3;
const OP_ALL: i32 = 4;

/// A gate's program as a tree.
#[derive(Clone, Debug, PartialEq)]
enum Gate {
    Const(bool),
    Fact { fact: i32, not: bool },
    All(Vec<Gate>),
    Any(Vec<Gate>),
}

fn tree(program: &[i32]) -> Gate {
    let mut stack: Vec<Gate> = Vec::new();
    let mut pc = 0;
    let next = |pc: &mut usize| {
        let v = program.get(*pc).copied().unwrap_or(0);
        *pc += 1;
        v
    };
    while pc < program.len() {
        match next(&mut pc) {
            op @ (OP_TRUE | OP_FALSE) => stack.push(Gate::Const(op == OP_TRUE)),
            op @ (OP_FACT | OP_NOT_FACT) => stack.push(Gate::Fact { fact: next(&mut pc), not: op == OP_NOT_FACT }),
            op => {
                let n = (next(&mut pc).max(0) as usize).min(stack.len());
                let of = stack.split_off(stack.len() - n);
                stack.push(if op == OP_ALL { Gate::All(of) } else { Gate::Any(of) });
            }
        }
    }
    stack.into_iter().next().unwrap_or(Gate::Const(true))
}

/// Whether `gate` holds for a profile's truths, a fact's each (account.rs `truth`).
fn holds(gate: &Gate, truth: &[bool]) -> bool {
    match gate {
        Gate::Const(h) => *h,
        Gate::Fact { fact, not } => {
            usize::try_from(*fact).ok().and_then(|f| truth.get(f)).copied().unwrap_or(false) != *not
        }
        Gate::All(of) => of.iter().all(|g| holds(g, truth)),
        Gate::Any(of) => of.iter().any(|g| holds(g, truth)),
    }
}

/// What the names are read from: the walker file's facts, the realm's defs, and a quest's name by its id.
pub struct Names<'a> {
    pub facts: &'a [Fact],
    pub defs: &'a Defs,
    pub quest: &'a dyn Fn(u16) -> Option<&'a str>,
}

/// What of gate `program` an account of `truth` fails, read out: the parts of its "and" that do not hold, "Front door
/// key"; none where a fact is past the file's, or nothing fails.
pub fn lacked(program: &[i32], truth: &[bool], n: &Names) -> Option<String> {
    let gate = tree(program);
    let parts: Vec<&Gate> = match &gate {
        Gate::All(of) => {
            of.iter().flat_map(|p| if let Gate::All(o) = p { o.iter().collect() } else { vec![p] }).collect()
        }
        g => vec![g],
    };
    let mut failed: Vec<Gate> = parts.into_iter().filter(|p| !holds(p, truth)).cloned().collect();
    let failed = if failed.len() == 1 { failed.remove(0) } else { Gate::All(failed) };
    let said = gate_parts(&failed, n)?;
    (!said.is_empty()).then(|| said.join(" and "))
}

/// The gate read out as the parts of its "and", each whole (an "or" in it unbracketed), none for a gate that always
/// holds; None where a fact is past the file's.
fn gate_parts(gate: &Gate, n: &Names) -> Option<Vec<String>> {
    match gate {
        Gate::Const(true) => Some(Vec::new()),
        Gate::All(of) => {
            let flat: Vec<&Gate> =
                of.iter().flat_map(|p| if let Gate::All(o) = p { o.iter().collect() } else { vec![p] }).collect();
            merged(true, &flat, n).iter().map(|p| say(p, true, n)).collect()
        }
        g => say(&Part::Gate(g), true, n).map(|s| vec![s]),
    }
}

/// A part of an "and" or an "or" as it reads: a gate, or stages merged into words.
enum Part<'g> {
    Gate(&'g Gate),
    Said(String),
}

/// Past this many alternatives, an "or" names the first few and counts the rest.
const ALTERNATIVES_SHOWN: usize = 4;

/// A gate as it reads, bracketed when it is not `top` and has parts.
fn say(p: &Part, top: bool, n: &Names) -> Option<String> {
    let g = match p {
        Part::Said(s) => return Some(s.clone()),
        Part::Gate(g) => *g,
    };
    match g {
        Gate::Const(h) => Some(if *h { "nothing" } else { "never" }.to_owned()),
        Gate::Fact { fact, not } => {
            let f = usize::try_from(*fact).ok().and_then(|i| n.facts.get(i))?;
            Some(fact_text(f, *not, n).unwrap_or_else(|| {
                let what = if f.cache_key.is_empty() { f.item.to_string() } else { format!("{:?}", f.cache_key) };
                format!("{}{}({what} {})", if *not { "!" } else { "" }, f.kind_name, f.threshold)
            }))
        }
        Gate::All(of) | Gate::Any(of) => {
            let all = matches!(g, Gate::All(_));
            // An "and" in an "and" reads as one, as does an "or" in an "or".
            let flat: Vec<&Gate> = of
                .iter()
                .flat_map(|p| match p {
                    Gate::All(o) if all => o.iter().collect(),
                    Gate::Any(o) if !all => o.iter().collect(),
                    p => vec![p],
                })
                .collect();
            let parts: Vec<String> = merged(all, &flat, n).iter().map(|p| say(p, false, n)).collect::<Option<_>>()?;
            let more = if !all && parts.len() > ALTERNATIVES_SHOWN { parts.len() - 3 } else { 0 };
            let s = if more > 0 {
                let mut shown = parts[..3].to_vec();
                shown.push(format!("{more} others"));
                shown.join(" or ")
            } else {
                parts.join(if all { " and " } else { " or " })
            };
            Some(if top || flat.len() < 2 { s } else { format!("({s})") })
        }
    }
}

/// A quest's or a cache value's stage a fact reads: what it is of, and how it reads at a stage or stages, `head` and
/// the stages after `sep`.
struct Staged {
    of: String,
    head: String,
    sep: &'static str,
}

impl Staged {
    fn at(&self, stages: &str) -> String {
        format!("{}{}{stages}", self.head, self.sep)
    }
}

fn staged(f: &Fact, n: &Names) -> Option<Staged> {
    match f.kind_name.as_str() {
        "QUEST_EQUALS" | "QUEST_AT_LEAST" => {
            Some(Staged { of: format!("q{}", f.item), head: quest(f.item, n), sep: " at stage " })
        }
        "CACHE_INT_EQUALS" | "CACHE_INT_AT_LEAST" => {
            Some(Staged { of: format!("c{}", f.cache_key), head: f.cache_key.clone(), sep: " = " })
        }
        _ => None,
    }
}

/// "3, 4 or 5".
fn alternatives(n: &[i32]) -> String {
    match n {
        [one] => one.to_string(),
        [rest @ .., last] => {
            format!("{} or {last}", rest.iter().map(i32::to_string).collect::<Vec<_>>().join(", "))
        }
        [] => String::new(),
    }
}

/// The parts of an "and" (`all`) or an "or" as they read, a stage's facts merged: an "or" of one quest's stages as
/// "Biohazard at stage 3, 4 or 5", an "and" of a stage at least and not the next as "essence_entrance = 1".
fn merged<'g>(all: bool, of: &[&'g Gate], n: &Names) -> Vec<Part<'g>> {
    let fact = |g: &Gate| match *g {
        Gate::Fact { fact, not } => usize::try_from(fact).ok().and_then(|i| n.facts.get(i)).map(|f| (f, not)),
        _ => None,
    };
    let mut out = Vec::new();
    let mut used = vec![false; of.len()];
    for (i, &g) in of.iter().enumerate() {
        if used[i] {
            continue;
        }
        let Some((f, not)) = fact(g) else {
            out.push(Part::Gate(g));
            continue;
        };
        let Some(st) = staged(f, n) else {
            out.push(Part::Gate(g));
            continue;
        };
        let same = |e: &Fact| e.kind_name == f.kind_name && staged(e, n).is_some_and(|e| e.of == st.of);
        if !all && !not && f.kind_name.ends_with("EQUALS") {
            let mut stages = Vec::new();
            for (j, &h) in of.iter().enumerate() {
                if let Some((e, false)) = fact(h)
                    && same(e)
                {
                    stages.push(e.threshold);
                    used[j] = true;
                }
            }
            out.push(if stages.len() > 1 { Part::Said(st.at(&alternatives(&stages))) } else { Part::Gate(g) });
            continue;
        }
        if all && !not && f.kind_name.ends_with("AT_LEAST") {
            let next = of.iter().enumerate().position(|(j, &h)| {
                !used[j] && fact(h).is_some_and(|(e, not)| not && same(e) && e.threshold == f.threshold + 1)
            });
            if let Some(j) = next {
                used[j] = true;
                out.push(Part::Said(st.at(&f.threshold.to_string())));
                continue;
            }
        }
        out.push(Part::Gate(g));
    }
    out
}

fn quest(id: i32, n: &Names) -> String {
    u16::try_from(id)
        .ok()
        .and_then(|q| (n.quest)(q))
        .map(|s| s.strip_suffix(" (members)").unwrap_or(s).to_owned())
        .unwrap_or_else(|| format!("quest {id}"))
}

/// An item's name in a need, in sentence case: "Ship ticket", "Diamond", "no Karamja rum"; one word after a count or
/// "no" in lower case, as "30 coins".
fn named(name: &str, mid: bool) -> String {
    let mut words = name.split(' ');
    let first = words.next().unwrap_or("");
    let rest: Vec<String> = words.map(str::to_lowercase).collect();
    let head = if mid && rest.is_empty() {
        first.to_lowercase()
    } else {
        let mut c = first.chars();
        c.next().map_or(String::new(), |h| h.to_uppercase().chain(c).collect())
    };
    std::iter::once(head).chain(rest).collect::<Vec<_>>().join(" ")
}

/// What a fact says holds, by the game's names; None for a kind without a name here.
fn fact_text(f: &Fact, not: bool, n: &Names) -> Option<String> {
    let item = |mid: bool| {
        let known = f.item >= 0 && (f.item as usize) < n.defs.count(ITEM);
        named(&if known { n.defs.name(ITEM, f.item).to_owned() } else { format!("item {}", f.item) }, mid)
    };
    let some = |k: i32| if k == 1 { item(false) } else { format!("{k} {}", item(true)) };
    let neg = |s: &str| if not { format!("not {s}") } else { s.to_owned() };
    let t = f.threshold;
    Some(match f.kind_name.as_str() {
        "CARRIED_AT_LEAST" if not => format!("under {}", some(t)),
        "CARRIED_AT_LEAST" => some(t),
        // Carrying at most the threshold.
        "NOT_CARRYING" if t == 0 => {
            if not {
                item(false)
            } else {
                format!("no {}", item(true))
            }
        }
        "NOT_CARRYING" if not => some(t + 1),
        "NOT_CARRYING" => format!("at most {}", some(t)),
        "OWNED_AT_LEAST" => neg(&format!("owns {}", some(t))),
        "ROOM_FOR" => neg(&format!("room for {}", some(t))),
        "WEARING" => neg(&format!("wearing {}", item(true))),
        "SKILL_AT_LEAST" => {
            let skill = usize::try_from(f.skill).ok().and_then(|s| SKILLS.get(s));
            let s = format!("{} {t}", skill.map_or_else(|| format!("skill {}", f.skill), |s| s.to_string()));
            if not { format!("under {s}") } else { s }
        }
        "TOTAL_LEVEL_AT_LEAST" if not => format!("total level under {t}"),
        "TOTAL_LEVEL_AT_LEAST" => format!("total level {t}"),
        "QUEST_POINTS_AT_LEAST" if not => format!("under {t} quest points"),
        "QUEST_POINTS_AT_LEAST" => format!("{t} quest points"),
        "QUEST_COMPLETE" => format!("{} {}", quest(f.item, n), if not { "not done" } else { "done" }),
        "QUEST_AT_LEAST" if not => format!("{} before stage {t}", quest(f.item, n)),
        "QUEST_AT_LEAST" => format!("{} at stage {t}+", quest(f.item, n)),
        "QUEST_EQUALS" => format!("{} {} stage {t}", quest(f.item, n), if not { "not at" } else { "at" }),
        // Set, or (threshold 0) not set.
        "CACHE_BOOL" => {
            if not != (t == 0) {
                format!("no {}", f.cache_key)
            } else {
                f.cache_key.clone()
            }
        }
        "CACHE_INT_AT_LEAST" => format!("{} {} {t}", f.cache_key, if not { "<" } else { "≥" }),
        "CACHE_INT_EQUALS" => format!("{} {} {t}", f.cache_key, if not { "≠" } else { "=" }),
        "NOT_CARRYING_COMBAT_GEAR" => if not { "combat gear" } else { "no combat gear" }.to_owned(),
        "CARRYING_MELEE_WEAPON" => neg("a melee weapon"),
        "NOT_CARRYING_TOMB_BANNED" => if not { "tomb-banned items" } else { "no tomb-banned items" }.to_owned(),
        "NOT_CARRYING_MAGE_ARENA_BANNED" => {
            if not { "Mage Arena-banned items" } else { "no Mage Arena-banned items" }.to_owned()
        }
        "TELEPORT_SPELLS_ALLOWED" => neg("teleport spells allowed"),
        "TELEPORT_JEWELLERY_ALLOWED" => neg("teleport jewellery allowed"),
        "MEMBERS" => neg("members"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(kind: &str, item: i32, threshold: i32) -> Fact {
        Fact {
            kind: 0,
            kind_name: kind.to_owned(),
            item,
            skill: -1,
            threshold,
            cache_key: String::new(),
            probe: [false; 2],
            refuses_notes: false,
        }
    }

    fn defs() -> Defs {
        Defs::load(include_str!("../../../web/frontend/src/lab/bots/gamedata/defs.ts"), false)
    }

    /// The lab's planner.test.ts `say` cases, and what an account fails of a gate.
    #[test]
    fn a_gate_reads_out_by_the_games_names() {
        let defs = defs();
        let facts = vec![
            fact("QUEST_EQUALS", 37, 3),
            fact("QUEST_EQUALS", 37, 4),
            fact("QUEST_AT_LEAST", 60, 1),
            fact("QUEST_AT_LEAST", 60, 2),
            fact("CARRIED_AT_LEAST", 10, 30),
            fact("NOT_CARRYING", 318, 0),
        ];
        let names = |q: u16| match q {
            37 => Some("Biohazard (members)"),
            60 => Some("Witch's house (members)"),
            _ => None,
        };
        let n = Names { facts: &facts, defs: &defs, quest: &names };
        let read = |p: &[i32]| gate_parts(&tree(p), &n).map(|s| s.join(" and "));
        assert_eq!(read(&[2, 0, 2, 1, 5, 2]).as_deref(), Some("Biohazard at stage 3 or 4"), "one quest's stages");
        assert_eq!(read(&[2, 2, 3, 3, 4, 2]).as_deref(), Some("Witch's house at stage 1"), "a stage and not the next");
        assert_eq!(read(&[2, 4, 2, 5, 4, 2]).as_deref(), Some("30 coins and no Karamja rum"));
        assert_eq!(read(&[2, 9]), None, "a fact past the file's");
        let lacks = lacked(&[2, 4, 2, 5, 4, 2], &[false, false, false, false, true, false], &n);
        assert_eq!(lacks.as_deref(), Some("no Karamja rum"), "only what fails");
        assert_eq!(lacked(&[2, 2], &[false; 6], &n).as_deref(), Some("Witch's house at stage 1+"));
        assert_eq!(lacked(&[0], &[false; 6], &n), None, "a gate that holds lacks nothing");
    }
}
