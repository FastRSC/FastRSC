// Nets shrimps, cooks them on the kitchen's range once the pack is full, and
// banks them, after FishCookV2.

import {
    buyOne,
    Camp,
    earnCoins,
    fish,
    inventoryFull,
    retreat,
    Shop,
    sleep,
} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Al Kharid: the net spots south of the bank, the bank, and the
        // kitchen's range north of it, at combat 45, which its scorpions
        // (level 21) leave be: they attack combat 42 and below; a pack all but
        // full of the day's catch already.
        start: {x: 89, y: 696},
        stats: {
            Attack: 45,
            Defense: 45,
            Strength: 45,
            Hits: 45,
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
const burnt: Items = ItemId.BURNT_FISH;
// The coins for a net from Port Sarim: the toll at Al Kharid's gate each way,
// and the net.
const tripCoins = 25;
/** It has had them since it last had a net. */
let funded = false;
const spotX = 88;
const spotY = 716;
// The kitchen's range, looked up once: in view it is the range as the bot
// sees it, from afar as the map places it. Used on from anywhere, the bot
// walks there first.
const range = bot.sceneryAt(87, 685, SceneryId.RANGE);

// The net, and a sleeping bag where fatigue is, when the bank has one; what
// it cooked banked once the pack is full of it.
const loadout: Loadout = {
    items: [
        {item: tackle, min: 1, target: 1},
        ...(bot.realm == "radium"
            ? [{item: ItemId.SLEEPING_BAG, target: 1}]
            : []),
    ],
};

export function onTick(): Action {
    return (
        getTackle() ??
        retreat(spotX, spotY) ??
        shedBurnt() ??
        cook() ??
        bot.ensureLoadout(loadout) ??
        toSpot() ??
        sleep() ??
        cast()
    );
}

/**
 * The net: the bank's, else bought at Gerrant's in Port Sarim, the nearest to
 * sell one, past Al Kharid's toll gate; the coins for the trip fought for
 * first, from Al Kharid's men.
 */
function getTackle(): Action {
    if (bot.count(tackle) > 0 || bot.banked(tackle) != 0) {
        if (funded) funded = false;
        return done();
    }
    if (!funded) {
        if (bot.count(ItemId.COINS) < tripCoins)
            return earnCoins(tripCoins, Camp.AL_KHARID_MEN);
        funded = true;
    }
    return buyOne(tackle, Shop.GERRANT);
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

/**
 * Walks to the spots, until within 4 tiles of them. Each side its place
 * compared with a number, so its steps run the script only where one turns.
 */
function toSpot(): Action {
    return bot.x < spotX - 4 ||
        bot.x > spotX + 4 ||
        bot.y < spotY - 4 ||
        bot.y > spotY + 4
        ? bot.walkTo(spotX, spotY)
        : done();
}

/** Fishes, at a spot its level allows. */
function cast(): Action {
    if (netLevel > bot.level("Fishing")) return idle();
    return fish(spots, "Net");
}
