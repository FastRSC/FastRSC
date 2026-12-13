// Mines the best ore its level allows and banks it, leaving any fight, after MinerV2.

import {
    bankDeposit,
    breakOff,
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
        // Varrock's east bank, and the mine south of it. Copper is the best it can mine, leaving the iron to the miner.
        start: {x: 102, y: 513},
        stats: {Mining: 10},
        inventory: [{item: ItemId.IRON_PICKAXE, amount: 1}],
        bank: [{item: ItemId.LOBSTER, amount: 10}],
        // A sleeping bag too where fatigue is.
        radium: {
            bank: [
                {item: ItemId.LOBSTER, amount: 10},
                {item: ItemId.SLEEPING_BAG, amount: 1},
            ],
        },
    },
};

let banking = false;

const food: Items = [ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
const pickaxes: Items = [ItemId.IRON_PICKAXE, ItemId.BRONZE_PICKAXE];
const ores: Items = [ItemId.IRON_ORE, ItemId.COPPER_ORE];
const iron = [SceneryId.ROCK_IRON, SceneryId.ROCK_IRON2];

export function onTick(): Action {
    return (
        heal() ??
        flee() ??
        getPickaxe() ??
        provision() ??
        bank() ??
        getBag() ??
        sleep() ??
        mineBest() ??
        walkTo(75, 544)
    );
}

/** Out of a fight, eats when below half. */
function heal(): Action {
    return !bot.inCombat && lowHP() ? eat(food) : done();
}

/** Attacked, walks on to where it was going, which ends the fight once the game allows. */
function flee(): Action {
    return banking ? breakOff(102, 513) : breakOff(75, 544);
}

/** A pickaxe: from the bank when it may have one, else bought from Bob. */
function getPickaxe(): Action {
    if (bot.count(pickaxes) > 0) return done();
    if (bot.banked(pickaxes) != 0) return walkNear(NpcId.BANKER, 102, 513) ?? have(1, pickaxes, false);
    return buyOne(pickaxes, NpcId.BOB, 124, 669);
}

/** Some food carried, from the bank while it may have some. */
function provision(): Action {
    if (bot.count(food) > 0 || bot.banked(food) == 0) return done();
    return walkNear(NpcId.BANKER, 102, 513) ?? have(5, food, false);
}

/** Banks the ore once the pack is full, until none is left. */
function bank(): Action {
    if (inventoryFull() && !banking) banking = true;
    if (!banking) return done();
    if (bot.count(ores) == 0) {
        banking = false;
        return done();
    }
    return walkNear(NpcId.BANKER, 102, 513) ?? bankDeposit(ores);
}

/** Iron when the Mining level allows it and a rock has some, else copper. */
function mineBest(): Action {
    const rock = bot.nearestScenery(iron);
    const copper = [SceneryId.ROCK_COPPER, SceneryId.ROCK_COPPER2];
    return (rock && rock.def.level <= bot.level("Mining") ? gather(iron) : done()) ?? gather(copper);
}

/**
 * A sleeping bag, taken while the bank is open after banking, on Radium: Radium keeps fatigue and Kimchi does not, and
 * nothing seen tells it before fatigue has built.
 */
function getBag(): Action {
    if (bot.realm != "radium" || !bot.bankOpen || bot.count(ItemId.SLEEPING_BAG) > 0) return done();
    return bot.banked(ItemId.SLEEPING_BAG) > 0 ? have(1, ItemId.SLEEPING_BAG, false) : done();
}
