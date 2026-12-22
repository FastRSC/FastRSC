// Steals cake from the bakers stall from a tile neither the baker nor a guard
// sees, and banks it, after StallThiefV2.

import {
    bankDeposit,
    eat,
    inventoryFull,
    lowHP,
    moveOn,
    walkNear,
    walkTo,
} from "@fastrsc/library";

export const scriptConfig: ScriptConfig = {
    lab: {
        // East Ardougne's market: the bakers stall, its baker and the guards,
        // and the bank south of it.
        start: {x: 545, y: 602},
        stats: {Thieving: 20, Hits: 20},
        inventory: [{item: ItemId.LOBSTER, amount: 3}],
    },
};

const stalls = [SceneryId.STALL_BAKERS, SceneryId.STALL_EMPTY];
const haul: Items = ItemId.CAKE;
const food: Items = [ItemId.CAKE, ItemId.SHARK, ItemId.LOBSTER, ItemId.TROUT];
// Who catches a thief, and how far each looks: the stall's owner 7 tiles, a
// guard 4 (Thieving.java:75-78, Functions.java:614-616), both from where they
// stand 4 NPC moves after the tick that clicks: the click goes with the next
// tick, and the theft waits 3 more (Thieving.java:64). One more for a watcher
// stepping in keeps most of the catches off.
const owner = NpcId.BAKER;
const ownerRange = 8;
const guard = NpcId.GUARD_ARDOUGNE;
const guardRange = 5;
const stallX = 544;
const stallY = 599;
const bankX = 551;
const bankY = 607;
// The stall, full or emptied, looked up once: in view as the bot sees it, from
// afar as the map places it.
const stall = bot.sceneryAt(stallX, stallY, stalls);

let banking = false;
// The nearest tile beside the stall, and the nearest no watcher sees, the
// goal, which `spot` sets: -1 for none.
let hiddenX = -1;
let hiddenY = -1;
let nearX = -1;
let nearY = -1;
// The tiles beside the stall nothing stands on, going east, then south: read
// once, as the stall does not move.
const ring: [number, number][] = [];
// Whether each ring tile was found reachable: the map does not change and the
// bot keeps to the market, so one found so stays so, and is not searched for
// again each tick it walks there. One not found is asked again: from too far
// the search gives up.
const reached: boolean[] = [];

export function onTick(): Action {
    return (
        caught() ??
        heal() ??
        moveOn() ??
        bank() ??
        steal()
    );
}

/**
 * Caught, it stands where a watcher sees it: it walks to a tile beside the
 * stall none sees, out of the fight, or to the bank when there is none.
 */
function caught(): Action {
    if (!bot.opponent && !bot.playerOpponent) return done();
    if (stall) spot(stall);
    return stall && hiddenX >= 0
        ? walkTo(hiddenX, hiddenY)
        : walkTo(bankX, bankY);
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
    return (
        walkNear(NpcId.BANKER, bankX, bankY) ??
        bankDeposit(haul)
    );
}

/**
 * Steals from a tile beside the stall no watcher sees, walking to the nearest
 * such; with every tile seen, waits on the nearest till one is not.
 */
function steal(): Action {
    if (!stall) return walkTo(stallX, stallY + 2);
    spot(stall);
    if (hiddenX < 0)
        return nearX >= 0 ? (walkTo(nearX, nearY) ?? idle()) : idle();
    if (bot.x != hiddenX || bot.y != hiddenY) return walkTo(hiddenX, hiddenY);
    if (stall.def != SceneryId.STALL_BAKERS) return idle();
    return bot.interact(stall, "steal from");
}

/**
 * The tiles beside the stall the bot can get to: the nearest, and the nearest
 * no watcher sees; of those as near, the first going east, then south. With a
 * hidden one, the nearest is not looked for.
 */
function spot(stall: Scenery): void {
    hiddenX = -1;
    hiddenY = -1;
    nearX = -1;
    nearY = -1;
    // No tile is nearer than the bot's own: beside the stall, it is the
    // nearest, and the nearest hidden one when none sees it. The stall's own
    // tiles are blocked, so within the ring's bounds is on it.
    if (
        bot.x >= stall.x - 1 &&
        bot.x <= stall.x + stall.def.width &&
        bot.y >= stall.y - 1 &&
        bot.y <= stall.y + stall.def.height
    ) {
        nearX = bot.x;
        nearY = bot.y;
    }
    search(ringOf(stall));
}

/**
 * `spot`'s tiles gone through: the nearest no watcher sees, else the nearest,
 * reached as a rule. One that is not sends it through them a distance at a
 * time.
 */
function search(tiles: [number, number][]): void {
    const seen = bot.seenBy(tiles, [
        {npcIds: owner, range: ownerRange},
        {npcIds: guard, range: guardRange},
    ]);
    // Beside the stall with every tile seen, there is nothing to look for.
    if (nearX < 0 || seen.includes(false)) nearestOf(tiles, seen);
}

/** `search`'s look through the tiles, `seen` saying which a watcher sees. */
function nearestOf(tiles: [number, number][], seen: readonly boolean[]): void {
    const x = bot.x;
    const y = bot.y;
    let hidden = -1;
    let hiddenAway = Infinity;
    let nearest = -1;
    let nearestAway = Infinity;
    let i = 0;
    for (const t of tiles) {
        const d = Math.max(Math.abs(t[0] - x), Math.abs(t[1] - y));
        if (d < nearestAway) {
            nearest = i;
            nearestAway = d;
        }
        if (d < hiddenAway && !seen[i]) {
            hidden = i;
            hiddenAway = d;
        }
        i += 1;
    }
    if (hidden >= 0) {
        const t = tiles[hidden];
        if (reach(hidden)) {
            hiddenX = t[0];
            hiddenY = t[1];
        } else byDistance(tiles, seen);
    } else if (nearX < 0 && nearest >= 0) {
        const t = tiles[nearest];
        if (reach(nearest)) {
            nearX = t[0];
            nearY = t[1];
        } else byDistance(tiles, seen);
    }
}

/**
 * The tiles a distance at a time, nearest first, each in its order: the first
 * reached is the nearest, and the first reached no watcher sees the hidden one,
 * so that a tile is reached only where it would be either.
 */
function byDistance(tiles: [number, number][], seen: readonly boolean[]): void {
    // Each tile's distance, and the tiles no watcher sees, not yet gone
    // through: with none left, none is the hidden one.
    const away: number[] = [];
    let least = Infinity;
    let most = 0;
    let unseen = 0;
    let i = 0;
    for (const t of tiles) {
        const d = Math.max(Math.abs(t[0] - bot.x), Math.abs(t[1] - bot.y));
        away.push(d);
        if (d < least) least = d;
        if (d > most) most = d;
        if (!seen[i]) unseen += 1;
        i += 1;
    }
    let nearest = nearX >= 0 ? 0 : Infinity;
    let hidden = Infinity;
    let d = least;
    while (
        d <= most &&
        (nearest == Infinity || (hidden == Infinity && unseen > 0))
    ) {
        i = 0;
        for (const t of tiles) {
            if (away[i] == d) {
                if (!seen[i]) unseen -= 1;
                if (
                    (nearest == Infinity || (hidden == Infinity && !seen[i])) &&
                    reach(i)
                ) {
                    if (nearest == Infinity) {
                        nearest = d;
                        nearX = t[0];
                        nearY = t[1];
                    }
                    if (hidden == Infinity && !seen[i]) {
                        hidden = d;
                        hiddenX = t[0];
                        hiddenY = t[1];
                    }
                }
            }
            i += 1;
        }
        d += 1;
    }
}

/** Whether the bot can walk to the ring's `i`th tile (`reached`). */
function reach(i: number): boolean {
    if (!reached[i]) reached[i] = bot.reachable(ring[i][0], ring[i][1]);
    return reached[i];
}

/** The tiles beside `stall` nothing stands on, read on the first ask. */
function ringOf(stall: Scenery): [number, number][] {
    if (ring.length > 0) return ring;
    const x0 = stall.x - 1;
    const y0 = stall.y - 1;
    const x1 = stall.x + stall.def.width;
    const y1 = stall.y + stall.def.height;
    let x = x0;
    while (x <= x1) {
        let y = y0;
        while (y <= y1) {
            if (!bot.blocked(x, y)) {
                ring.push([x, y]);
                reached.push(false);
            }
            // Down an edge column; over the stall from its north side to its south.
            y = x == x0 || x == x1 || y == y1 ? y + 1 : y1;
        }
        x += 1;
    }
    return ring;
}
