/**
 * A ground tile as the terrain mesh draws it, in world units, up: its corners' heights, `h00` at its own corner x, z
 * and `h11` at x + 1, z + 1, and the diagonal its two triangles share, `main` for 00 to 11, else 10 to 01.
 */
export interface TileCorners {
    h00: number;
    h10: number;
    h11: number;
    h01: number;
    main: boolean;
}

const MAIN_TRIANGLES = [0, 1, 2, 0, 2, 3] as const;
const ANTI_TRIANGLES = [0, 1, 3, 1, 2, 3] as const;

/** A tile's two triangles as indices into its corners in the order 00, 10, 11, 01. */
export function tileTriangles(main: boolean): readonly number[] {
    return main ? MAIN_TRIANGLES : ANTI_TRIANGLES;
}

/**
 * The height of tile `c` at `fx`, `fz`, each 0 to 1 across it from its 00 corner: on one of its two flat triangles,
 * never a bilinear patch.
 * https://gitlab.com/openrsc/openrsc/-/blob/df86308af/Client_Base/src/orsc/graphics/three/World.java#L1184
 */
export function heightIn(c: TileCorners, fx: number, fz: number): number {
    if (c.main) {
        return fx >= fz
            ? c.h00 + (c.h10 - c.h00) * fx + (c.h11 - c.h10) * fz
            : c.h00 + (c.h01 - c.h00) * fz + (c.h11 - c.h01) * fx;
    }
    if (fx <= 1 - fz) return c.h00 + (c.h10 - c.h00) * fx + (c.h01 - c.h00) * fz;
    return c.h11 + (c.h01 - c.h11) * (1 - fx) + (c.h10 - c.h11) * (1 - fz);
}

/**
 * One plane's ground, `size` corners square from corner 0, 0, built from its parsed terrain cells: a height per corner,
 * where things stand, and each tile's surface as the mesh draws it, which differs from those corners only where the
 * mesh levels a tile by a bridge or lays a second layer over it. Points are in tile coordinates, a tile's middle at its x, z;
 * anywhere off the grid, or not yet loaded, is height 0.
 */
export class GroundSurface {
    readonly size: number;
    /** Per corner, z-major; NaN until a cell gives it. */
    readonly heights: Float32Array;
    /** Per tile, z-major: 1 where its triangles share the main diagonal. */
    readonly splits: Uint8Array;
    private readonly tops = new Map<number, TileCorners>();

    constructor(size: number) {
        this.size = size;
        this.heights = new Float32Array(size * size).fill(Number.NaN);
        this.splits = new Uint8Array(size * size);
    }

    /** Takes in one parsed terrain cell, over what earlier cells gave the same corners and tiles. */
    add(cell: {heights: Float32Array | null; splits: Int32Array | null; tops: Float32Array | null}): void {
        const n = this.size;
        const {heights, splits, tops} = cell;
        if (heights) {
            for (let i = 0; i < heights.length; i += 3) {
                const x = heights[i];
                const z = heights[i + 1];
                if (x >= 0 && x < n && z >= 0 && z < n) this.heights[z * n + x] = heights[i + 2];
            }
        }
        if (splits) {
            for (let i = 0; i < splits.length; i += 3) {
                const x = splits[i];
                const z = splits[i + 1];
                if (x < 0 || x >= n || z < 0 || z >= n) continue;
                this.splits[z * n + x] = splits[i + 2];
                this.tops.delete(z * n + x);
            }
        }
        if (tops) {
            for (let i = 0; i < tops.length; i += 7) {
                const x = tops[i];
                const z = tops[i + 1];
                if (x < 0 || x >= n || z < 0 || z >= n) continue;
                this.tops.set(z * n + x, {
                    h00: tops[i + 2],
                    h10: tops[i + 3],
                    h11: tops[i + 4],
                    h01: tops[i + 5],
                    main: tops[i + 6] === 1,
                });
            }
        }
    }

    /** The height at corner `cx`, `cz`, the corner a tile of that x, z has at its 00. */
    corner(cx: number, cz: number): number {
        if (cx < 0 || cx >= this.size || cz < 0 || cz >= this.size) return 0;
        const h = this.heights[cz * this.size + cx];
        return Number.isNaN(h) ? 0 : h;
    }

    /** Tile `x`, `z` as the terrain mesh draws it, into `out` when given. */
    tile(x: number, z: number, out: TileCorners = {h00: 0, h10: 0, h11: 0, h01: 0, main: false}): TileCorners {
        const inside = x >= 0 && x < this.size && z >= 0 && z < this.size;
        const top = inside ? this.tops.get(z * this.size + x) : undefined;
        if (top) {
            out.h00 = top.h00;
            out.h10 = top.h10;
            out.h11 = top.h11;
            out.h01 = top.h01;
            out.main = top.main;
            return out;
        }
        this.standing(x, z, out);
        return out;
    }

    /** The drawn terrain's height under point `x`, `z`: where whatever lies on the ground is drawn. */
    surfaceAt(x: number, z: number): number {
        const sx = x + 0.5;
        const sz = z + 0.5;
        const tx = Math.floor(sx);
        const tz = Math.floor(sz);
        return heightIn(this.tile(tx, tz, SCRATCH), sx - tx, sz - tz);
    }

    /**
     * The ground's height under point `x`, `z` by the corners alone, split as the mesh splits each tile: where things
     * stand, on a bridge's deck rather than the water the mesh levels under it. The same as {@link surfaceAt} on every
     * tile the mesh does not level or deck.
     */
    standAt(x: number, z: number): number {
        const sx = x + 0.5;
        const sz = z + 0.5;
        const tx = Math.floor(sx);
        const tz = Math.floor(sz);
        return heightIn(this.standing(tx, tz, SCRATCH), sx - tx, sz - tz);
    }

    private standing(x: number, z: number, out: TileCorners): TileCorners {
        out.h00 = this.corner(x, z);
        out.h10 = this.corner(x + 1, z);
        out.h11 = this.corner(x + 1, z + 1);
        out.h01 = this.corner(x, z + 1);
        out.main = x >= 0 && x < this.size && z >= 0 && z < this.size && this.splits[z * this.size + x] === 1;
        return out;
    }
}

const SCRATCH: TileCorners = {h00: 0, h10: 0, h11: 0, h01: 0, main: false};
