/**
 * The landscape an authentic client turns its scenery by: each tile's direction (data/tileDirections.ts, the server's
 * `TileDirections`). The custom client is sent a scenery's direction; any other client draws a scenery with its tile's
 * (rsc-c packet-handler.c:607-652).
 */

import {TILE_DIRECTIONS} from "./data/tileDirections.ts";

let byTile: Map<number, number> | null = null;

function table(): Map<number, number> {
    if (byTile) return byTile;
    const b = Uint8Array.from(atob(TILE_DIRECTIONS), (c) => c.charCodeAt(0));
    const out = new Map<number, number>();
    let key = 0;
    for (let at = 0; at < b.length;) {
        let v = 0;
        let scale = 1;
        for (;;) {
            const c = b[at++];
            v += (c & 0x7f) * scale;
            if (c < 0x80) break;
            scale *= 0x80;
        }
        key += Math.floor(v / 8);
        out.set(key, v % 8);
    }
    byTile = out;
    return out;
}

/** The direction the landscape turns a scenery on tile (`x`, `y`), `y` the plane's rows added: 0 for none. */
export function tileDirection(x: number, y: number): number {
    return table().get(x * 4096 + y) ?? 0;
}
