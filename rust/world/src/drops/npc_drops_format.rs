//! The committed drop-table resource, `npc-drops.tsv`: one section per pair of `want_openpk_points` and
//! `want_custom_quests`, each the whole of `NpcDrops` after `load()`. Tab-separated lines; `#` starts a comment line.
//!
//! ```text
//! variant  openpk  customQuests
//! table    index  rare  totalWeight  dropTableId  description
//! nothing  weight                       (the entries of the table above, in order)
//! item     id  amount  weight  noted
//! sub      index  weight
//! accessor npcId  numerator  denominator
//! npc      npcId  index
//! boneless | batBoned | bigBoned | dragons | ashes   ids, comma-separated, ascending
//! shared   name  index (-1 for none)
//! badluck  key  bound:modifier,...       (in iteration order)
//! end
//! ```
//!
//! Tables are numbered in the order [`NpcDropsFormat::write`] first meets them: the shared tables, then each NPC's by
//! ascending id, each table before the tables it refers to. Two equal sets of tables therefore write the same text,
//! which is what the differential test compares.
//!
//! The resource is compiled in, so a line of it that does not read is the program's fault.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use fastrsc_java::{number, string};

use super::{Accessor, BadLuck, Drop, DropTable, Kind, NpcDrops, TableId};
use crate::ordered::OrderedMap;

pub struct NpcDropsFormat;

pub(crate) const RESOURCE: &str = "npc-drops.tsv";
pub(crate) const SHARED: [&str; 8] =
    ["herb", "megaRare", "rare", "ultraRare", "rune", "dragon", "arrowsRunes", "kbdCustom"];

fn int(s: &str) -> i32 {
    number::parse_int(s, 10).unwrap_or_else(|_| panic!("{}", number::parse_message(s, 10)))
}

fn shared(d: &NpcDrops) -> [Option<TableId>; 8] {
    [d.herb, d.mega_rare, d.rare, d.ultra_rare, d.rune, d.dragon, d.arrows_runes, d.kbd_custom]
}

fn number_table(d: &NpcDrops, t: Option<TableId>, index: &mut BTreeMap<TableId, usize>, order: &mut Vec<TableId>) {
    let Some(t) = t else { return };
    if index.contains_key(&t) {
        return;
    }
    index.insert(t, order.len());
    order.push(t);
    for e in d.get(t).drops() {
        if e.kind == Kind::Table {
            number_table(d, e.table, index, order);
        }
    }
}

fn set(b: &mut String, name: &str, ids: &BTreeSet<i32>) {
    let v: Vec<String> = ids.iter().map(i32::to_string).collect();
    b.push_str(&format!("{name}\t{}\n", v.join(",")));
}

impl NpcDropsFormat {
    pub(crate) fn variant(openpk: bool, custom_quests: bool) -> &'static NpcDrops {
        static VARIANTS: OnceLock<Vec<(String, NpcDrops)>> = OnceLock::new();
        let variants = VARIANTS.get_or_init(|| NpcDropsFormat::read(crate::resource!("drops/npc-drops.tsv")));
        let key = NpcDropsFormat::key(openpk, custom_quests);
        match variants.iter().find(|(k, _)| *k == key) {
            Some((_, d)) => d,
            None => {
                panic!("{RESOURCE} has no section for want_openpk_points {openpk}, want_custom_quests {custom_quests}")
            }
        }
    }

    pub(crate) fn key(openpk: bool, custom_quests: bool) -> String {
        format!("{openpk}\t{custom_quests}")
    }

    /// One variant's section, its `variant` line through its `end`.
    pub fn write(openpk: bool, custom_quests: bool, d: &NpcDrops) -> String {
        let mut index: BTreeMap<TableId, usize> = BTreeMap::new();
        let mut order: Vec<TableId> = Vec::new();
        for t in shared(d) {
            number_table(d, t, &mut index, &mut order);
        }
        let by_npc: BTreeMap<i32, TableId> = d.tables.iter().map(|(&npc, &t)| (npc, t)).collect();
        for &t in by_npc.values() {
            number_table(d, Some(t), &mut index, &mut order);
        }
        let mut b = String::new();
        b.push_str(&format!("variant\t{}\n", NpcDropsFormat::key(openpk, custom_quests)));
        for &id in &order {
            let t = d.get(id);
            if t.description().contains('\t') || t.description().contains('\n') || t.drop_table_id().contains('\t') {
                panic!("a tab or line break in {t}");
            }
            b.push_str(&format!(
                "table\t{}\t{}\t{}\t{}\t{}\n",
                index[&id],
                t.rare(),
                t.total_weight(),
                t.drop_table_id(),
                t.description()
            ));
            for e in t.drops() {
                match e.kind {
                    Kind::Nothing => {
                        if e.id != -1 || e.amount != 0 || e.noted {
                            panic!("an empty drop with an item: {e:?}");
                        }
                        b.push_str(&format!("nothing\t{}\n", e.weight));
                    }
                    Kind::Item => b.push_str(&format!("item\t{}\t{}\t{}\t{}\n", e.id, e.amount, e.weight, e.noted)),
                    Kind::Table => {
                        let sub = e.table.expect("a table drop names its table");
                        b.push_str(&format!("sub\t{}\t{}\n", index[&sub], e.weight));
                    }
                }
            }
            for a in t.accessors() {
                b.push_str(&format!("accessor\t{}\t{}\t{}\n", a.npc_id, a.numerator, a.denominator));
            }
        }
        for (npc, t) in &by_npc {
            b.push_str(&format!("npc\t{npc}\t{}\n", index[t]));
        }
        set(&mut b, "boneless", &d.boneless);
        set(&mut b, "batBoned", &d.bat_boned);
        set(&mut b, "bigBoned", &d.big_boned);
        set(&mut b, "dragons", &d.dragons);
        set(&mut b, "ashes", &d.ashes);
        for (name, t) in SHARED.iter().zip(shared(d)) {
            match t {
                Some(t) => b.push_str(&format!("shared\t{name}\t{}\n", index[&t])),
                None => b.push_str(&format!("shared\t{name}\t-1\n")),
            }
        }
        if let Some(bad_luck) = &d.bad_luck {
            let sorted: BTreeMap<SortKey<'_>, &Vec<[i32; 2]>> =
                bad_luck.modifiers.iter().map(|(k, v)| (SortKey(k), v)).collect();
            for (key, entries) in sorted {
                let v: Vec<String> = entries.iter().map(|m| format!("{}:{}", m[0], m[1])).collect();
                b.push_str(&format!("badluck\t{}\t{}\n", key.0, v.join(",")));
            }
        }
        b.push_str("end\n");
        b
    }

    /// Every section of a resource's text, by [`NpcDropsFormat::key`], in the text's order.
    pub(crate) fn read(text: &str) -> Vec<(String, NpcDrops)> {
        let mut out: Vec<(String, NpcDrops)> = Vec::new();
        let mut s: Option<Section<'_>> = None;
        for line in string::lines(text) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            if f[0] == "variant" {
                if s.is_some() {
                    panic!("{RESOURCE}: a variant inside a variant");
                }
                s = Some(Section::new(format!("{}\t{}", f[1], f[2])));
                continue;
            }
            let Some(section) = &mut s else { panic!("{RESOURCE}: a line outside a variant: {line}") };
            if f[0] == "end" {
                let built = section.build();
                match out.iter_mut().find(|(k, _)| *k == section.key) {
                    Some(slot) => slot.1 = built,
                    None => out.push((section.key.clone(), built)),
                }
                s = None;
                continue;
            }
            section.line(f);
        }
        if let Some(s) = s {
            panic!("{RESOURCE}: no end for variant {}", s.key);
        }
        out
    }
}

/// A string in `String.compareTo`'s order, which is a `TreeMap`'s.
#[derive(PartialEq, Eq)]
struct SortKey<'a>(&'a str);

impl Ord for SortKey<'_> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        string::compare_to(self.0, other.0).cmp(&0)
    }
}

impl PartialOrd for SortKey<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// A section being read: tables are made first, their entries resolved once every table exists.
struct Section<'a> {
    key: String,
    table_lines: Vec<Vec<&'a str>>,
    entry_lines: Vec<Vec<Vec<&'a str>>>,
    npcs: BTreeMap<i32, i32>,
    sets: BTreeMap<&'a str, BTreeSet<i32>>,
    shared: BTreeMap<&'a str, i32>,
    /// In the order the lines come in; a key given again keeps its place.
    bad_luck: Vec<(String, Vec<[i32; 2]>)>,
}

impl<'a> Section<'a> {
    fn new(key: String) -> Section<'a> {
        Section {
            key,
            table_lines: Vec::new(),
            entry_lines: Vec::new(),
            npcs: BTreeMap::new(),
            sets: BTreeMap::new(),
            shared: BTreeMap::new(),
            bad_luck: Vec::new(),
        }
    }

    fn line(&mut self, f: Vec<&'a str>) {
        match f[0] {
            "table" => {
                if int(f[1]) != self.table_lines.len() as i32 {
                    panic!("{RESOURCE}: table {} out of order", f[1]);
                }
                self.table_lines.push(f);
                self.entry_lines.push(Vec::new());
            }
            "nothing" | "item" | "sub" | "accessor" => match self.entry_lines.last_mut() {
                Some(entries) => entries.push(f),
                None => panic!("{RESOURCE}: an entry before any table"),
            },
            "npc" => {
                self.npcs.insert(int(f[1]), int(f[2]));
            }
            "boneless" | "batBoned" | "bigBoned" | "dragons" | "ashes" => {
                let mut ids = BTreeSet::new();
                if !f[1].is_empty() {
                    for id in string::split(f[1], ',') {
                        ids.insert(int(id));
                    }
                }
                self.sets.insert(f[0], ids);
            }
            "shared" => {
                self.shared.insert(f[1], int(f[2]));
            }
            "badluck" => {
                let mut entries = Vec::new();
                for e in string::split(f[2], ',') {
                    let kv = string::split(e, ':');
                    entries.push([int(kv[0]), int(kv[1])]);
                }
                match self.bad_luck.iter_mut().find(|(k, _)| k == f[1]) {
                    Some(slot) => slot.1 = entries,
                    None => self.bad_luck.push((f[1].to_string(), entries)),
                }
            }
            _ => panic!("{RESOURCE}: unknown line {}", f.join("\t")),
        }
    }

    fn build(&self) -> NpcDrops {
        let mut tables: Vec<DropTable> = Vec::new();
        for f in &self.table_lines {
            tables.push(DropTable::new(f[5], f[4], bool(f[2]), int(f[3])));
        }
        let count = tables.len();
        let table = |index: i32| -> TableId {
            assert!(index >= 0 && (index as usize) < count, "Index {index} out of bounds for length {count}");
            index as usize
        };
        for (i, t) in tables.iter_mut().enumerate() {
            for f in &self.entry_lines[i] {
                match f[0] {
                    "nothing" => t.add_drop(Drop {
                        kind: Kind::Nothing,
                        id: -1,
                        amount: 0,
                        weight: int(f[1]),
                        noted: false,
                        table: None,
                    }),
                    "item" => t.add_drop(Drop {
                        kind: Kind::Item,
                        id: int(f[1]),
                        amount: int(f[2]),
                        weight: int(f[3]),
                        noted: bool(f[4]),
                        table: None,
                    }),
                    "sub" => t.add_drop(Drop {
                        kind: Kind::Table,
                        id: -1,
                        amount: 0,
                        weight: int(f[2]),
                        noted: false,
                        table: Some(table(int(f[1]))),
                    }),
                    "accessor" => {
                        t.add_accessor(Accessor { npc_id: int(f[1]), numerator: int(f[2]), denominator: int(f[3]) })
                    }
                    other => panic!("{other}"),
                }
            }
        }
        tables.iter_mut().for_each(DropTable::seal);
        let mut by_npc: fastrsc_java::HashMap<i32, TableId> = fastrsc_java::HashMap::new();
        for (&npc, &t) in &self.npcs {
            by_npc.put(npc, table(t));
        }
        let mut sh: Vec<Option<TableId>> = Vec::new();
        for name in SHARED {
            let Some(&t) = self.shared.get(name) else {
                panic!("{RESOURCE}: variant {} has no shared {name}", self.key)
            };
            sh.push(if t < 0 { None } else { Some(table(t)) });
        }
        let set = |name: &str| self.sets.get(name).cloned().unwrap_or_else(|| panic!("{RESOURCE}: no {name}"));
        NpcDrops {
            arena: tables,
            tables: OrderedMap::from_hash_map(by_npc),
            boneless: set("boneless"),
            bat_boned: set("batBoned"),
            big_boned: set("bigBoned"),
            dragons: set("dragons"),
            ashes: set("ashes"),
            herb: sh[0],
            mega_rare: sh[1],
            rare: sh[2],
            ultra_rare: sh[3],
            rune: sh[4],
            dragon: sh[5],
            arrows_runes: sh[6],
            kbd_custom: sh[7],
            bad_luck: if self.bad_luck.is_empty() {
                None
            } else {
                Some(BadLuck { modifiers: OrderedMap::from_entries(self.bad_luck.clone()) })
            },
        }
    }
}

fn bool(s: &str) -> bool {
    match s {
        "true" => true,
        "false" => false,
        _ => panic!("{RESOURCE}: not a boolean: {s}"),
    }
}
