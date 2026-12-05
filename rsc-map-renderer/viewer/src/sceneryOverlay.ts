/**
 * Live scenery over the bake: rows keyed by a tile and a direction, each the object standing there in the bake's place,
 * or with id -1 the baked object at that key gone. A tile or edge no row names is the bake's. The 2D and the 3D map
 * read the rows through these functions.
 */

/** A live row as the pools hold it: absolute `z` (the floor's rows from `floor * floorHeight`). */
export interface LiveSceneryRow {
    id: number;
    x: number;
    z: number;
    dir?: number | null;
}

/** What stands at a tile instead of the bake's: an object, or nothing (`id` -1). */
export interface SceneryOverride {
    id: number;
    dir: number;
}

export const FLOOR_HEIGHT = 944;

/** A tile's key, `plane:x,z`, its `z` the floor's own. */
export function tileKey(plane: number, x: number, z: number): string {
    return `${plane}:${x},${z}`;
}

/** A boundary edge's key, `plane:x,z,dir`, its `z` the floor's own. */
export function edgeKey(plane: number, x: number, z: number, dir: number): string {
    return `${plane}:${x},${z},${dir}`;
}

/**
 * Each tile a row names, and what stands there instead of the bake's. Any row on a tile takes the baked object there
 * away, a removal's and a replacement's alike; an object beats a removal on its tile, the first object listed winning
 * over the rest.
 */
export function objectOverrides(
    rows: readonly LiveSceneryRow[],
    floorHeight = FLOOR_HEIGHT,
): Map<string, SceneryOverride> {
    const out = new Map<string, SceneryOverride>();
    for (const r of rows) {
        const plane = Math.floor(r.z / floorHeight);
        const k = tileKey(plane, r.x, r.z - plane * floorHeight);
        const held = out.get(k);
        if (held && (held.id >= 0 || r.id < 0)) continue;
        out.set(k, {id: r.id, dir: (r.dir ?? 0) & 7});
    }
    return out;
}

/** Each boundary edge a row names, and the boundary there instead of the bake's (-1 none). */
export function edgeOverrides(rows: readonly LiveSceneryRow[], floorHeight = FLOOR_HEIGHT): Map<string, number> {
    const out = new Map<string, number>();
    for (const r of rows) {
        if (r.dir == null) continue;
        const plane = Math.floor(r.z / floorHeight);
        const k = edgeKey(plane, r.x, r.z - plane * floorHeight, r.dir);
        const held = out.get(k);
        if (held !== undefined && (held >= 0 || r.id < 0)) continue;
        out.set(k, r.id);
    }
    return out;
}

/**
 * The overrides that differ from the bake: an override that names the baked object at its tile, facing its way, is
 * the bake's and dropped (a bot's view of an object as it was baked).
 */
export function differingObjects(
    overrides: ReadonlyMap<string, SceneryOverride>,
    bakedAt: (tile: string) => {id: number; dir: number} | undefined,
): Map<string, SceneryOverride> {
    const out = new Map<string, SceneryOverride>();
    for (const [k, o] of overrides) {
        const b = bakedAt(k);
        if (b?.id === o.id && (b.dir & 7) === o.dir) continue;
        if (!b && o.id < 0) continue;
        out.set(k, o);
    }
    return out;
}

/** {@link differingObjects} for edges. */
export function differingEdges(
    overrides: ReadonlyMap<string, number>,
    bakedAt: (edge: string) => number | undefined,
): Map<string, number> {
    const out = new Map<string, number>();
    for (const [k, id] of overrides) {
        const b = bakedAt(k);
        if (b === id || (b === undefined && id < 0)) continue;
        out.set(k, id);
    }
    return out;
}
