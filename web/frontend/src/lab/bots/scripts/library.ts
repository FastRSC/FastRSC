// @fastrsc/library: what is made of bot's commands. A function that acts returns its action: commands to send, or
// done() when there is nothing to send, done(WARNING) when nothing can be done; one that does not is a condition. It
// uses only what every script has built in, and names only defs both realms have, so that it serves either realm.

/** No free slot. */
export function inventoryFull() {
    return bot.freeSlots == 0;
}

/** Hits below half. */
export function lowHP() {
    return bot.level("Hits") * 2 < bot.maxLevel("Hits");
}

/**
 * Poisoned: the game took hits for poison in the last 32 ticks, the time between two, and no cure poison or antidote
 * was drunk since. Past the last hit of a poison, and for up to 32 ticks after a death, it says so still.
 */
export function poisoned() {
    const hit = bot.heardAt("You are poisioned!");
    return bot.now - hit <= 32 && !(bot.heardAt("cure poison potion") > hit) && !(bot.heardAt("poison antidote") > hit);
}

/** Walks to the tile, through a shut door near it when one is in the way; done when standing on it. */
export function walkTo(x: number, y: number): Action {
    if (bot.x == x && bot.y == y) return done();
    if (!bot.reachable(x, y)) return openDoorNear(x, y) ?? done(WARNING);
    return bot.walk(x, y);
}

/** Opens the shut door nearest the tile, within 5 tiles of it, when the bot can get to it. */
function openDoorNear(x: number, y: number): Action {
    let door: Wall | undefined;
    let nearest = 6;
    for (const wall of bot.walls) {
        const d = Math.max(Math.abs(wall.x - x), Math.abs(wall.y - y));
        if (d < nearest && openable(wall)) {
            door = wall;
            nearest = d;
        }
    }
    return door ? bot.interact(door, "Open") : done();
}

/** A shut door the bot can get beside: on its own tile, or the tile across its north or west edge. */
function openable(wall: Wall): boolean {
    if (!wall.def.commands.includes("Open")) return false;
    return bot.reachable(wall.x, wall.y) || bot.reachable(wall.x, wall.y - 1) || bot.reachable(wall.x - 1, wall.y);
}

/** Walks toward the tile until one of `npcs` is in view. Done when one is. */
export function walkNear(npcs: NpcDefs, x: number, y: number): Action {
    return bot.nearestNpc(npcs) ? done() : walkTo(x, y);
}

/** Walks out of a fight toward the tile, once the game lets it: after the opponent's third swing. Done out of a fight. */
export function breakOff(x: number, y: number): Action {
    if (!bot.inCombat) return done();
    if (bot.combatRounds < 3) return idle();
    return bot.walk(x, y);
}

/**
 * The game has warned that the bot stands still too long, and it has not moved since: unless it moves, the game logs it
 * out `bot.idleTimeOut` ticks after the warning.
 */
export function toldToMove() {
    return bot.heardAt("Please move to a new area") >= bot.movedAt;
}

/**
 * Once told to move, steps onto a free tile beside it, which the game counts as moving; the next rungs walk it back.
 * Done otherwise, and in a fight, which the rungs after it fight out, unless the fight's ticks count towards the logout
 * and it is 15 s off: then it walks away from an NPC once the game lets it, but for one of `noRetreat`'s.
 */
export function moveOn(): Action {
    if (!toldToMove()) return done();
    const foe = bot.opponent;
    if (bot.inCombat && !(logoutNear() && foe && !noRetreat(foe) && bot.combatRounds >= 3)) return done();
    return (
        stepTo(bot.x + 1, bot.y) ??
        stepTo(bot.x - 1, bot.y) ??
        stepTo(bot.x, bot.y + 1) ??
        stepTo(bot.x, bot.y - 1) ??
        stepTo(bot.x + 1, bot.y + 1) ??
        stepTo(bot.x - 1, bot.y - 1) ??
        stepTo(bot.x + 1, bot.y - 1) ??
        stepTo(bot.x - 1, bot.y + 1) ??
        done(WARNING, "No free tile beside it")
    );
}

/**
 * An NPC a step out of a fight with ends it badly, whose fight is better fought out. A retreat from Nazastarool sends
 * the bot out of its tomb (ShiloVillageNazastarool.java:94-96, :188-197), and one from Nezikchened or, in his quest's
 * fight, San Tojalon removes him (LegendsQuestNezikchened.java:91-103, LegendsQuestSanTojalon.java:108-115); attacking a
 * Monk of Zamorak again curses the bot's Attack, Strength, Defense and Hits (Zamorak.java:39-47, :79-96).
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

/** In a fight whose ticks count towards the logout for standing still, within 15 s of it. */
function logoutNear() {
    const warned = bot.heardAt("Please move to a new area");
    return bot.idleInFights && bot.now - warned >= bot.idleTimeOut - 15000 / bot.tickMs;
}

function stepTo(x: number, y: number): Action {
    return !bot.blocked(x, y) && bot.reachable(x, y) ? bot.walk(x, y) : done();
}

/**
 * Chops, mines or picks the nearest of `scenery` the bot can get to, batch after batch, stepping aside when told;
 * never done.
 */
export function gather(scenery: SceneryDefs): Action {
    if (toldToMove()) return moveOn();
    if (inventoryFull()) return done(WARNING);
    const target = bot.nearestScenery(scenery);
    if (!target) return done(WARNING);
    return bot.interact(target);
}

/**
 * Fishes at the nearest of `spots` the bot can get to with `command` (Net, Bait, Harpoon, Cage), cast after cast,
 * stepping aside when told.
 */
export function fish<D extends SceneryDef>(spots: OneOrMany<D>, command: CommandOf<D>): Action {
    if (toldToMove()) return moveOn();
    if (inventoryFull()) return done(WARNING);
    const spot = bot.nearestScenery(spots, {command});
    if (!spot) return done(WARNING);
    return bot.interact(spot, command);
}

/**
 * Sleeps in a sleeping bag once fatigue is high, until rested: where the game keeps fatigue, gathering stops at 100.
 * Done when not tired, or asleep and rested, as the answer wakes it.
 */
export function sleep(): Action {
    if (bot.sleeping) return bot.fatigue == 0 ? bot.answerSleep() : idle();
    if (bot.fatigue < 90) return done();
    const bag = bot.item(ItemId.SLEEPING_BAG);
    if (!bag) return done(WARNING, "No sleeping bag");
    return cutIn(bot.itemCommand(bag));
}

// The server drops a busy player's commands, and a walk is the one command that ends a batch, after its attempt: with
// the walk in front, the click lands the tick the batch ends.
function cutIn(click: Action): Action {
    return bot.batching ? [bot.walk(bot.x, bot.y), click] : click;
}

/** Opens the bank: talks to the nearest banker and asks for it. Done when it is open. */
export function openBank(): Action {
    if (bot.bankOpen) return done();
    if (bot.menu.length > 0) return bot.answer("access my bank");
    // Al Kharid's and Shilo Village's bankers are defs of their own.
    const banker = bot.nearestNpc([NpcId.BANKER, NpcId.BANKER_ALKHARID, NpcId.JUNGLE_BANKER]);
    if (!banker) return done(WARNING);
    return cutIn(bot.talkTo(banker));
}

/** Banks every one of `items` in the inventory, keeping what is worn. Done when none are. */
export function bankDeposit(items: Items): Action {
    if (packed(items) == 0) return done();
    if (!bot.bankOpen) return openBank();
    // A deposit takes the item's last slots first, a worn one among them (BankPackets.java:239-288): one worn in the
    // inventory past a carried one is worn from the first slot instead, which the deposit leaves.
    for (const item of list(items)) {
        const first = bot.item(item);
        if (packed(item) > 0 && first && !first.worn && wornInPack(item)) return bot.equip(first);
    }
    // Every item in one tick: the server takes them in order.
    let deposits: Action[] = [];
    for (const item of list(items)) {
        if (packed(item) > 0) deposits = [...deposits, bot.deposit(item, packed(item))];
    }
    return deposits;
}

/** Whether `item` is worn in the inventory, as a world without an equipment tab keeps it. */
function wornInPack(item: ItemDef): boolean {
    for (const slot of bot.inventory) {
        if (slot.worn && list(item).includes(slot.def)) return true;
    }
    return false;
}

/** How many of `items` the inventory holds unworn. */
export function packed(items: Items): number {
    let n = 0;
    for (const slot of bot.inventory) {
        if (!slot.worn && list(items).includes(slot.def)) n += slot.amount;
    }
    return n;
}

/** Takes `n` of `items` out of the bank. Done when holding them. */
export function bankWithdraw(n: number, items: Items): Action {
    if (bot.count(items) >= n) return done();
    if (bot.banked(items) == 0) return done(WARNING);
    if (!bot.bankOpen) return openBank();
    for (const item of list(items)) {
        if (bot.banked(item) > 0) return bot.withdraw(item, Math.min(n - bot.count(items), bot.banked(item)));
    }
    return done(WARNING, "Nothing to withdraw");
}

/** Opens the shop of the nearest of `keepers`. Done when it is open. */
export function openShop(keepers: NpcDefs): Action {
    if (bot.shopOpen) return done();
    if (bot.menu.length > 0) return bot.answer(shopOption());
    const keeper = bot.nearestNpc(keepers);
    if (!keeper) return done(WARNING);
    return cutIn(bot.talkTo(keeper));
}

/** The keeper's option that opens the shop: "what are you selling?", or "Yes please!" to seeing its items. */
function shopOption(): string {
    for (const option of bot.menu) {
        if (option.includes("sell")) return "sell";
    }
    return "Yes please";
}

/** Buys `n` of `items`, one at a time: the first the shop has and the bot can pay for. Done when holding them. */
export function shopBuy(n: number, items: Items, keepers: NpcDefs): Action {
    if (bot.count(items) >= n) return done();
    if (!bot.shopOpen) return openShop(keepers);
    for (const item of list(items)) {
        if (bot.shopStock(item) > 0 && bot.shopPrice(item) <= bot.count(ItemId.COINS)) return bot.buy(item);
    }
    return done(WARNING, "Nothing to buy");
}

/** Picks up the nearest of `items` lying within `r` tiles of (x, y) that the bot has room for. Done when none is. */
export function pickUp(items: Items, x: number, y: number, r: number): Action {
    let nearest: GroundItem | undefined;
    for (const item of bot.groundItems) {
        if ((nearest == undefined || item.distance < nearest.distance) && lootable(item, items, x, y, r))
            nearest = item;
    }
    return nearest ? bot.take(nearest) : done();
}

function lootable(item: GroundItem, items: Items, x: number, y: number, r: number): boolean {
    if (!list(items).includes(item.def)) return false;
    if (Math.max(Math.abs(item.x - x), Math.abs(item.y - y)) > r) return false;
    // A full pack still takes coins onto the stack it holds.
    if (inventoryFull() && !(item.def == ItemId.COINS && bot.count(ItemId.COINS) > 0)) return false;
    return bot.reachable(item.x, item.y);
}

/** Gets `amount` coins: picks them up, or fights goblins for them. Done when holding them. */
export function haveCoins(amount: number): Action {
    if (bot.count(ItemId.COINS) >= amount) return done();
    if (bot.inCombat) return idle();
    const coins = bot.nearestGroundItem(ItemId.COINS);
    if (coins) return bot.take(coins);
    const goblin = bot.nearestNpc([NpcId.GOBLIN_LVL7, NpcId.GOBLIN_LVL13], {inCombat: false});
    if (!goblin) return done(WARNING);
    return bot.attack(goblin);
}

/**
 * Buys one of `items` from `keeper`, whose shop is near (x, y): the cheapest it sells, with coins from goblins when
 * short. Done when holding one of them.
 */
export function buyOne(items: Items, keeper: NpcDefs, x: number, y: number): Action {
    if (bot.count(items) > 0) return done();
    const shop = bot.nearestNpc(keeper);
    let price = Infinity;
    for (const item of list(items)) {
        const asks = shop?.shopPrice(item) ?? Infinity;
        if (asks < price) price = asks;
    }
    // A shop not open has no prices till the bot has seen it: a coin takes the bot there to look.
    if (price == Infinity) {
        if (bot.shopOpen) return done(WARNING, "The shop sells none of them");
        price = 1;
    }
    return haveCoins(price) ?? walkNear(keeper, x, y) ?? shopBuy(1, items, keeper) ?? idle();
}

/** Gets `n` of `items` from the bank, and wears one if `worn`. Done when holding them, and wearing one if `worn`. */
export function have(n: number, items: Items, worn: boolean): Action {
    if (bot.count(items) < n) return bankWithdraw(n, items);
    if (!worn || bot.wearing(items)) return done();
    const item = bot.item(items, {worn: false});
    return item ? bot.equip(item) : done(WARNING);
}

/** Eats the first of `food` carried. */
export function eat(food: Items): Action {
    const item = bot.item(food);
    if (!item) return done(WARNING);
    return cutIn(bot.itemCommand(item));
}
