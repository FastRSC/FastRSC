import assert from "node:assert/strict";
import {test} from "node:test";
import {
    differingEdges,
    differingObjects,
    edgeOverrides,
    objectOverrides,
    tileKey,
} from "../../viewer/src/sceneryOverlay.ts";

void test("a row's tile is keyed on its floor, its z the floor's own", () => {
    const o = objectOverrides([{id: 97, x: 120, z: 944 + 650, dir: 0}]);
    assert.deepEqual([...o], [[tileKey(1, 120, 650), {id: 97, dir: 0}]]);
});

void test("an object beats a removal on its tile, whichever the pool lists first", () => {
    for (const rows of [
        [
            {id: -1, x: 10, z: 20, dir: 2},
            {id: 4, x: 10, z: 20, dir: 4},
        ],
        [
            {id: 4, x: 10, z: 20, dir: 4},
            {id: -1, x: 10, z: 20, dir: 2},
        ],
    ]) {
        assert.deepEqual(objectOverrides(rows).get(tileKey(0, 10, 20)), {id: 4, dir: 4});
    }
});

void test("an override naming the baked object facing its way is the bake's, and a removal with nothing baked is nothing", () => {
    const baked = new Map([[tileKey(0, 10, 20), {id: 1, dir: 2}]]);
    const o = objectOverrides([
        {id: 1, x: 10, z: 20, dir: 2},
        {id: -1, x: 11, z: 20, dir: 0},
        {id: 97, x: 12, z: 20, dir: 0},
    ]);
    assert.deepEqual([...differingObjects(o, (k) => baked.get(k)).keys()], [tileKey(0, 12, 20)]);
    const turned = objectOverrides([{id: 1, x: 10, z: 20, dir: 4}]);
    assert.equal(differingObjects(turned, (k) => baked.get(k)).size, 1, "the same object facing another way differs");
});

void test("a boundary row is keyed by its edge, a door opened its open id and a removal -1", () => {
    const e = edgeOverrides([
        {id: 1, x: 5, z: 6, dir: 1},
        {id: -1, x: 7, z: 6, dir: 0},
        {id: 3, x: 8, z: 6, dir: null},
    ]);
    assert.deepEqual(
        [...e],
        [
            ["0:5,6,1", 1],
            ["0:7,6,0", -1],
        ],
    );
    const baked = new Map([
        ["0:5,6,1", 2],
        ["0:7,6,0", 2],
    ]);
    assert.equal(differingEdges(e, (k) => baked.get(k)).size, 2);
    assert.equal(
        differingEdges(new Map([["0:5,6,1", 2]]), (k) => baked.get(k)).size,
        0,
        "the baked door is the bake's",
    );
});
