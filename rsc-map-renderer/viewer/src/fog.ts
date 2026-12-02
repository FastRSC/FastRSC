/**
 * How the fog of war over what the viewer is not shown right now looks, in both views: low cloud.
 *
 * - `layers` sheets of it, the lowest `baseHeight` engine units (128 a tile) over the ground smoothed, each next one
 *   `layerGap` higher; each covers `coverage` of the sky (0 to 1) in billows of `scale` tiles, `softness` the
 *   billows' edge (0 sharp to 0.5 a haze) and `density` the opacity where it is thickest. `color` is the cloud lit
 *   evenly; `light` brightens the sides facing the light and the top sheets, `shadow` darkens the bellies, and in 2D the
 *   shade cast on the ground. Each sheet drifts `drift` tiles a second, its own way, unless the reader asks for
 *   reduced motion.
 * - It thins and parts over each own character's view of the ground ({@link fogClearings}), `partTiles` past it, over
 *   `partSoftTiles`; fades in over `edgeTiles` across its outer edge, half outside; and fades into anything it meets,
 *   the ground, trees or scenery, over `depthSoft` engine units.
 * - `lineOpacity` is the wilderness level lines' over it.
 */
export interface FogLook {
    color: string;
    layers: number;
    baseHeight: number;
    layerGap: number;
    density: number;
    coverage: number;
    softness: number;
    scale: number;
    drift: number;
    light: number;
    shadow: number;
    partTiles: number;
    partSoftTiles: number;
    edgeTiles: number;
    depthSoft: number;
    lineOpacity: number;
}

/** The fog as it ships. */
export const FOG_DEFAULTS: Readonly<FogLook> = Object.freeze({
    color: "#9aa3ae",
    layers: 4,
    baseHeight: 60,
    layerGap: 120,
    density: 0.2,
    coverage: 0.78,
    softness: 0.12,
    scale: 56,
    drift: 0.25,
    light: 0.25,
    shadow: 0.55,
    partTiles: 2,
    partSoftTiles: 8,
    edgeTiles: 4,
    depthSoft: 120,
    lineOpacity: 0.75,
});

/** The most sheets of cloud a look may ask for. */
export const FOG_MAX_LAYERS = 6;

let look: Readonly<FogLook> = FOG_DEFAULTS;
let revision = 0;
const watchers = new Set<() => void>();

/** The fog's look now: {@link FOG_DEFAULTS} unless a tuner set another ({@link setFogLook}). */
export function fogLook(): Readonly<FogLook> {
    return look;
}

/** A count that moves each time the look changes, for a view to tell it has. */
export function fogLookRevision(): number {
    return revision;
}

/** Sets the fog's look, `null` for {@link FOG_DEFAULTS}; both views follow at once. */
export function setFogLook(next: Partial<FogLook> | null): void {
    look = Object.freeze(next ? {...look, ...next} : FOG_DEFAULTS);
    revision++;
    watchers.forEach((w) => w());
}

/** Calls `w` after each change of the look until the returned function is called. */
export function watchFogLook(w: () => void): () => void {
    watchers.add(w);
    return () => watchers.delete(w);
}

/** A box the fog is cleared over, floor-local tile edges: `x0` to `x1` by `z0` to `z1`. */
export interface FogClearing {
    x0: number;
    z0: number;
    x1: number;
    z1: number;
}

/**
 * How many cells of 8 by 8 tiles about its own a player sees ground items and scenery in, each way: the server's
 * `view_distance`, 2 in every stock conf.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/Point.java#L219-L225 Point.withinGridRange
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/default.conf#L103 view_distance
 */
export const GROUND_VIEW_CELLS = 2;

const FLOOR_TILES = 944;

/**
 * The boxes the fog is cleared over on `floor` for characters standing at `at` (absolute tiles): each one's view of
 * the ground, the cells about its own, once each.
 */
export function fogClearings(at: readonly {x: number; z: number}[], floor: number): FogClearing[] {
    const seen = new Set<string>();
    const out: FogClearing[] = [];
    for (const p of at) {
        if (Math.floor(p.z / FLOOR_TILES) !== floor) continue;
        const cx = Math.floor(p.x) >> 3;
        const cz = Math.floor(p.z % FLOOR_TILES) >> 3;
        const key = `${cx},${cz}`;
        if (seen.has(key)) continue;
        seen.add(key);
        const r = GROUND_VIEW_CELLS;
        out.push({
            x0: 8 * (cx - r) - 0.5,
            z0: 8 * (cz - r) - 0.5,
            x1: 8 * (cx + r + 1) - 0.5,
            z1: 8 * (cz + r + 1) - 0.5,
        });
    }
    return out;
}

/** The side of {@link fogCloud}'s square, in texels. */
export const FOG_CLOUD_SIZE = 128;

let cloud: Uint8Array | null = null;

/**
 * The fog's clouds: a square of {@link FOG_CLOUD_SIZE} texels that tiles seamlessly, each 0 to 255, soft value noise of
 * three octaves (4, 8 and 16 cells a side), the same every time. A view lays it over the look's `cloudTiles` tiles,
 * the fog's alpha `alpha + cloud * (2 * texel / 255 - 1)` ({@link FogLook}).
 */
export function fogCloud(): Uint8Array {
    if (cloud) return cloud;
    const n = FOG_CLOUD_SIZE;
    const sum = new Float32Array(n * n);
    let seed = 0x9e3779b9;
    const random = () => {
        seed ^= seed << 13;
        seed ^= seed >>> 17;
        seed ^= seed << 5;
        return (seed >>> 0) / 4294967296;
    };
    let weight = 0;
    for (const [cells, w] of [
        [4, 0.55],
        [8, 0.3],
        [16, 0.15],
    ] as const) {
        const lattice = Array.from({length: cells * cells}, random);
        const at = (i: number, j: number) => lattice[(j % cells) * cells + (i % cells)];
        const step = n / cells;
        for (let y = 0; y < n; y++) {
            for (let x = 0; x < n; x++) {
                const gx = x / step;
                const gy = y / step;
                const i = Math.floor(gx);
                const j = Math.floor(gy);
                const fx = gx - i;
                const fy = gy - j;
                const sx = fx * fx * (3 - 2 * fx);
                const sy = fy * fy * (3 - 2 * fy);
                const top = at(i, j) + (at(i + 1, j) - at(i, j)) * sx;
                const bottom = at(i, j + 1) + (at(i + 1, j + 1) - at(i, j + 1)) * sx;
                sum[y * n + x] += w * (top + (bottom - top) * sy);
            }
        }
        weight += w;
    }
    let lo = Infinity;
    let hi = -Infinity;
    for (const v of sum) {
        lo = Math.min(lo, v);
        hi = Math.max(hi, v);
    }
    cloud = new Uint8Array(n * n);
    for (let k = 0; k < sum.length; k++) cloud[k] = Math.round(((sum[k] - lo) / (hi - lo || weight)) * 255);
    return cloud;
}
