// A stopped script is paused: resumed, it runs on from the world as it is, its variables kept. A bot the world logged
// out is parked, its script kept: resumed, it logs in again and its script runs on.
import assert from "node:assert/strict";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, oneFile, type LabBot} from "./session.ts";

/** Counts its ticks, and stops while it has no coins. */
const COUNTER = `let ticks = 0;
export function onTick(): Action {
    ticks += 1;
    if (bot.count(ItemId.COINS) == 0) return bot.stop("No coins");
    return idle();
}
`;

const COINS = 10;
const BOT = "Labbot";
const BOTS = [{name: BOT, entry: "script.ts"}];

void worldTest("a stopped script resumes on its kept variables, and stops again on the same cause", async () => {
    const s = await LabSession.start(nodeWorldSource("radium"), {seed: "5", ...oneFile(COUNTER), bots: BOTS});
    const b = s.bot(BOT);
    assert.ok(b);
    for (let i = 0; i < 3 && b.stopped === null; i++) await s.step();
    assert.equal(b.stopped, "No coins");
    const counted = Number(b.state["script.ts#ticks"]);
    assert.ok(counted > 0);

    // Still no coins: resumed, it runs at once and stops again, a tick counted.
    s.input({k: "resume", name: BOT});
    await s.step();
    assert.equal(b.stopped, "No coins", "the same cause, the same stop");
    assert.equal(Number(b.state["script.ts#ticks"]), counted + 1);

    // Coins given: resumed, it runs on, counting from where it was.
    s.input({
        k: "character",
        name: BOT,
        n: 1,
        edit: {kind: "spawn", to: "inventory", item: COINS, noted: false, amount: 5},
    });
    s.input({k: "resume", name: BOT});
    await s.step();
    await s.step();
    assert.equal(b.stopped, null);
    assert.equal(Number(b.state["script.ts#ticks"]), counted + 3);
    assert.ok(
        b.log.some((l) => l.text === "Resumed"),
        "the log says it resumed",
    );
    s.close();
});

/** Counts its ticks, and logs out once at its twentieth. */
const LEAVER = `let ticks = 0;
export function onTick(): Action {
    ticks += 1;
    return ticks === 20 ? bot.logout() : idle();
}
`;

void worldTest("a bot that logs itself out is parked: resumed, it logs in again and its script runs on", async () => {
    const s = await LabSession.start(nodeWorldSource("radium"), {seed: "5", ...oneFile(LEAVER), bots: BOTS});
    const b = s.bot(BOT);
    assert.ok(b);
    for (let i = 0; i < 40 && b.parked === null; i++) await s.step();
    assert.equal(b.parked, "Logged out");
    assert.equal(b.stopped, "Logged out", "its script stands while it is logged out");
    assert.ok(b.resumable);
    const counted = Number(b.state["script.ts#ticks"]);
    assert.ok(counted >= 20);
    s.input({k: "resume", name: BOT});
    for (let i = 0; i < 10 && !inWorld(b); i++) await s.step();
    assert.equal(b.stopped, null);
    assert.equal(Number(b.state["script.ts#ticks"]), counted + 1, "its variables as they were");
    assert.equal(b.evals.at(-1)?.why, "logged in", "woken by its login");
    assert.ok(b.log.some((l) => l.text === "Logged in"));
    s.close();
});

/** Whether `b`'s character is in the world. */
const inWorld = (b: LabBot): boolean => b.report?.inWorld === true;

/** Stands still, counting its ticks. */
const STANDER = `let ticks = 0;
export function onTick(): Action {
    ticks += 1;
    return idle();
}
`;

/** What a run of {@link STANDER} logged out for standing still and run again comes to: its log and its count. */
async function idledAndRunAgain(): Promise<string> {
    // The movement warning a second in, and the time-out a minute after it.
    const s = await LabSession.start(nodeWorldSource("radium", false, {idle_timer: "1000"}), {
        seed: "5",
        ...oneFile(STANDER),
        bots: BOTS,
    });
    try {
        const b = s.bot(BOT);
        assert.ok(b);
        for (let i = 0; i < 300 && b.parked === null; i++) await s.step();
        assert.equal(b.parked, "Logged out", "whatever closed its seat");
        assert.equal(b.stopped, "Logged out");
        assert.equal(b.report?.life, "parked");
        // The world's warning, a server message, tells why, before the lab's line.
        const warned = b.log.findIndex((l) => l.server && l.text.includes("Please move to a new area"));
        assert.ok(warned >= 0, "the idle warning is in its log");
        assert.equal(b.log.at(-1)?.text, "Logged out");
        assert.equal(b.log.at(-1)?.server, false);
        assert.ok(warned < b.log.length - 1);
        const counted = Number(b.state["script.ts#ticks"]);
        for (let i = 0; i < 5; i++) await s.step();
        assert.equal(Number(b.state["script.ts#ticks"]), counted, "parked: its script does not run");
        s.input({k: "resume", name: BOT});
        for (let i = 0; i < 10 && !inWorld(b); i++) await s.step();
        assert.equal(b.parked, null);
        assert.equal(Number(b.state["script.ts#ticks"]), counted + 1, "its variables as they were");
        await s.step();
        assert.equal(Number(b.state["script.ts#ticks"]), counted + 2);
        return JSON.stringify({log: b.log.map((l) => [l.tick, l.text]), ticks: b.state["script.ts#ticks"]});
    } finally {
        s.close();
    }
}

void worldTest(
    "a bot the world logs out for standing still is parked, and run again logs in and counts on, the same each run",
    async () => {
        const first = await idledAndRunAgain();
        assert.equal(await idledAndRunAgain(), first, "the same seed and inputs, the same run");
    },
);
