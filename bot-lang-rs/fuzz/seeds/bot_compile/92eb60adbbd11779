// Facts compared with numbers, as the host tests them, either way round; and what falls back to reading both sides.

import {gather, inventoryFull, lowHP, poisoned, toldToMove} from "@fastrsc/library";

let turn = 0;
const coins: Items = ItemId.COINS;
let tally = 0;
const home = spot();
const limit = 10;
const started = bot.now;
// A number the compiler's checker cannot tell is one: compared with a boolean fact, TypeScript would refuse.
function zeroOf(): number | undefined {
    return 0;
}
const zero = zeroOf();

function spot(): number {
    return bot.x * 100 + bot.y;
}

function score(): number {
    const tree = bot.nearestScenery([SceneryId.TREE_WILLOW]);
    const npc = bot.nearestNpc([NpcId.GOBLIN_LVL7]);
    const c = [
        bot.x > 5,
        5 < bot.x,
        bot.x == bot.y,
        bot.level("Hits") * 2 < bot.maxLevel("Hits"),
        bot.maxLevel("Hits") >= limit,
        (tree?.x ?? 99) <= 20,
        20 >= (tree?.y ?? 0),
        tree != undefined,
        (npc?.hitsPercent ?? 0) > 0,
        (bot.messages.at(-1) ?? "") == "x",
        "Hi" != (bot.messages.at(-1) ?? ""),
        bot.inCombat == zero,
        (bot.messages.at(-1) ?? "") != 1,
        bot.inventory.length > 2,
        bot.menu.length >= 0,
        bot.freeSlots - 1 > tally % 30,
        bot.count([ItemId.COINS]) >= turn % 7,
        bot.nearestPlayer?.combatLevel != 40,
        (tree?.x ?? 0) - 1 < 19,
        ((turn % 2 == 0 ? tree : npc)?.x ?? 0) > 3,
        bot.count(ItemId.COINS) == bot.count([ItemId.COINS]),
        list(coins).length == 1,
        list([ItemId.TROUT, ItemId.COINS]).includes(ItemDef.byName("Coins")),
        bot.nearestNpc(NpcId.GOBLIN_LVL7)?.x == npc?.x,
        bot.combatRounds >= 3,
        (bot.opponent?.def.maxHit ?? 0) > 0,
        bot.opponent !== undefined,
        !bot.playerOpponent,
        bot.combatStyle == "Aggressive",
        bot.prayer(PrayerId.THICK_SKIN),
        bot.messages.length > 0,
        bot.heardAt("wood")?.after(20).isAfter(bot.now) ?? false,
        !bot.heardAt("Please move to a new area")?.isBefore(bot.movedAt),
        bot.movedAt.isAfter(started),
        bot.now.after(3).isBefore(bot.movedAt.after(turn % 4)),
        bot.idleLogoutAt?.is(bot.now) ?? false,
        bot.worn.length > 0 && bot.worn[0].worn,
        bot.now.isAfter(started.after(Math.ceil(60000 / bot.tickMs))),
        bot.idleInFights || bot.idleTimeOut > 99,
        poisoned(),
        toldToMove(),
        bot.blocked(bot.x + 1, bot.y),
        bot.walls().length > turn % 5,
        (bot.nearestWall(WallId.DOORFRAME)?.distance ?? 9) < 5,
        ItemId.COINS.value == 1,
        (ItemDef.byId(turn % 20)?.wieldLevel ?? 0) <= bot.level("Attack"),
        ItemDef.byId(5000 + turn) === undefined,
        (bot.item([ItemId.TROUT])?.def.heals ?? 0) > 5,
        bot.item(ItemId.BRONZE_AXE, {worn: true})?.worn ?? false,
        bot.item([ItemId.TROUT, ItemId.BRONZE_AXE], {worn: false}) !== undefined,
        tree ? tree.def.level <= bot.level("Woodcut") : false,
        tree?.def.gives.includes(ItemId.WILLOW_LOGS) ?? false,
        tree?.def == SceneryId.TREE_WILLOW,
        tree && bot.sceneryAt(tree.x, tree.y)?.def == tree.def,
        bot.sceneryAt(bot.x, bot.y) ? true : false,
        (bot.wallsAt(bot.x, bot.y, WallId.DOORFRAME)[0]?.def.id ?? -1) >= 0,
        npc ? npc.def.maxHit + npc.def.hits > npc.def.defense : false,
        npc?.sees(bot.x, bot.y) ?? false,
        (bot.nearestNpc(NpcId.BOB)?.shopPrice(ItemId.IRON_AXE) ?? 0) > 50,
        (bot.nearestNpc(NpcId.GOBLIN_LVL7) ?? bot.nearestNpc(NpcId.BANKER))?.def == NpcId.BANKER,
    ];
    let n = 0;
    let i = 1;
    for (const x of c) {
        if (x) n += i;
        i = (i * 2) % 1000003;
    }
    for (const m of bot.messages) n += m.length;
    return n;
}

export function onTick(): Action {
    turn += 1;
    tally = score();
    if (spot() == home && turn > 3) return bot.walk(home % 100 > 10 ? 3 : 19, 9);
    if (lowHP() || inventoryFull()) return done(WARNING, `${tally}`);
    return turn % 4 == 0 ? gather([SceneryId.TREE_WILLOW]) : turn % 4 == 1 ? idle() : done();
}
