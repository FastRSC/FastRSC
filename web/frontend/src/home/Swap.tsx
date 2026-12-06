import {useLayoutEffect, useRef, useState, type ReactNode} from "react";
import "./swap.css";

/** A layer's fade all the way in or out, ms; part of the way takes its share of it. */
export const SWAP_FADE_MS = 200;

interface Layer {
    gen: number;
    id: string;
    node: ReactNode;
    shown: boolean;
}

interface Layers {
    seq: number;
    cur: Layer | null;
    gone: Layer[];
}

/**
 * What stands for one of several things, `id` the one now: its `children` faded in over `placeholder` once `ready`.
 * When `id` moves on, what is shown starts fading out at once from wherever it is, and only ever goes out: the last
 * one's data is never shown beside the next. The next fades in from nothing over whatever is left (the placeholder
 * after a slow load, part of the last one after a quick one) once it is ready; one that never is leaves the
 * placeholder. Every layer lies in the one box, the newest on top, each opaque (its class's background).
 */
export function Swap({
    id,
    ready,
    placeholder,
    className,
    children,
}: {
    id: string;
    ready: boolean;
    placeholder: ReactNode;
    className?: string;
    children: ReactNode | null;
}) {
    const [s, setS] = useState<Layers>({seq: 0, cur: null, gone: []});
    let next = s;
    if (next.cur != null && next.cur.id !== id) next = {...next, cur: null, gone: [...next.gone, next.cur]};
    if (children != null) {
        if (next.cur == null) {
            next = {...next, seq: next.seq + 1, cur: {gen: next.seq + 1, id, node: children, shown: ready}};
        } else if (next.cur.node !== children || (ready && !next.cur.shown)) {
            next = {...next, cur: {...next.cur, node: children, shown: next.cur.shown || ready}};
        }
    }
    if (next !== s) setS(next);
    const drop = (gen: number) => setS((x) => ({...x, gone: x.gone.filter((l) => l.gen !== gen)}));
    return (
        <div className={"swap" + (className ? ` ${className}` : "")}>
            <div className="swap-under" aria-hidden inert>
                {placeholder}
            </div>
            {/* One keyed list, so the layer that was the current one stays the same element as it goes. */}
            {[...next.gone, ...(next.cur ? [next.cur] : [])].map((l) =>
                l === next.cur ? (
                    <SwapLayer key={l.gen} id={l.id} shown={l.shown}>
                        {l.node}
                    </SwapLayer>
                ) : (
                    <SwapLayer key={l.gen} id={l.id} shown={false} onOut={() => drop(l.gen)}>
                        {l.node}
                    </SwapLayer>
                ),
            )}
        </div>
    );
}

/**
 * One layer, fading in while `shown`, else out, from the opacity it has this moment (part way through a fade, as often
 * as not), so a change of course never jumps; a layer given `onOut` is on its way out, and told once it is.
 */
function SwapLayer({
    id,
    shown,
    onOut,
    children,
}: {
    id: string;
    shown: boolean;
    onOut?: () => void;
    children: ReactNode;
}) {
    const leaving = onOut != null;
    const ref = useRef<HTMLDivElement>(null);
    const onOutRef = useRef(onOut);
    // Before the fade's effect, which may call it in the same commit.
    useLayoutEffect(() => {
        onOutRef.current = onOut;
    });
    useLayoutEffect(() => {
        const el = ref.current;
        if (!el) return;
        const to = shown ? 1 : 0;
        const from = Number(getComputedStyle(el).opacity);
        el.getAnimations().forEach((a) => a.cancel());
        el.style.opacity = String(to);
        const done = () => {
            if (leaving) onOutRef.current?.();
        };
        if (from === to || typeof el.animate !== "function") {
            done();
            return;
        }
        const a = el.animate([{opacity: from}, {opacity: to}], {duration: SWAP_FADE_MS * Math.abs(to - from)});
        a.onfinish = done;
        return () => {
            a.onfinish = null;
        };
    }, [shown, leaving]);
    return (
        <div className="swap-layer" ref={ref} data-swap={id} aria-hidden={!shown} inert={!shown}>
            {children}
        </div>
    );
}
