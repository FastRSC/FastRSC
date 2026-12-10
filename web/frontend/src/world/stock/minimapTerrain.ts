// The minimap's terrain (docs/2026-12-09-map-client.md §13.4): the client's own region sprites, which the bake draws
// with the client's World and keeps a floor to an image (tools/stock-ui's Minimap.java, whose class comment lays the
// image out), cut back out here.
import type {MinimapTerrain} from "./model.ts";

/** A landscape's regions in its floor images: region 0's base, x and z within its floor, and how many there are. */
export interface MinimapLayout {
    baseX: number;
    baseZ: number;
    nx: number;
    nz: number;
}

/** A tab the client drew for the tests: tiles, absolute; a player `[x, z, friend]`. */
export interface MinimapTabCapture {
    file: string;
    landscape: string;
    loadAt: [number, number];
    self: [number, number];
    rotation: number;
    npcs: [number, number][];
    players: [number, number, number][];
    items: [number, number][];
    objects: [number, number][];
}

/** The bake's minimap.json. */
export interface MinimapJson {
    landscapes: Partial<Record<string, MinimapLayout>>;
    tabs: MinimapTabCapture[];
    /** Region sprites as the client holds them, for the tests. */
    regions: {file: string; landscape: string; plane: number; baseX: number; baseZ: number}[];
}

export function layoutOf(json: MinimapJson, landscape: string): MinimapLayout {
    const layout = json.landscapes[landscape];
    if (layout === undefined) throw new Error(`minimap.json has no ${landscape} landscape`);
    return layout;
}

/** Reads `w` × `h` pixels of a floor image from its `x`, `y`, row by row, as the client's colours. */
export type FloorRead = (x: number, y: number, w: number, h: number) => Int32Array;

/** The sprite's side: the region's 95 drawn tiles at 3 px (World.java:891). */
const SIDE = 285;
const FLOOR_HEIGHT = 944;

/**
 * The client's sprite of the region based at `baseX`, `baseZ` (absolute) on `plane`, from its floor image: the region's
 * square of the interior, then its x-0 rows, its z-0 columns and its corner. Null for a region the layout has not.
 */
export function regionSprite(
    layout: MinimapLayout,
    read: FloorRead,
    plane: number,
    baseX: number,
    baseZ: number,
): Int32Array | null {
    const i = (baseX - layout.baseX) / 48;
    const j = (baseZ - plane * FLOOR_HEIGHT - layout.baseZ) / 48;
    if (!Number.isInteger(i) || !Number.isInteger(j) || i < 0 || j < 0 || i >= layout.nx || j >= layout.nz) {
        return null;
    }
    const rows = ((layout.nx - 1) * 48 + 95) * 3;
    const cols = ((layout.nz - 1) * 48 + 95) * 3;
    const out = new Int32Array(SIDE * SIDE);
    const put = (x: number, y: number, w: number, h: number) => {
        const p = read(x, y, w, h);
        for (let r = 0; r < h; r++) out.set(p.subarray(r * w, (r + 1) * w), r * SIDE);
    };
    put(j * 144, i * 144, SIDE, SIDE);
    put(j * 144, rows + 3 * i, SIDE, 3);
    put(cols + 3 * j, i * 144, 3, SIDE);
    put(cols + 3 * j, rows + 3 * i, 3, 3);
    return out;
}

/**
 * The terrain of a landscape from its floor images, `floor(plane)` null until the floor is loaded. The last sprites cut
 * are kept.
 */
export function minimapTerrain(layout: MinimapLayout, floor: (plane: number) => FloorRead | null): MinimapTerrain {
    const kept = new Map<string, Int32Array | null>();
    return (plane, baseX, baseZ) => {
        const key = `${plane},${baseX},${baseZ}`;
        const hit = kept.get(key);
        if (hit !== undefined) return hit;
        const read = floor(plane);
        if (read === null) return null;
        const sprite = regionSprite(layout, read, plane, baseX, baseZ);
        for (const oldest of kept.keys()) {
            if (kept.size < 4) break;
            kept.delete(oldest);
        }
        kept.set(key, sprite);
        return sprite;
    };
}

/** RGBA, as a canvas or the tests' PNG reader gives it, as the client's colours. */
export function coloursOf(rgba: Uint8ClampedArray): Int32Array {
    const out = new Int32Array(rgba.length >> 2);
    for (let i = 0; i < out.length; i++) {
        out[i] = (rgba[i * 4] << 16) | (rgba[i * 4 + 1] << 8) | rgba[i * 4 + 2];
    }
    return out;
}
