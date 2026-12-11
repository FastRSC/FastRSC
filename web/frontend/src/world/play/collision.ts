// The client's collision as the bake keeps it (tools/stock-ui's Collision.java): each floor's flags as Client_Base's
// World computes them from the landscape alone, a byte a tile, and the scenery's and boundaries' definitions its
// collision reads. A region's 96 × 96 is cut back out here as the bake checks it.

/** A floor's tiles: `[(x − baseX) × sizeZ + (z − baseZ)]`, z within its floor. */
export interface CollisionLayout {
    baseX: number;
    baseZ: number;
    sizeX: number;
    sizeZ: number;
}

/** A scenery's definition as the collision reads it: type (1 blocks its tiles, 2 its edge), width, height. */
export type ObjectDef = readonly [type: number, width: number, height: number];

/** The bake's collision.json. */
export interface CollisionJson {
    landscapes: Partial<Record<string, CollisionLayout>>;
    /** By id; null where the client has none. */
    objects: (ObjectDef | null)[];
    /** What an id past `objects` gets (EntityHandler.java:171-180). */
    objectFallback: ObjectDef | null;
    /** Each boundary's door type: 1 blocks. */
    doors: number[];
}

/** One landscape's collision: its floors, each null until it is loaded, and the definitions. */
export interface Collision {
    readonly layout: CollisionLayout;
    readonly defs: CollisionJson;
    floor(plane: number): Uint8Array | null;
}

export function layoutOf(json: CollisionJson, landscape: string): CollisionLayout {
    const layout = json.landscapes[landscape];
    if (layout === undefined) throw new Error(`collision.json has no ${landscape} landscape`);
    return layout;
}

/** A region's side, in tiles (World.java:28). */
export const SIDE = 96;
const FLOOR_HEIGHT = 944;
const WALL_SOUTH = 4;
const WALL_WEST = 8;

/**
 * The flags the client's World holds at local `lx`, `lz` of the region based at `baseX`, `baseZ` (absolute) once it
 * has loaded it: the floor's tile, less the walls its loops do not reach (World.java:827-828): local 95 has none, local
 * x 94 no `WALL_WEST`, local z 94 no `WALL_SOUTH`. 0 off the floor.
 */
export function staticFlag(
    layout: CollisionLayout,
    floor: Uint8Array,
    plane: number,
    baseX: number,
    baseZ: number,
    lx: number,
    lz: number,
): number {
    if (lx >= SIDE - 1 || lz >= SIDE - 1) return 0;
    const x = baseX + lx - layout.baseX;
    const z = baseZ - plane * FLOOR_HEIGHT + lz - layout.baseZ;
    if (x < 0 || z < 0 || x >= layout.sizeX || z >= layout.sizeZ) return 0;
    let v = floor[x * layout.sizeZ + z];
    if (lx === SIDE - 2) v &= ~WALL_WEST;
    if (lz === SIDE - 2) v &= ~WALL_SOUTH;
    return v;
}
