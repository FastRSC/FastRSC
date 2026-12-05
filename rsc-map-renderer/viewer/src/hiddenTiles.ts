const FLOOR_HEIGHT = 944;

/** Tiles drawn as hidden on every floor, inclusive, z floor-local: `api/map/floors`'s `hidden`. */
export interface HiddenTiles {
    x0: number;
    x1: number;
    z0: number;
    z1: number;
}

/** Whether the tile `x`, `z` (z on any floor) lies in `tiles`. */
export function inHiddenTiles(tiles: HiddenTiles, x: number, z: number): boolean {
    const lz = ((z % FLOOR_HEIGHT) + FLOOR_HEIGHT) % FLOOR_HEIGHT;
    return x >= tiles.x0 && x <= tiles.x1 && lz >= tiles.z0 && lz <= tiles.z1;
}
