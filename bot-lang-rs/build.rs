//! The fixed sets of names src/sets.rs numbers, read from the lab's declarations: each set's names in the order they
//! are declared, both realms' (Kimchi's added after), written to `$OUT_DIR/sets.rs` as `NAMES`, a list a set in
//! `Set`'s order. A set read in any other form fails the build.

use std::env;
use std::fs;
use std::path::PathBuf;

const SCRIPTS: &str = "../web/frontend/src/lab/bots/scripts/";

/// Where a set's names are declared, in `Set`'s order: an alias of string literals (`type Realm = "radium" | …;`), the
/// members of an interface in each file named (`interface Skills {…}`), or a `kind`: a route step's
/// (`RouteStepOf<"walk">`), then a thing's or a def's (`readonly kind: "npc";`).
enum From {
    Alias(&'static str),
    Members(&'static str, &'static [&'static str]),
    Kinds,
}

const SETS: &[(&str, From)] = &[
    ("Realm", From::Alias("Realm")),
    ("CombatStyle", From::Alias("CombatStyle")),
    ("EquipmentStat", From::Alias("EquipmentStat")),
    ("Skill", From::Members("Skills", &["bot.d.ts", "kimchi.d.ts:KimchiSkills"])),
    ("Kind", From::Kinds),
    ("QuestName", From::Members("QuestNames", &["defs/quests.d.ts", "defs/kimchi/quests.d.ts"])),
    ("ItemName", From::Members("ItemNames", &["defs/items.d.ts", "defs/kimchi/items.d.ts"])),
    ("NpcName", From::Members("NpcNames", &["defs/npcs.d.ts", "defs/kimchi/npcs.d.ts"])),
    ("SceneryName", From::Members("SceneryNames", &["defs/scenery.d.ts", "defs/kimchi/scenery.d.ts"])),
    ("WallName", From::Members("WallNames", &["defs/walls.d.ts"])),
    ("PrayerName", From::Members("PrayerNames", &["defs/prayers.d.ts"])),
    ("SpellName", From::Members("SpellNames", &["defs/spells.d.ts"])),
];

fn read(file: &str) -> String {
    let path = format!("{SCRIPTS}{file}");
    println!("cargo:rerun-if-changed={path}");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The string literals of `text`, in order; a backslash in one is a form not read.
fn literals(text: &str, what: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('"') {
        let close = rest[open + 1..].find('"').unwrap_or_else(|| panic!("{what}: an unclosed string"));
        let s = &rest[open + 1..open + 1 + close];
        assert!(!s.contains('\\'), "{what}: {s:?} has an escape");
        out.push(s.to_owned());
        rest = &rest[open + close + 2..];
    }
    out
}

fn alias(text: &str, name: &str) -> Vec<String> {
    let start = text.find(&format!("\ntype {name} =")).unwrap_or_else(|| panic!("no type {name}"));
    let body = &text[start..];
    let end = body.find(';').unwrap_or_else(|| panic!("type {name} has no end"));
    let body = &body[body.find('=').expect("=") + 1..end];
    assert!(
        body.split('|').all(|x| x.trim().is_empty() || x.trim().starts_with('"')),
        "type {name} is not a union of string literals"
    );
    literals(body, name)
}

fn members(text: &str, name: &str) -> Vec<String> {
    let open = format!("interface {name} {{");
    let mut out = Vec::new();
    let mut lines = text.lines();
    let mut found = false;
    while let Some(line) = lines.next() {
        if line != open {
            continue;
        }
        found = true;
        for line in lines.by_ref() {
            if line == "}" {
                break;
            }
            let Some(member) = line.strip_prefix("    readonly ") else { continue };
            let key = member.split_once(':').unwrap_or_else(|| panic!("{name}: {line:?}")).0;
            if let Some(quoted) = key.strip_prefix('"') {
                let s = quoted.strip_suffix('"').unwrap_or_else(|| panic!("{name}: {line:?}"));
                assert!(!s.contains('\\') && !s.contains('"'), "{name}: {line:?} has an escape");
                out.push(s.to_owned());
            } else {
                assert!(key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "{name}: {line:?}");
                out.push(key.to_owned());
            }
        }
    }
    assert!(found, "no interface {name}");
    out
}

fn main() {
    let mut out = String::from("pub(crate) static NAMES: [&[&str]; ");
    out.push_str(&format!("{}] = [\n", SETS.len()));
    for (set, from) in SETS {
        let names = match from {
            From::Alias(name) => alias(&read("bot.d.ts"), name),
            From::Members(name, files) => files
                .iter()
                .flat_map(|f| {
                    let (file, name) = f.split_once(':').unwrap_or((f, name));
                    members(&read(file), name)
                })
                .collect(),
            From::Kinds => {
                let text = read("bot.d.ts");
                let mut kinds = Vec::new();
                for (i, _) in text.match_indices("RouteStepOf<\"") {
                    let rest = &text[i + "RouteStepOf<".len()..];
                    kinds.extend(literals(&rest[..rest.find('>').expect(">")], "RouteStepOf"));
                }
                for (i, _) in text.match_indices("    readonly kind: \"") {
                    let rest = &text[i..];
                    kinds.extend(literals(&rest[..rest.find(';').expect(";")], "kind"));
                }
                kinds
            }
        };
        let mut seen = std::collections::HashSet::new();
        let names: Vec<String> = names.into_iter().filter(|n| seen.insert(n.clone())).collect();
        assert!(!names.is_empty() && names.len() <= u16::MAX as usize, "{set}: {} names", names.len());
        out.push_str(&format!("    // {set}\n    &{names:?},\n"));
    }
    out.push_str("];\n");
    let dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    fs::write(dir.join("sets.rs"), out).expect("sets.rs written");
}
