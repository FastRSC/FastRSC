// The bot API, built in: what a bot sees of the game, as the RSC client knows
// it, and the commands it sends, as the client sends them, each one of the
// protocol's packets. A script is a module whose `onTick` runs on every game
// tick and returns the tick's action: the commands it returns are sent, in
// order. Nothing here is imported: `bot`, its commands (`bot.walk(x, y)`),
// `done`, `idle`, `list`, `WARNING`, the defs and the types are every script's.
// What is made of commands (chopping a tree, banking, buying) is
// @fastrsc/library's, which a script imports.
//
// The game's things are named by their defs: `ItemId.COINS`,
// `SceneryId.ROCK_IRON`, or looked up, `ItemDef.byName("Coins")`. This is what
// Radium has, which Kimchi has too; what Kimchi alone has, kimchi.d.ts adds,
// and naming it in code that can run on Radium is an error: check `bot.realm`
// first, or declare the script Kimchi's, `scriptConfig.realms`.
//
// A lookup that finds nothing is undefined: `bot.nearestNpc(NpcId.BANKER)` is
// an `Npc | undefined`, read as `banker?.distance`, tested as `if (!banker)` or
// `banker == undefined`, defaulted as `banker ?? other`. A command takes the
// thing itself, so a script says what it does when there is none.

/// <reference path="./language.d.ts" />
/// <reference path="./config.d.ts" />
/// <reference path="./defs/items.d.ts" />
/// <reference path="./defs/npcs.d.ts" />
/// <reference path="./defs/prayers.d.ts" />
/// <reference path="./defs/quests.d.ts" />
/// <reference path="./defs/scenery.d.ts" />
/// <reference path="./defs/spells.d.ts" />
/// <reference path="./defs/walls.d.ts" />
/// <reference path="./kimchi.d.ts" />

// What tells a def's kind where the fields of two kinds are alike, a wall's and
// an item's: a brand on each def's type, no script's to name.
declare const defKind: unique symbol;

/** An item as the game defines it, held or not. `C` is its commands. */
interface ItemDef<C extends string = string> {
    readonly [defKind]: "item";
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly id: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly name: string;
    /**
     * What `itemCommand` can do with it, as the game's menu shows it: "Eat",
     * "Bury"; none when nothing.
     * @cost 252 CPU, +126 CPU per item answered
     */
    readonly commands: readonly C[];
    /**
     * Any number of it takes one slot.
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly stackable: boolean;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly members: boolean;
    /**
     * Its base price: shops and alchemy reckon from it.
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly value: number;
    /**
     * What eating it heals; 0 when it is no food.
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly heals: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly wearable: boolean;
    /**
     * The level of `wieldSkill` wielding it needs; NaN and "" when it is not
     * wearable.
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly wieldLevel: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly wieldSkill: Skill | "";
    /** @cost 84 CPU */
    readonly kind: "itemDef";
}

/**
 * An NPC as the game defines it. `C` is its commands: "Pickpocket", Kimchi's
 * "Trade".
 */
interface NpcDef<C extends string = string> {
    readonly [defKind]: "npc";
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly id: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly name: string;
    /** @cost 252 CPU, +126 CPU per item answered */
    readonly commands: readonly C[];
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly combatLevel: number;
    /**
     * The most one of its hits takes.
     * @cost 252 CPU
     */
    readonly maxHit: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly attack: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly strength: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly defense: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly hits: number;
    /** @cost 84 CPU */
    readonly kind: "npcDef";
}

/**
 * Scenery as the game defines it. `C` is its commands: "Chop", "Mine", a
 * fishing spot's "Net" and "Bait".
 */
interface SceneryDef<C extends string = string> {
    readonly [defKind]: "scenery";
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly id: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly name: string;
    /** @cost 252 CPU, +126 CPU per item answered */
    readonly commands: readonly C[];
    /**
     * The tiles it stands on, east and south from (x, y), unturned.
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly width: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly height: number;
    /**
     * The level the first command needs to gather (a tree's Woodcut, a rock's
     * Mining, a spot's Fishing); else NaN.
     * @cost 252 CPU
     */
    readonly level: number;
    /**
     * What the first command gathers: a tree's logs, a rock's ore, a spot's
     * fish; none when it gathers nothing.
     * @cost 252 CPU, +126 CPU per item answered
     */
    readonly gives: readonly ItemDef[];
    /**
     * The same, of the second command: a spot's bait fish, a stall's loot (its
     * Thieving level).
     * @cost 252 CPU
     */
    readonly level2: number;
    /** @cost 252 CPU, +126 CPU per item answered */
    readonly gives2: readonly ItemDef[];
    /** @cost 84 CPU */
    readonly kind: "sceneryDef";
}

/**
 * A wall on a tile's edge, a door or a window, as the game defines it. `C` is
 * its commands: a door's "Open".
 */
interface WallDef<C extends string = string> {
    readonly [defKind]: "wall";
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly id: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly name: string;
    /** @cost 252 CPU, +126 CPU per item answered */
    readonly commands: readonly C[];
    /** @cost 84 CPU */
    readonly kind: "wallDef";
}

interface PrayerDef {
    readonly [defKind]: "prayer";
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly id: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly name: string;
    /**
     * The Prayer level it needs.
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly level: number;
    /** @cost 84 CPU */
    readonly kind: "prayerDef";
}

interface SpellDef {
    readonly [defKind]: "spell";
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly id: number;
    /**
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly name: string;
    /**
     * The Magic level it needs.
     * @cost 252 CPU; 42 CPU of a def written in place (`ItemId.SHARK`) where
     * every realm has it alike
     */
    readonly level: number;
    /** @cost 84 CPU */
    readonly kind: "spellDef";
}

type Def = ItemDef | NpcDef | SceneryDef | WallDef | PrayerDef | SpellDef;

/** A def's commands. */
type CommandOf<D> = D extends {readonly commands: readonly (infer C)[]}
    ? C
    : never;

/**
 * One def, or a list of them best first: the first one held or found is the one
 * used. Go through one as `list(defs)`.
 */
type OneOrMany<D> = D | readonly D[];
type Items = OneOrMany<ItemDef>;
type NpcDefs = OneOrMany<NpcDef>;
type SceneryDefs = OneOrMany<SceneryDef>;
type WallDefs = OneOrMany<WallDef>;

/** An item: its def, one carried or worn, or its name. */
type ItemRef = InventoryItem | ItemDef | ItemName;

/**
 * A bank: the tile the bot walks to, and the rectangles the server counts as
 * the bank, in which a banker stands to open it and from which the bot opens
 * it (Point.java:498-522, Bankers.java:73-77), the one the tile is in first; a
 * bank chest's is the tile alone. The library's `Bank` names them.
 */
interface Bank {
    readonly name: string;
    readonly x: number;
    readonly y: number;
    readonly areas: readonly BankArea[];
}

/** A rectangle of a bank's, its edges included. */
interface BankArea {
    readonly x0: number;
    readonly y0: number;
    readonly x1: number;
    readonly y1: number;
}

/**
 * Items of a loadout, counted together, worn ones included. Below `min`, the
 * bot goes to the bank and tops them up to `target`, else to `min`; above
 * `max`, it goes and banks them down to `target`, else to `max`, the last of
 * the list first. With a `target` alone, they never send it, and are made
 * `target` on any trip. Taken from the bank in the list's order.
 */
type Band = {
    readonly item: OneOrMany<ItemRef>;
    /** One of them worn. */
    readonly equip?: boolean;
} & (
    | {readonly min: number; readonly target?: number; readonly max?: number}
    | {readonly max: number; readonly target?: number; readonly min?: number}
    | {readonly target: number}
);

/**
 * What the bot carries, for `bot.ensureLoadout`: plain data, checked on each
 * call.
 */
interface Loadout {
    /** Bands of different items; at a trip, what no band names is banked. */
    readonly items: readonly Band[];
    /**
     * The rest of the pack: as many as the bands leave room for, taken at
     * every trip; fewer than `min` sends the bot.
     */
    readonly fill?: {
        readonly item: ItemRef;
        readonly min?: number;
        readonly equip?: boolean;
    };
    /**
     * The bank, or the nearest of a list by the bot's walk; the nearest of all
     * of bankers and chests when not given.
     */
    readonly bank?: Bank | readonly Bank[];
    /**
     * A full pack holding something no band names sends the bot; true when not
     * given.
     */
    readonly bankWhenFull?: boolean;
}

/**
 * One def as a list of one; a list as it is.
 * @cost 42 CPU
 */
declare function list<D extends Def>(defs: OneOrMany<D>): readonly D[];

/**
 * A kind's defs, by id or by name; undefined when no def has it. A name several
 * defs share is refused, listing them: name one by its constant. A def the
 * realm the bot runs on does not have is still a def: what uses it stops the
 * bot, naming it.
 */
interface Defs<D, N extends string> {
    /** @cost 252 CPU */
    byId(id: number): D | undefined;
    /** @cost 252 CPU */
    byName(name: N): D;
    /** @cost 252 CPU */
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

/** The equipment's bonuses, as the stats menu's equipment status names them. */
type EquipmentStat =
    "Armour" | "WeaponAim" | "WeaponPower" | "Magic" | "Prayer";

/** A skill, as the stats menu names it. */
type Skill = keyof Skills & string;

/** The skills, in the stats menu's order. */
interface Skills {
    readonly Attack: true;
    readonly Defense: true;
    readonly Strength: true;
    readonly Hits: true;
    readonly Ranged: true;
    readonly Prayer: true;
    readonly Magic: true;
    readonly Cooking: true;
    readonly Woodcut: true;
    readonly Fletching: true;
    readonly Fishing: true;
    readonly Firemaking: true;
    readonly Crafting: true;
    readonly Smithing: true;
    readonly Mining: true;
    readonly Herblaw: true;
    readonly Agility: true;
    readonly Thieving: true;
}

/** A tile of the world; what is seen is on one. */
interface Tile {
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly x: number;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly y: number;
}

/**
 * Something in view. One kept from an earlier tick may have left it since: its
 * distance is then Infinity, its other numbers NaN, and a command on it warns
 * that it is gone. Look it up again to see.
 */
interface Seen {
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly x: number;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly y: number;
    /**
     * In tiles, the larger of the two axes.
     * @cost 546 CPU; 294 CPU asked again this tick
     */
    readonly distance: number;
}

/**
 * Scenery by its tile: kept from an earlier tick, or made once at the top
 * level, it reads what stands there each time: in view, as the bot sees it
 * (a tree felled to a stump); outside, as the map places it. With nothing
 * there its distance is Infinity, its other numbers NaN, its def's id -1, and
 * a command on it warns that it is gone. A command on one out of view walks
 * there first.
 */
interface Scenery<D extends SceneryDef = SceneryDef> extends Seen {
    /** @cost 84 CPU; 294 CPU asked again this tick */
    readonly kind: "scenery";
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly def: D;
}

/** A wall by its tile and edge, read as `Scenery` is. */
interface Wall<D extends WallDef = WallDef> extends Seen {
    /** @cost 84 CPU; 294 CPU asked again this tick */
    readonly kind: "wall";
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly def: D;
}

interface Npc<D extends NpcDef = NpcDef> extends Seen {
    /** @cost 84 CPU; 294 CPU asked again this tick */
    readonly kind: "npc";
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly def: D;
    /**
     * The server's number for it, the same after it respawns and after the
     * server restarts: a list of them names a group to hunt
     * (`bot.nearestNpc(NpcId.GOBLIN_LVL7, {index: camp})`), which a script
     * may keep or another bot read; `bot.npc(index)` looks one up.
     * @cost 546 CPU; 294 CPU asked again this tick
     */
    readonly index: number;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly inCombat: boolean;
    /**
     * While its health bar shows, in a fight; else NaN.
     * @cost 546 CPU; 294 CPU asked again this tick
     */
    readonly hitsPercent: number;
    /**
     * It would see a thief on the tile: the game's own sight, which a tile a
     * scenery or the ground fills stops, a wall, a diagonal one too, not. A
     * stall's owner within 7 tiles and its guard within 4 catch a thief they
     * see, 3 ticks after the click.
     * @cost 546 CPU, +168 CPU for its sight walk; 504 CPU asked again this tick
     */
    sees(x: number, y: number): boolean;
    /**
     * What its shop asks for `item` at its usual stock, as the bot saw it last;
     * NaN when it keeps no such shop, the shop no such item, or the bot has not
     * seen it.
     * @cost 714 CPU; 504 CPU asked again this tick
     */
    shopPrice(item: ItemDef): number;
}

/** A group of `bot.seenBy`'s options. */
interface SeenByOptions {
    npcIds?: NpcDefs;
    npcs?: readonly Npc[];
    range?: number;
}

/**
 * `bot.players`' filters: a player is answered when it passes each given. A
 * yes-or-no filter keeps those it holds of when true, those it does not when
 * false. Levels and names are those the bot's client was shown.
 */
interface PlayerFilters {
    /** Of a combat level from this. */
    minCombatLevel?: number;
    /** Of a combat level up to this. */
    maxCombatLevel?: number;
    /** Of one of these names, whatever their case. */
    nameIn?: readonly string[];
    /** Of none of these names, whatever their case. */
    nameNotIn?: readonly string[];
    /** At least this far, as `distance`. */
    minDistance?: number;
    /** At most this far, as `distance`. */
    maxDistance?: number;
    /**
     * On ground walking joins with the bot's: through the doors and gates
     * that open with a click, no other door, ladder or crossing.
     */
    sameMapComponent?: boolean;
    /**
     * The bot shoots it from where it stands, with the ranged weapon it wears
     * (5 tiles; 4 with a short bow or a crossbow; 3 tiles each way with a
     * throwing weapon, 4 with darts) or `rangeRadius`: within reach, and the
     * line of fire clear.
     */
    canRange?: boolean;
    /** The bot casts on it from where it stands: within 4 tiles, the line clear. */
    canMage?: boolean;
    /** It could shoot the bot from where it stands, with the longest bow: within 5 tiles, the line clear. */
    canRangeMe?: boolean;
    /** It could cast on the bot from where it stands: within 4 tiles, the line clear. */
    canMageMe?: boolean;
    /** `canRange`'s reach in tiles, in place of the weapon's: 5 at most. */
    rangeRadius?: number;
    /** One of the characters of the bot's user. */
    myUser?: boolean;
    /**
     * The bot may attack it: not of its party, and both in the Wilderness,
     * their combat levels within each one's Wilderness level.
     */
    attackable?: boolean;
    /** Standing at a Wilderness level from this; 0 outside it. */
    minWildLevel?: number;
    /** Standing at a Wilderness level up to this. */
    maxWildLevel?: number;
    /** Skulled. */
    skulled?: boolean;
    /** In a fight. */
    inCombat?: boolean;
    /**
     * Its health, as the last hit the bot saw it take, or its party's hits
     * shown, since it came into view showed, at most this percent of its
     * full; one the bot was shown no hits of is not answered.
     */
    maxHitsPercent?: number;
    /** Not on the bot's friends list. */
    notFriends?: boolean;
    /**
     * The nearest first, by `distance`, or by the steps of `canReach`'s walk
     * (those it reaches first); of one distance, in `players()`'s order.
     */
    sort?: "distance" | "steps";
    /** At most this many. */
    limit?: number;
    /**
     * The bot walks to a tile it fights it from in `maxSteps` steps, as
     * `nearestNpc` walks: beside it, or with `canRange` or `canMage` one
     * within that reach with the line clear (which they then test in place
     * of from where the bot stands), with both one of each. One search for
     * all players the other filters pass, at `nearestNpc`'s price, more for
     * a crowd with `canRange` or `canMage` (most with `sort: "steps"`): the
     * script faults where the tick has not its most left.
     */
    canReach?: boolean;
    /** The most steps of `canReach`'s walk and `sort: "steps"`'s: 40 at most, and unless given. */
    maxSteps?: number;
}

interface Player extends Seen {
    /** @cost 84 CPU; 294 CPU asked again this tick */
    readonly kind: "player";
    /** @cost 546 CPU; 504 CPU asked again this tick */
    readonly name: string;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly combatLevel: number;
}

interface GroundItem<D extends ItemDef = ItemDef> extends Seen {
    /** @cost 84 CPU; 294 CPU asked again this tick */
    readonly kind: "groundItem";
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly def: D;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly amount: number;
}

/** A slot of the inventory. */
/**
 * An item the bot holds: in an inventory slot, or in the equipment tab of a
 * world that has one.
 */
interface InventoryItem<D extends ItemDef = ItemDef> {
    /** @cost 84 CPU; 294 CPU asked again this tick */
    readonly kind: "inventoryItem";
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly def: D;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly amount: number;
    /** @cost 714 CPU; 462 CPU asked again this tick */
    readonly worn: boolean;
}

/**
 * A player's request to trade with the bot. `bot.tradeWith` the player
 * answers it.
 */
interface TradeRequest {
    /** @cost 84 CPU; 294 CPU asked again this tick */
    readonly kind: "tradeRequest";
    /** @cost 546 CPU; 504 CPU asked again this tick */
    readonly name: string;
    /**
     * The tick it came on; undefined once it is no longer kept.
     * @cost 546 CPU; 294 CPU asked again this tick
     */
    readonly askedAt: Tick | undefined;
}

/**
 * The open trade: its offer screen, where each side offers and accepts,
 * then its confirm screen, where each confirms what the offer screen
 * settled. One kept past its closing reads as no trade: its name and screen
 * "", its lists empty, neither side accepted.
 */
interface TradeWindow {
    /** @cost 84 CPU; 294 CPU asked again this tick */
    readonly kind: "tradeWindow";
    /**
     * The other player's: as the bot sees it on the offer screen, "" when out
     * of view; as the confirm screen names it.
     * @cost 546 CPU; 504 CPU asked again this tick
     */
    readonly name: string;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly screen: "offer" | "confirm" | "";
    /**
     * What the other player offers, in their offer's order.
     * @cost 714 CPU, +126 CPU per item answered; 462 CPU asked again this tick
     */
    readonly theirs: readonly TradeItem[];
    /**
     * What the bot offers, as the game last showed it.
     * @cost 714 CPU, +126 CPU per item answered; 462 CPU asked again this tick
     */
    readonly ours: readonly TradeItem[];
    /**
     * The bot accepted this screen, as its client shows it: from its accept
     * until either offer changes.
     * @cost 546 CPU; 294 CPU asked again this tick
     */
    readonly accepted: boolean;
    /**
     * The other player accepted the offer screen. The game never tells the
     * other's confirm: false on the confirm screen.
     * @cost 546 CPU; 294 CPU asked again this tick
     */
    readonly theyAccepted: boolean;
}

/** An item in a trade offer: a stack, or one of an item that does not stack. */
interface TradeItem<D extends ItemDef = ItemDef> {
    /** @cost 84 CPU; 294 CPU asked again this tick */
    readonly kind: "tradeItem";
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly def: D;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly amount: number;
}

/** A private message to the bot. */
interface PrivateMessage {
    /** @cost 84 CPU; 294 CPU asked again this tick */
    readonly kind: "privateMessage";
    /**
     * Who sent it.
     * @cost 546 CPU; 504 CPU asked again this tick
     */
    readonly name: string;
    /**
     * Its text, its colour codes left out.
     * @cost 546 CPU; 504 CPU asked again this tick
     */
    readonly text: string;
}

/**
 * The next step of a route (`bot.route`): what to send now to go on along
 * it, as the bot sees the world this tick.
 * `walk` walks on along it, opening the door ahead with it; `interact`,
 * `talk`, `use`, `cast` and `itemCommand` take a door, stairs, a ladder or
 * another crossing, and `equip`, `unequip`, `answer`, `useOnItem` and `buy`
 * the rest of its crossing: an item its gate wants worn put on, one taken off
 * for its use, its menus answered, an item made of two held, what it is paid
 * with bought. `npcBlocking`
 * names an NPC in the way with no short walk round it, and sends nothing. `wait`
 * sends nothing while a crossing goes on or the way ahead is held.
 */
type RouteStep =
    | RouteWalk
    | RouteNpcBlocking
    | RouteInteract
    | RouteTalk
    | RouteUse
    | RouteUseOnItem
    | RouteEquip
    | RouteUnequip
    | RouteAnswer
    | RouteCast
    | RouteItemCommand
    | RouteBuy
    | RouteWait;

interface RouteStepOf<K extends string> {
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly kind: K;
}

/**
 * A moment: a game tick. Kept and printed (as its number) like any value,
 * compared and moved by its methods alone: no arithmetic, `<` or `==` on it.
 * A comparison with `bot.now` wakes the script on the tick it changes.
 * Printing gives the number; a script that turns that text back into a
 * number does arithmetic the skip does not see: a change in it never wakes
 * the script.
 */
interface Tick {
    /**
     * It comes later than `t`.
     * @cost 42 CPU
     */
    isAfter(t: Tick): boolean;
    /**
     * It comes earlier than `t`.
     * @cost 42 CPU
     */
    isBefore(t: Tick): boolean;
    /**
     * It is `t`.
     * @cost 42 CPU
     */
    is(t: Tick): boolean;
    /**
     * The tick `n` ticks later; `n` whole, 0 or more.
     * @cost 42 CPU
     */
    after(n: number): Tick;
    /**
     * The tick `n` ticks earlier; `n` whole, 0 or more.
     * @cost 42 CPU
     */
    before(n: number): Tick;
}

/**
 * On along the route: `bot.walk(step.tiles)`, and with it
 * `bot.interact(step.door, step.command)` where a closed door or gate is on
 * the way.
 */
interface RouteWalk extends RouteStepOf<"walk"> {
    /**
     * The tiles to walk: the stretch of the route being walked, the same
     * list while the bot walks it, which `bot.walk` goes on along from where
     * the bot stands; with a door, the tiles up to it, the next first.
     * @cost 546 CPU, +126 CPU per item answered; 294 CPU asked again this tick
     */
    readonly tiles: readonly Tile[];
    /**
     * The last of them.
     * @cost 546 CPU; 294 CPU asked again this tick
     */
    readonly x: number;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly y: number;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly door: Scenery | Wall | undefined;
    /**
     * The door's command that opens it; "" for no door.
     * @cost 546 CPU; 504 CPU asked again this tick
     */
    readonly command: string;
}

/**
 * Nothing to send: an NPC that blocks the way stands on the route's next tile,
 * and no short walk goes round it. It may move off; a script that will not
 * wait can attack it (`bot.attack(step.npc)`, as `walkTo` does) or walk
 * somewhere else.
 */
interface RouteNpcBlocking extends RouteStepOf<"npcBlocking"> {
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly npc: Npc;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly def: NpcDef;
}

/** `bot.interact(step.target, step.command)`: a door, a gate, stairs. */
interface RouteInteract extends RouteStepOf<"interact"> {
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly target: Scenery | Wall | Npc;
    /** @cost 546 CPU; 504 CPU asked again this tick */
    readonly command: string;
}

/** `bot.talkTo(step.npc)`: a crossing's NPC. */
interface RouteTalk extends RouteStepOf<"talk"> {
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly npc: Npc;
}

/** `bot.use(step.item, step.on)`: an item a crossing takes used on it. */
interface RouteUse extends RouteStepOf<"use"> {
    /** @cost 714 CPU; 462 CPU asked again this tick */
    readonly item: InventoryItem;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly on: Scenery | Wall | Npc;
}

/**
 * `bot.use(step.item, step.on)`: an item a crossing takes used on another
 * held (a cloth wrapped round an arrow).
 */
interface RouteUseOnItem extends RouteStepOf<"useOnItem"> {
    /** @cost 714 CPU; 462 CPU asked again this tick */
    readonly item: InventoryItem;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly on: InventoryItem;
}

/** `bot.equip(step.item)`: what a crossing's gate wants worn. */
interface RouteEquip extends RouteStepOf<"equip"> {
    /** @cost 714 CPU; 462 CPU asked again this tick */
    readonly item: InventoryItem;
}

/** `bot.unequip(step.item)`: a worn item a crossing uses from the pack. */
interface RouteUnequip extends RouteStepOf<"unequip"> {
    /** @cost 714 CPU; 462 CPU asked again this tick */
    readonly item: InventoryItem;
}

/** `bot.answer(step.option)`: a crossing's menu. */
interface RouteAnswer extends RouteStepOf<"answer"> {
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly option: number;
}

/**
 * `bot.cast(step.spell, step.on)`, or `bot.cast(step.spell)` with no `on`: a
 * crossing's spell, on scenery or on the bot itself.
 */
interface RouteCast extends RouteStepOf<"cast"> {
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly spell: SpellDef;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly on: Scenery | undefined;
}

/** `bot.itemCommand(step.item, step.command)`: a crossing's item command. */
interface RouteItemCommand extends RouteStepOf<"itemCommand"> {
    /** @cost 714 CPU; 462 CPU asked again this tick */
    readonly item: InventoryItem;
    /** @cost 546 CPU; 504 CPU asked again this tick */
    readonly command: string;
}

/**
 * `bot.buy(step.item, step.amount)`: what a crossing is paid with, from the
 * shop it opened (a Shantay pass).
 */
interface RouteBuy extends RouteStepOf<"buy"> {
    /** @cost 714 CPU; 462 CPU asked again this tick */
    readonly item: ItemDef;
    /** @cost 546 CPU; 294 CPU asked again this tick */
    readonly amount: number;
}

/** Nothing to send: a crossing goes on. */
type RouteWait = RouteStepOf<"wait">;

/** One packet, made by a command. Nothing is sent until `onTick` returns it. */
interface Command {
    readonly command: string;
}

/**
 * What a function returns: a command; several, sent in order in the same tick
 * (at most 64 a tick, a click's walk among them, and 150 in any 3 ticks; past
 * either the script stops); or nothing to send, as `done()` returns. Nothing
 * is null, so `a() ?? b()` is a when it acts, else b.
 */
type Action = Command | readonly Action[] | null;

interface Bot {
    /**
     * The realm the bot runs on, the same all session. What a script can tell
     * from what the bot sees, tell from that: fatigue says whether it needs
     * sleep, the inventory what it holds, the view what is there. Ask the realm
     * only for what nothing seen says, such as whether to pack a sleeping bag
     * before fatigue shows. A test of it guards what it tests for: in
     * `if (bot.realm == "kimchi") …`, what only Kimchi has is used, as it is
     * after `if (bot.realm != "kimchi") return …;`, and in a function only
     * code so guarded calls.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly realm: Realm;
    /**
     * The game tick.
     * @cost 252 CPU
     */
    readonly now: Tick;
    /**
     * A tick's length, in ms, by the world's rules: 640 on Radium, 430 on
     * Kimchi.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly tickMs: number;
    /**
     * The ticks from the game's warning that the bot stands still too long
     * ("Please move to a new area") to its logout, unless it moves.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly idleTimeOut: number;
    /**
     * The tick the game logs the bot out for standing still: warned since it
     * last moved, `idleTimeOut` ticks after the warning. Undefined when not
     * warned, or once it moved.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly idleLogoutAt: Tick | undefined;
    /**
     * A fight's ticks count towards that logout; where they do not, a fight
     * holds it off.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly idleInFights: boolean;
    /** @cost 420 CPU; 294 CPU asked again this tick */
    readonly x: number;
    /** @cost 420 CPU; 294 CPU asked again this tick */
    readonly y: number;
    /**
     * The skill's level now: drained, boosted, or Hits as hit.
     * @cost 420 CPU
     */
    level(skill: Skill): number;
    /**
     * The skill's level from experience.
     * @cost 420 CPU
     */
    maxLevel(skill: Skill): number;
    /**
     * The skill's experience, as the stats menu shows it: whole.
     * @cost 420 CPU
     */
    xp(skill: Skill): number;
    /** @cost 420 CPU; 294 CPU asked again this tick */
    readonly combatLevel: number;
    /**
     * The quest's stage: 0 not started, -1 complete, else as far as the bot
     * got (hover the quest's name for what each means). NaN for a quest the
     * game has not listed for the bot: before its login's list, or Kimchi's
     * own on Radium.
     * @cost 756 CPU; 504 CPU asked again this tick
     */
    questStage(quest: QuestName): number;
    /** @cost 420 CPU; 294 CPU asked again this tick */
    readonly questPoints: number;
    /**
     * The bonus of what the bot wears, as the stats menu shows it.
     * @cost 420 CPU
     */
    equipmentStat(stat: EquipmentStat): number;
    /**
     * The NPCs the bot has killed, as the game's kill counter shows them.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly kills: number;
    /**
     * From 0 to 100: at 100 the game lets it gather nothing more. Asleep, the
     * sleep screen's, falling.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly fatigue: number;
    /**
     * The sleep screen is open: a bed or a sleeping bag's. `bot.answerSleep()`
     * ends it, best once fatigue is 0.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly sleeping: boolean;
    /**
     * In a fight: the game shows the fight. It still shows it on the tick the
     * bot's opponent dies, which the game ends before it reads the bot's next
     * clicks: `bot.opponent`, undefined by then, tells that tick from a fight.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly inCombat: boolean;
    /**
     * The NPC the bot fights: the one on its tile in a fight; undefined out of
     * one, and from the tick it dies, while `bot.inCombat` is still true that
     * tick.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly opponent: Npc | undefined;
    /**
     * The player the bot fights; undefined when it fights none.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly playerOpponent: Player | undefined;
    /**
     * The opponent's swings at the bot this fight, misses too; 0 out of one.
     * The game lets it walk away after 3.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly combatRounds: number;
    /** @cost 420 CPU; 294 CPU asked again this tick */
    readonly combatStyle: CombatStyle;
    /**
     * The prayer is on.
     * @cost 420 CPU
     */
    prayer(prayer: PrayerDef): boolean;
    /**
     * The tick its tile last changed.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly movedAt: Tick;
    /**
     * A walk the bot sent is not finished.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly walking: boolean;
    /**
     * A walk of 40 steps at most on the game's map takes the bot to the tile,
     * or next to it when something stands on it.
     * @cost 1,260 CPU + the search's work; 504 CPU asked again this tick
     */
    reachable(x: number, y: number): boolean;
    /**
     * Something stands on the tile that nothing walks onto: a tree, a rock, a
     * stall, water.
     * @cost 420 CPU
     */
    blocked(x: number, y: number): boolean;
    /**
     * An NPC in view would see a thief on the tile, as `npc.sees(x, y)` says:
     * with `npcIds`, one of those defs; with `npcs`, one of those NPCs (the
     * seller, a guard); with both, one either names; with neither, any. With
     * `range`, one at most that many tiles from it, the larger axis. The
     * options are written in place:
     * `bot.seenBy(x, y, {npcIds: NpcId.BAKER, range: 8})`; or a list of such
     * groups, 8 at most, a tile seen when an NPC of any group sees it, as
     * separate calls would say:
     * `bot.seenBy(x, y, [{npcIds: owner, range: 7}, {npcIds: guard, range: 4}])`.
     * The NPCs are tried in the order `bot.npcs()` lists them, each from the
     * farthest range of the groups that keep it; a tile stops at the first
     * that sees it.
     * @cost 1,260 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42
     * CPU per thing in them, +42 CPU per NPC in view and group of options, +42
     * CPU per tile and NPC that passes them, +126 CPU per sight walk, +94 CPU
     * per item of a list given; 504 CPU asked again this tick
     */
    seenBy(
        x: number,
        y: number,
        options?: SeenByOptions | readonly SeenByOptions[],
    ): boolean;
    /**
     * The same of each tile, written `[x, y]`, in their order, in one call:
     * `bot.seenBy([[544, 598], [545, 598]], {npcs: [guard]})`. A tile not of
     * whole numbers from 0 to 65535 is seen by none.
     * @cost 1,260 CPU, +408 CPU per tile, +42 CPU per cell of 8 tiles read (25
     * at most) and +42 CPU per thing in them, +42 CPU per NPC in view and group
     * of options, +42 CPU per tile and NPC that passes them, +126 CPU per sight
     * walk, +94 CPU per item of a list given; 504 CPU asked again this tick
     */
    seenBy(
        tiles: readonly (readonly [number, number])[],
        options?: SeenByOptions | readonly SeenByOptions[],
    ): readonly boolean[];
    /**
     * The next step of the cheapest route to the tile, through doors and
     * gates, up stairs and ladders and over the world's other crossings the
     * bot may take; undefined when there is none. Standing on the tile, a
     * walk to it, 0 ticks. A route is planned once for its tile and kept
     * while the bot follows it, for the last 4 tiles asked; it is planned
     * again when the bot leaves it or when what the bot may take changes,
     * and "no route" when the bot moves. A tick makes one new plan at most:
     * another tile asked that tick whose route must be planned is a wait,
     * planned on a later tick.
     * @cost 1,092 CPU when following its route, asked again this tick, or where
     * it stood when it answered no route; 21,252 CPU when it steps, plus the
     * walker's work in the step (its near walk and the route it reads), up to
     * ~550,000 CPU; 500,000 CPU when it plans a new route, one a tick (another
     * tile that needs one that tick, or one the bucket does not cover, waits at
     * 21,252 CPU); never more than 500,000 CPU a call. A tile a walk of 63
     * steps reaches needs no new route; one within 63 tiles that no such walk
     * reaches is planned the call after, the call that looked for the walk
     * answering a wait at a step's cost.
     */
    route(x: number, y: number): RouteStep | undefined;
    /**
     * A batched action's progress bar shows: chopping, mining. A command sent
     * meanwhile is ignored; a walk ends it.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly batching: boolean;
    /** @cost 420 CPU; 294 CPU asked again this tick */
    readonly deaths: number;
    /**
     * The server messages that came since the last tick, in order, their colour
     * codes left out: no player's line, global chat's neither.
     * @cost 1,260 CPU, +126 CPU per item answered; 504 CPU asked again this
     * tick
     */
    readonly messages: readonly string[];
    /**
     * The tick the latest of the last 200 server messages holding the text came
     * on, matched whatever the case; undefined for none.
     * `bot.heardAt(text)?.after(50).isAfter(bot.now)`: it came in the last 50
     * ticks.
     * @cost 672 CPU, +5 CPU per line looked through and +21 CPU per 32 bytes of
     * them, the lines heard since the text was last asked; for a text not among
     * the last 16 asked, every line and +588 CPU; 504 CPU asked again this tick
     */
    heardAt(text: string): Tick | undefined;
    /**
     * The private messages that came since the last tick, in order; global
     * chat's are none of them.
     * @cost 1,260 CPU, +126 CPU per item answered; 504 CPU asked again this
     * tick
     */
    readonly privateMessages: readonly PrivateMessage[];
    /**
     * The players' requests to trade with the bot, each player's latest, the
     * oldest first: those of the last 100 ticks since a trade window last
     * opened, 16 at most.
     * @cost 588 CPU, +126 CPU per item answered; 462 CPU asked again this tick
     */
    readonly tradeRequests: readonly TradeRequest[];
    /**
     * The open trade; undefined when none is open.
     * @cost 420 CPU; 294 CPU asked again this tick
     */
    readonly tradeWindow: TradeWindow | undefined;
    /**
     * The CPU this tick may spend. A CPU is about a third of a nanosecond of
     * the reference machine's work, whatever machine runs the bot. A bot earns
     * 125,000 CPU a tick it runs, into a bucket that holds 1,000,000 CPU, a new
     * character's full; a tick spends what the bucket holds, 1,000,000 CPU at
     * most, its routes too. The first question a tick asks of the game costs
     * 12,600 CPU more, once a tick: the bot's state read cold. A tick that
     * would spend more is stopped and undone, and the bot sits out until its
     * bucket holds 1,000,000 CPU; stopped again then, the script stops. Neither
     * method wakes the script, but `remaining` when its answer changes.
     */
    readonly cpu: {
        /**
         * At least `n` CPU is left of this tick.
         * @cost 42 CPU
         */
        remaining(n: number): boolean;
        /**
         * The CPU this tick has taken so far, a route it bought too.
         * @cost 42 CPU
         */
        used(): number;
    };
    /**
     * The bot's own memory: kept for its character from one run of a script
     * to the next, from its top level on. See `Memory`.
     * @cost 42 CPU; its fields as an object's, and: a field, or a Set's or
     * Map's entry, of a memory set or deleted, +588 CPU and +42 CPU per 32
     * characters of its key, as it is saved; a list of a memory changed, +420
     * CPU as it is first changed in a tick and +336 CPU per item added, taken
     * off or written, as it is saved; a Set or Map of a memory cleared, or a
     * list of one sorted, reversed, spliced or cut short, +504 CPU and +42 CPU
     * per 16 bytes it held, as it is saved again; each value written, +42 CPU
     * per 16 bytes of it as saved, whether it was there already or not; a value
     * put in, +294 CPU per object it moves in and +42 CPU per item; one of
     * another memory, copied first, +672 CPU per object and +42 CPU per item;
     * 294 CPU asked again this tick
     */
    readonly memory: Memory;
    /**
     * What the user's bots on this world share. A change is there at once for
     * the bots that run after it: bots run one at a time. See `Memory`.
     * @cost 42 CPU; its objects as bot.memory's; 294 CPU asked again this tick
     */
    readonly worldMemory: Memory;
    /**
     * What the user's bots share on every world. See `UserMemory`.
     * @cost 42 CPU; 294 CPU asked again this tick
     */
    readonly userMemory: UserMemory;

    /**
     * The 30 slots' items, in order: on a world with an equipment tab, not what
     * is worn.
     * @cost 588 CPU, +126 CPU per item answered; 462 CPU asked again this tick
     */
    readonly inventory: readonly InventoryItem[];
    /** @cost 420 CPU; 294 CPU asked again this tick */
    readonly freeSlots: number;
    /**
     * What the bot wears: the inventory's worn items or, on a world with an
     * equipment tab (Kimchi), the tab's, which take no slot.
     * @cost 588 CPU, +126 CPU per item answered; 462 CPU asked again this tick
     */
    readonly worn: readonly InventoryItem[];
    /**
     * The first of `items` the bot holds: in the inventory, then the equipment
     * tab where there is one. With `worn`, one worn or not:
     * `bot.item(ItemId.IRON_AXE, {worn: false})`, a carried one, the one to
     * drop, use, sell or bank. Undefined when it holds none.
     * @cost 588 CPU, +94 CPU per def in a list given; 504 CPU asked again this
     * tick
     */
    item<D extends ItemDef>(
        items: OneOrMany<D>,
        options?: {worn?: boolean},
    ): InventoryItem<D> | undefined;
    /**
     * How many of `items` the bot holds, worn ones too; coins as their amount.
     * With `worn`, only those worn, or only those not:
     * `bot.count(logs, {worn: false})`, the inventory's unworn ones.
     * @cost 588 CPU, +94 CPU per def in a list given; 504 CPU asked again this
     * tick
     */
    count(items: Items, options?: {worn?: boolean}): number;
    /**
     * Whether the bot wears one of `items`.
     * @cost 588 CPU, +94 CPU per def in a list given; 504 CPU asked again this
     * tick
     */
    wearing(items: Items): boolean;

    /**
     * The scenery the server shows the bot, of `defs` when given: that in the
     * 5 by 5 cells of 8 tiles round its own. In the cells' order, by y then x,
     * both rising; in a cell by tile, the same way.
     * @cost 504 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +126 CPU per item answered, +94 CPU per def in a list
     * given
     */
    scenery<D extends SceneryDef = SceneryDef>(
        defs?: OneOrMany<D>,
    ): readonly Scenery<D>[];
    /**
     * The walls in the cells `scenery` reads, of `defs` when given, in its
     * order, a tile's by their place: its north edge, its west edge, then
     * across it.
     * @cost 504 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +126 CPU per item answered, +94 CPU per def in a list
     * given
     */
    walls<D extends WallDef = WallDef>(defs?: OneOrMany<D>): readonly Wall<D>[];
    /**
     * The NPCs within 15 tiles, by `dx² + dy² < 256`, of `defs` when given: in
     * the order of the cells they stand in, as `scenery`'s, in a cell by
     * index.
     * @cost 504 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +126 CPU per item answered, +94 CPU per def in a list
     * given
     */
    npcs<D extends NpcDef = NpcDef>(defs?: OneOrMany<D>): readonly Npc<D>[];
    /**
     * The NPCs of these server indices (`npc.index`) in view, in the order
     * given.
     * @cost 504 CPU, +94 CPU per index given and per item answered
     */
    npcs(indices: readonly number[]): readonly Npc[];
    /**
     * The other players within 15 tiles, as `npcs`; in a cell by name.
     * @cost 504 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +126 CPU per item answered; 378 CPU asked again this
     * tick
     */
    players(): readonly Player[];
    /**
     * The other players of these names in view, in the order given.
     * @cost 504 CPU, +430 CPU per name given, +126 CPU per item answered
     */
    players(names: readonly string[]): readonly Player[];
    /**
     * The other players within 15 tiles that pass each filter given, in
     * `players()`'s order, or by distance with `sort`; at most `limit`.
     * @cost 504 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +126 CPU per item answered, +42 CPU per filter given
     * and player it tests (42 CPU for `notFriends`, 126 CPU against a list of
     * more than 256 names, 126 CPU for a line of fire from or to a tile outside
     * the Wilderness), +304 CPU per name of `nameIn` and `nameNotIn`, +42 CPU
     * per player sorted
     */
    players(filters: PlayerFilters): readonly Player[];
    /**
     * The other players of these names in view that pass each filter given,
     * in the order given, or by distance with `sort`; at most `limit`.
     * @cost 504 CPU, +430 CPU per name given, +126 CPU per item answered, +42
     * CPU per filter given and player it tests (42 CPU for `notFriends`, 126
     * CPU against a list of more than 256 names, 126 CPU for a line of fire
     * from or to a tile outside the Wilderness), +304 CPU per name of `nameIn`
     * and `nameNotIn`, +42 CPU per player sorted
     */
    players(
        names: readonly string[],
        filters: PlayerFilters,
    ): readonly Player[];
    /**
     * The ground items in the cells `scenery` reads, of `items` when given, in
     * its order, a tile's by id. Another player's drop or loot shows once the
     * server shows it to all, 100 ticks after it fell.
     * @cost 504 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +126 CPU per item answered, +94 CPU per def in a list
     * given
     */
    groundItems<D extends ItemDef = ItemDef>(
        items?: OneOrMany<D>,
    ): readonly GroundItem<D>[];
    /**
     * Of `defs` the server shows the bot (scenery, walls and ground items in
     * the area it has loaded, NPCs within 15 tiles), the one it walks the
     * fewest steps to act on, 40 at most: beside scenery, either side of a
     * wall, a tile it fights an NPC from, onto a ground item. Of those as near,
     * the one the same question answered last, else the one it last acted on.
     * With `command`, one that has it; with `inCombat`, an NPC whose `inCombat`
     * is that (the bot's own opponent is in one). The options are written in
     * place: `bot.nearestNpc(NpcId.GOBLIN_LVL7, {inCombat: false})`. Undefined
     * when it can get to none. Scenery and walls only where the world places
     * them and a player acts on them, their first command other than WalkTo or
     * their second other than Examine: never a range, a fire or a furnace, nor
     * a plain wall, a fence or a window (`sceneryAt` and `wallsAt` find those).
     * @cost 11,802 CPU, +250 CPU per scenery of `defs` in view, +313 CPU per
     * one near enough that its distances are read, +375 CPU per tile of the
     * walk to the nearest, +42 CPU per cell of 8 tiles read (25 at most) and
     * +42 CPU per thing in them; 882 CPU asked again this tick, +94 CPU per def
     * in a list given
     */
    nearestScenery<D extends SceneryDef>(
        defs: OneOrMany<D>,
        options?: {command?: CommandOf<D>},
    ): Scenery<D> | undefined;
    /**
     * Of the walls of `defs` the server shows the bot, the one it walks the
     * fewest steps to act on, from either side, as `nearestScenery` picks.
     * Interactable only: where the world places a wall a player acts on, its
     * first command other than WalkTo or its second other than Examine, a door
     * found open or shut; never a plain wall, a fence or a window (`wallsAt`
     * finds those).
     * @cost 11,802 CPU, +250 CPU per wall of `defs` in view, +313 CPU per one
     * near enough that its distances are read, +375 CPU per tile of the walk to
     * the nearest, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them; 882 CPU asked again this tick, +94 CPU per def in a
     * list given
     */
    nearestWall<D extends WallDef>(
        defs: OneOrMany<D>,
        options?: {command?: CommandOf<D>},
    ): Wall<D> | undefined;
    /**
     * @cost 11,802 CPU + the search's work, which grows with the distance it
     * searches (~189,800 CPU for a whole 40-step search), +42 CPU per cell of 8
     * tiles read (25 at most) and +42 CPU per thing in them; 882 CPU asked
     * again this tick, +94 CPU per def in a list given
     */
    nearestNpc<D extends NpcDef>(
        defs: OneOrMany<D>,
        options?: {
            command?: CommandOf<D>;
            inCombat?: boolean;
            index?: readonly number[];
        },
    ): Npc<D> | undefined;
    /**
     * With `within`, one at most `r` tiles from (x, y), the larger axis; with
     * `fits`, one the pack has room for: a free slot, or a stackable item
     * already held.
     * @cost 11,802 CPU + the search's work, which grows with the distance it
     * searches (~189,800 CPU for a whole 40-step search), +42 CPU per cell of 8
     * tiles read (25 at most) and +42 CPU per thing in them; 882 CPU asked
     * again this tick, +94 CPU per def in a list given, +42 CPU per item
     * carried with `fits` and a full pack
     */
    nearestGroundItem<D extends ItemDef>(
        items: OneOrMany<D>,
        options?: {
            within?: {x: number; y: number; r: number};
            fits?: boolean;
        },
    ): GroundItem<D> | undefined;
    /**
     * Of the players within 15 tiles, the one the bot walks the fewest steps to
     * fight from, 40 at most, as `nearestNpc` picks. Undefined when it can get
     * to none.
     * @cost 11,802 CPU + the search's work, which grows with the distance it
     * searches (~189,800 CPU for a whole 40-step search), +42 CPU per cell of 8
     * tiles read (25 at most) and +42 CPU per thing in them; 882 CPU asked
     * again this tick
     */
    readonly nearestPlayer: Player | undefined;
    /**
     * A tile one step from the bot's that it can step onto now, past walls and
     * the NPCs that block it: the first of x + 1, x - 1, y + 1, y - 1, then
     * the diagonals. Undefined when there is none.
     * @cost 504 CPU, +42 CPU per NPC in view where NPCs block; 378 CPU asked
     * again this tick
     */
    readonly freeTileBeside: Tile | undefined;
    /**
     * The scenery that stands on the tile, from any tile of it, of `defs` when
     * given; undefined when none does. In view, as the bot sees it; outside,
     * as the map places it. The server keeps one scenery a tile; where
     * footprints overlap, the one whose own tile it is, else the first in
     * `scenery`'s order.
     * @cost 756 CPU, +42 CPU per thing on the tile, +94 CPU per def in a list
     * given; 504 CPU asked again this tick
     */
    sceneryAt<D extends SceneryDef = SceneryDef>(
        x: number,
        y: number,
        defs?: OneOrMany<D>,
    ): Scenery<D> | undefined;
    /**
     * The walls at the tile, of `defs` when given: along its north edge, its
     * west edge, across it, in that order; none when there is none. In view,
     * as the bot sees them; outside, as the map places them.
     * @cost 756 CPU, +42 CPU per thing on the tile, +126 CPU per item answered,
     * +94 CPU per def in a list given; 504 CPU asked again this tick
     */
    wallsAt<D extends WallDef = WallDef>(
        x: number,
        y: number,
        defs?: OneOrMany<D>,
    ): readonly Wall<D>[];
    /**
     * The NPCs in view on the tile, of `defs` when given, by index.
     * @cost 756 CPU, +42 CPU per thing on the tile, +126 CPU per item answered,
     * +94 CPU per def in a list given; 504 CPU asked again this tick
     */
    npcsAt<D extends NpcDef = NpcDef>(
        x: number,
        y: number,
        defs?: OneOrMany<D>,
    ): readonly Npc<D>[];
    /**
     * The ground items in view on the tile, of `items` when given, by id.
     * @cost 756 CPU, +42 CPU per thing on the tile, +126 CPU per item answered,
     * +94 CPU per def in a list given; 504 CPU asked again this tick
     */
    groundItemsAt<D extends ItemDef = ItemDef>(
        x: number,
        y: number,
        items?: OneOrMany<D>,
    ): readonly GroundItem<D>[];
    /**
     * The other players in view on the tile, by name.
     * @cost 756 CPU, +42 CPU per thing on the tile, +126 CPU per item answered;
     * 504 CPU asked again this tick
     */
    playersAt(x: number, y: number): readonly Player[];
    /**
     * The NPC of the server's index (`npc.index`), if it is in view.
     * @cost 378 CPU
     */
    npc(index: number): Npc | undefined;
    /**
     * The other player of the name, if in view.
     * @cost 378 CPU
     */
    player(name: string): Player | undefined;

    /**
     * The option menu's choices; none when no menu is open.
     * @cost 588 CPU, +126 CPU per item answered; 462 CPU asked again this tick
     */
    readonly menu: readonly string[];
    /** @cost 420 CPU; 294 CPU asked again this tick */
    readonly bankOpen: boolean;
    /**
     * How many of `items` the bank holds, as it showed when it was last open,
     * in this session or one before; NaN when it never was.
     * @cost 588 CPU, +94 CPU per def in a list given; 504 CPU asked again this
     * tick
     */
    banked(items: Items): number;
    /** @cost 420 CPU; 294 CPU asked again this tick */
    readonly shopOpen: boolean;
    /**
     * The open shop's stock of `item`; 0 when it has none or no shop is open.
     * @cost 588 CPU; 504 CPU asked again this tick
     */
    shopStock(item: ItemDef): number;
    /**
     * What the open shop asks for `item`; NaN when it sells none or no shop is
     * open.
     * @cost 588 CPU; 504 CPU asked again this tick
     */
    shopPrice(item: ItemDef): number;

    // The commands. Each makes a packet the client sends when the tick returns
    // it; one whose target is not there makes none: it is null, and noted as a
    // warning.

    /**
     * Walks over the tiles, in order: the game steps toward each in turn from
     * the last, a tile a tick, sliding along what is in the way. The first
     * tile may be any, each later one -128 to 127 tiles from it on each axis.
     * With the bot on one of the tiles, the walk goes on from there, 25
     * tiles at a time. A walk the bot is walking already is not sent again
     * until it is nearly walked, or the bot stops.
     * @cost 4,494 CPU, +94 CPU per tile
     */
    walk(tiles: readonly Tile[]): Action;
    /**
     * Walks toward the tile, as `walk([tile])` does.
     * @cost 4,494 CPU
     */
    walk(x: number, y: number): Action;
    /**
     * A command of scenery, a wall or an NPC, walking there first: Chop, Mine,
     * Open, Pickpocket; the first when none is given.
     * @cost 2,730 CPU
     */
    interact<T extends Scenery | Wall | Npc>(
        target: T,
        command?: CommandOf<T["def"]>,
    ): Action;
    /** @cost 3,402 CPU */
    talkTo(npc: Npc): Action;
    /** @cost 1,386 CPU */
    attack(npc: Npc): Action;
    /**
     * Picks the item up, walking there first.
     * @cost 4,410 CPU
     */
    take(item: GroundItem): Action;
    /**
     * A command of the item, worn or not: Eat, Bury, Rub; the first when none
     * is given.
     * @cost 2,730 CPU
     */
    itemCommand<T extends InventoryItem>(
        item: T,
        command?: CommandOf<T["def"]>,
    ): Action;
    /** @cost 1,386 CPU */
    equip(item: InventoryItem): Action;
    /**
     * Takes the worn item off: into the inventory, from the equipment tab where
     * there is one.
     * @cost 1,386 CPU
     */
    unequip(item: InventoryItem): Action;
    /**
     * Drops the item, worn or not.
     * @cost 1,890 CPU
     */
    drop(item: InventoryItem): Action;
    /**
     * Puts the worn item straight into the open bank, everything worn when none
     * is given: on a world with an equipment tab. A warning, and nothing sent,
     * while the bank is closed: "The bank is not open".
     * @cost 1,890 CPU
     */
    depositWorn(item?: InventoryItem): Action;
    /**
     * Wears the item straight from the open bank: on a world with an equipment
     * tab. A warning, and nothing sent, while the bank is closed or holds none:
     * "The bank is not open", "Ring of recoil is not banked".
     * @cost 1,890 CPU
     */
    equipFromBank(item: ItemDef): Action;
    /**
     * Makes the loadout hold: wears what it wears, and when a band breaks its
     * bounds, or the pack is full of something to bank, walks to the nearest
     * of its banks by its own trip (as `bot.openBank`), opens it and settles
     * every band, as many deposits and withdrawals a tick as the bot sends;
     * what is worn is banked only from Kimchi's equipment tab, a band's past
     * its bound. Done when it holds, so that `bot.ensureLoadout(l) ?? next`
     * goes on. A warning, and no trip, when the bank as last seen has too few
     * or the pack has no room for them: "No Lobster held or banked", "Short of
     * Lobster". A loadout that is not one faults, saying why.
     * @cost 5,082 CPU, +252 CPU per band, +210 CPU per item it names, +168 CPU
     * per bank listed, +84 CPU per item carried, worn and, at the open bank,
     * banked, +3,192 CPU per command it makes, +42 CPU per NPC in view at the
     * bank; on the way to the bank as `bot.route`, beside its own
     */
    ensureLoadout(loadout: Loadout): Action;
    /**
     * Opens a bank, of the banks given, every bank a banker or a chest opens
     * when none is: inside one, there; elsewhere it walks to the nearest by
     * one route to all of them: the nearest by the bot's own trip, its
     * shortcuts, ships and carts and their fares counted, not as the crow
     * flies. A banker standing inside the bank opens it, as only such a one
     * does: on Kimchi by its Bank command, on Radium talked to and answered
     * for the bank; a bank chest by its command, asked again each tick until
     * it opens. Another NPC's menu or lines do not hold it up. Done when the
     * bank is open, so that `bot.openBank() ?? next` goes on. A warning when
     * no route leads to one: "No route to a bank". A bank that is not one, or
     * one no banker or chest opens, faults.
     * @cost 2,562 CPU, +168 CPU per bank listed, +42 CPU per NPC in view at the
     * bank; on the way to the bank as `bot.route`, beside its own
     */
    openBank(bank?: Bank | readonly Bank[]): Action;
    /**
     * Opens the shop of the nearest of `keepers` the bot can get to: on
     * Kimchi by its Trade command where it has one, else talked to and its
     * menus answered with the options that open its shop, asked again each
     * tick until it opens. Another NPC's menu or lines do not hold it up. Done
     * when a shop is open, so that `bot.openShop(k) ?? next` goes on. A
     * warning when none is in reach: "No Shopkeeper in reach"; and for one no
     * talk opens a shop of: "Dwarf commander opens no shop".
     * @cost 3,402 CPU, +94 CPU per keeper listed, and the keeper's `nearestNpc`
     * when it looks for one
     */
    openShop(keepers: NpcDefs): Action;
    /**
     * Walks to the tile by the cheapest route (`bot.route`), a step a call:
     * through doors and gates, up and down stairs and ladders, over the
     * crossings on the way. In a fight the step is sent all the same, and the
     * game breaks the fight off once it lets it, after the opponent's third
     * swing; on the tile, by a step onto it. An NPC blocking the way, with no
     * short walk round it, is attacked. Done when standing on it out of a
     * fight, so that `bot.walkTo(x, y) ?? next` goes on; a warning when no
     * route goes there: "No route to (418, 630)".
     *
     * `bot.route` plans one tile a tick: another tile asked after one planned
     * that tick waits for the next, so that `bot.walkTo(a) ?? bot.walkTo(b)`
     * where `a` has no route walks to `b` from the tick after `a` was planned.
     * @cost 882 CPU standing on the tile; else 1,932 CPU, +3,192 CPU per packet
     * it sends, and the step's work as `bot.route` charges it beyond its own
     */
    walkTo(x: number, y: number): Action;
    /**
     * Picks the option menu's choice: the `option`th, from 0, or the first that
     * contains the text.
     * @cost 15,162 CPU
     */
    answer(option: number | string): Action;
    /**
     * Answers the sleep screen with its word, as the bot reads it: the game
     * wakes the bot.
     * @cost 882 CPU
     */
    answerSleep(): Action;
    /**
     * Takes `amount` of the item out of the open bank. A warning, and nothing
     * sent, while the bank is closed or holds none, or for an amount under 1:
     * "The bank is not open", "Lobster is not banked".
     * @cost 2,730 CPU
     */
    withdraw(item: ItemDef, amount: number): Action;
    /**
     * Puts `amount` of the item in the open bank. A warning, and nothing sent,
     * while the bank is closed or the bot carries none, or for an amount under
     * 1: "The bank is not open", "Lobster is not carried".
     * @cost 3,234 CPU
     */
    deposit(item: ItemDef, amount: number): Action;
    /** @cost 882 CPU */
    closeBank(): Action;
    /**
     * Buys `amount` of the item from the open shop, 1 if not given, in one
     * packet: the game buys each in turn while the shop has one, the coins pay
     * its price, which rises as the stock falls, and the pack holds it. Warns
     * when it can buy none.
     * @cost 3,234 CPU
     */
    buy(item: ItemDef, amount?: number): Action;
    /**
     * Sells `amount` of the item to the open shop, 1 if not given, as many as
     * are carried, in one packet. Warns when none is carried.
     * @cost 3,234 CPU
     */
    sell(item: ItemDef, amount?: number): Action;
    /** @cost 882 CPU */
    closeShop(): Action;
    /**
     * Logs out. In the lab the script stands logged out, its variables kept,
     * and Run logs the bot in again and runs it on; a hosted bot stops,
     * keeping only its memory.
     * @cost 882 CPU
     */
    logout(): Action;
    /**
     * Uses the item with another, or on what lies, stands or walks there,
     * walking there first. A worn item in the equipment tab is used on a wall
     * only.
     * @cost 1,386 CPU
     */
    use(
        item: InventoryItem,
        on: InventoryItem | GroundItem | Scenery | Wall | Npc | Player,
    ): Action;
    /**
     * Casts the spell: on the bot itself, or at an NPC, a player, an item held,
     * an item lying or scenery.
     * @cost 1,386 CPU
     */
    cast(
        spell: SpellDef,
        on?: Npc | Player | InventoryItem | GroundItem | Scenery,
    ): Action;
    /** @cost 882 CPU */
    prayerOn(prayer: PrayerDef): Action;
    /** @cost 882 CPU */
    prayerOff(prayer: PrayerDef): Action;
    /** @cost 882 CPU */
    setCombatStyle(style: CombatStyle): Action;
    /**
     * Asks the player to trade, or answers their request: the trade window
     * opens once both have asked. The game wants them within 4 tiles, with
     * nothing between.
     * @cost 1,386 CPU
     */
    tradeWith(player: Player): Action;
    /**
     * Sets the bot's offer of the item, on the open trade's offer screen, to
     * `amount`: more from the inventory, or less, 0 taking it out. An item that
     * does not stack is offered one a slot, 12 slots at most. Sends nothing
     * when the offer holds that already, or the bot holds none to add.
     * @cost 3,234 CPU
     */
    offer(item: ItemDef, amount: number): Action;
    /**
     * Accepts the open trade's offer screen, or confirms its confirm screen.
     * @cost 882 CPU
     */
    acceptTrade(): Action;
    /**
     * Declines the open trade, closing it for both.
     * @cost 882 CPU
     */
    declineTrade(): Action;
    /**
     * Sends the player a private message, of a line of at most 80
     * characters. A warning, and nothing sent, unless they are on the bot's
     * friend list: "Bob is not a friend". It reaches them unless they ignore
     * the bot, if their private chat is on, or on for friends and the bot is
     * on theirs. A template written in place goes into the message as it
     * shows, with no text made.
     * @cost 1,890 CPU
     */
    privateMessage(name: string, text: string): Action;
    /**
     * Stops the bot, showing `why`.
     * @cost 882 CPU
     */
    stop(why: string): Command;
    /**
     * Tells the bot's owner what it is doing, on its page and in their bots
     * list while either is open, and after it stops until it starts again. A
     * list is a status of a line each, 8 at most. Markdown in the script's
     * own text is shown (bold, italics, code, strikethrough, lists), never in
     * a value put in it: `Killed *${kills}* goblins`. A def shows its name,
     * a number its thousands, a text its first 80 characters. Written in
     * place, a template keeps only its values; the same status again sends
     * nothing.
     * @cost 126 CPU, +63 CPU per value
     */
    setStatus(status: string | string[], options?: {markdown?: boolean}): void;
    /**
     * Adds a line to the bot's log, shown newest first with its tick on its
     * page while it is open, the last 50 kept. Its text as `setStatus`'s.
     * @cost 210 CPU, +63 CPU per value
     */
    log(line: string, options?: {markdown?: boolean}): void;

    // The packets.

    /**
     * Each command of the hosted engine's link, sent as the script makes it:
     * no walk before it, nothing clamped, nothing chosen for the script. What
     * the server does with it is the script's to know; see each call. The
     * protocol may change.
     */
    readonly packet: BotPacket;
}

declare const bot: Bot;

// The packets: `bot.packet`'s calls. Each makes the one command the client's
// packet is, returned as any command is. A call whose fields the client could
// not write, or whose packet the realm's client does not send, stops the
// script with why. A tick sends at most 64 commands, every command counted
// (a click's walk too) but the heartbeat, and 150 in any 3 ticks, the
// heartbeat counted: a command past either stops the script. Its server
// handler runs as the packet arrives (Player.java:2473-2536), but for:
// - a click on an NPC or a player with no walk in front: the server follows
//   it with its own walk, which has no pathfinding (Mob.java:436-476);
// - most handlers' `resetAll()` (Player.java:2587-2601): it closes the bank,
//   a shop and a menu, and ends a walk's action and a follow;
// - a handler that runs a plugin: one plugin event a player and name at once
//   (PluginTickEvent.java:20, GameTickEventStore.java:54-57), so a second in a
//   tick, a second wear or drop, does nothing;
// - Radium drops a whole stack and Kimchi the amount, one item a tick for
//   unstacked ones (ItemDropHandler.java:38-66, DropObject.java:92-100).

/**
 * `bot.packet`'s calls, each named for the link's command (docs/hosted-engine.md
 * §4) and the custom client's opcode.
 */
interface BotPacket {
    /**
     * WALK (187): to (x, y) through the steps, each an offset from (x, y), 25
     * at most (mudclient.java:17577). WalkRequest.java:94 calls `resetAll()`.
     * @cost 942 CPU, +302 CPU per step
     */
    walk(
        x: number,
        y: number,
        steps?: readonly (readonly [number, number])[],
    ): Command;
    /**
     * WALK_TO_ENTITY (16): `walk`'s, sent before a click on a thing.
     * @cost 942 CPU, +302 CPU per step
     */
    walkToEntity(
        x: number,
        y: number,
        steps?: readonly (readonly [number, number])[],
    ): Command;
    /**
     * LOGOUT (102).
     * @cost 892 CPU
     */
    logout(): Command;
    /**
     * CONFIRM_LOGOUT (31).
     * @cost 892 CPU
     */
    confirmLogout(): Command;
    /**
     * TAKE (247): takes the item from the tile once the bot stands there
     * (GroundItemTake.java:59-101).
     * @cost 952 CPU
     */
    take(x: number, y: number, item: ItemDef): Command;
    /**
     * ANSWER (116): the menu's option, from 0.
     * @cost 902 CPU
     */
    answer(option: number): Command;
    /**
     * COMBAT_STYLE (29): 0 controlled to 3 defensive.
     * @cost 902 CPU
     */
    combatStyle(style: number): Command;
    /**
     * SLEEP_WORD (45): at most 20 characters.
     * @cost 912 CPU, +10 CPU per UTF-8 byte of the word
     */
    sleepWord(word: string): Command;
    /**
     * NPC_TALK (153): talks to the NPC, following it (NpcTalkTo.java:33-47).
     * @cost 912 CPU
     */
    npcTalk(npc: Npc): Command;
    /**
     * NPC_COMMAND (202): its first command (NpcCommand.java:41-53).
     * @cost 912 CPU
     */
    npcCommand(npc: Npc): Command;
    /**
     * NPC_COMMAND2 (203): its second command.
     * @cost 912 CPU
     */
    npcCommand2(npc: Npc): Command;
    /**
     * NPC_ATTACK (190): AttackHandler.java:43-143.
     * @cost 912 CPU
     */
    npcAttack(npc: Npc): Command;
    /**
     * NPC_USE_ITEM (135): NpcUseItem.java:21-35.
     * @cost 932 CPU
     */
    npcUseItem(npc: Npc, item: InventoryItem): Command;
    /**
     * NPC_CAST (50).
     * @cost 932 CPU
     */
    npcCast(spell: SpellDef, npc: Npc): Command;
    /**
     * OBJECT_COMMAND (136): the scenery's first command at (x, y), once the
     * bot reaches it (GameObjectAction.java:46-69).
     * @cost 932 CPU
     */
    objectCommand(x: number, y: number): Command;
    /**
     * OBJECT_COMMAND2 (79): its second command.
     * @cost 932 CPU
     */
    objectCommand2(x: number, y: number): Command;
    /**
     * OBJECT_USE_ITEM (115): ItemUseOnObject.java:19-50.
     * @cost 952 CPU
     */
    objectUseItem(x: number, y: number, item: InventoryItem): Command;
    /**
     * OBJECT_CAST (99).
     * @cost 952 CPU
     */
    objectCast(spell: SpellDef, x: number, y: number): Command;
    /**
     * BOUNDARY_COMMAND (14): the boundary's first command at (x, y) and
     * `dir` (GameObjectWallAction.java:31-76).
     * @cost 942 CPU
     */
    boundaryCommand(x: number, y: number, dir: number): Command;
    /**
     * BOUNDARY_COMMAND2 (127): its second command.
     * @cost 942 CPU
     */
    boundaryCommand2(x: number, y: number, dir: number): Command;
    /**
     * BOUNDARY_USE_ITEM (161).
     * @cost 982 CPU
     */
    boundaryUseItem(
        x: number,
        y: number,
        dir: number,
        item: InventoryItem,
    ): Command;
    /**
     * GROUND_USE_ITEM (53): the item on the ground item at (x, y)
     * (ItemUseOnGroundItem.java:32-81).
     * @cost 972 CPU
     */
    groundUseItem(
        x: number,
        y: number,
        item: InventoryItem,
        groundItem: ItemDef,
    ): Command;
    /**
     * GROUND_CAST (249).
     * @cost 972 CPU
     */
    groundCast(spell: SpellDef, x: number, y: number, item: ItemDef): Command;
    /**
     * LAND_CAST (158).
     * @cost 952 CPU
     */
    landCast(spell: SpellDef, x: number, y: number): Command;
    /**
     * SELF_CAST (137).
     * @cost 912 CPU
     */
    selfCast(spell: SpellDef): Command;
    /**
     * ITEM_CAST (4).
     * @cost 932 CPU
     */
    itemCast(spell: SpellDef, item: InventoryItem): Command;
    /**
     * ITEM_USE_ITEM (91): ItemUseOnItem.java:27-62.
     * @cost 932 CPU
     */
    itemUseItem(item: InventoryItem, on: InventoryItem): Command;
    /**
     * ITEM_COMMAND (90): the item's command `command`, from 0, of `amount`
     * (ItemActionHandler.java:82-93).
     * @cost 982 CPU
     */
    itemCommand(item: InventoryItem, amount: number, command: number): Command;
    /**
     * ITEM_DROP (246): the amount Kimchi alone reads (ItemDropHandler.java:35-110).
     * @cost 972 CPU
     */
    itemDrop(item: InventoryItem, amount: number): Command;
    /**
     * EQUIP (169): a plugin's, one a tick (ItemEquip.java:80).
     * @cost 912 CPU
     */
    equip(item: InventoryItem): Command;
    /**
     * UNEQUIP (170): ItemUnequip.java:89.
     * @cost 912 CPU
     */
    unequip(item: InventoryItem): Command;
    /**
     * REMOVE_WORN (168): Kimchi's equipment tab.
     * @cost 902 CPU
     */
    removeWorn(item: InventoryItem): Command;
    /**
     * PRAYER_ON (60).
     * @cost 902 CPU
     */
    prayerOn(prayer: PrayerDef): Command;
    /**
     * PRAYER_OFF (254).
     * @cost 902 CPU
     */
    prayerOff(prayer: PrayerDef): Command;
    /**
     * BANK_CLOSE (212).
     * @cost 892 CPU
     */
    bankClose(): Command;
    /**
     * BANK_WITHDRAW (22): handled at once, with no plugin
     * (BankHandler.java:53-78), so a tick takes many. The bank must be open:
     * one that is not marks the player suspicious (BankHandler.java:34-38).
     * `noted` is Kimchi's.
     * @cost 962 CPU
     */
    bankWithdraw(item: ItemDef, amount: number, noted?: boolean): Command;
    /**
     * BANK_DEPOSIT (23): `bankWithdraw`'s, the other way
     * (BankHandler.java:80-90).
     * @cost 952 CPU
     */
    bankDeposit(item: ItemDef, amount: number): Command;
    /**
     * BANK_DEPOSIT_INVENTORY (24): Kimchi's.
     * @cost 892 CPU
     */
    bankDepositInventory(): Command;
    /**
     * BANK_DEPOSIT_WORN (26): Kimchi's.
     * @cost 892 CPU
     */
    bankDepositWorn(): Command;
    /**
     * BANK_WEAR (172): the bank slot's item worn; Kimchi's.
     * @cost 912 CPU
     */
    bankWear(index: number): Command;
    /**
     * BANK_DEPOSIT_WORN_ITEM (173): Kimchi's.
     * @cost 902 CPU
     */
    bankDepositWornItem(item: InventoryItem): Command;
    /**
     * BANK_SAVE_PRESET (27): Kimchi's.
     * @cost 912 CPU
     */
    bankSavePreset(preset: number): Command;
    /**
     * BANK_LOAD_PRESET (28): Kimchi's.
     * @cost 912 CPU
     */
    bankLoadPreset(preset: number): Command;
    /**
     * BANK_CERT_MODE (199 option 0): Kimchi's.
     * @cost 902 CPU
     */
    bankCertMode(on: boolean): Command;
    /**
     * BANK_NOTE_MODE (199 option 1): Kimchi's.
     * @cost 902 CPU
     */
    bankNoteMode(on: boolean): Command;
    /**
     * ITEM_MOVE (199 options 2 to 5): Kimchi's.
     * @cost 982 CPU
     */
    itemMove(
        how: "bankSwap" | "bankInsert" | "inventorySwap" | "inventoryInsert",
        from: number,
        to: number,
    ): Command;
    /**
     * CANCEL_BATCH (199 option 6): Kimchi's.
     * @cost 892 CPU
     */
    cancelBatch(): Command;
    /**
     * BANK_PIN (199 option 8): 4 digits, or none to cancel; Kimchi's.
     * @cost 962 CPU, +20 CPU with no PIN
     */
    bankPin(pin?: string): Command;
    /**
     * AUCTION (199 option 10, action 0): Kimchi's.
     * @cost 1,022 CPU
     */
    auctionBuy(auction: number, amount: number): Command;
    /**
     * AUCTION (action 1): Kimchi's.
     * @cost 1,022 CPU
     */
    auctionCreate(item: ItemDef, amount: number, price: number): Command;
    /**
     * AUCTION (action 2): Kimchi's.
     * @cost 1,022 CPU
     */
    auctionCancel(auction: number): Command;
    /**
     * AUCTION (action 3): Kimchi's.
     * @cost 1,022 CPU
     */
    auctionRefresh(): Command;
    /**
     * AUCTION (action 4): Kimchi's.
     * @cost 1,022 CPU
     */
    auctionClose(): Command;
    /**
     * SHOP_CLOSE (166).
     * @cost 892 CPU
     */
    shopClose(): Command;
    /**
     * SHOP_BUY (236): `stock` is the shop's stock of it the client shows.
     * @cost 952 CPU
     */
    shopBuy(item: ItemDef, stock: number, amount: number): Command;
    /**
     * SHOP_SELL (221).
     * @cost 952 CPU
     */
    shopSell(item: ItemDef, stock: number, amount: number): Command;
    /**
     * PLAYER_ATTACK (171).
     * @cost 912 CPU
     */
    playerAttack(player: Player): Command;
    /**
     * PLAYER_FOLLOW (165): PlayerFollowRequest.java:31-32.
     * @cost 912 CPU
     */
    playerFollow(player: Player): Command;
    /**
     * PLAYER_USE_ITEM (113): ItemUseOnPlayer.java:28-48.
     * @cost 932 CPU
     */
    playerUseItem(player: Player, item: InventoryItem): Command;
    /**
     * PLAYER_CAST (229).
     * @cost 932 CPU
     */
    playerCast(spell: SpellDef, player: Player): Command;
    /**
     * TRADE_REQUEST (142).
     * @cost 912 CPU
     */
    tradeRequest(player: Player): Command;
    /**
     * TRADE_ACCEPT (55).
     * @cost 892 CPU
     */
    tradeAccept(): Command;
    /**
     * TRADE_CONFIRM (104).
     * @cost 892 CPU
     */
    tradeConfirm(): Command;
    /**
     * TRADE_DECLINE (230).
     * @cost 892 CPU
     */
    tradeDecline(): Command;
    /**
     * TRADE_OFFER (46): the whole offer, 12 items at most, each `[item,
     * amount]` or `[item, amount, noted]`.
     * @cost 902 CPU, +446 CPU per item
     */
    tradeOffer(
        items: readonly (readonly [ItemDef, number, boolean?])[],
    ): Command;
    /**
     * DUEL_REQUEST (103).
     * @cost 912 CPU
     */
    duelRequest(player: Player): Command;
    /**
     * DUEL_RULES (8).
     * @cost 932 CPU
     */
    duelRules(
        noRetreat: boolean,
        noMagic: boolean,
        noPrayer: boolean,
        noWeapons: boolean,
    ): Command;
    /**
     * DUEL_OFFER (33): `tradeOffer`'s, 8 items at most.
     * @cost 902 CPU, +446 CPU per item
     */
    duelOffer(
        items: readonly (readonly [ItemDef, number, boolean?])[],
    ): Command;
    /**
     * DUEL_ACCEPT (176).
     * @cost 892 CPU
     */
    duelAccept(): Command;
    /**
     * DUEL_CONFIRM (77).
     * @cost 892 CPU
     */
    duelConfirm(): Command;
    /**
     * DUEL_DECLINE (197).
     * @cost 892 CPU
     */
    duelDecline(): Command;
    /**
     * CHAT (216): a line of at most 80 characters, sent as it is: one starting
     * `::` is chat. A template written in place goes into the packet as it
     * shows, with no text made.
     * @cost 912 CPU, +10 CPU per UTF-8 byte of the line
     */
    chat(line: string): Command;
    /**
     * COMMAND (38): the command line, with no `::`, 80 characters at most. A
     * template written in place goes into the packet as it shows.
     * @cost 912 CPU, +10 CPU per UTF-8 byte of the line
     */
    command(line: string): Command;
    /**
     * PRIVATE_MESSAGE (218): a name of 12 characters, a line of 80. A
     * template written in place goes into the packet as it shows.
     * @cost 932 CPU, +10 CPU per UTF-8 byte of the name and the line
     */
    privateMessage(name: string, line: string): Command;
    /**
     * FRIEND_ADD (195).
     * @cost 912 CPU, +10 CPU per UTF-8 byte of the name
     */
    friendAdd(name: string): Command;
    /**
     * FRIEND_REMOVE (167).
     * @cost 912 CPU, +10 CPU per UTF-8 byte of the name
     */
    friendRemove(name: string): Command;
    /**
     * IGNORE_ADD (132).
     * @cost 912 CPU, +10 CPU per UTF-8 byte of the name
     */
    ignoreAdd(name: string): Command;
    /**
     * IGNORE_REMOVE (241).
     * @cost 912 CPU, +10 CPU per UTF-8 byte of the name
     */
    ignoreRemove(name: string): Command;
    /**
     * IGNORE_ADD_DELAYED (194).
     * @cost 912 CPU, +10 CPU per UTF-8 byte of the name
     */
    ignoreAddDelayed(name: string): Command;
    /**
     * PRIVACY (64): each 0 or 1.
     * @cost 932 CPU
     */
    privacy(
        chat: number,
        privateMessages: number,
        trade: number,
        duel: number,
    ): Command;
    /**
     * GAME_SETTING (111).
     * @cost 912 CPU
     */
    gameSetting(index: number, value: number): Command;
    /**
     * APPEARANCE (235): its 10 bytes.
     * @cost 1,932 CPU
     */
    appearance(parts: readonly number[]): Command;
    /**
     * SKIP_TUTORIAL (84).
     * @cost 892 CPU
     */
    skipTutorial(): Command;
    /**
     * LEAVE_BLACK_HOLE (86).
     * @cost 892 CPU
     */
    leaveBlackHole(): Command;
}

/**
 * What memory holds: undefined, null, booleans, numbers, texts, defs, and
 * lists, Sets, Maps and objects of them. A Tick, something seen and an action
 * are refused where they are put: keep a number of ticks, an id, a place.
 */
type Storable =
    | undefined
    | null
    | boolean
    | number
    | string
    | Def
    | readonly Storable[]
    | ReadonlySet<Storable>
    | ReadonlyMap<Storable, Storable>
    | {readonly [key: string]: Storable};

/**
 * A memory, `bot.memory` or `bot.worldMemory`: an object, its fields read, set and deleted as any object's (`m.x`, `m[key]`,
 * `key in m`, `delete m[key]`, `Object.keys(m)`), each a `Storable`. Its
 * lists, Sets, Maps and objects are the same however many places hold them,
 * and live: a change to one is the memory's. Saved at the end of each tick
 * that is not undone; a tick that is undone undoes its changes too. Each
 * holds 64 KB: `bot.memory` apart from the bot's variables' 64 KB,
 * `bot.worldMemory` the user's on this world. A value put in moves in with
 * what it holds; one of another memory is copied in. Its fields cost as an
 * object's (language.d.ts), and what `bot.memory`'s line names.
 */
interface Memory {
    [key: string]: any;
}

/**
 * A change asked of `bot.userMemory`: done a tick later, its answer then.
 */
interface MemoryRequest<T = unknown> {
    /**
     * Whether it was done.
     * @cost 42 CPU
     */
    readonly done: boolean;
    /**
     * Whether it took: false for a change past 64 KB, or a number added to
     * what holds none. Undefined until done.
     * @cost 42 CPU
     */
    readonly ok: boolean | undefined;
    /**
     * What it answers once done, as its method says; undefined until then.
     * @cost 42 CPU; once done, copying the value out: +42 CPU, +84 CPU per
     * value it holds, +168 CPU more per text, +504 CPU per list, Set or Map,
     * +42 CPU per 16 bytes as saved
     */
    readonly value: T | undefined;
}

/**
 * `bot.userMemory`: what the user's bots share on every world. A tick reads
 * it as the tick began, keys and copies of values, a list, Set, Map or object
 * read a new one each time; a change is asked for, sent at the tick's end
 * (none from a tick that is undone), done in the order sent and answered by
 * the next tick. It holds 64 KB, a value 16 KB; a tick asks 64 changes at
 * most. A value given is copied in, saved as it is then.
 */
interface UserMemory {
    /** @cost 42 CPU */
    readonly size: number;
    /** @cost 168 CPU, +42 CPU per 16 characters of the key */
    has(key: string): boolean;
    /**
     * A copy of the key's value: undefined when it has none.
     * @cost 168 CPU, +42 CPU per 16 characters of the key, copying the value
     * out: +42 CPU, +84 CPU per value it holds, +168 CPU more per text, +504
     * CPU per list, Set or Map, +42 CPU per 16 bytes as saved
     */
    get<T extends Storable = Storable>(key: string): T | undefined;
    /**
     * The keys, in the order they were set.
     * @cost 84 CPU, +42 CPU per key answered and per 32 of its characters
     */
    keys(): readonly string[];
    /**
     * @cost 966 CPU, +42 CPU per 16 characters of the key, copying the value
     * in: +42 CPU, +42 CPU per value it holds, +672 CPU per list, Set or Map,
     * +42 CPU per 16 bytes as saved
     */
    set(key: string, value: Storable): MemoryRequest<boolean>;
    /**
     * Answers whether it was there.
     * @cost 966 CPU, +42 CPU per 16 characters of the key
     */
    delete(key: string): MemoryRequest<boolean>;
    /** @cost 966 CPU */
    clear(): MemoryRequest<boolean>;
    /**
     * Sets the value; answers what the key held before.
     * @cost 966 CPU, +42 CPU per 16 characters of the key, copying each value
     * in: +42 CPU, +42 CPU per value it holds, +672 CPU per list, Set or Map,
     * +42 CPU per 16 bytes as saved
     */
    getAndSet<T extends Storable = Storable>(
        key: string,
        value: Storable,
    ): MemoryRequest<T | undefined>;
    /**
     * Sets the value where the key holds what `expected` is, list for list,
     * item for item (undefined where it holds none); answers whether it did.
     * @cost 966 CPU, +42 CPU per 16 characters of the key, copying each value
     * in: +42 CPU, +42 CPU per value it holds, +672 CPU per list, Set or Map,
     * +42 CPU per 16 bytes as saved
     */
    compareAndSet(
        key: string,
        expected: Storable,
        value: Storable,
    ): MemoryRequest<boolean>;
    /**
     * Adds 1 to the number the key holds (0 where it holds none); answers the
     * number before.
     * @cost 966 CPU, +42 CPU per 16 characters of the key
     */
    getAndIncrement(key: string): MemoryRequest<number>;
    /**
     * `getAndIncrement`, answering the number after.
     * @cost 966 CPU, +42 CPU per 16 characters of the key
     */
    incrementAndGet(key: string): MemoryRequest<number>;
    /**
     * Adds `n` to the number the key holds; answers the number before.
     * @cost 966 CPU, +42 CPU per 16 characters of the key
     */
    getAndAdd(key: string, n: number): MemoryRequest<number>;
    /**
     * Sets the value where the key holds none; answers whether it did.
     * @cost 966 CPU, +42 CPU per 16 characters of the key, copying the value
     * in: +42 CPU, +42 CPU per value it holds, +672 CPU per list, Set or Map,
     * +42 CPU per 16 bytes as saved
     */
    setIfAbsent(key: string, value: Storable): MemoryRequest<boolean>;
}

/**
 * Sends nothing this tick, but is an action: `idle() ?? b()` is idle.
 * @cost 882 CPU
 */
declare function idle(): Command;

declare const doneType: unique symbol;
/**
 * How `done` is noted: `WARNING`, the one value, for a step that could not be
 * done.
 */
interface DoneType {
    readonly [doneType]: "warning";
}
/** `done(WARNING)`: the step could not be done. */
declare const WARNING: DoneType;

/**
 * Nothing to do: the function is done, noted with `note` when given.
 * @cost 42 CPU, +42 CPU per 32 characters of the note
 */
declare function done(note?: string): null;
/**
 * Nothing can be done, a warning: noted with `why`, and with the condition that
 * led here, as it read. Without `why`, the condition alone.
 * @cost 42 CPU, +42 CPU per 32 characters of `why`
 */
declare function done(type: DoneType, why?: string): null;
