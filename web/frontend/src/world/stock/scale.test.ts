import assert from "node:assert/strict";
import test from "node:test";
import {scaleFor} from "./scale.ts";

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
