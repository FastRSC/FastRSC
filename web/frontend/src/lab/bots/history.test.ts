import assert from "node:assert/strict";
import {test} from "node:test";
import {History, type Place} from "./history.ts";

const at = (file: string, line: number): Place => ({file, line, column: 1});

void test("small moves are not jumps; a far move and another file are", () => {
    const h = new History();
    h.moved(at("s", 1));
    h.moved(at("s", 5));
    assert.equal(h.canBack, false);
    h.moved(at("s", 40));
    h.moved(at("lib", 3));
    assert.deepEqual(h.goBack(), at("s", 40));
    assert.deepEqual(h.goBack(), at("s", 5));
    assert.equal(h.goBack(), null);
});

void test("forward retraces until a new jump", () => {
    const h = new History();
    h.moved(at("s", 1));
    h.moved(at("lib", 9));
    assert.deepEqual(h.goBack(), at("s", 1));
    assert.deepEqual(h.goForward(), at("lib", 9));
    assert.deepEqual(h.goBack(), at("s", 1));
    // Settling where it went back to is no jump; a new jump ends forward.
    h.moved(at("s", 1));
    assert.equal(h.canForward, true);
    h.moved(at("s", 30));
    assert.equal(h.canForward, false);
    assert.deepEqual(h.goBack(), at("s", 1));
});
