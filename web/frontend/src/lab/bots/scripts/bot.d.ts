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
    /** @cost 70 mCPU */
    readonly id: number;
    /** @cost 70 mCPU */
    readonly name: string;
    /**
     * What `itemCommand` can do with it, as the game's menu shows it: "Eat",
     * "Bury"; none when nothing.
     * @cost 70 mCPU, +28 mCPU per item answered
     */
    readonly commands: readonly C[];
    /**
     * Any number of it takes one slot.
     * @cost 70 mCPU
     */
    readonly stackable: boolean;
    /** @cost 70 mCPU */
    readonly members: boolean;
    /**
     * Its base price: shops and alchemy reckon from it.
     * @cost 70 mCPU
     */
    readonly value: number;
    /**
     * What eating it heals; 0 when it is no food.
     * @cost 70 mCPU
     */
    readonly heals: number;
    /** @cost 70 mCPU */
    readonly wearable: boolean;
    /**
     * The level of `wieldSkill` wielding it needs; NaN and "" when it is not
     * wearable.
     * @cost 70 mCPU
     */
    readonly wieldLevel: number;
    /** @cost 70 mCPU */
    readonly wieldSkill: Skill | "";
}

/**
 * An NPC as the game defines it. `C` is its commands: "Pickpocket", Kimchi's
 * "Trade".
 */
interface NpcDef<C extends string = string> {
    readonly [defKind]: "npc";
    /** @cost 70 mCPU */
    readonly id: number;
    /** @cost 70 mCPU */
    readonly name: string;
    /** @cost 70 mCPU, +28 mCPU per item answered */
    readonly commands: readonly C[];
    /** @cost 70 mCPU */
    readonly combatLevel: number;
    /**
     * The most one of its hits takes.
     * @cost 70 mCPU
     */
    readonly maxHit: number;
    /** @cost 70 mCPU */
    readonly attack: number;
    /** @cost 70 mCPU */
    readonly strength: number;
    /** @cost 70 mCPU */
    readonly defense: number;
    /** @cost 70 mCPU */
    readonly hits: number;
}

/**
 * Scenery as the game defines it. `C` is its commands: "Chop", "Mine", a
 * fishing spot's "Net" and "Bait".
 */
interface SceneryDef<C extends string = string> {
    readonly [defKind]: "scenery";
    /** @cost 70 mCPU */
    readonly id: number;
    /** @cost 70 mCPU */
    readonly name: string;
    /** @cost 70 mCPU, +28 mCPU per item answered */
    readonly commands: readonly C[];
    /**
     * The tiles it stands on, east and south from (x, y), unturned.
     * @cost 70 mCPU
     */
    readonly width: number;
    /** @cost 70 mCPU */
    readonly height: number;
    /**
     * The level the first command needs to gather (a tree's Woodcut, a rock's
     * Mining, a spot's Fishing); else NaN.
     * @cost 70 mCPU
     */
    readonly level: number;
    /**
     * What the first command gathers: a tree's logs, a rock's ore, a spot's
     * fish; none when it gathers nothing.
     * @cost 70 mCPU, +28 mCPU per item answered
     */
    readonly gives: readonly ItemDef[];
    /**
     * The same, of the second command: a spot's bait fish, a stall's loot (its
     * Thieving level).
     * @cost 70 mCPU
     */
    readonly level2: number;
    /** @cost 70 mCPU, +28 mCPU per item answered */
    readonly gives2: readonly ItemDef[];
}

/**
 * A wall on a tile's edge, a door or a window, as the game defines it. `C` is
 * its commands: a door's "Open".
 */
interface WallDef<C extends string = string> {
    readonly [defKind]: "wall";
    /** @cost 70 mCPU */
    readonly id: number;
    /** @cost 70 mCPU */
    readonly name: string;
    /** @cost 70 mCPU, +28 mCPU per item answered */
    readonly commands: readonly C[];
}

interface PrayerDef {
    readonly [defKind]: "prayer";
    /** @cost 70 mCPU */
    readonly id: number;
    /** @cost 70 mCPU */
    readonly name: string;
    /**
     * The Prayer level it needs.
     * @cost 70 mCPU
     */
    readonly level: number;
}

interface SpellDef {
    readonly [defKind]: "spell";
    /** @cost 70 mCPU */
    readonly id: number;
    /** @cost 70 mCPU */
    readonly name: string;
    /**
     * The Magic level it needs.
     * @cost 70 mCPU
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
 * @cost 14 mCPU
 */
declare function list<D extends Def>(defs: OneOrMany<D>): readonly D[];

/**
 * A kind's defs, by id or by name; undefined when no def has it. A name several
 * defs share is refused, listing them: name one by its constant. A def the
 * realm the bot runs on does not have is still a def: what uses it stops the
 * bot, naming it.
 */
interface Defs<D, N extends string> {
    /** @cost 70 mCPU */
    byId(id: number): D | undefined;
    /** @cost 70 mCPU */
    byName(name: N): D;
    /** @cost 70 mCPU */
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
    /** @cost 70 mCPU */
    readonly x: number;
    /** @cost 70 mCPU */
    readonly y: number;
}

/**
 * Something in view. One kept from an earlier tick may have left it since: its
 * distance is then Infinity, its other numbers NaN, and a command on it warns
 * that it is gone. Look it up again to see.
 */
interface Seen {
    /** @cost 70 mCPU */
    readonly x: number;
    /** @cost 70 mCPU */
    readonly y: number;
    /**
     * In tiles, the larger of the two axes.
     * @cost 70 mCPU
     */
    readonly distance: number;
}

interface Scenery<D extends SceneryDef = SceneryDef> extends Seen {
    /** @cost 70 mCPU */
    readonly def: D;
}

interface Wall<D extends WallDef = WallDef> extends Seen {
    /** @cost 70 mCPU */
    readonly def: D;
}

interface Npc<D extends NpcDef = NpcDef> extends Seen {
    /** @cost 70 mCPU */
    readonly def: D;
    /**
     * The server's number for it, the same after it respawns and after the
     * server restarts: a list of them names a group to hunt
     * (`bot.nearestNpc(NpcId.GOBLIN_LVL7, {index: camp})`), which a script
     * may keep or another bot read; `bot.npc(index)` looks one up.
     * @cost 70 mCPU
     */
    readonly index: number;
    /** @cost 70 mCPU */
    readonly inCombat: boolean;
    /**
     * While its health bar shows, in a fight; else NaN.
     * @cost 70 mCPU
     */
    readonly hitsPercent: number;
    /**
     * It would see a thief on the tile: the game's own sight, which a tile a
     * scenery or the ground fills stops, a wall, a diagonal one too, not. A
     * stall's owner within 7 tiles and its guard within 4 catch a thief they
     * see, 3 ticks after the click.
     * @cost 70 mCPU
     */
    sees(x: number, y: number): boolean;
    /**
     * What its shop asks for `item` at its usual stock, as the bot saw it last;
     * NaN when it keeps no such shop, the shop no such item, or the bot has not
     * seen it.
     * @cost 126 mCPU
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
    /** @cost 70 mCPU */
    readonly name: string;
    /** @cost 70 mCPU */
    readonly combatLevel: number;
}

interface GroundItem<D extends ItemDef = ItemDef> extends Seen {
    /** @cost 70 mCPU */
    readonly def: D;
    /** @cost 70 mCPU */
    readonly amount: number;
}

/** A slot of the inventory. */
/**
 * An item the bot holds: in an inventory slot, or in the equipment tab of a
 * world that has one.
 */
interface InventoryItem<D extends ItemDef = ItemDef> {
    /** @cost 70 mCPU */
    readonly def: D;
    /** @cost 70 mCPU */
    readonly amount: number;
    /** @cost 126 mCPU */
    readonly worn: boolean;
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
    /** @cost 70 mCPU */
    readonly kind: K;
    /**
     * The tick the bot comes to the tile, walking a tile a tick: by the
     * cheapest route, which may take a longer way round danger. The same
     * while it keeps pace. Undefined while the route is still being planned
     * (its step a wait): a bot's planning each tick is bounded, and a long
     * route takes a few.
     * @cost 350 mCPU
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
     * @cost 14 mCPU
     */
    isAfter(t: Tick): boolean;
    /**
     * It comes earlier than `t`.
     * @cost 14 mCPU
     */
    isBefore(t: Tick): boolean;
    /**
     * It is `t`.
     * @cost 14 mCPU
     */
    is(t: Tick): boolean;
    /**
     * The tick `n` ticks later; `n` whole, 0 or more.
     * @cost 14 mCPU
     */
    after(n: number): Tick;
    /**
     * The tick `n` ticks earlier; `n` whole, 0 or more.
     * @cost 14 mCPU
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
     * @cost 70 mCPU, +28 mCPU per item answered
     */
    readonly tiles: readonly Tile[];
    /**
     * The last of them.
     * @cost 70 mCPU
     */
    readonly x: number;
    /** @cost 70 mCPU */
    readonly y: number;
    /** @cost 70 mCPU */
    readonly door: Scenery | Wall | undefined;
    /**
     * The door's command that opens it; "" for no door.
     * @cost 70 mCPU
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
    /** @cost 70 mCPU */
    readonly npc: Npc;
    /** @cost 70 mCPU */
    readonly def: NpcDef;
}

/** `bot.interact(step.target, step.command)`: a door, a gate, stairs. */
interface RouteInteract extends RouteStepOf<"interact"> {
    /** @cost 70 mCPU */
    readonly target: Scenery | Wall | Npc;
    /** @cost 70 mCPU */
    readonly command: string;
}

/** `bot.talkTo(step.npc)`: a crossing's NPC. */
interface RouteTalk extends RouteStepOf<"talk"> {
    /** @cost 70 mCPU */
    readonly npc: Npc;
}

/** `bot.use(step.item, step.on)`: an item a crossing takes used on it. */
interface RouteUse extends RouteStepOf<"use"> {
    /** @cost 126 mCPU */
    readonly item: InventoryItem;
    /** @cost 70 mCPU */
    readonly on: Scenery | Wall | Npc;
}

/** `bot.equip(step.item)`: what a crossing's gate wants worn. */
interface RouteEquip extends RouteStepOf<"equip"> {
    /** @cost 126 mCPU */
    readonly item: InventoryItem;
}

/** `bot.unequip(step.item)`: a worn item a crossing uses from the pack. */
interface RouteUnequip extends RouteStepOf<"unequip"> {
    /** @cost 126 mCPU */
    readonly item: InventoryItem;
}

/** `bot.answer(step.option)`: a crossing's menu. */
interface RouteAnswer extends RouteStepOf<"answer"> {
    /** @cost 70 mCPU */
    readonly option: number;
}

/**
 * `bot.cast(step.spell, step.on)`, or `bot.cast(step.spell)` with no `on`: a
 * crossing's spell, on scenery or on the bot itself.
 */
interface RouteCast extends RouteStepOf<"cast"> {
    /** @cost 70 mCPU */
    readonly spell: SpellDef;
    /** @cost 70 mCPU */
    readonly on: Scenery | undefined;
}

/** `bot.itemCommand(step.item, step.command)`: a crossing's item command. */
interface RouteItemCommand extends RouteStepOf<"itemCommand"> {
    /** @cost 126 mCPU */
    readonly item: InventoryItem;
    /** @cost 70 mCPU */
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
     * @cost 70 mCPU
     */
    readonly realm: Realm;
    /**
     * The game tick.
     * @cost 70 mCPU
     */
    readonly now: Tick;
    /**
     * A tick's length, in ms, by the world's rules: 640 on Radium, 430 on
     * Kimchi.
     * @cost 70 mCPU
     */
    readonly tickMs: number;
    /**
     * The ticks from the game's warning that the bot stands still too long
     * ("Please move to a new area") to its logout, unless it moves.
     * @cost 70 mCPU
     */
    readonly idleTimeOut: number;
    /**
     * The tick the game logs the bot out for standing still: warned since it
     * last moved, `idleTimeOut` ticks after the warning. Undefined when not
     * warned, or once it moved.
     * @cost 70 mCPU
     */
    readonly idleLogoutAt: Tick | undefined;
    /**
     * A fight's ticks count towards that logout; where they do not, a fight
     * holds it off.
     * @cost 70 mCPU
     */
    readonly idleInFights: boolean;
    /** @cost 70 mCPU */
    readonly x: number;
    /** @cost 70 mCPU */
    readonly y: number;
    /**
     * The skill's level now: drained, boosted, or Hits as hit.
     * @cost 70 mCPU
     */
    level(skill: Skill): number;
    /**
     * The skill's level from experience.
     * @cost 70 mCPU
     */
    maxLevel(skill: Skill): number;
    /** @cost 70 mCPU */
    readonly combatLevel: number;
    /**
     * From 0 to 100: at 100 the game lets it gather nothing more. Asleep, the
     * sleep screen's, falling.
     * @cost 70 mCPU
     */
    readonly fatigue: number;
    /**
     * The sleep screen is open: a bed or a sleeping bag's. `bot.answerSleep()`
     * ends it, best once fatigue is 0.
     * @cost 70 mCPU
     */
    readonly sleeping: boolean;
    /**
     * In a fight: the game shows the fight.
     * @cost 70 mCPU
     */
    readonly inCombat: boolean;
    /**
     * The NPC the bot fights: the one on its tile in a fight; undefined out of
     * one.
     * @cost 70 mCPU
     */
    readonly opponent: Npc | undefined;
    /**
     * The player the bot fights; undefined when it fights none.
     * @cost 70 mCPU
     */
    readonly playerOpponent: Player | undefined;
    /**
     * The opponent's swings at the bot this fight, misses too; 0 out of one.
     * The game lets it walk away after 3.
     * @cost 70 mCPU
     */
    readonly combatRounds: number;
    /** @cost 70 mCPU */
    readonly combatStyle: CombatStyle;
    /**
     * The prayer is on.
     * @cost 70 mCPU
     */
    prayer(prayer: PrayerDef): boolean;
    /**
     * The tick its tile last changed.
     * @cost 70 mCPU
     */
    readonly movedAt: Tick;
    /**
     * A walk the bot sent is not finished.
     * @cost 70 mCPU
     */
    readonly walking: boolean;
    /**
     * A walk of 40 steps at most on the game's map takes the bot to the tile,
     * or next to it when something stands on it.
     * @cost 350 mCPU + the search's work
     */
    reachable(x: number, y: number): boolean;
    /**
     * Something stands on the tile that nothing walks onto: a tree, a rock, a
     * stall, water.
     * @cost 70 mCPU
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
     * @cost 350 mCPU, +14 mCPU per cell of 8 tiles read (25 at most) and +14
     * mCPU per thing in them, +14 mCPU per NPC in view and group of options,
     * +14 mCPU per tile and NPC that passes them, +42 mCPU per sight walk, +28
     * mCPU per item of a list given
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
     * @cost 350 mCPU, +112 mCPU per tile, +14 mCPU per cell of 8 tiles read (25
     * at most) and +14 mCPU per thing in them, +14 mCPU per NPC in view and
     * group of options, +14 mCPU per tile and NPC that passes them, +42 mCPU
     * per sight walk, +28 mCPU per item of a list given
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
     * @cost 350 mCPU when following its route, asked again this tick, or where
     * it stood when it answered no route; 7070 mCPU when it steps, plus the
     * walker's work in the step (its near walk and the route it reads), up to
     * ~123.2 CPU; 168 CPU when it plans a new route, one a tick (another tile
     * that needs one that tick, or one the bucket does not cover, waits at 7070
     * mCPU); never more than 168 CPU a call. A tile a near walk of 40 steps
     * reaches needs no new route.
     */
    route(x: number, y: number): RouteStep | undefined;
    /**
     * A batched action's progress bar shows: chopping, mining. A command sent
     * meanwhile is ignored; a walk ends it.
     * @cost 70 mCPU
     */
    readonly batching: boolean;
    /** @cost 70 mCPU */
    readonly deaths: number;
    /**
     * The server messages that came since the last tick, in order, their colour
     * codes left out: no player's line, global chat's neither.
     * @cost 350 mCPU, +28 mCPU per item answered
     */
    readonly messages: readonly string[];
    /**
     * The tick the latest of the last 200 server messages holding the text came
     * on, matched whatever the case; undefined for none.
     * `bot.heardAt(text)?.after(50).isAfter(bot.now)`: it came in the last 50
     * ticks.
     * @cost 350 mCPU
     */
    heardAt(text: string): Tick | undefined;
    /**
     * The CPU this tick may spend. A mCPU is about a nanosecond of the
     * reference machine's work, whatever machine runs the bot, and a CPU a
     * microsecond. A bot earns 42 CPU a tick it runs, into a bucket that holds
     * 336 CPU, a new character's full; a tick spends what the bucket holds, 336
     * CPU at most, its routes too. A tick that would spend more is stopped and
     * undone, and the bot sits out until its bucket holds 336 CPU; stopped
     * again then, the script stops. Neither method wakes the script, but
     * `remaining` when its answer changes.
     */
    readonly cpu: {
        /**
         * At least `n` CPU is left of this tick; 0.5 is 500 mCPU.
         * @cost 14 mCPU
         */
        remaining(n: number): boolean;
        /**
         * The CPU this tick has taken so far, to the mCPU, a route it bought
         * too.
         * @cost 14 mCPU
         */
        used(): number;
    };
    /**
     * The bot's own memory: kept for its character from one run of a script
     * to the next, from its top level on. See `BotMemory`.
     * @cost 70 mCPU
     */
    readonly memory: BotMemory;

    /**
     * The 30 slots' items, in order: on a world with an equipment tab, not what
     * is worn.
     * @cost 126 mCPU, +28 mCPU per item answered
     */
    readonly inventory: readonly InventoryItem[];
    /** @cost 70 mCPU */
    readonly freeSlots: number;
    /**
     * What the bot wears: the inventory's worn items or, on a world with an
     * equipment tab (Kimchi), the tab's, which take no slot.
     * @cost 126 mCPU, +28 mCPU per item answered
     */
    readonly worn: readonly InventoryItem[];
    /**
     * The first of `items` the bot holds: in the inventory, then the equipment
     * tab where there is one. With `worn`, one worn or not:
     * `bot.item(ItemId.IRON_AXE, {worn: false})`, a carried one, the one to
     * drop, use, sell or bank. Undefined when it holds none.
     * @cost 126 mCPU, +28 mCPU per def in a list given
     */
    item<D extends ItemDef>(
        items: OneOrMany<D>,
        options?: {worn?: boolean},
    ): InventoryItem<D> | undefined;
    /**
     * How many of `items` the bot holds, worn ones too; coins as their amount.
     * With `worn`, only those worn, or only those not:
     * `bot.count(logs, {worn: false})`, the inventory's unworn ones.
     * @cost 126 mCPU, +28 mCPU per def in a list given
     */
    count(items: Items, options?: {worn?: boolean}): number;
    /**
     * Whether the bot wears one of `items`.
     * @cost 126 mCPU, +28 mCPU per def in a list given
     */
    wearing(items: Items): boolean;

    /**
     * The scenery the server shows the bot, of `defs` when given: that in the
     * 5 by 5 cells of 8 tiles round its own. In the cells' order, by y then x,
     * both rising; in a cell by tile, the same way.
     * @cost 98 mCPU, +14 mCPU per cell of 8 tiles read (25 at most) and +14
     * mCPU per thing in them, +28 mCPU per item answered, +28 mCPU per def in a
     * list given
     */
    scenery<D extends SceneryDef = SceneryDef>(
        defs?: OneOrMany<D>,
    ): readonly Scenery<D>[];
    /**
     * The walls in the cells `scenery` reads, of `defs` when given, in its
     * order, a tile's by their place: its north edge, its west edge, then
     * across it.
     * @cost 98 mCPU, +14 mCPU per cell of 8 tiles read (25 at most) and +14
     * mCPU per thing in them, +28 mCPU per item answered, +28 mCPU per def in a
     * list given
     */
    walls<D extends WallDef = WallDef>(defs?: OneOrMany<D>): readonly Wall<D>[];
    /**
     * The NPCs within 15 tiles, by `dx² + dy² < 256`, of `defs` when given: in
     * the order of the cells they stand in, as `scenery`'s, in a cell by
     * index.
     * @cost 98 mCPU, +14 mCPU per cell of 8 tiles read (25 at most) and +14
     * mCPU per thing in them, +28 mCPU per item answered, +28 mCPU per def in a
     * list given
     */
    npcs<D extends NpcDef = NpcDef>(defs?: OneOrMany<D>): readonly Npc<D>[];
    /**
     * The NPCs of these server indices (`npc.index`) in view, in the order
     * given.
     * @cost 98 mCPU, +28 mCPU per index given and per item answered
     */
    npcs(indices: readonly number[]): readonly Npc[];
    /**
     * The other players within 15 tiles, as `npcs`; in a cell by name.
     * @cost 98 mCPU, +14 mCPU per cell of 8 tiles read (25 at most) and +14
     * mCPU per thing in them, +28 mCPU per item answered
     */
    players(): readonly Player[];
    /**
     * The other players of these names in view, in the order given.
     * @cost 98 mCPU, +28 mCPU per name given and per item answered
     */
    players(names: readonly string[]): readonly Player[];
    /**
     * The ground items in the cells `scenery` reads, of `items` when given, in
     * its order, a tile's by id. Another player's drop or loot shows once the
     * server shows it to all, 100 ticks after it fell.
     * @cost 98 mCPU, +14 mCPU per cell of 8 tiles read (25 at most) and +14
     * mCPU per thing in them, +28 mCPU per item answered, +28 mCPU per def in a
     * list given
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
     * when it can get to none.
     * @cost 350 mCPU + the search's work, +14 mCPU per cell of 8 tiles read (25
     * at most) and +14 mCPU per thing in them; 350 mCPU asked again this tick,
     * +28 mCPU per def in a list given
     */
    nearestScenery<D extends SceneryDef>(
        defs: OneOrMany<D>,
        options?: {command?: CommandOf<D>},
    ): Scenery<D> | undefined;
    /**
     * @cost 350 mCPU + the search's work, +14 mCPU per cell of 8 tiles read (25
     * at most) and +14 mCPU per thing in them; 350 mCPU asked again this tick,
     * +28 mCPU per def in a list given
     */
    nearestWall<D extends WallDef>(
        defs: OneOrMany<D>,
        options?: {command?: CommandOf<D>},
    ): Wall<D> | undefined;
    /**
     * @cost 350 mCPU + the search's work, +14 mCPU per cell of 8 tiles read (25
     * at most) and +14 mCPU per thing in them; 350 mCPU asked again this tick,
     * +28 mCPU per def in a list given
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
     * @cost 350 mCPU + the search's work, +14 mCPU per cell of 8 tiles read (25
     * at most) and +14 mCPU per thing in them; 350 mCPU asked again this tick,
     * +28 mCPU per def in a list given
     */
    nearestGroundItem<D extends ItemDef>(
        items: OneOrMany<D>,
    ): GroundItem<D> | undefined;
    /**
     * Of the players within 15 tiles, the one the bot walks the fewest steps to
     * fight from, 40 at most, as `nearestNpc` picks. Undefined when it can get
     * to none.
     * @cost 350 mCPU + the search's work, +14 mCPU per cell of 8 tiles read (25
     * at most) and +14 mCPU per thing in them; 350 mCPU asked again this tick
     */
    readonly nearestPlayer: Player | undefined;
    /**
     * The scenery in view that stands on the tile, from any tile of it, of
     * `defs` when given; undefined when none does. The server keeps one
     * scenery a tile; where footprints overlap, the one whose own tile it is,
     * else the first in `scenery`'s order.
     * @cost 182 mCPU, +14 mCPU per thing on the tile, +28 mCPU per def in a
     * list given
     */
    sceneryAt<D extends SceneryDef = SceneryDef>(
        x: number,
        y: number,
        defs?: OneOrMany<D>,
    ): Scenery<D> | undefined;
    /**
     * The walls in view at the tile, of `defs` when given: along its north
     * edge, its west edge, across it, in that order; none when there is none.
     * @cost 182 mCPU, +14 mCPU per thing on the tile, +28 mCPU per item
     * answered, +28 mCPU per def in a list given
     */
    wallsAt<D extends WallDef = WallDef>(
        x: number,
        y: number,
        defs?: OneOrMany<D>,
    ): readonly Wall<D>[];
    /**
     * The NPCs in view on the tile, of `defs` when given, by index.
     * @cost 182 mCPU, +14 mCPU per thing on the tile, +28 mCPU per item
     * answered, +28 mCPU per def in a list given
     */
    npcsAt<D extends NpcDef = NpcDef>(
        x: number,
        y: number,
        defs?: OneOrMany<D>,
    ): readonly Npc<D>[];
    /**
     * The ground items in view on the tile, of `items` when given, by id.
     * @cost 182 mCPU, +14 mCPU per thing on the tile, +28 mCPU per item
     * answered, +28 mCPU per def in a list given
     */
    groundItemsAt<D extends ItemDef = ItemDef>(
        x: number,
        y: number,
        items?: OneOrMany<D>,
    ): readonly GroundItem<D>[];
    /**
     * The other players in view on the tile, by name.
     * @cost 182 mCPU, +14 mCPU per thing on the tile, +28 mCPU per item
     * answered
     */
    playersAt(x: number, y: number): readonly Player[];
    /**
     * The NPC of the server's index (`npc.index`), if it is in view.
     * @cost 126 mCPU
     */
    npc(index: number): Npc | undefined;
    /**
     * The other player of the name, if in view.
     * @cost 126 mCPU
     */
    player(name: string): Player | undefined;

    /**
     * The option menu's choices; none when no menu is open.
     * @cost 126 mCPU, +28 mCPU per item answered
     */
    readonly menu: readonly string[];
    /** @cost 70 mCPU */
    readonly bankOpen: boolean;
    /**
     * How many of `items` the bank holds, as it showed when it was last open,
     * in this session or one before; NaN when it never was.
     * @cost 126 mCPU, +28 mCPU per def in a list given
     */
    banked(items: Items): number;
    /** @cost 70 mCPU */
    readonly shopOpen: boolean;
    /**
     * The open shop's stock of `item`; 0 when it has none or no shop is open.
     * @cost 126 mCPU
     */
    shopStock(item: ItemDef): number;
    /**
     * What the open shop asks for `item`; NaN when it sells none or no shop is
     * open.
     * @cost 126 mCPU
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
     * @cost 1498 mCPU, +28 mCPU per tile
     */
    walk(tiles: readonly Tile[]): Action;
    /**
     * Walks toward the tile, as `walk([tile])` does.
     * @cost 1498 mCPU
     */
    walk(x: number, y: number): Action;
    /**
     * A command of scenery, a wall or an NPC, walking there first: Chop, Mine,
     * Open, Pickpocket; the first when none is given.
     * @cost 910 mCPU
     */
    interact<T extends Scenery | Wall | Npc>(
        target: T,
        command?: CommandOf<T["def"]>,
    ): Action;
    /** @cost 1134 mCPU */
    talkTo(npc: Npc): Action;
    /** @cost 462 mCPU */
    attack(npc: Npc): Action;
    /**
     * Picks the item up, walking there first.
     * @cost 1470 mCPU
     */
    take(item: GroundItem): Action;
    /**
     * A command of the item, worn or not: Eat, Bury, Rub; the first when none
     * is given.
     * @cost 910 mCPU
     */
    itemCommand<T extends InventoryItem>(
        item: T,
        command?: CommandOf<T["def"]>,
    ): Action;
    /** @cost 462 mCPU */
    equip(item: InventoryItem): Action;
    /**
     * Takes the worn item off: into the inventory, from the equipment tab where
     * there is one.
     * @cost 462 mCPU
     */
    unequip(item: InventoryItem): Action;
    /**
     * Drops the item, worn or not.
     * @cost 630 mCPU
     */
    drop(item: InventoryItem): Action;
    /**
     * Puts the worn item straight into the open bank, everything worn when none
     * is given: on a world with an equipment tab.
     * @cost 630 mCPU
     */
    depositWorn(item?: InventoryItem): Action;
    /**
     * Wears the item straight from the open bank: on a world with an equipment
     * tab.
     * @cost 630 mCPU
     */
    equipFromBank(item: ItemDef): Action;
    /**
     * Picks the option menu's choice: the `option`th, from 0, or the first that
     * contains the text.
     * @cost 5054 mCPU
     */
    answer(option: number | string): Action;
    /**
     * Answers the sleep screen with its word, as the bot reads it: the game
     * wakes the bot.
     * @cost 294 mCPU
     */
    answerSleep(): Action;
    /**
     * Takes `amount` of the item out of the open bank.
     * @cost 910 mCPU
     */
    withdraw(item: ItemDef, amount: number): Action;
    /**
     * Puts `amount` of the item in the open bank.
     * @cost 1078 mCPU
     */
    deposit(item: ItemDef, amount: number): Action;
    /** @cost 294 mCPU */
    closeBank(): Action;
    /**
     * Buys one of the item from the open shop.
     * @cost 1078 mCPU
     */
    buy(item: ItemDef): Action;
    /**
     * Sells one of the item to the open shop.
     * @cost 1078 mCPU
     */
    sell(item: ItemDef): Action;
    /** @cost 294 mCPU */
    closeShop(): Action;
    /** @cost 294 mCPU */
    logout(): Action;
    /**
     * Uses the item with another, or on what lies, stands or walks there,
     * walking there first. A worn item in the equipment tab is used on a wall
     * only.
     * @cost 462 mCPU
     */
    use(
        item: InventoryItem,
        on: InventoryItem | GroundItem | Scenery | Wall | Npc | Player,
    ): Action;
    /**
     * Casts the spell: on the bot itself, or at an NPC, a player, an item held,
     * an item lying or scenery.
     * @cost 462 mCPU
     */
    cast(
        spell: SpellDef,
        on?: Npc | Player | InventoryItem | GroundItem | Scenery,
    ): Action;
    /** @cost 294 mCPU */
    prayerOn(prayer: PrayerDef): Action;
    /** @cost 294 mCPU */
    prayerOff(prayer: PrayerDef): Action;
    /** @cost 294 mCPU */
    setCombatStyle(style: CombatStyle): Action;
    /**
     * Stops the bot, showing `why`.
     * @cost 294 mCPU
     */
    stop(why: string): Command;
}

declare const bot: Bot;

/**
 * What memory holds: undefined, null, booleans, numbers, texts, defs, and
 * lists, Sets and Maps of them. A Tick, something seen and an action are
 * refused where they are put: keep a number of ticks, an id, a place.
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
    | ReadonlyMap<Storable, Storable>;

/**
 * `bot.memory`: a Map of text keys the bot keeps as it keeps its variables,
 * the same lists, Sets and Maps however many places hold them, saved for its
 * character at the end of each tick that is not undone and there from the
 * top level of its next run on. It holds 64 KB, apart from its variables'
 * 64 KB. A list, Set or Map it holds costs, as it is first changed in a tick,
 * what keeping it cost again: it is saved again.
 */
interface BotMemory {
    /** @cost 14 mCPU */
    readonly size: number;
    /** @cost 56 mCPU, +14 mCPU per 16 characters of the key */
    has(key: string): boolean;
    /**
     * The key's value, the very list, Set or Map it holds; undefined when it
     * has none.
     * @cost 56 mCPU, +14 mCPU per 16 characters of the key
     */
    get<T extends Storable = Storable>(key: string): T | undefined;
    /**
     * Keeps the value under the key, as a variable keeps it.
     * @cost 84 mCPU, +14 mCPU per 16 characters of the key
     */
    set(key: string, value: Storable): this;
    /**
     * Whether it was there.
     * @cost 56 mCPU, +14 mCPU per 16 characters of the key
     */
    delete(key: string): boolean;
    /**
     * The keys that start with `prefix`, all of them without, in the order
     * they were set.
     * @cost 14 mCPU, +14 mCPU per entry; with a prefix, +28 mCPU, +14 mCPU per
     * key answered and per 32 of its characters
     */
    keys(prefix?: string): readonly string[];
    /** @cost 14 mCPU, +14 mCPU per entry */
    clear(): void;
}

/**
 * What every memory a bot reads of its user's has: keys and copies of values,
 * a list, Set or Map read a new one each time.
 */
interface MemoryReads {
    /** @cost 14 mCPU */
    readonly size: number;
    /** @cost 56 mCPU, +14 mCPU per 16 characters of the key */
    has(key: string): boolean;
    /**
     * A copy of the key's value: undefined when it has none.
     * @cost 56 mCPU, +14 mCPU per 16 characters of the key, copying the value
     * out: +14 mCPU, +28 mCPU per value it holds, +56 mCPU more per text, +168
     * mCPU per list, Set or Map, +14 mCPU per 16 bytes as saved
     */
    get<T extends Storable = Storable>(key: string): T | undefined;
    /**
     * The keys that start with `prefix`, all of them without, in order.
     * @cost 28 mCPU, +14 mCPU per key answered and per 32 of its characters
     */
    keys(prefix?: string): readonly string[];
}

/**
 * `memory.world`: what the user's bots on this world share, changed at once,
 * each change whole before the next bot runs. A tick that is undone undoes
 * its changes too. It holds 64 KB, a value 16 KB; a change past either
 * faults. A value given is copied in, saved as it is then.
 */
interface WorldMemory extends MemoryReads {
    /**
     * @cost 42 mCPU, +14 mCPU per 16 characters of the key, copying the value
     * in: +14 mCPU, +14 mCPU per value it holds, +112 mCPU per list, Set or
     * Map, +14 mCPU per 16 bytes as saved
     */
    set(key: string, value: Storable): this;
    /**
     * Whether it was there.
     * @cost 42 mCPU, +14 mCPU per 16 characters of the key
     */
    delete(key: string): boolean;
    /** @cost 28 mCPU, +14 mCPU per key */
    clear(): void;
    /**
     * Sets the value; what the key held before.
     * @cost 42 mCPU, +14 mCPU per 16 characters of the key, copying each value
     * in: +14 mCPU, +14 mCPU per value it holds, +112 mCPU per list, Set or
     * Map, +14 mCPU per 16 bytes as saved
     */
    getAndSet<T extends Storable = Storable>(
        key: string,
        value: Storable,
    ): T | undefined;
    /**
     * Sets the value where the key holds what `expected` is, list for list,
     * item for item (undefined where it holds none): whether it did.
     * @cost 42 mCPU, +14 mCPU per 16 characters of the key, copying each value
     * in: +14 mCPU, +14 mCPU per value it holds, +112 mCPU per list, Set or
     * Map, +14 mCPU per 16 bytes as saved
     */
    compareAndSet(key: string, expected: Storable, value: Storable): boolean;
    /**
     * Adds 1 to the number the key holds (0 where it holds none); the number
     * before. A key that holds no number faults.
     * @cost 42 mCPU, +14 mCPU per 16 characters of the key
     */
    getAndIncrement(key: string): number;
    /**
     * `getAndIncrement`, answering the number after.
     * @cost 42 mCPU, +14 mCPU per 16 characters of the key
     */
    incrementAndGet(key: string): number;
    /**
     * Adds `n` to the number the key holds; the number before.
     * @cost 42 mCPU, +14 mCPU per 16 characters of the key
     */
    getAndAdd(key: string, n: number): number;
    /**
     * Sets the value where the key holds none: whether it did.
     * @cost 42 mCPU, +14 mCPU per 16 characters of the key, copying the value
     * in: +14 mCPU, +14 mCPU per value it holds, +112 mCPU per list, Set or
     * Map, +14 mCPU per 16 bytes as saved
     */
    setIfAbsent(key: string, value: Storable): boolean;
}

/**
 * A change asked of `memory.user`: done a tick later, its answer then.
 */
interface MemoryRequest<T = unknown> {
    /**
     * Whether it was done.
     * @cost 14 mCPU
     */
    readonly done: boolean;
    /**
     * Whether it took: false for a change past 64 KB, or a number added to
     * what holds none. Undefined until done.
     * @cost 14 mCPU
     */
    readonly ok: boolean | undefined;
    /**
     * What it answers once done, as `memory.world`'s method of the name does;
     * undefined until then.
     * @cost 14 mCPU; once done, copying the value out: +14 mCPU, +28 mCPU per
     * value it holds, +56 mCPU more per text, +168 mCPU per list, Set or Map,
     * +14 mCPU per 16 bytes as saved
     */
    readonly value: T | undefined;
}

/**
 * `memory.user`: what the user's bots share on every world. A tick reads it
 * as the tick began; a change is asked for, sent at the tick's end (none
 * from a tick that is undone), done in the order sent and answered by the
 * next tick. It holds 64 KB, a value 16 KB; a tick asks 64 changes at most.
 */
interface UserMemory extends MemoryReads {
    /**
     * @cost 294 mCPU, +14 mCPU per 16 characters of the key, copying the value
     * in: +14 mCPU, +14 mCPU per value it holds, +112 mCPU per list, Set or
     * Map, +14 mCPU per 16 bytes as saved
     */
    set(key: string, value: Storable): MemoryRequest<boolean>;
    /** @cost 294 mCPU, +14 mCPU per 16 characters of the key */
    delete(key: string): MemoryRequest<boolean>;
    /** @cost 294 mCPU */
    clear(): MemoryRequest<boolean>;
    /**
     * @cost 294 mCPU, +14 mCPU per 16 characters of the key, copying each value
     * in: +14 mCPU, +14 mCPU per value it holds, +112 mCPU per list, Set or
     * Map, +14 mCPU per 16 bytes as saved
     */
    getAndSet<T extends Storable = Storable>(
        key: string,
        value: Storable,
    ): MemoryRequest<T | undefined>;
    /**
     * @cost 294 mCPU, +14 mCPU per 16 characters of the key, copying each value
     * in: +14 mCPU, +14 mCPU per value it holds, +112 mCPU per list, Set or
     * Map, +14 mCPU per 16 bytes as saved
     */
    compareAndSet(
        key: string,
        expected: Storable,
        value: Storable,
    ): MemoryRequest<boolean>;
    /** @cost 294 mCPU, +14 mCPU per 16 characters of the key */
    getAndIncrement(key: string): MemoryRequest<number>;
    /** @cost 294 mCPU, +14 mCPU per 16 characters of the key */
    incrementAndGet(key: string): MemoryRequest<number>;
    /** @cost 294 mCPU, +14 mCPU per 16 characters of the key */
    getAndAdd(key: string, n: number): MemoryRequest<number>;
    /**
     * @cost 294 mCPU, +14 mCPU per 16 characters of the key, copying the value
     * in: +14 mCPU, +14 mCPU per value it holds, +112 mCPU per list, Set or
     * Map, +14 mCPU per 16 bytes as saved
     */
    setIfAbsent(key: string, value: Storable): MemoryRequest<boolean>;
}

/** Another bot's `bot.memory`, as its last world tick left it: copies. */
type PeerMemory = MemoryReads;

/** The memory a bot shares with its user's other bots. */
interface Memory {
    /** @cost 14 mCPU */
    readonly world: WorldMemory;
    /** @cost 14 mCPU */
    readonly user: UserMemory;
    /**
     * The memory of the user's bot of the name on this world, as its last
     * world tick left it; undefined for none.
     * @cost 56 mCPU, +14 mCPU per 32 characters of the name
     */
    of(name: string): PeerMemory | undefined;
}

declare const memory: Memory;

/**
 * Sends nothing this tick, but is an action: `idle() ?? b()` is idle.
 * @cost 294 mCPU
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
 * @cost 14 mCPU, +14 mCPU per 32 characters of the note
 */
declare function done(note?: string): null;
/**
 * Nothing can be done, a warning: noted with `why`, and with the condition that
 * led here, as it read. Without `why`, the condition alone.
 * @cost 14 mCPU, +14 mCPU per 32 characters of `why`
 */
declare function done(type: DoneType, why?: string): null;
