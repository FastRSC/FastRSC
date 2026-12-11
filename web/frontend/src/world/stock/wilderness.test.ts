import assert from "node:assert/strict";
import {test} from "node:test";
import {Surface} from "./surface.ts";
import {stockAssets} from "./testAssets.ts";
import {drawWildernessLevel, inWilderness, wildernessDepth, WildWarning} from "./wilderness.ts";

const W = 512;
const H = 346;

function lit(s: Surface, x0: number, y0: number, x1: number, y1: number): number {
    let n = 0;
    for (let y = y0; y < y1; y++) for (let x = x0; x < x1; x++) if (s.cover[y * W + x] !== 0) n++;
    return n;
}

void test("the depth: rows north of 427 on the ground floor, the same a floor up, none from x 336 east", () => {
    assert.equal(wildernessDepth(200, 426), 1);
    assert.equal(wildernessDepth(200, 427), 0);
    assert.equal(wildernessDepth(200, 437), -10);
    assert.equal(wildernessDepth(200, 944 + 400), 27, "a floor up");
    assert.equal(wildernessDepth(336, 100), -50);
    assert.equal(wildernessDepth(335, 100), 327);
    assert.equal(inWilderness(200, 426), true);
    assert.equal(inWilderness(200, 427), false);
});

void test("in the wilderness the skull and its level are at the bottom right, a level each 6 rows", () => {
    const s = new Surface(W, H, stockAssets().fonts);
    drawWildernessLevel(s, stockAssets(), 0);
    assert.equal(lit(s, 0, 0, W, H), 0, "outside it");
    const one = new Surface(W, H, stockAssets().fonts);
    drawWildernessLevel(one, stockAssets(), 5);
    const two = new Surface(W, H, stockAssets().fonts);
    drawWildernessLevel(two, stockAssets(), 6);
    const skull = stockAssets().gui("GUI:10");
    const gameH = H - 12;
    assert.ok(lit(one, W - 59, gameH - 56, W - 59 + skull.width, gameH - 56 + skull.height) > 0, "the skull");
    assert.ok(lit(one, W - 94, gameH - 32, W, gameH - 18) > 0, "Wilderness");
    const level = (s: Surface) => Array.from(s.cover.slice((gameH - 12) * W, (gameH - 6) * W)).join();
    assert.ok(level(one) !== level(two), "level 2 at 6 rows");
});

void test("the warning comes once, within 10 rows of the wilderness, and never after being in it first", () => {
    const w = new WildWarning();
    w.note(-10);
    assert.equal(w.state, 0, "10 rows away");
    w.note(-9);
    assert.equal(w.state, 1);
    const first = new WildWarning();
    first.note(5);
    assert.equal(first.state, 2);
    first.note(-1);
    assert.equal(first.state, 2);
});

void test("the warning closes on its last line's click, a click outside, or the pointer leaving its box", () => {
    const half = W / 2;
    const middle = (H - 12) / 2;
    const at = (x: number, y: number, click: number): number => {
        const w = new WildWarning();
        w.state = 1;
        w.draw(new Surface(W, H, stockAssets().fonts), x, y, click);
        return w.state;
    };
    assert.equal(at(half, middle, 1), 1, "a click inside");
    assert.equal(at(half, middle + 70, 0), 1, "on the close line, no click");
    assert.equal(at(half, middle + 70, 1), 2);
    assert.equal(at(half, middle + 70, 2), 2, "either button");
    assert.equal(at(half - 171, middle, 0), 2, "the pointer outside");
    assert.equal(at(half + 170, middle + 90, 0), 1, "the box's edge is inside");
});
