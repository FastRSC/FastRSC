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
    buy: [1, 2],
    sell: [1, 2],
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
    ensureLoadout: [1, 1],
    openBank: [0, 1],
    openShop: [1, 1],
    walkTo: [2, 2],
};

/**
 * `bot.packet`'s calls: each one of the client's packets, its fields the script's (bot-lang-rs/engine/src/link/command.rs).
 * A compiled call names the command `packet.` and the call.
 */
export const PACKETS: Record<string, [number, number]> = {
    walk: [2, 3],
    walkToEntity: [2, 3],
    logout: [0, 0],
    confirmLogout: [0, 0],
    take: [3, 3],
    answer: [1, 1],
    combatStyle: [1, 1],
    sleepWord: [1, 1],
    npcTalk: [1, 1],
    npcCommand: [1, 1],
    npcCommand2: [1, 1],
    npcAttack: [1, 1],
    npcUseItem: [2, 2],
    npcCast: [2, 2],
    objectCommand: [2, 2],
    objectCommand2: [2, 2],
    objectUseItem: [3, 3],
    objectCast: [3, 3],
    boundaryCommand: [3, 3],
    boundaryCommand2: [3, 3],
    boundaryUseItem: [4, 4],
    groundUseItem: [4, 4],
    groundCast: [4, 4],
    landCast: [3, 3],
    selfCast: [1, 1],
    itemCast: [2, 2],
    itemUseItem: [2, 2],
    itemCommand: [3, 3],
    itemDrop: [2, 2],
    equip: [1, 1],
    unequip: [1, 1],
    removeWorn: [1, 1],
    prayerOn: [1, 1],
    prayerOff: [1, 1],
    bankClose: [0, 0],
    bankWithdraw: [2, 3],
    bankDeposit: [2, 2],
    bankDepositInventory: [0, 0],
    bankDepositWorn: [0, 0],
    bankWear: [1, 1],
    bankDepositWornItem: [1, 1],
    bankSavePreset: [1, 1],
    bankLoadPreset: [1, 1],
    bankCertMode: [1, 1],
    bankNoteMode: [1, 1],
    itemMove: [3, 3],
    cancelBatch: [0, 0],
    bankPin: [0, 1],
    auctionBuy: [2, 2],
    auctionCreate: [3, 3],
    auctionCancel: [1, 1],
    auctionRefresh: [0, 0],
    auctionClose: [0, 0],
    shopClose: [0, 0],
    shopBuy: [3, 3],
    shopSell: [3, 3],
    playerAttack: [1, 1],
    playerFollow: [1, 1],
    playerUseItem: [2, 2],
    playerCast: [2, 2],
    tradeRequest: [1, 1],
    tradeAccept: [0, 0],
    tradeConfirm: [0, 0],
    tradeDecline: [0, 0],
    tradeOffer: [1, 1],
    duelRequest: [1, 1],
    duelRules: [4, 4],
    duelOffer: [1, 1],
    duelAccept: [0, 0],
    duelConfirm: [0, 0],
    duelDecline: [0, 0],
    chat: [1, 1],
    command: [1, 1],
    privateMessage: [2, 2],
    friendAdd: [1, 1],
    friendRemove: [1, 1],
    ignoreAdd: [1, 1],
    ignoreRemove: [1, 1],
    ignoreAddDelayed: [1, 1],
    privacy: [4, 4],
    gameSetting: [2, 2],
    appearance: [1, 1],
    skipTutorial: [0, 0],
    leaveBlackHole: [0, 0],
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
    "freeTileBeside",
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
    // Its items, then its options: within's x, y and r, and fits.
    nearestGroundItem: [1, 5],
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
    // Names, then its 22 filters in place.
    players: [0, 25],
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
    // The text, then its options, written in place: {markdown: false}.
    setStatus: [1, 2],
    log: [1, 2],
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
    splice: [1, 18],
    sort: [0, 1],
    reverse: [0, 0],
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

/** `Array`'s functions: whether a value is a list. */
export const ARRAY_FNS: Record<string, [number, number]> = {isArray: [1, 1]};

export const MATH: Record<string, [number, number]> = {
    min: [1, 8],
    max: [1, 8],
    abs: [1, 1],
    floor: [1, 1],
    ceil: [1, 1],
    round: [1, 1],
    sqrt: [1, 1],
};
