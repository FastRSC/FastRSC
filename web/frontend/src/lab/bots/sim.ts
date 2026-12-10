// A small area that runs a Program, for trying the builder without a server: trees and rocks that deplete and
// respawn, a bank across a bridge, two shops, goblins that drop coins, two other players who take trees, and a mugger
// that attacks. The program is evaluated only when a fact it read changed; `always` evaluates every tick instead.

import {
    changedFact,
    compare,
    evaluate,
    flowOf,
    get,
    thenText,
    watch,
    FOODS,
    HEALS,
    METALS,
    RESOURCES,
    SKILLS,
    TOOLS,
    VIEW,
    type BotView,
    type Do,
    type Failure,
    type Memory,
    type Place,
    type Program,
    type Reads,
    type RFact,
    type RSubject,
    type Trace,
    type Where,
} from "./program.ts";

export const W = 28;
export const H = 18;
export const TICK_MS = 640;
export const INV_SIZE = 30;
const WILD_ROWS = 3;
/** How long a failed action is remembered: 30 s. */
export const FAIL_TICKS = Math.round(30_000 / TICK_MS);

export const Tile = {Grass: 0, Water: 1, Bridge: 2, Bank: 3, Wild: 4, Shop: 5} as const;
export type Tile = (typeof Tile)[keyof typeof Tile];

export interface Spot {
    name: string;
    x: number;
    y: number;
    r: number;
}

export const SPOTS: Spot[] = [
    {name: "Bank", x: 3, y: 9, r: 2},
    {name: "Lumbridge", x: 4, y: 15, r: 1},
    {name: "Bob's Axes", x: 7, y: 4, r: 1},
    {name: "General store", x: 25, y: 5, r: 1},
    {name: "Willows", x: 19, y: 7, r: 3},
    {name: "Oaks", x: 15, y: 4, r: 2},
    {name: "Mine", x: 22, y: 14, r: 2},
    {name: "Goblins", x: 14, y: 14, r: 2},
    {name: "Wilderness", x: 20, y: 1, r: 1},
];

export const LUMBRIDGE = {x: 4, y: 15};

export interface Shop {
    name: string;
    sells: Record<string, number>;
}

export const SHOPS: Shop[] = [
    {
        name: "Bob's Axes",
        sells: {"Bronze axe": 16, "Iron axe": 56, "Steel axe": 200, "Bronze pickaxe": 1, "Iron pickaxe": 140},
    },
    {name: "General store", sells: {"Bronze axe": 24}},
];

export interface Res {
    id: number;
    kind: string;
    x: number;
    y: number;
    respawnAt: number;
    /** "me", another player's name, or null. */
    takenBy: string | null;
}

export interface Other {
    name: string;
    x: number;
    y: number;
    target: number | null;
    leaveAt: number;
}

export interface Npc {
    name: string;
    x: number;
    y: number;
    homeX: number;
    homeY: number;
    hp: number;
    maxHp: number;
    level: number;
    respawnAt: number;
}

export interface Pile {
    x: number;
    y: number;
    item: string;
    n: number;
    until: number;
}

export interface LogLine {
    tick: number;
    text: string;
}

export interface Sim {
    tick: number;
    seed: number;
    tiles: Tile[];
    blocked: boolean;
    me: {x: number; y: number; hp: number; maxHp: number; inv: string[]; worn: string | null; coins: number};
    levels: Record<string, number>;
    fatigue: number;
    banked: Record<string, number>;
    res: Res[];
    others: Other[];
    npcs: Npc[];
    ground: Pile[];
    /** The fight the bot is in; `theirs` when the NPC started it. */
    combat: {npc: Npc; rounds: number; theirs: boolean} | null;
    /** The resource the bot is gathering. */
    target: number | null;
    /** The NPC the bot is going for. */
    prey: Npc | null;
    lastProgress: number;
    lastDeath: number;
    /** The latest reason a goal could not go on, for a stop's "why". */
    lastBlock: string | null;
    stopped: string | null;
    outOfStock: boolean;
    /** Coins after a death. */
    respawnCoins: number;
    fails: Failure[];
    vars: Record<string, number>;
    log: LogLine[];
    path: {x: number; y: number}[];
    trace: Trace | null;
    /** The rows each running workflow has started, between ticks. */
    memory: Memory;
    /** What the latest evaluation read, the program it ran and whether it changed the memory. */
    reads: Reads | null;
    evalFor: Program | null;
    memChanged: boolean;
    /** Evaluate every tick, not only when a fact changed: for checking the two agree. */
    always: boolean;
    /** Recent ticks: what changed to evaluate again, or null when nothing did and the tick was skipped. */
    evals: {tick: number; why: string | null}[];
    /** The latest click the bot made on the world: on a tile to walk there, or on something to act on it. */
    click: {x: number; y: number; kind: "walk" | "act"; seq: number} | null;
    /** Counts the ticks on which the active goal changed something, for the editor's pulse. */
    acted: number;
    /** The tick on which the active goal last changed something. */
    actedAt: number;
    /** The rows whose goal could not be done when last evaluated, by id and reason, so each is logged once. */
    cants: string[];
}

export const BRIDGE = {x: 10, y: 9};

const spot = (name: string) => SPOTS.find((s) => s.name === name) ?? {name, x: 0, y: 0, r: 0};

function makeTiles(): Tile[] {
    const t: Tile[] = [];
    const shops = SHOPS.map((sh) => spot(sh.name));
    for (let y = 0; y < H; y++) {
        for (let x = 0; x < W; x++) {
            let k: Tile = Tile.Grass;
            if (y < WILD_ROWS) k = Tile.Wild;
            if (x === 10 || x === 11) k = y === BRIDGE.y ? Tile.Bridge : Tile.Water;
            if (x >= 1 && x <= 5 && y >= 7 && y <= 11) k = Tile.Bank;
            if (shops.some((sp) => dist(x, y, sp.x, sp.y) <= sp.r)) k = Tile.Shop;
            t.push(k);
        }
    }
    return t;
}

export function newSim(seed = 1): Sim {
    let id = 0;
    const res = (kind: string, x: number, y: number): Res => ({id: id++, kind, x, y, respawnAt: 0, takenBy: null});
    const npc = (name: string, x: number, y: number, hp: number, level: number): Npc => ({
        name,
        x,
        y,
        homeX: x,
        homeY: y,
        hp,
        maxHp: hp,
        level,
        respawnAt: 0,
    });
    return {
        tick: 0,
        seed,
        tiles: makeTiles(),
        blocked: false,
        me: {
            x: 3,
            y: 9,
            hp: 30,
            maxHp: 30,
            inv: ["Bronze axe", "Bronze pickaxe", ...Array<string>(3).fill("Trout")],
            worn: null,
            coins: 0,
        },
        levels: Object.fromEntries(SKILLS.map((k) => [k, k === "Hits" ? 30 : k === "Prayer" ? 20 : 30])),
        fatigue: 0,
        banked: {Lobster: 4, Trout: 20, "Iron axe": 1},
        res: [
            res("Willow", 17, 5),
            res("Willow", 20, 5),
            res("Willow", 22, 7),
            res("Willow", 18, 8),
            res("Willow", 21, 9),
            res("Willow", 16, 10),
            res("Oak", 14, 3),
            res("Oak", 16, 4),
            res("Iron rock", 21, 13),
            res("Iron rock", 23, 13),
            res("Iron rock", 22, 15),
            res("Copper rock", 24, 15),
            res("Copper rock", 20, 15),
        ],
        others: [
            {name: "Woody12", x: 24, y: 10, target: null, leaveAt: 0},
            {name: "Zezima", x: 17, y: 12, target: null, leaveAt: 0},
        ],
        npcs: [
            npc("Mugger", 25, 11, 12, 10),
            npc("Goblin", 13, 13, 5, 5),
            npc("Goblin", 15, 15, 5, 5),
            npc("Goblin", 13, 16, 5, 5),
        ],
        ground: [],
        combat: null,
        target: null,
        prey: null,
        lastProgress: 0,
        lastDeath: 0,
        lastBlock: null,
        stopped: null,
        outOfStock: false,
        respawnCoins: 0,
        fails: [],
        vars: {},
        log: [],
        path: [],
        trace: null,
        memory: {},
        reads: null,
        evalFor: null,
        memChanged: false,
        always: false,
        evals: [],
        click: null,
        acted: 0,
        actedAt: 0,
        cants: [],
    };
}

/** mulberry32 over the sim's seed. */
function rand(s: Sim): number {
    let t = (s.seed = (s.seed + 0x6d2b79f5) | 0);
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const randInt = (s: Sim, lo: number, hi: number) => lo + Math.floor(rand(s) * (hi - lo + 1));

function say(s: Sim, text: string) {
    s.log.push({tick: s.tick, text});
    if (s.log.length > 200) s.log.splice(0, s.log.length - 200);
}

const dist = (ax: number, ay: number, bx: number, by: number) => Math.max(Math.abs(ax - bx), Math.abs(ay - by));
const up = (s: Sim, r: Res) => r.respawnAt <= s.tick;
const alive = (n: Npc) => n.hp > 0;
const lootOf = (kind: string) => RESOURCES.find((r) => r.name === kind)?.loot ?? kind;
const tileAt = (s: Sim, x: number, y: number) => s.tiles[y * W + x];

function solid(s: Sim, x: number, y: number): boolean {
    if (x < 0 || y < 0 || x >= W || y >= H) return true;
    const t = tileAt(s, x, y);
    if (t === Tile.Water) return true;
    if (t === Tile.Bridge && s.blocked) return true;
    return s.res.some((r) => r.x === x && r.y === y);
}

/** The shortest 8-way walk from (x, y) to a tile `goal` accepts, without cutting corners; null when there is none. */
function findPath(
    s: Sim,
    x: number,
    y: number,
    goal: (x: number, y: number) => boolean,
    ignoreBlock = false,
): {x: number; y: number}[] | null {
    if (goal(x, y)) return [];
    const was = s.blocked;
    if (ignoreBlock) s.blocked = false;
    const prev = new Int32Array(W * H).fill(-1);
    const start = y * W + x;
    prev[start] = start;
    const queue = [start];
    let found = -1;
    for (let qi = 0; qi < queue.length && found < 0; qi++) {
        const c = queue[qi];
        const cx = c % W;
        const cy = (c - cx) / W;
        for (let dy = -1; dy <= 1 && found < 0; dy++) {
            for (let dx = -1; dx <= 1; dx++) {
                if (!dx && !dy) continue;
                const nx = cx + dx;
                const ny = cy + dy;
                if (solid(s, nx, ny)) continue;
                if (dx && dy && (solid(s, cx + dx, cy) || solid(s, cx, cy + dy))) continue;
                const n = ny * W + nx;
                if (prev[n] !== -1) continue;
                prev[n] = c;
                if (goal(nx, ny)) {
                    found = n;
                    break;
                }
                queue.push(n);
            }
        }
    }
    s.blocked = was;
    if (found < 0) return null;
    const path: {x: number; y: number}[] = [];
    for (let c = found; c !== start; c = prev[c] ?? start) path.push({x: c % W, y: Math.floor(c / W)});
    return path.reverse();
}

export function spotOf(p: Place): Spot | null {
    if ("spot" in p) return spot(p.spot);
    if ("x" in p) return {name: `(${p.x}, ${p.y})`, x: p.x, y: p.y, r: 0};
    return null;
}

const failed = (s: Sim, shop: string) => s.fails.some((f) => f.where === shop);

/** The shops selling one of `items`, not remembered as failed. */
const openShops = (s: Sim, items: string[]) =>
    SHOPS.filter((sh) => !failed(s, sh.name) && items.some((i) => Object.hasOwn(sh.sells, i)));

/** Where to buy one of `items`: the open shops where the bot can afford one, else all the open shops. */
function buyShops(s: Sim, items: string[]): Shop[] {
    const open = openShops(s, items);
    const afford = open.filter((sh) => items.some((i) => (get(sh.sells, i) ?? Infinity) <= s.me.coins));
    return afford.length ? afford : open;
}

const shopAt = (x: number, y: number) =>
    SHOPS.find((sh) => {
        const sp = spot(sh.name);
        return dist(x, y, sp.x, sp.y) <= sp.r;
    }) ?? null;

/** Whether a tile is in a place. */
function inPlace(s: Sim, p: Place): (x: number, y: number) => boolean {
    if ("area" in p) {
        const want = p.area === "bank" ? Tile.Bank : Tile.Wild;
        return (x, y) => tileAt(s, x, y) === want;
    }
    if ("shop" in p) {
        const shops = buyShops(s, p.shop);
        return (x, y) => {
            const sh = shopAt(x, y);
            return sh != null && shops.includes(sh);
        };
    }
    const sp = spotOf(p);
    return (x, y) => sp != null && dist(x, y, sp.x, sp.y) <= sp.r;
}

const nextTo = (t: {x: number; y: number}) => (x: number, y: number) => dist(x, y, t.x, t.y) === 1;
const isTool = (item: string) => TOOLS.includes(item);
const freeRes = (s: Sim, r: Res) => up(s, r) && (r.takenBy == null || r.takenBy === "me");

function count(s: Sim, item: string, where: Where): number {
    const me = s.me;
    if (item === "Coins") return where === "inventory" || where === "held" ? me.coins : (get(s.banked, "Coins") ?? 0);
    const inv = me.inv.filter((i) => i === item).length;
    const worn = me.worn === item ? 1 : 0;
    if (where === "inventory") return inv;
    if (where === "equipment") return worn;
    if (where === "bank") return s.banked[item] ?? 0;
    return inv + worn;
}

function priceOf(s: Sim, items: string[]): number | null {
    const prices = (shops: Shop[]) =>
        shops.flatMap((sh) => items.flatMap((i) => (Object.hasOwn(sh.sells, i) ? [sh.sells[i] ?? 0] : [])));
    const open = prices(openShops(s, items));
    const any = open.length ? open : prices(SHOPS);
    return any.length ? Math.min(...any) : null;
}

/** Where a subject is, and what it is when it is a being; null when the selector finds nothing. */
function select(
    s: Sim,
    of: RSubject,
): {x: number; y: number; npc?: Npc; self?: true; player?: Other; place?: Place} | null {
    const me = s.me;
    const nearestOf = <T extends {x: number; y: number}>(xs: T[]) =>
        xs
            .filter((x) => dist(x.x, x.y, me.x, me.y) <= VIEW)
            .sort((a, b) => dist(a.x, a.y, me.x, me.y) - dist(b.x, b.y, me.x, me.y))
            .at(0) ?? null;
    switch (of.s) {
        case "self":
            return {x: me.x, y: me.y, self: true};
        case "player": {
            const o = nearestOf(s.others);
            return o && {x: o.x, y: o.y, player: o};
        }
        case "attacker":
            return s.combat?.theirs ? {x: s.combat.npc.x, y: s.combat.npc.y, npc: s.combat.npc} : null;
        case "target": {
            const n = s.combat && !s.combat.theirs ? s.combat.npc : s.prey;
            return n && alive(n) ? {x: n.x, y: n.y, npc: n} : null;
        }
        case "npc": {
            const n = nearestOf(s.npcs.filter((x) => alive(x) && of.of.includes(x.name)));
            return n && {x: n.x, y: n.y, npc: n};
        }
        case "object":
            return nearestOf(s.res.filter((r) => freeRes(s, r) && of.of.includes(r.kind)));
        case "ground":
            return nearestOf(s.ground.filter((g) => of.of.includes(g.item)));
        case "place": {
            const goal = inPlace(s, of.place);
            let best: {x: number; y: number} | null = null;
            for (let y = 0; y < H; y++) {
                for (let x = 0; x < W; x++) {
                    if (goal(x, y) && (!best || dist(x, y, me.x, me.y) < dist(best.x, best.y, me.x, me.y))) {
                        best = {x, y};
                    }
                }
            }
            return best && {...best, place: of.place};
        }
    }
}

/** A fact's value: a number, a yes or no; null when its subject is not found or it does not apply. */
function factOf(s: Sim, f: RFact): number | boolean | null {
    const me = s.me;
    const it = select(s, f.of);
    if (!it) return null;
    const being = it.self ? {hp: me.hp, maxHp: me.maxHp} : it.npc;
    const items = f.items ?? [];
    switch (f.p) {
        case "hits":
            return being ? being.hp : null;
        case "hitsMax":
            return being ? being.maxHp : null;
        case "hitsPct":
            return being ? Math.round((100 * being.hp) / being.maxHp) : null;
        case "level":
            return f.skill === "Hits" && !f.base ? me.hp : (s.levels[f.skill ?? ""] ?? null);
        case "combatLevel":
            return it.self ? 32 : it.npc ? it.npc.level : it.player ? 40 : null;
        case "distance":
            return dist(it.x, it.y, me.x, me.y);
        case "wildLevel":
            return it.y < WILD_ROWS ? WILD_ROWS - it.y : 0;
        case "attackingMe":
            return it.npc ? s.combat?.npc === it.npc && s.combat.theirs : it.player ? false : null;
        case "inCombat":
            return s.combat != null;
        case "count":
            return items.reduce((n, i) => n + count(s, i, f.in ?? "inventory"), 0);
        case "holding":
            return items.reduce((n, i) => n + count(s, i, f.in ?? "inventory"), 0) > 0;
        case "around": {
            const within = f.within ?? 0;
            const near = (x: number, y: number) => dist(x, y, me.x, me.y) <= within;
            if (f.what === "players") return s.others.filter((o) => near(o.x, o.y)).length;
            return s.npcs.filter((n) => alive(n) && items.includes(n.name) && near(n.x, n.y)).length;
        }
        case "coins":
            return me.coins;
        case "freeSlots":
            return INV_SIZE - invUsed(s);
        case "prayer":
            return get(s.levels, "Prayer") ?? 0;
        case "fatigue":
            return Math.floor(s.fatigue);
        case "since":
            return ((s.tick - (f.event === "death" ? s.lastDeath : s.lastProgress)) * TICK_MS) / 60_000;
        case "price":
            return priceOf(s, items);
        case "sold":
            return priceOf(s, items) != null;
        case "var":
            return s.vars[f.name ?? ""] ?? 0;
        default:
            return null;
    }
}

const invUsed = (s: Sim) => s.me.inv.length + (s.me.coins > 0 ? 1 : 0);

export function view(s: Sim): BotView {
    const me = s.me;
    return {
        test: (f, op, rhs) => {
            if (f.p === "in") {
                const it = select(s, f.of);
                if (!it || typeof rhs !== "object" || Array.isArray(rhs)) return null;
                return inPlace(s, rhs)(it.x, it.y) === (op === "is");
            }
            if (f.p === "holding") {
                const items = Array.isArray(rhs) ? rhs : [];
                return items.some((i) => count(s, i, f.in ?? "inventory") > 0) === (op === "has");
            }
            const v = factOf(s, f);
            if (v == null || (typeof rhs !== "number" && typeof rhs !== "boolean")) return null;
            return compare(v, op, rhs);
        },
        read: (f) => {
            const v = factOf(s, f);
            return typeof v === "number" ? v : null;
        },
        show: (f) => {
            if (f.p === "holding") {
                const items = f.items ?? [];
                return String(items.reduce((n, i) => n + count(s, i, f.in ?? "inventory"), 0));
            }
            const v = factOf(s, f);
            if (v == null) return "none";
            if (typeof v === "boolean") return v ? "yes" : "no";
            if (f.p === "since") return `${Math.floor(v)}:${String(Math.floor((v * 60) % 60)).padStart(2, "0")}`;
            return Number.isInteger(v) ? String(v) : v.toFixed(1);
        },
        hp: me.hp,
        maxHp: me.maxHp,
        invUsed: invUsed(s),
        invSize: INV_SIZE,
        attacker: s.combat?.theirs ? s.combat.npc.name : null,
        count: (item, where) => count(s, item, where),
        near: (name, within) => {
            const near = (x: number, y: number) => dist(x, y, me.x, me.y) <= within;
            return (
                s.res.filter((r) => r.kind === name && freeRes(s, r) && near(r.x, r.y)).length +
                s.npcs.filter((n) => n.name === name && alive(n) && near(n.x, n.y)).length +
                s.ground.filter((g) => g.item === name && near(g.x, g.y)).length
            );
        },
        variable: (name) => s.vars[name] ?? 0,
        hasTool: (res) => toolFor(s, res) != null,
        at: (p) => inPlace(s, p)(me.x, me.y),
        atBank: () => tileAt(s, me.x, me.y) === Tile.Bank,
        shopHere: (items) => {
            const sh = shopAt(me.x, me.y);
            if (!sh || failed(s, sh.name)) return null;
            const offers = items.flatMap((i) =>
                Object.hasOwn(sh.sells, i) ? [{item: i, price: sh.sells[i] ?? 0}] : [],
            );
            const best = offers.find((o) => o.price <= me.coins) ?? offers.at(-1);
            return best ? {shop: sh.name, ...best} : null;
        },
        price: (items) => priceOf(s, items),
        route: (p) => {
            const goal = inPlace(s, p);
            const path = findPath(s, me.x, me.y, goal);
            if (path) return {tiles: path.length};
            if ("shop" in p && !openShops(s, p.shop).length) {
                const why = s.fails.map((f) => f.why).join(", ");
                return {blocked: why ? `no shop left: ${why}` : "no shop sells one"};
            }
            const blocked = s.blocked && findPath(s, me.x, me.y, goal, true);
            return {blocked: blocked ? "no path: the bridge is blocked" : "no path"};
        },
        failures: s.fails.filter((f) => f.until > s.tick),
    };
}

/** The best tool held or worn for a resource. */
function toolFor(s: Sim, res: string): string | null {
    const mine = RESOURCES.find((r) => r.name === res)?.verb === "Mine";
    const have = [...s.me.inv, ...(s.me.worn ? [s.me.worn] : [])];
    const tools = TOOLS.filter((t) => t.endsWith(mine ? "pickaxe" : " axe") && have.includes(t));
    return tools.at(0) ?? null;
}

function progress(s: Sim) {
    s.lastProgress = s.tick;
    s.lastBlock = null;
}

/** One step toward a tile `goal` accepts; false with lastBlock set when there is no way. */
function stepTo(s: Sim, goal: (x: number, y: number) => boolean, what: string): boolean {
    const path = findPath(s, s.me.x, s.me.y, goal);
    if (!path) {
        s.lastBlock = `${what}: ${s.blocked && findPath(s, s.me.x, s.me.y, goal, true) ? "the bridge is blocked" : "no path"}`;
        s.path = [];
        return false;
    }
    s.path = path;
    const next = path.at(0);
    if (!next) return true;
    const end = path.at(-1) ?? next;
    if (s.click?.kind !== "walk" || s.click.x !== end.x || s.click.y !== end.y) clickAt(s, end.x, end.y, "walk");
    if (s.combat) {
        if (s.combat.rounds < 3) return true;
        say(s, `Escaped ${s.combat.npc.name}`);
        s.combat = null;
    }
    s.me.x = next.x;
    s.me.y = next.y;
    s.path = path.slice(1);
    s.acted++;
    return true;
}

function clickAt(s: Sim, x: number, y: number, kind: "walk" | "act") {
    s.click = {x, y, kind, seq: (s.click?.seq ?? 0) + 1};
}

function releaseTarget(s: Sim) {
    const t = s.target == null ? null : s.res[s.target];
    if (t?.takenBy === "me") t.takenBy = null;
    s.target = null;
}

function gather(s: Sim, kind: string) {
    let t = s.target == null ? null : s.res[s.target];
    if (t && (t.kind !== kind || !up(s, t) || (t.takenBy != null && t.takenBy !== "me"))) {
        if (t.kind === kind && t.takenBy != null && t.takenBy !== "me" && up(s, t)) {
            say(s, `${kind} taken by ${t.takenBy}, next nearest`);
        }
        if (t.takenBy === "me") t.takenBy = null;
        s.target = null;
        t = null;
    }
    if (!t) {
        const free = s.res
            .filter((r) => r.kind === kind && up(s, r) && r.takenBy == null)
            .flatMap((r) => {
                const path = findPath(s, s.me.x, s.me.y, nextTo(r));
                return path && dist(r.x, r.y, s.me.x, s.me.y) <= VIEW ? [{r, len: path.length}] : [];
            })
            .sort((a, b) => a.len - b.len);
        const pick = free.at(0);
        if (!pick) {
            s.lastBlock = `${kind}: none reachable`;
            return;
        }
        t = pick.r;
        t.takenBy = "me";
        s.target = t.id;
    }
    if (dist(s.me.x, s.me.y, t.x, t.y) > 1) {
        stepTo(s, nextTo(t), kind);
        return;
    }
    s.path = [];
    if (s.combat) {
        s.lastBlock = `${kind}: in combat`;
        return;
    }
    if (s.click?.kind !== "act" || s.click.x !== t.x || s.click.y !== t.y) {
        clickAt(s, t.x, t.y, "act");
        s.acted++;
    }
    const mine = kind.endsWith("rock");
    const tool = toolFor(s, kind) ?? "";
    const tier = METALS.length - 1 - METALS.findIndex((m) => tool.startsWith(m));
    if (rand(s) < (mine ? 0.2 : 0.12 + 0.03 * tier)) {
        s.acted++;
        s.me.inv.push(lootOf(kind));
        s.fatigue = Math.min(100, s.fatigue + 0.25);
        progress(s);
        if (mine || rand(s) < 1 / 6) {
            t.respawnAt = s.tick + (mine ? randInt(s, 15, 30) : randInt(s, 30, 60));
            t.takenBy = null;
            s.target = null;
            say(s, mine ? `${kind} mined out, next nearest` : `${kind} fell, next nearest`);
        }
    }
}

/** Goes for the nearest NPC of that name and fights it. */
function kill(s: Sim, name: string) {
    const me = s.me;
    if (s.combat && !s.combat.theirs && s.combat.npc.name === name) return;
    let n = s.prey && alive(s.prey) && s.prey.name === name ? s.prey : null;
    if (!n) {
        n =
            s.npcs
                .filter((x) => x.name === name && alive(x) && dist(x.x, x.y, me.x, me.y) <= VIEW)
                .sort((a, b) => dist(a.x, a.y, me.x, me.y) - dist(b.x, b.y, me.x, me.y))
                .at(0) ?? null;
        s.prey = n;
    }
    if (!n) return;
    if (dist(n.x, n.y, me.x, me.y) > 1) {
        stepTo(s, nextTo(n), name);
        return;
    }
    s.path = [];
    if (s.combat) return;
    clickAt(s, n.x, n.y, "act");
    s.acted++;
    s.combat = {npc: n, rounds: 0, theirs: false};
}

function take(s: Sim, item: string) {
    const me = s.me;
    const pile = s.ground
        .filter((g) => g.item === item && dist(g.x, g.y, me.x, me.y) <= VIEW)
        .sort((a, b) => dist(a.x, a.y, me.x, me.y) - dist(b.x, b.y, me.x, me.y))
        .at(0);
    if (!pile) return;
    if (me.x !== pile.x || me.y !== pile.y) {
        stepTo(s, (x, y) => x === pile.x && y === pile.y, `Take ${item}`);
        return;
    }
    clickAt(s, pile.x, pile.y, "act");
    s.acted++;
    s.ground = s.ground.filter((g) => g !== pile);
    if (item === "Coins") me.coins += pile.n;
    else me.inv.push(...Array<string>(pile.n).fill(item));
    say(s, `Took ${pile.n} ${item.toLowerCase()}`);
    progress(s);
}

function buy(s: Sim, d: {n: number; items: string[]}, row: string) {
    const me = s.me;
    const sh = shopAt(me.x, me.y);
    if (!sh) return;
    const sp = spot(sh.name);
    clickAt(s, sp.x, sp.y, "act");
    s.acted++;
    if (s.outOfStock) {
        const why = `${sh.name} had none`;
        s.fails.push({row, where: sh.name, why, at: s.tick, until: s.tick + FAIL_TICKS});
        say(s, `${why}; remembered for 30 s`);
        return;
    }
    const item = d.items.find((i) => Object.hasOwn(sh.sells, i) && (sh.sells[i] ?? 0) <= me.coins);
    if (!item) return;
    const price = sh.sells[item] ?? 0;
    me.coins -= price;
    me.inv.push(item);
    say(s, `Bought ${item} for ${price} coins`);
    progress(s);
}

function act(s: Sim, d: Do, row: string) {
    const me = s.me;
    if (d.k !== "gather") releaseTarget(s);
    if (d.k !== "kill") s.prey = null;
    switch (d.k) {
        case "gather":
            gather(s, d.res);
            return;
        case "walk":
            stepTo(s, inPlace(s, d.to), `Walk to ${d.name}`);
            return;
        case "deposit":
            depositWhere(s, (i) => d.items.includes(i));
            return;
        case "withdraw": {
            const item = d.items.find((i) => (s.banked[i] ?? 0) > 0);
            if (!item) return;
            const held =
                me.inv.filter((i) => d.items.includes(i)).length + (me.worn && d.items.includes(me.worn) ? 1 : 0);
            const n = Math.min(d.n - held, s.banked[item] ?? 0, INV_SIZE - invUsed(s));
            if (n <= 0) return;
            s.banked[item] = (s.banked[item] ?? 0) - n;
            me.inv.push(...Array<string>(n).fill(item));
            const bank = spot("Bank");
            clickAt(s, bank.x, bank.y, "act");
            s.acted++;
            say(s, `Withdrew ${n} ${item}`);
            return;
        }
        case "buy":
            buy(s, d, row);
            return;
        case "equip": {
            const item = d.items.find((i) => me.inv.includes(i));
            if (!item) return;
            me.inv.splice(me.inv.indexOf(item), 1);
            if (me.worn) me.inv.push(me.worn);
            me.worn = item;
            s.acted++;
            say(s, `Equipped ${item}`);
            return;
        }
        case "kill":
            kill(s, d.npc);
            return;
        case "take":
            take(s, d.item);
            return;
        case "set":
            s.vars[d.name] = d.value;
            s.acted++;
            return;
        case "eat": {
            const item = d.items.find((i) => me.inv.includes(i));
            if (!item) return;
            me.inv.splice(me.inv.indexOf(item), 1);
            me.hp = Math.min(me.maxHp, me.hp + (HEALS[item] ?? 5));
            s.acted++;
            say(s, `Ate ${item}, HP ${me.hp}/${me.maxHp}`);
            return;
        }
        case "fight":
            return;
        case "logout":
            s.stopped = "Logged out";
            say(s, "Logged out");
            return;
        case "stop":
            s.stopped = `${d.why}: ${s.lastBlock ?? "nothing to do"}`;
            say(s, `Stopped. ${s.stopped}`);
            return;
    }
}

function depositWhere(s: Sim, pick: (item: string) => boolean) {
    const out = s.me.inv.filter(pick);
    if (!out.length) return;
    const bank = spot("Bank");
    clickAt(s, bank.x, bank.y, "act");
    s.acted++;
    s.me.inv = s.me.inv.filter((i) => !pick(i));
    const counts = new Map<string, number>();
    for (const i of out) counts.set(i, (counts.get(i) ?? 0) + 1);
    for (const [i, n] of counts) s.banked[i] = (s.banked[i] ?? 0) + n;
    say(s, `Banked ${[...counts].map(([i, n]) => `${n} ${i}`).join(", ")}`);
    progress(s);
}

function others(s: Sim) {
    for (const o of s.others) {
        const t = o.target == null ? null : s.res[o.target];
        if (t && (!up(s, t) || t.takenBy !== o.name)) o.target = null;
        if (o.target == null) {
            if (rand(s) < 0.04) {
                const mine = s.target == null ? null : s.res[s.target];
                const walking = mine && dist(mine.x, mine.y, s.me.x, s.me.y) > 1;
                const free = s.res.filter((r) => up(s, r) && r.takenBy == null);
                const pick = walking && rand(s) < 0.3 ? mine : free.at(randInt(s, 0, free.length - 1));
                if (pick) claim(s, o, pick);
            } else if (rand(s) < 0.2) {
                const nx = o.x + randInt(s, -1, 1);
                const ny = o.y + randInt(s, -1, 1);
                if (!solid(s, nx, ny) && nx > 11 && ny >= WILD_ROWS) {
                    o.x = nx;
                    o.y = ny;
                }
            }
            continue;
        }
        const r = s.res[o.target];
        if (dist(o.x, o.y, r.x, r.y) > 1) {
            const path = findPath(s, o.x, o.y, nextTo(r));
            const next = path?.[0];
            if (next) {
                o.x = next.x;
                o.y = next.y;
            }
        } else if (s.tick >= o.leaveAt) {
            r.takenBy = null;
            o.target = null;
        } else if (rand(s) < 0.05) {
            r.respawnAt = s.tick + randInt(s, 30, 60);
            r.takenBy = null;
            o.target = null;
        }
    }
}

function claim(s: Sim, o: Other, r: Res) {
    r.takenBy = o.name;
    o.target = r.id;
    o.leaveAt = s.tick + randInt(s, 20, 50);
}

function fight(s: Sim) {
    const c = s.combat;
    if (!c) return;
    const me = s.me;
    const n = c.npc;
    c.rounds++;
    const goblin = n.name === "Goblin";
    if (rand(s) < (goblin ? 0.25 : 0.5)) me.hp = Math.max(0, me.hp - randInt(s, 1, goblin ? 1 : 4));
    if (rand(s) < 0.6) n.hp -= randInt(s, 1, 3);
    if (n.hp <= 0) {
        say(s, `Killed ${n.name}`);
        s.combat = null;
        s.prey = null;
        n.respawnAt = s.tick + (goblin ? 25 : 40);
        if (goblin) s.ground.push({x: n.x, y: n.y, item: "Coins", n: randInt(s, 4, 12), until: s.tick + 200});
        progress(s);
    } else if (me.hp <= 0) {
        die(s, `Died to ${n.name}`);
    }
}

function npcs(s: Sim) {
    const me = s.me;
    fight(s);
    for (const n of s.npcs) {
        if (!alive(n)) {
            if (s.tick >= n.respawnAt) {
                n.hp = n.maxHp;
                n.x = n.homeX;
                n.y = n.homeY;
            }
            continue;
        }
        if (s.combat?.npc === n) continue;
        if (n.name === "Mugger" && !s.combat && dist(n.x, n.y, me.x, me.y) <= 5 && rand(s) < 0.004) {
            attack(s);
            continue;
        }
        if (rand(s) < 0.3) {
            const nx = n.x + randInt(s, -1, 1);
            const ny = n.y + randInt(s, -1, 1);
            if (!solid(s, nx, ny) && dist(nx, ny, n.homeX, n.homeY) <= 3 && (nx !== me.x || ny !== me.y)) {
                n.x = nx;
                n.y = ny;
            }
        }
    }
    s.ground = s.ground.filter((g) => g.until > s.tick);
}

/** The mugger steps next to the bot and attacks it. */
export function attack(s: Sim) {
    const n = s.npcs.find((x) => x.name === "Mugger");
    if (s.combat || !n) return;
    if (n.hp <= 0) n.hp = n.maxHp;
    for (const [dx, dy] of [
        [1, 0],
        [-1, 0],
        [0, 1],
        [0, -1],
    ] as const) {
        if (!solid(s, s.me.x + dx, s.me.y + dy)) {
            n.x = s.me.x + dx;
            n.y = s.me.y + dy;
            break;
        }
    }
    s.combat = {npc: n, rounds: 0, theirs: true};
    say(s, `${n.name} attacks you`);
}

/** The bot dies: inventory and equipment lost, the bank kept, back at Lumbridge with the configured coins. */
export function die(s: Sim, why = "Died") {
    const me = s.me;
    me.inv = [];
    me.worn = null;
    me.coins = s.respawnCoins;
    me.hp = me.maxHp;
    me.x = LUMBRIDGE.x;
    me.y = LUMBRIDGE.y;
    s.combat = null;
    s.prey = null;
    s.path = [];
    s.lastDeath = s.tick;
    releaseTarget(s);
    say(s, `${why}; respawned at Lumbridge with ${me.coins} coins`);
}

/** The bot is moved to a random open tile away from where it is. */
export function teleport(s: Sim) {
    const me = s.me;
    for (let i = 0; i < 200; i++) {
        const x = randInt(s, 0, W - 1);
        const y = randInt(s, WILD_ROWS, H - 1);
        if (solid(s, x, y) || dist(x, y, me.x, me.y) < 8) continue;
        me.x = x;
        me.y = y;
        s.combat = null;
        s.path = [];
        releaseTarget(s);
        say(s, `Teleported to (${x}, ${y})`);
        return;
    }
}

/** Another player takes the resource the bot is going for, or the nearest free one. */
export function steal(s: Sim) {
    const mine = s.target == null ? null : s.res[s.target];
    const r =
        mine ??
        s.res
            .filter((x) => up(s, x) && x.takenBy == null)
            .sort((a, b) => dist(a.x, a.y, s.me.x, s.me.y) - dist(b.x, b.y, s.me.x, s.me.y))
            .at(0);
    if (!r) return;
    const o = s.others.reduce((a, b) => (dist(a.x, a.y, r.x, r.y) <= dist(b.x, b.y, r.x, r.y) ? a : b));
    if (o.target != null) s.res[o.target].takenBy = null;
    claim(s, o, r);
}

/** Lets a stopped bot go on, its no-progress time counted from now. */
export function resume(s: Sim) {
    if (!s.stopped) return;
    s.stopped = null;
    s.lastProgress = s.tick;
}

export function setBlocked(s: Sim, blocked: boolean) {
    s.blocked = blocked;
    say(s, blocked ? "The bridge is blocked" : "The bridge is clear");
}

export function setOutOfStock(s: Sim, out: boolean) {
    s.outOfStock = out;
    say(s, out ? "The shops are out of stock" : "The shops are restocked");
}

/** One game tick: the world moves, the program is evaluated if a fact it read changed, and its action takes a step. */
export function step(s: Sim, p: Program) {
    if (s.stopped) return;
    s.tick++;
    others(s);
    npcs(s);
    if (s.tick % 94 === 0 && s.me.hp < s.me.maxHp) s.me.hp++;
    s.fails = s.fails.filter((f) => f.until > s.tick);
    const v = view(s);
    let why: string | null;
    if (!s.reads || !s.trace) why = "start";
    else if (s.evalFor !== p) why = "program";
    else if (s.memChanged) why = "memory";
    else why = changedFact(s.reads, v) ?? (s.always ? "every tick" : null);
    s.evals.push({tick: s.tick, why});
    if (s.evals.length > 64) s.evals.splice(0, s.evals.length - 64);
    if (why != null) {
        const w = watch(v);
        const r = evaluate(p, w.view, s.memory);
        s.memChanged = JSON.stringify(r.memory) !== JSON.stringify(s.memory);
        s.trace = r.trace;
        s.memory = r.memory;
        s.reads = w.reads;
        s.evalFor = p;
        logCants(s, p, r.trace);
    }
    const trace = s.trace;
    if (!trace) return;
    const last = trace.chain.at(-1);
    const fired = last?.fired != null ? last.rows[last.fired] : undefined;
    if (fired?.waiting) s.lastBlock = fired.why;
    if (!trace.act) {
        releaseTarget(s);
        s.path = [];
        return;
    }
    const before = s.acted;
    act(s, trace.act, `${last?.path ?? ""}/${fired?.id ?? ""}`);
    if (s.acted !== before) s.actedAt = s.tick;
}

function logCants(s: Sim, p: Program, t: Trace) {
    const cants: string[] = [];
    for (const f of t.chain) {
        for (const [i, r] of f.rows.entries()) {
            if (r.verdict !== "cant") continue;
            const key = `${f.path}/${r.id}:${r.why}`;
            cants.push(key);
            const then = flowOf(p, f.flow)?.rows[i]?.then;
            if (!s.cants.includes(key) && then) say(s, `Can't ${thenText(then, f.env)}: ${r.why}`);
        }
    }
    s.cants = cants;
}

/** What the state panel shows of the bot besides its inventory. */
export function status(s: Sim): string {
    const parts = [`${invUsed(s)}/${INV_SIZE} inv`, `${s.me.coins} coins`, `fatigue ${Math.floor(s.fatigue)}%`];
    if (s.combat) parts.push(`fighting ${s.combat.npc.name} ${Math.max(0, s.combat.npc.hp)}/${s.combat.npc.maxHp}`);
    return parts.join(" · ");
}

export const isLoot = (item: string) => !FOODS.includes(item) && !isTool(item);
