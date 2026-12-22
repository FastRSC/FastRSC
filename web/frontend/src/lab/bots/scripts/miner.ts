// Mines iron and banks the ore.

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
        // Varrock's east bank, and the mine south of it.
        start: {x: 102, y: 513},
        stats: {Mining: 40},
        inventory: [{item: ItemId.IRON_PICKAXE, amount: 1}],
        // A sleeping bag where fatigue is.
        radium: {bank: [{item: ItemId.SLEEPING_BAG, amount: 1}]},
    },
};

let trips = 0;
let banking = false;

const food: Items = [ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
const pickaxes: Items = [ItemId.IRON_PICKAXE, ItemId.BRONZE_PICKAXE];
const ores: Items = [ItemId.IRON_ORE, ItemId.COPPER_ORE];
const rocks = [SceneryId.ROCK_IRON, SceneryId.ROCK_IRON2];

export function onTick(): Action {
    return (
        heal() ??
        getPickaxe() ??
        fight() ??
        bank() ??
        bagFromBank() ??
        sleep() ??
        gather(rocks) ??
        walkTo(75, 544)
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
        walkNear(NpcId.BANKER, 102, 513) ??
        have(5, food, false)
    );
}

/**
 * A fight is broken off by walking on to the bank or the rocks, whichever it is
 * going to, once the game lets it. One for coins for a pickaxe is its own.
 */
function fight(): Action {
    if (!bot.opponent && !bot.playerOpponent) return done();
    return banking ? walkTo(102, 513) : walkTo(75, 544);
}

/**
 * A pickaxe: from the bank when it may have one, else bought from Bob with
 * coins from goblins.
 */
function getPickaxe(): Action {
    if (bot.count(pickaxes) > 0) return done();
    if (bot.banked(pickaxes) != 0)
        return (
            walkNear(NpcId.BANKER, 102, 513) ??
            have(1, pickaxes, false)
        );
    return buyOne(pickaxes, NpcId.BOB, 124, 669);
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
    if (bot.count(ores) == 0) {
        banking = false;
        return done();
    }
    return (
        walkNear(NpcId.BANKER, 102, 513) ??
        bankDeposit(ores)
    );
}
