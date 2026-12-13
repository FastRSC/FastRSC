// The names a script may use besides its own, as scripts/fastrsc.d.ts declares them, built in: what the compiler accepts
// and the host implements. The argument counts are the fewest and most each takes.

/** The commands: each makes a packet, sent when the tick returns it. `idle()` is built in; the rest are bot's. */
export const COMMANDS: Record<string, [number, number]> = {
    walk: [2, 2],
    interact: [1, 2],
    talkTo: [1, 1],
    attack: [1, 1],
    take: [1, 1],
    itemCommand: [1, 2],
    equip: [1, 1],
    unequip: [1, 1],
    drop: [1, 1],
    depositWorn: [0, 1],
    equipFromBank: [1, 1],
    answer: [1, 1],
    withdraw: [2, 2],
    deposit: [2, 2],
    closeBank: [0, 0],
    buy: [1, 1],
    sell: [1, 1],
    closeShop: [0, 0],
    logout: [0, 0],
    idle: [0, 0],
    stop: [1, 1],
    use: [2, 2],
    cast: [1, 2],
    prayerOn: [1, 1],
    prayerOff: [1, 1],
    setCombatStyle: [1, 1],
    answerSleep: [0, 0],
};

/** The built-in functions that are the language's own: `list(items)`, one def or many as a list. */
export const BUILTINS: Record<string, [number, number]> = {list: [1, 1]};

/**
 * The types of one def or a list of them. A value of one is gone through, searched or counted only as `list(defs)`:
 * one def is no list.
 */
export const ONE_OR_MANY = new Set(["OneOrMany", "Items", "NpcDefs", "SceneryDefs", "WallDefs"]);

/**
 * The kinds of def, in the order the runtimes number them: each kind's constants (`ItemId.COINS`) and lookups
 * (`ItemDef.byName("Coins")`) are the same position's in `CONSTANTS` and `DEFS`.
 */
export const DEF_KINDS = ["item", "npc", "scenery", "wall", "prayer", "spell"] as const;
export type DefKind = (typeof DEF_KINDS)[number];
export const CONSTANTS = new Set(["ItemId", "NpcId", "SceneryId", "WallId", "PrayerId", "SpellId"]);
export const DEFS = new Set(["ItemDef", "NpcDef", "SceneryDef", "WallDef", "PrayerDef", "SpellDef"]);
/** What each kind's lookup takes. */
export const DEF_LOOKUPS: Record<string, [number, number]> = {byId: [1, 1], byName: [1, 1]};

/** The realms, as `bot.realm` names them. */
export const REALMS = ["radium", "kimchi"] as const;
export type Realm = (typeof REALMS)[number];

/**
 * What a function returns when it sends nothing: `done()`, with a note or not; `done(WARNING)`, with why or with why
 * worded from the code.
 */
export const ENDS: Record<string, [number, number]> = {done: [0, 2]};

/** The values of `DoneType`: what `done` takes first for a warning. */
export const DONE_TYPES = new Set(["WARNING"]);

/** The most packets one tick may send. */
export const MAX_COMMANDS = 4;

export const BOT_PROPS = new Set([
    "now",
    "realm",
    "sleeping",
    "x",
    "y",
    "combatLevel",
    "fatigue",
    "inCombat",
    "walking",
    "batching",
    "deaths",
    "movedAt",
    "worn",
    "tickMs",
    "idleTimeOut",
    "idleInFights",
    "inventory",
    "freeSlots",
    "scenery",
    "npcs",
    "players",
    "groundItems",
    "nearestPlayer",
    "menu",
    "bankOpen",
    "shopOpen",
    "opponent",
    "playerOpponent",
    "combatRounds",
    "combatStyle",
    "messages",
    "walls",
]);

export const BOT_METHODS: Record<string, [number, number]> = {
    level: [1, 1],
    maxLevel: [1, 1],
    item: [1, 2],
    count: [1, 1],
    wearing: [1, 1],
    reachable: [2, 2],
    nearestScenery: [1, 2],
    nearestNpc: [1, 2],
    nearestGroundItem: [1, 1],
    sceneryAt: [2, 3],
    wallAt: [2, 3],
    banked: [1, 1],
    shopStock: [1, 1],
    shopPrice: [1, 1],
    prayer: [1, 1],
    blocked: [2, 2],
    nearestWall: [1, 2],
    heardAt: [1, 1],
};

/** The properties of what the bot sees, of an inventory slot and of a def, and a list's and a string's. */
export const MEMBER_PROPS = new Set([
    "x",
    "y",
    "distance",
    "def",
    "id",
    "name",
    "commands",
    "inCombat",
    "hitsPercent",
    "combatLevel",
    "amount",
    "worn",
    "length",
    "stackable",
    "members",
    "wearable",
    "value",
    "heals",
    "wieldLevel",
    "wieldSkill",
    "level",
    "gives",
    "level2",
    "gives2",
    "maxHit",
    "attack",
    "strength",
    "defense",
    "hits",
    "width",
    "height",
]);

/** The built-in types, for a script's annotations. A def's type (`ItemDef`) is also its lookups' value. */
export const TYPES = new Set([
    "ItemName",
    "Items",
    "NpcName",
    "NpcDefs",
    "SceneryName",
    "SceneryDefs",
    "WallName",
    "WallDefs",
    "PrayerName",
    "SpellName",
    "OneOrMany",
    "CommandOf",
    "Defs",
    "Realm",
    "ItemDef",
    "NpcDef",
    "SceneryDef",
    "WallDef",
    "PrayerDef",
    "SpellDef",
    "CombatStyle",
    "Wall",
    "Skill",
    "KimchiSkill",
    "Def",
    "Seen",
    "Scenery",
    "Npc",
    "Player",
    "GroundItem",
    "InventoryItem",
    "Command",
    "Action",
    "Bot",
    "DoneType",
]);

export const MEMBER_METHODS: Record<string, [number, number]> = {
    at: [1, 1],
    includes: [1, 1],
    indexOf: [1, 1],
    sees: [2, 2],
    shopPrice: [1, 1],
};

export const MATH: Record<string, [number, number]> = {
    min: [1, 8],
    max: [1, 8],
    abs: [1, 1],
    floor: [1, 1],
    ceil: [1, 1],
    round: [1, 1],
    sqrt: [1, 1],
};
