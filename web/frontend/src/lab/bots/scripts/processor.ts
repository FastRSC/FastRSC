// Cuts uncut sapphires with a chisel at the bank, after SimpleProcessorV2.

import {bot, done, stop, use, type Action, type Items} from "@fastrsc/bot";
import {bankDeposit, buyOne, have, walkNear} from "@fastrsc/library";

const input: Items = "uncut sapphire";
const tool: Items = "chisel";
const output: Items = ["sapphire"];

export function onTick(): Action {
    return getTool() ?? restock() ?? process();
}

/** The tool: from the bank when it may have one, else bought at the general store. */
function getTool(): Action {
    if (bot.count(tool) > 0) return done();
    if (bot.banked(tool) != 0) return walkNear("Banker", 332, 553) ?? have(1, tool, false);
    return buyOne(tool, "Shopkeeper", 320, 535);
}

/** Out of input: banks the output and fills the pack with input; stops when the bank has none left. */
function restock(): Action {
    if (bot.count(input) > 0) return done();
    if (bot.banked(input) == 0) return stop("Nothing left to cut");
    return walkNear("Banker", 332, 553) ?? bankDeposit(output) ?? have(bot.freeSlots, input, false);
}

/** Uses the input on the tool: the game makes them one after another. */
function process(): Action {
    return use(bot.item(input), bot.item(tool));
}
