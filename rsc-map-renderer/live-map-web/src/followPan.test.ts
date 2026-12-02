import assert from "node:assert/strict";
import {test} from "node:test";
import {panLetsGo} from "../../viewer/src/followPan.ts";

const LOCK_PX = 4;

void test("a drag of one finger or the left button lets go of a follow", () => {
    assert.ok(panLetsGo({moved: 12}, LOCK_PX));
    assert.ok(panLetsGo({moved: LOCK_PX}, LOCK_PX));
});

void test("on a phone, a tap never lets go of a follow, nor a pinch or twist, nor the finger it leaves", () => {
    assert.ok(!panLetsGo({moved: 0}, LOCK_PX), "a tap, which never passed the click's slack");
    assert.ok(!panLetsGo({moved: 40, afterGesture: true}, LOCK_PX), "the finger left as a pinch or twist ends");
});
