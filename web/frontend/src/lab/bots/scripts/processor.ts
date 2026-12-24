// Cuts uncut sapphires with a chisel at the bank, after SimpleProcessorV2.

import {buyOne} from "@fastrsc/library";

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
// The tool, and the rest of the pack filled with input, once none is left:
// the output banked.
const loadout: Loadout = {
    items: [{item: tool, min: 1, target: 1}],
    fill: {item: ItemId.UNCUT_SAPPHIRE, min: 1},
    bankWhenFull: false,
};

export function onTick(): Action {
    return (
        getTool() ??
        restock() ??
        process()
    );
}

/** The tool: the bank's, else bought at the general store. */
function getTool(): Action {
    return bot.count(tool) == 0 && bot.banked(tool) == 0
        ? buyOne(tool, NpcId.SHOPKEEPER_FALADOR, 320, 535)
        : done();
}

/**
 * Out of input: banks the output and fills the pack with input; stops when the
 * bank has none left.
 */
function restock(): Action {
    if (bot.count(input) == 0 && bot.banked(input) == 0)
        return bot.stop("Nothing left to cut");
    return bot.ensureLoadout(loadout);
}

/** Uses the input on the tool: the game makes them one after another. */
function process(): Action {
    const gem = bot.item(input, {worn: false});
    const chisel = bot.item(tool, {worn: false});
    return gem && chisel ? bot.use(gem, chisel) : done(WARNING);
}
