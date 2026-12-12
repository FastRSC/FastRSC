// Buys bronze axes at Obli's until it owns three, the bank's counted, after ShopV2's buy order.

import {bot, done, idle, stop, type Action, type ItemName} from "@fastrsc/bot";
import {bankWithdraw, haveCoins, openBank, shopBuy, walkNear} from "@fastrsc/library";

const item: ItemName = "bronze Axe";
const target = 3;
/** What Obli asks, as his shop's prices were when he was last in view. */
let price = 1;

export function onTick(): Action {
    const asks = bot.nearestNpc("Obli").shopPrice(item);
    if (asks == asks && asks != price) price = asks;
    return fight() ?? filled() ?? countBank() ?? coins() ?? buyRest();
}

/** A fight is fought out: the game does not let the bot walk away for its first rounds. */
function fight(): Action {
    return bot.inCombat ? idle() : done();
}

/** Stops once it owns enough. */
function filled(): Action {
    return bot.count(item) + bot.banked(item) >= target ? stop(`Owns ${target}`) : done();
}

/** Opens the bank once, to see what it holds. */
function countBank(): Action {
    if (bot.banked(item) >= 0) return done();
    return walkNear("Jungle Banker", 401, 851) ?? openBank();
}

/** Coins for the next one: the bank's, else from goblins. */
function coins(): Action {
    if (bot.count("Coins") >= price) return done();
    if (bot.banked("Coins") > 0) return walkNear("Jungle Banker", 401, 851) ?? bankWithdraw(price, "Coins");
    return haveCoins(price);
}

/** Buys the rest at Obli's, waiting while he has none. */
function buyRest(): Action {
    return walkNear("Obli", 418, 847) ?? shopBuy(target - bot.banked(item), item, "Obli") ?? idle();
}
