// Picks flax, or shears sheep, and spins it at the kitchen's wheel, dropping
// what it spins, after HarvestV2.

import {buyOne, have, sleep, walkNear, walkTo} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Falador's farm: its sheep, and the spinning wheel in the town.
        start: {x: 340, y: 588},
        stats: {Crafting: 10},
        inventory: [{item: ItemId.SHEARS, amount: 1}],
    },
};

const shear = true;
const raw: Items = shear ? ItemId.WOOL : ItemId.FLAX;
const product: Items = shear ? ItemId.BALL_OF_WOOL : ItemId.BOW_STRING;
const fieldX = shear ? 326 : 485;
const fieldY = shear ? 584 : 485;
// The wheel, and the tile beside it.
const wheelX = 295;
const wheelY = 579;
const standX = 296;
const standY = 579;
// The wheel, looked up once: in view it is the wheel as the bot sees it, from
// afar as the map places it.
const wheel = bot.sceneryAt(wheelX, wheelY, SceneryId.SPINNING_WHEEL);

export function onTick(): Action {
    return (
        getShears() ??
        retreat() ??
        sleep() ??
        spinDrop()
    );
}

/** Attacked, it walks back to the field as soon as the game lets it. */
function retreat(): Action {
    return (bot.opponent ?? bot.playerOpponent)
        ? walkTo(fieldX, fieldY)
        : done();
}

/**
 * Shears, when it shears: from the bank when it may have them, else bought at
 * the general store.
 */
function getShears(): Action {
    if (!shear || bot.count(ItemId.SHEARS) > 0) return done();
    if (bot.banked(ItemId.SHEARS) != 0)
        return (
            walkNear(NpcId.BANKER, 331, 553) ??
            have(1, ItemId.SHEARS, false)
        );
    return buyOne(ItemId.SHEARS, NpcId.SHOPKEEPER_FALADOR, 320, 535);
}

/**
 * Spins at the wheel, or harvests; a spun one is dropped ahead of the next
 * click made where the bot stands.
 */
function spinDrop(): Action {
    const made = bot.item(product, {worn: false});
    const spin = bot.item(raw, {worn: false});
    const atWheel =
        wheel != undefined &&
        wheel.distance <= 1 &&
        bot.reachable(wheelX, wheelY);
    if (spin && (atWheel || (!made && bot.freeSlots == 0))) {
        if (!wheel || !atWheel) return walkTo(standX, standY);
        return shedAhead(made, bot.use(spin, wheel));
    }
    return harvest(made);
}

/** A busy player's drop is refused as its click is: both ride together. */
function shedAhead(made: InventoryItem | undefined, work: Action): Action {
    return made ? [bot.drop(made), work] : work;
}

/** Harvests the nearest, `made` dropped ahead when it is beside the bot. */
function harvest(made: InventoryItem | undefined): Action {
    if (!shear) {
        const flax = bot.nearestScenery(SceneryId.FLAX);
        const pick = flax ? bot.interact(flax) : walkTo(fieldX, fieldY);
        return flax && flax.distance <= 1 ? shedAhead(made, pick) : pick;
    }
    const sheep = bot.nearestNpc(NpcId.SHEEP);
    const shears = bot.item(ItemId.SHEARS, {worn: false});
    const shearing =
        sheep && shears ? bot.use(shears, sheep) : walkTo(fieldX, fieldY);
    return sheep && sheep.distance <= 1 ? shedAhead(made, shearing) : shearing;
}
