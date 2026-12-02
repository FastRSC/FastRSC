import {type ReactNode, useLayoutEffect, useRef, useState} from "react";

interface BottomRowsProps<T extends {key: string}> {
    /** Oldest first: the newest sits at the bottom. */
    items: readonly T[];
    /** A row's height before it is drawn, px; each row drawn is measured, and its own height used from then on. */
    estimate: (item: T) => number;
    render: (item: T) => ReactNode;
    /** Told when the viewer starts or stops holding the rows: scrolled up off the newest, or pointing into them. */
    onHold?: (held: boolean) => void;
    /** Shown in place of the rows while there are none. */
    empty?: ReactNode;
    /** Pixels drawn past the view either way. */
    overscan?: number;
}

/**
 * A chat box's scrolling lines that mounts only the rows in view, held to the bottom: a new row shows at the bottom
 * while the view is there, and rows of any height (a wrapped line, a separator) sit where they measure. The scroller
 * is `.rsc-chat-msgs`, laid out bottom up, so a row added under a view scrolled up leaves the view where it is.
 */
export function BottomRows<T extends {key: string}>({
    items,
    estimate,
    render,
    onHold,
    empty,
    overscan = 96,
}: BottomRowsProps<T>) {
    const scrollerRef = useRef<HTMLDivElement>(null);
    const rowsRef = useRef<HTMLDivElement>(null);
    // Each row's height as last drawn, by its key.
    const [heights, setHeights] = useState<ReadonlyMap<string, number>>(() => new Map());
    // The view's bottom, px above the rows' bottom, and its height.
    const [port, setPort] = useState({up: 0, height: 0});
    const holdRef = useRef({up: false, pointer: false, told: false});
    const onHoldRef = useRef(onHold);
    useLayoutEffect(() => {
        onHoldRef.current = onHold;
    }, [onHold]);

    useLayoutEffect(() => {
        const el = scrollerRef.current;
        if (!el) return;
        let width = el.clientWidth;
        const tell = () => {
            const h = holdRef.current;
            const held = h.up || h.pointer;
            if (held !== h.told) {
                h.told = held;
                onHoldRef.current?.(held);
            }
        };
        const update = () => {
            // Laid out bottom up: 0 at the bottom, negative above it.
            const up = Math.max(0, -el.scrollTop);
            const height = el.clientHeight;
            if (el.clientWidth !== width) {
                // Lines wrap anew at another width.
                width = el.clientWidth;
                setHeights(new Map());
            }
            setPort((p) => (p.up === up && p.height === height ? p : {up, height}));
            holdRef.current.up = up > 1;
            tell();
        };
        const enter = () => {
            holdRef.current.pointer = true;
            tell();
        };
        const leave = () => {
            holdRef.current.pointer = false;
            tell();
        };
        update();
        el.addEventListener("scroll", update, {passive: true});
        el.addEventListener("pointerenter", enter);
        el.addEventListener("pointerleave", leave);
        const ro = new ResizeObserver(update);
        ro.observe(el);
        return () => {
            if (holdRef.current.told) onHoldRef.current?.(false);
            holdRef.current = {up: false, pointer: false, told: false};
            el.removeEventListener("scroll", update);
            el.removeEventListener("pointerenter", enter);
            el.removeEventListener("pointerleave", leave);
            ro.disconnect();
        };
    }, []);

    // The rows just drawn, measured: a height other than the one they were placed by places them again.
    useLayoutEffect(() => {
        const rows = rowsRef.current;
        if (!rows) return;
        const seen: [string, number][] = [];
        for (const child of rows.children) {
            const key = (child as HTMLElement).dataset.row;
            if (key != null) seen.push([key, (child as HTMLElement).offsetHeight]);
        }
        setHeights((prev) => {
            if (seen.every(([k, v]) => prev.get(k) === v)) return prev;
            const next = new Map(prev);
            for (const [k, v] of seen) next.set(k, v);
            // The heights of lines long gone are forgotten.
            if (next.size > 4 * items.length + 256) {
                const live = new Set(items.map((it) => it.key));
                for (const k of next.keys()) if (!live.has(k)) next.delete(k);
            }
            return next;
        });
    }, [items, port, heights]);

    const n = items.length;
    const h = new Float64Array(n);
    for (let i = 0; i < n; i++) h[i] = heights.get(items[i].key) ?? estimate(items[i]);
    // From the newest up: the rows under the view, then the ones in it.
    const low = port.up - overscan;
    const high = port.up + (port.height || 200) + overscan;
    let below = 0;
    let i = n - 1;
    while (i >= 0 && below + h[i] <= low) below += h[i--];
    const end = i;
    let reach = below;
    while (i >= 0 && reach < high) reach += h[i--];
    const start = i + 1;
    let above = 0;
    for (let j = 0; j < start; j++) above += h[j];

    const rows: ReactNode[] = [];
    for (let j = start; j <= end; j++) {
        rows.push(
            <div key={items[j].key} data-row={items[j].key}>
                {render(items[j])}
            </div>,
        );
    }
    return (
        <div ref={scrollerRef} className="rsc-chat-msgs">
            <div ref={rowsRef} className="rsc-chat-rows">
                {n === 0 ? (
                    empty
                ) : (
                    <>
                        <div style={{height: above}} />
                        {rows}
                        <div style={{height: below}} />
                    </>
                )}
            </div>
        </div>
    );
}
