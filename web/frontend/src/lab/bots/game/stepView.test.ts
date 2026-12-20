// The views StepView writes, byte for byte against the walker's fixture (bot-lang-rs/walk/tests/view-fixture.json, whose
// bytes headless-bot-java's StepView wrote), and read and written back the same by the walker itself.
import assert from "node:assert/strict";
import {appendFileSync, mkdirSync, readFileSync} from "node:fs";
import {join} from "node:path";
import test from "node:test";
import {NONE, NONE16, StepView} from "./stepView.ts";
import {walkerModule} from "./walker.ts";

/** A state's builder calls, each list's entries its calls' arguments. */
interface State {
    tick: number;
    at: [number, number];
    flags: number;
    fight: [number, number, number, number, number];
    walk: [number, number, number];
    skill: [number, number][];
    item: [number, number, number][];
    worn: [number, number, number][];
    bankSeen: boolean;
    banked: [number, number][];
    npc: [number, number, number, number, number][];
    player: [number, number, number, number][];
    boundary: [number, number, number, number][];
    scenery: [number, number, number, number][];
    ground: [number, number, number][];
    option: string[];
    dialog: [number, number, number, number];
    line: [number, string][];
    lastLine: number;
    lastServerLine: number;
}

interface Case {
    name: string;
    state: State;
    hex: string;
}

interface Exports {
    memory: WebAssembly.Memory;
    walk_alloc(len: number): number;
    walk_view_echo(bytes: number, len: number, out: number, cap: number): number;
    walk_last_refusal(out: number, cap: number): number;
}

const FIXTURE = new URL("../../../../../../bot-lang-rs/walk/tests/view-fixture.json", import.meta.url);

/**
 * In the public mode (-Pfastrsc.public) a snapshot's build has no walker and no fixture, its source being private: the
 * tests are skipped, and listed for the build's report (buildSrc's MissingInputsReport), as nodeWorld.ts's are. Else a
 * missing walker or fixture fails them.
 */
const PUBLIC = process.env.FASTRSC_PUBLIC === "true";
const WALKER = await walkerModule();

function walkerTest(name: string, fn: () => void): Promise<void> {
    if (!PUBLIC || WALKER !== null) return test(name, fn);
    const dir = process.env.FASTRSC_MISSING_INPUTS;
    if (dir !== undefined && dir !== "") {
        mkdirSync(dir, {recursive: true});
        appendFileSync(join(dir, `node-${String(process.pid)}.tsv`), `the walker (bot-lang-rs/walk)\t${name}\n`);
    }
    return test(name, {skip: "no the walker (bot-lang-rs/walk) (-Pfastrsc.public)"}, fn);
}

function cases(): Case[] {
    const c = JSON.parse(readFileSync(FIXTURE, "utf8")) as Case[];
    assert.ok(c.length > 0, "the fixture has views");
    return c;
}

const hex = (b: Uint8Array) => Buffer.from(b).toString("hex");

/** `s`'s calls made on `v`, cleared first. */
function replay(v: StepView, s: State): StepView {
    v.clear()
        .tick(s.tick)
        .at(...s.at)
        .flags(s.flags)
        .fight(...s.fight)
        .walk(...s.walk);
    for (const a of s.skill) v.skill(...a);
    for (const a of s.item) v.item(...a);
    for (const a of s.worn) v.worn(...a);
    if (s.bankSeen) v.bankSeen();
    for (const a of s.banked) v.banked(...a);
    for (const a of s.npc) v.npc(...a);
    for (const a of s.player) v.player(...a);
    for (const a of s.boundary) v.boundary(...a);
    for (const a of s.scenery) v.scenery(...a);
    for (const a of s.ground) v.ground(...a);
    for (const o of s.option) v.option(o);
    const [menuNpc, ordinal, talking, dialogAt] = s.dialog;
    const index = (i: number) => (i < 0 ? NONE16 : i);
    v.dialog(index(menuNpc), ordinal, index(talking), dialogAt);
    for (const [p, l] of s.line) v.line(p, l);
    return v.lastLine(s.lastLine).lastServerLine(s.lastServerLine);
}

/** The walker's echo of `bytes`: what it writes back, or its refusal's reason. */
function echo(bytes: Uint8Array): Uint8Array | string {
    if (WALKER === null)
        throw new Error("no walker: target/walker/walk.wasm is empty (Gradle's :web:frontend:walkerWasm)");
    const w = new WebAssembly.Instance(WALKER, {}).exports as unknown as Exports;
    const cap = bytes.length + 64;
    const at = w.walk_alloc(bytes.length);
    const out = w.walk_alloc(cap);
    new Uint8Array(w.memory.buffer, at, bytes.length).set(bytes);
    const n = w.walk_view_echo(at, bytes.length, out, cap);
    if (n === -1) {
        const why = w.walk_alloc(256);
        const len = Math.min(256, w.walk_last_refusal(why, 256));
        return new TextDecoder().decode(new Uint8Array(w.memory.buffer, why, len));
    }
    assert.ok(n >= 0, `the walker's echo answered ${String(n)}`);
    return new Uint8Array(w.memory.buffer, out, n).slice();
}

void walkerTest("each fixture view is written as the fixture has it, in one view used for all", () => {
    const v = new StepView();
    for (const c of cases()) assert.equal(hex(replay(v, c.state).bytes()), c.hex, c.name);
});

void walkerTest("the walker reads each fixture view and writes it back the same", () => {
    for (const c of cases()) {
        const bytes = Buffer.from(c.hex, "hex");
        assert.deepEqual(echo(bytes), new Uint8Array(bytes), c.name);
    }
});

void walkerTest("the walker refuses a view cut short, saying where", () => {
    const bytes = replay(new StepView(), cases()[0].state).bytes();
    const why = echo(bytes.subarray(0, bytes.length - 1));
    assert.equal(typeof why, "string");
    assert.match(why as string, /^last server line at byte \d+$/);
});

void test("a value too wide for its field throws", () => {
    const v = new StepView();
    assert.throws(() => v.skill(256, 1), RangeError);
    assert.throws(() => v.item(0x10000, 1, 0), RangeError);
    assert.throws(() => v.npc(1, 2, 3, -1, 0), RangeError);
    assert.throws(() => v.item(1, 2 ** 32, 0), RangeError);
    assert.throws(() => v.boundary(1, 2, 1.5, 3), RangeError);
    assert.throws(() => new StepView().at(0x10000, 0).bytes(), RangeError);
    assert.throws(() => new StepView().fight(0, NONE16 + 1, NONE, NONE, NONE).bytes(), RangeError);
    assert.throws(() => new StepView().walk(1, 0x10000, 0).bytes(), RangeError);
    assert.throws(() => v.ground(1, 2, -1), RangeError);
});

void test("a list too long for its count throws", () => {
    const v = new StepView();
    for (let i = 0; i < 256; i++) v.skill(1, 1);
    assert.throws(() => v.bytes(), /a list of 256 for a u8 count/);
    v.clear();
    for (let i = 0; i < NONE16; i++) v.npc(i, 0, 0, 0, 0);
    assert.throws(() => v.bytes(), /a list of 65535 for a u16 count/);
});

void test("a view cleared after use writes an empty view's bytes", () => {
    const empty = new StepView().bytes();
    const used = new StepView()
        .tick(9)
        .walk(2, 3, 4)
        .skill(1, 1)
        .banked(1, 2)
        .ground(5, 6, 7)
        .dialog(1, 2, 3, 4)
        .line(1, "x")
        .lastLine(8)
        .lastServerLine(7);
    assert.deepEqual(used.clear().bytes(), empty);
});
