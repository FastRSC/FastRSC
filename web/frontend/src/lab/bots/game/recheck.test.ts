// The skip gate asks again what a changed input answers (runner.rs `Shard::run`, run.rs `Machine::recheck`): a tick
// whose answers are the same stays skipped, one whose answer changed runs; and what each bot is charged is its own,
// the same for the same seed, whichever bot asked a shared answer first (engine shared.rs).
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import type {Files} from "../lang/modules.ts";
import type {TickUse} from "./cpu.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {type BotSpec, type LabBot, LabSession} from "./session.ts";
import type {Eval} from "./wake.ts";

const SCRIPTS = new URL("../scripts/", import.meta.url);
const source = (file: string) => readFileSync(new URL(file, SCRIPTS), "utf8");
const files = (...names: string[]): Files => new Map(names.map((n) => [n, source(n)]));

/** Each tick of `bots`' in `s` for `ticks` ticks: its eval and its use, by bot. */
async function ticks(s: LabSession, bots: string[], n: number): Promise<Map<string, {evals: Eval[]; uses: TickUse[]}>> {
    const out = new Map(bots.map((b) => [b, {evals: [] as Eval[], uses: [] as TickUse[]}]));
    const of = (name: string): LabBot => s.bot(name) ?? assert.fail(name);
    for (let t = 0; t < n; t++) {
        await s.step();
        for (const name of bots) {
            const b = of(name);
            const kept = out.get(name) ?? assert.fail(name);
            const e = b.evals.at(-1);
            const u = b.uses.at(-1);
            if (e !== undefined && u !== undefined && e.tick !== kept.evals.at(-1)?.tick) {
                kept.evals.push(e);
                kept.uses.push(u);
            }
        }
    }
    return out;
}

const woke = (evals: Eval[], label: string) => evals.filter((e) => e.woke?.some((w) => w.label === label)).length;

void worldTest("the stall thief at the stall stays skipped while the watchers move and see as they did", async (t) => {
    const s = await LabSession.start(nodeWorldSource("radium"), {
        seed: "1",
        files: files("stallthief.ts"),
        bots: [{name: "Labthief", entry: "stallthief.ts"}],
    });
    const got = (await ticks(s, ["Labthief"], 600)).get("Labthief") ?? assert.fail("ticks");
    s.close();
    const same = got.evals.filter((e) => e.same).length;
    const skipped = got.evals.filter((e) => e.why === null && !e.out).length;
    t.diagnostic(`${String(skipped)} of ${String(got.evals.length)} ticks skipped, ${String(same)} asked again`);
    assert.ok(same > 20, `skipped with its watchers' moves asked again: ${String(same)}`);
    // A tick skipped that asked again was charged what it asked.
    for (const [i, e] of got.evals.entries()) if (e.same) assert.ok(got.uses[i].host > 0, `tick ${String(e.tick)}`);
    assert.equal(woke(got.evals, "bot.idleLogoutAt"), 0, "the words it hears are no deadline of its");
});

void worldTest("the woodcutter is not woken by its idle deadline while it chops", async () => {
    const s = await LabSession.start(nodeWorldSource("radium"), {
        seed: "1",
        files: files("woodcutter.ts"),
        bots: [{name: "Labwood", entry: "woodcutter.ts"}],
    });
    const b = s.bot("Labwood") ?? assert.fail("the bot");
    let reads = 0;
    const evals: Eval[] = [];
    for (let t = 0; t < 500; t++) {
        await s.step();
        if (b.gate?.reads.some((r) => r.name === "idleLogoutAt")) reads++;
        const e = b.evals.at(-1);
        if (e !== undefined && e.tick !== evals.at(-1)?.tick) evals.push(e);
    }
    const chopped = b.log.filter((l) => l.server && l.text.includes("You get some wood")).length;
    s.close();
    assert.ok(chopped > 0, "it chops");
    assert.ok(reads > 0, "its run reads bot.idleLogoutAt");
    assert.equal(woke(evals, "bot.idleLogoutAt"), 0);
});

void worldTest(
    "the woodcutter walking to its willow asks the nearest willow again only as willows come into view",
    async () => {
        const s = await LabSession.start(nodeWorldSource("radium"), {
            seed: "1",
            files: files("woodcutter.ts"),
            bots: [{name: "Labwood", entry: "woodcutter.ts"}],
        });
        const b = s.bot("Labwood") ?? assert.fail("the bot");
        // Its walk from the bank to the willow, a step a tick along whichever shortest walk its click took, and the first
        // chop: each step the willow a step nearer, which stands without a search but where the willows in the live chunks
        // change (engine host.rs `Host::stands`).
        let steps = 0;
        let asked = 0;
        let last = -1;
        let at = "";
        for (let t = 0; t < 80 && !b.log.some((l) => l.server && l.text.includes("You get some wood")); t++) {
            await s.step();
            const e = b.evals.at(-1);
            const r = b.report;
            if (e === undefined || r === null || e.tick === last) continue;
            last = e.tick;
            const now = String(r.at);
            if (now !== at && at !== "") steps++;
            at = now;
            const reads = b.wake?.checked?.reads ?? [];
            if (e.same && b.wake?.same?.some((i) => reads[i].name === "nearestScenery")) asked++;
        }
        s.close();
        assert.ok(
            b.log.some((l) => l.server && l.text.includes("You get some wood")),
            "it chops",
        );
        assert.ok(steps > 10, `it walked ${String(steps)} steps`);
        assert.ok(asked <= 3, `asked again ${String(asked)} times in ${String(steps)} steps`);
    },
);

/** A script that asks bot.seenBy of tiles by the bakers stall, the bakers and the guards its watchers. */
const SEEN = `export const scriptConfig: ScriptConfig = {lab: {start: {x: 545, y: 602}}};
export function onTick(): Action {
    const seen = bot.seenBy([[543, 598], [546, 598], [545, 601], [544, 602]], [
        {npcIds: NpcId.BAKER, range: 7},
        {npcIds: NpcId.GUARD_ARDOUGNE, range: 4},
    ]);
    return seen[0] ? idle() : idle();
}
`;

void worldTest("two bots asking the same bot.seenBy are charged the same, whichever asks first", async () => {
    const bots: BotSpec[] = [
        {name: "Labsee", entry: "script.ts"},
        {name: "Labsaw", entry: "script.ts"},
    ];
    const s = await LabSession.start(nodeWorldSource("radium"), {
        seed: "1",
        files: new Map([["script.ts", SEEN]]),
        bots,
    });
    const got = await ticks(
        s,
        bots.map((b) => b.name),
        300,
    );
    s.close();
    const [a, b] = bots.map((x) => got.get(x.name) ?? assert.fail(x.name));
    const charged = (x: typeof a) => x.uses.map((u) => [u.tick, u.interpreter, u.host]);
    assert.ok(a.evals.filter((e) => e.why !== null).length > 5, "it ran");
    assert.deepEqual(charged(a), charged(b));
    assert.deepEqual(
        a.evals.map((e) => [e.tick, e.why, e.same ?? false]),
        b.evals.map((e) => [e.tick, e.why, e.same ?? false]),
    );
});

void worldTest("the gate charges the same for the same seed: its runs and its asking again", async () => {
    const run = async () => {
        const s = await LabSession.start(nodeWorldSource("radium"), {
            seed: "7",
            files: files("stallthief.ts"),
            bots: [{name: "Labthief", entry: "stallthief.ts"}],
        });
        const got = (await ticks(s, ["Labthief"], 300)).get("Labthief") ?? assert.fail("ticks");
        s.close();
        return {
            evals: got.evals.map((e) => [e.tick, e.why, e.same ?? false]),
            uses: got.uses.map((u) => [u.tick, u.interpreter, u.host, u.plan, u.saved]),
        };
    };
    const first = await run();
    assert.ok(
        first.evals.some((e) => e[2] === true),
        "it asked again",
    );
    assert.deepEqual(await run(), first);
});
