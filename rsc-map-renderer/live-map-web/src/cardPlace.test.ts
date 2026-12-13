import assert from "node:assert/strict";
import {test} from "node:test";
import {type CardBox, placeCard} from "../../viewer/src/cardPlace.ts";

const VIEW = {width: 1440, height: 900};
const LAYERS = {left: 1100, top: 60, right: 1430, bottom: 500};
const HEADER = {left: 0, top: 0, right: 1440, bottom: 48};
const INSPECTOR = {left: 12, top: 60, right: 380, bottom: 600};
const clear = (p: {left: number; top: number}, w: number, h: number, boxes: CardBox[]) =>
    boxes.every((b) => p.left + w <= b.left || p.left >= b.right || p.top + h <= b.top || p.top >= b.bottom);
const point = (x: number, y: number): CardBox => ({left: x, top: y, right: x, bottom: y});

void test("a card goes above and right of the point where that is clear", () => {
    assert.deepEqual(placeCard(point(700, 500), 300, 80, [HEADER], VIEW), {left: 712, top: 408});
});

void test("a card near a control flips away from it rather than slide under it", () => {
    // Beside the layers panel: to the left; under the header: below; beside the inspector: to the right.
    for (const [x, y] of [
        [1090, 300],
        [700, 70],
        [390, 300],
        [1400, 880],
        [20, 880],
    ]) {
        const p = placeCard(point(x, y), 300, 80, [HEADER, LAYERS, INSPECTOR], VIEW);
        assert.ok(clear(p, 300, 80, [HEADER, LAYERS, INSPECTOR]), `${x},${y} → ${JSON.stringify(p)}`);
        assert.ok(p.left >= 8 && p.top >= 8 && p.left + 300 <= 1432 && p.top + 80 <= 892, "inside the window");
    }
});

void test("a card never covers the thing it is beside, even in a corner of the window or between controls", () => {
    for (const thing of [
        {left: 600, top: 400, right: 700, bottom: 460},
        {left: 1340, top: 820, right: 1432, bottom: 892},
        {left: 8, top: 60, right: 90, bottom: 130},
        {left: 390, top: 52, right: 1090, bottom: 120},
    ]) {
        const p = placeCard(thing, 300, 80, [HEADER, LAYERS, INSPECTOR], VIEW);
        assert.ok(clear(p, 300, 80, [thing]), `${JSON.stringify(thing)} → ${JSON.stringify(p)}`);
        assert.ok(p.left >= 8 && p.top >= 8 && p.left + 300 <= 1432 && p.top + 80 <= 892, "inside the window");
    }
});
