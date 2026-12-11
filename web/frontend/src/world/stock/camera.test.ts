import assert from "node:assert/strict";
import {test} from "node:test";
import {AutoCamera, cameraClear, directionRotation, type CameraGround} from "./camera.ts";

function ground(scenery: [number, number][]): CameraGround {
    const set = new Set(scenery.map(([x, z]) => `${x},${z}`));
    return {x: 100, z: 100, scenery: (x, z) => set.has(`${x},${z}`)};
}

/** The camera's rotation and turn, read afresh past an assertion that narrowed them. */
const rotation = (camera: AutoCamera): number => camera.rotation;
const turning = (camera: AutoCamera): number => camera.turning;

void test("an angle's view is blocked by scenery one or two tiles towards the camera", () => {
    const g = ground([[100, 98]]);
    assert.equal(cameraClear(0, g.x, g.z, g.scenery), false, "straight on, two away");
    assert.equal(cameraClear(1, g.x, g.z, g.scenery), false, "a diagonal's side");
    assert.equal(cameraClear(7, g.x, g.z, g.scenery), false);
    assert.equal(cameraClear(4, g.x, g.z, g.scenery), true, "behind the character");
    assert.equal(cameraClear(3, g.x, g.z, g.scenery), true);
    const corner = ground([[99, 99]]);
    assert.equal(cameraClear(1, corner.x, corner.z, corner.scenery), false, "the diagonal itself");
    assert.equal(cameraClear(0, corner.x, corner.z, corner.scenery), true);
});

void test("an arrow steps to the next odd angle, then on past any whose view is blocked", () => {
    const camera = new AutoCamera();
    assert.equal(camera.angle, 1);
    camera.key(true, ground([]));
    assert.equal(camera.angle, 3, "2 is even: on to 3");
    camera.key(false, ground([]));
    assert.equal(camera.angle, 1);
    camera.key(true, ground([[99, 101]]));
    assert.equal(camera.angle, 4, "3 blocked: on to the next clear one");
    camera.angle = 1;
    camera.zoomed = true;
    camera.key(true, ground([]));
    assert.equal(camera.angle, 2, "under a roof, one step as it is");
});

void test("an arrow waits while the camera turns and steps the angle once it stops; let go, it is dropped", () => {
    const camera = new AutoCamera();
    camera.rotation = 32;
    const g = ground([]);
    camera.left = true;
    assert.equal(camera.tick(g), true, "still: taken at once");
    assert.equal(camera.angle, 3);
    assert.equal(camera.left, false);
    assert.equal(camera.tick(g), false);
    assert.equal(camera.turning, 1);
    assert.equal(camera.rotation, 33, "a 256th the first frame");
    camera.right = true;
    let frames = 1;
    while (rotation(camera) !== 96) {
        assert.equal(camera.tick(g), false);
        assert.equal(camera.angle, 3, "the arrow waits");
        frames++;
    }
    // Each frame steps (what is left × the frames turning + 255) / 256: 35 frames for an eighth's 64.
    assert.equal(frames, 35);
    assert.equal(camera.tick(g), true, "stopped: the arrow taken");
    assert.equal(camera.turning, 0);
    assert.equal(camera.angle, 1);
    camera.tick(g);
    camera.left = true;
    camera.left = false;
    while (turning(camera) !== 0 || rotation(camera) !== 32) camera.tick(g);
    assert.equal(camera.tick(g), false);
    assert.equal(camera.angle, 1, "let go while it turned");
});

void test("the camera turns the short way round", () => {
    const camera = new AutoCamera();
    camera.rotation = 32;
    camera.angle = 7;
    camera.tick(ground([]));
    assert.equal(camera.rotation, 31, "down through 0 to 224");
    for (let i = 0; i < 40 && rotation(camera) !== 224; i++) camera.tick(ground([]));
    assert.equal(camera.rotation, 224);
    assert.equal(directionRotation(0), 128, "north");
    assert.equal(directionRotation(5), 224, "south-east");
    assert.equal(directionRotation(9), 0);
});

void test("each frame turns a blocked view to the nearest clear angle, unless zoomed under a roof", () => {
    const camera = new AutoCamera();
    const blocked = ground([[100, 99]]);
    camera.frame(blocked, 0, false);
    assert.equal(camera.zoomed, false, "out on the ground floor, no scenery over the tile");
    assert.equal(camera.angle, 3, "1 blocked; 2 clear, then on to 3");
    const roofed = ground([
        [100, 100],
        [100, 102],
    ]);
    camera.angle = 4;
    camera.frame(roofed, 0, false);
    assert.equal(camera.zoomed, true);
    assert.equal(camera.angle, 4, "held while zoomed");
    camera.frame(roofed, 0, true);
    assert.equal(camera.zoomed, true, "still under it");
    const upstairs = new AutoCamera();
    upstairs.frame(ground([]), 1, false);
    assert.equal(upstairs.zoomed, true, "above the ground floor");
});
