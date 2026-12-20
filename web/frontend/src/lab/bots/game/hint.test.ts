// The lab's route hint: a "no route" of `bot.route`'s logged once with the account the walker read, which the Route
// panel plans again (planner/answer.ts), and which leaves the bot's ticks as they were: what they cost, what they ran.
import assert from "node:assert/strict";
import {before} from "node:test";
import {routesAnswer} from "../../planner/answer.ts";
import {item} from "../gamedata/index.ts";
import {compileModules} from "../lang/compiler.ts";
import {hostOf} from "../lang/host.ts";
import {start} from "../lang/machine.ts";
import {clientView} from "./facts.ts";
import type {LabBot, Script} from "./lab.ts";
import {bootLabWorld, NO_WORLD, worldTest} from "./nodeWorld.ts";
import type {Navigator} from "./route.ts";
import {Stage} from "./stage.ts";
import {accountOf, type Walker} from "./walker.ts";

/** By Port Sarim's docks, for Karamja: the ship's fare is 30 coins, which a bot with none cannot pay. */
const FROM = {x: 337, y: 671};
const TO = {x: 351, y: 710};
const COINS = 10;

const SCRIPT = `import {walkTo} from "@fastrsc/library";

export function onTick(): Action {
    return walkTo(${String(TO.x)}, ${String(TO.y)});
}
`;

let radium: Stage;
before(async () => {
    if (NO_WORLD) return;
    radium = await Stage.of(await bootLabWorld("radium"));
});
let bots = 0;

function scriptOf(b: LabBot): Script {
    const r = compileModules(new Map([["script.ts", SCRIPT]]), "script.ts");
    if (!r.ok) assert.fail(r.errors.map((e) => e.message).join("\n"));
    return {program: r.program, ...start(r.program, hostOf(clientView(b.client, b.refs, b.followed), b.client.realm))};
}

function planner(): Walker {
    const routes = radium.world.routes;
    if (typeof routes === "string") assert.fail(routes);
    return routes.planner;
}

interface Ran {
    log: string[];
    hints: LabBot["hints"];
    /** Each tick's use and whether it ran, as the page shows them. */
    ticks: string;
    /** The walker's work each hint's logging took. */
    hintWork: number[];
}

/** A bot with no coins on the docks walking to Karamja for `n` ticks; `hint` false: its navigator tells no one. */
async function run(n: number, hint: boolean, coins = 0): Promise<Ran> {
    const out: Ran[] = [];
    await radium.act(async () => {
        bots++;
        const inventory = coins > 0 ? [{id: COINS, amount: coins}] : [];
        const b = await radium.join({...FROM, inventory, name: `Hint${String(bots)}`});
        try {
            const nav = b.followed.routes as Navigator;
            const told = nav.noRoute;
            const hintWork: number[] = [];
            const walker = planner();
            nav.noRoute = hint
                ? (r) => {
                      const w0 = walker.work();
                      told(r);
                      hintWork.push(walker.work() - w0);
                  }
                : () => undefined;
            const s = scriptOf(b);
            for (let i = 0; i < n; i++) {
                b.step(s, (bytes) => radium.world.send(b.client.conn, bytes));
                await radium.next();
            }
            const ticks = JSON.stringify([b.uses.map((u) => ({...u, tick: 0})), b.evals.map((e) => e.why)]);
            out.push({log: b.log.map((l) => l.text + (l.hint ? " [hint]" : "")), hints: b.hints, ticks, hintWork});
        } finally {
            radium.leave(b);
        }
    });
    const [ran] = out;
    assert.ok(ran, "the bot ran");
    return ran;
}

void worldTest(
    "a no route is logged once with its hint, the state the walker read kept, and costs the bot nothing",
    async (t) => {
        const hinted = await run(12, true);
        const hints = hinted.log.filter((l) => l.endsWith("[hint]"));
        assert.deepEqual(hints, ["No route from (337, 671) to (351, 710) [hint]"], hinted.log.join("\n"));
        const [kept] = [...hinted.hints.values()];
        assert.deepEqual([kept.from, kept.to], [FROM, TO]);
        assert.equal(new Map(kept.state.carried).get(COINS) ?? 0, 0, "no coins carried");
        // The same run with no one told: the same ticks, at the same cost.
        const quiet = await run(12, false);
        assert.equal(quiet.ticks, hinted.ticks, "the ticks as they were");
        // Logged from what the step read: the walker plans nothing for it, the panel plans when it is opened.
        assert.deepEqual(hinted.hintWork, [0]);

        // The panel's answer for the hint's state: no route, the ship's coins lacking.
        const w = planner();
        const account = accountOf(kept.state, (id) => item(id, "radium").stackable);
        const a = routesAnswer(w, "radium", account, kept.from, kept.to, kept);
        assert.equal(a.planned, null);
        assert.equal(a.coins, 0);
        assert.equal(a.state?.tick, kept.tick);
        assert.ok(w.listsRoutes, "the walker lists routes (its routes feature)");
        if (typeof a.all !== "object") assert.fail(a.all);
        const {routes, verdict} = a.all;
        t.diagnostic(
            `${String(routes.routes.length)} routes in ${routes.ms.toFixed(1)} ms, ${String(routes.work)} labels`,
        );
        assert.equal(verdict.pick, null, "none it may take");
        assert.ok(verdict.agrees, "the planner finds none too");
        const best = routes.routes[verdict.order[0]];
        assert.ok(!best.coinsMet && best.coins >= 30, `the best lacks its fare: ${JSON.stringify(best.fares)}`);

        // With the fare carried, the route the bot gets is the first it may take.
        const paid = routesAnswer(w, "radium", {...account, carried: new Map([[COINS, 30]])}, FROM, TO, null);
        assert.ok(paid.planned !== null);
        if (typeof paid.all !== "object") assert.fail(paid.all);
        assert.notEqual(paid.all.verdict.pick, null);
        assert.ok(paid.all.verdict.agrees, "the planner agrees with the first route it may take");
    },
);
