// A small woodcutting and mining area that runs a Program, for trying the builder without a server: trees and rocks
// that deplete and respawn, a bank across a bridge, two other players who take trees, and an NPC that attacks.

import {
    evaluate,
    flowOf,
    thenText,
    FOODS,
    HEALS,
    RESOURCES,
    TOOLS,
    type BotView,
    type Do,
    type Memory,
    type Place,
    type Program,
    type Trace,
} from "./program.ts";

export const W = 28;
export const H = 18;
export const TICK_MS = 640;
export const INV_SIZE = 30;
const VIEW = 12;
const WILD_ROWS = 3;

export const Tile = {Grass: 0, Water: 1, Bridge: 2, Bank: 3, Wild: 4} as const;
export type Tile = (typeof Tile)[keyof typeof Tile];

export interface Spot {
    name: string;
    x: number;
    y: number;
    r: number;
}

export const SPOTS: Spot[] = [
    {name: "Bank", x: 3, y: 9, r: 2},
    {name: "Willows", x: 19, y: 7, r: 3},
    {name: "Oaks", x: 15, y: 4, r: 2},
    {name: "Mine", x: 21, y: 14, r: 2},
    {name: "Wilderness", x: 20, y: 1, r: 1},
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
    respawnAt: number;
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
    me: {x: number; y: number; hp: number; maxHp: number; inv: string[]};
    banked: Record<string, number>;
    res: Res[];
    others: Other[];
    npc: Npc;
    combat: {rounds: number} | null;
    target: number | null;
    lastProgress: number;
    /** The latest reason a goal could not go on, for a stop's "why". */
    lastBlock: string | null;
    stopped: string | null;
    log: LogLine[];
    path: {x: number; y: number}[];
    trace: Trace | null;
    /** The rows each running workflow has started, between ticks. */
    memory: Memory;
    /** The latest click the bot made on the world: on a tile to walk there, or on something to act on it. */
    click: {x: number; y: number; kind: "walk" | "act"; seq: number} | null;
    /** Counts the ticks on which the active goal changed something, for the editor's pulse. */
    acted: number;
    /** The tick on which the active goal last changed something. */
    actedAt: number;
    /** The rows whose goal could not be done last tick, by id and reason, so each is logged once. */
    cants: string[];
}

export const BRIDGE = {x: 10, y: 9};

function makeTiles(): Tile[] {
    const t: Tile[] = [];
    for (let y = 0; y < H; y++) {
        for (let x = 0; x < W; x++) {
            let k: Tile = Tile.Grass;
            if (y < WILD_ROWS) k = Tile.Wild;
            if (x === 10 || x === 11) k = y === BRIDGE.y ? Tile.Bridge : Tile.Water;
            if (x >= 1 && x <= 5 && y >= 7 && y <= 11) k = Tile.Bank;
            t.push(k);
        }
    }
    return t;
}

export function newSim(seed = 1): Sim {
    let id = 0;
    const res = (kind: string, x: number, y: number): Res => ({id: id++, kind, x, y, respawnAt: 0, takenBy: null});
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
        },
        banked: {Lobster: 4, Trout: 20},
        res: [
            res("Willow", 17, 5),
            res("Willow", 20, 5),
            res("Willow", 22, 7),
            res("Willow", 18, 8),
            res("Willow", 21, 9),
            res("Willow", 16, 10),
            res("Oak", 14, 3),
            res("Oak", 16, 4),
            res("Iron rock", 20, 13),
            res("Iron rock", 22, 13),
            res("Iron rock", 21, 15),
            res("Copper rock", 23, 15),
            res("Copper rock", 19, 15),
        ],
        others: [
            {name: "Woody12", x: 24, y: 10, target: null, leaveAt: 0},
            {name: "Zezima", x: 15, y: 12, target: null, leaveAt: 0},
        ],
        npc: {name: "Mugger", x: 24, y: 11, homeX: 24, homeY: 11, hp: 12, maxHp: 12, respawnAt: 0},
        combat: null,
        target: null,
        lastProgress: 0,
        lastBlock: null,
        stopped: null,
        log: [],
        path: [],
        trace: null,
        memory: {},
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
const lootOf = (kind: string) => RESOURCES.find((r) => r.name === kind)?.loot ?? kind;

function solid(s: Sim, x: number, y: number): boolean {
    if (x < 0 || y < 0 || x >= W || y >= H) return true;
    const t = s.tiles[y * W + x];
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
        for (let dy = -1; dy <= 1; dy++) {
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
            if (found >= 0) break;
        }
    }
    s.blocked = was;
    if (found < 0) return null;
    const path: {x: number; y: number}[] = [];
    for (let c = found; c !== start; c = prev[c] ?? start) path.push({x: c % W, y: Math.floor(c / W)});
    return path.reverse();
}

export function spotOf(p: Place): Spot {
    if ("spot" in p) return SPOTS.find((s) => s.name === p.spot) ?? {name: p.spot, x: 0, y: 0, r: 0};
    return {name: `(${p.x}, ${p.y})`, x: p.x, y: p.y, r: 0};
}

const inSpot = (p: Place) => {
    const sp = spotOf(p);
    return (x: number, y: number) => dist(x, y, sp.x, sp.y) <= sp.r;
};
const nextTo = (r: Res) => (x: number, y: number) => dist(x, y, r.x, r.y) === 1;
const isLoot = (item: string) => !FOODS.includes(item) && !TOOLS.includes(item);

export function view(s: Sim): BotView {
    const me = s.me;
    return {
        hp: me.hp,
        maxHp: me.maxHp,
        invUsed: me.inv.length,
        invSize: INV_SIZE,
        count: (item) => me.inv.filter((i) => i === item).length,
        banked: (item) => s.banked[item] ?? 0,
        attacker: s.combat ? s.npc.name : null,
        inWild: s.tiles[me.y * W + me.x] === Tile.Wild,
        playersNear: s.others.filter((o) => dist(o.x, o.y, me.x, me.y) <= 8).length,
        idleTicks: s.tick - s.lastProgress,
        tickMs: TICK_MS,
        resources: (kind) => {
            const near = s.res.filter((r) => r.kind === kind && dist(r.x, r.y, me.x, me.y) <= VIEW);
            return {
                free: near.filter((r) => up(s, r) && (r.takenBy == null || r.takenBy === "me")).length,
                taken: near.filter((r) => up(s, r) && r.takenBy != null && r.takenBy !== "me").length,
                gone: near.filter((r) => !up(s, r)).length,
            };
        },
        at: (p) => inSpot(p)(me.x, me.y),
        atBank: () => s.tiles[me.y * W + me.x] === Tile.Bank,
        route: (p) => {
            const path = findPath(s, me.x, me.y, inSpot(p));
            if (path) return {tiles: path.length};
            const blocked = s.blocked && findPath(s, me.x, me.y, inSpot(p), true);
            return {blocked: blocked ? "no path: the bridge is blocked" : "no path"};
        },
    };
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
        say(s, `Escaped ${s.npc.name}`);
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
    if (rand(s) < (mine ? 0.2 : 0.15)) {
        s.acted++;
        s.me.inv.push(lootOf(kind));
        progress(s);
        if (mine || rand(s) < 1 / 6) {
            t.respawnAt = s.tick + (mine ? randInt(s, 15, 30) : randInt(s, 30, 60));
            t.takenBy = null;
            s.target = null;
            say(s, mine ? `${kind} mined out, next nearest` : `${kind} fell, next nearest`);
        }
    }
}

function act(s: Sim, d: Do) {
    const me = s.me;
    if (d.k !== "gather") releaseTarget(s);
    switch (d.k) {
        case "gather":
            gather(s, d.res);
            return;
        case "walk":
            stepTo(s, inSpot(d.to), `Walk to ${d.name}`);
            return;
        case "deposit":
            depositWhere(s, (i) => d.items.includes(i));
            return;
        case "withdraw": {
            const item = d.items.find((i) => (s.banked[i] ?? 0) > 0);
            if (!item) return;
            const held = me.inv.filter((i) => d.items.includes(i)).length;
            const n = Math.min(d.n - held, s.banked[item] ?? 0, INV_SIZE - me.inv.length);
            if (n <= 0) return;
            s.banked[item] = (s.banked[item] ?? 0) - n;
            me.inv.push(...Array<string>(n).fill(item));
            const bank = spotOf({spot: "Bank"});
            clickAt(s, bank.x, bank.y, "act");
            s.acted++;
            say(s, `Withdrew ${n} ${item}`);
            return;
        }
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
    const bank = spotOf({spot: "Bank"});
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
                if (!solid(s, nx, ny) && nx > 11) {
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

function npc(s: Sim) {
    const n = s.npc;
    const me = s.me;
    if (n.hp <= 0) {
        if (s.tick >= n.respawnAt) {
            n.hp = n.maxHp;
            n.x = n.homeX;
            n.y = n.homeY;
        }
        return;
    }
    if (s.combat) {
        s.combat.rounds++;
        if (rand(s) < 0.5) me.hp = Math.max(0, me.hp - randInt(s, 1, 4));
        if (rand(s) < 0.6) n.hp -= randInt(s, 1, 3);
        if (n.hp <= 0) {
            say(s, `Killed ${n.name}`);
            s.combat = null;
            n.respawnAt = s.tick + 40;
            progress(s);
        } else if (me.hp <= 0) {
            const lost = me.inv.filter(isLoot).length;
            say(s, `Died to ${n.name}, lost ${lost} items; respawned at the Bank`);
            me.inv = me.inv.filter((i) => !isLoot(i));
            me.hp = me.maxHp;
            me.x = 3;
            me.y = 9;
            s.combat = null;
            releaseTarget(s);
        }
        return;
    }
    if (dist(n.x, n.y, me.x, me.y) <= 5 && rand(s) < 0.004) {
        attack(s);
        return;
    }
    if (rand(s) < 0.3) {
        const nx = n.x + randInt(s, -1, 1);
        const ny = n.y + randInt(s, -1, 1);
        if (!solid(s, nx, ny) && dist(nx, ny, n.homeX, n.homeY) <= 3) {
            n.x = nx;
            n.y = ny;
        }
    }
}

/** The NPC steps next to the bot and attacks it. */
export function attack(s: Sim) {
    const n = s.npc;
    if (s.combat) return;
    if (n.hp <= 0) {
        n.hp = n.maxHp;
    }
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
    s.combat = {rounds: 0};
    say(s, `${n.name} attacks you`);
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

/** One game tick: the world moves, then the program is evaluated and what it chose takes one step. */
export function step(s: Sim, p: Program) {
    if (s.stopped) return;
    s.tick++;
    others(s);
    npc(s);
    if (s.tick % 94 === 0 && s.me.hp < s.me.maxHp) s.me.hp++;
    const r = evaluate(p, view(s), s.memory);
    s.trace = r.trace;
    s.memory = r.memory;
    const cants: string[] = [];
    for (const f of r.trace.chain) {
        for (const [i, t] of f.rows.entries()) {
            if (t.verdict !== "cant") continue;
            const key = `${f.path}/${i}:${t.why}`;
            cants.push(key);
            const then = flowOf(p, f.flow)?.rows[i]?.then;
            if (!s.cants.includes(key) && then) say(s, `Can't ${thenText(then, f.env)}: ${t.why}`);
        }
    }
    s.cants = cants;
    const last = r.trace.chain.at(-1);
    const fired = last?.fired != null ? last.rows[last.fired] : undefined;
    if (fired?.waiting) s.lastBlock = fired.why;
    if (!r.trace.act) {
        releaseTarget(s);
        s.path = [];
        return;
    }
    const before = s.acted;
    act(s, r.trace.act);
    if (s.acted !== before) s.actedAt = s.tick;
}

/** The status line: the pack, what is in view of the resource being gathered, and what holds the bot up. */
export function status(s: Sim, p: Program): string {
    const v = view(s);
    const gather = (flowOf(p, p.main)?.rows ?? [])
        .map((r) => ("act" in r.then ? r.then.act : null))
        .find((a) => a?.k === "gather");
    const parts = [`${v.invUsed}/${INV_SIZE} inv`, `HP ${v.hp}/${v.maxHp}`];
    if (gather?.k === "gather") {
        const r = v.resources(gather.res);
        const name = gather.res.toLowerCase();
        parts.push(`${r.free} ${name} free in view`);
        if (r.taken) parts.push(`${r.taken} taken by others`);
        const loot = lootOf(gather.res);
        parts.push(`${s.banked[loot] ?? 0} ${loot.toLowerCase()} banked`);
    }
    if (s.combat) parts.push(`fighting ${s.npc.name} ${Math.max(0, s.npc.hp)}/${s.npc.maxHp}`);
    return parts.join(" · ");
}
