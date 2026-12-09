// A hosted bot's program: workflows, each a priority list of rows and a "done when". A row's When only starts it; its
// Then (one action, or a call of another workflow) runs until that workflow is done, even after the When stops
// holding, unless a higher row interrupts it, after which it resumes. Each tick evaluates from the main workflow down
// the chain of running calls, so a parent's rows are always checked before its child's: the main workflow's top rows
// interrupt anything nested below them.
//
// Everything here is plain data (JSON) and pure functions, so it can move to the map renderer or the daemon.

/** A spot of the area, or a tile picked on the map. */
export type Place = {spot: string} | {x: number; y: number};

/** A value in a slot: a named list or place of the program's, a tile, a number, or a parameter of the workflow. */
export type Val = {list: string} | {place: string} | {tile: {x: number; y: number}} | {num: number} | {param: string};

export type Cond = (
    | {k: "otherwise"}
    | {k: "invFull"}
    | {k: "hpBelow"; pct: number}
    | {k: "hpAtLeast"; pct: number}
    | {k: "attacked"}
    | {k: "wildPlayer"}
    | {k: "noProgress"; min: number}
    | {k: "inView"; res: string}
    | {k: "has"; n: Val; items: Val}
    | {k: "outOf"; items: Val}
    | {k: "at"; place: Val}
) & {not?: boolean};

/** One tick's action. Workflows bottom out in these. */
export type Act =
    | {k: "walk"; to: Val}
    | {k: "withdraw"; n: Val; items: Val}
    | {k: "deposit"; items: Val}
    | {k: "gather"; res: string}
    | {k: "eat"; items: Val}
    | {k: "fight"}
    | {k: "logout"}
    | {k: "stop"};

export type Then = {act: Act} | {call: string; args: Record<string, Val>};

export interface Row {
    id: string;
    when: Cond;
    then: Then;
}

export type ParamKind = "list" | "place" | "number";

export interface Param {
    name: string;
    kind: ParamKind;
}

export interface Flow {
    name: string;
    params: Param[];
    rows: Row[];
    /** All of them hold: the workflow is done. None: never done. */
    done: Cond[];
}

export interface Program {
    /** The workflow the bot runs. */
    main: string;
    /** Item lists, best first. */
    lists: Record<string, string[]>;
    places: Record<string, Place>;
    /** The program's own workflows; the shipped ones (SHIPPED) are found after these. */
    flows: Record<string, Flow>;
}

/** The rows each running workflow has started and not yet finished, by the workflow's path from the main one. */
export type Memory = Record<string, string[]>;

/** What the bot does this tick, its values resolved. */
export type Do =
    | {k: "walk"; to: Place; name: string}
    | {k: "withdraw"; n: number; items: string[]}
    | {k: "deposit"; items: string[]}
    | {k: "gather"; res: string}
    | {k: "eat"; items: string[]}
    | {k: "fight"}
    | {k: "logout"}
    | {k: "stop"; why: string};

/** What the conditions and actions read of the bot and its view. */
export interface BotView {
    hp: number;
    maxHp: number;
    invUsed: number;
    invSize: number;
    count(item: string): number;
    banked(item: string): number;
    attacker: string | null;
    inWild: boolean;
    playersNear: number;
    idleTicks: number;
    tickMs: number;
    resources(res: string): {free: number; taken: number; gone: number};
    at(place: Place): boolean;
    atBank(): boolean;
    /** The walk's length in tiles, or why there is none. */
    route(place: Place): {tiles: number} | {blocked: string};
}

/** An action's state this tick: met (nothing to do), run (acted on), wait (blocked for now), cant (skipped). */
export type GoalState = "met" | "run" | "wait" | "cant";

export interface Progress {
    frac?: number;
    text: string;
}

export interface ActTrace {
    state: GoalState;
    why: string;
    progress?: Progress;
}

export interface RowTrace {
    cond: string;
    holds: boolean;
    /** Started on an earlier tick and not yet done: it runs whether or not its When holds. */
    started: boolean;
    /** `below`: a row above fired, so this one was not reached; its condition is still read. */
    verdict: "no" | "done" | "cant" | "fires" | "below";
    /** Firing but blocked for now (a walk with no path): it holds its place and nothing acts. */
    waiting?: boolean;
    why: string;
    progress?: Progress;
}

export interface FrameTrace {
    flow: string;
    path: string;
    env: Env;
    rows: RowTrace[];
    done: {holds: boolean; text: string}[];
    fired: number | null;
}

export interface Trace {
    /** The running workflows, main first, down to the one whose row acts. */
    chain: FrameTrace[];
    act: Do | null;
}

/** A guard against malformed programs only: the editor refuses the cycles that could reach it. */
const GUARD_DEPTH = 64;

const yn = (b: boolean) => (b ? "yes" : "no");

export function clock(ticks: number, tickMs: number): string {
    const s = Math.floor((ticks * tickMs) / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** A workflow's arguments, resolved: never a parameter. */
export type Env = Record<string, Val>;

/** A record's entry, or undefined when it has none. */
export function get<T>(r: Record<string, T>, k: string): T | undefined {
    return Object.hasOwn(r, k) ? r[k] : undefined;
}

function resolve(v: Val, env: Env): Val | null {
    return "param" in v ? (get(env, v.param) ?? null) : v;
}

export function listOf(p: Program, v: Val, env: Env): string[] | null {
    const r = resolve(v, env);
    return r && "list" in r ? (get(p.lists, r.list) ?? null) : null;
}

export function placeOf(p: Program, v: Val, env: Env): {place: Place; name: string} | null {
    const r = resolve(v, env);
    if (!r) return null;
    if ("tile" in r) return {place: r.tile, name: `(${r.tile.x}, ${r.tile.y})`};
    if ("place" in r) {
        const place = get(p.places, r.place);
        return place ? {place, name: r.place} : null;
    }
    return null;
}

function numOf(v: Val, env: Env): number | null {
    const r = resolve(v, env);
    return r && "num" in r ? r.num : null;
}

/** A value as the editor and the trace show it. */
export function valText(v: Val, env: Env = {}): string {
    const r = "param" in v ? (get(env, v.param) ?? v) : v;
    if ("param" in r) return `(${r.param})`;
    if ("list" in r) return r.list;
    if ("place" in r) return r.place;
    if ("tile" in r) return `(${r.tile.x}, ${r.tile.y})`;
    return String(r.num);
}

export function flowOf(p: Program, name: string): Flow | null {
    return get(p.flows, name) ?? get(SHIPPED, name) ?? null;
}

const held = (v: BotView, items: string[]) => items.reduce((n, i) => n + v.count(i), 0);

/** A condition's label without its value: "No progress for 5 min". */
export function condLabel(c: Cond, env: Env = {}): string {
    const base = (() => {
        switch (c.k) {
            case "otherwise":
                return "Otherwise";
            case "invFull":
                return "Inventory full";
            case "hpBelow":
                return `HP below ${c.pct}%`;
            case "hpAtLeast":
                return `HP at least ${c.pct}%`;
            case "attacked":
                return "Attacked by an NPC";
            case "wildPlayer":
                return "Player near in the wilderness";
            case "noProgress":
                return `No progress for ${c.min} min`;
            case "inView":
                return `${c.res} in view`;
            case "has":
                return `Have ${valText(c.n, env)} ${valText(c.items, env)}`;
            case "outOf":
                return `Out of ${valText(c.items, env)}`;
            case "at":
                return `At ${valText(c.place, env)}`;
        }
    })();
    return c.not ? `Not: ${base}` : base;
}

export function evalCond(p: Program, c: Cond, v: BotView, env: Env): {holds: boolean; text: string} {
    const r = evalBase(p, c, v, env);
    if (!c.not) return r;
    return {holds: !r.holds, text: `Not: ${r.text}`};
}

function evalBase(p: Program, c: Cond, v: BotView, env: Env): {holds: boolean; text: string} {
    const label = condLabel({...c, not: false}, env);
    const q = (holds: boolean, value: string) => ({holds, text: `${label}? ${yn(holds)}${value ? `, ${value}` : ""}`});
    switch (c.k) {
        case "otherwise":
            return {holds: true, text: "Otherwise"};
        case "invFull":
            return q(v.invUsed >= v.invSize, `${v.invUsed}/${v.invSize}`);
        case "hpBelow":
            return q(v.hp * 100 < c.pct * v.maxHp, `${v.hp}/${v.maxHp}`);
        case "hpAtLeast":
            return q(v.hp * 100 >= c.pct * v.maxHp, `${v.hp}/${v.maxHp}`);
        case "attacked":
            return q(v.attacker != null, v.attacker ?? "");
        case "wildPlayer":
            return q(v.inWild && v.playersNear > 0, !v.inWild ? "not in the wilderness" : `${v.playersNear} near`);
        case "noProgress":
            return q(v.idleTicks * v.tickMs >= c.min * 60_000, clock(v.idleTicks, v.tickMs));
        case "inView": {
            const r = v.resources(c.res);
            const rest = [r.taken > 0 ? `${r.taken} taken` : "", r.gone > 0 ? `${r.gone} gone` : ""].filter(Boolean);
            return q(r.free > 0, [`${r.free} free`, ...rest].join(" · "));
        }
        case "has": {
            const items = listOf(p, c.items, env);
            const n = numOf(c.n, env);
            if (!items || n == null) return q(false, "no value");
            const h = held(v, items);
            return q(h >= n, String(h));
        }
        case "outOf": {
            const items = listOf(p, c.items, env);
            if (!items) return q(false, "no value");
            const h = held(v, items);
            return q(h === 0, h ? `${h} held` : "");
        }
        case "at": {
            const pl = placeOf(p, c.place, env);
            if (!pl) return q(false, "no value");
            if (v.at(pl.place)) return q(true, "");
            const r = v.route(pl.place);
            return q(false, "tiles" in r ? `${r.tiles} tiles` : r.blocked);
        }
    }
}

/** An action with its values resolved, or the name of the value missing. */
export function resolveAct(p: Program, a: Act, env: Env, why: string): Do | {missing: string} {
    const miss = (v: Val) => ({missing: valText(v, env)});
    switch (a.k) {
        case "walk": {
            const pl = placeOf(p, a.to, env);
            return pl ? {k: "walk", to: pl.place, name: pl.name} : miss(a.to);
        }
        case "withdraw": {
            const items = listOf(p, a.items, env);
            const n = numOf(a.n, env);
            if (!items) return miss(a.items);
            return n == null ? miss(a.n) : {k: "withdraw", n, items};
        }
        case "deposit":
        case "eat": {
            const items = listOf(p, a.items, env);
            return items ? {k: a.k, items} : miss(a.items);
        }
        case "gather":
            return {k: "gather", res: a.res};
        case "fight":
        case "logout":
            return {k: a.k};
        case "stop":
            return {k: "stop", why};
    }
}

export function evalDo(d: Do, v: BotView): ActTrace {
    const pack = {frac: v.invUsed / v.invSize, text: `${v.invUsed}/${v.invSize}`};
    switch (d.k) {
        case "walk": {
            if (v.at(d.to)) return {state: "met", why: "there"};
            const r = v.route(d.to);
            if ("blocked" in r) return {state: "wait", why: r.blocked};
            return {state: "run", why: `to ${d.name}`, progress: {text: `${r.tiles} tiles`}};
        }
        case "withdraw": {
            const h = held(v, d.items);
            if (h >= d.n) return {state: "met", why: `holding ${h}`};
            if (!v.atBank()) return {state: "cant", why: "not at a bank"};
            const item = d.items.find((i) => v.banked(i) > 0);
            if (!item) return {state: "cant", why: "none in the bank"};
            if (v.invUsed >= v.invSize) return {state: "cant", why: "inventory full"};
            return {state: "run", why: `withdrawing ${item}`, progress: {frac: h / d.n, text: `${h}/${d.n}`}};
        }
        case "deposit": {
            const h = held(v, d.items);
            if (h === 0) return {state: "met", why: "none held"};
            if (!v.atBank()) return {state: "cant", why: "not at a bank"};
            return {state: "run", why: `depositing ${h}`, progress: pack};
        }
        case "gather":
            if (v.invUsed >= v.invSize) return {state: "cant", why: "inventory full"};
            if (v.resources(d.res).free === 0) return {state: "cant", why: `no ${d.res} free`};
            return {state: "run", why: `nearest ${d.res}`, progress: pack};
        case "eat": {
            const item = d.items.find((i) => v.count(i) > 0);
            if (!item) return {state: "cant", why: "none left"};
            if (v.hp >= v.maxHp) return {state: "met", why: "HP full"};
            return {state: "run", why: item, progress: {frac: v.hp / v.maxHp, text: `HP ${v.hp}/${v.maxHp}`}};
        }
        case "fight":
            return v.attacker == null ? {state: "met", why: "not in combat"} : {state: "run", why: "fighting"};
        case "logout":
            return {state: "run", why: "logging out"};
        case "stop":
            return {state: "run", why: "stopping"};
    }
}

/** The memory without a finished row, nor anything its call had started. */
function forget(mem: Memory, path: string, rowId: string): Memory {
    const sub = `${path}/${rowId}`;
    const out = Object.fromEntries(Object.entries(mem).filter(([k]) => k !== sub && !k.startsWith(`${sub}/`)));
    out[path] = (get(out, path) ?? []).filter((id) => id !== rowId);
    return out;
}

/** The arguments of a call, resolved in the caller's environment, or the name of the one missing. */
function argsOf(callee: Flow, args: Record<string, Val>, env: Env): {env: Env} | {missing: string} {
    const out: Env = {};
    for (const prm of callee.params) {
        const a = get(args, prm.name);
        const r = a ? resolve(a, env) : null;
        if (!r) return {missing: prm.name};
        out[prm.name] = r;
    }
    return {env: out};
}

function evalFrame(
    p: Program,
    flow: Flow,
    env: Env,
    path: string,
    depth: number,
    v: BotView,
    memory: Memory,
): {act: Do | null; chain: FrameTrace[]; memory: Memory} {
    let mem = memory;
    const frame: FrameTrace = {
        flow: flow.name,
        path,
        env,
        rows: [],
        done: flow.done.map((c) => evalCond(p, c, v, env)),
        fired: null,
    };
    let act: Do | null = null;
    let sub: FrameTrace[] = [];
    for (const [i, row] of flow.rows.entries()) {
        const c = evalCond(p, row.when, v, env);
        const started = get(mem, path)?.includes(row.id) ?? false;
        const t: RowTrace = {cond: c.text, holds: c.holds, started, verdict: "no", why: ""};
        frame.rows.push(t);
        if (frame.fired != null) {
            t.verdict = "below";
            continue;
        }
        if (!c.holds && !started) continue;
        const then = row.then;
        if ("act" in then) {
            const d = resolveAct(p, then.act, env, condLabel(row.when, env));
            if ("missing" in d) {
                t.verdict = "cant";
                t.why = `no value for ${d.missing}`;
                continue;
            }
            const a = evalDo(d, v);
            t.why = a.why;
            if (a.state === "met") {
                t.verdict = "done";
            } else if (a.state === "cant") {
                t.verdict = "cant";
            } else {
                t.verdict = "fires";
                t.waiting = a.state === "wait";
                t.progress = a.progress;
                frame.fired = i;
                if (a.state === "run") act = d;
            }
            continue;
        }
        const callee = flowOf(p, then.call);
        if (!callee || depth >= GUARD_DEPTH) {
            t.verdict = "cant";
            t.why = callee ? "nested too deep" : `no workflow ${then.call}`;
            continue;
        }
        const args = argsOf(callee, then.args, env);
        if ("missing" in args) {
            t.verdict = "cant";
            t.why = `no value for ${args.missing}`;
            continue;
        }
        const calleeEnv = args.env;
        const done = callee.done.length > 0 && callee.done.every((d) => evalCond(p, d, v, calleeEnv).holds);
        if (done) {
            mem = forget(mem, path, row.id);
            t.started = false;
            t.verdict = "done";
            t.why = "done";
            continue;
        }
        const r = evalFrame(p, callee, calleeEnv, `${path}/${row.id}`, depth + 1, v, mem);
        mem = r.memory;
        const last = r.chain.at(-1);
        const firedRow = last?.fired != null ? last.rows[last.fired] : undefined;
        if (!firedRow) {
            t.verdict = "cant";
            t.why = `${callee.name}: nothing to do`;
            continue;
        }
        if (!started) mem = {...mem, [path]: [...(get(mem, path) ?? []), row.id]};
        t.started = true;
        t.verdict = "fires";
        t.waiting = firedRow.waiting;
        t.why = firedRow.why;
        t.progress = firedRow.progress;
        frame.fired = i;
        sub = r.chain;
        act = r.act;
    }
    return {act, chain: [frame, ...sub], memory: mem};
}

/** One tick's evaluation from the main workflow down, and the rows started after it. */
export function evaluate(p: Program, v: BotView, memory: Memory): {trace: Trace; memory: Memory} {
    const main = flowOf(p, p.main);
    if (!main) return {trace: {chain: [], act: null}, memory};
    const r = evalFrame(p, main, {}, "", 0, v, memory);
    return {trace: {chain: r.chain, act: r.act}, memory: r.memory};
}

/** The workflows `name` calls, directly. */
export function callsOf(p: Program, name: string): string[] {
    return (flowOf(p, name)?.rows ?? []).flatMap((r) => ("call" in r.then ? [r.then.call] : []));
}

/** Whether `from` is reached by following calls from `to`: a call from `from` to `to` would be a cycle. */
export function wouldCycle(p: Program, from: string, to: string): boolean {
    const seen = new Set<string>();
    const stack = [to];
    while (stack.length) {
        const f = stack.pop() ?? "";
        if (f === from) return true;
        if (seen.has(f)) continue;
        seen.add(f);
        stack.push(...callsOf(p, f));
    }
    return false;
}

export interface ResKind {
    name: string;
    verb: string;
    loot: string;
}

export const RESOURCES: ResKind[] = [
    {name: "Willow", verb: "Cut", loot: "Willow logs"},
    {name: "Oak", verb: "Cut", loot: "Oak logs"},
    {name: "Iron rock", verb: "Mine", loot: "Iron ore"},
    {name: "Copper rock", verb: "Mine", loot: "Copper ore"},
];

export const FOODS = ["Shark", "Lobster", "Trout", "Shrimps"];
export const HEALS: Record<string, number> = {Shark: 20, Lobster: 12, Trout: 7, Shrimps: 3};
export const TOOLS = ["Bronze axe", "Bronze pickaxe"];
export const ITEMS = [...FOODS, ...RESOURCES.map((r) => r.loot), ...TOOLS];

export const COND_KINDS: Cond["k"][] = [
    "hpBelow",
    "hpAtLeast",
    "attacked",
    "wildPlayer",
    "noProgress",
    "invFull",
    "inView",
    "has",
    "outOf",
    "at",
    "otherwise",
];

export const COND_LABEL: Record<Cond["k"], string> = {
    otherwise: "Otherwise",
    invFull: "Inventory full",
    hpBelow: "HP below",
    hpAtLeast: "HP at least",
    attacked: "Attacked by an NPC",
    wildPlayer: "Player near in the wilderness",
    noProgress: "No progress for",
    inView: "In view",
    has: "Have",
    outOf: "Out of",
    at: "At",
};

/** The actions the editor offers; walking and the bank's are the shipped workflows'. */
export const ACT_KINDS: Act["k"][] = ["gather", "eat", "fight", "logout", "stop"];

export const ACT_LABEL: Record<Act["k"], string> = {
    walk: "Step toward",
    withdraw: "Withdraw",
    deposit: "Deposit",
    gather: "Gather",
    eat: "Eat",
    fight: "Fight back",
    logout: "Log out",
    stop: "Stop and say why",
};

export function defaultCond(k: Cond["k"]): Cond {
    switch (k) {
        case "hpBelow":
            return {k, pct: 50};
        case "hpAtLeast":
            return {k, pct: 80};
        case "noProgress":
            return {k, min: 5};
        case "inView":
            return {k, res: "Willow"};
        case "has":
            return {k, n: {num: 5}, items: {list: "Food"}};
        case "outOf":
            return {k, items: {list: "Food"}};
        case "at":
            return {k, place: {place: "My bank"}};
        default:
            return {k};
    }
}

export function defaultAct(k: Act["k"]): Act {
    switch (k) {
        case "walk":
            return {k, to: {place: "My bank"}};
        case "withdraw":
            return {k, n: {num: 5}, items: {list: "Food"}};
        case "deposit":
        case "eat":
            return {k, items: {list: "Food"}};
        case "gather":
            return {k, res: "Willow"};
        default:
            return {k};
    }
}

export function defaultArg(kind: ParamKind): Val {
    if (kind === "list") return {list: "Food"};
    if (kind === "place") return {place: "My bank"};
    return {num: 5};
}

/** A Then as one line of text: "Eat Food", "Cut Willow", "Have 5 Food". */
export function thenText(t: Then, env: Env = {}): string {
    if ("call" in t) return [t.call, ...Object.values(t.args).map((a) => valText(a, env))].join(" ");
    const a = t.act;
    switch (a.k) {
        case "gather":
            return `${RESOURCES.find((r) => r.name === a.res)?.verb ?? "Gather"} ${a.res}`;
        case "eat":
        case "deposit":
            return `${ACT_LABEL[a.k]} ${valText(a.items, env)}`;
        case "withdraw":
            return `${ACT_LABEL[a.k]} ${valText(a.n, env)} ${valText(a.items, env)}`;
        case "walk":
            return `${ACT_LABEL[a.k]} ${valText(a.to, env)}`;
        default:
            return ACT_LABEL[a.k];
    }
}

let nextId = 0;
export const rowId = () => `r${++nextId}`;

const row = (when: Cond, then: Then): Row => ({id: rowId(), when, then});
const call = (name: string, args: Record<string, Val> = {}): Then => ({call: name, args});
const act = (a: Act): Then => ({act: a});
const MY_BANK: Val = {place: "My bank"};

/** The workflows that come with every program, read only: what built-in goals would otherwise be. */
export const SHIPPED: Record<string, Flow> = {
    "Walk to": {
        name: "Walk to",
        params: [{name: "Place", kind: "place"}],
        done: [{k: "at", place: {param: "Place"}}],
        rows: [{id: "walk", when: {k: "otherwise"}, then: act({k: "walk", to: {param: "Place"}})}],
    },
    Have: {
        name: "Have",
        params: [
            {name: "N", kind: "number"},
            {name: "Items", kind: "list"},
        ],
        done: [{k: "has", n: {param: "N"}, items: {param: "Items"}}],
        rows: [
            {
                id: "withdraw",
                when: {k: "at", place: MY_BANK},
                then: act({k: "withdraw", n: {param: "N"}, items: {param: "Items"}}),
            },
            {id: "go", when: {k: "otherwise"}, then: call("Walk to", {Place: MY_BANK})},
        ],
    },
    "Bank: deposit": {
        name: "Bank: deposit",
        params: [{name: "Items", kind: "list"}],
        done: [{k: "outOf", items: {param: "Items"}}],
        rows: [
            {id: "deposit", when: {k: "at", place: MY_BANK}, then: act({k: "deposit", items: {param: "Items"}})},
            {id: "go", when: {k: "otherwise"}, then: call("Walk to", {Place: MY_BANK})},
        ],
    },
};

export const isShipped = (name: string) => name in SHIPPED;

/** The workflows a new program starts with besides its main one: ordinary workflows, edited like any other. */
function starterFlows(): Record<string, Flow> {
    return {
        "Stay fed": {
            name: "Stay fed",
            params: [{name: "Food", kind: "list"}],
            done: [{k: "hpAtLeast", pct: 80}],
            rows: [
                row({k: "outOf", items: {param: "Food"}}, call("Have", {N: {num: 5}, Items: {param: "Food"}})),
                row({k: "otherwise"}, act({k: "eat", items: {param: "Food"}})),
            ],
        },
        "Stay safe": {
            name: "Stay safe",
            params: [],
            done: [
                {k: "attacked", not: true},
                {k: "wildPlayer", not: true},
            ],
            rows: [row({k: "attacked"}, act({k: "fight"})), row({k: "wildPlayer"}, call("Walk to", {Place: MY_BANK}))],
        },
    };
}

function gatherer(name: string, res: string, loot: string, spot: string): Program {
    return {
        main: name,
        lists: {
            Food: ["Shark", "Lobster", "Trout"],
            Logs: ["Willow logs", "Oak logs"],
            Ores: ["Iron ore", "Copper ore"],
        },
        places: {"My bank": {spot: "Bank"}, "Willow spot": {spot: "Willows"}, "Mine spot": {spot: "Mine"}},
        flows: {
            [name]: {
                name,
                params: [],
                done: [],
                rows: [
                    row({k: "hpBelow", pct: 50}, call("Stay fed", {Food: {list: "Food"}})),
                    row({k: "attacked"}, call("Stay safe")),
                    row({k: "wildPlayer"}, call("Stay safe")),
                    row({k: "noProgress", min: 5}, act({k: "stop"})),
                    row({k: "invFull"}, call("Bank: deposit", {Items: {list: loot}})),
                    row({k: "inView", res}, act({k: "gather", res})),
                    row({k: "otherwise"}, call("Walk to", {Place: {place: spot}})),
                ],
            },
            ...starterFlows(),
        },
    };
}

export const TEMPLATES: Record<string, () => Program> = {
    Woodcutter: () => gatherer("Woodcutter", "Willow", "Logs", "Willow spot"),
    Miner: () => gatherer("Miner", "Iron rock", "Ores", "Mine spot"),
};
