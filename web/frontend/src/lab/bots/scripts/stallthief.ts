// Steals cake from the bakers stall from a tile neither the baker nor a guard sees, and banks it, after StallThiefV2.

import {bankDeposit, breakOff, eat, inventoryFull, lowHP, moveOn, walkNear, walkTo} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // East Ardougne's market: the bakers stall, its baker and the guards, and the bank south of it.
        start: {x: 545, y: 602},
        stats: {Thieving: 20, Hits: 20},
        inventory: [{item: ItemId.LOBSTER, amount: 3}],
    },
};

const stalls = [SceneryId.STALL_BAKERS, SceneryId.STALL_EMPTY];
const haul: Items = ItemId.CAKE;
const food: Items = [ItemId.CAKE, ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
// Who catches a thief, and how far each looks: the game's owner 7 tiles, a guard 4 (Thieving.java:75-78,
// Functions.java:614-616), and one more for a watcher stepping in.
const watchers: NpcDefs = [NpcId.BAKER, NpcId.GUARD_ARDOUGNE];
const ranges = [8, 5];
const stallX = 544;
const stallY = 599;
const fleeDistance = 5;
const fleeSearch = 8;

let banking = false;

export function onTick(): Action {
    return flee() ?? heal() ?? moveOn() ?? bank() ?? steal();
}

/** Caught, it fights out the rounds the game holds it, then walks to the nearest tile 5 from the foe. */
function flee(): Action {
    if (!bot.inCombat) return done();
    const foe = bot.opponent;
    if (bot.combatRounds < 3 || !foe) return idle();
    let best = Infinity;
    let bestToStall = Infinity;
    let toX = bot.x;
    let toY = bot.y;
    let x = bot.x - fleeSearch;
    while (x <= bot.x + fleeSearch) {
        let y = bot.y - fleeSearch;
        while (y <= bot.y + fleeSearch) {
            const d = far(bot.x, bot.y, x, y);
            const toStall = far(x, y, stallX, stallY);
            if (
                far(x, y, foe.x, foe.y) >= fleeDistance &&
                (d < best || (d == best && toStall < bestToStall)) &&
                !bot.blocked(x, y) &&
                bot.reachable(x, y)
            ) {
                best = d;
                bestToStall = toStall;
                toX = x;
                toY = y;
            }
            y += 1;
        }
        x += 1;
    }
    return best == Infinity ? idle() : breakOff(toX, toY);
}

/** Eats below half its hits, cake too. */
function heal(): Action {
    return lowHP() ? eat(food) : done();
}

/** Banks the cake once the pack is full, until none is left. */
function bank(): Action {
    if (inventoryFull()) banking = true;
    if (!banking) return done();
    if (bot.count(haul) == 0) {
        banking = false;
        return done();
    }
    return walkNear(NpcId.BANKER, 551, 607) ?? bankDeposit(haul);
}

/** From the nearest tile beside the stall no watcher sees, steals; with every tile watched, waits on the nearest. */
function steal(): Action {
    const stall = bot.nearestScenery(stalls);
    if (!stall) return walkTo(stallX, stallY + 2);
    let safest = Infinity;
    let nearest = Infinity;
    let safeX = 0;
    let safeY = 0;
    let nearX = 0;
    let nearY = 0;
    const w = stall.def.width;
    const h = stall.def.height;
    let x = stall.x - 1;
    while (x <= stall.x + w) {
        let y = stall.y - 1;
        while (y <= stall.y + h) {
            const d = far(bot.x, bot.y, x, y);
            if (beside(x, y, stall.x, stall.y, w, h) && !bot.blocked(x, y) && bot.reachable(x, y)) {
                if (d < nearest) {
                    nearest = d;
                    nearX = x;
                    nearY = y;
                }
                if (d < safest && !watched(x, y)) {
                    safest = d;
                    safeX = x;
                    safeY = y;
                }
            }
            y += 1;
        }
        x += 1;
    }
    if (safest == Infinity) return nearest == Infinity || nearest == 0 ? idle() : bot.walk(nearX, nearY);
    if (safest > 0) return bot.walk(safeX, safeY);
    if (stall.def != SceneryId.STALL_BAKERS || watched(bot.x, bot.y)) return idle();
    return bot.interact(stall, "steal from");
}

/** One of the watchers within its range sees the tile. */
function watched(x: number, y: number): boolean {
    for (const npc of bot.npcs) {
        const i = list(watchers).indexOf(npc.def);
        if (i >= 0 && far(npc.x, npc.y, x, y) <= ranges[i] && npc.sees(x, y)) return true;
    }
    return false;
}

/** A tile next to the stall, not under it. */
function beside(x: number, y: number, sx: number, sy: number, w: number, h: number): boolean {
    const under = x >= sx && x < sx + w && y >= sy && y < sy + h;
    return !under && x >= sx - 1 && x <= sx + w && y >= sy - 1 && y <= sy + h;
}

function far(ax: number, ay: number, bx: number, by: number): number {
    return Math.max(Math.abs(ax - bx), Math.abs(ay - by));
}
