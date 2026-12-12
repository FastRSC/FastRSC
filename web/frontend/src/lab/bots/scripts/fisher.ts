// Nets shrimps and anchovies and banks them, after FisherV2.

import {bot, done, type Action, type Items} from "@fastrsc/bot";
import {bankDeposit, breakOff, buyOne, fish, have, inventoryFull, walkNear, walkTo} from "@fastrsc/library";

const tackle: Items = "Net";
const method = "Net";
const haul: Items = ["Raw Shrimp", "Raw Anchovies"];
const spotX = 221;
const spotY = 660;

let banking = false;

export function onTick(): Action {
    return retreat() ?? getTackle() ?? bank() ?? toSpot() ?? fish(method);
}

/** Walks to the spots, until within 4 tiles of them. */
function toSpot(): Action {
    return Math.max(Math.abs(bot.x - spotX), Math.abs(bot.y - spotY)) > 4 ? walkTo(spotX, spotY) : done();
}

/** Attacked, it walks back to the spot as soon as the game lets it. */
function retreat(): Action {
    return breakOff(spotX, spotY);
}

/** The tackle: from the bank when it may have it, else bought at the general store. */
function getTackle(): Action {
    if (bot.count(tackle) > 0) return done();
    if (bot.banked(tackle) != 0) return walkNear("Banker", 219, 637) ?? have(1, tackle, false);
    return buyOne(tackle, "Shopkeeper", 134, 643);
}

/** Banks the catch once the pack is full, until none is left. */
function bank(): Action {
    if (inventoryFull()) banking = true;
    if (!banking) return done();
    if (bot.count(haul) == 0) {
        banking = false;
        return done();
    }
    return walkNear("Banker", 219, 637) ?? bankDeposit(haul);
}
