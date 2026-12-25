//! `engine/PrereqProgramTest`: the compiled gates agree with their trees, carried and banked, and only the facts
//! that read the pack answer differently for another pack.

use std::collections::{HashMap, HashSet};

use fastrsc_account_data::eligibility::AccountFacts;
use fastrsc_java::random::SplittableRandom;
use fastrsc_nav::eligibility::eligibility_inputs::Fact;
use fastrsc_nav::eligibility::prereq::Prereq;
use fastrsc_nav::eligibility::route_context::RouteContext;
use fastrsc_nav::nav_policy::NavPolicy;

use crate::{random_accounts, real_defs};

#[test]
fn compiled_gates_agree_with_their_trees_carried_and_banked() {
    let env = real_defs::server_data();
    let pf = real_defs::pathfinder();
    let engine = pf.nav();
    let mut trees: Vec<Prereq> = Vec::new();
    let mut unique = HashSet::new();
    for t in engine.graph().transports().iter() {
        let p = t.prereq();
        if unique.insert(p.clone()) {
            trees.push(p);
        }
    }
    let mut numbers: HashMap<Fact, i32> = HashMap::new();
    let mut facts: Vec<Fact> = Vec::new();
    let mut programs = Vec::new();
    let mut longest = 1;
    for p in &trees {
        let program = p.compile(&mut |f| {
            *numbers.entry(f.clone()).or_insert_with(|| {
                facts.push(f.clone());
                facts.len() as i32 - 1
            })
        });
        longest = longest.max(program.len());
        programs.push(program);
    }
    let gate_items = pf.eligibility_item_ids();
    let gate_quests = pf.eligibility_quest_ids();

    let mut rnd = SplittableRandom::new(20260914);
    let mut stack = vec![false; longest];
    let mut disagreements = Vec::new();
    let mut passed_carried = 0;
    let mut passed_banked = 0;
    for a in 0..400 {
        let account = random_accounts::of(env, &mut rnd, &gate_items, &gate_quests);
        let ctx = RouteContext::new(&account, NavPolicy::default_policy(), env);
        let mut carried = vec![0i64; facts.len().div_ceil(64)];
        for (i, f) in facts.iter().enumerate() {
            if f.test(&ctx) {
                carried[i >> 6] |= 1i64 << (i & 63);
            }
        }
        let mut banked = carried.clone();
        for (i, f) in facts.iter().enumerate() {
            let with_bank = f.test_banked(&ctx);
            if f.bank_relaxed() {
                if with_bank {
                    banked[i >> 6] |= 1i64 << (i & 63);
                } else {
                    banked[i >> 6] &= !(1i64 << (i & 63));
                }
            } else if with_bank != f.test(&ctx) {
                disagreements.push(format!("account {a}: {f:?} is not bank-relaxed but its bank answer differs"));
            }
        }
        for (p, tree) in trees.iter().enumerate() {
            let carried_pass = tree.test(&ctx);
            let banked_pass = tree.test_banked(&ctx);
            if Prereq::run(&programs[p], &carried, &mut stack) != carried_pass {
                disagreements.push(format!("account {a} carried: {tree}"));
            }
            if Prereq::run(&programs[p], &banked, &mut stack) != banked_pass {
                disagreements.push(format!("account {a} banked: {tree}"));
            }
            passed_carried += carried_pass as i32;
            passed_banked += banked_pass as i32;
        }
    }
    assert_eq!(
        Vec::<String>::new(),
        disagreements[..disagreements.len().min(10)].to_vec(),
        "{} disagreements",
        disagreements.len()
    );
    assert!(
        passed_banked > passed_carried,
        "the accounts never let a bank open a gate ({passed_carried} carried, {passed_banked} banked passes) — the \
         banked half was not exercised"
    );
}

#[test]
fn only_pack_facts_answer_differently_for_another_pack() {
    let env = real_defs::server_data();
    let pf = real_defs::pathfinder();
    let engine = pf.nav();
    let mut facts: Vec<Fact> = Vec::new();
    let mut seen = HashSet::new();
    for t in engine.graph().transports().iter() {
        for f in t.prereq().inputs().facts() {
            if seen.insert(f.clone()) {
                facts.push(f.clone());
            }
        }
    }
    let gate_items = pf.eligibility_item_ids();
    let gate_quests = pf.eligibility_quest_ids();
    let mut rnd = SplittableRandom::new(20260915);
    let mut disagreements = Vec::new();
    let mut pack_answers = 0;
    for a in 0..400 {
        let account = random_accounts::of(env, &mut rnd, &gate_items, &gate_quests);
        let other = random_accounts::of(env, &mut rnd, &gate_items, &gate_quests);
        let ctx = RouteContext::new(&account, NavPolicy::default_policy(), env);
        let moved = account.with_inventory(other.inventory());
        let repacked = ctx.with_account(&moved);
        for f in &facts {
            if f.test(&ctx) != f.test(&repacked) {
                pack_answers += 1;
                if !f.reads_pack() {
                    disagreements.push(format!("account {a}: {f:?}"));
                }
            }
        }
    }
    assert_eq!(
        Vec::<String>::new(),
        disagreements[..disagreements.len().min(10)].to_vec(),
        "{} disagreements",
        disagreements.len()
    );
    assert!(pack_answers > 0, "no pack ever changed an answer — the check was not exercised");
}
