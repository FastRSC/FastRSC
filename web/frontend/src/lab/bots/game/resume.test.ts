// A stopped script is paused: resumed, it runs on from the world as it is, its variables kept; a bot the world logged
// out stays stopped.
import assert from "node:assert/strict";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, oneFile} from "./session.ts";

/** Counts its ticks, and stops while it has no coins. */
const COUNTER = `let ticks = 0;
export function onTick(): Action {
    ticks += 1;
    if (bot.count(ItemId.COINS) == 0) return bot.stop("No coins");
    return idle();
}
`;

const COINS = 10;

void worldTest("a stopped script resumes on its kept variables, and stops again on the same cause", async () => {
    const s = await LabSession.start(nodeWorldSource("radium"), {seed: "5", ...oneFile(COUNTER)});
    for (let i = 0; i < 3 && s.bot.stopped === null; i++) await s.step();
    assert.equal(s.bot.stopped, "No coins");
    const script = s.script;
    assert.ok(script);
    const counted = script.state["script.ts#ticks"];
    assert.equal(typeof counted, "number");

    // Still no coins: resumed, it runs at once and stops again, a tick counted.
    s.input({k: "resume"});
    await s.step();
    assert.equal(s.bot.stopped, "No coins", "the same cause, the same stop");
    assert.equal(script.state["script.ts#ticks"], (counted as number) + 1);

    // Coins given: resumed, it runs on, counting from where it was.
    s.input({k: "character", n: 1, edit: {kind: "spawn", to: "inventory", item: COINS, noted: false, amount: 5}});
    s.input({k: "resume"});
    await s.step();
    await s.step();
    assert.equal(s.bot.stopped, null);
    assert.equal(script.state["script.ts#ticks"], (counted as number) + 3);
    assert.ok(
        s.bot.log.some((l) => l.text === "Resumed"),
        "the log says it resumed",
    );
    assert.deepEqual(
        s.log.filter((l) => l.input.k === "resume").length,
        2,
        "each resume an input of the run, for its replay",
    );
});

/** Logs out. */
const LEAVER = `export function onTick(): Action {
    return bot.logout();
}
`;

void worldTest("a bot the world logged out stays stopped", async () => {
    const s = await LabSession.start(nodeWorldSource("radium"), {seed: "5", ...oneFile(LEAVER)});
    for (let i = 0; i < 20 && s.bot.stopped === null; i++) await s.step();
    assert.equal(s.bot.stopped, "the world logged it out");
    assert.equal(s.resumable(), false);
    s.input({k: "resume"});
    await s.step();
    assert.equal(s.bot.stopped, "the world logged it out");
});
