import assert from "node:assert/strict";
import {test} from "node:test";
import {
    CLIENT_EYE_UNITS,
    INTERLACE_DRAW_DISTANCE,
    INTERLACE_FOG_START,
    CLIENT_LOOK_RISE,
    clientDepth,
    clientLookAlong,
    withinDrawDistance,
} from "../../viewer/src/interlace.ts";

const WORLD = 944 * 128;
const PITCH = Math.PI / 4;
// Looking north (-z) down at 45 degrees: the camera stands south of and above what it looks at.
const TOWARD = {x: 0, y: Math.sin(PITCH), z: Math.cos(PITCH)};
const CENTRE = {x: WORLD - (200 * 128 + 64), y: 0, z: 600 * 128 + 64};
// Tile (x, z) on flat ground at height 0, x mirrored as the view lays the world out.
const at = (x: number, z: number) => ({x: WORLD - (x * 128 + 64), y: 0, z: z * 128 + 64});

void test("the interlaced client draws 200 units nearer than its 2400 and fogs from 2100", () => {
    assert.equal(INTERLACE_DRAW_DISTANCE, 2400 - 200);
    assert.equal(INTERLACE_FOG_START, 2300 - 200);
    assert.equal(CLIENT_EYE_UNITS, 750 * 2);
});

void test("the client looks 180 units over the ground where the view's centre line first comes down to it", () => {
    const target = {x: CENTRE.x, y: 0, z: CENTRE.z};
    const lookY = (groundAt: (x: number, z: number) => number) =>
        target.y + clientLookAlong(target, TOWARD, groundAt) * TOWARD.y;
    const near = (a: number, b: number) => Math.abs(a - b) < 1;
    assert.equal(CLIENT_LOOK_RISE, 180);
    assert.ok(
        near(
            lookY(() => 0),
            180,
        ),
    );
    assert.ok(
        near(
            lookY(() => 300),
            480,
        ),
    );
    // A ridge 1000 high from 500 units south of the target, between it and the camera, is what the camera sees.
    assert.ok(
        near(
            lookY((_x, z) => (z > target.z + 500 ? 1000 : 0)),
            1180,
        ),
    );
    // Below the target's plane.
    assert.ok(
        near(
            lookY(() => -700),
            -520,
        ),
    );
});

void test("the point the client looks at lies at its camera's distance, and depth grows away from the camera", () => {
    assert.equal(clientDepth(CENTRE, CENTRE, TOWARD), CLIENT_EYE_UNITS);
    // On flat ground a tile further north is cos(pitch) of its 128 units deeper.
    assert.ok(Math.abs(clientDepth(at(200, 599), CENTRE, TOWARD) - (CLIENT_EYE_UNITS + 128 * Math.cos(PITCH))) < 1e-6);
    assert.ok(clientDepth(at(200, 601), CENTRE, TOWARD) < CLIENT_EYE_UNITS);
    // Standing up toward the camera brings a point nearer.
    assert.ok(clientDepth({...CENTRE, y: 100}, CENTRE, TOWARD) < CLIENT_EYE_UNITS);
});

void test("sprites stand only nearer than the draw distance, and only where the view would show them", () => {
    const everywhere = withinDrawDistance(() => true, at, CENTRE, TOWARD);
    // 700 units past the centre: (2200 - 1500) / cos(45°) / 128 = 7.7 tiles north.
    assert.equal(everywhere(200, 593), true);
    assert.equal(everywhere(200, 592), false);
    assert.equal(everywhere(200, 700), true);
    const nowhere = withinDrawDistance(() => false, at, CENTRE, TOWARD);
    assert.equal(nowhere(200, 600), false);
});
