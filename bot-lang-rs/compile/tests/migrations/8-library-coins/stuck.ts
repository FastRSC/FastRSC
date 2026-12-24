// Fights for its coins, then buys a pickaxe.

import {buyOne, haveCoins, walkTo} from "@fastrsc/library";

export function onTick(): Action {
    return haveCoins(10) ?? buyOne(ItemId.BRONZE_PICKAXE, NpcId.BOB, 124, 669) ?? walkTo(1, 2);
}
