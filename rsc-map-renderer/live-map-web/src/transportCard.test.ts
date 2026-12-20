import assert from "node:assert/strict";
import {test} from "node:test";
import type {TransportDot} from "@rsc-map-renderer/world3d";
import {boxMoved, cardAround, nearestSide, tilesBox} from "../../viewer/src/transportCard.ts";

const dot = (id: string, side: {x: number; z: number} | null): TransportDot => ({
    key: "wall:10,10",
    id,
    x: side?.x ?? 10,
    z: side?.z ?? 10,
    floor: 0,
    kind: "door",
    places: [],
    routes: [],
    side,
});

void test("the side of a crossing a tile is on, or strictly nearer to, is the one lit", () => {
    const north = dot("n", {x: 10, z: 9});
    const south = dot("s", {x: 10, z: 10});
    assert.equal(nearestSide([north, south], {x: 10, z: 9}), north);
    assert.equal(nearestSide([north, south], {x: 11, z: 11}), south);
});

void test("a tile as near to both sides, or an owner of one dot, lights no side alone", () => {
    assert.equal(nearestSide([dot("w", {x: 9, z: 10}), dot("e", {x: 11, z: 10})], {x: 10, z: 10}), null);
    assert.equal(nearestSide([dot("one", null)], {x: 10, z: 10}), null);
});

void test("a thing's box takes in every corner of its tiles the view can place, offset by the view's corner", () => {
    const project = (x: number, z: number) => (x < 0 ? null : {x: x * 10, y: z * 10});
    const box = tilesBox(
        [
            {x: 1, z: 1},
            {x: 2, z: 3},
        ],
        project,
        {left: 100, top: 50},
    );
    assert.deepEqual(box, {left: 105, top: 55, right: 125, bottom: 85});
    assert.equal(tilesBox([{x: -5, z: 0}], project, {left: 0, top: 0}), null, "no corner placed is no box");
});

void test("a card keeps clear of the thing and the point pressed, by a margin", () => {
    const thing = {left: 100, top: 100, right: 120, bottom: 120};
    assert.deepEqual(cardAround(thing, {x: 130, y: 110}), {left: 96, top: 96, right: 134, bottom: 124});
    assert.deepEqual(cardAround(null, {x: 50, y: 60}), {left: 46, top: 56, right: 54, bottom: 64});
});

void test("a thing's box moved past a couple of pixels, or gone, is lost to its card", () => {
    const was = {left: 100, top: 100, right: 120, bottom: 120};
    assert.equal(boxMoved(was, {left: 101, top: 98, right: 122, bottom: 120}), false);
    assert.equal(boxMoved(was, {left: 103, top: 100, right: 120, bottom: 120}), true);
    assert.equal(boxMoved(was, null), true);
});
