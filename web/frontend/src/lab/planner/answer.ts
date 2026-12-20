// The Route panel's answer, made in the world's worker (bots/game/worker.ts) for an account: the bot's now, or a route
// hint's (lab.ts `RouteHint`). The route it gets is the hosted planner's (Walker.route); every route known the hosted
// world's read-out (Walker.allRoutes), judged for the account (judge.ts). It runs only when the panel asks, between two
// ticks, and charges no bot anything.

import type {RouteHint} from "../bots/game/lab.ts";
import type {Tile} from "../bots/game/route.ts";
import {NoRoutesList, type Account, type Walker} from "../bots/game/walker.ts";
import type {Realm} from "../bots/lang/api.ts";
import {gateHolds, judge} from "./judge.ts";
import {gateText, gateTree, unchecked, type NeedFact} from "./needs.ts";
import {readRoutes, shownRoute, type RoutesAnswer} from "./routes.ts";

/** The item coins are (the walker's cut::COINS). */
const COINS = 10;

/** The answer for `account` from `from` to `to`: the route it gets and every route known. `hint`: whose state it is. */
export function routesAnswer(
    walker: Walker,
    realm: Realm,
    account: Account,
    from: Tile,
    to: Tile,
    hint: RouteHint | null,
): RoutesAnswer {
    const t0 = performance.now();
    const r = walker.route(account, from, to);
    const planned = r === null ? null : shownRoute(r, performance.now() - t0);
    const coins = account.carried.get(COINS) ?? 0;
    const state = hint && {tick: hint.tick, freeSlots: account.freeSlots, combat: account.combat};
    const facts: NeedFact[] = walker.gateFacts().map((f) => ({...f, kindName: f.kind}));
    const truths = walker.truths(account);
    let json: string;
    const t1 = performance.now();
    try {
        json = walker.allRoutes(from, to);
    } catch (e) {
        if (e instanceof NoRoutesList) return {planned, all: e.message, coins, state};
        throw e;
    }
    const known = readRoutes(json, {
        width: walker.width,
        label: (g, checked) =>
            gateText(unchecked(gateTree(g.gate), checked && gateTree(checked.gate)), facts, realm) ?? g.text,
        meets: (gate) => gateHolds(gate, truths),
        coins,
    });
    const routes = {...known, ms: performance.now() - t1};
    return {planned, all: {routes, verdict: judge(routes, planned)}, coins, state};
}
