// What a bot's ticks took, as the lab reads it out: the units by kind, what its bucket held, and how a script's author
// reads them. The bucket's rule is the hosted engine's (bot-lang-rs/engine fleet.rs `Bucket`, api.rs's `EARN`,
// `BUCKET` and `BUDGET`): each bot's own, full when new, earning `EARN` a tick it runs, a tick taking `TICK_LIMIT` at
// most; a tick that would take more is stopped and undone, and the bot sits out until its bucket holds a whole tick's.
// The units are whole numbers; a script's author reads each as a CPU (`cpu`).

import {BUCKET, BUDGET, EARN} from "../lang/costs.ts";

/** What a bot's bucket holds at most, in units, and what a new bot's holds. */
export const CARRY = BUCKET;
/** The most a bot's tick takes, in units, its script's run and its new plans together. */
export const TICK_LIMIT = BUDGET;
/** The ticks of a bot's use the lab keeps. */
export const USE_KEPT = 120;

/** What one tick of a bot took, in units, by kind; and what the bucket held once its tick was over. */
export interface TickUse {
    tick: number;
    /** The script's run less the host's answers: the interpreter's nodes. Nothing when the script did not run. */
    interpreter: number;
    /** The host's answers to the script's run: their costs and what they charged beyond (api.ts `HOST_COSTS`). */
    host: number;
    /** New plans at their flat price. */
    plan: number;
    /** The script's run by the function it was spent in (`TickResult.by`): `interpreter` and `host` together. */
    by: Record<string, number>;
    /** In the bucket after the bot's tick. */
    saved: number;
    /** What the bucket holds at most: `CARRY`. */
    cap: number;
    /** What the tick's bots took together. */
    all: number;
    /** The tick did not run: nothing in the bucket, or the bot sitting out. */
    skipped: boolean;
    /** The tick was stopped at its limit and undone, or the bot is sitting out since one that was. */
    out: boolean;
    /** A plan waited for a bucket that covers its price. */
    waited: boolean;
}

/** What a tick took in all. */
export function spentIn(u: TickUse): number {
    return u.interpreter + u.host + u.plan;
}

/** What the last ticks of `uses` came to, for the lab's read-out. */
export interface UseSummary {
    last: TickUse | null;
    /** Per kind, the mean a tick over the ticks kept, in units. */
    mean: {interpreter: number; host: number; plan: number};
    /** The mean a tick of what the ticks' bots took together. */
    all: number;
    /** The most one tick took, in units. */
    most: number;
    skipped: number;
    waited: number;
    ticks: number;
}

export function summary(uses: readonly TickUse[]): UseSummary {
    const n = Math.max(1, uses.length);
    const sum = (f: (u: TickUse) => number) => uses.reduce((a, u) => a + f(u), 0);
    return {
        last: uses.at(-1) ?? null,
        mean: {
            interpreter: sum((u) => u.interpreter) / n,
            host: sum((u) => u.host) / n,
            plan: sum((u) => u.plan) / n,
        },
        all: sum((u) => u.all) / n,
        most: uses.reduce((m, u) => Math.max(m, spentIn(u)), 0),
        skipped: uses.filter((u) => u.skipped).length,
        waited: uses.filter((u) => u.waited).length,
        ticks: uses.length,
    };
}

const GROUPED = new Intl.NumberFormat("en-US", {maximumFractionDigits: 0});

/** Units as a script's author reads them: a CPU each, whole, its thousands grouped ("150", "125,000"). */
export function cpu(units: number): {value: string; unit: "CPU"} {
    // Rounded first: Intl rounds a half away from zero, where the lab's numbers round as Math.round does.
    return {value: GROUPED.format(Math.round(units) || 0), unit: "CPU"};
}

/** `cpu` as one text: "150 CPU", "125,000 CPU". */
export function cpuText(units: number): string {
    const c = cpu(units);
    return `${c.value} ${c.unit}`;
}

/** How full the bucket is, 0 to 1, with `saved` units of `cap`; empty with no bot. */
export function bucket(saved: number, cap: number): number {
    return cap > 0 ? Math.min(1, Math.max(0, saved / cap)) : 0;
}

/** The bucket bar's notches, one each tick's earnings, as fractions of a bucket of `cap` units, its ends aside. */
export function notches(cap: number): number[] {
    const at: number[] = [];
    for (let n = EARN; n < cap; n += EARN) at.push(n / cap);
    return at;
}

/** The least height of a tick that took anything, so that it shows. */
const BAR_LEAST = 0.04;
/** The tops the strip's scale may have: what a tick earns, doubled up to the most a tick may take. */
export const SCALE_TOPS = [EARN, 2 * EARN, 4 * EARN, TICK_LIMIT] as const;

/**
 * The strip's linear scale: what its full height stands for, the least of `SCALE_TOPS` that the most any of `uses`
 * took fits, so that the line at what a tick earns stays at a round part of the strip.
 */
export function scaleTop(uses: readonly TickUse[]): number {
    const most = uses.reduce((m, u) => Math.max(m, spentIn(u)), 0);
    return SCALE_TOPS.find((top) => most <= top) ?? TICK_LIMIT;
}

/** The kinds a tick's use is split by, in the order a bar stacks them. */
export const KINDS = ["interpreter", "host", "plan"] as const;
export type Kind = (typeof KINDS)[number];

/**
 * A tick's bar in the strip: as high as `barHeight` of what the tick took on the strip's scale, each kind's part of that height as its
 * part of what the tick took, as fractions of the strip from its foot.
 */
export interface Bar {
    tick: number;
    parts: {kind: Kind; from: number; to: number}[];
    /** The tick took more than a tick may. */
    over: boolean;
    /** What the bucket held after the tick, as a fraction of its cap. */
    saved: number;
    /** What the tick had to spend, what the bucket held as it began, as a fraction of its cap. */
    had: number;
    skipped: boolean;
    /** Skipped sitting out since a tick stopped at its limit, not for an empty bucket. */
    out: boolean;
    /** The tick took nothing though not skipped: nothing its script reads changed, and it did not run. */
    idle: boolean;
    waited: boolean;
}

/** How high in the strip a tick that took `units` stands, 0 to 1, on a scale whose full height is `top`. */
export function barHeight(units: number, top: number): number {
    if (units <= 0) return 0;
    return Math.min(1, Math.max(BAR_LEAST, units / top));
}

export function bars(uses: readonly TickUse[], scale = scaleTop(uses)): Bar[] {
    return uses.map((u) => {
        const total = spentIn(u);
        const top = barHeight(total, scale);
        const parts: Bar["parts"] = [];
        let at = 0;
        for (const kind of KINDS) {
            const to = at + u[kind];
            if (u[kind] > 0) parts.push({kind, from: (at / total) * top, to: (to / total) * top});
            at = to;
        }
        return {
            tick: u.tick,
            parts,
            over: total > TICK_LIMIT,
            saved: bucket(u.saved, u.cap),
            had: bucket(u.saved + total, u.cap),
            skipped: u.skipped,
            out: u.skipped && u.out,
            idle: !u.skipped && total === 0,
            waited: u.waited,
        };
    });
}
