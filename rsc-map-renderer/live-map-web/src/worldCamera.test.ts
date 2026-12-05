import {test} from "node:test";
import assert from "node:assert/strict";
import {cameraFromUrl, fitCamera, sameCamera} from "../../viewer/src/camera.ts";

const LAND = {x0: 0, z0: 2, x1: 767, z1: 909};

void test("a fit centres the box and shows all of it, in either view", () => {
    for (const [w, h] of [
        [1440, 900],
        [1024, 768],
        [390, 844],
        [844, 390],
    ]) {
        for (const view of ["map", "world"] as const) {
            const cam = fitCamera(LAND, view, w, h, 88);
            assert.equal(cam.z, 456);
            const shownAcross = (cam.zoom * w) / h;
            assert.ok(shownAcross >= 768, `${w}x${h} ${view}: ${shownAcross} tiles across`);
            const depth = view === "world" ? 908 * Math.SQRT1_2 : 908;
            assert.ok((cam.zoom * (h - 88)) / h >= depth, `${w}x${h} ${view}: too shallow`);
        }
    }
});

void test("a fit centres the box, unless that shows past the world's edge", () => {
    assert.equal(fitCamera(LAND, "map", 390, 844, 88).x, 384);
    // On a phone the land's width fills the view, and its west coast is the world's.
    const narrow = fitCamera(LAND, "map", 390, 844, 88, 1008);
    const across = (narrow.zoom * 390) / 844;
    assert.ok(across < 1008);
    assert.ok(narrow.x - across / 2 >= 0 && narrow.x + across / 2 <= 1008);
    assert.ok(narrow.x - across / 2 <= LAND.x0 && narrow.x + across / 2 >= LAND.x1 + 1);
    // A view wider than the world shows it centred.
    assert.equal(fitCamera(LAND, "map", 1440, 900, 88, 1008).x, 504);
});

void test("the 3D fit is closer than the 2D one, its ground seen at 45°", () => {
    const flat = fitCamera(LAND, "map", 1440, 900, 88);
    const tilted = fitCamera(LAND, "world", 1440, 900, 88);
    assert.ok(tilted.zoom < flat.zoom);
    assert.equal(tilted.yaw, 0);
    assert.equal(tilted.pitch, 45);
});

void test("a camera in the URL is read back as written; none without x, z and zoom", () => {
    (globalThis as {location?: unknown}).location = {search: "?x=516.9&z=514.8&zoom=785.6&yaw=0.0&pitch=45.0"};
    const cam = cameraFromUrl();
    assert.ok(cam);
    assert.ok(sameCamera(cam, {x: 516.9, z: 514.8, zoom: 785.6, yaw: 0, pitch: 45}));
    (globalThis as {location?: unknown}).location = {search: "?x=516.9&z=514.8"};
    assert.equal(cameraFromUrl(), null);
});
