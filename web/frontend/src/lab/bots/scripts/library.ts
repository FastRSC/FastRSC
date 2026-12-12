// @fastrsc/library: what is made of @fastrsc/bot's commands. A function that acts returns its action: commands to
// send, or done() when there is nothing to send, done(WARNING) when nothing can be done; one that does not is a
// condition.

import {
    bot,
    answer,
    attack,
    buy,
    deposit,
    done,
    equip,
    idle,
    interact,
    interact2,
    itemCommand,
    list,
    talkTo,
    take,
    walk,
    withdraw,
    WARNING,
    type Action,
    type GroundItem,
    type Items,
    type NpcNames,
    type Scenery,
    type SceneryNames,
    type Wall,
} from "@fastrsc/bot";

/** No free slot. */
export function inventoryFull() {
    return bot.freeSlots == 0;
}

/** Hits below half. */
export function lowHP() {
    return bot.level("Hits") * 2 < bot.maxLevel("Hits");
}

/** Walks to the tile, through a shut door near it when one is in the way; done when standing on it. */
export function walkTo(x: number, y: number): Action {
    if (bot.x == x && bot.y == y) return done();
    if (!bot.reachable(x, y)) return openDoorNear(x, y) ?? done(WARNING);
    return walk(x, y);
}

/** Opens the shut door nearest the tile, within 5 tiles of it, when the bot can get to it. */
function openDoorNear(x: number, y: number): Action {
    let nearest = 6;
    for (const wall of bot.walls) {
        const d = Math.max(Math.abs(wall.x - x), Math.abs(wall.y - y));
        if (d < nearest && openable(wall)) nearest = d;
    }
    for (const wall of bot.walls) {
        const d = Math.max(Math.abs(wall.x - x), Math.abs(wall.y - y));
        if (d == nearest && openable(wall)) return interact(wall);
    }
    return done();
}

/** A shut door the bot can get beside: on its own tile, or the tile across its north or west edge. */
function openable(wall: Wall): boolean {
    if (wall.command1 != "Open") return false;
    return bot.reachable(wall.x, wall.y) || bot.reachable(wall.x, wall.y - 1) || bot.reachable(wall.x - 1, wall.y);
}

/** Walks toward the tile until one of `npcs` is in view. Done when one is. */
export function walkNear(npcs: NpcNames, x: number, y: number): Action {
    return bot.nearestNpc(npcs).exists ? done() : walkTo(x, y);
}

/** Walks out of a fight toward the tile, once the game lets it: after the opponent's third swing. Done out of a fight. */
export function breakOff(x: number, y: number): Action {
    if (!bot.inCombat) return done();
    if (bot.combatRounds < 3) return idle();
    return walk(x, y);
}

/** Picks the open menu's option containing `text`. */
export function choose(text: string): Action {
    let i = 0;
    for (const option of bot.menu) {
        if (option.includes(text)) return answer(i);
        i += 1;
    }
    return done(WARNING, `No "${text}" in the menu`);
}

/** Steps onto a free tile beside it: the game logs out a character that stands still too long. */
export function moveOn(): Action {
    return (
        stepTo(bot.x + 1, bot.y) ??
        stepTo(bot.x - 1, bot.y) ??
        stepTo(bot.x, bot.y + 1) ??
        stepTo(bot.x, bot.y - 1) ??
        done(WARNING, "No free tile beside it")
    );
}

function stepTo(x: number, y: number): Action {
    return !bot.blocked(x, y) && bot.reachable(x, y) ? walk(x, y) : done();
}

/** Chops, mines or picks the nearest of `scenery` in view, batch after batch, stepping aside when told; never done. */
export function gather(scenery: SceneryNames): Action {
    if (bot.stillTicks >= 450) return moveOn();
    if (inventoryFull()) return done(WARNING);
    const target = bot.nearestScenery(scenery);
    if (!target.exists) return done(WARNING);
    if (!bot.reachable(target.x, target.y)) return done(WARNING);
    return interact(target);
}

// The server drops a busy player's commands, and a walk is the one command that ends a batch, after its attempt: with
// the walk in front, the click lands the tick the batch ends.
function cutIn(click: Action): Action {
    return bot.batching ? [walk(bot.x, bot.y), click] : click;
}

/** Opens the bank: talks to the nearest banker and asks for it. Done when it is open. */
export function openBank(): Action {
    if (bot.bankOpen) return done();
    if (bot.menu.length > 0) return choose("access my bank");
    // Shilo Village's bankers have a name of their own.
    const banker = bot.nearestNpc(["Banker", "Jungle Banker"]);
    if (!banker.exists) return done(WARNING);
    return cutIn(talkTo(banker));
}

/** Banks every one of `items` carried. Done when none are. */
export function bankDeposit(items: Items): Action {
    if (bot.count(items) == 0) return done();
    if (!bot.bankOpen) return openBank();
    // Every item in one tick: the server takes them in order.
    let deposits: Action[] = [];
    for (const item of list(items)) {
        if (bot.count(item) > 0) deposits = [...deposits, deposit(item, bot.count(item))];
    }
    return deposits;
}

/** Takes `n` of `items` out of the bank. Done when holding them. */
export function bankWithdraw(n: number, items: Items): Action {
    if (bot.count(items) >= n) return done();
    if (bot.banked(items) == 0) return done(WARNING);
    if (!bot.bankOpen) return openBank();
    for (const item of list(items)) {
        if (bot.banked(item) > 0) return withdraw(item, Math.min(n - bot.count(items), bot.banked(item)));
    }
    return done(WARNING, "Nothing to withdraw");
}

/** Opens the shop of the nearest of `keepers`. Done when it is open. */
export function openShop(keepers: NpcNames): Action {
    if (bot.shopOpen) return done();
    if (bot.menu.length > 0) return choose(shopOption());
    const keeper = bot.nearestNpc(keepers);
    if (!keeper.exists) return done(WARNING);
    return cutIn(talkTo(keeper));
}

/** The keeper's option that opens the shop: "what are you selling?", or "Yes please!" to seeing its items. */
function shopOption(): string {
    for (const option of bot.menu) {
        if (option.includes("sell")) return "sell";
    }
    return "Yes please";
}

/** Buys `n` of `items`, one at a time: the first the shop has and the bot can pay for. Done when holding them. */
export function shopBuy(n: number, items: Items, keepers: NpcNames): Action {
    if (bot.count(items) >= n) return done();
    if (!bot.shopOpen) return openShop(keepers);
    for (const item of list(items)) {
        if (bot.shopStock(item) > 0 && bot.shopPrice(item) <= bot.count("Coins")) return buy(item);
    }
    return done(WARNING, "Nothing to buy");
}

/** Picks up the nearest of `items` lying within `r` tiles of (x, y) that the bot has room for. Done when none is. */
export function pickUp(items: Items, x: number, y: number, r: number): Action {
    let nearest = Infinity;
    for (const item of bot.groundItems) {
        if (lootable(item, items, x, y, r)) nearest = Math.min(nearest, item.distance);
    }
    for (const item of bot.groundItems) {
        if (item.distance == nearest && lootable(item, items, x, y, r)) return take(item);
    }
    return done();
}

function lootable(item: GroundItem, items: Items, x: number, y: number, r: number): boolean {
    if (!list(items).includes(item.name)) return false;
    if (Math.max(Math.abs(item.x - x), Math.abs(item.y - y)) > r) return false;
    // A full pack still takes coins onto the stack it holds.
    if (inventoryFull() && !(item.name == "Coins" && bot.count("Coins") > 0)) return false;
    return bot.reachable(item.x, item.y);
}

/** Gets `amount` coins: picks them up, or fights goblins for them. Done when holding them. */
export function haveCoins(amount: number): Action {
    if (bot.count("Coins") >= amount) return done();
    if (bot.inCombat) return idle();
    const coins = bot.nearestGroundItem("Coins");
    if (coins.exists) return take(coins);
    const goblin = bot.nearestNpc("Goblin");
    if (!goblin.exists) return done(WARNING);
    return attack(goblin);
}

/**
 * Buys one of `items` from `keeper`, whose shop is near (x, y): the cheapest it sells, with coins from goblins when
 * short. Done when holding one of them.
 */
export function buyOne(items: Items, keeper: NpcNames, x: number, y: number): Action {
    if (bot.count(items) > 0) return done();
    const shop = bot.nearestNpc(keeper);
    let price = Infinity;
    for (const item of list(items)) {
        if (shop.shopPrice(item) < price) price = shop.shopPrice(item);
    }
    // A shop not open has no prices till the bot has seen it: a coin takes the bot there to look.
    if (price == Infinity) {
        if (bot.shopOpen) return done(WARNING, "The shop sells none of them");
        price = 1;
    }
    return haveCoins(price) ?? walkNear(keeper, x, y) ?? shopBuy(1, items, keeper) ?? idle();
}

/**
 * Fishes with `command` (Net, Bait, Harpoon, Cage) at the nearest spot in view that has it, cast after cast, stepping
 * aside when told.
 */
export function fish(command: string): Action {
    if (bot.stillTicks >= 450) return moveOn();
    if (inventoryFull()) return done(WARNING);
    let nearest = Infinity;
    for (const spot of bot.scenery) {
        if (fishes(spot, command)) nearest = Math.min(nearest, spot.distance);
    }
    for (const spot of bot.scenery) {
        if (spot.distance == nearest && fishes(spot, command)) {
            return spot.command1 == command ? interact(spot) : interact2(spot);
        }
    }
    return done(WARNING);
}

function fishes(spot: Scenery, command: string): boolean {
    if (spot.name != "fish" || (spot.command1 != command && spot.command2 != command)) return false;
    return bot.reachable(spot.x, spot.y);
}

/** Gets `n` of `items` from the bank, and wears one if `worn`. Done when holding them, and wearing one if `worn`. */
export function have(n: number, items: Items, worn: boolean): Action {
    if (bot.count(items) < n) return bankWithdraw(n, items);
    if (worn && !bot.wearing(items)) return equip(bot.item(items));
    return done();
}

/** Eats the first of `food` carried. */
export function eat(food: Items): Action {
    const item = bot.item(food);
    if (!item.exists) return done(WARNING);
    return cutIn(itemCommand(item));
}
