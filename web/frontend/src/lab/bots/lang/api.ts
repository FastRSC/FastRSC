// The names a script may use besides its own, as scripts/bot.d.ts declares them: what the compiler accepts and the
// host implements. The argument counts are the fewest and most each takes.

/** The commands: each makes a packet, sent when the tick returns it. */
export const COMMANDS: Record<string, [number, number]> = {
    walk: [2, 2],
    interact: [1, 1],
    interact2: [1, 1],
    talkTo: [1, 1],
    attack: [1, 1],
    take: [1, 1],
    itemCommand: [1, 1],
    equip: [1, 1],
    unequip: [1, 1],
    drop: [1, 1],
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
};

/** The functions of @fastrsc/bot that are the language's own: `list(items)`, one name or many as a list. */
export const BUILTINS: Record<string, [number, number]> = {list: [1, 1]};

/**
 * The types of one name or a list of them. A value of one is gone through, searched or counted only as `list(names)`:
 * TypeScript would go through one name letter by letter.
 */
export const ONE_OR_MANY = new Set(["Items", "NpcNames", "SceneryNames", "WallNames"]);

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
    "x",
    "y",
    "combatLevel",
    "fatigue",
    "inCombat",
    "walking",
    "batching",
    "deaths",
    "lastMessage",
    "lastMessageAt",
    "stillTicks",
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
    item: [1, 1],
    count: [1, 1],
    wearing: [1, 1],
    reachable: [2, 2],
    nearestScenery: [1, 1],
    nearestNpc: [1, 1],
    nearestGroundItem: [1, 1],
    banked: [1, 1],
    shopStock: [1, 1],
    shopPrice: [1, 1],
    prayer: [1, 1],
    itemInfo: [1, 1],
    blocked: [2, 2],
    nearestWall: [1, 1],
};

/** The properties of what the bot sees and of an inventory slot, and a list's and a string's. */
export const MEMBER_PROPS = new Set([
    "exists",
    "x",
    "y",
    "distance",
    "name",
    "command1",
    "command2",
    "inCombat",
    "hitsPercent",
    "combatLevel",
    "amount",
    "worn",
    "command",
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

/** The types @fastrsc/bot exports: a script may import them, for its annotations. */
export const TYPES = new Set([
    "ItemName",
    "Items",
    "NpcName",
    "NpcNames",
    "SceneryName",
    "SceneryNames",
    "WallName",
    "WallNames",
    "PrayerName",
    "SpellName",
    "CombatStyle",
    "Wall",
    "ItemInfo",
    "Skill",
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
