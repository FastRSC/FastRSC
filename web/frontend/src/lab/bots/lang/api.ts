// The names a script may use besides its own, as scripts/bot.d.ts declares them, built in: what the compiler accepts
// and the host implements. The argument counts are the fewest and most each takes.

/** The commands: each makes a packet, sent when the tick returns it. `idle()` is built in; the rest are bot's. */
export const COMMANDS: Record<string, [number, number]> = {
    walk: [1, 2],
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
    tradeWith: [1, 1],
    offer: [2, 2],
    acceptTrade: [0, 0],
    declineTrade: [0, 0],
    privateMessage: [2, 2],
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
    "idleLogoutAt",
    "worn",
    "tickMs",
    "idleTimeOut",
    "idleInFights",
    "inventory",
    "freeSlots",
    "nearestPlayer",
    "menu",
    "bankOpen",
    "shopOpen",
    "opponent",
    "playerOpponent",
    "combatRounds",
    "combatStyle",
    "questPoints",
    "kills",
    "messages",
    "privateMessages",
    "tradeRequests",
    "tradeWindow",
    "memory",
    "worldMemory",
    "userMemory",
]);

export const BOT_METHODS: Record<string, [number, number]> = {
    level: [1, 1],
    maxLevel: [1, 1],
    xp: [1, 1],
    questStage: [1, 1],
    equipmentStat: [1, 1],
    item: [1, 2],
    count: [1, 2],
    wearing: [1, 1],
    reachable: [2, 2],
    route: [2, 2],
    nearestScenery: [1, 2],
    nearestNpc: [1, 4],
    nearestGroundItem: [1, 1],
    sceneryAt: [2, 3],
    wallsAt: [2, 3],
    npcsAt: [2, 3],
    groundItemsAt: [2, 3],
    playersAt: [2, 2],
    npc: [1, 1],
    player: [1, 1],
    scenery: [0, 1],
    walls: [0, 1],
    npcs: [0, 1],
    players: [0, 1],
    groundItems: [0, 1],
    banked: [1, 1],
    shopStock: [1, 1],
    shopPrice: [1, 1],
    prayer: [1, 1],
    blocked: [2, 2],
    nearestWall: [1, 2],
    heardAt: [1, 1],
    // Two places, then 8 groups of options at most, 3 each.
    seenBy: [1, 26],
    botMemory: [1, 1],
};

/**
 * `bot.cpu`'s methods: what the tick has taken of its limit (game/cpu.ts), which the runtime answers itself. A
 * compiled call names the fact `cpu.` and the method.
 */
export const CPU_METHODS: Record<string, [number, number]> = {
    remaining: [1, 1],
    used: [0, 0],
};

/** The properties of what the bot sees, of an inventory slot and of a def, and a list's, a string's and a Set's or Map's. */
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
    "kind",
    "arrives",
    "target",
    "command",
    "npc",
    "item",
    "on",
    "option",
    "tiles",
    "door",
    "spell",
    "size",
    "done",
    "ok",
    "index",
    "askedAt",
    "screen",
    "theirs",
    "ours",
    "accepted",
    "theyAccepted",
    "text",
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
    "EquipmentStat",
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
    "RouteStep",
    "Tick",
    "Command",
    "Action",
    "Bot",
    "DoneType",
    "Storable",
    "Memory",
    "UserMemory",
    "MemoryRequest",
    "TradeRequest",
    "TradeWindow",
    "TradeItem",
    "PrivateMessage",
]);

export const MEMBER_METHODS: Record<string, [number, number]> = {
    at: [1, 1],
    includes: [1, 1],
    indexOf: [1, 1],
    sees: [2, 2],
    shopPrice: [1, 1],
    isAfter: [1, 1],
    isBefore: [1, 1],
    is: [1, 1],
    after: [1, 1],
    before: [1, 1],
    has: [1, 1],
    get: [1, 1],
    keys: [0, 0],
    values: [0, 0],
    entries: [0, 0],
    push: [0, 16],
    pop: [0, 0],
    shift: [0, 0],
    unshift: [0, 16],
    add: [1, 1],
    set: [2, 2],
    delete: [1, 1],
    clear: [0, 0],
    getAndSet: [2, 2],
    compareAndSet: [3, 3],
    getAndIncrement: [1, 1],
    incrementAndGet: [1, 1],
    getAndAdd: [2, 2],
    setIfAbsent: [2, 2],
};

/** What `new` makes: a Set or a Map, of what each is given or of nothing. */
export const COLLECTIONS: Record<string, [number, number]> = {Set: [0, 1], Map: [0, 1]};

/** `Object`'s functions: an object's fields, in JavaScript's order, and copied into another. */
export const OBJECT_FNS: Record<string, [number, number]> = {
    keys: [1, 1],
    values: [1, 1],
    entries: [1, 1],
    assign: [1, 16],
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
