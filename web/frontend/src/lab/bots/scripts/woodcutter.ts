// Chops willows and banks the logs, sleeping in a bag when tired. On Kimchi it
// chops with a dragon woodcutting axe when it has one; on Radium, which has
// none, with the others, and it packs a sleeping bag.

import {buyOne, eat, gather, lowHP, Shop, sleep} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // Seers' Village: the bank, and the willows north of it.
        start: {x: 501, y: 456},
        stats: {Woodcut: 30},
        inventory: [{item: ItemId.IRON_AXE, amount: 1}],
        // A sleeping bag where fatigue is.
        radium: {bank: [{item: ItemId.SLEEPING_BAG, amount: 1}]},
        // An iron axe in hand, and the dragon woodcutting axe that Kimchi has,
        // which the game chops with first.
        kimchi: {
            inventory: [
                {item: ItemId.IRON_AXE, amount: 1, worn: true},
                {item: ItemId.DRAGON_WOODCUTTING_AXE, amount: 1},
            ],
        },
    },
};

/** The trips to the bank made. */
let trips = 0;

const food: readonly ItemDef[] = [ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
// Radium has no dragon woodcutting axe: counting one there would stop the bot.
const dragonAxe: readonly ItemDef[] =
    bot.realm == "kimchi" ? [ItemId.DRAGON_WOODCUTTING_AXE] : [];
// The axes it wears, best first; on Kimchi the dragon axe is carried as well.
const worn: readonly ItemDef[] = [
    ItemId.RUNE_AXE,
    ItemId.ADAMANTITE_AXE,
    ItemId.MITHRIL_AXE,
    ItemId.STEEL_AXE,
    ItemId.IRON_AXE,
    ItemId.BRONZE_AXE,
];
const axes: Items = [...dragonAxe, ...worn];
// A sleeping bag where fatigue is, when the bank has one; the food it carries
// and the dragon axe are left as they are, and the logs banked.
const tools: readonly Band[] = [
    {item: worn, min: 1, target: 1, equip: true},
    ...(bot.realm == "radium"
        ? [{item: ItemId.SLEEPING_BAG, target: 1}]
        : [{item: dragonAxe, min: 0}]),
];
const loadout: Loadout = {items: [...tools, {item: food, min: 0}]};
/** The loadout with food, for a trip once hungry. */
const fed: Loadout = {items: [...tools, {item: food, min: 1, target: 5}]};
/** The bank was open last tick. */
let open = false;

export function onTick(): Action {
    bot.setStatus([
        `**${bot.count(ItemId.WILLOW_LOGS)}** willow logs carried`,
        `${trips} trips to the bank`,
    ]);
    return (
        heal() ??
        getAxe() ??
        bank() ??
        fight() ??
        sleep() ??
        gather(SceneryId.TREE_WILLOW) ??
        bot.walkTo(506, 440)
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
 * A fight is broken off by walking on to the willows once the game lets it; on
 * the way to the bank, the walk there breaks it. One for coins for an axe is
 * its own.
 */
function fight(): Action {
    if (!bot.opponent && !bot.playerOpponent) return done();
    return bot.walkTo(506, 440);
}

/**
 * An axe: the bank's, else the cheapest Bob sells, in Lumbridge. Nearer, East
 * Ardougne's general store sells an iron axe alone, at some 70 coins.
 */
function getAxe(): Action {
    return bot.count(axes) == 0 && bot.banked(axes) == 0
        ? buyOne(axes, Shop.BOB)
        : done();
}

/** Banks the logs once the pack is full, counting the trips. */
function bank(): Action {
    if (bot.bankOpen && !open) {
        trips += 1;
        bot.log(`Banked, trip *${trips}*`);
    }
    open = bot.bankOpen;
    return bot.ensureLoadout(loadout);
}
