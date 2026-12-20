// Every template, each its own bot at its place, in one real world of each realm: each does its job within its ticks;
// and what a script does on the realm it was not written for.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {item, itemId, named, scenery} from "../gamedata/index.ts";
import {REALMS, type Realm} from "../lang/api.ts";
import {BUDGET, SIGHT_TEST, SIGHT_WALK, VIEW_CELL, VIEW_ITEM} from "../lang/costs.ts";
import {compileModules} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import type {Compiled} from "../lang/ir.ts";
import {start} from "../lang/machine.ts";
import {defValue, isDef, type Handle, type TickResult, type Value} from "../lang/value.ts";
import type {Ref} from "../world.ts";
import {clientView} from "./facts.ts";
import type {LabBot, LabWorld, Script} from "./lab.ts";
import {bootLabWorld, worldTest} from "./nodeWorld.ts";
import {startOf, type Start} from "./start.ts";

/** `src` compiled as a script alone. */
const alone = (src: string) => compileModules(new Map([["script.ts", src]]), "script.ts");

const SCRIPTS = new URL("../scripts/", import.meta.url);
const source = (file: string) => readFileSync(new URL(file, SCRIPTS), "utf8");

function compiled(src: string): Compiled {
    const r = alone(src);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return r.program;
}

const heard = (b: LabBot, text: string) => b.log.filter((l) => l.server && l.text.includes(text)).length;
/** Where a template's bot starts on `realm`: its scriptConfig's start. */
const placeOf = (file: string, realm: Realm): Start["setup"] => {
    const setup = startOf(compiled(source(file)).config, realm).setup;
    // fishcook.ts's level 40 character is one Al Kharid's scorpions (level 21) still attack: whether one does on its
    // way to the net spots is the route's and the scorpion's wandering, and a bot attacked there fishes between
    // fights for hundreds of ticks. Here its combat levels are ones they leave be.
    if (file !== "fishcook.ts") return setup;
    return {...setup, levels: {...setup.levels, 0: 50, 1: 50, 2: 50, 3: 50}};
};
const holding = (b: LabBot, name: string) =>
    (b.client.view?.client.inventory ?? []).filter((i) => item(i.id).name === name).reduce((n, i) => n + i.amount, 0);

interface Job {
    file: string;
    /** What it is to have done. */
    what: string;
    done: (b: LabBot, s: Script) => boolean;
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
        done: (_, s) => s.state["script.ts#trips"] === 1 && s.state["script.ts#banking"] === false,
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

/** `program` started for `b`, its defs its import's, on `b`'s realm. */
function scriptFor(b: LabBot, program: Compiled): Script {
    const host = hostOf(clientView(b.client, b.refs, b.followed), b.client.realm);
    return {program, ...start(program, host)};
}

/** Bots at `places` in `world`, logged in. */
async function joined(world: LabWorld, places: [string, Start["setup"]][]): Promise<LabBot[]> {
    const bots = places.map(([name, place]) => world.join({name, ...place}));
    // The world lets in a few logins a tick.
    for (let i = 0; i < 20 && bots.some((b) => b.client.view === null); i++) await world.tick();
    for (const b of bots) assert.ok(b.client.view, `${b.client.name} logged in`);
    return bots;
}

for (const realm of REALMS) {
    void worldTest(`each template does its job in the real world, on ${realm}`, (t) => jobs(realm, t));
}

async function jobs(realm: Realm, t: Parameters<Parameters<typeof worldTest>[1]>[0]): Promise<void> {
    const world = await bootLabWorld(realm);
    const bots = await joined(
        world,
        JOBS.map((j, i) => [`Lab${String(i)}${j.file.replace(".ts", "").slice(0, 7)}`, placeOf(j.file, realm)]),
    );
    const scripts = new Map<LabBot, Script>(bots.map((b, i) => [b, scriptFor(b, compiled(source(JOBS[i].file)))]));
    const doneAt = new Map<LabBot, number>();
    const last = Math.max(...JOBS.map((j) => j.within));
    for (let tick = 1; tick <= last && doneAt.size < bots.length; tick++) {
        await world.step(scripts);
        for (const [i, [b, s]] of [...scripts].entries()) {
            if (!doneAt.has(b) && JOBS[i].done(b, s)) doneAt.set(b, tick);
        }
    }
    for (const [i, j] of JOBS.entries()) {
        await t.test(`${j.file} ${j.what}`, () => {
            const b = bots[i];
            const at = doneAt.get(b);
            const tail = b.log
                .slice(-8)
                .map((l) => `${String(l.tick)} ${l.text}`)
                .join("\n");
            assert.ok(at !== undefined && at <= j.within, `not within ${String(j.within)} ticks; last heard:\n${tail}`);
            t.diagnostic(`${j.file}: ${String(at)} ticks`);
        });
    }
}

for (const realm of REALMS) {
    void worldTest(
        `a gatherer told it stood still too long steps aside and is not logged out, on ${realm}`,
        async (t) => {
            // Kimchi's 10 minutes cut to 2, its rule kept: its chopper goes from tree to tree in less than 10.
            const world = await bootLabWorld(realm, realm === "kimchi" ? {idle_timer: "120000"} : {});
            if (realm === "kimchi") {
                const {tickMs, idleTimeOut, idleInFights} = world.traits;
                assert.deepEqual(
                    {tickMs, idleTimeOut, idleInFights},
                    {tickMs: 430, idleTimeOut: 139, idleInFights: true},
                );
            }
            const [b] = await joined(world, [["Labstill", placeOf("powerchopper.ts", realm)]]);
            const scripts = new Map<LabBot, Script>([[b, scriptFor(b, compiled(source("powerchopper.ts")))]]);
            let stepped = -1;
            for (let tick = 1; tick <= 2000 && (stepped < 0 || tick <= stepped + 150); tick++) {
                await world.step(scripts);
                if (stepped < 0 && b.run?.chain.some((c) => c.fn === "moveOn")) stepped = tick;
            }
            assert.ok(stepped > 0, "stepped aside");
            assert.equal(heard(b, "Please move to a new area"), 1, "warned once");
            assert.ok(!world.world.closed(b.client.conn), "still logged in");
            const after = b.log.filter((l) => l.server && l.tick > stepped && l.text.includes("You get some wood"));
            assert.ok(after.length > 0, `still chopping after it stepped aside at ${String(stepped)}`);
            t.diagnostic(`stepped aside at tick ${String(stepped)}`);
        },
    );
}

for (const realm of REALMS) {
    void worldTest(
        `bot.seenBy is npc.sees of the NPCs its options name, and charges its work, on ${realm}`,
        async () => {
            const world = await bootLabWorld(realm);
            const [b] = await joined(world, [["Labseen", placeOf("stallthief.ts", realm)]]);
            for (let i = 0; i < 5; i++) await world.tick();
            const host = hostOf(clientView(b.client, b.refs, b.followed), realm);
            let charged = 0;
            host.meter?.({
                left: () => BUDGET,
                charge: (u) => (charged += u),
                fault: (m) => assert.fail(m),
            });
            // In the tables' order, which is the order seenBy goes through them in.
            const npcs = host.bot("npcs", []) as Handle[];
            const fact = (n: Handle, name: string, args: Value[] | null = null) => host.member(n, name, args);
            const baker = named("npc", "Baker")[0];
            assert.ok(
                npcs.some((n) => (fact(n, "def") as {id: number}).id === baker),
                "the baker in view",
            );
            assert.ok(npcs.length >= 4, `NPCs in view: ${String(npcs.length)}`);
            const me = {x: Number(host.bot("x", null)), y: Number(host.bot("y", null))};
            // The tables' cells read for the NPCs in view, and the NPCs in them.
            const t = world.tables.get();
            const v = b.client.view;
            assert.ok(v !== null, "a view");
            const read = t.listed(t.npcCells, true, v, me.x, me.y, (n) => n);
            const reading = read.cells * VIEW_CELL + read.read * VIEW_ITEM;
            const tiles: [number, number][] = [];
            for (let dx = -9; dx <= 9; dx += 2) for (let dy = -9; dy <= 9; dy += 3) tiles.push([me.x + dx, me.y + dy]);
            const cases: [string, Value, Value, Value][] = [
                ["any", undefined, undefined, undefined],
                ["the baker", defValue("npc", baker), undefined, undefined],
                ["two NPCs", undefined, npcs.slice(0, 2), undefined],
                ["either", [defValue("npc", baker)], npcs.slice(-1), 6],
                ["within 3", undefined, undefined, 3],
                ["none", [], [], undefined],
            ];
            const answers: boolean[] = [];
            for (const [what, ids, picked, range] of cases) {
                const counts = (n: Handle) => {
                    const def = fact(n, "def");
                    const id = isDef(def) ? def.id : -1;
                    const any = ids === undefined && picked === undefined;
                    const byId = Array.isArray(ids) ? ids : ids === undefined ? [] : [ids];
                    return (
                        any ||
                        byId.some((d) => isDef(d) && d.id === id) ||
                        (Array.isArray(picked) && picked.some((p) => (p as Handle).of === n.of))
                    );
                };
                const watchers = npcs.filter(counts);
                let units = reading + npcs.length * SIGHT_TEST;
                const want = tiles.map(([x, y]) => {
                    for (const n of watchers) {
                        units += SIGHT_TEST;
                        const far = Math.max(Math.abs(Number(fact(n, "x")) - x), Math.abs(Number(fact(n, "y")) - y));
                        if (!(far <= (range === undefined ? Infinity : Number(range)))) continue;
                        units += SIGHT_WALK;
                        if (fact(n, "sees", [x, y]) === true) return true;
                    }
                    return false;
                });
                charged = 0;
                const got = host.bot("seenBy", [tiles, undefined, ids, picked, range]);
                assert.deepEqual(got, want, what);
                answers.push(...want);
                assert.equal(charged, units, `${what}: its work`);
                const one = tiles.map(([x, y]) => host.bot("seenBy", [x, y, ids, picked, range]));
                assert.deepEqual(one, want, `${what}, a tile at a time`);
            }
            assert.ok(answers.includes(true) && answers.includes(false), "some tiles seen, some not");
            assert.deepEqual(host.bot("seenBy", [[[0.5, 1], [-1, 2], [me.x], "a"]]), [false, false, false, false]);
        },
    );
}

/** Ticks of `scripts`, each tick's run of each bot kept, until `until` holds or `ticks` have passed. */
async function ran(
    world: LabWorld,
    scripts: Map<LabBot, Script>,
    ticks: number,
    until: () => boolean = () => false,
): Promise<Map<LabBot, TickResult[]>> {
    const runs = new Map<LabBot, TickResult[]>([...scripts.keys()].map((b) => [b, []]));
    for (let tick = 1; tick <= ticks && !until(); tick++) {
        const before = new Map([...scripts.keys()].map((b) => [b, b.run]));
        await world.step(scripts);
        for (const b of scripts.keys()) if (b.run && b.run !== before.get(b)) runs.get(b)?.push(b.run);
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
    const world = await bootLabWorld("radium");
    const [b] = await joined(world, [["Labsleeper", placeOf("woodcutter.ts", "radium")]]);
    const scripts = new Map<LabBot, Script>([[b, scriptFor(b, compiled(source("woodcutter.ts")))]]);
    const runs = (await ran(world, scripts, 3000)).get(b) ?? [];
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
});

void worldTest("on Kimchi the woodcutter neither packs nor uses a sleeping bag, banked though one is", async () => {
    const world = await bootLabWorld("kimchi");
    // A pack all but full of logs, so that it banks soon.
    const place = placeOf("woodcutter.ts", "kimchi");
    const logs = Array.from({length: 26}, () => ({id: itemId("Willow Logs"), amount: 1}));
    // A sleeping bag banked, which Kimchi's start has not.
    const bank = [...(place.bank ?? []), {id: itemId("Sleeping Bag"), amount: 1}];
    const [b] = await joined(world, [
        ["Labkimchi", {...place, inventory: [...(place.inventory ?? []), ...logs], bank}],
    ]);
    const s = scriptFor(b, compiled(source("woodcutter.ts")));
    const banked = () => s.state["script.ts#trips"] === 1 && s.state["script.ts#banking"] === false;
    const runs = (await ran(world, new Map([[b, s]]), 600, banked)).get(b) ?? [];
    assert.ok(banked(), `banked a pack: ${JSON.stringify(s.state["script.ts#trips"])} trips`);
    // Past the bank, where Radium's would take the bag, and back to the willows.
    runs.push(...((await ran(world, new Map([[b, s]]), 60)).get(b) ?? []));
    assert.deepEqual(bagged(runs), []);
    assert.equal(holding(b, "Sleeping Bag"), 0);
    assert.equal(b.stopped, null);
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
        const world = await bootLabWorld("radium");
        const [plain, checked] = await joined(world, [
            ["Labcrusher", placeOf("woodcutter.ts", "radium")],
            ["Labchecked", placeOf("woodcutter.ts", "radium")],
        ]);
        const unchecked = KIMCHI_ONLY.replaceAll('bot.realm == "kimchi" && ', "");
        assert.ok(!alone(unchecked).ok, "unchecked, a script of both realms does not compile");
        // Declared Kimchi's, it compiles; the lab would not run it on Radium.
        const declared = `export const scriptConfig = {realms: ["kimchi"]};\n${unchecked}`;
        const scripts = new Map<LabBot, Script>([
            [plain, scriptFor(plain, compiled(declared))],
            [checked, scriptFor(checked, compiled(KIMCHI_ONLY))],
        ]);
        await ran(world, scripts, 5);
        assert.equal(plain.stopped, "Error: Bonecrusher exists only on Kimchi; check bot.realm first.");
        assert.equal(checked.stopped, null);
    },
);

void worldTest(
    "bot.sceneryAt finds scenery from any tile it covers, turned as it stands; wallsAt lists the walls at its tile",
    async () => {
        const world = await bootLabWorld("radium");
        const [b] = await joined(world, [["Labcorner", placeOf("woodcutter.ts", "radium")]]);
        const v = clientView(b.client, b.refs, b.followed);
        const view = b.client.view;
        assert.ok(view);
        const at = (fact: string, x: number, y: number) => v.of(v.me(fact, [x, y]) as Ref, "def", null);
        const walls = (x: number, y: number) => (v.me("wallsAt", [x, y]) as Ref[]).map((r) => v.of(r, "def", null));
        const turned = [...view.scenery.values()].filter((s) => {
            const d = scenery(s.id, "radium");
            return d.width !== d.height && s.dir !== null && s.dir !== 0 && s.dir !== 4;
        });
        assert.ok(turned.length > 0, "a turned scenery of more than one tile in view");
        for (const s of turned) {
            const d = scenery(s.id, "radium");
            const where = `${d.name} at ${String(s.x)}, ${String(s.y)}`;
            // Turned, its width runs north to south: the far corner off its anchor.
            assert.deepEqual(at("sceneryAt", s.x + d.height - 1, s.y + d.width - 1), {def: "scenery", id: s.id}, where);
            assert.deepEqual(at("sceneryAt", s.x, s.y), {def: "scenery", id: s.id}, where);
        }
        assert.deepEqual(at("sceneryAt", -1, -1), {def: "scenery", id: -1}, "nothing there");
        const wall = [...view.boundaries.values()][0];
        assert.ok(wall, "a wall in view");
        assert.deepEqual(
            walls(wall.x, wall.y),
            [...view.boundaries.values()]
                .filter((w) => w.x === wall.x && w.y === wall.y)
                .sort((p, q) => (p.dir ?? 0) - (q.dir ?? 0))
                .map((w) => ({def: "wall", id: w.id})),
        );
    },
);
