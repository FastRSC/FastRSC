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
    [120, {k: "character", n: 2, edit: {kind: "location", x: 501, y: 456}}],
    [120, {k: "character", n: 3, edit: {kind: "spawn", to: "inventory", item: 10, noted: false, amount: 5}}],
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

interface Run {
    digests: string[];
    sent: string[];
    received: string[];
    seen: Map<number, Seen>;
    log: string;
}

/**
 * Each tick of a run from `seed`: the world's digest, the bytes the bot sent and those it was written, and what it saw,
 * by the world's tick. `paused`, each input is made on its own as a paused run makes it, before the tick's step; else
 * the step makes them together.
 */
async function run(seed: string, paused = false): Promise<Run> {
    const s = await LabSession.start(nodeWorldSource(), {seed, source: SOURCE}, LIBRARY, true);
    const conn = s.bot.client.conn;
    let sent: string[] = [];
    const send = s.world.send.bind(s.world);
    s.world.send = (c, bytes) => {
        if (c === conn) sent.push(hex(bytes));
        send(c, bytes);
    };
    let got: string[] = [];
    const client = s.bot.client;
    const receive = client.receive.bind(client);
    client.receive = (bytes, frames) => {
        got.push(hex(bytes));
        receive(bytes, frames);
    };
    const between = client.receiveBetweenTicks.bind(client);
    client.receiveBetweenTicks = (bytes) => {
        got.push(`between ${hex(bytes)}`);
        between(bytes);
    };
    const digests: string[] = [];
    const sends: string[] = [];
    const received: string[] = [];
    const seen = new Map<number, Seen>();
    for (let t = 0; t < TICKS; t++) {
        const tick = s.tick;
        for (const [at, input] of INPUTS) {
            if (tick !== at) continue;
            assert.equal(s.input(input), null);
            if (paused) await s.applyInputs();
        }
        await s.step();
        digests.push(hex(s.world.world.digest()));
        sends.push(sent.join(" "));
        sent = [];
        received.push(got.join(" "));
        got = [];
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
    return {digests, sent: sends, received, seen, log: JSON.stringify(s.log)};
}

void worldTest("a run is its seed and its inputs: the same give the same ticks, another seed another run", async () => {
    const a = await run("8124017733");
    const b = await run("8124017733");
    // The same inputs made while paused, each on its own and shown at once, as the page makes them.
    const p = await run("8124017733", true);
    for (const [r, what] of [
        [b, "again"],
        [p, "paused"],
    ] as const) {
        assert.equal(r.log, a.log, `the inputs logged, ${what}`);
        for (let t = 0; t < TICKS; t++) {
            assert.equal(r.digests[t], a.digests[t], `the world's digest at tick ${String(t)}, ${what}`);
            assert.equal(r.sent[t], a.sent[t], `what the bot sent at tick ${String(t)}, ${what}`);
            assert.equal(r.received[t], a.received[t], `what the bot was written at tick ${String(t)}, ${what}`);
        }
    }
    assert.ok(
        a.received.some((r) => r.includes("between")),
        "the inputs shown between ticks",
    );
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
