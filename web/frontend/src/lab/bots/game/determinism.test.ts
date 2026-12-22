import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {type Input, type LabBot, LabSession, oneFile} from "./session.ts";

const text = (name: string) => readFileSync(new URL(`../scripts/${name}`, import.meta.url), "utf8");
const SOURCE = text("woodcutter.ts");
const BOT = "Labbot";
const TICKS = 240;
/** The lab's inputs, each at the tick it is applied at. */
const INPUTS: [number, Input][] = [
    [30, {k: "character", name: BOT, n: 1, edit: {kind: "spawn", to: "inventory", item: 10, noted: false, amount: 50}}],
    [100, {k: "edit", files: oneFile(`${SOURCE}\nconst edited = 1;\n`).files}],
    [120, {k: "character", name: BOT, n: 2, edit: {kind: "stat", skill: 8, current: 40, max: 40}}],
    [120, {k: "character", name: BOT, n: 3, edit: {kind: "location", x: 501, y: 456}}],
    [120, {k: "character", name: BOT, n: 4, edit: {kind: "spawn", to: "inventory", item: 10, noted: false, amount: 5}}],
    [140, {k: "poke", name: BOT, poke: {k: "attack"}}],
];
/** The ticks an NPC in the bot's view, not the attack's mugger, is killed at, and respawned at. */
const KILL_AT = 170;
const RESPAWN_AT = 180;
/** The ticks a chicken is spawned beside the bot at, once, and killed at. */
const SPAWN_AT = 200;
const SPAWN_KILL_AT = 210;
const CHICKEN = 3;

/** What a report says of the CPU its script took, which the clock decides. */
const CLOCKED = new Set(["saved", "taken", "work", "over"]);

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
    /** What the bot's engine said of each tick, but for what the clock decides: the CPU its script took. */
    said: string[];
    seen: Map<number, Seen>;
    /** The NPC killed and respawned. */
    killed: number;
    /** The chicken spawned and killed. */
    spawned: number;
}

/** What `b`'s engine said of its last tick, less the CPU its script took, and its script's last run. */
function said(b: LabBot): string {
    const r = b.report;
    if (r === null) return "";
    const run = b.run && {sent: b.run.sent, marks: b.run.marks, chain: b.run.chain, doing: b.run.doing};
    return JSON.stringify({...r, turn: r.turn?.k ?? null, run, state: b.state}, (k, v: unknown) =>
        CLOCKED.has(k) ? undefined : v,
    );
}

/**
 * Each tick of a run from `seed`: the world's digest and what the bot's engine said of it, and what it saw, by the
 * world's tick. `paused`, each input is made on its own as a paused run makes it, before the tick's step; else the step
 * makes them together.
 */
async function run(seed: string, paused = false): Promise<Run> {
    const s = await LabSession.start(
        nodeWorldSource(),
        {seed, ...oneFile(SOURCE), bots: [{name: BOT, entry: "script.ts"}]},
        true,
    );
    const b = s.bot(BOT);
    assert.ok(b);
    const digests: string[] = [];
    const says: string[] = [];
    const seen = new Map<number, Seen>();
    let killed = -1;
    let spawned = -1;
    for (let t = 0; t < TICKS; t++) {
        const tick = s.tick;
        const inputs = INPUTS.filter(([at]) => at === tick).map(([, input]) => input);
        const npcs = b.report?.view?.npcs ?? [];
        if (tick === KILL_AT) {
            killed = Math.min(...npcs.filter(([, id]) => id !== MUGGER).map(([index]) => index));
            assert.ok(Number.isFinite(killed), "an NPC in view to kill");
            inputs.push({k: "poke", name: BOT, poke: {k: "killNpc", index: killed}});
        }
        if (tick === RESPAWN_AT) inputs.push({k: "poke", name: BOT, poke: {k: "respawn", index: killed}});
        const at = b.report?.at;
        if (tick === SPAWN_AT && at)
            inputs.push({k: "poke", name: BOT, poke: {k: "spawnNpc", id: CHICKEN, x: at[0], y: at[1] + 1}});
        if (tick === SPAWN_KILL_AT) {
            const was = new Set(seen.get(SPAWN_AT - 1)?.chickens);
            spawned = seen.get(SPAWN_KILL_AT - 1)?.chickens.find((i) => !was.has(i)) ?? -1;
            assert.ok(spawned >= 0, "the chicken spawned, in view");
            inputs.push({k: "poke", name: BOT, poke: {k: "killNpc", index: spawned}});
        }
        for (const input of inputs) {
            assert.equal(s.input(input), null);
            if (paused) await s.applyInputs();
        }
        await s.step();
        digests.push(hex(s.world.world.digest()));
        says.push(said(b));
        const r = b.report;
        const view = r?.view?.npcs ?? [];
        seen.set(tick, {
            coins: (r?.inventory ?? []).filter(([id]) => id === COINS).reduce((n, [, amount]) => n + amount, 0),
            x: r?.at[0] ?? -1,
            y: r?.at[1] ?? -1,
            muggers: view.filter(([, id]) => id === MUGGER).length,
            chickens: view.filter(([, id]) => id === CHICKEN).map(([index]) => index),
            waiting: (await s.world.respawns()).map((w) => w.index),
        });
    }
    s.close();
    return {digests, said: says, seen, killed, spawned};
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
        for (let t = 0; t < TICKS; t++) {
            assert.equal(r.digests[t], a.digests[t], `the world's digest at tick ${String(t)}, ${what}`);
            assert.equal(r.said[t], a.said[t], `what the bot's engine said of tick ${String(t)}, ${what}`);
        }
    }
    assert.ok(
        a.said.some((r) => r.includes('"sent":[{')),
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
