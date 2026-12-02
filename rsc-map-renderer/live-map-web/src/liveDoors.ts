/** A boundary's edge on its floor: its tile, floor-local, and its direction, 0 and 1 the tile's sides, 2 and 3 diagonals. */
export interface DoorEdge {
    x: number;
    z: number;
    dir: number;
}

/** The line a boundary door is drawn on, floor-local, as the bake's door features draw it; null for no such edge. */
export function doorLine(x: number, z: number, dir: number): [number, number][] | null {
    switch (dir) {
        case 0:
            return [
                [x, z],
                [x + 1, z],
            ];
        case 1:
            return [
                [x, z],
                [x, z + 1],
            ];
        case 2:
            return [
                [x + 1, z],
                [x, z + 1],
            ];
        case 3:
            return [
                [x + 1, z + 1],
                [x, z],
            ];
        default:
            return null;
    }
}

/** The edge of a bake's boundary door feature (`source` boundary), read back from its line; null for any other. */
export function doorEdgeOf(props: {source?: string; dir?: number} | null, line: readonly number[][]): DoorEdge | null {
    if (props?.source !== "boundary" || props.dir == null || line.length < 1) return null;
    const [x0, z0] = line[0];
    switch (props.dir) {
        case 0:
        case 1:
            return {x: x0, z: z0, dir: props.dir};
        case 2:
            return {x: x0 - 1, z: z0, dir: 2};
        case 3:
            return {x: x0 - 1, z: z0 - 1, dir: 3};
        default:
            return null;
    }
}

/** A live row as the pools hold it, `z` absolute. */
export interface LiveRow {
    id: number;
    x: number;
    z: number;
    dir?: number | null;
}

/** The bake's boundary doors among a floor's features, by edge `x,z,dir` (floor-local), with their ids. */
export function bakedDoorEdges(features: readonly GeoJSONLikeFeature[]): Map<string, number> {
    const out = new Map<string, number>();
    for (const f of features) {
        const p = f.properties;
        if (p?.kind !== "door" || f.geometry.type !== "LineString" || p.id == null) continue;
        const e = doorEdgeOf(p, f.geometry.coordinates as number[][]);
        if (e) out.set(`${e.x},${e.z},${e.dir}`, p.id);
    }
    return out;
}

/** The little of a GeoJSON feature {@link bakedDoorEdges} reads. */
export interface GeoJSONLikeFeature {
    geometry: {type: string; coordinates?: unknown};
    properties: {kind?: string; source?: string; dir?: number; id?: number} | null;
}

/**
 * The baked doors of floor `floor` that a live row (z absolute) has another boundary standing on, or none (-1), by edge
 * `x,z,dir`: an opened door, a closed one, a door taken away. The first row with a boundary wins an edge. A door the
 * bake does not draw (a transport stands for it) is not one of them.
 */
export function liveDoorEdges(
    rows: readonly LiveRow[],
    floor: number,
    baked: ReadonlyMap<string, number>,
    floorHeight = 944,
): Map<string, number> {
    const out = new Map<string, number>();
    for (const r of rows) {
        if (r.dir == null || Math.floor(r.z / floorHeight) !== floor) continue;
        const k = `${r.x},${r.z - floor * floorHeight},${r.dir}`;
        const b = baked.get(k);
        if (b === undefined || b === r.id) continue;
        const held = out.get(k);
        if (held !== undefined && (held >= 0 || r.id < 0)) continue;
        out.set(k, r.id);
    }
    return out;
}

/** A key of `edges`, equal for the same doors the same way. */
export function edgesKey(edges: ReadonlyMap<string, number>): string {
    return [...edges]
        .map(([k, id]) => `${k}=${id}`)
        .sort()
        .join(";");
}

/** A boundary a transport may stand on, z absolute. */
export interface WallAt {
    id: number;
    x: number;
    z: number;
    dir: number;
}

/**
 * `walls` with each one a live row (z absolute) names standing in its place given that row's id: an opened door is its
 * open boundary. A removal keeps the baked one, so the transport through it keeps its owner. The same array when no row
 * changes any.
 */
export function withLiveWalls<W extends WallAt>(walls: readonly W[], rows: readonly LiveRow[]): readonly W[] {
    const live = new Map<string, number>();
    for (const r of rows) {
        const k = `${r.x},${r.z},${r.dir}`;
        if (r.id >= 0 && r.dir != null && !live.has(k)) live.set(k, r.id);
    }
    if (live.size === 0) return walls;
    let out: W[] | null = null;
    for (let i = 0; i < walls.length; i++) {
        const w = walls[i];
        const id = live.get(`${w.x},${w.z},${w.dir}`);
        if (id === undefined || id === w.id) continue;
        out ??= walls.slice();
        out[i] = {...w, id};
    }
    return out ?? walls;
}

/**
 * A key of what `rows` change of `walls` (both z absolute), equal for rows that change the same walls the same way: the
 * rows on no wall left out.
 */
export function liveWallsKey(walls: readonly WallAt[], rows: readonly LiveRow[]): string {
    if (rows.length === 0) return "";
    const at = new Set(walls.map((w) => `${w.x},${w.z},${w.dir}`));
    const parts: string[] = [];
    for (const r of rows) {
        const k = `${r.x},${r.z},${r.dir}`;
        if (r.id >= 0 && r.dir != null && at.has(k)) parts.push(`${k}=${r.id}`);
    }
    return parts.sort().join(";");
}
