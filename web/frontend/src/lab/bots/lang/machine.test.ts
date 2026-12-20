import assert from "node:assert/strict";
import {test} from "node:test";
import {compileModules} from "./compiler.ts";
import {ROUTE_PLAN, STEP} from "./costs.ts";
import type {Compiled} from "./ir.ts";
import {lineCosts} from "./code.ts";
import {aside, crash, shown, start, tick, Trapped} from "./machine.ts";
import type {Host} from "./value.ts";

function compiled(src: string): Compiled {
    const r = compileModules(new Map([["script.ts", src]]), "script.ts");
    if (!r.ok) assert.fail(r.errors.map((e) => `${src.slice(e.at, e.end)}: ${e.message}`).join("\n"));
    return r.program;
}

/** A game of one fact, the bot's x. */
function hostOf(x: () => number): Host {
    return {
        bot: (name) => {
            if (name === "x") return x();
            throw new Error(`bot.${name}`);
        },
        member: (_, name) => {
            throw new Error(`a thing's ${name}`);
        },
        def: (_, name) => {
            throw new Error(`a def's ${name}`);
        },
        lookup: () => "no lookups here",
        lacks: () => null,
        command: (fn) => (fn === "idle" ? {packet: {k: "idle"}, why: ""} : {warn: `no ${fn}`}),
        compare: () => null,
    };
}

const COUNTER = `let ticks = 0;
let seen = [bot.x];
export function onTick(): Action {
    ticks += 1;
    seen = [...seen, bot.x];
    return idle();
}`;

void test("a script's variables read as each tick left them, and are shown as a template string shows them", () => {
    const p = compiled(COUNTER);
    let x = 5;
    const host = hostOf(() => x++);
    const s = start(p, host);
    assert.deepEqual({...s.state}, {"script.ts#ticks": 0, "script.ts#seen": [5]});
    const r = tick(p, s.state, s.consts, host);
    assert.equal(r.error, null);
    assert.equal(r.wrote, true);
    assert.equal(r.doing, "waiting: idle");
    assert.deepEqual({...s.state}, {"script.ts#ticks": 1, "script.ts#seen": [5, 6]});
    assert.deepEqual({...shown(s.state)}, {"script.ts#ticks": "1", "script.ts#seen": "5,6"});
});

void test("an edited script starts from the variables it still declares, by name", () => {
    let x = 5;
    const host = hostOf(() => x++);
    const before = compiled(COUNTER);
    const s = start(before, host);
    tick(before, s.state, s.consts, host);
    const after = compiled(COUNTER.replace("let seen = [bot.x];", "let seen = [0];\nlet fresh = bot.x;"));
    const t = start(after, host, s.state);
    assert.deepEqual({...t.state}, {"script.ts#ticks": 1, "script.ts#seen": [5, 6], "script.ts#fresh": 7});
    tick(after, t.state, t.consts, host);
    assert.deepEqual({...t.state}, {"script.ts#ticks": 2, "script.ts#seen": [5, 6, 8], "script.ts#fresh": 7});
    // The script before is its own still.
    assert.deepEqual({...s.state}, {"script.ts#ticks": 1, "script.ts#seen": [5, 6]});
});

void test("what the host throws is thrown on, and the script runs on", () => {
    const p = compiled(COUNTER);
    let fail = false;
    const host = hostOf(() => {
        if (fail) throw new RangeError("the game broke");
        return 1;
    });
    const s = start(p, host);
    fail = true;
    assert.throws(() => tick(p, s.state, s.consts, host), new RangeError("the game broke"));
    fail = false;
    assert.equal(tick(p, s.state, s.consts, host).error, null);
});

void test("the runtime failing stops no page: its bots start afresh, and scripts compile on", () => {
    const p = compiled(COUNTER);
    let x = 5;
    const host = hostOf(() => x++);
    const s = start(p, host);
    tick(p, s.state, s.consts, host);
    assert.deepEqual({...s.state}, {"script.ts#ticks": 1, "script.ts#seen": [5, 6]});

    assert.throws(crash, Trapped);
    assert.deepEqual({...shown(s.state)}, {});

    const r = tick(p, s.state, s.consts, host);
    assert.equal(r.error, null);
    assert.deepEqual({...s.state}, {"script.ts#ticks": 1, "script.ts#seen": [7, 8]});
    // A script edited over the failure starts afresh too, and a new one as ever.
    const edited = start(compiled(COUNTER.replace("ticks += 1", "ticks += 2")), host, s.state);
    assert.equal(edited.state["script.ts#ticks"], 1);
    const again = compiled(COUNTER);
    const other = start(again, host);
    assert.equal(tick(again, other.state, other.consts, host).error, null);
});

void test("a tick's lines: each has what ran within it, a route's price where it was asked for, and they are the tick", () => {
    const src = `function dear(n: number): number {
    let k = 0;
    while (k < 200) k += 1;
    return k + n;
}

function far(): number { return bot.x; }

export function onTick(): Action {
    const a = dear(1);
    let sum = 0;
    for (const x of [1, 2, 3]) {
        sum += dear(x);
    }
    const at = far();
    if (sum > at + a) return idle();
    return idle();
}`;
    const p = compiled(src);
    const ROUTE = ROUTE_PLAN;
    // The bot's x is asked through a route's plan: its price beside the tick's work.
    const host = hostOf(() => {
        aside(ROUTE);
        return 5;
    });
    const s = start(
        p,
        hostOf(() => 5),
    );
    const r = tick(p, s.state, s.consts, host);
    assert.equal(r.error, null);
    assert.equal(r.aside, ROUTE);
    const plain = tick(
        p,
        s.state,
        s.consts,
        hostOf(() => 5),
    );
    assert.deepEqual([plain.work, plain.host, plain.aside], [r.work, r.host, 0], "the tick is charged none of it");
    const lines = src.split("\n");
    const costs = new Map(lineCosts(src, r, 0).map((c) => [lines[c.line].trim(), c]));
    const of = (line: string) => costs.get(line)?.units ?? 0;
    // onTick's first line has the tick: its work and the route's price; its own lines together are that.
    assert.equal(of("export function onTick(): Action {"), r.work + ROUTE);
    assert.equal(costs.get("export function onTick(): Action {")?.part, 1);
    assert.equal(costs.get("export function onTick(): Action {")?.heat, 3);
    assert.equal(costs.get("let sum = 0;")?.heat, 0, "a line among the others");
    assert.equal(costs.get("const at = far();")?.heat, 3, "the route's line has most of the tick");
    const own = ["const a = dear(1);", "let sum = 0;", "for (const x of [1, 2, 3]) {", "const at = far();"];
    assert.equal(own.reduce((n, l) => n + of(l), 0) + of("if (sum > at + a) return idle();"), r.work + ROUTE);
    // A cheap-looking line has what it called; the loop its three runs, as its body's line has.
    assert.ok(of("const a = dear(1);") > 200 * STEP);
    assert.ok(of("for (const x of [1, 2, 3]) {") > 3 * 200 * STEP);
    assert.ok(of("sum += dear(x);") > 3 * 200 * STEP && of("sum += dear(x);") < of("for (const x of [1, 2, 3]) {"));
    // The function's first line has its four calls; its own lines within are its total.
    const dear = of("function dear(n: number): number {");
    assert.equal(dear, of("let k = 0;") + of("while (k < 200) k += 1;") + of("return k + n;"));
    // The route's price is on the line that asked; a function on one line shows its total once.
    assert.ok(of("const at = far();") > ROUTE && of("const at = far();") < ROUTE + 100 * STEP);
    assert.ok(of("function far(): number { return bot.x; }") < of("const at = far();"));
    assert.ok(of("function far(): number { return bot.x; }") > ROUTE);
    // A line that did not run, and a line of nothing that costs, have none.
    assert.equal(of("return idle();"), 0);
    assert.equal(of("}"), 0);
    // An aside said outside a tick is no later tick's.
    aside(ROUTE);
    assert.equal(
        tick(
            p,
            s.state,
            s.consts,
            hostOf(() => 5),
        ).aside,
        0,
    );
});
