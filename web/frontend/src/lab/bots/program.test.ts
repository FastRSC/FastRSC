import assert from "node:assert/strict";
import {test} from "node:test";
import {evaluate, TEMPLATES, wouldCycle, type BotView, type Memory, type Program, type Trace} from "./program.ts";
import {attack, newSim, setBlocked, steal, step, view, type Sim} from "./sim.ts";

function fakeView(over: Partial<BotView> & {items?: Record<string, number>} = {}): BotView {
    const items = over.items ?? {Trout: 3};
    return {
        hp: 30,
        maxHp: 30,
        invUsed: 14,
        invSize: 30,
        count: (i) => items[i] ?? 0,
        banked: (i) => (i === "Trout" ? 20 : 0),
        attacker: null,
        inWild: false,
        playersNear: 0,
        idleTicks: 10,
        tickMs: 640,
        resources: () => ({free: 3, taken: 2, gone: 1}),
        at: () => false,
        atBank: () => false,
        route: () => ({tiles: 4}),
        ...over,
    };
}

const crumbs = (t: Trace) => t.chain.map((f) => f.flow).join(" › ");
const fired = (t: Trace, depth = 0) => t.chain[depth]?.fired;

/** Evaluates `p` over each view in turn, carrying the memory, and returns each tick's trace. */
function ticks(p: Program, views: BotView[]): Trace[] {
    let mem: Memory = {};
    return views.map((v) => {
        const r = evaluate(p, v, mem);
        mem = r.memory;
        return r.trace;
    });
}

void test("the first row whose When holds fires; the rows above say why not, the rows below their value", () => {
    const [t] = ticks(TEMPLATES.Woodcutter(), [fakeView()]);
    assert.equal(fired(t), 5);
    const rows = t.chain[0].rows;
    assert.equal(rows[0].cond, "HP below 50%? no, 30/30");
    assert.equal(rows[4].cond, "Inventory full? no, 14/30");
    assert.equal(rows[5].cond, "Willow in view? yes, 3 free · 2 taken · 1 gone");
    assert.equal(rows[6].verdict, "below");
    assert.equal(rows[6].cond, "Otherwise");
    assert.deepEqual(t.act, {k: "gather", res: "Willow"});
});

void test("a call runs a nested workflow, shown as a chain from the main one", () => {
    const [t] = ticks(TEMPLATES.Woodcutter(), [fakeView({invUsed: 30, items: {"Willow logs": 24}})]);
    assert.equal(crumbs(t), "Woodcutter › Bank: deposit › Walk to");
    assert.equal(t.act?.k, "walk");
    assert.equal(t.chain[0].rows[4].progress?.text, "4 tiles");
});

void test("a started row keeps running after its When stops holding, until its Then is done", () => {
    const logs = (n: number, over: Partial<BotView> = {}) =>
        fakeView({invUsed: 6 + n, items: {"Willow logs": n}, ...over});
    const [a, b, c] = ticks(TEMPLATES.Woodcutter(), [
        logs(24),
        logs(10, {at: () => true, atBank: () => true}),
        logs(0),
    ]);
    assert.equal(fired(a), 4);
    assert.equal(b.chain[0].rows[4].holds, false);
    assert.equal(fired(b), 4, "still banking with the pack no longer full");
    assert.deepEqual(b.act, {k: "deposit", items: ["Willow logs", "Oak logs"]});
    assert.equal(c.chain[0].rows[4].verdict, "done");
    assert.equal(fired(c), 5);
});

void test("a higher row interrupts a running one, which resumes afterwards", () => {
    const full = {invUsed: 30, items: {"Willow logs": 24, Trout: 3}};
    const [, hit, after] = ticks(TEMPLATES.Woodcutter(), [
        fakeView(full),
        fakeView({...full, attacker: "Mugger"}),
        fakeView({...full, invUsed: 29}),
    ]);
    assert.equal(crumbs(hit), "Woodcutter › Stay safe");
    assert.equal(hit.chain[0].rows[4].started, true);
    assert.equal(fired(after), 4);
    assert.equal(crumbs(after), "Woodcutter › Bank: deposit › Walk to");
});

void test("out of food, staying fed fetches more from the bank before eating", () => {
    const low = {hp: 10, items: {}};
    const [away, there, fed] = ticks(TEMPLATES.Woodcutter(), [
        fakeView(low),
        fakeView({...low, at: () => true, atBank: () => true}),
        fakeView({hp: 10, items: {Trout: 5}}),
    ]);
    assert.equal(crumbs(away), "Woodcutter › Stay fed › Have › Walk to");
    assert.equal(crumbs(there), "Woodcutter › Stay fed › Have");
    assert.deepEqual(there.act, {k: "withdraw", n: 5, items: ["Shark", "Lobster", "Trout"]});
    assert.equal(crumbs(fed), "Woodcutter › Stay fed");
    assert.deepEqual(fed.act, {k: "eat", items: ["Shark", "Lobster", "Trout"]});
});

void test("a row that cannot be done falls through, and says why", () => {
    const [t] = ticks(TEMPLATES.Woodcutter(), [fakeView({hp: 10, items: {}, banked: () => 0, at: () => true})]);
    assert.equal(t.chain[0].rows[0].verdict, "cant");
    assert.equal(t.chain[0].rows[0].why, "Stay fed: nothing to do");
    assert.equal(fired(t), 5);
});

void test("a blocked walk waits in place rather than falling through", () => {
    const [t] = ticks(TEMPLATES.Woodcutter(), [
        fakeView({invUsed: 30, items: {"Willow logs": 24}, route: () => ({blocked: "no path"})}),
    ]);
    assert.equal(fired(t), 4);
    assert.equal(t.chain[0].rows[4].waiting, true);
    assert.equal(t.act, null);
});

void test("a program survives a round trip through JSON", () => {
    const p = TEMPLATES.Miner();
    const v = fakeView({invUsed: 30, items: {"Iron ore": 24}});
    assert.deepEqual(evaluate(JSON.parse(JSON.stringify(p)) as Program, v, {}), evaluate(p, v, {}));
});

void test("a call that would make a workflow call itself is a cycle", () => {
    const p = TEMPLATES.Woodcutter();
    assert.equal(wouldCycle(p, "Stay fed", "Stay fed"), true);
    assert.equal(wouldCycle(p, "Stay fed", "Woodcutter"), true, "Woodcutter calls Stay fed");
    assert.equal(wouldCycle(p, "Stay fed", "Stay safe"), false);
    assert.equal(wouldCycle(p, "Woodcutter", "Have"), false);
});

function run(s: Sim, p: Program, n: number) {
    for (let i = 0; i < n && !s.stopped; i++) step(s, p);
}

void test("the woodcutter fills its pack, banks it and goes back", () => {
    const s = newSim(7);
    run(s, TEMPLATES.Woodcutter(), 900);
    assert.ok((s.banked["Willow logs"] ?? 0) > 0, JSON.stringify(s.log.slice(-10)));
    assert.equal(s.stopped, null);
});

void test("the miner banks its ore", () => {
    const s = newSim(3);
    run(s, TEMPLATES.Miner(), 900);
    assert.ok((s.banked["Iron ore"] ?? 0) > 0, JSON.stringify(s.log.slice(-10)));
});

void test("an attack runs Stay safe until the NPC is dead", () => {
    const s = newSim(5);
    const p = TEMPLATES.Woodcutter();
    run(s, p, 30);
    attack(s);
    step(s, p);
    assert.ok(s.trace && crumbs(s.trace).startsWith("Woodcutter › Stay safe"));
    run(s, p, 60);
    assert.ok(s.log.some((l) => l.text === "Killed Mugger" || l.text.startsWith("Died")));
});

void test("a stolen tree is let go and the next nearest taken", () => {
    const s = newSim(9);
    const p = TEMPLATES.Woodcutter();
    while (s.target == null) step(s, p);
    const first = s.target;
    steal(s);
    step(s, p);
    assert.ok(s.log.some((l) => /^Willow taken by \w+, next nearest$/.test(l.text)));
    assert.notEqual(s.target, first);
});

void test("a blocked bridge stops the bot after the no-progress time, saying why", () => {
    const s = newSim(11);
    const p = TEMPLATES.Woodcutter();
    while (s.me.x <= 12) step(s, p);
    setBlocked(s, true);
    s.me.inv.push(...Array<string>(30 - s.me.inv.length).fill("Willow logs"));
    run(s, p, 2000);
    assert.equal(s.stopped, "No progress for 5 min: no path: the bridge is blocked");
    assert.ok(view(s).idleTicks * 640 >= 5 * 60_000);
});

void test("low on HP with no food, it fetches food from the bank and eats", () => {
    const s = newSim(13);
    const p = TEMPLATES.Woodcutter();
    while (s.me.x <= 12) step(s, p);
    s.me.inv = s.me.inv.filter((i) => i !== "Trout");
    s.me.hp = 10;
    run(s, p, 80);
    assert.ok(
        s.log.some((l) => l.text === "Withdrew 4 Lobster"),
        JSON.stringify(s.log),
    );
    assert.ok(s.log.some((l) => l.text.startsWith("Ate Lobster")));
});

void test("a row that cannot be done is logged once while it lasts", () => {
    const s = newSim(13);
    const p = TEMPLATES.Woodcutter();
    s.banked = {};
    s.me.inv = s.me.inv.filter((i) => i !== "Trout");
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
