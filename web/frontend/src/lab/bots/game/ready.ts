// The woodcutter's staging for lang.test.ts and the runtime's corpus (bot-lang-rs/harness/record.ts): Seers' Village,
// its willows and its bank, and a bot ready to chop there.
import {itemId, SKILLS} from "../gamedata/index.ts";
import type {Setup} from "./lab.ts";

/** A tile beside a willow, from which the bot chops it. */
export const WILLOWS = {x: 512, y: 443};
/** East of the willows, as tests and scripts compare `bot.x` with theirs. */
export const EAST = {x: 515, y: 443};
/** Inside the bank, among the bankers. */
export const BANK = {x: 501, y: 450};

const one = (name: string, w = false) => ({id: itemId(name), amount: 1, w});

/**
 * At `at`, woodcutting 30, a bronze axe wielded, a pickaxe, three trout and `logs` willow logs, an oak log after them
 * when `oak`; four lobsters, twenty trout and an iron axe banked.
 */
export function ready(at: {x: number; y: number}, logs = 0, oak = false): Omit<Setup, "name"> {
    return {
        x: at.x,
        y: at.y,
        levels: {[SKILLS.indexOf("Woodcut")]: 30},
        inventory: [
            one("bronze Axe", true),
            one("Bronze Pickaxe"),
            ...Array.from({length: 3}, () => one("Trout")),
            ...Array.from({length: logs}, () => one("Willow Logs")),
            ...(oak ? [one("Oak Logs")] : []),
        ],
        bank: [
            {id: itemId("Lobster"), amount: 4},
            {id: itemId("Trout"), amount: 20},
            {id: itemId("Iron Axe"), amount: 1},
        ],
    };
}
