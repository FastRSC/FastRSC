import {useCallback, useEffect, useState, useSyncExternalStore} from "react";

/** A held stack: the item's id, its amount and its bits ({@link HELD_NOTED}, {@link HELD_WIELDED}). */
export type HeldStack = [id: number, amount: number, bits: number];

export const HELD_NOTED = 1;
export const HELD_WIELDED = 2;

/** What a player holds: its inventory and its bank, in slot order; `gone` once it left, `none` when none will come. */
export interface Held {
    inv?: HeldStack[];
    bank?: HeldStack[];
    gone?: boolean;
    none?: boolean;
}

/**
 * Where a card reads one player's holdings from. `key` names the player, and a source for another key is another
 * player; `get` answers what is held now, null while nothing has come, and `subscribe` tells of every change. `expect`
 * says whether any are to come at all. `get` must answer the same object until a change is told, and a host hands a
 * card the same source on every render while it shows the same player.
 */
export interface HoldingsSource {
    key: string;
    expect: boolean;
    get(): Held | null;
    subscribe(changed: () => void): () => void;
}

/** How long a card holds its inventory and bank open for holdings that have not come. */
const WAIT_MS = 10_000;

const NOTHING = (): null => null;

/**
 * A card's holdings: what the player holds (null while none, gone, or none will come), and whether they are still to
 * come, which holds the inventory and bank open at their size until they come, the source says none will, or
 * {@link WAIT_MS} pass without them. Redraws only on the source's changes.
 */
export function useCardHoldings(source: HoldingsSource | null): {held: Held | null; awaiting: boolean} {
    const subscribe = useCallback((l: () => void) => (source ? source.subscribe(l) : () => undefined), [source]);
    const h = useSyncExternalStore(subscribe, source ? () => source.get() : NOTHING);
    const id = source?.key ?? null;
    const expect = source?.expect ?? false;
    const [gaveUp, setGaveUp] = useState<string | null>(null);
    const has = h != null;
    useEffect(() => {
        if (id == null || has || !expect) return;
        const t = setTimeout(() => setGaveUp(id), WAIT_MS);
        return () => clearTimeout(t);
    }, [id, has, expect]);
    return {
        held: h && !h.gone && !h.none ? h : null,
        awaiting: id != null && expect && !has && gaveUp !== id,
    };
}
