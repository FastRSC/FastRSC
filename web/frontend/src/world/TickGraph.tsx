import {useEffect, useRef, useState, useSyncExternalStore} from "react";
import {Icon, Tooltip, wholeThousands} from "@rsc-map-renderer/world3d";
import type {TickTimes} from "./tickTimes";
import type {WorldInfo} from "./worldApi";
import {gridLines, nextCeiling} from "./tickScale";

/** Device-independent px a tick's bar takes, its gap included. */
const PITCH = 2;
const BARS_H = 64;
// A scale label's height, its patch's with it, px.
const LABEL_H = 11;
const HEAP_H = 14;
const HEAP_GAP = 4;
const MINI_BARS = 24;
const STORE_KEY = "fastrsc-map.tick-graph";

interface Ink {
    bar: string;
    over: string;
    hover: string;
    grid: string;
    budget: string;
    label: string;
    heap: string;
    heapLine: string;
    halo: string;
    font: string;
}

function ink(el: Element): Ink {
    const s = getComputedStyle(el);
    const v = (name: string, fallback: string) => s.getPropertyValue(name).trim() || fallback;
    return {
        bar: v("--ov-accent-text", "#f0c766"),
        over: v("--ov-danger", "#ff7b72"),
        hover: v("--ov-text", "#e8ebef"),
        grid: v("--ov-line", "rgb(255 255 255 / 0.1)"),
        budget: v("--ov-text-2", "#a9b2be"),
        label: v("--ov-text-3", "#8a94a1"),
        heap: v("--ov-line-strong", "rgb(255 255 255 / 0.18)"),
        heapLine: v("--ov-text-2", "#a9b2be"),
        halo: v("--ov-surface-solid", "#12161c"),
        font: `9px ${v("--ov-num", "system-ui")}`,
    };
}

/** `us` as ms, to three figures. */
export function ms(us: number): string {
    const v = us / 1000;
    return v < 10 ? v.toFixed(2) : v < 100 ? v.toFixed(1) : v.toFixed(0);
}

/** `kib` in KB, MB or GB, to two or three figures. */
export function bytes(kib: number): string {
    if (kib < 1000) return `${Math.round(kib)} KB`;
    const mb = kib / 1024;
    if (mb < 1000) return `${mb < 10 ? mb.toFixed(1) : Math.round(mb)} MB`;
    return `${(mb / 1024).toFixed(1)} GB`;
}

/** The share of a tick of `tickMs` that `us` is, as a percentage to two figures. */
export function share(us: number, tickMs: number): string {
    const p = (us / 1000 / tickMs) * 100;
    return `${p < 1 ? p.toFixed(2) : p < 10 ? p.toFixed(1) : Math.round(p)}%`;
}

function readStored(): boolean | null {
    try {
        const v = localStorage.getItem(STORE_KEY);
        return v === "open" ? true : v === "closed" ? false : null;
    } catch {
        return null;
    }
}

function store(open: boolean): void {
    try {
        localStorage.setItem(STORE_KEY, open ? "open" : "closed");
    } catch {
        // A viewer without storage starts from the layout's default each time.
    }
}

/**
 * The watched world's live ticks: a bar a tick of its time on the game thread, on a linear scale from 0 to the tick's
 * length (dashed), or a round step above the longest once one overruns it, the heap below, and the last tick's time, its share of the tick and the window's p50 and p99. Drawn on a
 * canvas once a frame while it changes, never through React state; folded to a chip until opened where `compact`. Its
 * box is laid out from the first frame and keeps its size as its figures come and change. The
 * heap is the realm's JVM's. The header's tip counts what `world` lists.
 */
export function TickGraph({times, compact, world}: {times: TickTimes; compact: boolean; world: WorldInfo | undefined}) {
    const has = useSyncExternalStore(
        (l) => times.subscribe(l),
        () => times.has(),
    );
    const [open, setOpen] = useState(() => readStored() ?? !compact);
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const lastRef = useRef<HTMLSpanElement | null>(null);
    const shareRef = useRef<HTMLSpanElement | null>(null);
    const spreadRef = useRef<HTMLSpanElement | null>(null);
    const heapRef = useRef<HTMLSpanElement | null>(null);
    const allocRef = useRef<HTMLSpanElement | null>(null);
    const budgetRef = useRef<HTMLSpanElement | null>(null);
    const hoverRef = useRef<number | null>(null);

    useEffect(() => {
        const canvas = canvasRef.current;
        if (!has || !canvas) return;
        const ctx = canvas.getContext("2d");
        if (!ctx) return;
        let colours = ink(canvas);
        const scheme = matchMedia("(prefers-color-scheme: light)");
        const recolour = () => {
            colours = ink(canvas);
            drawn = -1;
        };
        scheme.addEventListener("change", recolour);
        let drawn = -1;
        let drawnHover: number | null = null;
        // The y scale's ceiling, ms, kept from frame to frame so it moves only by its steps, and the tick length it
        // was kept for: another world's tick starts it afresh.
        let ceiling: number | null = null;
        let ceilingTick = -1;
        let w = 0;
        let h = 0;
        const resize = new ResizeObserver(() => {
            drawn = -1;
        });
        resize.observe(canvas);
        const onMove = (e: PointerEvent) => {
            const r = canvas.getBoundingClientRect();
            hoverRef.current = Math.floor((r.right - e.clientX) / PITCH);
        };
        const onLeave = () => {
            hoverRef.current = null;
        };
        if (open) {
            canvas.addEventListener("pointermove", onMove);
            canvas.addEventListener("pointerleave", onLeave);
        }
        let raf = 0;
        const frame = () => {
            raf = requestAnimationFrame(frame);
            const hover = hoverRef.current;
            if (times.version === drawn && hover === drawnHover) return;
            const dpr = window.devicePixelRatio || 1;
            const cw = canvas.clientWidth;
            const ch = canvas.clientHeight;
            if (cw !== w || ch !== h || canvas.width !== Math.round(cw * dpr)) {
                w = cw;
                h = ch;
                canvas.width = Math.round(cw * dpr);
                canvas.height = Math.round(ch * dpr);
            }
            drawn = times.version;
            drawnHover = hover;
            ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
            ctx.clearRect(0, 0, w, h);
            const slots = open ? Math.floor(w / PITCH) : MINI_BARS;
            // The panel's top is the tick's length at least; the chip's, too short to show a tick's rhythm on that,
            // a round step over its own few ticks.
            const tickMs = open ? times.tickMs : 0;
            if (tickMs !== ceilingTick) {
                ceiling = null;
                ceilingTick = tickMs;
            }
            ceiling = nextCeiling(ceiling, longestMs(times, slots), tickMs);
            draw(ctx, times, colours, {w, h, slots, open, hover, dpr, ceiling});
            readout(times, slots, hover, {
                last: lastRef.current,
                share: shareRef.current,
                spread: spreadRef.current,
                heap: heapRef.current,
                alloc: allocRef.current,
                budget: budgetRef.current,
            });
        };
        raf = requestAnimationFrame(frame);
        return () => {
            hoverRef.current = null;
            cancelAnimationFrame(raf);
            resize.disconnect();
            scheme.removeEventListener("change", recolour);
            canvas.removeEventListener("pointermove", onMove);
            canvas.removeEventListener("pointerleave", onLeave);
        };
    }, [has, open, times]);

    // Laid out from the first frame, its figures blank until the first tick comes.
    const toggle = () => {
        setOpen(!open);
        store(!open);
    };
    if (!open) {
        return (
            <Tooltip content="Tick time">
                <button
                    type="button"
                    className="tick-graph chip surface"
                    data-control="tick-graph"
                    aria-expanded={false}
                    aria-label="Tick time"
                    onClick={toggle}
                >
                    <canvas ref={canvasRef} className="tick-graph-mini" aria-hidden="true" />
                    <span className="mono" ref={lastRef} />
                    <span className="unit">ms</span>
                </button>
            </Tooltip>
        );
    }
    return (
        <section className="tick-graph surface open" data-control="tick-graph" aria-label="Tick time">
            <header>
                <Tooltip content={world?.live && <Counts world={world} />}>
                    <span className="tick-graph-title">
                        <b>Tick</b>
                        <span className="mono budget" ref={budgetRef} />
                    </span>
                </Tooltip>
                <span className="spacer" />
                <button
                    type="button"
                    className="btn ghost icon"
                    aria-expanded={true}
                    aria-label="Fold"
                    onClick={toggle}
                >
                    <Icon name="chev" />
                </button>
            </header>
            <canvas ref={canvasRef} className="tick-graph-plot" aria-hidden="true" />
            <div className="tick-graph-read" aria-live="off">
                <span className="mono now">
                    <span ref={lastRef} /> <span className="unit">ms</span>
                </span>
                <span className="mono share" ref={shareRef} />
                <span className="spacer" />
                <span className="mono spread" ref={spreadRef} />
            </div>
            <div className="tick-graph-read meta">
                <span className="mono" ref={heapRef} />
                <span className="mono alloc" ref={allocRef} />
            </div>
        </section>
    );
}

/** The players, NPCs and ground items `world` lists, those it is sent. */
function Counts({world}: {world: WorldInfo}) {
    const rows: [string, number | undefined][] = [
        ["players", world.players],
        ["NPCs", world.npcs],
        ["ground items", world.ground],
    ];
    return (
        <div className="tick-counts">
            {rows.flatMap(([label, n]) =>
                n == null ? [] : [<span key={label}>{label}</span>, <span key={`${label}#`}>{wholeThousands(n)}</span>],
            )}
        </div>
    );
}

interface Box {
    w: number;
    h: number;
    slots: number;
    open: boolean;
    /** The hovered slot, from the right; null for none. */
    hover: number | null;
    dpr: number;
    /** The y scale's top, ms. */
    ceiling: number;
}

/** The longest of the last `slots` ticks, ms; 0 for none. */
function longestMs(times: TickTimes, slots: number): number {
    const ticks = times.ticks;
    if (ticks.length === 0) return 0;
    const lastTick = ticks[ticks.length - 1].tick;
    let max = 0;
    for (let i = ticks.length - 1; i >= 0 && ticks[i].tick > lastTick - slots; i--) {
        max = Math.max(max, ticks[i].micros / 1000);
    }
    return max;
}

function draw(ctx: CanvasRenderingContext2D, times: TickTimes, c: Ink, b: Box): void {
    const ticks = times.ticks;
    if (ticks.length === 0) return;
    const lastTick = ticks[ticks.length - 1].tick;
    const heap = b.open && times.memory.length > 0;
    const barsH = b.open ? Math.min(BARS_H, b.h - (heap ? HEAP_H + HEAP_GAP : 0)) : b.h;
    const pitch = b.open ? PITCH : b.w / b.slots;
    const barW = Math.max(1 / b.dpr, pitch - Math.max(1, Math.round(b.dpr)) / b.dpr);
    const budget = times.tickMs;
    const y = (msValue: number) => barsH - Math.min(1, Math.max(0, msValue / b.ceiling)) * barsH;
    const grid = b.open ? gridLines(b.ceiling, budget) : [];
    // The tick's own line is drawn dashed, over the bars.
    for (const g of grid.filter((l) => l.ms !== budget)) {
        const gy = Math.round(y(g.ms)) + 0.5;
        ctx.strokeStyle = c.grid;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(0, gy);
        ctx.lineTo(b.w, gy);
        ctx.stroke();
    }
    let first = 0;
    while (first < ticks.length && ticks[first].tick <= lastTick - b.slots) first++;
    for (let i = first; i < ticks.length; i++) {
        const t = ticks[i];
        const slot = lastTick - t.tick;
        const x = b.w - (slot + 1) * pitch;
        // A device pixel at least, so a tick of a few ms still shows.
        const top = Math.min(barsH - 1 / b.dpr, Math.round(y(t.micros / 1000) * b.dpr) / b.dpr);
        ctx.fillStyle = slot === b.hover ? c.hover : t.micros / 1000 > budget ? c.over : c.bar;
        ctx.fillRect(x, top, barW, barsH - top);
    }
    if (b.ceiling >= budget) {
        const by = Math.round(y(budget)) + 0.5;
        ctx.strokeStyle = c.budget;
        ctx.lineWidth = 1;
        ctx.setLineDash(b.open ? [3, 2] : [2, 2]);
        ctx.beginPath();
        ctx.moveTo(0, by);
        ctx.lineTo(b.w, by);
        ctx.stroke();
        ctx.setLineDash([]);
    }
    // The scale's labels, each just above its line on a patch of the surface (the top line's just under it, inside
    // the plot); one that would crowd another line is left out. The tick's length's line has none.
    ctx.font = c.font;
    ctx.textBaseline = "alphabetic";
    const placed: number[] = [];
    for (const g of [...grid].sort((a, z) => (a.ms === budget ? -1 : z.ms === budget ? 1 : 0))) {
        const ly = Math.round(y(g.ms));
        const above = ly >= LABEL_H + 2;
        const bottom = above ? ly - 2 : ly + 2 + LABEL_H;
        const span: [number, number] = [bottom - LABEL_H, bottom];
        // Within a label's height of another's line: left out.
        if (placed.some((other) => Math.abs(other - ly) < LABEL_H + 4)) continue;
        placed.push(ly);
        // The tick's length is named in the header, and its dashed line needs no label: its place is only kept clear.
        if (g.ms === budget) continue;
        const tw = ctx.measureText(g.label).width;
        ctx.fillStyle = c.halo;
        ctx.fillRect(1, span[0], tw + 4, LABEL_H);
        ctx.fillStyle = c.label;
        ctx.fillText(g.label, 3, bottom - 2);
    }
    if (!heap) return;
    const memory = times.memory;
    const top = barsH + HEAP_GAP;
    let max = 0;
    let m0 = 0;
    while (m0 < memory.length && memory[m0].tick <= lastTick - b.slots) m0++;
    // The record before the window holds the heap at its left edge.
    if (m0 > 0) m0--;
    for (let i = m0; i < memory.length; i++) max = Math.max(max, memory[i].committedKib, memory[i].usedKib);
    if (max <= 0) return;
    ctx.fillStyle = c.heap;
    ctx.strokeStyle = c.heapLine;
    ctx.beginPath();
    ctx.moveTo(b.w, top + HEAP_H);
    const xs: number[] = [];
    const ys: number[] = [];
    for (let i = memory.length - 1; i >= m0; i--) {
        const m = memory[i];
        const right = i === memory.length - 1 ? b.w : b.w - (lastTick - memory[i + 1].tick + 1) * pitch;
        const left = Math.max(0, b.w - (lastTick - m.tick + 1) * pitch);
        const my = top + HEAP_H - (m.usedKib / max) * HEAP_H;
        xs.push(right, left);
        ys.push(my, my);
    }
    for (let i = 0; i < xs.length; i++) ctx.lineTo(xs[i], ys[i]);
    ctx.lineTo(xs[xs.length - 1], top + HEAP_H);
    ctx.closePath();
    ctx.fill();
    ctx.beginPath();
    for (let i = 0; i < xs.length; i++) {
        if (i === 0) ctx.moveTo(xs[i], ys[i]);
        else ctx.lineTo(xs[i], ys[i]);
    }
    ctx.lineWidth = 1;
    ctx.stroke();
}

interface Read {
    last: HTMLSpanElement | null;
    share: HTMLSpanElement | null;
    spread: HTMLSpanElement | null;
    heap: HTMLSpanElement | null;
    alloc: HTMLSpanElement | null;
    budget: HTMLSpanElement | null;
}

function readout(times: TickTimes, slots: number, hover: number | null, r: Read): void {
    const ticks = times.ticks;
    if (ticks.length === 0) return;
    const lastTick = ticks[ticks.length - 1].tick;
    const s = times.stats(lastTick - slots + 1);
    if (!s) return;
    const picked = hover == null ? null : (ticks.find((t) => t.tick === lastTick - hover) ?? null);
    const shown = picked ?? s.last;
    if (r.budget) r.budget.textContent = `${times.tickMs} ms`;
    if (r.last) r.last.textContent = ms(shown.micros);
    if (r.share) r.share.textContent = share(shown.micros, times.tickMs);
    if (r.spread) {
        r.spread.textContent = picked
            ? `#${picked.tick}${picked.lateMicros >= 1000 ? ` +${ms(picked.lateMicros)}` : ""}`
            : `p50 ${ms(s.p50)} · p99 ${ms(s.p99)}`;
    }
    if (r.heap) {
        const at = picked?.tick ?? lastTick;
        let m = null;
        for (let i = times.memory.length - 1; i >= 0; i--) {
            if (times.memory[i].tick <= at) {
                m = times.memory[i];
                break;
            }
        }
        r.heap.textContent = m ? `heap ${bytes(m.usedKib)} / ${bytes(m.committedKib)}` : "";
    }
    if (r.alloc) {
        const kib = picked ? picked.allocatedKib : s.allocatedKib;
        r.alloc.textContent = kib != null ? `${bytes(kib)}/tick` : "";
    }
}
