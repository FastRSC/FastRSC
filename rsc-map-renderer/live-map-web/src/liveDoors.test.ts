import assert from "node:assert/strict";
import {test} from "node:test";
import {
    bakedDoorEdges,
    doorEdgeOf,
    doorLine,
    edgesKey,
    liveDoorEdges,
    liveWallsKey,
    withLiveWalls,
} from "../../viewer/src/liveDoors.ts";

void test("a baked door feature's edge reads back from its line, for every direction", () => {
    for (const dir of [0, 1, 2, 3]) {
        const line = doorLine(40, 50, dir);
        assert.ok(line);
        assert.deepEqual(doorEdgeOf({source: "boundary", dir}, line), {x: 40, z: 50, dir});
    }
    assert.equal(doorEdgeOf({source: "scenery", dir: 0}, [[1, 2]]), null, "a scenery door is not a boundary's edge");
});

const door = (id: number, x: number, z: number, dir: number) => ({
    geometry: {type: "LineString", coordinates: doorLine(x, z, dir)},
    properties: {kind: "door", source: "boundary", id, dir},
});

void test("a live boundary on a baked door's edge stands for it; one on any other edge, or the bake's own, is nothing", () => {
    const baked = bakedDoorEdges([door(2, 5, 6, 0), door(1, 7, 6, 1), door(2, 9, 6, 1)]);
    assert.deepEqual(
        [...baked],
        [
            ["5,6,0", 2],
            ["7,6,1", 1],
            ["9,6,1", 2],
        ],
    );
    const rows = [
        {id: 1, x: 5, z: 6, dir: 0},
        {id: -1, x: 7, z: 6, dir: 1},
        {id: 2, x: 9, z: 6, dir: 1},
        {id: 2, x: 30, z: 6, dir: 0},
        {id: 1, x: 5, z: 944 + 6, dir: 0},
    ];
    const live = liveDoorEdges(rows, 0, baked);
    assert.deepEqual(
        [...live],
        [
            ["5,6,0", 1],
            ["7,6,1", -1],
        ],
        "the door opened, the doorframe taken away; not the bake's own door, not an edge the bake draws no door on",
    );
    assert.deepEqual([...liveDoorEdges(rows, 1, bakedDoorEdges([door(2, 5, 6, 0)]))], [["5,6,0", 1]], "floor 1's own");
    assert.equal(edgesKey(live), edgesKey(new Map([...live].reverse())));
});

void test("a transport's door takes the live boundary's id, a removal keeps the baked one, nothing changed the same array", () => {
    const walls = [
        {id: 2, x: 5, z: 6, dir: 0},
        {id: 2, x: 7, z: 6, dir: 1},
    ];
    assert.equal(withLiveWalls(walls, []), walls);
    assert.equal(withLiveWalls(walls, [{id: 2, x: 5, z: 6, dir: 0}]), walls);
    const opened = withLiveWalls(walls, [
        {id: 1, x: 5, z: 6, dir: 0},
        {id: -1, x: 7, z: 6, dir: 1},
    ]);
    assert.deepEqual(opened, [
        {id: 1, x: 5, z: 6, dir: 0},
        {id: 2, x: 7, z: 6, dir: 1},
    ]);
    assert.equal(
        liveWallsKey(walls, [
            {id: 1, x: 5, z: 6, dir: 0},
            {id: 3, x: 1, z: 1, dir: 1},
        ]),
        liveWallsKey(walls, [{id: 1, x: 5, z: 6, dir: 0}]),
        "a row on no transport's wall changes nothing",
    );
});
