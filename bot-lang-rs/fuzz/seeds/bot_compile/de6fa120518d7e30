// Chops willows and drops the logs where it stands, after WoodcutterV2 with its
// logs dropped.

import {
    buyOne,
    eat,
    gather,
    have,
    lowHP,
    moveOn,
    sleep,
    walkNear,
    walkTo,
} from "@fastrsc/library";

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
const logs: readonly ItemDef[] = [
    ItemId.WILLOW_LOGS,
    ItemId.OAK_LOGS,
    ItemId.LOGS,
];
const trees: SceneryDefs = SceneryId.TREE_WILLOW;

export function onTick(): Action {
    return (
        heal() ??
        getAxe() ??
        have(1, axes, true) ??
        fight() ??
        sleep() ??
        moveOn() ??
        shed() ??
        gather(trees) ??
        walkTo(506, 440)
    );
}

/** Eats when low, while it has food. */
function heal(): Action {
    return lowHP() ? eat(food) : done();
}

/**
 * A fight is broken off by walking on to the willows once the game lets it.
 * One for coins for an axe is its own.
 */
function fight(): Action {
    return (bot.opponent ?? bot.playerOpponent) ? walkTo(506, 440) : done();
}

/** An axe: from the bank when it may have one, else bought from Bob. */
function getAxe(): Action {
    if (bot.count(axes) > 0) return done();
    if (bot.banked(axes) != 0)
        return (
            walkNear(NpcId.BANKER, 501, 450) ??
            have(1, axes, false)
        );
    return buyOne(axes, NpcId.BOB, 124, 669);
}

/**
 * Drops up to three logs, the last first so the others keep their slots, then
 * clicks the tree. A busy player's drops and clicks are refused alike: while a
 * batch runs it sends nothing, and waits for it to end.
 */
function shed(): Action {
    const held = bot.count(logs);
    if (held == 0) return done();
    if (bot.batching) return idle();
    let seen = 0;
    let drops: Action[] = [];
    for (const slot of bot.inventory) {
        if (!logs.includes(slot.def)) continue;
        seen += 1;
        if (seen > held - 3) drops = [bot.drop(slot), ...drops];
    }
    const tree = bot.nearestScenery(trees);
    return [...drops, tree ? bot.interact(tree) : done()];
}
