// The game's sight from an NPC to a thief's tile, on the server's cases (Thieving.java:520-549).
import assert from "node:assert/strict";
import {test} from "node:test";
import {SIGHT_TEST, SIGHT_WALK} from "../lang/costs.ts";
import {canBeSeen, seenBy, seenTile, SIGHT_BLOCK} from "./sight.ts";

/** A sight check over tiles with these collision flags, every other tile open. */
function over(flags: Record<string, number>) {
    return (x: number, y: number) => ((flags[`${String(x)},${String(y)}`] ?? 0) & SIGHT_BLOCK) !== 0;
}

void test("an NPC west of the thief sees it over open ground, and not past a tile a stall fills", () => {
    assert.equal(canBeSeen(over({}), 10, 10, 14, 12), true);
    assert.equal(canBeSeen(over({"12,12": SIGHT_BLOCK}), 10, 10, 14, 12), false, "its third step lands on the stall");
});

void test("a diagonal wall stops the walk but not the sight", () => {
    // The client's and the server's flags for the two diagonals (WorldLoader.java:420-434).
    assert.equal(canBeSeen(over({"12,12": 16, "13,12": 32}), 10, 10, 14, 12), true);
});

void test("from the east, the steps never reach the thief's column: past 11 of them the NPC sees it", () => {
    // From x + 3 the steps go x + 2, x + 1, then stay on x + 1: a block on the thief's own column is never looked at.
    assert.equal(canBeSeen(over({"10,10": SIGHT_BLOCK}), 13, 10, 10, 10), true);
    assert.equal(canBeSeen(over({"11,10": SIGHT_BLOCK}), 13, 10, 10, 10), false, "the tile it stays on stops it");
    // 15 east: its 11 steps end 4 east of the thief, short of a stall 2 east.
    assert.equal(canBeSeen(over({"12,10": SIGHT_BLOCK}), 25, 10, 10, 10), true);
});

void test("from the west, the steps reach the thief's tile, a block on it hiding it", () => {
    assert.equal(canBeSeen(over({"10,10": SIGHT_BLOCK}), 7, 10, 10, 10), false);
});

// bot-lang-rs's sight.rs has the same cases.
void test("seenBy tests range, then sight, and counts both", () => {
    // The first watcher is out of range; the second sees the first tile; neither the second, which no NPC is within 2
    // of; the third tile is no tile.
    const r = seenBy(
        over({}),
        [
            {x: 0, y: 0, range: 2},
            {x: 20, y: 20, range: 2},
        ],
        [{x: 21, y: 21}, {x: 30, y: 30}, null],
        5,
        1000,
    );
    assert.deepEqual(r.seen, [true, false, false]);
    assert.equal(r.units, 5 + (SIGHT_TEST + SIGHT_TEST + SIGHT_WALK) + 2 * SIGHT_TEST);
});

void test("seenBy stops past what is left", () => {
    const r = seenBy(
        over({}),
        Array(4).fill({x: 0, y: 0, range: Infinity}),
        Array(10).fill({x: 50, y: 50}),
        0,
        9 * SIGHT_TEST,
    );
    assert.equal(r.seen.length, 3, "it stops before the tile after the one that took it past");
    assert.equal(r.units, 12 * SIGHT_TEST);
});

void test("a tile is whole numbers on the map", () => {
    assert.deepEqual(seenTile(3, 4), {x: 3, y: 4});
    assert.equal(seenTile(3.5, 4), null);
    assert.equal(seenTile(-1, 4), null);
    assert.equal(seenTile(NaN, 4), null);
    assert.equal(seenTile(65536, 0), null);
    assert.equal(seenTile("3", 4), null);
});
