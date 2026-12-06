/** The rows of one floor: a tile's z, absolute, is its floor's times this plus its row on the floor. */
const FLOOR_ROWS = 944;

/** A tile as the game and the staff location edit name it: x, the row on its floor (y) and the floor. */
export interface GameTile {
    x: number;
    y: number;
    floor: number;
}

/** The tile at x and absolute z (the map's), as the game names it. */
export function gameTile(t: {x: number; z: number}): GameTile {
    const floor = Math.floor(t.z / FLOOR_ROWS);
    return {x: t.x, y: t.z - floor * FLOOR_ROWS, floor};
}

/** A tile as the staff character page shows one: `x, y`, then its floor above the ground's. */
export function gameTileText(t: GameTile): string {
    return `${t.x}, ${t.y}${t.floor > 0 ? ` · floor ${t.floor}` : ""}`;
}
