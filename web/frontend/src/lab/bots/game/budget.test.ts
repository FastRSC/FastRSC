// A lab world's bots' buckets (budget.ts, LabWorld.run): a new plan costs its flat price, whatever it plans, and that is
// all the call that buys it costs; a script that asks for another far tile's route every tick gets the plans its bucket
// covers, one in four ticks once it is spent, the others waiting at no cost; one walking toward another of a few goals
// each tick pays each goal's plan once, walking a plan costing nothing; a tick plans one goal, another waiting; a tick that would
// take more than its bucket holds is stopped and undone, and the bot sits out until its bucket holds a whole tick's,
// a route it bought still bought; stopped again in that tick its script stops; and an honest walk arrives. Pooled, the
// bots share the bucket. That a navigator spends no more than its allowance but by a step's whole parts is
// rust-walker's (tests.rs a_script_alternating_goals_every_tick_stays_within_its_share).
import assert from "node:assert/strict";
import {before} from "node:test";
import {BUDGET, CALL_NODE, EARN, HOST_COSTS, ROUTE_PLAN, ROUTE_STEP, STEP} from "../lang/costs.ts";
import {compileModules} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import {lineCosts} from "../lang/code.ts";
import {shown, start} from "../lang/machine.ts";
import type {Handle, Value} from "../lang/value.ts";
import {clientView} from "./facts.ts";
import {UNBOUNDED} from "./walker.ts";
import {Budget, CARRY, cpuText, KINDS, spentIn, summary, TICK_LIMIT, type TickUse} from "./budget.ts";
import {OUT_OF_CPU, type LabBot, type Script, type Setup} from "./lab.ts";
import {bootLabWorld, NO_WORLD, worldTest} from "./nodeWorld.ts";
import {Stage} from "./stage.ts";

/** Four tiles far apart: upstairs in Lumbridge castle, Varrock, Falador and east of Varrock, more than the walker keeps
 * routes to (rust-walker step.rs RECALLED), so that each tick's goal is planned anew. */
const UP = {x: 138, y: 1595};
const GOALS = [UP, {x: 150, y: 504}, {x: 341, y: 544}, {x: 513, y: 440}];

const alternating = `import {walkTo} from "@fastrsc/library";

let turn = 0;

export function onTick(): Action {
    const k = turn % ${String(GOALS.length)};
    turn += 1;
${GOALS.map((g, k) => `    if (k === ${String(k)}) return walkTo(${String(g.x)}, ${String(g.y)});`).join("\n")}
    return done();
}
`;

/** A script asking `bot.route` for a tile far away each tick, another each tick, reading when it arrives. */
// Its command is made before the route is asked: what the tick takes after a plan is a few nodes, within what the
// plan left.
const asking = `let turn = 0;

export function onTick(): Action {
    const wait = idle();
    const i = turn % 40;
    const r = bot.route(100 + i * 10, 450 + (turn % 20) * 5);
    turn += 1;
    return r?.arrives !== undefined ? done() : wait;
}
`;

const honest = `import {walkTo} from "@fastrsc/library";

export function onTick(): Action {
    return walkTo(${String(UP.x)}, ${String(UP.y)});
}
`;

let radium: Stage;
before(async () => {
    if (NO_WORLD) return;
    radium = await Stage.of(await bootLabWorld("radium"));
});
let bots = 0;

function scriptOf(src: string, b: LabBot): Script {
    const r = compileModules(new Map([["script.ts", src]]), "script.ts");
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return {program: r.program, ...start(r.program, hostOf(clientView(b.client, b.refs, b.followed), b.client.realm))};
}

/** `body` with a new bot set up as `setup`. */
async function staged(setup: Omit<Setup, "name">, body: (b: LabBot) => Promise<void>): Promise<void> {
    await several([setup], ([b]) => body(b));
}

/** `body` with a new bot set up as each of `setups`, the world's budget a new one, `pooled` or each bot's own. */
async function several(
    setups: Omit<Setup, "name">[],
    body: (bs: LabBot[]) => Promise<void>,
    pooled = false,
): Promise<void> {
    await radium.act(async () => {
        const bs: LabBot[] = [];
        try {
            for (const setup of setups) bs.push(await radium.join({...setup, name: `Budget${String(++bots)}`}));
            radium.world.budget = new Budget(pooled);
            await body(bs);
        } finally {
            for (const b of bs) radium.leave(b);
        }
    });
}

/**
 * A new plan's price, in units; and what of it is beside the script's run, the call that buys it being charged its own
 * node and cost: the call comes to the price, no more.
 */
const PRICE = ROUTE_PLAN;
const BOUGHT = PRICE - CALL_NODE - HOST_COSTS.route;

/** A script whose every tick takes most of what a tick may: `spin` counts, kept so that each tick runs. */
const burning = `let n = 0;

function spin(): number {
    let k = 0;
    while (k < 2500) k += 1;
    return k;
}

export function onTick(): Action {
    n += spin() > 0 ? 1 : 0;
    return idle();
}
`;

/** The ticks' use, by kind, for a diagnostic. */
const told = (uses: readonly TickUse[]) => {
    const s = summary(uses);
    const kinds = KINDS.map((k) => `${k} ${cpuText(s.mean[k])}`).join(", ");
    return `${String(s.ticks)} ticks: a tick ${kinds}; most ${cpuText(s.most)}; skipped ${String(s.skipped)}, waited ${String(s.waited)}`;
};

/**
 * What every bot's ticks keep to: over the ticks a bot spends what it began with and 42 CPU a tick, and no more; a
 * tick takes no more than a tick may; a skipped tick takes nothing; a tick's new plan costs the flat price, the call
 * that bought it with it, and no tick plans two; and the bucket never owes.
 */
/** The most a tick stopped at its limit shows past it: its last step's cost. Its bucket is charged the limit. */
const LAST_STEP = 60 * STEP;

function within(uses: readonly TickUse[]): void {
    const spent = uses.reduce((n, u) => n + spentIn(u), 0);
    assert.ok(
        spent <= CARRY + uses.length * EARN + uses.filter((u) => !u.skipped).length * LAST_STEP,
        `${String(spent)} spent`,
    );
    for (const u of uses) {
        if (u.skipped) assert.equal(spentIn(u), 0, "a skipped tick takes nothing");
        assert.ok(u.plan === 0 || u.plan === BOUGHT, `a tick's plans cost ${String(u.plan)}`);
        assert.ok(spentIn(u) <= BUDGET + LAST_STEP, `a tick took ${cpuText(spentIn(u))}`);
        assert.ok(u.saved >= 0 && u.saved <= CARRY && u.cap === CARRY);
        assert.equal(u.all, spentIn(u), "no other bot's ticks");
    }
}

/**
 * A script after a new far tile every tick: two plans from its full bucket, then one each four ticks less what its
 * ticks take, the rest waiting.
 */
function rationed(uses: readonly TickUse[]): void {
    within(uses);
    const plans = uses.filter((u) => u.plan > 0).length;
    // What the ticks earned less what their scripts took beside the plans.
    const script = uses.reduce((n, u) => n + spentIn(u) - u.plan, 0);
    const paid = Math.floor((CARRY + uses.length * EARN - script) / PRICE);
    assert.ok(plans >= paid - 3 && plans <= paid, `${String(plans)} plans, ${String(paid)} paid for`);
    assert.ok(summary(uses).waited > uses.length / 2, "the goals it cannot pay for wait");
    assert.equal(summary(uses).skipped, 0, "a plan waits for its price: no tick is skipped for it");
    assert.ok(!uses.some((u) => u.out), "nor stopped");
    // A tick whose plan waited is charged its script alone.
    for (const u of uses) if (u.waited && u.plan === 0) assert.ok(spentIn(u) < EARN);
}

void worldTest("a script walking toward another of four far goals every tick pays each goal's plan once", async (t) => {
    await staged({x: 150, y: 655}, async (b) => {
        const s = scriptOf(alternating, b);
        let [plans, waited, spent] = [0, 0, 0];
        for (let k = 0; k < 200; k++) {
            radium.world.run(new Map([[b, s]]));
            assert.equal(b.stopped, null);
            await radium.next();
            const u = b.uses.at(-1);
            assert.ok(u);
            plans += u.plan / BOUGHT;
            waited += u.waited ? 1 : 0;
            spent += spentIn(u);
            assert.ok(u.saved >= 0, "the bucket never owes");
        }
        within(b.uses);
        // A route is kept for each goal (api.ts ROUTES_KEPT), and walking one is free: four plans, each once the
        // bucket covers it, and nothing for walking from then on.
        assert.equal(plans, GOALS.length, "a plan a goal");
        assert.ok(waited > 0, "the bucket spent, a plan waits");
        assert.equal(summary(b.uses).skipped, 0);
        assert.equal(summary(b.uses).mean.plan, 0, "the last 120 ticks plan nothing");
        assert.ok(spent <= CARRY + 200 * EARN);
        t.diagnostic(told(b.uses));
    });
});

void worldTest("a script asking for a far route a tick pays 168 CPU for a new plan, the call and all", async (t) => {
    await staged({x: 150, y: 655}, async (b) => {
        const s = scriptOf(asking, b);
        for (let k = 0; k < 60; k++) {
            radium.world.run(new Map([[b, s]]));
            assert.equal(b.stopped, null);
            await radium.next();
        }
        rationed(b.uses);
        // A new bot's bucket is full: its first tick's plan. The call that bought it costs the price and no more:
        // no step's charge and no call's on top.
        const [first, second] = b.uses;
        assert.equal(first.plan, BOUGHT, "the first tick's new plan");
        assert.ok(first.host < ROUTE_STEP, `the buying tick's answers cost ${String(first.host)}`);
        assert.ok(spentIn(first) > PRICE && spentIn(first) < PRICE + 100 * STEP, cpuText(spentIn(first)));
        assert.equal(second.plan, BOUGHT, "and its second's: 336 CPU, less two ticks' script");
        t.diagnostic(told(b.uses));
    });
});

/** Whether `b` sits out, as it is now. */
const out = (b: LabBot): boolean => b.out;

/** `n` ticks of `b` running `s`. */
async function ticks(b: LabBot, s: Script, n: number): Promise<void> {
    for (let k = 0; k < n; k++) {
        radium.world.run(new Map([[b, s]]));
        await radium.next();
    }
}

void worldTest(
    "a tick that would take more than its bucket holds is stopped and undone, and the bot sits out to 336 CPU",
    async (t) => {
        await staged({x: 150, y: 655}, async (b) => {
            const s = scriptOf(burning, b);
            const n = () => shown(s.state)["script.ts#n"];
            // A full bucket covers the first tick, some 210 CPU.
            await ticks(b, s, 1);
            const took = spentIn(b.uses[0]);
            assert.ok(took > 4 * EARN && took < 6 * EARN, `a tick takes ${cpuText(took)}`);
            assert.equal(n(), "1");
            const left = b.uses[0].saved;
            assert.equal(left, CARRY - took);
            // The second has what is left and 42 CPU: stopped there, what it took spent, nothing sent, nothing written.
            await ticks(b, s, 1);
            const stopped = b.uses[1];
            assert.ok(stopped.out && !stopped.skipped);
            assert.equal(stopped.saved, 0, "what the tick took until it was stopped, and the bucket never owes");
            assert.ok(spentIn(stopped) >= left + EARN && spentIn(stopped) < left + EARN + 20 * STEP);
            assert.equal(n(), "1", "its variables as before the tick");
            assert.ok(b.run?.over);
            assert.deepEqual(b.run.sent, []);
            assert.equal(b.run.error?.message, OUT_OF_CPU);
            assert.equal(b.stopped, null);
            assert.ok(b.out);
            // It sits out until its bucket holds a whole tick's: eight ticks' earnings.
            await ticks(b, s, 7);
            assert.ok(b.uses.slice(2).every((u) => u.out && u.skipped && spentIn(u) === 0));
            assert.equal(b.uses.at(-1)?.saved, 7 * EARN);
            assert.equal(n(), "1");
            await ticks(b, s, 1);
            const resumed = b.uses.at(-1);
            assert.ok(resumed && !resumed.out && !resumed.skipped, "run again at eight");
            assert.equal(n(), "2");
            assert.ok(!b.out);
            assert.equal(b.log.filter((l) => l.text.includes(OUT_OF_CPU)).length, 1);
            assert.ok(!b.log.some((l) => l.text.includes("Bucket empty")));
            // And so on: it never stops for good, and never owes.
            await ticks(b, s, 70);
            assert.equal(b.stopped, null);
            within(b.uses);
            assert.equal(Number(n()), b.uses.filter((u) => !u.skipped && !u.out).length);
            t.diagnostic(told(b.uses));
        });
    },
);

void worldTest("stopped again in the tick it runs again with 336 CPU, a script stops for good", async () => {
    const endless = `let n = 0;

export function onTick(): Action {
    n += 1;
    let k = 0;
    while (k < 100000) k += 1;
    return idle();
}
`;
    await staged({x: 150, y: 655}, async (b) => {
        const s = scriptOf(endless, b);
        await ticks(b, s, 1);
        assert.ok(b.uses[0].out && b.out, "stopped at 336 CPU, the first time");
        assert.equal(b.uses[0].saved, 0);
        assert.equal(b.stopped, null);
        await ticks(b, s, 7);
        assert.equal(b.stopped, null);
        assert.ok(b.uses.slice(1).every((u) => u.out && u.skipped));
        await ticks(b, s, 1);
        assert.equal(b.stopped, "Error: More than 8 shares of work in one tick: a loop that never ends?");
        assert.equal(shown(s.state)["script.ts#n"], "0", "no tick of it ran");
        within(b.uses);
    });
});

void worldTest("a route bought in a tick that is stopped stays bought: the same goal is no new plan", async () => {
    const dear = `let n = 0;

function spin(): number {
    let k = 0;
    while (k < 2500) k += 1;
    return k;
}

export function onTick(): Action {
    const r = bot.route(${String(GOALS[1].x)}, ${String(GOALS[1].y)});
    n += spin() > 0 ? 1 : 0;
    return r !== undefined ? idle() : done();
}
`;
    await staged({x: 150, y: 655}, async (b) => {
        const s = scriptOf(dear, b);
        // 336 CPU: the route's 168, then the script's 210. Stopped, the route paid for.
        await ticks(b, s, 1);
        const [first] = b.uses;
        assert.ok(first.out && first.plan === BOUGHT && first.saved === 0);
        assert.equal(shown(s.state)["script.ts#n"], "0");
        // The line that asked has the route's price, 168 CPU, in the stopped tick's costs too.
        const src = dear.split("\n");
        const line = lineCosts(dear, b.run ?? assert.fail("no run"), 0).find((c) => src[c.line].includes("bot.route("));
        assert.ok(line && line.units >= PRICE && line.units < PRICE + 30 * STEP, cpuText(line?.units ?? 0));
        assert.equal(cpuText(line.units), "168 CPU");
        await ticks(b, s, 8);
        const again = b.uses.at(-1);
        assert.ok(again && !again.out && !again.skipped && again.plan === 0, "run again: no new plan");
        assert.equal(shown(s.state)["script.ts#n"], "1");
        assert.equal(b.uses.filter((u) => u.plan > 0).length, 1);
        within(b.uses);
    });
});

void worldTest(
    "bot.route keeps a tile's plan and plans one tile a tick: again its answer, another that needs a plan a wait",
    async () => {
        // By the willows: no route to Crandor, which the walker has no way to, and one to tiles east of Varrock's
        // gate, each past the 40 steps the walker walks with no plan.
        await staged({x: 512, y: 446}, async (b) => {
            const far = [418, 630];
            const [near, nearer, nearest, fourth] = [
                [560, 470],
                [556, 465],
                [554, 462],
                [559, 467],
            ];
            // The host asked outright, no tick's budget behind it: its navigators unbounded.
            let bought = false;
            b.budget({allow: () => UNBOUNDED - 1, spent: (priced) => (bought ||= priced > 0)});
            let host = hostOf(clientView(b.client, b.refs, b.followed), "radium");
            let charged = 0;
            let fault: string | null = null;
            const meter = () =>
                host.meter?.({
                    left: () => BUDGET,
                    charge: (u) => (charged += u),
                    fault: (m) => (fault ??= m),
                });
            // A step's charge: ROUTE_STEP and the walker's work in it (costs.ts `routeStepUnits`), the call held to a plan's
            // price.
            const STEP = "ROUTE_STEP and the walker's work";
            const answer = (v: Value) => {
                const step = charged >= ROUTE_STEP && charged + CALL_NODE + HOST_COSTS.route <= ROUTE_PLAN;
                const r = {routed: v !== undefined, charged: step ? STEP : charged, fault, bought};
                charged = 0;
                fault = null;
                bought = false;
                return {...r, kind: v === undefined ? null : host.member(v as Handle, "kind", null)};
            };
            const asked = (tile: number[]) => {
                meter();
                return answer(host.bot("route", tile));
            };
            const tick = async () => {
                await radium.next();
                host = hostOf(clientView(b.client, b.refs, b.followed), "radium");
            };
            // A step that buys a plan is charged the plan's price by its world (LabWorld.run), and no step's charge.
            const planned = {routed: true, charged: 0, fault: null, bought: true, kind: "walk"};
            const again = {routed: true, charged: 0, fault: null, bought: false, kind: "walk"};
            const stepped = {routed: true, charged: STEP, fault: null, bought: false, kind: "walk"};
            const waits = {routed: true, charged: STEP, fault: null, bought: false, kind: "wait"};
            const none = {routed: false, charged: 0, fault: null, bought: true, kind: null};
            const kept = {routed: false, charged: 0, fault: null, bought: false, kind: null};

            assert.deepEqual(asked(near), planned, "a new plan");
            assert.deepEqual(asked(near), again, "asked again this tick");
            assert.deepEqual(asked(nearer), waits, "a second tile that needs a plan: a wait");
            assert.deepEqual(asked(far), waits, "no route needs a plan too: a wait");
            assert.deepEqual(asked(nearer), {...waits, charged: 0}, "the wait again this tick");
            await tick();
            assert.deepEqual(asked(near), stepped, "its plan kept: stepped, no new plan");
            assert.deepEqual(asked(far), none, "no route, a new plan");
            assert.deepEqual(asked(nearer), waits, "waits on: the tick's plan was another's");
            await tick();
            assert.deepEqual(asked(far), kept, "no route kept: the bot has not moved");
            assert.deepEqual(asked(nearer), planned, "the tile that waited, planned beside a kept no route");
            await tick();
            assert.deepEqual(asked(nearest), planned, "the fourth tile kept");
            assert.deepEqual(asked(near), stepped, "a kept plan beside this tick's new one");
            await tick();
            assert.deepEqual(asked(fourth), planned, "a fifth: the least recently asked, Crandor, dropped");
            await tick();
            assert.deepEqual(asked(far), none, "dropped: planned again");
            assert.deepEqual(asked(fourth), stepped, "and the fifth still kept");
            assert.equal(b.stopped, null);
        });
    },
);

void worldTest("a script asks two tiles' routes in a tick: the second waits a tick for its plan", async () => {
    const twice = `let waits = 0;
let walks = 0;

export function onTick(): Action {
    const first = bot.route(560, 470);
    const second = bot.route(556, 465);
    if (second?.kind == "wait") waits++;
    if (second?.kind == "walk") walks++;
    return first ? idle() : done();
}
`;
    await staged({x: 512, y: 446}, async (b) => {
        const s = scriptOf(twice, b);
        for (let t = 0; t < 3; t++) {
            radium.world.run(new Map([[b, s]]));
            assert.equal(b.stopped, null);
            await radium.next();
        }
        assert.deepEqual([shown(s.state)["script.ts#waits"], shown(s.state)["script.ts#walks"]], ["1", "2"]);
        assert.equal(b.uses.filter((u) => u.plan > 0).length, 2, "a plan a tick");
    });
});

void worldTest("a walker moved off its route walks on from where it is put, at no new price", async (t) => {
    const goal = GOALS[1];
    const walk = `import {walkTo} from "@fastrsc/library";

export function onTick(): Action {
    return walkTo(${String(goal.x)}, ${String(goal.y)});
}
`;
    await staged({x: 150, y: 655}, async (b) => {
        const s = scriptOf(walk, b);
        const at = () => b.client.view?.self;
        let [ticks, plans] = [0, 0];
        for (; ticks < 400 && !(at()?.x === goal.x && at()?.y === goal.y); ticks++) {
            // Put among the goblins west of the road, some thirty tiles off the route, then a few tiles aside.
            if (ticks === 15) await radium.teleport(b, 116, 636);
            if (ticks === 40) await radium.teleport(b, (at()?.x ?? 0) + 2, at()?.y ?? 0);
            radium.world.run(new Map([[b, s]]));
            assert.equal(b.stopped, null);
            await radium.next();
            plans += (b.uses.at(-1)?.plan ?? 0) / BOUGHT;
        }
        assert.deepEqual({x: at()?.x, y: at()?.y}, goal, `arrived in ${String(ticks)} ticks`);
        assert.equal(plans, 1, "the first tick's plan, and none for being moved");
        t.diagnostic(`${String(ticks)} ticks`);
    });
});

void worldTest("an honest walk arrives, its one plan 168 CPU", async (t) => {
    await staged({x: 150, y: 655}, async (b) => {
        const s = scriptOf(honest, b);
        const at = () => b.client.view?.self;
        let ticks = 0;
        for (; ticks < 300 && !(at()?.x === UP.x && at()?.y === UP.y); ticks++) {
            radium.world.run(new Map([[b, s]]));
            assert.equal(b.stopped, null);
            await radium.next();
        }
        assert.deepEqual({x: at()?.x, y: at()?.y}, UP, `arrived upstairs in ${String(ticks)} ticks`);
        within(b.uses);
        assert.equal(
            b.uses.reduce((n, u) => n + u.plan, 0),
            BOUGHT,
            "one new plan",
        );
        assert.equal(summary(b.uses).skipped, 0);
        assert.equal(b.uses[0].plan, BOUGHT, "planned in its first tick");
        assert.ok(radium.world.budget.saved(b) > CARRY - EARN, "its bucket full again on the way");
        t.diagnostic(`${String(ticks)} ticks; ${told(b.uses)}`);
    });
});

/** A script that does nothing. */
const idling = `export function onTick(): Action {
    return idle();
}
`;

void worldTest(
    "each bot's bucket is its own: one sitting out runs again at its own 336 CPU, whatever others spend",
    async () => {
        await several(
            [
                {x: 150, y: 655},
                {x: 152, y: 655},
                {x: 154, y: 655},
            ],
            async ([a, b, c]) => {
                const scripts = new Map([
                    [a, scriptOf(burning, a)],
                    [b, scriptOf(burning, b)],
                    [c, scriptOf(idling, c)],
                ]);
                // The idle one's ticks begin later: its bucket is as a new bot's until then.
                for (let k = 0; k < 2; k++) {
                    radium.world.run(new Map([...scripts].slice(0, 2)));
                    await radium.next();
                }
                assert.ok(a.out && b.out);
                assert.equal(radium.world.budget.saved(c), CARRY, "a bot not yet run: full");
                for (let k = 0; k < 8; k++) {
                    radium.world.run(scripts);
                    await radium.next();
                    for (const x of [a, b, c]) {
                        const u = x.uses.at(-1);
                        assert.ok(u?.cap === CARRY && u.saved >= 0 && u.saved <= CARRY);
                    }
                }
                assert.ok(!out(a) && !out(b), "each at its own 336 CPU");
                assert.ok(a.uses.slice(2, 9).every((u) => u.out && u.skipped));
                assert.equal(
                    a.uses.at(-1)?.all,
                    spentIn(a.uses.at(-1) ?? assert.fail()) * 2 + spentIn(c.uses.at(-1) ?? assert.fail()),
                );
                // One stopped while the others run on: its bucket is kept as it was, and earns nothing.
                const kept = radium.world.budget.saved(a);
                for (let k = 0; k < 5; k++) {
                    radium.world.run(new Map([...scripts].slice(1)));
                    await radium.next();
                }
                assert.equal(radium.world.budget.saved(a), kept);
                radium.world.run(scripts);
                await radium.next();
                assert.ok(radium.world.budget.saved(a) <= kept + EARN, "its tick's earnings, and no more");
            },
        );
    },
);

void worldTest("pooled, a second bot's first plan is paid at once from what the first bot saved", async () => {
    await several(
        [
            {x: 150, y: 655},
            {x: 152, y: 655},
        ],
        async ([saver, walker]) => {
            const saving = scriptOf(idling, saver);
            await ticks(saver, saving, 10);
            const budget = radium.world.budget;
            assert.equal(saver.uses.at(-1)?.cap, CARRY);
            const saved = budget.saved(saver);
            assert.ok(saved > CARRY - EARN, "the first bot's bucket full");
            const scripts = new Map([
                [saver, saving],
                [walker, scriptOf(honest, walker)],
            ]);
            radium.world.run(scripts);
            await radium.next();
            const [first, other] = [walker.uses[0], saver.uses.at(-1)];
            assert.ok(other);
            assert.equal(first.plan, BOUGHT, "planned in its first tick");
            assert.ok(!first.waited && !first.skipped);
            assert.equal(first.cap, 2 * CARRY, "two bots' cap");
            assert.equal(first.all, spentIn(first) + spentIn(other), "the two bots' tick together");
            assert.equal(other.all, first.all);
            assert.equal(budget.saved(saver), saved + 2 * EARN - first.all, "84 CPU earned, the tick's work spent");
            // The walker stops: the cap is one bot's again, and what the bucket held past it is lost.
            for (let k = 0; k < 12; k++) {
                radium.world.run(scripts);
                await radium.next();
            }
            assert.ok(budget.saved(saver) > CARRY);
            await ticks(saver, saving, 1);
            assert.ok(budget.saved(saver) <= CARRY, "lost once the tick it did not run in is over");
            await ticks(saver, saving, 1);
            assert.equal(saver.uses.at(-1)?.cap, CARRY);
        },
        true,
    );
});

void worldTest("pooled, a bot sitting out runs again only when the bucket holds 336 CPU at its turn", async (t) => {
    await several(
        [
            {x: 150, y: 655},
            {x: 152, y: 655},
            {x: 154, y: 655},
        ],
        async ([a, b, c]) => {
            const spending = `let n = 0;

export function onTick(): Action {
    n += 1;
    let k = 0;
    while (k < 600) k += 1;
    return idle();
}
`;
            // One taking 210 CPU a tick beside two taking over 42 CPU each: the three's first tick has 126 CPU, and the
            // dear one's is stopped.
            const scripts = new Map([
                [a, scriptOf(burning, a)],
                [b, scriptOf(spending, b)],
                [c, scriptOf(spending, c)],
            ]);
            radium.world.run(scripts);
            await radium.next();
            assert.ok(a.out && !b.out && !c.out);
            // The others take most of the 126 CPU a tick: it sits out while the bucket holds less than 336 CPU
            // at its turn, far longer than the three ticks the earnings alone would take.
            let sat = 0;
            for (; sat < 200 && out(a); sat++) {
                radium.world.run(scripts);
                await radium.next();
                const u = a.uses.at(-1) ?? assert.fail();
                if (u.skipped) assert.ok(u.out && u.saved < TICK_LIMIT, `sat out with ${cpuText(u.saved)} at its turn`);
                else assert.ok(u.saved + spentIn(u) >= TICK_LIMIT, `ran again with ${cpuText(u.saved + spentIn(u))}`);
                for (const x of [a, b, c]) assert.ok((x.uses.at(-1)?.saved ?? 0) >= 0);
            }
            assert.ok(!out(a) && sat > 8, `ran again after ${String(sat)} ticks`);
            assert.equal(a.stopped, null);
            t.diagnostic(`ran again after ${String(sat)} ticks`);
        },
        true,
    );
});
