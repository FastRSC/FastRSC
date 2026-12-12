// Chops willows and drops the logs where it stands, after WoodcutterV2 with its logs dropped.

import {bot, done, drop, idle, interact, list, type Action, type Items, type SceneryNames} from "@fastrsc/bot";
import {buyOne, eat, gather, have, lowHP, walkNear, walkTo} from "@fastrsc/library";

const food: Items = ["Shark", "Lobster", "Trout"];
const axes: Items = ["rune Axe", "Adamantite Axe", "Mithril Axe", "Steel Axe", "Iron Axe", "bronze Axe"];
const logs: Items = ["Willow Logs", "Oak Logs", "Logs"];
const trees: SceneryNames = "Willow Tree";

export function onTick(): Action {
    return heal() ?? fight() ?? getAxe() ?? have(1, axes, true) ?? shed() ?? gather(trees) ?? walkTo(506, 440);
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
    if (bot.banked(axes) != 0) return walkNear("Banker", 501, 450) ?? have(1, axes, false);
    return buyOne(axes, "Bob", 124, 669);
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
        if (!list(logs).includes(slot.name)) continue;
        seen += 1;
        if (seen > held - 3) drops = [drop(slot), ...drops];
    }
    const tree = bot.nearestScenery(trees);
    return [...drops, tree.exists ? interact(tree) : done()];
}
