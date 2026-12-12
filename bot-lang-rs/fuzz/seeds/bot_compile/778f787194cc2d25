// A fault a tick, in turn: each message at its code, after the marks and work that came before it.

import {bot, done, idle, walk, WARNING, type Action} from "@fastrsc/bot";
import {lowHP} from "@fastrsc/library";

let turn = 0;
const list = [1, 2, 3];
const word = "abc";
const five = 5;

function deep(n: number): number {
    return n > 1000 ? n : deep(n + 1);
}

function noAction(): Action {
    if (bot.x < -100) return done();
}

export function onTick(): Action {
    const k = turn % 28;
    turn += 1;
    switch (k) {
        case 0:
            return list.x > 1 ? done() : idle();
        case 1:
            return word.distance > 1 ? done() : idle();
        case 2:
            return five.x > 1 ? done() : idle();
        case 3:
            return -word > 1 ? done() : idle();
        case 4:
            return word * 2 > 1 ? done() : idle();
        case 5:
            return true < 1 ? done() : idle();
        case 6:
            for (const x of five) turn += x;
            return done();
        case 7:
            return [...five].length > 0 ? done() : idle();
        case 8:
            return five[0] == 1 ? done() : idle();
        case 9:
            return list["a"] == 1 ? done() : idle();
        case 10:
            return deep(0) > 0 ? done() : idle();
        case 11:
            while (five > 0) turn += 0;
            return done();
        case 12:
            return five;
        case 13:
            return ["a", walk(1, 1), [five]];
        case 14:
            return [idle(), walk(1, 1), idle(), walk(2, 2), walk(3, 3), walk(4, 4), idle()];
        case 15:
            return [idle(), walk(1, 1), walk(2, 2), walk(3, 3), walk(4, 4), walk(5, 5)];
        case 16:
            if (lowHP()) turn += 0;
            break;
        case 17:
            return list.at("a") == 1 ? done() : idle();
        case 18: {
            let t = "a";
            t -= 1;
            return done();
        }
        case 19:
            return Math.floor(word) > 0 ? done() : idle();
        case 20:
            return noAction() ?? idle();
        case 21:
            return word.at(0) == "a" ? done() : idle();
        case 22:
            return bot.inventory.at(100).x > 0 ? done() : idle();
        case 23:
            return [];
        case 24:
            return word < 3 ? done() : idle();
        case 25: {
            let j = 0;
            while (j < turn % 17) j += 1;
            while (five > 0) {
                const l = [1, 2, 3, 4, 5, 6, 7];
            }
            return done();
        }
        case 26:
            while (five > 0) {
                const l = [turn, [1, 2], "a", [...list, 4]];
            }
            return done();
        default:
            return done(WARNING, `turn ${k}`);
    }
}
