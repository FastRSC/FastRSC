import assert from "node:assert/strict";
import {test} from "node:test";
import {shopPrice} from "./shopPrice.ts";

void test("the price is computeItemCost's: the stock's offset scaled and clamped, the modifier at least 10", () => {
    // 100 × (130 + 3 × (10 − 12)) / 100.
    assert.equal(shopPrice(100, 10, 130, true, 1, 12, 3), 124);
    assert.equal(shopPrice(100, 10, 40, false, 1, 12, 3), 34);
    assert.equal(shopPrice(100, 10, 130, true, 1, 100, 3), 30, "the offset stops at -100");
    assert.equal(shopPrice(100, 10, 130, true, 1, 0, 50), 230, "and at 100");
    assert.equal(shopPrice(100, 10, 40, false, 1, 100, 3), 10, "the modifier at least 10");
    assert.equal(shopPrice(7, 0, 130, true, 1, 0, 1), 9, "rounded down");
});

void test("several units cost the units' prices as the stock moves by one with each", () => {
    let sum = 0;
    for (let k = 0; k < 5; k++) sum += shopPrice(100, 10, 130, true, 1, 12 - k, 3);
    assert.equal(shopPrice(100, 10, 130, true, 5, 12, 3), sum);
    assert.equal(sum, 124 + 127 + 130 + 133 + 136);
    let sold = 0;
    for (let k = 0; k < 5; k++) sold += shopPrice(100, 10, 40, false, 1, 12 + k, 3);
    assert.equal(shopPrice(100, 10, 40, false, 5, 12, 3), sold);
});
