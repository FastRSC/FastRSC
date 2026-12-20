//! The migrations (src/migrate.rs): each over its fixture, tests/migrations/<n>-<name>/before.ts to after.ts, and
//! again over its own output, which it leaves as it is unless it rescales numbers; the scripts they leave alone; and
//! the repo's scripts and library, which are at the latest version.

use std::fs;
use std::path::{Path, PathBuf};

use bot_lang_compile::migrate::{API_VERSION, MIGRATIONS, Migrated, Stuck, apply, migrate};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/migrations");
/// The repo's scripts: the lab's, with the library, and the harness's.
const SCRIPTS: &[&str] = &[
    concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/frontend/src/lab/bots/scripts"),
    concat!(env!("CARGO_MANIFEST_DIR"), "/../harness/scripts"),
];

/// Each migration's fixture folder, by the version it takes a script to.
fn fixtures() -> Vec<(u32, PathBuf)> {
    let mut found: Vec<(u32, PathBuf)> = fs::read_dir(FIXTURES)
        .expect("tests/migrations")
        .map(|e| e.expect("an entry").path())
        .map(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).expect("a name").to_owned();
            let n = name.split('-').next().and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("{name}: <n>-<name>"));
            (n, p)
        })
        .collect();
    found.sort();
    found
}

fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn each_migration_has_its_fixture() {
    let versions: Vec<u32> = fixtures().iter().map(|(n, _)| *n).collect();
    assert_eq!(versions, (1..=API_VERSION).collect::<Vec<_>>());
}

#[test]
fn each_migration_rewrites_its_fixture_and_leaves_its_output_as_it_is() {
    for (n, dir) in fixtures() {
        let m = &MIGRATIONS[n as usize - 1];
        let before = read(&dir.join("before.ts"));
        let after = read(&dir.join("after.ts"));
        let (out, places) = apply(m, &before, n - 1).unwrap_or_else(|e| panic!("{}: {e:?}", m.note));
        assert_eq!(out, after, "{}", m.note);
        assert!(places > 0, "{}", m.note);
        if !m.rescales {
            assert_eq!(apply(m, &after, n - 1), Ok((after.clone(), 0)), "{}: again", m.note);
        }
    }
}

#[test]
fn a_script_is_taken_through_each_migration_after_its_version() {
    let text = "export function onTick() {\n    return bot.wallAt(1, 2) && bot.walls.length;\n}\n";
    let m = migrate(text, 0).expect("migrated");
    assert_eq!(m.text, "export function onTick() {\n    return bot.wallsAt(1, 2)[0] && bot.walls().length;\n}\n");
    assert_eq!(m.changes, vec![(0, 1), (1, 1)]);
    // Written at version 1, its bot.wallAt is not the old one: only the later migration reads it.
    assert_eq!(migrate(text, 1).expect("migrated").changes, vec![(1, 1)]);
    let current = Migrated { text: text.to_owned(), changes: Vec::new() };
    assert_eq!(migrate(text, API_VERSION), Ok(current));
}

fn stuck(text: &str) -> (u32, String, String) {
    let e: Stuck = migrate(text, 0).expect_err("stuck");
    let units: Vec<u16> = text.encode_utf16().collect();
    (e.version, String::from_utf16_lossy(&units[e.at as usize..e.end as usize]), e.message)
}

#[test]
fn a_script_a_migration_cannot_rewrite_is_left_as_it_is_and_named() {
    assert_eq!(stuck("const f = bot.wallAt;"), (0, "bot.wallAt".to_owned(), "bot.wallAt not called".to_owned()));
    assert_eq!(stuck("const w = bot[\"wallAt\"](1, 2);").2, "`bot` used other than as bot.name");
    assert_eq!(stuck("type N = typeof bot.npcs;"), (1, "bot.npcs".to_owned(), "typeof bot.npcs".to_owned()));
    assert_eq!(stuck("const b = bot;"), (0, "bot".to_owned(), "`bot` used other than as bot.name".to_owned()));
    assert_eq!(stuck("function f(bot: Bot) {}"), (0, "bot".to_owned(), "`bot` declared".to_owned()));
    let (v, _, why) = stuck("const x = (;");
    assert_eq!((v, why.starts_with("Does not parse: ")), (0, true), "{why}");
    // Not at the start: where the error is, in UTF-16, past the text before it.
    assert_eq!(stuck("// é\nconst f = bot.wallAt;").1, "bot.wallAt");
    // A rewrite that would not parse: `bot.npcs = x` has no call to assign to.
    assert_eq!(stuck("bot.npcs = [];").2, "Cannot be rewritten here");
    assert_eq!(migrate("x", API_VERSION + 1).expect_err("later").message, "Written for a later API");
}

#[test]
fn a_script_with_nothing_to_rewrite_is_as_it_was() {
    let text = "export function onTick() {\n    return bot.sceneryAt(1, 2) && bot.npc(3);\n}\n";
    assert_eq!(migrate(text, 0), Ok(Migrated { text: text.to_owned(), changes: Vec::new() }));
}

/// The repo's scripts and the library are written against the latest version: no migration has anything left to change
/// in them.
#[test]
fn the_repos_scripts_and_library_are_at_the_latest_version() {
    let mut checked = 0;
    for e in SCRIPTS.iter().flat_map(|d| fs::read_dir(d).expect("the scripts")) {
        let p = e.expect("an entry").path();
        let name = p.file_name().and_then(|n| n.to_str()).expect("a name");
        if !name.ends_with(".ts") || name.ends_with(".d.ts") {
            continue;
        }
        let text = read(&p);
        let m = migrate(&text, 0).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(m.changes, Vec::new(), "{name}: cargo run --example migrate -- 0 <its path>");
        checked += 1;
    }
    assert!(checked > 1, "the scripts");
}
