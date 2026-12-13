// A done(WARNING) worded from the conditions that led to it, with their values: every way the words are made; a
// done(note) beside one, which no condition words.

import {inventoryFull, lowHP, walkTo} from "@fastrsc/library";

let turn = 0;
let goal = 5;
let target = bot.nearestNpc([NpcId.GOBLIN_LVL7]);
const axes: Items = [ItemId.BRONZE_AXE, ItemId.IRON_AXE];
const odd: Items = ["$&x$$", "$'y", "$`z", "$1"];
const one: Items = [ItemId.TROUT];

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
    const tree = bot.nearestScenery([SceneryId.TREE_WILLOW, SceneryId.LEAFY_TREE]);
    const gob = bot.nearestNpc([NpcId.GOBLIN_LVL7]);
    const nobody = bot.nearestNpc(turn % 50 == 7 ? NpcDef.byId(5000 + turn) : NpcId.KING_BLACK_DRAGON);
    switch (k) {
        case 0:
            if (!bot.inCombat) return done(WARNING);
            return done();
        case 1:
            if (!(bot.x > 3)) return done("west");
            return done(WARNING, "east");
        case 2:
            if (!tree) return done(`no tree near ${bot.x}`);
            return tree.x > 5 ? done(WARNING) : done(WARNING, "near");
        case 3:
            if (bot.count([ItemId.LOGS]) == 0) return done(WARNING);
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
            if (bot.shopStock(ItemId.BRONZE_AXE) != 0) return done();
            if ((bot.nearestNpc([NpcId.GOBLIN_LVL7])?.distance ?? 99) < 5) return done();
            return done(WARNING);
        case 10:
            if (gob === undefined) return done(WARNING, "no goblin");
            if (gob.distance > 3 && gob.hitsPercent < 50) return done();
            return done(WARNING, gob.def.name);
        case 11:
            if (bot.count(odd) == 0) return done(WARNING);
            return done();
        case 12:
            return bot.wearing(odd) ? done() : done(WARNING);
        case 13:
            if ((nobody?.x ?? 0) > 0) return done();
            if (!nobody) return done(WARNING, "gone");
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
            if (!target || !gob) return done(WARNING, "nobody");
            if (target.def == NpcId.GOBLIN_LVL7) return done(WARNING, target);
            return done(WARNING, [target, gob]);
        case 18:
            if (bot.nearestScenery(axes) ? false : true) return done(WARNING);
            return done();
        case 19:
            if (list(one).includes(ItemId.TROUT) && bot.count(one) < 1) return done(WARNING);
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
            if (bot.talkTo(gob!) ?? idle()) return done(WARNING);
            return done();
        case 24:
            if (bot.equip(bot.item(axes)!) ?? bot.walk(1, 1)) return done(WARNING);
            return done();
        case 25:
            if ((bot.item(one)?.amount ?? 0) >= 1) return done();
            if (!bot.item(one)) return done(WARNING);
            return done();
        case 26:
            if (bot.level("Woodcut") < 99) return done(WARNING);
            return done();
        case 27:
            if (bot.nearestGroundItem([ItemId.COINS])) return done();
            return done(WARNING);
        case 28:
            if (k * 2 > 100) return done();
            return done(WARNING);
        case 29:
            if ("ßa" != (bot.messages.at(-1) ?? "")) return done(WARNING);
            return done();
        case 30:
            if ("𐐨x" != (bot.messages.at(-1) ?? "") && `${bot.x}` != "") return done(WARNING);
            return done();
        default:
            if ((bot.nearestPlayer?.combatLevel ?? 0) >= 40) return done(WARNING);
            return done();
    }
}

export function onTick(): Action {
    turn += 1;
    if (turn % 11 == 0) target = bot.nearestNpc([NpcId.GOBLIN_LVL7, NpcId.BANKER]);
    return rung(turn % 32) ?? rung((turn + 7) % 32) ?? (turn % 3 == 0 ? idle() : done());
}
