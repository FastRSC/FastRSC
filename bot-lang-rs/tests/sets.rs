//! Sets and Maps (coll.rs): what they read as JavaScript reads them, what they cost (a key found for the same whatever
//! the entries), what they keep, and the skip with one kept.

mod world;

use bot_lang::api::{BUDGET, STEP};
use bot_lang::{Bot, Machine, Program, Watch, Watched};
use world::{World, compile, refused, shown, started, tick};

#[test]
fn sets_and_maps_read_as_javascript_reads_them() {
    let (p, mut m, mut bot, mut host) = started(
        "let out = \"\";
const NaN = 0 / 0;
export function onTick(): Action {
    const s = new Set<unknown>([1, 2, 2, NaN, -0, 0, \"a\", \"a\", ItemId.LOGS, ItemId.LOGS]);
    const m = new Map([[\"a\", 1], [\"b\", 2], [\"a\", 3]]);
    const l = [1];
    const o = new Set([l, [1]]);
    out = `${s.size} ${s.has(NaN)} ${s.has(0)} ${s.has(-0)} ${s.has(\"a\")} ${s.has(ItemId.LOGS)} ${s.has(3)} ${[...s.keys()].length}`;
    out += `|${m.size} ${m.get(\"a\")} ${m.get(\"c\")} ${[...m.keys()]} ${[...m.values()]} ${m.has(\"b\")}`;
    out += `|${o.size} ${o.has(l)} ${o.has([1])}|`;
    for (const e of m) out += `${e[0]}=${e[1]};`;
    for (const x of new Set([\"x\", \"y\", \"x\"])) out += x;
    for (const e of new Set([7]).entries()) out += `${e}`;
    out += `|${new Set()} ${new Map()} ${new Map(m).get(\"b\")} ${new Set(m).size} ${[...new Set([3, 1, 3, 2])]}`;
    out += ` ${new Map(new Set([[1, 2]])).get(1)} ${[...m.entries()].length} ${s == s} ${new Set() == new Set()}`;
    return idle();
}
",
    );
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    assert_eq!(
        shown(&p, &m, &bot, &host, "out"),
        "6 true true true true true false 6|2 3 undefined a,b 3,2 true|2 true false|a=3;b=2;xy7,7\
         |[object Set] [object Map] 2 2 3,1,2 2 2 true false"
    );
}

#[test]
fn what_is_no_set_or_map_is_refused_where_it_is_written() {
    let head = "export function onTick(): Action {\n    ";
    let tail = "\n    return idle();\n}\n";
    for (code, says) in [
        ("const s = new Set([1]);\n    s.forEach(1 as never);", "Go through it with for…of."),
        ("const w = new WeakMap();", "WeakMap is not supported: use Map."),
        ("const w = new WeakSet();", "WeakSet is not supported: use Set."),
        ("const d = new Date();", "Only a Set or a Map is made with new"),
        ("const s = Set([1]);", "Make one with new Set(…)."),
        ("const s = new Set([1], [2]);", "new Set takes 0 to 1 argument."),
        ("const Set = 1;", "`Set` is built in: name it otherwise."),
    ] {
        let got = refused(&format!("{head}{code}{tail}"));
        assert!(got.contains(says), "{code}: {got}");
    }
}

#[test]
fn a_set_or_map_the_runtime_cannot_take_faults_where_it_is_used() {
    for (code, says) in [
        ("const s = new Set(5 as unknown as number[]);", "new Set takes a list, a Set or a Map."),
        ("const m = new Map([1, 2] as unknown as [number, number][]);", "new Map takes a list of [key, value] lists"),
        ("const n = bot.count(new Set([ItemId.LOGS]) as unknown as Items);", "The game takes a list, not a Set or Map"),
        (
            "const n = bot.count([new Set([ItemId.LOGS])] as unknown as Items);",
            "The game takes a list, not a Set or Map",
        ),
        ("const n = bot.count([[[new Map()]]] as unknown as Items);", "The game takes a list, not a Set or Map"),
        ("const c = bot.walk(new Set([1]) as unknown as number, 2);", "The game takes a list, not a Set or Map"),
        ("const x = (new Set([1]) as unknown as number[])[0];", "Only a list is indexed."),
        ("const x = (new Set([1]) as unknown as Map<number, number>).get(1);", "A Set has no get."),
    ] {
        let (p, mut m, mut bot, mut host) =
            started(&format!("export function onTick(): Action {{\n    {code}\n    return idle();\n}}\n"));
        let got = tick(&p, &mut m, &mut bot, &mut host).unwrap_or_default();
        assert!(got.contains(says), "{code}: {got}");
    }
}

/// What `has` costs on a Set of `n` things seen (`bot.npcs()`, each a handle of its own), seeking one of them or not;
/// or, with `n` 0, on a Set of 40 texts seeking a text of `len` characters: the CPU `bot.cpu` counts across it.
fn has_cost(n: u64, len: usize, found: bool) -> u32 {
    let src = format!(
        "let d = 0;
let size = 0;
export function onTick(): Action {{
    const seen = bot.npcs();
    let k = \"k\";
    while (k.length < {len}) k += k;
    const s = new Set<unknown>({n} > 0 ? seen : [\"a\", \"b\", k, ...[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37]]);
    size = s.size;
    const sought = {n} > 0 ? ({found} ? seen[{n} - 1] : 5) : ({found} ? k : k + \"x\");
    const before = bot.cpu.used();
    const x = s.has(sought);
    d = bot.cpu.used() - before;
    return idle();
}}
"
    );
    let p = compile(&src);
    let mut m = Machine::new();
    let mut host = World { x: 3.0, read: Vec::new(), npcs: n };
    let mut bot = m.start(&p, &mut host).expect("a start");
    let o = m.tick_within(&p, &mut bot, &mut host, false, BUDGET);
    assert!(o.error().is_none(), "{n}, {len}: {:?}", o.error());
    let size: u64 = shown(&p, &m, &bot, &host, "size").parse().expect("a number");
    assert_eq!(size, if n > 0 { n } else { 40 });
    let d: f64 = shown(&p, &m, &bot, &host, "d").parse().expect("a number");
    d.round() as u32
}

#[test]
fn has_costs_the_same_whatever_the_entries_and_a_text_key_by_its_length() {
    let one = has_cost(1, 0, true);
    // The most a tick can make: 2^12 entries, its things answered and its entries made within the budget.
    for n in [1, 2, 64, 1 << 12] {
        for found in [true, false] {
            assert_eq!(has_cost(n, 0, found), one, "{n} entries, found {found}");
        }
    }
    // A text key: a step per 16 of its characters, hashed and compared, whatever the entries.
    for found in [true, false] {
        assert_eq!(has_cost(0, 16, found), one);
        assert_eq!(has_cost(0, 64, found), one + 4 * STEP);
        assert_eq!(has_cost(0, 4096, found), one + 256 * STEP);
    }
}

const SEEN: &str = "let seen = new Set<number>();
export function onTick(): Action {
    const x = bot.x;
    if (!seen.has(x)) seen = new Set([...seen, x]);
    return bot.walk(seen.size, 0);
}
";

/// A tick watched: whether it changed a variable, and what it sent.
fn watched(p: &Program, m: &mut Machine<u32>, bot: &mut Bot<u32>, host: &mut World, watch: &mut Watch) -> (bool, u32) {
    watch.clear();
    let o = m.tick_within(p, bot, &mut Watched { host, watch }, false, BUDGET);
    assert!(o.error().is_none(), "{:?}", o.error());
    (o.changed, o.sent()[0].packet)
}

#[test]
fn a_kept_set_read_keeps_the_skip_exact_and_one_made_again_runs_the_next_tick() {
    let (p, mut m, mut bot, mut host) = started(SEEN);
    let mut watch = Watch::new();
    // Its first tick makes the Set: the next runs.
    assert_eq!(watched(&p, &mut m, &mut bot, &mut host, &mut watch), (true, 1));
    // Read and not made again: skipped while bot.x is as it was, and a tick run anyway decides the same.
    assert_eq!(watched(&p, &mut m, &mut bot, &mut host, &mut watch), (false, 1));
    assert!(!watch.changed(&mut host));
    assert_eq!(watched(&p, &mut m, &mut bot, &mut host, &mut watch), (false, 1));
    host.x = 4.0;
    assert!(watch.changed(&mut host));
    assert_eq!(watched(&p, &mut m, &mut bot, &mut host, &mut watch), (true, 2));
    host.x = 3.0;
    assert!(watch.changed(&mut host));
    assert_eq!(watched(&p, &mut m, &mut bot, &mut host, &mut watch), (false, 2));
    assert_eq!(shown(&p, &m, &bot, &host, "seen"), "[object Set]");
    // What it keeps: the Set's own record, two keys, an index of four slots, as a list's items count.
    assert_eq!(bot.kept(), bot_lang::api::OBJ_BYTES + 2 * 16 + 4 * 8);
}

#[test]
fn a_kept_set_or_map_outlives_an_edit_and_a_tick_undone_puts_it_back() {
    let (p, mut m, mut bot, mut host) = started(
        "let seen = new Map<string, number>([[\"a\", 1]]);
let tag = \"\";
export function onTick(): Action {
    seen = new Map([...seen, [`x${bot.x}`, bot.x]]);
    tag = [...seen.keys()].join2();
    return idle();
}
"
        .replace("[...seen.keys()].join2()", "`${[...seen.keys()]}`")
        .as_str(),
    );
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    assert_eq!(shown(&p, &m, &bot, &host, "tag"), "a,x3");
    // Edited: the variable kept, the Map itself, its text keys its own.
    let edited = compile(
        "let seen = new Map<string, number>();
let tag = \"\";
export function onTick(): Action {
    tag = `${seen.get(\"x3\")} ${seen.get(\"a\")} ${seen.has(\"b\")} ${seen.size}`;
    return idle();
}
",
    );
    let mut again = m.restart(&edited, &mut host, &p, &bot).expect("a restart");
    assert_eq!(tick(&edited, &mut m, &mut again, &mut host), None);
    assert_eq!(shown(&edited, &m, &again, &host, "tag"), "3 1 false 2");
    // A tick past its limit undone: the Map as it was.
    host.x = 5.0;
    let kept = bot.kept();
    let o = m.tick_within(&p, &mut bot, &mut host, false, 20);
    assert!(o.over);
    m.undo(&mut bot);
    assert_eq!(bot.kept(), kept);
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    assert_eq!(shown(&p, &m, &bot, &host, "tag"), "a,x3,x5");
}

#[test]
fn a_set_deleted_down_is_packed_so_that_a_walk_of_it_is_of_its_entries() {
    // Grown as far as kept bytes allow, deleted down to one, then gone through each tick.
    let (p, mut m, mut bot, mut host) = started(
        "let s = new Set<number>();
let n = 0;
let phase = 0;
let walk = 0;
export function onTick(): Action {
    if (phase == 0) {
        let i = 0;
        while (i < 500) { s.add(n); n += 1; i += 1; }
        if (n == 1500) { phase = 1; }
    } else if (phase == 1) {
        let i = 0;
        while (i < 500 && n > 1) { n -= 1; s.delete(n); i += 1; }
        if (n == 1) { phase = 2; }
    } else {
        const before = bot.cpu.used();
        for (const x of s) {}
        const a = [...s];
        const b = new Set(s);
        walk = bot.cpu.used() - before;
    }
    return idle();
}
",
    );
    for _ in 0..3 {
        assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    }
    let grown = bot.kept();
    for _ in 0..3 {
        assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    }
    assert_eq!(shown(&p, &m, &bot, &host, "phase"), "2");
    // Its places packed away as it was deleted: it keeps what a Set of one keeps.
    assert!(bot.kept() < grown / 50, "kept {} of {grown}", bot.kept());
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    let walk: u32 = shown(&p, &m, &bot, &host, "walk").parse().expect("a number");
    assert!(walk < 40 * STEP, "a walk of one entry charged {walk}");
}

#[test]
fn a_pack_while_a_for_of_goes_through_waits_for_its_end_and_an_undone_tick_puts_it_back() {
    let (p, mut m, mut bot, mut host) = started(
        "let s = new Set<number>([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19]);
let out = \"\";
export function onTick(): Action {
    if (bot.x == 5) {
        let i = 0;
        while (i < 15) { s.delete(i); i += 1; }
        while (true) {}
    }
    if (bot.x == 4) {
        // Deleted as it goes: each later entry still reached.
        for (const x of s) { if (x < 16) { s.delete(x); } else { out += `${x},`; } }
        out += `|${[...s]} ${s.has(17)} ${s.has(3)} ${s.size}`;
        return idle();
    }
    out = `${[...s]}`;
    return idle();
}
",
    );
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    let all = shown(&p, &m, &bot, &host, "out");
    let kept = bot.kept();
    // Fifteen deleted, packed past the tenth, then past its limit: undone, the Set as it was.
    host.x = 5.0;
    let o = m.tick_within(&p, &mut bot, &mut host, false, 2000);
    assert!(o.over);
    m.undo(&mut bot);
    assert_eq!(bot.kept(), kept);
    host.x = 3.0;
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    assert_eq!(shown(&p, &m, &bot, &host, "out"), all);
    host.x = 4.0;
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    assert_eq!(shown(&p, &m, &bot, &host, "out"), format!("{all}16,17,18,19,|16,17,18,19 true false 4"));
    assert!(bot.kept() < kept, "packed at the for…of's end");
}
