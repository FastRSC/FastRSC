import type {CSSProperties} from "react";
import "./skeleton.css";

/**
 * A muted block where text, a number or a control is still to come, in the place and at the size it will take: `w` its
 * width and `h` its height, as CSS lengths (pixels for a number); a line of the text's height by default.
 */
export function Sk({w, h, className}: {w?: number | string; h?: number | string; className?: string}) {
    const style: CSSProperties = {};
    if (w != null) style.width = w;
    if (h != null) style.height = h;
    return <span className={"sk" + (className ? ` ${className}` : "")} style={style} aria-hidden />;
}

/** A muted layer over the whole of its box, for a picture still to come: a map, a card's backdrop. */
export function SkFill() {
    return <span className="sk sk-fill" aria-hidden />;
}

/** Widths for a column of names still to come, so the placeholder rows read as a column of names rather than bars. */
const NAME_WIDTHS = [84, 64, 102, 72, 92, 58, 78];

/** The `i`th placeholder name's width, px. */
export const nameWidth = (i: number): number => NAME_WIDTHS[i % NAME_WIDTHS.length];

/** `n` keys for placeholder rows. */
export const skRows = (n: number): number[] => Array.from({length: n}, (_, i) => i);
