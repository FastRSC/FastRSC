// Mines the best ore its level allows and banks it, leaving any fight, after
// MinerV2.

import {buyOne, eat, gather, lowHP, Shop, sleep} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Varrock's east bank, and the mine south of it. Copper is the best it
        // can mine, leaving the iron to the miner.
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

const food: Items = [ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
const pickaxes: Items = [ItemId.IRON_PICKAXE, ItemId.BRONZE_PICKAXE];
const iron = [SceneryId.ROCK_IRON, SceneryId.ROCK_IRON2];
const copper = [SceneryId.ROCK_COPPER, SceneryId.ROCK_COPPER2];
const ironLevel = SceneryId.ROCK_IRON.level;
// Food from the bank once none is left, while it has some; a sleeping bag
// where fatigue is, when the bank has one; the ore banked.
const loadout: Loadout = {
    items: [
        {item: pickaxes, min: 1, target: 1},
        {item: food, min: 1, target: 5},
        ...(bot.realm == "radium"
            ? [{item: ItemId.SLEEPING_BAG, target: 1}]
            : []),
    ],
};

export function onTick(): Action {
    return (
        heal() ??
        getPickaxe() ??
        bot.ensureLoadout(loadout) ??
        flee() ??
        sleep() ??
        mineBest() ??
        bot.walkTo(75, 544)
    );
}

/** Out of a fight, eats when below half. */
function heal(): Action {
    return !bot.opponent && !bot.playerOpponent && lowHP() ? eat(food) : done();
}

/**
 * Attacked, walks on to the rocks, which ends the fight once the game allows;
 * on the way to the bank, the walk there does.
 */
function flee(): Action {
    if (!bot.opponent && !bot.playerOpponent) return done();
    return bot.walkTo(75, 544);
}

/** A pickaxe: the bank's, else bought from Bob in Lumbridge. */
function getPickaxe(): Action {
    return bot.count(pickaxes) == 0 && bot.banked(pickaxes) == 0
        ? buyOne(pickaxes, Shop.BOB)
        : done();
}

/** Iron when the Mining level allows it and a rock has some, else copper. */
function mineBest(): Action {
    return (
        (ironLevel <= bot.level("Mining") ? gather(iron) : done()) ??
        gather(copper)
    );
}
