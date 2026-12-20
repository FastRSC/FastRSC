// The Route panel's routes: what the world's worker answers a trip with (bots/game/worker.ts, answer.ts), and how the
// page draws them: the hosted planner's plan for the bot's facts, now or a route hint's, and every route the hosted
// world knows between the ends, judged for those facts (judge.ts).

import type {RoutePoint} from "@rsc-map-renderer/world3d/api.ts";
import type {HostedRoute} from "../bots/game/walker.ts";
import type {Tile} from "../bots/game/route.ts";

/** The kind of a transport that is a walk through the void (the walker's table::VOID_WALK). */
export const VOID_WALK = "VoidWalk";

/** A transport a trip takes: by its name, from its entry (none for a cast) to its landing, and what a use takes. */
export interface RouteHop {
    name: string;
    kind: string;
    /** A walk through the void, kept as a transport of its steps. */
    void: boolean;
    entry: Tile | null;
    landing: Tile;
    /** What a use takes, in ticks. */
    ticks: number;
}

export interface PlannedRoute {
    /** What the trip takes, in ticks. */
    ticks: number;
    /** What the planner weighs it at, in ticks: its ticks and its transports' fares. */
    cost: number;
    /** That in deci-ticks, as the planner gives it. */
    weight: number;
    /** Every tile it crosses, the start first. */
    tiles: Tile[];
    hops: RouteHop[];
    /** The plan's steps, walks and transports. */
    steps: number;
    ms: number;
}

/** The hosted planner's route `r`, found in `ms`, as the panel lists and draws it. */
export function shownRoute(r: HostedRoute, ms: number): PlannedRoute {
    return {
        ticks: r.time / 10,
        cost: r.weight / 10,
        weight: r.weight,
        tiles: r.tiles.map(({x, y}) => ({x, y})),
        hops: r.hops.map((h) => ({
            name: h.transport.name,
            kind: h.transport.kind,
            void: h.transport.kind === VOID_WALK,
            entry: h.entry,
            landing: h.landing,
            ticks: h.transport.cost / 10,
        })),
        steps: r.steps,
        ms,
    };
}

/** A gate as the walker's read-out gives it: its text, the facts it reads, its program (the walker's gate.rs). */
interface GateJson {
    text: string;
    /** The facts it reads, by index in the walker's (walk_describe's) order. */
    facts: number[];
    gate: number[];
}

/** A gate of a route: the read-out's, what the page shows of it (needs.ts), and whether the account meets it. */
export interface RouteGate extends GateJson {
    label: string;
    met: boolean;
}

/**
 * One of the routes the hosted world knows between two tiles (the walker's walk_hosted_routes, its
 * docs/routes-debug.md): no other beats it on weight, gates passed and coins at once.
 */
export interface KnownRoute {
    ticks: number;
    /** What the planner minimises, in deci-ticks: its ticks and what its transports spend. */
    weight: number;
    /** The coins its fares spend, each fare's condition held; each fare with its condition (`when`, "true" for none). */
    coins: number;
    fares: {transport: string; count: number; when: string}[];
    /** Each gate it passes, with its transports of that gate. */
    needs: (RouteGate & {transports: string[]})[];
    /** The gates it passes that the hosted cut assumes open, with what the game asks. */
    assumedOpen: (Omit<RouteGate, "met"> & {transport: string})[];
    /** Its transports in order, the void's walks left out. */
    transports: {index: number; name: string; entry: Tile | null; landing: Tile | null}[];
    tiles: Tile[];
    /** Whether the account carries its coins, and meets every need: a route it may take. */
    coinsMet: boolean;
    takes: boolean;
}

/** The read-out's JSON, as far as the page reads it. */
interface RoutesJson {
    truncated: boolean;
    completeTo: number | null;
    work: number;
    routes: {
        ticks: number;
        weight: number;
        coins: {total: number; fares: {transport: string; count: number; when: string}[]};
        needs: (GateJson & {transports: string[]})[];
        assumedOpen?: (GateJson & {transport: string})[];
        transports: {index: number; name: string; entry: [number, number] | null; landing: [number, number] | null}[];
        path: number[];
    }[];
}

/** The read-out's parts as `readRoutes` takes them. */
export interface RoutesJudge {
    /** The map's tiles a row. */
    width: number;
    /** What the page shows of a gate; `checked` the gate the same transport still has on the hosted world. */
    label: (g: GateJson, checked: GateJson | null) => string;
    /** Whether the account meets a gate's program. */
    meets: (gate: readonly number[]) => boolean;
    /** The coins the account carries. */
    coins: number;
}

/** The routes of the read-out `json`, lightest first, each judged for an account by `j`. */
export function readRoutes(json: string, j: RoutesJudge): Omit<KnownRoutes, "ms"> {
    const r = JSON.parse(json) as RoutesJson;
    const tile = (xy: [number, number] | null): Tile | null => (xy ? {x: xy[0], y: xy[1]} : null);
    return {
        truncated: r.truncated,
        completeTo: r.completeTo,
        work: r.work,
        routes: r.routes.map((k) => {
            const needs = k.needs.map((n) => ({...n, label: j.label(n, null), met: j.meets(n.gate)}));
            const coinsMet = k.coins.total <= j.coins;
            return {
                ticks: k.ticks,
                weight: k.weight,
                coins: k.coins.total,
                fares: k.coins.fares,
                needs,
                assumedOpen: (k.assumedOpen ?? []).map((a) => ({
                    ...a,
                    label: j.label(a, k.needs.find((n) => n.transports.includes(a.transport)) ?? null),
                })),
                transports: k.transports.map((t) => ({
                    index: t.index,
                    name: t.name,
                    entry: tile(t.entry),
                    landing: tile(t.landing),
                })),
                tiles: k.path.map((t) => ({x: t % j.width, y: Math.floor(t / j.width)})),
                coinsMet,
                takes: coinsMet && needs.every((n) => n.met),
            };
        }),
    };
}

/**
 * The routes known between two tiles, lightest first; `truncated` when a cap cut the list off, every route lighter
 * than `completeTo` listed all the same. `work`: the labels the search took.
 */
export interface KnownRoutes {
    truncated: boolean;
    completeTo: number | null;
    work: number;
    routes: KnownRoute[];
    ms: number;
}

/**
 * The known routes for an account (judge.ts): in the order shown, those it may take first, each part lightest first;
 * `pick`, the route it gets by the walker's rule, the first of them (null for none); the hosted planner's own route,
 * and whether the two agree.
 */
export interface RoutesVerdict {
    order: number[];
    pick: number | null;
    planned: PlannedRoute | null;
    agrees: boolean;
}

/** The bot's state as of a tick, a route hint's (lab.ts `RouteHint`), as the panel shows what it was planned for. */
export interface StateShown {
    tick: number;
    freeSlots: number;
    combat: number;
}

/** The Route panel's answer for two ends: the route the account gets, and every route known, judged for it. */
export interface RoutesAnswer {
    planned: PlannedRoute | null;
    /** Every route known; why there are none to list (a walker without the call) instead. */
    all: {routes: KnownRoutes; verdict: RoutesVerdict} | string;
    /** The coins the state carries. */
    coins: number;
    /** The state of a hint's tick it was planned for; null for the bot's own now. */
    state: StateShown | null;
}

/** A route's tiles as the world view draws one: each tile reached by a transport a jump. */
export function routePoints(tiles: readonly Tile[]): RoutePoint[] {
    return tiles.map((t, i) => {
        const p = tiles.at(i - 1);
        const hop = i > 0 && p !== undefined && Math.max(Math.abs(t.x - p.x), Math.abs(t.y - p.y)) > 1;
        return {x: t.x, z: t.y, hop};
    });
}
