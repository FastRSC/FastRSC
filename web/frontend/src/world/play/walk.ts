// Walking as the stock custom client walks (docs/2026-11-24-world-map.md §7.8): Client_Base's own path finding, ported,
// over the world its own code keeps (clientWorld.ts); the walk is the packet the client's walkTo… methods write. Line
// numbers are at the vendored Client_Base (clients/openrsc/Client_Base/src): orsc/graphics/three/World.java and
// orsc/mudclient.java.
import type {Command} from "../stock/model.ts";
import type {ClientWorld} from "./clientWorld.ts";
import {SIDE} from "./collision.ts";
import type {WalkTarget} from "./types.ts";

export {ClientWorld} from "./clientWorld.ts";

// CollisionFlag.java.
const WALL_NORTH = 1;
const WALL_EAST = 2;
const WALL_SOUTH = 4;
const WALL_WEST = 8;
const FULL_BLOCK = 16 | 32 | 64;
const WEST_BLOCKED = FULL_BLOCK | WALL_WEST;
const SOUTH_BLOCKED = FULL_BLOCK | WALL_SOUTH;
const NORTH_BLOCKED = FULL_BLOCK | WALL_NORTH;
const EAST_BLOCKED = FULL_BLOCK | WALL_EAST;
const SOUTH_EAST_BLOCKED = FULL_BLOCK | WALL_SOUTH | WALL_EAST;
const SOUTH_WEST_BLOCKED = FULL_BLOCK | WALL_SOUTH | WALL_WEST;
const NORTH_EAST_BLOCKED = FULL_BLOCK | WALL_NORTH | WALL_EAST;
const NORTH_WEST_BLOCKED = FULL_BLOCK | WALL_NORTH | WALL_WEST;
const SOURCE_SOUTH = 1;
const SOURCE_WEST = 2;
const SOURCE_NORTH = 4;
const SOURCE_EAST = 8;

/** The path arrays' length, which the search's queue wraps at (mudclient.java:143-144). */
const PATH_LENGTH = 8000;
/** The steps a walk packet carries at most (mudclient.java:18131). */
const MAX_STEPS = 25;
/** A tile's side in the client's world units (mudclient.java:212). */
const TILE = 128;

const pathX = new Int32Array(PATH_LENGTH);
const pathZ = new Int32Array(PATH_LENGTH);
/** Each tile's way in during a search, 0 for one not yet reached. */
const source = new Int32Array(SIDE * SIDE);
/** Each reached tile's steps from the start. */
const stepsAt = new Int32Array(SIDE * SIDE);

const at = (x: number, z: number) => x * SIDE + z;

/** An area a walk heads for, in the region's tiles; `border` when beside it will do. */
interface Area {
    x1: number;
    z1: number;
    x2: number;
    z2: number;
    border: boolean;
}

/** findPath's test of each tile it takes (World.java:341-507): in the area, or with `border` beside it, no wall between. */
function arrives(f: Int32Array, x: number, z: number, a: Area): boolean {
    if (x >= a.x1 && x <= a.x2 && z >= a.z1 && z <= a.z2) return true;
    if (!a.border) return false;
    if (x > 0 && a.x1 <= x - 1 && a.x2 >= x - 1 && a.z1 <= z && a.z2 >= z && (f[at(x - 1, z)] & WALL_WEST) === 0) {
        return true;
    }
    if (x < 95 && 1 + x >= a.x1 && x + 1 <= a.x2 && z >= a.z1 && a.z2 >= z && (WALL_EAST & f[at(x + 1, z)]) === 0) {
        return true;
    }
    if (z > 0 && a.x1 <= x && a.x2 >= x && z - 1 >= a.z1 && a.z2 >= z - 1 && (WALL_SOUTH & f[at(x, z - 1)]) === 0) {
        return true;
    }
    return z < 95 && a.x1 <= x && x <= a.x2 && a.z1 <= z + 1 && a.z2 >= z + 1 && (WALL_NORTH & f[at(x, z + 1)]) === 0;
}

/**
 * findPath's breadth-first search (World.java:341-507) from the start over the world's flags, a tile at a time in its
 * order until `stop` holds for one: that tile's index (`at`), -1 for none. `source` holds each reached tile's way in,
 * `stepsAt` its steps from the start, a diagonal one step.
 */
function search(world: ClientWorld, startX: number, startZ: number, stop: (x: number, z: number) => boolean): number {
    const f = world.flags;
    source.fill(0);
    let read = 0;
    source[at(startX, startZ)] = 99;
    stepsAt[at(startX, startZ)] = 0;
    pathX[0] = startX;
    pathZ[0] = startZ;
    let write = 1;
    const size = pathX.length;
    let steps = 0;
    const push = (nx: number, nz: number, from: number) => {
        pathX[write] = nx;
        pathZ[write] = nz;
        source[at(nx, nz)] = from;
        stepsAt[at(nx, nz)] = steps + 1;
        write = (write + 1) % size;
    };
    while (read !== write) {
        const x = pathX[read];
        const z = pathZ[read];
        read = (1 + read) % size;
        if (stop(x, z)) return at(x, z);
        steps = stepsAt[at(x, z)];
        if (x > 0 && source[at(x - 1, z)] === 0 && (f[at(x - 1, z)] & WEST_BLOCKED) === 0) {
            push(x - 1, z, SOURCE_WEST);
        }
        if (x < 95 && source[at(1 + x, z)] === 0 && (f[at(1 + x, z)] & EAST_BLOCKED) === 0) {
            push(1 + x, z, SOURCE_EAST);
        }
        if (z > 0 && source[at(x, z - 1)] === 0 && (SOUTH_BLOCKED & f[at(x, z - 1)]) === 0) {
            push(x, z - 1, SOURCE_SOUTH);
        }
        if (z < 95 && source[at(x, 1 + z)] === 0 && (NORTH_BLOCKED & f[at(x, 1 + z)]) === 0) {
            push(x, z + 1, SOURCE_NORTH);
        }
        if (
            x > 0 &&
            z > 0 &&
            (SOUTH_BLOCKED & f[at(x, z - 1)]) === 0 &&
            (WEST_BLOCKED & f[at(x - 1, z)]) === 0 &&
            (SOUTH_WEST_BLOCKED & f[at(x - 1, z - 1)]) === 0 &&
            source[at(x - 1, z - 1)] === 0
        ) {
            push(x - 1, z - 1, SOURCE_SOUTH | SOURCE_WEST);
        }
        if (
            x < 95 &&
            z > 0 &&
            (f[at(x, z - 1)] & SOUTH_BLOCKED) === 0 &&
            (f[at(1 + x, z)] & EAST_BLOCKED) === 0 &&
            (f[at(x + 1, z - 1)] & SOUTH_EAST_BLOCKED) === 0 &&
            source[at(1 + x, z - 1)] === 0
        ) {
            push(1 + x, z - 1, SOURCE_SOUTH | SOURCE_EAST);
        }
        if (
            x > 0 &&
            z < 95 &&
            (f[at(x, 1 + z)] & NORTH_BLOCKED) === 0 &&
            (f[at(x - 1, z)] & WEST_BLOCKED) === 0 &&
            (f[at(x - 1, 1 + z)] & NORTH_WEST_BLOCKED) === 0 &&
            source[at(x - 1, 1 + z)] === 0
        ) {
            push(x - 1, 1 + z, SOURCE_NORTH | SOURCE_WEST);
        }
        if (
            x < 95 &&
            z < 95 &&
            (NORTH_BLOCKED & f[at(x, 1 + z)]) === 0 &&
            (f[at(x + 1, z)] & EAST_BLOCKED) === 0 &&
            (NORTH_EAST_BLOCKED & f[at(x + 1, 1 + z)]) === 0 &&
            source[at(x + 1, 1 + z)] === 0
        ) {
            push(1 + x, 1 + z, SOURCE_NORTH | SOURCE_EAST);
        }
    }
    return -1;
}

/**
 * findPath (World.java:341-507): the search out to the first tile that arrives at the area; the path back is written
 * into `pathX`, `pathZ` from the end, a tile at each turn. The number of tiles written, -1 for none.
 */
function findPath(world: ClientWorld, startX: number, startZ: number, a: Area): number {
    const f = world.flags;
    const end = search(world, startX, startZ, (x, z) => arrives(f, x, z, a));
    if (end === -1) return -1;
    let x = Math.trunc(end / SIDE);
    let z = end % SIDE;
    pathX[0] = x;
    pathZ[0] = z;
    let n = 1;
    let s = source[at(x, z)];
    let prev = s;
    while (x !== startX || z !== startZ) {
        if (prev !== s) {
            prev = s;
            pathX[n] = x;
            pathZ[n++] = z;
        }
        if ((s & SOURCE_SOUTH) !== 0) z++;
        else if ((SOURCE_NORTH & s) !== 0) z--;
        if ((SOURCE_WEST & s) !== 0) x++;
        else if ((s & SOURCE_EAST) !== 0) x--;
        s = source[at(x, z)];
    }
    return n;
}

/**
 * The packet a path of `count` tiles in `pathX`, `pathZ` makes (mudclient.java:18111-18137, :15992-16013): its last
 * tile, where the walk starts, then each turn's offset from it, the destination's last, at most 25.
 */
function walkPacket(world: ClientWorld, count: number, entity: boolean): Command {
    const baseX = world.midRegionBaseX;
    let i = count - 1;
    const startX = pathX[i];
    const startZ = pathZ[i];
    i--;
    if (entity && i === -1 && (startX + baseX) % 5 === 0) i = 0;
    const steps: {dx: number; dz: number}[] = [];
    for (let k = i; k >= 0 && k > i - MAX_STEPS; k--) {
        steps.push({dx: ((pathX[k] - startX) << 24) >> 24, dz: ((pathZ[k] - startZ) << 24) >> 24});
    }
    return {kind: "walk", entity, x: baseX + startX, z: world.midRegionBaseZ + startZ, steps};
}

/**
 * walkToArea (mudclient.java:18096-18147): the path to the area from the character's tile, else for an entity a walk
 * to the area's corner itself; nothing for a point it cannot reach.
 */
function walkToArea(world: ClientWorld, a: Area, entity: boolean): Command | null {
    let count = findPath(world, world.playerLocalX, world.playerLocalZ, a);
    if (count === -1) {
        if (!entity) return null;
        count = 1;
        pathX[0] = a.x1;
        pathZ[0] = a.z1;
    }
    return walkPacket(world, count, entity);
}

/** The tile alone, or with `border` beside it too. */
const tileArea = (x: number, z: number, border: boolean): Area => ({x1: x, z1: z, x2: x, z2: z, border});

/**
 * The walk the client sends for `target` from where it stands now, as its menu actions send it (mudclient.java:
 * 13181-13319, :13462-13675): 187 to a point, 16 to an entity it acts on next. Null where the client sends nothing:
 * its world not drawn (ClientWorld.worldDrawn), a mob not in its lists, or a point it cannot reach. A mob's walk heads
 * for the tile its position between tiles rounds down to at this frame. A target out of the region the client has
 * loaded is one it cannot reach, though an entity's walk then still heads for its tile. The client's menus do not ask
 * whether a target is reachable.
 */
export function walkCommand(world: ClientWorld, target: WalkTarget): Command | null {
    if (!world.worldDrawn()) return null;
    if (target.kind === "mob") {
        // NPC_ and PLAYER_ actions (:13462-13607): `(currentX - 64) / tileSize`, Java's int division.
        const m = world.mob(target.npc, target.index);
        if (m === null) return null;
        const x = Math.trunc((m.currentX - 64) / TILE);
        const z = Math.trunc((m.currentZ - 64) / TILE);
        return walkToArea(world, tileArea(x, z, false), true);
    }
    const x = target.x - world.midRegionBaseX;
    const z = target.z - world.midRegionBaseZ;
    switch (target.kind) {
        case "tile":
            // walkToActionSource (:18086-18094): LANDSCAPE_WALK_HERE's (:13668-13675), and LANDSCAPE_CAST_SPELL's as an
            // entity's (:13657-13658).
            return walkToArea(world, tileArea(x, z, false), target.entity === true);
        case "item": {
            // walkToGroundItem (:18149-18159): onto its tile, else beside it, through sendWalkToGroundItem (:15986-16023).
            const count = findPath(world, world.playerLocalX, world.playerLocalZ, tileArea(x, z, false));
            if (count !== -1) return walkPacket(world, count, true);
            return walkToArea(world, tileArea(x, z, true), true);
        }
        case "object":
        case "boundary": {
            const a = areaOf(world, target);
            return a === null ? null : walkToArea(world, a, true);
        }
    }
}

/**
 * The area the client walks to for scenery or a wall: walkToObject (mudclient.java:18161-18205), the footprint's edge,
 * or a gate's (types 2 and 3) either side; walkToWall (:18207-18220), either side of the wall. Null for scenery whose
 * def the client lacks.
 */
function areaOf(world: ClientWorld, target: WalkTarget & {kind: "object" | "boundary"}): Area | null {
    let x = target.x - world.midRegionBaseX;
    let z = target.z - world.midRegionBaseZ;
    const dir = target.dir;
    if (target.kind === "boundary") {
        if (dir === 0) return {x1: x, z1: z - 1, x2: x, z2: z, border: false};
        if (dir !== 1) return {x1: x, z1: z, x2: x, z2: z, border: true};
        return {x1: x - 1, z1: z, x2: x, z2: z, border: false};
    }
    const def = world.objectDef(target.id);
    if (def === null) return null;
    const [type, width, height] = def;
    let worldWidth = dir !== 0 && dir !== 4 ? height : width;
    let worldHeight = dir !== 0 && dir !== 4 ? width : height;
    if (type !== 2 && type !== 3) {
        return {x1: x, z1: z, x2: worldWidth - 1 + x, z2: z + worldHeight - 1, border: true};
    }
    if (dir === 0) {
        worldWidth++;
        x--;
    }
    if (dir === 2) worldHeight++;
    if (dir === 6) {
        z--;
        worldHeight++;
    }
    if (dir === 4) worldWidth++;
    return {x1: x, z1: z, x2: worldWidth + (x - 1), z2: worldHeight + z - 1, border: false};
}

/**
 * What a walk arrives at: scenery or a wall, the area a click on it walks to (`areaOf`); a tile, onto it, or with
 * `beside` beside it too.
 */
export type Goal = (WalkTarget & {kind: "object" | "boundary"}) | {kind: "tile"; x: number; z: number; beside: boolean};

/** The goals a walk arrives at soonest, by their index among those asked about, in order; and in how many steps. */
export interface Nearest {
    steps: number;
    goals: number[];
}

/**
 * The fewest steps the client's findPath takes from where the character stands to arrive at one of `goals`, a diagonal
 * one step, and each goal it arrives at that soon; null when it arrives at none. A click on any of them walks that path,
 * found the same way. One search for all of them, which stops once it is past the nearest's steps.
 */
export function nearestGoals(world: ClientWorld, goals: readonly Goal[]): Nearest | null {
    if (!world.worldDrawn()) return null;
    const f = world.flags;
    // The tiles on which the search would stop for each goal.
    const stopsFor = new Map<number, number[]>();
    for (const [i, g] of goals.entries()) {
        const a =
            g.kind === "tile"
                ? tileArea(g.x - world.midRegionBaseX, g.z - world.midRegionBaseZ, g.beside)
                : areaOf(world, g);
        if (a === null) continue;
        const r = a.border ? 1 : 0;
        for (let x = Math.max(0, a.x1 - r); x <= Math.min(SIDE - 1, a.x2 + r); x++) {
            for (let z = Math.max(0, a.z1 - r); z <= Math.min(SIDE - 1, a.z2 + r); z++) {
                if (!arrives(f, x, z, a)) continue;
                const on = stopsFor.get(at(x, z));
                if (on === undefined) stopsFor.set(at(x, z), [i]);
                else if (!on.includes(i)) on.push(i);
            }
        }
    }
    if (stopsFor.size === 0) return null;
    let steps = -1;
    const nearest = new Set<number>();
    search(world, world.playerLocalX, world.playerLocalZ, (x, z) => {
        const s = stepsAt[at(x, z)];
        if (steps >= 0 && s > steps) return true;
        const on = stopsFor.get(at(x, z));
        if (on === undefined) return false;
        steps = s;
        for (const i of on) nearest.add(i);
        return false;
    });
    return steps < 0 ? null : {steps, goals: [...nearest].sort((a, b) => a - b)};
}

/**
 * The client's findPath has a way from where the character stands to the tile, else to beside it: the two tries of
 * walkToGroundItem (mudclient.java:18149-18159), without its walk to a tile it cannot reach.
 */
export function reaches(world: ClientWorld, tileX: number, tileZ: number): boolean {
    if (!world.worldDrawn()) return false;
    const x = tileX - world.midRegionBaseX;
    const z = tileZ - world.midRegionBaseZ;
    const from = [world, world.playerLocalX, world.playerLocalZ] as const;
    return findPath(...from, tileArea(x, z, false)) !== -1 || findPath(...from, tileArea(x, z, true)) !== -1;
}

/**
 * The walk a left click on the minimap sends (drawUiTabMinimap, mudclient.java:9285-9296): to the tile the click maps
 * to (the stock GUI's `walk_minimap`, stock/minimap.ts), as a point.
 */
export function minimapWalk(world: ClientWorld, tile: {x: number; z: number}): Command | null {
    return walkCommand(world, {kind: "tile", x: tile.x, z: tile.z});
}
