import assert from "node:assert/strict";
import {test} from "node:test";
import type {TouchSettings} from "../stock/touch.ts";
import {CLICK_PX, Fingers, Gesture, type PointerIn} from "./viewInput.ts";

const mouse = (x: number, y: number, button = 0): PointerIn => ({id: 1, x, y, button, touch: false});
const finger = (x: number, y: number, id = 5): PointerIn => ({id, x, y, button: 0, touch: true});

const HOLD: TouchSettings = {holdAndChoose: true, longPressMs: 250, swipeScroll: 1, swipeZoom: 1, swipeRotate: 1};
const TAP: TouchSettings = {...HOLD, holdAndChoose: false};

void test("a left click is the primary, a right click the secondary", () => {
    const g = new Gesture();
    g.down(mouse(10, 10));
    assert.deepEqual(g.up(mouse(11, 10)), {button: "primary", x: 11, y: 10});
    g.down(mouse(10, 10, 2));
    assert.deepEqual(g.up(mouse(10, 10, 2)), {button: "secondary", x: 10, y: 10});
});

void test("a drag is the view's: no click", () => {
    const g = new Gesture();
    g.down(mouse(10, 10));
    g.move(mouse(10 + CLICK_PX, 10));
    g.move(mouse(10, 10));
    assert.equal(g.up(mouse(10, 10)), null);
    g.down(mouse(10, 10, 2));
    assert.equal(g.up(mouse(40, 10, 2)), null);
});

void test("the middle button clicks nothing", () => {
    const g = new Gesture();
    g.down(mouse(10, 10, 1));
    assert.equal(g.up(mouse(10, 10, 1)), null);
});

void test("a finger's press is the right button as its timer runs out, at the finger, by the options", () => {
    const f = new Fingers();
    const press = f.down(finger(50, 60), HOLD, 0);
    assert.equal(press?.rightAfter, 250, "hold and choose: C_LONG_PRESS_TIMER × 50 ms");
    f.move(finger(52, 61), 100);
    assert.deepEqual(f.right(5, 250), {x: 52, y: 61});
    assert.equal(f.up(finger(52, 61)), press, "its lift is the GUI's (TouchPress.lift)");
    assert.equal(new Fingers().down(finger(0, 0), TAP, 0)?.rightAfter, 100, "without: as the press is shown");
});

void test("a finger past the slop swipes, step by step; the swipe keeps the right button off", () => {
    const f = new Fingers();
    f.down(finger(50, 60), TAP, 0);
    assert.equal(f.move(finger(50 + CLICK_PX, 60), 10), null, "within the slop");
    const step = f.move(finger(50, 60 + CLICK_PX + 1), 20);
    assert.ok(step);
    assert.deepEqual(step.from, {x: 50 + CLICK_PX, y: 60});
    assert.equal(step.press.swiping, true);
    assert.deepEqual(f.move(finger(50, 80), 30)?.from, {x: 50, y: 60 + CLICK_PX + 1});
    assert.equal(f.right(5, 100), null, "onShowPress is cancelled by the swipe");
});

void test("a second finger (a pinch) ends the press: no swipe, no right button, no lift", () => {
    const f = new Fingers();
    f.down(finger(50, 60, 5), HOLD, 0);
    assert.equal(f.down(finger(90, 60, 6), HOLD, 10), null);
    assert.equal(f.move(finger(10, 60, 5), 20), null);
    assert.equal(f.right(5, 300), null);
    assert.equal(f.up(finger(90, 60, 6)), null);
    assert.equal(f.up(finger(50, 60, 5)), null);
    assert.notEqual(f.down(finger(50, 60, 7), HOLD, 400), null, "the next press is one finger's again");
});
