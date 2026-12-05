import assert from "node:assert/strict";
import {test} from "node:test";
import {covers, footprint} from "../../viewer/src/footprint.ts";

void test("a 2x2 object covers its anchor and the three tiles east and south of it, whatever its direction", () => {
    for (const dir of [0, 2, 4, 6]) {
        const f = footprint(100, 200, dir, 2, 2);
        assert.deepEqual(f, {x0: 100, z0: 200, x1: 101, z1: 201}, `dir ${dir}`);
        assert.ok(covers(f, 101, 201));
        assert.ok(!covers(f, 99, 200));
        assert.ok(!covers(f, 102, 200));
    }
});

void test("a 1x2 object is 1 by 2 at directions 0 and 4 and turned to 2 by 1 at 2 and 6", () => {
    for (const dir of [0, 4]) assert.deepEqual(footprint(10, 20, dir, 1, 2), {x0: 10, z0: 20, x1: 10, z1: 21});
    for (const dir of [2, 6]) {
        const f = footprint(10, 20, dir, 1, 2);
        assert.deepEqual(f, {x0: 10, z0: 20, x1: 11, z1: 20});
        assert.ok(covers(f, 11, 20));
        assert.ok(!covers(f, 10, 21));
    }
});

void test("a definition without a size stands on its anchor", () => {
    assert.deepEqual(footprint(5, 6, 0, 0, 0), {x0: 5, z0: 6, x1: 5, z1: 6});
});
