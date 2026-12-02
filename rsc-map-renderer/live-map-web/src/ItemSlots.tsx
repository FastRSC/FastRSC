import {useEffect, useMemo, useState} from "react";
import {getItemDefsFull, type InventoryItem, type ItemDefFull} from "./api";

export {
    GAME_ICON,
    INVENTORY_SLOTS,
    InventoryGrid,
    type ItemFacts,
    ItemSlot,
    type PackCell,
    SLOT_ASPECT,
    type SlotDrag,
    SlotTips,
    StackCount,
    useItemAtlas,
} from "./ItemGrid";

const AMOUNTS = [1, 5, 10, 50] as const;

/** How many of a stack a click moves: a count, or all of it. */
export type SlotAmount = number | "all";

/** Every item's definition, once they have loaded. */
export function useItemDefsFull(): Record<string, ItemDefFull> | undefined {
    const [defs, setDefs] = useState<Record<string, ItemDefFull>>();
    useEffect(() => {
        let alive = true;
        void getItemDefsFull().then((d) => alive && setDefs(d));
        return () => {
            alive = false;
        };
    }, []);
    return defs;
}

/**
 * A stack of the pack: one per item and whether it is worn or noted, its count summed over the pack's slots of it.
 */
export interface CarriedStack {
    key: string;
    id: number;
    worn: boolean;
    noted: boolean;
    count: number;
}

export function useCarried(pack: readonly InventoryItem[]): CarriedStack[] {
    return useMemo(() => {
        const out = new Map<string, CarriedStack>();
        for (const it of pack) {
            const noted = it.noted ?? false;
            const key = `${it.id}:${it.equipped ? "w" : noted ? "n" : ""}`;
            const cell = out.get(key) ?? {key, id: it.id, worn: it.equipped, noted, count: 0};
            cell.count += it.amount;
            out.set(key, cell);
        }
        return [...out.values()];
    }, [pack]);
}

/** The amount a click moves, and the count of it {@link take} gives out of `held`. */
export function useSlotAmount(): {
    amount: SlotAmount;
    setAmount: (a: SlotAmount) => void;
    take: (held: number) => number;
} {
    const [amount, setAmount] = useState<SlotAmount>(1);
    return {amount, setAmount, take: (held) => (amount === "all" ? held : Math.min(amount, held))};
}

/** 1, 5, 10, 50, all, or a typed count. */
export function AmountPicker({amount, onChange}: {amount: SlotAmount; onChange: (a: SlotAmount) => void}) {
    const [typed, setTyped] = useState("");
    const own = typeof amount === "number" && !AMOUNTS.some((n) => n === amount);
    return (
        <>
            {AMOUNTS.map((n) => (
                <button key={n} type="button" className={amount === n ? "active" : ""} onClick={() => onChange(n)}>
                    {n}
                </button>
            ))}
            <button type="button" className={amount === "all" ? "active" : ""} onClick={() => onChange("all")}>
                all
            </button>
            <input
                className={"amount-x" + (own ? " active" : "")}
                inputMode="numeric"
                placeholder="x"
                value={typed}
                onChange={(e) => {
                    const text = e.target.value.replace(/\D/g, "");
                    setTyped(text);
                    const n = Number(text);
                    if (n > 0) onChange(n);
                }}
            />
        </>
    );
}
