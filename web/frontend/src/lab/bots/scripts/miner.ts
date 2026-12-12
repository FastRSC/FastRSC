// Mines iron and banks the ore.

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
let oreHeld = 0;
let oreAt = 0;

const food: Items = ["Shark", "Lobster", "Trout"];
const pickaxes: Items = ["Iron Pickaxe", "Bronze Pickaxe"];
const ores: Items = ["iron ore", "copper ore"];
const fiveMinutes = 469; // ticks of 0.64 s

export function onTick(): Action {
    return heal() ?? fight() ?? getPickaxe() ?? giveUp() ?? bank() ?? gather("Iron rocks") ?? walkTo(75, 544);
}

/** Eats when low, fetching food from the bank when out. */
function heal(): Action {
    if (!lowHP()) return done();
    if (bot.count(food) == 0) return walkNear("Banker", 102, 513) ?? have(5, food, false);
    return eat(food);
}

/** A fight is fought out: the game does not let the bot walk away for its first rounds. */
function fight(): Action {
    return bot.inCombat ? idle() : done();
}

/** A pickaxe: from the bank when it may have one, else bought from Bob with coins from goblins (a bronze one is 1). */
function getPickaxe(): Action {
    if (bot.count(pickaxes) > 0) return done();
    if (bot.banked(pickaxes) != 0) return walkNear("Banker", 102, 513) ?? have(1, pickaxes, false);
    // Without a pickaxe there is nothing else to do: wait for something to change.
    return haveCoins(1) ?? walkNear("Bob", 124, 669) ?? shopBuy(1, pickaxes, "Bob") ?? idle();
}

/** Stops when the ore carried has not changed for 5 minutes. */
function giveUp(): Action {
    if (bot.count(ores) != oreHeld) {
        oreHeld = bot.count(ores);
        oreAt = bot.now;
    }
    return bot.now >= oreAt + fiveMinutes ? stop("No ore for 5 minutes") : done();
}

/** Counts a trip when the pack fills, then banks until it is empty, even after it stops being full. */
function bank(): Action {
    if (inventoryFull() && !banking) {
        trips += 1;
        banking = true;
    }
    if (!banking) return done();
    if (bot.count(ores) == 0) {
        banking = false;
        return done();
    }
    return walkNear("Banker", 102, 513) ?? bankDeposit(ores);
}
