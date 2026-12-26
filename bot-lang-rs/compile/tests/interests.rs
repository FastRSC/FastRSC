//! The interests a program derives (bot_lang's interest.rs): each shipped script's, and the rules on small programs.

use bot_lang::Program;
use bot_lang::interest::{self, Interests};
use bot_lang_compile::{Files, compile};
use std::path::PathBuf;

fn interests_of(files: &Files, entry: &str) -> Interests {
    let c = compile(files, entry).unwrap_or_else(|e| panic!("{entry}: {e:?}"));
    Program::load(&c.ir_json()).expect("its IR loads").interests()
}

fn script(body: &str) -> Interests {
    let mut files = Files::new();
    files.insert("main.ts".into(), format!("{body}\n"));
    interests_of(&files, "main.ts")
}

fn on_tick(body: &str) -> Interests {
    script(&format!("export function onTick(): Action {{\n{body}\n}}"))
}

#[test]
fn each_shipped_script_derives_what_it_reads() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/frontend/src/lab/bots/scripts");
    let mut files = Files::new();
    let mut scripts = Vec::new();
    for e in std::fs::read_dir(&dir).expect("the shipped scripts") {
        let path = e.expect("an entry").path();
        let name = path.file_name().expect("a name").to_string_lossy().into_owned();
        if !name.ends_with(".ts") || name.ends_with(".d.ts") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a script");
        if bot_lang_compile::is_runnable(&text) {
            scripts.push(format!("scripts/{name}"));
        }
        files.insert(format!("scripts/{name}"), text);
    }
    scripts.sort();
    let got: Vec<(String, Vec<&str>)> = scripts
        .iter()
        .map(|s| (s.trim_start_matches("scripts/").to_owned(), interest::names(interests_of(&files, s))))
        .collect();
    // Every script that buys a tool with `buyOne` picks the coins up that it lacks where they lie (library.ts
    // `earnCoins`); the shopper takes its coins from the bank.
    let want: Vec<(String, Vec<&str>)> = [
        ("fighter.ts", vec!["npcs", "ground"]),
        ("fishcook.ts", vec!["npcs", "ground"]),
        ("fisher.ts", vec!["npcs", "ground"]),
        ("harvest.ts", vec!["npcs", "ground"]),
        ("lootrun.ts", vec!["npcs", "ground"]),
        ("miner.ts", vec!["npcs", "ground"]),
        ("oreminer.ts", vec!["npcs", "ground"]),
        ("powerchopper.ts", vec!["npcs", "ground"]),
        ("processor.ts", vec!["npcs", "ground"]),
        ("shopper.ts", vec!["npcs"]),
        ("stallthief.ts", vec!["npcs"]),
        ("woodcutter.ts", vec!["npcs", "ground"]),
    ]
    .into_iter()
    .map(|(s, i)| (s.to_owned(), i))
    .collect();
    assert_eq!(got, want);
}

#[test]
fn an_opponent_only_tested_is_the_bots_own_fight() {
    for tested in [
        "if (bot.playerOpponent) return idle(); return done();",
        "return !bot.opponent && !bot.playerOpponent ? idle() : done();",
        "return (bot.opponent ?? bot.playerOpponent) ? idle() : done();",
        "return (bot.opponent ?? bot.playerOpponent) != undefined ? idle() : done();",
        "while (bot.playerOpponent) { return idle(); } return done();",
    ] {
        assert_eq!(on_tick(tested), 0, "{tested}");
    }
    for read in [
        "const p = bot.playerOpponent; return p ? idle() : done();",
        "return bot.playerOpponent?.name == \"x\" ? idle() : done();",
        "return (bot.opponent ?? bot.playerOpponent)?.x == 1 ? idle() : done();",
        "return bot.playerOpponent == bot.player(\"x\") ? idle() : done();",
    ] {
        assert_eq!(on_tick(read) & interest::PLAYERS, interest::PLAYERS, "{read}");
    }
    assert_eq!(on_tick("return bot.opponent ? bot.attack(bot.opponent) : done();"), interest::NPCS);
}

#[test]
fn facts_and_commands_set_their_kinds() {
    assert_eq!(on_tick("return bot.players().length > 0 ? idle() : done();"), interest::PLAYERS | interest::SOCIAL);
    assert_eq!(on_tick("return bot.nearestPlayer ? idle() : done();"), interest::PLAYERS);
    assert_eq!(on_tick("return bot.messages.length > 0 ? idle() : done();"), 0, "the server's lines");
    assert_eq!(on_tick("return bot.heardAt(\"x\") || bot.idleLogoutAt ? idle() : done();"), 0);
    assert_eq!(on_tick("return bot.groundItems().length > 0 ? idle() : done();"), interest::GROUND);
    assert_eq!(on_tick("return bot.npcs().length > 0 ? idle() : done();"), interest::NPCS);
    assert_eq!(on_tick("const g = bot.nearestGroundItem(ItemId.COINS); return g ? bot.take(g) : done();"), {
        interest::GROUND | interest::NPCS
    });
    assert_eq!(on_tick("return bot.walk(1, 2);"), 0, "a walk of the script's own tiles reads no one");
    assert_eq!(on_tick("return bot.privateMessages.length > 0 ? bot.privateMessage(\"Pal\", \"hi\") : idle();"), {
        interest::CHAT
    });
    assert_eq!(on_tick("return bot.tradeWindow ? bot.acceptTrade() : idle();"), interest::REQUESTS);
    let trades = "const p = bot.player(\"Pal\"); return p && bot.tradeRequests.length > 0 ? bot.tradeWith(p) : idle();";
    assert_eq!(on_tick(trades), interest::REQUESTS | interest::PLAYERS);
    assert_eq!(on_tick("return bot.count(ItemId.COINS) > 0 ? bot.logout() : idle();"), 0);
}

#[test]
fn only_code_that_can_run_counts() {
    let unused = "function never(): Action { return bot.players().length > 0 ? idle() : done(); }\n";
    assert_eq!(script(&format!("{unused}export function onTick(): Action {{ return idle(); }}")), 0);
    let called = "function look(): Action { return bot.nearestPlayer ? idle() : done(); }\n";
    assert_eq!(script(&format!("{called}export function onTick(): Action {{ return look(); }}")), interest::PLAYERS);
    let top = "const n = bot.players().length;\nexport function onTick(): Action { return n > 0 ? idle() : done(); }";
    assert_eq!(script(top), interest::PLAYERS | interest::SOCIAL, "the top level runs");
}
