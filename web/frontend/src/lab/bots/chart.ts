// The flow chart's geometry, pure: where the orb goes on the chart's edges for an evaluation, the link from a
// workflow's node down to its sub-chart, and the orb's timeline. The chart itself is laid out by the page; this reads
// the boxes it measured.

import type {Trace} from "./program.ts";

export interface Rect {
    x: number;
    y: number;
    w: number;
    h: number;
}

export interface Stop {
    x: number;
    y: number;
    /** A condition that failed: the orb rests here a moment. */
    pause: boolean;
    /** Reached instantly from the stop before: the orb hops across a node instead of rolling over its content. */
    jump?: boolean;
}

/** The boxes of one evaluation's nodes, by the evaluation's frame path and row id; null where the chart shows none. */
export interface ChartBoxes {
    /** The start dot at the top of a (sub-)chart's spine. */
    start(path: string): Rect | null;
    /** A sub-chart's Done when node, first on its spine. */
    done(path: string): Rect | null;
    cond(path: string, row: string): Rect | null;
    then(path: string, row: string): Rect | null;
    /** The "nothing to do" end of a spine. */
    end(path: string): Rect | null;
}

const cx = (r: Rect) => r.x + r.w / 2;
const cy = (r: Rect) => r.y + r.h / 2;

/** Where a hung Then's "yes" edge meets it, down from its top: the middle of its chip's first line. */
export const YES_Y = 12;

/** How far left of a hung Then its "yes" edge comes down from its condition. */
export const HANG_X = 9;

/** The gap above a sub-chart's start where the link from its workflow's node turns. */
export const LINK_TURN = 8;

/**
 * The link from a workflow's node down to its sub-chart's start: straight down from the node's bottom edge, at the
 * start's x as far as the node spans it, then across, then down onto the start.
 */
export function linkPoints(then: Rect, start: Rect): {x: number; y: number}[] {
    // Inset past the chip's rounded corner, but not past an opened workflow's lane, which runs under the chip's left.
    const x = Math.min(Math.max(cx(start), then.x + 8), then.x + then.w - 8);
    const turn = start.y - LINK_TURN;
    const pts = [
        {x, y: then.y + then.h},
        {x, y: turn},
    ];
    if (x !== cx(start)) pts.push({x: cx(start), y: turn});
    pts.push({x: cx(start), y: start.y});
    return pts;
}

/**
 * The orb's way through the chart for a trace: down each lane from its start, resting beside each condition that
 * failed, right into the condition of the row that holds, through it (a hop) and on into its Then, and, where that
 * Then's sub-chart is shown, down the link into it and through it the same way. It stops where the evaluation acted,
 * or at a lane's end when no row held.
 */
export function chartStops(trace: Trace, boxes: ChartBoxes): Stop[] {
    const out: Stop[] = [];
    let via: Rect | null = null;
    const to = (x: number, y: number, pause = false, jump = false) => {
        const last = out.at(-1);
        // Lanes and links are straight up and down, edges straight across: an offset gets an elbow.
        if (last && !jump && last.x !== x && last.y !== y) out.push({x: last.x, y, pause: false});
        out.push(jump ? {x, y, pause, jump} : {x, y, pause});
    };
    for (const f of trace.chain) {
        const start = boxes.start(f.path);
        if (!start) return out;
        const lane = cx(start);
        if (via) {
            const [first, ...rest] = linkPoints(via, start);
            to(first.x, first.y, false, true);
            for (const p of rest) to(p.x, p.y);
        }
        to(lane, cy(start));
        const done = boxes.done(f.path);
        if (done) to(lane, cy(done), true);
        const rows = f.fired == null ? f.rows : f.rows.slice(0, f.fired + 1);
        for (const [i, r] of rows.entries()) {
            const c = boxes.cond(f.path, r.id);
            if (!c) return out;
            to(lane, cy(c), r.verdict === "no");
            if (f.fired !== i) continue;
            const t = boxes.then(f.path, r.id);
            if (!t) return out;
            to(c.x, cy(c));
            if (t.y >= c.y + c.h - 1) {
                // A narrow chart hangs the Then under its condition: out of its lower edge, down, and right onto it.
                to(t.x - HANG_X, c.y + c.h, false, true);
                to(t.x - HANG_X, t.y + YES_Y);
                to(t.x, t.y + YES_Y);
            } else {
                to(c.x + c.w, cy(c), false, true);
                to(t.x, cy(t));
            }
            via = t;
        }
        if (f.fired == null) {
            const end = boxes.end(f.path);
            if (end) {
                to(lane, cy(end));
                to(end.x, cy(end));
            }
            return out;
        }
    }
    return out;
}

/** A pause, in pixels of travel. */
export const PAUSE_PX = 36;

/**
 * When the orb reaches each stop, as a share of its run, and how far along the drawn path it is there. A pause holds
 * the orb on its stop for PAUSE_PX of travel; a jump takes no time but still counts its length on the path.
 */
export function timeline(stops: Stop[]): {total: number; at: {arrive: number; leave: number; run: number}[]} {
    let total = 0;
    let weight = 0;
    const raw: {arrive: number; leave: number; run: number}[] = [];
    for (const [i, s] of stops.entries()) {
        if (i > 0) {
            const d = Math.hypot(s.x - stops[i - 1].x, s.y - stops[i - 1].y);
            total += d;
            if (!s.jump) weight += d;
        }
        const arrive = weight;
        if (s.pause) weight += PAUSE_PX;
        raw.push({arrive, leave: weight, run: total});
    }
    const w = weight || 1;
    return {total, at: raw.map((r) => ({arrive: r.arrive / w, leave: r.leave / w, run: r.run}))};
}
