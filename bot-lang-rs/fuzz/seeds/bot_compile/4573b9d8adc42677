// Nets shrimps and anchovies and banks them, after FisherV2.

import {buyOne, fish, sleep} from "@fastrsc/library";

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
const spotX = 221;
const spotY = 660;

// The net, and a sleeping bag where fatigue is, when the bank has one; the
// catch banked once the pack is full.
const loadout: Loadout = {
    items: [
        {item: tackle, min: 1, target: 1},
        ...(bot.realm == "radium"
            ? [{item: ItemId.SLEEPING_BAG, target: 1}]
            : []),
    ],
};

export function onTick(): Action {
    return (
        getTackle() ??
        retreat() ??
        bot.ensureLoadout(loadout) ??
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
        ? bot.walkTo(spotX, spotY)
        : done();
}

/** Attacked, it walks back to the spot as soon as the game lets it. */
function retreat(): Action {
    return (bot.opponent ?? bot.playerOpponent)
        ? bot.walkTo(spotX, spotY)
        : done();
}

/** The tackle: the bank's, else bought at the general store. */
function getTackle(): Action {
    return bot.count(tackle) == 0 && bot.banked(tackle) == 0
        ? buyOne(tackle, NpcId.SHOPKEEPER_LUMBRIDGE, 134, 643)
        : done();
}
