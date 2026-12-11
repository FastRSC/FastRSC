// The orb and its trail on the flow chart: each evaluation, the orb runs down the lane, rests beside each condition
// that failed, turns right through the one that holds into its Then, and goes down the link into its sub-chart when
// that is shown (`chart.ts`). The trail is drawn under the nodes, so it shows on the lane and edges only. The lit path
// behind the orb is the trail; the next evaluation fades it to a dashed "previous" trail under the new one. A skipped
// tick (nothing the program reads changed) moves nothing.

import {useEffect, useLayoutEffect, useRef} from "react";
import type {Trace} from "./program.ts";
import {chartStops, linkPoints, timeline, type ChartBoxes, type Rect, type Stop} from "./chart.ts";

function rectIn(el: Element, box: DOMRect): Rect {
    const b = el.getBoundingClientRect();
    return {x: b.left - box.left, y: b.top - box.top, w: b.width, h: b.height};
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

const stopsOf = (trace: Trace, root: HTMLElement): Stop[] => chartStops(trace, chartBoxes(root));

const pathD = (pts: {x: number; y: number}[]) =>
    pts.map((p, i) => `${i ? "L" : "M"}${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(" ");

export function Orb({
    trace,
    evalTick,
    skipped,
    ms,
}: {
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
    const stateRef = useRef<{tick: number; trace: Trace | null; prev: Trace | null; drawn: string}>({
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
        const pts = st.trace ? stopsOf(st.trace, root) : [];
        const d = pathD(pts);
        const dp = st.prev ? pathD(stopsOf(st.prev, root)) : "";
        const dt = chartTracks(root);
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
        if (evalTick === st.tick && trace === st.trace) {
            relayoutRef.current();
            return;
        }
        if (evalTick !== st.tick) st.prev = st.trace;
        st.tick = evalTick;
        st.trace = trace;
        st.drawn = "";
        relayoutRef.current();
        const pts = trace ? stopsOf(trace, root) : [];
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
        }
        const timing: KeyframeAnimationOptions = {duration: ms, fill: "forwards"};
        b.animate(frames, timing);
        c.style.strokeDasharray = `${total}`;
        c.animate(dash, timing);
        pv.animate([{opacity: 1}, {opacity: 0.5}], {duration: Math.min(ms, 240), fill: "forwards"});
    });

    return (
        <>
            <svg ref={svgRef} className="bl-trail" aria-hidden="true">
                <path ref={trackRef} className="track" />
                <path ref={prevRef} className="prev" />
                <path ref={curRef} className="cur" />
            </svg>
            <div ref={ballRef} className="bl-orb" aria-hidden="true" />
        </>
    );
}
