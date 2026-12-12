// Mines the best ore its level allows and banks it, leaving any fight, after MinerV2.

import {bot, done, type Action, type Items} from "@fastrsc/bot";
import {
    bankDeposit,
    breakOff,
    buyOne,
    eat,
    gather,
    have,
    inventoryFull,
    lowHP,
    walkNear,
    walkTo,
} from "@fastrsc/library";

let banking = false;

const food: Items = ["Shark", "Lobster", "Trout"];
const pickaxes: Items = ["Iron Pickaxe", "Bronze Pickaxe"];
const ores: Items = ["iron ore", "copper ore"];

export function onTick(): Action {
    return heal() ?? flee() ?? getPickaxe() ?? provision() ?? bank() ?? mineBest() ?? walkTo(75, 544);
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
    if (bot.banked(pickaxes) != 0) return walkNear("Banker", 102, 513) ?? have(1, pickaxes, false);
    return buyOne(pickaxes, "Bob", 124, 669);
}

/** Some food carried, from the bank while it may have some. */
function provision(): Action {
    if (bot.count(food) > 0 || bot.banked(food) == 0) return done();
    return walkNear("Banker", 102, 513) ?? have(5, food, false);
}

/** Banks the ore once the pack is full, until none is left. */
function bank(): Action {
    if (inventoryFull() && !banking) banking = true;
    if (!banking) return done();
    if (bot.count(ores) == 0) {
        banking = false;
        return done();
    }
    return walkNear("Banker", 102, 513) ?? bankDeposit(ores);
}

/** Iron when the Mining level allows it and a rock has some, else copper. */
function mineBest(): Action {
    const iron = bot.nearestScenery("Iron rocks");
    return (iron.level <= bot.level("Mining") ? gather("Iron rocks") : done()) ?? gather("Copper rocks");
}
