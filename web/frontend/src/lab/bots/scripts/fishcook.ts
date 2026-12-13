// Nets shrimps, cooks them on the kitchen's range once the pack is full, and banks them, after FishCookV2.

import {bankDeposit, breakOff, buyOne, fish, have, inventoryFull, sleep, walkNear, walkTo} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Al Kharid: the net spots south of the bank, the bank, and the kitchen's range north of it, at levels its
        // scorpions leave be; a pack all but full of the day's catch already.
        start: {x: 89, y: 696},
        stats: {Attack: 40, Defense: 40, Strength: 40, Hits: 40, Fishing: 30, Cooking: 30},
        inventory: [
            {item: ItemId.NET, amount: 1},
            {item: ItemId.RAW_SHRIMP, amount: 26},
        ],
        // A sleeping bag where fatigue is.
        radium: {bank: [{item: ItemId.SLEEPING_BAG, amount: 1}]},
    },
};

const tackle: Items = ItemId.NET;
const spots = SceneryId.FISH_NET_BAIT;
const raw: Items = [ItemId.RAW_SHRIMP, ItemId.RAW_ANCHOVIES];
const cooked: Items = [ItemId.SHRIMP, ItemId.ANCHOVIES];
const burnt: Items = ItemId.BURNT_FISH;
const spotX = 88;
const spotY = 716;
// The kitchen's range, and the tile beside it.
const rangeX = 87;
const rangeY = 685;
const standX = 87;
const standY = 684;

let banking = false;

export function onTick(): Action {
    return (
        breakOff(spotX, spotY) ??
        getTackle() ??
        shedBurnt() ??
        cook() ??
        bank() ??
        getBag() ??
        toSpot() ??
        sleep() ??
        cast()
    );
}

/** The tackle: from the bank when it may have it, else bought at the general store. */
function getTackle(): Action {
    if (bot.count(tackle) > 0) return done();
    if (bot.banked(tackle) != 0) return walkNear(NpcId.BANKER_ALKHARID, 89, 694) ?? have(1, tackle, false);
    return buyOne(tackle, NpcId.SHOPKEEPER_ALKHARID, 55, 683);
}

/** Drops burnt fish. */
function shedBurnt(): Action {
    const one = bot.item(burnt, {worn: false});
    return one ? bot.drop(one) : done();
}

/** With raw fish aboard and the pack full, or already at the range, carries them there and cooks them. */
function cook(): Action {
    const one = bot.item(raw, {worn: false});
    if (!one) return done();
    const range = bot.sceneryAt(rangeX, rangeY, SceneryId.RANGE);
    const atRange = range && range.distance <= 1 && bot.reachable(range.x, range.y);
    if (!inventoryFull() && !atRange) return done();
    if (!atRange) return walkTo(standX, standY);
    return bot.use(one, range);
}

/** Banks the cooked fish once the pack is full of them, until none is left. */
function bank(): Action {
    if (inventoryFull()) banking = true;
    if (!banking) return done();
    if (bot.count(cooked) == 0) {
        banking = false;
        return done();
    }
    return walkNear(NpcId.BANKER_ALKHARID, 89, 694) ?? bankDeposit(cooked);
}

/** Walks to the spots, until within 4 tiles of them. */
function toSpot(): Action {
    return Math.max(Math.abs(bot.x - spotX), Math.abs(bot.y - spotY)) > 4 ? walkTo(spotX, spotY) : done();
}

/** Fishes, at a spot its level allows. */
function cast(): Action {
    const spot = bot.nearestScenery(spots, {command: "Net"});
    if (spot && spot.def.level > bot.level("Fishing")) return idle();
    return fish(spots, "Net");
}

/**
 * A sleeping bag, taken while the bank is open after banking, on Radium: Radium keeps fatigue and Kimchi does not, and
 * nothing seen tells it before fatigue has built.
 */
function getBag(): Action {
    if (bot.realm != "radium" || !bot.bankOpen || bot.count(ItemId.SLEEPING_BAG) > 0) return done();
    return bot.banked(ItemId.SLEEPING_BAG) > 0 ? have(1, ItemId.SLEEPING_BAG, false) : done();
}
