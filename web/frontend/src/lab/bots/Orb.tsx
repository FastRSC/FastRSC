// The evaluation lane: a track in the gutter left of each list of rows, a node per row on it. Each evaluation, an orb
// runs down the lane past the rows it checked, pausing at each whose When failed, steps right into an expanded
// workflow's own lane, and stops at the node of the row that acts. The lit lane behind it is the trail; the next
// evaluation fades it to a dashed "previous" trail under the new one. A skipped tick moves nothing. Nothing is drawn
// over the rows: the lane lives in the gutter (`.bl-rows` padding).

import {useEffect, useLayoutEffect, useRef} from "react";
import type {Trace} from "./program.ts";

interface Stop {
    x: number;
    y: number;
    /** A row whose When failed: the orb rests on its node a moment. */
    pause: boolean;
    node: HTMLElement | null;
}

/** The gap above a nested list where the lane steps right into it. */
const STEP = 5;

function centre(el: Element, box: DOMRect) {
    const b = el.getBoundingClientRect();
    return {x: b.left - box.left + b.width / 2, y: b.top - box.top + b.height / 2};
}

/** The orb's stops for a trace, on the nodes the editor shows, relative to `root`. */
function stopsOf(trace: Trace, root: HTMLElement): Stop[] {
    const box = root.getBoundingClientRect();
    const nodes = new Map<string, HTMLElement>();
    for (const el of root.querySelectorAll<HTMLElement>("[data-node]")) {
        if (el.dataset.node) nodes.set(el.dataset.node, el);
    }
    const out: Stop[] = [];
    for (const f of trace.chain) {
        const rows = f.fired == null ? f.rows : f.rows.slice(0, f.fired + 1);
        for (const [i, r] of rows.entries()) {
            const n = nodes.get(`${f.path}|${r.id}`);
            if (!n) return out;
            const p = centre(n, box);
            const last = out.at(-1);
            if (i === 0 && !last) out.push({x: p.x, y: p.y - 16, pause: false, node: null});
            if (i === 0 && last) {
                // Down the parent's lane to above the nested list, then a step right onto its lane.
                const list = n.closest(".bl-rows") ?? n;
                const y = list.getBoundingClientRect().top - box.top - STEP;
                out.push({x: last.x, y, pause: false, node: null}, {x: p.x, y, pause: false, node: null});
            }
            out.push({x: p.x, y: p.y, pause: r.verdict === "no", node: n});
        }
        if (f.fired == null) return out;
    }
    return out;
}

/** The lanes: each list's track, and for each expanded workflow a step in from its parent's lane and a step back. */
function tracksOf(root: HTMLElement): string {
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

const pathD = (pts: Stop[]) => pts.map((p, i) => `${i ? "L" : "M"}${p.x.toFixed(1)} ${p.y.toFixed(1)}`).join(" ");

function length(pts: Stop[]): number {
    let n = 0;
    for (let i = 1; i < pts.length; i++) n += Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y);
    return n;
}

/** A pause, as pixels of travel. */
const PAUSE_PX = 36;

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

    // Redraws the lanes and both trails where the rows now are: rows open, close, move and wrap between evaluations.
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
        const dt = tracksOf(root);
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

    // A new evaluation sends the orb; any other render only moves the lanes and trails with the layout.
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
        const total = length(pts);
        const weight = total + PAUSE_PX * pts.filter((p) => p.pause).length;
        const frames: Keyframe[] = [];
        const dash: Keyframe[] = [];
        let w = 0;
        let run = 0;
        for (const [i, p] of pts.entries()) {
            if (i > 0) {
                const d = Math.hypot(p.x - pts[i - 1].x, p.y - pts[i - 1].y);
                w += d;
                run += d;
            }
            // Left and top, not a transform: the orb then moves on the same thread, in step with the trail.
            const at = {left: `${p.x}px`, top: `${p.y}px`};
            frames.push({offset: w / weight, ...at, easing: "ease-in-out"});
            dash.push({offset: w / weight, strokeDashoffset: total - run, easing: "ease-in-out"});
            // Each node the orb reaches is dim until it gets there, and pops as it does.
            p.node?.animate(
                [
                    {opacity: 0.25, transform: "scale(0.6)"},
                    {opacity: 1, transform: "scale(1.25)", offset: 0.5},
                    {opacity: 1, transform: "scale(1)"},
                ],
                {delay: (ms * w) / weight, duration: 180, fill: "backwards"},
            );
            if (p.pause) {
                w += PAUSE_PX;
                frames.push({offset: w / weight, ...at, easing: "ease-in-out"});
                dash.push({offset: w / weight, strokeDashoffset: total - run, easing: "ease-in-out"});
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
