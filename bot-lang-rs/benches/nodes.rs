//! What a unit of work costs: scripts written to spend a tick's whole budget (api.rs `BUDGET`) on one kind of node or
//! charge each, run against a host that answers at once, so that the time is the runtime's. Per script: the units the
//! tick charged, its time, the time a unit, and the scratch the machine held after it. The `big` scripts first grow an
//! operand (a list, text) with a few nodes, then spend the rest on one node kind over it: their time is what one node
//! can cost. The `dag` scripts grow a list of itself twice over (`a = [a, a]`), each level doubling the items a
//! traversal visits: what going through one costs, item by item. The `memory` scripts' time takes in what the host does
//! after the tick: the bot's memory saved, its requests of `bot.userMemory` done. docs/bot-lang-work.md has the units'
//! calibration.
//!
//!   cargo bench --bench nodes [-- <script substring | =script>...] [--reps N] [--warm N] [--tsv <path>]
//!
//! `--warm` runs each script N times untimed first: the first tick of a process meets its allocator empty and its core
//! at the governor's lowest clock, which a host running bots for hours does not.
//!
//! `--tsv` appends a row a script to the price bench's results (bot-lang-rs/ruler/probes/suite.sh): its group, by what
//! its time scales with (`group`), the units its tick charged, and its time over the reps, best, median and worst.

use bot_lang::api::{Command, CompareOp, Name};
use bot_lang::mem::MemStore;
use bot_lang::sets::Set;
use bot_lang::{Cx, Host, Machine, Made, Program, Value};
use std::hint::black_box;
use std::time::Instant;

/// A host that answers every fact at once: numbers, a handle for a thing, a short list for a list, and for `bot.players`
/// 2^12 things, the keys of a big Set. Its memory is a store of its own.
struct Synth {
    store: MemStore<u32>,
}

const KINDS: [&str; 5] = ["npc", "scenery", "wall", "item", "player"];

impl Host for Synth {
    type Packet = u32;

    fn kind_name(&self, kind: u8) -> &str {
        KINDS[kind as usize]
    }

    fn thing_kind(&self, kind: u8) -> Option<u16> {
        // A table, as a host's is (engine::host `thing_kind`).
        static IDS: std::sync::LazyLock<Vec<Option<u16>>> = std::sync::LazyLock::new(|| {
            KINDS.iter().map(|&k| Set::Kind.id(if k == "item" { "groundItem" } else { k })).collect()
        });
        IDS[kind as usize]
    }

    fn bot(&mut self, cx: &mut Cx<u32>, name: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        match name {
            Name::Realm => Value::Sym { set: Set::Realm, id: 0 },
            Name::NearestNpc => cx.handle(0, 7),
            Name::NearestScenery => cx.handle(1, 8),
            Name::Inventory | Name::Npcs | Name::Scenery => {
                let start = cx.list_start();
                for k in 0..8 {
                    let h = cx.handle(3, k);
                    cx.push_item(h);
                }
                cx.list_from(start)
            }
            Name::Players => {
                let start = cx.list_start();
                for k in 0..4096 {
                    let h = cx.handle(4, k);
                    cx.push_item(h);
                }
                cx.list_from(start)
            }
            _ => Value::Num(5.0),
        }
    }

    fn member(&mut self, cx: &mut Cx<u32>, _: u8, _: u64, name: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        match name {
            Name::Name => cx.text("Willow tree"),
            _ => Value::Num(3.0),
        }
    }

    fn command(&mut self, cx: &mut Cx<u32>, cmd: Command, _: &[Value<u32>]) -> Made<u32> {
        Made::Packet { packet: cmd as u32, why: cx.text("Walk to (1, 2)"), idle: cmd == Command::Idle }
    }

    fn compare(
        &mut self,
        _: &mut Cx<u32>,
        _: Option<(u8, u64)>,
        _: Name,
        _: &[Value<u32>],
        op: CompareOp,
        rhs: f64,
    ) -> Option<bool> {
        Some(op.test(5.0, rhs))
    }

    fn def(&mut self, cx: &mut Cx<u32>, _: u8, _: i32, name: Name) -> Value<u32> {
        match name {
            Name::Name => cx.text("Logs"),
            _ => Value::Num(1.0),
        }
    }

    fn lookup(&mut self, _: &mut Cx<u32>, kind: u8, _: bool, _: &Value<u32>) -> Result<Value<u32>, Value<u32>> {
        Ok(Value::Def { kind, id: 1 })
    }

    fn lacks(&mut self, _: &mut Cx<u32>, _: &Value<u32>) -> Option<Value<u32>> {
        None
    }
}

/// A script: its name, and onTick's body and what goes before it. `{N}` in either is the size the `big` ones grow to,
/// as a count of doublings.
struct Case {
    name: &'static str,
    top: &'static str,
    body: &'static str,
    /// The doublings `{N}` stands for: each `big` script's chosen so that its tick ends in seconds and its scratch
    /// stays under a few hundred MB.
    n: u32,
    /// A bot of the same user started first, whose script this is: one whose graph the script writes into.
    owner: Option<&'static str>,
}

const fn case(name: &'static str, top: &'static str, body: &'static str) -> Case {
    Case { name, top, body, n: 0, owner: None }
}

const fn big(name: &'static str, n: u32, body: &'static str) -> Case {
    Case { name, top: "", body, n, owner: None }
}

/// A script that writes into the graph of `owner`, a bot started first.
const fn pair(name: &'static str, owner: &'static str, top: &'static str, body: &'static str) -> Case {
    Case { name, top, body, n: 0, owner: Some(owner) }
}

const CASES: &[Case] = &[
    case("loop", "", "while (true) {}"),
    case("local arith", "", "let x = 0;\n    while (true) { x = x + 1; x = x * 2 - x; }"),
    case("local +=", "", "let x = 0;\n    while (true) { x += 1; x += 1; x += 1; x += 1; }"),
    case("global +=", "let g = 0;", "while (true) { g += 1; g += 1; g += 1; g += 1; }"),
    case("compare, if", "", "let x = 0;\n    while (true) { if (x < 5) { x = x + 1; } else { x = 0; } }"),
    case("logic", "", "let x = 0;\n    let y = false;\n    while (true) { y = x > 1 && x < 3 || !y; }"),
    case("call", "function id(a: number): number {\n    return a;\n}", "let x = 0;\n    while (true) { x = id(x); }"),
    case(
        "call 3 args",
        "function f(a: number, b: number, c: number): number {\n    return a;\n}",
        "let x = 0;\n    while (true) { x = f(x, 1, 2); }",
    ),
    case(
        "recursion 60",
        "function r(n: number): number {\n    return n <= 0 ? 0 : r(n - 1);\n}",
        "let x = 0;\n    while (true) { x = r(60); }",
    ),
    case("list of 3", "", "let x = 1;\n    let a = [x];\n    while (true) { a = [x, x, x]; }"),
    case("const list of 8", "", "let a = [1];\n    while (true) { a = [1, 2, 3, 4, 5, 6, 7, 8]; }"),
    case(
        "index, at, length",
        "const l = [1, 2, 3, 4];",
        "let x: number | undefined = 0;\n    while (true) { x = l[2]; x = l.at(-1); x = l.length; }",
    ),
    case(
        "for of",
        "const l = [1, 2, 3, 4, 5, 6, 7, 8];",
        "let x = 0;\n    while (true) { for (const v of l) { x = v; } }",
    ),
    case("template", "", "let x = 0;\n    let s = \"\";\n    while (true) { s = `a${x}b`; x += 1; }"),
    case("text + integer", "", "let s = \"\";\n    while (true) { s = \"a\" + 12345; }"),
    case("text + fraction", "", "let s = \"\";\n    while (true) { s = \"a\" + 0.1234; }"),
    case(
        "text + far numbers",
        "const far = [2.2250738585072014e-308, 5e-324, 1.7976931348623157e308, 1.2345678901234567e-300, 9.87654321e300, 123456789012345680000];",
        "let s = \"\";\n    let i = 0;\n    while (true) { s = \"a\" + far[i % 6]; i += 1; }",
    ),
    case(
        "text ops",
        "const t = \"willow tree\";",
        "let x: number | boolean = 0;\n    while (true) { x = t.length; x = t.includes(\"tree\"); x = t.indexOf(\"w\"); }",
    ),
    case(
        "text length",
        "const t = \"willow tree\";",
        "let x: number | boolean = 0;\n    while (true) { x = t.length; x = t.length; x = t.length; }",
    ),
    case(
        "text includes",
        "const t = \"willow tree\";",
        "let x: number | boolean = 0;\n    while (true) { x = t.includes(\"tree\"); x = t.includes(\"tree\"); x = t.includes(\"tree\"); }",
    ),
    case(
        "text indexOf",
        "const t = \"willow tree\";",
        "let x: number | boolean = 0;\n    while (true) { x = t.indexOf(\"w\"); x = t.indexOf(\"w\"); x = t.indexOf(\"w\"); }",
    ),
    case(
        "text includes, 9 bytes",
        "const t = \"willow tree\";",
        "let x: number | boolean = 0;\n    while (true) { x = t.includes(\"willow tr\"); x = t.includes(\"willow tr\"); }",
    ),
    case(
        "text includes, 17 bytes",
        "const t = \"willow tree, oak t\";",
        "let x: number | boolean = 0;\n    while (true) { x = t.includes(\"willow tree, oakt\"); }",
    ),
    case(
        "text indexOf, 17 bytes",
        "const t = \"willow tree, oak tree, yew\";",
        "let x: number | boolean = 0;\n    while (true) { x = t.indexOf(\"willow tree, oakt\"); }",
    ),
    case(
        "text indexOf, 40 a's in 60",
        "let t = \"a\";\nfunction g(): number { while (t.length < 60) t += \"a\"; return 0; }\nconst G = g();",
        "let x: number | boolean = 0;\n    while (true) { x = t.indexOf(\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab\"); }",
    ),
    case(
        "text includes, 40 a's in 60",
        "let t = \"a\";\nfunction g(): number { while (t.length < 60) t += \"a\"; return 0; }\nconst G = g();",
        "let x: number | boolean = 0;\n    while (true) { x = t.includes(\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab\"); }",
    ),
    case(
        "text indexOf, 40 a's in 2^10",
        "let t = \"a\";\nfunction g(): number { while (t.length < 1000) t += t; return 0; }\nconst G = g();",
        "let x: number | boolean = 0;\n    while (true) { x = t.indexOf(\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab\"); }",
    ),
    case(
        "text includes, 40 a's in 2^10",
        "let t = \"a\";\nfunction g(): number { while (t.length < 1000) t += t; return 0; }\nconst G = g();",
        "let x: number | boolean = 0;\n    while (true) { x = t.includes(\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab\"); }",
    ),
    case(
        "text includes itself, 2^10",
        "let t = \"a\";\nfunction g(): number { while (t.length < 1000) t += t; return 0; }\nconst G = g();",
        "let x: number | boolean = 0;\n    while (true) { x = t.includes(t); }",
    ),
    case("text ==", "const t = \"willow tree\";", "let x = false;\n    while (true) { x = t == \"willow trex\"; }"),
    case("Math", "", "let x = 0;\n    while (true) { x = Math.min(x, 3, 4); x = Math.floor(x); }"),
    case(
        "switch of 8",
        "",
        "let k = 0;\n    while (true) {\n        switch (k % 8) {\n            case 0: k += 1; break;\n            case 1: k += 1; break;\n            case 2: k += 1; break;\n            case 3: k += 1; break;\n            case 4: k += 1; break;\n            case 5: k += 1; break;\n            case 6: k += 1; break;\n            default: k += 1;\n        }\n    }",
    ),
    case("bot fact", "", "let x = 0;\n    while (true) { x = bot.x; }"),
    case("bot fact compared", "", "let x = false;\n    while (true) { x = bot.x > 3; }"),
    case("bot list fact", "", "let x = 0;\n    while (true) { x = bot.inventory.length; }"),
    case("thing's fact", "", "let x = 0;\n    const n = bot.nearestNpc(NpcId.MAN);\n    while (true) { x = n!.x; }"),
    case("def's fact", "", "let x = 0;\n    const d: ItemDef = ItemId.LOGS;\n    while (true) { x = d.value; }"),
    case("def's fact known", "", "let x = 0;\n    while (true) { x = ItemId.LOGS.value; }"),
    case(
        "thing's kind",
        "",
        "let k = \"\";\n    const n = bot.nearestNpc(NpcId.MAN);\n    while (true) { k = n!.kind; }",
    ),
    case(
        "typeof, Array.isArray",
        "",
        "let t = \"\";\n    let b = false;\n    const a = [1];\n    while (true) { t = typeof a; b = Array.isArray(a); }",
    ),
    case("command", "", "let c = idle();\n    while (true) { c = bot.walk(1, 2); }"),
    // A tick that spends its budget on one node kind over a big operand, grown first with a few nodes by doubling.
    big(
        "big: list includes, 2^14",
        14,
        "let a = [0];\n    let i = 0;\n    while (i < {N}) { a = [...a, ...a]; i += 1; }\n    let x = false;\n    while (true) { x = a.includes(1); }",
    ),
    big(
        "big: list indexOf, 2^14",
        14,
        "let a = [0];\n    let i = 0;\n    while (i < {N}) { a = [...a, ...a]; i += 1; }\n    let x = 0;\n    while (true) { x = a.indexOf(1); }",
    ),
    big(
        "big: 2^11 texts of 2^9 includes",
        8,
        "let t = \"ab\";\n    let i = 0;\n    while (i < {N}) { t = t + t; i += 1; }\n    let a = [t];\n    let j = 0;\n    while (j < 11) { a = [...a, ...a]; j += 1; }\n    const u = t + \"c\";\n    let x = false;\n    while (true) { x = a.includes(u); }",
    ),
    big(
        "big: text 2^16 includes",
        15,
        "let t = \"ab\";\n    let i = 0;\n    while (i < {N}) { t = t + t; i += 1; }\n    let x = false;\n    while (true) { x = t.includes(\"abc\"); }",
    ),
    big(
        "big: text 2^16 includes a..ab",
        16,
        "let t = \"a\";\n    let i = 0;\n    while (i < {N}) { t = t + t; i += 1; }\n    let n = \"a\";\n    let j = 0;\n    while (j < 12) { n = n + n; j += 1; }\n    n = n + \"b\";\n    let x = false;\n    while (true) { x = t.includes(n); }",
    ),
    big(
        "big: text 2^16 € indexOf",
        16,
        "let t = \"€\";\n    let i = 0;\n    while (i < {N}) { t = t + t; i += 1; }\n    let x = 0;\n    while (true) { x = t.indexOf(\"x\"); }",
    ),
    big(
        "big: text 2^16 ==",
        15,
        "let t = \"ab\";\n    let i = 0;\n    while (i < {N}) { t = t + t; i += 1; }\n    const u = t + \"\";\n    let x = false;\n    while (true) { x = t == u; }",
    ),
    big(
        "big: text 2^16 € <",
        16,
        "let t = \"€\";\n    let i = 0;\n    while (i < {N}) { t = t + t; i += 1; }\n    const u = t + \"\";\n    let x = false;\n    while (true) { x = t < u; }",
    ),
    big(
        "big: 2^14 texts of 65 includes",
        14,
        "let h = \"a\";\n    let j = 0;\n    while (j < 5) { h = h + h; j += 1; }\n    let a = [h + h + \"a\"];\n    let i = 0;\n    while (i < {N}) { a = [...a, ...a]; i += 1; }\n    const u = h + h + \"b\";\n    let x = false;\n    while (true) { x = a.includes(u); }",
    ),
    big(
        "big: text 2^16 € length",
        16,
        "let t = \"€\";\n    let i = 0;\n    while (i < {N}) { t = t + t; i += 1; }\n    let x = 0;\n    while (true) { x = t.length; }",
    ),
    big(
        "big: spread copy, 2^10",
        10,
        "let a = [0];\n    let i = 0;\n    while (i < {N}) { a = [...a, ...a]; i += 1; }\n    let b = a;\n    while (true) { b = [...a]; }",
    ),
    big(
        "big: text 2^13 + text",
        12,
        "let t = \"ab\";\n    let i = 0;\n    while (i < {N}) { t = t + t; i += 1; }\n    let u = t;\n    while (true) { u = t + \"x\"; }",
    ),
    big(
        "big: template of 2^10",
        10,
        "let a = [0];\n    let i = 0;\n    while (i < {N}) { a = [...a, ...a]; i += 1; }\n    let s = \"\";\n    while (true) { s = `${a}`; }",
    ),
    case(
        "big: global keeps 2^10",
        "let g = [0];",
        "let a = [0];\n    let i = 0;\n    while (i < 10) { a = [...a, ...a]; i += 1; }\n    while (true) { g = [...a]; g = a; }",
    ),
    big(
        "big: template of 2^9 fractions",
        9,
        "let a = [0.1234];\n    let i = 0;\n    while (i < {N}) { a = [...a, ...a]; i += 1; }\n    let s = \"\";\n    while (true) { s = `${a}`; }",
    ),
    big(
        "big: text 2^15 + 2^15",
        15,
        "let t = \"a\";\n    let i = 0;\n    while (i < {N}) { t = t + t; i += 1; }\n    let u = t;\n    while (true) { u = t + t; }",
    ),
    big(
        "dag: template",
        40,
        "let a = [0];\n    let i = 0;\n    while (i < {N}) { a = [a, a]; i += 1; }\n    let s = \"\";\n    s = `${a}`;",
    ),
    case(
        "dag: kept",
        "let g = [0];",
        "let a = [0];\n    let i = 0;\n    while (i < 40) { a = [a, a]; i += 1; }\n    g = a;",
    ),
    big(
        "dag: returned",
        40,
        "let a: Action = [idle()];\n    let i = 0;\n    while (i < {N}) { a = [a, a]; i += 1; }\n    return a;",
    ),
    case(
        "dag: acting call returns",
        "function act(n: number): Action {\n    let a: Action = [idle()];\n    let i = 0;\n    while (i < n) { a = [a, a]; i += 1; }\n    return a;\n}",
        "act(40);",
    ),
    big(
        "dag: handed to the host",
        40,
        "let a = [ItemId.LOGS];\n    let i = 0;\n    while (i < {N}) { a = [a, a]; i += 1; }\n    let x = 0;\n    x = bot.count(a);",
    ),
    big(
        "big: bot.count of 2^12 defs",
        12,
        "let a = [ItemId.LOGS];\n    let i = 0;\n    while (i < {N}) { a = [...a, ...a]; i += 1; }\n    let x = 0;\n    while (true) { x = bot.count(a); }",
    ),
    // A warning returned through a condition that is a list of defs: the warning's words name each def, the host
    // asked each one's name.
    case(
        "big: warning names 2^12 defs",
        "function grow(): Items {\n    let a: Items = [ItemId.LOGS];\n    let i = 0;\n    while (i < 12) { a = [...a, ...a]; i += 1; }\n    return a;\n}\n\nconst defs = grow();\n\nfunction warn(): Action {\n    if (defs) return done(WARNING);\n    return idle();\n}",
        "let w = idle();\n    while (true) { w = warn(); }",
    ),
    case(
        "set has",
        "const s = new Set([1, 2, 3, 4, 5, 6, 7, 8]);",
        "let x = false;\n    while (true) { x = s.has(5); x = s.has(9); }",
    ),
    case(
        "map get, text keys",
        "const m = new Map([[\"logs\", 1], [\"oak logs\", 2], [\"willow logs\", 3]]);",
        "let x: number | undefined = 0;\n    while (true) { x = m.get(\"oak logs\"); x = m.get(\"yew logs\"); }",
    ),
    case(
        "big: set has, 2^12",
        "",
        "const ps = bot.players();\n    const s = new Set(ps);\n    const p = ps[77];\n    let x = false;\n    while (true) { x = s.has(p); x = s.has(5); }",
    ),
    // Each key sought in turn: the index and the keys out of the nearest caches.
    case(
        "big: set has, 2^12 each",
        "",
        "const a = bot.players();\n    const t = new Set(a);\n    let x = false;\n    let i = 0;\n    while (true) { x = t.has(a[i]); i = (i + 1031) % 4096; }",
    ),
    big(
        "big: set has, text 2^12 €",
        12,
        "let t = \"€\";\n    let i = 0;\n    while (i < {N}) { t = t + t; i += 1; }\n    const s = new Set([t, \"a\"]);\n    const u = t + \"\";\n    let x = false;\n    while (true) { x = s.has(u); }",
    ),
    case(
        "big: new Set of 2^12",
        "",
        "const ps = bot.players();\n    let s = new Set(ps);\n    while (true) { s = new Set(ps); }",
    ),
    case(
        "big: new Set of 2^12 same",
        "",
        "let a = [ItemId.LOGS];\n    let i = 0;\n    while (i < 12) { a = [...a, ...a]; i += 1; }\n    let s = new Set(a);\n    while (true) { s = new Set(a); }",
    ),
    case(
        "big: new Set of 2^12 texts",
        "",
        "let a = [\"willow logs\"];\n    let i = 0;\n    while (i < 12) { a = [...a, ...a]; i += 1; }\n    let s = new Set(a);\n    while (true) { s = new Set(a); }",
    ),
    case(
        "big: new Map of 2^12",
        "",
        "const pairs = [...new Set(bot.players()).entries()];\n    let m = new Map(pairs);\n    while (true) { m = new Map(pairs); }",
    ),
    case(
        "big: Map copied, 2^12",
        "",
        "const m = new Map(new Set(bot.players()).entries());\n    let n = m;\n    while (true) { n = new Map(m); }",
    ),
    case(
        "big: Map spread, 2^12",
        "",
        "const m = new Map(new Set(bot.players()).entries());\n    let a = [...m];\n    while (true) { a = [...m]; }",
    ),
    case(
        "big: Set spread, 2^12",
        "",
        "const s = new Set(bot.players());\n    let a = [...s];\n    while (true) { a = [...s]; }",
    ),
    case(
        "big: Map for of, 2^12",
        "",
        "const m = new Map(new Set(bot.players()).entries());\n    while (true) { for (const e of m) {} }",
    ),
    case("list push, pop", "", "const a = [1];\n    while (true) { a.push(2); a.pop(); }"),
    case("adv list sort numbers, 2^10", SCRAMBLED, "while (true) { const b = [...W]; b.sort((x, y) => x - y); }"),
    case("adv list sort texts, 2^6 of 260 characters", SCRAMBLED_TEXTS, "while (true) { const b = [...T]; b.sort(); }"),
    case(
        "kept list sort numbers, up and down, 2^10",
        SCRAMBLED,
        "while (true) { W.sort((x, y) => x - y); W.sort((x, y) => y - x); }",
    ),
    case("adv kept list splice at 0, 2^10", LIST, "while (true) { A.splice(0, 1, 5); }"),
    case(
        "adv kept list splice 16 at 0, 2^10",
        LIST,
        "while (true) { A.splice(0, 16, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16); }",
    ),
    case("kept list splice at the end, 2^10", LIST, "while (true) { A.splice(1023, 1, 5); }"),
    case("adv kept list reverse, 2^10", LIST, "while (true) { A.reverse(); }"),
    case("adv kept list cut and grown, 2^10", LIST, "while (true) { A.length = 0; A.length = 1024; }"),
    case("kept list push, shift", "let g = [1, 2, 3];", "while (true) { g.push(4); g.shift(); }"),
    case("list item written", "", "const a = [1, 2, 3];\n    let i = 0;\n    while (true) { a[1] = i; i += 1; }"),
    case("set add, delete", "", "const s = new Set([1]);\n    while (true) { s.add(2); s.delete(2); }"),
    case(
        "kept map set, text key",
        "let m = new Map([[\"oak logs\", 1]]);",
        "let i = 0;\n    while (true) { m.set(\"oak logs\", i); i += 1; }",
    ),
    case(
        "big: set add, growing",
        "",
        "const s = new Set<number>();\n    let i = 0;\n    while (true) { s.add(i); i += 1; }",
    ),
    case(
        "big: global keeps Set 2^12",
        "let g = new Set([0]);",
        "const ps = bot.players();\n    const s = new Set(ps);\n    while (true) { g = new Set(ps); g = s; }",
    ),
    case("grow: text by one", "", "let t = \"\";\n    while (true) { t = t + \"x\"; }"),
    case(
        "kept set deleted, packed, 2^10",
        "function numbers(): number[] {\n    const a: number[] = [];\n    let i = 0;\n    while (i < 1024) { a.push(i * 7); i += 1; }\n    return a;\n}\nconst A = numbers();\nconst S = new Set(A);",
        "for (const x of A) { S.delete(x); }",
    ),
    case(
        "kept map grown, 2^10",
        "function numbers(): number[] {\n    const a: number[] = [];\n    let i = 0;\n    while (i < 1024) { a.push(i * 7); i += 1; }\n    return a;\n}\nconst A = numbers();\nconst M = new Map<number, number>([[0, 0]]);",
        "for (const x of A) { M.set(x, x); }",
    ),
    case(
        "map grown, 2^10",
        "function numbers(): number[] {\n    const a: number[] = [];\n    let i = 0;\n    while (i < 1024) { a.push(i * 7); i += 1; }\n    return a;\n}\nconst A = numbers();",
        "const M = new Map<number, number>([[0, 0]]);\n    for (const x of A) { M.set(x, x); }",
    ),
    case(
        "kept map set, 2^9 keys",
        "function numbers(): number[] {\n    const a: number[] = [];\n    let i = 0;\n    while (i < 512) { a.push(i * 7); i += 1; }\n    return a;\n}\nconst A = numbers();\nconst M = new Map<number, number>([[0, 0]]);\nfunction fill(): number {\n    for (const x of A) { M.set(x, x); }\n    return 0;\n}\nconst F = fill();",
        "for (const x of A) { M.set(x, x + 1); }",
    ),
    case(
        "Math sqrt, round, abs",
        "",
        "let x = 2;\n    while (true) { x = Math.sqrt(x + 7); x = Math.round(x) + Math.abs(-x) + Math.ceil(x); }",
    ),
    case(
        "cpu used, remaining",
        "",
        "let x = 0;\n    let y = false;\n    while (true) { x = bot.cpu.used(); y = bot.cpu.remaining(1000); }",
    ),
    case(
        "done with a note",
        "function d(): Action {\n    return done(\"a short note\");\n}",
        "let a: Action = done();\n    while (true) { a = d(); }",
    ),
    case("list unshift, shift", "", "const a = [1];\n    while (true) { a.unshift(2, 3); a.shift(); a.shift(); }"),
    case(
        "map delete, set",
        "",
        "const m = new Map<number, number>([[1, 1]]);\n    let i = 0;\n    while (true) { m.set(i, i); m.delete(i); i += 1; }",
    ),
    case(
        "set keys, values, entries",
        "const s = new Set([1, 2, 3, 4, 5, 6, 7, 8]);",
        "let n = 0;\n    while (true) { for (const k of s.keys()) { n += k; } for (const v of s.values()) { n += v; } for (const e of s.entries()) { n += e[0]; } }",
    ),
    case(
        "set cleared, 2^10",
        "",
        "const a: number[] = [];\n    let i = 0;\n    while (i < 1024) { a.push(i * 7); i += 1; }\n    const s = new Set<number>();\n    while (true) { for (const x of a) { s.add(x); } s.clear(); }",
    ),
    case(
        "def list, 64 by id",
        "let j = 0;",
        "while (true) {\n        const a: WallDef[] = [];\n        let f = 0;\n        while (a.length < 64) {\n            const d = WallDef.byId((1 + j * 67 + f) % 210);\n            f += 1;\n            if (d) a.push(d);\n        }\n        j += 1;\n    }",
    ),
    case(
        "list filled, 64",
        "",
        "while (true) {\n        const a: number[] = [];\n        while (a.length < 64) a.push(1);\n    }",
    ),
    case(
        "def by name",
        "",
        "let d: ItemDef | undefined = undefined;\n    while (true) { d = ItemDef.byName(\"Logs\"); d = ItemDef.byId(14); }",
    ),
    case(
        "kept list written, undone",
        "function numbers(): number[] {\n    const a: number[] = [];\n    let i = 0;\n    while (i < 1024) { a.push(i); i += 1; }\n    return a;\n}\nconst A = numbers();",
        "let i = 0;\n    while (true) { A[i % 1024] = i; i += 1; }",
    ),
    case(
        "kept map set, undone",
        "const M = new Map<number, number>([[0, 0]]);",
        "let i = 0;\n    while (true) { M.set(i, i); i += 1; }",
    ),
    case(
        "grow: list by one, 6000",
        "",
        "let a = [0];\n    let i = 0;\n    while (i < 6000) { a = [...a, 0]; i += 1; }",
    ),
    case(
        "memory: user requests, 64",
        "",
        "let i = 0;\n    while (i < 64) { bot.userMemory.getAndIncrement(\"ticks\"); i += 1; }",
    ),
    case(
        "memory: user requests of 2^10",
        LIST,
        "let i = 0;\n    while (i < 64) { bot.userMemory.getAndSet(\"k\", A); i += 1; }",
    ),
    case(
        "memory: user CAS of 2^10",
        LIST,
        "let i = 0;\n    while (i < 64) { bot.userMemory.compareAndSet(\"k\", A, A); i += 1; }",
    ),
    case(
        "memory: user get, none",
        "",
        "let n = 0;\n    while (true) { n += bot.userMemory.get<number>(\"key1\") ?? 0; }",
    ),
    case("memory: user size", "", "let n = 0;\n    while (true) { n += bot.userMemory.size; }"),
    case(
        "memory: copy world list 2^10",
        "function numbers(): number[] {\n    const a: number[] = [];\n    let i = 0;\n    while (i < 1024) { a.push(i * 7); i += 1; }\n    return a;\n}\nconst A = numbers();\nfunction wput(k: string, v: unknown): number {\n    bot.worldMemory[k] = v;\n    return 0;\n}\nconst S = wput(\"k\", A);",
        "while (true) { bot.memory.k = bot.worldMemory.k; }",
    ),
    case(
        "memory: copy world texts 2^10",
        "function texts(): string[] {\n    const a: string[] = [];\n    let i = 0;\n    while (i < 1024) { a.push(`item${i + 1000}`); i += 1; }\n    return a;\n}\nconst A = texts();\nfunction wput(k: string, v: unknown): number {\n    bot.worldMemory[k] = v;\n    return 0;\n}\nconst S = wput(\"k\", A);",
        "while (true) { bot.memory.k = bot.worldMemory.k; }",
    ),
    case(
        "memory: copy world bools 2^11",
        "function bools(): boolean[] {\n    let a = [true];\n    while (a.length < 2048) { a = [...a, ...a]; }\n    return a;\n}\nconst A = bools();\nfunction wput(k: string, v: unknown): number {\n    bot.worldMemory[k] = v;\n    return 0;\n}\nconst S = wput(\"k\", A);",
        "let i = 0;\n    while (i < 8) { bot.memory.k = bot.worldMemory.k; i += 1; }",
    ),
    case(
        "memory: copy world lists 2^8",
        "function lists(): number[][] {\n    const a: number[][] = [];\n    let i = 0;\n    while (i < 256) { a.push([]); i += 1; }\n    return a;\n}\nconst A = lists();\nfunction wput(k: string, v: unknown): number {\n    bot.worldMemory[k] = v;\n    return 0;\n}\nconst S = wput(\"k\", A);",
        "let i = 0;\n    while (i < 8) { bot.memory.k = bot.worldMemory.k; i += 1; }",
    ),
    case(
        "memory: move lists of 8 in",
        "",
        "let i = 0;\n    while (true) { bot.memory[`k${i % 64}`] = [i, 1, 2, 3, 4, 5, 6, 7]; i += 1; }",
    ),
    case(
        "memory: move nested lists in",
        "",
        "let i = 0;\n    while (true) { bot.memory[`k${i % 64}`] = [[i], [1], [2], [3]]; i += 1; }",
    ),
    case(
        "memory: hold a world object",
        "function wput(k: string, v: unknown): number {\n    bot.worldMemory[k] = v;\n    return 0;\n}\nconst S = wput(\"o\", {v: 1});\nlet h: unknown[] = [];",
        "let i = 0;\n    while (true) { h.push(bot.worldMemory.o); i += 1; if (h.length > 64) h = []; }",
    ),
    case(
        "memory: bot re-save 2^8 of 8",
        "function lists(): number[][] {\n    const a: number[][] = [];\n    let i = 0;\n    while (i < 256) { a.push([1, 2, 3, 4, 5, 6, 7, 8]); i += 1; }\n    return a;\n}\nconst A = lists();\nfunction put(k: string, v: unknown): number {\n    bot.memory[k] = v;\n    return 0;\n}\nconst S = put(\"k\", A);",
        "for (const l of A) { l[0] = 2; }",
    ),
    case("memory: bot set, one key", "", "let i = 0;\n    while (true) { bot.memory.k = i; i += 1; }"),
    case("memory: bot set, new keys", "", "let i = 0;\n    while (true) { bot.memory[`k${i}`] = i; i += 1; }"),
    case("memory: bot set, 64 keys", "", "let i = 0;\n    while (true) { i += 1; bot.memory[`k${i % 64}`] = i; }"),
    case(
        "memory: bot set lists, 64 keys",
        "let t = 0;",
        "t += 1;\n    let i = 0;\n    while (true) { i += 1; bot.memory[`k${i % 64}`] = [t, i, \"a text of a few words\"]; }",
    ),
    case(
        "memory: bot get, has of 2^8",
        "function put(k: string, v: unknown): number {\n    bot.memory[k] = v;\n    return 0;\n}\nfunction fill(): number {\n    let i = 0;\n    while (i < 256) { put(`key${i}`, [i, i]); i += 1; }\n    return 0;\n}\nconst F = fill();",
        "let n = 0;\n    while (true) { n += bot.memory[`key${n % 256}`] !== undefined ? 1 : 0; n += (bot.memory.key7 ?? [0]).length; }",
    ),
    case(
        "memory: bot keys, 2^8 held",
        "function put(k: string, v: unknown): number {\n    bot.memory[k] = v;\n    return 0;\n}\nfunction fill(): number {\n    let i = 0;\n    while (i < 256) { put(`key${i}`, i); i += 1; }\n    return 0;\n}\nconst F = fill();",
        "let n = 0;\n    while (true) { n += Object.keys(bot.memory).length; }",
    ),
    case(
        "memory: world set, 16 keys",
        "",
        "let i = 0;\n    while (true) { i += 1; bot.worldMemory[`w${i % 16}`] = i; }",
    ),
    case(
        "memory: adv world set, new long keys",
        "const P = \"a key long enough to cost what its text costs, and then some more words\";",
        "let i = 0;\n    while (true) { bot.worldMemory[`${P}${i}`] = i; i += 1; }",
    ),
    case(
        "memory: adv world delete and set",
        "",
        "let i = 0;\n    while (true) { i += 1; bot.worldMemory[`k${i}`] = i; delete bot.worldMemory[`k${i - 1}`]; }",
    ),
    case(
        "memory: adv recount at cap",
        "let t = \"x\";\nfunction grow(): number {\n    while (t.length < 8192) t += t;\n    let i = 0;\n    while (i < 2) { bot.memory[`t${i}`] = [t + i]; i += 1; }\n    return 0;\n}\nconst G = grow();",
        "let i = 0;\n    while (true) { const r: unknown[] = []; r.push(r); bot.memory.r = r; delete bot.memory.r; bot.memory[`n${i % 512}`] = i; i += 1; }",
    ),
    case("memory: list set items, 2^11", LIST_2K, "let i = 0;\n    while (true) { L[i % 2048] = i; i += 1; }"),
    case("memory: adv list reverse, 2^11", LIST_2K, "while (true) { L.reverse(); }"),
    case("memory: adv list splice at 0, 2^11", LIST_2K, "let i = 0;\n    while (true) { L.splice(0, 1, i); i += 1; }"),
    case(
        "memory: list push and shift, 2^11",
        LIST_2K,
        "let i = 0;\n    while (true) { L.push(i); L.shift(); i += 1; }",
    ),
    case(
        "memory: list unshift and pop texts, 2^11",
        LIST_2K,
        "let i = 0;\n    while (true) { L.unshift(\"a short text\"); L.pop(); i += 1; }",
    ),
    case(
        "memory: list push 2, set, shift 2, 2^11",
        LIST_2K,
        "let i = 0;\n    while (true) { L.push(i, [i]); L[i % 2000] = i; L.shift(); L.shift(); i += 1; }",
    ),
    case(
        "memory: list set items, 16",
        "function put(k: string, v: unknown): number {\n    bot.memory[k] = v;\n    return 0;\n}\nconst S = put(\"l\", [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]);\nconst L = bot.memory.l;",
        "let i = 0;\n    while (true) { L[i % 16] = i; i += 1; }",
    ),
    case(
        "memory: world list set items, 2^10",
        "function numbers(): number[] {\n    let a = [0, 7, 14, 21, 28, 35, 42, 49];\n    while (a.length < 1024) a = [...a, ...a];\n    return a;\n}\nfunction wput(k: string, v: unknown): number {\n    bot.worldMemory[k] = v;\n    return 0;\n}\nconst S = wput(\"l\", numbers());\nconst L = bot.worldMemory.l;",
        "let i = 0;\n    while (true) { L[(i * 7) % 1024] = [i]; i += 1; }",
    ),
    pair(
        "memory: adv another's ring let go at its cap",
        OWNER,
        WRITER,
        "let i = 0;\n    while (true) { const r: any = {t: T, i: i}; r.self = r; held.r = r; i += 1; }",
    ),
    case(
        "memory: adv ring of 2^9 moved",
        "",
        "let i = 0;\n    while (true) { const a: unknown[] = []; let j = 0; while (j < 512) { a.push(a); j += 1; } bot.memory[`r${i % 4}`] = a; i += 1; }",
    ),
];

/// An owner of a world object `x`, which its writer takes from world memory, so that it is the owner's; the owner keeps
/// 1300 lists of one item beside it, made over its first ticks: 64 KB less some 22 KB.
const OWNER: &str = "function grab(): unknown {\n    bot.worldMemory.x = {};\n    return bot.worldMemory.x;\n}\nlet held: unknown = grab();\nlet kept: unknown[] = [];\nexport function onTick(): Action {\n    let i = 0;\n    while (i < 400 && kept.length < 1300) { kept.push([kept.length]); i += 1; }\n    return idle();\n}\n";

/// The writer of OWNER's object `x`: a text of 12 KB to hang on it.
const WRITER: &str = "let held: any = bot.worldMemory.x;\nfunction drop(): number {\n    delete bot.worldMemory.x;\n    return 0;\n}\nconst D = drop();\nfunction text(): string {\n    let t = \"x\";\n    while (t.length < 4096) t += t;\n    return t;\n}\nconst T = text();";

/// A list of 2^11 numbers in `bot.memory`, `L`, made at the top level.
const LIST_2K: &str = "function numbers(): number[] {\n    let a = [0, 7, 14, 21, 28, 35, 42, 49];\n    while (a.length < 2048) a = [...a, ...a];\n    return a;\n}\nfunction put(k: string, v: unknown): number {\n    bot.memory[k] = v;\n    return 0;\n}\nconst S = put(\"l\", numbers());\nconst L = bot.memory.l;";

/// 2^10 numbers in bit-reversed order, made at the top level: a merge sort's worst, each merge taking turns.
const SCRAMBLED: &str = "function scrambled(n: number): number[] {\n    let a = [0];\n    while (a.length < n) {\n        const b: number[] = [];\n        for (const x of a) b.push(x * 2);\n        for (const x of a) b.push(x * 2 + 1);\n        a = b;\n    }\n    return a;\n}\nconst W = scrambled(1024);";

/// 2^6 texts of 260 characters in bit-reversed order, the same but for their last 4, made at the top level.
const SCRAMBLED_TEXTS: &str = "function scrambled(n: number): number[] {\n    let a = [0];\n    while (a.length < n) {\n        const b: number[] = [];\n        for (const x of a) b.push(x * 2);\n        for (const x of a) b.push(x * 2 + 1);\n        a = b;\n    }\n    return a;\n}\nfunction texts(): string[] {\n    let p = \"abcdefgh\";\n    while (p.length < 256) p += p;\n    const a: string[] = [];\n    for (const r of scrambled(64)) a.push(`${p}${1000 + r}`);\n    return a;\n}\nconst T = texts();";

/// A list of 2^10 numbers, made at the top level.
const LIST: &str = "function numbers(): number[] {\n    const a: number[] = [];\n    let i = 0;\n    while (i < 1024) { a.push(i * 7); i += 1; }\n    return a;\n}\nconst A = numbers();";

/// An object's fields written out: `{f0: 0, f1: 1, …}`, or with `name` each field's name and value.
fn fields(n: usize, name: impl Fn(usize) -> String) -> String {
    let fs: Vec<String> = (0..n).map(|i| format!("{}: {i}", name(i))).collect();
    format!("{{{}}}", fs.join(", "))
}

/// The objects' scripts (coll.rs, shape.rs), some written out field by field: what a field costs by its shape, as its
/// shape is made, and as a Map's key.
fn object_cases() -> Vec<Case> {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let f32 = fields(32, |i| format!("f{i}"));
    let mut out = vec![
        Case {
            name: "object: named read, 1 field",
            top: "const O = {f0: 1};",
            body: "let n = 0;\n    while (true) { n = O.f0; n = O.f0; n = O.f0; n = O.f0; }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: named read, 32 fields, the last",
            top: leak(format!("const O = {f32};")),
            body: "let n = 0;\n    while (true) { n = O.f31; n = O.f31; n = O.f31; n = O.f31; }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: named read, 32 fields, none",
            top: leak(format!("const O: Record<string, number> = {f32};")),
            body: "let n: number | undefined = 0;\n    while (true) { n = O.zz; n = O.zz; n = O.zz; n = O.zz; }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: named write, 32 fields, the last",
            top: "",
            body: leak(format!(
                "const o = {f32};\n    let n = 0;\n    while (true) {{ o.f31 = n; o.f31 = n; o.f31 = n; n += 1; }}"
            )),
            n: 0,
            owner: None,
        },
        Case {
            name: "object: kept, named write, 32 fields, the last",
            top: leak(format!("let O = {f32};")),
            body: "let n = 0;\n    while (true) { O.f31 = n; O.f31 = n; O.f31 = n; n += 1; }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: named read, long name",
            top: leak(format!("const O = {{{}: 1}};", "p".repeat(200))),
            body: leak(format!("let n = 0;\n    while (true) {{ n = O.{p}; n = O.{p}; }}", p = "p".repeat(200))),
            n: 0,
            owner: None,
        },
        Case {
            name: "object: literal, 8 fields",
            top: "",
            body: "let o = {a: 1};\n    while (true) { o = {a: 1, b: 2, c: 3, d: 4, e: 5, f: 6, g: 7, h: 8}; }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: literal, 32 fields",
            top: "",
            body: leak(format!("let o = {{a: 1}};\n    while (true) {{ o = {f32}; }}")),
            n: 0,
            owner: None,
        },
        Case {
            name: "object: fields added, 32, their shapes there",
            top: "",
            body: leak(format!(
                "while (true) {{ const o: Record<string, number> = {{}}; {} }}",
                (0..32).map(|i| format!("o.f{i} = {i};")).collect::<Vec<_>>().join(" ")
            )),
            n: 0,
            owner: None,
        },
        Case {
            name: "object: unshaped at 32, a field deleted",
            top: "",
            body: leak(format!("while (true) {{ const o: Record<string, number> = {f32}; delete o.f0; }}")),
            n: 0,
            owner: None,
        },
        Case {
            name: "object: unshaped past 32, a field added",
            top: "",
            body: leak(format!("while (true) {{ const o: Record<string, number> = {f32}; o.g = 1; }}")),
            n: 0,
            owner: None,
        },
        Case {
            name: "object: computed read, 2^12 fields",
            top: "",
            body: "const o: Record<string, number> = {};\n    let i = 0;\n    while (i < 4096) { o[`k${i}`] = i; i += 1; }\n    const k = \"k77\";\n    let n = 0;\n    while (true) { n = o[k]; n = o[k]; n = o[k]; n = o[k]; }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: computed read, 32 fields, shaped",
            top: leak(format!("const O: Record<string, number> = {f32};")),
            body: "const k = \"f31\";\n    let n = 0;\n    while (true) { n = O[k]; n = O[k]; n = O[k]; n = O[k]; }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: computed add, new keys",
            top: "",
            body: "const o: Record<number, number> = {};\n    let i = 0;\n    while (true) { o[i] = i; i += 1; }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: computed read, long key",
            top: leak(format!("const P = \"{}\";", "p".repeat(200))),
            body: "const o: Record<string, number> = {[P]: 1};\n    let n = 0;\n    while (true) { n = o[P]; n = o[P]; }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: keys, 32 whole-number names",
            top: leak(format!("const O: Record<number, number> = {};", fields(32, |i| format!("{}", 31 - i)))),
            body: "let k = [\"\"];\n    while (true) { k = Object.keys(O); }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: entries, 32 fields",
            top: leak(format!("const O = {f32};")),
            body: "let e = Object.entries(O);\n    while (true) { e = Object.entries(O); }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: spread, 32 fields",
            top: leak(format!("const O = {f32};")),
            body: "let o = {...O};\n    while (true) { o = {...O}; }",
            n: 0,
            owner: None,
        },
        Case {
            name: "object: in, 2^12 fields",
            top: "",
            body: "const o: Record<string, number> = {};\n    let i = 0;\n    while (i < 4096) { o[`k${i}`] = i; i += 1; }\n    let n = false;\n    while (true) { n = \"k7\" in o; n = \"zz\" in o; }",
            n: 0,
            owner: None,
        },
    ];
    // Every field added makes a shape: objects of names of their own, 32 each, as many as the budget adds.
    let mut adds = String::new();
    for j in 0..200 {
        adds += &format!("\n    const o{j}: Record<string, number> = {{}};");
        for i in 0..32 {
            adds += &format!(" o{j}.n{j}_{i} = {i};");
        }
    }
    out.push(Case { name: "object: fields added, a shape made each", top: "", body: leak(adds), n: 0, owner: None });
    // Each object's first 16 fields shared, its last 16 its own: the first of those makes a shape of the shared one's
    // line, its hashes copied.
    let mut branch = String::new();
    for j in 0..200 {
        branch += &format!("\n    const o{j}: Record<string, number> = {{}};");
        for i in 0..32 {
            let name = if i < 16 { format!("s{i}") } else { format!("b{j}_{i}") };
            branch += &format!(" o{j}.{name} = {i};");
        }
    }
    out.push(Case {
        name: "object: fields added, shapes made from a shared one",
        top: "",
        body: leak(branch),
        n: 0,
        owner: None,
    });
    out
}

/// Maps as big as a tick can make, read with their keys spread, so that a key's place is seldom in a cache: the
/// `build` scripts make one and stop, the others make the same and then spend the rest of the tick on one kind of
/// node over it, whose time a unit is theirs less the build's.
fn big_map_cases() -> Vec<Case> {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let mut out = Vec::new();
    for k in [8u32, 10] {
        let n = 1u32 << k;
        // A step through the places prime to their count: each key once before any again.
        let step = (40503 % n) | 1;
        let num = format!(
            "const m = new Map<number, number>();\n    let i = 0;\n    while (i < {n}) {{ m.set(i * 7, i); i += 1; }}"
        );
        let text = format!(
            "const m = new Map<string, number>();\n    const K: string[] = [];\n    let i = 0;\n    while (i < {n}) {{ const k = `key${{i * 7}}`; K.push(k); m.set(k, i); i += 1; }}"
        );
        let obj = format!(
            "const o: Record<string, number> = {{}};\n    const K: string[] = [];\n    let i = 0;\n    while (i < {n}) {{ const k = `key${{i * 7}}`; K.push(k); o[k] = i; i += 1; }}"
        );
        let texts = format!(
            "const K: string[] = [];\n    let i = 0;\n    while (i < {n}) {{ const k = `key${{i * 7}}`; K.push(k); i += 1; }}"
        );
        let list = format!("const K: number[] = [];\n    let i = 0;\n    while (i < {n}) {{ K.push(i * 7); i += 1; }}");
        let spread =
            format!("let j = 0;\n    let x: number | undefined = 0;\n    while (true) {{ j = (j + {step}) % {n};");
        for (name, build, body) in [
            ("map of numbers", &num, format!("{spread} x = m.get(j * 7); }}")),
            ("map of texts", &text, format!("{spread} x = m.get(K[j]); }}")),
            ("object, its index", &obj, format!("{spread} x = o[K[j]]; }}")),
            ("list", &list, format!("{spread} x = K[j]; }}")),
            ("list of texts", &texts, format!("{spread} x = K[j].length; }}")),
        ] {
            out.push(Case {
                name: leak(format!("spread: {name}, 2^{k}, build")),
                top: "",
                body: leak(build.clone()),
                n: 0,
                owner: None,
            });
            out.push(Case {
                name: leak(format!("spread: {name}, 2^{k}, read")),
                top: "",
                body: leak(format!("{build}\n    {body}")),
                n: 0,
                owner: None,
            });
        }
        out.push(Case {
            name: leak(format!("spread: map of numbers, 2^{k}, has missing")),
            top: "",
            body: leak(format!("{num}\n    {spread} x = m.has(j * 7 + 1) ? 1 : 0; }}")),
            n: 0,
            owner: None,
        });
    }
    out
}

fn source(c: &Case) -> String {
    let n = c.n.to_string();
    format!(
        "{}\n\nexport function onTick(): Action {{\n    {}\n    return idle();\n}}\n",
        c.top.replace("{N}", &n),
        c.body.replace("{N}", &n)
    )
}

fn compile(name: &str, src: &str) -> Program {
    let mut files = bot_lang_compile::Files::new();
    files.insert("main.ts".to_owned(), src.to_owned());
    let c = bot_lang_compile::compile(&files, "main.ts").unwrap_or_else(|e| {
        panic!("{name}: {}\n{src}", e.iter().map(|e| e.message.as_str()).collect::<Vec<_>>().join("; "))
    });
    Program::load(&c.ir_json()).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let reps: usize = args.iter().position(|a| a == "--reps").map_or(7, |i| args[i + 1].parse().expect("--reps N"));
    let filter: Vec<&String> = args
        .iter()
        .enumerate()
        .filter(|(i, a)| !a.starts_with("--") && (*i == 0 || !args[i - 1].starts_with("--")))
        .map(|(_, a)| a)
        .collect();
    let tsv: Option<&String> = args.iter().position(|a| a == "--tsv").map(|i| &args[i + 1]);
    let warm: usize = args.iter().position(|a| a == "--warm").map_or(0, |i| args[i + 1].parse().expect("--warm N"));
    let mut rows = String::new();
    println!(
        "{:<28} {:>7} {:>12} {:>9} {:>9} {:>9} {:>12}  fault",
        "script", "units", "us/tick min", "ns/unit", "median", "worst", "scratch B"
    );
    let mut m: Machine<u32> = Machine::new();
    let objects = object_cases();
    let maps = big_map_cases();
    for c in CASES.iter().chain(&objects).chain(&maps) {
        // `=name` names a script exactly; anything else is a part of its name.
        let wanted = |f: &&String| f.strip_prefix('=').map_or_else(|| c.name.contains(f.as_str()), |n| c.name == n);
        if !filter.is_empty() && !filter.iter().any(wanted) {
            continue;
        }
        let p = compile(c.name, &source(c));
        let mut host = Synth { store: MemStore::new() };
        let mut times: Vec<f64> = Vec::new();
        let mut work = 0;
        let mut fault = String::new();
        let mut spent = 0.0;
        for rep in 0..warm + reps {
            // A slow tick a few times at most.
            if spent > 3e9 {
                break;
            }
            host.store = MemStore::new();
            let owner = c.owner.map(|src| {
                let op = compile(c.name, src);
                let (mem, _) = host.store.open("owner");
                let mut om: Machine<u32> = Machine::new();
                let mut bot = om.start_from(&op, &mut host, &mem).expect("the owner's start");
                for _ in 0..4 {
                    assert!(om.tick(&op, &mut bot, &mut host, false).error().is_none(), "the owner's tick");
                }
                (op, om, bot)
            });
            let (mem, _) = host.store.open("bot");
            let mut bot = m.start_from(&p, &mut host, &mem).expect("a start");
            // What the top level put in memory saved before the tick, as a bot's earlier ticks would have.
            host.store.save();
            let t = Instant::now();
            let o = m.tick(&p, &mut bot, &mut host, false);
            black_box(o.sent());
            work = o.work;
            fault = o.error().map_or(String::new(), |e| e.message.chars().take(40).collect());
            if c.name.starts_with("memory") {
                host.store.send(m.take_requests());
                host.store.end_tick();
            }
            let ns = t.elapsed().as_nanos() as f64;
            if rep < warm {
                continue;
            }
            times.push(ns);
            spent += ns;
            drop(owner);
        }
        times.sort_by(f64::total_cmp);
        let (best, median, worst) = (times[0], times[times.len() / 2], times[times.len() - 1]);
        let w = work.max(1) as f64;
        println!(
            "{:<28} {:>7} {:>12.1} {:>9.2} {:>9.2} {:>9.2} {:>12}  {}",
            c.name,
            work,
            best / 1000.0,
            best / w,
            median / w,
            worst / w,
            m.bytes(),
            fault
        );
        // The bench's columns as the ruler's rows (measure.rs `tsv`): a script is one method, its reps its calls.
        use std::fmt::Write as _;
        let _ = writeln!(
            rows,
            "nodes\t-\t-\t{}\t{}\tall\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{work}\t{work}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
            group(c.name),
            c.name,
            times.len(),
            times.iter().sum::<f64>() / times.len() as f64,
            median,
            worst,
            worst,
            worst,
            median / w,
            worst / w,
            worst / w,
            worst / w,
            best / w
        );
        // Each script's scratch its own: a big one's left behind would count in the next.
        m = Machine::new();
    }
    if let Some(path) = tsv {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).expect("--tsv");
        f.write_all(rows.as_bytes()).expect("--tsv written");
    }
}

/// What a script's time scales with, for its price on another machine (probes/compare.py): the interpreter's
/// dispatch and arithmetic, text, lists' items copied or gone through, Sets' and Maps' hashing, shared memory's copies
/// and saves, and the host's answers as the runtime makes and reads them.
fn group(name: &str) -> &'static str {
    let n = name.trim_start_matches("big: ").trim_start_matches("dag: ").trim_start_matches("grow: ");
    if name.starts_with("memory") {
        "lang-memory"
    } else if name.starts_with("object") || name.starts_with("spread") {
        "lang-object"
    } else if n.contains("set ") || n.contains("Set") || n.contains("map ") || n.contains("Map") {
        "lang-collection"
    } else if n.starts_with("text") || n.contains("texts") || n.starts_with("template") || n.contains("fraction") {
        "lang-text"
    } else if n.starts_with("list")
        || n.contains("spread")
        || n.contains("keeps")
        || n.contains("kept")
        || n.contains("returned")
        || n.contains("acting")
        || n.starts_with("const list")
        || n.starts_with("index")
        || n.starts_with("for of")
        || n.contains("unshift")
    {
        "lang-list"
    } else if n.starts_with("bot")
        || n.starts_with("thing")
        || n.starts_with("def")
        || n.starts_with("command")
        || n.contains("handed")
        || n.starts_with("warning")
        || n.starts_with("cpu")
        || n.starts_with("done")
    {
        "lang-host"
    } else {
        "lang-interp"
    }
}
