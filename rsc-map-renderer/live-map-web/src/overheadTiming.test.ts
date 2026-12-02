import {test} from "node:test";
import assert from "node:assert/strict";
import {HP_BAR_STEPS, hitsShare, OVERHEAD_MS, shownUntil} from "../../viewer/src/overheadTiming.ts";

const TICK_MS = 640;
const at = (worldTick: number) => (tick: number) => (worldTick - tick) * TICK_MS;

void test("a seed's rows with old msg, bubble and dmg ticks show none of them", () => {
    const seedTick = 5000;
    const row = {msgTick: 4100, bubbleTick: 4990, dmgTick: 4998};
    const now = 123_456;
    assert.equal(shownUntil(now, row.msgTick, OVERHEAD_MS.chat, at(seedTick)), null);
    assert.equal(shownUntil(now, row.bubbleTick, OVERHEAD_MS.bubble, at(seedTick)), null);
    assert.equal(shownUntil(now, row.dmgTick, OVERHEAD_MS.splat, at(seedTick)), null);
});

void test("a line said this tick shows its whole time, one said two ticks ago what is left of it", () => {
    const now = 1000;
    assert.equal(shownUntil(now, 50, OVERHEAD_MS.chat, at(50)), now + 3000);
    assert.equal(shownUntil(now, 48, OVERHEAD_MS.chat, at(50)), now + 3000 - 2 * TICK_MS);
    // A splat lasts a second: two ticks ago is over.
    assert.equal(shownUntil(now, 48, OVERHEAD_MS.splat, at(50)), null);
});

void test("a row added again later, under a new public id or its old key, shows none of its old overlays", () => {
    // A player opted out at tick 900 with a splat, a line and a bubble from then, and back in at tick 960.
    const back = at(960);
    const now = 50_000;
    for (const who of ["public pl:new", "staff player:12"]) {
        assert.equal(shownUntil(now, 899, OVERHEAD_MS.splat, back), null, who);
        assert.equal(shownUntil(now, 898, OVERHEAD_MS.chat, back), null, who);
        assert.equal(shownUntil(now, 897, OVERHEAD_MS.bubble, back), null, who);
    }
    // One emitted as it came back shows.
    assert.equal(shownUntil(now, 960, OVERHEAD_MS.splat, back), now + 1000);
});

void test("without the world's tick an emit is taken as new", () => {
    assert.equal(shownUntil(10, 1, OVERHEAD_MS.bubble), 3010);
});

void test("a seeded bubble shows what is left of its 3 s counted in its world's own tick", () => {
    const now = 0;
    // An authentic world's tick and a faster one's, and the oldest bubble a seed still shows at each: 2,560 ms and
    // 2,580 ms old.
    for (const {tickMs, oldest} of [
        {tickMs: 640, oldest: 4},
        {tickMs: 430, oldest: 6},
    ]) {
        const age = (tick: number) => (100 - tick) * tickMs;
        assert.equal(shownUntil(now, 100, OVERHEAD_MS.bubble, age), 3000, `${tickMs} ms: new`);
        assert.equal(shownUntil(now, 100 - oldest, OVERHEAD_MS.bubble, age), 3000 - oldest * tickMs, `${tickMs} ms`);
        assert.equal(shownUntil(now, 100 - oldest - 1, OVERHEAD_MS.bubble, age), null, `${tickMs} ms: over`);
    }
});

void test("a hits bar shows 4 s from a hit, the client's 200 cycles of 20 ms, and no longer", () => {
    const now = 1000;
    assert.equal(shownUntil(now, 50, OVERHEAD_MS.healthBar, at(50)), now + 4000);
    assert.equal(shownUntil(now, 44, OVERHEAD_MS.healthBar, at(50)), now + 4000 - 6 * TICK_MS);
    assert.equal(shownUntil(now, 43, OVERHEAD_MS.healthBar, at(50)), null);
});

void test("hits without max hits are the bar's 30 steps; with them, their share", () => {
    assert.equal(HP_BAR_STEPS, 30);
    assert.equal(hitsShare(15, null), 0.5);
    assert.equal(hitsShare(30, undefined), 1);
    assert.equal(hitsShare(0, null), 0);
    assert.equal(hitsShare(33, 99), 1 / 3);
    assert.equal(hitsShare(120, 99), 1);
    assert.equal(hitsShare(null, 99), null);
    assert.equal(hitsShare(5, 0), null);
});
