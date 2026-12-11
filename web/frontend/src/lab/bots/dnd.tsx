// Dragging with pointer events: a row by its handle, or a library item, onto a row gap, a When, a Then, a Done when
// or a named condition. Drop targets are elements carrying `data-drop` (a Target as JSON) or `data-drop-list` (a
// workflow's name: the gap is picked from its rows' heights). What a drop does is `edit.ts`'s.

import {createContext, use, useEffect, useMemo, useRef, useState, type ReactNode} from "react";
import type {Program} from "./program.ts";
import {drop, insertIndex, type Payload, type Target} from "./edit.ts";

export interface Drag {
    payload: Payload;
    label: string;
    x: number;
    y: number;
    over: Target | null;
    /** The program as the drop would leave it; null when it is refused. */
    result: Program | null;
}

interface Ctx {
    drag: Drag | null;
    begin: (e: React.PointerEvent, payload: Payload, label: string) => void;
}

const DndContext = createContext<Ctx>({drag: null, begin: () => undefined});

export const useDnd = () => use(DndContext);

/** The pointer has to move this far before a press becomes a drag, so a click stays a click. */
const SLOP = 4;

function targetAt(x: number, y: number, what: Payload): Target | null {
    const el = document.elementFromPoint(x, y);
    // A row lands between rows only (a chart's edge, or a gap in a list); anything else may land on any slot.
    const slot = el?.closest<HTMLElement>("[data-drop]");
    if (slot?.dataset.drop) {
        const t = JSON.parse(slot.dataset.drop) as Target;
        if (!("row" in what) || "at" in t) return t;
    }
    const list = el?.closest<HTMLElement>("[data-drop-list]");
    const flow = list?.dataset.dropList;
    if (!list || flow == null) return null;
    const rows = [...list.querySelectorAll<HTMLElement>(":scope > [data-row]")];
    const mids = rows.map((r) => {
        const b = r.getBoundingClientRect();
        return b.top + Math.min(b.height, 40) / 2;
    });
    return {flow, at: insertIndex(mids, y)};
}

export function DndProvider({
    program,
    onDrop,
    children,
}: {
    program: Program;
    onDrop: (p: Program) => void;
    children: ReactNode;
}) {
    const [drag, setDrag] = useState<Drag | null>(null);
    const pressRef = useRef<{x: number; y: number; payload: Payload; label: string} | null>(null);
    const programRef = useRef(program);
    const dropRef = useRef(onDrop);
    useEffect(() => {
        programRef.current = program;
        dropRef.current = onDrop;
    }, [program, onDrop]);

    useEffect(() => {
        let current: Drag | null = null;
        const set = (d: Drag | null) => {
            current = d;
            setDrag(d);
        };
        const move = (e: PointerEvent) => {
            const p = pressRef.current;
            if (!p) return;
            if (!current && Math.hypot(e.clientX - p.x, e.clientY - p.y) < SLOP) return;
            e.preventDefault();
            const over = targetAt(e.clientX, e.clientY, p.payload);
            const result = over ? drop(programRef.current, p.payload, over) : null;
            set({payload: p.payload, label: p.label, x: e.clientX, y: e.clientY, over, result});
        };
        // The release ends a drag, not a click on what is under it.
        let endedAt = -1;
        const click = (e: MouseEvent) => {
            if (performance.now() - endedAt < 50) e.stopPropagation();
        };
        const up = () => {
            pressRef.current = null;
            const d = current;
            set(null);
            if (!d) return;
            endedAt = performance.now();
            if (d.result) dropRef.current(d.result);
        };
        const key = (e: KeyboardEvent) => {
            if (e.key !== "Escape") return;
            pressRef.current = null;
            set(null);
        };
        window.addEventListener("pointermove", move);
        window.addEventListener("pointerup", up);
        window.addEventListener("keydown", key);
        window.addEventListener("click", click, {capture: true});
        return () => {
            window.removeEventListener("click", click, {capture: true});
            window.removeEventListener("pointermove", move);
            window.removeEventListener("pointerup", up);
            window.removeEventListener("keydown", key);
        };
    }, []);

    const value = useMemo<Ctx>(
        () => ({
            drag,
            begin: (e, payload, label) => {
                if (e.button !== 0) return;
                pressRef.current = {x: e.clientX, y: e.clientY, payload, label};
            },
        }),
        [drag],
    );

    return (
        <DndContext value={value}>
            <div className={drag ? "bl-dragging" : undefined}>{children}</div>
            {drag && (
                <div className={`bl-ghost${drag.result ? "" : " no"}`} style={{left: drag.x + 12, top: drag.y + 8}}>
                    {drag.label}
                </div>
            )}
        </DndContext>
    );
}

/** Whether the current drag is over this target and would land. */
export function useOver(t: Target): "ok" | "no" | null {
    const {drag} = useDnd();
    if (!drag?.over || JSON.stringify(drag.over) !== JSON.stringify(t)) return null;
    return drag.result ? "ok" : "no";
}
