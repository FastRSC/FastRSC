// `bot.route` and `bot.walkTo` over it, as the lab's engine walks them on the realms' walker files: into
// Lumbridge castle through its shut doors and up its stairs, on Kimchi over Falador's wall by its handholds, which only
// Kimchi has, and by the crossings a route's steps take: Port Sarim's ship for its fare. An aggressive NPC on a one-wide
// path is named and attacked; a fight is walked out of; a death walked on from.
import assert from "node:assert/strict";
import type {TestContext} from "node:test";
import {itemId} from "../gamedata/index.ts";
import type {Realm} from "../lang/api.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, type LabBot} from "./session.ts";

/** A mugger: an aggressive NPC (NpcDefs.json, id 21). */
const MUGGER = 21;
/** A player's sprite past the 8 directions: in a fight. */
const FIGHTING = 8;

interface Tile {
    x: number;
    y: number;
}

/** A script walking to `to`, the bot starting at `start` with `lab`'s other scriptConfig fields. */
const walker = (to: Tile, start: Tile, lab = "") => `export function onTick(): Action {
    return bot.walkTo(${String(to.x)}, ${String(to.y)});
}
export const scriptConfig = {lab: {start: {x: ${String(start.x)}, y: ${String(start.y)}}${lab}}};
`;

/** A run of `realm` of one bot running `src`. */
async function started(realm: Realm, src: string): Promise<{s: LabSession; b: LabBot}> {
    const s = await LabSession.start(nodeWorldSource(realm), {
        seed: "1",
        files: new Map([["script.ts", src]]),
        bots: [{name: "Router", entry: "script.ts"}],
    });
    return {s, b: s.bot("Router") ?? assert.fail("no bot")};
}

const here = (b: LabBot): Tile => ({x: b.report?.at[0] ?? 0, y: b.report?.at[1] ?? 0});
const on = (b: LabBot, t: Tile) => here(b).x === t.x && here(b).y === t.y;

interface Walked {
    arrived: boolean;
    ticks: number;
    /** The kinds of the packets sent, in order, each once where sent on following ticks. */
    sent: string[];
    /** Where the bot ended, what it sent, and the lines it logged: for a failure's message. */
    told: string;
}

/** `s`'s ticks until its bot stands on `to`, at most `max`, its script never stopped. */
async function walked(s: LabSession, b: LabBot, to: Tile, max: number): Promise<Walked> {
    const sent: string[] = [];
    let ticks = 0;
    for (; ticks < max && !on(b, to); ticks++) {
        await s.step();
        if (b.uses.at(-1)?.tick === s.tick - 1 && b.run)
            for (const x of b.run.sent) if (sent.at(-1) !== x.packet.k) sent.push(x.packet.k);
        assert.equal(b.stopped, null, `stopped at ${String(here(b).x)}, ${String(here(b).y)}`);
    }
    const where = `at ${String(here(b).x)}, ${String(here(b).y)} after ${String(ticks)} ticks`;
    const told = `${where}; sent ${sent.join(" ")}; ${b.log.map((l) => l.text).join(" | ")}`;
    return {arrived: on(b, to), ticks, sent, told};
}

/** A run of `realm` of a bot walking from `start` to `to`, at most `max` ticks. */
async function walk(realm: Realm, start: Tile, to: Tile, max: number, lab = ""): Promise<Walked & {b: LabBot}> {
    const {s, b} = await started(realm, walker(to, start, lab));
    const w = await walked(s, b, to, max);
    s.close();
    return {...w, b};
}

const held = (b: LabBot, id: number) =>
    (b.report?.inventory ?? []).filter(([i]) => i === id).reduce((n, [, amount]) => n + amount, 0);

const diagnose = (t: TestContext, w: Walked) => t.diagnostic(w.told);

void worldTest("bot.walkTo takes the bot into Lumbridge castle through its shut doors and up its stairs", async (t) => {
    const w = await walk("radium", {x: 150, y: 655}, {x: 138, y: 1595}, 300);
    diagnose(t, w);
    assert.ok(w.arrived, `arrived upstairs: ${w.told}`);
    assert.ok(
        w.sent.some((k) => k !== "walk"),
        `opened the doors and climbed the stairs itself: ${w.told}`,
    );
});

void worldTest("on Kimchi, bot.walkTo climbs Falador's wall by its handholds, which only Kimchi has", async (t) => {
    const w = await walk("kimchi", {x: 336, y: 544}, {x: 341, y: 544}, 60, ", stats: {Agility: 40}");
    diagnose(t, w);
    assert.ok(w.arrived, `arrived over the wall: ${w.told}`);
    assert.ok(w.ticks < 30, `by the handholds, not round by Taverley: ${String(w.ticks)} ticks`);
});

void worldTest(
    "a route's step is read the same all tick; a tile with no way, or one past a pass not carried, is none",
    async () => {
        const src = `let same = false;
let kind = "";
let karamja = "";
let desert = "";

export function onTick(): Action {
    const up = bot.route(138, 1595);
    same = up?.kind == bot.route(138, 1595)?.kind;
    kind = up?.kind ?? "none";
    // South Karamja, which the bot has no way to; past Shantay's pass, which it has no coins to buy, though the
    // desert's way back is free.
    karamja = bot.route(348, 780)?.kind ?? "none";
    desert = bot.route(62, 745)?.kind ?? "none";
    return idle();
}
export const scriptConfig = {lab: {start: {x: 150, y: 655}}};
`;
        const {s, b} = await started("radium", src);
        // Each tile's plan in a tick of its own, a wait until its bucket covers its price.
        const planned = () =>
            ["karamja", "desert"].every((k) => !["", "wait"].includes(b.state[`script.ts#${k}`] ?? ""));
        for (let i = 0; i < 20 && !planned(); i++) await s.step();
        assert.deepEqual(
            [b.state["script.ts#same"], b.state["script.ts#kind"]],
            ["true", "walk"],
            "the same step, asked again",
        );
        assert.equal(b.state["script.ts#karamja"], "none", "no way");
        assert.equal(b.state["script.ts#desert"], "none", "one way");
        s.close();
    },
);

void worldTest(
    "in a fight, bot.walkTo walks on along the route, which breaks the fight off once the game lets it",
    async () => {
        // By Seers' willows, where a mugger set beside the bot attacks it, the route to the bank over open ground.
        const {s, b} = await started("radium", walker({x: 501, y: 450}, {x: 512, y: 443}));
        const fighting = () => (b.report?.view?.players.find((p) => p[0] === b.report?.index)?.[4] ?? 0) >= FIGHTING;
        s.input({k: "poke", name: "Router", poke: {k: "attack"}});
        for (let i = 0; i < 20 && !fighting(); i++) await s.step();
        assert.ok(fighting(), "the mugger attacks");
        const sent: string[] = [];
        for (let i = 0; i < 60 && fighting(); i++) {
            await s.step();
            for (const x of b.run?.sent ?? []) sent.push(x.packet.k);
        }
        assert.ok(!fighting(), `out of the fight: ${sent.join(" ")}`);
        assert.ok(sent.includes("walk"), `broke it off: ${sent.join(" ")}`);
        assert.equal(b.stopped, null);
        s.close();
    },
);

void worldTest(
    "an aggressive NPC on a one-wide path's next tile is named by the route, its index and id, and bot.walkTo attacks it",
    async () => {
        // A path one tile wide from (257, 534) to (266, 534), a mugger standing in it; the bot's levels too high for it
        // to attack. On Radium aggressive NPCs block (npc_blocking 2).
        const blocker = {x: 262, y: 534};
        const to = {x: 268, y: 534};
        const stats = ["Attack", "Defense", "Strength", "Hits"].map((k) => `${k}: 99`).join(", ");
        const src = `let named = "";

export function onTick(): Action {
    const step = bot.route(${String(to.x)}, ${String(to.y)});
    if (step?.kind == "npcBlocking" && named == "") named = step.npc.def.name + " " + step.npc.x + "," + step.npc.y;
    return bot.walkTo(${String(to.x)}, ${String(to.y)});
}
export const scriptConfig = {lab: {start: {x: 255, y: 534}, stats: {${stats}}}};
`;
        const {s, b} = await started("radium", src);
        s.input({k: "poke", name: "Router", poke: {k: "spawnNpc", id: MUGGER, ...blocker}});
        const sent: string[] = [];
        for (let i = 0; i < 30 && (b.state["script.ts#named"] ?? "") === ""; i++) {
            await s.step();
            for (const x of b.run?.sent ?? []) sent.push(x.packet.k);
        }
        assert.match(b.state["script.ts#named"] ?? "", /^mugger \d+,534$/i, "the mugger named, a handle on it");
        const w = await walked(s, b, to, 60);
        assert.ok(w.arrived, `walked on past it: ${w.told}`);
        assert.ok([...sent, ...w.sent].includes("attack"), `walkTo attacks it: ${[...sent, ...w.sent].join(" ")}`);
        s.close();
    },
);

void worldTest(
    "killed mid-walk, bot.walkTo walks on from where the bot comes back once its plan is paid for, saying nothing",
    async (t) => {
        const {s, b} = await started("radium", walker({x: 122, y: 520}, {x: 160, y: 640}));
        for (let i = 0; i < 10; i++) await s.step();
        s.input({k: "poke", name: "Router", poke: {k: "die"}});
        let respawned = -1;
        let walkedAt = -1;
        for (let i = 0; i < 40 && walkedAt < 0; i++) {
            await s.step();
            const lumbridge = here(b).x < 135 && here(b).y > 640;
            if (respawned < 0 && lumbridge) respawned = s.tick;
            const ran = b.uses.at(-1)?.tick === s.tick - 1;
            if (respawned >= 0 && ran && b.run?.sent.some((p) => p.packet.k === "walk")) walkedAt = s.tick;
        }
        t.diagnostic(`respawned at tick ${String(respawned)}, walked at ${String(walkedAt)}`);
        assert.ok(respawned >= 0 && walkedAt >= 0, `respawned ${String(respawned)}, walked ${String(walkedAt)}`);
        // A new plan from there: at most the ticks that save its price (costs.ts `ROUTE_PLAN`).
        assert.ok(walkedAt - respawned <= 4, `walked ${String(walkedAt - respawned)} ticks after the respawn`);
        assert.deepEqual(
            b.log.filter((l) => l.text.startsWith("⚠")).map((l) => l.text),
            [],
            "no warning",
        );
        s.close();
    },
);

void worldTest(
    "without a Shantay pass or its price there is no route into the desert: the script warns and runs on",
    async () => {
        // Al Kharid's side of the Shantay pass, a coin short of the 6 a pass costs in Shantay's shop: neither the gate,
        // which wants one carried, nor the shop takes the bot. Both are ways through, not into a dead end, so the
        // walker names no one thing the account lacks; it says there is no route.
        const {s, b} = await started(
            "radium",
            walker({x: 62, y: 740}, {x: 62, y: 728}, ", inventory: [{item: ItemId.COINS, amount: 5}]"),
        );
        const sent: string[] = [];
        for (let ticks = 0; ticks < 10; ticks++) {
            await s.step();
            for (const x of b.run?.sent ?? []) sent.push(x.packet.k);
        }
        assert.equal(b.stopped, null);
        assert.ok(
            b.log.some((l) => l.text === "⚠ walkTo: No route to (62, 740)"),
            `the log warns: ${b.log.map((l) => l.text).join(" | ")}`,
        );
        assert.ok(!sent.includes("talkTo") && !sent.includes("buy"), `Shantay not asked: ${sent.join(" ")}`);
        assert.equal(held(b, itemId("Coins")), 5, "the coins kept");
        s.close();
    },
);

void worldTest(
    "with a pass's price and no pass, bot.walkTo buys one of Shantay and goes through the gate",
    async (t) => {
        const w = await walk(
            "radium",
            {x: 62, y: 728},
            {x: 62, y: 740},
            200,
            ", inventory: [{item: ItemId.COINS, amount: 10}]",
        );
        diagnose(t, w);
        assert.ok(w.arrived, w.told);
        assert.ok(w.sent.includes("buy"), `a pass bought: ${w.sent.join(" ")}`);
        assert.equal(held(w.b, itemId("Shantay Desert Pass")), 0, "the pass spent at the gate");
        assert.ok(held(w.b, itemId("Coins")) < 10, "the pass paid for");
        assert.deepEqual(
            w.b.log.filter((l) => l.text.startsWith("⚠")).map((l) => l.text),
            [],
            "no warning",
        );
    },
);

void worldTest("carrying a Shantay pass, bot.walkTo takes the bot through the gate into the desert", async (t) => {
    const w = await walk(
        "radium",
        {x: 62, y: 728},
        {x: 62, y: 740},
        120,
        ", inventory: [{item: ItemId.SHANTAY_DESERT_PASS, amount: 1}]",
    );
    diagnose(t, w);
    assert.ok(w.arrived, w.told);
    assert.equal(held(w.b, itemId("Shantay Desert Pass")), 0, "the pass spent");
    // The pass handed over before the gate is passed: the crossing goes on, no route at no tick.
    assert.deepEqual(
        w.b.log.filter((l) => l.text.startsWith("⚠")).map((l) => l.text),
        [],
        "no warning",
    );
});

void worldTest(
    "a way the bot's account fails is no route, its log line and the trace naming what it lacks",
    async () => {
        // In the witch's house, its quest not begun: the front door, which wants the quest under way, is the only way out.
        const {s, b} = await started("radium", walker({x: 355, y: 494}, {x: 364, y: 494}));
        await s.step();
        assert.equal(b.stopped, null);
        const lacks = "lacks Witch's house at stage 2+";
        assert.ok(
            b.log.some((l) => l.text.includes(lacks)),
            `the log names it: ${b.log.map((l) => l.text).join(" | ")}`,
        );
        assert.deepEqual(
            b.run?.marks.flatMap((m) => (m.k === "said" ? [m.text] : [])),
            [`no route: ${lacks}`],
        );
        s.close();
    },
);

void worldTest(
    "a no route is logged once with its hint, which keeps the ends and the account the walker read for the Route panel",
    async () => {
        const from = {x: 364, y: 494};
        const to = {x: 355, y: 494};
        const {s, b} = await started("radium", walker(to, from));
        for (let ticks = 0; ticks < 5; ticks++) await s.step();
        const hinted = b.log.filter((l) => l.hint);
        assert.equal(hinted.length, 1, `one hint while the bot stands: ${b.log.map((l) => l.text).join(" | ")}`);
        const line = hinted[0];
        assert.equal(line.text, "No route from (364, 494) to (355, 494)");
        assert.deepEqual(line.hint && {from: line.hint.from, to: line.hint.to}, {from, to});
        const kept = s.engine.hint(line.hint?.n ?? -1) ?? assert.fail("the hint not kept");
        assert.deepEqual({from: kept.from, to: kept.to}, {from, to});
        assert.deepEqual(kept.state, s.engine.account(b.seat), "the account then, which no tick since changed");
        assert.equal(s.engine.hint((line.hint?.n ?? 0) + 1), null, "no other hint");
        s.close();
    },
);

void worldTest(
    "bot.walkTo falling back from a tile with no route to another walks there a tick later, one new plan a tick",
    async (t) => {
        // By Seers' willows: Crandor, which the walker has no way to, and the bank.
        const bank = {x: 501, y: 450};
        const start = {x: 512, y: 443};
        const direct = await walk("radium", start, bank, 60);
        assert.ok(direct.arrived, `walked to the bank: ${direct.told}`);
        const fallback = `export function onTick(): Action {
    return bot.walkTo(418, 630) ?? bot.walkTo(${String(bank.x)}, ${String(bank.y)});
}
export const scriptConfig = {lab: {start: {x: ${String(start.x)}, y: ${String(start.y)}}}};
`;
        const {s, b} = await started("radium", fallback);
        const w = await walked(s, b, bank, 60);
        t.diagnostic(`${String(w.ticks)} ticks falling back, ${String(direct.ticks)} walking there`);
        assert.ok(w.arrived, `fell back to the bank: ${w.told}`);
        assert.ok(
            w.ticks <= direct.ticks + 2,
            `${String(w.ticks)} ticks falling back, ${String(direct.ticks)} walking`,
        );
        s.close();
    },
);

void worldTest(
    "bot.walkTo takes Port Sarim's ship to Karamja: it talks to a sailor, answers his menu and pays the fare",
    async (t) => {
        const w = await walk(
            "radium",
            {x: 268, y: 650},
            {x: 324, y: 713},
            200,
            ", inventory: [{item: ItemId.COINS, amount: 100}]",
        );
        diagnose(t, w);
        assert.ok(w.arrived, `landed on Karamja: ${w.told}`);
        assert.ok(w.sent.includes("talkTo") && w.sent.includes("answer"), w.told);
        assert.equal(held(w.b, itemId("Coins")), 70, "paid the fare");
    },
);
