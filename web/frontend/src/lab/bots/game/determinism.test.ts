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

const COINS = 10;
const MUGGER = 21;

/** What the bot sees of the pokes after a tick: its coins, its tile, the muggers in its view. */
interface Seen {
    coins: number;
    x: number;
    y: number;
    muggers: number;
}

/** Each tick of a run from `seed`: the world's digest, the bytes the bot sent, and what it saw, by the world's tick. */
async function run(seed: string): Promise<{digests: string[]; sent: string[]; seen: Map<number, Seen>; log: string}> {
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
    const seen = new Map<number, Seen>();
    for (let t = 0; t < TICKS; t++) {
        const tick = s.tick;
        for (const [at, input] of INPUTS) if (tick === at) assert.equal(s.input(input), null);
        await s.step();
        digests.push(hex(s.world.world.digest()));
        sends.push(sent.join(" "));
        sent = [];
        const v = s.bot.client.view;
        seen.set(tick, {
            coins: s.bot.client
                .held()
                .inventory.filter((i) => i.id === COINS)
                .reduce((n, i) => n + i.amount, 0),
            x: v?.self.x ?? -1,
            y: v?.self.y ?? -1,
            muggers: v?.npcs.filter((n) => n.id === MUGGER).length ?? 0,
        });
    }
    return {digests, sent: sends, seen, log: JSON.stringify(s.log)};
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
    // What the bot saw after the steps from the poke's tick, at whose boundary the world made it.
    const after = (from: number, n: number) =>
        Array.from({length: n}, (_, i) => a.seen.get(from + i)).filter((x): x is Seen => x !== undefined);
    const before = (at: number) => a.seen.get(at - 1);
    const coins = before(30)?.coins ?? -1;
    assert.ok(
        after(30, 3).some((x) => x.coins === coins + 50),
        "the coins poke granted 50",
    );
    const was = before(60);
    assert.ok(
        was !== undefined && after(60, 3).some((x) => Math.max(Math.abs(x.x - was.x), Math.abs(x.y - was.y)) >= 6),
        "the teleport poke moved the bot",
    );
    assert.equal(before(140)?.muggers, 0, "no mugger before the attack poke");
    assert.ok(
        after(140, 5).some((x) => x.muggers > 0),
        "the attack poke's mugger in view",
    );
    const c = await run("-42");
    assert.notDeepEqual(c.digests, a.digests, "another seed's run");
});
