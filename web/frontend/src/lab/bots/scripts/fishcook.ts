// Nets shrimps, cooks them on the kitchen's range once the pack is full, and
// banks them, after FishCookV2.

import {
    bagFromBank,
    bankDeposit,
    buyOne,
    fish,
    have,
    inventoryFull,
    sleep,
    walkNear,
    walkTo,
} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Al Kharid: the net spots south of the bank, the bank, and the
        // kitchen's range north of it, at levels its scorpions leave be; a pack
        // all but full of the day's catch already.
        start: {x: 89, y: 696},
        stats: {
            Attack: 40,
            Defense: 40,
            Strength: 40,
            Hits: 40,
            Fishing: 30,
            Cooking: 30,
        },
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
const netLevel = spots.level;
const raw: Items = [ItemId.RAW_SHRIMP, ItemId.RAW_ANCHOVIES];
const cooked: Items = [ItemId.SHRIMP, ItemId.ANCHOVIES];
const burnt: Items = ItemId.BURNT_FISH;
const spotX = 88;
const spotY = 716;
// The kitchen's range, looked up once: in view it is the range as the bot
// sees it, from afar as the map places it. Used on from anywhere, the bot
// walks there first.
const range = bot.sceneryAt(87, 685, SceneryId.RANGE);

let banking = false;

export function onTick(): Action {
    return (
        getTackle() ??
        retreat() ??
        shedBurnt() ??
        cook() ??
        bank() ??
        bagFromBank() ??
        toSpot() ??
        sleep() ??
        cast()
    );
}

/** Attacked, it walks back to the spot as soon as the game lets it. */
function retreat(): Action {
    return (bot.opponent ?? bot.playerOpponent) ? walkTo(spotX, spotY) : done();
}

/**
 * The tackle: from the bank when it may have it, else bought at the general
 * store.
 */
function getTackle(): Action {
    if (bot.count(tackle) > 0) return done();
    if (bot.banked(tackle) != 0)
        return (
            walkNear(NpcId.BANKER_ALKHARID, 89, 694) ??
            have(1, tackle, false)
        );
    return buyOne(tackle, NpcId.SHOPKEEPER_ALKHARID, 55, 683);
}

/** Drops burnt fish. */
function shedBurnt(): Action {
    const one = bot.item(burnt, {worn: false});
    return one ? bot.drop(one) : done();
}

/**
 * With raw fish aboard and the pack full, or already by the range, carries them
 * there and cooks them.
 */
function cook(): Action {
    if (!range || (!inventoryFull() && range.distance > 1)) return done();
    const one = bot.item(raw, {worn: false});
    return one ? bot.use(one, range) : done();
}

/** Banks the cooked fish once the pack is full of them, until none is left. */
function bank(): Action {
    if (inventoryFull()) banking = true;
    if (!banking) return done();
    if (bot.count(cooked) == 0) {
        banking = false;
        return done();
    }
    return (
        walkNear(NpcId.BANKER_ALKHARID, 89, 694) ??
        bankDeposit(cooked)
    );
}

/**
 * Walks to the spots, until within 4 tiles of them. Each side its place
 * compared with a number, so its steps run the script only where one turns.
 */
function toSpot(): Action {
    return bot.x < spotX - 4 ||
        bot.x > spotX + 4 ||
        bot.y < spotY - 4 ||
        bot.y > spotY + 4
        ? walkTo(spotX, spotY)
        : done();
}

/** Fishes, at a spot its level allows. */
function cast(): Action {
    if (netLevel > bot.level("Fishing")) return idle();
    return fish(spots, "Net");
}
