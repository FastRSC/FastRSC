// A done(WARNING) worded from the conditions that led to it, with their values: every way the words are made; a
// done(note) beside one, which no condition words.

import {bot, done, equip, idle, list, talkTo, walk, WARNING, type Action, type Items} from "@fastrsc/bot";
import {inventoryFull, lowHP, walkTo} from "@fastrsc/library";

let turn = 0;
let goal = 5;
let target = bot.nearestNpc(["Goblin"]);
const axes: Items = ["bronze Axe", "Iron Axe"];
const odd: Items = ["$&x$$", "$'y", "$`z", "$1"];
const one: Items = ["Trout"];

function isHP(): boolean {
    return bot.level("Hits") > 5;
}

function httpServerUp(): boolean {
    return bot.x > 3 && bot.y > 3;
}

function inner(): Action {
    if (bot.x > 0) return done(WARNING);
    return done();
}

function outer(): Action {
    if (bot.y > 0) return inner();
    return done();
}

function rung(k: number): Action {
    const tree = bot.nearestScenery(["Willow Tree", "Tree"]);
    const gob = bot.nearestNpc(["Goblin"]);
    const nobody = bot.nearestNpc(["Nobody"]);
    switch (k) {
        case 0:
            if (!bot.inCombat) return done(WARNING);
            return done();
        case 1:
            if (!(bot.x > 3)) return done("west");
            return done(WARNING, "east");
        case 2:
            if (!tree.exists) return done(`no tree near ${bot.x}`);
            return tree.x > 5 ? done(WARNING) : done(WARNING, "near");
        case 3:
            if (bot.count(["Logs"]) == 0) return done(WARNING);
            return done();
        case 4:
            return bot.banked(axes) > 0 || bot.count(axes) != 0 ? done(WARNING, `${axes}`) : done();
        case 5:
            return bot.wearing(axes) ? done(WARNING) : done();
        case 6:
            return !bot.wearing(axes) ? done(WARNING) : done();
        case 7:
            if (inventoryFull()) return done();
            return done(WARNING);
        case 8:
            if (isHP() && httpServerUp()) return done(WARNING);
            return done();
        case 9:
            if (bot.shopStock("bronze Axe") != 0) return done();
            if (bot.nearestNpc(["Goblin"]).distance < 5) return done();
            return done(WARNING);
        case 10:
            if (gob.distance > 3 && gob.hitsPercent < 50) return done();
            return done(WARNING, gob.name);
        case 11:
            if (bot.count(odd) == 0) return done(WARNING);
            return done();
        case 12:
            return bot.wearing(odd) ? done() : done(WARNING);
        case 13:
            if (nobody.x > 0) return done();
            if (!nobody.exists) return done(WARNING, "gone");
            return done();
        case 14:
            return outer();
        case 15:
            if (lowHP()) return done();
            return walkTo(-5, -5);
        case 16:
            if (turn > goal) return done(WARNING, `${turn} > ${goal}`);
            return done(WARNING);
        case 17:
            if (target.name == "Goblin") return done(WARNING, target);
            return done(WARNING, [target, gob]);
        case 18:
            if (bot.nearestScenery(axes).exists ? false : true) return done(WARNING);
            return done();
        case 19:
            if (list(one).includes("Trout") && bot.count(one) < 1) return done(WARNING);
            return done();
        case 20:
            if (-bot.x < -3 && bot.now % 2 == 0) return done(WARNING);
            if (`${bot.x}` == "3") return done();
            return done(WARNING);
        case 21:
            if (Math.max(bot.x, bot.y) > 4 || bot.reachable(1, 1)) return done(WARNING);
            return done();
        case 22:
            if (bot.menu.length == 0) return done(WARNING);
            return done();
        case 23:
            if (talkTo(gob) ?? idle()) return done(WARNING);
            return done();
        case 24:
            if (equip(bot.item(axes)) ?? walk(1, 1)) return done(WARNING);
            return done();
        case 25:
            if (bot.item(one).amount >= 1) return done();
            if (!bot.item(one).exists) return done(WARNING);
            return done();
        case 26:
            if (bot.level("Woodcut") < 99) return done(WARNING);
            return done();
        case 27:
            if (bot.nearestGroundItem(["Coins"]).exists) return done();
            return done(WARNING);
        case 28:
            if (k * 2 > 100) return done();
            return done(WARNING);
        case 29:
            if ("ßa" != bot.lastMessage) return done(WARNING);
            return done();
        case 30:
            if ("𐐨x" != bot.lastMessage && `${bot.x}` != "") return done(WARNING);
            return done();
        default:
            if (bot.nearestPlayer.combatLevel >= 40) return done(WARNING);
            return done();
    }
}

export function onTick(): Action {
    turn += 1;
    if (turn % 11 == 0) target = bot.nearestNpc(["Goblin", "Banker"]);
    return rung(turn % 32) ?? rung((turn + 7) % 32) ?? (turn % 3 == 0 ? idle() : done());
}
