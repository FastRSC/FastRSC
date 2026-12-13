// Mines iron and banks the ore.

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
let oreHeld = 0;
let oreAt = 0;

const food: Items = [ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
const pickaxes: Items = [ItemId.IRON_PICKAXE, ItemId.BRONZE_PICKAXE];
const ores: Items = [ItemId.IRON_ORE, ItemId.COPPER_ORE];
const fiveMinutes = 300000 / bot.tickMs;

export function onTick(): Action {
    return (
        heal() ??
        fight() ??
        getPickaxe() ??
        giveUp() ??
        bank() ??
        getBag() ??
        sleep() ??
        gather([SceneryId.ROCK_IRON, SceneryId.ROCK_IRON2]) ??
        walkTo(75, 544)
    );
}

/** Eats when low, fetching food from the bank when out. */
function heal(): Action {
    if (!lowHP()) return done();
    if (bot.count(food) == 0) return walkNear(NpcId.BANKER, 102, 513) ?? have(5, food, false);
    return eat(food);
}

/** A fight is fought out: the game does not let the bot walk away for its first rounds. */
function fight(): Action {
    return bot.inCombat ? idle() : done();
}

/** A pickaxe: from the bank when it may have one, else bought from Bob with coins from goblins (a bronze one is 1). */
function getPickaxe(): Action {
    if (bot.count(pickaxes) > 0) return done();
    if (bot.banked(pickaxes) != 0) return walkNear(NpcId.BANKER, 102, 513) ?? have(1, pickaxes, false);
    // Without a pickaxe there is nothing else to do: wait for something to change.
    return haveCoins(1) ?? walkNear(NpcId.BOB, 124, 669) ?? shopBuy(1, pickaxes, NpcId.BOB) ?? idle();
}

/** Stops when the ore carried has not changed for 5 minutes. */
function giveUp(): Action {
    if (bot.count(ores) != oreHeld || bot.sleeping) {
        oreHeld = bot.count(ores);
        oreAt = bot.now;
    }
    return bot.now >= oreAt + fiveMinutes ? bot.stop("No ore for 5 minutes") : done();
}

/** Counts a trip when the pack fills, then banks until it is empty, even after it stops being full. */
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
    return walkNear(NpcId.BANKER, 102, 513) ?? bankDeposit(ores);
}

/**
 * A sleeping bag, taken while the bank is open after banking, on Radium: Radium keeps fatigue and Kimchi does not, and
 * nothing seen tells it before fatigue has built.
 */
function getBag(): Action {
    if (bot.realm != "radium" || !bot.bankOpen || bot.count(ItemId.SLEEPING_BAG) > 0) return done();
    return bot.banked(ItemId.SLEEPING_BAG) > 0 ? have(1, ItemId.SLEEPING_BAG, false) : done();
}
