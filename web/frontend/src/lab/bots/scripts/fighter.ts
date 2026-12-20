// Fights goblins, takes their coins and buries their bones, after
// CombatTrainerV2.

import {eat, have, lowHP, pickUp, walkNear, walkTo} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // The goblins east of Lumbridge's river.
        start: {x: 114, y: 632},
        stats: {Attack: 20, Defense: 20, Strength: 20, Hits: 25},
        inventory: [
            {item: ItemId.IRON_SCIMITAR, amount: 1, worn: true},
            {item: ItemId.LOBSTER, amount: 5},
        ],
    },
};

const targets: NpcDefs = [NpcId.GOBLIN_LVL7, NpcId.GOBLIN_LVL13];
const loot: Items = [ItemId.COINS, ItemId.BONES];
const bones: Items = ItemId.BONES;
const food: Items = [ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
const campX = 114;
const campY = 632;
const campRadius = 5;

// The fight is tested by `bot.opponent`, not `bot.inCombat`: the tick its
// opponent dies the bot still shows the fight, which the game ends before it
// reads the bot's next clicks.

export function onTick(): Action {
    return (
        lootFirst() ??
        ambushed() ??
        fighting() ??
        heal() ??
        bury() ??
        hunt() ??
        walkTo(campX, campY)
    );
}

/**
 * Out of a fight, the kills' drops come first: another player may take them
 * once they are no longer ours alone.
 */
function lootFirst(): Action {
    return bot.opponent ? done() : pickUp(loot, campX, campY, campRadius);
}

/**
 * In a fight with anything but a goblin, walks back to the camp, eating
 * meanwhile when low.
 */
function ambushed(): Action {
    const foe = bot.opponent;
    if (!foe || list(targets).includes(foe.def)) return done();
    return [inDanger() ? eat(food) : done(), walkTo(campX, campY)];
}

/**
 * A goblin's fight is fought out, eating when in danger, or leaving for the
 * bank with nothing to eat.
 */
function fighting(): Action {
    if (!bot.opponent) return done();
    if (inDanger())
        return (
            eat(food) ??
            walkTo(219, 637)
        );
    return idle();
}

/**
 * Eats when low; with no food carried, fetches some from the bank while it may
 * have some.
 */
function heal(): Action {
    if (bot.count(food) == 0 && bot.banked(food) != 0)
        return (
            walkNear(NpcId.BANKER, 219, 637) ??
            have(5, food, false)
        );
    return lowHP() ? eat(food) : done();
}

/** Buries a bone carried. */
function bury(): Action {
    const bone = bot.item(bones);
    return bone ? bot.itemCommand(bone) : done();
}

/** Attacks the nearest goblin no one is fighting, at the camp. */
function hunt(): Action {
    const npc = bot.nearestNpc(targets, {inCombat: false});
    return npc && atCamp(npc) ? bot.attack(npc) : done();
}

function atCamp(npc: Npc): boolean {
    return (
        Math.max(Math.abs(npc.x - campX), Math.abs(npc.y - campY)) <= campRadius
    );
}

/** Below half its hits, or one of the opponent's best hits from dying. */
function inDanger(): boolean {
    return lowHP() || bot.level("Hits") <= (bot.opponent?.def.maxHit ?? 0);
}
