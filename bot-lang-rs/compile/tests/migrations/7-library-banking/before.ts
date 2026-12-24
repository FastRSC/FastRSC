// What is carried unworn is counted so.

import {
    gather,
    packed,
    walkTo,
} from "@fastrsc/library";
import {packed as unworn} from "@fastrsc/library";
import {inventoryFull, packed as p} from "@fastrsc/library";

export function onTick(): Action {
    // packed(logs) in a comment, and "packed(logs)" in a string, are text.
    const said = "packed(logs)";
    if (packed(ItemId.LOGS) > 3 && unworn([ItemId.LOGS, ItemId.OAK_LOGS]) > p(ItemId.LOGS)) return walkTo(1, 2);
    return inventoryFull() && said ? idle() : gather(SceneryId.TREE);
}
