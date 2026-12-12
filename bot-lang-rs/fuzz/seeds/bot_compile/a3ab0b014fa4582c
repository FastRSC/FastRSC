// Chops willows and banks the logs.

import {bot, done, idle, stop, type Action, type Items} from "@fastrsc/bot";
import {
    bankDeposit,
    eat,
    gather,
    have,
    haveCoins,
    inventoryFull,
    lowHP,
    shopBuy,
    walkNear,
    walkTo,
} from "@fastrsc/library";

let trips = 0;
let banking = false;
let logsHeld = 0;
let logsAt = 0;

const food: Items = ["Shark", "Lobster", "Trout"];
const axes: Items = ["rune Axe", "Adamantite Axe", "Mithril Axe", "Steel Axe", "Iron Axe", "bronze Axe"];
const logs: Items = ["Willow Logs", "Oak Logs", "Logs"];
const fiveMinutes = 469; // ticks of 0.64 s

export function onTick(): Action {
    return (
        heal() ??
        fight() ??
        getAxe() ??
        have(1, axes, true) ??
        giveUp() ??
        bank() ??
        gather("Willow Tree") ??
        walkTo(506, 440)
    );
}

/** Eats when low, fetching food from the bank when out. */
function heal(): Action {
    if (!lowHP()) return done();
    if (bot.count(food) == 0) return walkNear("Banker", 501, 450) ?? have(5, food, false);
    return eat(food);
}

/** A fight is fought out: the game does not let the bot walk away for its first rounds. */
function fight(): Action {
    return bot.inCombat ? idle() : done();
}

/** An axe: from the bank when it may have one, else bought from Bob with coins from goblins (a bronze axe is 16). */
function getAxe(): Action {
    if (bot.count(axes) > 0) return done();
    if (bot.banked(axes) != 0) return walkNear("Banker", 501, 450) ?? have(1, axes, false);
    // Without an axe there is nothing else to do: wait for something to change.
    return haveCoins(16) ?? walkNear("Bob", 124, 669) ?? shopBuy(1, axes, "Bob") ?? idle();
}

/** Stops when the logs carried have not changed for 5 minutes. */
function giveUp(): Action {
    if (bot.count(logs) != logsHeld) {
        logsHeld = bot.count(logs);
        logsAt = bot.now;
    }
    return bot.now >= logsAt + fiveMinutes ? stop("No logs for 5 minutes") : done();
}

/** Counts a trip when the pack fills, then banks until it is empty, even after it stops being full. */
function bank(): Action {
    if (inventoryFull() && !banking) {
        trips += 1;
        banking = true;
    }
    if (!banking) return done();
    if (bot.count(logs) == 0) {
        banking = false;
        return done();
    }
    return walkNear("Banker", 501, 450) ?? bankDeposit(logs);
}
