// Scenery looked up by its tile and kept: in view what the bot sees there, out of view what the map places there; the
// skip gate wakes a script for it only where the answer changes.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import type {GateRead} from "../lang/trace.ts";
import type {Files} from "../lang/modules.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {type LabBot, LabSession} from "./session.ts";

/** Whether a bot on (bx, by) sees the scenery whose own tile is (x, y): the 5 by 5 cells of 8 tiles round its own. */
const inView = (bx: number, by: number, x: number, y: number) =>
    Math.abs((x >> 3) - (bx >> 3)) <= 2 && Math.abs((y >> 3) - (by >> 3)) <= 2;

/** The reads of `b`'s latest run of a scenery's fact `name`. */
const factOf = (b: LabBot, name: string): GateRead[] =>
    (b.wake?.then?.reads ?? []).filter((r) => r.k === "fact" && r.of?.kind === "scenery" && r.name === name);

/** The ticks of `b`'s that ran for a read of what stands in a scenery's place, or of `bot.sceneryAt`. */
const wokeByScenery = (b: LabBot) =>
    b.evals.filter((e) =>
        e.woke?.some((w) => ["scenery.def", "scenery.x", "scenery.y", "bot.sceneryAt"].includes(w.label)),
    );

async function run(files: Files, bots: string[]): Promise<LabSession> {
    return LabSession.start(nodeWorldSource("radium"), {
        seed: "5",
        files,
        bots: bots.map((name) => ({name, entry: `${name}.ts`})),
    });
}

const RANGE = {x: 87, y: 685};
/** From Al Kharid's fishing spots, out of view of the kitchen's range, to beside it, the range looked up once. */
const COOK = `import {walkTo} from "@fastrsc/library";
export const scriptConfig: ScriptConfig = {lab: {start: {x: 88, y: 712}}};
const range = bot.sceneryAt(${String(RANGE.x)}, ${String(RANGE.y)}, SceneryId.RANGE);
export function onTick(): Action {
    if (!range || range.def != SceneryId.RANGE) return idle();
    return range.distance > 1 ? walkTo(87, 684) : idle();
}
`;

void worldTest(
    "a range kept from the top level is the map's out of view and the bot's in it, and wakes no run",
    async () => {
        const s = await run(new Map([["Cook.ts", COOK]]), ["Cook"]);
        const b = s.bot("Cook") ?? assert.fail("the bot");
        let outside = 0;
        let inside = 0;
        let ran = 0;
        let last = -1;
        for (let i = 0; i < 120 && b.report?.at.join() !== "87,684"; i++) {
            await s.step();
            const [x, y] = b.report?.at ?? [0, 0];
            const e = b.evals.at(-1);
            if (!e || e.tick === last || e.why === null) continue;
            last = e.tick;
            ran++;
            const def = factOf(b, "def");
            assert.equal(def.length, 1, `tick ${String(e.tick)}: the range's def read: ${JSON.stringify(b.wake)}`);
            if (inView(x, y, RANGE.x, RANGE.y)) inside++;
            else outside++;
            assert.ok(
                !(b.wake?.then?.reads ?? []).some((r) => r.name === "sceneryAt"),
                "the run reads its kept range, never looks it up again",
            );
        }
        assert.equal(b.stopped, null);
        assert.deepEqual(b.report?.at, [87, 684], "beside the range");
        assert.ok(outside > 0 && inside > 0, `runs out of view ${String(outside)}, in view ${String(inside)}`);
        assert.deepEqual(wokeByScenery(b), [], "the range in view as the map has it: no run for it");
        const near = b.evals.filter((e) => e.woke?.some((w) => w.label === "scenery.distance"));
        assert.equal(near.length, 1, "its distance compared with 1, as it arrives alone");
        assert.ok(ran < 20, `${String(ran)} runs over the walk`);
        s.close();
    },
);

const TREE = {x: 138, y: 621};
/** Fells the leafy tree north-east of Lumbridge, its id kept. */
const FELLER = `export const scriptConfig: ScriptConfig = {
    lab: {
        start: {x: 114, y: 632},
        stats: {Woodcut: 99, Attack: 40},
        inventory: [{item: ItemId.RUNE_AXE, amount: 1, worn: true}],
    },
};
let id = -1;
export function onTick(): Action {
    const t = bot.sceneryAt(${String(TREE.x)}, ${String(TREE.y)});
    id = t ? t.def.id : -2;
    return t && t.def == SceneryId.LEAFY_TREE ? bot.interact(t, "Chop") : idle();
}
`;
/** Out of view of the tree, the tree looked up once: walked to while it is a leafy tree, stood still at once not. */
const WATCHER = `import {walkTo} from "@fastrsc/library";
export const scriptConfig: ScriptConfig = {lab: {start: {x: 114, y: 632}}};
const tree = bot.sceneryAt(${String(TREE.x)}, ${String(TREE.y)});
export function onTick(): Action {
    if (!tree) return idle();
    return tree.def == SceneryId.LEAFY_TREE ? walkTo(tree.x, tree.y + 1) : idle();
}
`;

void worldTest(
    "a tree felled out of view is the map's tree; in view it is the stump, which wakes the script",
    async () => {
        const s = await run(
            new Map([
                ["Feller.ts", FELLER],
                ["Watcher.ts", WATCHER],
            ]),
            ["Feller"],
        );
        const feller = s.bot("Feller") ?? assert.fail("the feller");
        const leafy = "1";
        for (let i = 0; i < 150 && !/^\d+$/u.test(feller.state["Feller.ts#id"] ?? "-1"); i++) await s.step();
        for (let i = 0; i < 150 && [leafy, "-1"].includes(feller.state["Feller.ts#id"] ?? "-1"); i++) await s.step();
        const stump = feller.state["Feller.ts#id"];
        assert.ok(stump !== leafy && Number(stump) >= 0, `the tree felled: ${stump}`);

        assert.equal(s.input({k: "add", bot: {name: "Watcher", entry: "Watcher.ts"}}), null);
        let w: LabBot | null = null;
        let fromAfar = false;
        let woke = false;
        let last = -1;
        for (let i = 0; i < 60 && !woke; i++) {
            await s.step();
            w ??= s.bot("Watcher");
            if (!w?.report || feller.state["Feller.ts#id"] !== stump) continue;
            const [x, y] = w.report.at;
            const e = w.evals.at(-1);
            if (!e || e.tick === last || e.why === null) continue;
            last = e.tick;
            assert.equal(factOf(w, "def").length, 1, "the tree's def read");
            const sent: string[] = (w.run?.sent ?? []).map((p) => p.packet.k);
            if (!inView(x, y, TREE.x, TREE.y)) {
                assert.ok(!sent.includes("idle"), `out of view, the tree the map places, walked to: ${sent.join()}`);
                fromAfar = true;
                assert.deepEqual(wokeByScenery(w), [], "the stump unseen wakes nothing");
            } else if (fromAfar) {
                assert.deepEqual(sent, ["idle"], "in view, the stump");
                assert.ok(
                    e.woke?.some((k) => k.label === "scenery.def"),
                    `woken by the tree's change: ${JSON.stringify(e.woke)}`,
                );
                woke = true;
            }
        }
        assert.ok(fromAfar, "answered from afar");
        assert.ok(woke, "woken as it came into view of the stump");
        s.close();
    },
);

/** fishcook.ts with its pack full at the fishing spots, out of view of the range it keeps. */
const FULL = readFileSync(new URL("../scripts/fishcook.ts", import.meta.url), "utf8")
    .replace("start: {x: 89, y: 696}", "start: {x: 88, y: 712}")
    .replace("{item: ItemId.RAW_SHRIMP, amount: 26}", "{item: ItemId.RAW_SHRIMP, amount: 29}");

void worldTest(
    "fishcook uses its raw fish on the range from the fishing spots: walked there, cooked, no run for the range",
    async () => {
        assert.notEqual(FULL, readFileSync(new URL("../scripts/fishcook.ts", import.meta.url), "utf8"));
        const s = await run(new Map([["Fishcook.ts", FULL]]), ["Fishcook"]);
        const b = s.bot("Fishcook") ?? assert.fail("the bot");
        const cooked = () => b.log.filter((l) => l.server && /nicely cooked|accidentally burn/u.test(l.text)).length;
        for (let i = 0; i < 150 && cooked() === 0; i++) await s.step();
        assert.equal(b.stopped, null);
        assert.ok(cooked() > 0, "cooked on the range");
        assert.deepEqual(wokeByScenery(b), [], "the range kept: no run for it on the way");
        s.close();
    },
);
