// Walks to a spot, picks up what is worth taking around it, and stops, after
// LootRunV2.

import {inventoryFull, pickUp, walkTo} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // The coins that lie north of Edgeville, in the wilderness: levels its
        // skeletons leave be.
        start: {x: 216, y: 410},
        stats: {Attack: 40, Defense: 40, Strength: 40, Hits: 40},
        inventory: [{item: ItemId.COINS, amount: 1}],
    },
};

const spotX = 216;
const spotY = 396;
/** How far around the spot it looks, and how far a pile spreads. */
const sight = 10;
const pile = 2;
const worth: Items = [
    ItemId.COINS,
    ItemId.RUNE_AXE,
    ItemId.ADAMANTITE_AXE,
    ItemId.MITHRIL_AXE,
    ItemId.STEEL_AXE,
    ItemId.IRON_PICKAXE,
    ItemId.SHARK,
    ItemId.LOBSTER,
    ItemId.IRON_ORE,
];

export function onTick(): Action {
    return (
        pickUp(worth, spotX, spotY, sight - pile) ??
        arrive() ??
        bot.stop(inventoryFull() ? "Pack full" : "Nothing left")
    );
}

/** Walks toward the spot until all of the pile around it is in sight. */
function arrive(): Action {
    const away = Math.max(Math.abs(bot.x - spotX), Math.abs(bot.y - spotY));
    return away + pile <= sight ? done() : walkTo(spotX, spotY);
}
