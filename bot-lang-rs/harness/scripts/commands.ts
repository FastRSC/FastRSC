// Every command, with targets there, gone and not things at all; commands kept from the top level and returned later.

import {
    bot,
    answer,
    attack,
    buy,
    cast,
    closeBank,
    closeShop,
    deposit,
    done,
    drop,
    equip,
    idle,
    interact,
    interact2,
    itemCommand,
    list,
    prayerOff,
    prayerOn,
    sell,
    setCombatStyle,
    stop,
    take,
    talkTo,
    unequip,
    use,
    walk,
    withdraw,
    WARNING,
    type Action,
} from "@fastrsc/bot";

let turn = 0;
const early = walk(bot.x, bot.y);
let saved = [idle(), early];
let last = bot.nearestScenery(["Willow Tree"]);

function act(k: number): Action {
    const tree = bot.nearestScenery(["Willow Tree", "Tree", "Iron rocks"]);
    const npc = bot.nearestNpc(["Goblin", "Banker", "Bob"]);
    const slot = bot.item(["Trout", "Coins", "Bronze Pickaxe"]);
    switch (k) {
        case 0:
            return interact(tree);
        case 1:
            return interact2(tree);
        case 2:
            return talkTo(npc);
        case 3:
            return attack(npc);
        case 4:
            return take(bot.nearestGroundItem(["Coins", "Bones"]));
        case 5:
            return itemCommand(slot);
        case 6:
            return equip(slot);
        case 7:
            return unequip(bot.item(["bronze Axe"]));
        case 8:
            return turn % 50 == 8 ? drop(slot) : idle();
        case 9:
            return answer(turn % 3);
        case 10:
            return [withdraw("Lobster", 1), deposit("Trout", 1)];
        case 11:
            return [closeBank(), closeShop()];
        case 12:
            return [buy("bronze Axe"), sell("Bronze Pickaxe")];
        case 13:
            return interact(npc);
        case 14:
            return talkTo(tree);
        case 15:
            return take(5);
        case 16:
            return equip(bot.item(["Dragon Axe"]));
        case 17:
            return interact(last);
        case 18:
            return saved;
        case 19:
            return [early, walk(turn % 20, 9)];
        case 20:
            return stop(`turn ${turn}`);
        case 21:
            return walk("a", 1);
        case 22:
            return answer("x");
        case 23:
            return withdraw(3, "y");
        case 24:
            return attack(bot.nearestPlayer);
        case 25:
            return itemCommand(bot.inventory.at(-1) ?? slot);
        case 26:
            return [use(slot, bot.item("Bronze Pickaxe")), use(slot, tree)];
        case 27:
            return [use(slot, npc), use(slot, bot.nearestGroundItem(list(["Coins", "Bones"])))];
        case 28:
            return [cast("Wind strike", npc), cast("Low level alchemy", slot), cast("Bones to bananas")];
        case 29:
            return [prayerOn("Thick skin"), prayerOff("Burst of strength"), setCombatStyle("Defensive")];
        case 30:
            return interact(bot.nearestWall(["Doorframe", "Door"]));
        case 31:
            return interact2(bot.nearestWall("Door"));
        case 32:
            return [setCombatStyle("Sideways"), use(5, tree)];
        case 33:
            return cast("Wind strike", bot.nearestWall("Wall"));
        default:
            return done(WARNING, `${k}`);
    }
}

export function onTick(): Action {
    turn += 1;
    if (turn % 13 == 0) saved = [...saved, walk(turn % 9, 9)];
    if (turn % 17 == 0) last = bot.nearestScenery(["Tree", "Willow Tree"]);
    return act(turn % 35) ?? act((turn * 7) % 35) ?? walk(3, 9);
}
