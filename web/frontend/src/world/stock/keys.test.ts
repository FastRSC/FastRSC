import assert from "node:assert/strict";
import {test} from "node:test";
import {autoArrow, cameraFrame, cameraKeyDown, functionKey, pageKeysRecall} from "./keys.ts";

void test("F3 resets the zoom; on auto an arrow steps the camera as it is pressed, not in first person", () => {
    assert.deepEqual(cameraKeyDown("F3"), {kind: "zoom_reset"});
    assert.equal(cameraKeyDown("ArrowLeft"), null);
    assert.equal(autoArrow("ArrowLeft", true, false), "left");
    assert.equal(autoArrow("ArrowRight", true, false), "right");
    assert.equal(autoArrow("ArrowLeft", false, false), null, "manual");
    assert.equal(autoArrow("ArrowLeft", true, true), null, "first person");
    assert.equal(autoArrow("ArrowUp", true, false), null);
    assert.equal(cameraFrame(new Set(["ArrowLeft"]), true), null);
    assert.equal(pageKeysRecall(true), false);
});

void test("on manual each frame turns 2/256 or zooms 2, left before right before down before up", () => {
    assert.deepEqual(cameraFrame(new Set(["ArrowRight"]), false), {kind: "turn", degrees: 2.8125});
    assert.deepEqual(cameraFrame(new Set(["ArrowUp", "ArrowLeft"]), false), {kind: "turn", degrees: -2.8125});
    assert.deepEqual(cameraFrame(new Set(["ArrowUp", "ArrowDown"]), false), {kind: "zoom", by: 2});
    assert.deepEqual(cameraFrame(new Set(["ArrowUp"]), false), {kind: "zoom", by: -2});
    assert.equal(cameraFrame(new Set(), false), null);
    assert.equal(pageKeysRecall(false), true);
});

void test("the function keys keyPressed acts on", () => {
    assert.deepEqual(["F1", "F2", "F3", "F4", "F5", "F10", "F11", "F12"].map(functionKey), [
        "interlace",
        "overlay",
        null,
        "first_person",
        null,
        "scaling",
        "scale_down",
        "scale_up",
    ]);
});
