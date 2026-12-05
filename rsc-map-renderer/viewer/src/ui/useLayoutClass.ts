import {useSyncExternalStore} from "react";

/** The overlay's layouts, as overlay.css draws them: narrow puts every panel in one bottom sheet. */
export type LayoutClass = "wide" | "medium" | "short" | "narrow";

const QUERIES = {
    narrow: "(max-width: 719px)",
    short: "(max-height: 559px)",
    wide: "(min-width: 1024px)",
    hover: "(hover: hover)",
} as const;

function read(): string {
    const m = (q: string) => matchMedia(q).matches;
    const layout: LayoutClass = m(QUERIES.narrow)
        ? "narrow"
        : m(QUERIES.short)
          ? "short"
          : m(QUERIES.wide)
            ? "wide"
            : "medium";
    return `${layout}|${m(QUERIES.hover) ? 1 : 0}`;
}

function subscribe(changed: () => void): () => void {
    const lists = Object.values(QUERIES).map((q) => matchMedia(q));
    for (const l of lists) l.addEventListener("change", changed);
    return () => {
        for (const l of lists) l.removeEventListener("change", changed);
    };
}

/** The layout the overlay is in, and whether the pointer can hover; follows the window as it changes. */
export function useLayoutClass(): {layout: LayoutClass; hover: boolean} {
    const [layout, hover] = useSyncExternalStore(subscribe, read).split("|");
    return {layout: layout as LayoutClass, hover: hover === "1"};
}
