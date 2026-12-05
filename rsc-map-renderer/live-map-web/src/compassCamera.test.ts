import assert from "node:assert/strict";
import {test} from "node:test";
import {compassCamera, fitCamera, HOME_PITCH} from "../../viewer/src/camera.ts";

const box = {x0: 48, z0: 0, x1: 815, z1: 943};
const BARS = 88;
const TOP = 56;
const EPS = 1e-6;

/** The tiles `cam` shows in a `w` by `h` view: across, and the rows at the top bar's foot and at the view's. */
const shown = (cam: {x: number; z: number; zoom: number}, view: "map" | "world", w: number, h: number) => {
    const rise = view === "world" ? Math.sin((HOME_PITCH * Math.PI) / 180) : 1;
    const perPx = cam.zoom / h / rise;
    return {
        west: cam.x - (cam.zoom * w) / h / 2,
        east: cam.x + (cam.zoom * w) / h / 2,
        north: cam.z + (TOP - h / 2) * perPx,
        south: cam.z + (h / 2) * perPx,
    };
};

for (const view of ["map", "world"] as const) {
    for (const [w, h] of [
        [390, 844],
        [360, 800],
        [844, 390],
        [915, 412],
    ]) {
        void test(`a ${w}x${h} phone's ${view} camera fills the view below the top bar with world, none past it`, () => {
            const cam = compassCamera(box, view, w, h, BARS, 1008, TOP);
            const s = shown(cam, view, w, h);
            assert.ok(s.west >= box.x0 - EPS && s.east <= box.x1 + 1 + EPS, `x ${s.west}..${s.east}`);
            assert.ok(s.north >= box.z0 - EPS && s.south <= box.z1 + 1 + EPS, `z ${s.north}..${s.south}`);
            // One of the two spans is the box's whole: as far out as the world fills the view.
            const fills =
                (Math.abs(s.west - box.x0) < EPS && Math.abs(s.east - box.x1 - 1) < EPS) ||
                (Math.abs(s.north - box.z0) < EPS && Math.abs(s.south - box.z1 - 1) < EPS);
            assert.ok(fills, `x ${s.west}..${s.east}, z ${s.north}..${s.south}`);
        });
    }
}

void test("a desktop or a tablet opens on, and its compass returns to, the whole world fitted", () => {
    for (const [w, h] of [
        [1440, 900],
        [1366, 768],
        [1280, 720],
        [1024, 768],
        [768, 1024],
    ]) {
        for (const view of ["map", "world"] as const) {
            assert.deepEqual(
                compassCamera(box, view, w, h, BARS, 1008, TOP),
                fitCamera(box, view, w, h, BARS, 1008),
                `${w}x${h} ${view}`,
            );
        }
    }
});
