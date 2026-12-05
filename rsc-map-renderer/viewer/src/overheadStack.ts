/** Overhead chat to stack: its centre `x` and first line's `y`, px; its half width and the height past its first line. */
export interface Stacked {
    x: number;
    y: number;
    halfWidth: number;
    height: number;
    /** Set by {@link stackOverheads}: pushed wholly above the view's top, so not drawn. */
    hidden?: boolean;
}

/** Pixels of the x axis per bucket of the index the overlaps are found by. */
const BUCKET_PX = 128;

/**
 * Stacks overhead chat as the client does, each in turn pushed above any earlier one it overlaps until it overlaps
 * none, `lineH` apart; sets each `y`. The client pushes one overlap at a time and scans again after each push; that
 * ends at the far edge of the band of overlapping spans that holds the line, which this finds in one sweep. One pushed
 * wholly above `top` is hidden and stacks nothing after it, so a crowd costs what fits in the view.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L2750">mudclient.drawCharacterOverlay</a>
 */
export function stackOverheads(items: readonly Stacked[], lineH: number, top = -Infinity): void {
    // The spans read into arrays, so the sweep runs the same whatever shapes the callers' objects have.
    const n = items.length;
    const lefts = new Float64Array(n);
    const rights = new Float64Array(n);
    const ys = new Float64Array(n);
    const heights = new Float64Array(n);
    for (let i = 0; i < n; i++) {
        const b = items[i];
        lefts[i] = b.x - b.halfWidth;
        rights[i] = b.x + b.halfWidth;
        ys[i] = b.y;
        heights[i] = b.height;
    }
    // Each bucket's lines, the lowest bottom edge first: the sweep below takes them in that order.
    const buckets = new Map<number, number[]>();
    const bottoms = new Float64Array(n);
    const seen = new Int32Array(n).fill(-1);
    const lists: number[][] = [];
    const heads: number[] = [];
    for (let bi = 0; bi < n; bi++) {
        const left = lefts[bi];
        const right = rights[bi];
        const height = heights[bi];
        const first = Math.floor(left / BUCKET_PX);
        const last = Math.floor(right / BUCKET_PX);
        lists.length = 0;
        heads.length = 0;
        for (let k = first; k <= last; k++) {
            const list = buckets.get(k);
            if (list) {
                lists.push(list);
                heads.push(0);
            }
        }
        // The bottom of the band of overlapping spans that holds b: taken highest end first, a span ending at or
        // above the band's bottom so far can no longer reach it, nor can any after it.
        let y = ys[bi];
        const hideAt = top - height - lineH;
        for (;;) {
            let li = -1;
            let best = -Infinity;
            for (let l = 0; l < lists.length; l++) {
                const h = heads[l];
                if (h < lists[l].length && bottoms[lists[l][h]] > best) {
                    best = bottoms[lists[l][h]];
                    li = l;
                }
            }
            if (li < 0 || best + lineH <= y || y <= hideAt) break;
            const oi = lists[li][heads[li]++];
            if (seen[oi] === bi) continue;
            seen[oi] = bi;
            // b overlaps o while its y lies strictly between o's top less b's height and o's bottom, lineH apart.
            if (rights[oi] > left && right > lefts[oi]) {
                const low = ys[oi] - height - lineH;
                if (low < y) y = low;
            }
        }
        ys[bi] = y;
        const b = items[bi];
        b.y = y;
        b.hidden = y <= hideAt;
        if (b.hidden) continue;
        const bottom = (bottoms[bi] = y + height);
        for (let k = first; k <= last; k++) {
            let list = buckets.get(k);
            if (!list) buckets.set(k, (list = []));
            let lo = 0;
            let hi = list.length;
            while (lo < hi) {
                const mid = (lo + hi) >> 1;
                if (bottoms[list[mid]] >= bottom) lo = mid + 1;
                else hi = mid;
            }
            list.splice(lo, 0, bi);
        }
    }
}
