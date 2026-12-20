import type {WireMemory, WireTickTime} from "@rsc-map-renderer/livemap";

/** The most ticks and memory records kept: more than the widest graph shows. */
const KEPT = 512;

/** The tick of a world whose hello does not say: authentic's. */
export const DEFAULT_TICK_MS = 640;

/** A window's figures, in µs; null when it holds no tick. */
export interface TickStats {
    last: WireTickTime;
    p50: number;
    p99: number;
    /** The mean KiB allocated a tick over the ticks that say; null when none does. */
    allocatedKib: number | null;
}

/**
 * The watched world's live ticks timed and memory read, oldest first, for the tick graph. Written as frames land and
 * read once a frame by the graph's own drawing, never through React state: `version` moves on each change.
 */
export class TickTimes {
    world: number | null = null;
    tickMs = DEFAULT_TICK_MS;
    ticks: WireTickTime[] = [];
    memory: WireMemory[] = [];
    version = 0;
    private readonly listeners = new Set<() => void>();

    /**
     * A frame's records; `full` (a seed) replaces what was held, as does another world's, and a tick no later than one
     * held: the world started again, its ticks from 0.
     */
    land(world: number, tickMs: number | null, full: boolean, ticks: WireTickTime[], memory: WireMemory[]): void {
        const was = this.ticks.length > 0;
        if (full || world !== this.world || before(ticks, this.ticks) || before(memory, this.memory)) {
            this.ticks = [];
            this.memory = [];
        }
        this.world = world;
        this.tickMs = tickMs ?? DEFAULT_TICK_MS;
        append(this.ticks, ticks);
        append(this.memory, memory);
        this.version++;
        if (was !== this.ticks.length > 0) this.notify();
    }

    clear(): void {
        if (this.ticks.length === 0 && this.memory.length === 0) return;
        this.ticks = [];
        this.memory = [];
        this.version++;
        this.notify();
    }

    /** Whether any tick is held: the one thing a React render reads, through {@link subscribe}. */
    has(): boolean {
        return this.ticks.length > 0;
    }

    /** Called when {@link has} changes. */
    subscribe(listener: () => void): () => void {
        this.listeners.add(listener);
        return () => this.listeners.delete(listener);
    }

    /** The figures of the ticks from tick `from` on. */
    stats(from: number): TickStats | null {
        const n = this.ticks.length;
        if (n === 0) return null;
        let i = n;
        while (i > 0 && this.ticks[i - 1].tick >= from) i--;
        const window = this.ticks.slice(i);
        if (window.length === 0) return null;
        const us = Float64Array.from(window, (t) => t.micros).sort();
        let kib = 0;
        let said = 0;
        for (const t of window) {
            if (t.allocatedKib != null) {
                kib += t.allocatedKib;
                said++;
            }
        }
        return {
            last: window[window.length - 1],
            p50: quantile(us, 0.5),
            p99: quantile(us, 0.99),
            allocatedKib: said > 0 ? kib / said : null,
        };
    }

    private notify(): void {
        for (const l of this.listeners) l();
    }
}

/** The `q` quantile of `sorted`, the nearest rank's. */
export function quantile(sorted: Float64Array, q: number): number {
    if (sorted.length === 0) return 0;
    return sorted[Math.min(sorted.length - 1, Math.max(0, Math.ceil(q * sorted.length) - 1))];
}

/** Whether `more` starts at or before the last of `held`: each record comes once, so only a restart does. */
function before(more: {tick: number}[], held: {tick: number}[]): boolean {
    return more.length > 0 && held.length > 0 && more[0].tick <= held[held.length - 1].tick;
}

/** `more` after `into`'s records, in order, the oldest past {@link KEPT} let go. */
function append<T extends {tick: number}>(into: T[], more: T[]): void {
    for (const r of more) {
        if (into.length > 0 && r.tick <= into[into.length - 1].tick) continue;
        into.push(r);
    }
    if (into.length > KEPT) into.splice(0, into.length - KEPT);
}
