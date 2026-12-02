import assert from "node:assert/strict";
import {test} from "node:test";
import type {SceneryAtlasEntry} from "./api";
import {onFloor, spriteAtlas, spriteFor, spriteItems} from "./scenerySprites.ts";

const entry = (id: number, dir: number): SceneryAtlasEntry => ({
    id,
    dir,
    x: 0,
    y: 0,
    w: 32,
    h: 32,
    ax: 16,
    ay: 16,
    ppt: 32,
    tw: 1,
    th: 1,
    name: `#${id}`,
});
const atlas = spriteAtlas([entry(1, 0), entry(4, 0), entry(4, 2), entry(97, 0)]);

void test("a live object takes its own sprite, else one facing along its axis, else any; none for an id unbaked", () => {
    assert.equal(spriteFor(atlas, 4, 2)?.dir, 2);
    assert.equal(spriteFor(atlas, 4, 4)?.dir, 0);
    assert.equal(spriteFor(atlas, 4, 6)?.dir, 2);
    assert.equal(spriteFor(atlas, 97, 3)?.dir, 0);
    assert.equal(spriteFor(atlas, 500, 0), undefined);
});

void test("a baked sprite at a tile the overlay names goes, a live one is drawn in its place, back to front", () => {
    const placements = [
        {id: 1, dir: 0, x: 10, z: 5, floor: 0},
        {id: 1, dir: 0, x: 11, z: 9, floor: 0},
    ];
    const live = onFloor(
        new Map([
            ["0:10,5", {id: 4, dir: 0}],
            ["0:11,9", {id: -1, dir: 0}],
            ["0:12,7", {id: 97, dir: 0}],
            ["1:12,7", {id: 97, dir: 0}],
        ]),
        0,
    );
    const items = spriteItems(placements, atlas, 100, live);
    assert.deepEqual(
        items.map((i) => [i.e.id, i.lng, i.lat]),
        [
            [4, 100 - 10.5, 5.5],
            [97, 100 - 12.5, 7.5],
        ],
        "the stump in the tree's place, the fire, no tree where one was taken away, nothing of floor 1",
    );
    assert.equal(spriteItems(placements, atlas, 100, new Map()).length, 2, "with no overlay, the bake");
});
