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

/**
 * findPath (World.java:341-507): a breadth-first search from the start over the world's flags, out to the first tile in
 * the area (or, with `reachBorder`, beside it with no wall between); the path back is written into `pathX`, `pathZ` from
 * the end, a tile at each turn. The number of tiles written, -1 for none.
 */
function findPath(
    world: ClientWorld,
    startX: number,
    startZ: number,
    xLow: number,
    xHigh: number,
    zLow: number,
    zHigh: number,
    reachBorder: boolean,
): number {
    const f = world.flags;
    const source = new Int32Array(SIDE * SIDE);
    const at = (x: number, z: number) => x * SIDE + z;
    let read = 0;
    let x = startX;
    let z = startZ;
    source[at(startX, startZ)] = 99;
    pathX[0] = startX;
    pathZ[0] = startZ;
    let write = 1;
    const size = pathX.length;
    let complete = false;
    const push = (nx: number, nz: number, from: number) => {
        pathX[write] = nx;
        pathZ[write] = nz;
        source[at(nx, nz)] = from;
        write = (write + 1) % size;
    };
    while (read !== write) {
        x = pathX[read];
        z = pathZ[read];
        read = (1 + read) % size;
        if (x >= xLow && x <= xHigh && z >= zLow && z <= zHigh) {
            complete = true;
            break;
        }
        if (reachBorder) {
            if (x > 0 && xLow <= x - 1 && xHigh >= x - 1 && zLow <= z && zHigh >= z) {
                if ((f[at(x - 1, z)] & WALL_WEST) === 0) {
                    complete = true;
                    break;
                }
            }
            if (x < 95 && 1 + x >= xLow && x + 1 <= xHigh && z >= zLow && zHigh >= z) {
                if ((WALL_EAST & f[at(x + 1, z)]) === 0) {
                    complete = true;
                    break;
                }
            }
            if (z > 0 && xLow <= x && xHigh >= x && z - 1 >= zLow && zHigh >= z - 1) {
                if ((WALL_SOUTH & f[at(x, z - 1)]) === 0) {
                    complete = true;
                    break;
                }
            }
            if (z < 95 && xLow <= x && x <= xHigh && zLow <= z + 1 && zHigh >= z + 1) {
                if ((WALL_NORTH & f[at(x, z + 1)]) === 0) {
                    complete = true;
                    break;
                }
            }
        }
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
    if (!complete) return -1;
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
function walkToArea(
    world: ClientWorld,
    x1: number,
    z1: number,
    x2: number,
    z2: number,
    reachBorder: boolean,
    entity: boolean,
): Command | null {
    let count = findPath(world, world.playerLocalX, world.playerLocalZ, x1, x2, z1, z2, reachBorder);
    if (count === -1) {
        if (!entity) return null;
        count = 1;
        pathX[0] = x1;
        pathZ[0] = z1;
    }
    return walkPacket(world, count, entity);
}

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
        return walkToArea(world, x, z, x, z, false, true);
    }
    const x = target.x - world.midRegionBaseX;
    const z = target.z - world.midRegionBaseZ;
    switch (target.kind) {
        case "tile":
            // walkToActionSource (:18086-18094): LANDSCAPE_WALK_HERE's (:13668-13675), and LANDSCAPE_CAST_SPELL's as an
            // entity's (:13657-13658).
            return walkToArea(world, x, z, x, z, false, target.entity === true);
        case "item": {
            // walkToGroundItem (:18149-18159): onto its tile, else beside it, through sendWalkToGroundItem (:15986-16023).
            const count = findPath(world, world.playerLocalX, world.playerLocalZ, x, x, z, z, false);
            if (count !== -1) return walkPacket(world, count, true);
            return walkToArea(world, x, z, x, z, true, true);
        }
        case "object":
            return walkToObject(world, x, z, target.dir, target.id);
        case "boundary":
            // walkToWall (:18207-18220).
            if (target.dir === 0) return walkToArea(world, x, z - 1, x, z, false, true);
            if (target.dir !== 1) return walkToArea(world, x, z, x, z, true, true);
            return walkToArea(world, x - 1, z, x, z, false, true);
    }
}

/**
 * The client's findPath has a way from where the character stands to the tile, else to beside it: the two tries of
 * walkToGroundItem (mudclient.java:18149-18159), without its walk to a tile it cannot reach.
 */
export function reaches(world: ClientWorld, tileX: number, tileZ: number): boolean {
    if (!world.worldDrawn()) return false;
    const x = tileX - world.midRegionBaseX;
    const z = tileZ - world.midRegionBaseZ;
    const from = [world, world.playerLocalX, world.playerLocalZ, x, x, z, z] as const;
    return findPath(...from, false) !== -1 || findPath(...from, true) !== -1;
}

/** walkToObject (mudclient.java:18161-18205): to the footprint's edge, or a gate's (types 2 and 3) either side. */
function walkToObject(world: ClientWorld, destX: number, destZ: number, dir: number, id: number): Command | null {
    const def = world.objectDef(id);
    if (def === null) return null;
    const [type, width, height] = def;
    let worldWidth = dir !== 0 && dir !== 4 ? height : width;
    let worldHeight = dir !== 0 && dir !== 4 ? width : height;
    if (type !== 2 && type !== 3) {
        return walkToArea(world, destX, destZ, worldWidth - 1 + destX, destZ + worldHeight - 1, true, true);
    }
    if (dir === 0) {
        worldWidth++;
        destX--;
    }
    if (dir === 2) worldHeight++;
    if (dir === 6) {
        destZ--;
        worldHeight++;
    }
    if (dir === 4) worldWidth++;
    return walkToArea(world, destX, destZ, worldWidth + (destX - 1), worldHeight + destZ - 1, false, true);
}

/**
 * The walk a left click on the minimap sends (drawUiTabMinimap, mudclient.java:9285-9296): to the tile the click maps
 * to (the stock GUI's `walk_minimap`, stock/minimap.ts), as a point.
 */
export function minimapWalk(world: ClientWorld, tile: {x: number; z: number}): Command | null {
    return walkCommand(world, {kind: "tile", x: tile.x, z: tile.z});
}
