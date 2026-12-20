// Chops willows and banks the logs, sleeping in a bag when tired. On Kimchi it
// chops with a dragon woodcutting axe when it has one; on Radium, which has
// none, with the others, and it packs a sleeping bag.

import {
    bagFromBank,
    bankDeposit,
    buyOne,
    eat,
    gather,
    have,
    inventoryFull,
    lowHP,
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
        // An iron axe in hand, and the dragon woodcutting axe that Kimchi has,
        // which the game chops with first.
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

const food: Items = [ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
// Radium has no dragon woodcutting axe: counting one there would stop the bot.
const dragonAxe: Items =
    bot.realm == "kimchi" ? [ItemId.DRAGON_WOODCUTTING_AXE] : [];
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

export function onTick(): Action {
    return (
        heal() ??
        getAxe() ??
        have(1, axes, true) ??
        fight() ??
        bank() ??
        bagFromBank() ??
        sleep() ??
        gather(SceneryId.TREE_WILLOW) ??
        walkTo(506, 440)
    );
}

/**
 * Eats when low, fetching food from the bank when out, while it may have some.
 */
function heal(): Action {
    if (!lowHP()) return done();
    if (bot.count(food) > 0) return eat(food);
    if (bot.banked(food) == 0) return done();
    return (
        walkNear(NpcId.BANKER, 501, 450) ??
        have(5, food, false)
    );
}

/**
 * A fight is broken off by walking on to the bank or the willows, whichever it
 * is going to, once the game lets it. One for coins for an axe is its own.
 */
function fight(): Action {
    if (!bot.opponent && !bot.playerOpponent) return done();
    return banking ? walkTo(501, 450) : walkTo(506, 440);
}

/**
 * An axe: from the bank when it may have one, else the cheapest Bob sells,
 * bought with coins from goblins.
 */
function getAxe(): Action {
    if (bot.count(axes) > 0) return done();
    if (bot.banked(axes) != 0)
        return (
            walkNear(NpcId.BANKER, 501, 450) ??
            have(1, axes, false)
        );
    return buyOne(axes, NpcId.BOB, 124, 669);
}

/**
 * Counts a trip when the pack fills, then banks until it is empty, even after
 * it stops being full.
 */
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
    return (
        walkNear(NpcId.BANKER, 501, 450) ??
        bankDeposit(logs)
    );
}
