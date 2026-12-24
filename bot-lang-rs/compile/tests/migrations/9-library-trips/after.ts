// The shop's keeper and the walk there are the bot's own.

import {
    gather,
    walkNear,
} from "@fastrsc/library";

export function onTick(): Action {
    // walkTo(1, 2) in a comment, and "openShop(k)" in a string, are text.
    const said = "openShop(k)";
    if (said === "") return bot.openShop([NpcId.BOB, NpcId.SHOPKEEPER_LUMBRIDGE]) ?? bot.walkTo(bot.walkTo(3, 4) ? 1 : 2, 2);
    return walkNear(NpcId.BOB, 1, 2) ?? gather(SceneryId.TREE);
}
