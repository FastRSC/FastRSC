import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {compile} from "../lang/compiler.ts";
import type {Compiled} from "../lang/ir.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {type Input, LabSession} from "./session.ts";

const text = (name: string) => readFileSync(new URL(`../scripts/${name}`, import.meta.url), "utf8");
const SOURCE = text("woodcutter.ts");
const LIBRARY = ((r) => {
    if (!r.ok) throw new Error("the library does not compile");
    return r.program;
})(compile(text("library.ts"), null)) satisfies Compiled;
const TICKS = 240;
/** The lab's inputs, each at the tick it is applied at. */
const INPUTS: [number, Input][] = [
    [30, {k: "poke", poke: {k: "coins", amount: 50}}],
    [60, {k: "poke", poke: {k: "teleport"}}],
    [100, {k: "edit", source: `${SOURCE}\nconst edited = 1;\n`}],
    [120, {k: "character", n: 1, edit: {kind: "stat", skill: 8, current: 40, max: 40}}],
    [140, {k: "poke", poke: {k: "attack"}}],
];

const hex = (b: ArrayLike<number>) => Array.from(b, (x) => (x & 0xff).toString(16).padStart(2, "0")).join("");

/** Each tick of a run from `seed`: the world's digest, and the bytes the bot sent. */
async function run(seed: string): Promise<{digests: string[]; sent: string[]; log: string}> {
    const s = await LabSession.start(nodeWorldSource(), {seed, source: SOURCE}, LIBRARY, true);
    const conn = s.bot.client.conn;
    let sent: string[] = [];
    const send = s.world.send.bind(s.world);
    s.world.send = (c, bytes) => {
        if (c === conn) sent.push(hex(bytes));
        send(c, bytes);
    };
    const digests: string[] = [];
    const sends: string[] = [];
    for (let t = 0; t < TICKS; t++) {
        for (const [at, input] of INPUTS) if (s.tick === at) assert.equal(s.input(input), null);
        await s.step();
        digests.push(hex(s.world.world.digest()));
        sends.push(sent.join(" "));
        sent = [];
    }
    return {digests, sent: sends, log: JSON.stringify(s.log)};
}

void worldTest("a run is its seed and its inputs: the same give the same ticks, another seed another run", async () => {
    const a = await run("8124017733");
    const b = await run("8124017733");
    assert.equal(a.log, b.log, "the inputs logged");
    for (let t = 0; t < TICKS; t++) {
        assert.equal(b.digests[t], a.digests[t], `the world's digest at tick ${String(t)}`);
        assert.equal(b.sent[t], a.sent[t], `what the bot sent at tick ${String(t)}`);
    }
    assert.ok(
        a.sent.some((s) => s !== ""),
        "the bot acted",
    );
    const c = await run("-42");
    assert.notDeepEqual(c.digests, a.digests, "another seed's run");
});
