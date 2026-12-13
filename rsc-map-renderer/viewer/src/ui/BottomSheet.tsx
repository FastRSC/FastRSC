import {type ReactNode, useCallback, useEffect, useLayoutEffect, useRef, useState} from "react";

/** Where a sheet rests: its header alone, its content's height up to about half the screen, or all of it. */
export type SheetSnap = "peek" | "mid" | "full";

// How far a touch moves, in pixels, before it is a drag or a scroll; and how far ahead a release's speed is carried, ms.
const SLOP_PX = 6;
const THROW_MS = 180;
// The share of the space under the top bar that the middle snap takes at most.
const MID_SHARE = 0.55;
// Speeds are read over the last this many milliseconds of a drag.
const SPEED_WINDOW_MS = 90;

interface Heights {
    peek: number;
    mid: number;
    full: number;
}

// The height `el` would take unclipped: a scroller's content, a column's children summed, anything else as laid out.
function natural(el: Element): number {
    const cs = getComputedStyle(el);
    const box =
        parseFloat(cs.paddingTop) +
        parseFloat(cs.paddingBottom) +
        parseFloat(cs.borderTopWidth) +
        parseFloat(cs.borderBottomWidth);
    if (cs.overflowY === "auto" || cs.overflowY === "scroll") {
        return (el as HTMLElement).scrollHeight + parseFloat(cs.borderTopWidth) + parseFloat(cs.borderBottomWidth);
    }
    if (cs.display === "flex" && cs.flexDirection === "column") {
        const kids = [...el.children].filter((c) => getComputedStyle(c).display !== "none");
        const gap = parseFloat(cs.rowGap) || 0;
        return kids.reduce((s, c) => s + natural(c), 0) + gap * Math.max(0, kids.length - 1) + box;
    }
    return (el as HTMLElement).offsetHeight;
}

// The nearest element from `from` up to `stop` that scrolls vertically, or null.
function scrollerOf(from: EventTarget | null, stop: HTMLElement): HTMLElement | null {
    for (let el = from instanceof Element ? from : null; el && el !== stop; el = el.parentElement) {
        const oy = getComputedStyle(el).overflowY;
        if ((oy === "auto" || oy === "scroll") && el.scrollHeight > el.clientHeight) return el as HTMLElement;
    }
    return null;
}

/**
 * The narrow layout's bottom sheet: dragged by its grab bar and header, and by its body once that is scrolled to the
 * top (down) or while the sheet is short of full (up), between {@link SheetSnap}s, following the finger and settling
 * by where a release's speed would carry it. A flick down from the peek closes it. Its region keeps the settled height,
 * so the rail above it changes only once the sheet settles; while dragged the sheet grows over the map.
 */
export function BottomSheet({children, onClose}: {children: ReactNode; onClose: () => void}) {
    const regionRef = useRef<HTMLDivElement>(null);
    const sheetRef = useRef<HTMLDivElement>(null);
    const [snap, setSnap] = useState<SheetSnap>("mid");
    const [heights, setHeights] = useState<Heights | null>(null);
    // The drag handlers read the latest heights here, so a re-measure mid-drag leaves the drag be.
    const heightsRef = useRef<Heights | null>(null);
    useEffect(() => {
        heightsRef.current = heights;
    }, [heights]);
    const onCloseRef = useRef(onClose);
    useEffect(() => {
        onCloseRef.current = onClose;
    }, [onClose]);

    const measure = useCallback((): Heights | null => {
        const region = regionRef.current;
        const sheet = sheetRef.current;
        const ov = region?.closest(".ov-grid");
        if (!region || !sheet || !ov) return null;
        // Under the grid's top bar, or from the grid's top in a grid without one.
        const box = ov.getBoundingClientRect();
        const below = ov.querySelector("[data-region=top]")?.getBoundingClientRect().bottom ?? box.top;
        const gap = parseFloat(getComputedStyle(ov).getPropertyValue("--ov-gap")) || 8;
        const full = Math.max(0, Math.floor(box.bottom - below - 2 * gap));
        const cs = getComputedStyle(sheet);
        const grab = sheet.querySelector<HTMLElement>(".grab")?.offsetHeight ?? 20;
        const head = sheet.querySelector<HTMLElement>(".panel-head")?.offsetHeight ?? 44;
        const peek = Math.min(full, grab + head + parseFloat(cs.paddingBottom) + parseFloat(cs.borderTopWidth));
        const mid = Math.min(Math.max(natural(sheet), peek), Math.round(full * MID_SHARE));
        return {peek, mid, full};
    }, []);

    // Measured before the first paint, so the sheet and the region it holds open at their snap's height, and again a
    // frame after the content changes (a node added or gone) or the screen's size does.
    useLayoutEffect(() => {
        const sheet = sheetRef.current;
        if (!sheet) return;
        let raf = 0;
        const take = () => {
            const m = measure();
            setHeights((h) => (m && h?.peek === m.peek && h.mid === m.mid && h.full === m.full ? h : m));
        };
        const again = () => {
            cancelAnimationFrame(raf);
            raf = requestAnimationFrame(take);
        };
        take();
        const mo = new MutationObserver(again);
        mo.observe(sheet, {childList: true, subtree: true});
        window.addEventListener("resize", again);
        window.visualViewport?.addEventListener("resize", again);
        return () => {
            cancelAnimationFrame(raf);
            mo.disconnect();
            window.removeEventListener("resize", again);
            window.visualViewport?.removeEventListener("resize", again);
        };
    }, [measure]);

    const settled = heights ? heights[snap] : null;

    // Dragging: touches anywhere on the sheet, and a mouse on its grab bar or header.
    useEffect(() => {
        const sheet = sheetRef.current;
        if (!sheet) return;
        let drag: {
            startY: number;
            startH: number;
            mode: "undecided" | "drag" | "scroll";
            handle: boolean;
            scroller: HTMLElement | null;
            samples: {t: number; h: number}[];
            h: number;
        } | null = null;
        const setH = (h: number) => {
            sheet.style.height = `${h}px`;
        };
        const begin = (y: number, target: EventTarget | null) => {
            const handle = target instanceof Element && target.closest(".grab, .panel-head") != null;
            const h = sheet.getBoundingClientRect().height;
            drag = {
                startY: y,
                startH: h,
                mode: "undecided",
                handle,
                scroller: handle ? null : scrollerOf(target, sheet),
                samples: [{t: performance.now(), h}],
                h,
            };
        };
        // True when the move is the sheet's: the caller then keeps it from scrolling anything.
        const move = (y: number): boolean => {
            const heights = heightsRef.current;
            if (!drag || !heights) return false;
            const dy = y - drag.startY;
            if (drag.mode === "undecided") {
                if (Math.abs(dy) < SLOP_PX) return false;
                const atTop = !drag.scroller || drag.scroller.scrollTop <= 0;
                const growing = dy < 0 && drag.startH < heights.full - 1;
                drag.mode = drag.handle || growing || (dy > 0 && atTop) ? "drag" : "scroll";
                if (drag.mode === "drag") {
                    sheet.classList.add("dragging");
                    drag.startY = y;
                }
            }
            if (drag.mode !== "drag") return false;
            const h = Math.max(0, Math.min(heights.full, drag.startH - (y - drag.startY)));
            drag.h = h;
            setH(h);
            const t = performance.now();
            drag.samples.push({t, h});
            while (drag.samples.length > 2 && t - drag.samples[0].t > SPEED_WINDOW_MS) drag.samples.shift();
            return true;
        };
        const end = () => {
            const d = drag;
            drag = null;
            const heights = heightsRef.current;
            if (d?.mode !== "drag" || !heights) return;
            sheet.classList.remove("dragging");
            const first = d.samples[0];
            const last = d.samples[d.samples.length - 1];
            const v = last.t > first.t ? (last.h - first.h) / (last.t - first.t) : 0;
            const ahead = d.h + v * THROW_MS;
            const fromPeek = d.startH <= heights.peek + 1;
            if (ahead < heights.peek * 0.5 && (fromPeek || d.h < heights.peek)) {
                onCloseRef.current();
                return;
            }
            const order: SheetSnap[] = ["peek", "mid", "full"];
            const best = order.reduce((a, b) => (Math.abs(heights[b] - ahead) < Math.abs(heights[a] - ahead) ? b : a));
            setSnap(best);
            setH(heights[best]);
        };

        const onTouchStart = (e: TouchEvent) => {
            if (e.touches.length === 1) begin(e.touches[0].clientY, e.target);
            // A second finger ends a drag where it is, settled to a snap.
            else end();
        };
        const onTouchMove = (e: TouchEvent) => {
            if (e.touches.length !== 1) return;
            if (move(e.touches[0].clientY) && e.cancelable) e.preventDefault();
        };
        // A mouse drag's window listeners, removed on release or unmount.
        let mouse: AbortController | null = null;
        const onPointerDown = (e: PointerEvent) => {
            if (e.pointerType !== "mouse" || e.button !== 0) return;
            if (!(e.target instanceof Element) || !e.target.closest(".grab, .panel-head")) return;
            begin(e.clientY, e.target);
            mouse?.abort();
            const ac = new AbortController();
            mouse = ac;
            const mm = (ev: PointerEvent) => {
                if (move(ev.clientY)) ev.preventDefault();
            };
            const mu = () => {
                ac.abort();
                end();
            };
            window.addEventListener("pointermove", mm, {signal: ac.signal});
            window.addEventListener("pointerup", mu, {signal: ac.signal});
        };
        sheet.addEventListener("touchstart", onTouchStart, {passive: true});
        sheet.addEventListener("touchmove", onTouchMove, {passive: false});
        sheet.addEventListener("touchend", end);
        sheet.addEventListener("touchcancel", end);
        sheet.addEventListener("pointerdown", onPointerDown);
        return () => {
            sheet.removeEventListener("touchstart", onTouchStart);
            sheet.removeEventListener("touchmove", onTouchMove);
            sheet.removeEventListener("touchend", end);
            sheet.removeEventListener("touchcancel", end);
            sheet.removeEventListener("pointerdown", onPointerDown);
            mouse?.abort();
        };
    }, []);

    // Settled, the sheet takes its snap's height; until measured, its content's, as the region's.
    useLayoutEffect(() => {
        const sheet = sheetRef.current;
        if (sheet && settled != null && !sheet.classList.contains("dragging")) sheet.style.height = `${settled}px`;
    }, [settled]);

    return (
        <div
            ref={regionRef}
            className="r-sheet"
            data-region="sheet"
            data-snap={snap}
            style={settled != null ? {height: settled} : undefined}
        >
            <div ref={sheetRef} className="sheet surface">
                <div className="grab" aria-hidden="true">
                    <i />
                </div>
                {children}
            </div>
        </div>
    );
}
