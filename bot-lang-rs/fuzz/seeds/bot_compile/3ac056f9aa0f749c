// Walks to a spot, picks up what is worth taking around it, and stops, after LootRunV2.

import {bot, done, stop, type Action, type Items} from "@fastrsc/bot";
import {inventoryFull, pickUp, walkTo} from "@fastrsc/library";

const spotX = 216;
const spotY = 396;
/** How far around the spot it looks, and how far a pile spreads. */
const sight = 10;
const pile = 2;
const worth: Items = [
    "Coins",
    "rune Axe",
    "Adamantite Axe",
    "Mithril Axe",
    "Steel Axe",
    "Iron Pickaxe",
    "Shark",
    "Lobster",
    "iron ore",
];

export function onTick(): Action {
    return (
        pickUp(worth, spotX, spotY, sight - pile) ?? arrive() ?? stop(inventoryFull() ? "Pack full" : "Nothing left")
    );
}

/** Walks toward the spot until all of the pile around it is in sight. */
function arrive(): Action {
    const away = Math.max(Math.abs(bot.x - spotX), Math.abs(bot.y - spotY));
    return away + pile <= sight ? done() : walkTo(spotX, spotY);
}
