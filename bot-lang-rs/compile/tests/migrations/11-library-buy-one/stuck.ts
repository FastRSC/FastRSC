// Buys a pickaxe from Bob, with the coins goblins in view drop.

import {buyOne} from "@fastrsc/library";

export function onTick(): Action {
    return buyOne(ItemId.BRONZE_PICKAXE, NpcId.BOB, 124, 669) ?? idle();
}
