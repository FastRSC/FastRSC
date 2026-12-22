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
    /** @cost 210 CPU */
    readonly id: number;
    /** @cost 210 CPU */
    readonly name: string;
    /**
     * What `itemCommand` can do with it, as the game's menu shows it: "Eat",
     * "Bury"; none when nothing.
     * @cost 210 CPU, +84 CPU per item answered
     */
    readonly commands: readonly C[];
    /**
     * Any number of it takes one slot.
     * @cost 210 CPU
     */
    readonly stackable: boolean;
    /** @cost 210 CPU */
    readonly members: boolean;
    /**
     * Its base price: shops and alchemy reckon from it.
     * @cost 210 CPU
     */
    readonly value: number;
    /**
     * What eating it heals; 0 when it is no food.
     * @cost 210 CPU
     */
    readonly heals: number;
    /** @cost 210 CPU */
    readonly wearable: boolean;
    /**
     * The level of `wieldSkill` wielding it needs; NaN and "" when it is not
     * wearable.
     * @cost 210 CPU
     */
    readonly wieldLevel: number;
    /** @cost 210 CPU */
    readonly wieldSkill: Skill | "";
}

/**
 * An NPC as the game defines it. `C` is its commands: "Pickpocket", Kimchi's
 * "Trade".
 */
interface NpcDef<C extends string = string> {
    readonly [defKind]: "npc";
    /** @cost 210 CPU */
    readonly id: number;
    /** @cost 210 CPU */
    readonly name: string;
    /** @cost 210 CPU, +84 CPU per item answered */
    readonly commands: readonly C[];
    /** @cost 210 CPU */
    readonly combatLevel: number;
    /**
     * The most one of its hits takes.
     * @cost 210 CPU
     */
    readonly maxHit: number;
    /** @cost 210 CPU */
    readonly attack: number;
    /** @cost 210 CPU */
    readonly strength: number;
    /** @cost 210 CPU */
    readonly defense: number;
    /** @cost 210 CPU */
    readonly hits: number;
}

/**
 * Scenery as the game defines it. `C` is its commands: "Chop", "Mine", a
 * fishing spot's "Net" and "Bait".
 */
interface SceneryDef<C extends string = string> {
    readonly [defKind]: "scenery";
    /** @cost 210 CPU */
    readonly id: number;
    /** @cost 210 CPU */
    readonly name: string;
    /** @cost 210 CPU, +84 CPU per item answered */
    readonly commands: readonly C[];
    /**
     * The tiles it stands on, east and south from (x, y), unturned.
     * @cost 210 CPU
     */
    readonly width: number;
    /** @cost 210 CPU */
    readonly height: number;
    /**
     * The level the first command needs to gather (a tree's Woodcut, a rock's
     * Mining, a spot's Fishing); else NaN.
     * @cost 210 CPU
     */
    readonly level: number;
    /**
     * What the first command gathers: a tree's logs, a rock's ore, a spot's
     * fish; none when it gathers nothing.
     * @cost 210 CPU, +84 CPU per item answered
     */
    readonly gives: readonly ItemDef[];
    /**
     * The same, of the second command: a spot's bait fish, a stall's loot (its
     * Thieving level).
     * @cost 210 CPU
     */
    readonly level2: number;
    /** @cost 210 CPU, +84 CPU per item answered */
    readonly gives2: readonly ItemDef[];
}

/**
 * A wall on a tile's edge, a door or a window, as the game defines it. `C` is
 * its commands: a door's "Open".
 */
interface WallDef<C extends string = string> {
    readonly [defKind]: "wall";
    /** @cost 210 CPU */
    readonly id: number;
    /** @cost 210 CPU */
    readonly name: string;
    /** @cost 210 CPU, +84 CPU per item answered */
    readonly commands: readonly C[];
}

interface PrayerDef {
    readonly [defKind]: "prayer";
    /** @cost 210 CPU */
    readonly id: number;
    /** @cost 210 CPU */
    readonly name: string;
    /**
     * The Prayer level it needs.
     * @cost 210 CPU
     */
    readonly level: number;
}

interface SpellDef {
    readonly [defKind]: "spell";
    /** @cost 210 CPU */
    readonly id: number;
    /** @cost 210 CPU */
    readonly name: string;
    /**
     * The Magic level it needs.
     * @cost 210 CPU
     */
    readonly level: number;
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
type OneOrMany<D extends Def> = D | readonly D[];
type Items = OneOrMany<ItemDef>;
type NpcDefs = OneOrMany<NpcDef>;
type SceneryDefs = OneOrMany<SceneryDef>;
type WallDefs = OneOrMany<WallDef>;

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
    /** @cost 210 CPU */
    byId(id: number): D | undefined;
    /** @cost 210 CPU */
    byName(name: N): D;
    /** @cost 210 CPU */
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
    /** @cost 210 CPU */
    readonly x: number;
    /** @cost 210 CPU */
    readonly y: number;
}

/**
 * Something in view. One kept from an earlier tick may have left it since: its
 * distance is then Infinity, its other numbers NaN, and a command on it warns
 * that it is gone. Look it up again to see.
 */
interface Seen {
    /** @cost 210 CPU */
    readonly x: number;
    /** @cost 210 CPU */
    readonly y: number;
    /**
     * In tiles, the larger of the two axes.
     * @cost 210 CPU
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
    /** @cost 210 CPU */
    readonly def: D;
}

/** A wall by its tile and edge, read as `Scenery` is. */
interface Wall<D extends WallDef = WallDef> extends Seen {
    /** @cost 210 CPU */
    readonly def: D;
}

interface Npc<D extends NpcDef = NpcDef> extends Seen {
    /** @cost 210 CPU */
    readonly def: D;
    /**
     * The server's number for it, the same after it respawns and after the
     * server restarts: a list of them names a group to hunt
     * (`bot.nearestNpc(NpcId.GOBLIN_LVL7, {index: camp})`), which a script
     * may keep or another bot read; `bot.npc(index)` looks one up.
     * @cost 210 CPU
     */
    readonly index: number;
    /** @cost 210 CPU */
    readonly inCombat: boolean;
    /**
     * While its health bar shows, in a fight; else NaN.
     * @cost 210 CPU
     */
    readonly hitsPercent: number;
    /**
     * It would see a thief on the tile: the game's own sight, which a tile a
     * scenery or the ground fills stops, a wall, a diagonal one too, not. A
     * stall's owner within 7 tiles and its guard within 4 catch a thief they
     * see, 3 ticks after the click.
     * @cost 210 CPU
     */
    sees(x: number, y: number): boolean;
    /**
     * What its shop asks for `item` at its usual stock, as the bot saw it last;
     * NaN when it keeps no such shop, the shop no such item, or the bot has not
     * seen it.
     * @cost 378 CPU
     */
    shopPrice(item: ItemDef): number;
}

/** A group of `bot.seenBy`'s options. */
interface SeenByOptions {
    npcIds?: NpcDefs;
    npcs?: readonly Npc[];
    range?: number;
}

interface Player extends Seen {
    /** @cost 210 CPU */
    readonly name: string;
    /** @cost 210 CPU */
    readonly combatLevel: number;
}

interface GroundItem<D extends ItemDef = ItemDef> extends Seen {
    /** @cost 210 CPU */
    readonly def: D;
    /** @cost 210 CPU */
    readonly amount: number;
}

/** A slot of the inventory. */
/**
 * An item the bot holds: in an inventory slot, or in the equipment tab of a
 * world that has one.
 */
interface InventoryItem<D extends ItemDef = ItemDef> {
    /** @cost 210 CPU */
    readonly def: D;
    /** @cost 210 CPU */
    readonly amount: number;
    /** @cost 378 CPU */
    readonly worn: boolean;
}

/**
 * A player's request to trade with the bot. `bot.tradeWith` the player
 * answers it.
 */
interface TradeRequest {
    /** @cost 210 CPU */
    readonly name: string;
    /**
     * The tick it came on; undefined once it is no longer kept.
     * @cost 210 CPU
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
    /**
     * The other player's: as the bot sees it on the offer screen, "" when out
     * of view; as the confirm screen names it.
     * @cost 210 CPU
     */
    readonly name: string;
    /** @cost 210 CPU */
    readonly screen: "offer" | "confirm" | "";
    /**
     * What the other player offers, in their offer's order.
     * @cost 378 CPU, +84 CPU per item answered
     */
    readonly theirs: readonly TradeItem[];
    /**
     * What the bot offers, as the game last showed it.
     * @cost 378 CPU, +84 CPU per item answered
     */
    readonly ours: readonly TradeItem[];
    /**
     * The bot accepted this screen, as its client shows it: from its accept
     * until either offer changes.
     * @cost 210 CPU
     */
    readonly accepted: boolean;
    /**
     * The other player accepted the offer screen. The game never tells the
     * other's confirm: false on the confirm screen.
     * @cost 210 CPU
     */
    readonly theyAccepted: boolean;
}

/** An item in a trade offer: a stack, or one of an item that does not stack. */
interface TradeItem<D extends ItemDef = ItemDef> {
    /** @cost 210 CPU */
    readonly def: D;
    /** @cost 210 CPU */
    readonly amount: number;
}

/** A private message to the bot. */
interface PrivateMessage {
    /**
     * Who sent it.
     * @cost 210 CPU
     */
    readonly name: string;
    /**
     * Its text, its colour codes left out.
     * @cost 210 CPU
     */
    readonly text: string;
}

/**
 * The next step of a route (`bot.route`): what to send now to go on along
 * it, as the bot sees the world this tick, and when it arrives.
 * `walk` walks on along it, opening the door ahead with it; `interact`,
 * `talk`, `use`, `cast` and `itemCommand` take a door, stairs, a ladder or
 * another crossing, and `equip`, `unequip` and `answer` the rest of its
 * crossing: an item its gate wants worn put on, one taken off for its use,
 * its menus answered. `npcBlocking`
 * names an NPC in the way with no short walk round it, and sends nothing. `wait`
 * sends nothing while a crossing goes on or the way ahead is held.
 */
type RouteStep =
    | RouteWalk
    | RouteNpcBlocking
    | RouteInteract
    | RouteTalk
    | RouteUse
    | RouteEquip
    | RouteUnequip
    | RouteAnswer
    | RouteCast
    | RouteItemCommand
    | RouteWait;

interface RouteStepOf<K extends string> {
    /** @cost 210 CPU */
    readonly kind: K;
    /**
     * The tick the bot comes to the tile, walking a tile a tick: by the
     * cheapest route, which may take a longer way round danger. The same
     * while it keeps pace. Undefined while the route is still being planned
     * (its step a wait): a bot's planning each tick is bounded, and a long
     * route takes a few.
     * @cost 1,050 CPU; 504 CPU asked again this tick
     */
    readonly arrives: Tick | undefined;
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
     * @cost 210 CPU, +84 CPU per item answered
     */
    readonly tiles: readonly Tile[];
    /**
     * The last of them.
     * @cost 210 CPU
     */
    readonly x: number;
    /** @cost 210 CPU */
    readonly y: number;
    /** @cost 210 CPU */
    readonly door: Scenery | Wall | undefined;
    /**
     * The door's command that opens it; "" for no door.
     * @cost 210 CPU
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
    /** @cost 210 CPU */
    readonly npc: Npc;
    /** @cost 210 CPU */
    readonly def: NpcDef;
}

/** `bot.interact(step.target, step.command)`: a door, a gate, stairs. */
interface RouteInteract extends RouteStepOf<"interact"> {
    /** @cost 210 CPU */
    readonly target: Scenery | Wall | Npc;
    /** @cost 210 CPU */
    readonly command: string;
}

/** `bot.talkTo(step.npc)`: a crossing's NPC. */
interface RouteTalk extends RouteStepOf<"talk"> {
    /** @cost 210 CPU */
    readonly npc: Npc;
}

/** `bot.use(step.item, step.on)`: an item a crossing takes used on it. */
interface RouteUse extends RouteStepOf<"use"> {
    /** @cost 378 CPU */
    readonly item: InventoryItem;
    /** @cost 210 CPU */
    readonly on: Scenery | Wall | Npc;
}

/** `bot.equip(step.item)`: what a crossing's gate wants worn. */
interface RouteEquip extends RouteStepOf<"equip"> {
    /** @cost 378 CPU */
    readonly item: InventoryItem;
}

/** `bot.unequip(step.item)`: a worn item a crossing uses from the pack. */
interface RouteUnequip extends RouteStepOf<"unequip"> {
    /** @cost 378 CPU */
    readonly item: InventoryItem;
}

/** `bot.answer(step.option)`: a crossing's menu. */
interface RouteAnswer extends RouteStepOf<"answer"> {
    /** @cost 210 CPU */
    readonly option: number;
}

/**
 * `bot.cast(step.spell, step.on)`, or `bot.cast(step.spell)` with no `on`: a
 * crossing's spell, on scenery or on the bot itself.
 */
interface RouteCast extends RouteStepOf<"cast"> {
    /** @cost 210 CPU */
    readonly spell: SpellDef;
    /** @cost 210 CPU */
    readonly on: Scenery | undefined;
}

/** `bot.itemCommand(step.item, step.command)`: a crossing's item command. */
interface RouteItemCommand extends RouteStepOf<"itemCommand"> {
    /** @cost 378 CPU */
    readonly item: InventoryItem;
    /** @cost 210 CPU */
    readonly command: string;
}

/** Nothing to send: a crossing goes on. */
type RouteWait = RouteStepOf<"wait">;

/** One packet, made by a command. Nothing is sent until `onTick` returns it. */
interface Command {
    readonly command: string;
}

/**
 * What a function returns: a command; several, sent in order in the same tick
 * (at most 4); or nothing to send, as `done()` returns. Nothing is null, so
 * `a() ?? b()` is a when it acts, else b.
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
     * @cost 210 CPU
     */
    readonly realm: Realm;
    /**
     * The game tick.
     * @cost 210 CPU
     */
    readonly now: Tick;
    /**
     * A tick's length, in ms, by the world's rules: 640 on Radium, 430 on
     * Kimchi.
     * @cost 210 CPU
     */
    readonly tickMs: number;
    /**
     * The ticks from the game's warning that the bot stands still too long
     * ("Please move to a new area") to its logout, unless it moves.
     * @cost 210 CPU
     */
    readonly idleTimeOut: number;
    /**
     * The tick the game logs the bot out for standing still: warned since it
     * last moved, `idleTimeOut` ticks after the warning. Undefined when not
     * warned, or once it moved.
     * @cost 210 CPU
     */
    readonly idleLogoutAt: Tick | undefined;
    /**
     * A fight's ticks count towards that logout; where they do not, a fight
     * holds it off.
     * @cost 210 CPU
     */
    readonly idleInFights: boolean;
    /** @cost 210 CPU */
    readonly x: number;
    /** @cost 210 CPU */
    readonly y: number;
    /**
     * The skill's level now: drained, boosted, or Hits as hit.
     * @cost 210 CPU
     */
    level(skill: Skill): number;
    /**
     * The skill's level from experience.
     * @cost 210 CPU
     */
    maxLevel(skill: Skill): number;
    /**
     * The skill's experience, as the stats menu shows it: whole.
     * @cost 210 CPU
     */
    xp(skill: Skill): number;
    /** @cost 210 CPU */
    readonly combatLevel: number;
    /**
     * The quest's stage: 0 not started, -1 complete, else as far as the bot
     * got (hover the quest's name for what each means). NaN for a quest the
     * game has not listed for the bot: before its login's list, or Kimchi's
     * own on Radium.
     * @cost 546 CPU; 504 CPU asked again this tick
     */
    questStage(quest: QuestName): number;
    /** @cost 210 CPU */
    readonly questPoints: number;
    /**
     * The bonus of what the bot wears, as the stats menu shows it.
     * @cost 210 CPU
     */
    equipmentStat(stat: EquipmentStat): number;
    /**
     * The NPCs the bot has killed, as the game's kill counter shows them.
     * @cost 210 CPU
     */
    readonly kills: number;
    /**
     * From 0 to 100: at 100 the game lets it gather nothing more. Asleep, the
     * sleep screen's, falling.
     * @cost 210 CPU
     */
    readonly fatigue: number;
    /**
     * The sleep screen is open: a bed or a sleeping bag's. `bot.answerSleep()`
     * ends it, best once fatigue is 0.
     * @cost 210 CPU
     */
    readonly sleeping: boolean;
    /**
     * In a fight: the game shows the fight. It still shows it on the tick the
     * bot's opponent dies, which the game ends before it reads the bot's next
     * clicks: `bot.opponent`, undefined by then, tells that tick from a fight.
     * @cost 210 CPU
     */
    readonly inCombat: boolean;
    /**
     * The NPC the bot fights: the one on its tile in a fight; undefined out of
     * one, and from the tick it dies, while `bot.inCombat` is still true that
     * tick.
     * @cost 210 CPU
     */
    readonly opponent: Npc | undefined;
    /**
     * The player the bot fights; undefined when it fights none.
     * @cost 210 CPU
     */
    readonly playerOpponent: Player | undefined;
    /**
     * The opponent's swings at the bot this fight, misses too; 0 out of one.
     * The game lets it walk away after 3.
     * @cost 210 CPU
     */
    readonly combatRounds: number;
    /** @cost 210 CPU */
    readonly combatStyle: CombatStyle;
    /**
     * The prayer is on.
     * @cost 210 CPU
     */
    prayer(prayer: PrayerDef): boolean;
    /**
     * The tick its tile last changed.
     * @cost 210 CPU
     */
    readonly movedAt: Tick;
    /**
     * A walk the bot sent is not finished.
     * @cost 210 CPU
     */
    readonly walking: boolean;
    /**
     * A walk of 40 steps at most on the game's map takes the bot to the tile,
     * or next to it when something stands on it.
     * @cost 1,050 CPU + the search's work; 504 CPU asked again this tick
     */
    reachable(x: number, y: number): boolean;
    /**
     * Something stands on the tile that nothing walks onto: a tree, a rock, a
     * stall, water.
     * @cost 210 CPU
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
     * @cost 1,050 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42
     * CPU per thing in them, +42 CPU per NPC in view and group of options, +42
     * CPU per tile and NPC that passes them, +126 CPU per sight walk, +84 CPU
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
     * @cost 1,050 CPU, +336 CPU per tile, +42 CPU per cell of 8 tiles read (25
     * at most) and +42 CPU per thing in them, +42 CPU per NPC in view and group
     * of options, +42 CPU per tile and NPC that passes them, +126 CPU per sight
     * walk, +84 CPU per item of a list given; 504 CPU asked again this tick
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
     * @cost 1,050 CPU when following its route, asked again this tick, or where
     * it stood when it answered no route; 21,210 CPU when it steps, plus the
     * walker's work in the step (its near walk and the route it reads), up to
     * ~366,700 CPU; 500,000 CPU when it plans a new route, one a tick (another
     * tile that needs one that tick, or one the bucket does not cover, waits at
     * 21,210 CPU); never more than 500,000 CPU a call. A tile a near walk of 40
     * steps reaches needs no new route.
     */
    route(x: number, y: number): RouteStep | undefined;
    /**
     * A batched action's progress bar shows: chopping, mining. A command sent
     * meanwhile is ignored; a walk ends it.
     * @cost 210 CPU
     */
    readonly batching: boolean;
    /** @cost 210 CPU */
    readonly deaths: number;
    /**
     * The server messages that came since the last tick, in order, their colour
     * codes left out: no player's line, global chat's neither.
     * @cost 1,050 CPU, +84 CPU per item answered; 504 CPU asked again this tick
     */
    readonly messages: readonly string[];
    /**
     * The tick the latest of the last 200 server messages holding the text came
     * on, matched whatever the case; undefined for none.
     * `bot.heardAt(text)?.after(50).isAfter(bot.now)`: it came in the last 50
     * ticks.
     * @cost 1,050 CPU; 504 CPU asked again this tick
     */
    heardAt(text: string): Tick | undefined;
    /**
     * The private messages that came since the last tick, in order; global
     * chat's are none of them.
     * @cost 1,050 CPU, +84 CPU per item answered; 504 CPU asked again this tick
     */
    readonly privateMessages: readonly PrivateMessage[];
    /**
     * The players' requests to trade with the bot, each player's latest, the
     * oldest first: those of the last 100 ticks since a trade window last
     * opened, 16 at most.
     * @cost 378 CPU, +84 CPU per item answered
     */
    readonly tradeRequests: readonly TradeRequest[];
    /**
     * The open trade; undefined when none is open.
     * @cost 210 CPU
     */
    readonly tradeWindow: TradeWindow | undefined;
    /**
     * The CPU this tick may spend. A CPU is about a third of a nanosecond of
     * the reference machine's work, whatever machine runs the bot. A bot earns
     * 125,000 CPU a tick it runs, into a bucket that holds 1,000,000 CPU, a new
     * character's full; a tick spends what the bucket holds, 1,000,000 CPU at
     * most, its routes too. A tick that would spend more is stopped and undone,
     * and the bot sits out until its bucket holds 1,000,000 CPU; stopped again
     * then, the script stops. Neither method wakes the script, but `remaining`
     * when its answer changes.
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
     * off or written, as it is saved; a Set or Map of a memory cleared, +504
     * CPU and +42 CPU per 16 bytes it held, as it is saved again; a value put
     * in, +294 CPU per object it moves in and +42 CPU per item; one of another
     * memory, copied first, +672 CPU per object and +42 CPU per item
     */
    readonly memory: Memory;
    /**
     * What the user's bots on this world share. A change is there at once for
     * the bots that run after it: bots run one at a time. See `Memory`.
     * @cost 42 CPU; its objects as bot.memory's
     */
    readonly worldMemory: Memory;
    /**
     * What the user's bots share on every world. See `UserMemory`.
     * @cost 42 CPU
     */
    readonly userMemory: UserMemory;
    /**
     * The `bot.memory` of the user's bot of the name running on this world,
     * itself: read and written as it is now. Undefined for none.
     * @cost 168 CPU, +42 CPU per 32 characters of the name; its objects as
     * bot.memory's
     */
    botMemory(name: string): Memory | undefined;

    /**
     * The 30 slots' items, in order: on a world with an equipment tab, not what
     * is worn.
     * @cost 378 CPU, +84 CPU per item answered
     */
    readonly inventory: readonly InventoryItem[];
    /** @cost 210 CPU */
    readonly freeSlots: number;
    /**
     * What the bot wears: the inventory's worn items or, on a world with an
     * equipment tab (Kimchi), the tab's, which take no slot.
     * @cost 378 CPU, +84 CPU per item answered
     */
    readonly worn: readonly InventoryItem[];
    /**
     * The first of `items` the bot holds: in the inventory, then the equipment
     * tab where there is one. With `worn`, one worn or not:
     * `bot.item(ItemId.IRON_AXE, {worn: false})`, a carried one, the one to
     * drop, use, sell or bank. Undefined when it holds none.
     * @cost 378 CPU, +84 CPU per def in a list given
     */
    item<D extends ItemDef>(
        items: OneOrMany<D>,
        options?: {worn?: boolean},
    ): InventoryItem<D> | undefined;
    /**
     * How many of `items` the bot holds, worn ones too; coins as their amount.
     * With `worn`, only those worn, or only those not:
     * `bot.count(logs, {worn: false})`, the inventory's unworn ones.
     * @cost 378 CPU, +84 CPU per def in a list given
     */
    count(items: Items, options?: {worn?: boolean}): number;
    /**
     * Whether the bot wears one of `items`.
     * @cost 378 CPU, +84 CPU per def in a list given
     */
    wearing(items: Items): boolean;

    /**
     * The scenery the server shows the bot, of `defs` when given: that in the
     * 5 by 5 cells of 8 tiles round its own. In the cells' order, by y then x,
     * both rising; in a cell by tile, the same way.
     * @cost 294 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +84 CPU per item answered, +84 CPU per def in a list
     * given
     */
    scenery<D extends SceneryDef = SceneryDef>(
        defs?: OneOrMany<D>,
    ): readonly Scenery<D>[];
    /**
     * The walls in the cells `scenery` reads, of `defs` when given, in its
     * order, a tile's by their place: its north edge, its west edge, then
     * across it.
     * @cost 294 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +84 CPU per item answered, +84 CPU per def in a list
     * given
     */
    walls<D extends WallDef = WallDef>(defs?: OneOrMany<D>): readonly Wall<D>[];
    /**
     * The NPCs within 15 tiles, by `dx² + dy² < 256`, of `defs` when given: in
     * the order of the cells they stand in, as `scenery`'s, in a cell by
     * index.
     * @cost 294 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +84 CPU per item answered, +84 CPU per def in a list
     * given
     */
    npcs<D extends NpcDef = NpcDef>(defs?: OneOrMany<D>): readonly Npc<D>[];
    /**
     * The NPCs of these server indices (`npc.index`) in view, in the order
     * given.
     * @cost 294 CPU, +84 CPU per index given and per item answered
     */
    npcs(indices: readonly number[]): readonly Npc[];
    /**
     * The other players within 15 tiles, as `npcs`; in a cell by name.
     * @cost 294 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +84 CPU per item answered
     */
    players(): readonly Player[];
    /**
     * The other players of these names in view, in the order given.
     * @cost 294 CPU, +84 CPU per name given and per item answered
     */
    players(names: readonly string[]): readonly Player[];
    /**
     * The ground items in the cells `scenery` reads, of `items` when given, in
     * its order, a tile's by id. Another player's drop or loot shows once the
     * server shows it to all, 100 ticks after it fell.
     * @cost 294 CPU, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them, +84 CPU per item answered, +84 CPU per def in a list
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
     * @cost 1,050 CPU, +167 CPU per scenery of `defs` in view, +209 CPU per one
     * near enough that its distances are read, +250 CPU per tile of the walk to
     * the nearest, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them; 672 CPU asked again this tick, +84 CPU per def in a
     * list given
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
     * @cost 1,050 CPU, +167 CPU per wall of `defs` in view, +209 CPU per one
     * near enough that its distances are read, +250 CPU per tile of the walk to
     * the nearest, +42 CPU per cell of 8 tiles read (25 at most) and +42 CPU
     * per thing in them; 672 CPU asked again this tick, +84 CPU per def in a
     * list given
     */
    nearestWall<D extends WallDef>(
        defs: OneOrMany<D>,
        options?: {command?: CommandOf<D>},
    ): Wall<D> | undefined;
    /**
     * @cost 1,050 CPU + the search's work, which grows with the distance it
     * searches (~126,500 CPU for a whole 40-step search), +42 CPU per cell of 8
     * tiles read (25 at most) and +42 CPU per thing in them; 672 CPU asked
     * again this tick, +84 CPU per def in a list given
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
     * @cost 1,050 CPU + the search's work, which grows with the distance it
     * searches (~126,500 CPU for a whole 40-step search), +42 CPU per cell of 8
     * tiles read (25 at most) and +42 CPU per thing in them; 672 CPU asked
     * again this tick, +84 CPU per def in a list given
     */
    nearestGroundItem<D extends ItemDef>(
        items: OneOrMany<D>,
    ): GroundItem<D> | undefined;
    /**
     * Of the players within 15 tiles, the one the bot walks the fewest steps to
     * fight from, 40 at most, as `nearestNpc` picks. Undefined when it can get
     * to none.
     * @cost 1,050 CPU + the search's work, which grows with the distance it
     * searches (~126,500 CPU for a whole 40-step search), +42 CPU per cell of 8
     * tiles read (25 at most) and +42 CPU per thing in them; 672 CPU asked
     * again this tick
     */
    readonly nearestPlayer: Player | undefined;
    /**
     * The scenery that stands on the tile, from any tile of it, of `defs` when
     * given; undefined when none does. In view, as the bot sees it; outside,
     * as the map places it. The server keeps one scenery a tile; where
     * footprints overlap, the one whose own tile it is, else the first in
     * `scenery`'s order.
     * @cost 546 CPU, +42 CPU per thing on the tile, +84 CPU per def in a list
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
     * @cost 546 CPU, +42 CPU per thing on the tile, +84 CPU per item answered,
     * +84 CPU per def in a list given; 504 CPU asked again this tick
     */
    wallsAt<D extends WallDef = WallDef>(
        x: number,
        y: number,
        defs?: OneOrMany<D>,
    ): readonly Wall<D>[];
    /**
     * The NPCs in view on the tile, of `defs` when given, by index.
     * @cost 546 CPU, +42 CPU per thing on the tile, +84 CPU per item answered,
     * +84 CPU per def in a list given; 504 CPU asked again this tick
     */
    npcsAt<D extends NpcDef = NpcDef>(
        x: number,
        y: number,
        defs?: OneOrMany<D>,
    ): readonly Npc<D>[];
    /**
     * The ground items in view on the tile, of `items` when given, by id.
     * @cost 546 CPU, +42 CPU per thing on the tile, +84 CPU per item answered,
     * +84 CPU per def in a list given; 504 CPU asked again this tick
     */
    groundItemsAt<D extends ItemDef = ItemDef>(
        x: number,
        y: number,
        items?: OneOrMany<D>,
    ): readonly GroundItem<D>[];
    /**
     * The other players in view on the tile, by name.
     * @cost 546 CPU, +42 CPU per thing on the tile, +84 CPU per item answered;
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
     * @cost 378 CPU, +84 CPU per item answered
     */
    readonly menu: readonly string[];
    /** @cost 210 CPU */
    readonly bankOpen: boolean;
    /**
     * How many of `items` the bank holds, as it showed when it was last open,
     * in this session or one before; NaN when it never was.
     * @cost 378 CPU, +84 CPU per def in a list given
     */
    banked(items: Items): number;
    /** @cost 210 CPU */
    readonly shopOpen: boolean;
    /**
     * The open shop's stock of `item`; 0 when it has none or no shop is open.
     * @cost 378 CPU
     */
    shopStock(item: ItemDef): number;
    /**
     * What the open shop asks for `item`; NaN when it sells none or no shop is
     * open.
     * @cost 378 CPU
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
     * @cost 4,494 CPU, +84 CPU per tile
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
     * is given: on a world with an equipment tab.
     * @cost 1,890 CPU
     */
    depositWorn(item?: InventoryItem): Action;
    /**
     * Wears the item straight from the open bank: on a world with an equipment
     * tab.
     * @cost 1,890 CPU
     */
    equipFromBank(item: ItemDef): Action;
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
     * Takes `amount` of the item out of the open bank.
     * @cost 2,730 CPU
     */
    withdraw(item: ItemDef, amount: number): Action;
    /**
     * Puts `amount` of the item in the open bank.
     * @cost 3,234 CPU
     */
    deposit(item: ItemDef, amount: number): Action;
    /** @cost 882 CPU */
    closeBank(): Action;
    /**
     * Buys one of the item from the open shop.
     * @cost 3,234 CPU
     */
    buy(item: ItemDef): Action;
    /**
     * Sells one of the item to the open shop.
     * @cost 3,234 CPU
     */
    sell(item: ItemDef): Action;
    /** @cost 882 CPU */
    closeShop(): Action;
    /**
     * Logs out. The script stands logged out, its variables kept; Run logs
     * the bot in again and the script runs on.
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
     * characters. It reaches them only if they are on the bot's friend list,
     * and their privacy lets it.
     * @cost 1,890 CPU
     */
    privateMessage(name: string, text: string): Action;
    /**
     * Stops the bot, showing `why`.
     * @cost 882 CPU
     */
    stop(why: string): Command;
}

declare const bot: Bot;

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
 * A memory, `bot.memory`, `bot.worldMemory` or `bot.botMemory(name)`: an
 * object, its fields read, set and deleted as any object's (`m.x`, `m[key]`,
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
