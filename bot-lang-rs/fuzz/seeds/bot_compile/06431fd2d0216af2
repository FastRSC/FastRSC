// Cuts uncut sapphires with a chisel at the bank, after SimpleProcessorV2.

import {bankDeposit, buyOne, have, walkNear} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Falador's bank, its uncut sapphires banked.
        start: {x: 332, y: 553},
        stats: {Crafting: 20},
        inventory: [{item: ItemId.CHISEL, amount: 1}],
        bank: [{item: ItemId.UNCUT_SAPPHIRE, amount: 20}],
    },
};

const input: Items = ItemId.UNCUT_SAPPHIRE;
const tool: Items = ItemId.CHISEL;
const output: Items = [ItemId.SAPPHIRE];

export function onTick(): Action {
    return (
        getTool() ??
        restock() ??
        process()
    );
}

/**
 * The tool: from the bank when it may have one, else bought at the general
 * store.
 */
function getTool(): Action {
    if (bot.count(tool) > 0) return done();
    if (bot.banked(tool) != 0)
        return (
            walkNear(NpcId.BANKER, 332, 553) ??
            have(1, tool, false)
        );
    return buyOne(tool, NpcId.SHOPKEEPER_FALADOR, 320, 535);
}

/**
 * Out of input: banks the output and fills the pack with input; stops when the
 * bank has none left.
 */
function restock(): Action {
    if (bot.count(input) > 0) return done();
    if (bot.banked(input) == 0) return bot.stop("Nothing left to cut");
    return (
        walkNear(NpcId.BANKER, 332, 553) ??
        bankDeposit(output) ??
        have(bot.freeSlots, input, false)
    );
}

/** Uses the input on the tool: the game makes them one after another. */
function process(): Action {
    const gem = bot.item(input, {worn: false});
    const chisel = bot.item(tool, {worn: false});
    return gem && chisel ? bot.use(gem, chisel) : done(WARNING);
}
