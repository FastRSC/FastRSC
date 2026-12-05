import assert from "node:assert/strict";
import {test} from "node:test";
import {inViewOf} from "../../viewer/src/viewCull.ts";

type Matrix = Parameters<typeof inViewOf>[0];

const WORLD = 944 * 128;
const NEAR = -400000;
const FAR = 400000;

type V3 = [number, number, number];
const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: V3, b: V3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a: V3): V3 => {
    const l = Math.hypot(...a);
    return [a[0] / l, a[1] / l, a[2] / l];
};

/**
 * The 3D view's camera as three builds it: orthographic, `viewTiles` tall, looking down at tile (x, z) from `yaw`
 * and `pitch`; its projection times its view, column-major, with its width and height in engine units.
 */
function camera(x: number, z: number, viewTiles: number, yaw = 0.3, pitch = Math.PI / 4, aspect = 1.6) {
    const h = viewTiles * 128;
    const w = h * aspect;
    const target: V3 = [WORLD - (x * 128 + 64), 0, z * 128 + 64];
    const dist = 60000;
    const eye: V3 = [
        target[0] + dist * Math.cos(pitch) * Math.sin(yaw),
        target[1] + dist * Math.sin(pitch),
        target[2] + dist * Math.cos(pitch) * Math.cos(yaw),
    ];
    const zA = unit(sub(eye, target));
    const xA = unit(cross([0, 1, 0], zA));
    const yA = cross(zA, xA);
    // Rows of the view matrix, then of the orthographic projection.
    const view = [xA, yA, zA].map((r) => [r[0], r[1], r[2], -dot(r, eye)]);
    const proj = [
        [2 / w, 0, 0, 0],
        [0, 2 / h, 0, 0],
        [0, 0, -2 / (FAR - NEAR), -(FAR + NEAR) / (FAR - NEAR)],
    ];
    const rows = proj.map((p) =>
        [0, 1, 2, 3].map((c) => p[0] * view[0][c] + p[1] * view[1][c] + p[2] * view[2][c] + (c === 3 ? p[3] : 0)),
    );
    rows.push([0, 0, 0, 1]);
    const elements = [0, 1, 2, 3].flatMap((c) => rows.map((r) => r[c]));
    return {viewProj: {elements} as unknown as Matrix, w, h};
}

const project = (m: Matrix, p: V3): V3 => {
    const e = m.elements;
    return [
        e[0] * p[0] + e[4] * p[1] + e[8] * p[2] + e[12],
        e[1] * p[0] + e[5] * p[1] + e[9] * p[2] + e[13],
        e[2] * p[0] + e[6] * p[1] + e[10] * p[2] + e[14],
    ];
};

void test("a tile under the camera is in view, one far off is not", () => {
    const {viewProj, w, h} = camera(300, 400, 60);
    const inView = inViewOf(viewProj, WORLD, w, h);
    assert.equal(inView(300, 400), true);
    assert.equal(inView(300 + 200, 400), false);
    assert.equal(inView(300, 400 - 200), false);
});

void test("whatever projects onto the canvas, at any ground height, is in view", () => {
    for (const [yaw, pitch] of [
        [0.3, Math.PI / 4],
        [2.5, 1.2],
        [-1.1, 0.5],
    ]) {
        const {viewProj, w, h} = camera(300, 400, 60, yaw, pitch);
        const inView = inViewOf(viewProj, WORLD, w, h);
        for (let x = 200; x <= 400; x++) {
            for (let z = 300; z <= 500; z++) {
                for (const y of [-1000, 0, 1000, 1800]) {
                    const [sx, sy] = project(viewProj, [WORLD - (x * 128 + 64), y, z * 128 + 64]);
                    if (Math.abs(sx) <= 1 && Math.abs(sy) <= 1) assert.equal(inView(x, z), true, `${x},${z} at ${y}`);
                }
            }
        }
    }
});

void test("an extra share keeps all the tight test keeps, and more", () => {
    const {viewProj, w, h} = camera(300, 400, 60);
    const tight = inViewOf(viewProj, WORLD, w, h);
    const wide = inViewOf(viewProj, WORLD, w, h, 0.5);
    let tightCount = 0;
    let wideCount = 0;
    for (let x = 150; x <= 450; x++) {
        for (let z = 250; z <= 550; z++) {
            if (tight(x, z)) {
                tightCount++;
                assert.equal(wide(x, z), true);
            }
            if (wide(x, z)) wideCount++;
        }
    }
    assert.ok(wideCount > tightCount * 1.5);
});

void test("a pan moves every point's depth by the change in the projection's depth translation", () => {
    const before = camera(300, 400, 60);
    const after = camera(311.5, 392.25, 60);
    const shift = after.viewProj.elements[14] - before.viewProj.elements[14];
    for (const p of [
        [WORLD - 300 * 128, 0, 400 * 128],
        [WORLD - 320 * 128, 900, 380 * 128],
        [WORLD - 290 * 128, -400, 415 * 128],
    ] as V3[]) {
        assert.ok(Math.abs(project(after.viewProj, p)[2] - (project(before.viewProj, p)[2] + shift)) < 1e-12);
    }
});
