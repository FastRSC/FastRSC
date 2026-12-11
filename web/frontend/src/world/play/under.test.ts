import assert from "node:assert/strict";
import {test} from "node:test";
import {type FootOf, type HeldWorld, sceneOf, underOf} from "./under.ts";

const key = (x: number, y: number) => x * 65536 + y;

function world(): HeldWorld {
    const scenery = new Map([
        [key(10, 20), {x: 10, y: 20, id: 1, dir: 0}],
        [key(30, 30), {x: 30, y: 30, id: 1, dir: 0}],
    ]);
    const boundaries = new Map([
        [key(12, 21) * 4, {x: 12, y: 21, id: 2, dir: 0}],
        [key(13, 20) * 4 + 1, {x: 13, y: 20, id: 3, dir: 1}],
        [key(12, 20) * 4 + 1, {x: 12, y: 20, id: 4, dir: 1}],
        [key(12, 19) * 4, {x: 12, y: 19, id: 5, dir: 0}],
    ]);
    return {
        self: {index: 1, x: 12, y: 20},
        players: [
            {index: 2, x: 12, y: 20},
            {index: 3, x: 40, y: 40},
        ],
        npcs: [
            {index: 0, x: 12, y: 20, id: 11},
            {index: 9, x: 40, y: 40, id: 11},
        ],
        items: [{x: 12, y: 20, id: 10}],
        scenery,
        boundaries,
        lookOf: (i) => ({1: {name: "Me", combat: 17}, 2: {name: "You", combat: 20}})[i] ?? null,
    };
}

/** A 3 by 2 tree. */
const foot: FootOf = (x, z) => ({x0: x, z0: z, x1: x + 2, z1: z + 1});

void test("the tile: its mobs but the character, its items, its edges' boundaries, the scenery over it", () => {
    const u = underOf(world(), null, {x: 12, z: 20}, foot);
    assert.deepEqual(u.mobs, [
        {kind: "player", key: "pl:2"},
        {kind: "npc", key: "npc:0"},
    ]);
    assert.deepEqual(u.items, [{id: 10, x: 12, z: 20}]);
    // The north edge (12, 20, 1)'s west, the south edge (12, 21, 0) and the east (13, 20, 1); not (12, 19, 0).
    assert.deepEqual(
        u.walls.map((w) => w.id),
        [2, 3, 4],
    );
    assert.deepEqual(u.objects, [{id: 1, x: 10, z: 20, dir: 0, w: 3, h: 2}]);
});

void test("the picked thing first, though it stands off the tile", () => {
    const u = underOf(world(), {kind: "npc", x: 40, z: 40, id: 11}, {x: 12, z: 20}, foot);
    assert.deepEqual(u.mobs[0], {kind: "npc", key: "npc:9"});
    const o = underOf(world(), {kind: "object", x: 30, z: 30, id: 1}, {x: 12, z: 20}, foot);
    assert.deepEqual(
        o.objects.map((t) => t.x),
        [30, 10],
    );
});

void test("the scene's players and NPCs by key, never the character", () => {
    const s = sceneOf(world(), [10, 10, 10, 12], true, false);
    assert.deepEqual(s.self, {x: 12, z: 20, level: 17});
    assert.deepEqual(s.player("pl:2"), {index: 2, x: 12, z: 20, name: "You", level: 20});
    assert.equal(s.player("pl:1"), null);
    assert.deepEqual(s.npc("npc:9"), {index: 9, x: 40, z: 40, id: 11});
    assert.equal(s.npc("pl:9"), null);
});
