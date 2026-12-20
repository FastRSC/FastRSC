import assert from "node:assert/strict";
import {test} from "node:test";
import {quantile, TickTimes} from "./tickTimes.ts";
import type {WireTickTime} from "@rsc-map-renderer/livemap/worldWire.ts";

function tick(t: number, micros: number, allocatedKib: number | null = null): WireTickTime {
    return {tick: t, micros, lateMicros: 0, allocatedKib, players: null};
}

void test("a seed, another world or a world started again replaces what was held; a delta adds to it", () => {
    const times = new TickTimes();
    let changes = 0;
    times.subscribe(() => changes++);
    times.land(1, 430, true, [tick(10, 1000), tick(11, 2000)], []);
    assert.equal(times.tickMs, 430);
    assert.equal(changes, 1, "it holds ticks now");
    times.land(1, 430, false, [tick(12, 3000)], []);
    assert.deepEqual(
        times.ticks.map((t) => [t.tick, t.micros]),
        [
            [10, 1000],
            [11, 2000],
            [12, 3000],
        ],
    );
    times.land(1, 430, false, [tick(3, 700)], []);
    assert.deepEqual(
        times.ticks.map((t) => t.tick),
        [3],
        "a tick before the last held: the world started again",
    );
    times.land(1, null, true, [tick(20, 500)], []);
    assert.deepEqual(
        times.ticks.map((t) => t.tick),
        [20],
    );
    assert.equal(times.tickMs, 640, "a hello that does not say: authentic's");
    times.land(2, 640, false, [tick(5, 1)], []);
    assert.deepEqual(
        times.ticks.map((t) => t.tick),
        [5],
        "another world's replace this one's",
    );
    times.clear();
    assert.equal(times.has(), false);
    assert.equal(changes, 2);
});

void test("at most 512 ticks are kept, the oldest going first", () => {
    const times = new TickTimes();
    const many = Array.from({length: 600}, (_, i) => tick(i, i));
    times.land(1, 640, true, many, []);
    assert.equal(times.ticks.length, 512);
    assert.equal(times.ticks[0].tick, 88);
});

void test("a window's stats: the last tick, the nearest-rank p50 and p99, the mean allocation of the ticks that say", () => {
    const times = new TickTimes();
    const ticks = Array.from({length: 100}, (_, i) => tick(i, (i + 1) * 10, i % 2 === 0 ? 100 : null));
    times.land(1, 640, true, ticks, []);
    const all = times.stats(0);
    assert.ok(all);
    assert.equal(all.last.tick, 99);
    assert.equal(all.p50, 500);
    assert.equal(all.p99, 990);
    assert.equal(all.allocatedKib, 100);
    const late = times.stats(90);
    assert.ok(late);
    assert.equal(late.p50, 950);
    assert.equal(times.stats(100), null);
    assert.equal(quantile(new Float64Array([]), 0.5), 0);
});
