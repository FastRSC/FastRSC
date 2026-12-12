// undefined: the best so far through a loop, kept between ticks, returned, compared, in words, and its faults.

import {bot, done, idle, interact, walk, WARNING, type Action, type Npc, type Scenery} from "@fastrsc/bot";

let turn = 0;
let kept: Scenery | undefined;
let held: Npc | undefined = undefined;
let picked: string | undefined = undefined;

function nearest(names: string): Scenery | undefined {
    let best: Scenery | undefined = undefined;
    for (const s of bot.scenery) {
        if (s.name.includes(names) && (best == undefined || s.distance < best.distance)) best = s;
    }
    return best;
}

function goblin(): Npc | undefined {
    for (const n of bot.npcs) if (n.name == "Goblin") return n;
    return undefined;
}

function rung(k: number): Action {
    const tree = nearest("Tree");
    const none = nearest("Nothing");
    switch (k) {
        case 0:
            return tree ? interact(tree) : done(WARNING);
        case 1:
            if (none == undefined) return done(WARNING);
            return interact(none);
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
            return held == undefined ? done(WARNING, "no goblin") : done(`${held.name} ${held.x}`);
        case 6:
            return none!.distance > 1 ? done() : idle();
        case 7: {
            const a: Action = done();
            return a == undefined ? done() : idle();
        }
        case 8:
            return [walk(1, 2), undefined == undefined ? done() : idle()];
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
            return interact(none!);
        default:
            return none == tree ? done(WARNING) : idle();
    }
}

export function onTick(): Action {
    const k = turn % 15;
    turn += 1;
    if (turn % 31 == 0) kept = undefined;
    return rung(k);
}
