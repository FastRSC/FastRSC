import type {HoldingsSource} from "@rsc-map-renderer/livemap";
import type {Holdings} from "./worldApi";

/**
 * What players hold as the service last sent it, by world and key, kept outside React's state: a details event redraws
 * only the card showing that player, never the page around it. It holds the two players the service keeps sending the
 * page, the one it inspects and the one it peeks at ({@link wantHoldings}); one let go of is forgotten, so no card is
 * shown an old record of a key another player may hold by then.
 */
const byId = new Map<string, Holdings>();
const listeners = new Map<string, Set<() => void>>();
const sources = new Map<string, HoldingsSource>();
const idOf = (world: number, key: number) => `${world}:${key}`;
const wanted: {world: number | null; inspected: number | null; peeked: number | null} = {
    world: null,
    inspected: null,
    peeked: null,
};

function changed(id: string): void {
    for (const l of listeners.get(id) ?? []) l();
}

function forget(id: string): void {
    sources.delete(id);
    if (byId.delete(id)) changed(id);
}

/** Forgets every player's and wants none: the page's world or connection changed, and the service starts over. */
export function resetHoldings(): void {
    wanted.inspected = null;
    wanted.peeked = null;
    for (const id of [...byId.keys()]) forget(id);
    sources.clear();
}

/**
 * Makes `key` (null for none) the player of `world` the page inspects or peeks at, forgetting the one it replaces;
 * true when it changed, for the page to tell the service.
 */
export function wantHoldings(world: number | null, role: "inspected" | "peeked", key: number | null): boolean {
    if (wanted.world !== world) {
        resetHoldings();
        wanted.world = world;
    }
    const was = wanted[role];
    if (was === key) return false;
    wanted[role] = key;
    if (world != null && was != null && was !== wanted.inspected && was !== wanted.peeked) forget(idOf(world, was));
    return true;
}

/** Keeps `h` as what its player holds now, when it is one the page wants. */
export function putHoldings(h: Holdings): void {
    if (h.world !== wanted.world || (h.key !== wanted.inspected && h.key !== wanted.peeked)) return;
    const id = idOf(h.world, h.key);
    byId.set(id, h);
    changed(id);
}

/** What the player at `key` of `world` holds as last sent; null for none yet. */
export function currentHoldings(world: number, key: number): Holdings | null {
    return byId.get(idOf(world, key)) ?? null;
}

/** Whose holdings a card shows: the player's world and key, and whether the service is to send them to this page. */
export interface HoldingsOf {
    world: number;
    key: number;
    expect: boolean;
}

/** The card's source of `of`'s holdings: one per player while the page wants it, made anew once it is let go of. */
export function holdingsSource(of: HoldingsOf | null): HoldingsSource | null {
    if (!of) return null;
    const id = idOf(of.world, of.key);
    const known = sources.get(id);
    if (known?.expect === of.expect) return known;
    const source: HoldingsSource = {
        key: id,
        expect: of.expect,
        get: () => currentHoldings(of.world, of.key),
        subscribe: (l) => {
            const set = listeners.get(id) ?? new Set();
            set.add(l);
            listeners.set(id, set);
            return () => {
                set.delete(l);
                if (set.size === 0) listeners.delete(id);
            };
        },
    };
    sources.set(id, source);
    return source;
}
