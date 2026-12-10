import assert from "node:assert/strict";
import {test} from "node:test";
import {
    clauseFits,
    condOf,
    condUses,
    condWouldCycle,
    defaultClause,
    evalCond,
    evaluate,
    factType,
    flowUses,
    makeFact,
    OPS,
    PROPS,
    TEMPLATES,
    VALUE_KINDS,
    wouldCycle,
    type Clause,
    type Memory,
    type Program,
    type Trace,
} from "./program.ts";
import {canDrop, drop, insertIndex, moveRow, nameCond, setCond} from "./edit.ts";
import {attack, die, newSim, setBlocked, setOutOfStock, steal, step, view, type Sim} from "./sim.ts";

const crumbs = (t: Trace | null) => (t?.chain ?? []).map((f) => f.flow).join(" › ");
const fired = (t: Trace, depth = 0) => t.chain[depth]?.fired;
const wood = () => TEMPLATES.Woodcutter();

/** A sim with the bot wearing a bronze axe, at a tile, with `logs` willow logs. */
function ready(at: {x: number; y: number}, logs = 0, seed = 1): Sim {
    const s = newSim(seed);
    s.me.inv = s.me.inv.filter((i) => i !== "Bronze axe");
    s.me.worn = "Bronze axe";
    s.me.inv.push(...Array<string>(logs).fill("Willow logs"));
    s.me.x = at.x;
    s.me.y = at.y;
    return s;
}
const WILLOWS = {x: 19, y: 7};
const BANK = {x: 3, y: 9};

function once(p: Program, s: Sim, mem: Memory = {}) {
    return evaluate(p, view(s), mem);
}

function run(s: Sim, p: Program, n: number) {
    for (let i = 0; i < n && !s.stopped; i++) step(s, p);
}

const said = (s: Sim, re: RegExp) => s.log.some((l) => re.test(l.text));

void test("the top row fires first: no axe worn, the bot equips the one it holds", () => {
    const {trace} = once(wood(), newSim(1));
    assert.equal(crumbs(trace), "Woodcutter › Have");
    assert.equal(trace.chain[0].rows[0].cond, "Equipment has not Axes (0) ✓");
    assert.deepEqual(trace.act, {
        k: "equip",
        items: ["Rune axe", "Adamant axe", "Mithril axe", "Steel axe", "Iron axe", "Bronze axe"],
    });
    assert.equal(trace.chain[0].rows[7].verdict, "below");
});

void test("each clause shows its value and whether it held", () => {
    const s = ready(WILLOWS, 3);
    const {trace} = once(wood(), s);
    assert.equal(fired(trace), 6);
    assert.equal(trace.chain[0].rows[3].cond, "Minutes since progress 0:00 ≥ 5 ✗");
    assert.equal(trace.chain[0].rows[6].cond, "Distance to nearest Willow 1 ≤ 12 ✓");
    assert.deepEqual(trace.act, {k: "gather", res: "Willow"});
});

void test("a call runs a nested workflow, shown as a chain from the main one", () => {
    const p = wood();
    const s = ready(WILLOWS, 26);
    assert.equal(crumbs(once(p, s).trace), "Woodcutter", "counting the trip first");
    const {trace} = once(p, s, once(p, s).memory);
    assert.equal(crumbs(trace), "Woodcutter › Bank: deposit › Walk to");
    assert.equal(trace.act?.k, "walk");
});

void test("a started row keeps running after its When stops holding, until its Then is done", () => {
    const p = wood();
    const s = ready(BANK, 26);
    let r = once(p, s);
    assert.equal(fired(r.trace), 4, "counting the trip first");
    r = once(p, s, r.memory);
    assert.equal(fired(r.trace), 5);
    s.me.inv = s.me.inv.slice(0, 20);
    r = once(p, s, r.memory);
    assert.equal(r.trace.chain[0].rows[5].holds, false);
    assert.equal(fired(r.trace), 5, "still banking with the pack no longer full");
    assert.deepEqual(r.trace.act, {k: "deposit", items: ["Willow logs", "Oak logs"]});
    s.me.inv = s.me.inv.filter((i) => i !== "Willow logs");
    r = once(p, s, r.memory);
    assert.equal(r.trace.chain[0].rows[5].verdict, "done");
});

void test("a higher row interrupts a running one, which resumes afterwards", () => {
    const p = wood();
    const s = ready(WILLOWS, 26, 5);
    let r = once(p, s);
    r = once(p, s, r.memory);
    assert.equal(crumbs(r.trace), "Woodcutter › Bank: deposit › Walk to");
    attack(s);
    r = once(p, s, r.memory);
    assert.equal(crumbs(r.trace), "Woodcutter › Stay safe");
    assert.equal(r.trace.chain[0].rows[5].started, true);
    s.combat = null;
    r = once(p, s, r.memory);
    assert.equal(crumbs(r.trace), "Woodcutter › Bank: deposit › Walk to");
});

void test("out of food, staying fed fetches more from the bank before eating", () => {
    const s = ready(BANK);
    s.me.inv = [];
    s.me.hp = 10;
    const p = wood();
    let r = once(p, s);
    assert.equal(crumbs(r.trace), "Woodcutter › Stay fed › Have › Bank: withdraw");
    assert.deepEqual(r.trace.act, {k: "withdraw", n: 5, items: ["Shark", "Lobster", "Trout"]});
    s.me.inv = Array<string>(5).fill("Trout");
    r = once(p, s, r.memory);
    assert.equal(crumbs(r.trace), "Woodcutter › Stay fed");
    assert.deepEqual(r.trace.act, {k: "eat", items: ["Shark", "Lobster", "Trout"]});
});

void test("a row that cannot be done falls through, and says why", () => {
    const s = ready(WILLOWS);
    s.me.inv = [];
    s.me.hp = 10;
    s.banked = {};
    const {trace} = once(wood(), s);
    assert.equal(trace.chain[0].rows[1].verdict, "cant");
    assert.equal(trace.chain[0].rows[1].why, "Stay fed: nothing to do");
    assert.equal(fired(trace), 6);
});

void test("a blocked walk waits in place rather than falling through", () => {
    const s = ready(WILLOWS, 26);
    s.blocked = true;
    const p = wood();
    const r = once(p, s);
    const {trace} = once(p, s, r.memory);
    assert.equal(fired(trace), 5);
    assert.equal(trace.chain[0].rows[5].waiting, true);
    assert.equal(trace.chain[0].rows[5].why, "no path: the bridge is blocked");
    assert.equal(trace.act, null);
});

void test("a program survives a round trip through JSON", () => {
    const p = TEMPLATES.Miner();
    const s = newSim(2);
    assert.deepEqual(evaluate(JSON.parse(JSON.stringify(p)) as Program, view(s), {}), evaluate(p, view(s), {}));
});

void test("a call that would make a workflow call itself is a cycle, and the drop is refused", () => {
    const p = wood();
    assert.equal(wouldCycle(p, "Stay fed", "Stay fed"), true);
    assert.equal(wouldCycle(p, "Stay fed", "Woodcutter"), true, "Woodcutter calls Stay fed");
    assert.equal(wouldCycle(p, "Stay fed", "Stay safe"), false);
    assert.equal(canDrop(p, {flow: "Woodcutter"}, {flow: "Stay fed", at: 0}), false);
    assert.equal(canDrop(p, {flow: "Stay safe"}, {flow: "Stay fed", at: 0}), true);
    assert.equal(canDrop(p, {act: "eat"}, {flow: "Have", at: 0}), false, "shipped workflows are read only");
});

// Facts, clauses and named conditions.

void test("each property takes only its subjects, operators and values", () => {
    const hits = defaultClause(makeFact("hits"));
    assert.equal(factType(hits.fact), "number");
    assert.deepEqual(OPS.number, ["<", "≤", "=", "≠", "≥", ">"]);
    assert.equal(clauseFits(hits), true);
    assert.equal(clauseFits({...hits, op: "is"}), false, "a number takes no is");
    assert.equal(clauseFits({...hits, val: {t: {val: {list: "Food"}}}}), false, "a number takes no list");
    assert.equal(clauseFits({...hits, val: {t: {fact: makeFact("coins")}, arith: {op: "×", by: {pct: 50}}}}), true);
    assert.equal(clauseFits({...hits, fact: {p: "hits", of: {s: "player"}}}), false, "a player's hits are not seen");
    const inv = defaultClause(makeFact("holding"));
    assert.deepEqual([factType(inv.fact), inv.op], ["items", "has"]);
    assert.equal(clauseFits({...inv, op: "<"}), false);
    const where = defaultClause(makeFact("in"));
    assert.deepEqual(OPS[factType(where.fact)], ["is", "is not"]);
    assert.deepEqual(VALUE_KINDS.place, ["place", "param"]);
    assert.equal(clauseFits({...where, val: {t: {val: {num: 3}}}}), false);
    assert.equal(makeFact("distance").of.s, "player", "distance has no self");
    for (const prop of PROPS) assert.ok(clauseFits(defaultClause(makeFact(prop.p))), prop.p);
});

void test("a selector that finds nothing makes its clause false, and says none", () => {
    const s = newSim(1);
    const p = wood();
    const c: Clause = {fact: {p: "hits", of: {s: "attacker"}}, op: "<", val: {t: {val: {num: 100}}}};
    const r = evalCond(p, {items: [c]}, view(s), {});
    assert.deepEqual(r, {holds: false, text: "Hits of my attacker < 100: none ✗"});
    const not: Clause = {...c, op: "≥"};
    assert.equal(evalCond(p, {items: [not]}, view(s), {}).holds, false, "nor does its opposite hold");
    attack(s);
    assert.equal(evalCond(p, {items: [c]}, view(s), {}).holds, true);
});

void test("the shipped conditions give what the built-in ones did", () => {
    const p = wood();
    const s = newSim(21);
    const named = (name: string, args = {}) => evalCond(p, {items: [{named: name, args}]}, view(s), {}).holds;
    let seen = 0;
    for (let i = 0; i < 1500; i++) {
        step(s, p);
        if (i % 300 === 100) attack(s);
        if (i === 700) s.me.y = 1;
        const v = view(s);
        const me = s.me;
        const playersNear = s.others.filter((o) => Math.max(Math.abs(o.x - me.x), Math.abs(o.y - me.y)) <= 8).length;
        assert.equal(named("Inventory full"), v.invUsed >= v.invSize);
        assert.equal(named("Low HP"), v.hp * 100 < 50 * v.maxHp);
        assert.equal(named("Being attacked"), v.attacker != null);
        assert.equal(named("Player near in wilderness"), me.y < 3 && playersNear > 0);
        assert.equal(
            named("Out of", {Items: {list: "Food"}}),
            !me.inv.some((x) => ["Shark", "Lobster", "Trout"].includes(x)),
        );
        if (v.attacker) seen++;
    }
    assert.ok(seen > 0);
});

void test("a named condition is used by name, counted, and may not contain itself", () => {
    const p = wood();
    assert.equal(condUses(p, "Inventory full"), 2);
    assert.equal(flowUses(p, "Have"), 2);
    const q = nameCond(p, "Woodcutter", p.flows.Woodcutter.rows[3].id, "Idle");
    assert.ok(q);
    assert.deepEqual(q.flows.Woodcutter.rows[3].when, {items: [{named: "Idle"}]});
    assert.equal(condOf(q, "Idle")?.items.length, 1);
    assert.equal(nameCond(q, "Woodcutter", q.flows.Woodcutter.rows[4].id, "Idle"), null, "taken");
    const r = drop(q, {cond: "Inventory full"}, {cond: "Idle"});
    assert.ok(r);
    assert.equal(condWouldCycle(r, "Inventory full", "Idle"), true, "Idle uses Inventory full");
    assert.equal(canDrop(r, {cond: "Idle"}, {cond: "Idle"}), false);
    assert.equal(canDrop(r, {cond: "Idle"}, {cond: "Inventory full"}), false);
    assert.equal(canDrop(r, {cond: "Low HP"}, {cond: "Idle"}), true);
});

void test("editing a shipped condition makes the program's own copy, used from then on", () => {
    const p = wood();
    const {program, name} = setCond(p, "Low HP", {items: [defaultClause(makeFact("hitsPct"))]});
    assert.equal(name, "Low HP (mine)");
    assert.deepEqual(program.flows.Woodcutter.rows[1].when, {items: [{named: "Low HP (mine)"}]});
    assert.equal(condOf(program, "Low HP")?.items.length, 1, "the shipped one stays");
    assert.equal(setCond(program, name, {items: []}).name, name, "the copy is edited in place");
});

// Edits.

void test("rows move to an insertion index, which the pointer's height picks", () => {
    assert.deepEqual(moveRow(["a", "b", "c", "d"], 0, 3), ["b", "c", "a", "d"]);
    assert.deepEqual(moveRow(["a", "b", "c", "d"], 3, 0), ["d", "a", "b", "c"]);
    assert.deepEqual(moveRow(["a", "b", "c"], 1, 2), ["a", "b", "c"]);
    assert.deepEqual(insertIndex([10, 30, 50], 5), 0);
    assert.deepEqual(insertIndex([10, 30, 50], 31), 2);
    assert.deepEqual(insertIndex([10, 30, 50], 99), 3);
    const p = wood();
    const ids = p.flows.Woodcutter.rows.map((r) => r.id);
    const q = drop(p, {row: {flow: "Woodcutter", id: ids[6]}}, {flow: "Woodcutter", at: 0});
    assert.equal(q?.flows.Woodcutter.rows[0].id, ids[6]);
});

void test("library items dropped into a row become its Then or a clause of its When", () => {
    const p = wood();
    const row = p.flows["Stay fed"].rows[1].id;
    const a = drop(p, {flow: "Stay safe"}, {flow: "Stay fed", row, slot: "then"});
    assert.deepEqual(a?.flows["Stay fed"].rows[1].then, {call: "Stay safe", args: {}});
    const b = drop(p, {prop: "coins"}, {flow: "Stay fed", row, slot: "when"});
    assert.equal(b?.flows["Stay fed"].rows[1].when.items.length, 1);
    const c = drop(p, {cond: "Out of"}, {flow: "Stay fed", at: 2});
    assert.deepEqual(c?.flows["Stay fed"].rows[2].when, {items: [{named: "Out of", args: {Items: {list: "Food"}}}]});
    assert.equal(canDrop(p, {act: "eat"}, {flow: "Stay fed", row, slot: "when"}), false);
});

// The sim.

void test("the woodcutter equips its axe, fills its pack, banks it, and counts its trips", () => {
    const s = newSim(7);
    run(s, wood(), 1500);
    assert.ok(said(s, /^Equipped Bronze axe$/));
    assert.ok((s.banked["Willow logs"] ?? 0) > 0, JSON.stringify(s.log.slice(-10)));
    assert.ok(s.vars.Trips >= 1);
    assert.equal(s.vars.Trips, s.log.filter((l) => l.text.startsWith("Banked")).length);
    assert.equal(s.stopped, null);
});

void test("the miner banks its ore", () => {
    const s = newSim(3);
    run(s, TEMPLATES.Miner(), 900);
    assert.ok((s.banked["Iron ore"] ?? 0) > 0, JSON.stringify(s.log.slice(-10)));
});

void test("after a death the program recovers by itself: from the bank, then by earning and buying", () => {
    const s = newSim(17);
    const p = wood();
    run(s, p, 40);
    die(s);
    run(s, p, 300);
    assert.ok(said(s, /^Withdrew 1 Iron axe$/), JSON.stringify(s.log));
    assert.equal(s.me.worn, "Iron axe");
    die(s);
    run(s, p, 1500);
    assert.ok(said(s, /^Killed Goblin$/));
    assert.ok(said(s, /^Took \d+ coins$/));
    assert.ok(said(s, /^Bought Bronze axe for 16 coins$/), JSON.stringify(s.log.slice(-20)));
    assert.equal(s.me.worn, "Bronze axe");
});

void test("a shop with none is remembered: the next shop gets its turn, then the bot waits", () => {
    const s = newSim(4);
    const p = wood();
    die(s);
    s.me.coins = 30;
    s.banked = {};
    setOutOfStock(s, true);
    run(s, p, 400);
    assert.ok(said(s, /^Bob's Axes had none; remembered for 30 s$/));
    assert.ok(said(s, /^General store had none; remembered for 30 s$/), JSON.stringify(s.log));
    const shopRow = s.trace?.chain.flatMap((f) => f.rows).find((r) => r.memo);
    assert.ok(shopRow?.memo, "the failed row shows what it remembers");
    s.outOfStock = false;
    run(s, p, 400);
    assert.ok(said(s, /^Bought Bronze axe for/));
});

void test("evaluating only on change does what evaluating every tick does, for less", () => {
    const go = (always: boolean) => {
        const s = newSim(31);
        s.always = always;
        const p = wood();
        for (let i = 0; i < 2500; i++) {
            if (i === 400) die(s);
            if (i === 900) attack(s);
            if (i === 1200) setOutOfStock(s, true);
            if (i === 1250) die(s);
            if (i === 1700) setOutOfStock(s, false);
            step(s, p);
        }
        return s;
    };
    const a = go(false);
    const b = go(true);
    assert.deepEqual(a.log, b.log);
    assert.deepEqual([a.me, a.banked, a.vars], [b.me, b.banked, b.vars]);
    const skipped = a.evals.filter((e) => e.why == null).length;
    assert.ok(skipped > 10, `skipped ${skipped} of the last ${a.evals.length}`);
});

void test("an attack runs Stay safe until the NPC is dead", () => {
    const s = newSim(5);
    const p = wood();
    run(s, p, 30);
    attack(s);
    step(s, p);
    assert.ok(crumbs(s.trace).startsWith("Woodcutter › Stay safe"));
    run(s, p, 60);
    assert.ok(said(s, /^Killed Mugger$|^Died/));
});

void test("a stolen tree is let go and the next nearest taken", () => {
    const s = newSim(9);
    const p = wood();
    while (s.target == null) step(s, p);
    const first = s.target;
    steal(s);
    step(s, p);
    assert.ok(said(s, /^Willow taken by \w+, next nearest$/));
    assert.notEqual(s.target, first);
});

void test("a blocked bridge stops the bot after the no-progress time, saying why", () => {
    const s = newSim(11);
    const p = wood();
    while (s.me.x <= 12) step(s, p);
    setBlocked(s, true);
    s.me.inv.push(...Array<string>(30 - s.me.inv.length).fill("Willow logs"));
    run(s, p, 2000);
    assert.equal(s.stopped, "Minutes since progress ≥ 5: no path: the bridge is blocked");
});

void test("low on HP with no food, it fetches food from the bank and eats", () => {
    const s = newSim(13);
    const p = wood();
    while (s.me.x <= 12) step(s, p);
    s.me.inv = s.me.inv.filter((i) => i !== "Trout");
    s.me.hp = 10;
    run(s, p, 80);
    assert.ok(said(s, /^Withdrew 4 Lobster$/), JSON.stringify(s.log));
    assert.ok(said(s, /^Ate Lobster/));
});

void test("a row that cannot be done is logged once while it lasts", () => {
    const s = ready(BANK);
    const p = wood();
    s.banked = {};
    s.me.inv = [];
    s.me.hp = 10;
    for (let i = 0; i < 20; i++) {
        step(s, p);
        s.me.x = 3;
        s.me.y = 9;
    }
    assert.deepEqual(
        s.log.filter((l) => l.text.startsWith("Can't")).map((l) => l.text),
        ["Can't Stay fed Food: Stay fed: nothing to do"],
    );
});
