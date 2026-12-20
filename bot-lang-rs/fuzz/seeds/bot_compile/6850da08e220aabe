// undefined: what a lookup finds when nothing matches, the best so far through a loop, kept between ticks, returned,
// compared, in words, read through `?.` and `??`, and its faults.

let turn = 0;
let kept: Scenery | undefined;
let held: Npc | undefined = undefined;
let picked: string | undefined = undefined;

function nearest(names: string): Scenery | undefined {
    let best: Scenery | undefined = undefined;
    for (const s of bot.scenery()) {
        if (s.def.name.includes(names) && (best == undefined || s.distance < best.distance)) best = s;
    }
    return best;
}

function goblin(): Npc | undefined {
    for (const n of bot.npcs()) if (n.def == NpcId.GOBLIN_LVL7) return n;
    return undefined;
}

function rung(k: number): Action {
    const tree = nearest("Tree");
    const none = nearest("Nothing");
    switch (k) {
        case 0:
            return tree ? bot.interact(tree) : done(WARNING);
        case 1:
            if (none == undefined) return done(WARNING);
            return bot.interact(none);
        case 2:
            if (tree != undefined) return done(WARNING);
            return done();
        case 3:
            return none ? done() : done(WARNING);
        case 4:
            if (kept === undefined) kept = tree;
            return kept !== undefined && kept.distance > 3 ? done(WARNING) : done();
        case 5:
            held = goblin();
            return held == undefined ? done(WARNING, "no goblin") : done(`${held.def.name} ${held.x}`);
        case 6:
            return none!.distance > 1 ? done() : idle();
        case 7: {
            const a: Action = done();
            return a == undefined ? done() : idle();
        }
        case 8:
            return [bot.walk(1, 2), undefined == undefined ? done() : idle()];
        case 9:
            return done(WARNING, `${none} ${[undefined, 1]} ${undefined}`);
        case 10: {
            for (const o of bot.menu) if (picked == undefined) picked = o;
            const l = [undefined, none, 1];
            return l.includes(undefined) && l.indexOf(none) == 0 ? done(WARNING, `${picked}`) : done();
        }
        case 11:
            switch (none) {
                case undefined:
                    return done(WARNING, "switched");
                default:
                    return done();
            }
        case 12:
            return none ?? held ?? tree ? done(WARNING) : done();
        case 13:
            return bot.interact(none!);
        case 14:
            return (tree?.distance ?? 99) > 3 || none?.def.commands.at(0) == "Chop" ? done(WARNING, `${none?.x}`) : done();
        case 15:
            return held?.def.combatLevel == 5 ? done() : done(WARNING, `${held?.def.name ?? "none"}`);
        case 16:
            return none?.def.name.length ? idle() : done();
        case 17: {
            const gob = bot.nearestNpc(NpcId.GOBLIN_LVL7);
            if (gob) return gob.inCombat ? done(WARNING, "taken") : bot.attack(gob);
            return done(WARNING);
        }
        case 18: {
            const near = bot.nearestNpc(NpcId.KING_BLACK_DRAGON) ?? bot.nearestNpc([NpcId.GOBLIN_LVL7, NpcId.BANKER]);
            return near?.sees(bot.x, bot.y) ? done(WARNING, `${near.def.name}`) : done();
        }
        case 19:
            return (bot.opponent?.hitsPercent ?? 100) < 50 || bot.item(ItemId.TROUT)?.amount == 1 ? idle() : done();
        case 20: {
            const there = bot.sceneryAt(bot.x, bot.y - 1, SceneryId.TREE_WILLOW);
            return there === undefined ? done(WARNING) : bot.interact(there, "Chop");
        }
        case 21:
            return ItemDef.byName(`${bot.messages.at(-1) ?? ""}`)?.name == "Coins" || ItemDef.byId(-turn) !== undefined ? idle() : done();
        default:
            return none == tree ? done(WARNING) : idle();
    }
}

export function onTick(): Action {
    const k = turn % 23;
    turn += 1;
    if (turn % 31 == 0) kept = undefined;
    return rung(k);
}
