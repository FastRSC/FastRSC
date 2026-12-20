//! What a unit of work costs: scripts written to spend a tick's whole budget (api.rs `BUDGET`) on one kind of node or
//! charge each, run against a host that answers at once, so that the time is the runtime's. Per script: the units the
//! tick charged, its time, the time a unit, and the scratch the machine held after it. The `big` scripts first grow an
//! operand (a list, text) with a few nodes, then spend the rest on one node kind over it: their time is what one node
//! can cost. The `dag` scripts grow a list of itself twice over (`a = [a, a]`), each level doubling the items a
//! traversal visits: what going through one costs, item by item. The `memory` scripts' time takes in what the host does
//! after the tick: the bot's memory saved, its requests of `memory.user` done. docs/bot-lang-work.md has the units'
//! calibration.
//!
//!   cargo bench --bench nodes [-- <script substring | =script>...] [--reps N]

use bot_lang::api::{Command, CompareOp, Name};
use bot_lang::mem::{MemStore, MemoryStore, Shared};
use bot_lang::{Cx, Host, Machine, Made, Program, Value};
use std::hint::black_box;
use std::time::Instant;

/// A host that answers every fact at once: numbers, a handle for a thing, a short list for a list, and for `bot.players`
/// 2^12 things, the keys of a big Set. Its memory is a store of its own.
struct Synth {
    store: MemStore,
}

const KINDS: [&str; 5] = ["npc", "scenery", "wall", "item", "player"];

impl Host for Synth {
    type Packet = u32;

    fn shared(&mut self) -> Shared {
        self.store.shared()
    }

    fn kind_name(&self, kind: u8) -> &str {
        KINDS[kind as usize]
    }

    fn bot(&mut self, cx: &mut Cx<u32>, name: Name, _: Option<&[Value<u32>]>) -> Value<u32> {
        match name {
            Name::Realm => cx.text("radium"),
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
}

const fn case(name: &'static str, top: &'static str, body: &'static str) -> Case {
    Case { name, top, body, n: 0 }
}

const fn big(name: &'static str, n: u32, body: &'static str) -> Case {
    Case { name, top: "", body, n }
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
    case("def's fact", "", "let x = 0;\n    while (true) { x = ItemId.LOGS.value; }"),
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
        "memory: user requests, 64",
        "",
        "let i = 0;\n    while (i < 64) { memory.user.getAndIncrement(\"ticks\"); i += 1; }",
    ),
    case(
        "memory: user requests of 2^10",
        LIST,
        "let i = 0;\n    while (i < 64) { memory.user.getAndSet(\"k\", A); i += 1; }",
    ),
    case("memory: world set 2^10", LIST, "while (true) { memory.world.set(\"k\", A); }"),
    case(
        "memory: world get 2^10",
        LIST,
        "memory.world.set(\"k\", A);\n    let a = A;\n    while (true) { a = memory.world.get<number[]>(\"k\") ?? A; }",
    ),
    case(
        "memory: world CAS 2^10",
        LIST,
        "memory.world.set(\"k\", A);\n    while (true) { memory.world.compareAndSet(\"k\", A, A); }",
    ),
    case("memory: world texts 2^10", TEXTS, "while (true) { memory.world.set(\"k\", A); }"),
    case(
        "memory: world get texts 2^10",
        TEXTS,
        "memory.world.set(\"k\", A);\n    let a = A;\n    while (true) { a = memory.world.get<string[]>(\"k\") ?? A; }",
    ),
    case(
        "memory: world set bools 2^12",
        BOOLS,
        "let i = 0;\n    while (i < 8) { memory.world.set(\"k\", A); i += 1; }",
    ),
    case(
        "memory: world get bools 2^12",
        BOOLS,
        "memory.world.set(\"k\", A);\n    let a = A;\n    let i = 0;\n    while (i < 8) { a = memory.world.get<boolean[]>(\"k\") ?? A; i += 1; }",
    ),
    case(
        "memory: world set lists 2^10",
        LISTS,
        "let i = 0;\n    while (i < 8) { memory.world.set(\"k\", A); i += 1; }",
    ),
    case(
        "memory: world get lists 2^10",
        LISTS,
        "memory.world.set(\"k\", A);\n    let a = A;\n    let i = 0;\n    while (i < 8) { a = memory.world.get<number[][]>(\"k\") ?? A; i += 1; }",
    ),
    case(
        "memory: bot re-save 2^8 of 8",
        "function lists(): number[][] {\n    const a: number[][] = [];\n    let i = 0;\n    while (i < 256) { a.push([1, 2, 3, 4, 5, 6, 7, 8]); i += 1; }\n    return a;\n}\nconst A = lists();\nconst S = bot.memory.set(\"k\", A);",
        "for (const l of A) { l[0] = 2; }",
    ),
    // Bounded: to the budget it would hold 2.2 GB.
    case(
        "grow: list by one, 6000",
        "",
        "let a = [0];\n    let i = 0;\n    while (i < 6000) { a = [...a, 0]; i += 1; }",
    ),
];

/// A list of 2^10 numbers, made at the top level.
const LIST: &str = "function numbers(): number[] {\n    const a: number[] = [];\n    let i = 0;\n    while (i < 1024) { a.push(i * 7); i += 1; }\n    return a;\n}\nconst A = numbers();";

/// A list of 2^10 texts of 8 characters, made at the top level.
const TEXTS: &str = "function texts(): string[] {\n    const a: string[] = [];\n    let i = 0;\n    while (i < 1024) { a.push(`item${i + 1000}`); i += 1; }\n    return a;\n}\nconst A = texts();";

/// A list of 2^12 `true`, made at the top level.
const BOOLS: &str = "function bools(): boolean[] {\n    let a = [true];\n    while (a.length < 4096) { a = [...a, ...a]; }\n    return a;\n}\nconst A = bools();";

/// A list of 2^10 empty lists, made at the top level.
const LISTS: &str = "function lists(): number[][] {\n    const a: number[][] = [];\n    let i = 0;\n    while (i < 1024) { a.push([]); i += 1; }\n    return a;\n}\nconst A = lists();";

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
    println!("{:<28} {:>7} {:>12} {:>9} {:>12}  {}", "script", "units", "us/tick min", "ns/unit", "scratch B", "fault");
    let mut m: Machine<u32> = Machine::new();
    for c in CASES {
        // `=name` names a script exactly; anything else is a part of its name.
        let wanted = |f: &&String| f.strip_prefix('=').map_or_else(|| c.name.contains(f.as_str()), |n| c.name == n);
        if !filter.is_empty() && !filter.iter().any(wanted) {
            continue;
        }
        let p = compile(c.name, &source(c));
        let mut host = Synth { store: MemStore::new() };
        let mut best = f64::INFINITY;
        let mut work = 0;
        let mut fault = String::new();
        let mut spent = 0.0;
        for _ in 0..reps {
            // A slow tick a few times at most.
            if spent > 3e9 {
                break;
            }
            host.store = MemStore::new();
            let mut bot = m.start(&p, &mut host).expect("a start");
            let t = Instant::now();
            let o = m.tick(&p, &mut bot, &mut host, false);
            black_box(o.sent());
            work = o.work;
            fault = o.error().map_or(String::new(), |e| e.message.chars().take(40).collect());
            if c.name.starts_with("memory") {
                host.store.send("bot", m.take_requests());
                host.store.save_bot("bot", bot.take_save(&p));
                host.store.end_tick();
            }
            let ns = t.elapsed().as_nanos() as f64;
            best = best.min(ns);
            spent += ns;
        }
        println!(
            "{:<28} {:>7} {:>12.1} {:>9.2} {:>12}  {}",
            c.name,
            work,
            best / 1000.0,
            best / work as f64,
            m.bytes(),
            fault
        );
        // Each script's scratch its own: a big one's left behind would count in the next.
        m = Machine::new();
    }
}
