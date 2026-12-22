// What the lab's strip and numbers show of a bot's last ticks (cpu.ts), and the rates they are shown against. The bucket
// rule itself is the engine's (bot-lang-rs/engine fleet.rs `Bucket`), and its tests are there.
import assert from "node:assert/strict";
import test from "node:test";
import {EARN, ROUTE_PLAN} from "../lang/costs.ts";
import {
    barHeight,
    bars,
    bucket,
    CARRY,
    cpu,
    cpuText,
    notches,
    scaleTop,
    spentIn,
    summary,
    TICK_LIMIT,
    type TickUse,
} from "./cpu.ts";

const PRICE = ROUTE_PLAN;

void test("a tick earns 125,000 CPU, a bucket holds eight ticks' earnings, a million, a tick takes a full bucket at most, a plan 500,000 CPU", () => {
    assert.equal(EARN, 125_000);
    assert.equal(CARRY, 1_000_000);
    assert.equal(CARRY, 8 * EARN);
    assert.equal(TICK_LIMIT, CARRY);
    assert.equal(PRICE, 500_000);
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

void test("a unit reads as a CPU: whole, its thousands grouped", () => {
    assert.deepEqual(cpu(0), {value: "0", unit: "CPU"});
    assert.deepEqual(cpu(150), {value: "150", unit: "CPU"});
    assert.deepEqual(cpu(0.4), {value: "0", unit: "CPU"});
    assert.deepEqual(cpu(-0.4), {value: "0", unit: "CPU"});
    assert.deepEqual(cpu(0.5), {value: "1", unit: "CPU"});
    assert.deepEqual(cpu(999.6), {value: "1,000", unit: "CPU"});
    assert.deepEqual(cpu(PRICE), {value: "500,000", unit: "CPU"});
    assert.deepEqual(cpu(2400), {value: "2,400", unit: "CPU"});
    assert.deepEqual(cpu(-500), {value: "-500", unit: "CPU"});
    assert.deepEqual(cpu(-1500), {value: "-1,500", unit: "CPU"});
    assert.deepEqual(cpu(1_234_567.5), {value: "1,234,568", unit: "CPU"});
    assert.equal(cpuText(CARRY), "1,000,000 CPU");
    assert.equal(cpuText(EARN), "125,000 CPU");
    assert.equal(cpuText(400), "400 CPU");
});

void test("the bucket's bar is notched at each tick's earnings: a full bucket in eight", () => {
    const at = notches(CARRY);
    assert.equal(at.length + 1, CARRY / EARN);
    assert.deepEqual(
        at,
        [1, 2, 3, 4, 5, 6, 7].map((k) => k / 8),
    );
    assert.deepEqual(notches(EARN), [], "a bucket of one tick's has none");
    assert.deepEqual(notches(0), []);
});

void test("the bucket's bar is what it holds of its cap: empty with no bot", () => {
    assert.equal(bucket(CARRY, CARRY), 1);
    assert.equal(bucket(2.5 * EARN, CARRY), 2.5 / 8);
    assert.equal(bucket(36900, 3 * CARRY), 36900 / 3_000_000);
    assert.equal(bucket(0, CARRY), 0);
    assert.equal(bucket(0, 0), 0, "no bot");
    assert.equal(cpuText(36900), "36,900 CPU");
    assert.equal(cpu(3 * CARRY).value, "3,000,000");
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
    // The most a tick took, 1,125,000 CPU (the third), past the most a tick may: the top is that most, 1,000,000 CPU.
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
