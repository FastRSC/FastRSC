// @fastrsc/library: what is made of bot's commands. A function that acts
// returns its action: commands to send, or done() when there is nothing to
// send, done(WARNING) when nothing can be done; one that does not is a
// condition. It uses only what every script has built in, and names only defs
// both realms have, so that it serves either realm.

/** No free slot. */
export function inventoryFull() {
    return bot.freeSlots == 0;
}

/** Hits below half. */
export function lowHP() {
    return bot.level("Hits") * 2 < bot.maxLevel("Hits");
}

/**
 * Poisoned: the game took hits for poison in the last 32 ticks, the time
 * between two, and no cure poison or antidote was drunk since. Past the last
 * hit of a poison, and for up to 32 ticks after a death, it says so still:
 * the game tells the client of poison by that line alone, and of its cure by
 * nothing (PoisonEvent.java:16, :32; Mob.java:896-908).
 */
export function poisoned() {
    const hit = bot.heardAt("You are poisioned!");
    return (
        hit !== undefined &&
        !hit.after(32).isBefore(bot.now) &&
        !bot.heardAt("cure poison potion")?.isAfter(hit) &&
        !bot.heardAt("poison antidote")?.isAfter(hit)
    );
}

/** Walks toward the tile until it can get to one of `npcs`. Done when it can. */
export function walkNear(npcs: NpcDefs, x: number, y: number): Action {
    return bot.nearestNpc(npcs) ? done() : bot.walkTo(x, y);
}

/**
 * In a fight: with an NPC or a player. The tick its opponent dies the bot still
 * shows the fight, which the game ends before it reads the bot's next
 * commands, so `bot.inCombat` is not asked.
 */
function fighting(): boolean {
    return (bot.opponent ?? bot.playerOpponent) != undefined;
}

/**
 * The game lets the bot walk out of its fight: its opponent has swung at it
 * three times. A walk sooner is refused, "You can't retreat during the first
 * 3 rounds of combat" (WalkRequest.java:38, :87).
 */
function mayRetreat(): boolean {
    return bot.combatRounds >= 3;
}

/**
 * In a fight, walks to (x, y) once the game lets it out of the fight, and
 * waits until then. Done out of a fight.
 */
export function retreat(x: number, y: number): Action {
    if (!fighting()) return done();
    return mayRetreat() ? bot.walkTo(x, y) : idle();
}

/**
 * The game has warned that the bot stands still too long, and it has not moved
 * since: unless it moves, the game logs it out `bot.idleTimeOut` ticks after
 * the warning.
 */
export function toldToMove() {
    return bot.idleLogoutAt !== undefined;
}

/**
 * Once told to move, steps onto a free tile beside it, which the game counts as
 * moving; the next rungs walk it back. Done otherwise, and in a fight, which
 * the rungs after it fight out, unless the fight's ticks count towards the
 * logout and it is 15 s off: then it walks away from an NPC once the game lets
 * it, but for one of `noRetreat`'s.
 */
export function moveOn(): Action {
    if (!toldToMove()) return done();
    const foe = bot.opponent;
    if (fighting() && !(logoutNear() && foe && !noRetreat(foe) && mayRetreat()))
        return done();
    const tile = bot.freeTileBeside;
    return tile
        ? bot.walk(tile.x, tile.y)
        : done(WARNING, "No free tile beside it");
}

/**
 * An NPC a step out of a fight with ends it badly, whose fight is better fought
 * out. A retreat from Nazastarool sends the bot out of its tomb
 * (ShiloVillageNazastarool.java:94-96, :188-197), and one from Nezikchened or,
 * in his quest's fight, San Tojalon removes him
 * (LegendsQuestNezikchened.java:91-103, LegendsQuestSanTojalon.java:108-115);
 * attacking a Monk of Zamorak again curses the bot's Attack, Strength, Defense
 * and Hits (Zamorak.java:39-47, :79-96).
 */
export function noRetreat(npc: Npc): boolean {
    const npcs: NpcDefs = [
        NpcId.NAZASTAROOL_ZOMBIE,
        NpcId.NAZASTAROOL_SKELETON,
        NpcId.NAZASTAROOL_GHOST,
        NpcId.NEZIKCHENED,
        NpcId.SAN_TOJALON,
        NpcId.MONK_OF_ZAMORAK,
        NpcId.MONK_OF_ZAMORAK_MACE,
    ];
    return list(npcs).includes(npc.def);
}

/**
 * In a fight whose ticks count towards the logout for standing still, within 15
 * s of it.
 */
function logoutNear() {
    const at = bot.idleLogoutAt;
    const margin = Math.floor(15000 / bot.tickMs);
    return (
        bot.idleInFights &&
        at !== undefined &&
        !bot.now.isBefore(at.before(margin))
    );
}

/**
 * Chops, mines or picks the nearest of `scenery` the bot can get to, batch
 * after batch, stepping aside when told; never done. While a batch runs it
 * sends nothing, as the game ignores a click meanwhile, and waits for it to
 * end.
 */
export function gather(scenery: SceneryDefs): Action {
    if (toldToMove()) return moveOn();
    if (inventoryFull()) return done(WARNING);
    if (bot.batching) return idle();
    const target = bot.nearestScenery(scenery);
    if (!target) return done(WARNING);
    return bot.interact(target);
}

/**
 * Fishes at the nearest of `spots` the bot can get to with `command` (Net,
 * Bait, Harpoon, Cage), cast after cast, stepping aside when told. While a
 * batch runs it sends nothing and waits for it to end.
 */
export function fish<D extends SceneryDef>(
    spots: OneOrMany<D>,
    command: CommandOf<D>,
): Action {
    if (toldToMove()) return moveOn();
    if (inventoryFull()) return done(WARNING);
    if (bot.batching) return idle();
    const spot = bot.nearestScenery(spots, {command});
    if (!spot) return done(WARNING);
    return bot.interact(spot, command);
}

/**
 * Sleeps in a sleeping bag once fatigue is high, until rested: where the game
 * keeps fatigue, gathering stops at 100. Done when not tired, or asleep and
 * rested, as the answer wakes it.
 */
export function sleep(): Action {
    if (bot.sleeping) return bot.fatigue == 0 ? bot.answerSleep() : idle();
    if (bot.fatigue < 90) return done();
    const bag = bot.item(ItemId.SLEEPING_BAG);
    if (!bag) return done(WARNING, "No sleeping bag");
    return cutIn(bot.itemCommand(bag));
}

// The server drops a busy player's commands, and a walk is the one command that
// ends a batch, after its attempt: with the walk in front, the click lands the
// tick the batch ends.
function cutIn(click: Action): Action {
    return bot.batching ? [bot.walk(bot.x, bot.y), click] : click;
}

/** The banks only Kimchi has: a script that names one where it runs on Radium does not compile. */
export interface KimchiBanks {
    readonly CRAFTING_GUILD: Bank;
    readonly FISHING_GUILD: Bank;
}

/** The banks, by name: those of bankers and the bank chests. */
export interface Banks extends KimchiBanks {
    readonly AL_KHARID: Bank;
    readonly ARDOUGNE_NORTH: Bank;
    readonly ARDOUGNE_SOUTH: Bank;
    readonly CATHERBY: Bank;
    readonly DRAYNOR: Bank;
    readonly EDGEVILLE: Bank;
    readonly FALADOR_EAST: Bank;
    readonly FALADOR_WEST: Bank;
    readonly GRAND_TREE: Bank;
    readonly LEGENDS_GUILD: Bank;
    readonly MAGE_ARENA: Bank;
    readonly SEERS_VILLAGE: Bank;
    readonly SHANTAY_PASS: Bank;
    readonly SHILO_VILLAGE: Bank;
    readonly TREE_GNOME_STRONGHOLD: Bank;
    readonly VARROCK_EAST: Bank;
    readonly VARROCK_WEST: Bank;
    readonly YANILLE: Bank;
    readonly ZANARIS: Bank;
}

/** The banks: `Bank.VARROCK_WEST`. */
export const Bank: Banks = {
    AL_KHARID: {
        name: "Al Kharid",
        x: 89,
        y: 695,
        areas: [{x0: 87, y0: 689, x1: 93, y1: 700}],
    },
    ARDOUGNE_NORTH: {
        name: "East Ardougne north",
        x: 581,
        y: 574,
        areas: [{x0: 577, y0: 572, x1: 585, y1: 576}],
    },
    ARDOUGNE_SOUTH: {
        name: "East Ardougne south",
        x: 552,
        y: 613,
        areas: [{x0: 551, y0: 609, x1: 554, y1: 616}],
    },
    CATHERBY: {
        name: "Catherby",
        x: 440,
        y: 492,
        areas: [{x0: 437, y0: 491, x1: 443, y1: 496}],
    },
    CRAFTING_GUILD: {
        name: "Crafting Guild",
        x: 345,
        y: 609,
        areas: [{x0: 345, y0: 609, x1: 345, y1: 609}],
    },
    DRAYNOR: {
        name: "Draynor",
        x: 220,
        y: 635,
        areas: [{x0: 216, y0: 634, x1: 223, y1: 638}],
    },
    EDGEVILLE: {
        name: "Edgeville",
        x: 219,
        y: 449,
        areas: [{x0: 212, y0: 448, x1: 220, y1: 453}],
    },
    FALADOR_EAST: {
        name: "Falador east",
        x: 283,
        y: 567,
        areas: [{x0: 280, y0: 564, x1: 286, y1: 573}],
    },
    FALADOR_WEST: {
        name: "Falador west",
        x: 332,
        y: 553,
        areas: [{x0: 328, y0: 549, x1: 334, y1: 557}],
    },
    FISHING_GUILD: {
        name: "Fishing Guild",
        x: 604,
        y: 505,
        areas: [{x0: 604, y0: 505, x1: 604, y1: 505}],
    },
    GRAND_TREE: {
        name: "Grand Tree",
        x: 715,
        y: 1401,
        areas: [{x0: 714, y0: 1399, x1: 718, y1: 1403}],
    },
    LEGENDS_GUILD: {
        name: "Legends' Guild",
        x: 514,
        y: 2423,
        areas: [{x0: 508, y0: 2421, x1: 517, y1: 2423}],
    },
    MAGE_ARENA: {
        name: "Mage Arena",
        x: 454,
        y: 3378,
        areas: [{x0: 451, y0: 3376, x1: 457, y1: 3380}],
    },
    SEERS_VILLAGE: {
        name: "Seers' Village",
        x: 501,
        y: 450,
        areas: [{x0: 498, y0: 447, x1: 504, y1: 453}],
    },
    SHANTAY_PASS: {
        name: "Shantay Pass",
        x: 59,
        y: 731,
        areas: [{x0: 59, y0: 731, x1: 59, y1: 731}],
    },
    SHILO_VILLAGE: {
        name: "Shilo Village",
        x: 402,
        y: 851,
        areas: [{x0: 399, y0: 848, x1: 404, y1: 854}],
    },
    TREE_GNOME_STRONGHOLD: {
        name: "Tree Gnome Stronghold",
        x: 714,
        y: 1453,
        areas: [{x0: 712, y0: 1440, x1: 716, y1: 1464}],
    },
    VARROCK_EAST: {
        name: "Varrock east",
        x: 102,
        y: 513,
        areas: [{x0: 98, y0: 510, x1: 106, y1: 515}],
    },
    VARROCK_WEST: {
        name: "Varrock west",
        x: 151,
        y: 505,
        areas: [{x0: 147, y0: 498, x1: 153, y1: 506}],
    },
    YANILLE: {
        name: "Yanille",
        x: 587,
        y: 754,
        areas: [{x0: 585, y0: 750, x1: 590, y1: 758}],
    },
    ZANARIS: {
        name: "Zanaris",
        x: 173,
        y: 3524,
        areas: [
            {x0: 172, y0: 3521, x1: 176, y1: 3528},
            {x0: 172, y0: 3529, x1: 174, y1: 3529},
            {x0: 170, y0: 3521, x1: 171, y1: 3525},
        ],
    },
};

/**
 * Buys `n` of `items`, as many a tick as the game sells: of the first the shop
 * has and the bot can pay one of, what it still lacks. Done when holding them.
 */
export function shopBuy(n: number, items: Items, keepers: NpcDefs): Action {
    const have = bot.count(items);
    if (have >= n) return done();
    if (!bot.shopOpen) return bot.openShop(keepers);
    for (const item of list(items)) {
        if (
            bot.shopStock(item) > 0 &&
            bot.shopPrice(item) <= bot.count(ItemId.COINS)
        )
            return bot.buy(item, n - have);
    }
    return done(WARNING, "Nothing to buy");
}

/**
 * Picks up the nearest of `items` lying within `r` tiles of (x, y) that the bot
 * has room for. Done when none is.
 */
export function pickUp(items: Items, x: number, y: number, r: number): Action {
    const item = bot.nearestGroundItem(items, {within: {x, y, r}, fits: true});
    return item ? bot.take(item) : done();
}

/** NPCs that drop coins, a weak character's to fight, and a tile among them. */
export interface Camp {
    readonly npcs: NpcDefs;
    readonly x: number;
    readonly y: number;
}

/** The camps, by name. */
export interface Camps {
    readonly AL_KHARID_MEN: Camp;
    readonly LUMBRIDGE_GOBLINS: Camp;
    readonly PORT_SARIM_GOBLINS: Camp;
}

/** Where coins are fought for: `Camp.LUMBRIDGE_GOBLINS`. */
export const Camp: Camps = {
    AL_KHARID_MEN: {npcs: NpcId.MAN_ALKHARID, x: 72, y: 675},
    LUMBRIDGE_GOBLINS: {npcs: NpcId.GOBLIN_LVL7, x: 114, y: 632},
    PORT_SARIM_GOBLINS: {npcs: NpcId.GOBLIN_LVL7, x: 293, y: 665},
};

/**
 * A shop: its keepers, the tile its keeper stands about, and the camp nearest
 * it whose coins pay for what it sells.
 */
export interface Shop {
    readonly name: string;
    readonly keepers: NpcDefs;
    readonly x: number;
    readonly y: number;
    readonly camp: Camp;
}

/** The shops, by name. */
export interface Shops {
    /** Lumbridge: a bronze pickaxe, bronze, iron and steel axes. */
    readonly BOB: Shop;
    /** Falador's general store: shears, a chisel, a hammer, a tinderbox. */
    readonly FALADOR_GENERAL: Shop;
    /** Port Sarim: nets, rods, a harpoon, a lobster pot, bait, feathers. */
    readonly GERRANT: Shop;
}

/** The shops: `Shop.GERRANT`. */
export const Shop: Shops = {
    BOB: {
        name: "Bob's axes",
        keepers: NpcId.BOB,
        x: 124,
        y: 669,
        camp: Camp.LUMBRIDGE_GOBLINS,
    },
    FALADOR_GENERAL: {
        name: "Falador's general store",
        keepers: [NpcId.SHOPKEEPER_FALADOR, NpcId.SHOP_ASSISTANT_FALADOR],
        x: 320,
        y: 535,
        camp: Camp.PORT_SARIM_GOBLINS,
    },
    GERRANT: {
        name: "Gerrant's fishing gear",
        keepers: NpcId.GERRANT,
        x: 279,
        y: 647,
        camp: Camp.PORT_SARIM_GOBLINS,
    },
};

/**
 * Gets `amount` coins: picks them up, or fights the camp's NPCs for them,
 * walking there first. Done when holding them.
 */
export function earnCoins(amount: number, camp: Camp): Action {
    if (bot.count(ItemId.COINS) >= amount) return done();
    if (fighting()) return idle();
    const coins = bot.nearestGroundItem(ItemId.COINS);
    if (coins) return bot.take(coins);
    const npc = bot.nearestNpc(camp.npcs, {inCombat: false});
    return npc ? bot.attack(npc) : bot.walkTo(camp.x, camp.y);
}

/**
 * What each shop asks for each item it sells, at its usual stock, by the shop's
 * name and the item's id, as the bot last saw the shop open; a shop not in it
 * the bot has not seen open, an item not in a shop's it does not sell.
 */
const prices = new Map<string, Map<number, number>>();

/**
 * What `buyOne` last logged it waits for; empty since it last bought. Held as
 * `prices` is, the library's own: no variable of the script's.
 */
const waiting = {logged: ""};

/** Logs what `buyOne` waits for, once as the wait begins. */
function logWait(why: string): void {
    if (why != waiting.logged) {
        waiting.logged = why;
        bot.log(why);
    }
}

/**
 * Buys one of `items` at `shop`: the cheapest it sells. Short of coins for it,
 * it earns them at the shop's camp first; at the shop, when it can buy none,
 * as none is in stock or the shop sells none of them, it waits there. It logs
 * what it waits for as the wait begins, and what it bought; the status it
 * leaves to the script. Done when holding one of them.
 */
export function buyOne(items: Items, shop: Shop): Action {
    if (bot.count(items) > 0) return done();
    const known = prices.get(shop.name);
    let price = Infinity;
    if (known) {
        for (const item of list(items)) {
            const asks = known.get(item.id);
            if (asks !== undefined && asks < price) price = asks;
        }
    }
    if (price != Infinity && bot.count(ItemId.COINS) < price) {
        logWait(`Earning ${price} coins for ${shop.name}`);
        return earnCoins(price, shop.camp);
    }
    if (toldToMove()) return moveOn();
    return (
        walkNear(shop.keepers, shop.x, shop.y) ??
        bot.openShop(shop.keepers) ??
        buyAtShop(items, shop)
    );
}

/**
 * At the open shop: notes its prices, and buys one of `items`, the first in
 * stock it can pay; else waits.
 */
function buyAtShop(items: Items, shop: Shop): Action {
    const keeper = bot.nearestNpc(shop.keepers);
    let known = prices.get(shop.name);
    if (!known) {
        known = new Map<number, number>();
        prices.set(shop.name, known);
    }
    let sold = false;
    let stocked = false;
    for (const item of list(items)) {
        // The keeper's price is at the usual stock. Where the keeper in view is
        // not the one talked to, the open shop's stands in while some are in
        // stock, no cheaper; with none in stock it is dearer than a restock
        // makes it, and is not kept.
        let usual = keeper ? keeper.shopPrice(item) : -1;
        if (!(usual >= 0) && bot.shopStock(item) > 0)
            usual = bot.shopPrice(item);
        if (usual >= 0 || bot.shopPrice(item) >= 0) sold = true;
        if (bot.shopStock(item) > 0) stocked = true;
        if (usual >= 0 && known.get(item.id) !== usual)
            known.set(item.id, usual);
    }
    for (const item of list(items)) {
        if (
            bot.shopStock(item) > 0 &&
            bot.shopPrice(item) <= bot.count(ItemId.COINS)
        ) {
            waiting.logged = "";
            bot.log(`Bought ${item} at ${shop.name}`);
            return bot.buy(item, 1);
        }
    }
    if (!sold) logWait(`Stuck at ${shop.name}: it sells none of them`);
    else if (stocked) logWait(`At ${shop.name}, short of coins`);
    else logWait(`At ${shop.name}, waiting for it to be in stock`);
    return idle();
}

/** Eats the first of `food` carried. */
export function eat(food: Items): Action {
    const item = bot.item(food);
    if (!item) return done(WARNING);
    return cutIn(bot.itemCommand(item));
}
