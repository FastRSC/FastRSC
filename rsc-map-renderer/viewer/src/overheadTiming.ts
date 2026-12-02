/**
 * How long the client shows a hit splat, an overhead line and an action bubble, and draws a mob's hits bar after a hit,
 * in ms: the bar only while the combat timer each hit sets to 200 cycles of 20 ms runs, fighting or hurt or not.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/PacketHandler.java#L2686 PacketHandler: combatTimeout = 200
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6795-L6806 mudclient: the bar while combatTimeout > 0
 */
export const OVERHEAD_MS = {splat: 1000, chat: 3000, bubble: 3000, healthBar: 4000} as const;

/**
 * The steps of the hits bar the client draws over a head, 30 px wide: what a row whose hits come without its max hits
 * carries them as.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/mudclient.java#L6803 mudclient: healthCurrent * 30 / healthMax
 */
export const HP_BAR_STEPS = 30;

/** The share of the hits bar that is green, 0 to 1: `hp` of `maxHp`, or of {@link HP_BAR_STEPS} without it; null for none. */
export function hitsShare(hp: number | null | undefined, maxHp: number | null | undefined): number | null {
    if (hp == null) return null;
    const of = maxHp ?? HP_BAR_STEPS;
    return of > 0 ? Math.max(0, Math.min(1, hp / of)) : null;
}

/**
 * When something emitted at `tick` and shown for `ms` stops showing, in the clock of `now`; null when it already has.
 * `ageMs` gives how long ago a tick was; without it the emit is taken as new, as a feed without ticks has it.
 */
export function shownUntil(now: number, tick: number, ms: number, ageMs?: (tick: number) => number): number | null {
    const left = ms - Math.max(0, ageMs ? ageMs(tick) : 0);
    return left > 0 ? now + left : null;
}
