import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {test} from "node:test";
import {compile} from "./lang/compiler.ts";
import {hostOf} from "./lang/host.ts";
import type {Compiled} from "./lang/ir.ts";
import {start} from "./lang/run.ts";
import {attack, die, fell, newSim, SCENERY_IDS, setOutOfStock, stepScript, view, type Script, type Sim} from "./sim.ts";

const SCRIPTS = new URL("./scripts/", import.meta.url);
const source = (name: string) => readFileSync(new URL(name, SCRIPTS), "utf8");

function compiled(src: string, lib: Compiled | null): Compiled {
    const r = compile(src, lib);
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return r.program;
}

const LIB = compiled(source("library.ts"), null);

function script(name: string, s: Sim): Script {
    const program = compiled(source(name), LIB);
    return {program, library: LIB, ...start(program, LIB, hostOf(view(s)))};
}

function run(s: Sim, b: Script, n: number) {
    for (let i = 0; i < n && !s.stopped; i++) stepScript(s, b);
}

const said = (s: Sim, re: RegExp) => s.log.some((l) => re.test(l.text));
const times = (s: Sim, re: RegExp) => s.log.filter((l) => re.test(l.text)).length;
const log = (s: Sim, n = 20) => JSON.stringify(s.log.slice(-n).map((l) => `${l.tick} ${l.text}`));
const holding = (s: Sim, item: string) => s.me.inv.filter((i) => i.item === item).length;
const inBank = (s: Sim, item: string): number => (Object.hasOwn(s.bank, item) ? s.bank[item] : 0);
const worn = (s: Sim) => s.me.inv.find((i) => i.worn)?.item ?? null;

void test("the woodcutter wields its axe, chops in batches, banks through the banker, and counts its trips", () => {
    const s = newSim(7);
    const b = script("woodcutter.ts", s);
    run(s, b, 1500);
    assert.equal(worn(s), "bronze Axe");
    assert.ok(said(s, /^You swing your axe at the tree\.\.\.$/));
    assert.ok(inBank(s, "Willow Logs") > 0, log(s));
    assert.ok(Number(b.state.trips) >= 1);
    assert.ok(Number(b.state.trips) <= times(s, /^Certainly, sir$/), "a visit to the banker a trip, at least");
    assert.equal(s.stopped, null);
});

void test("the miner banks its ore", () => {
    const s = newSim(3);
    run(s, script("miner.ts", s), 900);
    assert.ok(inBank(s, "iron ore") > 0, log(s));
});

void test("after a death the script recovers by itself: from the bank, then by earning and buying", () => {
    const s = newSim(17);
    const b = script("woodcutter.ts", s);
    run(s, b, 40);
    die(s);
    run(s, b, 300);
    assert.equal(worn(s), "Iron Axe", log(s));
    assert.equal(s.bank["Iron Axe"], undefined, "withdrawn");
    die(s);
    run(s, b, 1500);
    assert.ok(said(s, /^You have defeated the goblin!$/), log(s));
    assert.ok(said(s, /^Have you anything to sell\?$/), log(s));
    assert.equal(worn(s), "bronze Axe", log(s));
});

void test("a shop out of stock sells nothing and the bot waits; once restocked, it buys", () => {
    const s = newSim(4);
    const b = script("woodcutter.ts", s);
    s.bank = {};
    die(s);
    s.me.inv = [{item: "Coins", amount: 30, worn: false}];
    setOutOfStock(s, true);
    run(s, b, 400);
    assert.equal(holding(s, "bronze Axe"), 0, log(s));
    assert.equal(s.run?.chain.at(-1)?.fn, "idle", "it waits");
    const ran = s.evals.filter((e) => e.why != null).length;
    assert.ok(ran < 10, `and runs again only on a change: ran on ${ran} of the last ${s.evals.length} ticks`);
    setOutOfStock(s, false);
    run(s, b, 400);
    assert.equal(worn(s), "bronze Axe", log(s));
});

for (const name of ["woodcutter.ts", "miner.ts", "fighter.ts", "oreminer.ts", "powerchopper.ts", "shopper.ts"])
    void test(`${name}: running only on change does what running every tick does, for less`, () => {
        const go = (always: boolean) => {
            const s = newSim(31);
            s.always = always;
            const b = script(name, s);
            for (let i = 0; i < 2500; i++) {
                if (i === 400) die(s);
                if (i === 900) attack(s);
                if (i === 1200) setOutOfStock(s, true);
                if (i === 1250) die(s);
                if (i === 1700) setOutOfStock(s, false);
                stepScript(s, b);
            }
            return {s, b};
        };
        const a = go(false);
        const e = go(true);
        assert.deepEqual(a.s.log, e.s.log);
        assert.deepEqual([a.s.me, a.s.bank, a.b.state], [e.s.me, e.s.bank, e.b.state]);
        const skipped = a.s.evals.filter((x) => x.why == null).length;
        assert.ok(skipped > 10, `skipped ${skipped} of the last ${a.s.evals.length}`);
    });

void test("a tick that runs nothing sends the last run's commands again: a click the server dropped lands later", () => {
    const s = newSim(7);
    s.me.inv = [{item: "bronze Axe", amount: 1, worn: true}];
    const program = compiled(
        `import {bot, done, interact, type Action} from "@fastrsc/bot";
export function onTick(): Action {
    const tree = bot.nearestScenery(["Willow Tree"]);
    return tree.exists ? interact(tree) : done();
}`,
        LIB,
    );
    const b: Script = {program, library: LIB, ...start(program, LIB, hostOf(view(s)))};
    // The bank's window opening: the bot is busy and the server drops its clicks, which the script cannot see.
    s.window = {k: "bank", npc: 0, at: s.tick + 6};
    run(s, b, 4);
    assert.equal(s.pending, null, "dropped while busy");
    run(s, b, 30);
    assert.ok(said(s, /You swing your axe at the tree/), log(s));
    assert.ok(s.evals.filter((x) => x.why == null).length > 0, "the click that landed was sent again, not run again");
});

void test("attacked, the bot fights it out, eating when low", () => {
    const s = newSim(5);
    const b = script("woodcutter.ts", s);
    run(s, b, 30);
    attack(s);
    stepScript(s, b);
    assert.equal(s.run?.chain.map((c) => c.fn).join(" › "), "fight › idle");
    run(s, b, 60);
    assert.ok(said(s, /^You have defeated the mugger!$|^Oh dear you are dead/), log(s));
});

void test("a tree felled under the bot ends its batch, and it chops the next nearest", () => {
    const s = newSim(9);
    const b = script("woodcutter.ts", s);
    while (!s.batch) stepScript(s, b);
    const first = s.batch.on;
    fell(s);
    const next = () => (s.batch ? s.batch.on : first);
    while (next() === first) stepScript(s, b);
    assert.notEqual(next(), first);
    assert.equal(s.scenery[first].kind, SCENERY_IDS.Treestump);
});

void test("low on HP with no food, it fetches food from the bank and eats", () => {
    const s = newSim(13);
    const b = script("woodcutter.ts", s);
    while (s.me.x <= 12) stepScript(s, b);
    s.me.inv = s.me.inv.filter((i) => i.item !== "Trout");
    s.me.hp = 10;
    run(s, b, 120);
    assert.ok(said(s, /^You eat the Lobster$/), log(s));
});

void test("a warning is logged once while it lasts", () => {
    const s = newSim(1);
    const b = script("woodcutter.ts", s);
    s.bank = {};
    s.bankSeen = {};
    s.me.inv = [{item: "bronze Axe", amount: 1, worn: true}];
    s.me.hp = 10;
    for (let i = 0; i < 20; i++) {
        stepScript(s, b);
        s.me.x = 3;
        s.me.y = 9;
    }
    const warnings = s.log.filter((l) => l.text.startsWith("⚠")).map((l) => l.text);
    assert.equal(warnings.length, new Set(warnings).size, JSON.stringify(warnings));
    assert.ok(warnings.length > 0, log(s));
});

void test("the fighter kills goblins, takes their coins, buries their bones and leaves the mugger's fight", () => {
    const s = newSim(21);
    const b = script("fighter.ts", s);
    run(s, b, 600);
    assert.ok(times(s, /^You have defeated the goblin!$/) >= 5, log(s));
    assert.ok(
        s.me.inv.some((i) => i.item === "Coins" && i.amount > 0),
        log(s),
    );
    assert.ok(said(s, /^You bury the bones$/), log(s));
    while (s.combat) stepScript(s, b);
    attack(s);
    run(s, b, 20);
    assert.ok(
        s.log.some((l) => l.text === "Ran from mugger"),
        log(s),
    );
    assert.ok(!said(s, /^You have defeated the mugger!$/), log(s));
});

void test("the ore miner banks the best ore its level allows, and walks out of a fight", () => {
    const s = newSim(3);
    const b = script("oreminer.ts", s);
    run(s, b, 900);
    assert.ok(inBank(s, "iron ore") > 0, log(s));
    s.levels.Mining = 10;
    run(s, b, 900);
    assert.ok(inBank(s, "copper ore") > 0, log(s));
    while (s.me.x < 15) stepScript(s, b);
    attack(s);
    run(s, b, 20);
    assert.ok(
        s.log.some((l) => l.text === "Ran from mugger"),
        log(s),
    );
});

void test("the power chopper drops its logs as it chops and never banks", () => {
    const s = newSim(7);
    const b = script("powerchopper.ts", s);
    run(s, b, 1200);
    assert.ok(times(s, /^You get some wood$/) >= 40, log(s));
    assert.ok(
        s.ground.some((g) => g.item === "Willow Logs"),
        log(s),
    );
    assert.equal(s.bank["Willow Logs"], undefined);
    assert.equal(worn(s), "bronze Axe");
    assert.equal(s.stopped, null);
});

void test("the shopper buys bronze axes with goblins' coins until it owns three", () => {
    const s = newSim(11);
    const b = script("shopper.ts", s);
    run(s, b, 4000);
    assert.equal(s.stopped, "Owns 3", log(s));
    assert.equal(holding(s, "bronze Axe") + inBank(s, "bronze Axe"), 3);
    assert.ok(said(s, /^Have you anything to sell\?$/), log(s));
});

void test("the loot run takes what is worth taking around its spot, leaves the rest, and stops", () => {
    const s = newSim(2);
    const pile = (item: string, x: number, y: number, n = 1) =>
        s.ground.push({id: s.nextPile++, x, y, item, n, until: 10_000});
    pile("Coins", 20, 1, 50);
    pile("Shark", 21, 2);
    pile("Mithril Axe", 18, 0);
    pile("Bones", 20, 2);
    pile("Lobster", 5, 1);
    const b = script("lootrun.ts", s);
    run(s, b, 300);
    assert.equal(s.stopped, "Nothing left", log(s));
    assert.equal(s.me.inv.find((i) => i.item === "Coins")?.amount, 50);
    assert.equal(holding(s, "Shark"), 1);
    assert.equal(holding(s, "Mithril Axe"), 1);
    assert.deepEqual(s.ground.map((g) => g.item).sort(), ["Bones", "Lobster"]);
});

void test("the fisher buys a net, nets shrimps and anchovies, banks them and walks out of a fight", () => {
    const s = newSim(3);
    const b = script("fisher.ts", s);
    run(s, b, 2500);
    assert.ok(said(s, /^Yes please\. What are you selling\?$/), log(s));
    assert.ok(inBank(s, "Raw Shrimp") > 10, log(s));
    assert.ok(inBank(s, "Raw Anchovies") > 10, log(s));
    while (s.combat || Math.abs(s.me.x - 9) > 4) stepScript(s, b);
    attack(s);
    run(s, b, 20);
    assert.ok(!said(s, /^You can't retreat during the first 3 rounds of combat$/), log(s));
    assert.ok(
        s.log.some((l) => l.text === "Ran from mugger"),
        log(s),
    );
});

void test("the fish cook opens the kitchen door, cooks a full pack on the range, drops the burnt and banks the rest", () => {
    const s = newSim(3);
    s.me.inv.push({item: "Net", amount: 1, worn: false});
    const b = script("fishcook.ts", s);
    run(s, b, 2500);
    assert.ok(said(s, /^The door swings open$/), log(s));
    assert.ok(said(s, /^You cook the shrimp on the stove$/), log(s));
    assert.ok(inBank(s, "Shrimp") + inBank(s, "Anchovies") > 20, log(s));
    assert.equal(s.bank["Burnt fish"], undefined);
    assert.equal(s.bank["Raw Shrimp"], undefined);
});

void test("the stall thief steals cake unseen, flees a guard who catches it, and banks the cake", () => {
    const s = newSim(3);
    const b = script("stallthief.ts", s);
    run(s, b, 1500);
    assert.ok(times(s, /^You steal a cake$/) >= 50, log(s));
    assert.ok(inBank(s, "Cake") > 20, log(s));
    assert.ok(!said(s, /^Hey thats mine$/), log(s));
    // Each theft is from a tile neither watcher saw when the bot clicked.
    const thief = s.npcs.find((n) => n.name === "Guard");
    assert.ok(thief);
    thief.x = s.me.x;
    thief.y = s.me.y + 2;
    thief.homeX = thief.x;
    thief.homeY = thief.y;
    thief.roam = 0;
    s.theft = null;
    run(s, b, 3);
    assert.ok(!s.run?.sent.some((x) => x.packet.k === "interact"), log(s));
});

void test("the harvester picks flax and spins it into bow strings at the wheel, dropping them; or shears sheep", () => {
    const s = newSim(3);
    const b = script("harvest.ts", s);
    run(s, b, 1500);
    assert.ok(times(s, /^You make the flax into a bow string$/) >= 100, log(s));
    assert.ok(
        s.ground.some((g) => g.item === "bow string"),
        log(s),
    );
    assert.ok(holding(s, "bow string") < 10, log(s));
    const w = newSim(4);
    const shearing = compiled(source("harvest.ts").replace("const shear = false;", "const shear = true;"), LIB);
    const sb = {program: shearing, library: LIB, ...start(shearing, LIB, hostOf(view(w)))};
    run(w, sb, 2000);
    assert.ok(holding(w, "shears") === 1, log(w));
    assert.ok(said(w, /^You get some wool$/), log(w));
    assert.ok(times(w, /^You spin the sheeps wool into a nice ball of wool$/) >= 20, log(w));
});

void test("the processor cuts the bank's uncut sapphires with a chisel it buys, and stops when they run out", () => {
    const s = newSim(3);
    s.bank["uncut sapphire"] = 50;
    s.bankSeen = {...s.bank};
    const b = script("processor.ts", s);
    run(s, b, 1000);
    assert.equal(s.stopped, "Nothing left to cut", log(s));
    assert.equal(holding(s, "sapphire") + inBank(s, "sapphire"), 50);
    assert.equal(holding(s, "chisel"), 1);
});
