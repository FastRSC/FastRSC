// Nets shrimps, cooks them on the kitchen's range once the pack is full, and banks them, after FishCookV2.

import {bot, done, drop, idle, use, type Action, type Items} from "@fastrsc/bot";
import {bankDeposit, breakOff, buyOne, fish, have, inventoryFull, walkNear, walkTo} from "@fastrsc/library";

const tackle: Items = "Net";
const method = "Net";
const raw: Items = ["Raw Shrimp", "Raw Anchovies"];
const cooked: Items = ["Shrimp", "Anchovies"];
const burnt: Items = "Burnt fish";
const spotX = 88;
const spotY = 716;
// The tile beside the range, inside the kitchen.
const standX = 87;
const standY = 684;

let banking = false;

export function onTick(): Action {
    return breakOff(spotX, spotY) ?? getTackle() ?? shedBurnt() ?? cook() ?? bank() ?? toSpot() ?? cast();
}

/** The tackle: from the bank when it may have it, else bought at the general store. */
function getTackle(): Action {
    if (bot.count(tackle) > 0) return done();
    if (bot.banked(tackle) != 0) return walkNear("Banker", 89, 694) ?? have(1, tackle, false);
    return buyOne(tackle, "Shopkeeper", 55, 683);
}

/** Drops burnt fish. */
function shedBurnt(): Action {
    const one = bot.item(burnt);
    return one.exists ? drop(one) : done();
}

/** With raw fish aboard and the pack full, or already at the range, carries them there and cooks them. */
function cook(): Action {
    const one = bot.item(raw);
    if (!one.exists) return done();
    const range = bot.nearestScenery("Range");
    const atRange = range.exists && range.distance <= 1 && bot.reachable(range.x, range.y);
    if (!inventoryFull() && !atRange) return done();
    if (!atRange) return walkTo(standX, standY);
    return use(one, range);
}

/** Banks the cooked fish once the pack is full of them, until none is left. */
function bank(): Action {
    if (inventoryFull()) banking = true;
    if (!banking) return done();
    if (bot.count(cooked) == 0) {
        banking = false;
        return done();
    }
    return walkNear("Banker", 89, 694) ?? bankDeposit(cooked);
}

/** Walks to the spots, until within 4 tiles of them. */
function toSpot(): Action {
    return Math.max(Math.abs(bot.x - spotX), Math.abs(bot.y - spotY)) > 4 ? walkTo(spotX, spotY) : done();
}

/** Fishes, at a spot its level allows. */
function cast(): Action {
    const spot = bot.nearestScenery("fish");
    if (spot.exists && spot.command1 == method && spot.level > bot.level("Fishing")) return idle();
    return fish(method);
}
