/** The round steps a scale's top may take, ms: 1, 2 and 5 of each power of ten; the least above `ms`. */
export function niceAbove(ms: number): number {
    let decade = 1;
    while (decade * 10 <= ms) decade *= 10;
    while (decade > ms && decade > 1) decade /= 10;
    for (;;) {
        for (const m of [1, 2, 5]) {
            if (m * decade > ms) return m * decade;
        }
        decade *= 10;
    }
}

/** How far under a lower ceiling a window's longest tick must be before the scale shrinks to it. */
const SHRINK_UNDER = 0.8;

/**
 * The y scale's top for a window whose longest tick took `maxMs`, of a world whose tick is `tickMs` long, from the
 * one drawn before (`current`, null at first): the tick's length, so the room left under it shows, or, once a tick
 * overruns it, a round step just above the longest. It grows at once when a tick passes the top drawn, and shrinks
 * only once the whole window sits well under a lower one, so it never twitches as ticks come and go about a step.
 * It is never under the tick's length, whatever was drawn before (another world's, with a shorter tick).
 */
export function nextCeiling(current: number | null, maxMs: number, tickMs: number): number {
    const fit = Math.max(tickMs, maxMs < tickMs ? tickMs : niceAbove(maxMs));
    if (current == null || maxMs >= current || current < tickMs) return fit;
    if (fit < current && maxMs <= fit * SHRINK_UNDER) return fit;
    return current;
}

/** A labelled line of the scale: its value, ms, and its label. */
export interface GridLine {
    ms: number;
    label: string;
}

/**
 * The scale's labelled lines: half the tick's length and the tick's length (drawn as its own dashed line), and the
 * top, when an overrun has raised it past the tick.
 */
export function gridLines(ceiling: number, tickMs: number): GridLine[] {
    const out: GridLine[] = [
        {ms: tickMs / 2, label: String(tickMs / 2)},
        {ms: tickMs, label: `${tickMs} ms`},
    ];
    if (ceiling > tickMs * 1.2) out.push({ms: ceiling, label: `${ceiling} ms`});
    return out;
}
