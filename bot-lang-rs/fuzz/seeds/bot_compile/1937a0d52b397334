// Chops willows and banks the logs, sleeping in a bag when tired. On Kimchi it chops with a dragon woodcutting axe
// when it has one; on Radium, which has none, with the others, and it packs a sleeping bag.

import {
    bankDeposit,
    eat,
    gather,
    have,
    haveCoins,
    inventoryFull,
    lowHP,
    shopBuy,
    sleep,
    walkNear,
    walkTo,
} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Seers' Village: the bank, and the willows north of it.
        start: {x: 501, y: 456},
        stats: {Woodcut: 30},
        inventory: [{item: ItemId.IRON_AXE, amount: 1}],
        // A sleeping bag where fatigue is.
        radium: {bank: [{item: ItemId.SLEEPING_BAG, amount: 1}]},
        // An iron axe in hand, and the dragon woodcutting axe that Kimchi has, which the game chops with first.
        kimchi: {
            inventory: [
                {item: ItemId.IRON_AXE, amount: 1, worn: true},
                {item: ItemId.DRAGON_WOODCUTTING_AXE, amount: 1},
            ],
        },
    },
};

let trips = 0;
let banking = false;
let logsHeld = 0;
let logsAt = 0;

const food: Items = [ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
// Radium has no dragon woodcutting axe: counting one there would stop the bot.
const dragonAxe: Items = bot.realm == "kimchi" ? [ItemId.DRAGON_WOODCUTTING_AXE] : [];
const axes: Items = [
    ...dragonAxe,
    ItemId.RUNE_AXE,
    ItemId.ADAMANTITE_AXE,
    ItemId.MITHRIL_AXE,
    ItemId.STEEL_AXE,
    ItemId.IRON_AXE,
    ItemId.BRONZE_AXE,
];
const logs: Items = [ItemId.WILLOW_LOGS, ItemId.OAK_LOGS, ItemId.LOGS];
const fiveMinutes = 300000 / bot.tickMs;

export function onTick(): Action {
    return (
        heal() ??
        fight() ??
        getAxe() ??
        have(1, axes, true) ??
        giveUp() ??
        bank() ??
        getBag() ??
        sleep() ??
        gather(SceneryId.TREE_WILLOW) ??
        walkTo(506, 440)
    );
}

/** Eats when low, fetching food from the bank when out. */
function heal(): Action {
    if (!lowHP()) return done();
    if (bot.count(food) == 0) return walkNear(NpcId.BANKER, 501, 450) ?? have(5, food, false);
    return eat(food);
}

/** A fight is fought out: the game does not let the bot walk away for its first rounds. */
function fight(): Action {
    return bot.inCombat ? idle() : done();
}

/** An axe: from the bank when it may have one, else bought from Bob with coins from goblins (a bronze axe is 16). */
function getAxe(): Action {
    if (bot.count(axes) > 0) return done();
    if (bot.banked(axes) != 0) return walkNear(NpcId.BANKER, 501, 450) ?? have(1, axes, false);
    // Without an axe there is nothing else to do: wait for something to change.
    return haveCoins(16) ?? walkNear(NpcId.BOB, 124, 669) ?? shopBuy(1, axes, NpcId.BOB) ?? idle();
}

/**
 * A sleeping bag, taken while the bank is open after banking, on Radium: Radium keeps fatigue and Kimchi does not, and
 * nothing seen tells it before fatigue has built.
 */
function getBag(): Action {
    if (bot.realm != "radium" || !bot.bankOpen || bot.count(ItemId.SLEEPING_BAG) > 0) return done();
    return bot.banked(ItemId.SLEEPING_BAG) > 0 ? have(1, ItemId.SLEEPING_BAG, false) : done();
}

/** Stops when the logs carried have not changed for 5 minutes, asleep or not. */
function giveUp(): Action {
    if (bot.count(logs) != logsHeld || bot.sleeping) {
        logsHeld = bot.count(logs);
        logsAt = bot.now;
    }
    return bot.now >= logsAt + fiveMinutes ? bot.stop("No logs for 5 minutes") : done();
}

/** Counts a trip when the pack fills, then banks until it is empty, even after it stops being full. */
function bank(): Action {
    if (inventoryFull() && !banking) {
        trips += 1;
        banking = true;
    }
    if (!banking) return done();
    if (bot.count(logs) == 0) {
        banking = false;
        return done();
    }
    return walkNear(NpcId.BANKER, 501, 450) ?? bankDeposit(logs);
}
