// Every command, with targets there, gone and not things at all; commands kept from the top level and returned later.

let turn = 0;
// A value of a type the compiler's checker cannot tell, so that what TypeScript refuses of it reaches the runtime.
function either<T>(v: T): T | number {
    return v;
}
const early = bot.walk(bot.x, bot.y);
let saved = [idle(), early];
let last = bot.nearestScenery([SceneryId.TREE_WILLOW]);

function act(k: number): Action {
    const tree = bot.nearestScenery([SceneryId.TREE_WILLOW, SceneryId.LEAFY_TREE, SceneryId.ROCK_IRON]);
    const npc = bot.nearestNpc([NpcId.GOBLIN_LVL7, NpcId.BANKER, NpcId.BOB]);
    const slot = bot.item([ItemId.TROUT, ItemId.COINS, ItemId.BRONZE_PICKAXE]);
    switch (k) {
        case 0:
            return bot.interact(tree);
        case 1:
            return bot.interact(tree, "Examine");
        case 2:
            return bot.talkTo(npc);
        case 3:
            return bot.attack(npc);
        case 4:
            return bot.take(bot.nearestGroundItem([ItemId.COINS, ItemId.BONES]));
        case 5:
            return [bot.itemCommand(slot), bot.itemCommand(slot, "Eat"), bot.itemCommand(slot, "Bury")];
        case 6:
            return bot.equip(slot);
        case 7:
            return bot.unequip(bot.item([ItemId.BRONZE_AXE]));
        case 8:
            return turn % 50 == 8 ? bot.drop(slot) : idle();
        case 9:
            return [bot.answer(turn % 3), bot.answer("Yes")];
        case 10:
            return [bot.withdraw(ItemId.LOBSTER, 1), bot.deposit(ItemDef.byName("Trout"), 1)];
        case 11:
            return [bot.closeBank(), bot.closeShop()];
        case 12:
            return [bot.buy(ItemId.BRONZE_AXE), bot.sell(ItemDef.byId(156))];
        case 13:
            return [bot.interact(npc), bot.interact(npc, "Bank")];
        case 14:
            return bot.talkTo(tree);
        case 15:
            return bot.take(5);
        case 16:
            return bot.equip(bot.item([ItemId.DRAGON_AXE]));
        case 17:
            return bot.interact(last);
        case 18:
            return saved;
        case 19:
            return [early, bot.walk(turn % 20, 9)];
        case 20:
            return bot.stop(`turn ${turn}`);
        case 21:
            return bot.walk(either("a"), 1);
        case 22:
            return bot.answer("x");
        case 23:
            return [bot.withdraw(3, either("y")), bot.deposit(ItemDef.byName(bot.messages.at(-1) ?? ""), 1)];
        case 24:
            return bot.attack(bot.nearestPlayer);
        case 25:
            return bot.itemCommand(bot.inventory.at(-1) ?? slot);
        case 26:
            return [bot.use(slot, bot.item(ItemId.BRONZE_PICKAXE)), bot.use(slot, tree)];
        case 27:
            return [bot.use(slot, npc), bot.use(slot, bot.nearestGroundItem(list([ItemId.COINS, ItemId.BONES])))];
        case 28:
            return [bot.cast(SpellId.WIND_STRIKE, npc), bot.cast(SpellId.LOW_LEVEL_ALCHEMY, slot), bot.cast(SpellId.BONES_TO_BANANAS)];
        case 29:
            return [bot.prayerOn(PrayerId.THICK_SKIN), bot.prayerOff(PrayerId.BURST_OF_STRENGTH), bot.setCombatStyle("Defensive")];
        case 30:
            return bot.interact(bot.nearestWall([WallId.DOORFRAME, WallId.DOOR]));
        case 31:
            return [bot.interact(bot.nearestWall(WallId.DOOR), "Open"), bot.interact(bot.wallsAt(bot.x, bot.y - 1)[0])];
        case 32:
            return [bot.setCombatStyle(either("Sideways")), bot.use(5, tree)];
        case 33:
            return [bot.cast(SpellId.WIND_STRIKE, bot.nearestWall(WallId.WALL)), bot.interact(bot.sceneryAt(bot.x + 1, bot.y))];
        default:
            return done(WARNING, `${k}`);
    }
}

export function onTick(): Action {
    turn += 1;
    if (turn % 13 == 0) saved = [...saved, bot.walk(turn % 9, 9)];
    if (turn % 17 == 0) last = bot.nearestScenery([SceneryId.LEAFY_TREE, SceneryId.TREE_WILLOW], {command: "Chop"});
    return act(turn % 35) ?? act((turn * 7) % 35) ?? bot.walk(3, 9);
}
