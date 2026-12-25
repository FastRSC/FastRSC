// Fights goblins, takes their coins and buries their bones, after
// CombatTrainerV2.

import {Bank, eat, lowHP, pickUp} from "@fastrsc/library";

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
// Food from Draynor's bank once none is left, while it has some; the loot
// kept.
const loadout: Loadout = {
    items: [
        {item: food, min: 1, target: 5},
        {item: loot, min: 0},
    ],
    bank: Bank.DRAYNOR,
};

// The fight is tested by `bot.opponent`, not `bot.inCombat`: the tick its
// opponent dies the bot still shows the fight, which the game ends before it
// reads the bot's next clicks.

let killsLogged = -1;
// The goblin it went for, by index (`hunt`): attacked again while no one
// fights it and it keeps to the camp, not searched for again each tick it
// walks to it.
let prey = -1;

export function onTick(): Action {
    const kills = bot.kills;
    if (kills !== killsLogged) {
        if (killsLogged >= 0) bot.log(`Killed a goblin, *${kills}* in all`);
        killsLogged = kills;
    }
    bot.setStatus(`Killed *${kills}* goblins`);
    return (
        lootFirst() ??
        ambushed() ??
        fighting() ??
        heal() ??
        bury() ??
        hunt() ??
        bot.walkTo(campX, campY)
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
    return [inDanger() ? eat(food) : done(), bot.walkTo(campX, campY)];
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
            bot.walkTo(Bank.DRAYNOR.x, Bank.DRAYNOR.y)
        );
    return idle();
}

/**
 * Eats when low; with no food carried, fetches some from the bank while it may
 * have some.
 */
function heal(): Action {
    return bot.ensureLoadout(loadout) ?? (lowHP() ? eat(food) : done());
}

/** Buries a bone carried. */
function bury(): Action {
    const bone = bot.item(bones);
    return bone ? bot.itemCommand(bone) : done();
}

/**
 * Attacks the nearest goblin no one is fighting, at the camp: of those that
 * stand there, as one beyond it may be nearer.
 */
function hunt(): Action {
    const kept = prey >= 0 ? bot.npc(prey) : undefined;
    if (kept && !kept.inCombat && atCamp(kept)) return bot.attack(kept);
    prey = -1;
    const free = freeAtCamp();
    if (free.length == 0) return done();
    const npc = bot.nearestNpc(targets, {inCombat: false, index: free});
    if (!npc) return done();
    prey = npc.index;
    return bot.attack(npc);
}

/** The goblins no one is fighting at the camp, by index. */
function freeAtCamp(): number[] {
    const free: number[] = [];
    for (const n of bot.npcs(targets))
        if (!n.inCombat && atCamp(n)) free.push(n.index);
    return free;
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
