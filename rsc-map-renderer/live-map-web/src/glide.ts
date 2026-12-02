/** A mob as {@link Glider} draws it: gliding from one point to its tile, from `t0` over a tick. */
export interface GlidingMob {
    fromX: number;
    fromZ: number;
    toX: number;
    toZ: number;
    t0: number;
    combat: boolean;
}

/** What a glider reads of a mob: its key, its tile (z absolute, the floor folded in) and whether it fights. */
export interface MobAt {
    serverIndex: number;
    x: number;
    z: number;
    inCombat: boolean;
}

/**
 * Mobs gliding between updates: a step of at most `stepTiles` along either axis glides from where the mob is drawn to
 * its new tile over a tick; a longer move (a teleport, a respawn, a change of floor), a new mob and every mob after
 * {@link reset} is placed at once. Times are in milliseconds, on one clock.
 */
export class Glider {
    readonly mobs = new Map<number, GlidingMob>();

    tickMs: number;

    constructor(tickMs: number) {
        this.tickMs = tickMs;
    }

    /** Forgets every mob: the next update places each as new. */
    reset() {
        this.mobs.clear();
    }

    /** The mobs at `now`; a mob not among them is gone. */
    update(list: readonly MobAt[], now: number, stepTiles: number) {
        const seen = new Set<number>();
        for (const e of list) {
            seen.add(e.serverIndex);
            const m = this.mobs.get(e.serverIndex);
            if (!m) {
                this.mobs.set(e.serverIndex, this.placed(e, now));
                continue;
            }
            m.combat = e.inCombat;
            if (m.toX === e.x && m.toZ === e.z) continue;
            if (Math.abs(e.x - m.toX) > stepTiles || Math.abs(e.z - m.toZ) > stepTiles) {
                this.mobs.set(e.serverIndex, this.placed(e, now));
                continue;
            }
            const [x, z] = this.at(m, now);
            m.fromX = x;
            m.fromZ = z;
            m.toX = e.x;
            m.toZ = e.z;
            m.t0 = now;
        }
        for (const k of this.mobs.keys()) {
            if (!seen.has(k)) this.mobs.delete(k);
        }
    }

    /** Where `m` is drawn at `now`, and how far along its glide (1 once it has arrived). */
    at(m: GlidingMob, now: number): [x: number, z: number, u: number] {
        const u = Math.max(0, Math.min(1, (now - m.t0) / this.tickMs));
        return [m.fromX + (m.toX - m.fromX) * u, m.fromZ + (m.toZ - m.fromZ) * u, u];
    }

    private placed(e: MobAt, now: number): GlidingMob {
        return {fromX: e.x, fromZ: e.z, toX: e.x, toZ: e.z, t0: now - this.tickMs, combat: e.inCombat};
    }
}
