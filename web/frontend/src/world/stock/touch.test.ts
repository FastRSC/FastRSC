import assert from "node:assert/strict";
import {test} from "node:test";
import {customOptions, OPTION, OPTION_DEFAULTS} from "../own/client.ts";
import {
    RECENT_SWIPE_MS,
    swipe,
    type SwipeScene,
    TAP_LONG_PRESS_MS,
    TouchPress,
    type TouchSettings,
    touchSettings,
} from "./touch.ts";

const HOLD: TouchSettings = {holdAndChoose: true, longPressMs: 250, swipeScroll: 1, swipeZoom: 1, swipeRotate: 1};
const TAP: TouchSettings = {...HOLD, holdAndChoose: false};
const MENU = {x: 100, y: 100, width: 80, height: 60};

const SCENE: SwipeScene = {menuOpen: false, panelOpen: false, chatList: false, bank: false, cameraAuto: false};

void test("the settings are the options' bytes: hold and choose, its timer in 50 ms, the swipe modes", () => {
    const t = touchSettings({options: null});
    assert.deepEqual(t, {holdAndChoose: true, longPressMs: 250, swipeScroll: 1, swipeZoom: 1, swipeRotate: 1});
    const bytes = [...OPTION_DEFAULTS];
    bytes[OPTION.holdAndChoose] = 0;
    bytes[OPTION.longPress] = 8;
    bytes[OPTION.swipeZoom] = 2;
    bytes[OPTION.swipeScroll] = 0;
    const set = touchSettings({options: customOptions(bytes)});
    assert.deepEqual(set, {holdAndChoose: false, longPressMs: 400, swipeScroll: 0, swipeZoom: 2, swipeRotate: 1});
});

void test("hold and choose: the right button after its timer, the lift on the menu the left, off it the menu put down", () => {
    const p = new TouchPress(HOLD, 120, 110, 0, 8);
    assert.equal(p.rightAfter, 250);
    assert.equal(p.right(250), true);
    assert.equal(p.lift(400, 120, 110, MENU), "click", "on the menu, its margin's edges in");
    assert.equal(p.lift(400, 180, 160, MENU), "click");
    assert.equal(p.lift(400, 181, 110, MENU), "close_menu");
    assert.equal(p.lift(400, 10, 10, null), "click", "no menu: the left button, held however long");
});

void test("hold and choose: a swipe in the last 100 ms keeps the timer and the lift from clicking, an older one not", () => {
    const p = new TouchPress(HOLD, 0, 0, 0, 8);
    p.move(20, 0, 200);
    assert.equal(p.right(250), false);
    assert.equal(p.right(200 + RECENT_SWIPE_MS), true, "a swipe that came to rest is pressed on");
    assert.equal(p.lift(250, 20, 0, null), null);
    assert.equal(p.lift(200 + RECENT_SWIPE_MS, 20, 0, null), "click");
});

void test("without hold and choose: shown as the right button at 100 ms, a single tap's lift the left", () => {
    const p = new TouchPress(TAP, 0, 0, 0, 8);
    assert.equal(p.rightAfter, 100);
    assert.equal(p.right(100), true);
    assert.equal(p.lift(TAP_LONG_PRESS_MS - 1, 0, 0, MENU), "click", "the menu's line under it, the press shown");
    assert.equal(p.lift(TAP_LONG_PRESS_MS, 0, 0, null), null, "a long press lifts as no tap");
    const swiped = new TouchPress(TAP, 0, 0, 0, 8);
    swiped.move(0, 9, 10);
    assert.equal(swiped.right(100), false);
    assert.equal(swiped.lift(50, 0, 9, null), null);
});

void test("a vertical swipe zooms, by 5 a move, the inverted mode the other way; none while the menu is open", () => {
    // Finger up (distance +1, last less now): C_LAST_ZOOM += (int)(-1 * 5).
    assert.deepEqual(swipe(HOLD, SCENE, 0, 3, -80, 2), [{kind: "zoom", by: -5}]);
    assert.deepEqual(swipe({...HOLD, swipeZoom: 2}, SCENE, 0, 3, -80, 2), [{kind: "zoom", by: 5}]);
    assert.deepEqual(swipe({...HOLD, swipeZoom: 0}, SCENE, 0, 3, -80, 2), [], "zoom off: neither zoom nor tilt");
    assert.deepEqual(swipe(HOLD, {...SCENE, menuOpen: true}, 5, 3, -80, 2), []);
});

void test("short of 70 pixels from where it landed a swipe tilts instead, by 10 a move", () => {
    assert.deepEqual(swipe(HOLD, SCENE, 0, -0.05, 30, 2), [], "under a tenth of a pixel, none");
    assert.deepEqual(swipe(HOLD, SCENE, 0, -0.5, 30, 2), [{kind: "pitch", by: 5}]);
    assert.deepEqual(swipe(HOLD, SCENE, 0, -2, 30, 2), [{kind: "pitch", by: 10}]);
});

void test("a horizontal swipe turns the manual camera by half its client pixels, the auto camera by an arrow", () => {
    // 40 screen pixels at 2 a client pixel: 20, halved, 10 of 256.
    assert.deepEqual(swipe(HOLD, SCENE, 40, 0, 0, 2), [{kind: "turn", by: 10}]);
    assert.deepEqual(swipe({...HOLD, swipeRotate: 2}, SCENE, 40, 0, 0, 2), [{kind: "turn", by: -10}]);
    assert.deepEqual(swipe({...HOLD, swipeRotate: 0}, SCENE, 40, 0, 0, 2), []);
    assert.deepEqual(swipe(HOLD, {...SCENE, cameraAuto: true}, 40, 0, 0, 2), [{kind: "arrow", left: true}]);
    assert.deepEqual(swipe(HOLD, {...SCENE, cameraAuto: true}, -40, 0, 0, 2), [{kind: "arrow", left: false}]);
});

void test("over an open panel or the chat box's list a swipe scrolls, the mode's way; scroll off, it zooms instead", () => {
    assert.deepEqual(swipe(HOLD, {...SCENE, panelOpen: true}, 0, 1, -80, 2), [
        {kind: "pitch", by: -10},
        {kind: "scroll", by: 1},
    ]);
    assert.deepEqual(swipe({...HOLD, swipeScroll: 2}, {...SCENE, chatList: true}, 0, 1, -10, 2), [
        {kind: "pitch", by: -10},
        {kind: "scroll", by: -1},
    ]);
    assert.deepEqual(swipe({...HOLD, swipeScroll: 0}, {...SCENE, panelOpen: true}, 0, 1, -80, 2), [
        {kind: "zoom", by: -5},
    ]);
});

void test("the bank keeps the camera still and scrolls", () => {
    assert.deepEqual(swipe(HOLD, {...SCENE, bank: true}, 40, -1, 80, 2), [{kind: "scroll", by: -1}]);
});
