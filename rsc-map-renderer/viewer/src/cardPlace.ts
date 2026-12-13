// Between the thing and the card, and between the card and the window's edge.
const GAP = 12;
const EDGE = 8;

/** A box on the page, in CSS pixels. */
export interface CardBox {
    left: number;
    top: number;
    right: number;
    bottom: number;
}

/**
 * Where a card of `w` × `h` goes beside the box `at`: off its corners (above and right, above and left, below and
 * right, below and left), else off its sides (right, left, below, above), the first of these inside the window and
 * clear of both `at` and every box of `chrome`, else the one that covers `at` least and then the least of `chrome`.
 * Above first, so the tile's own readout below the pointer stays seen.
 */
export function placeCard(
    at: CardBox,
    w: number,
    h: number,
    chrome: readonly CardBox[],
    view: {width: number; height: number},
): {left: number; top: number} {
    const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
    const midX = (at.left + at.right) / 2 - w / 2;
    const midY = (at.top + at.bottom) / 2 - h / 2;
    const right = at.right + GAP;
    const left = at.left - GAP - w;
    const above = at.top - GAP - h;
    const below = at.bottom + GAP;
    const spots = [
        {left: right, top: above},
        {left, top: above},
        {left: right, top: below},
        {left, top: below},
        {left: right, top: midY},
        {left, top: midY},
        {left: midX, top: below},
        {left: midX, top: above},
    ].map((p) => ({
        left: clamp(p.left, EDGE, view.width - EDGE - w),
        top: clamp(p.top, EDGE, view.height - EDGE - h),
    }));
    const overlap = (p: {left: number; top: number}, c: CardBox) => {
        const ix = Math.min(p.left + w, c.right) - Math.max(p.left, c.left);
        const iy = Math.min(p.top + h, c.bottom) - Math.max(p.top, c.top);
        return ix > 0 && iy > 0 ? ix * iy : 0;
    };
    let best = spots[0];
    let least = [Infinity, Infinity];
    for (const p of spots) {
        const cost = [overlap(p, at), chrome.reduce((sum, c) => sum + overlap(p, c), 0)];
        if (cost[0] === 0 && cost[1] === 0) return p;
        if (cost[0] < least[0] || (cost[0] === least[0] && cost[1] < least[1])) {
            least = cost;
            best = p;
        }
    }
    return best;
}
