import assert from "node:assert/strict";
import {test} from "node:test";
import {type Finger, TwoFingerGesture, type TwoFingerMode} from "../../viewer/src/twoFingerGesture.ts";

/** A pair of fingers about `mid`, `spread` apart at `angle` degrees (0: side by side). */
const pair = (mid: Finger, spread: number, angle: number): [Finger, Finger] => {
    const r = (angle * Math.PI) / 180;
    const dx = (Math.cos(r) * spread) / 2;
    const dy = (Math.sin(r) * spread) / 2;
    return [
        {x: mid.x - dx, y: mid.y - dy},
        {x: mid.x + dx, y: mid.y + dy},
    ];
};

interface Pose {
    mid: Finger;
    spread: number;
    angle: number;
}

/**
 * Runs a gesture from `from` to `to` in `steps` frames of 16 ms, moving the fingers one at a time as pointer events
 * report them, and gives the mode after each event.
 */
function run(
    from: Pose,
    to: Pose,
    steps = 30,
    gesture?: TwoFingerGesture,
): {g: TwoFingerGesture; modes: (TwoFingerMode | null)[]} {
    const [a0, b0] = pair(from.mid, from.spread, from.angle);
    const g = gesture ?? new TwoFingerGesture(a0, b0);
    let b = b0;
    const modes: (TwoFingerMode | null)[] = [];
    for (let i = 1; i <= steps; i++) {
        const t = i / steps;
        const [a, nb] = pair(
            {x: from.mid.x + (to.mid.x - from.mid.x) * t, y: from.mid.y + (to.mid.y - from.mid.y) * t},
            from.spread + (to.spread - from.spread) * t,
            from.angle + (to.angle - from.angle) * t,
        );
        modes.push(g.update(a, b, i * 16));
        b = nb;
        modes.push(g.update(a, b, i * 16 + 8));
    }
    return {g, modes};
}

const MID = {x: 195, y: 420};

void test("a pinch with a slight twist zooms, and never turns however far the twist goes after", () => {
    const {g, modes} = run({mid: MID, spread: 150, angle: 0}, {mid: MID, spread: 300, angle: 8});
    assert.equal(g.mode, "zoom");
    assert.ok(!modes.includes("rotate"));
    run({mid: MID, spread: 300, angle: 8}, {mid: MID, spread: 300, angle: 60}, 30, g);
    assert.equal(g.mode, "zoom");
});

void test("a pinch in, its fingers drifting, zooms", () => {
    const {g} = run({mid: MID, spread: 260, angle: 20}, {mid: {x: 200, y: 400}, spread: 90, angle: 26});
    assert.equal(g.mode, "zoom");
});

void test("a twist first turns, and the pinch after it zooms as well", () => {
    const {g, modes} = run({mid: MID, spread: 200, angle: 0}, {mid: MID, spread: 205, angle: 40});
    assert.equal(g.mode, "rotate");
    assert.ok(!modes.includes("zoom"));
    run({mid: MID, spread: 205, angle: 40}, {mid: MID, spread: 400, angle: 40}, 30, g);
    assert.equal(g.mode, "rotate");
});

void test("a twist of fingers close together needs more degrees than of fingers far apart", () => {
    const far = run({mid: MID, spread: 300, angle: 0}, {mid: MID, spread: 300, angle: 12});
    assert.equal(far.g.mode, "rotate");
    const close = run({mid: MID, spread: 80, angle: 0}, {mid: MID, spread: 80, angle: 12});
    assert.equal(close.g.mode, null);
});

void test("two fingers side by side dragged up or down pitch alone", () => {
    for (const dy of [-120, 120]) {
        const {g, modes} = run(
            {mid: MID, spread: 160, angle: 5},
            {mid: {x: 197, y: MID.y + dy}, spread: 170, angle: 15},
        );
        assert.equal(g.mode, "pitch", `dy ${dy}`);
        assert.ok(!modes.includes("zoom") && !modes.includes("rotate"));
    }
});

void test("fingers one above the other dragged together never pitch", () => {
    const {g} = run({mid: MID, spread: 160, angle: 80}, {mid: {x: MID.x, y: MID.y - 120}, spread: 160, angle: 80});
    assert.notEqual(g.mode, "pitch");
});

void test("one finger held while the other pinches is no pitch once the lone move outlasts the wait", () => {
    const [a0, b0] = pair(MID, 160, 0);
    const g = new TwoFingerGesture(a0, b0);
    for (let i = 1; i <= 20; i++) g.update(a0, {x: b0.x, y: b0.y - i * 2}, i * 16);
    assert.equal(g.update(a0, {x: b0.x + 30, y: b0.y - 40}, 400), "zoom");
});

void test("fingers that hardly move tell no mode", () => {
    const {g} = run({mid: MID, spread: 200, angle: 0}, {mid: {x: 196, y: 421}, spread: 206, angle: 3});
    assert.equal(g.mode, null);
});
