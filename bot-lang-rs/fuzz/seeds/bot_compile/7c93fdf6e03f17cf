// Buys bronze axes at Obli's until it owns three, the bank's counted, after
// ShopV2's buy order.

import {Bank, shopBuy, walkNear} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Shilo Village: the bank, and Obli's general store. Its coins are
        // carried: a Jungle Banker that has wandered out of the bank sends a
        // bot away unanswered (Bankers.java:74-77), and the bot's next talk to
        // him keeps him there.
        start: {x: 401, y: 851},
        inventory: [{item: ItemId.COINS, amount: 100}],
        bank: [{item: ItemId.BRONZE_AXE, amount: 1}],
    },
};

const item: ItemDef = ItemId.BRONZE_AXE;
const target = 3;
/**
 * What Obli asks at his usual stock, once the bot has seen it in his shop: it
 * does not change, so he is not asked again.
 */
let price = 1;
let known = false;

export function onTick(): Action {
    const obli =
        known || !bot.shopOpen ? undefined : bot.nearestNpc(NpcId.OBLI);
    const asks = obli ? obli.shopPrice(item) : price;
    if (asks == asks && obli) {
        price = asks;
        known = true;
    }
    return (
        fight() ??
        filled() ??
        countBank() ??
        coins() ??
        buyRest()
    );
}

/**
 * A fight is fought out: the game does not let the bot walk away for its first
 * rounds.
 */
function fight(): Action {
    return (bot.opponent ?? bot.playerOpponent) ? idle() : done();
}

/** Stops once it owns enough. */
function filled(): Action {
    return bot.count(item) + bot.banked(item) >= target
        ? bot.stop(`Owns ${target}`)
        : done();
}

/** Opens the bank once, to see what it holds. */
function countBank(): Action {
    if (bot.banked(item) >= 0) return done();
    return bot.openBank(Bank.SHILO_VILLAGE);
}

/** Coins for the next one: the bank's. */
function coins(): Action {
    if (bot.count(ItemId.COINS) >= price) return done();
    if (bot.banked(ItemId.COINS) > 0)
        return bot.ensureLoadout({
            items: [
                {item: ItemId.COINS, min: price, target: price},
                {item, min: 0},
            ],
            bank: Bank.SHILO_VILLAGE,
            bankWhenFull: false,
        });
    return done(WARNING, "Too few coins");
}

/** Buys the rest at Obli's, waiting while he has none. */
function buyRest(): Action {
    return (
        walkNear(NpcId.OBLI, 418, 847) ??
        shopBuy(target - bot.banked(item), item, NpcId.OBLI) ??
        idle()
    );
}
