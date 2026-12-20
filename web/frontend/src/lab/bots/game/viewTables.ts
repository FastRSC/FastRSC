// What the bots of a world see, as tables built once a tick and shared by all of them (bot-lang-rs's api.rs, "What the
// bot sees"): scenery and walls by each tile of their footprint and by 8-tile cell, ground items by tile and cell, NPCs
// by server index and cell, players by name and cell. The lab's are made of what its logged-in bots' clients hold,
// each within what the server keeps that client updated of (`inGrid`, `inMobView`); a world's own are made of the
// world. A bot's fact reads the cells round it and tests what it reads against the same rules and the server's own
// tests of its player (`Tables.sees`), and so answers what its own client holds (`checkTables` tells where the two
// part).

import type {Look, Mob, Npc, OwnView, Thing} from "../../../world/own/view.ts";
import {scenery as sceneryData} from "../gamedata/index.ts";
import type {Realm} from "../lang/api.ts";

/** A cell's side, as a shift: 8 tiles. */
const CELL = 3;
/** The cells each way of its own a bot sees scenery, walls and ground items in: the server's `view_distance`. */
const GRID = 2;
/** The square of the distance a bot sees NPCs and players within: 15 tiles, `dx² + dy² < 256`. */
const MOB_SQUARE = 256;
/** The tiles each way of its own a bot sees NPCs and players within. */
const MOB_REACH = 15;

/** Whether a bot on (bx, by) sees the scenery, wall or ground item on (x, y): its cell within `GRID` of the bot's. */
export const inGrid = (bx: number, by: number, x: number, y: number): boolean =>
    Math.abs((x >> CELL) - (bx >> CELL)) <= GRID && Math.abs((y >> CELL) - (by >> CELL)) <= GRID;
/** Whether a bot on (bx, by) sees the NPC or player on (x, y). */
export const inMobView = (bx: number, by: number, x: number, y: number): boolean =>
    (x - bx) ** 2 + (y - by) ** 2 < MOB_SQUARE;

const cellKey = (cx: number, cy: number) => cx * 16384 + cy;
const tileKey = (x: number, y: number) => x * 65536 + y;

/** A player in view: where it stands, and its look's name ("" before its look comes). */
export interface Seen {
    mob: Mob;
    name: string;
    look: Look | undefined;
}

/** A scenery's tiles, turned as it stands. */
export function footprint(t: Thing, realm: Realm): {w: number; h: number} {
    const d = sceneryData(t.id, realm);
    const turned = t.dir !== null && t.dir !== 0 && t.dir !== 4;
    return {w: turned ? d.height : d.width, h: turned ? d.width : d.height};
}

/** By tile, south to north then west to east: `y`, then `x`. */
const byTile = (a: {x: number; y: number}, b: {x: number; y: number}) => a.y - b.y || a.x - b.x;

/**
 * One tick's tables. Each thing in them is held by the clients that were sent it: the server's own test of each player
 * (an owned drop, the NPCs a view holds at most, an NPC or a player hidden from some) is in what it sent each, which
 * its packets carry and the lab has no other way to know. A bot sees of the tables what its own client holds
 * (`sees`); a world's own tables, made of the world, test each bot against the server's rules instead (the ruler's
 * tables.rs).
 */
export class Tables {
    readonly sceneryCells = new Map<number, Thing[]>();
    /** By each tile of its footprint. */
    readonly sceneryTiles = new Map<number, Thing[]>();
    readonly wallCells = new Map<number, Thing[]>();
    readonly wallTiles = new Map<number, Thing[]>();
    readonly groundCells = new Map<number, Thing[]>();
    readonly groundTiles = new Map<number, Thing[]>();
    /** By index as the clients know it: one for each version the clients hold, in the order they came. */
    readonly npcs = new Map<number, Npc[]>();
    readonly npcCells = new Map<number, Npc[]>();
    readonly npcTiles = new Map<number, Npc[]>();
    /** By name: one for each version the clients hold. */
    readonly players = new Map<string, Seen[]>();
    readonly playerCells = new Map<number, Seen[]>();
    readonly playerTiles = new Map<number, Seen[]>();
    /** The clients that hold each thing. */
    private readonly held = new Map<object, Set<OwnView>>();
    /** Things two clients hold of one tile, index or name that differ (`versions`): none in a world kept in step. */
    readonly versions = {scenery: 0, walls: 0, npcs: 0, players: 0};

    /** Made of `views`, each within what its client is kept updated of. */
    constructor(views: readonly OwnView[], realm: Realm) {
        const scenery = new Map<string, Thing>();
        const walls = new Map<string, Thing>();
        const ground = new Map<string, Thing>();
        const npcs = new Map<string, Npc>();
        const players = new Map<string, Seen>();
        const hold = <T extends object>(m: Map<string, T>, k: string, t: T, v: OwnView): void => {
            const had = m.get(k);
            if (had === undefined) m.set(k, t);
            const it = had ?? t;
            const by = this.held.get(it);
            if (by === undefined) this.held.set(it, new Set([v]));
            else by.add(v);
        };
        const tileOf = new Map<number, string>();
        const wallOf = new Map<string, string>();
        const npcOf = new Map<number, string>();
        const playerOf = new Map<number, string>();
        const version = (
            m: Map<number | string, string>,
            at: number | string,
            k: string,
            kind: keyof Tables["versions"],
        ) => {
            const had = m.get(at);
            if (had === undefined) m.set(at, k);
            else if (had !== k) this.versions[kind]++;
        };
        for (const v of views) {
            const {x: bx, y: by} = v.self;
            for (const t of v.scenery.values()) {
                if (!inGrid(bx, by, t.x, t.y)) continue;
                const k = `${String(tileKey(t.x, t.y))}:${String(t.id)}:${String(t.dir)}`;
                version(tileOf, tileKey(t.x, t.y), k, "scenery");
                hold(scenery, k, t, v);
            }
            for (const t of v.boundaries.values()) {
                if (!inGrid(bx, by, t.x, t.y)) continue;
                const at = `${String(tileKey(t.x, t.y))}:${String(t.dir)}`;
                const k = `${at}:${String(t.id)}`;
                version(wallOf, at, k, "walls");
                hold(walls, k, t, v);
            }
            // Items alike on a tile are told apart by their count: the first, the second, and so on.
            const alike = new Map<string, number>();
            for (const t of v.items) {
                if (!inGrid(bx, by, t.x, t.y)) continue;
                const at = `${String(tileKey(t.x, t.y))}:${String(t.id)}`;
                const n = alike.get(at) ?? 0;
                alike.set(at, n + 1);
                hold(ground, `${at}:${String(n)}`, t, v);
            }
            for (const n of v.npcs) {
                if (!inMobView(bx, by, n.x, n.y)) continue;
                const k = `${String(n.index)}:${String(n.id)}:${String(n.x)},${String(n.y)}:${String(n.sprite)}`;
                version(npcOf, n.index, k, "npcs");
                hold(npcs, k, n, v);
            }
            for (const p of v.players) {
                if (!inMobView(bx, by, p.x, p.y)) continue;
                const look = v.looks.get(p.index);
                const name = look?.name ?? "";
                const k = `${String(p.index)}:${name}:${String(p.x)},${String(p.y)}:${String(p.sprite)}`;
                version(playerOf, p.index, k, "players");
                hold(players, k, {mob: p, name, look}, v);
            }
        }
        for (const t of scenery.values()) {
            push(this.sceneryCells, cellKey(t.x >> CELL, t.y >> CELL), t);
            const f = footprint(t, realm);
            for (let y = t.y; y < t.y + f.h; y++)
                for (let x = t.x; x < t.x + f.w; x++) push(this.sceneryTiles, tileKey(x, y), t);
        }
        for (const t of walls.values()) {
            push(this.wallCells, cellKey(t.x >> CELL, t.y >> CELL), t);
            push(this.wallTiles, tileKey(t.x, t.y), t);
        }
        for (const t of ground.values()) {
            push(this.groundCells, cellKey(t.x >> CELL, t.y >> CELL), t);
            push(this.groundTiles, tileKey(t.x, t.y), t);
        }
        for (const n of npcs.values()) {
            push(this.npcs, n.index, n);
            push(this.npcCells, cellKey(n.x >> CELL, n.y >> CELL), n);
            push(this.npcTiles, tileKey(n.x, n.y), n);
        }
        for (const p of players.values()) {
            if (p.name !== "") pushNamed(this.players, p.name, p);
            push(this.playerCells, cellKey(p.mob.x >> CELL, p.mob.y >> CELL), p);
            push(this.playerTiles, tileKey(p.mob.x, p.mob.y), p);
        }
        const dir = (t: Thing) => t.dir ?? 0;
        for (const m of [this.sceneryCells, this.sceneryTiles])
            for (const l of m.values()) l.sort((a, b) => byTile(a, b) || a.id - b.id || dir(a) - dir(b));
        for (const m of [this.wallCells, this.wallTiles])
            for (const l of m.values()) l.sort((a, b) => byTile(a, b) || dir(a) - dir(b) || a.id - b.id);
        for (const m of [this.groundCells, this.groundTiles])
            for (const l of m.values()) l.sort((a, b) => byTile(a, b) || a.id - b.id);
        for (const m of [this.npcCells, this.npcTiles]) for (const l of m.values()) l.sort((a, b) => a.index - b.index);
        const byName = (a: Seen, b: Seen) => (a.name < b.name ? -1 : a.name > b.name ? 1 : a.mob.index - b.mob.index);
        for (const m of [this.playerCells, this.playerTiles]) for (const l of m.values()) l.sort(byName);
    }

    /** Whether the bot whose client's view is `v` sees `t` of the tables: its client holds it. */
    sees(v: OwnView, t: object): boolean {
        return this.held.get(t)?.has(v) ?? false;
    }

    /** The NPC of an index as `v`'s client knows it, that it holds. */
    npc(v: OwnView, index: number): Npc | undefined {
        return this.npcs.get(index)?.find((n) => this.sees(v, n));
    }

    /** The player of a name, that `v`'s client holds. */
    player(v: OwnView, name: string): Seen | undefined {
        return this.players.get(name)?.find((p) => this.sees(v, p));
    }

    /**
     * What a bot on (bx, by) sees of a kind, read from the cells round it in their order, each cell's in its own: the
     * cells read and the things in them, and those it sees: of those its client `v` holds, scenery, walls and ground
     * items in the 5 by 5 cells round its own; NPCs and players in the cells the 15 tiles round it reach, those within
     * them.
     */
    listed<T extends object>(
        cells: ReadonlyMap<number, T[]>,
        mob: boolean,
        v: OwnView,
        bx: number,
        by: number,
        at: (t: T) => Mob | Thing,
    ): Read<T> {
        const reach = mob ? MOB_REACH : 0;
        const x0 = mob ? (bx - reach) >> CELL : (bx >> CELL) - GRID;
        const x1 = mob ? (bx + reach) >> CELL : (bx >> CELL) + GRID;
        const y0 = mob ? (by - reach) >> CELL : (by >> CELL) - GRID;
        const y1 = mob ? (by + reach) >> CELL : (by >> CELL) + GRID;
        const seen: T[] = [];
        let read = 0;
        for (let cy = y0; cy <= y1; cy++) {
            for (let cx = x0; cx <= x1; cx++) {
                const l = cells.get(cellKey(cx, cy));
                if (l === undefined) continue;
                read += l.length;
                for (const t of l) {
                    const p = at(t);
                    if ((!mob || inMobView(bx, by, p.x, p.y)) && this.sees(v, t)) seen.push(t);
                }
            }
        }
        return {seen, cells: (x1 - x0 + 1) * (y1 - y0 + 1), read};
    }

    /** What stands on a tile of a kind, in its order: all the tables hold, read, and those `v`'s client holds. */
    at<T extends object>(tiles: ReadonlyMap<number, T[]>, v: OwnView, x: number, y: number): {on: number; seen: T[]} {
        const l = tiles.get(tileKey(x, y)) ?? [];
        return {on: l.length, seen: l.filter((t) => this.sees(v, t))};
    }
}

/** A list read of the tables: those seen, the cells read, and the things in them. */
export interface Read<T> {
    seen: T[];
    cells: number;
    read: number;
}

function push<T>(m: Map<number, T[]>, k: number, t: T): void {
    const l = m.get(k);
    if (l === undefined) m.set(k, [t]);
    else l.push(t);
}

function pushNamed<T>(m: Map<string, T[]>, k: string, t: T): void {
    const l = m.get(k);
    if (l === undefined) m.set(k, [t]);
    else l.push(t);
}

/** A world's tables, made again when what its bots' clients hold has changed: once a tick, as a world's are. */
export class ViewTables {
    private made: Tables | null = null;
    private madeAt = "";
    private readonly views: () => readonly OwnView[];
    private readonly serial: () => string;
    private readonly realm: Realm;

    /** `views` the clients' views of the world, `serial` a key that changes whenever one changes. */
    constructor(views: () => readonly OwnView[], serial: () => string, realm: Realm) {
        this.views = views;
        this.serial = serial;
        this.realm = realm;
    }

    get(): Tables {
        const at = this.serial();
        if (this.made === null || this.madeAt !== at) {
            this.made = new Tables(this.views(), this.realm);
            this.madeAt = at;
        }
        return this.made;
    }
}

/**
 * A thing one of a client's view and the tables hold and the other does not; or one the tables hold within the rules
 * of the client's tile that the server did not send it (`side` "server").
 */
export interface Parted {
    kind: "scenery" | "walls" | "ground" | "npcs" | "players";
    /** Which holds it: the client alone, the tables alone, or the tables and another client, not this one. */
    side: "client" | "tables" | "server";
    /** Whether it stands within what the server keeps the client updated of (`inGrid`, `inMobView`). */
    inside: boolean;
    thing: string;
}

/**
 * Where a client's view parts from what the tables say a bot on its tile sees: what it holds that they do not (kept
 * outside the rules), and what they hold that it does not. None when the two agree. Then what the tables hold within
 * the rules that its client was not sent, which the bot does not see either: the server's own tests of the player.
 */
export function checkTables(v: OwnView, t: Tables): Parted[] {
    const {x: bx, y: by} = v.self;
    const out: Parted[] = [];
    type Entry = [string, boolean];
    const compare = (kind: Parted["kind"], held: Entry[], told: Entry[]) => {
        const h = new Map(held);
        const s = new Map(told);
        for (const [thing, inside] of h) if (!s.has(thing)) out.push({kind, side: "client", inside, thing});
        for (const [thing, inside] of s) if (!h.has(thing)) out.push({kind, side: "tables", inside, thing});
    };
    const at = (x: number, y: number) => `${String(x)},${String(y)}`;
    const thing = (t: Thing) => `${String(t.id)} at ${at(t.x, t.y)} ${String(t.dir)}`;
    const things = (l: Iterable<Thing>): Entry[] => [...l].map((t) => [thing(t), inGrid(bx, by, t.x, t.y)]);
    const counted = (l: Iterable<Thing>): Entry[] => {
        const n = new Map<string, {c: number; inside: boolean}>();
        for (const g of l) {
            const k = `${String(g.id)} at ${at(g.x, g.y)}`;
            n.set(k, {c: (n.get(k)?.c ?? 0) + 1, inside: inGrid(bx, by, g.x, g.y)});
        }
        return [...n].map(([k, {c, inside}]) => [`${k} x${String(c)}`, inside]);
    };
    const mob = (n: Mob & {id?: number}) => `#${String(n.index)} ${String(n.id ?? "")} at ${at(n.x, n.y)}`;
    const mobs = (l: Iterable<Mob & {id?: number}>): Entry[] =>
        [...l].map((n) => [mob(n), inMobView(bx, by, n.x, n.y)]);
    const self = (p: Seen) => p.mob.index !== v.self.index;
    compare("scenery", things(v.scenery.values()), things(t.listed(t.sceneryCells, false, v, bx, by, (x) => x).seen));
    compare("walls", things(v.boundaries.values()), things(t.listed(t.wallCells, false, v, bx, by, (x) => x).seen));
    compare("ground", counted(v.items), counted(t.listed(t.groundCells, false, v, bx, by, (x) => x).seen));
    compare("npcs", mobs(v.npcs), mobs(t.listed(t.npcCells, true, v, bx, by, (n) => n).seen));
    const others = t.listed(t.playerCells, true, v, bx, by, (p) => p.mob).seen.filter(self);
    compare("players", mobs(v.players), mobs(others.map((p) => p.mob)));
    const withheld = <T extends object>(
        kind: Parted["kind"],
        cells: ReadonlyMap<number, T[]>,
        isMob: boolean,
        at: (t: T) => Mob | Thing,
        name: (t: T) => string,
    ) => {
        for (const l of cells.values())
            for (const x of l) {
                const p = at(x);
                const inside = isMob ? inMobView(bx, by, p.x, p.y) : inGrid(bx, by, p.x, p.y);
                if (inside && !t.sees(v, x)) out.push({kind, side: "server", inside, thing: name(x)});
            }
    };
    withheld("scenery", t.sceneryCells, false, (x) => x, thing);
    withheld("walls", t.wallCells, false, (x) => x, thing);
    withheld("ground", t.groundCells, false, (x) => x, thing);
    withheld("npcs", t.npcCells, true, (n) => n, mob);
    withheld(
        "players",
        t.playerCells,
        true,
        (p) => p.mob,
        (p) => (self(p) ? `${mob(p.mob)} ${p.name}` : "itself"),
    );
    return out.filter((p) => p.thing !== "itself");
}
