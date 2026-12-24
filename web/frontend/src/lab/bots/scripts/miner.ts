// Mines iron and banks the ore.

import {buyOne, eat, gather, lowHP, sleep} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Varrock's east bank, and the mine south of it.
        start: {x: 102, y: 513},
        stats: {Mining: 40},
        inventory: [{item: ItemId.IRON_PICKAXE, amount: 1}],
        // A sleeping bag where fatigue is.
        radium: {bank: [{item: ItemId.SLEEPING_BAG, amount: 1}]},
    },
};

/** The trips to the bank made. */
let trips = 0;

const food: readonly ItemDef[] = [ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
const pickaxes: Items = [ItemId.IRON_PICKAXE, ItemId.BRONZE_PICKAXE];
const rocks = [SceneryId.ROCK_IRON, SceneryId.ROCK_IRON2];
// A sleeping bag where fatigue is, when the bank has one; the food it carries
// is left as it is, and the ore banked.
const tools: readonly Band[] = [
    {item: pickaxes, min: 1, target: 1},
    ...(bot.realm == "radium" ? [{item: ItemId.SLEEPING_BAG, target: 1}] : []),
];
const loadout: Loadout = {items: [...tools, {item: food, min: 0}]};
/** The loadout with food, for a trip once hungry. */
const fed: Loadout = {items: [...tools, {item: food, min: 1, target: 5}]};
/** The bank was open last tick. */
let open = false;

export function onTick(): Action {
    return (
        heal() ??
        getPickaxe() ??
        bank() ??
        fight() ??
        sleep() ??
        gather(rocks) ??
        bot.walkTo(75, 544)
    );
}

/**
 * Eats when low, fetching food from the bank when out, while it may have some.
 */
function heal(): Action {
    if (!lowHP()) return done();
    if (bot.count(food) > 0) return eat(food);
    if (bot.banked(food) == 0) return done();
    return bot.ensureLoadout(fed);
}

/**
 * A fight is broken off by walking on to the rocks once the game lets it; on
 * the way to the bank, the walk there breaks it. One for coins for a pickaxe
 * is its own.
 */
function fight(): Action {
    if (!bot.opponent && !bot.playerOpponent) return done();
    return bot.walkTo(75, 544);
}

/** A pickaxe: the bank's, else bought from Bob with coins from goblins. */
function getPickaxe(): Action {
    return bot.count(pickaxes) == 0 && bot.banked(pickaxes) == 0
        ? buyOne(pickaxes, NpcId.BOB, 124, 669)
        : done();
}

/** Banks the ore once the pack is full, counting the trips. */
function bank(): Action {
    if (bot.bankOpen && !open) trips += 1;
    open = bot.bankOpen;
    return bot.ensureLoadout(loadout);
}
