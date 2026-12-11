import assert from "node:assert/strict";
import test from "node:test";
import {cycleStockScaling, imageRendering, scaleFor, stepStockScale, stockScales} from "./scale.ts";

void test("Auto takes the largest whole factor that still holds the client's screen, else 1", () => {
    assert.equal(scaleFor("auto", 1400, 800, 1), 2, "a large desktop screen");
    assert.equal(scaleFor("auto", 900, 600, 1), 1, "2 does not fit");
    assert.equal(scaleFor("auto", 400, 300, 1), 1, "never below 1");
    assert.equal(scaleFor("auto", 2800, 1600, 2), 4, "2 CSS pixels a client pixel at twice the density");
    assert.equal(scaleFor("auto", 1110, 1500, 3), 2, "a phone: 555 client pixels wide");
});

void test("a chosen size is that many CSS pixels' worth, in whole device pixels", () => {
    assert.equal(scaleFor(1, 1400, 800, 1), 1);
    assert.equal(scaleFor(3, 1400, 800, 1), 3);
    assert.equal(scaleFor(2, 2800, 1600, 2), 4);
    assert.equal(scaleFor(1, 1110, 1500, 3), 3);
});

void test("F11 and F12 step through the scales: whole ones to one past what fits, halves while smoothing", () => {
    assert.deepEqual(stockScales("integer", 1400, 800), [1, 2, 3], "2 fits");
    assert.deepEqual(stockScales("bilinear", 1400, 800), [1, 1.5, 2, 2.5, 3]);
    assert.deepEqual(stockScales("integer", 400, 300), [1], "nothing fits");
    assert.deepEqual(stockScales("integer", 9999, 9999), [1, 2, 3, 4, 5, 6]);
    assert.deepEqual(stockScales("bicubic", 9999, 9999), [1, 1.5, 2, 2.5, 3, 3.5, 4]);
    const scales = [1, 1.5, 2];
    assert.equal(stepStockScale(1.5, true, scales), 2);
    assert.equal(stepStockScale(2, true, scales), 2, "the largest stays");
    assert.equal(stepStockScale(1, false, scales), 1, "the smallest stays");
    assert.equal(stepStockScale(1.5, false, scales), 1);
});

void test("F10 cycles integer, bilinear and bicubic, a half scale floored back to integer", () => {
    assert.deepEqual(cycleStockScaling("integer", 2), {scaling: "bilinear", scale: 2});
    assert.deepEqual(cycleStockScaling("bilinear", 2.5), {scaling: "bicubic", scale: 2.5});
    assert.deepEqual(cycleStockScaling("bicubic", 2.5), {scaling: "integer", scale: 2});
    assert.equal(imageRendering("integer"), "pixelated");
});
