// Where each template's bot starts in the real world, and what it holds there: its levels, its gear and its bank, set
// up through the world's test capability before its login. A script of no template's starts at the first place.
import {item, itemId, SKILLS} from "../gamedata/index.ts";
import type {Setup} from "./lab.ts";

const skill = (name: (typeof SKILLS)[number]) => SKILLS.indexOf(name);
/** Each slot's items: a stack, or that many slots of one each. */
const items = (xs: [string, number, boolean?][]) =>
    xs.flatMap(([n, amount, w]) => {
        const id = itemId(n);
        return item(id).stackable ? [{id, amount, w}] : Array.from({length: amount}, () => ({id, amount: 1, w}));
    });
/** A bank's items: one stack each. */
const banked = (xs: [string, number][]) => xs.map(([n, amount]) => ({id: itemId(n), amount}));
/** Combat levels its world's aggressive NPCs at those places leave alone. */
const strong = {[skill("Attack")]: 40, [skill("Defense")]: 40, [skill("Strength")]: 40, [skill("Hits")]: 40};
const fighter = {[skill("Attack")]: 20, [skill("Defense")]: 20, [skill("Strength")]: 20, [skill("Hits")]: 25};

/** A template's start: its setup but for the name, which each bot has its own of. */
export type Place = Omit<Setup, "name">;

/** By template name, as the lab's template menu names them. */
export const PLACES: Record<string, Place> = {
    // Seers' Village: the bank, and the willows north of it.
    "Woodcutter script": {
        x: 501,
        y: 456,
        levels: {[skill("Woodcut")]: 30},
        inventory: items([["Iron Axe", 1]]),
    },
    "Power chopper script": {
        x: 505,
        y: 441,
        levels: {[skill("Woodcut")]: 30},
        inventory: items([["Iron Axe", 1, true]]),
    },
    // Varrock's east bank, and the mine south of it.
    "Miner script": {
        x: 102,
        y: 513,
        levels: {[skill("Mining")]: 40},
        inventory: items([["Iron Pickaxe", 1]]),
    },
    "Ore miner script": {
        x: 102,
        y: 513,
        // Copper is the best it can mine, leaving the iron to the miner.
        levels: {[skill("Mining")]: 10},
        inventory: items([["Iron Pickaxe", 1]]),
        bank: banked([["Lobster", 10]]),
    },
    // The goblins east of Lumbridge's river.
    "Fighter script": {
        x: 114,
        y: 634,
        levels: fighter,
        inventory: items([
            ["Iron Scimitar", 1, true],
            ["Lobster", 5],
        ]),
    },
    // Shilo Village: the bank, and Obli's general store. Its coins are carried: a Jungle Banker that has wandered out
    // of the bank sends a bot away unanswered (Bankers.java:74-77), and the bot's next talk to him keeps him there.
    "Shopper script": {
        x: 401,
        y: 851,
        inventory: items([["Coins", 100]]),
        bank: banked([["bronze Axe", 1]]),
    },
    // The coins that lie north of Edgeville, in the wilderness: its skeletons leaving it be.
    "Loot run script": {
        x: 216,
        y: 410,
        levels: strong,
        inventory: items([["Coins", 1]]),
    },
    // Draynor Village: the bank, and the net spots south of it.
    "Fisher script": {
        x: 219,
        y: 640,
        levels: {[skill("Fishing")]: 30},
        inventory: items([["Net", 1]]),
    },
    // Al Kharid: the net spots south of the bank, the bank, and the kitchen's range north of it; its scorpions leaving it be.
    "Fish cook script": {
        x: 89,
        y: 696,
        levels: {...strong, [skill("Fishing")]: 30, [skill("Cooking")]: 30},
        // A pack all but full of the day's catch already.
        inventory: items([
            ["Net", 1],
            ["Raw Shrimp", 26],
        ]),
    },
    // East Ardougne's market: the bakers stall, its baker and the guards, and the bank south of it.
    "Stall thief script": {
        x: 545,
        y: 602,
        levels: {[skill("Thieving")]: 20, [skill("Hits")]: 20},
        inventory: items([["Lobster", 3]]),
    },
    // Falador's farm: its sheep, and the spinning wheel in the town.
    "Harvest script": {
        x: 340,
        y: 588,
        levels: {[skill("Crafting")]: 10},
        inventory: items([["shears", 1]]),
    },
    // Falador's bank, its uncut sapphires banked.
    "Processor script": {
        x: 332,
        y: 553,
        levels: {[skill("Crafting")]: 20},
        inventory: items([["chisel", 1]]),
        bank: banked([["uncut sapphire", 20]]),
    },
};

export const DEFAULT_PLACE = PLACES["Woodcutter script"];

export function placeOf(template: string): Place {
    return Object.hasOwn(PLACES, template) ? PLACES[template] : DEFAULT_PLACE;
}
