// The game's data, by id and by name, from upstream's defs (defs.ts, which make.ts writes).

import {COOKING_ROWS, GATHER, ITEM_ROWS, NPC_ROWS, PRAYER_ROWS, SCENERY_ROWS, SPELL_ROWS, WALL_ROWS} from "./defs.ts";

/** The skills, in the game's order: a skill's id is its index. */
export const SKILLS = [
    "Attack",
    "Defense",
    "Strength",
    "Hits",
    "Ranged",
    "Prayer",
    "Magic",
    "Cooking",
    "Woodcut",
    "Fletching",
    "Fishing",
    "Firemaking",
    "Crafting",
    "Smithing",
    "Mining",
    "Herblaw",
    "Agility",
    "Thieving",
] as const;

export interface ItemData {
    id: number;
    name: string;
    command: string;
    stackable: boolean;
    members: boolean;
    wearable: boolean;
    /** The base price, which shops and alchemy reckon from. */
    value: number;
    /** What wielding it needs, when it is wearable. */
    wieldLevel: number;
    wieldSkill: string;
    heals: number;
}

export interface NpcData {
    id: number;
    name: string;
    command1: string;
    command2: string;
    attack: number;
    strength: number;
    defense: number;
    hits: number;
    combatLevel: number;
    attackable: boolean;
    maxHit: number;
}

export interface Gathered {
    level: number;
    gives: string[];
}

export interface SceneryData {
    id: number;
    name: string;
    command1: string;
    command2: string;
    width: number;
    height: number;
    /** Nothing walks onto its tiles, and the game's sight stops at them. */
    blocks: boolean;
    description: string;
    /** What its first and second commands gather, if they do. */
    gathers: [Gathered | null, Gathered | null];
}

export interface SpellData {
    id: number;
    name: string;
    level: number;
    /** 0 a teleport, 2 at an NPC or player, 3 at an item, 5 at scenery, 6 on oneself. */
    type: number;
    runes: {item: string; n: number}[];
    members: boolean;
}

const SKILL_OF = (id: number) => SKILLS.at(id) ?? "";

/** One record per id, made the first time it is asked for: a bot's view (game/facts.ts) asks per thing in view per tick. */
function once<T>(make: (id: number) => T): (id: number) => T {
    const made = new Map<number, T>();
    return (id) => {
        let v = made.get(id);
        if (v === undefined) {
            v = make(id);
            made.set(id, v);
        }
        return v;
    };
}

const itemOf = once((id: number): ItemData => {
    const [name, command, stackable, members, wearable, value, wieldLevel, wieldSkill, heals] = ITEM_ROWS[id];
    return {
        id,
        name,
        command,
        stackable,
        members,
        wearable,
        value,
        wieldLevel: wearable ? wieldLevel : NaN,
        wieldSkill: wearable ? SKILL_OF(wieldSkill) : "",
        heals,
    };
});

const firstIds = (names: readonly string[]) => {
    const m = new Map<string, number>();
    names.forEach((n, i) => {
        if (!m.has(n)) m.set(n, i);
    });
    return m;
};

const ITEM_IDS = firstIds(ITEM_ROWS.map((r) => r[0]));
const SPELL_IDS = firstIds(SPELL_ROWS.map((r) => r[0]));
const PRAYER_IDS = firstIds(PRAYER_ROWS.map((r) => r[0]));

export const item = (id: number): ItemData => itemOf(id);

/** An item by its name; a name that several items share is the first of them's. */
export function itemNamed(name: string): ItemData | null {
    const id = ITEM_IDS.get(name);
    return id === undefined ? null : itemOf(id);
}

/** An item's id by its name, which must be one. */
export function itemId(name: string): number {
    const id = ITEM_IDS.get(name);
    if (id === undefined) throw new Error(`no item ${name}`);
    return id;
}

/**
 * An NPC's max hit is its melee's: the strength roll 64 per level, without a weapon or a style bonus, rounded as the
 * damage roll rounds it (CombatFormula.java:34, :229).
 */
export const npc = once((id: number): NpcData => {
    const [name, command1, command2, attack, strength, defense, hits, combatLevel, attackable] = NPC_ROWS[id];
    const roll = strength * 64;
    const maxHit = roll <= 0 ? 0 : Math.floor((roll - 1 + 320) / 640);
    return {id, name, command1, command2, attack, strength, defense, hits, combatLevel, attackable, maxHit};
});

export const scenery = once((id: number): SceneryData => {
    const [name, command1, command2, width, height, type, description] = SCENERY_ROWS[id];
    const g = Object.hasOwn(GATHER, id) ? GATHER[id] : [];
    const gathered = (i: number): Gathered | null => {
        const x = g.at(i);
        return x ? {level: x[0], gives: x[1].map((n) => ITEM_ROWS[n][0])} : null;
    };
    const gathers: SceneryData["gathers"] = [gathered(0), gathered(1)];
    return {id, name, command1, command2, width, height, blocks: type === 1, description, gathers};
});

export const wall = once(
    (id: number): {id: number; name: string; command1: string; command2: string; description: string} => {
        const [name, command1, command2, description] = WALL_ROWS[id];
        return {id, name, command1, command2, description};
    },
);

/** What cooking the raw item makes: cooked, burnt, the level; null when it does not cook. */
export function cooking(raw: string): {cooked: string; burnt: string; level: number} | null {
    const id = ITEM_IDS.get(raw);
    const row = COOKING_ROWS.find((r) => r[0] === id && r[1] !== r[0]);
    return row ? {cooked: ITEM_ROWS[row[1]][0], burnt: ITEM_ROWS[row[2]][0], level: row[3]} : null;
}

export function spellNamed(name: string): SpellData | null {
    const id = SPELL_IDS.get(name);
    if (id === undefined) return null;
    const [, level, type, runes, members] = SPELL_ROWS[id];
    return {id, name, level, type, runes: runes.map(([r, n]) => ({item: ITEM_ROWS[r][0], n})), members};
}

export function prayerNamed(name: string): {id: number; name: string; level: number} | null {
    const id = PRAYER_IDS.get(name);
    return id === undefined ? null : {id, name, level: PRAYER_ROWS[id][1]};
}
