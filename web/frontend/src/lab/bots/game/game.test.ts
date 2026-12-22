// Every template, each its own bot at its place, in one real world of each realm: each does its job within its ticks;
// what a script does on the realm it was not written for; and a run's bots, added and removed as it runs.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import type {TestContext} from "node:test";
import {item, itemId, named, scenery} from "../gamedata/index.ts";
import {REALMS, type Realm} from "../lang/api.ts";
import {compileModules, type Files} from "../lang/modules.ts";
import type {TickResult} from "../lang/value.ts";
import {engineGap, nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {type BotSpec, type Input, type LabBot, LabSession, MAX_BOTS} from "./session.ts";
import {StartRefused, startOf} from "./start.ts";

const SCRIPTS = new URL("../scripts/", import.meta.url);
const source = (file: string) => readFileSync(new URL(file, SCRIPTS), "utf8");

const heard = (b: LabBot, text: string) => b.log.filter((l) => l.server && l.text.includes(text)).length;
const holding = (b: LabBot, name: string) =>
    (b.report?.inventory ?? []).filter(([id]) => item(id).name === name).reduce((n, [, amount]) => n + amount, 0);
/** A variable of `b`'s script's entry, as its templates show it. */
const variable = (b: LabBot, name: string) => b.state[`${b.entry}#${name}`];

/** Where a template's bot starts on `realm`: its scriptConfig's start. */
function startTile(file: string, realm: Realm): [number, number] {
    const r = compileModules(new Map([[file, source(file)]]), file);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    const {x, y} = startOf(r.program.config, realm).setup;
    return [x, y];
}

interface Job {
    file: string;
    /** What it is to have done. */
    what: string;
    done: (b: LabBot) => boolean;
    /** Ticks it is given. */
    within: number;
}

const JOBS: Job[] = [
    {
        file: "woodcutter.ts",
        what: "cuts 3 willow logs",
        done: (b) => heard(b, "You get some wood") >= 3,
        within: 300,
    },
    {
        file: "powerchopper.ts",
        what: "cuts 3 willow logs, holding no more than 3",
        done: (b) => heard(b, "You get some wood") >= 3 && holding(b, "Willow Logs") <= 3,
        within: 300,
    },
    {
        file: "miner.ts",
        what: "fills its pack with iron ore and banks it",
        done: (b) => variable(b, "trips") === "1" && variable(b, "banking") === "false",
        within: 600,
    },
    {
        file: "oreminer.ts",
        what: "takes food from the bank and mines 3 ore",
        done: (b) => holding(b, "Lobster") === 5 && heard(b, "You manage to obtain some") >= 3,
        within: 400,
    },
    {
        file: "fighter.ts",
        what: "kills goblins and buries 3 of their bones",
        done: (b) => heard(b, "You bury the bones") >= 3,
        within: 300,
    },
    {
        file: "shopper.ts",
        what: "buys bronze axes at Obli's till it owns 3",
        done: (b) => b.stopped === "Owns 3",
        within: 300,
    },
    {
        file: "lootrun.ts",
        what: "picks up the coins about its spot and stops",
        done: (b) => b.stopped === "Nothing left" && holding(b, "Coins") > 1,
        within: 100,
    },
    {
        file: "fisher.ts",
        what: "nets 3 fish",
        done: (b) => heard(b, "You catch some") >= 3,
        within: 300,
    },
    {
        file: "fishcook.ts",
        what: "fills its pack and cooks 5 fish on the range",
        // Each fish cooked or burnt; where a world batches, one use cooks the pack, saying "You cook the" once.
        done: (b) => heard(b, "is now nicely cooked") + heard(b, "You accidentally burn") >= 5,
        within: 300,
    },
    {
        file: "stallthief.ts",
        what: "steals 3 cakes",
        done: (b) => heard(b, "You steal a cake") >= 3,
        within: 200,
    },
    {
        file: "harvest.ts",
        what: "shears a pack of wool and spins 10 balls at the wheel",
        done: (b) => heard(b, "You spin the sheeps wool") >= 10,
        within: 300,
    },
    {
        file: "processor.ts",
        what: "cuts its banked sapphires and stops",
        done: (b) => b.stopped === "Nothing left to cut" && heard(b, "You cut the sapphire") >= 10,
        within: 150,
    },
];

/** Every template, at its own path. */
const TEMPLATES: Files = new Map(JOBS.map((j) => [j.file, source(j.file)]));

/** A bot of each job, named for it: 12 characters at most. */
const botOf = (j: Job, i: number): BotSpec => ({
    name: `Lab${String(i)}${j.file.replace(".ts", "").slice(0, 12 - 3 - String(i).length)}`,
    entry: j.file,
});

/**
 * fishcook.ts's level 40 character is one Al Kharid's scorpions (level 21) still attack: whether one does on its way to
 * the net spots is the route's and the scorpion's wandering, and a bot attacked there fishes between fights for
 * hundreds of ticks. Here its combat levels are ones they leave be, set before its script's first tick.
 */
const fightersLeftBe = (name: string): Input[] =>
    [0, 1, 2, 3].map((skill, n) => ({
        k: "character",
        name,
        n: n + 1,
        edit: {kind: "stat", skill, current: 50, max: 50},
    }));

for (const realm of REALMS) {
    void worldTest(`each template does its job in the real world, on ${realm}`, (t) => jobs(realm, t));
}

async function jobs(realm: Realm, t: TestContext): Promise<void> {
    const doneAt = new Map<string, number>();
    const logs = new Map<string, string>();
    // A run has 8 bots at most: the jobs in runs of 8.
    for (let from = 0; from < JOBS.length; from += MAX_BOTS) {
        const part = JOBS.slice(from, from + MAX_BOTS);
        const bots = part.map((j, i) => botOf(j, from + i));
        const s = await LabSession.start(nodeWorldSource(realm), {seed: "1", files: TEMPLATES, bots});
        for (const [i, j] of part.entries())
            if (j.file === "fishcook.ts") for (const input of fightersLeftBe(bots[i].name)) s.input(input);
        const last = Math.max(...part.map((j) => j.within));
        for (let tick = 1; tick <= last && doneAt.size < from + part.length; tick++) {
            await s.step();
            for (const [i, j] of part.entries()) {
                const b = s.bot(bots[i].name) ?? assert.fail(bots[i].name);
                if (!doneAt.has(j.file) && j.done(b)) doneAt.set(j.file, tick);
            }
        }
        for (const spec of bots) {
            const b = s.bot(spec.name) ?? assert.fail(spec.name);
            logs.set(
                spec.entry,
                b.log
                    .slice(-8)
                    .map((l) => `${String(l.tick)} ${l.text}`)
                    .join("\n"),
            );
        }
        s.close();
    }
    for (const j of JOBS) {
        await t.test(`${j.file} ${j.what}`, engineGap(`${j.file} ${j.what}`), () => {
            const at = doneAt.get(j.file);
            const tail = logs.get(j.file) ?? "";
            assert.ok(at !== undefined && at <= j.within, `not within ${String(j.within)} ticks; last heard:\n${tail}`);
            t.diagnostic(`${j.file}: ${String(at)} ticks`);
        });
    }
}

for (const realm of REALMS) {
    void worldTest(
        `a gatherer told it stood still too long steps aside and is not logged out, on ${realm}`,
        async (t) => {
            // Kimchi's 10 minutes cut to 2, its rule kept: its chopper goes from tree to tree in less than 10. The
            // time-out after the warning is the same 139 ticks as the realm's, which its engine reads.
            const overrides = realm === "kimchi" ? {idle_timer: "120000"} : undefined;
            const s = await LabSession.start(nodeWorldSource(realm, false, overrides), {
                seed: "1",
                files: TEMPLATES,
                bots: [{name: "Labstill", entry: "powerchopper.ts"}],
            });
            const {tickMs, idleTimeOut, idleInFights} = s.world.traits;
            if (realm === "kimchi")
                assert.deepEqual(
                    {tickMs, idleTimeOut, idleInFights},
                    {tickMs: 430, idleTimeOut: 139, idleInFights: true},
                );
            const b = s.bot("Labstill") ?? assert.fail("the bot");
            let stepped = -1;
            const last = 2000;
            for (let tick = 1; tick <= last && (stepped < 0 || tick <= stepped + 150); tick++) {
                await s.step();
                if (stepped < 0 && b.run?.chain.some((c) => c.fn === "moveOn")) stepped = tick;
            }
            assert.ok(stepped > 0, "stepped aside");
            assert.equal(heard(b, "Please move to a new area"), 1, "warned once");
            assert.ok(b.report?.inWorld, "still logged in");
            const after = b.log.filter((l) => l.server && l.tick > stepped && l.text.includes("You get some wood"));
            assert.ok(after.length > 0, `still chopping after it stepped aside at ${String(stepped)}`);
            t.diagnostic(`stepped aside at tick ${String(stepped)}`);
            s.close();
        },
    );
}

/**
 * Checks bot.seenBy against npc.sees of the NPCs each of its options names, one option a tick, over tiles about the bot:
 * each it found otherwise named in `wrong`, and the tiles seen and not counted.
 */
const SEEN_BY = (realm: Realm) => {
    const [x, y] = startTile("stallthief.ts", realm);
    return `export const scriptConfig: ScriptConfig = {lab: {start: {x: ${String(x)}, y: ${String(y)}}}};
let wrong: string[] = [];
let seen = 0;
let unseen = 0;
let inView = 0;
let bakers = 0;
let n = 0;
let k = 0;
let checked = 0;

function among(npc: Npc, group: readonly Npc[]): boolean {
    for (const m of group) if (m.index == npc.index) return true;
    return false;
}

function sights(tiles: [number, number][], watchers: Npc[], range: number): boolean[] {
    const out: boolean[] = [];
    for (const t of tiles) {
        let s = false;
        for (const w of watchers) {
            const dx = w.x > t[0] ? w.x - t[0] : t[0] - w.x;
            const dy = w.y > t[1] ? w.y - t[1] : t[1] - w.y;
            const far = dx > dy ? dx : dy;
            if (!s && far <= range && w.sees(t[0], t[1])) s = true;
        }
        out.push(s);
    }
    return out;
}

/** bot.seenBy of the tiles with the options of the check \`n\`, written in place as its options are. */
function seenByAll(tiles: [number, number][], two: Npc[], last: Npc[]): readonly boolean[] {
    if (n == 0) return bot.seenBy(tiles, {});
    if (n == 1) return bot.seenBy(tiles, {npcIds: NpcId.BAKER});
    if (n == 2) return bot.seenBy(tiles, {npcs: two});
    if (n == 3) return bot.seenBy(tiles, {npcIds: [NpcId.BAKER], npcs: last, range: 6});
    if (n == 4) return bot.seenBy(tiles, {range: 3});
    return bot.seenBy(tiles, {npcIds: [], npcs: []});
}

/** The same of one tile. */
function seenByOne(x: number, y: number, two: Npc[], last: Npc[]): boolean {
    if (n == 0) return bot.seenBy(x, y, {});
    if (n == 1) return bot.seenBy(x, y, {npcIds: NpcId.BAKER});
    if (n == 2) return bot.seenBy(x, y, {npcs: two});
    if (n == 3) return bot.seenBy(x, y, {npcIds: [NpcId.BAKER], npcs: last, range: 6});
    if (n == 4) return bot.seenBy(x, y, {range: 3});
    return bot.seenBy(x, y, {npcIds: [], npcs: []});
}

function check(what: string, tiles: [number, number][], two: Npc[], last: Npc[], want: boolean[]): void {
    const got = seenByAll(tiles, two, last);
    let same = got.length == want.length;
    let i = 0;
    for (const t of tiles) {
        if (got[i] != want[i]) same = false;
        if (seenByOne(t[0], t[1], two, last) != want[i]) same = false;
        if (want[i]) seen += 1;
        else unseen += 1;
        i += 1;
    }
    if (!same) wrong.push(what);
}

export function onTick(): Action {
    if (checked >= 6) return idle();
    const npcs = bot.npcs();
    const baked = bot.npcs(NpcId.BAKER);
    inView = npcs.length;
    bakers = baked.length;
    const two: Npc[] = [];
    let last: Npc[] = [];
    for (const m of npcs) {
        if (two.length < 2) two.push(m);
        last = [m];
    }
    const names = ["any", "the baker", "two NPCs", "either", "within 3", "none"];
    // Five tiles of the 25 about the bot a tick, within a tick's work: column \`k\`.
    const tiles: [number, number][] = [];
    let dy = -8;
    while (dy <= 8) {
        tiles.push([bot.x - 8 + k * 4, bot.y + dy]);
        dy += 4;
    }
    const watchers: Npc[] = [];
    for (const m of npcs) {
        const byId = n == 1 || n == 3 ? among(m, baked) : false;
        const picked = n == 2 ? among(m, two) : n == 3 ? among(m, last) : false;
        if (n == 0 || n == 4 || byId || picked) watchers.push(m);
    }
    const range = n == 3 ? 6 : n == 4 ? 3 : 100000;
    check(names[n], tiles, two, last, sights(tiles, watchers, range));
    k += 1;
    if (k == 5) {
        k = 0;
        n += 1;
        checked += 1;
    }
    return idle();
}
`;
};

for (const realm of REALMS) {
    void worldTest(`bot.seenBy is npc.sees of the NPCs its options name, on ${realm}`, async () => {
        const s = await oneBot(realm, "Labseen", SEEN_BY(realm));
        const b = s.bot("Labseen") ?? assert.fail("the bot");
        for (let i = 0; i < 150 && variable(b, "checked") !== "6"; i++) await s.step();
        assert.equal(b.stopped, null);
        assert.equal(variable(b, "checked"), "6", "each option checked");
        assert.ok(Number(variable(b, "bakers")) > 0, "the baker in view");
        assert.ok(Number(variable(b, "inView")) >= 4, `NPCs in view: ${variable(b, "inView")}`);
        assert.equal(variable(b, "wrong"), "", "seenBy as sees says, each option and a tile at a time");
        assert.ok(Number(variable(b, "seen")) > 0 && Number(variable(b, "unseen")) > 0, "some tiles seen, some not");
        s.close();
    });
}

/**
 * A script that asks bot.seenBy of three tiles by the bakers stall, the bakers its watchers, and reads nothing else:
 * its answer is the bakers within `SEEN_RANGE` of the tiles, whatever else moves.
 */
const SEEN_TILES: [number, number][] = [
    [543, 598],
    [546, 598],
    [545, 601],
];
const SEEN_RANGE = 5;
const SEEN_WAKES = (realm: Realm) => {
    const [x, y] = startTile("stallthief.ts", realm);
    return `export const scriptConfig: ScriptConfig = {lab: {start: {x: ${String(x)}, y: ${String(y)}}}};
export function onTick(): Action {
    const seen = bot.seenBy(${JSON.stringify(SEEN_TILES)}, [{npcIds: NpcId.BAKER, range: ${String(SEEN_RANGE)}}]);
    return seen[0] ? idle() : idle();
}
`;
};

for (const realm of REALMS) {
    void worldTest(`bot.seenBy is asked again for the NPCs that may change its answer alone, on ${realm}`, async () => {
        const s = await oneBot(realm, "Labwake", SEEN_WAKES(realm));
        const b = s.bot("Labwake") ?? assert.fail("the bot");
        const bakers = new Set(named("npc", "Baker"));
        const xs = SEEN_TILES.map((t) => t[0]);
        const ys = SEEN_TILES.map((t) => t[1]);
        // The bakers in view within range of the tiles, and every NPC in view, each by index.
        const near = (n: [number, number, number, number, ...unknown[]]) =>
            bakers.has(n[1]) &&
            Math.max(Math.min(...xs) - n[2], n[2] - Math.max(...xs), Math.min(...ys) - n[3], n[3] - Math.max(...ys)) <=
                SEEN_RANGE;
        const shown = (only: boolean) =>
            JSON.stringify(
                (b.report?.view?.npcs ?? [])
                    .filter((n) => !only || near(n))
                    .map((n) => [n[0], n[1], n[2], n[3]])
                    .sort((p, q) => p[0] - q[0]),
            );
        let atRun: string | null = null;
        let lastAll = "";
        let asked = 0;
        let slept = 0;
        let last = -1;
        for (let tick = 0; tick < 400; tick++) {
            await s.step();
            const e = b.evals.at(-1);
            if (e === undefined || e.tick === last) continue;
            last = e.tick;
            const relevant = shown(true);
            const all = shown(false);
            if (atRun !== null) {
                const changed: boolean = relevant !== atRun;
                // A baker's step asks the question again: the script runs if its answer changed.
                assert.equal(
                    e.why !== null || e.same === true,
                    changed,
                    `tick ${String(e.tick)}: ${e.why ?? (e.same ? "asked again" : "skipped")}, ${atRun} to ${relevant}`,
                );
                if (changed) asked += 1;
                else if (all !== lastAll) slept += 1;
            }
            if (e.why !== null || e.same) atRun = relevant;
            lastAll = all;
        }
        assert.equal(b.stopped, null);
        assert.ok(asked > 5, `a baker's step asked it again ${String(asked)} times`);
        assert.ok(slept > 50, `another NPC's step asked it nothing, ${String(slept)} times`);
        s.close();
    });
}

/** `files` as a run of one bot named `name` starts them: its script's errors failing the test. */
function oneBot(realm: Realm, name: string, script: string): Promise<LabSession> {
    const files = new Map([["script.ts", script]]);
    const r = compileModules(files, "script.ts");
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return LabSession.start(nodeWorldSource(realm), {seed: "1", files, bots: [{name, entry: "script.ts"}]});
}

/** Ticks of `s`, each tick's run of `b` kept, until `until` holds or `ticks` have passed. */
async function ran(s: LabSession, b: LabBot, ticks: number, until: () => boolean = () => false): Promise<TickResult[]> {
    const runs: TickResult[] = [];
    for (let tick = 1; tick <= ticks && !until(); tick++) {
        const before = b.run;
        await s.step();
        if (b.run && b.run !== before) runs.push(b.run);
    }
    return runs;
}

const BAG = itemId("Sleeping Bag");
/** The runs that took the sleeping bag from the bank, or used one. */
const bagged = (runs: TickResult[]) =>
    runs.filter(
        (r) =>
            r.sent.some((x) => x.packet.k === "withdraw" && x.packet.item === BAG) ||
            (r.chain.some((c) => c.fn === "sleep") && r.sent.length > 0),
    );

void worldTest("on Radium the woodcutter packs a sleeping bag, sleeps in it when tired, and chops on", async (t) => {
    const s = await LabSession.start(nodeWorldSource("radium"), {
        seed: "1",
        files: TEMPLATES,
        bots: [{name: "Labsleeper", entry: "woodcutter.ts"}],
    });
    const b = s.bot("Labsleeper") ?? assert.fail("the bot");
    const runs = await ran(s, b, 3000);
    assert.ok(bagged(runs).length > 0, "took the bag and slept in it");
    const woke = runs.filter((r) => r.sent.some((x) => x.packet.k === "sleepWord"));
    assert.ok(woke.length > 0, "answered the sleep screen once rested");
    assert.equal(heard(b, "You are too tired"), 0, "never too tired");
    assert.equal(b.stopped, null);
    const wood = b.log.filter((l) => l.server && l.text.includes("You get some wood"));
    assert.ok(
        wood.some((l) => l.tick > 2600),
        `chopping at tick ${String(wood.at(-1)?.tick)}`,
    );
    t.diagnostic(`${String(woke.length)} sleeps; ${String(wood.length)} logs`);
    s.close();
});

void worldTest("on Kimchi the woodcutter neither packs nor uses a sleeping bag, banked though one is", async () => {
    const s = await LabSession.start(nodeWorldSource("kimchi"), {
        seed: "1",
        files: TEMPLATES,
        bots: [{name: "Labkimchi", entry: "woodcutter.ts"}],
    });
    // A pack all but full of logs, so that it banks soon, and a sleeping bag banked, which Kimchi's start has not.
    const edits: Input[] = [
        {
            k: "character",
            name: "Labkimchi",
            n: 1,
            edit: {kind: "spawn", to: "bank", item: BAG, noted: false, amount: 1},
        },
        ...Array.from({length: 26}, (_, i): Input => ({
            k: "character",
            name: "Labkimchi",
            n: i + 2,
            edit: {kind: "spawn", to: "inventory", item: itemId("Willow Logs"), noted: false, amount: 1},
        })),
    ];
    for (const e of edits) assert.equal(s.input(e), null);
    const b = s.bot("Labkimchi") ?? assert.fail("the bot");
    const banked = () => variable(b, "trips") === "1" && variable(b, "banking") === "false";
    const runs = await ran(s, b, 600, banked);
    assert.deepEqual(
        s.answers("Labkimchi").filter((a) => a.refused != null),
        [],
        "the bag banked and the logs packed",
    );
    assert.ok(banked(), `banked a pack: ${variable(b, "trips")} trips`);
    // Past the bank, where Radium's would take the bag, and back to the willows.
    runs.push(...(await ran(s, b, 60)));
    assert.deepEqual(bagged(runs), []);
    assert.equal(holding(b, "Sleeping Bag"), 0);
    assert.equal(b.stopped, null);
    s.close();
});

const KIMCHI_ONLY = `const crushers = bot.realm == "kimchi" ? bot.count(ItemId.BONECRUSHER) : 0;
export function onTick(): Action {
    if (bot.realm == "kimchi" && bot.count(ItemId.BONECRUSHER) > crushers) return done();
    return bot.x > 0 ? idle() : done();
}
`;

void worldTest(
    "a Kimchi-only def used on Radium stops the bot, naming it; behind bot.realm it is never used",
    async () => {
        const unchecked = KIMCHI_ONLY.replaceAll('bot.realm == "kimchi" && ', "");
        const alone = compileModules(new Map([["script.ts", unchecked]]), "script.ts");
        assert.ok(!alone.ok, "unchecked, a script of both realms does not compile");
        // Declared Kimchi's, it compiles; the lab would not run it on Radium.
        const declared = `export const scriptConfig = {realms: ["kimchi"]};\n${unchecked}`;
        const s = await LabSession.start(nodeWorldSource("radium"), {
            seed: "1",
            files: new Map([
                ["declared.ts", declared],
                ["checked.ts", KIMCHI_ONLY],
            ]),
            bots: [
                {name: "Labcrusher", entry: "declared.ts"},
                {name: "Labchecked", entry: "checked.ts"},
            ],
        });
        for (let i = 0; i < 5; i++) await s.step();
        assert.equal(s.bot("Labcrusher")?.stopped, "Error: Bonecrusher exists only on Kimchi; check bot.realm first.");
        assert.equal(s.bot("Labchecked")?.stopped, null);
        s.close();
    },
);

/** The placement's scenery about a tile of more than one tile, turned a quarter: id, x, y, as the world has it. */
function turnedAbout(x: number, y: number): [number, number, number][] {
    const tsv = readFileSync(new URL("../../../../target/lab-place/radium.tsv", import.meta.url), "utf8");
    return tsv.split("\n").flatMap((line) => {
        const [kind, ...cells] = line.split("\t");
        const [id, sx, sy, dir] = cells.map(Number);
        if (kind !== "scenery" || Math.max(Math.abs(sx - x), Math.abs(sy - y)) > 12) return [];
        const d = scenery(id, "radium");
        return d.width !== d.height && dir % 4 !== 0 ? [[id, sx, sy] as [number, number, number]] : [];
    });
}

/** Finds each of `turned` from its anchor and its far corner, and the walls at a wall's tile. */
const CORNERS = (turned: [number, number, number][]) => {
    const checks = turned.map(([id, x, y]) => {
        const d = scenery(id, "radium");
        // Turned, its width runs north to south: the far corner off its anchor.
        return `[${String(id)}, ${String(x)}, ${String(y)}, ${String(x + d.height - 1)}, ${String(y + d.width - 1)}]`;
    });
    return `export const scriptConfig: ScriptConfig = {lab: {start: {x: 501, y: 456}}};
const TURNED: number[][] = [${checks.join(", ")}];
let wrong: string[] = [];
let walls = -1;
let listed = -1;
let nothing = false;
export function onTick(): Action {
    wrong = [];
    for (const t of TURNED) {
        const at = bot.sceneryAt(t[1], t[2]);
        const far = bot.sceneryAt(t[3], t[4]);
        if (at === undefined || at.def.id != t[0] || far === undefined || far.def.id != t[0]) wrong.push(\`\${t[1]},\${t[2]}\`);
    }
    nothing = bot.sceneryAt(-1, -1) === undefined;
    const all = bot.walls();
    if (all.length > 0) {
        walls = bot.wallsAt(all[0].x, all[0].y).length;
        listed = 0;
        for (const w of all) if (w.x == all[0].x && w.y == all[0].y) listed += 1;
    }
    return idle();
}
`;
};

void worldTest(
    "bot.sceneryAt finds scenery from any tile it covers, turned as it stands; wallsAt lists the walls at its tile",
    async () => {
        const turned = turnedAbout(501, 456);
        assert.ok(turned.length > 0, "a turned scenery of more than one tile in view");
        const s = await oneBot("radium", "Labcorner", CORNERS(turned));
        const b = s.bot("Labcorner") ?? assert.fail("the bot");
        await s.step();
        await s.step();
        assert.equal(b.stopped, null);
        assert.equal(variable(b, "wrong"), "", "each found from its corners");
        assert.equal(variable(b, "nothing"), "true", "nothing there");
        assert.ok(Number(variable(b, "walls")) > 0, "a wall in view");
        assert.equal(variable(b, "walls"), variable(b, "listed"), "the walls at its tile, each listed");
        s.close();
    },
);

const STANDS = "export function onTick(): Action {\n    return idle();\n}\n";

void worldTest(
    "a run's bots start where their scripts say; one added as it runs joins, one removed leaves; 8 at most, each named once",
    async () => {
        const files: Files = new Map([...TEMPLATES, ["stands.ts", STANDS]]);
        const s = await LabSession.start(nodeWorldSource("radium"), {
            seed: "3",
            files,
            bots: [
                {name: "Cutter", entry: "woodcutter.ts"},
                {name: "Thief", entry: "stallthief.ts"},
            ],
        });
        assert.deepEqual(
            s.bots.map((b) => [b.name, b.report?.at]),
            [
                ["Cutter", startTile("woodcutter.ts", "radium")],
                ["Thief", startTile("stallthief.ts", "radium")],
            ],
            "each at its script's start, in the order given",
        );
        for (let i = 0; i < 5; i++) await s.step();

        // Added: logged in, its start made, then its script run.
        assert.equal(s.input({k: "add", bot: {name: "Fisher", entry: "fisher.ts"}}), null);
        await s.step();
        const fisher = s.bot("Fisher") ?? assert.fail("added");
        for (let i = 0; i < 20 && fisher.starting !== null; i++) await s.step();
        assert.equal(fisher.starting, null, "in the world");
        assert.deepEqual(fisher.report?.at, startTile("fisher.ts", "radium"), "at its script's start");
        assert.equal(fisher.run, null, "its script not run before its start is made");
        await s.step();
        assert.ok(fisher.run, "its script runs");

        // Removed: gone from the run, its character logged out.
        assert.equal(s.input({k: "remove", name: "Thief"}), null);
        await s.step();
        assert.deepEqual(
            s.bots.map((b) => b.name),
            ["Cutter", "Fisher"],
        );
        let gone = false;
        for (let i = 0; i < 30 && !gone; i++) {
            await s.step();
            gone = (await s.character("Thief")) === null;
        }
        assert.ok(gone, "the removed bot's character logged out");
        assert.ok(s.bot("Cutter")?.report?.inWorld && fisher.report.inWorld, "the others play on");

        // Each named once, whatever its case; 8 at most.
        assert.match(s.input({k: "add", bot: {name: "cutter", entry: "stands.ts"}}) ?? "", /named cutter already/);
        assert.match(s.input({k: "add", bot: {name: "Too long a name", entry: "stands.ts"}}) ?? "", /1 to 12/);
        for (let i = 0; i < MAX_BOTS - 2; i++)
            assert.equal(s.input({k: "add", bot: {name: `Stand${String(i)}`, entry: "stands.ts"}}), null);
        assert.equal(
            s.input({k: "add", bot: {name: "Ninth", entry: "stands.ts"}}),
            `A run has ${String(MAX_BOTS)} bots at most`,
        );
        await s.step();
        for (let i = 0; i < 20 && s.bots.some((b) => b.starting !== null); i++) await s.step();
        assert.equal(s.bots.length, MAX_BOTS);
        assert.ok(
            s.bots.every((b) => b.report?.inWorld),
            "all 8 in the world",
        );
        s.close();

        const many = Array.from({length: MAX_BOTS + 1}, (_, i) => ({name: `Stand${String(i)}`, entry: "stands.ts"}));
        await assert.rejects(LabSession.start(nodeWorldSource("radium"), {seed: "3", files, bots: many}), StartRefused);
        await assert.rejects(
            LabSession.start(nodeWorldSource("radium"), {
                seed: "3",
                files,
                bots: [
                    {name: "Twin", entry: "stands.ts"},
                    {name: "twin", entry: "stands.ts"},
                ],
            }),
            StartRefused,
        );
    },
);
