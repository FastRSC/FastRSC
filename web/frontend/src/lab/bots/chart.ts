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

/** The gap above a sub-chart's start where the link from its workflow's node turns. */
export const LINK_TURN = 8;

/**
 * The link from a workflow's node down to its sub-chart's start: straight down from the node's bottom edge, at the
 * start's x as far as the node spans it, then across, then down onto the start.
 */
export function linkPoints(then: Rect, start: Rect): {x: number; y: number}[] {
    const x = Math.min(Math.max(cx(start), then.x + 12), then.x + then.w - 12);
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
 * The orb's way through the chart for a trace: down each spine from its start, onto each condition it checked (resting
 * on one that failed, then hopping to its "no" edge), right along the "yes" edge of the row that holds into its Then,
 * and, where that Then's sub-chart is shown, down the link into it and through it the same way. It stops where the
 * evaluation acted, or at a spine's end when no row held.
 */
export function chartStops(trace: Trace, boxes: ChartBoxes): Stop[] {
    const out: Stop[] = [];
    let via: Rect | null = null;
    const to = (x: number, y: number, pause = false, jump = false) => {
        const last = out.at(-1);
        // Spines and links are straight up and down, edges straight across: an offset gets an elbow.
        if (last && !jump && last.x !== x && last.y !== y) out.push({x: last.x, y, pause: false});
        out.push(jump ? {x, y, pause, jump} : {x, y, pause});
    };
    for (const f of trace.chain) {
        const start = boxes.start(f.path);
        if (!start) return out;
        if (via) {
            const [first, ...rest] = linkPoints(via, start);
            to(first.x, first.y, false, true);
            for (const p of rest) to(p.x, p.y);
        }
        to(cx(start), cy(start));
        const done = boxes.done(f.path);
        if (done) {
            to(cx(done), done.y, true);
            to(cx(done), done.y + done.h, false, true);
        }
        const rows = f.fired == null ? f.rows : f.rows.slice(0, f.fired + 1);
        for (const [i, r] of rows.entries()) {
            const c = boxes.cond(f.path, r.id);
            if (!c) return out;
            const fires = f.fired === i;
            to(cx(c), c.y, r.verdict === "no");
            if (!fires) {
                to(cx(c), c.y + c.h, false, true);
                continue;
            }
            to(c.x + c.w, cy(c), false, true);
            const t = boxes.then(f.path, r.id);
            if (!t) return out;
            to(t.x, cy(t));
            via = t;
        }
        if (f.fired == null) {
            const end = boxes.end(f.path);
            if (end) to(cx(end), end.y);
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
