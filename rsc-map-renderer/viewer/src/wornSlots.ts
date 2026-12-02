/** The equipment slots a worn item sits in, in the custom client's order. */
export const WORN_SLOTS = [
    "head",
    "cape",
    "amulet",
    "weapon",
    "body",
    "shield",
    "legs",
    "gloves",
    "boots",
    "ring",
    "ammo",
] as const;

export type WornSlot = (typeof WORN_SLOTS)[number];

export interface WornItem {
    slot: WornSlot;
    id: number;
    amount: number;
}

/** A worn-items token (`slot:id:amount` by commas) as items; empty for null or anything malformed. */
export function wornSlots(token: string | null | undefined): WornItem[] {
    if (!token) return [];
    const out: WornItem[] = [];
    for (const e of token.split(",")) {
        const [s, id, amount] = e.split(":").map(Number);
        const slot = WORN_SLOTS[s] as WornSlot | undefined;
        if (slot && Number.isInteger(id) && id >= 0) out.push({slot, id, amount: Number.isFinite(amount) ? amount : 1});
    }
    return out;
}
