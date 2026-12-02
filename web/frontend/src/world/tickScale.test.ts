import assert from "node:assert/strict";
import {test} from "node:test";
import {gridLines, niceAbove, nextCeiling} from "./tickScale.ts";

void test("the round steps over a tick", () => {
    assert.deepEqual(
        [0.3, 1, 3.2, 4.99, 5, 9, 12, 48, 99, 120, 640, 1300].map(niceAbove),
        [1, 2, 5, 5, 10, 10, 20, 50, 100, 200, 1000, 2000],
    );
});

void test("the top is the tick's length while every tick fits in it", () => {
    assert.equal(nextCeiling(null, 2.1, 640), 640, "a quiet world: tiny bars under a high line");
    assert.equal(nextCeiling(640, 600, 640), 640);
    assert.equal(nextCeiling(null, 3, 430), 430);
});

void test("an overrun raises the top at once; it comes down only once the window sits well under a lower one", () => {
    let c = nextCeiling(640, 700, 640);
    assert.equal(c, 1000, "a tick past the tick's length: a round step over it");
    c = nextCeiling(c, 1500, 640);
    assert.equal(c, 2000, "a longer one: grown again");
    c = nextCeiling(c, 900, 640);
    assert.equal(c, 2000, "still near 1000: kept");
    c = nextCeiling(c, 700, 640);
    assert.equal(c, 1000, "well under 1000: down a step");
    c = nextCeiling(c, 600, 640);
    assert.equal(c, 1000, "just under the tick: kept");
    c = nextCeiling(c, 20, 640);
    assert.equal(c, 640, "the overrun out of the window: the tick's length again");
});

void test("a world with a longer tick raises the top to it at once", () => {
    assert.equal(nextCeiling(430, 3, 640), 640, "from a 430 ms world to a 640 ms one");
    assert.equal(nextCeiling(640, 3, 430), 430, "and back");
});

void test("the lines are half the tick and the tick, and the top once an overrun raised it", () => {
    assert.deepEqual(gridLines(640, 640), [
        {ms: 320, label: "320"},
        {ms: 640, label: "640 ms"},
    ]);
    assert.deepEqual(
        gridLines(2000, 640).map((g) => g.label),
        ["320", "640 ms", "2000 ms"],
    );
});
