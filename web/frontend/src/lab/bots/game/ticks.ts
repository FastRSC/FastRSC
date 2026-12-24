// What the lab keeps of each of a bot's recent ticks, the ticks its CPU strip shows (cpu.ts `USE_KEPT`), for looking
// back at one: what the tick took, why the script ran or did not, and the run and the variables that were in force once
// it was over. A tick the script did not run in keeps the last run's, which is the same object: only a tick
// that ran adds a run, and only one that wrote a variable adds the variables' text (session.ts keeps its text until a
// tick writes).
import type {TickResult} from "../lang/value.ts";
import {USE_KEPT, type TickUse} from "./cpu.ts";
import type {LabBot} from "./session.ts";
import type {TickWake, Woke} from "./wake.ts";

export interface TickRecord {
    tick: number;
    use: TickUse;
    /** Why the script ran, null when nothing it read changed; `out` for a tick passed over for want of CPU. */
    why: string | null;
    out: boolean;
    /** What the skip gate read in the tick and what woke the script (wake.ts); null where it read nothing. */
    wake: TickWake | null;
    woke: Woke[];
    /** The script's run in force after the tick, and the text of the entry it ran; null before its first. */
    run: TickResult | null;
    runSource: string | null;
    /** The tick that run was made in: this one when the script ran in it. */
    ranAt: number | null;
    /** What the script's run in this tick took, call by call (lang/profile.ts); null when it did not run in it. */
    profile: Uint8Array | null;
    /** The script's variables after the tick, each as the lab's panel shows it. */
    state: Record<string, string>;
}

/**
 * The most the kept ticks' profiles hold together, in bytes: a script that takes all a tick may, tick after tick, keeps
 * its latest ticks' profiles, the oldest let go.
 */
export const PROFILE_BYTES = 32 << 20;

/** A bot's recent ticks, the oldest first, `USE_KEPT` at most. */
export class TickHistory {
    private readonly kept: TickRecord[] = [];
    /** What the kept profiles hold, and the oldest record that may still have one. */
    private profileBytes = 0;
    private oldestProfile = 0;

    /**
     * The tick `bot` has just taken kept, if it took one since the last kept: `run` and `runSource` the script's run in
     * force and its entry's text, `state` its variables as shown.
     */
    record(
        bot: Pick<LabBot, "uses" | "evals" | "profile" | "wake">,
        run: TickResult | null,
        runSource: string | null,
        state: () => Record<string, string>,
    ): void {
        const use = bot.uses.at(-1);
        const before = this.kept.at(-1);
        if (use === undefined || (before !== undefined && use.tick <= before.tick)) return;
        const e = bot.evals.at(-1);
        const evaluated = e?.tick === use.tick ? e : null;
        const ranAt = run === null ? null : run === before?.run ? before.ranAt : use.tick;
        this.kept.push({
            tick: use.tick,
            use,
            why: evaluated?.why ?? null,
            out: evaluated?.out === true,
            wake: bot.wake?.tick === use.tick ? bot.wake : null,
            woke: evaluated?.woke ?? [],
            run,
            runSource,
            ranAt,
            profile: run !== null && ranAt === use.tick ? bot.profile : null,
            state: state(),
        });
        this.profileBytes += this.kept.at(-1)?.profile?.length ?? 0;
        if (this.kept.length > USE_KEPT) {
            this.profileBytes -= this.kept.shift()?.profile?.length ?? 0;
            this.oldestProfile = Math.max(0, this.oldestProfile - 1);
        }
        while (this.profileBytes > PROFILE_BYTES && this.oldestProfile < this.kept.length - 1) {
            const r = this.kept[this.oldestProfile++];
            this.profileBytes -= r.profile?.length ?? 0;
            r.profile = null;
        }
    }

    /** Tick `tick`'s record; null once it is no longer kept. */
    at(tick: number): TickRecord | null {
        const first = this.kept.at(0);
        if (first === undefined) return null;
        const r = this.kept.at(tick - first.tick);
        return r?.tick === tick ? r : (this.kept.find((k) => k.tick === tick) ?? null);
    }

    get size(): number {
        return this.kept.length;
    }
}

/** A tick the page looks at: of the run of `seed`, its record once the worker has answered. */
export interface Looked {
    seed: string;
    tick: number;
    record: TickRecord | null;
}

/** Looking at tick `tick` of the run of `seed` from `now`: the tick looked at already, or null, is live (null). */
export function lookAt(now: Looked | null, seed: string, tick: number | null): Looked | null {
    if (tick === null || (now?.seed === seed && now.tick === tick)) return null;
    return {seed, tick, record: null};
}

/**
 * `now` given the worker's answer for tick `tick` of the run of `seed`: its record; live (null) for a tick no longer
 * kept. An answer for another tick, one looked at before, changes nothing.
 */
export function answered(now: Looked | null, seed: string, tick: number, record: TickRecord | null): Looked | null {
    if (now?.seed !== seed || now.tick !== tick) return now;
    return record ? {...now, record} : null;
}

/** The tick `by` ticks from `tick` among `uses`; null where there is none, or `tick` is not among them. */
export function beside(uses: readonly TickUse[], tick: number, by: number): number | null {
    const i = uses.findIndex((u) => u.tick === tick);
    const j = i + by;
    return i < 0 || j < 0 || j >= uses.length ? null : uses[j].tick;
}

/** The ticks a step from `tick` goes to, back and on, as the tick profile's buttons and the arrows step. */
export function steps(uses: readonly TickUse[], tick: number): {back: number | null; on: number | null} {
    return {back: beside(uses, tick, -1), on: beside(uses, tick, 1)};
}

/**
 * The run the code is marked with: the record's while a tick is looked at, else the latest's (`live`), each only while
 * the entry's text, `entry`, is the one it ran.
 */
export function shownRun(
    entry: string | undefined,
    live: {run: TickResult | null; runSource: string | null} | null,
    record: TickRecord | null,
): TickResult | null {
    const from = record ?? live;
    return from !== null && from.runSource !== null && from.runSource === entry ? from.run : null;
}
