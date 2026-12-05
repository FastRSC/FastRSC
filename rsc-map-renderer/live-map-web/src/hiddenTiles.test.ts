import assert from "node:assert/strict";
import {test} from "node:test";
import {inHiddenTiles} from "../../viewer/src/hiddenTiles.ts";

// The bake's `hidden`, as `api/map/floors` ships it: the rectangle drawn as hidden.
const TILES = {x0: 47, x1: 336, z0: 95, z1: 430};

void test("the tiles drawn as hidden are the same on every floor, their edges included", () => {
    for (let floor = 0; floor < 4; floor++) {
        const z = floor * 944;
        assert.equal(inHiddenTiles(TILES, 205, z + 430), true, `205,430 on floor ${floor}`);
        assert.equal(inHiddenTiles(TILES, 47, z + 95), true);
        assert.equal(inHiddenTiles(TILES, 336, z + 200), true);
        assert.equal(inHiddenTiles(TILES, 205, z + 431), false);
        assert.equal(inHiddenTiles(TILES, 337, z + 200), false);
        assert.equal(inHiddenTiles(TILES, 46, z + 200), false);
        assert.equal(inHiddenTiles(TILES, 200, z + 94), false);
    }
});
