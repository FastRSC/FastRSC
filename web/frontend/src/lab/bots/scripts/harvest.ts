// Picks flax, or shears sheep, and spins it at the kitchen's wheel, dropping what it spins, after HarvestV2.

import {bot, done, drop, interact, use, type Action, type InventoryItem, type Items} from "@fastrsc/bot";
import {breakOff, buyOne, have, walkNear, walkTo} from "@fastrsc/library";

const shear = true;
const raw: Items = shear ? "wool" : "flax";
const product: Items = shear ? "Ball of wool" : "bow string";
const fieldX = shear ? 326 : 485;
const fieldY = shear ? 584 : 485;
// The tile beside the wheel, inside the kitchen.
const wheelX = 296;
const wheelY = 579;

export function onTick(): Action {
    return breakOff(fieldX, fieldY) ?? getShears() ?? spinDrop();
}

/** Shears, when it shears: from the bank when it may have them, else bought at the general store. */
function getShears(): Action {
    if (!shear || bot.count("shears") > 0) return done();
    if (bot.banked("shears") != 0) return walkNear("Banker", 331, 553) ?? have(1, "shears", false);
    return buyOne("shears", "Shopkeeper", 320, 535);
}

/** Spins at the wheel, or harvests; a spun one is dropped ahead of the next click made where the bot stands. */
function spinDrop(): Action {
    const made = bot.item(product);
    const wheel = bot.nearestScenery("Spinning wheel");
    const atWheel = wheel.exists && wheel.distance <= 1 && bot.reachable(wheel.x, wheel.y);
    if (bot.count(raw) > 0 && (atWheel || (!made.exists && bot.freeSlots == 0))) {
        if (!atWheel) return walkTo(wheelX, wheelY);
        return shedAhead(made, use(bot.item(raw), wheel));
    }
    return harvestTarget() <= 1 ? shedAhead(made, harvest()) : harvest();
}

/** A busy player's drop is refused as its click is: both ride together. */
function shedAhead(made: InventoryItem, work: Action): Action {
    return made.exists ? [drop(made), work] : work;
}

/** How far the next harvest's target is. */
function harvestTarget(): number {
    if (shear) return bot.nearestNpc("Sheep").distance;
    return bot.nearestScenery("flax").distance;
}

function harvest(): Action {
    if (!shear) {
        const flax = bot.nearestScenery("flax");
        return flax.exists ? interact(flax) : walkTo(fieldX, fieldY);
    }
    const sheep = bot.nearestNpc("Sheep");
    if (!sheep.exists) return walkTo(fieldX, fieldY);
    return use(bot.item("shears"), sheep);
}
