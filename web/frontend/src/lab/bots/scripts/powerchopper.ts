// Chops willows and drops the logs where it stands, after WoodcutterV2 with its logs dropped.

import {buyOne, eat, gather, have, lowHP, sleep, walkNear, walkTo} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Seers' Village: the willows north of its bank.
        start: {x: 505, y: 441},
        stats: {Woodcut: 30},
        inventory: [{item: ItemId.IRON_AXE, amount: 1, worn: true}],
    },
};

const food: Items = [ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
const axes: Items = [
    ItemId.RUNE_AXE,
    ItemId.ADAMANTITE_AXE,
    ItemId.MITHRIL_AXE,
    ItemId.STEEL_AXE,
    ItemId.IRON_AXE,
    ItemId.BRONZE_AXE,
];
const logs: Items = [ItemId.WILLOW_LOGS, ItemId.OAK_LOGS, ItemId.LOGS];
const trees: SceneryDefs = SceneryId.TREE_WILLOW;

export function onTick(): Action {
    return (
        heal() ?? fight() ?? getAxe() ?? have(1, axes, true) ?? sleep() ?? shed() ?? gather(trees) ?? walkTo(506, 440)
    );
}

/** Eats when low, while it has food. */
function heal(): Action {
    return lowHP() ? eat(food) : done();
}

/** A fight is fought out: the game does not let the bot walk away for its first rounds. */
function fight(): Action {
    return bot.inCombat ? idle() : done();
}

/** An axe: from the bank when it may have one, else bought from Bob. */
function getAxe(): Action {
    if (bot.count(axes) > 0) return done();
    if (bot.banked(axes) != 0) return walkNear(NpcId.BANKER, 501, 450) ?? have(1, axes, false);
    return buyOne(axes, NpcId.BOB, 124, 669);
}

/**
 * Drops up to three logs, the last first so the others keep their slots, then clicks the tree: a busy player's drops
 * and clicks are refused alike, so they all land the tick a batch ends.
 */
function shed(): Action {
    const held = bot.count(logs);
    if (held == 0) return done();
    let seen = 0;
    let drops: Action[] = [];
    for (const slot of bot.inventory) {
        if (!list(logs).includes(slot.def)) continue;
        seen += 1;
        if (seen > held - 3) drops = [bot.drop(slot), ...drops];
    }
    const tree = bot.nearestScenery(trees);
    return [...drops, tree ? bot.interact(tree) : done()];
}
