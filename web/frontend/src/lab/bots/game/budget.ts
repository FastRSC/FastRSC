// A bot's work, a tick at a time (bot-lang-rs ruler's buckets.rs has the same). Each bot has a bucket of its own: a
// new bot's is full, `CARRY`; each tick the bot runs earns it `EARN` (api.rs), up to that; a bot that does not run
// (stopped, logged out) neither earns nor spends, and its bucket is as it left it when it runs again. Hosted, the
// bucket is its character's, stored with it.
//
// A bot's tick may take what its bucket holds at its turn, `TICK_LIMIT` at most (`limit`): its script's run (the
// interpreter's nodes and the host's answers, lang/machine.ts) and each new plan of a route at its flat price
// (`ROUTE_PLAN`, the walker's step.rs `PLAN_PRICE`: the tick it gets a new destination, or has strayed where its plan's
// stored data cannot lead it back; walking a plan is free, as hosted) count against that limit together. A plan the
// rest of the limit does not cover is not bought and waits, the tick going on. A tick that would pass its limit is
// stopped there and undone: it sends nothing and its variables are as before it; what it took until then is spent. The
// bucket never owes. The bot then sits out until a turn at which its bucket holds `TICK_LIMIT` again; stopped once more
// in that tick, its script stops for good. With nothing in its bucket a bot skips its tick.
//
// `POOLED` is the other rule, kept while it is being decided: the bots a world's tick runs share one bucket, which a
// bot's tick earns `EARN` and which holds `CARRY` a bot at most; a bot whose tick no longer comes takes its part of the
// cap with it, and a new bot brings only its tick's earnings, so stopping and starting bots never fills it. Bots run
// together earn first, and are served in the order they were given, the first a bot further each tick.
//
// The units stay whole numbers here; a script's author reads them as mCPU, a thousand of them a CPU (`cpu`), and what
// a bot has saved as its bucket.

import {BUCKET, BUDGET, EARN, UNITS_PER_CPU} from "../lang/costs.ts";

/** What a bot's bucket holds at most, in units, and what a new bot's holds. */
export const CARRY = BUCKET;
/** The most a bot's tick takes, in units, its script's run and its new plans together. */
export const TICK_LIMIT = BUDGET;
/** Whether a world's bots share one bucket, rather than each having its own. */
export const POOLED = false as boolean;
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
    /** What the bucket holds at most this tick: `CARRY`, or pooled `CARRY` a bot. */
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

/** A world's bots' buckets: each bot's own, or pooled the one they share. */
export class Budget<Bot> {
    /** Per bot, what its bucket holds; pooled, under `this`, what the one bucket holds. */
    private readonly kept = new Map<Bot | this, number>();
    /** The bots whose ticks began in the last tick, and in the tick under way. */
    private last = new Set<Bot>();
    private begun = new Set<Bot>();
    /** The ticks over. */
    private turns = 0;
    readonly pooled: boolean;

    constructor(pooled = POOLED) {
        this.pooled = pooled;
    }

    /**
     * `bots`' ticks begin, in the tick under way: each that has not begun in it earns `EARN`, its own bucket's or the
     * pool's, up to the cap. The order to serve them in: as given, from one further each tick.
     */
    enter(bots: readonly Bot[]): Bot[] {
        let began = 0;
        for (const b of bots) {
            if (this.begun.has(b)) continue;
            this.begun.add(b);
            began++;
            if (!this.pooled) this.kept.set(b, Math.min(CARRY, this.saved(b) + EARN));
        }
        if (this.pooled) this.kept.set(this, Math.min(this.pool, (this.kept.get(this) ?? 0) + began * EARN));
        const first = bots.length > 0 ? this.turns % bots.length : 0;
        return [...bots.slice(first), ...bots.slice(0, first)];
    }

    /** The tick is over. Pooled, the bucket holds `CARRY` for each bot whose tick began in it, and loses the rest. */
    turn(): void {
        this.last = this.begun;
        this.begun = new Set();
        if (this.pooled) this.kept.set(this, Math.min(this.kept.get(this) ?? 0, this.pool));
        this.turns++;
    }

    /**
     * What the pool holds at most: `CARRY` a bot, of the last tick's bots or of those begun in this one, whichever
     * are more, so that a bot put in another's place adds nothing.
     */
    private get pool(): number {
        return Math.max(this.last.size, this.begun.size) * CARRY;
    }

    /** What a bot's bucket holds at most. */
    cap(): number {
        return this.pooled ? this.pool : CARRY;
    }

    /** What `bot`'s bucket holds: a new bot's its own full one, or pooled what the bots have between them. */
    saved(bot: Bot): number {
        return this.pooled ? (this.kept.get(this) ?? 0) : (this.kept.get(bot) ?? CARRY);
    }

    /** What `bot`'s tick may take now: what its bucket holds, `TICK_LIMIT` at most. */
    limit(bot: Bot): number {
        return Math.min(this.saved(bot), TICK_LIMIT);
    }

    /** `bot`'s tick took `work`: off its bucket, which never owes. */
    spend(bot: Bot, work: number): void {
        if (!(work >= 0)) throw new Error(`spent ${String(work)}`);
        if (!this.begun.has(bot)) throw new Error("a bot whose tick has not begun");
        this.kept.set(this.pooled ? this : bot, Math.max(0, this.saved(bot) - work));
    }

    /** `bot` is gone: its bucket with it. */
    forget(bot: Bot): void {
        this.kept.delete(bot);
    }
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

/** Units as a script's author reads them: whole mCPU below a CPU ("150", "mCPU"), from there CPU to a tenth ("12", "2.4"). */
export function cpu(units: number): {value: string; unit: "CPU" | "mCPU"} {
    const m = Math.round(units);
    if (Math.abs(m) < UNITS_PER_CPU) return {value: String(m), unit: "mCPU"};
    const tenths = Math.round((m * 10) / UNITS_PER_CPU);
    return {value: tenths % 10 === 0 ? String(tenths / 10) : (tenths / 10).toFixed(1), unit: "CPU"};
}

/** `cpu` as one text: "150 mCPU", "12 CPU". */
export function cpuText(units: number): string {
    const c = cpu(units);
    return `${c.value} ${c.unit}`;
}

/** How full the bucket is, 0 to 1, with `saved` units of `cap`; empty with no bot. */
export function bucket(saved: number, cap: number): number {
    return cap > 0 ? Math.min(1, Math.max(0, saved / cap)) : 0;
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
