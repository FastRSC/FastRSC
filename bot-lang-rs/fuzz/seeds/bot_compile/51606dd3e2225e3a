// Nets shrimps and anchovies and banks them, after FisherV2.

import {
    bagFromBank,
    bankDeposit,
    buyOne,
    fish,
    have,
    inventoryFull,
    sleep,
    walkNear,
    walkTo,
} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Draynor Village: the bank, and the net spots south of it.
        start: {x: 219, y: 640},
        stats: {Fishing: 30},
        inventory: [{item: ItemId.NET, amount: 1}],
        // A sleeping bag where fatigue is.
        radium: {bank: [{item: ItemId.SLEEPING_BAG, amount: 1}]},
    },
};

const tackle: Items = ItemId.NET;
const spots = SceneryId.FISH_NET_BAIT;
const haul: Items = [ItemId.RAW_SHRIMP, ItemId.RAW_ANCHOVIES];
const spotX = 221;
const spotY = 660;

let banking = false;

export function onTick(): Action {
    return (
        getTackle() ??
        retreat() ??
        bank() ??
        bagFromBank() ??
        toSpot() ??
        sleep() ??
        fish(spots, "Net")
    );
}

/**
 * Walks to the spots, until within 4 tiles of them. Each side its place
 * compared with a number, so its steps run the script only where one turns.
 */
function toSpot(): Action {
    return bot.x < spotX - 4 ||
        bot.x > spotX + 4 ||
        bot.y < spotY - 4 ||
        bot.y > spotY + 4
        ? walkTo(spotX, spotY)
        : done();
}

/** Attacked, it walks back to the spot as soon as the game lets it. */
function retreat(): Action {
    return (bot.opponent ?? bot.playerOpponent) ? walkTo(spotX, spotY) : done();
}

/**
 * The tackle: from the bank when it may have it, else bought at the general
 * store.
 */
function getTackle(): Action {
    if (bot.count(tackle) > 0) return done();
    if (bot.banked(tackle) != 0)
        return (
            walkNear(NpcId.BANKER, 219, 637) ??
            have(1, tackle, false)
        );
    return buyOne(tackle, NpcId.SHOPKEEPER_LUMBRIDGE, 134, 643);
}

/** Banks the catch once the pack is full, until none is left. */
function bank(): Action {
    if (inventoryFull()) banking = true;
    if (!banking) return done();
    if (bot.count(haul) == 0) {
        banking = false;
        return done();
    }
    return (
        walkNear(NpcId.BANKER, 219, 637) ??
        bankDeposit(haul)
    );
}
