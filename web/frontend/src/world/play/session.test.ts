import assert from "node:assert/strict";
import {test} from "node:test";
import {type Controls, type Playing, PlaySession, type Timing} from "./session.ts";
import type {ControlState} from "./types.ts";

/** The map link's controls as the world answers them: numbered, told by `answer`. */
class FakeControls implements Controls {
    asked: [number, string][] = [];
    released: number[] = [];
    private readonly states = new Map<number, ControlState>();
    private readonly listeners = new Set<(id: number, s: ControlState) => void>();

    control(world: number, name: string): number {
        this.asked.push([world, name]);
        const id = this.asked.length;
        this.answer(id, {state: "asking"});
        return id;
    }
    state(id: number): ControlState | null {
        return this.states.get(id) ?? null;
    }
    release(id: number): void {
        this.released.push(id);
        this.states.delete(id);
    }
    subscribe(l: (id: number, s: ControlState) => void): () => void {
        this.listeners.add(l);
        return () => this.listeners.delete(l);
    }
    answer(id: number, s: ControlState): void {
        this.states.set(id, s);
        for (const l of this.listeners) l(id, s);
    }
}

/** A clock the test moves, and the timers due as it does. */
class FakeTiming implements Timing {
    at = 0;
    private timers: {at: number; run: () => void}[] = [];
    now(): number {
        return this.at;
    }
    after(ms: number, run: () => void): () => void {
        const t = {at: this.at + ms, run};
        this.timers.push(t);
        return () => {
            this.timers = this.timers.filter((x) => x !== t);
        };
    }
    advance(ms: number): void {
        this.at += ms;
        const due = this.timers.filter((t) => t.at <= this.at);
        this.timers = this.timers.filter((t) => t.at > this.at);
        for (const t of due) t.run();
    }
}

function rig() {
    const controls = new FakeControls();
    const timing = new FakeTiming();
    const heard: [Playing | null, string | null][] = [];
    const s = new PlaySession(controls, (p, w) => heard.push([p, w]), timing);
    return {s, controls, timing, last: () => heard[heard.length - 1]};
}

void test("asked, granted, then the logout gives the page back to watching without words", () => {
    const {s, controls, last} = rig();
    s.play(1, "Alice");
    assert.deepEqual(controls.asked, [[1, "Alice"]]);
    assert.equal(s.grantedId, null);
    controls.answer(1, {state: "granted"});
    assert.equal(s.grantedId, 1);
    assert.deepEqual(last(), [{world: 1, name: "Alice", id: 1, state: {state: "granted"}}, null]);
    controls.answer(1, {state: "ended", code: 0});
    assert.deepEqual(last(), [null, null]);
    assert.deepEqual(controls.released, [1]);
});

void test("a refusal in the login's own words", () => {
    const {s, controls, last} = rig();
    s.play(1, "Alice");
    controls.answer(1, {state: "refused", code: 5});
    assert.deepEqual(last(), [null, "The client has been updated."]);
});

void test("a session changing hands is asked for again each second, for 15 seconds, then the refusal stands", () => {
    const {s, controls, timing, last} = rig();
    s.play(1, "Alice");
    controls.answer(1, {state: "refused", code: 4});
    assert.deepEqual(last(), [{world: 1, name: "Alice", id: 1, state: {state: "asking"}}, null]);
    timing.advance(1_000);
    assert.deepEqual(controls.asked, [
        [1, "Alice"],
        [1, "Alice"],
    ]);
    controls.answer(2, {state: "granted"});
    assert.equal(s.grantedId, 2);

    s.play(1, "Bob");
    for (let id = 3; timing.now() < 1_000 + 15_000; id++) {
        controls.answer(id, {state: "refused", code: 4});
        timing.advance(1_000);
    }
    controls.answer(controls.asked.length, {state: "refused", code: 4});
    assert.deepEqual(last(), [null, "That username is already logged in."]);
    const asked = controls.asked.length;
    timing.advance(5_000);
    assert.equal(controls.asked.length, asked);
});

void test("stopped while waiting to ask again: nothing more is asked", () => {
    const {s, controls, timing} = rig();
    s.play(1, "Alice");
    controls.answer(1, {state: "refused", code: 4});
    s.stop();
    timing.advance(2_000);
    assert.equal(controls.asked.length, 1);
    assert.equal(s.playing, null);
});

void test("an end by the link's rules is final, in a word", () => {
    const {s, controls, last} = rig();
    s.play(1, "Alice");
    controls.answer(1, {state: "granted"});
    controls.answer(1, {state: "ended", code: 3});
    assert.deepEqual(last(), [null, "Control ended"]);
});

void test("ended on another world, or signed out", () => {
    const {s, controls, last} = rig();
    s.play(1, "Alice");
    controls.answer(1, {state: "ended", code: 1});
    assert.deepEqual(last(), [null, "Playing on another world"]);
    s.play(1, "Alice");
    controls.answer(2, {state: "ended", code: 2});
    assert.deepEqual(last(), [null, "Signed out"]);
});

void test("a lost link keeps the play, nothing sent, until the next link grants it again", () => {
    const {s, controls} = rig();
    s.play(2, "Bob");
    controls.answer(1, {state: "granted"});
    controls.answer(1, {state: "ended", code: "lost"});
    assert.equal(s.playing?.name, "Bob");
    assert.equal(s.grantedId, null);
    controls.answer(1, {state: "granted"});
    assert.equal(s.grantedId, 1);
});

void test("another character played lets the first go; a stale id's answer is not heard", () => {
    const {s, controls} = rig();
    s.play(1, "Alice");
    s.play(1, "Bob");
    assert.deepEqual(controls.released, [1]);
    controls.answer(1, {state: "granted"});
    assert.equal(s.grantedId, null);
    controls.answer(2, {state: "granted"});
    assert.equal(s.playing?.name, "Bob");
    s.stop();
    assert.equal(s.playing, null);
    assert.deepEqual(controls.released, [1, 2]);
});
