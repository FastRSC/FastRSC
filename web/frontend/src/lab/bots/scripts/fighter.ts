// Fights goblins, takes their coins and buries their bones, after CombatTrainerV2.

import {
    attack,
    bot,
    done,
    idle,
    itemCommand,
    list,
    type Action,
    type Items,
    type Npc,
    type NpcNames,
} from "@fastrsc/bot";
import {breakOff, eat, have, lowHP, pickUp, walkNear, walkTo} from "@fastrsc/library";

const targets: NpcNames = "Goblin";
const loot: Items = ["Coins", "Bones"];
const bones: Items = "Bones";
const food: Items = ["Shark", "Lobster", "Trout"];
const campX = 114;
const campY = 632;
const campRadius = 5;

export function onTick(): Action {
    return lootFirst() ?? ambushed() ?? fighting() ?? heal() ?? bury() ?? hunt() ?? walkTo(campX, campY);
}

/** Out of a fight, the kills' drops come first: another player may take them once they are no longer ours alone. */
function lootFirst(): Action {
    return bot.inCombat ? done() : pickUp(loot, campX, campY, campRadius);
}

/** In a fight with anything but a goblin, walks back to the camp, eating meanwhile when low. */
function ambushed(): Action {
    if (!bot.inCombat || fightingTarget()) return done();
    return [inDanger() ? eat(food) : done(), breakOff(campX, campY)];
}

/** A goblin's fight is fought out, eating when in danger, or leaving for the bank with nothing to eat. */
function fighting(): Action {
    if (!bot.inCombat) return done();
    if (inDanger()) return eat(food) ?? breakOff(219, 637);
    return idle();
}

/** Eats when low; with no food carried, fetches some from the bank while it may have some. */
function heal(): Action {
    if (bot.count(food) == 0 && bot.banked(food) != 0) return walkNear("Banker", 219, 637) ?? have(5, food, false);
    return lowHP() ? eat(food) : done();
}

/** Buries a bone carried. */
function bury(): Action {
    const bone = bot.item(bones);
    return bone.exists ? itemCommand(bone) : done();
}

/** Attacks the nearest goblin no one is fighting. */
function hunt(): Action {
    let nearest = Infinity;
    for (const npc of bot.npcs) {
        if (free(npc)) nearest = Math.min(nearest, npc.distance);
    }
    for (const npc of bot.npcs) {
        if (npc.distance == nearest && free(npc)) return attack(npc);
    }
    return done();
}

function free(npc: Npc): boolean {
    if (!list(targets).includes(npc.name) || npc.inCombat) return false;
    return Math.max(Math.abs(npc.x - campX), Math.abs(npc.y - campY)) <= campRadius;
}

/** The bot's fight is with a goblin. */
function fightingTarget(): boolean {
    return list(targets).includes(bot.opponent.name);
}

/** Below half its hits, or one of the opponent's best hits from dying. */
function inDanger(): boolean {
    return lowHP() || bot.level("Hits") <= bot.opponent.maxHit;
}
