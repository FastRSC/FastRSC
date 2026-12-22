// The game's data, by id and by name, as each realm's conf loads it (defs.ts, which make.ts writes). A def a realm does
// not have is still data: what names it is told so (`has`).

import type {DefKind, Realm} from "../lang/api.ts";
import {
    COOKING_ROWS,
    GATHER,
    ITEM_ROWS,
    KIMCHI_ITEM_ROWS,
    KIMCHI_NPC_ROWS,
    KIMCHI_SCENERY_ROWS,
    KIMCHI_WALL_ROWS,
    NPC_ROWS,
    PRAYER_ROWS,
    QUEST_ROWS,
    SCENERY_ROWS,
    SPELL_ROWS,
    STOCK,
    WALL_ROWS,
} from "./defs.ts";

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

/** Kimchi's skills past the stock ones, in the game's order after them. */
export const KIMCHI_SKILLS = ["Runecraft", "Harvesting"] as const;

/** The defs past the stock ones, from these ids on, are Kimchi's alone. */
const STOCK_OF: Record<DefKind, number> = {
    item: STOCK.items,
    npc: STOCK.npcs,
    scenery: STOCK.scenery,
    wall: STOCK.walls,
    prayer: PRAYER_ROWS.length,
    spell: SPELL_ROWS.length,
};

/** How many defs of the kind there are, Kimchi's own among them. */
export function defCount(kind: DefKind): number {
    switch (kind) {
        case "item":
            return ITEM_ROWS.length;
        case "npc":
            return NPC_ROWS.length;
        case "scenery":
            return SCENERY_ROWS.length;
        case "wall":
            return WALL_ROWS.length;
        case "prayer":
            return PRAYER_ROWS.length;
        case "spell":
            return SPELL_ROWS.length;
    }
}

/** The realm has the def: every realm the stock ones, Kimchi its own too. */
export const has = (realm: Realm, kind: DefKind, id: number) =>
    id >= 0 && id < defCount(kind) && (realm === "kimchi" || id < STOCK_OF[kind]);

export interface ItemData {
    id: number;
    name: string;
    /** What its menu offers, in order: "Eat", "Bury". */
    commands: readonly string[];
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
    /** Its first and second commands, as many as it has. */
    commands: readonly string[];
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
    /** The items, by id. */
    gives: number[];
}

export interface SceneryData {
    id: number;
    name: string;
    commands: readonly string[];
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

/**
 * One record per realm and id, made the first time it is asked for: a page asks per thing it shows
 * per tick.
 */
function once<T>(make: (id: number, realm: Realm) => T): (id: number, realm?: Realm) => T {
    const made = {radium: new Map<number, T>(), kimchi: new Map<number, T>()};
    return (id, realm = "radium") => {
        let v = made[realm].get(id);
        if (v === undefined) {
            v = make(id, realm);
            made[realm].set(id, v);
        }
        return v;
    };
}

/** A realm's row of a def: Kimchi's where its conf changes it. */
function rowOf<R>(rows: readonly R[], kimchi: readonly (readonly [number, R])[]): (id: number, realm: Realm) => R {
    const changed = new Map(kimchi);
    return (id, realm) => (realm === "kimchi" ? (changed.get(id) ?? rows[id]) : rows[id]);
}
const itemRow = rowOf(ITEM_ROWS, KIMCHI_ITEM_ROWS);
const npcRow = rowOf(NPC_ROWS, KIMCHI_NPC_ROWS);
const sceneryRow = rowOf(SCENERY_ROWS, KIMCHI_SCENERY_ROWS);
const wallRow = rowOf(WALL_ROWS, KIMCHI_WALL_ROWS);

/** A def's two command slots, as the commands it has. */
const slots = (a: string, b: string) => [a, b].filter((c) => c.trim() !== "");

const itemOf = once((id: number, realm: Realm): ItemData => {
    const [name, commands, stackable, members, wearable, value, wieldLevel, wieldSkill, heals] = itemRow(id, realm);
    return {
        id,
        name,
        commands,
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

export const item = (id: number, realm: Realm = "radium"): ItemData => itemOf(id, realm);

/** An item by its name; a name that several items share is the first of them's. */
export function itemNamed(name: string): ItemData | null {
    const id = ITEM_IDS.get(name);
    return id === undefined ? null : itemOf(id);
}

/** The ids of the defs of the kind named `name`, of either realm, in id order. */
export function named(kind: DefKind, name: string): number[] {
    const ids = (NAMED[kind] ??= byName(NAMES[kind]())).get(name);
    return ids === undefined ? [] : [...ids];
}

/** Each name's ids, in id order: made once a kind. */
function byName(names: readonly string[]): Map<string, number[]> {
    const m = new Map<string, number[]>();
    names.forEach((n, id) => {
        const ids = m.get(n);
        if (ids === undefined) m.set(n, [id]);
        else ids.push(id);
    });
    return m;
}

const NAMED: Partial<Record<DefKind, Map<string, number[]>>> = {};

/** Each kind's names, by id. */
const NAMES: Record<DefKind, () => readonly string[]> = {
    item: () => ITEM_ROWS.map((r) => r[0]),
    npc: () => NPC_ROWS.map((r) => r[0]),
    scenery: () => SCENERY_ROWS.map((r) => r[0]),
    wall: () => WALL_ROWS.map((r) => r[0]),
    prayer: () => PRAYER_ROWS.map((r) => r[0]),
    spell: () => SPELL_ROWS.map((r) => r[0]),
};

/** A def's name. */
export function defName(kind: DefKind, id: number): string {
    switch (kind) {
        case "item":
            return ITEM_ROWS[id][0];
        case "npc":
            return NPC_ROWS[id][0];
        case "scenery":
            return SCENERY_ROWS[id][0];
        case "wall":
            return WALL_ROWS[id][0];
        case "prayer":
            return PRAYER_ROWS[id][0];
        case "spell":
            return SPELL_ROWS[id][0];
    }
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
export const npc = once((id: number, realm: Realm): NpcData => {
    const [name, command1, command2, attack, strength, defense, hits, combatLevel, attackable] = npcRow(id, realm);
    const roll = strength * 64;
    const maxHit = roll <= 0 ? 0 : Math.floor((roll - 1 + 320) / 640);
    const commands = slots(command1, command2);
    return {id, name, commands, command1, command2, attack, strength, defense, hits, combatLevel, attackable, maxHit};
});

export const scenery = once((id: number, realm: Realm): SceneryData => {
    const [name, command1, command2, width, height, type, description] = sceneryRow(id, realm);
    const g = Object.hasOwn(GATHER, id) ? GATHER[id] : [];
    const gathered = (i: number): Gathered | null => {
        const x = g.at(i);
        return x ? {level: x[0], gives: [...x[1]]} : null;
    };
    const gathers: SceneryData["gathers"] = [gathered(0), gathered(1)];
    const commands = slots(command1, command2);
    return {id, name, commands, command1, command2, width, height, blocks: type === 1, description, gathers};
});

export interface WallData {
    id: number;
    name: string;
    commands: readonly string[];
    command1: string;
    command2: string;
    description: string;
}

export const wall = once((id: number, realm: Realm): WallData => {
    const [name, command1, command2, description] = wallRow(id, realm);
    return {id, name, commands: slots(command1, command2), command1, command2, description};
});

/** What cooking the raw item makes: cooked, burnt, the level; null when it does not cook. */
export function cooking(raw: string): {cooked: string; burnt: string; level: number} | null {
    const id = ITEM_IDS.get(raw);
    const row = COOKING_ROWS.find((r) => r[0] === id && r[1] !== r[0]);
    return row ? {cooked: ITEM_ROWS[row[1]][0], burnt: ITEM_ROWS[row[2]][0], level: row[3]} : null;
}

export function spell(id: number): SpellData {
    const [name, level, type, runes, members] = SPELL_ROWS[id];
    return {id, name, level, type, runes: runes.map(([r, n]) => ({item: ITEM_ROWS[r][0], n})), members};
}

export function spellNamed(name: string): SpellData | null {
    const id = SPELL_IDS.get(name);
    return id === undefined ? null : spell(id);
}

/** Each prayer's Prayer level, by id. */
export const PRAYER_LEVELS = PRAYER_ROWS.map((r) => r[1]);

export function prayerNamed(name: string): {id: number; name: string; level: number} | null {
    const id = PRAYER_IDS.get(name);
    return id === undefined ? null : {id, name, level: PRAYER_ROWS[id][1]};
}

/** A quest of the quest list: its id and name, and whether it is Kimchi's alone (a custom quest). */
export interface QuestData {
    id: number;
    name: string;
    kimchiOnly: boolean;
}

/** Every quest, in the quest list's order, Kimchi's own among them. */
export const QUESTS: readonly QuestData[] = QUEST_ROWS.map(([id, name, , kimchiOnly]) => ({id, name, kimchiOnly}));
