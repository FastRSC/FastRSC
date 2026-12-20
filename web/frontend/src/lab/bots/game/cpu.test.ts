// Every shipped script stays well clear of running out of CPU (docs/bot-lang-work.md): each template of scripts/, with
// the library it uses, its own bots at its scriptConfig's start on each realm, over thousands of ticks of a world
// disturbed as the lab's page can disturb it (deaths, a mugger set on it, teleports, coins), a bot a seed. A bot its
// script stopped starts again as a new character, so that each script goes round its whole cycle (gather, bank, walk,
// fight, shop) many times.
//
// A script fails where:
// - a tick of it was stopped out of CPU, or skipped for an empty bucket;
// - a tick's run spent more than `TICK_MOST`, a new route's flat price aside (`ROUTE_PLAN`, the walker's, one a tick);
// - its run spent more than `SUSTAINED` a tick over `WINDOW` ticks, which a bucket earning `EARN` does not keep up with
//   for long;
// - its bucket held less than `BUCKET_LEAST` after a tick `PLAN_CLEAR` ticks or more past its last new route: a plan
//   takes half a full bucket, which its earnings make good in 4 ticks.
// What comes near one is work a fixed-cost API or a cheaper engine should do. Each script's line says what its ticks
// took, and where it came nearest, the ticks before it with what each asked of its route and its costliest lines.
//
// More ticks or seeds, or some scripts alone:
//
//   CPU_TICKS=6000 CPU_SEEDS=1,2,3,4 CPU_SCRIPTS=woodcutter,miner node --test --test-force-exit src/lab/bots/game/cpu.test.ts
//
// CPU_LINES=20 adds each script's 20 costliest lines over the whole run; CPU_TRACE=40 traces 40 ticks, not 8.
import assert from "node:assert/strict";
import {readdirSync, readFileSync} from "node:fs";
import {itemId} from "../gamedata/index.ts";
import {REALMS, type Realm} from "../lang/api.ts";
import {BUCKET, BUDGET, EARN, ROUTE_PLAN} from "../lang/costs.ts";
import {compileModules} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import type {Compiled} from "../lang/ir.ts";
import {profile, start} from "../lang/machine.ts";
import {byLine, readProfile} from "../lang/profile.ts";
import type {TickUse} from "./budget.ts";
import {clientView} from "./facts.ts";
import type {LabBot, LabWorld, Script, Setup} from "./lab.ts";
import {bootLabWorld, worldTest} from "./nodeWorld.ts";
import {MUGGER, Stage} from "./stage.ts";
import {startOf} from "./start.ts";

/** The most a tick's run may spend, a new route's price aside: half the tick's limit. */
const TICK_MOST = BUDGET / 2;
/** The most a run may spend a tick over `WINDOW` ticks: two thirds of what a tick earns. */
const SUSTAINED = (EARN * 2) / 3;
const WINDOW = 20;
/** The least a bucket may hold after a tick clear of new routes: a quarter of what it holds at most. */
const BUCKET_LEAST = BUCKET / 4;
/** The ticks past a new route after which the bucket is to hold `BUCKET_LEAST` again. */
const PLAN_CLEAR = ROUTE_PLAN / EARN;

const TICKS = Number(process.env.CPU_TICKS ?? 1500);
const SEEDS = (process.env.CPU_SEEDS ?? "1,2").split(",").map(Number);
const ONLY = process.env.CPU_SCRIPTS?.split(",");
const LINES = Number(process.env.CPU_LINES ?? 0);
const TRACE = Number(process.env.CPU_TRACE ?? 8);
// A realm's run takes about a minute on a quiet machine and several on a loaded one, past the suite's 300 s a test.
const TIME_MOST = 20 * 60_000;

const DIR = new URL("../scripts/", import.meta.url);
const source = (file: string) => readFileSync(new URL(file, DIR), "utf8");

/** Each shipped script: every template in scripts/ (the library aside), and harvest.ts both ways. */
function shipped(): {name: string; src: string}[] {
    const out: {name: string; src: string}[] = [];
    for (const f of readdirSync(DIR).sort()) {
        if (!f.endsWith(".ts") || f.endsWith(".d.ts") || f === "library.ts") continue;
        const src = source(f);
        const name = f.replace(/\.ts$/, "");
        out.push({name, src});
        // harvest.ts picks flax or shears sheep by a constant.
        const flag = /const shear = (true|false);/.exec(src);
        if (flag) {
            const other = flag[1] === "true" ? "false" : "true";
            out.push({name: `${name} (shear ${other})`, src: src.replace(flag[0], `const shear = ${other};`)});
        }
    }
    return out.filter((s) => !ONLY || ONLY.some((o) => s.name.startsWith(o)));
}

function compiled(src: string): Compiled {
    const r = compileModules(new Map([["script.ts", src]]), "script.ts");
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return r.program;
}

function mulberry(seed: number) {
    let a = seed >>> 0;
    return () => {
        a = (a + 0x6d2b79f5) >>> 0;
        let t = a;
        t = Math.imul(t ^ (t >>> 15), t | 1);
        t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
}

/** Where a script came nearest to a limit: how near, and the ticks up to it. */
interface Nearest {
    value: number;
    at: string;
}

/** What a script's ticks came to, over its bots of a realm. */
interface Tally {
    name: string;
    /** Each tick that ran: its run's spend, a new route's price aside. */
    spends: number[];
    /** Its bots' ticks in the world, run or skipped. */
    ticks: number;
    plans: number;
    /** Ticks stopped out of CPU or skipped for it. */
    out: number;
    firstOut: string;
    /** The most a tick's run spent, and the most a tick over `WINDOW`. */
    most: Nearest;
    sustained: Nearest;
    /** The least the bucket held after a tick, and after one `PLAN_CLEAR` past a new route. */
    least: number;
    clear: Nearest;
    stops: Map<string, number>;
    /** With `LINES`, what each line spent over the run. */
    lines: Map<string, number>;
    /** Its route steps that found a blocking NPC on the walk ahead, walked round it or named it (route.ts `bodies`). */
    bodies: Bodies;
    /** Of those found, how many in the ticks of its costliest `WINDOW`. */
    sustainedBodies: number;
}

interface Bodies {
    ahead: number;
    detours: number;
    named: number;
}

const noBodies = (): Bodies => ({ahead: 0, detours: 0, named: 0});

const tallied = (name: string): Tally => ({
    name,
    spends: [],
    ticks: 0,
    plans: 0,
    out: 0,
    firstOut: "",
    most: {value: 0, at: ""},
    sustained: {value: 0, at: ""},
    least: BUCKET,
    clear: {value: BUCKET, at: ""},
    stops: new Map(),
    lines: new Map(),
    bodies: noBodies(),
    sustainedBodies: 0,
});

/** One of a script's bots: its character, its script, where it starts and its seed's disturbances. */
interface Runner {
    tally: Tally;
    program: Compiled;
    setup: Omit<Setup, "name">;
    seed: number;
    rnd: () => number;
    /** Its character, once it is joining; its script, once it is in the world. */
    bot: LabBot | null;
    script: Script | null;
    /** Its last ticks, as the trace writes them; and their runs' spends, the latest last. */
    recent: string[];
    window: number[];
    /** The ticks since its last new route. */
    sincePlan: number;
    /** The tiles its script asked `bot.route` for this tick, and what each answered. */
    asked: string[];
    /** Its character's route steps' bodies as last read; and those found each tick of `window`. */
    bodies: Bodies;
    bodyWindow: number[];
}

function scriptFor(b: LabBot, program: Compiled): Script {
    const host = hostOf(clientView(b.client, b.refs, b.followed), b.client.realm);
    return {program, ...start(program, host)};
}

let made = 0;
/** The world takes a few logins a tick and drops the rest (`max_logins_per_server_per_tick`). */
const LOGINS_A_TICK = 3;

/** A new character of `r`'s, joining the world; its script starts afresh once it is in. */
function join(world: LabWorld, r: Runner): void {
    made++;
    r.bot = world.join({...r.setup, name: `Cpu${String(made)}`});
    r.script = null;
    const nav = r.bot.followed.routes;
    if (typeof nav === "string") return;
    const route = nav.route.bind(nav);
    nav.route = (v, to) => {
        const got = route(v, to);
        r.asked.push(`route ${String(to.x)},${String(to.y)}: ${got.step?.kind ?? "none"}${got.bought ? " PLAN" : ""}`);
        return got;
    };
}

/** Now and then, as the lab's page can: killed and sent home, a mugger set on it, moved, given coins. */
async function disturb(world: LabWorld, r: Runner): Promise<void> {
    const b = r.bot;
    if (!b || !r.script || r.rnd() > 1 / 200) return;
    const me = b.client.view?.self;
    if (!me || !b.client.loggedIn) return;
    const name = b.client.name;
    const x = r.rnd();
    if (x < 0.25) {
        await world.kill(name);
        await world.edit(name, {kind: "location", x: r.setup.x, y: r.setup.y});
    } else if (x < 0.55) await world.spawnNpc(MUGGER, me.x, me.y + 1, 1, 5);
    else if (x < 0.8) {
        const to = Stage.somewhereNear(b, 8, 20, r.rnd);
        if (to) await world.edit(name, {kind: "location", x: to.x, y: to.y});
    } else {
        const amount = 1 + Math.floor(r.rnd() * 60);
        await world.edit(name, {kind: "spawn", to: "inventory", item: itemId("Coins"), noted: false, amount});
    }
}

const cpu = (units: number) => (units / 1000).toFixed(2);

/** A file of `program` by its index, short: the script's own "script", the library "library". */
const fileOf = (program: Compiled, file: number) =>
    (program.files[file] ?? "?").replace("@fastrsc/", "").replace(/\.ts$/, "");

/** What a tick's run spent on its costliest lines. */
function linesOf(r: Runner, bot: LabBot, use: TickUse, n: number): string[] {
    if (!bot.profile) return [];
    return byLine(readProfile(bot.profile), r.program, use)
        .slice(0, n)
        .map((l) => {
            const at = l.place ? `${fileOf(r.program, l.place.file)}:${String(l.place.line + 1)}` : "-";
            const times = l.n !== null && l.n > 1 ? ` ×${String(l.n)}` : "";
            return `${cpu(l.units)} ${l.spend} ${at} ${l.name || l.code.trim().slice(0, 60)}${times}`;
        });
}

/** The trace of `r`'s last ticks. */
const trace = (r: Runner) => `seed ${String(r.seed)}:\n${r.recent.map((l) => `      ${l}`).join("\n")}`;

function note(r: Runner, bot: LabBot, use: TickUse, tick: number): void {
    const t = r.tally;
    const run = use.interpreter + use.host;
    r.sincePlan = use.plan > 0 ? 0 : r.sincePlan + 1;
    const me = bot.client.view?.self;
    const what = [...r.asked, ...(run > 1000 ? linesOf(r, bot, use, 4) : [])];
    const spent = use.skipped ? "skipped" : `${cpu(run)}${use.plan > 0 ? ` + plan ${cpu(use.plan)}` : ""}`;
    r.recent.push(
        `${String(tick)} at ${String(me?.x)},${String(me?.y)}${me && me.sprite >= 8 ? " fighting" : ""}: ${spent}${use.waited ? " (a plan waited)" : ""}${use.out ? " OUT" : ""} → ${cpu(use.saved)}${what.length > 0 ? ` [${what.join("; ")}]` : ""}`,
    );
    if (r.recent.length > TRACE) r.recent.shift();
    r.window.push(run);
    if (r.window.length > WINDOW) r.window.shift();
    const routes = bot.followed.routes;
    const now = typeof routes === "string" ? noBodies() : routes.bodies;
    t.bodies.ahead += now.ahead - r.bodies.ahead;
    t.bodies.detours += now.detours - r.bodies.detours;
    t.bodies.named += now.named - r.bodies.named;
    r.bodyWindow.push(now.ahead - r.bodies.ahead);
    if (r.bodyWindow.length > WINDOW) r.bodyWindow.shift();
    r.bodies = {...now};
    t.ticks++;
    if (use.skipped || use.out) {
        t.out++;
        if (t.firstOut === "") t.firstOut = trace(r);
        return;
    }
    if (use.plan > 0) t.plans++;
    if (run > 0) t.spends.push(run);
    if (LINES > 0 && bot.profile)
        for (const l of byLine(readProfile(bot.profile), r.program, use)) {
            const at = l.place ? `${fileOf(r.program, l.place.file)}:${String(l.place.line + 1)}` : "-";
            const key = `${l.spend} ${at} ${l.name || l.code.trim().slice(0, 60)}`;
            t.lines.set(key, (t.lines.get(key) ?? 0) + l.units);
        }
    if (run > t.most.value) t.most = {value: run, at: trace(r)};
    const mean = r.window.reduce((a, b) => a + b, 0) / WINDOW;
    if (mean > t.sustained.value) {
        t.sustained = {value: mean, at: trace(r)};
        t.sustainedBodies = r.bodyWindow.reduce((a, b) => a + b, 0);
    }
    t.least = Math.min(t.least, use.saved);
    if (r.sincePlan >= PLAN_CLEAR && use.saved < t.clear.value) t.clear = {value: use.saved, at: trace(r)};
}

async function runRealm(realm: Realm): Promise<Tally[]> {
    const world = await bootLabWorld(realm);
    profile(true);
    const tallies: Tally[] = [];
    const runners: Runner[] = [];
    for (const s of shipped()) {
        const program = compiled(s.src);
        const realms = (program.config as {realms?: string[]} | undefined)?.realms;
        if (realms && !realms.includes(realm)) continue;
        const tally = tallied(s.name);
        tallies.push(tally);
        for (const seed of SEEDS) {
            runners.push({
                tally,
                program,
                setup: startOf(program.config, realm).setup,
                seed,
                rnd: mulberry(seed * 7919 + s.name.length),
                bot: null,
                script: null,
                recent: [],
                window: [],
                sincePlan: PLAN_CLEAR,
                asked: [],
                bodies: noBodies(),
                bodyWindow: [],
            });
        }
    }
    try {
        for (let tick = 1; tick <= TICKS; tick++) {
            let logins = 0;
            for (const r of runners) {
                if (r.bot === null && logins < LOGINS_A_TICK) {
                    join(world, r);
                    logins++;
                }
                const b = r.bot;
                if (b && !r.script && b.client.loggedIn && b.client.view) r.script = scriptFor(b, r.program);
                await disturb(world, r);
            }
            const going = runners.flatMap((r) => (r.bot && r.script ? [{r, bot: r.bot, script: r.script}] : []));
            const before = going.map((g) => g.bot.uses.at(-1));
            for (const g of going) g.r.asked = [];
            await world.step(new Map(going.map((g) => [g.bot, g.script])));
            for (const [i, {r, bot}] of going.entries()) {
                const use = bot.uses.at(-1);
                if (use && use !== before[i]) note(r, bot, use, tick);
                const stopped = bot.stopped;
                if (stopped === null && !world.world.closed(bot.client.conn)) continue;
                if (stopped !== null) r.tally.stops.set(stopped, (r.tally.stops.get(stopped) ?? 0) + 1);
                // The runaway fault (api.rs `RUNAWAY`): a second tick past the limit.
                if (stopped?.includes("shares of work") && r.tally.firstOut === "") r.tally.firstOut = trace(r);
                if (stopped?.includes("shares of work")) r.tally.out++;
                // Gone: logged out by the world, or stopped by its script. A new character starts it again.
                world.world.close(bot.client.conn);
                world.forget(bot);
                bot.close();
                r.bot = null;
                r.script = null;
                r.recent = [];
                r.window = [];
                r.bodies = noBodies();
                r.bodyWindow = [];
            }
        }
    } finally {
        profile(false);
    }
    return tallies;
}

function percentile(sorted: number[], p: number): number {
    if (sorted.length === 0) return 0;
    return sorted[Math.min(sorted.length - 1, Math.floor((sorted.length * p) / 100))];
}

for (const realm of REALMS) {
    void worldTest(
        `every shipped script stays well clear of running out of CPU, on ${realm}`,
        async (t) => {
            const tallies = await runRealm(realm);
            t.diagnostic(`${realm}: ${String(TICKS)} ticks, seeds ${SEEDS.join(",")}; CPU, a new route's price aside`);
            t.diagnostic(
                `script | ran | skipped | p50 | p99 | max | ${String(WINDOW)}-tick mean | plans | least bucket | clear of plans | out`,
            );
            for (const x of tallies) {
                const s = [...x.spends].sort((a, b) => a - b);
                t.diagnostic(
                    [
                        x.name,
                        String(s.length),
                        `${String(Math.round((100 * (x.ticks - s.length)) / Math.max(1, x.ticks)))}%`,
                        cpu(percentile(s, 50)),
                        cpu(percentile(s, 99)),
                        cpu(x.most.value),
                        cpu(x.sustained.value),
                        String(x.plans),
                        cpu(x.least),
                        cpu(x.clear.value),
                        String(x.out),
                    ].join(" | "),
                );
            }
            const failures: string[] = [];
            for (const x of tallies) {
                const fail = (what: string, at: string) => {
                    failures.push(`${x.name}: ${what}`);
                    t.diagnostic(`${x.name}: ${what}, ${at}`);
                };
                if (x.out > 0) fail(`${String(x.out)} ticks out of CPU`, x.firstOut);
                if (x.most.value > TICK_MOST)
                    fail(`a tick spent ${cpu(x.most.value)}, past ${cpu(TICK_MOST)}`, x.most.at);
                if (x.sustained.value > SUSTAINED)
                    fail(
                        `${String(WINDOW)} ticks spent ${cpu(x.sustained.value)} each, past ${cpu(SUSTAINED)}`,
                        x.sustained.at,
                    );
                if (x.clear.value < BUCKET_LEAST)
                    fail(`its bucket fell to ${cpu(x.clear.value)}, below ${cpu(BUCKET_LEAST)}`, x.clear.at);
                if (x.spends.length < TICKS / 20) failures.push(`${x.name}: ran only ${String(x.spends.length)} ticks`);
                if (!failures.some((f) => f.startsWith(`${x.name}:`)))
                    t.diagnostic(`${x.name}: its costliest tick, ${x.most.at}`);
                const ran = Math.max(1, x.spends.length);
                for (const [at, units] of [...x.lines].sort((a, b) => b[1] - a[1]).slice(0, LINES))
                    t.diagnostic(`${x.name}: ${cpu(units / ran)} a tick, ${at}`);
                for (const [why, n] of x.stops) t.diagnostic(`${x.name}: stopped ×${String(n)}: ${why}`);
                const b = x.bodies;
                if (b.ahead > 0)
                    t.diagnostic(
                        `${x.name}: a blocking NPC on the walk ahead ×${String(b.ahead)}, walked round ${String(b.detours)}, named ${String(b.named)}; ${String(x.sustainedBodies)} in its costliest ${String(WINDOW)} ticks`,
                    );
            }
            assert.deepEqual(failures, []);
        },
        TIME_MOST,
    );
}
