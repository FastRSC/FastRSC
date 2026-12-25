//! The migrations (src/migrate.rs): each over its fixture, tests/migrations/<n>-<name>/before.ts to after.ts, and
//! again over its own output, which it leaves as it is unless it rescales numbers, or, for one that only retires names,
//! stuck.ts, which it leaves stuck where and as stuck.txt says; the scripts they leave alone; and the repo's scripts
//! and library, which are at the latest version.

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
        if dir.join("stuck.ts").is_file() {
            let text = read(&dir.join("stuck.ts"));
            let want = read(&dir.join("stuck.txt"));
            let (at, why) = want.trim_end().split_once(": ").unwrap_or_else(|| panic!("{}: <text>: <why>", m.note));
            let e = apply(m, &text, n - 1).expect_err(m.note);
            let units: Vec<u16> = text.encode_utf16().collect();
            let got = String::from_utf16_lossy(&units[e.at as usize..e.end as usize]);
            assert_eq!((e.version, got.as_str(), e.message.as_str()), (n - 1, at, why), "{}", m.note);
            continue;
        }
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

#[test]
fn the_librarys_open_bank_is_the_bots_and_its_import_goes() {
    let open = "import {Bank, openBank} from \"@fastrsc/library\";\nexport function onTick() {\n    return \
                openBank(Bank.DRAYNOR);\n}\n";
    let opened = "import {Bank} from \"@fastrsc/library\";\nexport function onTick() {\n    return \
                  bot.openBank(Bank.DRAYNOR);\n}\n";
    assert_eq!(migrate(open, 6).map(|m| m.text), Ok(opened.to_owned()));
    let both = "import {openBank, packed} from \"@fastrsc/library\";\nexport function onTick() {\n    return \
                packed([ItemId.LOBSTER]) > 0 ? openBank() : idle();\n}\n";
    let rewritten = "export function onTick() {\n    return bot.count([ItemId.LOBSTER], {worn: false}) > 0 ? \
                     bot.openBank() : idle();\n}\n";
    assert_eq!(migrate(both, 6).map(|m| m.text), Ok(rewritten.to_owned()));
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
    let banks =
        "import {bankDeposit, walkTo} from \"@fastrsc/library\";\nexport function onTick() {\n    return idle();\n}\n";
    assert_eq!(
        stuck(banks),
        (6, "bankDeposit".to_owned(), "bankDeposit: banking is bot.ensureLoadout(loadout) now".to_owned())
    );
    let arrives =
        "export function onTick() {\n    const r = bot.route(1, 2);\n    return r?.arrives ? idle() : done();\n}\n";
    assert_eq!(stuck(arrives), (6, "r?.arrives".to_owned(), "a route step's arrives is gone".to_owned()));
    let peer = "export function onTick() {\n    return bot.botMemory(\"a\")?.n ? idle() : done();\n}\n";
    assert_eq!(
        stuck(peer),
        (9, "bot.botMemory".to_owned(), "bot.botMemory is gone: share through bot.worldMemory".to_owned())
    );
    let passed = "import {walkTo} from \"@fastrsc/library\";\nconst go = walkTo;\n";
    assert_eq!(stuck(passed), (8, "walkTo".to_owned(), "walkTo not called".to_owned()));
    // A script's own `have` is not the library's.
    let own = "function have(): number {\n    return 1;\n}\nconst n = have();\n";
    assert_eq!(migrate(own, 6).map(|m| m.text), Ok(own.to_owned()));
}

/// `text` through the memory migration alone, at its version.
fn memories(text: &str) -> Result<String, String> {
    let v = MIGRATIONS.iter().position(|m| m.covers.contains(&"BotMemory.get")).expect("the memory migration") as u32;
    match apply(&MIGRATIONS[v as usize], text, v) {
        Ok((out, _)) => Ok(out),
        Err(e) => {
            let units: Vec<u16> = text.encode_utf16().collect();
            Err(format!("{}: {}", String::from_utf16_lossy(&units[e.at as usize..e.end as usize]), e.message))
        }
    }
}

#[test]
fn a_memory_is_read_and_written_as_an_object() {
    for (old, new) in [
        ("x = bot.memory.get(k);", "x = bot.memory[k];"),
        ("x = (bot.memory).get<number>(k);", "x = (bot.memory)[k];"),
        ("x = !bot.memory.has(a || b);", "x = !((a || b) in bot.memory);"),
        (
            "x = bot.memory.keys(); y = bot.memory.size;",
            "x = Object.keys(bot.memory); y = Object.keys(bot.memory).length;",
        ),
        ("bot.memory.set(k, bot.memory.get(j));", "bot.memory[k] = bot.memory[j];"),
        ("if (a) bot.memory.delete(k);", "if (a) delete bot.memory[k];"),
        ("bot.memory.clear();", "for (const key of Object.keys(bot.memory)) delete bot.memory[key];"),
        (
            "{\n  bot.memory.set(a, 1).set(b, 2).set(c, 3);\n}",
            "{\n  bot.memory[a] = 1;\n  bot.memory[b] = 2;\n  bot.memory[c] = 3;\n}",
        ),
        (
            "x = memory.world.get(k) ?? memory.world.size;",
            "x = bot.worldMemory[k] ?? Object.keys(bot.worldMemory).length;",
        ),
        ("memory.world.getAndSet(k, v);", "bot.worldMemory[k] = v;"),
        ("memory.world.incrementAndGet(`n${i}`);", "bot.worldMemory[`n${i}`] = (bot.worldMemory[`n${i}`] ?? 0) + 1;"),
        ("memory.world.getAndAdd(k, n);", "bot.worldMemory[k] = (bot.worldMemory[k] ?? 0) + n;"),
        ("x = memory.of(n)!.get(k);", "x = bot.botMemory(n)![k];"),
        ("x = memory.of(\"a\")!.size;", "x = Object.keys(bot.botMemory(\"a\")!).length;"),
        ("const u = memory.user; u.getAndAdd(k, 1);", "const u = bot.userMemory; u.getAndAdd(k, 1);"),
        ("x = memory.user.keys().length;", "x = bot.userMemory.keys().length;"),
        // A script's own `memory` is none of these.
        ("const memory = new Map(); memory.set(k, 1);", "const memory = new Map(); memory.set(k, 1);"),
    ] {
        assert_eq!(memories(old).as_deref(), Ok(new), "{old}");
        assert_eq!(memories(new).as_deref(), Ok(new), "{new}: again");
    }
}

#[test]
fn a_memory_method_whose_answer_the_object_has_not_is_stuck() {
    for (text, at, why) in [
        (
            "x = bot.memory.set(k, 1);",
            "bot.memory.set(k, 1)",
            "bot.memory.set(…) answers here: write it with bot.memory[key]",
        ),
        (
            "if (bot.memory.delete(k)) f();",
            "bot.memory.delete(k)",
            "bot.memory.delete(…) answers here: write it with bot.memory[key]",
        ),
        (
            "x = memory.world.getAndIncrement(k);",
            "memory.world.getAndIncrement(k)",
            "memory.world.getAndIncrement(…) answers here: write it with bot.worldMemory[key]",
        ),
        (
            "memory.world.getAndIncrement(f());",
            "memory.world.getAndIncrement(f())",
            "memory.world.getAndIncrement(…): write it with bot.worldMemory[key]",
        ),
        (
            "memory.world.compareAndSet(k, 1, 2);",
            "memory.world.compareAndSet(k, 1, 2)",
            "memory.world.compareAndSet(…): write it with bot.worldMemory[key]",
        ),
        (
            "if (a) memory.world.setIfAbsent(k, 1); else b();",
            "memory.world.setIfAbsent(k, 1)",
            "memory.world.setIfAbsent(…): write it with bot.worldMemory[key]",
        ),
        (
            "if (a) bot.memory.set(a, 1).set(b, 2);",
            "bot.memory.set(a, 1).set(b, 2);",
            "bot.memory.set(…).set(…) outside a block",
        ),
        (
            "x = bot.memory.keys(\"k\");",
            "bot.memory.keys(\"k\")",
            "bot.memory.keys(prefix): filter Object.keys(bot.memory) by the prefix",
        ),
        (
            "x = memory.user.keys(\"k\");",
            "memory.user.keys(\"k\")",
            "memory.user.keys(prefix): filter bot.userMemory.keys() by the prefix",
        ),
        ("x = memory.of(n)?.has(k);", "memory.of(n)?.has(k)", "memory.of(…)?.has(…): test bot.botMemory(name) first"),
        ("x = memory.of(n).get?.(k);", "memory.of(n).get?.(k)", "Cannot be rewritten here"),
        ("x = memory.of(n)?.size;", "memory.of(n)?.size", "memory.of(…)?.size: test bot.botMemory(name) first"),
        ("const p = memory.of(n);", "memory.of", "memory.of(…) used whole: use bot.botMemory(name), an object"),
        ("f(memory.world);", "memory.world", "memory.world used whole: use bot.worldMemory, an object"),
        ("const m = bot.memory;", "bot.memory", "bot.memory used whole: an object now, not a Map"),
        ("const g = bot.memory.get;", "bot.memory.get", "bot.memory.get not called"),
        ("const m = memory;", "memory", "`memory` used other than as memory.world, memory.user, memory.of(name)"),
        ("let m: WorldMemory;", "WorldMemory", "The type WorldMemory: Memory now"),
    ] {
        assert_eq!(memories(text), Err(format!("{at}: {why}")), "{text}");
    }
}

#[test]
fn a_script_with_nothing_to_rewrite_is_as_it_was() {
    let text = "export function onTick() {\n    return bot.sceneryAt(1, 2) && bot.npc(3);\n}\n";
    assert_eq!(migrate(text, 0), Ok(Migrated { text: text.to_owned(), changes: Vec::new() }));
}

/// The repo's scripts and the library are written against the latest version, which they record by being in the repo:
/// no migration has anything left to change in them. One that rescales numbers is not asked, as it rescales a script of
/// the latest version too, which its version keeps it from.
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
        for (v, m) in MIGRATIONS.iter().enumerate().filter(|(_, m)| !m.rescales) {
            let (_, n) = apply(m, &text, v as u32).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(n, 0, "{name}: {} (cargo run --example migrate -- {v} <its path>)", m.note);
        }
        checked += 1;
    }
    assert!(checked > 1, "the scripts");
}

/// The engine the backbone hosts runs the compiler's API (`HostedBots.API`): a migration raises both, or the website
/// refuses every compile as `compiler_unavailable`.
#[test]
fn the_hosted_engines_api_is_the_compilers() {
    let path =
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../backbone/src/main/java/fastrsc/backbone/admin/HostedBots.java");
    let java = std::fs::read_to_string(path).expect("HostedBots.java");
    let api = java
        .lines()
        .find_map(|l| l.trim().strip_prefix("public static final int API = ")?.strip_suffix(';'))
        .expect("HostedBots.API");
    assert_eq!(api.parse::<u32>(), Ok(API_VERSION), "HostedBots.API is migrate.rs's API_VERSION");
}

/// The Rust backbone's `hosted_bots::API`, which the Rust deployment's sweep, website and admin API read, is the
/// compiler's API too.
#[test]
fn the_rust_backbones_api_is_the_compilers() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rust/backbone/src/hosted_bots.rs");
    let rust = std::fs::read_to_string(path).expect("hosted_bots.rs");
    let api = rust
        .lines()
        .find_map(|l| l.trim().strip_prefix("pub const API: i32 = ")?.strip_suffix(';'))
        .expect("hosted_bots::API");
    assert_eq!(api.parse::<u32>(), Ok(API_VERSION), "rust/backbone's hosted_bots::API is migrate.rs's API_VERSION");
}
