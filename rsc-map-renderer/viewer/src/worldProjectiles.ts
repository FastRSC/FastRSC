import type {ProjectileFlight} from "./World3DProjectiles";

/** A projectile a page was sent: from its caster to its victim, each a player or an NPC by its key, of sprite `type`. */
export interface WorldShot {
    fromNpc: boolean;
    from: number;
    toNpc: boolean;
    to: number;
    type: number;
}

/** The view's key of a mob a page was sent: `npc:<key>` or `pl:<key>`. */
export function mobKey(npc: boolean, key: number): string {
    return npc ? `npc:${key}` : `pl:${key}`;
}

/**
 * The projectiles a page is drawing, as the game's client holds them: one a caster, a new one replacing the one it
 * has in flight, each flown from its frame's landing ({@link ProjectileFlight}). The 3D view reads it every frame it
 * draws; a listener hears of each one added, to start drawing.
 *
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/PacketHandler.java#L1919-L1936
 * @see https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/Client_Base/src/orsc/PacketHandler.java#L2688-L2705
 */
export class WorldProjectiles {
    private flights: ProjectileFlight[] = [];
    private seq = 0;
    private readonly listeners = new Set<() => void>();

    add(shots: readonly WorldShot[], now: number): void {
        if (shots.length === 0) return;
        for (const s of shots) {
            const fromKey = mobKey(s.fromNpc, s.from);
            this.flights = this.flights.filter((f) => f.fromKey !== fromKey);
            this.flights.push({
                key: `w${this.seq++}`,
                sprite: s.type,
                fromKey,
                toKey: mobKey(s.toNpc, s.to),
                start: now,
                fx: NaN,
                fz: NaN,
                tx: NaN,
                tz: NaN,
            });
        }
        for (const l of this.listeners) l();
    }

    /** The projectiles still in flight at `now`. */
    live(now: number, flightMs: number): ProjectileFlight[] {
        if (this.flights.some((f) => now - f.start >= flightMs)) {
            this.flights = this.flights.filter((f) => now - f.start < flightMs);
        }
        return this.flights;
    }

    /** Drops every projectile: another world, or a full snapshot of this one. */
    clear(): void {
        this.flights = [];
        for (const l of this.listeners) l();
    }

    subscribe(changed: () => void): () => void {
        this.listeners.add(changed);
        return () => {
            this.listeners.delete(changed);
        };
    }
}
