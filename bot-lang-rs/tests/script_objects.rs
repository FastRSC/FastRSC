//! A script's objects (`{a: 1}`): fields read and written as JavaScript reads and writes them, in its order of keys;
//! what JavaScript has that a bot's has not refused where it is written or faulting where it is met; a field named in
//! the code found by the object's shape for what a list's item costs; and every change undone with its tick.

mod world;

use bot_lang::api::{BUDGET, FIELD, FIND};
use bot_lang::{Bot, Machine, Program};
use world::{World, compile, refused, started, tick};

/// A top-level variable as the trace writes it.
fn literal(p: &Program, m: &Machine<u32>, bot: &Bot<u32>, host: &World, name: &str) -> String {
    let i = p.globals().position(|(n, _)| n == name).expect("the variable");
    m.literal(p, host, &bot.globals()[i])
}

fn run(body: &str) -> String {
    let (p, mut m, mut bot, mut host) = started(&format!(
        "let out: unknown = 0;\nexport function onTick(): Action {{\n    {body}\n    return idle();\n}}\n"
    ));
    let got = tick(&p, &mut m, &mut bot, &mut host);
    assert_eq!(got, None, "{body}");
    literal(&p, &m, &bot, &host, "out")
}

fn fault(body: &str) -> String {
    let (p, mut m, mut bot, mut host) = started(&format!(
        "let out: unknown = 0;\nexport function onTick(): Action {{\n    {body}\n    return idle();\n}}\n"
    ));
    tick(&p, &mut m, &mut bot, &mut host).unwrap_or_else(|| panic!("no fault: {body}"))
}

#[test]
fn objects_read_and_write_as_javascript_does() {
    for (body, want) in [
        ("out = {a: 1, b: \"x\"};", "{a: 1, b: \"x\"}"),
        ("const o = {a: 1, a: 2, b: 3}; out = o;", "{a: 2, b: 3}"),
        ("const o: Record<string, number> = {}; o.x = 1; o.y = 2; o.x += 5; out = o;", "{x: 6, y: 2}"),
        ("const o = {a: 1}; out = [o.a, (o as Record<string, unknown>).b];", "[1, undefined]"),
        ("const k = \"z\"; const o = {[k]: 1, [\"q\" + 1]: 2}; out = o;", "{z: 1, q1: 2}"),
        (
            "const o: Record<string, number> = {b: 1, 2: 2, a: 3, 1: 4, \"01\": 5}; out = Object.keys(o);",
            "[\"1\", \"2\", \"b\", \"a\", \"01\"]",
        ),
        (
            "const o: Record<number, string> = {}; o[3] = \"c\"; o[1] = \"a\"; out = [Object.keys(o), o[1], o[\"3\"]];",
            "[[\"1\", \"3\"], \"a\", \"c\"]",
        ),
        ("const o = {a: 1, b: 2}; out = [Object.values(o), Object.entries(o)];", "[[1, 2], [[\"a\", 1], [\"b\", 2]]]"),
        (
            "const o: Record<string, number> = {a: 1, b: 2}; delete o.a; out = [o, \"a\" in o, \"b\" in o, delete o.zz];",
            "[{b: 2}, false, true, true]",
        ),
        ("const a = {x: 1, y: 2}; out = {...a, y: 3, ...undefined, z: 4};", "{x: 1, y: 3, z: 4}"),
        ("const t = {a: 1}; const r = Object.assign(t, {b: 2}, {a: 3}); out = [t, r == t];", "[{a: 3, b: 2}, true]"),
        ("const o = {n: {m: [1, {k: 2}]}}; o.n.m.push(3); out = o;", "{n: {m: [1, {k: 2}, 3]}}"),
        ("const o = {a: 1}; out = `${o}` + (o == o) + ({} == {});", "\"[object Object]truefalse\""),
        ("const o: {a?: {b: number}} = {}; out = [o.a?.b, o?.a];", "[undefined, undefined]"),
        ("const o = {x: 1, length: 2, size: 3, id: 4}; out = [o.x, o.length, o.size, o.id];", "[1, 2, 3, 4]"),
        (
            "const o: Record<string, number> = {}; let i = 0; while (i < 40) { o[`k${i}`] = i; i += 1; } delete o.k3; out = [Object.keys(o).length, o.k39, o.k3];",
            "[39, 39, undefined]",
        ),
        (
            "const o: Record<string, number> = {}; let i = 0; while (i < 40) { o[\"k\" + i] = i; i += 1; } out = Object.keys(o)[33];",
            "\"k33\"",
        ),
    ] {
        assert_eq!(run(body), want, "{body}");
    }
}

#[test]
fn what_an_object_of_javascript_has_and_a_bots_has_not_is_refused() {
    let head = "export function onTick(): Action {\n    ";
    let tail = "\n    return idle();\n}\n";
    for (code, says) in [
        ("const o = {f() { return 1; }};", "no methods, getters or setters"),
        ("const o = {get f() { return 1; }};", "no methods, getters or setters"),
        ("const o = {__proto__: 1};", "object's own"),
        ("const o = {a: 1}; const s = o.toString;", "object's own"),
        ("bot.x = 1;", "bot's facts are its own"),
        ("const o = {a: 1}; o.a.b();", "No such method: b."),
    ] {
        let got = refused(&format!("{head}{code}{tail}"));
        assert!(got.contains(says), "{code}: {got}");
    }
}

#[test]
fn what_an_object_cannot_do_faults_where_it_is_met() {
    for (body, says) in [
        ("const o = {a: 1}; for (const x of o as unknown as number[]) {}", "for…of goes through a list"),
        ("const o = {a: 1}; out = [...(o as unknown as number[])];", "An object is spread"),
        ("const o = {a: 1}; out = new Set(o as unknown as number[]);", "new Set takes a list"),
        ("const o = {a: 1} as unknown as {push(x: number): void}; o.push(1);", "An object has no methods"),
        (
            "const o: Record<string, number> = {}; o[true as unknown as string] = 1;",
            "An object's key is a text or a number.",
        ),
        ("const o: Record<string, number> = {}; o[\"__proto__\"] = 1;", "object's own"),
        ("const l = [1]; out = (l as unknown as {q: number}).q;", "Only an object has a field q"),
        ("const u = undefined as unknown as {q: number}; out = u.q;", "undefined has no field q"),
        ("out = Object.keys([1] as unknown as object);", "Object.keys takes an object."),
        ("out = \"a\" in ([1] as unknown as object);", "`in` looks for a field of an object."),
    ] {
        let got = fault(body);
        assert!(got.contains(says), "{body}: {got}");
    }
}

#[test]
fn an_optional_index_reads_undefined_where_what_it_indexes_is_undefined() {
    for (body, want) in [
        ("const l: number[][] | undefined = undefined; out = [l?.[0], l?.[0].length];", "[undefined, undefined]"),
        ("const l: number[][] | undefined = [[1, 2]]; out = [l?.[0][1], l?.[1]?.[0]];", "[2, undefined]"),
        (
            "const o: Record<string, {n: number}> | undefined = {a: {n: 1}}; out = [o?.[\"a\"].n, o?.[\"b\"]?.n];",
            "[1, undefined]",
        ),
        (
            "const k: number[] = []; const l: number[] | undefined = undefined; out = [l?.[k.push(1)], k.length];",
            "[undefined, 0]",
        ),
        (
            "out = [bot.botMemory(\"nobody\")?.[\"k\"], bot.botMemory(\"nobody\")?.[\"k\"]?.x];",
            "[undefined, undefined]",
        ),
    ] {
        assert_eq!(run(body), want, "{body}");
    }
    let head = "function f(): number {\n    return 1;\n}\nexport function onTick(): Action {\n    ";
    let tail = "\n    return idle();\n}\n";
    for (code, says) in [
        ("const l = [1]; delete l?.[0];", "Only an object's field is deleted"),
        ("const l = [1]; const n = l.at?.(0);", "?.() is not supported"),
        ("const n = Math.max?.(1);", "?.() is not supported"),
        ("const n = f?.();", "?.() is not supported"),
    ] {
        let got = refused(&format!("{head}{code}{tail}"));
        assert!(got.contains(says), "{code}: {got}");
    }
}

/// What `step` costs after `setup`, as `bot.cpu` counts it.
fn cost(setup: &str, step: &str) -> u32 {
    let src = format!(
        "let d = 0;
let keep: unknown = 0;
export function onTick(): Action {{
    {setup}
    const before = bot.cpu.used();
    {step}
    d = bot.cpu.used() - before;
    return idle();
}}
"
    );
    let p = compile(&src);
    let mut m = Machine::new();
    let mut host = World { x: 3.0, read: Vec::new(), npcs: 0 };
    let mut bot = m.start(&p, &mut host).expect("a start");
    let o = m.tick_within(&p, &mut bot, &mut host, false, BUDGET);
    assert!(o.error().is_none(), "{step}: {:?}", o.error());
    let i = p.globals().position(|(n, _)| n == "d").expect("d");
    let d: f64 = m.show(&p, &host, &bot.globals()[i]).parse().expect("a number");
    d.round() as u32
}

/// An object of `n` fields, named or by computed keys.
fn fields(n: usize, computed: bool) -> String {
    let mut s = String::from("const o: Record<string, number> = {};");
    for i in 0..n {
        if computed {
            s += &format!(" o[\"f\" + {i}] = {i};");
        } else {
            s += &format!(" o.f{i} = {i};");
        }
    }
    s
}

#[test]
fn a_named_field_costs_what_a_list_item_costs_and_a_computed_one_what_a_maps_key_costs() {
    // `o.f2` is a node fewer than `l[2]`, the index's, and costs it as `FIELD`.
    let item = cost("const l = [1, 2, 3];", "const x = l[2];");
    let map = cost("const m = new Map([[\"f2\", 1]]); const k = \"f2\";", "const x = m.get(k);");
    for n in [3, 32] {
        let setup = format!("{} const k = \"f2\";", fields(n, false));
        assert_eq!(cost(&setup, "const x = o.f2;"), item, "{n} fields");
        assert_eq!(cost(&setup, "const x = o.zz;"), item, "{n} fields, none of the name");
        assert_eq!(cost(&setup, "const x = o[k];"), map, "{n} fields");
    }
    // Past its shape's fields, and once one is deleted, a field named is found by the index, as a Map's key.
    let indexed = item - FIELD + FIND;
    assert_eq!(cost(&fields(40, false), "const x = o.f2;"), indexed);
    assert_eq!(cost(&format!("{} delete o.f0;", fields(3, false)), "const x = o.f2;"), indexed);
    assert_eq!(cost(&fields(3, true), "const x = o.f2;"), indexed);
}

#[test]
fn a_tick_undone_puts_back_every_change_to_an_object() {
    let (p, mut m, mut bot, mut host) = started(
        "let named: Record<string, unknown> = {a: 1, b: [2]};
let wide: Record<string, number> = {};
let gone: Record<string, number> = {x: 1, y: 2};
let out = \"\";
export function onTick(): Action {
    if (bot.x == 3 && out == \"\") {
        let i = 0;
        while (i < 31) { wide[`w${i}`] = i; i += 1; }
        out = \"set\";
        return idle();
    }
    named.c = 3;
    named.a = {deep: 1};
    named.d = 4;
    delete named.b;
    named[\"e\" + 1] = 5;
    wide.w0 = 100;
    wide.zz = 1;
    wide.zy = 2;
    gone.z = 3;
    delete gone.x;
    Object.assign(gone, {q: 9});
    out = `${Object.keys(named)} ${Object.keys(wide).length} ${Object.keys(gone)}`;
    while (bot.x == 5) {}
    return idle();
}
",
    );
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    let all = |m: &Machine<u32>, bot: &Bot<u32>, host: &World| {
        ["named", "wide", "gone"].map(|n| literal(&p, m, bot, host, n)).join(" ")
    };
    let before = all(&m, &bot, &host);
    let kept = bot.kept();
    host.x = 5.0;
    let o = m.tick_within(&p, &mut bot, &mut host, false, 6000);
    assert!(o.over);
    m.undo(&mut bot);
    assert_eq!(all(&m, &bot, &host), before);
    assert_eq!(bot.kept(), kept);
    // Read the same after: the shapes put back find their fields as before.
    host.x = 4.0;
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    assert_eq!(literal(&p, &m, &bot, &host, "out"), "\"a,c,d,e1 33 y,z,q\"");
    let i = p.globals().position(|(n, _)| n == "named").expect("named");
    assert_eq!(m.literal(&p, &host, &bot.globals()[i]), "{a: {deep: 1}, c: 3, d: 4, e1: 5}");
}

#[test]
fn an_object_kept_counts_its_fields_and_lets_them_go() {
    let (p, mut m, mut bot, mut host) = started(
        "let o: Record<string, unknown> = {};
export function onTick(): Action {
    if (bot.x == 3) { o.a = \"some text kept\"; o.b = [1, 2, 3]; }
    if (bot.x == 4) { delete o.a; delete o.b; }
    return idle();
}
",
    );
    let empty = bot.kept();
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    let full = bot.kept();
    assert!(full > empty + 3 * 16, "{empty} {full}");
    host.x = 4.0;
    assert_eq!(tick(&p, &mut m, &mut bot, &mut host), None);
    // What it held let go of; the index it took for the delete stays, as a Map's does.
    assert!(bot.kept() < full, "{} {full}", bot.kept());
}
