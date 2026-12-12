// Facts compared with numbers, as the host tests them, either way round; and what falls back to reading both sides.

import {bot, done, idle, list, walk, WARNING, type Action, type Items} from "@fastrsc/bot";
import {gather, inventoryFull, lowHP} from "@fastrsc/library";

let turn = 0;
const coins: Items = "Coins";
let tally = 0;
const home = spot();
const limit = 10;

function spot(): number {
    return bot.x * 100 + bot.y;
}

function score(): number {
    const tree = bot.nearestScenery(["Willow Tree"]);
    const npc = bot.nearestNpc(["Goblin"]);
    const c = [
        bot.x > 5,
        5 < bot.x,
        bot.x == bot.y,
        bot.level("Hits") * 2 < bot.maxLevel("Hits"),
        bot.maxLevel("Hits") >= limit,
        tree.x <= 20,
        20 >= tree.y,
        tree.distance != Infinity,
        npc.hitsPercent > 0,
        bot.lastMessage == "x",
        "Hi" != bot.lastMessage,
        bot.inCombat == 0,
        bot.lastMessage != 1,
        bot.inventory.length > 2,
        bot.menu.length >= 0,
        bot.freeSlots - 1 > tally % 30,
        bot.count(["Coins"]) >= bot.now % 7,
        bot.nearestPlayer.combatLevel != 40,
        tree.x - 1 < 19,
        (turn % 2 == 0 ? tree : npc).x > 3,
        bot.count("Coins") == bot.count(["Coins"]),
        list(coins).length == 1,
        list(["Trout", "Coins"]).includes("Coins"),
        bot.nearestNpc("Goblin").x == npc.x,
        bot.combatRounds >= 3,
        bot.opponent.maxHit > 0,
        bot.opponent.exists,
        bot.playerOpponent.exists,
        bot.combatStyle == "Aggressive",
        bot.prayer("Thick skin"),
        bot.messages.length > 0,
        bot.blocked(bot.x + 1, bot.y),
        bot.walls.length > turn % 5,
        bot.nearestWall("Doorframe").distance < 5,
        bot.itemInfo("Coins").value == 1,
        bot.itemInfo("Iron Axe").wieldLevel <= bot.level("Attack"),
        bot.item(["Trout"]).heals > 5,
        tree.level <= bot.level("Woodcut"),
        tree.gives.includes("Willow Logs"),
        npc.maxHit + npc.hits > npc.defense,
        npc.sees(bot.x, bot.y),
        bot.nearestNpc("Bob").shopPrice("Iron Axe") > 50,
    ];
    let n = 0;
    let i = 1;
    for (const x of c) {
        if (x) n += i;
        i *= 2;
    }
    for (const m of bot.messages) n += m.length;
    return n;
}

export function onTick(): Action {
    turn += 1;
    tally = score();
    if (spot() == home && turn > 3) return walk(home % 100 > 10 ? 3 : 19, 9);
    if (lowHP() || inventoryFull()) return done(WARNING, `${tally}`);
    return turn % 4 == 0 ? gather(["Willow Tree"]) : turn % 4 == 1 ? idle() : done();
}
