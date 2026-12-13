import type {CharacterState, StaffEdit, StoredEquipped} from "../staff/api";

/** A stack of the inventory or the bank as the page shows it. */
export interface Held {
    item: number;
    amount: number;
    noted: boolean;
    worn: boolean;
}

/** What the page shows of a character that its edits change: its tile (`y` with its floor's 944s), its containers and the rest. */
export interface Shown {
    x: number;
    y: number;
    fatigue: number;
    inventory: Held[];
    bank: Held[];
    equipment: StoredEquipped[];
    skills: CharacterState["skills"];
    quests: CharacterState["quests"];
    cache: CharacterState["cache"];
}

/** An item as the draft reads it: whether it stacks, the equipment slot it goes in and the slots it blocks there. */
export interface ItemRule {
    stackable: boolean;
    slot: number | null;
    blocks: readonly number[];
}

/**
 * What the draft needs of the realm: its items, whether worn items go to an equipment tab, and its highest level
 * (`player_level_limit`).
 */
export interface Rules {
    item: (id: number) => ItemRule;
    equipmentTab: boolean;
    levelLimit: number;
}

/** `Player.MAX_FATIGUE`'s hundredth, what a per cent of fatigue is (Player.java:109). */
const FATIGUE_PERCENT = 1500;

const INT_MAX = 2 ** 31 - 1;

/**
 * Each level's first experience after level 1, whole: the client's `setExperienceArray`, and a quarter of the server's
 * `Skills.experienceArray`, whose steps are whole points.
 */
function steps(levelLimit: number): number[] {
    const out: number[] = [];
    let experience = 0;
    for (let i = 0; i < levelLimit; i++) {
        const factor = 1 + i;
        experience += Math.floor(300 * Math.pow(2, factor / 7) + factor);
        out.push(Math.floor((experience % 2 ** 32) / 4));
    }
    return out;
}

/** The level of `quarters` experience points: one more for each step reached, up to the limit. */
export function levelFor(quarters: number, levelLimit: number): number {
    const table = steps(levelLimit);
    let level = 1;
    for (let i = 0; i < levelLimit - 1 && quarters >= table[i] * 4; i++) level = i + 2;
    return level;
}

/** The experience a level starts at, whole: 0 for level 1. */
export function experienceAt(level: number, levelLimit: number): number {
    return level <= 1 ? 0 : steps(levelLimit)[level - 2];
}

/** `shown` as `edits` would leave it, each made on what the ones before it left. */
export function drafted(shown: Shown, edits: readonly StaffEdit[], rules: Rules): Shown {
    return edits.reduce((s, e) => applyEdit(s, e, rules), shown);
}

const clone = (s: Shown): Shown => ({
    ...s,
    inventory: s.inventory.map((h) => ({...h})),
    bank: s.bank.map((h) => ({...h})),
    equipment: s.equipment.map((e) => ({...e})),
    skills: s.skills.map((k) => ({...k})),
    quests: s.quests.map((q) => ({...q})),
    cache: s.cache.map((c) => ({...c})),
});

/**
 * `shown` as the edit would leave it, as the server makes it: a stack taken whole leaves its slot and the ones after it
 * move up; what stacks goes onto a stack of its own, what does not a slot each; the bank keeps no notes. An equip
 * swaps out what its slot and the slots it blocks hold, by the item's own slot (the server's rules also look at the
 * wearer's sex and what else it wears). An edit of a slot that does not hold what it names leaves `shown` as it is:
 * the server refuses it.
 */
export function applyEdit(shown: Shown, e: StaffEdit, rules: Rules): Shown {
    const s = clone(shown);
    switch (e.kind) {
        case "remove":
            if (holds(s, e.from, e.slot, e.item, e.noted, e.expected)) take(s, e.from, e.slot, e.amount);
            return s;
        case "spawn":
            if (e.to === "inventory") put(s.inventory, e.item, e.amount, e.noted, rules);
            else bankPut(s.bank, e.item, e.amount);
            return s;
        case "move":
            if (!holds(s, e.from, e.slot, e.item, e.noted, e.expected)) return s;
            take(s, e.from, e.slot, e.amount);
            if (e.to === "inventory") put(s.inventory, e.item, e.amount, false, rules);
            else bankPut(s.bank, e.item, e.amount);
            return s;
        case "drop":
            if (holds(s, "inventory", e.slot, e.item, e.noted, e.expected)) take(s, "inventory", e.slot, e.amount);
            return s;
        case "equip":
            if (holds(s, "inventory", e.slot, e.item, e.noted, e.expected)) equip(s, e.slot, e.item, rules);
            return s;
        case "unequip":
            if (!holds(s, e.from, e.slot, e.item, e.noted, e.expected)) return s;
            if (e.from === "inventory") {
                s.inventory[e.slot].worn = false;
            } else {
                const i = s.equipment.findIndex((w) => w.slot === e.slot);
                const [off] = s.equipment.splice(i, 1);
                put(s.inventory, off.item, off.amount, off.noted, rules);
            }
            return s;
        case "stat": {
            const k = s.skills.at(e.skill);
            if (!k) return s;
            const max = Math.min(Math.max(e.max, 1), rules.levelLimit);
            if (max !== k.max) {
                k.experience = experienceAt(max, rules.levelLimit);
                k.max = max;
                k.current = max;
            }
            k.current = e.current;
            return s;
        }
        case "xp": {
            const k = s.skills.at(e.skill);
            if (!k) return s;
            const moved = levelFor(e.xp * 4, rules.levelLimit) - k.max;
            k.experience = e.xp;
            k.max += moved;
            k.current += moved;
            return s;
        }
        case "location":
            s.x = e.x;
            s.y = e.y;
            return s;
        case "quest": {
            const q = s.quests.find((o) => o.id === e.quest);
            if (q) q.stage = e.stage;
            else s.quests.push({id: e.quest, stage: e.stage});
            return s;
        }
        case "cache":
            s.cache = s.cache.filter((c) => c.key !== e.key);
            if (e.type != null && e.value != null) s.cache.push({key: e.key, type: e.type, value: e.value});
            return s;
        case "fatigue":
            s.fatigue = e.percent * FATIGUE_PERCENT;
            return s;
        case "batch":
            return drafted(s, e.edits, rules);
    }
}

function holds(
    s: Shown,
    box: "inventory" | "bank" | "equipment",
    slot: number,
    item: number,
    noted: boolean,
    n: number,
) {
    const h = box === "equipment" ? s.equipment.find((w) => w.slot === slot) : s[box].at(slot);
    return h?.item === item && h.noted === noted && h.amount === n;
}

function take(s: Shown, box: "inventory" | "bank" | "equipment", slot: number, amount: number) {
    const list = box === "equipment" ? s.equipment : s[box];
    const i = box === "equipment" ? s.equipment.findIndex((w) => w.slot === slot) : slot;
    if (list[i].amount > amount) list[i].amount -= amount;
    else list.splice(i, 1);
}

/** `Inventory.add`: onto a stack of the item, the rest past the top of a stack on a new one; one a slot where it does not stack. */
function put(inv: Held[], item: number, amount: number, noted: boolean, rules: Rules) {
    if (!noted && !rules.item(item).stackable) {
        for (let k = 0; k < amount; k++) inv.push({item, amount: 1, noted, worn: false});
        return;
    }
    const h = inv.find((o) => o.item === item && o.noted === noted && o.amount !== INT_MAX);
    if (!h) {
        inv.push({item, amount, noted, worn: false});
        return;
    }
    const sum = h.amount + amount;
    h.amount = Math.min(sum, INT_MAX);
    if (sum > INT_MAX) inv.push({item, amount: sum - INT_MAX, noted, worn: false});
}

/** `Bank.add`: onto the first stack of the item, never noted; past the top of a stack, a new one. */
function bankPut(bank: Held[], item: number, amount: number) {
    const h = bank.find((o) => o.item === item && o.amount !== INT_MAX);
    if (!h) {
        bank.push({item, amount, noted: false, worn: false});
        return;
    }
    const sum = h.amount + amount;
    h.amount = Math.min(sum, INT_MAX);
    if (sum > INT_MAX) bank.push({item, amount: sum - INT_MAX, noted: false, worn: false});
}

/** Whether worn items in slots `a` and `b` cannot be worn together: one slot, or one blocks the other's. */
function clash(a: ItemRule, b: ItemRule) {
    if (a.slot == null || b.slot == null) return false;
    return a.slot === b.slot || a.blocks.includes(b.slot) || b.blocks.includes(a.slot);
}

function equip(s: Shown, slot: number, item: number, rules: Rules) {
    const on = rules.item(item);
    if (!rules.equipmentTab) {
        for (const h of s.inventory) if (h.worn && clash(on, rules.item(h.item))) h.worn = false;
        s.inventory[slot].worn = true;
        return;
    }
    const off = s.equipment.filter((w) => clash(on, rules.item(w.item)));
    s.equipment = s.equipment.filter((w) => !off.includes(w));
    // The last unnoted stack of the item is the one put on.
    let last = -1;
    s.inventory.forEach((h, i) => {
        if (h.item === item && !h.noted) last = i;
    });
    const [taken] = s.inventory.splice(last, 1);
    for (const w of off) put(s.inventory, w.item, w.amount, false, rules);
    s.equipment.push({slot: on.slot ?? 0, item, amount: taken.amount, noted: false});
}

/** The draft a batch's refusal names (`edit 2: …`), from 0; null where it names none. */
export function refusedDraft(line: string | null): number | null {
    const m = line == null ? null : /^edit (\d+): /.exec(line);
    return m ? Number(m[1]) - 1 : null;
}

/** A refusal's reason, without the number of the edit it names. */
export const refusalText = (line: string | null): string => (line ?? "").replace(/^edit \d+: /, "");
