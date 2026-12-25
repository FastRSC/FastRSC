//! `KitTest`: a named item family reads as its name, gates as its members, and is published by the registry.

use std::collections::HashMap;

use fastrsc_account_data::stats::Skill;
use fastrsc_game_data::data::item_id;
use fastrsc_nav::eligibility::eligibility_inputs::{Fact, Kind};
use fastrsc_nav::eligibility::kit;
use fastrsc_nav::eligibility::prereq::Prereq;

use crate::real_defs;

const PICKAXE_TIERS: [i32; 6] = [
    item_id::RUNE_PICKAXE,
    item_id::ADAMANTITE_PICKAXE,
    item_id::MITHRIL_PICKAXE,
    item_id::STEEL_PICKAXE,
    item_id::IRON_PICKAXE,
    item_id::BRONZE_PICKAXE,
];

fn raw_any_pickaxe() -> Prereq {
    let tiers: Vec<Prereq> = PICKAXE_TIERS.iter().map(|&id| Prereq::fact(Fact::carried_at_least(id, 1))).collect();
    Prereq::any(&tiers)
}

fn holding(carried: &[i32]) -> impl FnMut(&Fact) -> bool + '_ {
    move |f| carried.iter().any(|&id| f.kind == Kind::CARRIED_AT_LEAST && f.item_id == id)
}

fn sorted(ids: &[i32]) -> Vec<i32> {
    let mut out = ids.to_vec();
    out.sort_unstable();
    out
}

#[test]
fn a_named_family_reads_as_its_name_and_declares_every_member() {
    assert_eq!("a pickaxe", kit::PICKAXE().description());
    assert!(kit::PICKAXE().is_named());
    assert_eq!(
        sorted(&PICKAXE_TIERS),
        kit::PICKAXE().inputs().item_ids(),
        "every tier is declared, so the eligibility class keys on all of them"
    );
}

#[test]
fn naming_changes_nothing_about_who_passes() {
    let raw = raw_any_pickaxe();
    assert!(kit::PICKAXE().test_facts(&mut holding(&[item_id::BRONZE_PICKAXE])));
    assert!(raw.test_facts(&mut holding(&[item_id::BRONZE_PICKAXE])));
    assert!(!kit::PICKAXE().test_facts(&mut holding(&[])));
    assert!(!raw.test_facts(&mut holding(&[])));

    let mut numbers: HashMap<Fact, i32> = HashMap::new();
    let mut number = |f: &Fact| {
        let n = numbers.len() as i32;
        *numbers.entry(f.clone()).or_insert(n)
    };
    let named = kit::PICKAXE().compile(&mut number);
    let spelled_out = raw.compile(&mut number);
    assert_eq!(spelled_out, named, "a name compiles to its child's program");
}

#[test]
fn old_bridge_bow_family_mirrors_the_server_name_check() {
    assert_eq!("a bow", kit::BOW_GATE().description());
    assert!(kit::BOW_GATE().test_facts(&mut holding(&[item_id::MAGIC_LONGBOW])));
    assert!(kit::BOW_GATE().test_facts(&mut holding(&[item_id::UNSTRUNG_SHORTBOW])));
    assert!(kit::BOW_GATE().test_facts(&mut holding(&[item_id::CROSSBOW])));
    assert!(!kit::BOW_GATE().test_facts(&mut holding(&[item_id::BRONZE_ARROWS])));
}

/// Java interns a name per (label, gate) and asserts the same object; a Rust `Prereq` is a value, compared by value,
/// which is what the engine's deduplication keys on.
#[test]
fn a_family_is_one_registry_entry_and_composes_under_its_name() {
    assert_eq!(kit::PICKAXE(), Prereq::named("a pickaxe", raw_any_pickaxe()), "interned per (label, gate)");

    let boulder = Prereq::all(&[Prereq::fact(Fact::skill_at_least(Skill::MINING, 52)), kit::PICKAXE()]);
    assert_eq!("mining ≥ 52 and a pickaxe", boulder.description());
    assert_eq!(vec![kit::PICKAXE()], boulder.named_parts());
}

#[test]
fn the_registry_publishes_its_families_and_skill_rungs() {
    let pf = real_defs::pathfinder();

    let groups = pf.item_groups();
    let pickaxe = groups.iter().find(|g| g.label == "a pickaxe").expect("a pickaxe group");
    assert_eq!(sorted(&PICKAXE_TIERS), pickaxe.item_ids);
    assert!(pickaxe.transports > 0, "some gate asks for a pickaxe");
    assert!(groups.len() >= 4, "the light, axe and cutter families are published too");

    let rungs = pf.skill_breakpoints();
    assert!(rungs.current(Skill::AGILITY).len() > 3);
    assert_eq!(0, rungs.current(Skill::FIREMAKING).len(), "no gate reads firemaking");
}
