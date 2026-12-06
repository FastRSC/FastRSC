import assert from "node:assert/strict";
import {test} from "node:test";
import {teleportAsked} from "./teleport.ts";

const frame = {} as Window;
const other = {} as Window;
(globalThis as {location?: unknown}).location = {origin: "https://site.test"};
const message = (data: unknown, origin = "https://site.test", source: Window = frame) =>
    ({data, origin, source}) as unknown as MessageEvent;

void test("the frame's ask on this origin is its tile", () => {
    assert.deepEqual(teleportAsked(message({teleport: {x: 126, y: 650, floor: 1}}), frame), {x: 126, y: 650, floor: 1});
});

void test("another origin's, another window's or a malformed message asks nothing", () => {
    assert.equal(teleportAsked(message({teleport: {x: 1, y: 2, floor: 0}}, "https://elsewhere.test"), frame), null);
    assert.equal(teleportAsked(message({teleport: {x: 1, y: 2, floor: 0}}, undefined, other), frame), null);
    assert.equal(teleportAsked(message({teleport: {x: 1, y: 2, floor: 0}}), null), null);
    assert.equal(teleportAsked(message({teleport: {x: 1.5, y: 2, floor: 0}}), frame), null);
    assert.equal(teleportAsked(message({teleport: {x: "1", y: 2, floor: 0}}), frame), null);
    assert.equal(teleportAsked(message(null), frame), null);
    assert.equal(teleportAsked(message("teleport"), frame), null);
});
