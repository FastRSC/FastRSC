// What is carried unworn is counted so.

import {
    gather,
    walkTo,
} from "@fastrsc/library";
import {inventoryFull} from "@fastrsc/library";

export function onTick(): Action {
    // packed(logs) in a comment, and "packed(logs)" in a string, are text.
    const said = "packed(logs)";
    if (bot.count(ItemId.LOGS, {worn: false}) > 3 && bot.count([ItemId.LOGS, ItemId.OAK_LOGS], {worn: false}) > bot.count(ItemId.LOGS, {worn: false})) return walkTo(1, 2);
    return inventoryFull() && said ? idle() : gather(SceneryId.TREE);
}
