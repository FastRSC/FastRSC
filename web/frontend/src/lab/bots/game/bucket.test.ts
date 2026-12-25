// A lab run's bots' buckets, as the engine keeps them (bot-lang-rs/engine fleet.rs `Bucket`) and the lab shows them
// (LabBot.uses): a new plan costs its flat price, whatever it plans, and that is all the call that buys it costs; a
// script that asks for another far tile's route every tick gets the plans its bucket covers, the others waiting; one
// walking toward another of a few goals each tick pays each goal's plan once, walking a plan costing nothing; a tick
// plans one goal, another waiting; a tick that would take more than its bucket holds is stopped and undone, and the bot
// sits out until its bucket holds a whole tick's, a route it bought still bought; stopped again in that tick its script
// stops; an honest walk arrives; and each bot's bucket is its own.
import assert from "node:assert/strict";
import {BUDGET, CALL_NODE, EARN, HOST_COSTS, ROUTE_PLAN, STEP, TICK_FEE} from "../lang/costs.ts";
import {lineCosts} from "../lang/code.ts";
import {CARRY, cpuText, KINDS, spentIn, summary, TICK_LIMIT, type TickUse} from "./cpu.ts";
import {nodeWorldSource, worldTest} from "./nodeWorld.ts";
import {LabSession, OUT_OF_CPU, type LabBot} from "./session.ts";

/** Four tiles far apart: upstairs in Lumbridge castle, Varrock, Falador and east of Varrock. */
const UP = {x: 138, y: 1595};
const GOALS = [UP, {x: 150, y: 504}, {x: 341, y: 544}, {x: 513, y: 440}];
/** Where the bots start: south of Lumbridge. */
const START = {x: 150, y: 655};

/** `body` with its scriptConfig starting the bot at `at`. */
const at = (body: string, tile = START) =>
    `${body}\nexport const scriptConfig = {lab: {start: {x: ${String(tile.x)}, y: ${String(tile.y)}}}};\n`;

const alternating = at(`let turn = 0;

export function onTick(): Action {
    const k = turn % ${String(GOALS.length)};
    turn += 1;
${GOALS.map((g, k) => `    if (k === ${String(k)}) return bot.walkTo(${String(g.x)}, ${String(g.y)});`).join("\n")}
    return done();
}
`);

/** A script asking `bot.route` for a tile far away each tick, another each tick, reading its step. */
// A new plan leaves its tick nothing past its price, and the script reads its answer after it: a tick that has the
// price but not that waits for the next.
const asking = at(`let turn = 0;

export function onTick(): Action {
    const wait = idle();
    if (!bot.cpu.remaining(503000) && bot.cpu.remaining(500000)) return wait;
    const i = turn % 40;
    const r = bot.route(100 + i * 10, 450 + (turn % 20) * 5);
    turn += 1;
    return r?.kind === "walk" ? wait : idle();
}
`);

/** Varrock's square, all of it on the ground floor. */
const VARROCK = GOALS[1];

const honest = at(`export function onTick(): Action {
    return bot.walkTo(${String(VARROCK.x)}, ${String(VARROCK.y)});
}
`);

/** A script whose every tick takes most of what a tick may: `spin` counts, kept so that each tick runs. */
const burning = at(`let n = 0;

function spin(): number {
    let k = 0;
    while (k < 2500) k += 1;
    return k;
}

export function onTick(): Action {
    n += spin() > 0 ? 1 : 0;
    return idle();
}
`);

const idling = at(`export function onTick(): Action {
    return idle();
}
`);

/**
 * A new plan's price, in units; and what of it is beside the script's run, the call that buys it being charged its own
 * node and cost: the call comes to the price, no more.
 */
const PRICE = ROUTE_PLAN;
const BOUGHT = PRICE - CALL_NODE - HOST_COSTS.route;
/** The most a tick stopped at its limit shows past it: its last step's cost. Its bucket is charged the limit. */
const LAST_STEP = 60 * STEP;

/** A run of radium's world of a bot a script, each named by its key, from seed 1. */
async function run(scripts: Record<string, string>): Promise<LabSession> {
    const files = new Map(Object.entries(scripts).map(([name, src]) => [`${name}.ts`, src]));
    return LabSession.start(nodeWorldSource("radium"), {
        seed: "1",
        files,
        bots: Object.keys(scripts).map((name) => ({name, entry: `${name}.ts`})),
    });
}

/** The bot named `name` of `s`. */
function bot(s: LabSession, name: string): LabBot {
    return s.bot(name) ?? assert.fail(`no bot ${name}`);
}

/** `n` ticks of `s`, none of its bots' scripts stopped unless `stops`. */
async function ticks(s: LabSession, n: number, stops = false): Promise<void> {
    for (let k = 0; k < n; k++) {
        await s.step();
        if (!stops) for (const b of s.bots) assert.equal(b.stopped, null, `${b.name} stopped`);
    }
}

/** The ticks' use, by kind, for a diagnostic. */
const told = (uses: readonly TickUse[]) => {
    const s = summary(uses);
    const kinds = KINDS.map((k) => `${k} ${cpuText(s.mean[k])}`).join(", ");
    return `${String(s.ticks)} ticks: a tick ${kinds}; most ${cpuText(s.most)}; skipped ${String(s.skipped)}`;
};

/**
 * What every bot's ticks keep to: over the ticks a bot spends what it began with and 125,000 CPU a tick, and no more; a
 * tick takes no more than a tick may; a skipped tick takes nothing; a tick's new plan costs the flat price, the call
 * that bought it with it, and no tick plans two; and the bucket never owes.
 */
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
    }
}

void worldTest("a script walking toward another of four far goals every tick pays each goal's plan once", async (t) => {
    const s = await run({Walker: alternating});
    const b = bot(s, "Walker");
    let [plans, skipped] = [0, 0];
    for (let k = 0; k < 200; k++) {
        await ticks(s, 1);
        const u = b.uses.at(-1) ?? assert.fail("no tick");
        plans += u.plan / BOUGHT;
        skipped += u.skipped ? 1 : 0;
    }
    within(b.uses);
    // A route is kept for each goal (costs.ts ROUTES_KEPT), and walking one is free: four plans, each once the bucket
    // covers it, and nothing for walking from then on.
    assert.equal(plans, GOALS.length, "a plan a goal");
    assert.equal(skipped, 0, "a plan waits for its price: no tick is skipped for it");
    assert.equal(summary(b.uses.slice(-100)).mean.plan, 0, "the last 100 ticks plan nothing");
    t.diagnostic(told(b.uses));
    s.close();
});

void worldTest("a script asking a far route a tick pays 500,000 CPU for a new plan, the call and all", async (t) => {
    const s = await run({Asker: asking});
    await ticks(s, 60);
    const uses = bot(s, "Asker").uses;
    within(uses);
    // Two plans from its full bucket, then those its earnings pay for less what its ticks take, the rest waiting.
    const plans = uses.filter((u) => u.plan > 0).length;
    const script = uses.reduce((n, u) => n + spentIn(u) - u.plan, 0);
    const paid = Math.floor((CARRY + uses.length * EARN - script) / PRICE);
    assert.ok(plans >= paid - 3 && plans <= paid, `${String(plans)} plans, ${String(paid)} paid for`);
    assert.ok(plans < uses.length / 2, "the goals it cannot pay for wait");
    assert.equal(summary(uses).skipped, 0, "a plan waits for its price: no tick is skipped for it");
    assert.ok(!uses.some((u) => u.out), "nor stopped");
    // A new bot's bucket is full: its first tick's plan. The call that bought it costs the price and, the tick's
    // first, the tick's fee, and no more.
    const [first, second] = uses;
    assert.equal(first.plan, BOUGHT, "the first tick's new plan");
    const priced = PRICE + TICK_FEE;
    assert.ok(spentIn(first) > priced && spentIn(first) < priced + 100 * STEP, cpuText(spentIn(first)));
    assert.equal(second.plan, BOUGHT, "and its second's: 1,000,000 CPU, less two ticks' script");
    t.diagnostic(told(uses));
    s.close();
});

void worldTest(
    "a tick that would take more than its bucket holds is stopped and undone, and the bot sits out to 1,000,000 CPU",
    async (t) => {
        const s = await run({Burner: burning});
        const b = bot(s, "Burner");
        const n = () => b.state["Burner.ts#n"];
        // A full bucket covers the first tick, some 630,000 CPU.
        await ticks(s, 1);
        const took = spentIn(b.uses[0]);
        assert.ok(took > 4 * EARN && took < 6 * EARN, `a tick takes ${cpuText(took)}`);
        assert.equal(n(), "1");
        const left = b.uses[0].saved;
        assert.equal(left, CARRY - took);
        // The second has what is left and 125,000 CPU: stopped there, what it took spent, nothing sent, nothing written.
        await ticks(s, 1);
        const stopped = b.uses[1];
        assert.ok(stopped.out && !stopped.skipped);
        assert.equal(stopped.saved, 0, "what the tick took until it was stopped, and the bucket never owes");
        assert.ok(spentIn(stopped) >= left + EARN && spentIn(stopped) < left + EARN + 20 * STEP);
        assert.equal(n(), "1", "its variables as before the tick");
        assert.ok(b.run?.over);
        assert.deepEqual(b.run.sent, []);
        assert.equal(b.stopped, null);
        // It sits out until its bucket holds a whole tick's: eight ticks' earnings.
        await ticks(s, 7);
        assert.ok(b.uses.slice(2).every((u) => u.out && u.skipped && spentIn(u) === 0));
        assert.equal(b.uses.at(-1)?.saved, 7 * EARN);
        assert.equal(n(), "1");
        await ticks(s, 1);
        const resumed = b.uses.at(-1);
        assert.ok(resumed && !resumed.out && !resumed.skipped, "run again at eight");
        assert.equal(n(), "2");
        assert.equal(b.log.filter((l) => l.text.includes(OUT_OF_CPU)).length, 1);
        // And so on: it never stops for good, and never owes.
        await ticks(s, 70);
        within(b.uses);
        assert.equal(Number(n()), b.uses.filter((u) => !u.skipped && !u.out).length);
        t.diagnostic(told(b.uses));
        s.close();
    },
);

void worldTest("stopped again in the tick it runs again with 1,000,000 CPU, a script stops for good", async () => {
    const endless = at(`let n = 0;

export function onTick(): Action {
    n += 1;
    let k = 0;
    while (k < 100000) k += 1;
    return idle();
}
`);
    const s = await run({Endless: endless});
    const b = bot(s, "Endless");
    await ticks(s, 1);
    assert.ok(b.uses[0].out, "stopped at 1,000,000 CPU, the first time");
    assert.equal(b.uses[0].saved, 0);
    assert.equal(b.stopped, null);
    await ticks(s, 7);
    assert.ok(b.uses.slice(1).every((u) => u.out && u.skipped));
    await ticks(s, 1, true);
    assert.equal(b.stopped, "Error: More than 8 shares of work in one tick: a loop that never ends?");
    assert.equal(b.state["Endless.ts#n"], "0", "no tick of it ran");
    within(b.uses);
    s.close();
});

void worldTest("a route bought in a tick that is stopped stays bought: the same goal is no new plan", async () => {
    const dear = at(`let n = 0;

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
`);
    const s = await run({Dear: dear});
    const b = bot(s, "Dear");
    // 1,000,000 CPU: the route's 500,000, then the script's 630,000. Stopped, the route paid for.
    await ticks(s, 1);
    const [first] = b.uses;
    assert.ok(first.out && first.plan === BOUGHT && first.saved === 0);
    assert.equal(b.state["Dear.ts#n"], "0");
    // The line that asked has the route's price, 500,000 CPU, and the tick's fee, as the tick's first call, in the
    // stopped tick's costs too.
    const src = dear.split("\n");
    const line = lineCosts(dear, b.run ?? assert.fail("no run"), 0).find((c) => src[c.line].includes("bot.route("));
    const priced = PRICE + TICK_FEE;
    assert.ok(line && line.units >= priced && line.units < priced + 30 * STEP, cpuText(line?.units ?? 0));
    assert.match(cpuText(line.units - TICK_FEE), /^500,\d{3} CPU$/);
    await ticks(s, 8);
    const again = b.uses.at(-1);
    assert.ok(again && !again.out && !again.skipped && again.plan === 0, "run again: no new plan");
    assert.equal(b.state["Dear.ts#n"], "1");
    assert.equal(b.uses.filter((u) => u.plan > 0).length, 1);
    within(b.uses);
    s.close();
});

void worldTest("a script asks two tiles' routes in a tick: the second waits a tick for its plan", async () => {
    // From the willows east of Varrock to Falador and Varrock: each tile past the steps the walker walks with no plan.
    const twice = at(
        `let waits = 0;
let walks = 0;

export function onTick(): Action {
    const first = bot.route(${String(GOALS[2].x)}, ${String(GOALS[2].y)});
    const second = bot.route(${String(GOALS[1].x)}, ${String(GOALS[1].y)});
    if (second?.kind == "wait") waits++;
    if (second?.kind == "walk") walks++;
    return first ? idle() : done();
}
`,
        {x: 512, y: 446},
    );
    const s = await run({Twice: twice});
    const b = bot(s, "Twice");
    await ticks(s, 3);
    assert.deepEqual([b.state["Twice.ts#waits"], b.state["Twice.ts#walks"]], ["1", "2"]);
    assert.equal(b.uses.filter((u) => u.plan > 0).length, 2, "a plan a tick");
    s.close();
});

void worldTest("a walker moved off its route walks on from where it is put, at no new price", async (t) => {
    const goal = GOALS[1];
    const walk = at(`export function onTick(): Action {
    return bot.walkTo(${String(goal.x)}, ${String(goal.y)});
}
`);
    const s = await run({Walker: walk});
    const b = bot(s, "Walker");
    const here = () => b.report?.at ?? [0, 0];
    const arrived = () => here()[0] === goal.x && here()[1] === goal.y;
    let [n, plans, edits] = [0, 0, 0];
    for (; n < 400 && !arrived(); n++) {
        // Put among the goblins west of the road, some thirty tiles off the route, then a few tiles aside.
        const to = n === 15 ? {x: 116, y: 636} : n === 40 ? {x: here()[0] + 2, y: here()[1]} : null;
        if (to) s.input({k: "character", name: "Walker", n: ++edits, edit: {kind: "location", ...to}});
        await s.step();
        assert.equal(b.stopped, null);
        plans += (b.uses.at(-1)?.plan ?? 0) / BOUGHT;
    }
    assert.ok(arrived(), `arrived in ${String(n)} ticks`);
    assert.deepEqual(
        s.answers("Walker").map((a) => a.refused),
        [null, null],
        "both moves made",
    );
    assert.equal(plans, 1, "the first tick's plan, and none for being moved");
    t.diagnostic(`${String(n)} ticks`);
    s.close();
});

void worldTest("an honest walk arrives, its one plan 500,000 CPU", async (t) => {
    const s = await run({Walker: honest});
    const b = bot(s, "Walker");
    await ticks(s, 1);
    assert.equal(b.uses[0].plan, BOUGHT, "planned in its first tick");
    const arrived = () => b.report?.at[0] === VARROCK.x && b.report.at[1] === VARROCK.y;
    let [n, plans] = [0, b.uses[0].plan];
    for (; n < 400 && !arrived(); n++) {
        await ticks(s, 1);
        plans += b.uses.at(-1)?.plan ?? 0;
    }
    assert.ok(arrived(), `arrived in ${String(n)} ticks`);
    within(b.uses);
    assert.equal(plans, BOUGHT, "one new plan");
    assert.equal(summary(b.uses).skipped, 0);
    assert.ok((b.uses.at(-1)?.saved ?? 0) > CARRY - EARN, "its bucket full again on the way");
    t.diagnostic(`${String(n)} ticks; ${told(b.uses)}`);
    s.close();
});

void worldTest(
    "each bot's bucket is its own: one sitting out runs again at its own 1,000,000 CPU, whatever others spend",
    async () => {
        const s = await run({Burner: burning, Burner2: burning, Idler: idling});
        const [a, b, c] = ["Burner", "Burner2", "Idler"].map((n) => bot(s, n));
        await ticks(s, 2);
        assert.ok(a.uses[1].out && b.uses[1].out, "the burners stopped in their second tick");
        assert.ok(!c.uses.some((u) => u.out), "the idler never");
        assert.equal(c.uses[0].saved, CARRY - spentIn(c.uses[0]), "the idler's bucket full when it began");
        await ticks(s, 8);
        for (const x of [a, b, c])
            for (const u of x.uses) assert.ok(u.cap === CARRY && u.saved >= 0 && u.saved <= CARRY);
        assert.ok(a.uses.slice(2, 9).every((u) => u.out && u.skipped));
        const last = a.uses.at(-1);
        assert.ok(last && !last.out && !last.skipped, "each at its own 1,000,000 CPU");
        assert.equal(last.saved + spentIn(last), TICK_LIMIT, "run again with a whole tick's");
        s.close();
    },
);
