import assert from "node:assert/strict";
import {test} from "node:test";
import {arrowHead, dotLinks, drawnLink, routeLink} from "../../viewer/src/transportLines.ts";
import type {TransportPlace, TransportRoute} from "../../viewer/src/transportPlaces.ts";

const route = (from: {x: number; z: number}, x: number, z: number): TransportRoute => ({
    action: null,
    x,
    z,
    fare: null,
    needs: null,
    from,
});
const gatePlace: TransportPlace = {
    key: "gate",
    kind: "door",
    title: "Gate",
    x: 92,
    z: 649,
    floor: 0,
    object: {id: 180, dir: 0},
    npc: null,
    routes: [],
};

void test("each way through a gate is an arrow from its side's dot to the other's, beside the other way's", () => {
    // Al Kharid's toll gate: x grows west, so heading east is to the lower x.
    const east = route({x: 92, z: 649}, 91, 649);
    const west = route({x: 91, z: 649}, 92, 649);
    const dot = (from: {x: number; z: number}, r: TransportRoute) => ({
        ...from,
        routes: [{place: {...gatePlace, routes: [r]}, index: 0}],
    });
    const dots = [dot({x: 92, z: 649}, east), dot({x: 91, z: 649}, west)];
    const links = dotLinks(dots, 0, dots);
    assert.equal(links.length, 2, "every step through is drawn, the layer's like any other route");
    assert.ok(links.every((l) => l.toDot && !l.arc));
    // 32 pixels to a tile, dots 5 in radius.
    const [e, w] = links.map((l) => drawnLink(l, 32, 5));
    assert.ok(e && w);
    assert.ok(e.from.x > e.to.x && w.from.x < w.to.x, "each runs its own way");
    assert.notEqual(e.from.z, w.from.z, "on their own sides of the way, not one line");
    assert.ok(Math.abs(e.from.z - 649) * 32 < 5, "starting inside its own dot");
    assert.ok(Math.abs((e.to.x - 91) * 32 - (5 + 1.5)) < 1e-9, "its tip at the rim of the dot it lands on");
    assert.equal(drawnLink(links[0], 4, 2.5), null, "too short to show, zoomed out, it is left out");
});

void test("two doors that land on one tile are two arrows", () => {
    // Both taken in one cell, where routes that land on one tile otherwise draw one line.
    const left = route({x: 9, z: 5}, 10, 5);
    const right = route({x: 11, z: 5}, 10, 5);
    const dots = [
        {x: 9, z: 5, routes: [{place: {...gatePlace, key: "a", routes: [left]}, index: 0}]},
        {x: 11, z: 5, routes: [{place: {...gatePlace, key: "b", routes: [right]}, index: 0}]},
    ];
    const links = dotLinks(dots, 0, dots);
    assert.equal(links.length, 2);
});

void test("a ladder draws no line: its origin and landing are on different floors", () => {
    const up = route({x: 139, z: 648}, 139, 648 + 944);
    assert.equal(routeLink("stairs", up, 0), null);
    assert.equal(routeLink("stairs", up, 1), null);
});

void test("a ship's crossing is an arc from where it is taken to where it lands", () => {
    const sail = routeLink("boat", route({x: 268, z: 648}, 324, 713), 0);
    assert.deepEqual(sail, {kind: "boat", from: {x: 268, z: 648}, to: {x: 324, z: 713}, arc: true, toDot: false});
});

void test("an arrowhead's tip is the landing, its strokes behind it on either side", () => {
    const [left, tip, right] = arrowHead({x: 0, z: 0}, {x: 10, z: 0}, 1);
    assert.deepEqual(tip, {x: 10, z: 0});
    assert.ok(left.x < 10 && right.x < 10);
    assert.ok(Math.abs(left.z + right.z) < 1e-9 && left.z !== 0);
});

void test("routes taken in one cell that land on one tile are one line", () => {
    const barrel = (key: string, x: number): TransportPlace => ({
        key,
        kind: "shortcut",
        title: "Barrel",
        x,
        z: 500,
        floor: 0,
        object: null,
        npc: null,
        routes: [route({x, z: 500}, 200, 500)],
    });
    const links = dotLinks(
        [
            {
                routes: [
                    {place: barrel("a", 100), index: 0},
                    {place: barrel("b", 101), index: 0},
                ],
            },
        ],
        0,
        [],
    );
    assert.equal(links.length, 1);
});
