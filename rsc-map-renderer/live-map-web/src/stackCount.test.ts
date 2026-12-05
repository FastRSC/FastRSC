import assert from "node:assert/strict";
import {test} from "node:test";
import {showsStackCount, stackCountLabel} from "../../viewer/src/stackCount.ts";

void test("a stack's label is whole below 100K, whole thousands below 10M, then whole millions", () => {
    for (const [n, text, tone] of [
        [0, "0", ""],
        [1, "1", ""],
        [99_999, "99999", ""],
        [100_000, "100K", "k"],
        [100_999, "100K", "k"],
        [123_456, "123K", "k"],
        [9_999_999, "9999K", "k"],
        [10_000_000, "10M", "m"],
        [10_999_999, "10M", "m"],
        [2_147_483_647, "2147M", "m"],
    ] as const) {
        assert.deepEqual(stackCountLabel(n), {text, tone}, String(n));
    }
});

void test("a count shows for a stackable item or a note, even one, and for no single other item", () => {
    assert.equal(showsStackCount(1, true, false), true);
    assert.equal(showsStackCount(1, undefined, true), true);
    assert.equal(showsStackCount(1, false, false), false);
    assert.equal(showsStackCount(1, undefined, false), false);
    assert.equal(showsStackCount(250, undefined, false), true);
});
