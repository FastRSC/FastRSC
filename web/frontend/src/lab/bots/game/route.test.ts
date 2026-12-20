// `bot.route` and `@fastrsc/library`'s walkTo over it, on the realms' walker files: into Lumbridge castle through its
// shut doors and up its stairs, on Kimchi over Falador's wall by its handholds, which only Kimchi has, and by the
// crossings a route's steps take: Port Sarim's ship for its fare. An aggressive NPC on a one-wide path is named and
// waited on.
import assert from "node:assert/strict";
import {before, type TestContext} from "node:test";
import {itemId, SKILLS} from "../gamedata/index.ts";
import {compileModules} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import {start} from "../lang/machine.ts";
import type {Ref} from "../world.ts";
import {clientView} from "./facts.ts";
import type {LabBot, Script, Setup} from "./lab.ts";
import {bootLabWorld, NO_WORLD, worldTest} from "./nodeWorld.ts";
import {MUGGER, Stage} from "./stage.ts";
import type {Walker} from "./walker.ts";

const walker = (x: number, y: number) => `import {walkTo} from "@fastrsc/library";

export function onTick(): Action {
    return walkTo(${String(x)}, ${String(y)});
}
`;

let radium: Stage;
let kimchi: Stage;
before(async () => {
    if (NO_WORLD) return;
    radium = await Stage.of(await bootLabWorld("radium"));
    kimchi = await Stage.of(await bootLabWorld("kimchi"));
});
let bots = 0;

function scriptOf(src: string, b: LabBot): Script {
    const r = compileModules(new Map([["script.ts", src]]), "script.ts");
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return {program: r.program, ...start(r.program, hostOf(clientView(b.client, b.refs, b.followed), b.client.realm))};
}

function planner(stage: Stage): Walker {
    const routes = stage.world.routes;
    if (typeof routes === "string") assert.fail(routes);
    return routes.planner;
}

interface Walked {
    arrived: boolean;
    ticks: number;
    /** What the bot acted on, by its handle's key: `s<x>,<y>` scenery, `w<x>,<y>,<dir>` a wall. */
    acted: Set<string>;
    /** The script's ticks' ms: the most, and all of them, the world's build apart. */
    most: number;
    total: number;
}

/** The bot walked by `walkTo(to)` until it stands there, at most `max` ticks. */
async function walk(stage: Stage, b: LabBot, to: {x: number; y: number}, max: number): Promise<Walked> {
    const s = scriptOf(walker(to.x, to.y), b);
    const at = () => b.client.view?.self;
    const acted = new Set<string>();
    const w = planner(stage);
    let most = 0;
    let total = 0;
    let ticks = 0;
    for (; ticks < max && !(at()?.x === to.x && at()?.y === to.y); ticks++) {
        const buildMs = w.buildMs;
        const t0 = performance.now();
        b.step(s, (bytes) => stage.world.send(b.client.conn, bytes));
        const ms = performance.now() - t0 - (w.buildMs - buildMs);
        most = Math.max(most, ms);
        total += ms;
        const a = b.followed.acted;
        if (a) acted.add(b.refs.key(a.id) ?? "");
        assert.equal(b.stopped, null, `stopped at ${String(at()?.x)}, ${String(at()?.y)}`);
        await stage.next();
    }
    return {arrived: at()?.x === to.x && at()?.y === to.y, ticks, acted, most, total};
}

async function staged(stage: Stage, setup: Omit<Setup, "name">, body: (b: LabBot) => Promise<void>): Promise<void> {
    await stage.act(async () => {
        bots++;
        const b = await stage.join({...setup, name: `Route${String(bots)}`});
        try {
            await body(b);
        } finally {
            stage.leave(b);
        }
    });
}

function report(t: TestContext, stage: Stage, w: Walked): void {
    const p = planner(stage);
    t.diagnostic(
        `${String(w.ticks)} ticks; the world built in ${p.buildMs.toFixed(0)} ms; a script tick at most ` +
            `${w.most.toFixed(2)} ms, ${(w.total / Math.max(1, w.ticks)).toFixed(3)} ms on average, the build apart`,
    );
}

void worldTest("walkTo takes the bot into Lumbridge castle through its shut doors and up its stairs", async (t) => {
    await staged(radium, {x: 150, y: 655}, async (b) => {
        const w = await walk(radium, b, {x: 138, y: 1595}, 300);
        report(t, radium, w);
        assert.ok(w.arrived, `arrived upstairs: ${JSON.stringify([...w.acted])}`);
        assert.ok(w.acted.has("s128,658"), `opened the castle's doors itself: ${JSON.stringify([...w.acted])}`);
        assert.ok(w.acted.has("s139,648"), `climbed the stairs: ${JSON.stringify([...w.acted])}`);
    });
});

void worldTest("on Kimchi, walkTo climbs Falador's wall by its handholds, which only Kimchi has", async (t) => {
    const agility = {[SKILLS.indexOf("Agility")]: 40};
    await staged(kimchi, {x: 336, y: 544, levels: agility}, async (b) => {
        const w = await walk(kimchi, b, {x: 341, y: 544}, 60);
        report(t, kimchi, w);
        assert.ok(w.arrived, `arrived over the wall: ${JSON.stringify([...w.acted])}`);
        assert.ok(w.acted.has("s338,544"), `climbed the handholds: ${JSON.stringify([...w.acted])}`);
        assert.ok(w.ticks < 30, `by the handholds, not round by Taverley: ${String(w.ticks)} ticks`);
    });
});

void worldTest(
    "a route's step is read the same all tick, when it arrives that of the step's own plan; a tile with no way is none",
    async (t) => {
        await staged(radium, {x: 150, y: 655}, async (b) => {
            const ms: string[] = [];
            const route = (what: string, x: number, y: number) => {
                const t0 = performance.now();
                const r = clientView(b.client, b.refs, b.followed).me("route", [x, y]) as Ref;
                ms.push(`${what} ${(performance.now() - t0).toFixed(2)} ms`);
                return r;
            };
            const of = (r: Ref, name: string) => clientView(b.client, b.refs, b.followed).of(r, name, null);
            const up = route("a plan", 138, 1595);
            assert.deepEqual(route("asked again", 138, 1595), up, "the same step, asked again");
            assert.equal(of(up, "kind"), "walk");
            // When it arrives: the ticks from now.
            const ticks = (r: Ref) => (of(r, "arrives") as {tick: number}).tick - b.client.tick;
            const far = ticks(up);
            assert.ok(far > 20, `ticks: ${String(far)}`);
            await radium.next();
            // Standing a tick, it arrives a tick later: the same ticks from now.
            assert.equal(ticks(route("the next tick", 138, 1595)), far, "kept the next tick");
            // A tick asks one tile: each other tile a tick of its own.
            await radium.next();
            const other = ticks(route("another tile", 122, 664));
            assert.ok(other > 0 && other < far, `another tile's ticks: ${String(other)}`);
            await radium.next();
            assert.equal(ticks(up), far, "the first tile's again, its route kept");
            // South Karamja, which the bot has no way to: none.
            await radium.next();
            assert.equal(of(route("no way", 348, 780), "present"), false);
            await radium.next();
            assert.equal(of(route("no way again", 348, 780), "present"), false);
            // Past Shantay's pass, which the bot has no coins to buy, though the desert's way back is free: none.
            await radium.next();
            assert.equal(of(route("one way", 62, 745), "present"), false);
            t.diagnostic(ms.join(", "));
        });
    },
);

void worldTest(
    "in a fight, walkTo walks on along the route, which breaks the fight off once the game lets it",
    async () => {
        // By Seers' willows, where a mugger set beside the bot attacks it, the route to the bank over open ground.
        await staged(radium, {x: 512, y: 443}, async (b) => {
            const s = scriptOf(walker(501, 450), b);
            const fighting = () => (b.client.view?.self.sprite ?? 0) >= 8;
            await radium.attack(b);
            for (let i = 0; i < 20 && !fighting(); i++) await radium.next();
            assert.ok(fighting(), "the mugger attacks");
            const steps: string[] = [];
            for (let i = 0; i < 60 && fighting(); i++) {
                const view = () => clientView(b.client, b.refs, b.followed);
                const kind = view().of(view().me("route", [501, 450]) as Ref, "kind", null) as string;
                const rounds = b.followed.rounds;
                steps.push(`${String(rounds)}:${kind}`);
                assert.equal(kind, "walk", `round ${String(rounds)}: ${steps.join(" ")}`);
                b.step(s, (bytes) => radium.world.send(b.client.conn, bytes));
                await radium.next();
            }
            assert.ok(!fighting(), `out of the fight: ${steps.join(" ")}`);
            assert.ok(
                steps.some((x) => x.endsWith("walk")),
                `broke it off: ${steps.join(" ")}`,
            );
        });
    },
);

void worldTest(
    "an aggressive NPC on a one-wide path's next tile is named by the route, its index and id, and walkTo attacks it",
    async () => {
        // A path one tile wide from (257, 534) to (266, 534), a mugger standing still in it; the bot's levels too high
        // for it to attack. On Radium aggressive NPCs block (npc_blocking 2).
        const high = Object.fromEntries(SKILLS.map((_, i) => [i, 99]));
        const blocker = {x: 262, y: 534};
        const to = {x: 268, y: 534};
        await staged(radium, {x: 255, y: 534, levels: high}, async (b) => {
            const s = scriptOf(walker(to.x, to.y), b);
            const view = () => clientView(b.client, b.refs, b.followed);
            const mugger = () =>
                b.client.view?.npcs.find((n) => n.x === blocker.x && n.y === blocker.y && n.id === MUGGER);
            await radium.world.spawnNpc(MUGGER, blocker.x, blocker.y, 0, 5);
            await radium.next();
            const kinds: string[] = [];
            let blocked = false;
            for (let i = 0; i < 30 && !blocked; i++) {
                const step = view().me("route", [to.x, to.y]) as Ref;
                const kind = view().of(step, "kind", null) as string;
                kinds.push(kind);
                b.step(s, (bytes) => radium.world.send(b.client.conn, bytes));
                if (kind === "npcBlocking") {
                    blocked = true;
                    const m = mugger();
                    assert.ok(m, `the mugger in view: ${kinds.join(" ")}`);
                    const npc = view().of(step, "npc", null) as Ref;
                    assert.equal(b.refs.key(npc.id), `n${String(m.index)}`, "the mugger's index");
                    assert.equal(view().of(npc, "x", null), blocker.x, "a handle on it");
                    assert.deepEqual(view().of(step, "def", null), {def: "npc", id: MUGGER}, "its id");
                    assert.deepEqual(
                        b.run?.sent.map((x) => x.packet.k),
                        ["attack"],
                        "walkTo attacks it",
                    );
                    assert.deepEqual(
                        {x: b.client.view?.self.x, y: b.client.view?.self.y},
                        {x: blocker.x - 1, y: blocker.y},
                        "beside it",
                    );
                }
                await radium.next();
            }
            assert.ok(blocked, kinds.join(" "));
            const w = await walk(radium, b, to, 60);
            assert.ok(w.arrived, "walked on past it");
        });
    },
);

void worldTest(
    "killed mid-walk, walkTo walks on from where the bot comes back once its plan is paid for, saying nothing",
    async (t) => {
        await staged(radium, {x: 160, y: 640}, async (b) => {
            const s = scriptOf(walker(122, 520), b);
            const step = () => b.step(s, (bytes) => radium.world.send(b.client.conn, bytes));
            for (let i = 0; i < 10; i++) {
                step();
                await radium.next();
            }
            await radium.kill(b);
            const at = () => b.client.view?.self ?? {x: 0, y: 0};
            let respawned = -1;
            let walked = -1;
            for (let i = 0; i < 40 && walked < 0; i++) {
                step();
                const lumbridge = at().x < 135 && at().y > 640;
                if (respawned < 0 && lumbridge) respawned = b.client.tick;
                if (respawned >= 0 && b.run?.sent.some((p) => p.packet.k === "walk")) walked = b.client.tick;
                await radium.next();
            }
            t.diagnostic(`respawned at tick ${String(respawned)}, walked at ${String(walked)}`);
            assert.ok(respawned >= 0 && walked >= 0, `respawned ${String(respawned)}, walked ${String(walked)}`);
            // A new plan from there: at most the ticks that save its price (costs.ts `ROUTE_PLAN`).
            assert.ok(walked - respawned <= 4, `walked ${String(walked - respawned)} ticks after the respawn`);
            assert.deepEqual(
                b.log.filter((l) => l.text.startsWith("⚠")).map((l) => l.text),
                [],
                "no warning",
            );
        });
    },
);

void worldTest("without a Shantay pass there is no route into the desert: the script warns and runs on", async () => {
    // Al Kharid's side of the Shantay pass, with the fare of a pass: buying one is a crossing the walker has no steps
    // for, and the gate alone wants one carried, which the walker names.
    const desert = `import {walkTo} from "@fastrsc/library";

export function onTick(): Action {
    return walkTo(62, 740);
}
`;
    await staged(radium, {x: 62, y: 728}, async (b) => {
        await radium.coins(b, 10);
        const s = scriptOf(desert, b);
        for (let ticks = 0; ticks < 10; ticks++) {
            b.step(s, (bytes) => radium.world.send(b.client.conn, bytes));
            await radium.next();
        }
        assert.equal(b.stopped, null);
        assert.deepEqual(
            b.log.filter((l) => l.text.startsWith("No route")).map((l) => l.text),
            ["No route from (62, 728) to (62, 740): lacks Shantay desert pass"],
        );
    });
});

void worldTest("carrying a Shantay pass, walkTo takes the bot through the gate into the desert", async (t) => {
    await staged(radium, {x: 62, y: 728}, async (b) => {
        await radium.edit(b, {
            kind: "spawn",
            to: "inventory",
            item: itemId("Shantay Desert Pass"),
            noted: false,
            amount: 1,
        });
        const w = await walk(radium, b, {x: 62, y: 740}, 120);
        report(t, radium, w);
        assert.ok(w.arrived, `at ${String(b.client.view?.self.x)}, ${String(b.client.view?.self.y)}`);
        assert.equal(held(b, itemId("Shantay Desert Pass")), 0, "the pass spent");
    });
});

void worldTest(
    "a way the bot's account fails is no route, its log line and the trace naming what it lacks",
    async () => {
        // In the witch's house, its quest not begun: the front door, which wants the quest under way, is the only way out.
        const out = `import {walkTo} from "@fastrsc/library";

export function onTick(): Action {
    return walkTo(355, 494);
}
`;
        await staged(radium, {x: 364, y: 494}, async (b) => {
            const s = scriptOf(out, b);
            b.step(s, (bytes) => radium.world.send(b.client.conn, bytes));
            await radium.next();
            assert.equal(b.stopped, null);
            const lacks = "lacks Witch's house at stage 2+";
            assert.deepEqual(
                b.log.filter((l) => l.text.startsWith("No route")).map((l) => l.text),
                [`No route from (364, 494) to (355, 494): ${lacks}`],
            );
            assert.deepEqual(
                b.run?.marks.flatMap((m) => (m.k === "said" ? [m.text] : [])),
                [`no route: ${lacks}`],
            );
        });
    },
);

void worldTest(
    "walkTo falling back from a tile with no route to another walks there a tick later, one new plan a tick",
    async (t) => {
        // By Seers' willows: Crandor, which the walker has no way to, and the bank.
        const fallback = `import {walkTo} from "@fastrsc/library";

export function onTick(): Action {
    return walkTo(418, 630) ?? walkTo(501, 450);
}
`;
        const bank = {x: 501, y: 450};
        let direct = 0;
        await staged(radium, {x: 512, y: 443}, async (b) => {
            const w = await walk(radium, b, bank, 60);
            assert.ok(w.arrived, "walked to the bank");
            direct = w.ticks;
        });
        await staged(radium, {x: 512, y: 443}, async (b) => {
            const s = scriptOf(fallback, b);
            const at = () => b.client.view?.self;
            let ticks = 0;
            for (; ticks < 60 && !(at()?.x === bank.x && at()?.y === bank.y); ticks++) {
                b.step(s, (bytes) => radium.world.send(b.client.conn, bytes));
                assert.equal(b.stopped, null, `stopped at ${String(at()?.x)}, ${String(at()?.y)}`);
                await radium.next();
            }
            t.diagnostic(`${String(ticks)} ticks falling back, ${String(direct)} walking there`);
            assert.deepEqual({x: at()?.x, y: at()?.y}, bank, `fell back to the bank in ${String(ticks)} ticks`);
            assert.ok(ticks <= direct + 2, `${String(ticks)} ticks falling back, ${String(direct)} walking there`);
        });
    },
);

interface Crossed {
    arrived: boolean;
    ticks: number;
    /** The kinds of the packets sent, in order, each once where sent on following ticks. */
    sent: string[];
    /** Where the bot ended, what it sent, and the lines it logged: for a failure's message. */
    told: string;
}

/** The bot walked by `walkTo(to)` until it stands there, at most `max` ticks, the kinds of what it sent kept. */
async function crossed(stage: Stage, b: LabBot, to: {x: number; y: number}, max: number): Promise<Crossed> {
    const s = scriptOf(walker(to.x, to.y), b);
    const at = () => b.client.view?.self;
    const sent: string[] = [];
    let ticks = 0;
    for (; ticks < max && !(at()?.x === to.x && at()?.y === to.y); ticks++) {
        b.step(s, (bytes) => stage.world.send(b.client.conn, bytes));
        for (const x of b.run?.sent ?? []) if (sent.at(-1) !== x.packet.k) sent.push(x.packet.k);
        assert.equal(b.stopped, null, `stopped at ${String(at()?.x)}, ${String(at()?.y)}`);
        await stage.next();
    }
    const where = `at ${String(at()?.x)}, ${String(at()?.y)} after ${String(ticks)} ticks`;
    const told = `${where}; sent ${sent.join(" ")}; ${b.log.map((l) => l.text).join(" | ")}`;
    return {arrived: at()?.x === to.x && at()?.y === to.y, ticks, sent, told};
}

const held = (b: LabBot, id: number) =>
    b.client
        .held()
        .inventory.filter((i) => i.id === id)
        .reduce((n, i) => n + i.amount, 0);

void worldTest(
    "walkTo takes Port Sarim's ship to Karamja: it talks to a sailor, answers his menu and pays the fare",
    async (t) => {
        const coins = itemId("Coins");
        await staged(radium, {x: 268, y: 650, inventory: [{id: coins, amount: 100}]}, async (b) => {
            const w = await crossed(radium, b, {x: 324, y: 713}, 200);
            t.diagnostic(w.told);
            assert.ok(w.arrived, `landed on Karamja: ${w.told}`);
            assert.ok(w.sent.includes("talkTo") && w.sent.includes("answer"), w.told);
            assert.equal(held(b, coins), 70, "paid the fare");
        });
    },
);
