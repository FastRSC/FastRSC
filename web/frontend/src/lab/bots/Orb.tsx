// The orb and its trail, on the list's lane or on the flow chart's edges.
//
// The list: a track in the gutter left of each list of rows, a node per row on it. Each evaluation, the orb runs down
// the lane past the rows it checked, pausing at each whose When failed, steps right into an expanded workflow's own
// lane, and stops at the node of the row that acts. Nothing is drawn over the rows: the lane lives in the gutter.
//
// The chart: the orb runs down the spine, rests on each condition that failed and hops to its "no" edge, turns right
// along the "yes" edge of the one that holds, and goes down the link into its sub-chart when that is shown
// (`chart.ts`). The trail is drawn under the nodes, so it shows on the edges only.
//
// Both: the lit path behind the orb is the trail; the next evaluation fades it to a dashed "previous" trail under the
// new one. A skipped tick (nothing the program reads changed) moves nothing.

import {useEffect, useLayoutEffect, useRef} from "react";
import type {Trace} from "./program.ts";
import {chartStops, linkPoints, timeline, type ChartBoxes, type Rect, type Stop} from "./chart.ts";

export type OrbKind = "lane" | "chart";

interface LaneStop extends Stop {
    /** The row's lane node, which pops as the orb reaches it. */
    node?: HTMLElement | null;
}

/** The gap above a nested list where the lane steps right into it. */
const STEP = 5;

function rectIn(el: Element, box: DOMRect): Rect {
    const b = el.getBoundingClientRect();
    return {x: b.left - box.left, y: b.top - box.top, w: b.width, h: b.height};
}

/** The orb's stops on the list's lane for a trace, relative to `root`. */
function laneStops(trace: Trace, root: HTMLElement): LaneStop[] {
    const box = root.getBoundingClientRect();
    const nodes = new Map<string, HTMLElement>();
    for (const el of root.querySelectorAll<HTMLElement>("[data-node]")) {
        if (el.dataset.node) nodes.set(el.dataset.node, el);
    }
    const out: LaneStop[] = [];
    for (const f of trace.chain) {
        const rows = f.fired == null ? f.rows : f.rows.slice(0, f.fired + 1);
        for (const [i, r] of rows.entries()) {
            const n = nodes.get(`${f.path}|${r.id}`);
            if (!n) return out;
            const b = rectIn(n, box);
            const p = {x: b.x + b.w / 2, y: b.y + b.h / 2};
            const last = out.at(-1);
            if (i === 0 && !last) out.push({x: p.x, y: p.y - 16, pause: false});
            if (i === 0 && last) {
                // Down the parent's lane to above the nested list, then a step right onto its lane.
                const list = n.closest(".bl-rows") ?? n;
                const y = list.getBoundingClientRect().top - box.top - STEP;
                out.push({x: last.x, y, pause: false}, {x: p.x, y, pause: false});
            }
            out.push({x: p.x, y: p.y, pause: r.verdict === "no", node: n});
        }
        if (f.fired == null) return out;
    }
    return out;
}

/** The lanes: each list's track, and for each expanded workflow a step in from its parent's lane and a step back. */
function laneTracks(root: HTMLElement): string {
    const box = root.getBoundingClientRect();
    const d: string[] = [];
    const laneX = (list: Element) => list.getBoundingClientRect().left - box.left + 11;
    for (const list of root.querySelectorAll(".bl-rows[data-lane]")) {
        const b = list.getBoundingClientRect();
        if (b.height === 0) continue;
        d.push(`M${laneX(list)} ${b.top - box.top - STEP} V${b.bottom - box.top + STEP}`);
    }
    for (const nest of root.querySelectorAll(".bl-nest")) {
        const inner = nest.querySelector(".bl-rows[data-lane]");
        const outer = nest.closest(".bl-rows[data-lane]");
        if (!inner || !outer) continue;
        const b = inner.getBoundingClientRect();
        const [px, ix] = [laneX(outer), laneX(inner)];
        d.push(`M${px} ${b.top - box.top - STEP} H${ix}`, `M${ix} ${b.bottom - box.top + STEP} H${px}`);
    }
    return d.join(" ");
}

/** The chart's nodes as the page laid them out, relative to `root`. */
function chartBoxes(root: HTMLElement): ChartBoxes {
    const box = root.getBoundingClientRect();
    const find = (attr: string, key: string) => {
        const el = root.querySelector(`[${attr}="${CSS.escape(key)}"]`);
        return el ? rectIn(el, box) : null;
    };
    return {
        start: (p) => find("data-cstart", p),
        done: (p) => find("data-cdone", p),
        cond: (p, id) => find("data-cnode", `${p}|${id}`),
        then: (p, id) => find("data-tnode", `${p}|${id}`),
        end: (p) => find("data-cend", p),
    };
}

/** The links from each shown workflow's node down to its sub-chart. The spines and edges are the page's own. */
function chartTracks(root: HTMLElement): string {
    const box = root.getBoundingClientRect();
    const d: string[] = [];
    for (const nest of root.querySelectorAll(".bl-cnest")) {
        const then = nest.parentElement?.querySelector(":scope > .bl-tnode");
        const start = nest.querySelector(".bl-cstart > span");
        if (!then || !start) continue;
        d.push(pathD(linkPoints(rectIn(then, box), rectIn(start, box))));
    }
    return d.join(" ");
}

const stopsOf = (kind: OrbKind, trace: Trace, root: HTMLElement): LaneStop[] =>
    kind === "lane" ? laneStops(trace, root) : chartStops(trace, chartBoxes(root));

const tracksOf = (kind: OrbKind, root: HTMLElement) => (kind === "lane" ? laneTracks(root) : chartTracks(root));

const pathD = (pts: {x: number; y: number}[]) =>
    pts.map((p, i) => `${i ? "L" : "M"}${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(" ");

export function Orb({
    kind,
    trace,
    evalTick,
    skipped,
    ms,
}: {
    kind: OrbKind;
    trace: Trace | null;
    evalTick: number;
    skipped: boolean;
    ms: number;
}) {
    const svgRef = useRef<SVGSVGElement>(null);
    const trackRef = useRef<SVGPathElement>(null);
    const curRef = useRef<SVGPathElement>(null);
    const prevRef = useRef<SVGPathElement>(null);
    const ballRef = useRef<HTMLDivElement>(null);
    const stateRef = useRef<{kind: OrbKind; tick: number; trace: Trace | null; prev: Trace | null; drawn: string}>({
        kind,
        tick: -1,
        trace: null,
        prev: null,
        drawn: "",
    });

    // Redraws the tracks and both trails where the nodes now are: they open, close, move and wrap between evaluations.
    const relayoutRef = useRef(() => {
        const root = svgRef.current?.parentElement;
        const tr = trackRef.current;
        const c = curRef.current;
        const pv = prevRef.current;
        const b = ballRef.current;
        const st = stateRef.current;
        if (!root || !tr || !c || !pv || !b) return;
        const pts = st.trace ? stopsOf(st.kind, st.trace, root) : [];
        const d = pathD(pts);
        const dp = st.prev ? pathD(stopsOf(st.kind, st.prev, root)) : "";
        const dt = tracksOf(st.kind, root);
        if (`${d}|${dp}|${dt}` === st.drawn) return;
        st.drawn = `${d}|${dp}|${dt}`;
        for (const a of [...b.getAnimations(), ...c.getAnimations()]) a.cancel();
        c.style.strokeDasharray = "";
        tr.setAttribute("d", dt);
        c.setAttribute("d", d);
        pv.setAttribute("d", dp);
        const end = pts.at(-1);
        b.style.opacity = end ? "" : "0";
        if (end) Object.assign(b.style, {left: `${end.x}px`, top: `${end.y}px`});
    });

    useEffect(() => {
        const root = svgRef.current?.parentElement;
        if (!root) return;
        let frame = 0;
        const later = () => {
            cancelAnimationFrame(frame);
            frame = requestAnimationFrame(() => relayoutRef.current());
        };
        const mo = new MutationObserver(later);
        mo.observe(root, {childList: true, subtree: true});
        const ro = new ResizeObserver(later);
        ro.observe(root);
        return () => {
            cancelAnimationFrame(frame);
            mo.disconnect();
            ro.disconnect();
        };
    }, []);

    // A new evaluation sends the orb; any other render only moves the tracks and trails with the layout.
    useLayoutEffect(() => {
        const root = svgRef.current?.parentElement;
        const c = curRef.current;
        const pv = prevRef.current;
        const b = ballRef.current;
        const st = stateRef.current;
        if (!root || !c || !pv || !b) return;
        b.classList.toggle("rest", skipped);
        if (kind !== st.kind) {
            st.kind = kind;
            st.drawn = "";
        }
        if (evalTick === st.tick && trace === st.trace) {
            relayoutRef.current();
            return;
        }
        if (evalTick !== st.tick) st.prev = st.trace;
        st.tick = evalTick;
        st.trace = trace;
        st.drawn = "";
        relayoutRef.current();
        const pts = trace ? stopsOf(kind, trace, root) : [];
        if (ms <= 0 || pts.length < 2) return;
        const {total, at} = timeline(pts);
        const frames: Keyframe[] = [];
        const dash: Keyframe[] = [];
        for (const [i, p] of pts.entries()) {
            // Left and top, not a transform: the orb then moves on the same thread, in step with the trail.
            const pos = {left: `${p.x}px`, top: `${p.y}px`};
            const {arrive, leave, run} = at[i];
            frames.push({offset: arrive, ...pos, easing: "ease-in-out"});
            dash.push({offset: arrive, strokeDashoffset: total - run, easing: "ease-in-out"});
            if (leave > arrive) {
                frames.push({offset: leave, ...pos, easing: "ease-in-out"});
                dash.push({offset: leave, strokeDashoffset: total - run, easing: "ease-in-out"});
            }
            // Each lane node the orb reaches is dim until it gets there, and pops as it does.
            p.node?.animate(
                [
                    {opacity: 0.25, transform: "scale(0.6)"},
                    {opacity: 1, transform: "scale(1.25)", offset: 0.5},
                    {opacity: 1, transform: "scale(1)"},
                ],
                {delay: ms * arrive, duration: 180, fill: "backwards"},
            );
        }
        const timing: KeyframeAnimationOptions = {duration: ms, fill: "forwards"};
        b.animate(frames, timing);
        c.style.strokeDasharray = `${total}`;
        c.animate(dash, timing);
        pv.animate([{opacity: 1}, {opacity: 0.5}], {duration: Math.min(ms, 240), fill: "forwards"});
    });

    return (
        <>
            <svg ref={svgRef} className={`bl-trail ${kind}`} aria-hidden="true">
                <path ref={trackRef} className="track" />
                <path ref={prevRef} className="prev" />
                <path ref={curRef} className="cur" />
            </svg>
            <div ref={ballRef} className="bl-orb" aria-hidden="true" />
        </>
    );
}
