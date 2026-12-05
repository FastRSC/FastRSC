/** Tiles x0 to x1 by z0 to z1, inclusive. */
export interface Footprint {
    x0: number;
    z0: number;
    x1: number;
    z1: number;
}

/**
 * The tiles a scenery object placed at anchor `x`, `z` with direction `dir` stands on, its definition `w` by `h`
 * tiles: from the anchor east and south, `w` by `h` at direction 0 or 4 and `h` by `w` at any other, as the server
 * blocks them and the client places them. A boundary takes its one edge, not this.
 * https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/world/World.java#L511-L519
 * https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/graphics/three/World.java#L115
 */
export function footprint(x: number, z: number, dir: number, w: number, h: number): Footprint {
    const turned = dir !== 0 && dir !== 4;
    const fw = Math.max(1, turned ? h : w);
    const fh = Math.max(1, turned ? w : h);
    return {x0: x, z0: z, x1: x + fw - 1, z1: z + fh - 1};
}

/** Whether tile `x`, `z` is in `f`. */
export function covers(f: Footprint, x: number, z: number): boolean {
    return x >= f.x0 && x <= f.x1 && z >= f.z0 && z <= f.z1;
}

/**
 * The middle of `f`, in the tiles' own coordinates (a tile's middle is its x, z): a 2×2's shared corner, a 1×2's
 * long side's middle. The one point an object is drawn, ringed, followed and named at.
 */
export function footCentre(f: Footprint): {x: number; z: number} {
    return {x: (f.x0 + f.x1) / 2, z: (f.z0 + f.z1) / 2};
}

/**
 * The middle of the edge a boundary at tile `x`, `z` with direction `dir` stands on, in the tiles' coordinates: as the
 * server blocks it, one of direction 0 parts the tile from `z - 1`'s and one of 1 from `x - 1`'s, so half a tile
 * that way off the tile's middle; a diagonal (2, 3) stands across its own tile, at its middle.
 * https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/model/world/World.java#L554-L562
 */
export function boundaryCentre(x: number, z: number, dir: number): {x: number; z: number} {
    switch (dir) {
        case 0:
            return {x, z: z - 0.5};
        case 1:
            return {x: x - 0.5, z};
        default:
            return {x, z};
    }
}
