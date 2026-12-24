// The tick profile's ‹ and › and the arrows (ticks.ts `steps`): a step looks at a tick as a click on its column in
// the CPU strip does, the strip's columns beside the one looked at, none past its ends.
import assert from "node:assert/strict";
import test from "node:test";
import type {TickUse} from "./cpu.ts";
import {lookAt, steps} from "./ticks.ts";

const spent = (tick: number): TickUse => ({
    tick,
    interpreter: 10,
    host: 0,
    plan: 0,
    by: {},
    saved: 0,
    cap: 0,
    all: 0,
    skipped: false,
    out: false,
    waited: false,
});

void test("a step looks at the strip's next column, as a click on it does, and stops at the strip's ends", () => {
    let uses = [spent(7), spent(8), spent(9)];
    const column = (l: {tick: number} | null) => uses.findIndex((u) => u.tick === l?.tick);
    const clicked = lookAt(null, "1", 8);
    assert.deepEqual(steps(uses, 8), {back: 7, on: 9});

    const on = lookAt(clicked, "1", steps(uses, 8).on);
    assert.deepEqual(on, lookAt(null, "1", 9), "the same look as a click on its column");
    assert.equal(column(on), column(clicked) + 1);
    assert.deepEqual(steps(uses, 9), {back: 8, on: null}, "the newest kept tick");

    const back = lookAt(on, "1", steps(uses, 9).back);
    assert.equal(column(back), column(clicked));
    assert.deepEqual(steps(uses, 7), {back: null, on: 8}, "the oldest kept tick");

    uses = [...uses, spent(10)];
    assert.deepEqual(steps(uses, 9), {back: 8, on: 10}, "a tick the run went on to");
    uses = uses.slice(1);
    assert.deepEqual(steps(uses, 8), {back: null, on: 9}, "the oldest once the strip moved on");
    assert.deepEqual(steps(uses, 7), {back: null, on: null}, "a tick past the strip");
});
