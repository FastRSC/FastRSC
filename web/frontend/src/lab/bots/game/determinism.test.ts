import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {type Input, LabSession, oneFile} from "./session.ts";

const text = (name: string) => readFileSync(new URL(`../scripts/${name}`, import.meta.url), "utf8");
const SOURCE = text("woodcutter.ts");
const TICKS = 240;
/** The lab's inputs, each at the tick it is applied at. */
const INPUTS: [number, Input][] = [
    [30, {k: "character", n: 1, edit: {kind: "spawn", to: "inventory", item: 10, noted: false, amount: 50}}],
    [100, {k: "edit", ...oneFile(`${SOURCE}\nconst edited = 1;\n`)}],
    [120, {k: "character", n: 2, edit: {kind: "stat", skill: 8, current: 40, max: 40}}],
    [120, {k: "character", n: 3, edit: {kind: "location", x: 501, y: 456}}],
    [120, {k: "character", n: 4, edit: {kind: "spawn", to: "inventory", item: 10, noted: false, amount: 5}}],
    [140, {k: "poke", poke: {k: "attack"}}],
];
/** The ticks an NPC in the bot's view, not the attack's mugger, is killed at, and respawned at. */
const KILL_AT = 170;
const RESPAWN_AT = 180;
/** The ticks a chicken is spawned beside the bot at, once, and killed at. */
const SPAWN_AT = 200;
const SPAWN_KILL_AT = 210;
const CHICKEN = 3;

const hex = (b: ArrayLike<number>) => Array.from(b, (x) => (x & 0xff).toString(16).padStart(2, "0")).join("");

const COINS = 10;
const MUGGER = 21;

/**
 * What the bot sees of the pokes after a tick: its coins, its tile, the muggers and chickens in its view, the NPCs
 * waiting to respawn.
 */
interface Seen {
    coins: number;
    x: number;
    y: number;
    muggers: number;
    chickens: number[];
    waiting: number[];
}

interface Run {
    digests: string[];
    sent: string[];
    received: string[];
    seen: Map<number, Seen>;
    log: string;
    /** The NPC killed and respawned. */
    killed: number;
    /** The chicken spawned and killed. */
    spawned: number;
}

/**
 * Each tick of a run from `seed`: the world's digest, the bytes the bot sent and those it was written, and what it saw,
 * by the world's tick. `paused`, each input is made on its own as a paused run makes it, before the tick's step; else
 * the step makes them together.
 */
async function run(seed: string, paused = false): Promise<Run> {
    const s = await LabSession.start(nodeWorldSource(), {seed, ...oneFile(SOURCE)}, true);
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
    let killed = -1;
    let spawned = -1;
    for (let t = 0; t < TICKS; t++) {
        const tick = s.tick;
        const inputs = INPUTS.filter(([at]) => at === tick).map(([, input]) => input);
        if (tick === KILL_AT) {
            const npcs = (s.bot.client.view?.npcs ?? []).filter((n) => n.id !== MUGGER);
            killed = Math.min(...npcs.map((n) => n.index));
            assert.ok(Number.isFinite(killed), "an NPC in view to kill");
            inputs.push({k: "poke", poke: {k: "killNpc", index: killed}});
        }
        if (tick === RESPAWN_AT) inputs.push({k: "poke", poke: {k: "respawn", index: killed}});
        const self = s.bot.client.view?.self;
        if (tick === SPAWN_AT && self)
            inputs.push({k: "poke", poke: {k: "spawnNpc", id: CHICKEN, x: self.x, y: self.y + 1}});
        if (tick === SPAWN_KILL_AT) {
            const was = new Set(seen.get(SPAWN_AT - 1)?.chickens);
            spawned = seen.get(SPAWN_KILL_AT - 1)?.chickens.find((i) => !was.has(i)) ?? -1;
            assert.ok(spawned >= 0, "the chicken spawned, in view");
            inputs.push({k: "poke", poke: {k: "killNpc", index: spawned}});
        }
        for (const input of inputs) {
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
            chickens: v?.npcs.filter((n) => n.id === CHICKEN).map((n) => n.index) ?? [],
            waiting: (await s.world.respawns()).map((r) => r.index),
        });
    }
    return {digests, sent: sends, received, seen, log: JSON.stringify(s.log), killed, spawned};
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
    assert.equal(before(140)?.muggers, 0, "no mugger before the attack poke");
    assert.ok(
        after(140, 5).some((x) => x.muggers > 0),
        "the attack poke's mugger in view",
    );
    assert.ok(!before(KILL_AT)?.waiting.includes(a.killed), "the NPC alive before its kill");
    assert.ok(a.seen.get(KILL_AT)?.waiting.includes(a.killed), "the NPC killed waits to respawn");
    assert.ok(!a.seen.get(RESPAWN_AT)?.waiting.includes(a.killed), "the NPC respawned at once");
    assert.ok(!a.seen.get(SPAWN_KILL_AT)?.chickens.includes(a.spawned), "the chicken spawned, killed");
    assert.ok(
        after(SPAWN_KILL_AT, TICKS - SPAWN_KILL_AT).every((x) => !x.waiting.includes(a.spawned)),
        "the chicken spawned never waits to respawn",
    );
    const c = await run("-42");
    assert.notDeepEqual(c.digests, a.digests, "another seed's run");
});
