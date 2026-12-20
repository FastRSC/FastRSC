// The bots' memory in the lab: what a run changed, kept as the page keeps it (memory.ts), is there for the next run a
// Reset starts, from its top level on; a Clear is an input of the run; a request of memory.user is answered a tick
// after it is sent.
import assert from "node:assert/strict";
import {memoryChanged, memoryShown, type MemoryPart} from "../lang/machine.ts";
import {keepMemory, keptMemory, type Kept} from "../memory.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LAB_BOT} from "./protocol.ts";
import {LabSession, oneFile} from "./session.ts";

/** Counts its runs in bot.memory, and its ticks in the world's and, by request, the user's. */
const COUNTER = `let runs = (bot.memory.get<number>("runs") ?? 0) + 1;
let set = bot.memory.set("runs", runs);
let asked: MemoryRequest<number> | undefined = undefined;
let answers: string[] = [];
export function onTick(): Action {
    memory.world.getAndIncrement("ticks");
    if (asked !== undefined) answers.push(\`\${asked.done}:\${asked.value}\`);
    asked = memory.user.getAndIncrement("ticks");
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
    const memory = keptMemory(kept, LAB_BOT, "radium");
    const s = await LabSession.start(nodeWorldSource("radium"), {seed: "5", ...oneFile(COUNTER), memory});
    for (let i = 0; i < ticks; i++) await s.step();
    keepMemory(kept, memoryChanged(), "radium");
    return s;
}

const value = (s: LabSession, name: string) => s.script?.state[`script.ts#${name}`];

void worldTest("memory a run kept is there from the top level of the next a Reset starts", async () => {
    const kept = storage();
    const first = await run(kept, 3);
    assert.equal(value(first, "runs"), 1);
    assert.deepEqual([...kept.items.keys()].sort(), [
        "fastrsc.lab.memory.bot.Labbot",
        "fastrsc.lab.memory.user",
        "fastrsc.lab.memory.world.radium",
    ]);
    const second = await run(kept, 2);
    assert.equal(value(second, "runs"), 2);
    assert.deepEqual(memoryShown("bot", LAB_BOT), [["runs", "2"]]);
    assert.deepEqual(memoryShown("world", ""), [["ticks", "5"]]);
});

void worldTest("a request of memory.user is answered the tick after it is sent", async () => {
    const s = await run(storage(), 4);
    assert.deepEqual(value(s, "answers"), ["true:0", "true:1", "true:2"]);
});

void worldTest("a Clear empties a part of memory, at a tick boundary, for the page to keep", async () => {
    const kept = storage();
    const s = await run(kept, 2);
    s.input({k: "forget", kind: "world"});
    s.input({k: "forget", kind: "bot"});
    await s.applyInputs();
    assert.deepEqual(memoryShown("world", ""), []);
    assert.deepEqual(memoryShown("bot", LAB_BOT), []);
    assert.deepEqual(
        s.log.map((l) => l.input.k),
        ["forget", "forget"],
        "each an input of the run, for its replay",
    );
    const parts: MemoryPart[] = memoryChanged();
    assert.deepEqual(parts.map((p) => p.kind).sort(), ["bot", "world"]);
    keepMemory(kept, parts, "radium");
    const again = await run(kept, 1);
    assert.equal(value(again, "runs"), 1);
});

void worldTest("a replay starts from the memory its run started from", async () => {
    const kept = storage();
    await run(kept, 2);
    const memory = keptMemory(kept, LAB_BOT, "radium");
    const a = await LabSession.start(nodeWorldSource("radium"), {seed: "5", ...oneFile(COUNTER), memory});
    for (let i = 0; i < 3; i++) await a.step();
    const shownA = memoryShown("world", "");
    const b = await LabSession.replay(nodeWorldSource("radium"), a.origin, a.log, Infinity, a.tick);
    assert.deepEqual(memoryShown("world", ""), shownA);
    assert.equal(value(b, "runs"), 2);
});
