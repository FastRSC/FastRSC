// A bot's bucket (budget.ts): a new bot's full, `EARN` earned a tick the bot runs, eight ticks' held at most, kept as
// it is while the bot does not run, never owing; a tick's limit what the bucket holds, a full bucket at most. The pooled rule,
// the bots of a world sharing one bucket. And what the lab's strip and numbers show of a bot's last ticks.
import assert from "node:assert/strict";
import test from "node:test";
import {EARN, ROUTE_PLAN, UNITS_PER_CPU} from "../lang/costs.ts";
import {
    barHeight,
    bars,
    bucket,
    Budget,
    CARRY,
    cpu,
    cpuText,
    POOLED,
    scaleTop,
    spentIn,
    summary,
    TICK_LIMIT,
    type TickUse,
} from "./budget.ts";

const PRICE = ROUTE_PLAN;

/**
 * A tick of `bots`: each served in the budget's order takes `work(bot)` of what its limit lets it, or is skipped with
 * nothing in its bucket. Those that ran, in order.
 */
function tick(b: Budget<string>, bots: string[], work: (bot: string) => number = () => 0): string[] {
    const ran: string[] = [];
    for (const bot of b.enter(bots)) {
        const limit = b.limit(bot);
        if (limit <= 0) continue;
        b.spend(bot, Math.min(limit, work(bot)));
        ran.push(bot);
    }
    b.turn();
    return ran;
}

/** A small generator of numbers from 0 up to 1, the same each run. */
function seeded(seed: number): () => number {
    let s = seed;
    return () => (s = (s * 1103515245 + 12345) % 2147483648) / 2147483648;
}

void test("a tick earns 42 CPU, a bucket holds eight ticks' earnings, a tick takes a full bucket at most, a plan 168 CPU", () => {
    assert.equal(UNITS_PER_CPU, 1000);
    assert.equal(EARN, 42 * UNITS_PER_CPU);
    assert.equal(CARRY, 8 * EARN);
    assert.equal(TICK_LIMIT, CARRY);
    assert.equal(PRICE, 168 * UNITS_PER_CPU);
    assert.equal(POOLED, false);
    assert.equal(new Budget<string>().pooled, false);
});

void test("a new bot's bucket is full; spending all it may each tick, it gets the eight once, then a tick's earnings a tick", () => {
    const b = new Budget<string>();
    assert.deepEqual([b.saved("a"), b.cap(), b.limit("a")], [CARRY, CARRY, TICK_LIMIT]);
    let spent = 0;
    for (let t = 0; t < 100; t++) {
        b.enter(["a"]);
        const limit = b.limit("a");
        assert.equal(limit, t === 0 ? CARRY : EARN);
        b.spend("a", limit);
        spent += limit;
        b.turn();
    }
    assert.equal(spent, CARRY + 99 * EARN);
    // It saves a tick's earnings a tick, never past eight.
    for (let t = 1; t <= 12; t++) {
        tick(b, ["a"]);
        assert.equal(b.saved("a"), Math.min(8, t) * EARN);
    }
});

void test("each bot's bucket is its own: one's spending leaves another's alone, and a new bot's is full", () => {
    const b = new Budget<string>();
    tick(b, ["a", "b"], (bot) => (bot === "a" ? CARRY : 0));
    assert.deepEqual([b.saved("a"), b.saved("b")], [0, CARRY]);
    assert.deepEqual(tick(b, ["a", "b", "c"], (bot) => (bot === "a" ? CARRY : 0)).sort(), ["a", "b", "c"]);
    assert.deepEqual([b.saved("a"), b.saved("b"), b.saved("c")], [0, CARRY, CARRY]);
    assert.deepEqual([b.cap(), b.cap()], [CARRY, CARRY]);
    assert.throws(() => b.spend("a", 0), /has not begun/);
    b.enter(["a"]);
    assert.throws(() => b.spend("a", -1));
});

void test("a bot that does not run neither earns nor spends: its bucket is as it left it, and starting gains nothing", () => {
    const b = new Budget<string>();
    tick(b, ["a"], () => 5 * EARN);
    tick(b, ["a"]);
    assert.equal(b.saved("a"), 4 * EARN);
    // Stopped for a hundred ticks, another bot running meanwhile.
    for (let t = 0; t < 100; t++) tick(b, ["b"]);
    assert.equal(b.saved("a"), 4 * EARN, "paused");
    b.enter(["a"]);
    assert.equal(b.saved("a"), 5 * EARN, "its tick's earnings, and no more for having started");
    b.turn();
    // Any stopping and starting: never more than a bot that never stops has, nor than its ticks earned.
    const random = seeded(7);
    for (let run = 0; run < 200; run++) {
        const stopping = new Budget<string>();
        const steady = new Budget<string>();
        const work = Math.floor(random() * 3 * EARN);
        let spent = 0;
        let ticks = 0;
        for (let t = 0; t < 80; t++) {
            const on = random() < 0.6;
            if (on) {
                // Begun twice in a tick is begun once.
                stopping.enter(["a"]);
                stopping.enter(["a"]);
                const took = Math.min(stopping.limit("a"), work);
                stopping.spend("a", took);
                spent += took;
                ticks++;
            }
            stopping.turn();
            tick(steady, ["a"]);
            assert.ok(stopping.saved("a") >= 0, "never owing");
            assert.ok(stopping.saved("a") <= steady.saved("a"));
            assert.ok(spent <= CARRY + ticks * EARN, "spent no more than it began with and earned");
        }
    }
});

void test("a tick's limit is what the bucket holds, eight ticks' earnings at most, and the bucket never owes", () => {
    const b = new Budget<string>();
    b.enter(["a"]);
    assert.equal(b.limit("a"), TICK_LIMIT);
    b.spend("a", 5 * EARN);
    assert.equal(b.limit("a"), 3 * EARN, "what is left for the tick's routes after its script, and the other way");
    // More than the bucket holds is all it holds.
    b.spend("a", 4 * EARN);
    assert.deepEqual([b.saved("a"), b.limit("a")], [0, 0]);
    b.turn();
    assert.deepEqual(tick(b, ["a"]), ["a"], "a tick's earnings earned: it runs");
    // A plan's price waits for four ticks' earnings saved.
    const waiting = new Budget<string>();
    tick(waiting, ["a"], () => CARRY);
    let waited = 0;
    for (;;) {
        waiting.enter(["a"]);
        if (waiting.limit("a") >= PRICE) break;
        waiting.turn();
        waited++;
    }
    assert.equal(waited, 3, "planned in the fourth tick after nothing was left");
});

void test("pooled, a new bot brings a tick's earnings, and the bucket holds eight a bot as bots start and stop", () => {
    const b = new Budget<string>(true);
    assert.deepEqual([b.saved("a"), b.cap(), b.limit("a")], [0, 0, 0]);
    for (let t = 1; t <= 12; t++) {
        b.enter(["a"]);
        assert.deepEqual([b.saved("a"), b.cap()], [Math.min(8, t) * EARN, CARRY]);
        b.turn();
    }
    // A second bot starts: its earnings with the first's, the cap sixteen. A third: twenty-four.
    b.enter(["a", "b"]);
    assert.deepEqual([b.saved("b"), b.cap()], [CARRY + 2 * EARN, 2 * CARRY]);
    b.turn();
    for (let t = 0; t < 10; t++) tick(b, ["a", "b"]);
    assert.equal(b.saved("a"), 2 * CARRY, "two ticks' earnings a tick up to sixteen");
    b.enter(["a", "b", "c"]);
    assert.deepEqual([b.saved("c"), b.cap()], [2 * CARRY + 3 * EARN, 3 * CARRY]);
    b.turn();
    // Two stop: the cap is the one left's, and what the bucket held past it is lost. None: nothing held.
    tick(b, ["c"]);
    assert.deepEqual([b.saved("c"), b.cap()], [CARRY, CARRY]);
    tick(b, []);
    assert.deepEqual([b.saved("c"), b.cap()], [0, 0]);
});

void test("pooled, stopping and starting bots never gains, and the bucket never owes", () => {
    // A bot stopped and started again: its bucket is lost, and it starts with a tick's earnings.
    const one = new Budget<string>(true);
    for (let t = 0; t < 8; t++) tick(one, ["a"]);
    assert.equal(one.saved("a"), CARRY);
    tick(one, []);
    one.enter(["a"]);
    assert.equal(one.saved("a"), EARN);
    one.turn();
    // Another put in its place within the tick adds nothing to the cap.
    const swapped = new Budget<string>(true);
    for (let t = 0; t < 8; t++) tick(swapped, ["a"]);
    swapped.enter(["b"]);
    assert.deepEqual([swapped.saved("b"), swapped.cap()], [CARRY, CARRY]);
    swapped.turn();
    // Any starting and stopping and spending: beside bots that never stop and spend nothing, never more.
    const random = seeded(7);
    const names = ["a", "b", "c", "d"];
    for (let run = 0; run < 200; run++) {
        const b = new Budget<string>(true);
        const steady = new Budget<string>(true);
        let on = names.filter(() => random() < 0.5);
        let earned = 0;
        for (let t = 0; t < 60; t++) {
            if (random() < 0.3) on = names.filter(() => random() < 0.5);
            // Within a tick too: some begin, then the rest.
            b.enter(on.slice(0, Math.floor(random() * (on.length + 1))));
            b.enter(on);
            earned += on.length * EARN;
            steady.enter(names);
            const [saved, cap] = [b.saved("a"), b.cap()];
            assert.ok(saved <= cap && saved <= earned && saved <= steady.saved("a"), `tick ${String(t)}`);
            for (const bot of on) if (random() < 0.3) b.spend(bot, Math.floor(random() * 2 * CARRY));
            assert.ok(b.saved("a") >= 0, "never owing");
            b.turn();
            steady.turn();
            assert.ok(b.saved("a") <= on.length * CARRY, "held past the cap of the bots that ran");
        }
    }
});

void test("pooled, one bot's savings pay for another, and the bots are served from one further each tick", () => {
    const b = new Budget<string>(true);
    const work = (bot: string) => (bot === "cheap" ? 300 : 2 * EARN - 300);
    for (let t = 0; t < 200; t++) assert.equal(tick(b, ["cheap", "dear"], work).length, 2, `tick ${String(t)}`);
    assert.equal(b.saved("cheap"), 0, "two ticks' earnings a tick earned, two spent");
    // A second bot's first plan is paid at once from what the first saved; a new bot's alone waits for four ticks' earnings.
    const saved = new Budget<string>(true);
    for (let t = 0; t < 8; t++) tick(saved, ["a"]);
    saved.enter(["a", "b"]);
    assert.ok(saved.limit("b") >= PRICE);
    const alone = new Budget<string>(true);
    alone.enter(["b"]);
    assert.equal(alone.limit("b"), EARN);
    // A bot's tick takes eight ticks' earnings at most, whatever the bucket holds.
    const full = new Budget<string>(true);
    const bots = ["a", "b", "c"];
    for (let t = 0; t < 8; t++) tick(full, bots);
    full.enter(bots);
    assert.deepEqual([full.saved("a"), full.limit("a")], [3 * CARRY, TICK_LIMIT]);
    // The order: as given, from one further each tick.
    const order = new Budget<string>(true);
    assert.deepEqual(
        [0, 1, 2, 3].map(() => {
            const o = order.enter(bots).join("");
            order.turn();
            return o;
        }),
        ["abc", "bca", "cab", "abc"],
    );
    // Each wants three ticks' earnings a tick, and the three earn three: the ticks that run fall on each alike.
    const starved = new Budget<string>(true);
    const ran = new Map(bots.map((x) => [x, 0]));
    let most = 0;
    for (let t = 0; t < 3000; t++) {
        const before = starved.saved("a");
        for (const x of tick(starved, bots, () => 3 * EARN)) ran.set(x, (ran.get(x) ?? 0) + 1);
        most = Math.max(most, before + bots.length * EARN - starved.saved("a"));
    }
    const counts = [...ran.values()];
    assert.ok(Math.max(...counts) - Math.min(...counts) <= 1, `ran ${counts.join(", ")}`);
    assert.ok(most <= bots.length * TICK_LIMIT, `${String(most)} in a tick`);
});

const tickOf = (u: Partial<TickUse>): TickUse => ({
    tick: 0,
    interpreter: 0,
    host: 0,
    plan: 0,
    by: {},
    saved: CARRY,
    cap: CARRY,
    all: 0,
    skipped: false,
    out: false,
    waited: false,
    ...u,
});

void test("a unit reads as 1 mCPU: whole mCPU below a CPU, CPU to a tenth from there", () => {
    assert.deepEqual(cpu(0), {value: "0", unit: "mCPU"});
    assert.deepEqual(cpu(150), {value: "150", unit: "mCPU"});
    assert.deepEqual(cpu(0.4), {value: "0", unit: "mCPU"});
    assert.deepEqual(cpu(0.6), {value: "1", unit: "mCPU"});
    assert.deepEqual(cpu(999.6), {value: "1", unit: "CPU"}, "999.6 mCPU is a CPU");
    assert.deepEqual(cpu(UNITS_PER_CPU), {value: "1", unit: "CPU"});
    assert.deepEqual(cpu(PRICE), {value: "168", unit: "CPU"});
    assert.deepEqual(cpu(2400), {value: "2.4", unit: "CPU"});
    assert.deepEqual(cpu(-500), {value: "-500", unit: "mCPU"});
    assert.equal(cpuText(CARRY), "336 CPU");
    assert.equal(cpuText(EARN), "42 CPU");
    assert.equal(cpuText(400), "400 mCPU");
});

void test("the bucket's bar is what it holds of its cap: empty with no bot", () => {
    assert.equal(bucket(CARRY, CARRY), 1);
    assert.equal(bucket(2.5 * EARN, CARRY), 2.5 / 8);
    assert.equal(bucket(36900, 3 * CARRY), 36900 / 1_008_000);
    assert.equal(bucket(0, CARRY), 0);
    assert.equal(bucket(0, 0), 0, "no bot");
    assert.equal(cpuText(36900), "36.9 CPU");
    assert.equal(cpu(3 * CARRY).value, "1008");
});

void test("a tick's bar stands by what it took on a linear scale fitted to the ticks shown, its kinds each their part, with what the bucket held", () => {
    const [idle, planned, over, empty] = bars([
        tickOf({tick: 1}),
        tickOf({tick: 2, interpreter: 600, host: 600, plan: 4 * EARN, saved: 3 * EARN, cap: 2 * CARRY, waited: true}),
        tickOf({tick: 3, interpreter: 6 * EARN, plan: 3 * EARN, saved: 0}),
        tickOf({tick: 4, saved: 0, skipped: true}),
    ]);
    assert.deepEqual(idle, {
        tick: 1,
        parts: [],
        over: false,
        saved: 1,
        had: 1,
        skipped: false,
        out: false,
        idle: true,
        waited: false,
    });
    assert.ok(!planned.idle && !over.idle);
    // The most a tick took, 378 CPU (the third), past the most a tick may: the top is that most, 336 CPU.
    assert.equal(
        scaleTop([
            tickOf({tick: 2, interpreter: 600, host: 600, plan: 4 * EARN}),
            tickOf({tick: 3, interpreter: 6 * EARN, plan: 3 * EARN}),
        ]),
        TICK_LIMIT,
    );
    const took = 1200 + 4 * EARN;
    const top = took / TICK_LIMIT;
    assert.deepEqual(planned.parts, [
        {kind: "interpreter", from: 0, to: (600 / took) * top},
        {kind: "host", from: (600 / took) * top, to: (1200 / took) * top},
        {kind: "plan", from: (1200 / took) * top, to: top},
    ]);
    assert.equal(planned.saved, 3 / 16, "of two bots' cap");
    assert.equal(planned.had, (3 * EARN + took) / (2 * CARRY), "what it began with: what it kept and what it took");
    assert.ok(planned.waited && !planned.over);
    assert.ok(!bars([tickOf({tick: 4, saved: 0, skipped: true})])[0].idle, "skipped for an empty bucket is not idle");
    assert.deepEqual(over.parts, [
        {kind: "interpreter", from: 0, to: 2 / 3},
        {kind: "plan", from: 2 / 3, to: 1},
    ]);
    assert.ok(over.over);
    assert.equal(over.saved, 0);
    assert.ok(empty.skipped && !empty.out);
    assert.ok(bars([tickOf({tick: 5, skipped: true, out: true})])[0].out, "sitting out, not empty");
    // The scale: what a tick earns at the least, doubled as the ticks need, up to the most a tick may take; a bar by
    // its part of the top, anything a tick took showing.
    assert.equal(scaleTop([]), EARN);
    assert.equal(scaleTop([tickOf({tick: 1, interpreter: 3})]), EARN);
    assert.equal(scaleTop([tickOf({tick: 1, interpreter: EARN})]), EARN);
    assert.equal(scaleTop([tickOf({tick: 1, interpreter: EARN + 1})]), 2 * EARN);
    assert.equal(scaleTop([tickOf({tick: 1, plan: ROUTE_PLAN, host: 501})]), TICK_LIMIT);
    assert.equal(scaleTop([tickOf({tick: 1, interpreter: 3 * TICK_LIMIT})]), TICK_LIMIT);
    assert.equal(barHeight(0, 100), 0);
    assert.equal(barHeight(50, 100), 0.5);
    assert.equal(barHeight(100, 100), 1);
    assert.equal(barHeight(1000, 100), 1);
    assert.ok(barHeight(1, 1000) > 0.03);
});

void test("the numbers: the last tick, each kind's mean a tick, the most, the ticks skipped and waited", () => {
    assert.deepEqual(summary([]), {
        last: null,
        mean: {interpreter: 0, host: 0, plan: 0},
        all: 0,
        most: 0,
        skipped: 0,
        waited: 0,
        ticks: 0,
    });
    const uses = [
        tickOf({tick: 1, interpreter: 300, host: 100, plan: 4 * EARN, all: 400 + 5 * EARN}),
        tickOf({tick: 2, interpreter: 100, waited: true, all: 100}),
        tickOf({tick: 3, skipped: true, saved: 0, all: EARN}),
        tickOf({tick: 4, interpreter: 400, host: 300, all: 700 + EARN}),
    ];
    const s = summary(uses);
    assert.equal(s.last, uses[3]);
    assert.deepEqual(s.mean, {interpreter: 200, host: 100, plan: EARN});
    assert.equal(s.all, (1200 + 7 * EARN) / 4, "all the bots' together, a tick");
    assert.equal(s.most, 400 + 4 * EARN);
    assert.deepEqual([s.skipped, s.waited, s.ticks], [1, 1, 4]);
    assert.equal(spentIn(uses[0]), 400 + 4 * EARN);
});
