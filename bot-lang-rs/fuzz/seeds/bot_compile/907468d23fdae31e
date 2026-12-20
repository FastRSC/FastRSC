// A Kimchi script on either realm: what the realm says, defs of Kimchi's that Radium has not, used and only named, and
// the stock defs Kimchi changes. It is declared Kimchi's, so that it compiles, and is run on Radium too.

export const scriptConfig = {realms: ["kimchi"]};

let turn = 0;
const where = bot.realm;
const kimchiOnly: Items = [ItemId.BONECRUSHER, ItemId.DRAGON_WOODCUTTING_AXE];

export function onTick(): Action {
    const k = turn % 9;
    turn += 1;
    switch (k) {
        case 0:
            return done(WARNING, `${where} ${bot.realm == "radium"} ${ItemId.BONECRUSHER.id}`);
        case 1:
            return bot.count(ItemId.BONECRUSHER) > 0 ? done() : idle();
        case 2:
            return bot.realm == "kimchi" && bot.count(kimchiOnly) > 0 ? done() : done(WARNING);
        case 3:
            return done(WARNING, `${ItemId.BONECRUSHER} ${kimchiOnly}`);
        case 4:
            return ItemDef.byName("Bonecrusher") == ItemId.BONECRUSHER ? done() : idle();
        case 5:
            return bot.level("Harvesting") > 1 ? done() : idle();
        case 6:
            return ItemId.BRONZE_PICKAXE.wearable ? done(WARNING, "wearable") : done();
        case 7:
            return bot.nearestNpc(NpcId.BANKER) ? done() : idle();
        default:
            return bot.nearestNpc(NpcId.FORESTER_WOODCUTTING_GUILD) !== undefined ? done() : idle();
    }
}
