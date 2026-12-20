import {SIGHT_TEST, SIGHT_WALK} from "../lang/costs.ts";

/**
 * The collision flag that stops the game's sight: a tile a type-1 scenery fills (World.java:523-524) or whose ground
 * overlay is solid (WorldLoader.java:384-388); a wall, a diagonal one too, does not.
 */
export const SIGHT_BLOCK = 64;

/**
 * Whether an NPC on (fromX, fromY) sees a thief on (toX, toY), as the game decides it (Thieving.java:520-549): a step
 * at a time toward the tile, 11 at most, stopped by a tile `sightBlocked` says stops sight. Its steps are the game's,
 * quirk and all: from the east it never gets onto the tile's column, so it sees once its 11 steps are taken.
 */
export function canBeSeen(
    sightBlocked: (x: number, y: number) => boolean,
    fromX: number,
    fromY: number,
    toX: number,
    toY: number,
): boolean {
    let x = fromX;
    let y = fromY;
    for (let count = 0; count <= 10; count++) {
        if (y < toY) y++;
        if (y > toY) y--;
        if (x >= toX) x--;
        if (x <= toX) x++;
        if (sightBlocked(x, y)) return false;
        if (x === toX && y === toY) return true;
    }
    return true;
}

/** The largest coordinate a tile has: a walk packet's u16. */
const MAX_COORD = 0xffff;

/** A tile as `bot.seenBy` takes it: whole numbers from 0 to `MAX_COORD`; null for anything else, which no NPC sees. */
export function seenTile(x: unknown, y: unknown): {x: number; y: number} | null {
    const ok = (c: unknown): c is number => typeof c === "number" && Number.isInteger(c) && c >= 0 && c <= MAX_COORD;
    return ok(x) && ok(y) ? {x, y} : null;
}

/**
 * `bot.seenBy`'s answers, one a tile, in order: whether one of `watchers` (the NPCs in view a group of its options
 * keeps, in the view's order, each with the most tiles off it sees from: the largest range of the groups that keep it,
 * NaN for none, Infinity for any distance) within that many tiles of it, the larger axis, sees it; a tile that is null,
 * no NPC. A tile stops at the first watcher that sees it. Its work in units, from `spent`, the work before it:
 * `SIGHT_TEST` for each tile and watcher tested for range, and `SIGHT_WALK` more for each sight walk from one within
 * it. Past `left` it stops before the next tile, the rest unanswered: the tick faults on what it charges.
 * bot-lang-rs's sight.rs `seen_by` is the same.
 */
export function seenBy(
    sightBlocked: (x: number, y: number) => boolean,
    watchers: readonly {x: number; y: number; range: number}[],
    tiles: readonly ({x: number; y: number} | null)[],
    spent: number,
    left: number,
): {seen: boolean[]; units: number} {
    const seen: boolean[] = [];
    let units = spent;
    for (const t of tiles) {
        if (units > left) break;
        let s = false;
        if (t !== null) {
            for (const w of watchers) {
                units += SIGHT_TEST;
                if (!(Math.max(Math.abs(w.x - t.x), Math.abs(w.y - t.y)) <= w.range)) continue;
                units += SIGHT_WALK;
                if (canBeSeen(sightBlocked, w.x, w.y, t.x, t.y)) {
                    s = true;
                    break;
                }
            }
        }
        seen.push(s);
    }
    return {seen, units};
}
