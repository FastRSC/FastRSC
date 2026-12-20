// A run replayed (session.ts `replay`): a world of its own, booted from the run's seed and given the run's logged inputs
// at their ticks, takes the same ticks as the run: the world's digest, the bytes its bot sent and was written, and its
// script's runs and what they took, tick for tick, up to the tick asked for and on from there; an input of its own
// sets it going its own way.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {type Input, LabSession, oneFile} from "./session.ts";

const text = (name: string) => readFileSync(new URL(`../scripts/${name}`, import.meta.url), "utf8");
const SOURCE = text("woodcutter.ts");
const SEED = "5150515051";
/** The run's inputs, each at the world's tick it is made at. */
const INPUTS: [number, Input][] = [
    [30, {k: "character", n: 1, edit: {kind: "spawn", to: "inventory", item: 10, noted: false, amount: 50}}],
    [60, {k: "edit", ...oneFile(`${SOURCE}\nconst edited = 1;\n`)}],
    [90, {k: "character", n: 2, edit: {kind: "location", x: 501, y: 456}}],
    [110, {k: "poke", poke: {k: "attack"}}],
];
const TICKS = 180;

const hex = (b: ArrayLike<number>) => Array.from(b, (x) => (x & 0xff).toString(16).padStart(2, "0")).join("");

/** What a tick of a run came to: the world's digest, the bot's bytes each way, and its script's run and its use. */
interface Took {
    tick: number;
    digest: string;
    sent: string;
    received: string;
    run: string;
}

/** `s`'s ticks, each as it is taken: `took()` after each step. */
function watch(s: LabSession): () => Took {
    let sent: string[] = [];
    let got: string[] = [];
    const conn = s.bot.client.conn;
    const send = s.world.send.bind(s.world);
    s.world.send = (c, bytes) => {
        if (c === conn) sent.push(hex(bytes));
        send(c, bytes);
    };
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
    return () => {
        const use = s.bot.uses.at(-1);
        const r = use ? s.ticks.at(use.tick) : null;
        const took: Took = {
            tick: s.tick,
            digest: hex(s.world.world.digest()),
            sent: sent.join(" "),
            received: got.join(" "),
            run: JSON.stringify({use, why: r?.why, ranAt: r?.ranAt, run: r?.run, state: r?.state}),
        };
        sent = [];
        got = [];
        return took;
    };
}

/** The run: its inputs made at their ticks, and what each tick came to. */
async function original(): Promise<{s: LabSession; ticks: Took[]}> {
    const s = await LabSession.start(nodeWorldSource(), {seed: SEED, ...oneFile(SOURCE)}, true);
    const took = watch(s);
    const ticks: Took[] = [];
    for (let t = 0; t < TICKS; t++) {
        for (const [at, input] of INPUTS) if (at === s.tick) assert.equal(s.input(input), null);
        await s.step();
        ticks.push(took());
    }
    return {s, ticks};
}

/** `run` replayed in a world and a walker of its own (`LabSession.replay`'s steps), each tick it takes watched. */
async function replayed(run: LabSession, to: number): Promise<{r: LabSession; ticks: Took[]; took: () => Took}> {
    const r = await LabSession.start(nodeWorldSource("radium", true), run.origin, true);
    const took = watch(r);
    const ticks: Took[] = [];
    r.follow(run.log);
    await r.catchUp(to, run.tick, () => ticks.push(took()));
    return {r, ticks, took};
}

function same(replayed: readonly Took[], ran: readonly Took[], what: string): void {
    assert.ok(replayed.length > 0, `${what}: no ticks`);
    for (const [i, r] of replayed.entries()) {
        const o = ran.find((t) => t.tick === r.tick) ?? assert.fail(`${what}: tick ${String(r.tick)} not run`);
        for (const k of ["digest", "sent", "received", "run"] as const)
            assert.equal(r[k], o[k], `${what}: tick ${String(r.tick)} (${String(i)}), its ${k}`);
    }
}

void worldTest(
    "a replay takes the run's ticks to the tick asked for, and on, in a world and a walker of its own",
    async () => {
        const {s: run, ticks} = await original();
        assert.equal(run.log.length, INPUTS.length);
        // A tick of the bot's between the edit and the mugger.
        const to = run.bot.uses.find((u) => u.tick >= 100)?.tick ?? assert.fail("tick 100 run");
        const {r, ticks: back, took} = await replayed(run, to);
        assert.equal(r.bot.uses.at(-1)?.tick, to, "stopped at the tick asked for");
        assert.equal(r.following, 1, "the mugger still to come");
        same(back, ticks, "to the tick");
        assert.equal(back.length, ticks.findIndex((t) => t.tick === back.at(-1)?.tick) + 1, "every tick to it");
        assert.equal(r.ticks.at(to)?.run?.work, run.ticks.at(to)?.run?.work);

        // On from there, the run's inputs still made at theirs.
        const on: Took[] = [];
        await r.catchUp(Infinity, run.tick, () => on.push(took()));
        assert.equal(r.tick, run.tick);
        assert.equal(r.following, 0);
        same(on, ticks, "on from it");
        assert.equal(JSON.stringify(r.log), JSON.stringify(run.log));
    },
);

void worldTest(
    "an input of a replay's own drops the run's inputs still to come; the same texts are no input",
    async () => {
        const {s: run} = await original();
        const r = await LabSession.replay(nodeWorldSource("radium", true), run.origin, run.log, 50, run.tick);
        assert.equal(r.following, 3);
        assert.equal(r.input({k: "edit", files: r.files, entry: r.entry}), null);
        assert.equal(r.following, 3, "the same texts again");
        r.input({k: "poke", poke: {k: "attack"}});
        assert.equal(r.following, 0);
    },
);

const STOPPER = `
export const scriptConfig: ScriptConfig = {};
let ticks = 0;
export function onTick(): Action {
    ticks += 1;
    if (ticks % 7 === 0) return bot.stop("Counted");
    return idle();
}
`;

void worldTest("a run its script stopped and the lab resumed replays to past the stops", async () => {
    const s = await LabSession.start(nodeWorldSource(), {seed: SEED, ...oneFile(STOPPER)}, true);
    const took = watch(s);
    const ticks: Took[] = [];
    let stops = 0;
    for (let t = 0; t < 40; t++) {
        // As the worker's Run does: a stopped script resumed, at the tick boundary it stopped at.
        if (s.bot.stopped !== null) {
            stops++;
            s.input({k: "resume"});
        }
        await s.step();
        ticks.push(took());
    }
    assert.ok(stops >= 4, `stopped ${String(stops)} times`);
    const to = s.bot.uses.at(-3)?.tick ?? assert.fail("ticks run");
    const {r, ticks: back} = await replayed(s, to);
    assert.equal(r.bot.uses.at(-1)?.tick, to);
    same(back, ticks, "stopped and resumed");
    // Stopped where the run was, the lab's Run resumes it as the run's own resume did.
    const stopped = await LabSession.replay(nodeWorldSource("radium", true), s.origin, s.log, Infinity, s.log[0].tick);
    assert.notEqual(stopped.bot.stopped, null, "stopped at the first stop");
    const left = stopped.following;
    stopped.input({k: "resume"});
    assert.equal(stopped.following, left, "the run's own resume, still to come");
});
