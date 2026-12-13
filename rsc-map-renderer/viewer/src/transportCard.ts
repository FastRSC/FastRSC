import type {CardBox} from "./cardPlace.ts";
import type {TransportDot} from "./transportOwners.ts";

/** Of a two-sided crossing's dots, the one whose side `tile` is on or strictly nearer to; null for none or a tie. */
export function nearestSide(dots: readonly TransportDot[], tile: {x: number; z: number}): TransportDot | null {
    let best: TransportDot | null = null;
    let bestD = Infinity;
    let tied = false;
    for (const d of dots) {
        if (!d.side) continue;
        const dist = Math.hypot(d.side.x - tile.x, d.side.z - tile.z);
        if (dist < bestD) {
            best = d;
            bestD = dist;
            tied = false;
        } else if (dist === bestD) tied = true;
    }
    return tied ? null : best;
}

/**
 * The box on the page that `tiles` (z absolute) take in a view, each tile by its four corners: `project` finds a
 * point in the view's pixels, null where it cannot say, and `origin` is the view's top left corner on the page. Null
 * when no corner projects.
 */
export function tilesBox(
    tiles: readonly {x: number; z: number}[],
    project: (x: number, z: number) => {x: number; y: number} | null,
    origin: {left: number; top: number},
): CardBox | null {
    let box: CardBox | null = null;
    for (const t of tiles) {
        for (const [dx, dz] of [
            [-0.5, -0.5],
            [-0.5, 0.5],
            [0.5, -0.5],
            [0.5, 0.5],
        ]) {
            const p = project(t.x + dx, t.z + dz);
            if (!p) continue;
            const x = origin.left + p.x;
            const y = origin.top + p.y;
            box = box
                ? {
                      left: Math.min(box.left, x),
                      top: Math.min(box.top, y),
                      right: Math.max(box.right, x),
                      bottom: Math.max(box.bottom, y),
                  }
                : {left: x, top: y, right: x, bottom: y};
        }
    }
    return box;
}

// The room a card keeps around the thing and the press it opened at, px.
const CARD_PAD = 4;

/** The box a card keeps clear of: the thing's box on the page (null for unknown) and the page point pressed. */
export function cardAround(box: CardBox | null, press: {x: number; y: number}): CardBox {
    return {
        left: Math.min(box?.left ?? press.x, press.x) - CARD_PAD,
        top: Math.min(box?.top ?? press.y, press.y) - CARD_PAD,
        right: Math.max(box?.right ?? press.x, press.x) + CARD_PAD,
        bottom: Math.max(box?.bottom ?? press.y, press.y) + CARD_PAD,
    };
}

// How far a thing's box may shift on the page, px, before its card is taken to have lost it.
const MOVE_SLACK = 2;

/** Whether a thing's box `now` (null: no longer on the page) has moved off the box it had, `was`. */
export function boxMoved(was: CardBox, now: CardBox | null): boolean {
    return (
        !now ||
        Math.abs(now.left - was.left) > MOVE_SLACK ||
        Math.abs(now.top - was.top) > MOVE_SLACK ||
        Math.abs(now.right - was.right) > MOVE_SLACK ||
        Math.abs(now.bottom - was.bottom) > MOVE_SLACK
    );
}
