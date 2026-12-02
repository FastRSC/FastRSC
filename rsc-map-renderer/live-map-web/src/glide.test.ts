import assert from "node:assert/strict";
import {test} from "node:test";
import {Glider} from "./glide.ts";

const at = (g: Glider, key: number) => {
    const m = g.mobs.get(key);
    assert.ok(m, `mob ${key}`);
    return m;
};
const mob = (x: number, z: number, serverIndex = 1) => ({serverIndex, x, z, inCombat: false});

void test("a step glides over a tick from where the mob is drawn", () => {
    const g = new Glider(640);
    g.update([mob(10, 10)], 0, 1);
    g.update([mob(11, 10)], 1000, 1);
    const m = at(g, 1);
    assert.deepEqual(g.at(m, 1000), [10, 10, 0]);
    assert.deepEqual(g.at(m, 1320), [10.5, 10, 0.5]);
    assert.deepEqual(g.at(m, 1640), [11, 10, 1]);
    // Retargeted midway: the next step starts where the dot is.
    g.update([mob(12, 11)], 1320, 1);
    assert.deepEqual(g.at(at(g, 1), 1320), [10.5, 10, 0]);
});

void test("a jump, a change of floor and a new mob are placed at once", () => {
    const g = new Glider(640);
    g.update([mob(10, 10)], 0, 1);
    g.update([mob(12, 10), mob(50, 50, 2)], 1000, 1);
    assert.deepEqual(g.at(at(g, 1), 1000), [12, 10, 1], "two tiles in one update");
    assert.deepEqual(g.at(at(g, 2), 1000), [50, 50, 1], "new");
    g.update([mob(12, 10 + 944), mob(50, 50, 2)], 2000, 1);
    assert.deepEqual(g.at(at(g, 1), 2000), [12, 954, 1], "a floor up");
});

void test("after a reset nothing glides from before: another world's mob of the same key is placed", () => {
    const g = new Glider(640);
    g.update([mob(10, 10)], 0, 1);
    g.reset();
    g.update([mob(11, 11)], 1000, 1);
    assert.deepEqual(g.at(at(g, 1), 1000), [11, 11, 1]);
});

void test("a mob not in an update is gone", () => {
    const g = new Glider(640);
    g.update([mob(10, 10), mob(5, 5, 2)], 0, 1);
    g.update([mob(10, 10)], 640, 1);
    assert.deepEqual([...g.mobs.keys()], [1]);
});
