// @fastrsc/bot: what a bot sees of the game, as the RSC client knows it, and the commands it sends, as the client sends
// them: each command is one of the protocol's packets. A script is a module whose `onTick` runs on every game tick and
// returns the tick's action: the commands it returns are sent, in order. What is made of commands (chopping a tree,
// banking, buying) is @fastrsc/library's.

import type {ItemName, NpcName, PrayerName, SceneryName, SpellName, WallName} from "./names";

export type {ItemName, NpcName, PrayerName, SceneryName, SpellName, WallName};

/**
 * One item's name, or a list of them best first: the first one held or found is the one used. Go through one or many
 * as `list(items)`.
 */
export type Items = ItemName | readonly ItemName[];
export type NpcNames = NpcName | readonly NpcName[];
export type SceneryNames = SceneryName | readonly SceneryName[];
export type WallNames = WallName | readonly WallName[];

/** One name as a list of one; a list as it is. */
export declare function list<T extends string>(names: T | readonly T[]): readonly T[];

/** The combat styles, as the combat menu names them. */
export type CombatStyle = "Controlled" | "Aggressive" | "Accurate" | "Defensive";

export type Skill =
    | "Attack"
    | "Defense"
    | "Strength"
    | "Hits"
    | "Ranged"
    | "Prayer"
    | "Magic"
    | "Cooking"
    | "Woodcut"
    | "Fletching"
    | "Fishing"
    | "Firemaking"
    | "Crafting"
    | "Smithing"
    | "Mining"
    | "Herblaw"
    | "Agility"
    | "Thieving";

/** Something in view. One not found does not exist: its distance is Infinity and its numbers NaN. */
export interface Seen {
    readonly exists: boolean;
    readonly x: number;
    readonly y: number;
    /** In tiles, the larger of the two axes. */
    readonly distance: number;
}

export interface Scenery extends Seen {
    readonly name: SceneryName;
    /** The commands `interact` and `interact2` send, as the game's menu shows them: "Chop", "Examine". */
    readonly command1: string;
    readonly command2: string;
    /** The tiles it stands on, east and south from (x, y). */
    readonly width: number;
    readonly height: number;
    /** The level the first command needs to gather (a tree's Woodcut, a rock's Mining, a spot's Fishing); else NaN. */
    readonly level: number;
    /** What the first command gathers: a tree's logs, a rock's ore, a spot's fish; none when it gathers nothing. */
    readonly gives: readonly ItemName[];
    /** The same, of the second command: a spot's bait fish, a stall's loot (its Thieving level). */
    readonly level2: number;
    readonly gives2: readonly ItemName[];
}

/** A wall on a tile's edge, a door or a window. */
export interface Wall extends Seen {
    readonly name: WallName;
    /** The commands `interact` and `interact2` send: a door's "Open", a doorframe's "Close". */
    readonly command1: string;
    readonly command2: string;
}

export interface Npc extends Seen {
    readonly name: NpcName;
    /** The commands `interact` and `interact2` send, as the game's menu shows them: "Pickpocket"; "" when none. */
    readonly command1: string;
    readonly command2: string;
    readonly inCombat: boolean;
    /** While its health bar shows, in a fight; else NaN. */
    readonly hitsPercent: number;
    readonly combatLevel: number;
    /** The most one of its hits takes. */
    readonly maxHit: number;
    readonly attack: number;
    readonly strength: number;
    readonly defense: number;
    readonly hits: number;
    /**
     * It would see a thief on the tile: the game's own sight, which a tile something stands on (`bot.blocked`) stops,
     * a wall not. A stall's owner and its guards catch a thief they see.
     */
    sees(x: number, y: number): boolean;
    /**
     * What its shop asks for `item` at its usual stock, as the bot saw it last; NaN when it keeps no such shop, the shop
     * no such item, or the bot has not seen it.
     */
    shopPrice(item: ItemName): number;
}

export interface Player extends Seen {
    readonly name: string;
    readonly combatLevel: number;
}

/** What the game knows of an item, held or not. */
export interface ItemInfo {
    readonly name: ItemName;
    /** What `itemCommand` does with it, as the game's menu shows it: "Eat", "Bury"; "" when nothing. */
    readonly command: string;
    /** Any number of it takes one slot. */
    readonly stackable: boolean;
    readonly members: boolean;
    /** Its base price: shops and alchemy reckon from it. */
    readonly value: number;
    /** What eating it heals; 0 when it is no food. */
    readonly heals: number;
    readonly wearable: boolean;
    /** The level of `wieldSkill` wielding it needs; NaN and "" when it is not wearable. */
    readonly wieldLevel: number;
    readonly wieldSkill: Skill | "";
}

export interface GroundItem extends Seen, ItemInfo {
    readonly amount: number;
}

/** A slot of the inventory. */
export interface InventoryItem extends ItemInfo {
    readonly exists: boolean;
    readonly amount: number;
    readonly worn: boolean;
}

/** One packet, made by a command. Nothing is sent until `onTick` returns it. */
export interface Command {
    readonly command: string;
}

/**
 * What a function returns: a command; several, sent in order in the same tick (at most 4); or nothing to send, as
 * `done()` returns. Nothing is null, so `a() ?? b()` is a when it acts, else b.
 */
export type Action = Command | readonly Action[] | null;

export interface Bot {
    /** The game tick, 0.64 s each. */
    readonly now: number;
    readonly x: number;
    readonly y: number;
    /** The skill's level now: drained, boosted, or Hits as hit. */
    level(skill: Skill): number;
    /** The skill's level from experience. */
    maxLevel(skill: Skill): number;
    readonly combatLevel: number;
    readonly fatigue: number;
    /** In a fight: the game shows the fight. */
    readonly inCombat: boolean;
    /** The NPC the bot fights: the one on its tile in a fight. */
    readonly opponent: Npc;
    /** The player the bot fights. */
    readonly playerOpponent: Player;
    /** The opponent's swings at the bot this fight, misses too; 0 out of one. The game lets it walk away after 3. */
    readonly combatRounds: number;
    readonly combatStyle: CombatStyle;
    /** The prayer is on. */
    prayer(prayer: PrayerName): boolean;
    /** The ticks out of a fight since it last moved: the game warns at 500 and logs it out 100 later. */
    readonly stillTicks: number;
    /** A walk the bot sent is not finished. */
    readonly walking: boolean;
    /** The client's map has a way from here to the tile, or next to it when something stands on it. */
    reachable(x: number, y: number): boolean;
    /** Something stands on the tile that nothing walks onto: a tree, a rock, a stall, water. */
    blocked(x: number, y: number): boolean;
    /** A batched action's progress bar shows: chopping, mining. A command sent meanwhile is ignored; a walk ends it. */
    readonly batching: boolean;
    readonly deaths: number;
    /** The latest server message, and the tick it came on. */
    readonly lastMessage: string;
    readonly lastMessageAt: number;
    /** The server messages that came since the last tick, in order. */
    readonly messages: readonly string[];

    /** The 30 slots' items, in order. */
    readonly inventory: readonly InventoryItem[];
    readonly freeSlots: number;
    /** The first of `items` in the inventory, worn or not. */
    item(items: Items): InventoryItem;
    /** How many of `items` the inventory holds, worn or not; coins as their amount. */
    count(items: Items): number;
    wearing(items: Items): boolean;
    /** What the game knows of the item. */
    itemInfo(item: ItemName): ItemInfo;

    readonly scenery: readonly Scenery[];
    readonly walls: readonly Wall[];
    readonly npcs: readonly Npc[];
    readonly players: readonly Player[];
    readonly groundItems: readonly GroundItem[];
    nearestScenery(names: SceneryNames): Scenery;
    nearestWall(names: WallNames): Wall;
    nearestNpc(names: NpcNames): Npc;
    nearestGroundItem(items: Items): GroundItem;
    readonly nearestPlayer: Player;

    /** The option menu's choices; none when no menu is open. */
    readonly menu: readonly string[];
    readonly bankOpen: boolean;
    /**
     * How many of `items` the bank holds, as it showed when it was last open, in this session or one before; NaN when
     * it never was.
     */
    banked(items: Items): number;
    readonly shopOpen: boolean;
    /** The open shop's stock of `item`; 0 when it has none or no shop is open. */
    shopStock(item: ItemName): number;
    /** What the open shop asks for `item`; NaN when it sells none or no shop is open. */
    shopPrice(item: ItemName): number;
}

export declare const bot: Bot;

// The commands. Each makes a packet the client sends when the tick returns it; one whose target is not there makes
// none: it is null, and noted as a warning.

/** Walks to the tile. */
export declare function walk(x: number, y: number): Action;
/** The first command of scenery, a wall or an NPC, walking there first: Chop, Mine, Open, Pickpocket. */
export declare function interact(target: Scenery | Wall | Npc): Action;
/** The second command: Examine, Prospect, a spot's Bait, a stall's steal from, a doorframe's Close. */
export declare function interact2(target: Scenery | Wall | Npc): Action;
export declare function talkTo(npc: Npc): Action;
export declare function attack(npc: Npc): Action;
/** Picks the item up, walking there first. */
export declare function take(item: GroundItem): Action;
/** The item's command: Eat, Bury. */
export declare function itemCommand(item: InventoryItem): Action;
export declare function equip(item: InventoryItem): Action;
export declare function unequip(item: InventoryItem): Action;
export declare function drop(item: InventoryItem): Action;
/** Picks the option menu's choice `option`, from 0. */
export declare function answer(option: number): Action;
/** Takes `amount` of the item out of the open bank. */
export declare function withdraw(item: ItemName, amount: number): Action;
/** Puts `amount` of the item in the open bank. */
export declare function deposit(item: ItemName, amount: number): Action;
export declare function closeBank(): Action;
/** Buys one of the item from the open shop. */
export declare function buy(item: ItemName): Action;
/** Sells one of the item to the open shop. */
export declare function sell(item: ItemName): Action;
export declare function closeShop(): Action;
export declare function logout(): Action;
/** Uses the item with another, or on what lies, stands or walks there, walking there first. */
export declare function use(
    item: InventoryItem,
    on: InventoryItem | GroundItem | Scenery | Wall | Npc | Player,
): Action;
/** Casts the spell: on the bot itself, or at an NPC, a player, an item held, an item lying or scenery. */
export declare function cast(spell: SpellName, on?: Npc | Player | InventoryItem | GroundItem | Scenery): Action;
export declare function prayerOn(prayer: PrayerName): Action;
export declare function prayerOff(prayer: PrayerName): Action;
export declare function setCombatStyle(style: CombatStyle): Action;
/** Sends nothing this tick, but is an action: `idle() ?? b()` is idle. */
export declare function idle(): Command;
/** Stops the bot, showing `why`. */
export declare function stop(why: string): Command;

declare const doneType: unique symbol;
/** How `done` is noted: `WARNING`, the one value, for a step that could not be done. */
export interface DoneType {
    readonly [doneType]: "warning";
}
/** `done(WARNING)`: the step could not be done. */
export declare const WARNING: DoneType;

/** Nothing to do: the function is done, noted with `note` when given. */
export declare function done(note?: string): null;
/**
 * Nothing can be done, a warning: noted with `why`, and with the condition that led here, as it read. Without `why`,
 * the condition alone.
 */
export declare function done(type: DoneType, why?: string): null;
