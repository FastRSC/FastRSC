// What work costs, in units, as the engine counts it: bot-lang-rs's api.rs, the one table, read from the page's wasm
// (wasm.ts, its `costs`) as this module loads. A unit is a CPU, a millionth of a full bucket, about 0.336 ns of the
// reference machine's core.

import {instantiate, outputText} from "./wasm.ts";

interface Table {
    step: number;
    earn: number;
    bucket: number;
    budget: number;
    routePlan: number;
    routeStep: number;
    tickFee: number;
    callNode: number;
    routesKept: number;
    commandCosts: Record<string, number>;
    fact: number;
    test: number;
    list: number;
    sightWalk: number;
    sightTest: number;
    nearestSteps: number;
    nearestWorkNum: number;
    nearestWorkDen: number;
    argItem: number;
    answerItem: number;
    viewAt: number;
    viewCell: number;
    viewItem: number;
    hostCosts: Record<string, number>;
}

const table = ((): Table => {
    const wasm = instantiate();
    wasm.costs();
    return JSON.parse(outputText(wasm)) as Table;
})();

/** A step: a node evaluated, a statement run or a loop gone round once. */
export const STEP = table.step;
/** What a logged-in bot earns each tick: the one number a host's speed sets. */
export const EARN = table.earn;
/** The most a bot's bucket holds: 8 ticks' earnings. */
export const BUCKET = table.bucket;
/** The most work one tick may take. */
export const BUDGET = table.budget;
/** A new route's flat price (the walker's step.rs `PLAN_PRICE`). */
export const ROUTE_PLAN = table.routePlan;
/**
 * `bot.route`'s work beyond its cost when the host steps a navigator toward the tile and plans nothing, the near walk's
 * work on top (`routeStepUnits`), which it charges (value.ts's `Meter`). The tile asked again in the tick, a stretch
 * followed and a kept "no route" cost `HOST_COSTS.route` alone; a new plan costs `ROUTE_PLAN`, all the call costs.
 */
export const ROUTE_STEP = table.routeStep;
/** What a tick's first host call costs beside its own price, once a tick: the bot's state read cold (api.rs `TICK_FEE`). */
export const TICK_FEE = table.tickFee;
/** The node a host call is, as the runtime counts each step: with the fact's `HOST_COSTS`, a call's own cost. */
export const CALL_NODE = table.callNode;
/** The tiles a bot's host keeps a navigator for, each with its plan, for `bot.route`. */
export const ROUTES_KEPT = table.routesKept;
/** The work each command takes beyond its node, by its name: finding its target, its packet and the words of why. */
export const COMMAND_COSTS: Readonly<Record<string, number>> = table.commandCosts;
/** An answer of the host's beyond its node: every fact's, and a def looked up. */
export const FACT = table.fact;
/** A test of facts: what the host is told of it. */
export const TEST = table.test;
/** A list made by a list's brackets, beside its items. */
export const LIST = table.list;
/** `bot.seenBy`'s work for each sight walk from an NPC within range (bot-lang-rs's sight.rs `seen_by`). */
export const SIGHT_WALK = table.sightWalk;
/** `bot.seenBy`'s test of an NPC in view against a group of options, and of a tile against an NPC's range. */
export const SIGHT_TEST = table.sightTest;
/** The most steps away a `nearest*` answer lies, and a tile `reachable` reaches (the walker's search window). */
export const NEAREST_STEPS = table.nearestSteps;
/**
 * What a walker search's work, as the walker counts it, is charged beside the fact's cost, which the host charges
 * (value.ts's `Meter`), rounded up: api.rs `nearest_units`.
 */
export const nearestUnits = (work: number): number => Math.ceil((work * table.nearestWorkNum) / table.nearestWorkDen);
/**
 * What the tick has left, `left` units, as the walker's allowance in its own units: a new plan's price is within it
 * exactly when `ROUTE_PLAN` is within `left` (api.rs `walker_allowance`).
 */
export const walkerAllowance = (left: number): number =>
    Math.floor((left * table.nearestWorkDen) / table.nearestWorkNum);
/**
 * What the host charges a `bot.route` call that stepped its navigator and planned nothing, beside its cost: api.rs
 * `route_step_units`, so that the call comes to `ROUTE_PLAN` at most.
 */
export const routeStepUnits = (work: number): number =>
    Math.min(ROUTE_STEP + nearestUnits(work), ROUTE_PLAN - CALL_NODE - table.hostCosts.route);
/** An item of a list handed to the host, nested ones too. */
export const ARG_ITEM = table.argItem;
/** An item of a list the host answers. */
export const ANSWER_ITEM = table.answerItem;
/** A tile, an NPC's index or a player's name looked up in the view's tables (game/viewTables.ts). */
export const VIEW_AT = table.viewAt;
/** A cell of the view's tables read. */
export const VIEW_CELL = table.viewCell;
/** A thing read from the view's tables and tested. */
export const VIEW_ITEM = table.viewItem;
/** The work a fact of the host's takes beyond its node, `FACT` and more for some. */
export const HOST_COSTS: Readonly<Record<string, number>> = table.hostCosts;
