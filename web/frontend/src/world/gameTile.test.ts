import assert from "node:assert/strict";
import {test} from "node:test";
import {gameTile, gameTileText} from "./gameTile.ts";

void test("a map tile is the game's x, its row on its floor and the floor", () => {
    assert.deepEqual(gameTile({x: 126, z: 650}), {x: 126, y: 650, floor: 0});
    // An upper floor and the dungeons' (3), each 944 rows on from the one below.
    assert.deepEqual(gameTile({x: 126, z: 650 + 944}), {x: 126, y: 650, floor: 1});
    assert.deepEqual(gameTile({x: 210, z: 3300}), {x: 210, y: 468, floor: 3});
    assert.deepEqual(gameTile({x: 0, z: 943}), {x: 0, y: 943, floor: 0});
    assert.deepEqual(gameTile({x: 0, z: 944}), {x: 0, y: 0, floor: 1});
});

void test("a tile reads as the character page's", () => {
    assert.equal(gameTileText({x: 126, y: 650, floor: 0}), "126, 650");
    assert.equal(gameTileText({x: 126, y: 650, floor: 1}), "126, 650 · floor 1");
});
