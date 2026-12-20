// A realm's items as its bake describes them, for the item grids and the paper doll the pages share
// (@livemap/ItemGrid, @livemap/EquipmentDoll).
import {useEffect, useState} from "react";
import type {ItemFacts} from "@rsc-map-renderer/livemap/ItemGrid.tsx";
import {WORN_SLOTS, type WornItem, type WornSlot} from "@rsc-map-renderer/world3d/wornSlots.ts";

const defsCache = new Map<string, Promise<ItemFacts>>();

/** The realm's items as its bake describes them (`/api/items/defs-full`), asked once a realm. */
function factsOf(root: string): Promise<ItemFacts> {
    let p = defsCache.get(root);
    if (!p) {
        p = fetch(`${root}/api/items/defs-full`).then((r) => (r.ok ? (r.json() as Promise<ItemFacts>) : {}));
        defsCache.set(root, p);
        p.catch(() => defsCache.delete(root));
    }
    return p;
}

export function useItemFacts(root: string | null): ItemFacts | undefined {
    const [facts, setFacts] = useState<{root: string; facts: ItemFacts} | null>(null);
    useEffect(() => {
        if (root == null) return;
        let alive = true;
        factsOf(root).then(
            (f) => alive && setFacts({root, facts: f}),
            () => alive && setFacts({root, facts: {}}),
        );
        return () => {
            alive = false;
        };
    }, [root]);
    return facts?.root === root ? facts.facts : undefined;
}

const SLOTS: ReadonlySet<string> = new Set(WORN_SLOTS);

/** What a character wears, by the doll's slot its item names. */
export function wornItems(worn: readonly {id: number; amount: number}[], facts: ItemFacts | undefined): WornItem[] {
    const out: WornItem[] = [];
    for (const w of worn) {
        const slot = facts?.[String(w.id)]?.slot;
        if (slot && SLOTS.has(slot)) out.push({slot: slot as WornSlot, id: w.id, amount: w.amount});
    }
    return out;
}
