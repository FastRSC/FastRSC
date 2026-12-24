#![cfg(test)]

use super::drop_table::{Drop, Kind};
use super::npc_drops_format::NpcDropsFormat;

/// Each section of the resource, its `variant` line through its `end`.
fn sections(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut b: Option<String> = None;
    for line in text.split('\n') {
        if line.starts_with("variant\t") {
            b = Some(String::new());
        }
        if let Some(section) = &mut b {
            section.push_str(line);
            section.push('\n');
            if line == "end" {
                out.extend(b.take());
            }
        }
    }
    out
}

#[test]
fn every_section_reads_back_as_written() {
    let sections = sections(crate::resource!("drops/npc-drops.tsv"));
    assert_eq!(4, sections.len());
    for s in sections {
        let first = &s["variant\t".len()..s.find('\n').expect("a line")];
        let key: Vec<&str> = first.split('\t').collect();
        let openpk = key[0] == "true";
        let custom_quests = key[1] == "true";
        assert!(s == NpcDropsFormat::write(openpk, custom_quests, NpcDropsFormat::variant(openpk, custom_quests)));
    }
}

#[test]
fn the_chicken_drops_its_meat_and_rolls_its_feathers() {
    let t = NpcDropsFormat::variant(false, false).table(3).expect("the chicken's table");
    assert_eq!("Chicken (3)", t.description());
    assert_eq!(128, t.total_weight());
    let item = |id, amount, weight| Drop { kind: Kind::Item, id, amount, weight, noted: false, table: None };
    assert_eq!(
        [
            item(133, 1, 0),
            item(381, 3, 76),
            item(381, 10, 20),
            Drop { kind: Kind::Nothing, id: -1, amount: 0, weight: 32, noted: false, table: None },
        ],
        t.drops()
    );
}

#[test]
fn shared_tables_stay_shared() {
    let d = NpcDropsFormat::variant(false, false);
    assert!(d.tables.get(&4).is_some());
    assert_eq!(d.tables.get(&4), d.tables.get(&153));
    let rare = d.get(d.rare.expect("the rare table"));
    assert!(rare.rare());
    assert!(d.mega_rare.is_some());
    assert_eq!(d.mega_rare, rare.drops()[0].table);
    assert!(d.kbd_custom.is_none());
    assert!(d.bad_luck.is_none());
}

#[test]
fn bad_luck_takes_the_first_bound_in_hash_order() {
    let b = NpcDropsFormat::variant(false, true).bad_luck.as_ref().expect("bad luck mitigation");
    assert!(b.mitigates("kbdrdt", 1346));
    assert!(!b.mitigates("", 1346));
    assert_eq!(0, b.modifier("kbdrdt", 1346, 2000));
    // 4000 iterates before 2500, 3000 and 3500 (BadLuckMitigation.java:35-39, NpcDrops.java:1767-1776).
    assert_eq!(101, b.modifier("kbdrdt", 1346, 3000));
    assert_eq!(3320, b.modifier("kbdrdt", 1346, 4001));
}
