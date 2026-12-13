// The bot API, built in: what a bot sees of the game, as the RSC client knows it, and the commands it sends, as the
// client sends them, each one of the protocol's packets. A script is a module whose `onTick` runs on every game tick and
// returns the tick's action: the commands it returns are sent, in order. Nothing here is imported: `bot`, its commands
// (`bot.walk(x, y)`), `done`, `idle`, `list`, `WARNING`, the defs and the types are every script's. What is made of
// commands (chopping a tree, banking, buying) is @fastrsc/library's, which a script imports.
//
// The game's things are named by their defs: `ItemId.COINS`, `SceneryId.ROCK_IRON`, or looked up,
// `ItemDef.byName("Coins")`. Both realms' defs are here; one that exists only on Kimchi says so, and using it on Radium
// stops the bot, naming it: check `bot.realm` first.
//
// A lookup that finds nothing is undefined: `bot.nearestNpc(NpcId.BANKER)` is an `Npc | undefined`, read as
// `banker?.distance`, tested as `if (!banker)` or `banker == undefined`, defaulted as `banker ?? other`. A command takes
// the thing itself, so a script says what it does when there is none.

/// <reference path="./language.d.ts" />
/// <reference path="./kind.d.ts" />
/// <reference path="./defs/items.d.ts" />
/// <reference path="./defs/npcs.d.ts" />
/// <reference path="./defs/prayers.d.ts" />
/// <reference path="./defs/scenery.d.ts" />
/// <reference path="./defs/spells.d.ts" />
/// <reference path="./defs/walls.d.ts" />

/** An item as the game defines it, held or not. `C` is its commands. */
interface ItemDef<C extends string = string> {
    readonly [defKind]: "item";
    readonly id: number;
    readonly name: string;
    /** What `itemCommand` can do with it, as the game's menu shows it: "Eat", "Bury"; none when nothing. */
    readonly commands: readonly C[];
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

/** An NPC as the game defines it. `C` is its commands: "Pickpocket", Kimchi's "Trade". */
interface NpcDef<C extends string = string> {
    readonly [defKind]: "npc";
    readonly id: number;
    readonly name: string;
    readonly commands: readonly C[];
    readonly combatLevel: number;
    /** The most one of its hits takes. */
    readonly maxHit: number;
    readonly attack: number;
    readonly strength: number;
    readonly defense: number;
    readonly hits: number;
}

/** Scenery as the game defines it. `C` is its commands: "Chop", "Mine", a fishing spot's "Net" and "Bait". */
interface SceneryDef<C extends string = string> {
    readonly [defKind]: "scenery";
    readonly id: number;
    readonly name: string;
    readonly commands: readonly C[];
    /** The tiles it stands on, east and south from (x, y), unturned. */
    readonly width: number;
    readonly height: number;
    /** The level the first command needs to gather (a tree's Woodcut, a rock's Mining, a spot's Fishing); else NaN. */
    readonly level: number;
    /** What the first command gathers: a tree's logs, a rock's ore, a spot's fish; none when it gathers nothing. */
    readonly gives: readonly ItemDef[];
    /** The same, of the second command: a spot's bait fish, a stall's loot (its Thieving level). */
    readonly level2: number;
    readonly gives2: readonly ItemDef[];
}

/** A wall on a tile's edge, a door or a window, as the game defines it. `C` is its commands: a door's "Open". */
interface WallDef<C extends string = string> {
    readonly [defKind]: "wall";
    readonly id: number;
    readonly name: string;
    readonly commands: readonly C[];
}

interface PrayerDef {
    readonly [defKind]: "prayer";
    readonly id: number;
    readonly name: string;
    /** The Prayer level it needs. */
    readonly level: number;
}

interface SpellDef {
    readonly [defKind]: "spell";
    readonly id: number;
    readonly name: string;
    /** The Magic level it needs. */
    readonly level: number;
}

type Def = ItemDef | NpcDef | SceneryDef | WallDef | PrayerDef | SpellDef;

/** A def's commands. */
type CommandOf<D> = D extends {readonly commands: readonly (infer C)[]} ? C : never;

/** One def, or a list of them best first: the first one held or found is the one used. Go through one as `list(defs)`. */
type OneOrMany<D extends Def> = D | readonly D[];
type Items = OneOrMany<ItemDef>;
type NpcDefs = OneOrMany<NpcDef>;
type SceneryDefs = OneOrMany<SceneryDef>;
type WallDefs = OneOrMany<WallDef>;

/** One def as a list of one; a list as it is. */
declare function list<D extends Def>(defs: OneOrMany<D>): readonly D[];

/**
 * A kind's defs, by id or by name; undefined when no def has it. A name several defs share is refused, listing them:
 * name one by its constant. A def the realm the bot runs on does not have is still a def: what uses it stops the bot,
 * naming it.
 */
interface Defs<D, N extends string> {
    byId(id: number): D | undefined;
    byName(name: N): D;
    byName(name: string): D | undefined;
}
declare const ItemDef: Defs<ItemDef, ItemName>;
declare const NpcDef: Defs<NpcDef, NpcName>;
declare const SceneryDef: Defs<SceneryDef, SceneryName>;
declare const WallDef: Defs<WallDef, WallName>;
declare const PrayerDef: Defs<PrayerDef, PrayerName>;
declare const SpellDef: Defs<SpellDef, SpellName>;

/** The realms. */
type Realm = "radium" | "kimchi";

/** The combat styles, as the combat menu names them. */
type CombatStyle = "Controlled" | "Aggressive" | "Accurate" | "Defensive";

type Skill =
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
    | "Thieving"
    | KimchiSkill;

/** Kimchi only: on Radium, asking for its level stops the bot. */
type KimchiSkill = "Runecraft" | "Harvesting";

/**
 * A script's settings, as it exports them: `export const scriptConfig: ScriptConfig = {lab: {…}}`. Written out, not
 * worked out (numbers, texts, defs, lists and objects), and never read by its ticks.
 */
interface ScriptConfig {
    /** Where the lab, and `fastrsc run`, start the bot, and what it has there. */
    readonly lab?: LabStart;
}

/**
 * A bot's start in the lab: its tile, its levels, what it holds and has banked, its quests and its cache; and on each
 * realm what differs there, each field given in place of the shared one.
 */
interface LabStart extends LabFields {
    readonly start: {readonly x: number; readonly y: number};
    readonly radium?: LabFields;
    readonly kimchi?: LabFields;
}

interface LabFields {
    readonly start?: {readonly x: number; readonly y: number};
    /** Levels by skill, current and maximum alike; the rest at the game's start. */
    readonly stats?: {readonly [S in Skill]?: number};
    /** The pack, in order: a stack of what stacks, else `amount` slots of one each; in hand where `worn`. */
    readonly inventory?: readonly {readonly item: ItemDef; readonly amount: number; readonly worn?: boolean}[];
    /** The bank, in order: a stack each. */
    readonly bank?: readonly {readonly item: ItemDef; readonly amount: number}[];
    /** Quest stages by quest name, as the quest list names them: -1 is done. */
    readonly quests?: {readonly [quest: string]: number};
    /** The character's cache, by key: a whole number, a text or true or false. */
    readonly cache?: {readonly [key: string]: number | string | boolean};
}

/**
 * Something in view. One kept from an earlier tick may have left it since: its distance is then Infinity, its other
 * numbers NaN, and a command on it warns that it is gone. Look it up again to see.
 */
interface Seen {
    readonly x: number;
    readonly y: number;
    /** In tiles, the larger of the two axes. */
    readonly distance: number;
}

interface Scenery<D extends SceneryDef = SceneryDef> extends Seen {
    readonly def: D;
}

interface Wall<D extends WallDef = WallDef> extends Seen {
    readonly def: D;
}

interface Npc<D extends NpcDef = NpcDef> extends Seen {
    readonly def: D;
    readonly inCombat: boolean;
    /** While its health bar shows, in a fight; else NaN. */
    readonly hitsPercent: number;
    /**
     * It would see a thief on the tile: the game's own sight, which a tile something stands on (`bot.blocked`) stops,
     * a wall not. A stall's owner and its guards catch a thief they see.
     */
    sees(x: number, y: number): boolean;
    /**
     * What its shop asks for `item` at its usual stock, as the bot saw it last; NaN when it keeps no such shop, the shop
     * no such item, or the bot has not seen it.
     */
    shopPrice(item: ItemDef): number;
}

interface Player extends Seen {
    readonly name: string;
    readonly combatLevel: number;
}

interface GroundItem<D extends ItemDef = ItemDef> extends Seen {
    readonly def: D;
    readonly amount: number;
}

/** A slot of the inventory. */
/** An item the bot holds: in an inventory slot, or in the equipment tab of a world that has one. */
interface InventoryItem<D extends ItemDef = ItemDef> {
    readonly def: D;
    readonly amount: number;
    readonly worn: boolean;
}

/** One packet, made by a command. Nothing is sent until `onTick` returns it. */
interface Command {
    readonly command: string;
}

/**
 * What a function returns: a command; several, sent in order in the same tick (at most 4); or nothing to send, as
 * `done()` returns. Nothing is null, so `a() ?? b()` is a when it acts, else b.
 */
type Action = Command | readonly Action[] | null;

interface Bot {
    /**
     * The realm the bot runs on, the same all session. What a script can tell from what the bot sees, tell from that:
     * fatigue says whether it needs sleep, the inventory what it holds, the view what is there. Ask the realm only for
     * what nothing seen says, such as whether to pack a sleeping bag before fatigue shows. A def the realm does not have stops the bot where it is used: "Bonecrusher exists only on Kimchi;
     * check bot.realm first".
     */
    readonly realm: Realm;
    /** The game tick. */
    readonly now: number;
    /** A tick's length, in ms, by the world's rules: 640 on Radium, 430 on Kimchi. */
    readonly tickMs: number;
    /**
     * The ticks from the game's warning that the bot stands still too long ("Please move to a new area") to its logout,
     * unless it moves.
     */
    readonly idleTimeOut: number;
    /** A fight's ticks count towards that logout; where they do not, a fight holds it off. */
    readonly idleInFights: boolean;
    readonly x: number;
    readonly y: number;
    /** The skill's level now: drained, boosted, or Hits as hit. */
    level(skill: Skill): number;
    /** The skill's level from experience. */
    maxLevel(skill: Skill): number;
    readonly combatLevel: number;
    /** From 0 to 100: at 100 the game lets it gather nothing more. Asleep, the sleep screen's, falling. */
    readonly fatigue: number;
    /** The sleep screen is open: a bed or a sleeping bag's. `bot.answerSleep()` ends it, best once fatigue is 0. */
    readonly sleeping: boolean;
    /** In a fight: the game shows the fight. */
    readonly inCombat: boolean;
    /** The NPC the bot fights: the one on its tile in a fight; undefined out of one. */
    readonly opponent: Npc | undefined;
    /** The player the bot fights; undefined when it fights none. */
    readonly playerOpponent: Player | undefined;
    /** The opponent's swings at the bot this fight, misses too; 0 out of one. The game lets it walk away after 3. */
    readonly combatRounds: number;
    readonly combatStyle: CombatStyle;
    /** The prayer is on. */
    prayer(prayer: PrayerDef): boolean;
    /** The tick its tile last changed. */
    readonly movedAt: number;
    /** A walk the bot sent is not finished. */
    readonly walking: boolean;
    /** The client's map has a way from here to the tile, or next to it when something stands on it. */
    reachable(x: number, y: number): boolean;
    /** Something stands on the tile that nothing walks onto: a tree, a rock, a stall, water. */
    blocked(x: number, y: number): boolean;
    /** A batched action's progress bar shows: chopping, mining. A command sent meanwhile is ignored; a walk ends it. */
    readonly batching: boolean;
    readonly deaths: number;
    /**
     * The server messages that came since the last tick, in order, their colour codes left out: no player's line, global
     * chat's neither.
     */
    readonly messages: readonly string[];
    /**
     * The tick the latest of the last 200 server messages holding the text came on, matched whatever the case; NaN for
     * none. `bot.now - bot.heardAt(text) < 50`: it came in the last 50 ticks.
     */
    heardAt(text: string): number;

    /** The 30 slots' items, in order: on a world with an equipment tab, not what is worn. */
    readonly inventory: readonly InventoryItem[];
    readonly freeSlots: number;
    /**
     * What the bot wears: the inventory's worn items or, on a world with an equipment tab (Kimchi), the tab's, which
     * take no slot.
     */
    readonly worn: readonly InventoryItem[];
    /**
     * The first of `items` the bot holds: in the inventory, then the equipment tab where there is one. With `worn`, one
     * worn or not: `bot.item(ItemId.IRON_AXE, {worn: false})`, a carried one, the one to drop, use, sell or bank.
     * Undefined when it holds none.
     */
    item<D extends ItemDef>(items: OneOrMany<D>, options?: {worn?: boolean}): InventoryItem<D> | undefined;
    /** How many of `items` the bot holds, worn ones too; coins as their amount. */
    count(items: Items): number;
    /** Whether the bot wears one of `items`. */
    wearing(items: Items): boolean;

    readonly scenery: readonly Scenery[];
    readonly walls: readonly Wall[];
    readonly npcs: readonly Npc[];
    readonly players: readonly Player[];
    readonly groundItems: readonly GroundItem[];
    /**
     * Of `defs` in view, the one the bot walks the fewest steps to reach as a click on it walks: beside scenery, either
     * side of a wall, onto or beside an NPC, onto a ground item. Of those as near, the one it last acted on. With
     * `command`, one that has it; with `inCombat`, an NPC whose `inCombat` is that (the bot's own opponent is in one).
     * The options are written in place: `bot.nearestNpc(NpcId.GOBLIN_LVL7, {inCombat: false})`. Undefined when it can
     * get to none.
     */
    nearestScenery<D extends SceneryDef>(
        defs: OneOrMany<D>,
        options?: {command?: CommandOf<D>},
    ): Scenery<D> | undefined;
    nearestWall<D extends WallDef>(defs: OneOrMany<D>, options?: {command?: CommandOf<D>}): Wall<D> | undefined;
    nearestNpc<D extends NpcDef>(
        defs: OneOrMany<D>,
        options?: {command?: CommandOf<D>; inCombat?: boolean},
    ): Npc<D> | undefined;
    nearestGroundItem<D extends ItemDef>(items: OneOrMany<D>): GroundItem<D> | undefined;
    readonly nearestPlayer: Player | undefined;
    /** The scenery on the tile, of `defs` when given: from any tile it stands on. Undefined when none is in view there. */
    sceneryAt<D extends SceneryDef = SceneryDef>(x: number, y: number, defs?: OneOrMany<D>): Scenery<D> | undefined;
    /** The wall at the tile, along its north or west edge or across it, of `defs` when given; undefined when none is. */
    wallAt<D extends WallDef = WallDef>(x: number, y: number, defs?: OneOrMany<D>): Wall<D> | undefined;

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
    shopStock(item: ItemDef): number;
    /** What the open shop asks for `item`; NaN when it sells none or no shop is open. */
    shopPrice(item: ItemDef): number;

    // The commands. Each makes a packet the client sends when the tick returns it; one whose target is not there makes
    // none: it is null, and noted as a warning.

    /** Walks to the tile. */
    walk(x: number, y: number): Action;
    /**
     * A command of scenery, a wall or an NPC, walking there first: Chop, Mine, Open, Pickpocket; the first when none is
     * given.
     */
    interact<T extends Scenery | Wall | Npc>(target: T, command?: CommandOf<T["def"]>): Action;
    talkTo(npc: Npc): Action;
    attack(npc: Npc): Action;
    /** Picks the item up, walking there first. */
    take(item: GroundItem): Action;
    /** A command of the item, worn or not: Eat, Bury, Rub; the first when none is given. */
    itemCommand<T extends InventoryItem>(item: T, command?: CommandOf<T["def"]>): Action;
    equip(item: InventoryItem): Action;
    /** Takes the worn item off: into the inventory, from the equipment tab where there is one. */
    unequip(item: InventoryItem): Action;
    /** Drops the item, worn or not. */
    drop(item: InventoryItem): Action;
    /**
     * Puts the worn item straight into the open bank, everything worn when none is given: on a world with an equipment
     * tab.
     */
    depositWorn(item?: InventoryItem): Action;
    /** Wears the item straight from the open bank: on a world with an equipment tab. */
    equipFromBank(item: ItemDef): Action;
    /** Picks the option menu's choice: the `option`th, from 0, or the first that contains the text. */
    answer(option: number | string): Action;
    /** Answers the sleep screen with its word, as the bot reads it: the game wakes the bot. */
    answerSleep(): Action;
    /** Takes `amount` of the item out of the open bank. */
    withdraw(item: ItemDef, amount: number): Action;
    /** Puts `amount` of the item in the open bank. */
    deposit(item: ItemDef, amount: number): Action;
    closeBank(): Action;
    /** Buys one of the item from the open shop. */
    buy(item: ItemDef): Action;
    /** Sells one of the item to the open shop. */
    sell(item: ItemDef): Action;
    closeShop(): Action;
    logout(): Action;
    /**
     * Uses the item with another, or on what lies, stands or walks there, walking there first. A worn item in the
     * equipment tab is used on a wall only.
     */
    use(item: InventoryItem, on: InventoryItem | GroundItem | Scenery | Wall | Npc | Player): Action;
    /** Casts the spell: on the bot itself, or at an NPC, a player, an item held, an item lying or scenery. */
    cast(spell: SpellDef, on?: Npc | Player | InventoryItem | GroundItem | Scenery): Action;
    prayerOn(prayer: PrayerDef): Action;
    prayerOff(prayer: PrayerDef): Action;
    setCombatStyle(style: CombatStyle): Action;
    /** Stops the bot, showing `why`. */
    stop(why: string): Command;
}

declare const bot: Bot;

/** Sends nothing this tick, but is an action: `idle() ?? b()` is idle. */
declare function idle(): Command;

declare const doneType: unique symbol;
/** How `done` is noted: `WARNING`, the one value, for a step that could not be done. */
interface DoneType {
    readonly [doneType]: "warning";
}
/** `done(WARNING)`: the step could not be done. */
declare const WARNING: DoneType;

/** Nothing to do: the function is done, noted with `note` when given. */
declare function done(note?: string): null;
/**
 * Nothing can be done, a warning: noted with `why`, and with the condition that led here, as it read. Without `why`,
 * the condition alone.
 */
declare function done(type: DoneType, why?: string): null;
