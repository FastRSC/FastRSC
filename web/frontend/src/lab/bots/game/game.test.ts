// Every template, each its own bot at its place, in one real world: each does its job within its ticks.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {item} from "../gamedata/index.ts";
import {compile} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import type {Compiled} from "../lang/ir.ts";
import {start} from "../lang/run.ts";
import {clientView} from "./facts.ts";
import type {LabBot, Script} from "./lab.ts";
import {bootLabWorld, worldTest} from "./nodeWorld.ts";
import {placeOf} from "./places.ts";

const SCRIPTS = new URL("../scripts/", import.meta.url);
const source = (file: string) => readFileSync(new URL(file, SCRIPTS), "utf8");

function compiled(src: string, lib: Compiled | null): Compiled {
    const r = compile(src, lib);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return r.program;
}

const heard = (b: LabBot, text: string) => b.log.filter((l) => l.server && l.text.includes(text)).length;
const holding = (b: LabBot, name: string) =>
    (b.client.view?.client.inventory ?? []).filter((i) => item(i.id).name === name).reduce((n, i) => n + i.amount, 0);

interface Job {
    template: string;
    file: string;
    /** What it is to have done. */
    what: string;
    done: (b: LabBot, s: Script) => boolean;
    /** Ticks it is given. */
    within: number;
}

const JOBS: Job[] = [
    {
        template: "Woodcutter script",
        file: "woodcutter.ts",
        what: "cuts 3 willow logs",
        done: (b) => heard(b, "You get some wood") >= 3,
        within: 300,
    },
    {
        template: "Power chopper script",
        file: "powerchopper.ts",
        what: "cuts 3 willow logs, holding no more than 3",
        done: (b) => heard(b, "You get some wood") >= 3 && holding(b, "Willow Logs") <= 3,
        within: 300,
    },
    {
        template: "Miner script",
        file: "miner.ts",
        what: "fills its pack with iron ore and banks it",
        done: (_, s) => s.state.trips === 1 && s.state.banking === false,
        within: 600,
    },
    {
        template: "Ore miner script",
        file: "oreminer.ts",
        what: "takes food from the bank and mines 3 ore",
        done: (b) => holding(b, "Lobster") === 5 && heard(b, "You manage to obtain some") >= 3,
        within: 400,
    },
    {
        template: "Fighter script",
        file: "fighter.ts",
        what: "kills goblins and buries 3 of their bones",
        done: (b) => heard(b, "You bury the bones") >= 3,
        within: 300,
    },
    {
        template: "Shopper script",
        file: "shopper.ts",
        what: "buys bronze axes at Obli's till it owns 3",
        done: (b) => b.stopped === "Owns 3",
        within: 300,
    },
    {
        template: "Loot run script",
        file: "lootrun.ts",
        what: "picks up the coins about its spot and stops",
        done: (b) => b.stopped === "Nothing left" && holding(b, "Coins") > 1,
        within: 100,
    },
    {
        template: "Fisher script",
        file: "fisher.ts",
        what: "nets 3 fish",
        done: (b) => heard(b, "You catch some") >= 3,
        within: 300,
    },
    {
        template: "Fish cook script",
        file: "fishcook.ts",
        what: "fills its pack and cooks 5 fish on the range",
        done: (b) => heard(b, "You cook the") >= 5,
        within: 300,
    },
    {
        template: "Stall thief script",
        file: "stallthief.ts",
        what: "steals 3 cakes",
        done: (b) => heard(b, "You steal a cake") >= 3,
        within: 200,
    },
    {
        template: "Harvest script",
        file: "harvest.ts",
        what: "shears a pack of wool and spins 10 balls at the wheel",
        done: (b) => heard(b, "You spin the sheeps wool") >= 10,
        within: 300,
    },
    {
        template: "Processor script",
        file: "processor.ts",
        what: "cuts its banked sapphires and stops",
        done: (b) => b.stopped === "Nothing left to cut" && heard(b, "You cut the sapphire") >= 10,
        within: 150,
    },
];

void worldTest("each template does its job in the real world", async (t) => {
    const lib = compiled(source("library.ts"), null);
    const world = await bootLabWorld();
    const bots = JOBS.map((j, i) =>
        world.join({name: `Lab${String(i)}${j.file.replace(".ts", "").slice(0, 7)}`, ...placeOf(j.template)}),
    );
    // The world lets in a few logins a tick.
    for (let i = 0; i < 20 && bots.some((b) => b.client.view === null); i++) await world.tick();
    for (const b of bots) assert.ok(b.client.view, `${b.client.name} logged in`);
    const scripts = new Map<LabBot, Script>(
        bots.map((b, i) => {
            const program = compiled(source(JOBS[i].file), lib);
            const host = hostOf(clientView(b.client, b.refs, b.followed));
            return [b, {program, library: lib, ...start(program, lib, host)}];
        }),
    );
    const doneAt = new Map<LabBot, number>();
    const last = Math.max(...JOBS.map((j) => j.within));
    for (let tick = 1; tick <= last && doneAt.size < bots.length; tick++) {
        await world.step(scripts);
        for (const [i, [b, s]] of [...scripts].entries()) {
            if (!doneAt.has(b) && JOBS[i].done(b, s)) doneAt.set(b, tick);
        }
    }
    for (const [i, j] of JOBS.entries()) {
        await t.test(`${j.template} ${j.what}`, () => {
            const b = bots[i];
            const at = doneAt.get(b);
            const tail = b.log
                .slice(-8)
                .map((l) => `${String(l.tick)} ${l.text}`)
                .join("\n");
            assert.ok(at !== undefined && at <= j.within, `not within ${String(j.within)} ticks; last heard:\n${tail}`);
            t.diagnostic(`${j.template}: ${String(at)} ticks`);
        });
    }
});

void worldTest("a gatherer that has stood still a while steps aside and is not logged out", async (t) => {
    const lib = compiled(source("library.ts"), null);
    const world = await bootLabWorld();
    const b = world.join({name: "Labstill", ...placeOf("Power chopper script")});
    await world.tick();
    await world.tick();
    const program = compiled(source("powerchopper.ts"), lib);
    const script = {program, library: lib, ...start(program, lib, hostOf(clientView(b.client, b.refs, b.followed)))};
    const scripts = new Map<LabBot, Script>([[b, script]]);
    // The world warns 500 ticks out of a fight after the last move, and logs the character out 100 after that.
    let stepped = -1;
    for (let tick = 1; tick <= 1200 && (stepped < 0 || tick <= stepped + 150); tick++) {
        await world.step(scripts);
        if (stepped < 0 && b.run?.chain.some((c) => c.fn === "moveOn")) stepped = tick;
    }
    assert.ok(stepped > 0, "stepped aside");
    assert.equal(heard(b, "Please move to a new area"), 0, "never warned");
    assert.ok(!world.world.closed(b.client.conn), "still logged in");
    const after = b.log.filter((l) => l.server && l.tick > stepped && l.text.includes("You get some wood"));
    assert.ok(after.length > 0, `still chopping after it stepped aside at ${String(stepped)}`);
    t.diagnostic(`stepped aside at tick ${String(stepped)}`);
});
