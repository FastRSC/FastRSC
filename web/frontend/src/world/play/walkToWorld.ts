// A server and client stand-in for Walk to's tests (walkTo.test.ts, crossings.test.ts), over plans of nav-web's
// recorded from its preview (recorded/*.json) and crossings as the realm's walker file has them (recorded/crossings.json,
// walkFile.ts `crossingsOf`).

import {readFileSync} from "node:fs";
import type {
    NavPolicy,
    PlanAccountInput,
    PlanRequest,
    PlanResponse,
} from "@rsc-map-renderer/world3d/planner/plannerApi.ts";
import type {ServerTransport} from "@rsc-map-renderer/world3d/sim/demoServer.ts";
import {OwnView} from "../own/view.ts";
import type {Command} from "../stock/model.ts";
import type {CrossingsFile, Tile} from "./crossings.ts";
import type {WalkTarget} from "./types.ts";
import {WalkTo} from "./walkTo.ts";

/** A plan of nav-web's, the map's planner as the page runs it, from its preview over the Uranium world's snapshot. */
export interface Recorded {
    note: string;
    from: Tile;
    to: Tile;
    account?: Partial<PlanAccountInput>;
    response: PlanResponse;
    /** nav-web's `serverTransports` entries of the plan's crossings. */
    transports: ServerTransport[];
}

export function recording(name: string): Recorded {
    const r = JSON.parse(readFileSync(new URL(`./recorded/${name}.json`, import.meta.url), "utf8")) as Recorded;
    // The recordings keep what the walk reads of each step.
    r.response.steps = r.response.steps.map((s) => ({
        ...s,
        wears: (s.wears as number[] | undefined) ?? [],
        because: [],
        pack: [],
    }));
    return r;
}

export const CROSSINGS = JSON.parse(
    readFileSync(new URL("./recorded/crossings.json", import.meta.url), "utf8"),
) as CrossingsFile;

export const POLICY: NavPolicy = {
    danger: "WEAK_ACCOUNTS",
    teleportSpells: true,
    teleportJewellery: true,
    costOverrides: {},
    assumeAllEligible: false,
    avoidSkulled: false,
    berth: {berthByDefault: true, ids: [], indexes: []},
};

export const key = (t: Tile) => `${t.x},${t.z}`;
export const cheb = (a: Tile, b: Tile) => Math.max(Math.abs(a.x - b.x), Math.abs(a.z - b.z));

/**
 * The world over the plan's own tiles: the character walks one tile a tick along the path its last walk command named,
 * a closed door blocks its step until a boundary command opens it, and a scenery crossing takes the character from one
 * of its entries to its landing when clicked. Any other command is the test's to answer (`react`). The client's path
 * finding is a search over the same tiles.
 */
export class World {
    readonly view: OwnView;
    readonly walkable = new Set<string>();
    readonly sent: Command[] = [];
    readonly paths = new WeakMap<Command, Tile[]>();
    door: {a: Tile; b: Tile; x: number; z: number; dir: number} | null = null;
    /** Tiles nobody may step on, as an NPC standing there. */
    readonly blocked = new Set<string>();
    /** What the world does with a command that is not a walk, a door's or a scenery crossing's; true once done. */
    react: (cmd: Command) => boolean = () => false;
    private queue: Tile[] = [];
    private actions: Command[] = [];

    readonly rec: Recorded;

    constructor(rec: Recorded, start: Tile = rec.from) {
        this.rec = rec;
        for (const s of rec.response.steps) this.walkable.add(key(s));
        const layout = {
            framing: 0,
            view: 0,
            opcodes: [],
            ownXBits: 11,
            npcIndexBits: 12,
            npcIdBits: 10,
            playerChat: 0,
            npcChat: 0,
        };
        this.view = new OwnView(10009, 0, 2, false, layout, {index: 1, x: start.x, y: start.z, sprite: 0});
        for (const t of rec.transports) if (t.k === "obj") this.view.sceneryAt(t.x ?? 0, t.z ?? 0, 5, 0);
    }

    get pos(): Tile {
        return {x: this.view.self.x, z: this.view.self.y};
    }

    setDoor(step: number, closed: boolean): void {
        const s = this.rec.response.steps;
        const a = {x: s[step].x, z: s[step].z};
        const b = {x: s[step + 1].x, z: s[step + 1].z};
        const w = wallOn(a, b);
        this.door = {a, b, ...w};
        this.view.boundaryAt(w.x, w.z, closed ? 2 : 1, w.dir);
    }

    doorClosed(): boolean {
        const d = this.door;
        return d !== null && this.view.boundaries.get((d.x * 65536 + d.z) * 4 + d.dir)?.id === 2;
    }

    private crossesDoor(a: Tile, b: Tile): boolean {
        const d = this.door;
        if (!d || !this.doorClosed()) return false;
        return (key(a) === key(d.a) && key(b) === key(d.b)) || (key(a) === key(d.b) && key(b) === key(d.a));
    }

    /** The client's path finding: the shortest way over the walkable tiles to one that `done` accepts. */
    route(from: Tile, done: (t: Tile) => boolean): Tile[] | null {
        const prev = new Map<string, Tile | null>([[key(from), null]]);
        const queue = [from];
        for (let t = queue.shift(); t; t = queue.shift()) {
            if (done(t)) {
                const path: Tile[] = [];
                for (let c: Tile | null = t; c && key(c) !== key(from); c = prev.get(key(c)) ?? null) path.unshift(c);
                return path;
            }
            for (let dx = -1; dx <= 1; dx++) {
                for (let dz = -1; dz <= 1; dz++) {
                    const n = {x: t.x + dx, z: t.z + dz};
                    if (prev.has(key(n)) || !this.walkable.has(key(n)) || this.blocked.has(key(n))) continue;
                    if (this.crossesDoor(t, n)) continue;
                    prev.set(key(n), t);
                    queue.push(n);
                }
            }
        }
        return null;
    }

    walk = (target: WalkTarget): Command | null => {
        const from = this.pos;
        const done = (t: Tile): boolean => {
            switch (target.kind) {
                case "tile":
                case "item":
                    return t.x === target.x && t.z === target.z;
                case "mob": {
                    const n = target.npc ? this.view.npcs.find((m) => m.index === target.index) : undefined;
                    return n?.x === t.x && n.y === t.z;
                }
                case "object":
                    return cheb(t, target) <= 1;
                case "boundary": {
                    const d = this.door;
                    return d === null ? cheb(t, target) <= 1 : key(t) === key(d.a) || key(t) === key(d.b);
                }
            }
        };
        const path = this.route(from, done);
        if (!path) return null;
        const end = path.at(-1) ?? from;
        const cmd: Command = {kind: "walk", entity: target.kind !== "tile", x: end.x, z: end.z, steps: []};
        this.paths.set(cmd, path);
        return cmd;
    };

    send = (cmd: Command): void => {
        this.sent.push(cmd);
        if (cmd.kind === "walk") {
            this.queue = [...(this.paths.get(cmd) ?? [])];
            this.actions = [];
        } else {
            this.actions.push(cmd);
        }
    };

    teleport(to: Tile): void {
        this.queue = [];
        this.actions = [];
        this.view.self.x = to.x;
        this.view.self.y = to.z;
    }

    /**
     * One server tick: a step along the path, then the commands sent since in reach acted on in order; the last not yet
     * done is tried again the next tick.
     */
    step(): void {
        this.view.lines = [];
        const next = this.queue.at(0);
        if (next) {
            if (this.blocked.has(key(next)) || this.crossesDoor(this.pos, next)) {
                this.queue = [];
            } else {
                this.queue.shift();
                this.view.self.x = next.x;
                this.view.self.y = next.z;
                return;
            }
        }
        const todo = this.actions;
        this.actions = [];
        let waiting: Command | null = null;
        for (const a of todo) if (!this.act(a)) waiting = a;
        if (waiting) this.actions.unshift(waiting);
    }

    private act(a: Command): boolean {
        const scenery = this.rec.transports.find(
            (t) =>
                t.k === "obj" &&
                (a.kind === "object_command1" || a.kind === "use_on_object") &&
                a.x === t.x &&
                a.z === t.z,
        );
        if (a.kind === "boundary_command1" && a.x === this.door?.x && a.z === this.door.z) {
            this.view.boundaryAt(a.x, a.z, 1, a.dir);
            return true;
        }
        if (scenery) {
            const e = scenery.e ?? [];
            for (let i = 0; i + 3 < e.length; i += 4) {
                if (e[i] === this.pos.x && e[i + 1] === this.pos.z) this.teleport({x: e[i + 2], z: e[i + 3]});
            }
            return true;
        }
        return this.react(a);
    }

    /** An NPC in the character's view. */
    npc(index: number, id: number, at: Tile): void {
        this.view.npcs.push({index, id, x: at.x, y: at.z, sprite: 0});
    }

    /** An NPC's line to the character, this tick. */
    says(index: number, text: string): void {
        this.view.lines.push({npc: true, index, text, kind: "quest", to: this.view.self.index});
    }
}

/** The wall on the step from `a` to the adjacent `b` (straight), as the client keys it. */
export function wallOn(a: Tile, b: Tile): {x: number; z: number; dir: number} {
    return {x: b.x - a.x === 1 ? a.x + 1 : a.x, z: b.z - a.z === 1 ? a.z + 1 : a.z, dir: b.z !== a.z ? 0 : 1};
}

/**
 * The planner standing in for nav-web: the recorded plan, from its step nearest the tile asked from on the same floor
 * that the world reaches, or from the step after the last bank stop the pack now holds the goods of; with `asked` each
 * request as made. `usable` adds names the account may take that nav-web does not list; `file` stands in for the bake's crossings.
 */
export function planner(world: World, usable: string[] = [], file: CrossingsFile = CROSSINGS) {
    const rec = world.rec;
    const asked: PlanRequest[] = [];
    return {
        asked,
        preview(req: PlanRequest): Promise<PlanResponse> {
            asked.push(req);
            const steps = rec.response.steps;
            const floor = (t: Tile) => Math.floor(t.z / 944);
            const settled = (s: (typeof steps)[number]) =>
                Object.entries(s.withdraw ?? {}).every(([id, n]) => (req.account.inventory[Number(id)] ?? 0) >= n);
            let best = -1;
            steps.forEach((s, i) => {
                if (
                    s.type !== "hop" &&
                    floor(s) === floor(req.from) &&
                    world.route(req.from, (t) => key(t) === key(s)) &&
                    (best < 0 || cheb(s, req.from) < cheb(steps[best], req.from))
                ) {
                    best = i;
                }
            });
            if (best < 0) return Promise.resolve({...rec.response, found: false, steps: [], plan: []});
            let rest = steps.slice(best);
            if (rest[0].type === "walk" && rest.at(1)?.type === "bank" && settled(rest[1])) rest = rest.slice(2);
            if (rest[0].type === "bank" && settled(rest[0])) rest = rest.slice(1);
            const from = {type: "walk" as const, x: req.from.x, z: req.from.z, wears: [], because: [], pack: []};
            return Promise.resolve({...rec.response, steps: key(rest[0]) === key(req.from) ? rest : [from, ...rest]});
        },
        account: () =>
            Promise.resolve({
                facts: [],
                rules: [],
                usable: [...rec.transports.map((t) => t.id), ...usable].map((name) => ({name})),
                total: 2437,
                cacheAssumed: [],
            }),
        serverTransports: () => Promise.resolve(rec.transports),
        crossings: () => Promise.resolve(file),
    };
}

const settle = () => new Promise<void>((resolve) => setImmediate(resolve));

/** Ticks the world and the walk until the walk is over, or `limit` ticks; `each` runs before each tick. */
export async function run(world: World, walk: WalkTo, limit: number, each?: (tick: number) => void): Promise<number> {
    for (let t = 0; t < limit; t++) {
        each?.(t);
        world.step();
        walk.tick(world.view);
        await settle();
        if (walk.done) return t;
    }
    return limit;
}

export function setup(rec: Recorded, usable: string[] = [], file: CrossingsFile = CROSSINGS) {
    const world = new World(rec);
    const plans = planner(world, usable, file);
    const walk = new WalkTo(rec.to, {
        planner: plans,
        walk: world.walk,
        send: world.send,
        objectSize: () => ({w: 1, h: 1}),
        policy: POLICY,
    });
    return {world, plans, walk};
}
