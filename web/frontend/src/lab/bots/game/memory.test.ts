// The bots' memory in the lab: what a run changed, kept as the page keeps it (memory.ts), is there for the next run a
// Reset starts, from its top level on; a Clear is an input of the run; a request of bot.userMemory is answered a tick
// after it is sent.
import assert from "node:assert/strict";
import {keepMemory, keptMemory, type Kept} from "../memory.ts";
import type {MemoryPart} from "./engine.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LAB_BOT} from "./protocol.ts";
import {LabSession, oneFile} from "./session.ts";

/** Counts its runs in bot.memory, and its ticks in the world's and, by request, the user's. */
const COUNTER = `let runs = (bot.memory.runs ?? 0) + 1;
function keep(): number {
    bot.memory.runs = runs;
    return 0;
}
let set = keep();
let asked: MemoryRequest<number> | undefined = undefined;
let answers: string[] = [];
export function onTick(): Action {
    bot.worldMemory.ticks = (bot.worldMemory.ticks ?? 0) + 1;
    if (asked !== undefined) answers.push(\`\${asked.done}:\${asked.value}\`);
    asked = bot.userMemory.getAndIncrement("ticks");
    return idle();
}
`;

/** A browser's storage, in memory. */
function storage(): Kept & {items: Map<string, string>} {
    const items = new Map<string, string>();
    return {items, getItem: (k) => items.get(k) ?? null, setItem: (k, v) => void items.set(k, v)};
}

/** A run of COUNTER from the memory `kept` holds, `ticks` ticks of it, its changes kept there after. */
async function run(kept: Kept, ticks: number): Promise<LabSession> {
    const s = await start(COUNTER, keptMemory(kept, [LAB_BOT], "radium"));
    for (let i = 0; i < ticks; i++) await s.step();
    keepMemory(kept, s.engine.memoryChanged(), "radium");
    return s;
}

/** A run of `source`, its one bot the lab's, from `memory`. */
function start(source: string, memory: MemoryPart[]): Promise<LabSession> {
    return LabSession.start(nodeWorldSource("radium"), {
        seed: "5",
        ...oneFile(source),
        bots: [{name: LAB_BOT, entry: "script.ts"}],
        memory,
    });
}

const value = (s: LabSession, name: string) => s.bot(LAB_BOT)?.state[`script.ts#${name}`];

void worldTest("memory a run kept is there from the top level of the next a Reset starts", async () => {
    const kept = storage();
    const first = await run(kept, 3);
    assert.equal(value(first, "runs"), "1");
    first.close();
    assert.deepEqual([...kept.items.keys()].sort(), [
        "fastrsc.lab.memory.bot.Labbot",
        "fastrsc.lab.memory.user",
        "fastrsc.lab.memory.world.radium",
    ]);
    const second = await run(kept, 2);
    assert.equal(value(second, "runs"), "2");
    assert.deepEqual(second.engine.memoryShown("bot", LAB_BOT), [["runs", "2"]]);
    assert.deepEqual(second.engine.memoryShown("world", ""), [["ticks", "5"]]);
    second.close();
});

void worldTest("a request of bot.userMemory is answered the tick after it is sent", async () => {
    const s = await run(storage(), 4);
    assert.equal(value(s, "answers"), "true:0,true:1,true:2");
    s.close();
});

void worldTest("a Clear empties a part of memory, at a tick boundary, for the page to keep", async () => {
    const kept = storage();
    const s = await run(kept, 2);
    s.input({k: "forget", name: LAB_BOT, kind: "world"});
    s.input({k: "forget", name: LAB_BOT, kind: "bot"});
    await s.applyInputs();
    assert.deepEqual(s.engine.memoryShown("world", ""), []);
    assert.deepEqual(s.engine.memoryShown("bot", LAB_BOT), []);
    const parts: MemoryPart[] = s.engine.memoryChanged();
    assert.deepEqual(parts.map((p) => p.kind).sort(), ["bot", "world"]);
    keepMemory(kept, parts, "radium");
    s.close();
    const again = await run(kept, 1);
    assert.equal(value(again, "runs"), "1");
    again.close();
});

/** Writes each tick into bot.memory and the world's, and faults at its second tick after its writes. */
const FAULTS = `let n = 0;
export function onTick(): Action {
    n += 1;
    bot.memory[\`t\${n}\`] = n;
    bot.worldMemory.n = n;
    const u = (n == 2 ? undefined : {q: 1}) as unknown as {q: number};
    return u.q > 0 ? idle() : idle();
}
`;

void worldTest(
    "a tick that faults leaves every memory as it was before it, and keeps none of its changes",
    async () => {
        const kept = storage();
        const s = await start(FAULTS, keptMemory(kept, [LAB_BOT], "radium"));
        for (let i = 0; i < 3; i++) await s.step();
        assert.deepEqual(s.engine.memoryShown("bot", LAB_BOT), [["t1", "1"]]);
        assert.deepEqual(s.engine.memoryShown("world", ""), [["n", "1"]]);
        keepMemory(kept, s.engine.memoryChanged(), "radium");
        s.close();
        const t = await start(COUNTER, keptMemory(kept, [LAB_BOT], "radium"));
        await t.step();
        assert.deepEqual(t.engine.memoryShown("bot", LAB_BOT), [
            ["t1", "1"],
            ["runs", "1"],
        ]);
        t.close();
    },
);
